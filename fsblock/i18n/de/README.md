# hio_fsblock

Von hio Readiness-Backends gemeinsam genutzter blockierender Dateimotor, wiederverwendet über Linux `epoll` und macOS `kqueue`: ein lazy-startender Single-Worker-Diskpool, thread-übergreifend abbruch-sichere Dateideskriptoren sowie eine gemeinsame Implementierung von `FsDriver` und `FsExtDriver`.

Der Readiness-Loop kann reguläre Dateien nicht direkt ansteuern; daher werden alle potenziell blockierenden Aufrufe an den Worker-Thread des Diskpools delegiert. Nach Zentralisierung des Motors behalten die beiden Backends lediglich den Event-Loop und die Readiness-Tabelle und führen keine eigene Dateisystem-Logik mehr.

## Kerneigenschaften

- Träge Initialisierung des Speicherpool: `FsPool` erstellt erst bei der ersten Dateioperation den einzigen Arbeitsthread; reine Netzwerkschleifen beanspruchen weder Disk-Threads noch Ring-Speicher.
- Drain-Hook: `FsPool` implementiert `hio_trait::AuxDrain` (neuexportiert von `hio_posix::aux`), die Ready-Schleife entleert fertige Einträge vor dem Einschlafen.
- Single-Cache-Line-Ring-Slots: Core und Worker-Thread übergaben Aufgaben über zwei 128-B-angeglichene Single-Producer/Single-Consumer-Ringe; `FsOp`, `SubJob` und `DoneJob` sind jeweils auf eine Cache-Line beschränkt.
- Abbruch-sichere Descriptoren: `BlockFile` teilt Deskriptoren über `Rc<OwnedFd>`; auch wenn sie später verworfen werden, bleiben In-Flight-Operationen am Deskriptor fixiert – erst der letzte Besitzer schließt ihn tatsächlich.
- Puffer verbleiben auf dem zugehörigen Core: Zerlegte Puffer werden von einem [hio_slab](https://docs.rs/hio_slab)-Guard beim Abschluss oder Abbruch wieder aufgebaut und freigegeben; verwaiste Lasten verbleiben neben ihrem Slot und werden stets auf dem Core dealloziert, der sie erzeugt hat.
- Einheitliche Datei-Kontrakte: `FsBlockHost` kapselt den Backend-Loop und den Diskpool; das `op`-Modul implementiert generisch open/read/write/sync/alloc/advise/stat, Verzeichnisoperationen, gestreute Lese-/Schreibzugriffe, Bytebereichs-Sperrungen und Link-Operationen.
- Append-Write-Semantik: Gestreute Schreibzugriffe über Append-Handles laufen über `writev`; `O_APPEND` wird auf XNU nicht durch `pwritev` verworfen, und der Offset-Parameter überschreibt keine vorhandenen Inhalte.
- Kapselung von Plattformunterschieden: Linux- und Darwin-Spezifika wie `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` verbleiben in den `cfg`-Branchen von `hio_posix`; dieses Paket ist ausschließlich für Scheduling und Descriptor-Lebenszyklus zuständig.

## Feature-Gates

| Feature | Mitaktivierung | Neue Funktionalität |
| ---------- | -------- | -------------------------------------------------------------- |
| Standard-Leer-Trait | keine | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Nicht-Unix-Ziele kompilieren kein einziges Modul; das Crate baut dennoch fehlerfrei, was workspace-weite Slice-Checks erleichtert.

## Dateistruktur

- `src/lib.rs`: Modulorganisation und Plattform-Gates.
- `src/pool.rs`: Lazy-Start-Diskpool, zwei SPSC-Ringe, Submit, Abbruch, Recycling und Worker-Thread.
- `src/file.rs`: `BlockFile`-Handle mit über Abbrüche hinweg geteilten Deskriptoren.
- `src/op/`: `FsBlockHost`, generische `FsDriver`/`FsExtDriver`-Operationen in `file.rs` / `dir.rs` sowie `impl_fsblock_file!`, `fs_driver_impl!` und `fs_ext_driver_impl!` in `macros.rs`.

## Verwendung und API

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimales Wake-Handle: Nach Abschluss einer Operation durch den Diskpool wird damit der zugehörige Event-Loop aufgeweckt.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Die Konstruktion startet den Worker-Thread; nachfolgende Dateioperationen werden einheitlich an die beiden SPSC-Ringe übergeben.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diskpool

`FsPool::start` startet den einzigen Arbeitsthread; `submit` und `submit_batch` geben `FsFuture` zurück – das Verwerfen der Future bricht die Operation ab. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` und `worker_qos` geben den Laufzeitstatus aus; `reclaim_idle` gibt freie Slots zurück.

### Dateideskriptoren

`BlockFile::from_owned_fd` kapselt einen Deskriptor; `cloned_fd` hält für jede In-Flight-Operation einen eigenen `Rc<OwnedFd>`; `detach_fd` löst den Deskriptor vor dem Schließen; `belongs_to` prüft, ob das Handle zum aktuellen Driver gehört.

### Driver-Operationen

`FsBlockHost` abstrahiert den Backend-Loop und den Disk-Pool; die generischen Funktionen `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` usw. in `hio_fsblock::op` reichen Anfragen an den Pool ein und geben vollständige `FsDriver`/`FsExtDriver`-Implementierungen zurück. `run_fd_blocking` lässt einen Closure mit gehaltenem `Rc<OwnedFd>` in einen Work-Thread eintreten, `file_target` validiert zuerst die Handle-Zugehörigkeit und holt anschließend den Deskriptor ab.

Operationen, die `()` oder `bool` zurückgeben, laufen über `run_blocking_unit_with` / `run_blocking_bool_with` (wobei `run_fd_blocking_unit` / `run_fd_blocking_bool` die entsprechenden Deskriptor-Versionen sind): Das Ergebnis wird zusammen mit dem abgeschlossenen Element zurückgegeben, sodass kein separater Ergebnis-Slot mehr zugewiesen wird.

Scatter/Gather-Lese- und Schreiboperationen zerlegen den Puffer direkt in die gepoolte Segmenttabelle. Das Layout der Segmenttabelle entspricht dem des Kernel-`iovec`; Vektoren, die den Zeileninhalt überschreiten, erzeugen keine intermediäre Slice-Tabelle mehr.

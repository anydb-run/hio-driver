# hio_fs

Die asynchrone Dateisystemebene von hio.

Mit einer einzigen Öffnung, einem Paar fixpunktbasierter Transfers und einem Satz freier Operationen deckt sie sämtliche Anforderungen des Storage-Engines an die Festplatte ab: geoffsetetes Lesen und Schreiben, drei Persistenzstufen, Speicherreservierung, Cache-Hinweise, Verzeichniserstellung, Umbenennung und Auflistung.

Die gesamte Schnittstelle enthält keine OS-konditionelle Kompilierung; derselbe Aufruf steuert sowohl die Speichersimulation als auch die kqueue-, io_uring- und IOCP-Backends.

Die Öffnungsoptionen werden an einen bestimmten Driver gebunden und liefern direkt eine `File` zurück. `File` implementiert die Trait für fixpunktbasierende Miete; generische Helper müssen keinen konkreten Driver-Typen benennen.

`DirectBufWriter` führt Scheiben beliebiger Länge zu ganzen Sektoren zusammen und schreibt sie in eine über eine nicht gepufferte Öffnung zugängliche Datei. `FileBufReader` und `FileBufWriter` leihen jeweils genau einen Block aus dem Pufferpool; pausiert ein Handle seine Nutzung, belegt es keinen Puffer mehr.

`send_file` löst nur einen Kerneltransfer aus, wenn Datei und Socket denselben Driver teilen; `send_file_fallback` stellt für Backends ohne sendfile einen gepoolten Durchleitungsmechanismus bereit.

Alle Pfadparameter besitzen jeweils ein eigenes, unabhängiges Lifecycle. Kurzlebige lokale Pfade können direkt an jede Operation übergeben werden, ohne dass die Driver-Leihe verlängert werden muss.

`std` ist standardmäßig aktiviert und bietet Komfort-Interfaces für `Path`/`OsString` sowie bidirektionale Konvertierung mit `std::io::Error`; bei Deaktivierung erfolgt der Build mit `no_std + alloc`, wobei Pfade über `PathArg` übergeben werden. `ext` schaltet erweitere Metadaten, Bereichs-Sperren, gestreute/gesammelte I/O und Link-Operationen frei, `watch` aktiviert `FileWatch`; beide erfordern `std`.

## Leistungsbewertung

${ ./bench.md }

## Kernmerkmale

- Driver als Kontext: `OpenOpt::new(driver)` merkt sich den Driver, `open` liefert direkt eine `File` zurück; `File` implementiert gleichzeitig `AsyncReadAtRent`, `AsyncWriteAtRent` und `AsDriverFile` – das geoffsetete Lesen verschiebt den Cursor nicht, und mehrere Leser können denselben Handle nutzen.
- Drei Synchronisationsstufen: `sync_data` schreibt nur die Daten, `sync_barrier` persistiert zusätzlich die Metadaten, `sync_all` erreicht das Gerät hinter dem Write-Cache (auf macOS entspricht das `F_FULLFSYNC`).
- Automatische Sektorverbindung: `DirectBufWriter` hält intern einen sektoralignierten Puffer; ist ein ganzer Sektor voll, wird er sofort geschrieben. Bei `flush` wird der letzte Block gemäß `FlushMode` aufgefüllt – entweder Nullzufüllung oder das Einlesen des ursprünglichen Sektors, um die hinteren Bytes zu erhalten. Auf dem Hot-Path erfolgt keine Heap-Allokierung.
- Poolsbasiertes Streaming-Read/Write: `FileBufReader` und `FileBufWriter` leihen Blöcke bedarfsgesteuert aus dem [BufPool](https://docs.rs/hio_buf) aus und geben sie unmittelbar nach der Entleerung zurück; inaktive Handles belegen keinen Speicher.
- Zero-Copy ohne gegenseitige Abhängigkeiten: `send_file` verlangt lediglich `SendFileDriver`, `AsDriverFile` und `AsDriverSock`, prüft zuerst, ob Datei und Socket aus demselben Driver stammen, und überlässt dem Backend die Auslösung von `sendfile`, `SPLICE` oder `TransmitFile`; dieses Paket hängt daher von keinem Netzwerkprotokollpaket ab.
- Lineares Ownership-Modell für Handles: `close` konsumiert das Handle und wartet, bis der Treiber es asynchron geschlossen hat; beim Destruieren wird das Handle über `file_drop` synchron im aufrufenden Thread freigegeben, ohne Allokationen und ohne Abhängigkeit von einem Executor.

## Dateistruktur

- `src/error.rs`: Die `Io`-, `InvalidSectorSize`- und `DriverMismatch`-Varianten von `FsError`, der `Result`-Aliastyp sowie die Konvertierung nach `std::io::Error`.
- `src/opt.rs`: Der `OpenOpt`-Kettenbuilder, der Lesen/Schreiben, Erstellen, exklusives Erstellen, Truncieren, Anhängen, Direkt-Schreiben, Caching-Verzicht und Berechtigungsbits abdeckt.
- `src/file.rs`: Öffnen, fixpunktbasierter Transfer, Füll-Lese- und Leer-Schreiboperationen, Synchronisation, Truncieren, Reservierung, Hinweise, Metadaten und Schließen von `File`.
- `src/op.rs`: Freie Funktionen zum Ganzer-Datei-Lesen/Schreiben und zur Verzeichnisverwaltung; sie empfangen Driver und Pfade.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` und `DEFAULT_MAX_INFLIGHT_COST`, begrenzt die In-Flight-Bytes nach I/O-Kategorie.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` und `FileBufWriter`, gemeinsame Schleifen für Unterbrechungswiederholung und Pufferung.
- `src/ext.rs`: Erweiterte Operationen unter der `ext`-Feature, einschließlich Zeitstempel, Inode, Bereichs-Sperren, harte Links und symbolische Links.
- `src/watch.rs`: `FileWatch` unter der `watch`-Feature, das die Verzeichnisüberwachung auf einen einzelnen Dateinamen einschränkt.
- `src/send_file.rs`: `send_file` und `send_file_fallback`.
- `examples/fs_direct.rs`: Eine vollständige Demonstration, die nicht gepufferte Schreibungen ungerader Fragmente durchführt und sie anschließend über einen gepoolten Leser einliest und verifiziert.

## Verwendung und Schnittstelle

Das folgende vollständig ausführbare Beispiel entspricht `examples/fs_direct.rs`:

```rust
//! Schreibt Bruchstücke mit ungerader Länge über einen sektoralignierten Schreiber in eine nicht gepufferte Datei und liest sie anschließend über den poolsbasierten Leser zurück.
//!
//! Der simulierte Backend speichert das gesamte Beispiel im Speicher, sodass es in jeder Umgebung ausführbar ist, ohne echte Deskriptoren zu benötigen. Jedes Future wird
//! über die kleine Schleife unten angetrieben – kein Executor-Crate erforderlich.

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// Größen der an den Schreiber übergebenen Bruchstücke, keines davon sektoraligniert.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Verzeichnis, in das das Beispiel schreibt.
const DIR: &str = "/demo";

/// Pollt `fut` zwischen den Schleifenschritten und treibt es bis zum Abschluss an.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // Bevor das Backend Support deklariert, lehnt das simulierte Backend nicht gepufferte Öffnungen ab.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Bruchstücke beliebiger Länge, die gestreamt zu ganzen Sektoren zusammengesetzt werden.
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // Das Null-Filling des letzten Sektors auf die logische Länge zurückschneiden.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // In einem einzigen Poolblock-Read zurücklesen – genau diese Bytes.
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## Schnittstelle

### Öffnen

Jede Methode von `OpenOpt` konsumiert und gibt den Builder zurück; `open` leiht den Builder aus, um die Öffnung abzuschließen. `direct(true)` verlangt, dass das Backend native nicht gepufferte Übertragung aktiviert; kann das Gerät die Anforderung nicht erfüllen, schlägt die Öffnung sofort fehl, anstatt leise auf den Page-Cache zurückzufallen – der Degradationszweig des Aufrufenden ist somit stets erreichbar.

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt` gibt den zugrundeliegenden `hio_trait::OpenOpt` aus, `driver` gibt den gebundenen Treiber aus.

### Fixpunktbasierter Transfer und Speicher-Verwaltung

`File::read_at` und `write_at` initiieren jeweils einen einzigen Transfer und geben die tatsächliche Byte-Anzahl sowie den Puffer zurück. `read_exact_at` und `write_all_at` loopen intern und übergeben in jeder Iteration nur den noch unverarbeiteten Abschnitt an eine Ansicht desselben Puffers, ohne dabei Bytes zu kopieren. `readv_at` und `writev_at` erfordern, dass der Treiber `FsExtDriver` implementiert, akzeptieren gestreute/gesammelte Puffer und werden per `&self` aufgerufen; `read_to_end(off, prealloc_max)` liest ab der angegebenen Verschiebung bis zum Dateiende.

`sync_data`, `sync_barrier` und `sync_all` entsprechen drei Persistenzstufen; `set_len` kürzt oder erweitert die Datei, `allocate` reserviert Speicherplatz, ohne die Datei zu verlängern, `advise` gibt Hinweise auf das Zugriffsmuster, `stat` liest Metadaten, und `close` konsumiert das Handle und wartet auf dessen Freigabe; beim Destruieren wird das Handle über `file_drop` synchron zurückgegeben, und keiner der beiden Pfade verursacht Deskriptor-Leaks.

`File::open` öffnet schreibgeschützt, `File::create` öffnet zum Schreiben und trunciert, `File::from_raw` übernimmt einen vom Backend bereits geöffneten Handle.

### I/O-Planung

`IoSched` begrenzt die In-Flight-Bytes nach `IoClass` und `IoOpKind`; Anfragen, die das Budget überschreiten, werden zunächst suspendiert, bis abgeschlossene I/O-Operationen ihre Quoten zurückgeben, woraufhin sie freigegeben werden.

- `new(max_inflight_cost)` und `with_default` erstellen den Scheduler; `DEFAULT_MAX_INFLIGHT_COST` beträgt 4 MiB.
- `acquire` liefert `IoPermitFut` zurück; nach Erhalt von `IoPermit` kann die Operation initiiert werden.
- `read_at`, `write_at`, `readv_at` und `writev_at` führen im Rahmen der Zulassung die entsprechenden festen Übertragungen aus. Alle vier akzeptieren ausschließlich `&File<D>`; Lese- und Schreibvorgänge mit unterschiedlichen Offsets auf demselben Handle können parallel ausgeführt werden. `readv_at` und `writev_at` erfordern zudem `FsExtDriver`.
- `set_share`, `share` und `set_class_cfg` passen den Anteil und die Kostenparameter der jeweiligen I/O-Kategorien an.

### Erweiterte Operationen

Nach Aktivierung von `ext` stellt `hio_fs::ext` `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` und `unsafe fn from_raw` bereit. Bereichs-Sperren und Link-Operationen erfordern `FsExtDriver`.

Nach Aktivierung von `watch` akzeptiert `FileWatch::open` Treiber, Pfad und `WatchFilter`; `next` schreibt Verzeichnisereignisse in das vom Aufrufer bereitgestellte `Vec<DirEvent>`; `close` gibt die Überwachung frei.

### Sektorschreibung

`DirectBufWriter::new` verwendet 4-KB-Sektoren; `with_sector` akzeptiert jede Zweierpotenz ab 4 KB; unzulässige Werte liefern `FsError::InvalidSectorSize`.

`write` akzeptiert Scheiben beliebiger Länge; ist ein ganzer Sektor voll, wird er sofort geschrieben. `flush` füllt den letzten Block auf, danach kann weiterhin geschrieben werden; `close` füllt auf, trunciert bei Bedarf auf die geschriebene Länge und schließt. Bei einem Schreibfehler bleibt der Sektor intern zwischengespeichert – der nächste Aufruf von `write` oder `flush` versucht ihn erneut, der Aufrufende muss nichts neu einreichen.

`flush_mode` bestimmt die Auffüllweise: `FlushMode::ZeroPad` führt nur eine Nullzufüllung durch, `FlushMode::ReadModifyWrite` liest zuerst den ursprünglichen Sektor ein, um die hinter dem logischen Ende vorhandenen Bytes zu erhalten. `sync_on_flush` stellt sicher, dass jede Schreiboperation das Geräte-Write-Cache erreicht. `exact_len` setzt die Dateilänge auf die logische Schreiblänge und wirkt nur bei Nullzufüllung – Read-Modify-Write dient ohnehin dem Erhalt des Sektorendes.

### Gepooltes Streaming

`FileBufReader::new` verwendet 64-KB-Blöcke, `with_class` legt die `SizeClass` fest. `fill_buf` stellt das aktuelle Fenster zur Verfügung, `consume` gibt den verbrauchten Präfix zurück, `read` und `read_exact` kopieren direkt in die Slice des Aufrufers. Ein vollständig gelesenes Fenster gibt den Puffer sofort zurück; `release_idle` gibt auch noch nicht vollständig gelesene Fenster an den Pufferpool zurück und stellt die Dateiverschiebung auf die ungelesenen Bytes zurück, sodass der nächste Lesevorgang sie erneut abruft.

`FileBufWriter::new` und `with_class` funktionieren identisch. `write_all` puffert Bytes in Poolblöcken und gibt sie bei Volllstand weiter; `flush` gibt die verbleibenden Bytes aus und rendert den Puffer zurück. Kurze Lesungen werden ab der unterbrochenen Position fortgesetzt; `Interrupted` wird intern wiederversucht – Pufferblöcke werden nicht erneut geliehen.

Gepufferte Dateien bitte mit `DirectBufWriter` verwenden: Ein gepoolter Schreiber kann bei `flush` eine Länge unter einem Sektor ausgeben.

### Zero-Copy-Dateiübertragung

`send_file` akzeptiert `AsDriverFile` und `AsDriverSock`, prüft, dass beide denselben Driver teilen, und löst in einer Schleife Kerneltransfers aus, bis die angeforderte Länge übertragen ist oder das Dateiende erreicht wird; der Rückgabewert ist die tatsächlich übertragene Byteanzahl.

`send_file_fallback` richtet sich an Übertragungen mit lediglich `AsyncWriteRent`: Es leihen 64-KB-Blöcke aus dem Pufferpool, schreiben sie nach dem Einlesen aus und geben den Block nach jeder Weitergabe zurück. Die beschreibbare Range jeder Lesung wird auf das angeforderte Intervum eingeschränkt; der Driver liest nicht jenseits desselben.

### Freie Operationen

`read` liest die gesamte Datei ein, `write` überschreibt die gesamte Datei, `metadata` liest die Pfade-Metadaten; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` und `read_dir` entsprechen den gleichnamigen Verzeichnisoperationen, `list_file_li` liefert nur die Namen der regulären Dateien im Verzeichnis.

## Details zur Leistungsbewertung

${ ./bench/detail.md }

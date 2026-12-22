# hio_linux_sys

Die Linux-spezifische System-Primitive-Basis der hio-Laufzeitumgebung, gemeinsam genutzt von einem `io_uring`-Kompletions-Backend und einem `epoll`-Bereitschafts-Backend: Topologie-Erkennung, Monotone Uhr, Kernel-TLS, Batch-Verzeichnis-Scan, Prozess-Ableitung, anonymer Shared Memory, Signal-Engine sowie datei- und prozessorientiertes Monitoring auf Basis von `inotify` und `pidfd`.

Die beiden Linux-Backends unterscheiden sich in ihren Abarbeitungsmechanismen, die darunterliegenden Systemaufrufe sind jedoch nahezu identisch. Diese Primitives werden an zentraler Stelle gebündelt; die Backends behalten nur den Event-Loop und die Vertragssicherung, Kernel-Unterschiede werden durch `cfg` und Feature-Gates ausgedrückt.

## Kernmerkmale

- Topologie in einem Durchlauf: `probe_cpu_li` liest ausschließlich die vom Kernel gemeldeten Affinitätsmasken und sysfs-Eigenschaften; Container-Cpuset- und `taskset`-Beschränkungen greifen naturgemäß. Große/klere Kerne, NUMA-Knoten und SMT-Gleichkerngruppen werden gemeinsam geparst; `LinuxTopo` und `LinuxClock` implementieren `Topology` und `Clock` direkt.
- Affinität und Uhr entkoppelt: `pin_current` setzt Affinitätsmaske und Speicherstrategie, `confine_current` beschränkt den Thread auf eine CPU-Gruppe mit Beibehaltung der Scheduling-Varianz, `pin_verify` prüft, ob der aktuelle Thread ausschließlich an die Ziel-CPUen gebunden ist, `mono_now_ns` liest `CLOCK_MONOTONIC` in Nanosekunden.
- Kernel-TLS spiegelt das Kernel-ABI 1:1: `TlsCryptoInfo` sowie die drei Strukturtypen für Aufzeichnungsschlüssel werden gemäß `linux/tls.h` Byte-für-Byte layoutiert; Größe, Ausrichtung und Versatz werden durch Assertions zur Kompilierzeit überprüft, Schlüsselbytes werden beim Destruktorenaufruf per volatile-Schreibzugriff auf null gesetzt. `probe_kernel_tls` zwischenspeichert das Erkennungsergebnis einmalig pro Prozess; `install_ktls_stream` lehnt nicht-streamingfähige Handles ab und leitet anschließend an `install_ktls_key` weiter – bei Erfolg werden `TLS_TX_ZEROCOPY` (Kernel-Flag `TLS_TX_ZEROCOPY_RO`, ab 5.19) und `TLS_RX_EXPECT_NO_PAD` (ab 6.0) bestmöglich aktiviert; eine Ablehnung durch ältere Kernels beeinträchtigt die Installation nicht.
- Prozessweite Signal-Engine: Der `sigaction`-Handler inkrementiert lediglich den lock-freien Generationszähler und schreibt in den registrierten Wake-Descriptor; `LinuxSignalState` latched die Zustellung je Generation auf ein Pending-Bit; das Installieren (`0 -> 1`) und das Wiederherstellen (`1 -> 0`) teilen sich eine gemeinsame Prozess-Handling-Instanz.
- Einmaliger Verzeichnis-Scan: `read_dir_bulk` ruft in einer Schleife `getdents64` auf einem einzigen Verzeichnis-Handle auf. Die Metadaten jedes Eintrags werden über `statx` am selben Handle ergänzt; ältere Kernels fallen auf `fstatat` zurück. Der Stapelpuffer wird pro Thread wiederverwendet und erst bei der ersten Verwendung allokiert und mit Null gefüllt. `volume_info` ermittelt freien Speicherplatz und Groß-/Kleinschreibung anhand von `statfs` und `FS_IOC_GETFLAGS`.
- Race-freie Prozessableitung: Pfadsuche, Umgebungsmerge, Parameterkodierung, Validierung ererbter Descriptoren und die Verdrahtung der Standardströme erfolgen vor dem `fork`; der Kindprozess verwendet ausschließlich asynchron signalsychoere Systemaufrufe, ein `execve`-Fehler wird über einen close-on-exec-Fehler-Channel zurückgemeldet und der Kindprozess wird geerbt (reaped).
- Versiegelter anonymer Shared Memory: `shm_create` alloziert per `memfd_create` und versiegelt mit `F_SEAL_SHRINK`, wodurch Namenskonflikte unter `/dev/shm` und Resten nach Abstürzen vermieden werden; `shm_from_raw` prüft vor der Übernahme der Ownership die Gültigkeit des Descriptors.
- Einzel-Deskriptor-Überwachung: `LinuxDirWatch` hält lediglich einen nicht blockierenden `inotify`-Deskriptor und eine Kernel-Watch-Kennung, Ereignisnamen werden als rohe Bytes geparst; `open_pidfd` und `reap_pidfd` warten mittels `pidfd` auf das Beenden von Kindprozessen, ältere Kerne fallen auf `waitpid` zurück. Mehrere Warteinstellungen auf demselben Handle werden jeweils separat registriert, die Aufhebung widerruft nur die betreffende Registrierung; ist die Übergabe der Poll-Führerschaft nicht abgeschlossen, wird sie anhand des Registrierungstokens an den nächsten lebenden Wartenden übergeben.

## Feature-Gates

| Feature-Name | Mitaktivierung | Neu eingeführte Funktionen |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Standardmäßig ohne Features | Keine | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) und `topo`-Modul (Topologie, CPU-Bindung, `parse_cpu_list`, monotone Uhr) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls` | Keine | `ktls`-Modul: `SOL_TLS`, `TCP_ULP`, `TLS_*`-Konstanten, Strukturen für Aufzeichnungsschlüssel, `probe_kernel_tls`, `install_ktls_stream` und `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm` | `hio_posix/shm` | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal` | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` sowie erneut exportierte Konstante `POSIX_SUPPORTED` |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Für Nicht-Linux-Zielplattformen wird kein Modul kompiliert; das Crate lässt sich dennoch fehlerfrei erstellen, was plattformübergreifende Teilprüfungen im gesamten Workspace ermöglicht.

## Dateistruktur

- `src/lib.rs`: Modulorganisation und Feature-Gates.
- `src/topo.rs`: Affinitätsmasken, Auswertung von sysfs-Informationen zu großen und kleinen Kernen sowie NUMA, CPU-Bindung, einmaliger `parse_cpu_list` ohne Heap-Zuweisungen, aktuelle CPU, `LinuxTopo`, `LinuxClock` und `mono_now_ns`.
- `src/eventfd.rs`: Erzeugung und Drain des Wake-Counters, der von beiden Linux-Backends geteilt wird.
- `src/volume.rs`: Volume-Block-Geometrie und Case-Folding-Erkennung, geteilt zwischen Batch-Verzeichnis-Scan und Mount-Snapshots.
- `src/ktls.rs`: Kernel-TLS-Konstanten, Strukturen für Aufzeichnungsschlüssel, `probe_kernel_tls`, `install_ktls_stream` und `install_ktls_key` (Feature `ktls`).
- `src/signal.rs`: `sigaction`-Handler, Wake-Descriptor-Slots, prozessweite Registry und Signal-Handles (`signal`-Feature).
- `src/fs_bulk.rs`: `getdents64`-Batch-Scan und `statx`-Metadaten (`fs`-Feature).
- `src/proc.rs`: race-freie `fork`/`execve`-Ableitung, Descriptor-Whitelist und Signal-Zustellung (`proc`-Feature).
- `src/shm.rs`: Zuweisung, Import und Mapping von `memfd`-versiegeltem Shared Memory (`shm`-Feature).
- `src/watch.rs`: `inotify`-Verzeichnisüberwachung, `pidfd`-Warten auf Prozessbeendigung und Poll-Maske für rohe Dateideskriptoren (Feature `watch`); `drive_dir_watch`, `wait_proc_exit` und `wait_raw_fd` bündeln die letzten verbleibenden Unterschiede im Warteablauf der beiden Linux-Backends.
- `src/mount.rs`: Snapshot von `/proc/self/mountinfo`, sortierte Differenzbildung sowie Mount-Überwachung über `LinuxMountWatch` (Feature `watch`).

## Verwendung und Schnittstellen

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Liefert ausschließlich logische Kerne, die durch die Kernel-Affinitätsmaske erlaubt sind; Container-Cpuset und taskset greifen naturgemäß.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Bindet den aktuellen Thread und validiert per Rücklese.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotone Nanosekunden-Uhr, Ursprung beliebig, ausschließlich mit Lesewerten derselben Uhr vergleichbar.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologie und Uhr

`probe_cpu_li` liefert die erlaubten logischen Kerne; `LinuxTopo` und `LinuxClock` implementieren `Topology` bzw. `Clock`. `pin_current` bindet den Thread, `confine_current` beschränkt ihn auf eine Kerngruppe mit Beibehaltung der Scheduling-Varianz, `pin_verify` validiert per Rücklese.

### Kernel-TLS

`TlsCryptoInfo` sowie die Aufzeichnungsschlüssel für Senden und Empfangen werden gemäß `linux/tls.h` layoutiert; `probe_kernel_tls` zwischenspeichert das Erkennungsergebnis einmalig, `install_ktls_stream` prüft zunächst das Streaming-Handle, bevor `install_ktls_key` den Schlüssel am Socket installiert.

### Verzeichnis- und Prozess-Beobachtung

`LinuxDirWatch::open` legt die `inotify`-Überwachung an, `drain_event_li` parst Ereignisse als rohe Bytes; `open_pidfd` und `reap_pidfd` warten auf das Beenden von Kindprozessen, ältere Kerne fallen auf `waitpid` zurück. Ein Handle, das gerade den gemeinsam genutzten Deskriptor pollt, erhält beim Schließen eine Aufweckung und gibt den geschlossenen Status zurück; das Löschen der Kernel-Überwachung erfolgt vor jedem Aufweck-Callback, das Neueröffnen der Überwachung für denselben Pfad innerhalb des Callbacks bleibt wirksam.

### Shared Memory

`shm_create` alloziert per `memfd_create` und versiegelt mit `F_SEAL_SHRINK`; `shm_from_raw` validiert die Gültigkeit des Descriptors vor der Übernahme.

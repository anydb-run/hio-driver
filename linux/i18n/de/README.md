# hio_linux

Linux-Backend des hio-Runtimes, das sowohl einen komplettionsbasierten `io_uring`-Event-Loop als auch einen readinessbasierten `epoll`-Event-Loop bereitstellt und dem Single-Core-Executions-Loop Topologie-Erkennung, threadübergreifende Wecksignale, feste Dateislots, TCP, Kernel-TLS, UDP-Batch-Verarbeitung und Segmentaggregation, Unix-Domain-Sockets sowie asynchrone Dateiprimitive zur Verfügung stellt.

Ein Release wählt den Backend automatisch anhand der Laufzeitumgebung: neue Kernels nutzen `io_uring`, ältere Kernels oder eingeschränkte Container fallen auf `epoll` zurück. Beide Loops teilen dieselben öffentlichen Typen; `LinuxDriver` und die einzelnen Handles sind kompilierzeitbasierte Backend-Enumerations – die Protokollebene muss die konkrete Implementierung nicht kennen.

Kompletionsbasierte Kernelanfragen halten Puffer und Descriptor-Zustand bis zur Rückkehr fest; normale System-Threads gehören keinem Ring an. `hio_linux` pinnt Ring-Instanzen, in-flight-Slots und Pufferpools an einen einzelnen Worker-Core und teilt nur den Weck-Handle `LinuxWake` threadübergreifend; Wecksignale gehen bevorzugt über ein gemeinsames atomares Wake-Flag, Worker-Cores desselben Prozesses können Completion-Events direkt über den Message-Ring einreichen.

## Kernmerkmale

- Automatische Anpassung an beide Backends: `LinuxBackend` unterscheidet zwischen Auto, erzwungenem `io_uring` und erzwungenem `epoll`; im Auto-Modus wird das Erkennungsergebnis in einen prozessebenen dreiwertigen Cache (unbekannt, verfügbar, nicht verfügbar) geschrieben. Bei Unbekannt wird zuerst `io_uring_disabled` geprüft, dann tatsächlich ein Ring aufgebaut – Erfolg wird als verfügbar, Capability-Ablehnung als nicht verfügbar eingetragen; bei Verfügbarkeit wird direkt ein Ring aufgebaut, wird er zur Laufzeit deaktiviert, wird nicht verfügbar eingetragen; bei Nichtverfügbarkeit wird direkt `epoll` verwendet. Transiente Ressourcenknappheit führt nur zum Fallback, der Cache wird nicht geändert.
- Fallback bei Fehler: Liefert `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` oder `EINVAL`, wird dies als dauerhaft nicht verfügbar markiert und auf `epoll` umgeschaltet; bei `io_uring_disabled=2` wird nicht erkannt. Alle anderen Fehler abgesehen von transienter Knappheit werden unverändert weitergereicht und nicht gecacht.
- Handles melden sofort Fehler über Backends hinweg: Ein `epoll`-Loop-Socket oder -Datei an den `io_uring`-Driver zu übergeben liefert `InvalidInput`, ohne den dem anderen Loop gehörenden Descriptor anzufassen.
- Kernel-Schnittstelle ohne zusätzliche Abstraktionsschicht: Submit-Queue-Einträge, Completion-Queue-Einträge und gemeinsame Ring-Header werden gemäß Kernel-ABI bytegenau abgebildet, per Compile-Time-Größen- und Offset-Assertionen validiert – ohne Drittanbieter-Wrapperbibliotheken.
- Progressives Feature-Verhandeln: Die Ring-Initialisierung stützt `EINVAL`-Flags je nach Kernelversion ab; Opcode-Erkennung und Ring-Deskriptor-Registrierung werden bestmöglich aktiviert und auf den generischen Pfad zurückgefallen, wenn die Funktion fehlt.
- Hybrides interkern-Wecken: `LinuxWake` hält das Wach-Flag, `eventfd` und den Zielring-Deskriptor; ist der Zielkern nicht im Sleep-Modus, wird kein Systemcall ausgelöst; zwischen Worker-Kernen wird bevorzugt über `IORING_OP_MSG_RING` ohne Handle zugestellt, gewöhnliche Threads fallen auf `eventfd` zurück.
- Asynchrone Abbrechung und Waisen-Recycling: `OpFuture` übergibt bei Verwerfung im in-Transit-Zustand das Puffer-Ownership an den Slot-Kontext und stellt eine asynchrone Abbrechung in die Warteschlange; erst nach der verzögerten Kernel-Rückgabe werden Puffer, Puffering-Blöcke oder neu empfangene Deskriptoren freigegeben.
- Einzelsubmit mit Wartezeit: Wake-up-Polling und gestufte Übermittlung gelangen über denselben `submit_and_wait(1, ...)`-Aufruf in den Kernel; die Warteiterung verursacht keinen zusätzlichen Systemaufruf mehr für die Übermittlung.
- Wiederverwendung von Zwischenspeichern: Kurzpfad-Öffnung und kleine Scatter-Gather-Operationen teilen sich den `ScratchPool` innerhalb des Treibers; Puffer und `iovec`-Tabellen werden über Runden hinweg wiederverwendet und bei Inaktivität nach dem Retention-Limit gedrosselt freigegeben.
- Einzelner Slot-Lookup: Abschlussereignisse nutzen einen einzigen `get_checked_mut`-Aufruf, um die Generation zu validieren und zugleich den Slot zu beziehen; bereits freigegebene oder abgelaufene Abschlüsse werden direkt verworfen, ohne erneute Tabellensuche.
- Synchrones Destruieren: `LinuxFile` und `LinuxSock` teilen einen Single-Core-`Rc<OwnedFd>`; in-flight-Operationen halten jeweils einen Klon. `Drop` gibt über den Standard-`file_drop` / `sock_drop` im aufrufenden Thread abbruch-sicher frei, ohne Tasks einzureihen.
- Konditionale Idle-Reklamation: `has_dirty_reclaim` wird nur auf true gesetzt, wenn der Slab wiederfreie Seiten enthält, ein Reklamationshook registriert wurde oder der Staging-Puffer das Retention-Limit überschreitet; die Busy-Wait-Schleife kann dadurch unendlich blockieren, ohne zu spinnen.
- Orthogonale Feature-Slices: `uring`, `poll` sowie `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` werden jeweils eigenständig per Feature-Flag kompiliert; nicht-Linux-Ziele werden als leere Libraries kompiliert, damit das übergeordnete Workspace-Setup Cross-Platform-Checks abschließen kann.
- Hardware- und Umgebungserkennung: Die gemeinsame Topologieerkennung liest in einem einzigen Durchlauf die `cpu_capacity` jeder zulässigen CPU; der Snapshot liefert direkt die endgültige Perf/Eff-Klassifizierung (die `/sys/devices/cpu_atom/cpus`-Liste sowie die Extremwerte von `cpu_capacity`; fehlt beides, wird Perf angenommen). Das `tune`-Modul prüft die CPU-Quote entlang der Vorfahrenkette von cgroup v2 `cpu.max` (bzw. bei v1 unter `cpu,cpuacct`-Mounts über `cpu.cfs_quota_us`) und erkennt den Energiesparmodus anhand der ACPI-Plattformstufen oder des Batteriestatus. `ProfileEnv` wird vom Laufzeit-Builder von `hio` zusammengesetzt und enthält nur die grundlegende Seitengröße sowie Voreinstellungen; Quoten, Energiesparmodus und Topologie-Snapshot werden bei der Ableitung von `HardwareProfile` umgerechnet. `probe_eff_cpu_li` liefert innerhalb derselben Erkennung eine Liste energieeffizienter Kerne; `confine_eff_cpu` beschränkt blockierende Worker auf diese Menge. `bind_local_numa` setzt `MPOL_PREFERRED` für den NUMA-Knoten des ersten zulässigen Kerns; Aufrufer, die bereits eine Topologie besitzen, verwenden stattdessen `bind_local_numa_node`, um den Knoten direkt anzugeben. Fehlt die Kernelunterstützung, reichen die Berechtigungen nicht aus oder der Knoten ist ungültig, wird `false` zurückgegeben, ohne einen Fehler auszulösen.
- Geteilte Linux-Primitiven: Topologie, Uhrzeit, Signal-Engine, batchweise Verzeichnis-Scans, Prozessableitung, Shared Memory, Dateiwächter und Kernel-TLS werden zentral in [hio_linux_sys](https://docs.rs/hio_linux_sys) implementiert; diese Crate beschränkt sich auf Vertragsbindung und Re-Export.

## Feature-Gates

- Standardmerkmale (`uring`, `poll`): Beide Backends wählbar
- `uring` (aktiviert zugleich `hio_uring`): `io_uring`-Vervollständigungszyklus sowie die Konstanten für Rohring-Operationen von `hio_uring`
- `poll` (aktiviert zugleich `hio_epoll`): `epoll`-Bereitschaftszyklus
- `net` (aktiviert zugleich `hio_posix/net` und beide `net`-Backends): Von beiden Backends gemeinsam genutzte `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`; die Tabelle für feste Dateideskriptor-Slots von `io_uring`
- `tcp` (aktiviert zugleich `net`, `hio_posix/tcp` und beide `tcp`-Backends): `TcpDriver`; von `io_uring` verwalteter Pufferring für den Empfang (einschließlich Nachfüllen bei `ENOBUFS`) sowie `SEND_ZC`; `epoll`-gesteuerte Sende-/Empfangssteuerung
- `ktls` (aktiviert zugleich `hio_linux_sys/ktls`): Schlüsselinstallation über `SOL_TLS` / `TCP_ULP`; bei gleichzeitiger Aktivierung von `tcp` implementiert `LinuxSock` `AsKtlsFd`. Nach Aktivierung dieses Merkmals meldet `ktls_supported` das Erkennungsergebnis; `install_ktls` installiert über `install_ktls_stream` die Sende- und Empfangsschlüssel
- `udp` (aktiviert zugleich `net`, `hio_posix/udp` und beide `udp`-Backends): `UdpDriver`, Stapel-Sende- und Empfangsvorgänge, `set_ttl` / `dont_frag_ok` sowie der nicht blockierende Schnellpfad für Bursts; `io_uring` bietet zusätzlich GSO/GRO-Segmentierung und -Zusammenführung
- `uds` (aktiviert zugleich `net`, `hio_posix/uds` und beide `uds`-Backends): Implementierung von `UdsDriver`; asynchrone Verbindungsaufbau- und Kommunikationsroutinen für `AF_UNIX`-Pfade und abstrakte Sockets
- `fs` (aktiviert zugleich `hio_posix/fs`, `hio_linux_sys/fs` und beide `fs`-Backends): `LinuxFile`, punktgenaues Lesen und Schreiben über `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, Vorallokation und Verzeichnisverwaltung
- `signal` (aktiviert zugleich `hio_posix/signal`, `hio_linux_sys/signal` und beide `signal`-Backends): `SignalDriver` und `LinuxSignal`; beide Backends teilen sich den `sigaction`-Handler sowie die Slots für Wakeup-Deskriptoren
- `shm` (aktiviert zugleich `hio_linux_sys/shm` und beide `shm`-Backends): `ShmDriver` und `LinuxShm`
- `proc` (aktiviert zugleich `hio_linux_sys/proc` und beide `proc`-Backends): `ProcSpawnDriver`, `proc_spawn` und `proc_kill`
- `tty` (aktiviert zugleich `hio_posix/tty` und beide `tty`-Backends): `TtyDriver` und `PosixRawGuard`
- `watch` (aktiviert zugleich `hio_linux_sys/watch` und beide `watch`-Backends): `WatchDriver`, Verzeichnisüberwachung, Warten auf Prozessende, Warten auf rohe Deskriptoren sowie `LinuxMountWatch` / `LinuxMountWatchHandle`

Mindestens eines von `uring` oder `poll` ist erforderlich, andernfalls schlägt die Linux-Zielkompilierung fehl. Bei gleichzeitig aktiviertem `fs` und `tcp` implementiert `LinuxDriver` zusätzlich `SendFileDriver`: `io_uring` nutzt Pipe-Pool-`splice`, `epoll` nutzt `sendfile`.

## Dateistruktur

Diese Crate hält nur die Backend-Auswahl und die portable Handle-Ebene; die Implementierungen beider Event-Loops befinden sich in den jeweiligen Backend-Crates.

- `src/lib.rs`: Modulorganisation, Feature-Gates und öffentliche Exporte an der Crate-Wurzel.
- `src/tune.rs`: P/E-Core-Typen und Effizienz-Core-Liste, cgroup-CPU-Quota, Low-Power-Status und NUMA-Local-Binding-Erkennung.
- `src/select/mod.rs`: Auswahl von `LinuxBackend`, einmalige Erkennung sowie Weiterleitung der Verträge von `LinuxDriver` / `LinuxWake` / `LinuxPlatform` an die jeweiligen Handle-Enums; deklarative Makros wie `forward!`, `forward_pair!`, `forward_async_triple!` generieren je nach Variante Weiterleitungsimplementierungen.
- `src/select/cache.rs`: Prozessweites dreiwertiges Caching der `io_uring`-Verfügbarkeit (unbekannt, verfügbar, nicht verfügbar); alle Worker-Kerne teilen sich das Ergebnis derselben Erkennung.
- `src/select/fut.rs`: Direkte Weiterleitung von Futures an die Backends ohne zusätzliche Coroutine-Ebene; dadurch werden ein weiterer Polling-Durchlauf und eine redundante Zustandsmaschine vermieden.
- `src/select/net.rs`: Von beiden Backends gemeinsam genutzte `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` sowie die `AsKtlsFd`-Schlüsselinstallation in `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Forwarden der jeweiligen Driver-Verträge an `io_uring` oder `epoll` gemäß aktuellem Backend.
- Topologie, Uhr, Signal-Engine, Stapelverzeichnis-Scan, Prozessableitung, gemeinsamer Speicher, Dateiüberwachung und Kernel-TLS werden von hio_linux_sys implementiert; die Crate-Wurzel exportiert lediglich `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` sowie die kTLS-Schnittstelle neu.
- Die `io_uring`-Kompletions-Implementierung (Kernel-ABI, Ringe, Abbruch, Wecksignale, Sockets, Pufferringe und Dateiprimitiven) befindet sich in [hio_uring](https://docs.rs/hio_uring).
- Die `epoll`-Readiness-Implementierung befindet sich in [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: Demo für threadübergreifendes Wecken, asynchronen No-Op und Timeout-basierte Puffer-Rückgabe.

## Nutzung und Schnittstellen

Das folgende vollständig lauffähige Beispiel entspricht `examples/wake_cancel.rs`:

```rust
//! Gemischtes Wecken, asynchrone No-Ops und Timeout-basierter Puffer-Rücklauf auf einem einzelnen Linux-Event-Loop.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// io_uring-Schleife.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Demo-Ausführung.
  pub fn run() -> io::Result<()> {
    // Rohe No-Ops und Timeout-Slots existieren nur im Kompletions-Backend.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Normale System-Threads halten keinen Ring und können daher nur die Event-Zählung erhöhen.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asynchrone No-Ops werden über denselben Loop abgeschlossen.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timeouts halten Puffer am Leben und geben sie beim Ablauf unverändert zurück.
    let mut timeout = pin!(uring(&driver).timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Backend-Auswahl

- `LinuxBackend::Auto` erkennt standardmäßig automatisch: Die Umgebungsvariable `HIO_LINUX_BACKEND` hat Vorrang, danach wird `/proc/sys/kernel/io_uring_disabled` gelesen, zuletzt wird einmalig ein echtes `io_uring_setup` zur Validierung ausgeführt; erfolgreich erstellte Ringe werden direkt produktiv verwendet, es wird kein zusätzlicher Erkennungsring angelegt.
- `HIO_LINUX_BACKEND` akzeptiert `auto`, `uring`, `io_uring`, `epoll` und `poll`; andere Werte liefern `InvalidInput`.
- `LinuxDriver::with_backend` erzwingt das Backend explizit; ein nicht kompiliertes Backend liefert `Unsupported`.
- `LinuxDriver::backend` gibt das tatsächlich verwendete `IoUring` oder `Epoll` zurück.
- `LinuxPlatform::new_driver` ist äquivalent zu `LinuxDriver::new` und verwendet den Auto-Modus.

### Basis-Treiber und interkern-Wecken

- `LinuxPlatform` implementiert `Platform` und erstellt über `new_driver` ein an den aktuellen Thread gebundenes `Rc<LinuxDriver>` sowie ein threadübergreifend übertragbares `LinuxWake`.
- `LinuxDriver` implementiert `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) und stellt `cfg`, `live_slot_cnt`, `as_uring` sowie `as_epoll` bereit. Abschlussmethoden und Ring-Beobachtungsmethoden (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) gehören zur konkreten Schleife und werden nach Erhalt eines `UringDriver` über `as_uring()` aufgerufen.
- `LinuxWake` implementiert `RemoteWake`; `wake` ist für normale Threads gedacht, `wake_from_core` nutzt bevorzugt eine direkte Message-Ring-Delivery, wenn der aufrufende Thread den Driver hält und beide Enden `io_uring` sind, andernfalls fällt es auf `eventfd` zurück.

### Topologieerkennung und Uhr

- `LinuxTopo` implementiert `Topology`, liest System-CPU, NUMA-Knoten, Hyperthreading-Gruppen und cpuset/cgroup-Beschränkungen aus und bietet Kern-Affinitätsbindung.
- `LinuxClock` implementiert `Clock`; `mono_now_ns` liefert einen monotonen Nanosekunden-Zeitstempel zurück.
- `platform::IS_NATIVE` gibt an, ob der aktuelle Build für die Linux-Plattform bestimmt ist.

### Generische Sockets und fixierte Dateitabelle

Erfordert das Aktivieren des `net`-Features.

- `UnboundSock` kapselt einen noch nicht an einen konkreten Event-Loop gebundenen Socket-Descriptor (implementiert `AsRawFd` und `AsFd`; `domain` / `sock_type` geben Protokollfamilie und Typ an) und kann per `sock_adopt` auf den Zielcore migriert werden.
- `LinuxSock` besteht aus einer `io_uring`- oder `epoll`-Variante und bietet `raw_fd`, `domain`, `sock_type` und `detach_fd`; die `io_uring`-Variante hat zusätzlich einen Feste-Dateislot-Index `fixed_idx`, der bei Zerstörung der Ownership automatisch den Slot abmeldet und den Descriptor schließt.
- `LinuxBufPool`, `LinuxManagedBuf` und `LinuxManagedBufRaw` stellen Empfangspuffer bereit, die über Seiten-Arenen verwaltet werden, und bieten die Beobachtung von `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` sowie `mapped_byte_cnt`; zudem kann direkt ein Puffer über `alloc` gemietet werden (Rückgabe als `IoResult`). Bei gleichzeitig aktiviertem `tcp` verfügt die `io_uring`-Variante zusätzlich über `pbuf_active`, `pbuf_inc` und `enobuf_cnt`; die drei Beobachtungswerte geben auf dem `epoll`-Pool `None` zurück (Bereitschafts-Backends verfügen nicht über einen provided buffer ring), während der Abschluss-Pool stets konkrete Werte zurückgibt. Die `epoll`-Variante mietet Puffer bei Bedarf anhand von Kernel-Byte-Hinweisen.
- Beide `LinuxDriver`-Backends implementieren `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, standardmäßig `sock_drop`); die Beobachtung der festen Dateitabelle (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) liefert unter `epoll` Null.

### TCP-Transfer und Kernel-Verschlüsselung

- Nach Aktivierung des `tcp`-Features implementiert `LinuxDriver` `TcpDriver` und deckt ab: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO-Connect-Unterstützung), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` sowie `tcp_shutdown`.
- Bei gleichzeitig aktiviertem `tcp` und `ktls` werden `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, die Konstanten `TLS_CIPHER_*` sowie die `TlsCryptoInfo`-Strukturreihe exportiert. Die `AsKtlsFd`-Implementierung von `LinuxSock` meldet mit `ktls_supported` das zwischengespeicherte Ergebnis von `probe_kernel_tls`; `install_ktls` weist über `install_ktls_stream` nicht-strombasierte Handles ab und injiziert anschließend Sende- und Empfangsschlüssel.

### UDP-Batchverarbeitung und Segmentaggregation

Erfordert das Aktivieren des `udp`-Features.

- `LinuxDriver` implementiert `UdpDriver` und umfasst die synchrone Konfiguration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynchronen Einzel- und Stapelversand sowie -empfang (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) und den nicht blockierenden Schnellpfad (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Die Obergrenze eines einzelnen Stapels richtet sich nach der Stapelkapazität; die maximale GSO-Nutzlast pro Paket konvergiert je nach Protokollfamilie gegen 65507 Byte bei IPv4 bzw. 65487 Byte bei nativem IPv6 (bei Fehlschlag oder Herabstufung der `gso_max_seg`-Abfrage wird 1 zurückgegeben). Unterstützt der Kernel `UDP_SEGMENT` nicht oder tritt ein Fehler durch Überschreitung der Obergrenze auf, erfolgt automatisch eine Aufteilung oder ein Wechsel zum `sendmmsg`-Pfad für die Übertragung.

### Unix-Domain-Sockets

Erfordert das Aktivieren des `uds`-Features.

- `LinuxDriver` implementiert `UdsDriver` und stellt `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` sowie `uds_shutdown` bereit; unterstützt Sockets in Pfad- und Abstrakt-Namespaces.

### Dateioperationen und Zero-Copy-Sendung

- Mit aktiviertem `fs`-Feature werden `LinuxFile` (`raw_fd` und `AsRawFd`) exportiert, `LinuxDriver` implementiert `FsDriver`: `Cap::direct_io` ist wahr, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (unter `io_uring` nutzen `SyncMode::Data` und `SyncMode::Barrier` `IORING_FSYNC_DATASYNC`, unter `epoll` entspricht dies `fdatasync`; `SyncMode::Full` nutzt `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standardmäßig `file_drop`, sowie `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Bei gleichzeitig aktiviertem `fs` und `tcp` implementiert `LinuxDriver` `SendFileDriver::send_file_raw`: `io_uring` pfft gepaarte Pipes pro Kern und transportiert Dateibereiche asynchron per `splice` an Stream-Sockets; `epoll` nutzt stattdessen `sendfile(2)` für denselben Zero-Copy-Versand.
- `io_uring` unterstützt feste Puffer: `register_buf_li` registriert `IORING_REGISTER_BUFFERS` als `IoSliceRaw`-Liste; `file_read_fixed_at` und `file_write_fixed_at` nutzen Slot-Indizes für `READ_FIXED` / `WRITE_FIXED` und sparen so die Page-Lock-Overhead pro Übertragung; `unregister_buf_li` meldet ab, und beim Zerstören des Drivers wird automatisch abgemeldet, bevor der Ring geschlossen wird.
- `register_buf_li` ist eine `unsafe`-Methode: Während der Registrierung müssen Pufferadresse und -länge gültig bleiben; Freigabe oder Neuzuweisung ist nicht erlaubt. Das `epoll`-Backend hat keine feste Puffertabelle; Registrierung liefert `Unsupported`, Abmeldung ist ein No-Op.

### Nicht-Linux-Cross-Builds

Unter nicht-Linux-Zielen werden keine Driver-, Netzwerk- oder Dateitypen exportiert; der Crate-Körper ist leer, damit das übergeordnete Workspace Cross-Platform-Kompilierung und -Checks unter macOS, Windows etc. abschließen kann.

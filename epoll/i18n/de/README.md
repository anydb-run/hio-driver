# hio_epoll

Das Linux-Readiness-Backend für das hio-Runtime. Es treibt einen Single-Core-Event-Loop über einen einzelnen `epoll`-Deskriptor und bietet Cross-Thread-Ackung, Topologie und Uhren, Socket-Readiness-Verwaltung, TCP, UDP, Unix-Domain-Sockets, Dateioperationen, Signal-Abfrage und `sendfile`-Transfer.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) Dieses Crate kann direkt verwendet werden. Im automatischen Modus wird im Falle fehlender `io_uring`-Unterstützung im Kernel (z. B. bei Versionen unter 5.1) oder bei eingeschränkten Berechtigungen in Containern darauf zurückgegriffen. Beide nutzen dieselben öffentlichen Typen und den Treibervertrag von [hio_trait](https://docs.rs/hio_trait), sodass Protokolle der oberen Schicht den tatsächlichen Backend nicht kennen müssen.

`epoll` kann reguläre Dateien nicht antreiben; diskbezogene Aufrufe werden an einen bedarfsgesteuerten gemeinsamen Disk-Pool-Thread übergeben, und Abschlussereignisse kehren per Ackung in den Event-Loop zurück.

## Kernfeatures

- Single-Deskriptor-Event-Loop: `epoll_create1` erzeugt den Loop, `epoll_pwait2` erntet Readiness-Events mit Nanosekunden-Timeout (ältere Kerne fallen auf `epoll_wait` mit Millisekunden-Obergrenze zurück), maximal 128 Events pro Runde; nach Idle-Reclaiming werden 32 Slots beibehalten.
- Flankengetriggert: Beim Akzeptieren eines Sockets wird einmal ein Leseinteresse für `EPOLLIN | EPOLLET | EPOLLRDHUP` registriert. Die Leseflanke meldet nur tatsächliche Zustandsübergänge. `EPOLLET` gilt pro Registrierungseintrag, nicht pro Ereignisbit. Daher ist auch das Schreibinteresse `EPOLLOUT` flankengetriggert: Beim ersten Stillstand des Schreibers wird es derselben Registrierung hinzugefügt und bleibt dauerhaft bestehen. Danach meldet der Kernel bei jedem Schreiben, das auf `EAGAIN` stößt, eine neue Schreibflanke. Im stabilen Zustand erzeugt das Warten auf Schreibstillstand keinen `EPOLL_CTL_MOD` mehr. Pro Socket wird der vom Kernel registrierte Interessensmodus gespeichert und nur bei der ersten Einrichtung geändert. Fehlschlägt die Änderung, wird der bereitgestellte Zustand im Cache gelöscht und der Fehler an die nächste Warteschleife weitergegeben – niemals als Bereitschaft gewertet.
- Read-Readiness-Cache-Gating: Ein Short Read (kleiner als die Buffer-Kapazität) belegt, dass der Socket geleert ist – sofort werden `RD_READY` / `RD_ASSUMED` gelöscht, der nächste Receive parkt in `epoll_pwait2`. Ein Full-Window-Read hält den Cache-Bit; der edge-triggered Kernel meldet denselben Read-Zustand nicht erneut, und der Cache-Bit ermöglicht dem nächsten Receive, direkt in den Kernel einzutauchen, ohne endgültig zu parken. Ein 0-Byte-Ergebnis (Peer-Half-Close) hält ebenfalls den Cache-Bit; nachfolgende Reads liefern weiterhin direkt 0. Die Modul-Dokumentation definiert dieses „Leeren bis `EAGAIN` oder Full-Window behalten“-Invariant.
- Bereitschaftscache und Generationsprüfung: Der Handle kapselt den `Sock` aus der gemeinsam genutzten Engine [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) und hält direkt eine `Rc<SockReady>`. Im Hotpath werden die Cache-Bits gelesen, ohne den Treiber zu leihen oder Tabellen abzufragen. `SockReadyTable` prüft für jeden Slot die Generationsnummer des `ReadyKey`. Verspätete Kernel-Ereignisse treffen somit nicht auf bereits freigegebene oder wiederverwendete Slots.
- Half-Close und Stale-Error-Isolation: `EPOLLRDHUP` wird als `RD_EOF` erfasst und bedeutet nur, dass der Peer die Schreibseite geschlossen hat – Write-Waiter werden nicht geweckt. Bei `WouldBlock` werden Cache-Bit und veralteter `RD_ERR` gelöscht; weiterhin bestehende Fehler meldet das nächste `EPOLLERR`.
- Kein Signal-Handling: Der `send`-Pfad setzt einheitlich `MSG_NOSIGNAL`; ein Peer-Reset wird als Fehler zurückgegeben, ohne `SIGPIPE` zu erzeugen.
- Socket-Busy-Polling: Ist `DriverCfg.net_busy_poll_us` ungleich null, wird bei adoptierten Sockets (einschließlich `sock_from_std_tcp` / `sock_from_std_udp`) `SO_BUSY_POLL` einmalig gesetzt und `SO_INCOMING_CPU` auf den aktuellen Kern des aufrufenden Threads festgelegt, damit die Network-Stack-RX-Softirq des Sockets auf demselben Kern bleibt. Unterstützt der Kernel eines der Optionen nicht oder lehnt sie ab, bleibt der Standard-Interrupt-Pfad bestehen; die Adoption gelingt weiterhin.
- Cross-Thread-Ackung: `EpollWake` besteht aus einem `eventfd` und einem geteilten `AwakeFlag`. Solange der Ziel-Loop läuft, wird nur der Flag gesetzt; erst wenn der Ziel-Loop schlafen gehen würde, wird der Counter geschrieben. Acken nach Loop-Shutdown ist ein No-Op.
- Clean-Round-Null-Borrow: Der Signal-Arming-Zustand ist im `EpollDriver` gecacht; ohne aktive Listener wird das Signal-State-Borrowen für die gesamte Runde übersprungen. Die vier thread-lokalen Deferred-Release-Queues werden vorab auf Leerheit geprüft – leere Runden erzeugen weder Weak-Ref-Degradierung noch einen Queue-Borrow.
- Generation-basierter Slot-Tabellen-Wiederverwendung: Slots für Directory- / Process- / Raw-Descriptor-Listener sowie Mount-Listener werden von [hio_slab](https://docs.rs/hio_slab)s `GenSlab` verwaltet; die Adressierung erfolgt per Index und Generation in O(1), sodass verspätete Kernel-Events keine freigegebenen oder wiederverwendeten Slots treffe.
- Gemeinsam genutzte, dauerhafte Registrierung für das Lauschen: Das eigene Verzeichnis-Lauschen des Treibers verwendet einen gemeinsamen `inotify`-Deskriptor. Er wird bei der ersten Verwendung einmal registriert; danach wird nur das einmalige Interesse neu konfiguriert. Nach Beendigung des Wartens werden keine weiteren Kernel-Registrierungen hinzugefügt oder entfernt. Externe `LinuxDirWatch`-Instanzen registrieren bei jedem Warten ihren eigenen Deskriptor in einem separaten Slot. Beim Schließen wird dieser zusammen mit dem Deskriptor freigegeben; bei parallelen Vorgängen verfügt jeder über einen eigenen Waker. Die Warteschlange für verzögerte Freigaben übernimmt die Ownership des Deskriptors, sodass verspätete Deregistrierungen keine neuen Registrierungen mit derselben Nummer versehentlich löschen.
- Shared-Infrastruktur-Reuse: [hio_posix](https://docs.rs/hio_posix) liefert den Datei-Thread-Pool und Socket-Helfer, [hio_linux_sys](https://docs.rs/hio_linux_sys) liefert Topologie, Uhren, Signal-Engine, Bulk-Directory-Scan, Process-Spawn, Shared Memory, File Watching und Raw-Descriptor-Polling – beide Linux-Backends teilen dieselbe Implementierung.
- Zero-Copy im Kernel: Bei gleichzeitiger Aktivierung von `fs` und `tcp` wird `SendFileHost` implementiert. Dabei wird mit `libc::sendfile` ein Dateiintervall an einen streamorientierten Socket gesendet. Die Obergrenze pro Aufruf wird durch den `TRANSFER_MAX`-Wert dieses Hooks bestimmt (1 MiB). Vor jedem Aufruf wird geprüft, ob der Cache als beschreibbar markiert ist; andernfalls wird der Vorgang pausiert. Ist das Sendepuffer voll, wird die Übertragung in der nächsten Runde nach dem erneuten Schreibbereitwerden fortgesetzt.
- Synchroner Abbruch: `Drop` von `EpollSock` meldet das Interesse auf dem aufrufenden Thread cancel-sicher ab, gibt den Slot zurück, schließt den Deskriptor und weckt geparkte Tasks. `EpollFile` teilt den Deskriptor über `Rc<OwnedFd>`; jede in-flight-Operation hält einen Clone, und der letzte Inhaber schließt. Obere Ebenen verwerfen Handles über den standardmäßigen `sock_drop` / `file_drop`; die Freigabe dispatcht keine Tasks.
- Orthogonale Featureschnitte: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – jeweils einzeln feature-gated, die entsprechenden Primitiven werden bei Bedarf eingebracht; Nicht-Linux-Ziele bleiben kompilierbar

## Feature-Gates

- Standardmäßig leere Features: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (aktiviert zusätzlich `hio_posix/net`, `hio_reactor/net` und `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, Socket-Bereitschaftszustand sowie `NetDriver` / `NetStdDriver`
- `tcp` (aktiviert zusätzlich `net`, `hio_posix/tcp` und `hio_reactor/tcp`): Implementierung von `TcpDriver`, vektorbasiertes Senden und Empfangen sowie verwaltete Paketannahme mit dynamisch dimensionierten Blockmieten
- `udp` (aktiviert zusätzlich `net`, `hio_posix/udp` und `hio_reactor/udp`): Implementierung von `UdpDriver`, stapelweises Senden und Empfangen, ECN-Sendeverkehr sowie segmentiertes Senden
- `uds` (aktiviert zusätzlich `net`, `hio_posix/uds` und `hio_reactor/uds`): Implementierung von `UdsDriver`, Sockets für Pfade und abstrakte Namensräume
- `fs` (aktiviert zusätzlich `hio_posix/fs`, `hio_linux_sys/fs` und `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver` sowie gemeinsame Nutzung der Engine [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)
- `ktls` (aktiviert zusätzlich `hio_linux_sys/ktls`): Bei gleichzeitiger Aktivierung von `tcp` implementiert `EpollSock` `AsKtlsFd`. `ktls_supported` meldet das Ergebnis der Erkennung, und `install_ktls` installiert über `install_ktls_stream` die Sendungs- und Empfangsschlüssel.
- `signal` (aktiviert zusätzlich `hio_posix/signal` und `hio_linux_sys/signal`): `SignalDriver`, wobei die Signal-Handles vom Typ `LinuxSignal` aus `hio_linux_sys` sind.
- `shm` (aktiviert zusätzlich `hio_linux_sys/shm`): `ShmDriver` und `EpollShm`
- `proc` (aktiviert zusätzlich `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` und `proc_kill`
- `tty` (aktiviert zusätzlich `hio_posix/tty`): `TtyDriver` und `EpollRawGuard`
- `watch` (aktiviert zusätzlich `hio_linux_sys/watch`): `WatchDriver`, Verzeichnis-Lauschen, Warten auf Prozessbeendigung, Warten auf rohe Deskriptoren sowie `EpollMountWatch` zum Lauschen der Mount-Tabelle

Bei gleichzeitiger Aktivierung von `fs` und `tcp` implementiert `EpollDriver` zusätzlich `SendFileHost` und `SendFileDriver`.

## Datei-Layout

- `src/lib.rs`: Modulorganisation, Feature-Gates und öffentliche Exporte der Crate-Root.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll`-Event-Loop, gemeinsamer Bereitschaftszustand `ReactorInner`, Hilfsdrain sowie `hio_slab::DeferQueue`-Spaltenwarteschlange (Schreibinteresse-Änderungen, Socket/Listener-Freigabe)
- `src/wake.rs`: `EpollWake`, zusammengesetzt aus `eventfd` und `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost`-Implementierung, `NetDriver` / `NetStdDriver`-Forwarding an die Shared Engine sowie Read-Readiness-Cache-Gating (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver`-Forwarding und `MSG_NOSIGNAL`-Scatter-Send von `StreamVecHost`.
- `src/udp.rs`: `UdpDriver`-Forwarding und per-Packet-Fallback von `UdpBatchHost`.
- `src/uds.rs`: `UdsDriver`-Forwarding; Pfad- und abstrakte Namespace-Adressierung werden von der Shared Engine kodiert.
- `src/fs.rs`: opakener `EpollFile`-Handle, `FsBlockHost`-Binding und `FsDriver`-Forwarding; generische Operationen werden von `hio_fsblock::op` bereitgestellt.
- `src/fs_ext.rs`: `FsExtDriver`, Scatter/Gather-I/O, Bereichs-Sperren, Links und Zeitstempel.
- `src/fs_bulk.rs`: Delegation von hio_linux_sys Bulk-Directory-Scans und Volume-Information-Queries an den Disk-Pool.
- `src/signal.rs`: `SignalDriver`, angebunden an die prozessweite Signal-Registry von hio_linux_sys.
- `src/watch.rs`: `WatchDriver` und `GenSlab`-basierte Token-Slot-Tabellen; Directory-Watching, Process-Exit-Wait und Raw-Descriptor-Wait.
- `src/mount.rs`: Der Mount-Tabelle lauscht `EpollMountWatch` sowie eine auf `GenSlab` basierende Tabelle für Mount-Slots; für Mehrfachwartungen auf demselben Listener wird jeweils ein `hio_slab::wait::WaitSet` registriert. Bei einer Abmeldung wird nur der eigene Eintrag entfernt, während eingehende Ereignisse alle aktiven Wartenden aufwecken.
- `src/proc.rs`: `ProcSpawnDriver`, angebunden an die Process-Spawn-Implementierung von hio_linux_sys.
- `src/shm.rs`: `ShmDriver` und `EpollShm`.
- `src/splice.rs`: Implementierung von `SendFileHost` mit einer Obergrenze von 1 MiB pro Aufruf und einem einzigen `libc::sendfile`; `SendFileDriver` leitet an die gemeinsame Basiseinheit `send_file_range` weiter. Wiederholungsversuche und Backoff werden in `hio_reactor` gehandhabt.
- `src/net_ext.rs`: `NetExtDriver` Socket-Tuning und Native-Handle-Export.
- `src/uds_pass.rs`: Multi-Descriptor-Passing; `MAX_PASS_FD` und I/O-Helfer stammen aus der Shared Engine.
- `src/tty.rs`: Terminal-Raw-Mode und Terminal-Größe lesen/schreiben.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` und `epoll.rs` decken Readiness-Gating, Slot-Tabellen und Deferred-Queue ab; Integrationstests befinden sich im Stammverzeichnis von `tests/`
- Topologie und Uhren werden von hio_linux_sys bereitgestellt; dieses Crate exportiert sie nicht erneut.

## Verwendung und Schnittstellen

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Andere Threads können EpollWake klonen und dann wake aufrufen.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Basis-Drive und Cross-Thread-Ackung

- `EpollPlatform` implementiert `Platform`: `probe_topo` liefert hio_linux_sys `LinuxTopo` zurück; `new_driver` erstellt ein an den aktuellen Thread gebundenes `Rc<EpollDriver>` sowie ein cross-thread klonbares `EpollWake`. `EpollDriver::new` ist privat – die Konstruktion läuft ausschließlich über diesen Einstieg.
- `EpollDriver` implementiert `IoDriver`: `flush_submit` (das Readiness-Modell hat keine Submit-Queue; gibt die Anzahl der in dieser Runde bereits gebuchten Signal-Ablieferungen zurück), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (liefert den `epoll`-Deskriptor zurück) und `local_wake`.
- `EpollDriver::cfg()` gibt die wirksame `DriverCfg` zurück: Vor der Konstruktion werden die Parameter überprüft. `SqPoll`, `IoPoll` und `napi` werden einheitlich auf Interrupt-Warten umgestellt, während das Budget für die Busy-Poll-Verarbeitung von Sockets sowie `setup_tier` unverändert bleiben. `register_aux_drain` registriert einen Hilfs-Hook für die Entleerung mittels schwacher Referenzen. Nach Aktivierung von `fs` melden `fs_pool_started` und `fs_pool` den lokalen Festplattenpool bzw. starten ihn.
- `EpollWake` implementiert `RemoteWake`; `wake` ist von jedem Thread aus aufrufbar. Das Handle wird von `new_driver` erzeugt; Klone teilen dasselbe `eventfd`. Aufrufe nach Loop-Shutdown werden No-Ops.
- `hio_posix::aux::AuxDrain::drain` gibt die Anzahl der in dieser Runde verarbeiteten Einträge zurück. `submit_wait` leert registrierte Quellen vor dem Schlafen und nach der Rückkehr jeweils einmal; vom Core-Thread eingestellte Einträge müssen nicht auf einen Timer warten.

### Topologie und Uhren

- hio_linux_sys `LinuxTopo` implementiert `Topology`, liest die erlaubten logischen CPUs und bietet `pin_current` bzw. `pin_verify` zum Kern-Pinning.
- hio_linux_sys `LinuxClock` implementiert `Clock`; `now_ns` liest die Monotone Uhr; `mono_now_ns` liefert einen Nanosekunden-Zeitstempel derselben Uhr.
- `platform::IS_NATIVE` kennzeichnet, ob der aktuelle Build auf die Linux-Plattform ausgerichtet ist.

### Sockets und Buffer

Erfordert das `net`-Feature.

- `UnboundSock` kapselt einen noch keinem Loop zugeordneten Deskriptor, implementiert `AsRawFd` und `AsFd`; Protokollfamilie und Typ sind über `domain` bzw. `sock_type` abfragbar, und der Socket kann per Wert auf den Zielkern migriert werden.
- `EpollSock` ist ein vom Loop adoptierter Socket und bietet `raw_fd`, `domain`, `sock_type` und `AsRawFd`. Der Typ ist nicht `Send`; nach dem Schließen liefert `raw_fd` `-1`.
- `EpollBufPool` und `EpollManagedBuf` sind Typ-Aliase für `ManagedBufPool` bzw. `ManagedBuf` in [hio_buf](https://docs.rs/hio_buf) und teilen dieselbe Implementierung mit den anderen Backends.
- `EpollDriver` implementiert `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` sowie den Standard-`sock_drop`; zusätzlich `NetStdDriver` mit `sock_from_std_tcp` und `sock_from_std_udp`.
- Neu angelegte Deskriptoren werden einheitlich non-blocking mit `FD_CLOEXEC` gesetzt; Adress-Reuse, Send/Receive-Buffer und `IPV6_V6ONLY` werden gemäß `SockCfg` angewendet.

### TCP und Sendfile

Erfordert das `tcp`-Feature.

- `EpollDriver` implementiert `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` und `tcp_shutdown`.
- `tcp_connect_with` vollendet zuerst die reguläre Verbindung und sendet dann das erste Paket. Der asynchrone Connect wird per Writable-Readiness signalisiert; `SO_ERROR` unterscheidet Erfolg von Ablehnung.
- `tcp_recv_managed` akzeptiert nur kernelgelieferte Read-Readiness und mietet Pool-Blöcke nach einer 3-Bit-adaptiven Größenklasse pro Socket (K1/K2/K4/K16/K64, Start K4): ein Full-Block-Read steigert die Klasse um einen, aufeinanderfolgende Short Reads senken sie, `EAGAIN` hält die aktuelle Klasse. Der Hot Path ruft nicht mehr `FIONREAD` auf und benötigt auch kein `MSG_PEEK` zur Überprüfung veralteter Edges; `FIONREAD` bleibt ausschließlich als öffentliche Capability-Query-Schnittstelle über `NetExtDriver::sock_fionread` erhalten.
- Vektor-Receive nutzt `readv`; Vektor-Send nutzt `sendmsg` mit `MSG_NOSIGNAL`. Bis zu 16 `iovec`-Einträge werden auf dem Stack abgelegt, darüber auf dem Heap und durch `UIO_MAXIOV` begrenzt. `tcp_send_zc` hat auf `epoll` keinen Zero-Copy-Pfad und verhält sich identisch wie `tcp_send`.
- Wenn `fs` und `tcp` gleichzeitig aktiviert sind, übergibt `SendFileDriver::send_file_raw` den Dateiintervall an das gemeinsame Skelett `send_file_range`. Validierung, Rückfall bei Schreib-Bit und Fehlerklassifizierung erfolgen in `hio_reactor`; dieses Crate führt lediglich einen einzelnen `sendfile`-Aufruf aus. Bei Null-Länge wird vor dem Clamping `Ok(0)` zurückgegeben; `sendfile` interpretiert dies als Senden bis zum Dateiende. Die Länge wird auf den darstellbaren `i64`-Bereich gekürzt; ein Offset-Überlauf wird nur gemeldet, wenn die Länge größer null ist。
- Nach Aktivierung von `ktls` gibt die `AsKtlsFd`-Implementierung von `EpollSock` das zwischengespeicherte Ergebnis von `probe_kernel_tls` über `ktls_supported` zurück. `install_ktls` weist über `install_ktls_stream` nicht-streambasierte Handles zurück und installiert anschließend die Sende- und Empfangsschlüssel. Das Fähigkeitsbit `ktls` von `EpollDriver` entspricht `all(tcp, ktls)` und ist bei deaktivierter Funktion falsch.

### UDP-Transport

Erfordert das `udp`-Feature.

- `EpollDriver` implementiert `UdpDriver`: Synchron-Konfiguration `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asynchroner Empfang/Sendung `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; nicht-blockierender Fast-Path `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`
- Die Obergrenze pro Charge wird durch die Chargenkapazität bestimmt. Beim Chargen-Empfang und -Senden wird bevorzugt ein einziger `recvmmsg`- bzw. `sendmmsg`-Aufruf für die gesamte Charge verwendet; fehlt die Kernel-Implementierung, wird auf Paket-für-Paket-`recvmsg`- und `sendmsg`-Aufrufe zurückgefallen。
- `set_gro` setzt `UDP_GRO`; `gso_max_seg` ermittelt durch einen einzelnen Testaufruf die `UDP_SEGMENT`-Unterstützung und liefert je nach Adressfamilie die maximale Nutzlast (IPv4 65507, IPv6 65487). Bei Test- oder Reset-Fehler wird 1 zurückgegeben. `udp_send_gso` bündelt die Segmente in einem einzigen `sendmsg`-Aufruf mit `UDP_SEGMENT`; die Segmentanzahl ist durch die Segmentkapazität begrenzt。
- Bei verbundenen Sockets wird die Zieladresse anhand des bei Adoption bzw. `udp_connect` gecachten Peers validiert; Batch-Sends rufen nicht pro Batch `getpeername` auf. Eine Adress-Diskrepanz wird weiterhin mit `EISCONN` abgewiesen.

### Unix Domain Sockets

Erfordert das `uds`-Feature.

- `EpollDriver` implementiert `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` und `uds_shutdown` – unterstützt Dateisystem-Pfade und abstrakte Namen (erstes Byte NUL).
- Begegnen `uds_bind` mit `EADDRINUSE`, wird der Pfad zuerst geprüft. Nur Stale-Einträge, die noch Socket-Dateien sind und Verbindungen ablehnen, werden gelöscht und neu versucht; aktive Listener und reguläre Dateien bleiben unverändert.

### Dateioperationen

Erfordert das `fs`-Feature.

- `EpollFile` bietet `raw_fd`, `AsRawFd` und `Debug`. Nach dem Schließen liefert `raw_fd` `-1`.
- `EpollDriver` implementiert `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, Standard-`file_drop` sowie `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` unterstützt `O_DIRECT` und den No-Cache-Hint; positionierte Reads/Writes nutzen `pread` bzw. `pwrite` ohne Verschiebung des gemeinsamen Datei-Cursors. `file_sync` mit `SyncMode::Data` und `Barrier` ruft `fdatasync` auf, `Full` ruft `fsync` auf.
- `EpollDriver` implementiert `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` und `fs_set_time`.

### Signale

Erfordert das `signal`-Feature.

- `EpollDriver` implementiert `SignalDriver`; `Cap::signal` ist `POSIX_SUPPORTED`, und es stehen `signal_open`, `signal_next` und `signal_close` zur Verfügung. Das Signal-Handle ist `hio_linux_sys::signal::LinuxSignal` – dieselbe prozessweite Signal-Registry und Handlerinstanz wie beim `io_uring`-Backend.
- Der Arming-Zustand ist im Driver gecacht; `signal_open` setzt ihn auf wahr, `signal_close` und Loop-Shutdown aktualisieren ihn gemäß dem tatsächlichen Zustand. Runden ohne aktive Signal-Listener borrowen den Signal-Zustand nicht.

### Cross-Platform-Build

Auf Nicht-Linux-Targets ist der Crate-Körper leer – Drive-, Netzwerk-, Datei- und Signal-Typen existieren nicht. Das Workspace oben kann daher Cross-Platform-Kompilierung und Checks unter macOS, Windows u.&nbsp;a. durchlaufen.

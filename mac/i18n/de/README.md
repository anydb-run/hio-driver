# hio_mac

macOS-Backend des hio-Runtimes, direkt auf dem `kevent64`-Interface von `kqueue` implementiert; stellt dem Single-Core-Ausführungsloop Topologie- und Service-Level-Verwaltung, thread-übergreifendes Wecken, Socket-Readiness-Cache, TCP, UDP, Unix-Domain-Sockets sowie einen auf Abruf startenden Dateipool bereit.

macOS verfügt über kein `eventfd`, und asynchrone Einreichungen für Sockets sind ebenfalls nicht möglich. `hio_mac` trägt den Loop über einen einzelnen `kqueue`-Deskriptor; Einreichung, Ernte und Wecken konvergieren auf denselben Pfad. Regulatorische Dateien lassen sich nicht von `kqueue` antreiben und werden an den auf Abruf startenden Dateipool-Thread übergeben.

## Kernmerkmale

- Single-Deskriptor-Event-Schleife: Submit, Harvest und Wake-up teilen sich einen `kqueue`; Änderungen werden in Chargen von 128 an den Kernel übergeben, `EV_ERROR`-Rückmeldungen werden gelesen, die Ereignispartie-Obergrenze liegt ebenfalls bei 128.
- Edge-Triggered Readiness: Bei der ersten Adoption werden `EVFILT_READ` und `EVFILT_WRITE` (`EV_CLEAR`) zwischengespeichert und in der nächsten `submit_wait`-Runde chargeweise registriert; im Stationärzustand werden für Empfang und Sendung keine weiteren Änderungen mehr eingereicht. Der Handle-Wrapper teilt den `hio_reactor::Sock` der Engine, verbunden mit einem `Rc<SockReady>`-Single-Core-Cache – der Hot-Pfad ist lock-frei. Nach erfolgreicher Einreichung wird an den bereits konsumierten Präfix direkt `set_registered(true)` geschrieben, ohne `udata` zu dekodieren oder Tabellenabfragen durchzuführen; die Markierungskosten des Paarfilters sind unabhängig von der Änderungsgröße. Der konsumierte Präfix wird durch den `change_head`-Cursor vorangebracht, der Schwank wird nicht verschoben. Wird der Präfix zwischen einem Paar durchtrennt, bleibt dieses Paar ausstehend, es wird nur die konsumierte Anzahl abgezogen. Beim Freigeben eines Sockets wird lediglich ein Grabstein-Marker auf seine Änderungen gesetzt und das korrespondierende ausstehende Element entfernt; der Schwanz wird beim nächsten Einreichvorgang in einem Zug komprimiert – es werden keine Indizes für jedes Socket neu angeordnet.
- Partitionierte verzögerte Freigabe: Wenn ein Loop, dessen Deskriptor gerade ausgeliehen ist, geschlossen wird, werden Freigabeelemente nach dem zugehörigen Loop gruppiert und in die Warteschlange gestellt; pro Runde wird nur die Gruppe des aktuellen Loops abgeholt, ausstehende Freigabeelemente anderer Loops nehmen nicht an der Durchsuchung teil, und Gruppen verschwundener Loops werden von diesem Thread freigegeben, bevor der Kernel fertig ist.
- Adaption von Basisseite und Ausrichtung: Der Stapelpuffer von `getattrlistbulk` wird gemäß `hio_buf::page_byte()` nach oben gerundet; der Bereich von `F_PREALLOCATE` wird gemäß `hio_buf::io_align()` (Basisseite mindestens 4 KiB) nach außen gerundet, wobei 4 KiB nicht mehr als Seitengröße von Apple Silicon behandelt wird.
- Threadübergreifendes Aufwecken: `MacWake` hält einen geteilten Wake-Flag sowie einen registrierten `EVFILT_USER`; solange der Ziel-Loop läuft, wird nur das Flag geändert; erst wenn der Ziel-Thread schlummert oder kurz vor dem Schlummern steht, wird `NOTE_TRIGGER` in den Kernel gesendet.
- Service-Level-Platzierung: `MacTopo` leitet Performance- und Effizienz-Kerne aus `hw.perflevel*` ab; bei der Platzierung wird die `pthread`-Service-Level-Klasse gesetzt und ein Mach-Cache-Affinitäthinweis hinzugefügt. Der Event-Loop erhält `QOS_CLASS_USER_INTERACTIVE`, blockierende Worker-Threads können über `background_worker_init` `QOS_CLASS_UTILITY` annehmen – bei Kernel-Ablehnung bleibt nur die geerbte Klasse. Die Worker-Klasse des Dateipools wird von `hio_fsblock` selbst ermittelt.
- Optionaler Dateipool: `hio_fsblock::FsPool` startet bei der ersten Dateioperation; die Worker-Threads sind mit `QOS_CLASS_USER_INITIATED` auf Performance-Kernen angesiedelt, um Synchron-Ausbrüche mit thread-übergreifender Wecklatenz zu vermeiden. Kern und Worker-Threads kommunizieren über zwei 128-Byte-alignierte Single-Producer-Single-Consumer-Ringe; Ring-Slots sind auf eine Cache-Line begrenzt (`FsOp` ≤ 48 Byte, `SubJob` und `DoneJob` ≤ 64 Byte); idle `OpenPath`- und `IovSet`-Boxen werden zurück in den Pool gegeben und wiederverwendet.
- Synchroner Destruktor: `Drop` von `MacFile` und `MacSock` gibt Deskriptoren und Bereitschaftsregistrierungen direkt über den Standard-`file_drop` / `sock_drop` im aufrufenden Thread frei, ohne Tasks zu allozieren und ohne Abhängigkeit vom Loop-Betrieb.
- Orthogonale Merkmals-Slices: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty`, `signal` werden jeweils eigenständig gesteuert; die entsprechenden Primitiven werden bei Bedarf hinzugefügt.

## Feature-Gates

- Standardmäßig leere Merkmale: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (aktiviert zusätzlich `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, gemeinsame Bereitschaftstabelle von `hio_reactor`
- `tcp` (aktiviert zusätzlich `net`, `hio_posix/tcp`, `hio_reactor/tcp`): Implementierung von `TcpDriver`, Verbindungsaufbau über `connectx`, Vektor-Sende/Empfang, verwalteter Paketeingang gemäß Hinweisen in `kevent64_s::data`
- `idle` (aktiviert zusätzlich `tcp`, `hio_posix/idle`, `hio_slab/idle`): `IdlePoll`, ein privater, einmaliger `kqueue`-Poller für stapelförmige Leerlauf-Überwachung
- `udp`（aktiviert zusätzlich `net`, `hio_posix/udp` und `hio_reactor/udp`）: `UdpDriver`-Implementierung, gestufte Sendung/Empfang, ECN-Sendung/Empfang, Validierung des Ziels verbindungsorientierter Sockets
- `uds`（aktiviert zusätzlich `net`, `hio_posix/uds` und `hio_reactor/uds`）: `UdsDriver`, `UdsHandlePassDriver`（atomare Übertragung mehrerer File-Handles über `SCM_RIGHTS`）
- `fs`（aktiviert zusätzlich `hio_fsblock` und `hio_posix/fs`）: `MacFile`, `FsOp`/`FsPool` von `hio_fsblock`, vollständiger Satz asynchroner Dateibetrieb sowie `FsExtDriver`, `FsBulkDirDriver`（`getattrlistbulk`）
- `watch`（aktiviert zusätzlich `hio_posix/fs`, `hio_fsblock` und `hio_slab`）: `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/Pipes）und `MountWatchDriver`（`EVFILT_FS` + `getfsstat`）; sowohl das Scannen von Verzeichnissen als auch das Scannen der Mount-Tabelle werden auf dem Disk-Pool ausgeführt
- `shm`（aktiviert zusätzlich `hio_posix/shm`）: `ShmDriver` und `MacShm`（`shm_open` + `mmap`）
- `proc`（aktiviert zusätzlich `hio_posix/proc`）: `ProcSpawnDriver`（Whitelist-Vererbung über `posix_spawnp`, `Suspend`/`Resume`/`Kill`）
- `tty`（aktiviert zusätzlich `hio_posix/tty`）: `TtyDriver` und `MacRawGuard`
- `signal`（aktiviert zusätzlich `hio_posix/signal`, `parking_lot` und `hio_slab`）: `SignalDriver` und `MacSignal`（`EVFILT_SIGNAL`）

Sind `fs` und `tcp` gleichzeitig aktiviert, implementiert `MacDriver` zusätzlich `SendFileHost` und `SendFileDriver`, um Dateibereiche über das Darwin-`sendfile` in einen Socket einzuspeisen.

## Dateiaufbau

- `src/lib.rs`: Modulorganisation, Feature-Gates und öffentliche Exporte auf Crate-Ebene.
- `src/tune.rs`: Plattformunabhängige reine Herleitung: Mapping von Service-Level-Klassen, Auf- bzw. Abrundung von Wart-Timeouts auf Ticks, `io_align`-Intervallauf- bzw. Abrundung und Erkundungs-Fallback; in Unit-Tests auf Nicht-Darwin-Hosts testbar.
- `src/topo.rs`: Topologie-Parsing und Service-Level-Platzierung von `MacTopo`, Basis- und Low-Power-Erkundung, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: Geteiltes Wake-Flag und `EVFILT_USER`-Wake-up-Implementierung `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` und der `kevent64`-Ereigniszyklus, geteilter Bereitschaftszustand `ReactorInner`; die Staging-Liste verwendet einen `change_head`-Cursor und Tombstone-Markierungen, um die socketweise Verschiebung zu eliminieren; `compact_dead_change` komprimiert bei der nächsten Einreichung auf einmal, Freigaben und Änderungen der Schreibinteressen gelangen in `hio_slab::DeferQueue`; die Hilfsfunktion zum Leeren der Registrierung wiederverwendet `hio_posix::aux`.
- `src/watch.rs`: Implementierung von `WatchDriver` für die Überwachung von Verzeichnissen, Prozessbeendigungen und rohen Deskriptoren; die Slot-Tabelle wiederverwendet `hio_slab::GenSlab`, das Watch-Token behält das Watch-Flag in den oberen Bits bei, geschlossene Handles gelangen in die verzögerte Warteschlange `DeferQueue`.
- `src/net.rs`: Implementierung von `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` sowie Forwarding von `NetDriver` / `NetStdDriver` auf die gemeinsame Engine.
- `src/tcp.rs`: Weiterleitung durch `TcpDriver`, Verbindungsaufbau über `connectx`, Implementierung von `SendFileHost`（ein einziger `sendfile`-Aufruf, Obergrenze `u64::MAX`）und gestreute `writev`-Sendung über `StreamVecHost`.
- `src/udp.rs`: `UdpDriver`-Forwarding und `recvmsg_x`/`sendmsg_x`-Batchverarbeitung von `UdpBatchHost` mit paketweiserem Fallback.
- `src/uds.rs`: `UdsDriver`-Forwarding; Unix-Domain-Adressen, Binding und Aufräumen veralteter Pfade werden von der gemeinsamen Engine und `hio_posix::uds` bereitgestellt.
- `src/fs.rs`: Opaquer `MacFile`-Handle, `FsBlockHost`-Binding, `FsDriver`- und `SendFileDriver`-Forwarding; `file_alloc` rundet das Intervall vor der Übergabe an den Dateipool nach `io_align` auf; Dateipool und generische Dateioperationen stammen aus `hio_fsblock`, POSIX-Dateihilfsfunktionen aus `hio_posix`.
- `src/fs_bulk.rs`: `getattrlistbulk`-Batch-Scan und Lesezugriff auf Voluminformationen des `FsBulkDirDriver`; Batch-Puffer wird auf die Basis-Seite aufgerundet.
- `src/fs_ext.rs`: Gestreutes Lesen/Schreiben, Bereichssperren, Links und Zeitstempel von `FsExtDriver`.
- `src/net_ext.rs`: Socket-Tuning, nicht-konsumierendes Peeking und gestreute Datagramme von `NetExtDriver`.
- `src/uds_pass.rs`: Übertragung mehrerer Handles über `SCM_RIGHTS` sowie `MAX_PASS_FD`.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` – Snapshot der Mount-Tabelle und Zusammenführung von Differenzen (Wiederverwendung von `hio_trait::diff_mount_li`; Änderungen der verbleibenden und Gesamtkapazität werden nicht als Remount gewertet); für Handle-Slots wird `hio_slab::GenSlab` wiederverwendet, Blockgröße, Gesamtkapazität und verfügbare Kapazität werden direkt aus `statfs` entnommen; der Filter wird vor dem ersten Snapshot registriert, Snapshot und `pathconf` werden beide auf dem Disk-Pool ausgeführt.
- Die Dateien `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` und `tcp.rs` in `tests/unit/` decken die Zielanalyse für Staging-Commits, die Bereitschaftstabelle, die Plattformerkennung, Signalbestätigungen sowie die verzögerte Freigabe und Schließung von Handles ab; Integrations-Tests wie `tests/net_ready.rs` befinden sich im Stammverzeichnis `tests/`.
- `examples/wake_cancel.rs`: Demo für threadübergreifendes Aufwecken, Auxiliary-Drain, Staged-Submit und Idle-Reclaim.

## Nutzung und Schnittstellen

Das folgende vollständige, ausführbare Beispiel entspricht [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Thread-übergreifendes Wecken, Auxiliary-Drain und Staging-Einreichung auf einem einzelnen macOS-Event-Loop.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Dauer, die dem Sender in der Demo zur Ausführung zugelassen ist.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Intervall zwischen zwei Weckungen des Senders.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Kurze Wartezeitobergrenze zum Beenden der Demo.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Anzahl der Einträge, die der Producer pro Weckung einreicht.
  const ITEM_CNT: usize = 3;

  /// Auxiliary-Quellen, die der Loop vor und nach jeder Wartezeit leert.
  struct DrainHook {
    /// Anzahl der Einträge, die der Producer bereits einreichte, der Loop aber noch nicht freigegeben hat.
    pending: Arc<AtomicUsize>,
    /// Anzahl der Einträge, die dieser Hook innerhalb des Loop-Lebenszyklus freigibt.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Demo ausführen.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS kann Thread-IDs nicht fixieren; bei der Platzierung wird stattdessen die Service-Level-Klasse des gewählten Kerns angefordert,
    // und daneben ein Mach-Cache-Affinitäthinweis hinzugefügt.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Der Loop hält nur schwache Referenzen; die Quelle steuert ihre eigene Lebensdauer.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Regelmäßige OS-Threads halten keinen Loop und erhöhen daher nur die Weckungszählung,
    // und schieben Arbeit für den Auxiliary-Drain ein.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // Weckungen, die vor der Reset des Loops in den Idle-Zustand eintreffen, verwandeln die nächste Runde lediglich in einen
    // nicht-blockierenden Scan ohne Kernel-Event; daher weckt der Sender kontinuierlich, bis tatsächlich ein Weck-Event geerntet wird.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // Der Basis-Build staut keine Kernel-Änderungen, daher reicht der Flush nichts ein.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Ein begrenztes Warten kehrt auch ohne Abschluss nach Ablauf des Timers zurück.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle-Reclaim gibt die durch ausgelaugte Bursts übrig gebliebenen Puffer frei.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Basis-Driver und threadübergreifendes Aufwecken

- `MacPlatform` implementiert `Platform`; `probe_topo` liefert `MacTopo` zurück; `new_driver` erstellt einen an den aktuellen Thread gebundenen `Rc<MacDriver>` und ein thread-übergreifend übertragbares `MacWake` und setzt den aktuellen Thread nach Möglichkeit auf `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` ist gleichwertig verfügbar; `new_with_tick` akzeptiert direkt das Warte-Tick.
- `MacDriver` implementiert `IoDriver` und bietet `flush_submit`, `submit_wait`, `reclaim_idle` und `local_wake`. `submit_wait(None)` wartet auf Abschluss, Weckung oder Signal; `Some(d)` begrenzt die Wartezeit. Nach Tick-Installation werden nicht-null-Wartezeiten auf dieses Tick aufgerundet, ohne Tick oder bei null-Wartezeit bleibt die ursprüngliche Dauer; Timeouts über `i32::MAX` Sekunden werden gestutzt.
- `MacDriver` bietet außerdem `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` und `register_aux_drain`. Mit aktiviertem `net` stehen `ready_live_cnt` und `ready_seg_cnt` zur Verfügung; mit aktiviertem `fs` stehen `fs_pool_started` und `fs_pool` zur Verfügung.
- `AuxDrain::drain` gibt die Anzahl der in diesem Durchgang verarbeiteten Einträge zurück. `submit_wait` leert die registrierten Quellen einmal vor dem Schlummern und einmal nach der Rückkehr; dadurch müssen vom Kern-Thread eingereichte Einträge nicht auf einen Timer warten, Einträge anderer Threads treffen gemeinsam mit dem Wake-up ein.
- `MacWake` implementiert `RemoteWake`, `wake` kann aus jedem Thread aufgerufen werden. Nach Schließen des Handles wird der Aufruf zu einer No-Op; solange der Ziel-Loop aktiv ist, wird nur das geteilte Flag gesetzt, erst wenn der Ziel-Thread idle ist, wird `EVFILT_USER` ausgelöst.

### Topologie-Ermittlung und Uhr

- `MacTopo` implementiert `Topology`, liest `hw.nperflevels` sowie `hw.perflevel{level}.logicalcpu` und `hw.perflevel{level}.physicalcpu`, markiert Level 0 als Performance-Kerne und die übrigen als Effizienzkerne; bei Fehlen dieses Baums wird auf `hw.logicalcpu`, `hw.ncpu` und `hw.physicalcpu` zurückgefallen.
- `pin_current` setzt je nach Kerntyp `QOS_CLASS_USER_INTERACTIVE` oder `QOS_CLASS_UTILITY` und schreibt über `thread_affinity_policy` Cache-Affinitäts-Labels; `pin_verify` liest die Affinitätsstrategie zurück und fällt bei fehlender Kernel-Abfrage auf die QoS-Hinweise des eigenen Threads zurück.
- `probe_page_byte` liest bevorzugt `hw.pagesize`, fällt bei Fehlschlag auf `hio_buf::page_byte()` zurück, dann auf 4 KiB; `probe_low_power` liest ausschließlich `HIO_LOW_POWER` – fehlt es oder ist es `0`, ergibt sich `false`; ein Erkundungsfehler aktiviert versehentliches Busy-Polling nicht.
- `profile_env` kombiniert Basis-Seite, Low-Power und Presets zu `ProfileEnv`; macOS kennt weder NUMA noch cgroup – beide bleiben deaktiviert.
- `background_worker_init` kann direkt an `hio_exec::BlockingCfg::with_worker_init` übergeben werden; beim Erstellen von `MacDriver` wird mit demselben Primitiv der aktuelle Thread in die interaktive Klasse gesetzt. Beide nutzen `pthread_set_qos_class_np` für den aktuellen Thread – bei Fehlschlag bleibt nur die ererbte Klasse.
- `MacClock` implementiert `Clock`; `now_ns` und `mono_now_ns` lesen beide `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Diese Uhr wird über commpage bereitgestellt, die Abtauerung erfolgt ohne Syscall und bleibt über die gesamte Prozesslebensdauer monoton.
- Das `platform`-Modul existiert ausschließlich in macOS-Builds; `IS_NATIVE` ist stets wahr.

### Hardware-adaptive Stufen

- Die Seitengröße wird von `hw.pagesize` bestimmt; `io_align` entspricht `max(4 KiB, page_byte)`. Die 16-KiB-Seiten auf Apple Silicon begrenzen daher sowohl Direct-I/O-Puffer als auch Prealloc-Intervalle.
- Der Event-Loop behält standardmäßig die exakte Wartezeit des Aufrufers bei; wird ein nicht-null Tick über `new_with_tick` übergeben, werden begrenzte Timeouts auf dieses Tick aufgerundet – null-Timeout führt weiterhin nur zu einem einzigen nicht-blockierenden Scan.
- P/E-Kerne werden über `hw.perflevel*` ermittelt; bei Fehlen fällt alles auf Performance-Kerne zurück. Der Event-Loop nimmt die interaktive Klasse an, blockierende Threads können die Utility-Klasse installieren – das Setzen kann zur Laufzeit sicher fehlschlagen; bereits an einen Kern gebundene Threads behalten ihre Kernklasse.
- Low-Power wird vom Starter über `HIO_LOW_POWER` deklariert (nicht leer und ungleich `0` = aktiviert); wenn gesetzt, erzwingt das Runtime `Interrupt` und schaltet NAPI ab – das macOS-Backend rät nicht selbst auf den Akku-Zustand.

### Generische Sockets und Puffer

Erfordert das `net`-Feature.

- `UnboundSock` kapselt einen noch keinem Loop zugeordneten Deskriptor, implementiert `AsRawFd` und `AsFd`, ermöglicht über `domain` und `sock_type` die Abfrage von Protokollfamilie und -typ und kann wertweise zwischen Kernen migriert werden.
- `MacSock` ist ein vom Loop adoptierter Socket und bietet `raw_fd`, `domain`, `sock_type` sowie `AsRawFd`. Dieser Typ ist nicht thread-übergreifend; bei der Destruktion wird der Readiness-Slot freigegeben.
- `MacBufPool` und `MacManagedBuf` sind Typ-Aliase für `hio_buf::ManagedBufPool` bzw. `ManagedBuf` und teilen sich die gleiche Implementierung mit den anderen Backends. Der Pool stellt `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` und `mapped_byte_cnt` bereit; der Puffer stellt `len`, `cap`, `is_empty`, `class` und `as_slice` bereit und implementiert `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` sowie `SetLen`.
- `MacDriver` implementiert `NetDriver` und stellt `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` sowie den standardmäßigen `sock_drop` bereit. Neu erzeugte Deskriptoren werden einheitlich auf nicht-blockierend, `FD_CLOEXEC` und `SO_NOSIGPIPE` gesetzt und gemäß `SockCfg` für Adresswiederverwendung, `TCP_NODELAY`, Send- und Empfangspuffer sowie `IPV6_V6ONLY` konfiguriert. Hinzu kommen `suspend_sock` und `resume_sock`: Beim Ruhen im Leerlauf wird lediglich der Filter aus dem Haupt-Eventloop entfernt, während Handle und Bereitschaftsslot erhalten bleiben; beim Wiederaufnehmen erfolgt eine In-Platz-Wiedereinbindung, ohne erneute Übernahme oder Zuweisung des Bereitschaftszustands.
- Bei der Adresskodierung wird `sin_len` oder `sin6_len` geschrieben; beim Dekodieren wird zunächst geprüft, ob die Länge ausreicht, um die Adressfamilie und die entsprechende Variante zu decken, bevor Felder gelesen werden.

### TCP-Übertragung und Dateiübermittlung

- Bei aktiviertem `tcp`-Feature implementiert `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` und `tcp_shutdown`.
- `tcp_connect_with` ruft `connectx` auf, um das erste Paket zusammen mit dem SYN zu senden; lehnt der Kernel die Verbindung ab, wird dieser Fehler direkt nach oben weitergegeben, ohne dass ein normaler `connect`-Neuversuch den ursprünglichen Grund überschreibt. Nach Abschluss des asynchronen Verbindungsaufbaus wird anhand von `SO_ERROR` zwischen Erfolg und Ablehnung unterschieden.
- Vektorisiertes I/O verwendet `readv` und `writev`; bis zu 16 `iovec`-Einträge werden auf dem Stack platziert, darüber hinaus auf dem Heap, begrenzt durch `IOV_MAX`. `tcp_send_zc` hat auf Darwin keinen Zero-Copy-Pfad und entspricht `tcp_send`.
- `tcp_recv_managed` liest den Byte-Hinweis aus dem Readiness-Event, prüft bei Bedarf mit `FIONREAD` und einem `MSG_PEEK` und reserviert anschließend den kleinstmöglichen Pool-Block gemäß Hinweis; verfehlt der Hinweis, wird der Pool-Block freigegeben und erneut geschlummert.
- Sind `fs` und `tcp` gleichzeitig aktiviert, behält `MacDriver::send_file_fd` den Einstiegspunkt für rohe Deskriptoren bei und leitet intern an die gemeinsam genutzte Grundstruktur `send_file_range` weiter; `SendFileDriver::send_file_raw` löst den Dateihandle in einen Deskriptor auf und nutzt denselben Einstiegspunkt. Validierung, Backoff bei beschreibbaren Bits und Fehlerklassifizierung erfolgen in hio_reactor; dieses Crate führt lediglich einen einzelnen `sendfile`-Aufruf durch: Die verbleibende Menge wird auf einmal übergeben (`SendFileHost::TRANSFER_MAX` ist `u64::MAX`); Darwin liefert auch bei `EAGAIN` oder Signalunterbrechung die bereits vorangegangenen Bytes zurück, die als Fortschrittsschritt an die Grundstruktur weitergegeben werden.
- Eine Länge von null liefert vor dem Einrücken `Ok(0)` zurück: `sendfile` interpretiert dies als Senden bis zum Dateiende. Ist die Länge größer null, wird ein Offset, das die Obergrenze von `off_t` überschreitet, als `InvalidInput` gemeldet; das Intervall wird an `off_t::MAX` abgeschnitten und läuft nicht in ein negatives Offset zurück. Nach jeder Wartezeit wird der Ziel-Deskriptor neu aufgelöst; bereits geschlossene Handles geben vor dem Kernelaufruf `EBADF` zurück.

### UDP-Batch und ECN

Erfordert das `udp`-Feature.

- `MacDriver` implementiert `UdpDriver` und umfasst die synchrone Konfiguration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynchrone Einzel- und Stapel-Übertragungen (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) sowie nicht-blockierende Schnellpfade (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Die Obergrenze eines einzelnen Stapels wird durch die Stapelkapazität bestimmt. `recvmsg_x` und `sendmsg_x` werden über `dlsym(RTLD_DEFAULT, ...)` bei der ersten Nutzung im jeweiligen Eventloop-Thread einmal aufgelöst und in einer threadlokalen Variable zwischengespeichert; die Stapel-Einstiegspunkte lesen daher keine atomaren Variablen. Fehlen die Symbole oder wird `ENOSYS`, `ENOTSUP` oder `EOPNOTSUPP` zurückgegeben, erfolgt ein Paket-für-Paket-Fallback auf `recvmsg` und `sendmsg`. In einer Debug-Konfiguration erzwingt das Setzen von `HIO_MAC_UDP_NO_MSG_X` den Fallback-Pfad; Variable und Symbol werden gemeinsam einmal pro Eventloop-Thread gelesen.
- `udp_send_connected` und `try_send_connected` lassen bei bereits verbundenen Sockets die Zieladresse weg, um zu verhindern, dass XNU eine explizite Adresse mit `EISCONN` ablehnt; `udp_recv_connected` und `try_recv_connected` lassen die Quelladresse weg und geben nur die Byteanzahl zurück, was mit der verbundenen Semantik des Kernels übereinstimmt.
- `MsghdrX` wird gemäß XNU `struct msghdr_x` deklariert; Compile-Time-Assertions pinnen jede Feld-Offset des öffentlichen `msghdr` sowie Gesamtgröße und -Ausrichtung an diese Struktur.
- Die Empfangsseite liest die per-Paket-Traffic-Class über `IP_RECVTOS` oder `IPV6_RECVTCLASS` und extrahiert die unteren zwei Bits als ECN-Codepoint; `set_tos_ecn` schreibt in `IP_TOS` bzw. `IPV6_TCLASS`.
- Batch-Send auf verbundenen Sockets liest zunächst per `getpeername` die Gegenstelle ab und vergleicht sie per Paket; bei Abweichung wird `EISCONN` gemeldet, um eine stille Ignorierung der Zieladresse durch `sendmsg_x` im verbundenen Fast-Path zu vermeiden.
- `set_gro` akzeptiert die Anfrage, führt aber keine Koaleszierung aus; `gso_max_seg` liefert 1; `udp_send_gso` übergibt jedes Segment als eigenständiges Datagramm an den Batch-Aufruf.

### Unix-Domain-Sockets

Erfordert das `uds`-Feature.

- `MacDriver` implementiert `UdsDriver` und bietet `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` und `uds_shutdown`.
- Der Pfad muss ein nichtleerer Dateisystempfad sein: Abstrakte Namen mit NUL als erstem Byte werden abgelehnt; interne NULs sowie Pfade, die mit dem abschließenden NUL nicht in die `sun_path`-Länge passen, erzeugen ebenfalls einen Fehler. Bei der Kodierung wird `sun_len` geschrieben; die Länge deckt Adressfamilie, Pfad und abschließendes NUL ab.
- `uds_bind` verwendet bei `EADDRINUSE` zunächst eine Datagramm-Probe, die den Pfad verbindet: Nur veraltete Einträge, die noch Socket-Dateien sind und `ECONNREFUSED` zurückgeben, werden gelöscht und erneut versucht; aktive Listener, reguläre Dateien, Verzeichnisse und Symlinks bleiben unverändert.

### Verzögerte Freigabe von Handles

- Handles für Verzeichnis- und Mount-Überwachung werden beim Zerfall, während der Loop-Zustand ausgeliehen ist, in die threadlokale `hio_slab::DeferQueue`-Verzögerungswarteschlange übergeben und in der nächsten `submit_wait`-Runde geschlossen; die Deskriptoren bleiben bis zum Abschluss von `EV_DELETE` geöffnet, um zu verhindern, dass ein neuer Listener, der dieselbe Deskriptor-Nummer wiederverwendet, versehentlich gelöscht wird.
- `MacSignal` wird beim Zerfall, während der Loop-Zustand ausgeliehen ist, zusammen mit dem Slot und der Generationsmarkierung in die threadlokale Verzögerungswarteschlange geschoben; die nächste `submit_wait`-Runde schließt die Slot-Freigabe, `EV_DELETE` sowie das Dekrementieren der prozessweiten Arm-Zählung ab. Beim Schließen des Loops werden verbleibende Einträge der Warteschlange dieses Loops direkt verworfen, da der Herunterfahrprozess die Freigabe bereits einheitlich erledigt hat.
- Ist die Socket-Freigabe-Warteschlange leer, werden das Herabstufen der schwachen Referenz und der Owner-Vergleich übersprungen – Idle-Runden tragen diese Kosten nicht mehr.
- `MacDirWatch` erzeugt nur verzeichnisebene Dirty-Ereignisse (`name` ist leer, null Heap-Zuweisungen); der Aufrufer kombiniert `FsBulkDirDriver` für den Neuscan; das `EVFILT_VNODE` von XNU liefert keine Kinddateinamen, daher speichert der Handler weder einen Pfad noch einen Snapshot-Zustand. Wird nur `RENAME` abonniert, wird zugleich `NOTE_WRITE` für das Verzeichnis abonniert; ein Umbenennen von Einträgen im Verzeichnis erzeugt hierdurch einen `RenameTo`-Rescan-Hinweis mit leerem Namen.
- Sowohl `getfsstat` der Einhängetabelle als auch `pathconf` für jeden Einhängepunkt werden vollständig an `MacDriver::fs_pool` übergeben. Blockierende Aufrufe bei Netzwerkeinhängungen oder auf externen Volumes im Ruhezustand blockieren den Event-Loop-Thread nicht.
- Die Mount-Überwachung registriert in `mount_watch_open` zuerst `EVFILT_FS`; der erste Aufruf von `mount_watch_next` legt nur die Baseline fest. Jede weitere Runde räumt zunächst `dirty` auf, erstellt dann einen neuen Snapshot und führt einen Diff-Merge aus; erst wenn keine Änderung vorliegt, wird suspendiert. Während der Snapshot-Erstellung eintreffende Benachrichtigungen wecken die nächste Runde sofort auf, statt verschluckt zu werden. Gleichzeitige Warte am selben Handler werden nach Einreichungsreihenfolge mit Snapshot-Nummern versehen; ältere Snapshots, die nach einem neueren Snapshot wiederhergestellt würden, werden verworfen, sodass die Baseline nicht rückwärts driftet.
- Verzeichniswartungen registrieren den Waker anhand des Wartetokens: die erste Warte erfolgt inline, erst bei Konkurrenz wird lazy auf `GenSlab<Waker>` zurückgegriffen; eine Abmeldung entfernt nur die eigene Registrierung. Ein Ereignis weckt alle überlebenden Wartenden auf; `pending` wird weiterhin von genau einem Wartenden abgerufen. Mount-Warteslots registrieren `WaitSet` pro Wartendem; gleichzeitige Warte wie Abmeldungen entfernen jeweils nur die eigene Registrierung.
- `dir_watch_close` und `mount_watch_close` prüfen den Handle-Besitzer; Aufrufe über `MacDriver`-Grenzen hinweg geben `InvalidInput` zurück. Bereits konsumierte Handles werden weiterhin von ihrem Besitzer-Loop bei der Destruktion freigegeben.

### Dateioperationen und Disk-Pool

Es muss das Feature `fs` oder `watch` aktiviert sein; die Verzeichnis- und Einhängetabellenscans unter `watch` verwenden denselben Disk-Pool.

- `MacFile` bietet `raw_fd`, `AsRawFd` und `Debug`. Der Deskriptor wird als `Rc<OwnedFd>` gehalten; in-flight-Operationen halten eigene Klone; nach Future-Abbrechen und Handle-Verwerfen schließt der letzte Inhaber.
- `hio_fsblock::FsPool` wird von `MacDriver::fs_pool` auf Abruf gestartet. `submit` liefert ein `FsFuture`, `submit_batch` ein in Eingabereihenfolge sortiertes `Vec<FsFuture<R>>`; beide Ausgaben sind `(FsOutcome, R)`. `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` und `worker_qos` dienen der Beobachtung.
- `FsOp` bietet `nop`, `callback` sowie die unsicheren Konstruktoren `read_at` und `write_at`, die vom Aufrufer garantieren, dass Deskriptor und Puffer weiterleben. Wird die Future frühzeitig verworfen, wird per Ring-Slot-Cancel-Flag gekürzt; verworfene Payloads bleiben am Slot, bis der Kern-Thread die Completion-Events dringt und sie freigibt.
- Zwischen Kern- und Worker-Thread befinden sich zwei 256-Slot-Single-Producer-Single-Consumer-Ringe; jeder der beiden Indizes belegt eine 128-Byte-Cacheline. Beide der Worker-Thread vor dem Schlummern und der Kern-Thread vor dem Klingeln führen eine `SeqCst`-Sperre aus, um Speicher-/Lade-Reorderings auf ARM64 zu verhindern, die Wake-ups verpassen könnten. Worker-Threads fangen Operation-Panics ab und publizieren einen Fehler-Completion, damit der Ring-Slot nicht dauerhaft verloren geht.
- `MacDriver` implementiert `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop` sowie `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin kennt kein `O_DIRECT`; `Cap::direct_io` ist true – beim Öffnen wird `F_NOCACHE` verwendet, um den Unified-Buffer-Cache des Deskriptors zu deaktivieren; eine Ablehnung dieses Hinweises würde den Open-Aufruf scheitern lassen; `no_cache` deaktiviert den Cache nur best-effort. Normales Lesen und Schreiben werden als `pread` bzw. `pwrite` an die Worker-Threads übergeben, jeweils maximal `i32::MAX` Bytes pro Aufruf; Handles mit `O_APPEND` verwenden stattdessen `write`, da XNU bei `pwrite` die Append-Semantik verwirft.
- `file_sync` mit `SyncMode::Data` und `SyncMode::Barrier` verwendet `F_BARRIERFSYNC`, `SyncMode::Full` verwendet `F_FULLFSYNC`; wird vom Volume nicht unterstützt, wird auf `fsync` zurückgefallen. `fs_sync_dir` öffnet das Verzeichnis mit `O_DIRECTORY` und führt `F_FULLFSYNC` aus.
- `file_alloc` rundet zuerst `[off, off + len)` nach `io_align` nach außen, dann werden mit `F_PREALLOCATE` und `F_PEOFPOSMODE` Bereiche bis zum Zielende reserviert – zunächst unter Kontiguitätserfordernis, bei Fehlschlag erneut ohne Kontiguität; wenn das Aufrunden `i64::MAX` überschreitet, wird das Originalintervall für die Bereichsprüfung beibehalten; bereits außerhalb des gültigen Bereichs liegende Anfragen geben ungültige Eingabe zurück, kein Wrap-around.
- Über `F_NOCACHE` geöffnete Deskriptoren umgehen den Unified-Cache; Lese-/Schreibpuffer und Datei-Intervalle sollten auf `io_align`-Grenzen liegen – die Pufferseite wird durch `hio_buf::AlignedBuf` gewährleistet; `file_advise` schaltet sequenzielles Prefetching über `F_RDAHEAD`, `Advise::DontNeed` gibt sofort zurück.

### Nicht-macOS-Cross-Builds

Auf Nicht-macOS-Targets werden Driver-, Netz- und Dateimodule nicht kompiliert, das `platform`-Modul existiert ebenfalls nicht; die Crate behält nur ein leeres Wurzelmodul. Oberhalb kann die Workspace daher in Linux-, Windows- und anderen Umgebungen plattformübergreifend kompiliert und geprüft werden.

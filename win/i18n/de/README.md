[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Windows-Backend des hio-Runtimes, gerichtet auf die MSVC-Toolchain, direkt auf Completion Ports und Windows 11 `IoRing` implementiert; stellt dem Single-Core-Ausführungskreislauf Prozessorguppentopologie, thread-übergreifendes Wakeup, TCP, UDP, Unix Domain Sockets und Datei-Primaries bereit.

Windows Completion Ports unterscheiden keine Event-Typen; ein einzelner Warteaufruf erntet mehrere Completed Records gleichzeitig. `hio_win` erstellt für jeden Loop einen privaten Port mit Parallelitätsgrad 1 und bündelt Submission, Ernte und Wakeup in einem Thread; bei mehr als 64 logischen Prozessoren wird die Affinität nach Prozessorguppe kodiert. Die Dateischicht leitet auf Windows 11 `IoRing`-Completion-Events über `NtAssociateWaitCompletionPacket` in denselben Port ein; ältere Kernels und nicht unterstützte Operationen fallen auf Overlapped zurück.

## Kerneigenschaften

- Mehrere Prozessorgruppen: `WinTopo` liest über `GetLogicalProcessorInformationEx` Prozessorkerne, NUMA-Knoten und Gruppenaffinität aus und filtert per `GetProcessGroupAffinity` Prozessoren, die dem Prozess nicht zur Verfügung stehen; die CPU-Identifikation wird als `Gruppennummer << 6 | Bit-in-Gruppe` kodiert, beim Pinnen wird `SetThreadGroupAffinity` aufgerufen.
- Zuweisungsfreie Completion-Slots: Jede in Bearbeitung befindliche Operation belegt einen 64-Byte-, cache-line-aligned Block; die ersten 32 Bytes decken exakt das 64-Bit-`OVERLAPPED`-Struktur ab, die vom Kernel zurückgemeldete Adresse ist die Slot-Adresse; ein 4-KB-Seiten-Basisadress-Cache mappt Adressen zurück auf Slots, fremde oder abgelaufene Adressen werden ohne Dereferenzierung verworfen. Ein `GetQueuedCompletionStatusEx`-Aufruf erntet maximal 256 Records.
- Systemaufruf-freies Wakeup: `WinWake` koordiniert Sender und Ziel-Loop über ein dreizuständiges Shared-Flag (laufend, benachrichtigt, idle); läuft der Ziel-Loop oder liegt bereits eine ausstehende Benachrichtigung vor, wird nur das atomare Flag geändert; erst wenn das Ziel in den Idle-Zustand übergegangen ist, wird per `PostQueuedCompletionStatus` eine Wakeup-Record abgesetzt.
- Lazy Resolution von Extended Pointers: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` werden jeweils pro Adressfamilie einmalig pro Loop abgefragt und das Ergebnis gecacht – auch Fehler. Bei der Initialisierung werden die Adressfamilien über `XP1_IFS_HANDLES` erkundet; bei Unterstützung werden `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` und `FILE_SKIP_SET_EVENT_ON_HANDLE` gesetzt, sodass synchron abgeschlossene Operationen keine Records mehr einreichen.
- Gemanagtes Empfangen: `tcp_recv_managed` wartet zunächst per `WSARecv` mit null Bytes auf Lesbarkeit ohne Pufferbelegung; anschließend wird per `FIONREAD` die Anzahl der lesbaren Bytes abgefragt, die nächstgelegene Größenklasse ausgeliehen und in einem Durchgang eingelesen.
- UDP-Segmentierung und Koaleszenz: `UDP_SEND_MSG_SIZE` stellt Send-Side-Segmentierung (USO) bereit, maximal 512 Segmente pro Aufruf, IPv4-Payload-Obergrenze 65507 Bytes, IPv6 65487 Bytes; `UDP_RECV_MAX_COALESCED_SIZE` aktiviert Receive-Side-Koaleszenz (URO), `UDP_COALESCED_INFO` und Traffic Class werden aus dem `WSAMSG`-Control-Buffer mit Grenzwertprüfung decodiert. Beim Socket-Adoption wird per `SIO_UDP_CONNRESET` die Meldung von ICMP-Port-Unreachable-Fehlern deaktiviert.
- Unix Domain Sockets: Ab Windows 10 `AF_UNIX`-Stream-Sockets, Pfade als UTF-8 kodiert mit NUL-Terminierung; leere Pfade, abstrakte Namen, interne NUL-Bytes und überlange Pfade werden abgelehnt. Clients binden vor dem Connect eine dreibyte-leere Adresse. Bei `WSAEADDRINUSE` werden nur Socket-Dateien gelöscht, die weiterhin ein Reparse Point sind und deren Probe-Connect `WSAECONNREFUSED` zurückgibt.
- Datei- und Verzeichnis-Primaries: Auf Windows 11 übernimmt `IoRing` positionierte Lese-/Schreibzugriffe sowie Flushes; Appende, Metadaten-Operationen und ältere Kernels nutzen Overlapped; blockierende Aufrufe wie Öffnen mit Timeout, Längenanpassung, Verzeichnis-Enumeration werden an einen beim ersten Aufruf startenden Single-Thread-`FsOffload` übergeben. `TransmitFile` überträgt Dateiberichte in Sockets, max. 0x7FFF_FFFE Bytes pro Aufruf.

## Feature-Gating

| Feature        | Aktiviert  | Neue Fähigkeiten                                                                                     |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Default (leer) | Nein       | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Nein     | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`-Implementierung               |
| `tcp`      | `net`    | `TcpDriver`-Implementierung, `AcceptEx`/`ConnectEx`-Connections, vektorielle Sende-/Empfangsoperationen, gemanagtes Empfangen |
| `udp`      | `net`    | `UdpDriver`-Implementierung, Batch-Transfer (64 Pakete), USO/URO, ECN                              |
| `uds`      | `net`    | `UdsDriver`-Implementierung, `AF_UNIX`-Pfadkodierung und Bereinigung veralteter Pfade             |
| `fs`       | Nein     | `WinFile`, `IoRingSummary`, `FsDriver`-Implementierung, `IoRing`-Erkennung und `FsOffload`        |
| `signal`   | Nein     | `WinSignal`, `SignalDriver`-Implementierung, `simulate_ctrl_event`                               |

Sind `fs` und `tcp` gleichzeitig aktiviert, implementiert `WinDriver` zusätzlich `SendFileDriver` und stellt `send_file_handle` sowie `send_file_raw` bereit; die Datei-zu-Socket-Übertragung erfolgt per `TransmitFile`.

## Dateistruktur

- `src/lib.rs`: Modulorganisation, Feature-Gating und öffentliche Exporte auf Crate-Wurzelebene.
- `src/error.rs`: `WinError` und die Konvertierung nach `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, Slot-Tabelle, Seitenadress-Cache und Completion-Port-Ernte.
- `src/topo.rs`: `WinTopo`, Erkennung von Prozessorgruppen und NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: Dreizuständiges Wach-Flag und `PostQueuedCompletionStatus`-Wakeup, implementiert `WinWake`.
- `src/ioring.rs`: `IoRing`-Dynamikladung, `IoRingBridge`, `IoRingSummary` und Assoziation von Wait-Completion-Packets.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock-Extended-Cache und Adresskodierung.
- `src/tcp.rs`: `TcpDriver`-Implementierung, `AcceptEx`/`ConnectEx`, vektorielle Sende-/Empfangsoperationen, gemanagtes Empfangen und `TransmitFile`.
- `src/udp.rs`: `UdpDriver`-Implementierung, Batch-Transfer, USO/URO-Steuerbefehle und Packet-by-Packet-Fallback.
- `src/uds.rs`: `UdsDriver`-Implementierung, lokale Adresskodierung und Bereinigung veralteter Pfade.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` und Overlapped-Dateiprimaries.
- `src/signal.rs`: Konsolenevent-Abo und `WinSignal`.
- `examples/wake_cancel.rs`: Demo für thread-übergreifendes Wakeup, Auxiliary-Drain, gepufferte Submissions und Idle-Reclaim.

## Nutzung und Schnittstellen

Das folgende vollständig ausführbare Beispiel entspricht `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one Windows loop.

#[cfg(target_os = "windows")]
use std::io;

#[cfg(target_os = "windows")]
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

  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};
  use hio_win::{AuxDrain, WinClock, WinPlatform, WinTopo, mono_now_ns};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = WinPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Windows addresses at most 64 CPUs per processor group, so placement uses
    // the group-aware affinity the topology encoded into the CPU identifier.
    WinTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = WinPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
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

    let clock = WinClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel record, so the sender keeps
    // ringing until one wake record was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake record must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // No operation is staged for the kernel, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation returns every slot and abandoned payload.
    driver.reclaim_idle();
    assert_eq!(driver.live_slot_cnt(), 0, "every slot must be released");
    assert_eq!(driver.orphan_cnt(), 0, "no abandoned future may remain");
    Ok(())
  }
}

#[cfg(target_os = "windows")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "windows"))]
fn main() {}
```

### Basis-Drive und thread-übergreifendes Wakeup

- `WinPlatform` implementiert `Platform`; `probe_topo` liefert `WinTopo`; `new_driver` erzeugt einen an den aktuellen Thread gebundenen `Rc<WinDriver>` sowie einen thread-übergreifend übergebaren `WinWake`; `WinDriver::new` steht als Äquivalent zur Verfügung.
- `WinDriver` implementiert `IoDriver`: `flush_submit` leert zuerst Auxiliary-Quellen und Signal-Abwürfe, bei aktiviertem `fs` zusätzlich die Ring-Queue; `submit_wait(None)` wartet auf Completion, Wakeup oder Signal, `Some(d)` begrenzt die Wartezeit, Null-Dauer führt nur einen nicht blockierenden Ernteaufruf aus; `reclaim_idle` bereinigt Idle-Slots-Seiten, verwaiste Payloads und abgelaufene Weak-Handles; darüber hinaus stehen `has_dirty_reclaim`, `raw_poll_handle` und `local_wake` zur Verfügung.
- `WinDriver` bietet von Haus aus `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` und `nop_with_buf`; bei aktiviertem `net` zusätzlich `wsa_ext_query_cnt`.
- `AuxDrain::drain` liefert die Anzahl in dieser Runde verarbeiteter Einträge zurück. `submit_wait` leert die registrierten Quellen vor dem Kernelaufruf und nach der Rückkehr jeweils einmal; dadurch müssen vom Kern-Thread eingestellte Einträge nicht auf den Timer warten, während Einträge anderer Threads mit dem Wakeup zusammen eintreffen.
- `WinWake` implementiert `RemoteWake`; `wake` ist in jedem Thread aufrufbar. Nach Schließen des Handles wird der Aufruf zur leeren Operation; läuft der Ziel-Loop oder liegt bereits eine ausstehende Benachrichtigung vor, wird nur das Shared-Flag geändert; erst im Idle-Zustand wird eine Wakeup-Record abgesetzt. `post_cnt` zählt die tatsächlich in den Kernel eingereichten Posts.

### Topologie-Erkennung und Uhr

- `WinTopo` implementiert `Topology`, liest Prozessorkerne, NUMA-Knoten und Prozessorgruppen aus, filtert nach den dem Prozess verfügbaren Gruppen und sortiert `allowed_cpu_li` nach Knoten, physischem Kern und Nummer. `pin_current` bindet den aktuellen Thread per Gruppenaffinität, `pin_verify` liest Gruppennummer und Maske zur Kontrolle zurück.
- `WinClock` implementiert `Clock`; `now_ns` und `mono_now_ns` lesen beide den Performance Counter; die Taktung wird nur beim ersten Abfragegang gelesen und gecacht, die Umrechnung erfolgt über einen 128-Bit-Zwischenwert, um Überläufe zu vermeiden.
- Das `platform`-Modul existiert nur in Windows-Builds; `IS_NATIVE` ist stets wahr.

### Generische Sockets und Puffer

Erfordert das `net`-Feature.

- `UnboundSock` kapselt ein noch keinem Loop zugeordnetes Descriptor, implementiert `AsRawSocket` und `AsSocket`; über `domain` und `sock_type` sind Protokollfamilie und Typ abfragbar; der Wert ist thread-übergreifend migrierbar.
- `WinSock` ist ein vom Loop adoptierter Socket; bereitstehen `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` und `is_bound`; implementiert `AsRawSocket`; bei aktiviertem `tcp` zusätzlich `AsKtlsFd`. Beim Destruieren werden zuerst alle in Bearbeitung befindlichen Operationen auf diesem Handle abgebrochen, dann das Descriptor geschlossen.
- `WinBufPool` bietet `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` und `mapped_byte_cnt`; `WinManagedBuf` bietet `len`, `cap`, `is_empty`, `class`, `as_slice` und implementiert `Deref<[u8]>` sowie `AsRef<[u8]>`.
- `WinDriver` implementiert `NetDriver` und bietet `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` und `sock_close`. Alle Sockets werden überlappend, nicht vererbbar geöffnet und als blockierend deaktiviert; bei der Adoption werden sie an den Port des aktuellen Loops gebunden und gemäß `SockCfg` mit Address-Reuse, `TCP_NODELAY`, Sende-/Empfangspuffern und `IPV6_V6ONLY` konfiguriert.

### TCP-Transfer

- Nach Aktivierung des `tcp`-Features implementiert `WinDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` und `tcp_shutdown`.
- `tcp_accept_unbound` nimmt per `AcceptEx` entgegen; das neue Descriptor wird außerhalb des Ports geöffnet und kann vor der Adoption in andere Kerne migriert werden. `tcp_connect` und `tcp_connect_with` stellen per `ConnectEx` die Verbindung her; Letzterer sendet das Erstpaket mitschließend im Handshake.
- Vektor-Transfer nutzt 16 inline `WSABUF`-Einträge, darüber wird in den Heap gewechselt; `tcp_send_zc` verhält sich wie `tcp_send` – Overlapped-Senden kopiert den Aufruferpuffer nicht erneut.
- `tcp_recv_managed` wartet per `WSARecv` mit null Bytes auf Lesbarkeit, fragt per `FIONREAD` die Datenmenge ab und leiht den kleinstmöglichen Pool-Block gemäß Hinweis; wurden die Daten von einem anderen Leser konsumiert, wird der Pool-Block zurückgegeben und erneut gewartet.
- Sind `fs` und `tcp` gleichzeitig aktiviert, übergeben `WinDriver::send_file_handle` und `SendFileDriver::send_file_raw` per `TransmitFile` in Blöcken, max. 0x7FFF_FFFE Bytes pro Block; bei vorzeitigem Dateiende wird die Anzahl der bereits gesendeten Bytes zurückgeliefert.

### UDP-Batch und Segmentierung

Erfordert das `udp`-Feature.

- `WinDriver` implementiert `UdpDriver`, umfassend synchrone Konfiguration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchronen Einzel- und Batch-Transfer (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) sowie nicht blockierende Fast Paths (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Maximal 64 Datagramme pro Batch, Segmentierungssenden bis zu 512 Segmente. `gso_max_seg` liest `UDP_SEND_MSG_SIZE`, um die USO-Unterstützung des Providers zu prüfen; bei Unterstützung wird das gesamte Payload-Budget zurückgegeben, sonst 1; Fehler wegen fehlender Segmentierung oder Grenzüberschreitung triggern automatisch den Packet-by-Packet-Fallback.
- `set_gro` schaltet per `UDP_RECV_MAX_COALESCED_SIZE` die Receive-Seiten-Koaleszenz ein; Provider ohne Unterstützung ignorieren die Einstellung. Die Control-Buffer empfangener Nachrichten werden einzeln nach Länge und Offset validiert; bei Trunkierung oder Korruption wird die Decodierung abgebrochen.
- `set_tos_ecn` schreibt bei IPv4 `IP_TOS`, bei IPv6 `IPV6_TCLASS`; die Empfangsseite extrahiert die untersten zwei Bits der über `IP_RECVTOS` bzw. `IPV6_RECVTCLASS` angehängten Traffic Class als ECN-Codepunkt.
- Datagramm-Sockets werden bei der Adoption mit `SIO_UDP_CONNRESET = FALSE` konfiguriert, damit ICMP Port Unreachable nicht als `WSAECONNRESET` in nachfolgenden Empfängen erscheint; gleichzeitig wird `IP_RECVTOS` aktiviert, bei IPv6 zusätzlich `IPV6_RECVTCLASS` und `IP_RECVTOS`.

### Unix Domain Sockets

Erfordert das `uds`-Feature.

- `WinDriver` implementiert `UdsDriver` und bietet `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` und `uds_shutdown`.
- Der Pfad muss ein Dateisystempfad sein, der als UTF-8 kodiert werden kann; leere Pfade, abstrakte Namen (erstes Byte NUL), interne NUL-Bytes sowie Längen, die inklusive abschließendem NUL nicht in `sun_path` passen, werden abgelehnt.
- Windows verlangt, dass das `ConnectEx`-Zielsocket bereits eine lokale Adresse besitzt; Clients binden daher vorab eine dreibyte-leere Adresse. `AcceptEx` reserviert pro Accept vollständige Adressspeicher für beide Seiten plus den dokumentierten Puffer.
- `uds_bind` prüft bei `WSAEADDRINUSE` den Eintrag: Nur Socket-Dateien, die weiterhin ein Reparse Point sind und deren Probe-Connect `WSAECONNREFUSED` zurückgibt, werden gelöscht und erneut verschrift; aktive Listener, reguläre Dateien, Verzeichnisse und Symbol Links bleiben unverändert.

### Dateioperationen und Zero-Copy-Transfer

Erfordert das `fs`-Feature.

- `WinFile` implementiert `AsRawHandle` und `Debug`. Das Handle wird als `Rc<OwnedHandle>` gehalten; jede in Bearbeitung befindliche Operation hält ihre eigene Kopie – nach Future-Abbruch und Wert-Verwerfung schließt erst der letzte Halter das Handle.
- `WinDriver` implementiert `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` sowie `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` und `file_write_at` werden bei Verfügbarkeit in den `IoRing` eingereicht; Appende und nicht unterstützte Dateihandles nutzen Overlapped. `file_sync` bevorzugt den Ring-Flush, bei Fehler wird an `FsOffload` übergeben. `file_set_len` und `file_alloc` nutzen `SetFileInformationByHandle` mit `FileEndOfFileInfo` bzw. `FileAllocationInfo`; Letzteres vergrößert nur die Vorbelegung, aber nicht verkleinert. `file_advise` verändert keine Daten und liefert direkt Erfolg.
- `overlapped_read_at` und `overlapped_write_at` erzwingen den Completion-Port-Pfad, um die Fallback-Zweige auf Ring-fähigen Kernels testen zu können. `fs_offload_pending_cnt` und `fs_offload_orphan_cnt` beobachten unvollendete bzw. abgebrochene, aber noch nicht geerntete Aufgaben.
- `FsOffload` startet beim ersten blockierenden Dateiaufruf und führt als Single Thread Öffnen, Synchronisieren, Längenanpassung, Vorbelegung, Metadaten- und Verzeichnisoperationen aus; Aufgaben werden über einen Channel zugestellt, das Ergebnis plus ein Wakeup kehren in den Loop zurück; beim Loop-Ausstieg wird der Channel zunächst geschlossen, dann wird auf das Thread-Ende gewartet.
- `ioring_info` liefert `Option<IoRingSummary>`; darin beschreiben `version`, `sq_size`, `cq_size` sowie `can_read`, `can_write`, `can_flush`, `can_cancel` den aktuellen Ring; `ioring_sentinel_cnt` und `ioring_cqe_cnt` zählen Wakeup-Records bzw. Completion-Queue-Einträge. Ist der Ring nicht verfügbar, bleiben alle Operationen im Overlapped-Fallback.

### Konsolensignale

Erfordert das `signal`-Feature.

- `WinSignal` ist ein Konsolenevent-Abo-Handle; `WinDriver` implementiert `SignalDriver`: `signal_supported` liefert `SignalSet::SHUTDOWN`, abdeckend Interrupt, Exit, Close, Logoff und Terminate (`CTRL_CLOSE_EVENT` wird auf `SignalKind::Close` gemappt, `SignalKind::Hangup` wird ausschließlich von Unix bereitgestellt und liefert hier Nicht-Unterstützt); `signal_open` validiert die angeforderte Menge, `signal_next` wartet auf die nächste Zustellung. Das Handle referenziert den zugehörigen Loop nur schwach; nach Loop-Zerstörung liefert der Aufruf einen Fehler; die Nutzung über einen fremden Loop-Drive wird abgelehnt; `signal_close` gibt das Abo idempotent frei. Vor dem Öffnen eines neuen Handles werden historische Zustellungen geerntet – Events werden nicht erneut zugestellt.

### Nicht-Windows-Cross-Builds

Auf Nicht-Windows-Zielen werden Drive-, Netzwerk-, Datei- und Signalmodule nicht kompiliert; es werden ausschließlich `WinError` sowie `From<WinError> for io::Error` exportiert, das `platform`-Modul existiert nicht. Das übergeordnete Workspace kann somit Cross-Platform-Kompilierung und Checks unter Linux, macOS usw. abschließen.

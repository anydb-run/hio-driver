[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

De Windows-backend voor de hio-runtime, gericht op de MSVC-toolchain en rechtstreeks gebouwd op I/O-voltooiingspoorten en `IoRing` in Windows 11, biedt uitvoeringslussen op één kern primitieven voor de topologie van processorgroepen, threadoverschrijdende wake-ups, TCP, UDP, Unix-domeinsockets en bestanden.

I/O-voltooiingspoorten in Windows maken geen onderscheid tussen gebeurtenistypen; met één wachtbewerking kunnen meerdere voltooiingsrecords tegelijk worden opgehaald. `hio_win` maakt voor elke lus een privépoort met een concurrency van 1 en consolideert indiening, het ophalen van voltooiingen en wake-ups op dezelfde thread; bij meer dan 64 logische processors wordt affiniteit per processorgroep gecodeerd. In Windows 11 voegt de bestandslaag de voltooiingsgebeurtenissen van `IoRing` via `NtAssociateWaitCompletionPacket` aan dezelfde poort toe; oudere kernels en niet-ondersteunde bewerkingen vallen terug op Overlapped.

## Kernkenmerken

- Meerdere processorgroepen: `WinTopo` leest processorkernen, NUMA-nodes en groepsaffiniteit via `GetLogicalProcessorInformationEx` en filtert met `GetProcessGroupAffinity` de processors weg die niet voor het proces beschikbaar zijn; CPU-ID's worden gecodeerd als `groepsnummer << 6 | bit binnen de groep`, en bij plaatsing wordt `SetThreadGroupAffinity` aangeroepen.
- Voltooiingsslots zonder allocaties: elke lopende bewerking gebruikt een slot van 64 bytes dat op een cacheregel is uitgelijnd; de eerste 32 bytes bevatten precies een 64-bits `OVERLAPPED`, en het adres dat de kernel teruggeeft is het adres van het slot. Een cache met basisadressen van 4 KB-pagina's vertaalt adressen terug naar slots; vreemde of verlopen adressen worden direct weggegooid zonder te worden gedefereerd. Eén aanroep van `GetQueuedCompletionStatusEx` haalt maximaal 256 records op.
- Wake-up zonder systeemaanroep: `WinWake` coördineert zender en doellus via een gedeelde vlag met drie toestanden: actief, reeds genotificeerd en inactief. Als de doellus actief is of al een openstaande notificatie heeft, wordt alleen de atomische vlag gewijzigd; alleen wanneer het doel inactief is geworden, wordt met `PostQueuedCompletionStatus` een wake-uprecord gepost.
- Lui resolven van extensiepointers: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg` en `WSASendMsg` worden per adresfamilie eenmaal per lus opgevraagd en het resultaat wordt gecachet, ook bij een mislukte opvraging. Tijdens initialisatie worden de adresfamilies met `XP1_IFS_HANDLES` getest; indien ondersteund worden `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` en `FILE_SKIP_SET_EVENT_ON_HANDLE` ingesteld, zodat bij synchrone voltooiing geen records meer worden gepost.
- Beheerd ontvangen: `tcp_recv_managed` wacht eerst met een `WSARecv` van nul bytes op leesbaarheid zonder een buffer in beslag te nemen; vervolgens leest het met `FIONREAD` het aantal leesbare bytes, leent aan de hand van die hint de dichtstbijzijnde grootteklasse en leest de gegevens daarna in één keer in.
- UDP-segmentatie en -samenvoeging: `UDP_SEND_MSG_SIZE` biedt segmentatie aan verzendzijde (USO), met maximaal 512 segmenten per verzending en een payloadlimiet van 65507 bytes voor IPv4 en 65487 bytes voor IPv6; `UDP_RECV_MAX_COALESCED_SIZE` schakelt samenvoeging aan ontvangstzijde (URO) in, en `UDP_COALESCED_INFO` en de traffic class worden met grenscontroles gedecodeerd uit de controlebuffer van `WSAMSG`. Bij het adopteren van een socket wordt met `SIO_UDP_CONNRESET` het rapporteren van ICMP-port-unreachable-fouten uitgeschakeld.
- Unix-domeinsockets: `AF_UNIX`-streamsockets vanaf Windows 10, met paden die als UTF-8 worden gecodeerd en met NUL worden afgesloten; lege paden, abstracte namen, NUL's in het pad en te lange paden worden geweigerd. Een client bindt vóór het verbinden eerst een leeg adres van drie bytes. Bij `WSAEADDRINUSE` worden alleen verouderde socketbestanden verwijderd die nog steeds een reparse point zijn en waarbij een testverbinding `WSAECONNREFUSED` retourneert.
- Primitieven voor bestanden en directory's: in Windows 11 verzorgt `IoRing` positioneel lezen en schrijven en flushes; append-writes en metadata-bewerkingen, evenals bewerkingen op oudere kernels, gebruiken Overlapped. Blokkerende aanroepen zoals het openen van time-outpaden, het wijzigen van lengtes en het opsommen van directory's worden overgedragen aan de eenthreadige `FsOffload`, die bij eerste gebruik wordt gestart. `TransmitFile` stuurt een bestandsbereik naar een socket, met een limiet van 0x7FFF_FFFE bytes per overdracht.

## Feature-gating

| Featurenaam | Schakelt ook in | Nieuwe mogelijkheden |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Standaard lege feature-set | Geen | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | Geen | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`-implementatie |
| `tcp` | `net` | `TcpDriver`-implementatie, verbindingen opbouwen met `AcceptEx`/`ConnectEx`, gevectoriseerd verzenden en ontvangen, beheerde ontvangst |
| `udp` | `net` | `UdpDriver`-implementatie, batchverzending en -ontvangst van 64 pakketten, USO/URO, ECN |
| `uds` | `net` | `UdsDriver`-implementatie, `AF_UNIX`-padcodering en opruimen van verouderde paden |
| `fs` | Geen | `WinFile`, `IoRingSummary`, `FsDriver`-implementatie, `IoRing`-detectie en `FsOffload` |
| `signal` | Geen | `WinSignal`, `SignalDriver`-implementatie, `simulate_ctrl_event` |

Wanneer `fs` en `tcp` tegelijk zijn ingeschakeld, implementeert `WinDriver` bovendien `SendFileDriver` en biedt het `send_file_handle` en `send_file_raw`, die met `TransmitFile` bestanden naar sockets overbrengen.

## Bestandsindeling

- `src/lib.rs`: module-indeling, feature-gating en publieke exports op crate-rootniveau.
- `src/error.rs`: `WinError` en conversie naar `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, slottabel, cache voor pagina-adressen en het ophalen van voltooiingen uit de I/O-voltooiingspoort.
- `src/topo.rs`: `WinTopo`, detectie van processorgroepen en NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: wake-vlag met drie toestanden en wake-ups via `PostQueuedCompletionStatus`; implementeert `WinWake`.
- `src/ioring.rs`: dynamisch laden van `IoRing`, `IoRingBridge`, `IoRingSummary` en koppeling van wait-completion-pakketten.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, cache voor Winsock-extensies en adrescodering.
- `src/tcp.rs`: `TcpDriver`-implementatie, `AcceptEx`/`ConnectEx`, gevectoriseerd verzenden en ontvangen, beheerde ontvangst en `TransmitFile`.
- `src/udp.rs`: `UdpDriver`-implementatie, batchverzending en -ontvangst, USO/URO-controleberichten en terugval per pakket.
- `src/uds.rs`: `UdsDriver`-implementatie, codering van lokale adressen en opruimen van verouderde paden.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` en Overlapped-bestandsprimitieven.
- `src/signal.rs`: abonnementen op console-gebeurtenissen en `WinSignal`.
- `examples/wake_cancel.rs`: demonstratie van threadoverschrijdende wake-ups, het drainen van auxiliaire bronnen, geparkeerde indieningen en reclaim bij inactiviteit.

## Gebruik en interfaces

Het volgende volledige, uitvoerbare voorbeeld komt overeen met `examples/wake_cancel.rs`:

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

### Basisdriver en threadoverschrijdende wake-ups

- `WinPlatform` implementeert `Platform`; `probe_topo` retourneert `WinTopo`, en `new_driver` maakt een `Rc<WinDriver>` die aan de huidige thread is gebonden en een `WinWake` die tussen threads kan worden doorgegeven. `WinDriver::new` kan eveneens als equivalent worden gebruikt.
- `WinDriver` implementeert `IoDriver`: `flush_submit` draint eerst auxiliaire bronnen en signaalleveringen en flusht bij ingeschakelde `fs` ook de ringwachtrij; `submit_wait(None)` wacht op een voltooiing, wake-up of signaal, `Some(d)` beperkt de wachttijd tot `d`, en een duur van nul voert alleen eenmalig niet-blokkerend ophalen van voltooiingen uit; `reclaim_idle` ruimt vrije slotpagina's, weespayloads en verlopen zwakke hooks op. Verder zijn `has_dirty_reclaim`, `raw_poll_handle` en `local_wake` beschikbaar.
- `WinDriver` biedt bovendien `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` en `nop_with_buf`; met `net` ingeschakeld is ook `wsa_ext_query_cnt` beschikbaar.
- `AuxDrain::drain` retourneert het aantal items dat in deze ronde is verwerkt. `submit_wait` draint geregistreerde bronnen zowel vlak voordat de kernel wordt binnengegaan als na terugkeer, zodat items die door de kernthread worden gepusht niet op een timer hoeven te wachten en items van andere threads samen met de wake-up arriveren.
- `WinWake` implementeert `RemoteWake`, en `wake` kan vanuit elke thread worden aangeroepen. Nadat de handle is gesloten, wordt een aanroep een no-op; als de doellus actief is of al een openstaande notificatie heeft, wordt alleen de gedeelde vlag gewijzigd, en alleen wanneer het doel inactief is, wordt een wake-uprecord gepost. `post_cnt` telt het aantal posts dat daadwerkelijk de kernel ingaat.

### Topologiedetectie en klok

- `WinTopo` implementeert `Topology`, leest processorkernen, NUMA-nodes en processorgroepen, filtert op groepen die voor het proces beschikbaar zijn en sorteert `allowed_cpu_li` op node, fysieke kern en nummer. `pin_current` bindt de huidige thread via groepsaffiniteit, en `pin_verify` leest groepsnummer en masker terug om ze te verifiëren.
- `WinClock` implementeert `Clock`; zowel `now_ns` als `mono_now_ns` leest de prestatiemeter. De frequentie wordt alleen bij de eerste opvraging gelezen en gecachet, en de conversie gebruikt 128-bits tussenwaarden om overflow te voorkomen.
- De module `platform` bestaat alleen in Windows-builds, en `IS_NATIVE` is altijd waar.

### Algemene sockets en buffers

Vereist de `net`-feature.

- `UnboundSock` omhult een descriptor die nog niet aan een lus toebehoort, implementeert `AsRawSocket` en `AsSocket`, biedt via `domain` en `sock_type` inzicht in protocolfamilie en type en kan op waarde tussen threads worden verplaatst.
- `WinSock` is een socket die door een lus is geadopteerd en biedt `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` en `is_bound`; het implementeert `AsRawSocket` en met `tcp` ingeschakeld ook `AsKtlsFd`. Bij destructie worden eerst alle lopende bewerkingen op de handle geannuleerd en daarna wordt de descriptor gesloten.
- `WinBufPool` biedt `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` en `mapped_byte_cnt`; `WinManagedBuf` biedt `len`, `cap`, `is_empty`, `class` en `as_slice` en implementeert `Deref<[u8]>` en `AsRef<[u8]>`.
- `WinDriver` implementeert `NetDriver` en biedt `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` en `sock_close`. Alle sockets worden overlapped en niet-erfbaar geopend en op niet-blokkerend ingesteld; bij adoptie worden ze aan de poort van deze lus gekoppeld en worden adreshergebruik, `TCP_NODELAY`, verzend- en ontvangstbuffers en `IPV6_V6ONLY` toegepast volgens `SockCfg`.

### TCP-transport

- Met de `tcp`-feature ingeschakeld implementeert `WinDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` en `tcp_shutdown`.
- `tcp_accept_unbound` accepteert met `AcceptEx`; de nieuwe descriptor wordt buiten de poort geopend en kan eerst naar een andere kern worden verplaatst voordat hij wordt geadopteerd. `tcp_connect` en `tcp_connect_with` bouwen verbindingen op met `ConnectEx`; de laatste stuurt het eerste pakket met de handshake mee.
- Gevectoriseerd verzenden en ontvangen gebruikt maximaal 16 inline `WSABUF`s; daarboven wordt naar de heap overgegaan. `tcp_send_zc` is identiek aan `tcp_send`: overlapped verzenden kopieert de buffer van de aanroeper zelf niet opnieuw.
- `tcp_recv_managed` wacht met een `WSARecv` van nul bytes op leesbaarheid en leent na het uitlezen van `FIONREAD` aan de hand van die hint het kleinst passende poolblok; als een andere lezer de gegevens al heeft opgehaald, wordt het poolblok teruggegeven en opnieuw gewacht.
- Wanneer `fs` en `tcp` tegelijk zijn ingeschakeld, gebruiken `WinDriver::send_file_handle` en `SendFileDriver::send_file_raw` `TransmitFile` om gegevens in chunks over te brengen, met een limiet van 0x7FFF_FFFE bytes per chunk; als het bestand voortijdig eindigt, wordt het aantal reeds verzonden bytes geretourneerd.

### UDP-batching en -segmentatie

Vereist de `udp`-feature.

- `WinDriver` implementeert `UdpDriver`, met synchrone configuratie (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchroon verzenden en ontvangen van afzonderlijke pakketten en batches (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) en niet-blokkerende fast paths (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Een batch bevat maximaal 64 datagrammen, en gesegmenteerd verzenden gebruikt maximaal 512 segmenten. `gso_max_seg` leest `UDP_SEND_MSG_SIZE` om te bepalen of de provider USO ondersteunt; indien ondersteund wordt het volledige payloadbudget geretourneerd, anders 1. Fouten wegens ontbrekende segmentatieondersteuning of overschrijding van limieten vallen automatisch terug op verzending per pakket.
- `set_gro` gebruikt `UDP_RECV_MAX_COALESCED_SIZE` om samenvoeging bij ontvangst in of uit te schakelen; providers zonder ondersteuning negeren deze instelling. De controlebuffer van ontvangen berichten wordt item voor item op lengte en offset gevalideerd, en bij afkapping of beschadiging stopt het decoderen.
- `set_tos_ecn` schrijft voor IPv4 naar `IP_TOS` en voor IPv6 naar `IPV6_TCLASS`; aan ontvangstzijde worden de laagste twee bits van de via `IP_RECVTOS` of `IPV6_RECVTCLASS` meegeleverde traffic class als ECN-codepoint gebruikt.
- Bij adoptie van een datagramsocket voorkomt `SIO_UDP_CONNRESET = FALSE` dat ICMP-port-unreachable bij latere ontvangstbewerkingen als `WSAECONNRESET` naar boven komt; tevens wordt `IP_RECVTOS` ingeschakeld, en voor IPv6 worden bovendien `IPV6_RECVTCLASS` en `IP_RECVTOS` ingeschakeld.

### Unix-domeinsockets

Vereist de `uds`-feature.

- `WinDriver` implementeert `UdsDriver` en biedt `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` en `uds_shutdown`.
- Het pad moet een bestandssysteempad zijn dat als UTF-8 kan worden gecodeerd; lege paden, abstracte namen waarvan de eerste byte NUL is, NUL's in het pad en lengtes waarbij het pad inclusief afsluitende NUL niet in `sun_path` past, worden geweigerd.
- Windows vereist dat de doelsocket van `ConnectEx` al een lokaal adres heeft, daarom bindt de client eerst een leeg adres van drie bytes; `AcceptEx` reserveert per accept volledige adresopslag voor beide zijden plus de marge die de documentatie voorschrijft.
- Wanneer `uds_bind` `WSAEADDRINUSE` tegenkomt, controleert het de betreffende entry: alleen socketbestanden die nog steeds een reparse point zijn en waarbij een testverbinding `WSAECONNREFUSED` retourneert, worden verwijderd waarna opnieuw wordt geprobeerd; actieve listeners, gewone bestanden, directory's en symlinks blijven ongemoeid.

### Bestandsbewerkingen en zero-copy verzenden

Vereist de `fs`-feature.

- `WinFile` implementeert `AsRawHandle` en `Debug`. De handle wordt bewaard als `Rc<OwnedHandle>`, elke lopende bewerking bezit een eigen kloon, en nadat de future is geannuleerd en de waarde is weggegooid, wordt de handle nog steeds door de laatste eigenaar gesloten.
- `WinDriver` implementeert `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, evenals `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` en `fs_read_dir`.
- `file_read_at` en `file_write_at` dienen bewerkingen waar mogelijk bij `IoRing` in; append-writes en niet-ondersteunde bestandshandles gebruiken in plaats daarvan Overlapped. `file_sync` gebruikt bij voorkeur een flush via de ring en draagt de taak bij mislukking over aan `FsOffload`; `file_set_len` en `file_alloc` worden uitgevoerd met `FileEndOfFileInfo` en `FileAllocationInfo` van `SetFileInformationByHandle`, waarbij de laatste de reservering alleen vergroot en nooit verkleint; `file_advise` wijzigt geen gegevens en retourneert direct succes.
- `overlapped_read_at` en `overlapped_write_at` dwingen het pad via de I/O-voltooiingspoort af, zodat de fallbacktakken ook op kernels met ringondersteuning geforceerd kunnen worden getest. `fs_offload_pending_cnt` en `fs_offload_orphan_cnt` geven inzicht in onvoltooide taken en geannuleerde taken waarvan de voltooiing nog niet is opgehaald.
- `FsOffload` start bij de eerste blokkerende bestandsaanroep en voert met één thread openen, synchroniseren, lengte wijzigen, preallocatie en metadata- en directorybewerkingen uit; taken worden via een kanaal aangeleverd, en het voltooiingsresultaat keert met een wake-up terug naar de lus. Bij het afsluiten van de lus wordt eerst het kanaal gesloten en daarna op het einde van de thread gewacht.
- `ioring_info` retourneert `Option<IoRingSummary>`, waarin `version`, `sq_size`, `cq_size` en `can_read`, `can_write`, `can_flush` en `can_cancel` de huidige ring beschrijven; `ioring_sentinel_cnt` en `ioring_cqe_cnt` tellen wake-uprecords en voltooiingsitems. Als de ring niet beschikbaar is, blijven alle bewerkingen de Overlapped-fallback gebruiken.

### Consolesignalen

Vereist de `signal`-feature.

- `WinSignal` is een handle voor een abonnement op console-gebeurtenissen, en `WinDriver` implementeert `SignalDriver`: `signal_supported` retourneert `SignalSet::SHUTDOWN`, wat interrupt, quit, close, logoff en shutdown omvat (`CTRL_CLOSE_EVENT` wordt toegewezen aan `SignalKind::Close`; `SignalKind::Hangup` wordt alleen door Unix geleverd en geeft hier niet-ondersteund terug); `signal_open` valideert de gevraagde set en `signal_next` wacht op de volgende levering. De handle bevat alleen een zwakke verwijzing naar de bijbehorende lus, en nadat de lus is vernietigd retourneren aanroepen een fout; gebruik van de handle via de driver van een andere lus wordt geweigerd, en `signal_close` geeft het abonnement idempotent vrij. Voordat een nieuwe handle wordt geopend, worden eerdere leveringen opgehaald; gebeurtenissen worden er niet opnieuw op afgespeeld.

### Cross-builds voor niet-Windows

Voor niet-Windows-doelen worden de driver-, netwerk-, bestands- en signaalmodules niet gecompileerd; alleen `WinError` en `From<WinError> for io::Error` worden geëxporteerd, en de module `platform` bestaat evenmin. Werkruimten op een hoger niveau kunnen daardoor platformoverschrijdend compileren en controleren in omgevingen zoals Linux en macOS.

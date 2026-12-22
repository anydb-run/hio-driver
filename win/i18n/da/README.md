[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio-runtimeens Windows-backend, rettet mod MSVC-værktøjskæde, implementeret direkte på completion ports og Windows 11 `IoRing`, der leverer processorgruppe-topologi, tråd-overskrivende wake-up, TCP, UDP, Unix-domænesockets og filprimitiver til en enkelt-kernel-eksekveringsloop.

Windows' completion ports skelner ikke mellem begivenhedstyper; en enkelt vent kan høste flere fuldførte posteringer på én gang. `hio_win` opretter en privat port med concurrency 1 for hver loop, hvig konvergerer submit, høst og wake-up til samme tråd; når logiske processorer overstiger 64, kodes affinitet efter processorgruppe. Fildelen bruger på Windows 11 `IoRing`'s fuldføringsbegivenheder via `NtAssociateWaitCompletionPacket` til at feede samme port, mens ældre kernels og ikke-understøttede operationer falder tilbage til Overlapped.

## Kerneegenskaber

- Multi-processorgrupper: `WinTopo` læser processor-kerner, NUMA-noder og gruppeaffinitet via `GetLogicalProcessorInformationEx` og filtrerer processorer, der ikke er tilgængelige for processen, med `GetProcessGroupAffinity`; CPU-identifikatorer kodes som `gruppeNr << 6 | gruppeIndreBit`, og ved placering kaldes `SetThreadGroupAffinity`.
- Null-allocering fuldførelsesslots: hver pågående operation optager et 64 bytes, cache-line-justeret slot; de første 32 bytes dækker præcis en 64-bit `OVERLAPPED`, og den adresse, kernelen returnerer, er slotsadressen; en 4 KB-side-basis-cachemapning resolverer adresser tilbage til slots, mens uvedkommende eller udløbne adresser forkastes uden dereferencering. En enkelt `GetQueuedCompletionStatusEx`-kald høster højst 256 posteringer.
- Wake-up uden systemkald: `WinWake` koordinerer afsender og målopploop med et delatom flag i tre tilstande – kører, notificeret, ledig; når målloopen kører eller allerede har en ventende notifikation, ændres kun atomflaget, og kun når målet er gået i ledig tilstand,投递 en wake-up-postering via `PostQueuedCompletionStatus`.
- Lazy-resolution af udvidede pegefelter: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg` og `WSASendMsg` query'eres kun én gang pr. adressefamilie i hver loop, og resultatet caches – inklusive fejlsituationer. Ved initialisering sondes hver adressefamilie med `XP1_IFS_HANDLES`; ved support sættes `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` og `FILE_SKIP_SET_EVENT_ON_HANDLE`, så synkrone fuldførelser ikke længere leverer posteringer.
- Forvaltet modtagelse: `tcp_recv_managed` venter først på læsbarhed med en nul-bytes `WSARecv` uden at reservere buffer; herefter læses antallet af læsbare bytes med `FIONREAD`, den nærmeste størrelsesklasse lånes efter hint, og data læses ind i ét skridt.
- UDP-segmentering og fusion: `UDP_SEND_MSG_SIZE` understøtter sender-side segmentering (USO), maks. 512 segmenter pr. gang, IPv4-payload-grænse 65507 bytes, IPv6 65487 bytes; `UDP_RECV_MAX_COALESCED_SIZE` aktiverer modtager-side fusion (URO), hvor `UDP_COALESCED_INFO` og trafikkategori decodes fra `WSAMSG`-kontrolbuffere med grænsevalidering. Ved socket-adoption deaktiveres ICMP-port-ubestemmelig-fejlrapportering med `SIO_UDP_CONNRESET`.
- Unix-domænesockets: `AF_UNIX`-strømmesockets fra Windows 10, hvor stier kodes i UTF-8 og afsluttes med NUL; tomme stier, abstrakte navne, indre NUL'er og for lange stier afvises; klienten binder en 3-bytes tom adresse før opkobling. Ved `WSAEADDRINUSE` slettes kun forældede socketfiler, der stadig er reparse-points og hvor en probe-connection returnerer `WSAECONNREFUSED`.
- Fil- og katalogprimitiver: Windows 11's `IoRing` håndterer positionerede læs/skriv og flush, mens append-skriv, metadataoperationer og ældre kernels bruger Overlapped; blokerende kald som åbn-tidsovergrænser, længdeændring og katalogenumerering delegeres til den enkelttrådede `FsOffload`, der startes ved første brug. `TransmitFile` sender filintervaller til socketen, maks. 0x7FFF_FFFE bytes pr. gang.

## Feature-gating

| Feature-navn | Aktiveres samtidig | Nye evner                                                                                       |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Defaulttom feature | Ingen | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | Ingen | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`-implementeringer             |
| `tcp` | `net` | `TcpDriver`-implementering, `AcceptEx`/`ConnectEx`-opkobling, vektorudsendelse/-modtagelse, forvaltet modtagelse |
| `udp` | `net` | `UdpDriver`-implementering, batch-udsendelse/-modtagelse af 64 pakker, USO/URO, ECN             |
| `uds` | `net` | `UdsDriver`-implementering, `AF_UNIX`-stikodning og oprydning af forældede stier                  |
| `fs` | Ingen | `WinFile`, `IoRingSummary`, `FsDriver`-implementering, `IoRing`-detektion og `FsOffload`           |
| `signal` | Ingen | `WinSignal`, `SignalDriver`-implementering, `simulate_ctrl_event`                                   |

Når både `fs` og `tcp` er aktiveret, implementerer `WinDriver` yderligere `SendFileDriver` og tilbyder `send_file_handle` samt `send_file_raw`, der bruger `TransmitFile` til at overføre filer til socketen.

## Filstuktur

- `src/lib.rs`: modulorganisering, feature-gating og offentlige eksport på crate-rødder.
- `src/error.rs`: `WinError` og konvertering til `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, slottabeller, side-adresse-cache og completion-port-høst.
- `src/topo.rs`: `WinTopo`, processorgruppe- og NUMA-detektion, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: tredelte wake-flag og `PostQueuedCompletionStatus`-wake, implementerer `WinWake`.
- `src/ioring.rs`: dynamisk loading af `IoRing`, `IoRingBridge`, `IoRingSummary` og vent-completion-pakke-associering.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock-udvidelsescache og adressekodning.
- `src/tcp.rs`: `TcpDriver`-implementering, `AcceptEx`/`ConnectEx`, vektorudsendelse/-modtagelse, forvaltet modtagelse og `TransmitFile`.
- `src/udp.rs`: `UdpDriver`-implementering, batch-udsendelse/-modtagelse, USO/URO-kontrolbeskeder og pakke-for-pakke-fald.
- `src/uds.rs`: `UdsDriver`-implementering, lokaladressekodning og oprydning af forældede stier.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` og Overlapped-filprimitiver.
- `src/signal.rs`: konsollebegivenhedsabonnementer og `WinSignal`.
- `examples/wake_cancel.rs`: demonstration af tråd-overskrivende wake-up, aux-drain, staged submit og idle-reclaim.

## Brug og interface

Følgende komplet, kørbart eksempel svarer til `examples/wake_cancel.rs`:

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

### Basisdriver og tråd-overskrivende wake-up

- `WinPlatform` implementerer `Platform`, `probe_topo` returnerer `WinTopo`, og `new_driver` opretter en `Rc<WinDriver>` bundet til den aktuelle tråd samt en tråd-overskrivende overførbare `WinWake`; `WinDriver::new` er ækvivalent og tilgængelig.
- `WinDriver` implementerer `IoDriver`: `flush_submit` dræner først aux-kilder og signal-posteringer, og når `fs` er aktiveret, flushes ringpallen dernæst; `submit_wait(None)` venter på fuldførelse, wake-up eller signal, `Some(d)` begrænser ventetid, nul ventetid udfører kun en enkelt ikke-blokerende høst; `reclaim_idle` rekvirerer idle slot-sider, orfanlast og udløbne svage hooks; derudover tilgængelige: `has_dirty_reclaim`, `raw_poll_handle` og `local_wake`.
- `WinDriver` medbringer `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` og `nop_with_buf`; med `net` aktiveret tilbydes yderligere `wsa_ext_query_cnt`.
- `AuxDrain::drain` returnerer antallet af elementer behandlet i den aktuelle runde. `submit_wait` dræner de registrerede kilder én gang før indgang til kernel og én gang efter returnering, så elementer pushet af kerne-tråden ikke behøver at vente på en timer, mens elementer pushet af andre tråde når frem med wake-up.
- `WinWake` implementerer `RemoteWake`, og `wake` kan kaldes fra vilken tråd. Efter handle lukning bliver kaldet en no-op; når målloopen kører eller allerede har en ventende notifikation, ændres kun det delte flag, og kun når målet er ledigt,投递 en wake-up-postering. `post_cnt` tæller de posteringer, der faktisk ankom kernelen.

### Topoloidetektion og ur

- `WinTopo` implementerer `Topology`, læser processor-kerner, NUMA-noder og processorgrupper, filtrerer efter processens tilgængelige grupper og sorterer `allowed_cpu_li` efter node, fysisk ker og nummer. `pin_current` binder den aktuelle tråd med gruppeaffinitet, og `pin_verify` læser gruppenummer og maske tilbage for validering.
- `WinClock` implementerer `Clock`, og både `now_ns` og `mono_now_ns` læser fra performance-counteren; frekvensen læses kun ved første query og caches, og konverteringen bruger et 128-bit mellemresultat for at undgå overflow.
- `platform`-modulet eksisterer kun i Windows-byggerier, og `IS_NATIVE` er konstant sand.

### Generelle sockets og buffere

Kræver `net`-feature aktiveret.

- `UnboundSock` inkapsulerer deskriptorer, der endnu ikke er tilskrevet en loop, implementerer `AsRawSocket` og `AsSocket`, giver adgang til protokolfamilie og type via `domain` og `sock_type`, og kan migreres værdibaseret over tråde.
- `WinSock` er en socket, der er adopteret af en loop, og tilbyder `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` og `is_bound`, implementerer `AsRawSocket`; med `tcp` aktiveret implementeres yderligere `AsKtlsFd`. Ved destrukt afsluttes alle pågående operationer på henholdshandle, hvorefter deskriptoren lukkes.
- `WinBufPool` tilbyder `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` og `mapped_byte_cnt`; `WinManagedBuf` tilbyder `len`, `cap`, `is_empty`, `class`, `as_slice` og implementerer `Deref<[u8]>` samt `AsRef<[u8]>`.
- `WinDriver` implementerer `NetDriver` og tilbyder `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` og `sock_close`. Alle sockets åbnes som overlappede, non-inheritable og ikke-blokerende; ved adoptions bindes de til loopens port, og `SockCfg` anvendes til at konfigurere adressegennemgang, `TCP_NODELAY`, udsendelses-/modtagelsesbuffere og `IPV6_V6ONLY`.

### TCP-overførsel

- Med `tcp` aktiveret implementerer `WinDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- `tcp_accept_unbound` modtager via `AcceptEx`; den nye deskriptor åbnes uden for porten og kan migreres til en anden kerne før adoptions. `tcp_connect` og `tcp_connect_with` opretter forbindelse med `ConnectEx`; sidstnævnte sender den første pakke sammen med håndtryk.
- Vektorudsendelse/-modtagelse grænser til 16 inline `WSABUF`-elementer; ud over det flyttes til heap. `tcp_send_zc` adfører som `tcp_send` – overlapped send kopierer ikke længere kallerens buffer.
- `tcp_recv_managed` venter på læsbarhed med en nul-bytes `WSARecv`, læser `FIONREAD` og låner derefter den mindste mulige poolblok efter hint; hvis data er optaget af en anden læser, returneres poolblokken, og der ventes igen.
- Når både `fs` og `tcp` er aktiveret, bruger `WinDriver::send_file_handle` og `SendFileDriver::send_file_raw` `TransmitFile` til blokvis overførsel med maks. 0x7FFF_FFFE bytes pr. blok; hvis filen afslutter tidligt, returneres antallet af sendte bytes.

### UDP-batch og segmentering

Kræver `udp`-feature aktiveret.

- `WinDriver` implementerer `UdpDriver` med synkron konfiguration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynkron enkelt-pakke- og batch-udsendelse/-modtagelse (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) samt ikke-blokerende hurtigstier (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Maks. 64 datagram pr. batch, maks. 512 segmenter ved segmenteret udsendelse. `gso_max_seg` læser `UDP_SEND_MSG_SIZE` for at vurdere, om provideren understøtter USO; ved support returneres hele payload-budgettet, ellers 1. Fejl ved manglende segmenteringsunderstøttelse eller overskridelse falder automatisk tilbage til pakke-for-pakke-udsendelse.
- `set_gro` slår modtagerside-fusion til/fra via `UDP_RECV_MAX_COALESCED_SIZE`; providerer, der ikke understøtter det, ignorerer indstillingen. Kontrolbuffere i modtagne beskeder valideres stk for stk efter længde og offset; truncering eller korrupt data stopper decoding.
- `set_tos_ecn` skriver `IP_TOS` for IPv4 og `IPV6_TCLASS` for IPv6; modtageren udtrækker de to laveste bits fra den vedhæftede trafikkategori via `IP_RECVTOS` eller `IPV6_RECVTCLASS` som ECN-kodepunkt.
- Datagramsockets deaktiverer ved adoptions ICMP-port-ubestemmelig-fejlrapportering med `SIO_UDP_CONNRESET = FALSE`, så den ikke manifestere sig som `WSAECONNRESET` ved efterfølgende modtagelse; samtidig aktiveres `IP_RECVTOS`, og for IPv6 yderligere `IPV6_RECVTCLASS` og `IP_RECVTOS`.

### Unix-domænesockets

Kræver `uds`-feature aktiveret.

- `WinDriver` implementerer `UdsDriver` og tilbyder `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`.
- Stierne skal være filsystemstier, der kan kodes i UTF-8; tomme stier, abstrakte navne med NUL som første byte, indre NUL'er og længder, der sammen med afsluttende NUL ikke passer i `sun_path`, afvises.
- Windows kræver, at `ConnectEx`'s målssocket allerede har en lokal adresse, så klienten binder en 3-bytes tom adresse først; `AcceptEx` reserverer fuld adresseoplagring for begge sider ved hver accept samt den dokumenterede margen.
- `uds_bind` undersøger ved `WSAEADDRINUSE` den pågældende indtastning: kun socketfiler, der stadig er reparse-points og hvor en probe-connection returnerer `WSAECONNREFUSED`, slettes og forsøges igen; aktive lyttere, almindelige filer, kataloger og symlinks forbliver uberørte.

### Filoperationer og zero-copy-udsendelse

Kræver `fs`-feature aktiveret.

- `WinFile` implementerer `AsRawHandle` og `Debug`. Hendles lagres som `Rc<OwnedHandle>`, hvor hver pågående operation holder sin egen klon; efter future afslutning og værdiens bortkastelse lukkes han af den sidste indehaver.
- `WinDriver` implementerer `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` og `file_write_at` sendes til `IoRing` når tilgængelig, mens append-skriv og henholdsvis filhender bruger Overlapped; `file_sync` foretrækker ring-flush og falder tilbage til `FsOffload` ved fejl; `file_set_len` og `file_alloc` udføres via `SetFileInformationByHandle`'s `FileEndOfFileInfo` og `FileAllocationInfo`, hvor sidstnævnte kun udvider forbeholdet uden at mindske; `file_advise` ændrer ikke data og returnerer direkte succes.
- `overlapped_read_at` og `overlapped_write_at` tvinges over completion-port-stien for at verificere fald-brancher på ring-undersøttende kernels. `fs_offload_pending_cnt` og `fs_offload_orphan_cnt` overvåger henholdsvis afsluttede men ikke høstede opgaver.
- `FsOffload` startes ved første blokerende filkald, kører enkelttrådet og udfører åbning, synkronisering, længdeændring, forbehold, metadata og katalogoperationer; opgaver sendes via kanal, og fuldførte resultater samt en wake-up returneres til loop, der ved afslutning først lukker kanalen og derefter venter på trådens afslutning.
- `ioring_info` returnerer `Option<IoRingSummary>`, hvor `version`, `sq_size`, `cq_size` samt `can_read`, `can_write`, `can_flush`, `can_cancel` beskriver den aktuelle ring; `ioring_sentinel_cnt` og `ioring_cqe_cnt` tæller henholdsvis wake-up-posteringer og fuldførte elementer. Når ringen er utilgængelig, forbliver alle operationer på Overlapped-fald.

### Konsol-signaler

Kræver `signal`-feature aktiveret.

- `WinSignal` er et konsollebegivenheds-abonnementshandle; `WinDriver` implementerer `SignalDriver`: `signal_supported` returnerer `SignalSet::SHUTDOWN`, dækker interrupt, exit, close, logout og terminate (`CTRL_CLOSE_EVENT` mapper til `SignalKind::Close`, `SignalKind::Hangup` leveres kun af Unix og returneres som ikke-understøttet her); `signal_open` validerer den anmodede sæt, `signal_next` venter på næste levering. Hendles refererer kun svagt til tilhørende loop; efter loopens ødelæggelse returner kald fejl; brug af henholdsvis handle via en anden loop's driver afvises, `signal_close` er idempotent og frigør abonnementet. Før et nyt handle åbnes, høstes historiske leveringer, så begivenheder ikke genafspilles på det.

### Ikke-Windows krydscompile

På ikke-Windows-mål compileres driver-, netværks-, fil- og signalmoduler ikke; kun `WinError` samt `From<WinError> for io::Error` eksporteres, og `platform`-modulet findes ikke. Overliggende workspaces kan derfor gennemføre krydsplattformkompilering og -kontrol i miljøer som Linux, macOS m.fl.

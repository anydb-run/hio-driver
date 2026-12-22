[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Windows-serverdelen för hio-körtiden, avsedd för MSVC-verktygskedjan, implementerad direkt ovanpå slutförandeportar och Windows 11 `IoRing`, och tillhandahåller processorgruppstopologi, väckning mellan trådar, TCP, UDP, Unix-domänsockets och filprimitiver för enkärniga exekveringsslingor.

Windows slutförandeportar skiljer inte på händelsetyper, och en enda väntan kan hämta flera slutförandeposter samtidigt. `hio_win` skapar en privat port med samtidighetsgrad 1 för varje slinga och samlar inlämning, hämtning och väckning i samma tråd; när det finns fler än 64 logiska processorer kodas affiniteten per processorgrupp. Filskiktet för på Windows 11 in `IoRing`:s slutförandehändelser i samma port via `NtAssociateWaitCompletionPacket`, medan äldre kärnor och operationer som inte stöds faller tillbaka på Overlapped.

## Kärnegenskaper

- Flera processorgrupper: `WinTopo` läser processorkärnor, NUMA-noder och gruppaffinitet via `GetLogicalProcessorInformationEx` och filtrerar bort processorer som inte är tillgängliga för processen med `GetProcessGroupAffinity`; CPU-identifierare kodas som `gruppnummer << 6 | bit inom gruppen`, och `SetThreadGroupAffinity` anropas vid placering.
- Allokeringsfria slutförande-slots: varje pågående operation upptar en 64 byte stor, cachelinjejusterad slot, vars första 32 byte exakt täcker 64-bitars `OVERLAPPED`, och adressen som kärnan returnerar är slotens adress; en cache över basadresser för 4 KB-sidor löser adressen tillbaka till sloten, och främmande eller föråldrade adresser kasseras direkt utan att avrefereras. Ett anrop till `GetQueuedCompletionStatusEx` hämtar som mest 256 poster.
- Väckning utan systemanrop: `WinWake` samordnar avsändaren och målslingan via en delad flagga med tre tillstånd – körs, notifierad och vilande; när målslingan körs eller redan har en väntande notifiering ändras endast den atomära flaggan, och först när målet har gått in i viloläge postas en väckpost med `PostQueuedCompletionStatus`.
- Lat upplösning av tilläggspekare: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg` och `WSASendMsg` slås upp en gång per adressfamilj inom varje slinga och resultatet cachas, även misslyckanden. Vid initiering undersöks varje adressfamilj med `XP1_IFS_HANDLES`, och när det stöds sätts `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` och `FILE_SKIP_SET_EVENT_ON_HANDLE`, så att synkrona slutföranden inte längre postar några poster.
- Hanterad mottagning: `tcp_recv_managed` väntar först på läsbarhet med en nollbytes-`WSARecv` utan att ta någon buffert i anspråk; därefter läses antalet läsbara byte med `FIONREAD`, den närmaste storleksklassen lånas enligt tipset, och datan läses in i ett enda svep.
- UDP-segmentering och sammanslagning: `UDP_SEND_MSG_SIZE` ger segmentering på sändarsidan (USO), högst 512 segment per gång, med en nyttolastgräns på 65507 byte för IPv4 och 65487 byte för IPv6; `UDP_RECV_MAX_COALESCED_SIZE` aktiverar sammanslagning på mottagarsidan (URO), och `UDP_COALESCED_INFO` samt trafikklass avkodas från `WSAMSG`:s kontrollbuffert med gränsvalidering. När en socket adopteras stängs rapporteringen av ICMP-fel om oåtkomlig port av med `SIO_UDP_CONNRESET`.
- Unix-domänsockets: strömmande `AF_UNIX`-sockets från och med Windows 10, där sökvägen kodas som UTF-8 och avslutas med NUL; tomma sökvägar, abstrakta namn, inbäddade NUL och för långa sökvägar avvisas. Klienten binder en tom trebytesadress innan den ansluter. Vid `WSAEADDRINUSE` tas endast inaktuella socketfiler bort som fortfarande är omreferenspunkter och vars testanslutning returnerar `WSAECONNREFUSED`.
- Fil- och katalogprimitiver: Windows 11:s `IoRing` sköter positionsstyrda läsningar och skrivningar samt flush, medan tilläggsskrivningar, metadataoperationer och äldre kärnor går via Overlapped; blockerande anrop som att öppna sökvägar med tidsgräns, ändra längd och räkna upp kataloger lämnas till den entrådiga `FsOffload`, som startas vid första användningen. `TransmitFile` skickar ett filintervall till en socket, med högst 0x7FFF_FFFE byte per gång.

## Styrning via features

| Feature-namn | Aktiverar även | Nya möjligheter |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Standard: inga features | Inga | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | Inga | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, implementation av `NetDriver` |
| `tcp` | `net` | Implementation av `TcpDriver`, anslutningsupprättande med `AcceptEx`/`ConnectEx`, vektoriserad sändning/mottagning, hanterad paketmottagning |
| `udp` | `net` | Implementation av `UdpDriver`, satsvis sändning/mottagning av 64 paket, USO/URO, ECN |
| `uds` | `net` | Implementation av `UdsDriver`, `AF_UNIX`-sökvägskodning och återvinning av inaktuella sökvägar |
| `fs` | Inga | `WinFile`, `IoRingSummary`, implementation av `FsDriver`, `IoRing`-undersökning och `FsOffload` |
| `signal` | Inga | `WinSignal`, implementation av `SignalDriver`, `simulate_ctrl_event` |

När både `fs` och `tcp` är aktiverade implementerar `WinDriver` dessutom `SendFileDriver` och tillhandahåller `send_file_handle` och `send_file_raw`, som använder `TransmitFile` för att överföra filer till sockets.

## Fillayout

- `src/lib.rs`: modulorganisation, styrning via features och publika exporter från crate-roten.
- `src/error.rs`: `WinError` och konvertering till `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, slottabell, cache för sidadresser och hämtning från slutförandeporten.
- `src/topo.rs`: `WinTopo`, identifiering av processorgrupper och NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: tretillståndsflagga för vakenhet och väckning med `PostQueuedCompletionStatus`, implementerar `WinWake`.
- `src/ioring.rs`: dynamisk inläsning av `IoRing`, `IoRingBridge`, `IoRingSummary` och associering av wait completion-paket.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, cache för Winsock-tillägg och adresskodning.
- `src/tcp.rs`: implementation av `TcpDriver`, `AcceptEx`/`ConnectEx`, vektoriserad sändning/mottagning, hanterad paketmottagning och `TransmitFile`.
- `src/udp.rs`: implementation av `UdpDriver`, satsvis sändning/mottagning, USO/URO-kontrollmeddelanden och återfall till paket för paket.
- `src/uds.rs`: implementation av `UdsDriver`, kodning av lokala adresser och återvinning av inaktuella sökvägar.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` och Overlapped-filprimitiver.
- `src/signal.rs`: prenumeration på konsolhändelser och `WinSignal`.
- `examples/wake_cancel.rs`: demonstration av väckning mellan trådar, tömning av hjälpkällor, mellanlagrad inlämning och återvinning vid viloläge.

## Användning och gränssnitt

Följande fullständiga och körbara exempel motsvarar `examples/wake_cancel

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

### Grundläggande drivrutin och väckning mellan trådar

- `WinPlatform` implementerar `Platform`, `probe_topo` returnerar `WinTopo`, och `new_driver` skapar en `Rc<WinDriver>` bunden till aktuell tråd samt en `WinWake` som kan skickas mellan trådar; `WinDriver::new` är ett ekvivalent alternativ.
- `WinDriver` implementerar `IoDriver`: `flush_submit` tömmer först hjälpkällor och signaldistribution, och när `fs` är aktiverat sköljer den sedan den ringformade köön; `submit_wait(None)` väntar på slutförande, väckning eller signal, `Some(d)` begränsar väntetid, och nolltid gör en enda icke-blockerande hämtning; `reclaim_idle` återvinner inaktiva slot-sidor, föräldralösa nyttolaster och föråldrade svaga hooks; tillhandahåller även `has_dirty_reclaim`, `raw_poll_handle` och `local_wake`.
- `WinDriver` har inbyggt `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` och `nop_with_buf`; när `net` är aktiverat tillhandahålls dessutom `wsa_ext_query_cnt`.
- `AuxDrain::drain` returnerar antalet objekt som hanterats under rundan. `submit_wait` tömmer registrerade källor en gång före intrytning i kärnan och en gång vid retur, så objekt som kärntråden skjuter in behöver inte vänta på en timer, medan objekt som andra trådar skjuter in anländer tillsammans med väckningen.
- `WinWake` implementerar `RemoteWake`, och `wake` kan anropas från valfri tråd. Efter att handtaget stängts blir anropet en tom operation; när målslingan körs eller redan har en väntande notifiering ändras endast den delade flaggan, och först när målet är i viloläge postas en väckpost. `post_cnt` räknar antalet distributioner som faktiskt har trängt in i kärnan.

### Topologiidentifiering och klocka

- `WinTopo` implementerar `Topology`, läser processorkärnor, NUMA-noder och processorgrupper, filtrerar enligt processens tillgängliga grupper och sorterar `allowed_cpu_li` efter nod, fysisk kärna och nummer. `pin_current` binder aktuell tråd via gruppaffinitet, och `pin_verify` läser tillbaka gruppnummer och mask för validering.
- `WinClock` implementerar `Clock`, där både `now_ns` och `mono_now_ns` läser prestandaräknaren; frekvensen läses och cachas endast vid första efterfrågan, och omvandlingen använder ett 128-bitars mellanvärde för att undvika överskridning.
- Modulen `platform` existerar endast i Windows-byggen, och `IS_NATIVE` är alltid sant.

### Allmänna sockets och buffertar

Kräver att `net`-featuret är aktiverat.

- `UnboundSock` kapslar in ett deskriptor som ännu inte tillhör någon slinga, implementerar `AsRawSocket` och `AsSocket`, där `domain` och `sock_type` visar protokollfamilj respektive typ, och kan flyttas som värde mellan trådar.
- `WinSock` är en socket som redan har adopterats av en slinga, och tillhandahåller `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` samt `is_bound`, och implementerar `AsRawSocket`; när `tcp` är aktiverat implementeras dessutom `AsKtlsFd`. Vid destrukturering avstannas först alla pågående operationer på handtaget, och sedan stängs deskriptorn.
- `WinBufPool` tillhandahåller `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` och `mapped_byte_cnt`; `WinManagedBuf` tillhandahåller `len`, `cap`, `is_empty`, `class`, `as_slice` och implementerar `Deref<[u8]>` samt `AsRef<[u8]>`.
- `WinDriver` implementerar `NetDriver` och tillhandahåller `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` samt `sock_close`. Alla sockets öppnas i överlappande, icke-arvbara läge och sätts till icke-blockerande; vid adaption bindes de till slingans port och `SockCfg` tillämpar adressåteranvändning, `TCP_NODELAY`, sänd-/mottagsbuffertar samt `IPV6_V6ONLY`.

### TCP-overföring

- När `tcp`-featuret är aktiverat implementerar `WinDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` samt `tcp_shutdown`.
- `tcp_accept_unbound` accepterar via `AcceptEx`, där den nya deskriptorn öppnas utanför porten och kan först flyttas till en annan kärna innan adaption; `tcp_connect` och `tcp_connect_with` upprättar anslutning med `ConnectEx`, varvid senare skickar första paketet tillsammans med växlningen.
- Vektoriserad sändning/mottagning är begränsad till 16 inlinjade `WSABUF`; vid överskridning flyttas data till堆en. `tcp_send_zc` är identiskt med `tcp_send` – överlappande sändning kopierar inte längre anroparens buffert i sig.
- `tcp_recv_managed` väntar på läsbarhet med en nollbytes-`WSARecv`, läser sedan `FIONREAD` och lånar den minst storleksklassen från poolen enligt tipset; om data har tagits av en annan läsare returneras poolblocket och väntningen påbörjas igen.
- När både `fs` och `tcp` är aktiverade använder `WinDriver::send_file_handle` samt `SendFileDriver::send_file_raw` `TransmitFile` för blockvis överföring, med högst 0x7FFF_FFFE byte per block; om filen slutar för tidigt returneras antalet skickade byte.

### UDP-satsvis hantering och segmentering

Kräver att `udp`-featuret är aktiverat.

- `WinDriver` implementerar `UdpDriver`, med synkron konfiguration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynkron enkel- och satsvis sändning/mottagning (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) samt icke-blockerande snäppvägar (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- En sats får som mest 64 dataagram, och segmenterad sändning omfattar högst 512 segment. `gso_max_seg` läser `UDP_SEND_MSG_SIZE` för att avgöra om providern stöder USO; vid stöd returneras hela nyttolastbudgeten, annars 1; fel för ogiltig segmentering eller överskriden gräns faller automatiskt tillbaka till paket-för-paket-sändning.
- `set_gro` aktiverar mottagssammanfogning via `UDP_RECV_MAX_COALESCED_SIZE`; om providern inte stöder det ignoreras inställningen. Kontrollbufferten i mottagna meddelanden valideras stegvis enligt längd och offset, och vid avhugg eller korruption avbryts avkodningen.
- `set_tos_ecn` skriver `IP_TOS` för IPv4 och `IPV6_TCLASS` för IPv6; mottagaren extraherar de två lägre bitarna ur trafikklassen som bilaggs via `IP_RECVTOS` eller `IPV6_RECVTCLASS` som ECN-kodpunkt.
- Dataagram-sockets sätter `SIO_UDP_CONNRESET = FALSE` vid adaption för att förhindra att ICMP port-unreachable ytrar sig som `WSAECONNRESET` i påföljande mottagning; `IP_RECVTOS` aktiveras samtidigt, och för IPv6 tillkommer `IPV6_RECVTCLASS` och `IP_RECVTOS`.

### Unix-domänsockets

Kräver att `uds`-featuret är aktiverat.

- `WinDriver` implementerar `UdsDriver` och tillhandahåller `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` samt `uds_shutdown`.
- Sökvägen måste vara en filsystemssökväg som kan kodas som UTF-8; tomma sökvägar, abstrakta namn med NUL som första byte, inbäddade NUL samt längder som tillsammans med avslutande NUL inte ryms i `sun_path` avvisas.
- Windows kräver att målsoken för `ConnectEx` redan har en lokal adress, så klienten binder en tom trebytesadress först; vid varje accept med `AcceptEx` reserveras fullständigt adresslagringsutrymme för båda sidor samt den dokumenterade marginalen.
- Vid `WSAEADDRINUSE` i `uds_bind` kontrolleras posten: endast socketfiler som fortfarande är omreferenspunkter och vars testanslutning returnerar `WSAECONNREFUSED` raderas och försöks på nytt; aktiva lyssnare, vanliga filer, kataloger och symbolslingar kvarstår orörda.

### Filoperationer och zero-copy-sändning

Kräver att `fs`-featuret är aktiverat.

- `WinFile` implementerar `AsRawHandle` och `Debug`. Handtaget sparas som `Rc<OwnedHandle>`, varje pågående operation håller sin egen kopia, och efter att framtiden har avbrutits och värdet slängts stängs handtaget av den sista hållaren.
- `WinDriver` implementerar `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` och `file_write_at` lämnas in till `IoRing` när det är tillgängligt, medan tilläggsskrivningar och filhandtag som inte stöds går via Overlapped; `file_sync` föredrar ringflush och vid fel överlämnas till `FsOffload`; `file_set_len` och `file_alloc` slutförs med `SetFileInformationByHandle` respektive `FileEndOfFileInfo` och `FileAllocationInfo`, varvid senare endast expanderar reservutrymmet utan att krympa; `file_advise` ändrar inte data och returnerar omedelbart framgång.
- `overlapped_read_at` och `overlapped_write_at` tvingas genom slutförandeportens väg, vilket underlättar verifiering av återfallet på en kärna som stöder ring. `fs_offload_pending_cnt` och `fs_offload_orphan_cnt` övervakar respektive ongenomförda och avbrutna men inte hämtade uppgifter.
- `FsOffload` startas vid det första blockerande filanropet och exekverar i en tråd: öppning, synkronisering, längdändring, förreservering, metadata- och katalogoperationer. Uppgifter levereras via kanal, slutföringsresultat och en väckning returneras till slingan, och vid slingans avlutning stängs kanalen före väntan på trådens avslutning.
- `ioring_info` returnerar `Option<IoRingSummary>` där `version`, `sq_size`, `cq_size` samt `can_read`, `can_write`, `can_flush`, `can_cancel` beskriver den aktuella ringen; `ioring_sentinel_cnt` och `ioring_cqe_cnt` räknar väckposter respektive slutförandeinträden. När ringen inte är tillgänglig kvarstår alla operationer i Overlapped-återfallet.

### Konsolsignaler

Kräver att `signal`-featuret är aktiverat.

- `WinSignal` är ett prenumerationshandtag för konsolhändelser, och `WinDriver` implementerar `SignalDriver`: `signal_supported` returnerar `SignalSet::SHUTDOWN`, vilket täcker avbrott, avslutning, stängning, inloggningsslut och terminering (`CTRL_CLOSE_EVENT` kartläggs som `SignalKind::Close`, medan `SignalKind::Hangup` endast tillhandahålls av Unix och här returneras som ej stött); `signal_open` validerar den begärda mängden, och `signal_next` väntar på nästa distribution. Handtaget refererar endast svagt till sin slinga – anrop efter slingans destruction returnerar fel; att använda handtaget via en annan slingas drivrutin avvisas, och `signal_close` är en idempotent uppsägning av prenumerationen. Vid öppning av nytt handtag hämtas tidigare distributioner först, så händelser speglas inte in på det.

### Cross-compile utanför Windows

På icke-Windows-mål kompileras inte moduler för drivrutin, nätverk, filer eller signaler; endast `WinError` samt `From<WinError> for io::Error` exporterar, och `platform`-modulen finns inte. Överliggande arbetsutrymen kan därmed slutföra plattformsoberoende kompilerings- och kontroller i miljöer som Linux och macOS.

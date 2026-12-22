[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio runtime Windows aizmugurē, vērsta uz MSVC instrumentu ķēdi, tieši balstīta uz pabeiguma portu un Windows 11 `IoRing` implementāciju; vienkodola izpildes ciklam nodrošina procesoru grupu topoloģiju, stieples starpējā atmodu, TCP, UDP, Unix domēna sprautas un failu primitīvus.

Windows pabeiguma porti neatšķir notikumu tipus — vienā gaidīšanas darbā var tikt novākti vairāki pabeigšanas ieraksti. `hio_win` katram ciklam izveido privātu portu ar konkurenti 1, saskaņojot iesniegšanu, novākšanu un atmodu vienā stieplē; ja loģisko procesoru skaits pārsniedz 64, afinitāte tiek kodēta pēc procesoru grupām. Failu slānis Windows 11 sistēmā `IoRing` pabeigšanas notikumus caur `NtAssociateWaitCompletionPacket` izplūst tajā pašā portā; vecajām kodolsistēmām un neatbalstītām darbībām tiek izmantots Overlapped atpakaļējo ceļš.

## Galvenās iezīmes

- Daudzprocesoru grupas: `WinTopo` ar `GetLogicalProcessorInformationEx` lasa procesoru kodolus, NUMA mezglus un grupas afinitāti, un ar `GetProcessGroupAffinity` filtrē procesam pieejamos procesorus; CPU identifikators tiek kodēts kā `grupas_numurs << 6 | grupas_biti`, un novietošanas laikā tiek izsaukts `SetThreadGroupAffinity`.
- Nulles piešķiršanas pabeigšanas sloti: katrai darba gaitā esošajai operācijai tiek piešķirts 64 bajtu, kešatmiņas rindas līdzsvarots slots; pirmie 32 bajti precīzi aptver 64 bitu `OVERLAPPED`, un kodola atgrieztā adrese ir tieši slotu adrese; 4 KB lapas pamadreses kešatmiņa atgriež adresi atpakaļ uz slotu, svešas vai beigušās derīguma laika adreses tiek tieši izmestas, neizmantojot atskaņu. Viena `GetQueuedCompletionStatusEx` reizi var novākt līdz 256 ierakstiem.
- Sistēmas izsaukuma bez atmošanās: `WinWake` ar trīs stāvokļu (darbojas, paziņots, brīvs) kopīgo pazīmi saskaņo nosūtītāju un mērķa ciklu; ja mērķa cikls darbojas vai jau ir gaidāms paziņojums, tiek mainīta tikai atomārā pazīme, un `PostQueuedCompletionStatus` atmodas ieraksts tiek piegādāts tikai tad, ja mērķis ir kļuvis brīvs.
- Paplašināto rādītāju vēla rezolūcija: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg` un `WSASendMsg` katrā ciklā tiek izmeklēti vienu reizi pēc adresa saimes, un rezultāti tiek kešoti, ieskaitot kļūmes. Inicializācijā ar `XP1_IFS_HANDLES` tiek izpētītas adresa saimes; ja atbalstītas, tiek iestatītas `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` un `FILE_SKIP_SET_EVENT_ON_HANDLE`, un sinhronā pabeigšanā vairs netiek iesūtīti ieraksti.
- Pārvaldīta uztvere: `tcp_recv_managed` vispirms ar nulles `WSARecv` sagaida lasāmību, neaizpildot buferi; tad ar `FIONREAD` nolasa lasāmo bajtu skaitu, aizliegumā ņem tuvāko izmēra klasi, vadoties no norādes, un visu nolasa vienā reizē.
- UDP segmentācija un apvienošana: `UDP_SEND_MSG_SIZE` nodrošina nosūtīšanas puses segmentāciju (USO), vienā darbā līdz 512 segmentiem; IPv4 maksimālā ielāde ir 65507 bajti, IPv6 — 65487 bajti; `UDP_RECV_MAX_COALESCED_SIZE` ieslēg uztveres puses apvienošanu (URO), `UDP_COALESCED_INFO` un plūsmas klase tiek dekodēti no `WSAMSG` kontroles bufera ar robežas pārbaudēm. Sprautas pieņemšanas laikā ar `SIO_UDP_CONNRESET` tiek izslēgta ICMP porta nesasniegšanas kļūdu ziņošana.
- Unix domēna sprautas: sākot ar Windows 10 `AF_UNIX` plūsmas sprautas; ceļi tiek kodēti UTF-8 un beidzas ar NUL — tukšs ceļš, abstrakti nosaukumi, iekšēji NUL un pārmērīgi garām ceļi tiek noraidīti; klients pirms savienošanas vispirms piesaka trīs bajtu tukšu adresi. `WSAEADDRINUSE` gadījumā tiek dzēsti tikai nobēgušās sprautas faili, kas vēl ir pārlases punkti un kuru izpētes savienojums atgriež `WSAECONNREFUSED`.
- Failu un katalogu primitīvi: Windows 11 `IoRing` apkalpo novietojuma lasīšanu/rakstīšanu un atsvaidzināšanu; pievienošanas rakstīšana, metadatu darbības un vecās kodolsistēmas izmanto Overlapped; bloķējoši izsaukumi, piem., atvēršana ar laika limitu, garuma maiņa, katalogu ietveršana, tiek uzticēti pirmreizējās lietošanas laikā palaistajam viendālas `FsOffload`. `TransmitFile` nosūta faila diapazonu sprautā, vienā darbā līdz 0x7FFF_FFFE bajtiem.

## Funkciju slēdži

| Funkcijas nosaukums     | Vienlaikus ieslēgts | Jaunās iespējas                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Noklusējuma tukša funkcija | Nav       | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Nav       | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` implementācija                           |
| `tcp`      | `net`    | `TcpDriver` implementācija, `AcceptEx`/`ConnectEx` savienošanās, vektoru nosūtīšana/uztvere, pārvaldīta uztvere                                   |
| `udp`      | `net`    | `UdpDriver` implementācija, 64 pakotņu sērijveida nosūtīšana/uztvere, USO/URO, ECN                                                         |
| `uds`      | `net`    | `UdsDriver` implementācija, `AF_UNIX` ceļu kodēšana un nobēgušo ceļu atgriešana                                                  |
| `fs`       | Nav       | `WinFile`, `IoRingSummary`, `FsDriver` implementācija, `IoRing` izpēte un `FsOffload`                            |
| `signal`   | Nav       | `WinSignal`, `SignalDriver` implementācija, `simulate_ctrl_event`                                             |

Vienlaikus ieslēdzot `fs` un `tcp`, `WinDriver` papildus implementē `SendFileDriver`, nodrošinot `send_file_handle` un `send_file_raw`, izmantojot `TransmitFile` faila pārsūtīšanai uz sprautu.

## Failu izkārtojums

- `src/lib.rs`: moduļu organizācija, funkciju slēdži un crate saknes publiskā eksportēšana.
- `src/error.rs`: `WinError` un pārvēršana uz `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, slotu tabula, lapas adrešu kešatmiņa un pabeiguma porta novākšana.
- `src/topo.rs`: `WinTopo`, procesoru grupu un NUMA izpēte, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: trīs stāvokļu atmodas pazīme un `PostQueuedCompletionStatus` atmošanās, `WinWake` implementācija.
- `src/ioring.rs`: `IoRing` dinamiskā ielāde, `IoRingBridge`, `IoRingSummary` un gaidīšanas pabeigšanas pakas asociācija.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock paplašinājumu kešatmiņa un adrešu kodēšana.
- `src/tcp.rs`: `TcpDriver` implementācija, `AcceptEx`/`ConnectEx`, vektoru nosūtīšana/uztvere, pārvaldīta uztvere un `TransmitFile`.
- `src/udp.rs`: `UdpDriver` implementācija, sērijveida nosūtīšana/uztvere, USO/URO kontroles ziņas un pakotņu pa pakotnei atpakaļgaita.
- `src/uds.rs`: `UdsDriver` implementācija, vietējo adrešu kodēšana un nobēgušo ceļu atgriešana.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` un Overlapped failu primitīvi.
- `src/signal.rs`: konsoles notikumu abonējums un `WinSignal`.
- `examples/wake_cancel.rs`: stieples starpējās atmodas, palīgas iztukšošanas, pagaidu iesniegšanas un brīvo slotu atgriešanas demonstrācija.

## Lietošana un saskarnes

Šeit ir pilnībā izpildāms piemērs, kas atbilst `examples/wake_cancel.rs`:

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

### Bāzes draiveris un stieples starpējā atmošanās

- `WinPlatform` implementē `Platform`, `probe_topo` atgriež `WinTopo`, `new_driver` izveido šajā stieplē piesaistītu `Rc<WinDriver>` un starp stiepļiem nododamu `WinWake`; `WinDriver::new` ir ekvivalenti pieejams.
- `WinDriver` implementē `IoDriver`: `flush_submit` vispirms iztukšo palīgas avotus un signālu piegādi, ieslēdzot `fs` — arī iztukšo cirkļa rindu; `submit_wait(None)` gaida pabeigšanu, atmodu vai signālu, `Some(d)` ierobežo gaidīšanas ilgumu, nulle ilga veic tikai vienu neblokejošu novākšanu; `reclaim_idle` atgriež brīvos slotu lapas, bānešu slodzes un beigušās derīguma laika vājos āķus; papildus pieejami `has_dirty_reclaim`, `raw_poll_handle` un `local_wake`.
- `WinDriver` iekļauj `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` un `nop_with_buf`; ieslēdzot `net`, pieejams `wsa_ext_query_cnt`.
- `AuxDrain::drain` atgriež šajā ciklā apstrādāto ierakstu skaitu. `submit_wait` pirms ienākšanas kodolā un pēc atgriešanas iztukšo reģistrētos avotus katru reizi, tāpēc galvenās stieples iesūtītie ieraksti tiek apstrādāti, negaidot taimeri, bet citu stieplu iesūtītie ieraksti ienāk kopā ar atmodu.
- `WinWake` implementē `RemoteWake`, `wake` var izsaukt jebkurā stieplē. Pēc roktavas aizvēršanas izsaukšana kļūst par tukšu darbību; ja mērķa cikls darbojas vai jau ir gaidāms paziņojums, tiek mainīta tikai kopīgā pazīme, atmodas ieraksts tiek piegādāts tikai tad, ja mērķis ir brīvs. `post_cnt` skaita piegādes reizes, kas faktiski nonāk kodolā.

### Topoloģijas izpēte un pulkstenis

- `WinTopo` implementē `Topology`, lasa procesoru kodolus, NUMA mezglus un procesoru grupas, filtrē pēc procesam pieejamām grupām un kārto `allowed_cpu_li` pēc mezgla, fiziskā kodola un numura. `pin_current` ar grupas afinitāti piesaista pašreizējo stiepli, `pin_verify` izlasa atpakaļ grupas numuru un masku pārbaudei.
- `WinClock` implementē `Clock`, `now_ns` un `mono_now_ns` abi lasa veiktspējas skaitītāju; frekvence tiek lasīta un kešota tikai pirmo reizi vaicājot, pārrēķināšanā izmantots 128 bitu starpnieka lielums, lai izvairītos no pārplūdes.
- `platform` modulis pastāv tikai Windows kompilācijā, `IS_NATIVE` vienmēr ir patiess.

### Vispārīgās sprautas un buferi

Jāieslēg `net` funkcija.

- `UnboundSock` enkapsulē aprakstītāju, kas vēl nav piesaistīts kādam ciklam; implementē `AsRawSocket` un `AsSocket`, protokola saimi un tipu var apskatīt ar `domain` un `sock_type`, un to var pārvietot starp stiepļiem pēc vērtības.
- `WinSock` ir sprauta, kas jau ir pieņemta cikla īpašumā; nodrošina `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` un `is_bound`, implementē `AsRawSocket`; ieslēdzot `tcp`, papildus implementē `AsKtlsFd`. Destruktora laikā vispirms tiek atceltas visas darba gaitā esošās operācijas šai roktavai, tad aizvērts aprakstītājs.
- `WinBufPool` nodrošina `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` un `mapped_byte_cnt`; `WinManagedBuf` nodrošina `len`, `cap`, `is_empty`, `class`, `as_slice`, un implementē `Deref<[u8]>` un `AsRef<[u8]>`.
- `WinDriver` implementē `NetDriver`, nodrošinot `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` un `sock_close`. Visas sprautas tiek atvērtas pārklājošā, nepierakstīšanas un neblokejošā režīmā; pieņemšanas laikā tās tiek piesaistītas šī cikla portam, un pēc `SockCfg` tiek pielāgota adreses atkārtota lietošana, `TCP_NODELAY`, nosūtīšanas/uztveres buferi un `IPV6_V6ONLY`.

### TCP pārsūtīšana

- Ieslēdzot `tcp` funkciju, `WinDriver` implementē `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` un `tcp_shutdown`.
- `tcp_accept_unbound` ar `AcceptEx` saņem savienojumu, jaunais aprakstītājs tiek atvērts ārpus porta, un to var vispirms pārvietot citam kodolam, pēc tam pieņemt; `tcp_connect` un `tcp_connect_with` ar `ConnectEx` izveido savienojumu, otrais nosūta pirmo pakotni kopā ar savienojuma rokasspīlienu.
- Vektoru nosūtīšana/uztvere robežojas ar 16 iekļautajiem `WSABUF`, pārsniedzot tos tiek pārvietoti uz kaudi; `tcp_send_zc` ir identisks `tcp_send` — pārklājoša nosūtīšana pats par sevi vairs nedublē izsaukēja buferi.
- `tcp_recv_managed` vispirms ar nulles bajtu `WSARecv` sagaida lasāmību, tad nolasa `FIONREAD` un aizliegumā ņem mazāko pieejamo kausa bloku, vadoties no norādes; ja datus jau ir atņēmis cits lasītājs, kausa bloks tiek atgriezts un notiek atkārtota gaida.
- Vienlaikus ieslēdzot `fs` un `tcp`, `WinDriver::send_file_handle` un `SendFileDriver::send_file_raw` ar `TransmitFile` pārsūta failu pa blokiem, viena bloka maksimums ir 0x7FFF_FFFE bajti; ja fails beidzas agrāk, tiek atgriezts jau nosūtīto bajtu skaits.

### UDP sērijveida apstrāde un segmentācija

Jāieslēg `udp` funkcija.

- `WinDriver` implementē `UdpDriver`, kas ietver sinhronu konfigurāciju (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinhronu vienpakotnes un sērijveida nosūtīšanu/uztveri (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) un neblokejošos ātros ceļus (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Vienas sērijas maksimums ir 64 datogrammas, segmentēta nosūtīšana — līdz 512 segmenti. `gso_max_seg` izlasa `UDP_SEND_MSG_SIZE`, lai noteiktu, vai pakalpojumu nodrošinātājs atbalsta USO; ja atbalsta, atgriež visu ielādes budžetu, citā gadījumā — 1; kļūdas par neatbalstītu segmentāciju vai pārsniegtu limitu automātiski pārslēdzas uz pakotņu pa pakotnei nosūtīšanu.
- `set_gro` ar `UDP_RECV_MAX_COALESCED_SIZE` ieslēdz uztveres puses apvienošanu; nodrošinātājs, kam tas nav pieejams, ignorē šo iestatījumu. Saņemto ziņu kontroles buferis tiek pārbaudīts garuma un nobīdes ziņā uz katra vienuma; apgriešanas vai bojājuma gadījumā dekodēšana tiek pārtraukta.
- `set_tos_ecn` IPv4 raksta `IP_TOS`, IPv6 — `IPV6_TCLASS`; uztveres pusē no `IP_RECVTOS` vai `IPV6_RECVTCLASS` pievienotās plūsmas klases zemākie divi biti tiek ņemti par ECN koda punktu.
- Datogrammu sprautas pieņemšanas laikā ar `SIO_UDP_CONNRESET = FALSE` tiek novērsta ICMP porta nesasniegšanas izpausme kā `WSAECONNRESET` turpmākajās uztverēs; vienlaikus tiek ieslēgts `IP_RECVTOS`, IPv6 — papildus `IPV6_RECVTCLASS` un `IP_RECVTOS`.

### Unix domēna sprautas

Jāieslēg `uds` funkcija.

- `WinDriver` implementē `UdsDriver`, nodrošinot `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` un `uds_shutdown`.
- Ceļam jābūt failu sistēmas ceļam, ko var kodēt UTF-8; tukšs ceļš, abstrakti nosaukumi ar NUL pirmajā bajtā, iekšēji NUL un garums, kas kopā ar beigušās NUL neietilp `sun_path`, tiek noraidīti.
- Windows prasa, lai `ConnectEx` mērķa sprautai vispirms būtu vietēja adrese, tāpēc klients pirms savienošanas piesaka trīs bajtu tukšu adresi; `AcceptEx` katrā saņemšanā rezervē pilnīgas adrešu uzglabāšanas vietas abām pusēm un dokumentācijā prasīto papildu telpu.
- `uds_bind` sastopot `WSAEADDRINUSE`, pārbauda šo ierakstu: tiek dzēsti un atkārtoti mēģināti tikai sprautas faili, kas vēl ir pārlases punkti un kuru izpētes savienojums atgriež `WSAECONNREFUSED`; aktīvi klausītāji, parasti faili, katalogi un simboliskās saites paliek neskartas.

### Failu operācijas un nulles kopijas nosūtīšana

Jāieslēg `fs` funkcija.

- `WinFile` implementē `AsRawHandle` un `Debug`. Roktava tiek saglabāta kā `Rc<OwnedHandle>`, katrai darba gaitā esošajai operācijai ir sava kopa, un pat tad, kad `future` tiek atcelta un vērtība izmesta, pēdējais īpašnieks to aizver.
- `WinDriver` implementē `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, kā arī `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` un `file_write_at` pieejamības gadījumā iesniedz `IoRing`; pievienošanas rakstīšana un neatbalstītie failu roktavas izmanto Overlapped; `file_sync` dod priekšroku cirkļa atsvaidzināšanai, kļūdas gadījumā nodod `FsOffload`; `file_set_len` un `file_alloc` tiek pabeigti ar `SetFileInformationByHandle` `FileEndOfFileInfo` un `FileAllocationInfo`, otrais paplašina tikai rezervēto telpu, nesamazinot to; `file_advise` nemaina datus un tieši atgriež veiksmi.
- `overlapped_read_at` un `overlapped_write_at` piespiedu kārtā izmanto pabeiguma porta ceļu, lai atpakaļgaitas zaru varētu nostiprināt uz cirkli atbalstoša kodola. `fs_offload_pending_cnt` un `fs_offload_orphan_cnt` uzrauga nepabeigtos un atceltos, bet vēl nenovāktos uzdevumus.
- `FsOffload` tiek palaists pirmajā bloķējošajā faila izsaukumā, vienā stieplē veic atvēršanu, sinhronizāciju, garuma maiņu, pirmsrezervēšanu, metadatu un katalogu darbības; uzdevumi nonāk pa kanālu, pabeigšanas rezultāti un viena atmošanās atgriežas ciklam; cikla beigās vispirms tiek aizvērts kanāls, tad gaidīts stieples pabeigšana.
- `ioring_info` atgriež `Option<IoRingSummary>`, kur `version`, `sq_size`, `cq_size` kā `can_read`, `can_write`, `can_flush`, `can_cancel` apraksta pašreizējo cirkli; `ioring_sentinel_cnt` un `ioring_cqe_cnt` skaita atmodas ierakstus un pabeigšanas vienumus. Ja cirklis nav pieejams, visas operācijas saglabā Overlapped atpakaļgaitu.

### Konsoles signāli

Jāieslēg `signal` funkcija.

- `WinSignal` ir konsoles notikumu abonējuma roktava; `WinDriver` implementē `SignalDriver`: `signal_supported` atgriež `SignalSet::SHUTDOWN`, aptverot pārtraukumu, iziešanu, aizvēršanu, izrakstīšanu un izbeigšanu (`CTRL_CLOSE_EVENT` tiek kartots uz `SignalKind::Close`, `SignalKind::Hangup` ir pieejams tikai Unix un šeit atgriež neatbalstītu); `signal_open` pārbauda pieprasīto kopumu, `signal_next` gaida nākamo piegādi. Roktava atsaucas tikai vājās saiknes veidā uz saistīto ciklu; pēc cikla iznīcināšanas izsaukšana atgriež kļūdu; cita cikla draivera izmantošana šai roktavai tiek noraidīta; `signal_close` ir idempenta abonējuma atbrīvošana. Pirms jaunas roktavas atvēršanas vispirms tiek novākti iepriekšējie piegādes ieraksti, notikumi netiek atspēlēti uz tās.

### Ne-Windows krusteniskā kompilācija

Ne-Windows mērķos draivera, tīkla, failu un signālu moduļi netiek kompilēti, tiek eksportēti tikai `WinError` un `From<WinError> for io::Error`; `platform` modulis arī neeksistē. Tādējādi augšējais darba apgabals var pabeigt plašplatformu kompilāciju un pārbaudi Linux, macOS u.c. vidēs.

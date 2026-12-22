[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio laiko Windows bakas, skirta MSVC įrankių grandinei, tiesiogiai įgyvendinta per užbaigimo portus ir „Windows 11" `IoRing`, vieno branduolio vykdomam ciklui teikianti procesorių grupių topologiją, per gėlečių pabudimą, TCP, UDP, Unix domeno skelietes ir failų pirmines operacijas.

Windows užbaigimo portai neskelia įvykių tipų – vieno laukimo metu galima vienu metu gauti kelis užbaigimo įrašus. `hio_win` kiekvienam ciklui sukuria privačią portą su konkurentiškumu 1, sutelkdama pateikimą, gavimą ir pabudimą vienoje gėtelėje; kai loginių procesorių skaičius viršija 64, afiniškumas koduojamas pagal procesorių grupes. Failų sluoksnis „Windows 11" sistemoje `IoRing` užbaigimo įvykius per `NtAssociateWaitCompletionPacket` nukreipia į tą patį portą, o senesniems brandiniams ir nepalaikomoms operacijoms taikomas perkėlimas į Overlapped.

## Pagrindinės savybės

- Daugiasparčiai procesorių grupės: `WinTopo` per `GetLogicalProcessorInformationEx` skaito procesorių branduolius, NUMA mazgus ir grupių afiniškumą, o `GetProcessGroupAffinity` naudoja norint išfiltruoti procesui neprieinamus procesorius; CPU identifikatoriai koduojami kaip `grupės_nr. << 6 | grupės_bitas`, paskirstant kviečiamas `SetThreadGroupAffinity`.
- Be priskyrimo užbaigimo skiltelės: kiekviena bėganti operacija užima vieną 64 baitų, kešos eilutės padėtyje esančią skiltelę; pirmieji 32 baitai tiksliai atitinka 64 bitų `OVERLAPPED`, o brandinio perduodamas adresas yra skiltelės adresas; 4 KB puslapio bazinio adreso kešas grąžina adresą atgal į skiltelę, svetimi arba pasenę adresai tiesiog atmetami be demultiplexavimo. Vienas `GetQueuedCompletionStatusEx` iš karto gali gauti iki 256 įrašų.
- Be sistemos paskyrimo pabudimas: `WinWake` trimis būsenų bendruoju ženklu (vykstantis, pranešta, laukiantis) suderina siųsteją ir tikslinį ciklą; kai tikslinis ciklas vyksta arba jau yra neapdorotas pranešimas, keičiamas tik atominis ženklas, o pabudimo įrašas perduodamas per `PostQueuedCompletionStatus` tik tada, kai tikslas perėjo į laukiančią būseną.
- Išplėstų rodyklių vėluojama interpretacija: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` pagal adro šeimą kiekvienam ciklui klaustomos tik kartą, o rezultatas kešuojamas – nepavykus taip pat. Inicijavimo metu `XP1_IFS_HANDLES` naudojamas adro šeimų atpažinimui, esant palaikymui nustatomos `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` ir `FILE_SKIP_SET_EVENT_ON_HANDLE`, sinchroninis užbaigimas nebeperduoda įrašų.
- Valdomas priėmimas: `tcp_recv_managed` pirmiausia nulinio bajtų `WSARecv` laukia skaitino, neužimdamas buferio; vėliau `FIONREAD` perskaitomi skaitini bajtai, pagal primą užsisakoma artimiausio dydžio klasė, o duomenys perskaitomi vienu metu.
- UDP segmentacija ir sujungimas: `UDP_SEND_MSG_SIZE` teikia siuntimo pusės segmentaciją (USO), viename siuntime – iki 512 segmentų, IPv4 apkrovos viršutinė riba – 65507 baitų, IPv6 – 65487; `UDP_RECV_MAX_COALESCED_SIZE` įjungia priėmimo pusės sujungimą (URO), `UDP_COALESCED_INFO` ir srauto klasė iš `WSAMSG` kontrolinio buferio dekoduojami su ribų patikra. Skelietės perėmimo metu per `SIO_UDP_CONNRESET` sustabdomas ICMP porto nepasiekiamumo klaidų pranešimas.
- Unix domeno skelietės: nuo „Windows 10" `AF_UNIX` srauto skelietės, kelias koduojamas UTF-8 ir baigiamas NUL, atmestos tuščias kelias, abstraktus pavadinimas, vidinis NUL ir per ilgas kelias; klientas sujungdamas pirmiausia sukaipia tris bajtų tuščią adresą. `WSAEADDRINUSE` atveju ištrinami tik dar išlaikyti kaip peržymės ir, išbandžius sujungimą, grąžinantys `WSAECONNREFUSED` pasenę skelietės failai.
- Failų ir katalogų pirminės operacijos: „Windows 11" `IoRing` atlieka pozicinius skaitymus, rašymus ir atnaujinimus, papildomas rašymas, metaduomenų operacijos ir senesniems brandiniams taikomas Overlapped; blokuojantys paskyrimai, tokie kaip atidarymo laiko kelias, ilgio pakeitimas, katalogo išvardijimas, perduodami vieną gėtele veikiančiam `FsOffload`, paleidžiamam pirmojo naudojimo metu. `TransmitFile` perduoda failo intervalą į skelietę, vieno perėjimo viršutinė riba – 0x7FFF_FFFE baitų.

## Funkcijų vartavimas

| Funkcijos pavadinimas | Kartu įjungta | Nauja funkcija |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Numatyta tuščia funkcija | Nieko | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | Nieko | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` įgyvendinimas |
| `tcp` | `net` | `TcpDriver` įgyvendinimas, `AcceptEx`/`ConnectEx` sujungimas, vektorinis siuntimas/priėmimas, valdomas paketų gavimas |
| `udp` | `net` | `UdpDriver` įgyvendinimas, 64 paketų grupinis siuntimas/priėmimas, USO/URO, ECN |
| `uds` | `net` | `UdsDriver` įgyvendinimas, `AF_UNIX` kelio kodavimas ir pasenusių kelių atgaivinimas |
| `fs` | Nieko | `WinFile`, `IoRingSummary`, `FsDriver` įgyvendinimas, `IoRing` atpažinimas ir `FsOffload` |
| `signal` | Nieko | `WinSignal`, `SignalDriver` įgyvendinimas, `simulate_ctrl_event` |

Kai kartu įjungti `fs` ir `tcp`, `WinDriver` papildomai įgyvendina `SendFileDriver` ir teikia `send_file_handle` bei `send_file_raw`, per `TransmitFile` atlikdamas failo į skelietę perdavimą.

## Failų išdėstymas

- `src/lib.rs`: modulių organizavimas, funkcijų vartavimas ir crate šaknies viešos eksportacijos.
- `src/error.rs`: `WinError` ir konvertavimas į `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, skiltelių lentelė, puslapio adresų kešas ir užbaigimo portų gavimas.
- `src/topo.rs`: `WinTopo`, procesorių grupių ir NUMA atpažinimas, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: trijų būsenų pabudimo ženklas ir `PostQueuedCompletionStatus` pabudimas, `WinWake` įgyvendinimas.
- `src/ioring.rs`: `IoRing` dinaminis įkėlimas, `IoRingBridge`, `IoRingSummary` ir laukimo užbaigimo paketo susiejimas.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock išplėtimo kešas ir adro kodavimas.
- `src/tcp.rs`: `TcpDriver` įgyvendinimas, `AcceptEx`/`ConnectEx`, vektorinis siuntimas/priėmimas, valdomas paketų gavimas ir `TransmitFile`.
- `src/udp.rs`: `UdpDriver` įgyvendinimas, grupinis siuntimas/priėmimas, USO/URO kontroliniai pranešimai ir paketo po paketo perkėlimas.
- `src/uds.rs`: `UdsDriver` įgyvendinimas, vietinio adro kodavimas ir pasenusių kelių atgaivinimas.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` ir Overlapped failų pirminės operacijos.
- `src/signal.rs`: konsolės įvykių prenumerata ir `WinSignal`.
- `examples/wake_cancel.rs`: per gėlečių pabudimas, pagalbinis ištuštindimas, laikinas pateikimas ir laisvų elementų atgaivinimo demonstracija.

## Naudojimas ir sąsaja

Žemiau pateiktas pilnas paleidžiamas pavyzdys atitinka `examples/wake_cancel.rs`:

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

### Pagrindinis variklis ir per gėlečių pabudimas

- `WinPlatform` įgyvendina `Platform`, `probe_topo` grąžina `WinTopo`, `new_driver` sukuria prie dabartinės gėlės priskirtą `Rc<WinDriver>` ir per gėles perduodamą `WinWake`; `WinDriver::new` naudojamas tolygiavertiškai.
- `WinDriver` įgyvendina `IoDriver`: `flush_submit` pirmiausia ištuština pagalbinius šaltinius ir signalų perdavimus, esant `fs` išplauna žiedo paskyrimą; `submit_wait(None)` laukia užbaigimo, pabudimo ar signalo, `Some(d)` riboja laukimo trukmę, nulinė trukmė atlieka tik vieną neblokuojantį gavimą; `reclaim_idle` atgaivina laisvas skiltelių puslapius, našlų apkrovą ir pasenusias silpnas kableles; taip pat teikiamos `has_dirty_reclaim`, `raw_poll_handle` ir `local_wake`.
- `WinDriver` pagal numatymą turi `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` ir `nop_with_buf`; įjungus `net` teikiama `wsa_ext_query_cnt`.
- `AuxDrain::drain` grąžina šioje eilėje apdorotų įrašų skaičių. `submit_wait` prieš įsileidimą į brandinį ir grįžus iš jo kiekvieną kartą ištuština registruotus šaltinius, todėl pagrindinės gėlės įtraukti įrašai nerenka laiko, o kitų gėlių įrašai pasiekia kartu su pabudimu.
- `WinWake` įgyvendina `RemoteWake`, `wake` gali būti kviečiama bet kurioje gėlėje. Po rankenėlės uždarymo paskyrimas tampa tuščia operacija; kai tikslinis ciklas vyksta arba jau yra neapdorotas pranešimas, keičiamas tik bendras ženklas, pabudimo įrašas perduodamas tik kai tikslas laukiantis. `post_cnt` skaičiuoja tikrus į brandinį pateiktus perdavimus.

### Topologijos atpažinimas ir laikrodžiai

- `WinTopo` įgyvendina `Topology`, skaito procesorių branduolius, NUMA mazgus ir procesorių grupes, filtruoja pagal procesui prieinamas grupes ir rikiuoja `allowed_cpu_li` pagal mazgą, fizinį branduolį ir numerį. `pin_current` grupės afiniškumu prisijungina dabartinę gėlelę, `pin_verify` perskaito grupės numerį ir maskę patikrinimui.
- `WinClock` įgyvendina `Clock`, `now_ns` ir `mono_now_ns` abu skaito našumo skaitiklius; dažnis skaitomas tik pirmojo užklausos metu ir kešuojamas, konvertavimui naudojama 128 bitų tarpinė vertė, kad išvengtum pertekliaus.
- `platform` modulis egzistuoja tik Windows kompiliavime, `IS_NATIVE` visada yra tiesa.

### Bendros skelietės ir buferiai

Reikia įjungti `net` funkciją.

- `UnboundSock` enkapsuliuoja aprašyklią, dar neprišliaustą prie kurio nors ciklo, įgyvendina `AsRawSocket` ir `AsSocket`; per `domain` ir `sock_type` galima peržiūrėti protokolo šeimą ir tipą, taip pat vertės perkelimas per gėles.
- `WinSock` – jau perimta ciklo skelietė, teikia `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` ir `is_bound`, įgyvendina `AsRawSocket`; įjungus `tcp` papildomai įgyvendinama `AsKtlsFd`. Naikinant pirmiausia atšaukiamos visos šios rankenėlės bėgančios operacijos, tada uždaroja aprašykla.
- `WinBufPool` teikia `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ir `mapped_byte_cnt`; `WinManagedBuf` teikia `len`, `cap`, `is_empty`, `class`, `as_slice`, taip pat įgyvendina `Deref<[u8]>` ir `AsRef<[u8]>`.
- `WinDriver` įgyvendina `NetDriver`, teikia `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ir `sock_close`. Visos skelietės atidaromos persidengiančiu, neperduodamu būdu ir nustatomos neblokuojantiems; perėmimo metu priskiriamos prie ciklo portą, pagal `SockCfg` taikomas adresų pakartotinis naudojimas, `TCP_NODELAY`, siuntimo/priėmimo buferiai ir `IPV6_V6ONLY`.

### TCP perdavimas

- Įjungus `tcp` funkciją, `WinDriver` įgyvendina `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ir `tcp_shutdown`.
- `tcp_accept_unbound` priėmimui naudoja `AcceptEx`, nauja aprašykla atidaroma už porto ribų, galima pirmiausia perkelti į kitą branduolį, tada perimti; `tcp_connect` ir `tcp_connect_with` sujungimui naudoja `ConnectEx`, antrasis primą paketą perduoda kartu su susitarimo ranka.
- Vektorinis siuntimas/priėmimas ribojamas 16 įterptų `WSABUF`, viršijus – perkeliama į krūvą; `tcp_send_zc` ir `tcp_send` identiški, persidengiantis siuntimas pats nebe kopijuoja kviečiotojo buferį.
- `tcp_recv_managed` nulinio bajtų `WSARecv` laukia skaitino, perskaitę `FIONREAD` pagal primą imamas mažiausio dydžio baseino blokas; kai duomenis atėmė kiti skaitytojai, baseino blokas grąžinamas ir vėl laukiama.
- Kai kartu įjungti `fs` ir `tcp`, `WinDriver::send_file_handle` ir `SendFileDriver::send_file_raw` per `TransmitFile` perkia dalimis, vienos dalies viršutinė riba – 0x7FFF_FFFE baitų; kai failas baigiasi anksčiau, grąžinamas išsiųstų baitų skaičius.

### UDP grupinis apdorojimas ir segmentacija

Reikia įjungti `udp` funkciją.

- `WinDriver` įgyvendina `UdpDriver`, apima sinchroninį konfigūravimą (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinchroninį vienpakčio ir grupinio siuntimo/priėmimo (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) bei neblokuojantį greitąjį kelią (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Vieno grupės viršutinė riba – 64 telegramų, segmentuoto siuntimo – iki 512 segmentų. `gso_max_seg` perskaito `UDP_SEND_MSG_SIZE` norėdamas nustatyti, ar tiekėjas palaiko USO, palaikant grąžinamas visa apkrovos biudžetas, kitaip – 1; segmentacijos nepalaikymo ar viršijimo klaidos automatiškai perkeliamos į paketo po paketo siuntimą.
- `set_gro` per `UDP_RECV_MAX_COALESCED_SIZE` įjungia priėmimo sujungimą; neprieinamas tiekėjas šį nustatymą ignoruoja. Priėmimo pranešimo kontrolinis buferis patikrinamas pakasui po pakamui pagal ilgį ir poslinkį, atkarpiotiems ar sugadintiems – dekodavimas sustojamas.
- `set_tos_ecn` IPv4 rašo `IP_TOS`, IPv6 – `IPV6_TCLASS`; priėmimo pusė iš `IP_RECVTOS` ar `IPV6_RECVTCLASS` priedo pridėtos srauto klasės paima žemiausius du bitus kaip ECN kodą.
- Telegramų skelietės perėmimo metu `SIO_UDP_CONNRESET = FALSE` neleidžia ICMP porto nepasiekiamumo ateities priėmimuose pasireikšti kaip `WSAECONNRESET`; tuo pačiu įjungiamas `IP_RECVTOS`, IPv6 papildomai – `IPV6_RECVTCLASS` ir `IP_RECVTOS`.

### Unix domeno skelietės

Reikia įjungti `uds` funkciją.

- `WinDriver` įgyvendina `UdsDriver`, teikia `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ir `uds_shutdown`.
- Kelias privalo būti failų sistemos kelias, koduojamas UTF-8; tuščias kelias, abstraktus pavadinimas, pradėjęs NUL, vidinis NUL ir ilgis, kartu su galiniu NUL neįtilpstantis į `sun_path`, atmetami.
- Windows reikalauja, kad `ConnectEx` tikslinė skelietė turėtų vietinį adresą, todėl klientas pirmiausia prisijungina tris bajtų tuščią adresą; `AcceptEx` kiekvieną kartą rezervuoja pilnas abiejų pusių adro sandėliavimą ir dokumentacijoje nurodytą atsargą.
- `uds_bind` susidūręs su `WSAEADDRINUSE` patikrina įrašą: tik skelietės failai, vis dar esantys peržymės ir, išbandžius sujungimą, grąžinantys `WSAECONNREFUSED`, ištrinami ir bandoma iš naujo; aktyvūs stebėtojai, paprasti failai, katalogai ir simbolinės nuorodos paliekami.

### Failų operacijos ir nulinio kopijavimo siuntimas

Reikia įjungti `fs` funkciją.

- `WinFile` įgyvendina `AsRawHandle` ir `Debug`. Rankenėlė saugoma kaip `Rc<OwnedHandle>`, kiekviena bėganti operacija turi savo kopiją, atšikus ateitį ir atmetus vertę – uždaro paskutinis turėtojas.
- `WinDriver` įgyvendina `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, taip pat `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` ir `file_write_at` esant prieinamumui pateikiami į `IoRing`, papildomas rašymas ir nepalaikomos failų rankenėlės pereina į Overlapped; `file_sync` pirmiausia naudoja žiedo atnaujinimą, nepavykus – perduoda `FsOffload`; `file_set_len` ir `file_alloc` atliekami per `SetFileInformationByHandle` metodus `FileEndOfFileInfo` ir `FileAllocationInfo`, antrasis tik padidina rezervuotą vietą, bet ne mažina; `file_advise` duomenų nekeičia, tiesiog grąžina sėkmę.
- `overlapped_read_at` ir `overlapped_write_at` priverstinai eina per užbaigimo porto kelią, palanku perkėlimo šaką patikrinti ant brandinio, palaikančio žiedą. `fs_offload_pending_cnt` ir `fs_offload_orphan_cnt` stebi neatliktas ir atšauktas, bet dar negautas užduotis.
- `FsOffload` paleidžiamas pirmojo blokuojančio failo paskyrimo metu, viena gėtelė atlieka atidarymą, sinchronizavimą, ilgio keitimą, išankstinį priskyrimą, metaduomenų ir katalogo operacijas; užduotys perduodamos per kanalą, užbaigimo rezultatas ir vienas pabudimas grąžinami ciklui, ciklui baigiantis pirmiausia uždaromas kanalas, tada laukiama gėlės pabaigos.
- `ioring_info` grąžina `Option<IoRingSummary>`, kuriame `version`, `sq_size`, `cq_size` bei `can_read`, `can_write`, `can_flush`, `can_cancel` aprašo dabartinį žiedą; `ioring_sentinel_cnt` ir `ioring_cqe_cnt` skaičiuoja pabudimo įrašus ir užbaigimo elementus. Kai žiedas neprieinamas, visos operacijos išlieka Overlapped perkėlimas.

### Konsolės signalai

Reikia įjungti `signal` funkciją.

- `WinSignal` – konsolės įvykių prenumeratos rankenėlė, `WinDriver` įgyvendina `SignalDriver`: `signal_supported` grąžina `SignalSet::SHUTDOWN`, apima nutraukimą, baigimą, uždarymą, atjungimą ir sustabdymą (`CTRL_CLOSE_EVENT` atvaizduojamas kaip `SignalKind::Close`, `SignalKind::Hangup` teikiamas tik Unix, čia grąžinamas nepalaikomas); `signal_open` patikrina prašomo rinkinio, `signal_next` laukia kito perdavimo. Rankenėlė silpnu žymeniu prisijungina prie savo ciklo, ciklui ištrintą paskyrimas grąžina klaidą; naudojant rankenėlę per kito ciklo variklį – atmetama, `signal_close` idempentiškai atleidžia prenumeratą. Atidarant naują rankenėlę pirmiausia gaunami istoriniai pranešimai, įvykis nebe kartojamas ant jos.

### Ne Windows kryžminė kompiliacija

Ne Windows tikslams varikliai, tinklo, failų ir signalų moduliai nekompilijuoja, eksportuojamas tik `WinError` ir `From<WinError> for io::Error`, `platform` modulis taip pat neegzistuoja. Viršutinis darbas todėl gali atlikti tarpplatforminį kompiliavimą ir patikrinimą Linux, macOS ir kt. aplinkose.

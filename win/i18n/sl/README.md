[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Windowski backend za hio, usmerjen v MSVC orodno verižo, izpeljan neposredno na portih dokončanja in Windows 11 `IoRing`; enojedrnemu izvedbenemu krogu zagotavlja topologijo skupin procesorjev, prenavlakeno zbuditev, TCP, UDP, Unix domenske vtičnice in datotečne primitive.

Porti dokončanja v sistemu Windows ne ločujejo vrst dogodkov – en čakalni klic hkrati lahko zbere več zapisov dokončanja. `hio_win` za vsak krog ustvari zaseben port s stopnjo soizvedenosti 1, s čimer oddajo, zbiranje in zbuditev usmeri v isto niti; ko število logičnih procesorjev preseže 64, se afiniteta kodira po skupinah procesorjev. Datotečni sloj na Windows 11 dogodke dokončanja `IoRing` prek `NtAssociateWaitCompletionPacket` združi v isti port; starejša jedrna in nepodprte operacije se povrnejo na Overlapped.

## Glavne lastnosti

- Več procesorjevih skupin: `WinTopo` prek `GetLogicalProcessorInformationEx` prebere jedra procesorjev, NUMA vozla in afiniteto skupin, z `GetProcessGroupAffinity` pa filtrira procesorje, ki za proces niso razpoložljivi; identifikator CPU je kodiran kot `št. skupine << 6 | bit v skupini`, pri postavitvi se klice `SetThreadGroupAffinity`.
- Nul-alokacijski zapesti dokončanja: vsaka tekoča operacija zasede en zapest velikosti 64 B, poravnan na vrstico predpomnilnika; prvih 32 B točno pokrije 64-bitni `OVERLAPPED`, jedro pa vrne naslov zapestu kot povratni naslov. Predpomnilnik osnutkov strani 4 KB naslov prevede nazaj na zapest; tuje ali potrošene naslove se neposredno zavrne brez dereferenciranja. En klic `GetQueuedCompletionStatusEx` zbere največ 256 zapisov.
- Zbuditev brez klicev v jedro: `WinWake` s trostanovno skupno zastavico (v teku, obveščeno, mirujoče) usklajuje pošiljatelja in ciljni krog; ko je ciljni krog v teku ali že čaka na obveščanje, se spremeni le atomska zastavica, zapis zbuditve se prek `PostQueuedCompletionStatus` odda šele, ko ciljni krog vstopi v mirovanje.
- Lenjo razreševanje razširjenih kazalcev: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg` in `WSASendMsg` se za vsak krog po naslovni družini vprašajo enkrat, rezultat se predpomni – tudi neuspehi. Ob inicializaciji se z `XP1_IFS_HANDLES` zaznava podpora posameznih družin; ko je podprta, se nastavita `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` in `FILE_SKIP_SET_EVENT_ON_HANDLE`, sinhrono dokončanje pa ne odda več zapisa.
- Upravljanje prejemkov: `tcp_recv_managed` najprej s ničelnim `WSARecv` počaka na berljivost brez zasedanja predpomnilnika; nato z `FIONREAD` prebere število berljivih bajtov, po namigu izposodi najbližji razred velikosti in vse naenkrat prebere.
- UDP razdeljevanje in združevanje: `UDP_SEND_MSG_SIZE` zagotavlja oddajno razdeljevanje (USO), največ 512 segmentov naenkrat, omejitev tovora IPv4 65507 B oziroma IPv6 65487 B; `UDP_RECV_MAX_COALESCED_SIZE` omogoči prejemno združevanje (URO), `UDP_COALESCED_INFO` in razred prometa se iz kontrolnih vmesnikov `WSAMSG` razkodujeta s preverjanjem mej. Ob posvojitvi vtičnice se z `SIO_UDP_CONNRESET` izklopi poročanje o ICMP napahi nedosegljivega vrsta.
- Unix domenske vtičnice: `AF_UNIX` pretočne vtičnice od Windows 10 naprej; pot se kodira v UTF-8 in zaključi z NUL, zavrnejo se prazne poti, abstraktna imena, notranji NUL in prerodolge poti; stranski klic pred povezavo najprej poveže na tri-bajt prazen naslov. Ob `WSAEADDRINUSE` se izbrišejo le zastarele vtičnične datoteke, ki še vedno kažejo na reparse point in za katere testni klic vrne `WSAECONNREFUSED`.
- Datotečne in katalogske primitive: na Windows 11 `IoRing` prevzame pozicionirano branje in zapisovanje ter izpraznjevanje; dodajanje, metaoperacije in starejša jedrna uporabljajo Overlapped; blokirajoči klici za odpiranje s časovno mejo, spreminjanje dolžine in štetje kataloga se dodelijo enonitnemu `FsOffload`, ki se zavihti ob prvi uporabi. `TransmitFile` pošlje datotečni obseg v vtičnico, omejitev naenkrat 0x7FFF_FFFE B.

## Krmiljenje lastnosti

| Ime lastnosti   | Aktivira tudi | Nove zmogljivosti                                                                                    |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Privzeto prazno | Ni       | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Ni       | Implementacija `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`                |
| `tcp`      | `net`    | Implementacija `TcpDriver`, povezovanje z `AcceptEx`/`ConnectEx`, vektorsko pošiljanje in sprejemanje, upravljanje prejemkov |
| `udp`      | `net`    | Implementacija `UdpDriver`, pošiljanje in sprejemanje 64 paketov naenkrat, USO/URO, ECN            |
| `uds`      | `net`    | Implementacija `UdsDriver`, kodiranje poti `AF_UNIX` in čiščenje zastalih poti                      |
| `fs`       | Ni       | Implementacija `WinFile`, `IoRingSummary`, `FsDriver`, zaznavanje `IoRing` in `FsOffload`           |
| `signal`   | Ni       | Implementacija `WinSignal`, `SignalDriver`, `simulate_ctrl_event`                                   |

Ko sta hkrati omogočeni `fs` in `tcp`, `WinDriver` dodatno implementira `SendFileDriver` in zagotavlja `send_file_handle` ter `send_file_raw`, s katerim se prek `TransmitFile` prenese vsebina datoteke v vtičnico.

## Razporeditev datotek

- `src/lib.rs`: organizacija modulov, krmiljenje lastnosti in javni izvozi na korenu cratea.
- `src/error.rs`: `WinError` in pretvorba v `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, tabela zapestov, predpomnilnik naslovov strani in zbiranje na portu dokončanja.
- `src/topo.rs`: `WinTopo`, zaznavanje skupin procesorjev in NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: trostanska zbuditvena zastavica in zbuditev prek `PostQueuedCompletionStatus`, implementacija `WinWake`.
- `src/ioring.rs`: dinamično nalaganje `IoRing`, `IoRingBridge`, `IoRingSummary` in povezovanje čakalnih dokončanj.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, predpomnilnik Winsock razširitev in kodiranje naslovov.
- `src/tcp.rs`: implementacija `TcpDriver`, `AcceptEx`/`ConnectEx`, vektorsko pošiljanje in sprejemanje, upravljanje prejemkov in `TransmitFile`.
- `src/udp.rs`: implementacija `UdpDriver`, pošiljanje in sprejemanje na vrsto, kontrolne poruke USO/URO in povratna pot paket za paketom.
- `src/uds.rs`: implementacija `UdsDriver`, kodiranje lokalnih naslovov in čiščenje zastalih poti.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` in Overlapped datotečne primitive.
- `src/signal.rs`: naročnina na dogodke konzole in `WinSignal`.
- `examples/wake_cancel.rs`: demonstracija prenavlakenega zbuditve, pomožnega praznjenja, zakasnitve oddaje in čiščenja mirujočih virov.

## Uporaba in vmesniki

Naslednji celoten zagnljiv primer ustreza `examples/wake_cancel.rs`:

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

### Osnovni gonilnik in prenavlakena zbuditev

- `WinPlatform` implementira `Platform`, `probe_topo` vrne `WinTopo`, `new_driver` ustvari na trenutno nito vezan `Rc<WinDriver>` ter prenavlakeno `WinWake`; `WinDriver::new` je ekvivalentno dostopen.
- `WinDriver` implementira `IoDriver`: `flush_submit` najprej izprazni pomožne vire in predaje signali, ob vklopljenem `fs` tudi praznjenje krožnega odseka; `submit_wait(None)` počaka dokončanje, zbuditev ali signal, `Some(d)` omeji trajanje čakanja, ničelna časovna meja izvede eno samo neblokirajoče zbiranje; `reclaim_idle` osvoji mirujoče strani zapestov, osirotene tovore in potrošene šibke kljuki; na voljo so tudi `has_dirty_reclaim`, `raw_poll_handle` in `local_wake`.
- `WinDriver` prinaša `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` in `nop_with_buf`; ob vklopljenem `net` tudi `wsa_ext_query_cnt`.
- `AuxDrain::drain` vrne število obravnavanih vnosov v tekočem kogu. `submit_wait` pred vstopom v jedro in po vrnitvi iz njega izprazni vsak zabeležen vir, zato vnosov, ki jih je jedrna niti vrgla v vrsto, ni treba čakati na ustreznik; vnosi iz drugih niti prispeljo skupaj s zbuditvijo.
- `WinWake` implementira `RemoteWake`, `wake` lahko kličemo iz poljubne niti. Po zaprtju ročaja klic postane no-op; ko je ciljni krog v teku ali že čaka na obveščanje, se spremeni le skupna zastavica, zapis zbuditve se odda šele, ko je ciljni krog v mirovanju. `post_cnt` šteje dejanske oddaje v jedro.

### Zaznavanje topologije in ura

- `WinTopo` implementira `Topology`, prebere jedra procesorjev, NUMA vozla in skupine procesorjev, filtrira po za proces razpoložljivih skupinah ter `allowed_cpu_li` razvrsti po vozlach, fizikalnih jedrih in številki. `pin_current` s skupinsko afiniteto veže trenutno niti, `pin_verify` prebere skupino in masko za preverjanje.
- `WinClock` implementira `Clock`; `now_ns` in `mono_now_ns` bereta iz perf counters; frekvenca se prebere le ob prvem vprašanju in predpomni, pretvorba uporablja 128-bitno vmesno vrednost, da se izogne preseganju.
- Modul `platform` obstaja le v Windowskih gradnjah, `IS_NATIVE` je vedno prava vrednost.

### Splošne vtičnice in predpomnilniki

Zahteva vklop lastnosti `net`.

- `UnboundSock` ovija deskriptor, ki še ni pripadnil kromu, implementira `AsRawSocket` in `AsSocket`; s `domain` in `sock_type` se pokaže družina protokolov in vrsta, predmet pa se lahko po vrednosti prenese med nitmi.
- `WinSock` je vtičnica, ki jo je krog že posvojil; ponuja `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` in `is_bound`, implementira `AsRawSocket`; ob vklopljenem `tcp` tudi `AsKtlsFd`. Ob odkritju se prekinejo vse tekoče operacije ročaja in deskriptor se zapre.
- `WinBufPool` ponuja `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` in `mapped_byte_cnt`; `WinManagedBuf` ponuja `len`, `cap`, `is_empty`, `class`, `as_slice` in implementira `Deref<[u8]>` ter `AsRef<[u8]>`.
- `WinDriver` implementira `NetDriver` in ponuja `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` in `sock_close`. Vse vtičnice se odprejo v prekrivajočem, nepodporočem načinu in nastavijo v neblokirajoč; ob posvojitvi se vežejo na port tega kroga in po `SockCfg` uporabijo ponovno uporabo naslovov, `TCP_NODELAY`, sprejemne/odstotkovne predpomnike in `IPV6_V6ONLY`.

### TCP prenos

- Ob vklopljenem `tcp` `WinDriver` implementira `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` in `tcp_shutdown`.
- `tcp_accept_unbound` sprejema z `AcceptEx`, nov deskriptor se odpre zunaj portu, zato se ga lahko najprej prenese v drugo jedro in nato posvoji; `tcp_connect` in `tcp_connect_with` vzpostavita povezavo z `ConnectEx`, slednji pošlje prvi paket skupaj s roko-stisom.
- Vektorsko pošiljanje in sprejemanje do 16 vgradbenih `WSABUF`; presežek se prenese v naložbeni prostor; `tcp_send_zc` deluje kot `tcp_send` – prekrivajoča oddaja sama po sebi ne kopira klicateljevega predpomnilnika.
- `tcp_recv_managed` s ničelnim `WSARecv` počaka na berljivost, prebere `FIONREAD` in po namigu izposodi najmanjši predpomninski blok iz skupine; če podatki pridejo na druge prejemnike, se blok vrne in se ponovno počaka.
- Ko sta hkrati vklopljeni `fs` in `tcp`, `WinDriver::send_file_handle` in `SendFileDriver::send_file_raw` z `TransmitFile` prenašajo v blokih, omejitev na blok 0x7FFF_FFFE B; ob zgodnjem koncu datoteke se vrne število poslanih bajtov.

### UDP vrstno pošiljanje in razdeljevanje

Zahteva vklop lastnosti `udp`.

- `WinDriver` implementira `UdpDriver` z sinhronimi nastavitvami (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinhronimi posameznimi in vrstnimi pošiljanji/sprejemanji (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ter neblokirajočo hitro potjo (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Omejitev na vrsto je 64 datagramov, razdeljevanje največ 512 segmentov. `gso_max_seg` prebere `UDP_SEND_MSG_SIZE` in preveri, ali podajnik podpira USO; če podpira, vrne celoten tovorni proračun, sicer 1; napake zaradi nemanjkajoče podpore ali presega omejitve se samodejno povrnejo na posamezno pošiljanje.
- `set_gro` z `UDP_RECV_MAX_COALESCED_SIZE` omogoči prejemno združevanje; nezmogljiv podajnik to nastavitev ignorira. Kontrolne vmesnike prejemnih sporočil se po dolžini in zamiku preverjajo ena za drugo; ob trganju ali poškodovanju se razkodiranje ustavi.
- `set_tos_ecn` za IPv4 zapiše `IP_TOS`, za IPv6 pa `IPV6_TCLASS`; prejemnik iz priloženega razreda prometa v `IP_RECVTOS` oziroma `IPV6_RECVTCLASS` izloži spodnja dva bita kot ECN kod.
- Datagramske vtičnice ob posvojitvi z `SIO_UDP_CONNRESET = FALSE` preprečijo, da se ICMP nedosegljivost vrsta v nadaljnjih sprejemih izraža kot `WSAECONNRESET`; hkrati se vklopi `IP_RECVTOS`, za IPv6 pa tudi `IPV6_RECVTCLASS` in `IP_RECVTOS`.

### Unix domenske vtičnice

Zahteva vklop lastnosti `uds`.

- `WinDriver` implementira `UdsDriver` in ponuja `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` in `uds_shutdown`.
- Pot mora biti datotečna pot, kodibilna v UTF-8; zavrnejo se prazne poti, abstraktna imena z NUL na začetku, notranji NUL ter dolžine, ki skupaj z zaključnim NUL ne vstanejo v `sun_path`.
- Windows zahteva, da ciljna vtičnica za `ConnectEx` ima lokalni naslov, zato stranski klic pred povezavo najprej poveže na tri-bajt prazen naslov; `AcceptEx` za vsak prejem rezervira polna shramba naslova na obeh straneh ter predpisano rezervo.
- Ob `WSAEADDRINUSE` `uds_bind` preveri vnos: izbriše se le vtičnična datoteka, ki še vedno kaže na reparse point in za katero testni klic vrne `WSAECONNREFUSED`, nato se klic ponovi; aktivni poslušalci, navadne datoteke, katalogi in simbole povezave ostanejo nespremenjeni.

### Datotečne operacije in pošiljanje brez kopiranja

Zahteva vklop lastnosti `fs`.

- `WinFile` implementira `AsRawHandle` in `Debug`. Ročaj se shranjuje kot `Rc<OwnedHandle>`, vsaka tekoča operacija drži svojo kopijo; po preklicu prihodnosti in zavrženju vrednosti ročaj zapre zadnji lastnik.
- `WinDriver` implementira `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` ter `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` in `file_write_at` kadar je na voljo oddajo v `IoRing`, dodajanje in nepodprti datotečni ročaji pa uporabijo Overlapped; `file_sync` najprej poskusi krožno izpraznitev, ob neuspehu preda `FsOffload`; `file_set_len` in `file_alloc` z `SetFileInformationByHandle` uporabita `FileEndOfFileInfo` oziroma `FileAllocationInfo`, slednje samo poveča rezervacijo, ne zmanjša; `file_advise` ne spremeni podatkov in takoj vrne uspeh.
- `overlapped_read_at` in `overlapped_write_at` nujno uporabljata pot prek portu dokončanja, da se povratno vejo lahko preveri na jedrih s podporo obel. `fs_offload_pending_cnt` in `fs_offload_orphan_cnt` opazujeta naloge v teku in preklicene, a še nezbrane.
- `FsOffload` se zavihti ob prvem blokirajočem datotečnem klicu, enonitno izvaja odpiranje, sinhronizacijo, spreminjanje dolžine, predhodno dodelitev, metaoperacije in katalogske operacije; naloge prispeljo po kanalu, dokončan rezultat in ena zbuditev se vrneta kromu, ob izhodu kroga se najprej zapre kanal, nato počaka konec niti.
- `ioring_info` vrne `Option<IoRingSummary>`, kjer `version`, `sq_size`, `cq_size` ter `can_read`, `can_write`, `can_flush`, `can_cancel` opisujejo trenutni obel; `ioring_sentinel_cnt` in `ioring_cqe_cnt` štejeta zapise zbuditev in dokončanje. Ko obel ni na voljo, vse operacije ostanejo na Overlapped povratni poti.

### Konzolni signali

Zahteva vklop lastnosti `signal`.

- `WinSignal` je ročaj za naročnino na dogodke konzole; `WinDriver` implementira `SignalDriver`: `signal_supported` vrne `SignalSet::SHUTDOWN`, ki pokriva prekinitev, zapiranje, izklop, odjavo in končenje (`CTRL_CLOSE_EVENT` se preslika v `SignalKind::Close`, `SignalKind::Hangup` pa je izključno Unix in tukaj vrne nemanjkajočo podporo); `signal_open` preveri zahtevano množino, `signal_next` počaka naslednjo predajo. Ročaj na krog samo šibko sklicuje, po uničenju kroga klic vrne napako; uporaba tega ročaja prek gonilnika drugega kroga se zavrne, `signal_close` idempotentno sprosti naročnino. Pred odprtjem novega ročaja se zberejo zgodovinske predaje, dogodki se na nov ročaj ne predrežejo.

### Prekrižni gradnja zunaj Windowsa

Na ciljih, ki niso Windows, se gonilniki, omrežje, datoteke in signali ne prevajajo; izvoženi so le `WinError` ter `From<WinError> for io::Error`, modul `platform` pa ne obstaja. Zgornja delovna prostorjava s tem lahko prek platforme prevaja in preverja na Linuxu, macOS in podobnih okoljih.

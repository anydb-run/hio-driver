[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Windows iza hio-a za MSVC toolchain, implementiran izravno na temelju completion portova i Windows 11 `IoRing`a, pruža ciklusu na jednoj jezgri topologiju procesorskih skupina, buđenje preko nitki, TCP, UDP, Unix domenske soketove i datotečne primitive.

Completion portovi u Windowsu ne razlikuju tipove događaja; jednim čekanjem istodobno se može prikupiti više zapisova o dovršenju. `hio_win` za svaki ciklus stvara privatni port s konkurentnošću 1, pa slanje, prikupljanje i buđenje rade u istoj niti; kad logičkih procesora ima više od 64, afinitet se kodira po procesorskim skupinama. Sloj datoteka u Windowsu 11 usmjerava događaje o dovršenju `IoRing`a u isti port putem `NtAssociateWaitCompletionPacket`a; starije jezgre i nepodržane operacije se vraćaju na Overlapped.

## Ključne značajke

- Više procesorskih skupina: `WinTopo` putem `GetLogicalProcessorInformationEx`a čita jezgre, NUMA čvorove i afinitet skupina, a `GetProcessGroupAffinity`om filtrira procesore nedostupne procesu; identifikator CPU-a kodiran je kao `broj_skupine << 6 | bit_u_skupini`, a postavljanje nitki poziva `SetThreadGroupAffinity`.
- Slotovi s nultom alocacijom: svaka operacija u tijeku zauzima jedan 64-bajtni slot poravnan na liniju keša; prvih 32 bajta točno pokriva 64-bitni `OVERLAPPED`, a adresu koju jezgra vraća upravo je adresa slota; keš osnovnih adresa stranica od 4 kB rješa adrese natrag u slotove, a tuđe ili zastarjele adrese se odbacuju bez demreferenciranja. Jedan poziv `GetQueuedCompletionStatusEx` prikuplja najviše 256 zapisa.
- Buđenje bez sustavnog poziva: `WinWake` usklađuje pošiljatelja i ciljni ciklus s trostano zajedničkom zastavicom (radi, obaviješteno, neaktivno); kad ciljni ciklus radi ili već ima čekajuću obavijest, mijenja se samo atomska zastavica; zapis o buđenju se pošalje putem `PostQueuedCompletionStatus`a tek kad je cilj prešao u neaktivno stanje.
- Odlagano rješavanje proširenih pokazivača: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg` i `WSASendMsg` svi se po obitelji adresa pitaju jednom po ciklusu, a rezultat se kešira; neuspjeh se također kešira. Inicijalno `XP1_IFS_HANDLES` isprobira svaku obitelj adresa; kad je podržana, postavljaju se `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` i `FILE_SKIP_SET_EVENT_ON_HANDLE`, pa sinhrona dovršanja više ne šalju zapise.
- Upravljanje primanjem: `tcp_recv_managed` prvo čeka čitljivost nul-bajtnim `WSARecv`om bez zauzimanja bafera; zatim `FIONREAD`om očitava broj čitljivih bajtova, posuđuje najbližu klasu veličine prema uputi i čita sve odjednom.
- UDP segmentacija i spajanje: `UDP_SEND_MSG_SIZE` osigurava segmentaciju na strani slanja (USO), najviše 512 segmenata po pozivu, IPv4 ograničenje opterećenja 65507 bajtova, IPv6 65487; `UDP_RECV_MAX_COALESCED_SIZE` uključuje spajanje na strani primanja (URO), `UDP_COALESCED_INFO` i klasa prometa dekodiraju se iz kontrolnih bafera `WSAMSG`a s provjerom granica. Kod usvajanja soketa `SIO_UDP_CONNRESET` isključuje prijavu ICMP pogrešaka o nedostupnom portu.
- Unix domenski soketovi: `AF_UNIX` tokovni soketovi od Windowsa 10; putanje se kodiraju u UTF-8 završene NUL znakom, odbacuju se prazne putanje, apstraktna imena, unutarnji NUL i preduge putanje; klijent prije povezivanja veže tri-bajtnu praznu adresu. Kod `WSAEADDRINUSE` brišu se samo zastarjeli soketovi koji su i dalje točke ponovnog rješavanja i čija isprobna veza vraća `WSAECONNREFUSED`.
- Datotečni i direktorijski primitivi: `IoRing` u Windowsu 11 preuzima pozicionirano čitanje/pisanje i osvrće; dodavanje, metadata operacije i starije jezgre idu preko Overlapped-a; blokirajući pozivi poput otvaranja s istekom, promjene duljine i enumeracije direktorija predaju se jedninitkoj `FsOffload` nitki koja se pokreće pri prvom upotrebljavanju. `TransmitFile` šalje datotečni raspon u soket, ograničenje po pozivu 0x7FFF_FFFE bajtova.

## Zastavice značajki

| Značajka   | Uključuje | Nove sposobnosti |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Zadano prazno | Nema | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Nema | Implementacija `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` |
| `tcp`      | `net` | Implementacija `TcpDriver`, `AcceptEx`/`ConnectEx` povezivanje, vektorsko slanje/primanje, upravljanje primanjem |
| `udp`      | `net` | Implementacija `UdpDriver`, batch slanje/primanje do 64 paketa, USO/URO, ECN |
| `uds`      | `net` | Implementacija `UdsDriver`, kodiranje `AF_UNIX` putanja i čišćenje zastarjelih putanja |
| `fs`       | Nema | `WinFile`, `IoRingSummary`, implementacija `FsDriver`, otkrivanje `IoRing`a i `FsOffload` |
| `signal`   | Nema | `WinSignal`, implementacija `SignalDriver`, `simulate_ctrl_event` |

Kad su istovremeno uključene `fs` i `tcp`, `WinDriver` dodatno implementira `SendFileDriver` i pruža `send_file_handle` te `send_file_raw`, koristeći `TransmitFile` za prijenos s datoteke u soket.

## Raspored datoteka

- `src/lib.rs`: organizacija modula, zastavice značajki i javni izvozi na korijenu cratea.
- `src/error.rs`: `WinError` i pretvorba u `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, tablica slotova, keš adresi stranica i prikupljanje s completion porta.
- `src/topo.rs`: `WinTopo`, otkrivanje procesorskih skupina i NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: trostana zastavica buđenja i `PostQueuedCompletionStatus` buđenje, implementacija `WinWake`.
- `src/ioring.rs`: dinamičko učitavanje `IoRing`a, `IoRingBridge`, `IoRingSummary` i povezivanje paketa čekanja.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, keš Winsock proširenja i kodiranje adresa.
- `src/tcp.rs`: implementacija `TcpDriver`, `AcceptEx`/`ConnectEx`, vektorsko slanje/primanje, upravljanje primanjem i `TransmitFile`.
- `src/udp.rs`: implementacija `UdpDriver`, batch slanje/primanje, USO/URO kontrolne poruke i po-paketni fallback.
- `src/uds.rs`: implementacija `UdsDriver`, kodiranje lokalnih adresa i čišćenje zastarjelih putanja.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` i Overlapped datotečni primitivi.
- `src/signal.rs`: pretplata na konzolne događaje i `WinSignal`.
- `examples/wake_cancel.rs`: demo buđenja preko nitki, pomoćnog pražnjenja, privremenog slanja i oslobađanja neaktivnih slotova.

## Upotreba i sučelje

Sljedeći potpuni izvršiv primjer odgovara `examples/wake_cancel.rs`:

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

### Osnovni driver i buđenje preko nitki

- `WinPlatform` implementira `Platform`, `probe_topo` vraća `WinTopo`, `new_driver` stvara `Rc<WinDriver>` vezan na trenutnu nit te `WinWake` koji se može proslijediti preko nitki; `WinDriver::new` je ekvivalentno dostupan.
- `WinDriver` implementira `IoDriver`: `flush_submit` prvo prazni pomoćne izvore i predaje signala, a kad je uključena `fs` provuče i prstenasti red; `submit_wait(None)` čeka dovršetak, buđenje ili signal, `Some(d)` ograničava trajanje čekanja, nultno trajanje radi samo jednu neblokiranu prikupljanju; `reclaim_idle` oslobađa neaktivne slotne stranice, usvojena opterećenja i zastarjele slabe hookove; dodatno pruža `has_dirty_reclaim`, `raw_poll_handle` i `local_wake`.
- `WinDriver` nosi `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` i `nop_with_buf`; kad je uključena `net`, dostupno je i `wsa_ext_query_cnt`.
- `AuxDrain::drain` vraća broj obradivanih stavki u ovoj rundi. `submit_wait` pred ulazak u jezgru i nakon povratka prazni registrirane izvore, pa stavke koje glavna nit ubaci ne čekaju tajmer, a stavke iz drugih nitki dolaze zajedno s buđenjem.
- `WinWake` implementira `RemoteWake`, `wake` se može pozvati iz bilo koje niti. Nakon zatvaranja ručke poziv postaje prazna operacija; kad ciljni ciklus radi ili već ima čekajuću obavijest, mijenja se samo zajednička zastavica, zapis o buđenju se šalje tek kad je cilj neaktivan. `post_cnt` broji predaje koje su zaista ušle u jezgru.

### Otkrivanje topologije i sat

- `WinTopo` implementira `Topology`, čita jezgre, NUMA čvorove i procesorske skupine, filtrira po grupama dostupnim procesu i poreda `allowed_cpu_li` po čvoru, fizičkoj jezgri i broju. `pin_current` veže trenutnu nit grupnim afinitetom, `pin_verify` pročitava natrag broj grupe i masku za provjeru.
- `WinClock` implementira `Clock`, `now_ns` i `mono_now_ns` čitaju performansni brojač; frekvencija se čita i kešira samo pri prvom upitu, pretvorba koristi 128-bitni privremeni iznos da se izbjegne prekomjerno.
- Modul `platform` postoji samo u Windows build-u, `IS_NATIVE` je uvijek točno.

### Opći soketovi i baferi

Potrebno je uključiti značajku `net`.

- `UnboundSock` inkapsulira deskriptor još ne pripadajući nekom ciklusu, implementira `AsRawSocket` i `AsSocket`, obitelj protokola i tip mogu se pregledati s `domain` i `sock_type`, a vrijednost se može ponesiti preko nitki.
- `WinSock` je soket već usvojen od strane ciklusa, pruža `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` i `is_bound`, implementira `AsRawSocket`; kad je uključena `tcp`, dodatno implementira `AsKtlsFd`. Pri uništavanju prvo se opitu sve operacije u tijeku za tu ručku, zatim se zatvara deskriptor.
- `WinBufPool` pruža `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` i `mapped_byte_cnt`; `WinManagedBuf` pruža `len`, `cap`, `is_empty`, `class`, `as_slice` te implementira `Deref<[u8]>` i `AsRef<[u8]>`.
- `WinDriver` implementira `NetDriver`, pruža `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` i `sock_close`. Svi soketovi otvaraju se u preklapajućem, nebaštinskom načinu i postavljaju se u neblokiran; pri usvojenju vezu se na port ovog ciklusa, a prema `SockCfg` primjenjuju se ponovna upotreba adrese, `TCP_NODELAY`, slanje/primanje bafera i `IPV6_V6ONLY`.

### TCP prijenos

- Nakon uključivanja značajke `tcp`, `WinDriver` implementira `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` i `tcp_shutdown`.
- `tcp_accept_unbound` prima putem `AcceptEx`, novi deskriptor otvara se izvan porta, pa se prvo može ponijeti na drugu jezgru pa usvojiti; `tcp_connect` i `tcp_connect_with` grade vezu s `ConnectEx`, pritom drugi šalje prvi paket s rukoivanjem.
- Vektorsko slanje/primanje ograničeno je na 16 inline `WSABUF` elemenata, prekoračenje se prebacuje na stog; `tcp_send_zc` je isto kao `tcp_send`, preklapajuće slanje samo po sebi više ne kopira bafer pozivatelja.
- `tcp_recv_managed` čeka čitljivost nul-bajtnim `WSARecv`om, nakon čitanja `FIONREAD`a posuđuje najmanju klasu bafera iz poola prema uputi; kad drugi čitatelj otme podatke, pool blok se vraća i ponovno se čeka.
- Kad su istovremeno uključene `fs` i `tcp`, `WinDriver::send_file_handle` i `SendFileDriver::send_file_raw` koriste `TransmitFile` za blok-po-blok prijenos, ograničenje po bloku 0x7FFF_FFFE bajtova; kod ranijeg kraja datoteke vraća se broj poslatih bajtova.

### UDP batch i segmentacija

Potrebno je uključiti značajku `udp`.

- `WinDriver` implementira `UdpDriver` s sinhronom konfiguracijom (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinhronim pojedinačnim i batch slanjem/primanjem (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) te neblokiranom brzim putem (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Ograničenje po batchu iznosi 64 datagrama, segmentacija slanja do 512 segmenata. `gso_max_seg` čita `UDP_SEND_MSG_SIZE` da provjeri podržava li pružatelj USO; kad podržava, vraća cijeli proračun opterećenja, inače 1; greške o nepodržanoj segmentaciji ili prekoračenju automatski vraćaju na po-paketno slanje.
- `set_gro` uključi/isključi spajanje primanja putem `UDP_RECV_MAX_COALESCED_SIZE`; nedostupni pružatelji to postavljanje ignoriraju. Kontrolni baferi primate poruke provjeravaju se po duljini i pomaku redom; pri rezanju ili oštećenju dekodiranje se zaustavlja.
- `set_tos_ecn` za IPv4 upisuje `IP_TOS`, za IPv6 `IPV6_TCLASS`; na strani primanja niža dva bita klase prometa priložene preko `IP_RECVTOS`a ili `IPV6_RECVTCLASS`a uzimaju se kao ECN kodna točka.
- Datagram soketovi pri usvojenju s `SIO_UDP_CONNRESET = FALSE` sprječavaju da ICMP nedostupnost porta u daljnjem primanju nastupa kao `WSAECONNRESET`; istovremeno se uključi `IP_RECVTOS`, a za IPv6 dodatno `IPV6_RECVTCLASS` i `IP_RECVTOS`.

### Unix domenski soketovi

Potrebno je uključiti značajku `uds`.

- `WinDriver` implementira `UdsDriver` s `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` i `uds_shutdown`.
- Putanja mora biti datotečni sustav putanja koja se može kodirati u UTF-8; prazne putanje, apstraktna imena čiji je prvi byte NUL, unutarnji NUL te duljine koje s konačnim NUL ne stanu u `sun_path` — sve se odbacuju.
- Windows traži da ciljni soket za `ConnectEx` prvo ima lokalnu adresu, pa klijent prvo veže tri-bajtnu praznu adresu; `AcceptEx` pri svakom primanju rezervira puno adresaske za obje strane te marginu koju dokumentacija traži.
- `uds_bind` kod `WSAEADDRINUSE` pregledava stavku: briše se i ponavlja samo ako je soketova datoteka i dalje točka ponovnog rješavanja i isprobna veza vraća `WSAECONNREFUSED`; aktivni listeneri, obične datoteke, direktoriji i simboličke veze ostaju neizmijenjeni.

### Datotečne operacije i zero-copy slanje

Potrebno je uključiti značajku `fs`.

- `WinFile` implementira `AsRawHandle` i `Debug`. Ručka se čuva kao `Rc<OwnedHandle>`, svaka operacija u tijeku ima vlastitu kopiju, pa čak i nakon opoziva futurea i odvajanja vrijednosti posljednji posjednik zatvara ručku.
- `WinDriver` implementira `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, te `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` i `file_write_at` kad je moguće slanjem u `IoRing`a, dodavanje i nepodržane datotečne ručke idu preko Overlapped-a; `file_sync` preferira prstenasto osvrtavanje, pri neuspjehu predaje `FsOffload`u; `file_set_len` i `file_alloc` izvode se `SetFileInformationByHandle`om s `FileEndOfFileInfo` i `FileAllocationInfo`, pritom se rezervacija samo širi a ne sužava; `file_advise` ne mijenja podatke, izravno vraća uspjeh.
- `overlapped_read_at` i `overlapped_write_at` prisilno idu completion port putnjom, što omogućuje fiksiranje fallback grane na jezgri s prstenom radi provjere. `fs_offload_pending_cnt` i `fs_offload_orphan_cnt` promatraju nezavršene te opozivene ali neprikupljene zadatke.
- `FsOffload` pokreće se pri prvom blokiranom datotečnom pozivu, jedninitko izvođenje otvaranja, sinhronizacije, promjene duljine, prealokacije, metadata i direktorijskih operacija; zadatci stižu kanalom, završni rezultat i jedno buđenje vraćaju se u ciklus, pri izlasku ciklusa prvo se zatvori kanal pa se čeka kraj niti.
- `ioring_info` vraća `Option<IoRingSummary>`, pri čemu `version`, `sq_size`, `cq_size` te `can_read`, `can_write`, `can_flush`, `can_cancel` opisuju trenutni prsten; `ioring_sentinel_cnt` i `ioring_cqe_cnt` broje zapise o buđenju i stavke o dovršenju. Kad prsten nije dostupan, sve operacije ostaju Overlapped fallback.

### Konzolni signali

Potrebno je uključiti značajku `signal`.

- `WinSignal` je pretplatnička ručka za konzolne događaje; `WinDriver` implementira `SignalDriver`: `signal_supported` vraća `SignalSet::SHUTDOWN`, pokrivajući prekidanje, izlaz, zatvaranje, odjave i prekid (`CTRL_CLOSE_EVENT` preslikava se u `SignalKind::Close`, `SignalKind::Hangup` dostupan je samo na Unixu, ovdje se vraća nepodržano); `signal_open` provjerava traženi skup, `signal_next` čeka sljedeću predaju. Ručka samo slabo referencira pripadajući ciklus, poziv nakon uništenja ciklusa vraća grešku; korištenje ručke putem drivera drugog ciklusa odbija se, `signal_close` idempotentno oslobađa pretplatu. Pri otvaranju nove ručke prvo se prikupi prethodna predaja, događaji se ne ponavljaju na njoj.

### Ne-Windows cross-build

Na ne-Windows ciljevima ne kompiliraju se moduli drivera, mreže, datoteka i signala; izvozi se samo `WinError` te `From<WinError> for io::Error`, a modul `platform` ne postoji. Gornji radni prostor time može dovršiti krosplatno kompiliranje i provjeravanje u Linux, macOS i sličnim okruženjima.

[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Windows back-end za hio runtime, namenjen MSVC alatnom lancu, direktno implementiran preko kompletirajnih portova i Windows 11 `IoRing`-a, koji jednoznachnom izvršnom petlji obezbeđuje topologiju procesorskih grupa, buđenje između niтова, TCP, UDP, soketе Unix domaina i primitive zadatke.

Kompletirajni portovi u Windows-u ne razlikuju tipove događaja, pa jedno čekanje može istovremeno da poženje više zapisa o završetku. `hio_win` za svaku petlju kreira privatni port sa stepenom konkurentnosti 1, čime spaja podnošenje, žetvu i buđenje u jedan thread; kada logičkih procesora bude više od 64, afinitet se kodira prema procesorskim grupama. Fajlski nivo na Windows 11 završne događaje `IoRing`-a preko `NtAssociateWaitCompletionPacket` uključuje u isti port, a stari kernel i nepodržane operacije vraćaju se na Overlapped.

## Osnovne karakteristike

- Višeprocesorske grupe: `WinTopo` preko `GetLogicalProcessorInformationEx` čita procesorska jezgra, NUMA čvorove i afinitet grupe, a preko `GetProcessGroupAffinity` filtrira procesore koje proces ne može da koristi; identifikacija CPU-a kodira se kao `broj_grupe << 6 | bit_u_grupi`, a pri postavljanju poziva se `SetThreadGroupAffinity`.
- Nulu-alokacioni otvor za završetak: svaka operacija u toku zauzima otvor od 64 bajta, poravnat prema linijama keša, prvih 32 bajta tačno obuhvataju 64-bitni `OVERLAPPED`, a adresa koju kernel vrati jeste adresa otvora; keš bazne adrese od 4 KB rešava adresu nazad na otvor, a spoljne ili zastareле adrese se odmah odbacuju bez dereference. Jedan poziv `GetQueuedCompletionStatusEx` može da poženje do 256 zapisa.
- Buđenje bez sistemskih poziva: `WinWake` koristi trostanični zajednički flag — trči, obavešten, slobodan — da koordinira pošiljaoca i ciljanu petlju; kada ciljana petlja trči ili već ima čekanu notifikaciju, menja se samo atomski flag, a `PostQueuedCompletionStatus` se koristi za dostavljanje zapisa o buđenju samo kada cilj je već ušao u stanje slobodan.
- Polugano rešavanje ekstenzijskih pokazivača: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg` i `WSASendMsg` u svakoj petlji jednom opslužuju po adresnoj porodici i keširaju rezultat, pri čemu se keširaju i neuspesi. Tokom inicijalizacije, za svaku adresnu porodicu se ispituje pomoću `XP1_IFS_HANDLES`; kada je podržano, postavljaju se `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` i `FILE_SKIP_SET_EVENT_ON_HANDLE`, pa završetak synchronize ne dostavlja dodatni zapis.
- Upravljani prijem: `tcp_recv_managed` prvo pomoću `WSARecv` sa nula bajta čeka na čitljivost, ne zauzimajući bafer; zatim preko `FIONREAD` čita broj čitljivih bajta, po naznaku koristi najbližu veličinu klase, pa zatim u jednom koraku čita podatke.
- UDP segmentacija i spajanje: `UDP_SEND_MSG_SIZE` obezbeđuje segmentaciju na strani slanja (USO), sa najviše 512 segmenata po pozivu, gornji limit tereta za IPv4 je 65507 bajta, za IPv6 je 65487 bajta; `UDP_RECV_MAX_COALESCED_SIZE` uključuje spajanje na strani prijema (URO), a `UDP_COALESCED_INFO` i klasa saobraćaja se dekodiraju iz kontrolnog bafera `WSAMSG` uz proveru granica. Pri usvajanju soketeta, preko `SIO_UDP_CONNRESET` se isključuje prijavljivanje greške ICMP port nedostupan.
- Soketi Unix domaina: strujni soketi `AF_UNIX` od Windows 10, putanja se kodira prema UTF-8 i završava se NUL, odbacuju se prazna putanja, apstraktni nazivi, unutrašnji NUL i predugačke putanje; klient pre povezivanja prvo vezuje trobajnu praznu adresu. Pri `WSAEADDRINUSE` brišu se samo zastareli soket-fajlovi koji su još uvek tačke ponovnog analiziranja i čiji se probni poziv za povezivanje vraća `WSAECONNREFUSED`.
- Fajlske i direktorijumske primitive: `IoRing` na Windows 11 preuzima locirano čitanje/pisanje i osvežavanje, dok se dopunsko pisanje, metapodaci i stari kerneli bave preko Overlapped; blokirajući pozivi poput otvaranja sa vremenskim ograničenjem, promene dužine i pregleda директоријума preuzima jednoniтовski `FsOffload`, lansiran pri prvoj upotrebi. `TransmitFile` predaje fajlski interval soketetu, s gornjim limitom od 0x7FFF_FFFE bajta po pozivu.

## Kontrola karakteristika

| Naziv karakteristike | Zavisno uključeno | Novo sposobnosti                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Prazna karakteristika po defaultu | Nema | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Nema       | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, implementacija `NetDriver` |
| `tcp`      | `net`    | Implementacija `TcpDriver`, `AcceptEx`/`ConnectEx` uspostavljanje veze, vektorsko slanje/prijem, upravljani prijem |
| `udp`      | `net`    | Implementacija `UdpDriver`, grupno slanje/prijem od 64 paketa, USO/URO, ECN |
| `uds`      | `net`    | Implementacija `UdsDriver`, `AF_UNIX` kodiranje putanje i oporavak zastarelih putanja |
| `fs`       | Nema       | `WinFile`, `IoRingSummary`, implementacija `FsDriver`, `IoRing` provera i `FsOffload` |
| `signal`   | Nema       | `WinSignal`, implementacija `SignalDriver`, `simulate_ctrl_event` |

Kada su istovremeno uključene `fs` i `tcp`, `WinDriver` dodatno implementira `SendFileDriver` i obezbeđuje `send_file_handle` i `send_file_raw`, koristeći `TransmitFile` da završi prenos fajla u soket.

## Raspored fajlova

- `src/lib.rs`: organizacija modula, kontrola karakteristika i javni izvoz iz korena crate-a.
- `src/error.rs`: `WinError` i konverzija u `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, tablica otvora, keš adresa stranica i žetva kompletirajnih portova.
- `src/topo.rs`: `WinTopo`, procesorske grupe i NUMA provera, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: trostanični flag budnosti i buđenje preko `PostQueuedCompletionStatus`, implementira `WinWake`.
- `src/ioring.rs`: dinamičko učitavanje `IoRing`, `IoRingBridge`, `IoRingSummary` i povezivanje sa paketima čekanja završetka.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, keš Winsock ekstenziji и kodiranje adresa.
- `src/tcp.rs`: implementacija `TcpDriver`, `AcceptEx`/`ConnectEx`, vektorsko slanje/prijem, upravljani prijem i `TransmitFile`.
- `src/udp.rs`: implementacija `UdpDriver`, grupno slanje/prijem, USO/URO kontrolne poruke i povratak na slanje/prijem po paketu.
- `src/uds.rs`: implementacija `UdsDriver`, kodiranje lokalne adrese и oporavak zastarelih putanja.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` и Overlapped fajlske primitive.
- `src/signal.rs`: pretplata na događaje konzole и `WinSignal`.
- `examples/wake_cancel.rs`: demonstracija buđenja između niтовa, pomoćnog ispuštanja, privremenog podnošenja i oporavka slobodnih resursa.

## Korišćenje i interfejsi

Sledeći kompletno izvršni primer odgovara `examples/wake_cancel.rs`:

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

### Osnovni drajver i buđenje između niti

- `WinPlatform` implementira `Platform`, `probe_topo` vraća `WinTopo`, `new_driver` kreira `Rc<WinDriver>` vezan za trenutnu nit и `WinWake` koji može da se prenosi između niтовa; `WinDriver::new` je ekvivalentno dostupan.
- `WinDriver` implementira `IoDriver`: `flush_submit` prvo ispušta pomoćne izvore и dostavljanje signala, a kada je `fs` uključena, zatim ispušta kružni red; `submit_wait(None)` čeka na završetak, buđenje ili signal, `Some(d)` ograničava trajanje čekanja, vreme nule radi samo jednu neblokirajuću žetvu; `reclaim_idle` vraća slobodne stranice otvora, siročad opterećenja и zastareле slabe ukrepove; takođe obezbeđuje `has_dirty_reclaim`, `raw_poll_handle` и `local_wake`.
- `WinDriver` poseduje `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` i `nop_with_buf`; kada je `net` uključena, obezbeđuje `wsa_ext_query_cnt`.
- `AuxDrain::drain` vraća broj stavki obrađenih u ovom ciklusu. `submit_wait` ispušta svaki put pre ulaska u kernel i po povratku, prema tome stavke koje je uneo kružni thread ne moraju da čekaju tajmer, а stavke koje su uneli drugi niтовi stižu zajedno sa buđenjem.
- `WinWake` implementira `RemoteWake`, `wake` može da se poziva iz bilo koje niti. Nakon zatvaranja handle, poziv postaje prazna operacija; kada ciljana petlja trči ili već postoji čekan obaveštenje, menja se samo zajednički flag, а zapis o buđenju se dostavlja samo kada je cilj slobodan. `post_cnt` broji stvarne dostavljanja koja su ušla u kernel.

### Utvaranje topologije i sat

- `WinTopo` implementira `Topology`, čita procesorska jezgra, NUMA čvorove и procesorske grupe, filtrira prema grupama dostupnim procesu, i sortira `allowed_cpu_li` po čvoru, fizičkom jezgru i broju. `pin_current` vezuje trenutnu nit preko afiniteta grupe, `pin_verify` čita nazad broj grupe и proverava masku.
- `WinClock` implementira `Clock`, `now_ns` и `mono_now_ns` oba čitaju brojač performansi; frekvencija se čita и kešira samo pri prvom upitu, konverzija koristi 128-bitnu privremenu vrednost da bi se izbegao preklop.
- Modul `platform` postoji samo u Windows izgradnji, `IS_NATIVE` je uvek tačno.

### Opšti sokетi i baferi

Potrebno je uključiti `net` karakteristiku.

- `UnboundSock` embladi deskriptor koji još nije pripojen nekoj petlji, implementira `AsRawSocket` и `AsSocket`, preko `domain`, `sock_type` može da prikaže protokolsku porodicu и tip, i može da pređe između niтовa po vrednosti.
- `WinSock` je soket koji je petlja već usvojila, obezbeđuje `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` и `is_bound`, implementira `AsRawSocket`; kada je `tcp` uključena, dodatno implementira `AsKtlsFd`. Pri destrukciji prvo se canceluju sve operacije u toku za ovaj handle, pa se zatim zatvara deskriptor.
- `WinBufPool` obezbeđuje `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` и `mapped_byte_cnt`; `WinManagedBuf` obezbeđuje `len`, `cap`, `is_empty`, `class`, `as_slice`, i implementira `Deref<[u8]>` и `AsRef<[u8]>`.
- `WinDriver` implementira `NetDriver`, obezbeđuje `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` и `sock_close`. Svi soketi se otvaraju u overlap, ne-nasledujućem režimu и postavljaju se kao neblokirajući; pri usvajanju se vezuju za port ove petlje, и prema `SockCfg` primenjuju reusing adrese, `TCP_NODELAY`, bafere za slanje/prijem и `IPV6_V6ONLY`.

### TCP prenos

- Nakon uključivanja `tcp` karakteristike, `WinDriver` implementira `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`.
- `tcp_accept_unbound` koristi `AcceptEx` za prijem, novi deskriptor se otvara izvan porta, može prvo da pređe na drugo jezgro pa da bude usvojen; `tcp_connect` и `tcp_connect_with` koriste `ConnectEx` da uspostave vezu, ovaj drugi šalje prvi paket zajedno sa rukovanjem.
- Vektorsko slanje/prijem ima granicu od 16 inline `WSABUF`, nakon prekoračenja prelazi na heap; `tcp_send_zc` je isto što i `tcp_send`, overlap slanje sam po sebi više ne kopira bafer pozivača.
- `tcp_recv_managed` čeka na čitljivost pomoću `WSARecv` sa nula bajta, nakon čitanja `FIONREAD` po naznaki koristi blok iz bazena najmanje veličine; kada podaci budu uzeti od drugog čitaoca, blok se vraća u bazen i čekanje se ponavlja.
- Kada su istovremeno uključene `fs` и `tcp`, `WinDriver::send_file_handle` и `SendFileDriver::send_file_raw` koriste `TransmitFile` za prenos po blokovima, gornji limit po bloku je 0x7FFF_FFFE bajta; kada se fajl završi ranije, vraća se broj već poslatih bajta.

### UDP grupna obrada i segmentacija

Potrebno je uključiti `udp` karakteristiku.

- `WinDriver` implementira `UdpDriver`, uključuje sinhronu konfiguraciju (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinhrono slanje/prijem pojedinačnih paketa и grupno (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) и neblokirajući brzi put (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Gornji limit za jednu grupu je 64 datagrama, segmentacija pri slanju najviše 512 segmenata. `gso_max_seg` čita `UDP_SEND_MSG_SIZE` da bi utvrdio da li provajder podržava USO, kada podržava vraća celokupan budžet tereta, inače vraća 1; greške zbog nepodržane segmentacije ili prekoračenja limita automatski se vraćaju na slanje po paketu.
- `set_gro` uključuje/isključuje spajanje na strani prijema preko `UDP_RECV_MAX_COALESCED_SIZE`; provajderi koji ne podržavaju ignorisu ovo postavljanje. Kontrolni bafer primljene poruke se proveravа pojedinačno prema dužini i ofsetu, pri prekidima ili oštećenju dekodiranje se zaustavlja.
- `set_tos_ecn` za IPv4 upisuje `IP_TOS`, za IPv6 upisuje `IPV6_TCLASS`; na primarnoj strani, od klase saobraćaja dodate preko `IP_RECVTOS` ili `IPV6_RECVTCLASS` uzimaju se najniža dva bita kao ECN tačka koda.
- Datagram soketi pri usvajanju preko `SIO_UDP_CONNRESET = FALSE` sprečavaju da ICMP greška port nedostupan se ispolji kao `WSAECONNRESET` u kasnijim primivima; istovremeno se uključuje `IP_RECVTOS`, za IPv6 se dodatno uključuju `IPV6_RECVTCLASS` и `IP_RECVTOS`.

### Soketi Unix domaina

Potrebno je uključiti `uds` karakteristiku.

- `WinDriver` implementira `UdsDriver`, obezbeđuje `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` и `uds_shutdown`.
- Putanja mora biti putanja fajlovskog sistema koja se može kodirati prema UTF-8; prazna putanja, apstraktni nazivi čiji je prvi bajt NUL, unutrašnji NUL, и dužina koja čak i sa završnim NUL ne može da stane u `sun_path` biće odbijeni.
- Windows zahteva da ciljni soket za `ConnectEx` prvo ima lokalnu adresu, pa klient prvo vezuje trobajnu praznu adresu; `AcceptEx` za svaki prijem rezerviše kompletno adresno skladište za obe strane и dodatni prostor koji zahtevaju dokumentacija.
- `uds_bind` pri susretu sa `WSAEADDRINUSE` proverava tu stavku: samo soket-fajlovi koji su još uvek tačke ponovnog analiziranja и čiji se probni poziv za povezivanje vraća `WSAECONNREFUSED` biće obrisani и ponovani; aktivni slušaoci, obični fajlovi, direktorijumi и simboličke veze ostaju ostavљeni nepromenjenи.

### Operacije fajlova i slanje bez kopiranja

Potrebno je uključiti `fs` karakteristiku.

- `WinFile` implementira `AsRawHandle` и `Debug`. Handle se čuva kao `Rc<OwnedHandle>`, svaka operacija u toku ima svoju klon, nakon canceliranja future и odbacivanja vrednosti, još uvek ga zatvara poslednji nosilac.
- `WinDriver` implementira `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, и takođe `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` и `file_write_at` se, kada je dostupno, podnose na `IoRing`, dopunsko pisanje и nepodržani handlevi fajlova prelaze na Overlapped; `file_sync` prvo koristi osvežavanje kružnog reda, a nakon neuspeja predaje se `FsOffload`; `file_set_len` и `file_alloc` se obavљaju preko `SetFileInformationByHandle` sa `FileEndOfFileInfo` и `FileAllocationInfo`, ovaj drugi samo širi rezervaciju i ne smanjuje je; `file_advise` ne menja podatke, i odmah vraća uspeh.
- `overlapped_read_at` и `overlapped_write_at` forsiraju put kompletirajnog porta, kako bi se vratio grana učvršćena na kernel sa podržanim ringom za verifikaciju. `fs_offload_pending_cnt` и `fs_offload_orphan_cnt` nadziru nezavršene i cancelovane, ali nepožnjevane zadatke.
- `FsOffload` se pokreće pri prvom blokirajućem fajlskom pozivu, jednonitno obavљa otvaranje, sinhronizaciju, promenu dužine, prealokaciju, operacije na metapodacima и direktorijumima; zadaci se šalju preko kanala, rezultati završetka и jedno buđenje se vraćaju petlji, kada petlja izlazi prvo se zatvara kanal, pa se zatim čeka završetak niti.
- `ioring_info` vraća `Option<IoRingSummary>`, gde `version`, `sq_size`, `cq_size` и `can_read`, `can_write`, `can_flush`, `can_cancel` opisuju trenutni ring; `ioring_sentinel_cnt` и `ioring_cqe_cnt` broje zapise o buđenju и stavke završetka. Kada ring nije dostupan, sve operacije ostaju na Overlapped povratku.

### Signali konzole

Potrebno je uključiti `signal` karakteristiku.

- `WinSignal` je handle pretplate na događaje konzole, `WinDriver` implementira `SignalDriver`: `signal_supported` vraća `SignalSet::SHUTDOWN`, pokriva prekid, izlaz, zatvaranje, odjavu i prekid (`CTRL_CLOSE_EVENT` se mapira na `SignalKind::Close`, `SignalKind::Hangup` obezbeđuje samo Unix, ovde se vraća nepodržano); `signal_open` proverava zahtevanu skup, `signal_next` čeka na sledeće dostavljanje. Handle je samo slabo reference na petlju kojoj pripada, nakon uništenja petlje poziv vraća grešku; korišćenje handle preko drajvera druge petlje biće odbijeno, `signal_close` idempotentno oslobađa pretplatu. Pre otvaranja novog handle prvo se požnjava istorijsko dostavljanje, događaji se ne reprostiru na njega.

### Krоs-kompilacija za ne-Windows

Za ciljeve van Windows-a se ne kompiluju drajver, mreža, fajlski и signalni moduli, izvozi se samo `WinError` и `From<WinError> for io::Error`, modul `platform` takođe ne postoji. Gornji radni prostor tako može da obavi kružnu kompilaciju и proveru u okruženjima kao što su Linux, macOS и sl.

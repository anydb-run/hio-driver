[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

A hio futtatókörnyezet Windows-háttere, az MSVC eszközlánchoz, közvetlenül I/O completion portokra és a Windows 11 `IoRing`-re épülve; az egymagos végrehajtási hurok számára processzorcsoport-topológiát, szálak közötti ébresztést, TCP-, UDP-, Unix domain socket- és fájlprimitíveket biztosít.

A Windows I/O completion portjai nem különböztetik meg az eseménytípusokat; egyetlen várakozás egyszerre több completion bejegyzést is begyűjthet. A `hio_win` minden ciklushoz 1 párhuzamosságú privát portot hoz létre, és a beküldést, a begyűjtést és az ébresztést ugyanarra a szálra tereli; ha a logikai processzorok száma meghaladja a 64-et, az affinitás processzorcsoport szerint kódolódik. A fájlréteg Windows 11-en az `IoRing` completion eseményeit a `NtAssociateWaitCompletionPacket` segítségével ugyanabba a portba vonja, a régi kernelek és a nem támogatott műveletek esetén Overlapped-re esik vissza.

## Alapvető jellemzők

- Több processzorcsoport: a `WinTopo` a `GetLogicalProcessorInformationEx` függvénnyel olvassa be a processzormagokat, a NUMA-csomópontokat és a csoportaffinitást, majd a `GetProcessGroupAffinity` függvénnyel kiszűri a folyamat számára elérhetetlen processzorokat; a CPU-azonosító kódolása `csoportszám << 6 | csoporton belüli bit`, elhelyezéskor a `SetThreadGroupAffinity` hívódik meg.
- Allokációmentes completion slotok: minden folyamatban lévő művelet egy 64 bájtos, cache-sorhoz igazított slotot foglal, amelynek első 32 bájtja pontosan lefedi a 64 bites `OVERLAPPED` szerkezetet; a kernel által visszaadott cím maga a slot címe; a 4 KB-os oldalalapú gyorsítótár a címet visszafejti a slotra, az idegen vagy elavult címeket pedig hivatkozás nélkül eldobja. Egy `GetQueuedCompletionStatusEx` legfeljebb 256 bejegyzést gyűjt be.
- Rendszerhívás nélküli ébresztés: a `WinWake` egy futó, értesített és tétlen állapotú háromállású megosztott jelzővel hangolja össze a küldőt és a célciklust; ha a célciklus fut, vagy már van függőben lévő értesítése, csak az atomi jelzőt módosítja, és csak akkor küld ébresztési bejegyzést a `PostQueuedCompletionStatus` segítségével, amikor a cél már tétlen állapotba került.
- Kiterjesztett mutatók lusta feloldása: az `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` függvényeket címcsaládonként ciklusonként egyszer kérdezi le, és az eredményt gyorsítótárazza, a sikertelenséget is beleértve. Inicializáláskor `XP1_IFS_HANDLES`-szel próbálja ki az egyes címcsaládokat, és ha támogatottak, beállítja a `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` és a `FILE_SKIP_SET_EVENT_ON_HANDLE` jelzőket; a szinkron befejezés ekkor már nem küld bejegyzést.
- Menedzselt fogadás: a `tcp_recv_managed` először nulla bájtos `WSARecv`-vel vár olvashatóságra, puffert nem foglal; majd a `FIONREAD`-del beolvassa az olvasható bájtok számát, a tipp alapján a legközelebbi méretosztályt kölcsönzi, és egyetlen művelettel beolvassa.
- UDP szegmentálás és egyesítés: a `UDP_SEND_MSG_SIZE` küldőoldali szegmentálást (USO) tesz lehetővé, egy műveletben legfeljebb 512 szegmenssel; az IPv4 hasznos terhelés felső korlátja 65507 bájt, az IPv6-é 65487 bájt; az `UDP_RECV_MAX_COALESCED_SIZE` bekapcsolja a fogadóoldali egyesítést (URO); a `UDP_COALESCED_INFO` és a forgalmi osztály a `WSAMSG` vezérlőpufferéből, határérték-ellenőrzéssel dekódolódik. A socket átvételekor a `SIO_UDP_CONNRESET` kapcsolja ki az ICMP „port elérhetetlen” hibák jelentését.
- Unix domain socket: a Windows 10 óta elérhető `AF_UNIX` folyam-socketek; az útvonalak UTF-8-ként kódolódnak és NUL-lal végződnek; az üres útvonalak, absztrakt nevek, belső NUL-ok és túl hosszú útvonalak elutasításra kerülnek; a kliens csatlakozás előtt egy három bájtos üres címet köt. `WSAEADDRINUSE` esetén csak az a régi socketfájl törlődik, amely még újraelemzési pont, és a próbacsatlakozás `WSAECONNREFUSED`-del tér vissza.
- Fájl- és könyvtárprimitívek: Windows 11-en az `IoRing` végzi a pozicionált olvasást/írást és a flush-t; a hozzáfűző írás, a metaadat-műveletek és a régi kernelek Overlapped útvonalra esnek; az időtúllépéses megnyitás, a hossz átírása, a könyvtárfelsorolás és más blokkoló hívások az első használatkor elinduló egyszálú `FsOffload`-hoz kerülnek. A `TransmitFile` a fájl egy intervallumát küldi be a socketbe, egy műveletben legfeljebb 0x7FFF_FFFE bájtot.

## Feature-kapuzás

| Feature neve | Együtt engedélyezi | Új képességek                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Alapértelmezett üres feature | Nincs | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | Nincs | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` implementációja |
| `tcp` | `net` | `TcpDriver` implementációja, `AcceptEx`/`ConnectEx` kapcsolatépítés, vektoros küldés/fogadás, menedzselt csomagfogadás |
| `udp` | `net` | `UdpDriver` implementációja, 64 csomagos kötegelt küldés/fogadás, USO/URO, ECN |
| `uds` | `net` | `UdsDriver` implementációja, `AF_UNIX` útvonalkódolás és elavult útvonalak begyűjtése |
| `fs` | Nincs | `WinFile`, `IoRingSummary`, `FsDriver` implementációja, `IoRing` szondázás és `FsOffload` |
| `signal` | Nincs | `WinSignal`, `SignalDriver` implementációja, `simulate_ctrl_event` |

Ha az `fs` és a `tcp` egyszerre be van kapcsolva, a `WinDriver` ezenkívül implementálja a `SendFileDriver`-t, és biztosítja a `send_file_handle` és a `send_file_raw` metódusokat, amelyek a `TransmitFile`-lel végzik a fájlból socketbe történő átvitelt.

## Fájlelrendezés

- `src/lib.rs`: modulszervezés, feature-kapuzás és a crate gyökér nyilvános exportjai.
- `src/error.rs`: `WinError` és az `io::Error`-ba történő átalakítás.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, slottábla, oldalcím-gyorsítótár és a completion portok begyűjtése.
- `src/topo.rs`: `WinTopo`, processzorcsoport- és NUMA-szondázás, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: háromállású ébrenléti jelző és `PostQueuedCompletionStatus`-alapú ébresztés, a `WinWake` implementációja.
- `src/ioring.rs`: `IoRing` dinamikus betöltése, `IoRingBridge`, `IoRingSummary` és a várakozó completion csomagok hozzárendelése.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock kiterjesztés-gyorsítótár és címkódolás.
- `src/tcp.rs`: `TcpDriver` implementációja, `AcceptEx`/`ConnectEx`, vektoros küldés/fogadás, menedzselt csomagfogadás és `TransmitFile`.
- `src/udp.rs`: `UdpDriver` implementációja, kötegelt küldés/fogadás, USO/URO vezérlőüzenetek és csomagonkénti visszaesés.
- `src/uds.rs`: `UdsDriver` implementációja, helyi cím kódolása és elavult útvonalak begyűjtése.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` és Overlapped fájlprimitívek.
- `src/signal.rs`: konzolesemény-feliratkozás és `WinSignal`.
- `examples/wake_cancel.rs`: szálak közötti ébresztés, segéd-drain, staging beküldés és tétlen visszanyerés bemutatója.

## Használat és interfész

Az alábbi teljesen futtatható példa az `examples/wake_cancel.rs` fájlnak felel meg:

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

### Alap illesztő és szálak közötti ébresztés

- A `WinPlatform` implementálja a `Platform`-ot; a `probe_topo` `WinTopo`-t ad vissza; a `new_driver` az aktuális szálhoz kötött `Rc<WinDriver>`-t és szálak között átadható `WinWake`-et hoz létre; a `WinDriver::new` ezzel egyenértékűen használható.
- A `WinDriver` implementálja az `IoDriver`-t: a `flush_submit` először leüríti a segédforrásokat és a jelzéskézbesítéseket, majd ha az `fs` be van kapcsolva, a gyűrűpuffert is kiüríti; a `submit_wait(None)` completionre, ébresztésre vagy jelzésre vár; a `Some(d)` korlátozza a várakozási időt; nulla időtartam esetén csak egy nem blokkoló begyűjtést végez; a `reclaim_idle` visszanyeri a tétlen slotoldalakat, az árva terheléseket és a lejárt gyenge horgokat; emellett biztosítja a `has_dirty_reclaim`, `raw_poll_handle` és `local_wake` metódusokat.
- A `WinDriver` alapból biztosítja a `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` és `nop_with_buf` metódusokat; a `net` bekapcsolása után a `wsa_ext_query_cnt`-et is.
- Az `AuxDrain::drain` a jelenlegi körben feldolgozott bejegyzések számát adja vissza. A `submit_wait` a kernelbe lépés előtt és a visszatérés után egyszer-egyszer leüríti a regisztrált forrásokat, így a magszál által benyomott bejegyzésekhez nem kell időzítőre várni, a többi szál által benyomott bejegyzések pedig az ébresztéssel együtt érkeznek meg.
- A `WinWake` implementálja a `RemoteWake`-et; a `wake` bármely szálból hívható. A handle lezárása után a hívás no-opként viselkedik; ha a célciklus fut, vagy már van függőben lévő értesítése, csak a megosztott jelző módosul; ébresztési bejegyzés csak akkor kerül kézbesítésre, amikor a cél tétlen. A `post_cnt` a ténylegesen kernelbe jutó kézbesítések számát számlálja.

### Topológiaszondázás és óra

- A `WinTopo` implementálja a `Topology`-t: beolvassa a processzormagokat, a NUMA-csomópontokat és a processzorcsoportokat, a folyamat által elérhető csoportokra szűr, és a `allowed_cpu_li`-t csomópont, fizikai mag, szám szerint rendezi. A `pin_current` csoportaffinitással köti az aktuális szálat, a `pin_verify` pedig visszaolvassa a csoportszámot és a maszkot, és ellenőrzi őket.
- A `WinClock` implementálja a `Clock`-ot; a `now_ns` és a `mono_now_ns` egyaránt a teljesítményszámlálót olvassa; a frekvencia csak az első lekérdezéskor olvasódik be és gyorsítótárazódik, az átváltás 128 bites köztes értékkel kerüli el a túlcsordulást.
- A `platform` modul csak Windows-buildben létezik, az `IS_NATIVE` mindig igaz.

### Általános socketek és pufferek

A `net` feature-t be kell kapcsolni.

- Az `UnboundSock` egy még egyetlen ciklushoz sem rendelt leírót (descriptor) csomagol, implementálja az `AsRawSocket` és `AsSocket` trait-eket; `domain` és `sock_type` segítségével megtekinthető a protokollcsalád és a típus, és szálak között érték szerint átvihető.
- A `WinSock` egy már a ciklus által átvett socket; biztosítja a `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` és `is_bound` metódusokat, és implementálja az `AsRawSocket`-ot; `tcp` bekapcsolása után az `AsKtlsFd`-t is. Destruáláskor először az adott handle összes folyamatban lévő műveletét törli, majd lezárja a descriptor-t.
- A `WinBufPool` biztosítja a `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` és `mapped_byte_cnt` metódusokat/tagokat; a `WinManagedBuf` a `len`, `cap`, `is_empty`, `class`, `as_slice` elemeket, valamint implementálja a `Deref<[u8]>` és `AsRef<[u8]>` trait-eket.
- A `WinDriver` implementálja a `NetDriver`-t, és biztosítja a `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` és `sock_close` metódusokat. Minden socketet overlapped, nem örökölhető módban nyit meg, és nem blokkolóra állít; átvételkor az aktuális ciklus portjához köti, majd a `SockCfg` szerint alkalmazza a cím-újrafelhasználást, a `TCP_NODELAY`-t, a küldő/fogadó puffereket és az `IPV6_V6ONLY`-t.

### TCP-átvitel

- A `tcp` feature bekapcsolása után a `WinDriver` implementálja a `TcpDriver`-t: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` és `tcp_shutdown`.
- A `tcp_accept_unbound` az `AcceptEx`-szel fogad; az új descriptor a porton kívül nyílik meg, így előbb más magra vándoroltatható, csak azután átvehető/adoptálható; a `tcp_connect` és a `tcp_connect_with` a `ConnectEx`-szel épít kapcsolatot, utóbbi az első csomagot a kézfogással együtt küldi ki.
- A vektoros küldés/fogadás 16 beágyazott `WSABUF`-ig használ beágyazott tárat, efelett átkerül a heapre; a `tcp_send_zc` ugyanaz, mint a `tcp_send`, mivel az overlapped küldés maga már nem másolja a hívó által adott puffert.
- A `tcp_recv_managed` nulla bájtos `WSARecv`-vel vár olvashatóságra; a `FIONREAD` kiolvasása után a tippnek megfelelően a legkisebb méretű poolblokkot kölcsönzi; ha az adatot egy másik olvasó elviszi, visszaadja a poolblokkot, és újra várakozik.
- Ha az `fs` és a `tcp` egyszerre be van kapcsolva, a `WinDriver::send_file_handle` és a `SendFileDriver::send_file_raw` a `TransmitFile`-lel darabokban továbbít, egy darab felső korlátja 0x7FFF_FFFE bájt; ha a fájl előbb véget ér, a már elküldött bájtok számát adja vissza.

### UDP kötegelés és szegmentálás

Az `udp` feature-t be kell kapcsolni.

- A `WinDriver` implementálja az `UdpDriver`-t, amely tartalmazza a szinkron konfigurációt (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), az aszinkron egy- és kötegelt csomagos küldést/fogadást (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), valamint a nem blokkoló gyorsútvonalakat (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Egy köteg felső korlátja 64 datagram, szegmentált küldésnél legfeljebb 512 szegmens. A `gso_max_seg` a `UDP_SEND_MSG_SIZE`-t olvassa ki, hogy eldöntse, a szolgáltató támogatja-e az USO-t; támogatás esetén a teljes hasznos terhelésre vonatkozó keretet adja vissza, ellenkező esetben 1-et; a nem támogatott szegmentálás vagy a korlát túllépése esetén automatikusan visszaesik csomagonkénti küldésre.
- A `set_gro` a `UDP_RECV_MAX_COALESCED_SIZE`-zel kapcsolja ki/be a fogadási egyesítést; a nem elérhető szolgáltatók figyelmen kívül hagyják ezt a beállítást. A fogadott üzenetek vezérlőpufferét hossz és eltolás szerint egyenként ellenőrzi; csonkolás vagy sérülés esetén leáll a dekódolással.
- A `set_tos_ecn` IPv4 esetén az `IP_TOS`-t, IPv6 esetén az `IPV6_TCLASS`-t állítja; a fogadó oldal az `IP_RECVTOS` vagy `IPV6_RECVTCLASS` által csatolt forgalmi osztály alacsony két bitjét veszi ECN-kódpontként.
- A datagram socket átvételekor a `SIO_UDP_CONNRESET = FALSE` megakadályozza, hogy az ICMP „port elérhetetlen” későbbi fogadások során `WSAECONNRESET`-ként jelenjen meg; ezzel együtt bekapcsolja az `IP_RECVTOS`-t, IPv6 esetén pedig külön az `IPV6_RECVTCLASS`-t és az `IP_RECVTOS`-t is.

### Unix domain socket

Az `uds` feature-t be kell kapcsolni.

- A `WinDriver` implementálja az `UdsDriver`-t, és biztosítja az `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` és `uds_shutdown` metódusokat.
- Az útvonalnak UTF-8-ként kódolható fájlrendszer-útvonalnak kell lennie; az üres útvonalak, a NUL első bájttal kezdődő absztrakt nevek, a belső NUL-ok, valamint az olyan hosszúságok, amelyek a lezáró NUL-lal együtt sem férnek bele a `sun_path`-ba, elutasításra kerülnek.
- A Windows megköveteli, hogy a `ConnectEx` cél-socketének előbb legyen helyi címe, ezért a kliens először egy három bájtos üres címet köt; az `AcceptEx` minden fogadáskor a két oldal teljes címterét, valamint a dokumentáció által előírt tartalékot foglalja le.
- Amikor az `uds_bind` `WSAEADDRINUSE`-szel találkozik, megvizsgálja a bejegyzést: csak az a socketfájl törlődik és próbálódik újra, amely még újraelemzési pont, és a próbacsatlakozás `WSAECONNREFUSED`-del tér vissza; az aktív figyelőket, közönséges fájlokat, könyvtárakat és szimbolikus linkeket változatlanul hagyja.

### Fájlműveletek és nulla másolású küldés

Az `fs` feature-t be kell kapcsolni.

- A `WinFile` implementálja az `AsRawHandle` és a `Debug` trait-eket. A handle-t `Rc<OwnedHandle>`-ként tárolja; minden folyamatban lévő művelet a saját klónját birtokolja; a future megszakítása és az érték eldobása után is az utolsó birtokos zárja be.
- A `WinDriver` implementálja az `FsDriver`-t: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, valamint `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- A `file_read_at` és a `file_write_at` ha lehetséges, az `IoRing`-be küldi; a hozzáfűző írás és a nem támogatott fájlhandle-ek Overlapped útra váltanak; a `file_sync` először a gyűrűvel flush-ol, hiba esetén az `FsOffload`-hoz kerül; a `file_set_len` és a `file_alloc` a `SetFileInformationByHandle` `FileEndOfFileInfo`, illetve `FileAllocationInfo` paraméterével valósul meg; utóbbi csak növeli a lefoglalt területet, nem csökkenti; a `file_advise` nem változtat az adatokon, és azonnal sikerrel tér vissza.
- Az `overlapped_read_at` és az `overlapped_write_at` kikényszeríti a completion portos útvonalat, hogy a visszaesési ágat egy ringet támogató kernelben lehessen ellenőrizni. Az `fs_offload_pending_cnt` és az `fs_offload_orphan_cnt` a be nem fejezett, illetve a megszakított, de még be nem gyűjtött feladatokat figyeli.
- Az `FsOffload` az első blokkoló fájlhíváskor indul el, és egyszálúan végzi a megnyitást, a szinkronizálást, a hosszmódosítást, az előfoglalást, a metaadat- és könyvtárműveleteket; a feladatok csatornán keresztül jutnak el hozzá, a befejezési eredmény és egy ébresztés visszajut a ciklushoz, a ciklus kilépésekor pedig először a csatorna záródik be, majd a szál befejezésére vár.
- Az `ioring_info` `Option<IoRingSummary>`-t ad vissza, amelyben a `version`, `sq_size`, `cq_size`, valamint a `can_read`, `can_write`, `can_flush`, `can_cancel` írja le az aktuális ringet; az `ioring_sentinel_cnt` és az `ioring_cqe_cnt` az ébresztési bejegyzéseket és a completion elemeket számlálja. Ha a ring nem elérhető, minden művelet az Overlapped visszaesési úton marad.

### Konzoljelek

A `signal` feature-t be kell kapcsolni.

- A `WinSignal` a konzolesemény-feliratkozás handle-je; a `WinDriver` implementálja a `SignalDriver`-t: a `signal_supported` a `SignalSet::SHUTDOWN`-t adja vissza, amely lefedi a megszakítást, a kilépést, a lezárást, a kijelentkezést és a leállítást (`CTRL_CLOSE_EVENT` a `SignalKind::Close`-ra képeződik, a `SignalKind::Hangup`-et csak Unix kínálja, itt nem támogatottként tér vissza); a `signal_open` ellenőrzi a kért halmazt, a `signal_next` a következő kézbesítésre vár. A handle csak gyenge hivatkozást tart a hozzá tartozó ciklusra; a ciklus megsemmisülése után a hívás hibát ad vissza; ha egy másik ciklus illesztője használja ezt a handle-t, az elutasításra kerül; a `signal_close` idempotens módon szünteti meg a feliratkozást. Új handle megnyitása előtt a korábbi kézbesítések begyűjtésre kerülnek, így az események nem játszódnak vissza rá.

### Nem Windows-os cross build

Nem Windows célokon nem fordulnak le a driver-, hálózat-, fájl- és jelzésmodulok; csak a `WinError` és a `From<WinError> for io::Error` kerül exportálásra, valamint a `platform` modul sem létezik. Így a felette lévő munkaterület Linuxon, macOS-en és más környezetekben is el tudja végezni a platformfüggetlen fordítást és ellenőrzést.

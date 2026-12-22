# hio_mac

Backend macOS pre runtime hio, implementovaný priamo na rozhraní `kevent64` z `kqueue`; jednovejaderovému výkonnostnému slučke poskytuje správu topológie a kvality služby, prevláknoové prebúdanie, cache pripravenosti socketov, TCP, UDP, Unix doménové sokety a súborový pool spúšťaný na vyžiadanie.

macOS nepodporuje `eventfd` a nedokáže vykonávať asynchrónne odovzdanie socketom. `hio_mac` nese slučku jedným `kqueue` popisovačom; odovzdávanie, zháňanie aj prebúdanie konvergujú do jedného cesta; bežné súbory nemôže poháňať `kqueue`, preto sa zverujú poolu súborových vlákien spúšťanému na vyžiadanie.

## Hlavné vlastnosti

- Jednoduchý popisovač udalostného cyklu: odovzdávanie, žatva a budenie zdieľajú jeden `kqueue`; zmeny sa odovzdávajú jadrám v šaržiach po 128 a čítajú sa odpočty `EV_ERROR`, limit udalostnej šarže je taktiež 128.
- Hranovo spúšťaná pripravenosť: pri prvej adopcii sa dočasne uložia `EVFILT_READ` a `EVFILT_WRITE` (`EV_CLEAR`); registrácia sa odovzdáva hromadne s ďalším `submit_wait`, v stabilnom stave odber aj odosielanie už nekladú do frontu zmeny; obaly popisovačov zdieľajú `hio_reactor::Sock` zdieľaného reaktora, priamo napojené na jednovejaderovú cache `Rc<SockReady>`, kritická cesta je bez zámkov. Po úspešnom odovzdaní sa na základe spotrebovanej predpony priamo zapisuje `set_registered(true)`, už sa nedešifruje `udata` ani nevyhľadáva v tabuľke; označovacie náklady spáreného filtra sú nezávislé od dĺžky zmeny; spotrebovanú predponu posúva kurzor `change_head`, už sa nepresúva chvost. Ak sa predpona preruší v strede páru, daný pár zostáva visieť a odpočíta sa len spotrebovaný počet; uvoľnenie socketu označí len jeho zmeny hrobovou značkou a odstráni príslušnú visúcu položku, chvost sa raz pri ďalšom odovzdaní stlačí, už sa pre každý socket neusporiadavajú zvyšné indexy.
- Rozdelené odložené uvoľnenie: keď sa uzavrie slučka, ktorej popisovač je požičaný, uvoľňovacie položky sa radia do frontu zoskupené podľa vlastníckej slučky; každé kolo odnesie len zoskupenie vlastnej slučky, čakajúce položky iných slučiek sa do skenovania nezarúbia, zoskupenia zmiznutých slučiek uvoľní toto vlákno jednotne pred dokončením jadra.
- Adaptácia základnej stránky a zarovnania: dávkový buffer `getattrlistbulk` sa zaokrúhľuje nahor podľa `hio_buf::page_byte()`; rozsah `F_PREALLOCATE` sa zaokrúhľuje smerom von podľa `hio_buf::io_align()` (základná stránka s veľkosťou najmenej 4 KiB), pričom 4 KiB sa už nepovažujú za veľkosť stránky Apple Silicon.
- Medzivláknové budenie: `MacWake` drží zdieľanú vlajku bdelosti a registrované `EVFILT_USER`; ak cieľový cyklus beží, zmení sa len vlajka, do jadra vstupuje pomocou `NOTE_TRIGGER` až keď cieľ spí alebo má ísť do spánku.
- Umiestnenie kvality služby: `MacTopo` rozoznáva výkonnostné a efektívne jadra z `hw.perflevel*`; pri umiestňovaní nastavuje triedu kvality služby `pthread` a pripojí mach cache afinitné ukazovatele; slučka udalostí získa `QOS_CLASS_USER_INTERACTIVE`, blokovacie pracovné vlákna môžu cez `background_worker_init` získať `QOS_CLASS_UTILITY`, pri odmietnutí jадrem sa zachová iba dedičená trieda; triedu workera diskového poolu si `hio_fsblock` vyšetruje sám.
- Voliteľný diskový pool: `hio_fsblock::FsPool` sa spustí pri prvej súborovej operácii; pracovné vlákna s `QOS_CLASS_USER_INITIATED` rezídujú na výkonnostných jadriach, čím sa vyhýbajú latencii prebúdzania medzi klastrami pri synchronných záplavách; jadro a pracovné vlákna komunikujú cez dva na 128 bajtov zarovnané jednospolučníkové–jednoslušiteľské prstence; sloty prstencov sú obmedzené na jednu cache riadok (`FsOp` ≤ 48 B, `SubJob` a `DoneJob` ≤ 64 B), nečinné `OpenPath` a `IovSet` krabičky sa vracajú do poolu na opätovné použitie.
- Synchronná deštrukcia: `Drop` pre `MacFile` a `MacSock` priamo uvoľní deskriptory a registrácie pripravenosti cez predvolené `file_drop` / `sock_drop` v volajúcom vlákne, nealokuje úlohu a nezávisí od spúšťania slučky.
- Ortogonálne rezy funkcií: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty` a `signal` majú vlastné brány a príslušné primitíva sa zavádzajú podľa potreby.

## Ohradzovanie vlastností

- Predvolene prázdne funkcie: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (súčasne sa zapnú `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf` a zdieľaná tabuľka pripravenosti `hio_reactor`
- `tcp` (súčasne sa zapnú `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementácia `TcpDriver`, nadviazanie spojenia cez `connectx`, vektorové odosielanie a prijímanie, spravované prijímanie paketov podľa podnetu z `kevent64_s::data`
- `idle` (súčasne sa zapnú `tcp`, `hio_posix/idle`, `hio_slab/idle`): `IdlePoll`, súkromný jednorazový poller `kqueue` určený na dávkové sledovanie nečinnosti
- `udp` (súčasne sa zapnú `net`, `hio_posix/udp`, `hio_reactor/udp`): implementácia `UdpDriver`, dávkové odosielanie a prijímanie, odosielanie a prijímanie ECN, overovanie cieľa pripojených soketov
- `uds` (súčasne sa zapnú `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (atomárne odovzdávanie viacerých handleov cez `SCM_RIGHTS`)
- `fs` (súčasne sa zapnú `hio_fsblock`, `hio_posix/fs`): `MacFile`, `FsOp`/`FsPool` z `hio_fsblock`, kompletná sada asynchrónnych súborových operácií a `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (súčasne sa zapnú `hio_posix/fs`, `hio_fsblock` a `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/rúry) a `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); skenovanie adresárov aj tabuľky pripojených systémov sa vykonáva na diskovom pooli
- `shm` (súčasne sa zapne `hio_posix/shm`): `ShmDriver` a `MacShm` (`shm_open` + `mmap`)
- `proc` (súčasne sa zapne `hio_posix/proc`): `ProcSpawnDriver` (dedenie z bieleho zoznamu cez `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (súčasne sa zapne `hio_posix/tty`): `TtyDriver` a `MacRawGuard`
- `signal` (súčasne sa zapnú `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` a `MacSignal` (`EVFILT_SIGNAL`)

Pri súčasnom zapnutí `fs` a `tcp` implementuje `MacDriver` navyše `SendFileHost` a `SendFileDriver`, ktoré cez Darwin `sendfile` odosielajú intervaly súborov do soketu.

## Štruktúra súborov

- `src/lib.rs`: organizácia modulov, ohradzovanie vlastností a verejné exporty koreňa crate.
- `src/tune.rs`: platformne nezávislé čisté odvodenie: mapovanie tried kvality služby, zaokrúhľovanie čakacích časov podľa úsekov, zaokrúhľovanie intervalov `io_align` a náhradné odvolanie pri vyšetrení; testovateľné na ne-Darwin hostiteľoch.
- `src/topo.rs`: analýza topológie a umiestnenie kvality služby `MacTopo`, vyšetrenie základnej stránky a nízkeho príkonu, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: zdieľaná vlajka bdelosti a implementácia budenia `EVFILT_USER` – `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` a slučka udalostí `kevent64`, zdieľaný stav pripravenosti `ReactorInner`; dočasný zoznam používa kurzor `change_head` a značky hrobov na odstránenie presúvania jednotlivých soketov, `compact_dead_change` ich pri nasledujúcom odoslaní skomprimuje naraz, uvoľnenia a zmeny záujmu o zápis vstupujú do `hio_slab::DeferQueue` a pomocné vyprázdňovanie registrácií znovu využíva `hio_posix::aux`.
- `src/watch.rs`: implementácia `WatchDriver` na sledovanie adresárov, ukončenia procesov a surových deskriptorov; tabuľka slotov znovu využíva `hio_slab::GenSlab`, tokeny sledovania si v najvyššom bite uchovávajú značku watch a zatvorené handly vstupujú do oneskorenej fronty `DeferQueue`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, implementácia `ReactorHost` a predávanie `NetDriver` / `NetStdDriver` do zdieľaného reaktora.
- `src/tcp.rs`: presmerovanie v `TcpDriver`, nadviazanie spojenia cez `connectx`, implementácia `SendFileHost` (jedno `sendfile` s hornou hranicou `u64::MAX`) a rozptylové odosielanie cez `writev` v `StreamVecHost`.
- `src/udp.rs`: predávanie `UdpDriver` a hromadný spracovanie `recvmsg_x`/`sendmsg_x` cez `UdpBatchHost` s postupným spätným padom po paketoch.
- `src/uds.rs`: predávanie `UdsDriver`; Unix doménové adresy, viazanie a úprata zastaraných ciest sú zabezpečené zdieľaným reaktorom a `hio_posix::uds`.
- `src/fs.rs`: nepreľadný popisovač `MacFile`, viazanie `FsBlockHost`, predávanie `FsDriver` a `SendFileDriver`; `file_alloc` pred odovzdaním diskovému poolu zaokrúhli interval podľa `io_align`, diskový pool a bežné súborové operácie pochádzajú z `hio_fsblock`, POSIX súborové pomôcky z `hio_posix`.
- `src/fs_bulk.rs`: hromadné skenovanie `getattrlistbulk` a čítanie informácií o svazmi cez `FsBulkDirDriver`; hromadný buffer sa zaokrúhľuje hore na základnú stránku.
- `src/fs_ext.rs`: rozptylové čítanie a zápis, blokovanie rozsahov, odkazy a časové značky v `FsExtDriver`.
- `src/net_ext.rs`: ladenie soketov, nekonsumujúci náhľad a rozptylové datagramy v `NetExtDriver`.
- `src/uds_pass.rs`: odovzdávanie viacerých handleov cez `SCM_RIGHTS` a `MAX_PASS_FD`.
- `src/mount.rs`: snímka tabuľky pripojených systémov cez `EVFILT_FS` + `getfsstat` a zlučovanie rozdielov (znovu využíva `hio_trait::diff_mount_li`; zmeny zostávajúcej aj celkovej kapacity sa nepovažujú za opätovné pripojenie); sloty handleov znovu využívajú `hio_slab::GenSlab`, veľkosť bloku, celková kapacita a dostupná kapacita sa preberajú priamo z `statfs`; filter sa registruje pred prvou snímkou a snímka aj `pathconf` sa vykonávajú na diskovom pooli.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` a `tcp.rs` pokrývajú cieľovú analýzu dočasne uložených commitov, tabuľky pripravených udalostí, detekcie platformy, potvrdení signálov, oneskoreného uvoľnenia a zatvárania deskriptorov; integračné testy ako `tests/net_ready.rs` sa nachádzajú v koreňovom adresári `tests/`.
- `examples/wake_cancel.rs`: ukážka medzivláknového budenia, dodatočného vyprázdnenia, stohovaného odovzdávania a uvoľňovania voľného času.

## Použitie a rozhranie

Nasledujúci úplne spustiteľný príklad zodpovedá súboru [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Prevláknoové prebúdanie, pomocné vyprázdňovanie a dočasné odovzdanie na jednej macOS slučke udalostí.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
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

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Čas, počas ktorého môže odosielateľ bežať.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Interval medzi dvomi prebudeniami odosielateľa.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Krátky horný limit čakania na ukončenie ukázky.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Počet položiek, ktoré výrobca pri každom prebudení vloží.
  const ITEM_CNT: usize = 3;

  /// Zdroje pomocného vyprázdňovania, ktoré slučka vyprázdni pred a po každom čakaní.
  struct DrainHook {
    /// Počet položiek vložených výrobcom, ale ešte slučkou neuvoľnených.
    pending: Arc<AtomicUsize>,
    /// Počet položiek uvoľnených týmto hákom počas životnosti slučky.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Spustí ukážku.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS nedokáže fixovať ID vlákna; pri umiestňovaní sa preto požiadava trieda kvality služby pre vybrané jadro,
    // a navyše pripojí mach cache afinitné ukazovatele.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Slučka drží len slabé odkazy; zdroje si samy riadia svoju životnosť.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Bežné OS vlákna slučku nedržia, preto len zvýšia počet prebúdzaní,
    // a vložia prácu pre pomocné vyprázdňovanie.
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

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // Prebudenia, ktoré prídu pred resetom slučky do nečinnosti, urobia len ďalšie kolo neblokujúcim skenovaním
    // bez udalostí jadra, preto odosielateľ neustále prebúdza, kým sa nezaháňa skutočná udalosť prebudenia.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // Základná zostava neustavuje žiadne zmeny jadra, preto vyprázdňovanie nič neodovzdáva.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Obmedzené čakanie vráti odozvu aj bez dokončenia, keď časovač vyprší.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Úprata v nečinnosti uvoľní buffre, ktoré ostali po vyprázdnených záplavách.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Základný riadič a medzivláknové budenie

- `MacPlatform` implementuje `Platform`, `probe_topo` vráti `MacTopo`, `new_driver` vytvorí viazané na aktuálne vlákno `Rc<MacDriver>` a prevláknoovo prenositeľné `MacWake` a snaží sa nastaviť aktuálne vlákno na `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` je ekvivalentné; `new_with_tick` priamo prijíma čakacie úseky.
- `MacDriver` implementuje `IoDriver` a poskytuje `flush_submit`, `submit_wait`, `reclaim_idle` a `local_wake`. `submit_wait(None)` čaká na dokončenie, prebudenie alebo signál; `Some(d)` obmedzí dĺžku čakania; po inštalácii úseku sa nenulové čakanie zaokrúhľuje hore na ten úsek, neinštalovaný úsek alebo nulové čakanie ponecháva pôvodnú dĺžku, časový limit presahujúci `i32::MAX` sekúnd sa preruší.
- `MacDriver` navyše ponúka `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` a `register_aux_drain`. Po zapnutí `net` sú k dispozícii `ready_live_cnt`, `ready_seg_cnt`; po zapnutí `fs` sú k dispozícii `fs_pool_started` a `fs_pool`.
- `AuxDrain::drain` vráti počet položiek spracovaných v tomto kole. `submit_wait` pred spánkom a po návrate vyprázdni jeden raz registrované zdroje, takže položky odovzdané jadrovým vláknom netreba čakať na časovač, položky odovzdané inými vláknami prídu spolu s budením.
- `MacWake` implementuje `RemoteWake`, `wake` sa dá vyvolať z ľubovoľného vlákna. Po zavretí úchytu sa volanie stane prázdna operácia; ak cieľový cyklus beží, nastaví sa len zdieľaná vlajka, `EVFILT_USER` sa spustí až keď cieľ je voľný.

### Topologický prieskum a hodiny

- `MacTopo` implementuje `Topology`, číta `hw.nperflevels` a `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, označí úroveň nula ako výkonné jadrá a zvyšné ako efekčné; pri chýbajúcom strome skomplikuje na `hw.logicalcpu`, `hw.ncpu` a `hw.physicalcpu`.
- `pin_current` podľa typu jadra nastaví `QOS_CLASS_USER_INTERACTIVE` alebo `QOS_CLASS_UTILITY` a zapíše cache afinitnú etiketu pomocou `thread_affinity_policy`; `pin_verify` načíta späť afinitnú politiku, keď jadro nepodporuje dopyt, pouije sa vlastné kvalitatívne služby tohto vlákna.
- `probe_page_byte` uprednostňuje `hw.pagesize`, pri zlyhaní sa odvolá na `hio_buf::page_byte()`, ďalej na 4 KiB; `probe_low_power` číta len `HIO_LOW_POWER`, chýbajúca hodnota alebo `0` znamená `false`, pri zlyhaní vyšetrenia sa neprezleže zapne aktívne opytovanie.
- `profile_env` spojí základnú stránku, nízky príkon a predvolbu do `ProfileEnv`; macOS nemá NUMA ani cgroup, obe zostávajú vypnuté.
- `background_worker_init` sa dá priamo odovdať `hio_exec::BlockingCfg::with_worker_init`; `MacDriver` pri vytvorení používa rovnaký pramec na nastavenie aktuálneho vlákna do interaktívnej triedy. Oba používajú `pthread_set_qos_class_np` na nastavenie aktuálneho vlákna, pri zlyhaní sa zachová len dedičená trieda.
- `MacClock` implementuje `Clock`, `now_ns` aj `mono_now_ns` čítajú `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Hodiny poskytuje commpage, vzorkovanie nevstupuje do systémového volania a počas životnosti procesu zostáva monotónne.
- Modul `platform` existuje len pri macOS buildoch, `IS_NATIVE` je vždy pravda.

### Hardvérové prispôsobované úrovně

- Veľkosť stránky sa riadi podľa `hw.pagesize`, `io_align` je `max(4 KiB, page_byte)`; 16 KiB stránka Apple Silicon tak obmedzuje zároveň priame I/O buffre aj intervaly predalokácie.
- Slučka udalostí predvolene používa presné čakanie volajúceho; s nenulovým úsekom z `new_with_tick` sa obmedzený časový limit zaokrúhľuje hore na ten úsek, nulový časový limit stále vykoná len jedno neblokujúce skenovanie.
- P/E jadra sa určujú podľa `hw.perflevel*`, pri chýbaní sa všetky odvolajú na výkonnostné jadro; slučka udalostí získa interaktívnu triedu, blokovacie vlákna môžu nainštalovať utilitnú triedu, nastavenie môže v prevádzke bezpečne zlyhať, už viazané vlákna si udrží triedu jadra.
- Nízky príkon deklarujú spúšťajúci prostredníctvom `HIO_LOW_POWER` (neprázdne a nie `0` znamená zapnuté); po nastavení runtime núti `Interrupt` a vypne NAPI, macOS backend stav batérie sám neusúdzuje.

### Všeobecné sokety a buffery

Vyžaduje zapnutú vlastnosť `net`.

- `UnboundSock` zabalený popisovač ešte nepriradený k žiadnemu cyklu, implementuje `AsRawFd` a `AsFd`, možno pozerať protokolovú rodinu a typ pomocou `domain`, `sock_type`, a migrovať medzi jadrami hodnotou.
- `MacSock` je soket osvojený cyklusom, poskytuje `raw_fd`, `domain`, `sock_type` a `AsRawFd`. Tento typ sa nedá prenášať medzi vláknami, pri deštruktore sa vráti slot pripravenosti.
- `MacBufPool` a `MacManagedBuf` sú typové aliasy pre `hio_buf::ManagedBufPool` a `ManagedBuf` a zdieľajú rovnakú implementáciu ako ostatné backendy. Pool poskytuje `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` a `mapped_byte_cnt`; buffer poskytuje `len`, `cap`, `is_empty`, `class`, `as_slice` a implementuje `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` a `SetLen`.
- `MacDriver` implementuje `NetDriver` a poskytuje `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` a predvolené `sock_drop`. Novovytvorené deskriptory sa jednotne nastavujú na neblokujúci režim s `FD_CLOEXEC` a `SO_NOSIGPIPE`; podľa `SockCfg` sa na ne aplikuje opätovné použitie adresy, `TCP_NODELAY`, odosielacie a prijímacie vyrovnávacie pamäte a `IPV6_V6ONLY`. K dispozícii sú tiež `suspend_sock` a `resume_sock`: pri nečinnom pozastavení sa odstráni iba filter hlavného cyklu, pričom sa zachovajú deskriptor a sloty pripravených udalostí; pri obnovení sa deskriptor opätovne pripojí na rovnakom mieste bez nového prevzatia ani pridelenia stavu pripravenosti.
- Enkódovanie adries zapisuje do `sin_len` alebo `sin6_len`; pri dekode sa najprv overí, že dĺžka postačuje na pokrytie adresnej rodiny a príslušnej varianty, až potom sa prečítajú polia.

### TCP prenos a odosielanie súborov

- Po zapnutí vlastnosti `tcp` implementuje `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`.
- `tcp_connect_with` volá `connectx` a odošle prvý paket spolu so SYN; ak jadro spojenie odmietne, chyba sa okamžite prehodí ďalej bez opätovného pokusu cez bežné `connect`, takže pôvodná príčina zostane zachovaná. Po dokončení asynchrónneho vytvorenia spojenia sa pomocou `SO_ERROR` rozlišuje úspech od odmietnutia.
- Vektorové odosielanie/prijímanie používa `readv` a `writev`; do 16 `iovec` sa umiestnia na stosi, nad tento limit sa presunú na kopa a sú obmedzené `IOV_MAX`. `tcp_send_zc` na Darwin nemá cestu bez kopírovania, je to isté čo `tcp_send`.
- `tcp_recv_managed` číta bajtovú hodnotu priloženú k udalosti pripravenosti, pri potrebe preverí `FIONREAD` a jedným `MSG_PEEK`, potom požičia najmenší možné poolový blok; keď hodnota nepadne, vráti poolový blok a opäť zaspí.
- Keď sú súčasne povolené `fs` a `tcp`, `MacDriver::send_file_fd` zachováva vstup pre holé deskriptory a vnútorne prenáša operáciu na zdieľanú kostru `send_file_range`; `SendFileDriver::send_file_raw` po preložení deskriptora súboru na deskriptor použije rovnaký vstup. Overenie, posunutie hranice písateľnosti a triedenie chýb vykonáva hio_reactor; tento crate vykoná iba jeden `sendfile`: naraz odovzdá zostávajúce údaje (pričom `SendFileHost::TRANSFER_MAX` má hodnotu `u64::MAX`). Darwin pri `EAGAIN` alebo prerušení signálom tiež vráti počet už odoslaných bajtov, ktorý sa ako posun v tomto kroku odovzdá kostru.
- Nulová dĺžka sa pred zaberaním vráti ako `Ok(0)`: `sendfile` ju totiž vykladá ako odoslanie až po koniec súboru. Pri dĺžke väčšej než nula sa posun prekračujúci hornú hranicu `off_t` hlási ako `InvalidInput`; interval sa osekne na `off_t::MAX` a nedôjde k preklopeniu na záporný posun. Po každom čakaní sa cieľový deskriptor preloží nanovo a zatvorený deskriptor sa pred volaním jadra preloží ako `EBADF`.

### UDP šaržovanie a ECN

Vyžaduje zapnutú vlastnosť `udp`.

- `MacDriver` implementuje `UdpDriver`, ktorý zahŕňa synchronnú konfiguráciu (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynchrónne odosielanie a prijímanie jednotlivých paketov i dávkovo (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) a rýchle neblokujúce cesty (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Hornú hranicu jednej dávky určuje kapacita dávky. `recvmsg_x` a `sendmsg_x` pomocou `dlsym(RTLD_DEFAULT, ...)` pri prvom použití vo vlákne cyklu jednorazovo vyriešia symboly a uložia ich do lokálnej jednotky vlákna, takže vstupné body pre dávkové operácie preto nečítajú atomárnu hodnotu. Ak symbol chýba alebo sa vráti `ENOSYS`, `ENOTSUP` alebo `EOPNOTSUPP`, prejde sa po paketoch späť na `recvmsg` a `sendmsg`. Ladacia konfigurácia `HIO_MAC_UDP_NO_MSG_X` vynúti použitie rezervnej cesty; premenná aj symbol sa pritom prečítajú jednorazovo pre každé vlákno cyklu.
- `udp_send_connected` a `try_send_connected` pri pripojenom sokete vynechávajú cieľovú adresu, aby XNU odmietlo operáciu s chybou `EISCONN` pre explicitne uvedenú adresu; `udp_recv_connected` a `try_recv_connected` vynechávajú zdrojovú adresu a vracajú iba počet bajtov, čo zodpovedá semantike pripojeného soketu v jadre.
- `MsghdrX` je deklarová podľa XNU `struct msghdr_x`, kompilačné asserty zviažu offset každého poľa verejného `msghdr` a celkovú veľkosť a zarovnanie k tejto štruktúre.
- Prijímajúca strana číta traffic triedu každého balíka pomocou `IP_RECVTOS` alebo `IPV6_RECVTCLASS`, zoberie spodné dva bity ako ECN code point; `set_tos_ecn` zapíše do `IP_TOS` a `IPV6_TCLASS`.
- Šaržové odoslanie pre spojené sokety najprv prečíta protistranu cez `getpeername` a porovná po balíku, pri nezhode raportuje `EISCONN`, aby sa predišlo `sendmsg_x` ticho ignorovať cieľovú adresu na spojenej rýchlej ceste.
- `set_gro` prijme požiadavku, ale nerealizuje zlúčovanie, `gso_max_seg` vracia 1; `udp_send_gso` odosieta každý segment ako samostatný datagram cez šaržové volanie.

### Unix doménové sokety

Vyžaduje zapnutú vlastnosť `uds`.

- `MacDriver` implementuje `UdsDriver`, poskytuje `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`.
- Cesta musí byť netrázda súborová cesta na FS: abstraktné mena začínajúca NUL sa odmieta, vnútorné NUL a cesta vrátane záverečného NUL, ktorá sa nezmestí do dĺžky `sun_path`, tiež vyvolá chybu; pri enkódovaní sa zapisuje `sun_len`, dĺžka pokrýva adresnú rodinu, cestu a záverečné NUL.
- `uds_bind` pri `EADDRINUSE` najprv prepojí danú cestu datagramovou sondou: len zastarané položky, ktoré sú stále soketové súbory a vrátia `ECONNREFUSED`, sa odstránia a skúsi sa znova, aktívny poslúchateľ, bežný súbor, adresár a symbolický odkaz zostanú nezmenené.

### Oneskorené uvoľnenie deskriptorov

- Deskriptory monitorovania adresára a monitorovania pripojenia sa pri deštrukcii počas požičania stavu cyklu odovzdajú spolu so slotmi do lokálnej vlákna čakacej fronty `hio_slab::DeferQueue` a zatvoria sa až pri nasledujúcom `submit_wait`; deskriptory zostanú otvorené až do dokončenia `EV_DELETE`, aby sa zabránilo odstráneniu nového monitora, ktorý by znovu použil rovnaký deskriptor.
- `MacSignal` sa pri deštrukcii počas požičania stavu cyklu vloží spolu so slotom a označením generácie do lokálnej vlákna čakacej fronty; nasledujúce `submit_wait` potom dokončí uvoľnenie slotu, `EV_DELETE` a zníženie počtu aktivácií na úrovni procesu. Pri zatváraní cyklu sa zostávajúce položky fronty v danom cykle jednoducho zahodia, pretože počas vypínania sa všetky zdroje uvoľnia jednotne.
- Ak je front uvoľňovania socketov prázdny, preskočí sa degradácia slabého odkazu a porovnanie vlastníka, nečinné kola už nenesú tento náklad.
- `MacDirWatch` generuje iba špinavé udalosti na úrovni adresára (`name` je prázdny, žiadne alokácie na haldě); volajúca strana v spolupráci s `FsBulkDirDriver` vykoná nové skenovanie. `EVFILT_VNODE` v systéme XNU neposkytuje názvy súborov v podadresároch, preto handle neuchováva cesty ani stav snímok. Ak sa odoberá iba `RENAME`, súčasne sa odoberá aj `NOTE_WRITE` pre adresár; premenovanie položky v tomto adresári tak vyvolá upozornenie na opätovné skenovanie `RenameTo` s prázdnym názvom.
- `getfsstat` tabuľky pripojení aj `pathconf` každého bodu pripojenia sú celé odovzdané do `MacDriver::fs_pool`; blokovacie volania na sieťových pripojeniach alebo na vonkajších zväzoch v spánku nezablokujú vlákno eventovej slučky.
- Monitorovanie pripojení sa v `mount_watch_open` najprv zaregistruje pomocou `EVFILT_FS`. Prvé volanie `mount_watch_next` iba vytvorí východiskový stav; v každom nasledujúcom kole sa najprv vyčistí `dirty`, potom sa získa nová snímka a zlúčia sa rozdiely. Ak sa nič nezmenilo, čakanie sa pozastaví. Oznámenie doručené počas tvorby snímky okamžite prebudí nasledujúce kolo, namiesto toho, aby bolo prehliadnuté. Súbežné čakania na rovnakom handle dostanú poradové čísla snímok podľa poradia odoslania; staré snímky obnovené po aktualizácii snímky sa zahodia a východiskový stav sa nevráti späť.
- Čakanie na adresár registruje waker podľa čakacieho tokenu: prvé čakanie prebieha inline, až pri konflikte sa lazy použije `GenSlab<Waker>`. Pri zrušení sa odstráni iba vlastná registrácia; prebudenie udalosťou aktivuje všetky aktívne čakania, pričom `pending` stále preberie iba jeden čakajúci. Čakacie sloty pre pripojenia registrujú `WaitSet` podľa čakajúcich; pri súbežnom čakaní a zrušení sa odstráni iba registrácia vlastného čakajúceho.
- `dir_watch_close` aj `mount_watch_close` overia vlastníka handlea; volanie naprieč rôznymi `MacDriver` vráti `InvalidInput`; spotrebovaný handle naďalej uvoľňuje jeho vlastník počas deštrukcie.

### Súborové operácie a diskový pool

Je potrebné povoliť funkciu `fs` alebo `watch`; skenovanie adresárov a tabuľky pripojení pre `watch` opakovane využíva rovnaký diskový pool.

- `MacFile` poskytuje `raw_fd`, `AsRawFd` a `Debug`. Popisovač sa udržiava ako `Rc<OwnedFd>`, bežné operácie držia vlastnú kópiu, po zrušení future a zahodení úchytu sa zavrie posledným držiteľom.
- `hio_fsblock::FsPool` spúšťa `MacDriver::fs_pool` na vyžiadanie. `submit` vráti `FsFuture`, `submit_batch` vráti podľa vstupu zoradené `Vec<FsFuture<R>>`, všetky výstupy sú `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` a `worker_qos` slúžia na pozorovanie.
- `FsOp` poskytuje `nop`, `callback` a nebezpečné konštrukčné funkcie `read_at`, `write_at`, ktoré vyžadujú, aby volajúci garantoval životnosť popisovača a buffera. Keď sa future vopred zahodí, skráti sa podľa zrušeniacieho príznamku prstencového slotu, zanechané zaťaženie čaká pri sloti, jadrové vlákno ho uvoľní pri vyprázdňovaní dokončovacích udalostí.
- Medzi jadrovým a pracujúcim vláknom sú dva 256-slotové jednosmerové SPSC prstence, každý index obsadzuje jeden 128-byte cache riadok; pred spánkom pracujúceho vlákna a pred zazvonením dverí jadrového vlákna sa vykoná `SeqCst` bariera, aby sa predišlo reorganizácii zapisovania a načítania na ARM64, ktorá by stratila budenie. Pracujúce vlákno zachytí panic operácie a zverejní chybové dokončenie, aby sa prstencový slot neušiel navždy.
- `MacDriver` implementuje `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, predvolené `file_drop` a ďalej `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin nemá `O_DIRECT`, `Cap::direct_io` je pravdivé; pri otvorení sa `F_NOCACHE` vypne zjednotená cache bufrov pre daný popisovač, zamietnutie tejto pomôcky spôsobí zlyhanie otvorenia; `no_cache` cache len usilovne vypne. Bežné čítanie a zápis sa `pread` a `pwrite` zverujú pracovným vláknam, jednorazová dĺžka ≤ `i32::MAX`; popisovače s `O_APPEND` prepnú na `write`, pretože XNU na `pwrite` zahadzuje sémantiku pridávania.
- `file_sync` – `SyncMode::Data` a `SyncMode::Barrier` idú cez `F_BARRIERFSYNC`, `SyncMode::Full` cez `F_FULLFSYNC`; keď zväzok nepodporuje príslušné príkazy, skomplikuje sa na `fsync`. `fs_sync_dir` otvorí adresár s `O_DIRECTORY` a spustí `F_FULLFSYNC`.
- `file_alloc` najprv zaokrúhli `[off, off + len)` von podľa `io_align`, potom cez `F_PREALLOCATE` s `F_PEOFPOSMODE` predalokuje do cieľového konca, najprv vyžaduje spojitý úsek, pri zlyhaní odmieta spojitú a opäť skúsi; zaokrúhlenie, ktoré by prekračilo `i64::MAX`, ponechá pôvodný interval na rozhodnutie hranicovou kontrolou, pôvodne mimo hranice požiadavky vráti neplatný vstup, bez obiehania.
- Popisovače otvorené cez `F_NOCACHE` obchádzajú zjednotenú cache; buffre čítania/zapisu a súborové intervaly by mali ležať na hraniciach `io_align`; buffrovú stranu zabezpečuje `hio_buf::AlignedBuf`, `file_advise` prepína postupné predčítanie cez `F_RDAHEAD`, `Advise::DontNeed` vráti priamo.

### Krížové buildy ne-macOS

V ne-macOS cieľoch sa nekompilujú moduly riadiaceho, siete ani súborov, modul `platform` neexistuje; crate ponechá len prázdny koreňový modul. Hlavná pracovná oblasť tak dokáže dokončiť prekřížovú kompiláciu a kontrolu v prostrediach Linux, Windows a iných.

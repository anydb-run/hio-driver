# hio_mac

macOS backend běhového prostředí hio, implementovaný přímo nad rozhraním `kevent64` systému `kqueue`, poskytující jedné výkonnostní smyčce na jednom jádře správu topologie a kvality služby, probuzení mezi vlákny, cache stavu soketů, TCP, UDP, Unix doménové sokety a souborový pool spouštěný na poptávku.

macOS nezná `eventfd` a do soketů nelze podávat asynchrónní žádosti. `hio_mac` nese smyku na jednom `kqueue` deskriptoru; odeslání, sklizeň a probuzení se sbíhají do jedné cesty; běžné soubory nelze hnát přes `kqueue`, předávají se tedy vláknům souborového poolu spouštěného na poptávku.

## Klíčové vlastnosti

- Smyčka s jedním deskriptorem: odesílání, sběr a probuzení využívají jeden `kqueue`; změny se podávají jádru v dávkách po 128 a čtou se potvrzení `EV_ERROR`, maximální velikost dávky událostí je stejně 128.
- Edge-triggered readiness: při prvním převzetí se dočasně uloží `EVFILT_READ` a `EVFILT_WRITE` (`EV_CLEAR`), registrace se hromadně odešle v příštím kole `submit_wait`, ve stabilním stavu se změny již neposílají; obaly úchytů sdílejí `hio_reactor::Sock` sdíleného engine, přímý přístup k jednojádrovému cachu `Rc<SockReady>`, kritická cesta bez zámků. Po úspěšném odeslání se podle spotřebované předpony přímo zapíše `set_registered(true)`, `udata` se již nekóduje ani nevyhledává v tabulce; značkovací overhead párovaného filtru nezávisí na délce změny; spotřebovaná předpona se posouvá kurzorem `change_head`, zbytek se již nepřesouvá. Je-li předpona zkrácena uprostřed páry, tato pár zůstává v čekacím stavu a odečte se jen spotřebovaný počet; uvolnění socketu jen označí jeho změny hrobkou a odstraní odpovídající čekající položky, zbytek se stlačí jednorázově při příštím odeslání, přebalování indexů pro každý socket se již nedělá.
- Particované zpožděné uvolnění: když se zavírá smyka, na níž je deskriptor zapůjčen, uvolňovací položky se řadí do fronty seskupené podle příslušné smyky; v každém kole se vybere jen skupina této smyky, uvolňovací položky ostatních smyček se neprověřují, skupiny zmizelých smyček se před dokončením jádrem uvolní jednotně tímto vláknem.
- Adaptivní základní stránkování a zarovnání: Dávkový buffer `getattrlistbulk` se zaokrouhluje nahoru podle `hio_buf::page_byte()`; rozsah `F_PREALLOCATE` se zaokrouhluje ven podle `hio_buf::io_align()` (s základní stránkou nejméně 4 KiB), přičemž 4 KiB se již nepovažují za velikost stránky na Apple Silicon.
- Probuzení napříč vlákny: `MacWake` drží sdílenou značku bdělosti a zaregistrovaný `EVFILT_USER`; když cílová smyčka běží, mění se jen značka; do jádra se `NOTE_TRIGGER` vstupuje pouze tehdy, je-li cíl v spánku nebo se do něj chystá.
- Umístění podle kvality služby: `MacTopo` analyzuje výkonová a úsporná jádra z `hw.perflevel*`, při umístění nastaví třídu kvality služby `pthread` a připojí Mach cache affinitní podnět; smyčka událostí bere `QOS_CLASS_USER_INTERACTIVE`, blokovací pracovní vlákna mohou přes `background_worker_init` získat `QOS_CLASS_UTILITY`, při odmítnutí jádrem se zachová jen zděděná třída; třídu workerů diskového poolu detekuje samostatně `hio_fsblock`.
- Volitelný diskový pool: `hio_fsblock::FsPool` se spustí při první souborové operaci, pracovní vlákna reziduují na výkonových jádrech s `QOS_CLASS_USER_INITIATED`, čímž se vyhýbá platební latence probuzení mezi klastry při synchronních blescích; jádro a pracovní vlákna komunikují přes dva 128-byte zarovnané single-producer-single-consumer prstence, slots prstenců jsou omezeni na jednu cache linku (`FsOp` ≤ 48 bytů, `SubJob` a `DoneJob` ≤ 64 bytů), volné `OpenPath` a `IovSet` boxy se vrací do poolu k opětovnému použití.
- Synchronní destrukce: `Drop` u `MacFile` a `MacSock` uvolní deskriptory i registrace připravenosti přímo na volajícím vlákně prostřednictvím výchozí `file_drop` / `sock_drop`, nealokuje žádné úlohy a nezávisí na běhu smyčky.
- Ortogonální sjevy funkcí: každý z `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty` a `signal` je řízen vlastní bránou a odpovídající primitiva se zavádí podle potřeby.

## Přepínání funkcí

- Výchozí prázdné funkce: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (zapne i `hio_posix/net`, `hio_reactor/net`, `ihash` a `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, sdílená tabulka připravených událostí `hio_reactor`
- `tcp` (zapne i `net`, `hio_posix/tcp` a `hio_reactor/tcp`): implementace `TcpDriver`, navazování spojení pomocí `connectx`, vektorový přenos a spravované přijímání paketů podle podnětů v `kevent64_s::data`
- `idle` (zapne i `tcp`, `hio_posix/idle` a `hio_slab/idle`): `IdlePoll`, privátní jednorázový poller `kqueue` pro hromadné sledování nečinnosti
- `udp` (zapne i `net`, `hio_posix/udp` a `hio_reactor/udp`): implementace `UdpDriver`, hromadné odesílání a přijímání, přenos s ECN a ověřování cíle propojeného soketu
- `uds` (zapne i `net`, `hio_posix/uds` a `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (atomární předávání více descripterů pomocí `SCM_RIGHTS`)
- `fs` (souběžně zapne `hio_fsblock` a `hio_posix/fs`): `MacFile`, `FsOp`/`FsPool` v `hio_fsblock`, kompletní sada asynchronních souborových operací, `FsExtDriver` a `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (souběžně zapne `hio_posix/fs`, `hio_fsblock` a `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/kanály) a `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); skenování adresářů i tabulky připojení probíhá na diskovém poli
- `shm` (souběžně zapne `hio_posix/shm`): `ShmDriver` a `MacShm` (`shm_open` + `mmap`)
- `proc` (souběžně zapne `hio_posix/proc`): `ProcSpawnDriver` (dědičnost bílého seznamu u `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (souběžně zapne `hio_posix/tty`): `TtyDriver` a `MacRawGuard`
- `signal` (souběžně zapne `hio_posix/signal`, `parking_lot` a `hio_slab`): `SignalDriver` a `MacSignal` (`EVFILT_SIGNAL`)

Pokud jsou současně zapnuté `fs` i `tcp`, `MacDriver` navíc implementuje `SendFileHost` a `SendFileDriver`, které přes Darwin `sendfile` odesílají úseky souborů do soketu.

## Rozvržení souborů

- `src/lib.rs`: organizace modulů, přepínání funkcí a veřejná exportace na kořeni crate.
- `src/tune.rs`: platformně nezávislá čistá derivace: mapování tříd kvality služby, zaokrouhlování čekacích timeoutů na tick, zaokrouhlování intervalů `io_align` a fallback při detekci; lze unit-testovat na hostiteli mimo Darwin.
- `src/topo.rs`: topologická analýza a umístění podle kvality služby `MacTopo`, detekce základní stránky a nízké nabítky, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: sdílená značka bdělosti a implementace probuzení přes `EVFILT_USER` – `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` a eventový cyklus `kevent64`, sdílený stav připravenosti `ReactorInner`; dočasný seznam využívá kurzor `change_head` a značku hrobky k odstranění postupného přesouvání jednotlivých soketů, `compact_dead_change` provede při příštím odeslání jednorázovou kompresi, uvolnění a změny zájmu o zápis putují do `hio_slab::DeferQueue`, pomocné vyprazdňování registrací opětovně využívá `hio_posix::aux`.
- `src/watch.rs`: implementace `WatchDriver` pro sledování adresářů, ukončení procesů a neupravených popisovačů; tabulka slotů opětovně využívá `hio_slab::GenSlab`, tokeny sledování zachovávají horní bit značka watch, uzavřené deskriptory putují do odkládací fronty `DeferQueue`.
- `src/net.rs`: implementace `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` a forward `NetDriver` / `NetStdDriver` do sdíleného engine.
- `src/tcp.rs`: přenos v `TcpDriver`, navazování spojení pomocí `connectx`, implementace `SendFileHost` (jeden `sendfile`, horní mez `u64::MAX`) a rozptylové odesílání pomocí `writev` v `StreamVecHost`.
- `src/udp.rs`: forward `UdpDriver` a hromadové zpracování `recvmsg_x`/`sendmsg_x` v `UdpBatchHost` s fallbackem paket po paketu.
- `src/uds.rs`: forward `UdsDriver`; adresy Unix domény, bind a uvolnění zastaralých cest zajišťuje sdílený engine a `hio_posix::uds`.
- `src/fs.rs`: neprůhledné úchyty `MacFile`, navázání `FsBlockHost`, forward `FsDriver` a `SendFileDriver`; `file_alloc` před předáním do diskového poolu zaokrouhlí interval na `io_align`, diskový pool a obecné souborové operace pocházejí z `hio_fsblock`, POSIX souborové auxiliárium z `hio_posix`.
- `src/fs_bulk.rs`: hromadové skenování `getattrlistbulk` a čtení informací o svazích v `FsBulkDirDriver`; hromadná buferace se zaokrouhluje nahoru na základní stránku.
- `src/fs_ext.rs`: rozptylové čtení a zápis, zámky rozsahů, odkazy a časová razítka ve `FsExtDriver`.
- `src/net_ext.rs`: vyladění soketů, nekonsumní nahlédnutí a rozptylové datagramy v `NetExtDriver`.
- `src/uds_pass.rs`: přenos více deskriptorů pomocí `SCM_RIGHTS` a `MAX_PASS_FD`.
- `src/mount.rs`: snímek tabulky připojených svazků pomocí `EVFILT_FS` + `getfsstat` a slučování rozdílů (opětovné využití `hio_trait::diff_mount_li`; změny zbývající i celkové kapacity se nepovažují za opětovné připojení); sloty deskriptorů opětovně využívají `hio_slab::GenSlab`, velikost bloku, celková i dostupná kapacita se přímo získávají ze `statfs`; filtr se registruje před prvním snímkem a snímek i `pathconf` se provádějí na diskovém poli.
- `tests/unit/`: soubory `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` a `tcp.rs` pokrývají cílovou analýzu pro dočasné odesílání, tabulku připravenosti, detekci platformy, potvrzování signálů i odložené uvolnění a zavírání popisovačů; integrační testy jako `tests/net_ready.rs` se nacházejí v kořenovém adresáři `tests/`.
- `examples/wake_cancel.rs`: ukázka probuzení napříč vlákny, pomocného vyprazdňování, odloženého odeslání a úklidu nečinnosti.

## Použití a rozhraní

Následující kompletní spustitelný příklad odpovídá souboru [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Probuzení mezi vlákny, auxiliary drain a staging submit na jedné macOS smyčce událostí.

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

  /// Čas, po který demo umožňuje odesílateli běhat.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Interval mezi dvěma probuzeními odesílatele.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Krátký limit čekání pro ukončení dema.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Počet položek, které producent při každém probuzení vstřelí.
  const ITEM_CNT: usize = 3;

  /// Auxiliary zdroj, který smyčka vyprázdní před a po každém čekání.
  struct DrainHook {
    /// Počet položek, které producent vstřelil, ale smyčka je zatím neuvolnila.
    pending: Arc<AtomicUsize>,
    /// Počet položek uvolněných tímto hookem během životního cyklu smyčky.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Spuštění dema.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS nemůže fixovat thread ID, při umístění místo toho požádá o třídu kvality služby vybraného jádra,
    // a vedle připojí Mach cache affinitní podnět.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Smyčka drží jen slabou referenci, zdroj si sám řídí vlastní životní cyklus.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Běžný OS thread smyku nedrží, proto jen zvýší počítadlo probuzení,
    // a vstřelí práci pro auxiliary drain.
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
    // Probuzení dorazící před tím, než se smyčka zresetuje do idle stavu, jen urobí příští kolo
    // neblokujícím skenováním bez událostí jádra; odesílatel proto probuzuje neustále, dokud skutečně nesklidí jednu probuzovací událost.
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

    // Základní build netaginguje žádné jádrové změny, takže flush nepodá nic.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Omezené čekání se vrátí po vypršení časovače i bez dokončení.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle recyklace uvolní bufrery zbylé po vyprázdněném výboji.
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

### Základní ovladač a probuzení napříč vlákny

- `MacPlatform` implementuje `Platform`, `probe_topo` vrací `MacTopo`, `new_driver` vytvoří `Rc<MacDriver>` vázaný na aktuální thread a `MacWake`, které lze předat mezi vlákny, a v maximální míře nastaví aktuální thread na `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` je ekvivalentně použitelný; `new_with_tick` přímo přijímá čekací tick.
- `MacDriver` implementuje `IoDriver` a poskytuje `flush_submit`, `submit_wait`, `reclaim_idle` a `local_wake`. `submit_wait(None)` čeká na dokončení, probuzení nebo signál, `Some(d)` omezuje délku čekání; po nainstalování ticku se nenulové čekání zaokrouhluje nahoru na daný tick, neinstalovaný tick nebo nulové čekání zachovává původní délku, timeout přesahující `i32::MAX` sekund se ořízne.
- `MacDriver` dále nabízí `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` a `register_aux_drain`. Po zapnutí `net` nabízí `ready_live_cnt` a `ready_seg_cnt`; po zapnutí `fs` nabízí `fs_pool_started` a `fs_pool`.
- `AuxDrain::drain` vrací počet položek zpracovaných v tomto kole. `submit_wait` před usnutím i po návratu jednou vyprazdňuje zaregistrované zdroje, takže položky vložené jádrovým vlákem nepotřebují čekat na časovač; položky z ostatních vláken dorazí spolu s probuzením.
- `MacWake` implementuje `RemoteWake`; `wake` lze zavolat z libovolného vlákna. Po uzavření úchytu se volání stává prázdnou operací; když cílová smyčka běží, nastaví se jen sdílená značka; `EVFILT_USER` se spustí pouze tehdy, je-li cíl v nečinnosti.

### Detekce topologie a hodiny

- `MacTopo` implementuje `Topology`, čte `hw.nperflevels` a `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`; úroveň nula označí jako výkonová jádra, zbývající jako efektivní; při chybě stromu se stáhne na `hw.logicalcpu`, `hw.ncpu` a `hw.physicalcpu`.
- `pin_current` podle typu jádra nastaví `QOS_CLASS_USER_INTERACTIVE` nebo `QOS_CLASS_UTILITY` a přes `thread_affinity_policy` zapíše afinitní značku cache; `pin_verify` přečte zpět afinitní politiku – když jádro nepodporuje dotaz, použije se nápověda o třídě služby tohoto vlákna.
- `probe_page_byte` nejprve čte `hw.pagesize`, při neúspěchu se vrátí na `hio_buf::page_byte()`, dále na 4 KiB; `probe_low_power` čte jen `HIO_LOW_POWER`, chybí-li nebo je `0`, vrací `false`, selhání detekce náhodou nezapne busy polling.
- `profile_env` kombinuje základní stránku, nízkou nabítku a preset do `ProfileEnv`; macOS nemá NUMA ani cgroup, obě zůstávají vypnuté.
- `background_worker_init` lze přímo předat do `hio_exec::BlockingCfg::with_worker_init`; při vytváření `MacDriver` se stejným prvozetím nastaví aktuální thread na interaktivní třídu. Obě použijí `pthread_set_qos_class_np` pro nastavení aktuálního threadu, při selhání se zachová jen zděděná třída.
- `MacClock` implementuje `Clock`; `now_ns` i `mono_now_ns` čtou `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Tato hodina je poskytovaná commpage, vzorkování neprojde systémovým voláním a v životním cyklu procesu zůstává monotónní.
- Modul `platform` existuje pouze v macOS sestaveních; `IS_NATIVE` je vždy pravda.

### Přizpůsobení hardwaru

- Velikost stránky určuje `hw.pagesize`, `io_align` bere `max(4 KiB, page_byte)`; 16 KiB stránky Apple Silicon tím zároveň omezují přímé I/O bufrery i předalokované intervaly.
- Smyčka událostí defaultně zachovává přesné čekání volajícího; při předání nenulového ticku přes `new_with_tick` se omezený timeout zaokrouhlí nahoru na daný tick, nulový timeout provede jen jedno neblokující skenování.
- P/E jádra určuje `hw.perflevel*`, chybí-li, všechna se vrátí na výkonová; smyčka událostí bere interaktivní třídu, blokovací thready mohou nainstalovat utilitní třídu, nastavení může bezpečně selhat v průběhu běhu, thready s již vázaným jádrem si drží svou jádrovou třídu.
- Nízkou nabítku deklaruje spouštěcí strana přes `HIO_LOW_POWER` (nenulová a ne `0` znamená zapnout); po nastavení běhové prostředí vynutí `Interrupt` a vypne NAPI, macOS backend sám stav baterie nedokládá.

### Univerzální sokety a buffery

Vyžaduje zapnutí funkce `net`.

- `UnboundSock` zabalí deskriptor, který zatím nepatří žádné smyčce; implementuje `AsRawFd` a `AsFd`, přes `domain` a `sock_type` lze zjišťovat protokolovou rodinu a typ, a mezi jádry se přenáší jako hodnota.
- `MacSock` je soket adoptovaný smyčkou; nabízí `raw_fd`, `domain`, `sock_type` a `AsRawFd`. Typ nelze předat napříč vlákny; při destrukci se vrací místo připravenosti.
- `MacBufPool` a `MacManagedBuf` jsou typové aliasy pro `hio_buf::ManagedBufPool` resp. `ManagedBuf` a sdílejí stejnou implementaci jako ostatní back-endy. Pool poskytuje `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` a `mapped_byte_cnt`; buffer poskytuje `len`, `cap`, `is_empty`, `class`, `as_slice` a implementuje `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` a `SetLen`.
- `MacDriver` implementuje `NetDriver` a poskytuje `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` a výchozí `sock_drop`. Nově vytvořené popisovače se jednotně nastaví na neblokující režim, `FD_CLOEXEC` a `SO_NOSIGPIPE`; dle `SockCfg` se aplikuje opakované použití adresy, `TCP_NODELAY`, přijímací a odesílací vyrovnávací paměti a `IPV6_V6ONLY`. K dispozici jsou také `suspend_sock` a `resume_sock`: při nečinném pozastavení se odstraní pouze filtr hlavního cyklu, zatímco popisovač i slot připravenosti zůstanou zachovány; při obnovení se objekt znovu připojí na místě, aniž by se znovu přijímal nebo přiděloval stav připravenosti.
- Kodování adresy zapisuje do `sin_len` nebo `sin6_len`; při dekódování se nejdřív ověří, zda délka stačí na rodinu adres a odpovídající variantu, teprve pak se čtou pole.

### TCP přenos a odesílání souborů

- Po zapnutí funkce `tcp` implementuje `MacDriver` rozhraní `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`.
- `tcp_connect_with` volá `connectx` a odesílá první paket společně se SYN; odmítne-li jej jádro, chyba se přímo propaguje výše, bez dalšího pokusu přes běžné `connect`, takže původní příčina není přepsána. Po dokončení asynchronního navázání spojení se pomocí `SO_ERROR` rozlišuje úspěch a odmítnutí.
- Vektorové I/O používá `readv` a `writev`; do 16 `iovec` se drží na zásobníku, víc se přesouvá na hromadu s omezením `IOV_MAX`. `tcp_send_zc` v Darwinu nemá cestu bez kopírování – chová se stejně jako `tcp_send`.
- `tcp_recv_managed` přečte nápovědu o počtu bajtů z události připravenosti; při potřebě ji ověří přes `FIONREAD` a jeden `MSG_PEEK`, pak požádá pool o blok minimální velikosti dle nápovědy. Když nápověda nezajistí data, blok se vrátí a smyčka usne znovu.
- Při současném zapnutí `fs` a `tcp` zachovává `MacDriver::send_file_fd` vstup pro holý popisovač a interně přeposílá požadavek do sdíleného skeletu `send_file_range`; `SendFileDriver::send_file_raw` po rozboru souborového popisovače na skutečný popisovač použije tentýž vstup. Ověření, posunutí zapisovatelnostní hranice a třídění chyb probíhají v hio_reactor; tento crate provede pouze jeden `sendfile`: v jediném kroku odesle zbývající množství (přičemž `SendFileHost::TRANSFER_MAX` je `u64::MAX`). Darwin při `EAGAIN` nebo přerušení signálem rovněž vrátí počet již odeslaných bajtů; tento počet se jako posun v daném kroku předá skeletu.
- Nulová délka se před převzetím vrátí jako `Ok(0)`: `sendfile` ji vyloží jako odeslání až na konec souboru. Je-li délka větší než nula, posun překračující horní mez `off_t` vyvolá `InvalidInput`; interval se ořízne na `off_t::MAX` a nepřeteče do záporného posunu. Po každém čekání se cílový popisovač znovu zanalyzuje; již zavřený popisovač vrátí před voláním jádra `EBADF`.

### UDP zásobování a ECN

Vyžaduje zapnutí funkce `udp`.

- `MacDriver` implementuje `UdpDriver`, který zahrnuje synchronní konfiguraci (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynchronní příjem a odesílání jednotlivých paketů i dávek (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) a neblokující rychlé cesty (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Horní mez jedné dávky určuje kapacita dávky. `recvmsg_x` a `sendmsg_x` pomocí `dlsym(RTLD_DEFAULT, ...)` při prvním použití ve vlákně daného cyklu symboly jednou vyhledají a uloží je do vlákem lokální jednotky; vstupní body pro dávkové operace proto nečtou atomární hodnotu. Chybí-li symbol nebo se vrátí `ENOSYS`, `ENOTSUP` či `EOPNOTSUPP`, přejde se po jednotlivých paketech zpět na `recvmsg` a `sendmsg`. Laditelná sestavení lze nastavit pomocí `HIO_MAC_UDP_NO_MSG_X`, aby se vynutila zpáteční cesta; proměnná i symboly se při tom načtou jednou pro každé vlákno cyklu.
- `udp_send_connected` a `try_send_connected` u již spojeného soketu vynechávají cílovou adresu, aby XNU operaci neodepsal s chybou `EISCONN` kvůli explicitně zadané adrese; `udp_recv_connected` a `try_recv_connected` vynechávají zdrojovou adresu a vrátí pouze počet bajtů, což odpovídá semantice spojeného soketu jádra.
- `MsghdrX` je deklarován podle `struct msghdr_x` v XNU; kompoziční asercce ukotví offset každého pole veřejného `msghdr` i celkovou velikost a zarovnání na danou strukturu.
- Příjemná strana čte třídu toku pro každý datagram přes `IP_RECVTOS` nebo `IPV6_RECVTCLASS` a bere nízké dva bity jako ECN kód; `set_tos_ecn` zapisuje do `IP_TOS` a `IPV6_TCLASS`.
- Při zásobním odesílání přes připojený soket se nejdřív `getpeername` vyčte protistrana a s každým datagramem se porovná; neshoda se nahlásí jako `EISCONN`, aby `sendmsg_x` na připojené rychlé cestě nemlčky ignoroval cílovou adresu.
- `set_gro` požadavek přijme, ale sličování nevykoná; `gso_max_seg` vrací 1. `udp_send_gso` předá každý segment jako samostatný datagram zásobnímu volání.

### Sokety v Unix doméně

Vyžaduje zapnutí funkce `uds`.

- `MacDriver` implementuje `UdsDriver` a nabízí `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`.
- Cesta musí být neprázdná souborová: abstraktní jméno začínající NUL se zamítá, vnitřní NUL i cesta, která s koncovým NUL nevměstná do `sun_path`, vyvolá chybu. Při kodování se zapíše `sun_len`, jehož rozsah pokrývá rodinu adresy, cestu a koncové NUL.
- Při `EADDRINUSE` na `uds_bind` se do cesty pošle datagramový sonda: odstraní se a zkouší znovu pouze zastaralý záznam, který je stále soubor socketu a vrací `ECONNREFUSED`. Aktivní posluchače, běžné soubory, adresáře i symbolické odkazy se nedotknou.

### Odložené uvolnění popisovačů

- Při zničení popisovačů pro sledování adresářů a montáží, které se nacházejí ve stavu cyklu v zapůjčeném stavu, se jejich sloty a popisovače předají do vlákem lokální fronty `hio_slab::DeferQueue` a uzavřou se při příštím `submit_wait`; popisovače zůstávají otevřené až do dokončení `EV_DELETE`, aby se zabránilo odstranění nového sledování, které by znovu použilo tentýž popisovač.
- Při zničení `MacSignal`, který se nachází ve stavu cyklu v zapůjčeném stavu, se jeho slot a značka generace vloží do vlákem lokální odložené fronty; příští `submit_wait` pak dokončí uvolnění slotu, `EV_DELETE` a snížení procesního počítadla arm. Při zavírání cyklu se položky zůstavající v frontě tohoto cyklu jednoduše zahodí, protože při vypnutí byly již uvolněny jednotně.
- Když je fronta uvolnění soketů prázdná, přeskočí se democe slabé reference a srovnání vlastníka; idle kola již nenesou tento overhead.
- `MacDirWatch` generuje pouze znečištěné události na úrovni adresáře (`name` je prázdné, nulová alokace na haldě); volající v kombinaci s `FsBulkDirDriver` provede opakovné skenování. `EVFILT_VNODE` v XNU neposkytuje názvy podřadných souborů, handle proto neuchovává cestu ani nenesou stav snímku. Při přihlášení pouze k `RENAME` se zároveň přihlásí k `NOTE_WRITE` adresáře; přejmenování položky v adresáři tak vyvolá jeden indikátor opakovného skenování `RenameTo` s prázdným názvem.
- `getfsstat` tabulky připojení i `pathconf` každého připojeného bodu jsou zcela svěřeny `MacDriver::fs_pool`; blokující volání na síťovém připojení nebo na uspaném externím svazku nezablokují vlákno smyčky událostí.
- Sledování připojení se v `mount_watch_open` nejprve zaregistruje pomocí `EVFILT_FS`. První volání `mount_watch_next` pouze vytvoří výchozí stav; v každém dalším kole se nejprve vyčistí `dirty`, poté se získá nový snímek a provede se sloučení rozdílů – pokud nedojde ke změnám, čekání se pozastaví. Oznámení doručená během pořizování snímku příští kolo okamžitě probudí místo toho, aby byla ztracena. Souběžná čekání na stejném handle se podle pořadí odeslání označí čísly snímků; staré snímky obnovené po aktualizaci novějšího snímku budou zahozeny a výchozí stav se nevrátí zpět.
- Čekání na adresář registruje waker podle čekacího tokenu: první čekání probíhá inline, až při konkurenci se líně použije `GenSlab<Waker>`. Při zrušení se odstraní pouze vlastní registrace; probuzení událostí aktivuje všechna živá čekání, zatímco `pending` stále přebírá pouze jedno čekající. Pro čekání na připojení se podle čekajících registruje `WaitSet`; souběžná čekání i zrušení odstraňují pouze vlastní registrace.
- `dir_watch_close` a `mount_watch_close` ověřují vlastníka handle, volání napříč `MacDriver` vrací `InvalidInput`; spotřebovaný handle stále uvolní jeho vlastnická smyčka při destrukci.

### Souborové operace a diskový pool

Je třeba zapnout funkci `fs` nebo `watch`; skenování adresářů a tabulky připojení u `watch` znovu využívá stejný diskový pool.

- `MacFile` nabízí `raw_fd`, `AsRawFd` a `Debug`. Deskriptor se uchovává jako `Rc<OwnedFd>`; běhavé operace drží vlastní klon, po zrušení future a ohození úchytu ho zavře ten, kdo ho drží naposledy.
- `hio_fsblock::FsPool` se spouští na poptávku přes `MacDriver::fs_pool`. `submit` vrací `FsFuture`, `submit_batch` vrací `Vec<FsFuture<R>>` seřazený v pořadí vstupu, jejich výstupy jsou vždy `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` a `worker_qos` slouží k observability.
- `FsOp` nabízí `nop`, `callback` a nebezpečné konstruktory `read_at`, `write_at`, které předpokládají, že volající zajistí přežití deskriptoru a buffru. Když se future předčasně zahodí, zkratuje se podle zrušovací značky v kruhu; opustěné zatížení se zastaví vedle slotu a jádrové vlákno ho uvolní při vyprazdňování dokoncích událostí.
- Mezi jádrem a pracovním vláknem běží dva kruhy jednovýrobce-jednospotřebitele s 256 sloty; každý z indexů zabírá jednu 128bajtovou cache řádku. Před usnutím pracovního vlákna i před zazvoněním jádrovým vláknom se provede `SeqCst` plot, aby se na ARM64 nepřeskupil zápis a čtení a nestratil se probuzení. Pracovní vlákno odchytí panic operace a zveřejní chybové dokončení, aby se sloty v kruhu nestrnuly navěky.
- `MacDriver` implementuje `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, dále `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin nezná `O_DIRECT`, `Cap::direct_io` je true, při otevírání se přes `F_NOCACHE` vypne unifikovaná cache deskriptoru, odmítnutí tohoto flagu způsobí selhání otevření; `no_cache` jen v maximální míře vypne cache. Běžné čtení a zápis se předávají pracovním vláknům jako `pread` a `pwrite`, délka jedné operace nepřesahuje `i32::MAX`; úchyt s `O_APPEND` se přepíná na `write`, protože XNU v `pwrite` zahodí append sémantiku.
- U `file_sync` režimy `SyncMode::Data` a `SyncMode::Barrier` používají `F_BARRIERFSYNC`, `SyncMode::Full` pak `F_FULLFSYNC`; nepodporuje-li datový svazek příslušný příkaz, stáhne se na `fsync`. `fs_sync_dir` adresář otevře s `O_DIRECTORY` a provede `F_FULLFSYNC`.
- `file_alloc` nejdřív zaokrouhlí `[off, off + len)` ven na `io_align`, pak zreserve do cílového konce přes `F_PREALLOCATE` a `F_PEOFPOSMODE`, nejdřív s požadavkem na kontinuitu, při selhání bez kontinuity; když zaokrouhlení překročí `i64::MAX`, původní interval se ponechá a nechá se rozhodnout rozsahovou kontrolou, původně mimo meze požadavky vrací neplatný vstup, žádné přetékání.
- Deskriptory otevřené přes `F_NOCACHE` nejdou přes unifikovanou cache, čtení i zápis bufrery a souborové intervaly by měly ležet na hranicích `io_align`; bufferovou stranu zajišťuje `hio_buf::AlignedBuf`, `file_advise` pomocí `F_RDAHEAD` přepíná sériový prefetch, `Advise::DontNeed` vrací okamžitě.

### Křížová kompilace pro platformy jiné než macOS

Na cílech mimo macOS se drivery, síťové a souborové moduly nekompilují, modul `platform` neexistuje, crate drží jen prázdný kořenový modul. Horní workspace díky tomu dokáže dokončit křížplatformní kompilaci a kontrolu v prostředí Linux, Windows apod.

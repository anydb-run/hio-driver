# hio_mac

Die macOS-agterkant van die hio-runtime, direk gebaseer op die `kevent64`-koppelvlak van `kqueue`, verskaf aan die enkelkern-uitvoersiklus topologie- en diensteklassiebeheer, kruis-draadwekker, sokkies-bereidheidskas, TCP, UDP, Unix-domeinsokkies en 'n op-aanvraag-startbare lêerspool.

macOS het geen `eventfd` nie en kan geen asinkrone insendinge na sokkies stuur nie. `hio_mac` dra die siklus op 'n `kqueue`-beskrywer; insending, oes en wekker konvergeer almal na dieselfde pad; gewone lêers kan nie deur `kqueue` gedryf word nie en word aan die op-aanvraag-startbare lêerspool-draad oorhandig.

## Kernkarakters

- Enkelbeskrywer-gebeurtenissiklus: insending, oes en wekker deel een `kqueue`; veranderinge word in batchs van 128 aan die kern gegee en `EV_ERROR`-kwitansies word gelees, en die gebeurtenis-batchlimiet is eweneens 128.
- Rand-aandryf-bereidheid: by eerste aanname word `EVFILT_READ` en `EVFILT_WRITE` (`EV_CLEAR`) voorlopig gestoor en saam met die volgende `submit_wait`-ronde in 'n pak insending geregistreer; in stabiele toestand word geen veranderinge meer ingedien nie; die handvatselwikkelling deel die enjin se `hio_reactor::Sock` met 'n direkte `Rc<SockReady>`-enkelkernkas; die hete pad is sluitvry. Na suksesvolle insending word `set_registered(true)` direk op die verbruikte voorvoegsel geskryf sonder om `udata` te onteifer of 'n tabel na te soek; die parysfilter se merkkern is onafhanklik van veranderinglengte; die verbruikte voorvoegsel word vorentoe gedryf deur die `change_head`-kykmerker sonder om die stert te verskuif. Wanneer die voorvoegsel in die middel van 'n paar afkap word, bly daardie paar onbeantwoord en net die verbruikte telling word afgeneem; sokkiesvrystelling merk slegs sy veranderinge met 'n grafstee en verwyder die ooreenstemmende onbeantwoorde items; die stert word in die volgende insending in een slag saamgepers, sonder om per sokkie die ander indekse te herskuif.
- Gedeelte-gedeelde vertraagde vrystelling: wanneer 'n beskrywer geleen deur 'n aktiewe siklus gesluit word, word vrystellingsitems per eienaarsiklus gegroepeer en in 'n wagtou gestel; elke ronde neem slegs die eie siklus se groep, vrystellingsitems van ander siklusse word uit skandering uitgesluit; groepe van verdwynde siklusse word deur hierdie draad voor kernerstalling eenvormig vrygestel.
- Basisbladsy en aanpasbare belyning: `getattrlistbulk` se bondelbuffer word opwaarts afgerond volgens `hio_buf::page_byte()`; `F_PREALLOCATE`-reekse word uitwaarts afgerond volgens `hio_buf::io_align()` (’n basisbladsy van minstens 4 KiB), en 4 KiB word nie meer as Apple Silicon se bladsygrootte beskou nie.
- Kruisgedraaiewekker: `MacWake` hou 'n gedeelde waakvlag en 'n geregistreerde `EVFILT_USER`; terwyl die teikelsiklus loop word slegs die vlag verander, en slegs wanneer die teikelsiklus slaap of aan die slaap is word `NOTE_TRIGGER` in die kern ingediens.
- Diensteklassieplasing: `MacTopo` ontleed kragkerne en doeltreffendheidskerne uit `hw.perflevel*`; by plasing word `pthread`-diensteklassiekategorieë ingestel en 'n Mach-kas-affiniteitswenk bygevoeg; die gebeurtenissiklus gebruik `QOS_CLASS_USER_INTERACTIVE`; blokkerende werkdraaies kan via `background_worker_init` `QOS_CLASS_UTILITY` hê; by kernweiering word slegs die geërfde kategorie behou; die skietkernpoel se werkerkategorie word deur `hio_fsblock` self opgespoor.
- Opsionele skietkernpoel: `hio_fsblock::FsPool` word by die eerste lêershandeling begin; werkdraaies woon op kragkerne met `QOS_CLASS_USER_INITIATED`, om sincrone uitbarstings se kruiskluifel-wekkervertraging te vermy; die kern en werkdraaies kommunikeer deur twee 128-bait-uitgebykte enkelproducer-enkelverbruiker-ringe; ringslote word tot 'n enkele kasslyn beperk (`FsOp` ≤ 48 bait, `SubJob` en `DoneJob` ≤ 64 bait); idle `OpenPath`- en `IovSet`-hokkies word terug aan die poel gerecycle.
- Sinkrone dekonstruksie: `MacFile` en `MacSock` se `Drop` bevry beskrywers en gereedheid-registrasies direk via die verstekte `file_drop` / `sock_drop` in die roeper-draad; geen taakke word toegewys nie, en dit is ook nie afhanklik van die lus se uitvoering nie.
- Ortogonale kenmerksnitte: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty` en `signal` word elk afsonderlik beheer, en die ooreenstemmende primitiewe word na behoefte ingevoer.

## Eienskapskies

- Verstek leë kenmerke: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (skakel saam `hio_posix/net`, `hio_reactor/net`, `ihash` en `hio_slab` in): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf` en `hio_reactor` se gedeelde gereedheidstabel
- `tcp` (skakel saam `net`, `hio_posix/tcp` en `hio_reactor/tcp` in): `TcpDriver`-implementering, `connectx`-verbindingopbou, vektorontvangs en -versending, en beheerde pakketontvangs volgens die wenk in `kevent64_s::data`
- `idle` (skakel saam `tcp`, `hio_posix/idle` en `hio_slab/idle` in): `IdlePoll`, ’n private eenmalige `kqueue`-peiler vir bondelluister wanneer die stelsel ledig is
- `udp` (skakel saam `net`, `hio_posix/udp` en `hio_reactor/udp` in): `UdpDriver`-implementering, bondelontvangs en -versending, ECN-ontvangs en -versending, en bestemmingverifikasie vir verbinde sokkels
- `uds` (skakel saam `net`, `hio_posix/uds` en `hio_reactor/uds` in): `UdsDriver`, `UdsHandlePassDriver` (atomiese oordrag van veelvuldige handvatsels met `SCM_RIGHTS`)
- `fs` (skakel saam `hio_fsblock` en `hio_posix/fs` in): `MacFile`, `hio_fsblock` se `FsOp`/`FsPool`, die volledige stel asinchrone lêerfunksies en `FsExtDriver`, en `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (skakel saam `hio_posix/fs`, `hio_fsblock` en `hio_slab` in): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pype) en `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); skandering van gidse en monteringstabelle word albei op die skyfpoel uitgevoer
- `shm` (skakel saam `hio_posix/shm` in): `ShmDriver` en `MacShm` (`shm_open` + `mmap`)
- `proc` (skakel saam `hio_posix/proc` in): `ProcSpawnDriver` (witlys-erfenis met `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (skakel saam `hio_posix/tty` in): `TtyDriver` en `MacRawGuard`
- `signal` (skakel saam `hio_posix/signal`, `parking_lot` en `hio_slab` in): `SignalDriver` en `MacSignal` (`EVFILT_SIGNAL`)

Wanneer `fs` en `tcp` gelyktydig ingeskakel is, implementeer `MacDriver` ook `SendFileHost` en `SendFileDriver`, wat lêerreekse deur Darwin se `sendfile` na sokkels stuur.

## Lêerindeling

- `src/lib.rs`: moduulorganisering, eienskapskies en crate-wortel se openbare uitvoer.
- `src/tune.rs`: Platform-onafhanklike suiwer afleiding: diensteklassiekategorie-mapping, wag-time-out-afkapping volgens tik, `io_align`-intervalafkapping en opsporings-terugsval; kan op nie-Darwin-hosts eenheidsgetoets word.
- `src/topo.rs`: `MacTopo` topologie-ontleding en diensteklassieplasing, basisblaas- en lae-energie-opsporing, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: gedeelde waakvlag en `EVFILT_USER`-wekkerimplementasie `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` en die `kevent64`-gebeurtenislus, die gedeelde gereedheidstoestand `ReactorInner`; die tydelike lys gebruik die `change_head`-wyser en grafsteenmerke om die verskuiwing van sokkel vir sokkel uit te skakel, `compact_dead_change` komprimeer in een slag tydens die volgende indiening, en vrystellings en veranderinge aan skryfbelangstelling gaan na `hio_slab::DeferQueue`; die hulp-leegmaak van registrasies hergebruik `hio_posix::aux`.
- `src/watch.rs`: `WatchDriver`-implementering vir die luister na gidse, prosesbeëindigings en rou beskrywers; die gleufetabel hergebruik `hio_slab::GenSlab`, die luistertoken behou die hoëbis-watchmerk, en geslote handvatsels gaan na die vertraagde ry `DeferQueue`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`-implementasies, en `NetDriver` / `NetStdDriver` verryding na die gedeelde enjin.
- `src/tcp.rs`: `TcpDriver`-aansturing, `connectx`-verbindingopbou, `SendFileHost`-implementering (een `sendfile`-aanroep, met ’n bovengrens van `u64::MAX`) en `StreamVecHost` se `writev`-verspreide versending.
- `src/udp.rs`: `UdpDriver`-verryding en `UdpBatchHost` se `recvmsg_x`/`sendmsg_x`-batchverwerking met per-pak-terugsval.
- `src/uds.rs`: `UdsDriver`-verryding; Unix-domein-adresse, binding en verouderde-padherwinning word verskaf deur die gedeelde enjin en `hio_posix::uds`.
- `src/fs.rs`: Orontraie `MacFile`-handvatsel, `FsBlockHost`-binding, `FsDriver` en `SendFileDriver`-verryding; `file_alloc` rond interstelle na buite af na `io_align` voor oordrag aan die skietkernpoel; skietkernpoel en algemene lêershandeling kom uit `hio_fsblock`, POSIX lêerhulpmiddels kom uit `hio_posix`.
- `src/fs_bulk.rs`: `FsBulkDirDriver` se `getattrlistbulk`-batchskandering en volume-inligtinglees; batchkussings word na bo afgerond tot die basisblaas.
- `src/fs_ext.rs`: `FsExtDriver` se verspreide lees en skryf, bereikslotte, skakels en tydstempels.
- `src/net_ext.rs`: `NetExtDriver` se sokkelafstemming, nie-verbruikende loering en verspreide datagramme.
- `src/uds_pass.rs`: Veelvuldige handvatseloordrag met `SCM_RIGHTS` en `MAX_PASS_FD`.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat`-momentopnames van die monteringstabel en samevoeging van verskille (hergebruik `hio_trait::diff_mount_li`; veranderinge in oorblywende en totale kapasiteit word nie as hermonterings beskou nie); handvatselgleuwe hergebruik `hio_slab::GenSlab`, en blokgrootte, totale kapasiteit en beskikbare kapasiteit word direk uit `statfs` verkry; filters word voor die eerste momentopname geregistreer, en sowel momentopnames as `pathconf` word op die skyfpoel uitgevoer.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` en `tcp.rs` dek die doelanalise van tydelike stoorcommitte, gereedheidstabelle, platformdetectie, seinbevestigings, vertraagde vrystelling en die sluiting van handvatsels; geïntegreerde toetse soos `tests/net_ready.rs` is in die `tests/`-wortelkatalogus geleë.
- `examples/wake_cancel.rs`: kruisgedraaiewekker, bykomstige uitspoeling, opgestelde insendinge en onbesige-herstel demo.

## Gebruik en interfasie

Die volgende volledige uitvoerbare voorbeeld stem ooreen met [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Kruisdraadwekker, hulpteleeg en voorlopige insending op 'n enkele macOS-gebeurtenissiklus.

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

  /// Tyd wat die stuurder mag draai tydens die demonstrasie.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Interval tussen twee wekkers van die stuurder.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Kort wag-kap om die demonstrasie te eindig.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Aantal items wat die producer per wekker instoot.
  const ITEM_CNT: usize = 3;

  /// Hulpbronne wat die siklus voor en na elke wag leegmaak.
  struct DrainHook {
    /// Aantal items wat die producer reeds ingestoot het maar die siklus nog nie vrygestel het nie.
    pending: Arc<AtomicUsize>,
    /// Aantal items wat hierdie hakie binne die siklus se lewensiklus vrygestel het.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Voer die demonstrasie uit.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS kan nie draad-ids fikseer nie; by plasing word die diensteklassiekategorie van die gekose kern gevra,
    // en 'n Mach-kas-affiniteitswenk naasby geplaas.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Die siklus hou slegs 'n swak verwysing; bronne beheer hul eie lewensiklus.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Gewone bedryfstelsel-draaies hou nie die siklus nie; hulle verhoog slegs die wekkertelling,
    // en stoot werk in vir hulpteleeging.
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
    // Wekkers wat vóór die siklus se terugkeer na idle aankom, maak slegs die volgende ronde 'n
    // nie-blokkerende skandering sonder kerngebeurtenisse; derhalwe hou die stuurder aan om te wek, totdat 'n werklike wekkergebeurtenis geoes word.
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

    // Die basisbou stel geen kernveranderings voorlopig nie, dus stuur die spoeling niks in nie.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // 'n Begrensd wag keer na timerverstryking terug, selfs sonder voltooiing.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle-ooging stel kussings vry wat deur teleegde uitbarstings agtergebly het.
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

### Basisgedryf en kruisgedraaiewekker

- `MacPlatform` implementeer `Platform`; `probe_topo` retour `MacTopo`; `new_driver` skep 'n `Rc<MacDriver>` gebind aan die huidige draad en 'n kruisdraad-oordragbare `MacWake`, en probeer die huidige draad na `QOS_CLASS_USER_INTERACTIVE` stel. `MacDriver::new` is ekwivalent gebruikbaar; `new_with_tick` aanvaar wag-tike direk.
- `MacDriver` implementeer `IoDriver` en verskaf `flush_submit`, `submit_wait`, `reclaim_idle` en `local_wake`. `submit_wait(None)` wag vir voltooiing, wekker of seël; `Some(d)` beperk die wagduur; met geïnstalleerde tik word nie-nul-wag na bo afgerond tot daardie tik; sonder tik of met nul-wag bly die oorspronklike duur; timeouts bo `i32::MAX` sekondes word afgesny.
- `MacDriver` het ook `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` en `register_aux_drain`. Met `net` aan word `ready_live_cnt` en `ready_seg_cnt` verskaf; met `fs` aan word `fs_pool_started` en `fs_pool` verskaf.
- `AuxDrain::drain` gee die aantal verwerkte inligtinge in hierdie ronde terug. `submit_wait` spoel geregistreerde bronne een keer voor slaap en een keer na terugkeer uit, dus hoef inligtinge wat deur die kerngedraai ingestuur word nie op die timer wag nie, en inligtinge wat deur ander gedraaies ingestuur word kom saam met die wekker aan.
- `MacWake` implementeer `RemoteWake`; `wake` kan in enige gedraai aangeroep word. Na die handvatsel se sluiting word oproepe no-op; wanneer die teikelsiklus loop word slegs die gedeelde vlag gestel, en slegs wanneer die teikelsiklus inaktief is word `EVFILT_USER` geaktiveer.

### Topologie-ondersoek en klok

- `MacTopo` implementeer `Topology`, lees `hw.nperflevels` asook `hw.perflevel{level}.logicalcpu` en `hw.perflevel{level}.physicalcpu`, en merk vlak nul as prestasiekern en die res as effisiensiekerns; wanneer hierdie boom ontbreek word teruggeval op `hw.logicalcpu`, `hw.ncpu` en `hw.physicalcpu`.
- `pin_current` stel `QOS_CLASS_USER_INTERACTIVE` of `QOS_CLASS_UTILITY` af gebaseer op kerntipe en skryf cache-afhanklike etikette via `thread_affinity_policy`; `pin_verify` lees die afhanklikheidsbeleër terug, en wanneer die kern geen query ondersteun nie, word die huidige gedraai se dienskwaliteithint gebruik.
- `probe_page_byte` lees voorkeurlik `hw.pagesize`; by mislukking val dit terug na `hio_buf::page_byte()`, dan na 4 KiB; `probe_low_power` lees slegs `HIO_LOW_POWER`; ontbrekend of `0` beteken `false`; dit sal nie asynkron-polling op opsporingsfoute open nie.
- `profile_env` saamstel basisblaas, lae-energie en voorafstellings in `ProfileEnv`; macOS het geen NUMA of cgroup nie; beide bly af.
- `background_worker_init` kan direk na `hio_exec::BlockingCfg::with_worker_init` verrek word; `MacDriver` stel by skepping met dieselfde primities die huidige draad na die interaktiewe klas. Beide gebruik `pthread_set_qos_class_np` vir die huidige draad; by mislukking word slegs die geërfde kategorie behou.
- `MacClock` implementeer `Clock`; `now_ns` en `mono_now_ns` lees beide `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Hierdie klok word deur commpage verskaf, monster sonder sistemooproep en bly monotoon oor die proses se lewensduur.
- Die `platform`-moduul bestaan slegs in macOS-bou; `IS_NATIVE` is altyd waar.

### Hardeware-aangepaste profiel

- Blaasgrootte volg `hw.pagesize`; `io_align` neem `max(4 KiB, page_byte)`; Apple Silicon se 16 KiB-blasse belemmer dus beide direkte I/O-kussings en voorafbou-intervalle.
- Die gebeurtenissiklus behou standaard die roeper se presiese wag; met `new_with_tick` en 'n nie-nul tik word begrensde timeouts na bo afgerond tot daardie tik; nul-timeout doen steeds slegs een nie-blokkerende skandering.
- P/E-kerne word deur `hw.perflevel*` bepaal; by ontbreking val al terug na kragkern; die gebeurtenissiklus gebruik die interaktiewe klas; blokkerende draaies kan die nutsklas instel; instelling kan veilig misluk; reeds gekoppelde draaies behou hul kernklas.
- Lae-energie word deur die startende party via `HIO_LOW_POWER` verklaar (nie-leë en nie `0` beteken aan); wanneer gestel, dwing die runtime `Interrupt` af en skakel NAPI af; die macOS-agterkant raai nie self oor batterystatus nie.

### Generieke sockets en buffers

Vereis dat die `net`-eienskap aangeskakel word.

- `UnboundSock` omsluit 'n beskrywer wat nog aan geen siklus toegeken is nie, implementeer `AsRawFd` en `AsFd`, en kan protokol-familie en tipe via `domain` en `sock_type` insien; dit kan per waarde tussen kerne gemigreer word.
- `MacSock` is 'n socket wat deur die siklus geadopteer is; dit bied `raw_fd`, `domain`, `sock_type` en `AsRawFd`. Hierdie tipe kan nie oor gedraaies oorgedra word nie; by ontskoping word die gereedheidspos teruggegee.
- `MacBufPool` en `MacManagedBuf` is onderskeidelik tipe-aliasse vir `hio_buf::ManagedBufPool` en `ManagedBuf`, en deel dieselfde implementering met ander agtergronde. Die poel bied `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` en `mapped_byte_cnt`; die buffer bied `len`, `cap`, `is_empty`, `class` en `as_slice`, en implementeer `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` en `SetLen`.
- `MacDriver` implementeer `NetDriver` en verskaf `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` en die verstek-`sock_drop`. Nuut geskepde deskriptore word almal as nie-blokkerend ingestel met `FD_CLOEXEC` en `SO_NOSIGPIPE`, en volgens `SockCfg` word adreshergebruik, `TCP_NODELAY`, stuur- en ontvangbuffergrootte en `IPV6_V6ONLY` toegepas. Daar is ook `suspend_sock` en `resume_sock`: by inaktiewe parkering word slegs die hooflus se filter verwyder terwyl die handvat en gereedheidsgleuf behoue bly; by ont-parkering word dit ter plaatse hergebind sonder om nuut aan te neem of gereedheidsstatus toe te ken.
- Adreskodeering skryf na `sin_len` of `sin6_len`; by ontkodeering word eers verifieer dat die lengte toereikend is om die adresfamilie en ooreenstemmende variant te bedek, dan word velders gelees.

### TCP-oordrag en lêer-oorsending

- Nadat die `tcp`-eienskap aangeskakel word, implementeer `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` en `tcp_shutdown`.
- `tcp_connect_with` roep `connectx` aan om die eerste pakket saam met die SYN te stuur; as die kernel dit weier, word die fout direk na bo gegooi sonder om dit by 'n gewone `connect`-herprobeer met die oorspronklike rede te overskryf. Nadat die asinkrone verbindingsopbou voltooi is, word `SO_ERROR` gebruik om sukses van weiering te onderskei.
- Vektor-ontvangst en -oorsending gebruik `readv` en `writev`; tot 16 `iovec`-items word op die stek gelê, en oordie word na die hoop geskuif en deur `IOV_MAX` beperk. `tcp_send_zc` het op Darwin geen nul-kopie-pad nie; dit is dieselfde as `tcp_send`.
- `tcp_recv_managed` lees die byte-hint wat deur die gereedheidsgebeurtenis saamgedra word; indien nodig word `FIONREAD` en 'n `MSG_PEEK` gebruik om te herbevestig, en dan word 'n minimum-grootte pulblok geleen op grond van die hint; wanneer die hint mis word die pulblok teruggegee en die gedraai slaap weer.
- Wanneer `fs` en `tcp` gelyktyd geaktiveer word, behou `MacDriver::send_file_fd` die onbewerkte deskriptoringang en stuur intern die gedeelde skelet `send_file_range` aan; `SendFileDriver::send_file_raw` ontleed die lêerhandvat tot 'n deskriptor en gebruik dan dieselfde ingang. Validering, skryfbaarheidsbit-afwyking en foutklassifikasie vind in hio_reactor plaas; hierdie crate voer slegs een `sendfile` uit: die oorblywende hoeveelheid word in een beurt oorgedra (`SendFileHost::TRANSFER_MAX` is `u64::MAX`). Darwin skryf by `EAGAIN` of 'n seinonderbreking die reeds verskuwde greptelling terug; hierdie aantal word as die vooruitgang vir hierdie stap aan die skelet oorgedra.
- Nul-lengte lewer `Ok(0)` terug voor die inklem: `sendfile` sou dit as 'n versending tot die einde van die lêer interpreteer. Wanneer die lengte groter as nul is, word 'n verskuiwing wat die `off_t`-limiet oorskry as `InvalidInput` gerapporteer; die interval word by `off_t::MAX` afgesny en spoel nie terug na 'n negatiewe verskuiwing nie; na elke wag word die teikendeskriptor herontleed, en 'n reeds geslote handvat lewer `EBADF` terug voordat die kernel aangeroep word.

### UDP-batchverwerking en ECN

Vereis dat die `udp`-eienskap aangeskakel word.

- `MacDriver` implementeer `UdpDriver`, met sinchroniese konfigurasie (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asinkrone enkelpakket- en batch-stuur en -ontvang (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) as nie-blokkerende vinnige paaie (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Die bo-kapasiteit per batch word deur die batchkapasiteit bepaal. `recvmsg_x` en `sendmsg_x` word via `dlsym(RTLD_DEFAULT, ...)` eenmalig ontleed by die eerste gebruik in die betrokke lusdraad en daarna in die draadlokale eenheid gebuffer; batch-invoerpunte lees dus nie atoomgroottes nie. Wanneer die simbool ontbreek of `ENOSYS`, `ENOTSUP` of `EOPNOTSUPP` teruggee, val die stelsel per pakket terug op `recvmsg` en `sendmsg`. Die ontwerpfoutopsporing-konfigurasie `HIO_MAC_UDP_NO_MSG_X` dwing die terugvalpad af; die veranderlike en simbool word saam eenmalig per lusdraad gelees.
- `udp_send_connected` en `try_send_connected` laat die bestemmingsadres weg op reeds gekoppelde sokkels om te voorkom dat XNU die eksplisiete adres met `EISCONN` verwerp; `udp_recv_connected` en `try_recv_connected` laat die bronadres weg en gee slegs die greptelling terug, ooreenstemmend met die kern se gekoppelde semantiek.
- `MsghdrX` word volgens XNU se `struct msghdr_x` verklaar; kompiltietyd-asserties veranker elke veldafwyking en die algehele grootte en uitlyn van die openbare `msghdr` aan hierdie struktuur.
- Die ontvangkant lees per-pakket verkeerklas via `IP_RECVTOS` of `IPV6_RECVTCLASS` en neem die laaste twee bits as ECN-kodepunte; `set_tos_ecn` skryf onderskeidelik na `IP_TOS` en `IPV6_TCLASS`.
- Verbindingssocket se batch-oorsending lees eers die peer via `getpeername` en vergelyk per pakket; by onkennis word `EISCONN` gerapporteer om te voorkom dat `sendmsg_x` die bestemmingsadres op die verbinding-vinnigspad swygend ignoreer.
- `set_gro` aanvaar die versoek maar voer geen samevoeging uit nie; `gso_max_seg` gee 1 terug; `udp_send_gso` gee elke segment as 'n onafhanklike datagram aan die batchoproep.

### Unix-domein sockets

Vereis dat die `uds`-eienskap aangeskakel word.

- `MacDriver` implementeer `UdsDriver` en bied `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` en `uds_shutdown`.
- Die pad moet 'n nie-leë leiersisteempad wees: 'n abstrakte naam wat met NUL begin word verwerp; interne NUL's en pae wat saam met die afsluitende NUL nie in `sun_path` se lengte pas nie gee ook 'n fout; by kodeering word `sun_len` geskryf, en die lengte bedek die adresfamilie, pad en afsluitende NUL.
- `uds_bind` by `EADDRINUSE` gebruik eers 'n datagram-probe om na die pad te verbind: slegs outdated items wat steeds 'n socket-lêer is en `ECONNREFUSED` teruggee word gedeeltig en dan herbepoog; aktiewe luisteraars, gewone lêers, gidse en simboliese skakels bly onaangetas.

### Vertraagde vrystelling van handvatsels

- Handvatsels vir gidsmonitering en monteringmonitering word ontmontel wanneer die lus-toestand geleen word; die gleuf en beskrywer word dan aan die draadlokale `hio_slab::DeferQueue` vertraagde tou oorgedra, en die volgende `submit_wait`-ronde sluit hulle. Die beskrywer bly oop totdat `EV_DELETE` voltooi is, om te voorkom dat nuwe moniterings wat dieselfde beskrywersimbool hergebruik, per ongeluk verwyder word.
- Wanneer `MacSignal` ontmontel word terwyl die lus-toestand geleen word, word die gleuf en generasieteken aan die draadlokale vertraagde tou toegevoeg; die volgende `submit_wait`-ronde voltooi dan die gleufvrystelling, `EV_DELETE` en die afname van die prosesvlak-ARM-telling. Wanneer die lus gesluit word, word oorblywende tou-items in dié lus eenvoudig weggegooi, aangeslet is die afsluitingsfasie hulle reeds eenvormig vrygestel.
- Wanneer die sokkies-vrystellingstou leeg is, word swakverwysingsafgradering en eienaarsvergelyking oorgeslaan; idle ronne dra nie hierdie kos meer nie.
- `MacDirWatch` lewer slegs vuilgebeurtenisse op gidsvlak (`name` is leeg, nul heap-toewysings); die oproeper werk saam met `FsBulkDirDriver` om weer te skandeer. XNU se `EVFILT_VNODE` verskaf nie subbestandsname nie; die houer stoor dus nie die pad nie en dra ook nie 'n oomblikbeeldstatus nie. Wanneer slegs in `RENAME` ingeteken word, word die gids se `NOTE_WRITE` terselfdertyd ingeteken; 'n hernoeming van 'n item binne die gids lewer dus 'n `RenameTo`-herkanskanaanduiding met 'n leë naam.
- `getfsstat` van die koppelvlaklys en `pathconf` van elke koppelvlakpunt word almal aan `MacDriver::fs_pool` oorgedra; blokkerende aanroepe op netwerkgekoppelde of in slaapstand verlate eksterne volumes sal nie die gebeurtenislusdraad vaspen nie.
- Die montering-monitoring registreer eers `EVFILT_FS` in `mount_watch_open`; die eerste `mount_watch_next` vestig slegs die basislyn. Daarna skoonmaak elke ronde eers `dirty`, neem dan 'n nuwe oomblikbeeld en voer verskilversmelting uit, en stel slegs op as daar geen veranderinge is nie. Kennisgewings wat tydens die oomblikbeeld aankom, wek die volgende ronde onmiddellik eerder as dat hulle ingesluk word. Gelyktydige wagte op dieselfde houer kry oomblikbeeldnommers volgens die indieningsvolgorde; oue oomblikbeelde wat ná die herstel van 'n opgedateerde oomblikbeeld herstel word, word weggegooi en die basislyn sal nie terugdraai nie.
- Gidswagte registreer wakers volgens wagteikens: die eerste wag word ingesluit; slegs wanneer mededinging ontstaan, word `GenSlab<Waker>` traag gebruik. Kansellasie verwyder slegs die eie registrasie; 'n gebeurtenis wek alle lewendige wagte, en `pending` word steeds deur slegs een wagter geneem. Montering-waggleuwe registreer `WaitSet` volgens wagters; gelyktydige wagte en kansellasie verwyder slegs die eie registrasie.
- `dir_watch_close` en `mount_watch_close` verifieer dat die handvat aan die regte eienaar behoort; 'n aanroep oor `MacDriver` heen lewer `InvalidInput` terug; 'n handvat wat reeds verbruik is, word steeds deur sy eienaar se lus tydens dekonstruksie vrygestel.

### Lêerbewerkings en skifpul

Die `fs`- of `watch`-kenmerk moet aangeskakel word; die gids- en koppelvlaklys-skandering van `watch` hergebruik dieselfde skyfpoel.

- `MacFile` bied `raw_fd`, `AsRawFd` en `Debug`. Beskrywers word as `Rc<OwnedFd>` gestoor; in-vlug bewerkings hou eie kopies; wanneer 'n future gekanselleer word en die handvatsel weggeskep word, word dit steeds deur die laaste houers gedraai.
- `hio_fsblock::FsPool` word deur `MacDriver::fs_pool` op aanvraag begin. `submit` retour `FsFuture`; `submit_batch` retour 'n `Vec<FsFuture<R>>` in invoerorde; albei se uitvoere is `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` en `worker_qos` word vir waarneming gebruik.
- `FsOp` bied `nop`, `callback` en onveilige konstruksie `read_at` en `write_at` wat vereis dat die aanroeper die beskrywer en buffer lewendig hou. Wanneer 'n future te vroeg weggeskep word, word die ringpos se kansellervlag gebruik om te kortsluit; verwerpelike belasting word langs die pos geparkeer en deur die kerngedraai by uitspoel-voltooide gebeurtenisse vrygestel.
- Tussen die kern- en werkersgedraaies is twee 256-pos enkel-verbruiker-enkelsprodusent ringe; elke indeks neem een 128-byte cache-lyn in. Beide die werkersgedraai voor slaap en die kerngedraai voor bel word 'n `SeqCst`-skerm uitgevoer om ARM64-opslag-en-laai herordening wat 'n wekker verloor, te voorkom. Werkersgedraaies vang operasie-panics en publiseer 'n foutvoltooiing om te voorkom dat ringposse permanent verloor word.
- `MacDriver` implementeer `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, verstek `file_drop`, asook `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin het geen `O_DIRECT` nie; `Cap::direct_io` is waar; by opening word `F_NOCACHE` gebruik om die beskrywer se samegestelde buffergasie af te sluit; afwysing van hierdie hint sal opening misluk; `no_cache` probeer slegs die gasie af te sluit. Gewone lees en skryf word respektiewelik met `pread` en `pwrite` aan werkdraaies opgedra, enkel-lengte nie bo `i32::MAX` nie; handvatsels met `O_APPEND` gebruik eerder `write`, omdat XNU die opvoeg-semantiek by `pwrite` weggooi.
- `file_sync` se `SyncMode::Data` en `SyncMode::Barrier` gebruik `F_BARRIERFSYNC`, en `SyncMode::Full` gebruik `F_FULLFSYNC`; as die skif nie die ooreenstemmende opdrag ondersteun nie, word teruggeval op `fsync`. `fs_sync_dir` maak 'n gids oop met `O_DIRECTORY` en voer `F_FULLFSYNC` uit.
- `file_alloc` rond eers `[off, off + len)` na buite af na `io_align`, dan gebruik `F_PREALLOCATE` en `F_PEOFPOSMODE` om tot die teiken-einde voor te bied; eers kontinuiteit vereis, by mislukking word kontinuiteit weggelaat om te probeer; wanneer afkapping `i64::MAX` oorskry, bly die oorspronklike interval en word dit aan bereikstoetse oorhandig; oorspronklik buite-bereik versoeke retour ongeldige invoer sonder omdraaiing.
- Beskrywers met `F_NOCACHE` gaan nie deur die samegestelde gasie nie; lees- en skryfkussings en lêerintervalle moet op `io_align`-rande val; die kussingkant word deur `hio_buf::AlignedBuf` waarborg; `file_advise` gebruik `F_RDAHEAD` vir sequensiale vooraanlees; `Advise::DontNeed` keer direk terug.

### Nie-macOS kruis-bou

Op nie-macOS-teikens word agterkante, netwerk- en lêermodule nie gekompil nie; die `platform`-module bestaan nie; die crate hou slegs 'n leë wortelmodule. Die hoër werkstasie kan dus kruisplatform-kompiliering en inspeksie in Linux, Windows en ander omgewings voltooi.

# hio_mac

macOS-bakenda hio-keyrslutíma, beint byggð á `kqueue`/`kevent64` gögn, veitir einum kjarna keyrsluhvarfi topólóg- og þjónustugæðastjórnun, hleypingu milli þráða, tækniboðsmunatöflu, TCP, UDP, Unix-dómatækni og skrárpóla sem vaknar við þörf.

macOS hefur ekki `eventfd` og er ekki hægt að skrá óbeina skilaboð í tækni. `hio_mac` notar einn `kqueue`-lýsira sem ber hvarfinn; skráning, innsöfnun og hleyping ganga allar í gegnum sama veg. Venjulegar skrár drífa ekki `kqueue`; þær eru látar með skrárpóla sem vaknar við þörf.

## Kjarnaeinkenni

- Atburðalúppa með einni lýsingu: innsending, uppskera og vakning deila einum `kqueue`; breytingum er skilað til kjarnans í lotum af 128 og `EV_ERROR` kvittanir eru lesnar, atburðalotur eru að hámarki 128.
- Kantvaktandi tilbúið: við fyrstu undanfæri geymist tímabundið `EVFILT_READ` og `EVFILT_WRITE` (`EV_CLEAR`), skráð fjölíu við næstu `submit_wait`, en í jafnvægisstöðu er ekki skráð breyting við sendi eða móttöku. Tækni-handfangur deilir samnýtu hreyfli `hio_reactor::Sock`, beint tengt við `Rc<SockReady>`-munatöflu einum kjarna, heit leið án læsa. Eftir árangursríka skráningu er `set_registered(true)` ritað beint samkvæmt neyttum undanfæri, án þess að lesa `udata` eða leita í töflu; markakostur parakerfis er óháður breytingarlengd. Neytt undanfæri framgangast með `change_head`-vísbirli og færist ekki aftur á enda. Þegar undanfæri skorið miðju parum haldar parið ólokuðu og dragar aðeins neytum fjölda. Þegar tækniboð er frjálst er merkt grafsteini á breytingu þess og eytt samsvarandi ólokuðu; endi þjappast einu sinni við næstu skráningu en öðrum vísunum er ekki endurraðað fyrir hvern tækniboð.
- Flokkað frestað frelsi: þegar hvarf sem er lánað er lokað, eru frelsunir flokkar og raðaðir eftir hvarfi. Hver hvarf tekur aðeina sína flokkun; frelsunir hinna hvarfa taka ekki þátt í skófun. Flokkun úr hvarfi sem er farinn er frjálsu samfellt af þessum þráði undan því að kjarninn sé lokið.
- Grunnsíðustærð og sjálfvirk jöfnun: Hópbúffer `getattrlistbulk` eru námundað upp í næstu heila tölu samkvæmt `hio_buf::page_byte()`; bil `F_PREALLOCATE` er námundað út í næstu heila tölu samkvæmt `hio_buf::io_align()` (grunnsíða sem er að minnsta kosti 4 KiB), og 4 KiB telst ekki lengur vera síðustærð Apple Silicon.
- Þverþráða vakning: `MacWake` heldur á sameiginlegu vakandimerki og skráðu `EVFILT_USER`; þegar marklúppan er í keyrslu er aðeins merkinu breytt, og aðeins þegar markið sefur eða er að fara að sofa er `NOTE_TRIGGER` látið ganga inn í kjarnann.
- Þjónustugæðastöðun: `MacTopo` skilgreinir aflkjarna og orkuverndarkjarna úr `hw.perflevel*`, setur `pthread`-þjónustugæðaskilgreining við stöðun og bætir Mach-geymlu aðalgreiningar; atburðahvarf tekur `QOS_CLASS_USER_INTERACTIVE`, lokandi vinnuþráðir geta fengið `QOS_CLASS_UTILITY` með `background_worker_init`; ef kjarninn hylur er aðeins arftekinn flokkur geymdur; diskapólavinnsla flokkur ákvarðanlegur af `hio_fsblock` sjálf.
- Valfrjálsur diskapóll: `hio_fsblock::FsPool` vaknar við fyrstu skráraðgerð; vinnuþráðir bússetjast á aflkjarna með `QOS_CLASS_USER_INITIATED` til að forðast símtunarsprik á milli hópavakninga; kjarni og vinnuþráðir skilgreini með tveimur 128-bita aðlagaðum einframleiðandi-einneytandi hringjum; hringsloti takmarkað í eina geymlu línu (`FsOp` ≤ 48 bitar, `SubJob` og `DoneJob` ≤ 64 bitar), frí `OpenPath` og `IovSet`-kassar fara í pól til endurnýtingar.
- Samstillt niðurrifun: `Drop` fyrir `MacFile` og `MacSock` frjálsar lýsara og tilbúnaðarskráning beint í gegnum sjálfgefn `file_drop` / `sock_drop` í boðandiþráð, án þess að skipta út verkefnum eða reiða á hringkeyrslu.
- Lóðrétta eiginleikaskurðir: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty`, `signal` eru hvort um sig stýrð með eigin hurðum og viðeigandi frumliðir innleiddir að þörfum.

## Einkennishlið

- Sjálfgefnir tómir eiginleikar: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (virkjar einnig `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, sameiginlegur tilbúinn listi í `hio_reactor`
- `tcp` (virkjar einnig `net`, `hio_posix/tcp`, `hio_reactor/tcp`): útfærsla `TcpDriver`, tenging með `connectx`, vigrusending og -móttöka, umsýsluð móttöka miðað við vísbendingu í `kevent64_s::data`
- `idle` (virkjar einnig `tcp`, `hio_posix/idle`, `hio_slab/idle`): `IdlePoll`, einkas einsnotkun `kqueue`-könnunaraðili fyrir hópbundna eftirlitsvirkni við tómarás
- `udp` (virkjar einnig `net`, `hio_posix/udp`, `hio_reactor/udp`): útfærsla `UdpDriver`, hópbundin sending og móttöka, ECN-sending og -móttöka, staðfesting á áfangastað tengdra sokketa
- `uds` (virkjar einnig `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (atómísk miðlun fleiri handfata með `SCM_RIGHTS`)
- `fs` (virkjar einnig `hio_fsblock`, `hio_posix/fs`): `MacFile`, `FsOp`/`FsPool` í `hio_fsblock`, öll ósamhliða skráaviðmiðunin ásamt `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (virkjar einnig `hio_posix/fs`, `hio_fsblock` og `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/rásir) og `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); skönnun skráarlista og uppsetningalista fer fram á diskagrunni
- `shm` (virkjar einnig `hio_posix/shm`): `ShmDriver` og `MacShm` (`shm_open` + `mmap`)
- `proc` (virkjar einnig `hio_posix/proc`): `ProcSpawnDriver` (erfðir með leyfislista fyrir `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (virkjar einnig `hio_posix/tty`): `TtyDriver` og `MacRawGuard`
- `signal` (virkjar einnig `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` og `MacSignal` (`EVFILT_SIGNAL`)

Þegar `fs` og `tcp` eru virkjuð samtímis innleiðir `MacDriver` aukalega `SendFileHost` og `SendFileDriver`, sem senda skráarsvið í netfæri með Darwin-`sendfile`.

## Skráaskipan

- `src/lib.rs`: einingaskipulag, einkennishlið og opinber útflutningur crate-rótar.
- `src/tune.rs`: Vörðum óháð hrein rökfræði: þjónustugæðaskilgreiningar, bíó yfir tími eftir skölum, `io_align`-bila hækkanir og skoðunarafturkrókur; athugað á vörðum sem ekki eru Darwin.
- `src/topo.rs`: `MacTopo` topólógskynning og þjónustugæðastöðun, grunnblað og lágvél skoðun, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: sameiginlegt vakandimerki og `EVFILT_USER` vakningarinnleiðing `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` og `kevent64`-viðburðarhringrás, sameiginlegt tilbúinustuðaástand `ReactorInner`; bráðabirgðalisti notar `change_head`-vísi og grafmerki til að forða sig frá færslu hvers netfæris fyrir sig, `compact_dead_change` þjappar þeim öllum í einu við næstu sendingu, losun og breytingar á skrifáhuga fara í `hio_slab::DeferQueue`, og hjálparvið að tæma skráningar endurnýtir `hio_posix::aux`.
- `src/watch.rs`: Útfærsla `WatchDriver` fyrir eftirlit með skrárlistum, brottför ferla og berum lýsingum; rásaskrá endurnýtir `hio_slab::GenSlab`, eftirlitsmerki varðveita efsta bitann sem watch-merki og lokuð handföt fara í `DeferQueue` töfðaröð.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` frágreiningar, og framleiðsla `NetDriver` / `NetStdDriver` til samnýts hreyfla.
- `src/tcp.rs`: `TcpDriver` framvarp, `connectx` tenginguuppskur, `SendFileHost` framkvæmd (ein `sendfile`, hámark `u64::MAX`) og `writev` dreifsenda í `StreamVecHost`.
- `src/udp.rs`: `UdpDriver` framleiðsla og `UdpBatchHost` `recvmsg_x`/`sendmsg_x` fjölíu og pakki-fyrir-pakka afturkrókur.
- `src/uds.rs`: `UdsDriver` framleiðsla; Unix-dóma heimilisstaða, hleðsla og gömul vegalokun veitt af samnýttu hreyfli og `hio_posix::uds`.
- `src/fs.rs`: Ósjáanlegt `MacFile` handfang, `FsBlockHost` hleðsla, `FsDriver` og `SendFileDriver` framleiðsla; `file_alloc` hækkar bil að `io_align` undan því að senda til diskapóla, diskapóll og almennar skráraðgerðir frá `hio_fsblock`, POSIX skrárstaða frá `hio_posix`.
- `src/fs_bulk.rs`: `FsBulkDirDriver` `getattrlistbulk` fjölíu leitar og tæknilýsing lesa; fjölíu puffer hækkað í grunnblað.
- `src/fs_ext.rs`: `FsExtDriver` dreiflas og dreifrit, billassir, hlekkir og tímastig.
- `src/net_ext.rs`: `NetExtDriver` stilling á tengifærum, ónýtandi framskoðun og dreifdatagögn.
- `src/uds_pass.rs`: `SCM_RIGHTS` flutningur fleiri henda og `MAX_PASS_FD`.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` skyn yfir festutöflu og munasamruni (endurnotkun á `hio_trait::diff_mount_li`, breytingar á afgangi og heildarfærslu teljast ekki sem endurfesting); hendistassar endurnyta `hio_slab::GenSlab`, blokkstærð, heildarfærsla og nýtanleg rúm fengin beint úr `statfs`; sía skráð áður en fyrsta skyn, skyn og `pathconf` keyrð báð í diskahópi.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` og `tcp.rs` ná yfir markgreiningu fyrir tímabundnar innsendingar, tilbúinseminaskrár, pallgreiningu, staðfestingu merkinga, seinkaða losun og lokun handfesta; samþættingarprófanir á borð við `tests/net_ready.rs` eru í rótarskránni `tests/`.
- `examples/wake_cancel.rs`: sýnishorn af þverþráða vakningu, hjálpartæmingu, biðminnisinnsendingu og aðgerðalausri endurheimt.

## Notkun og viðmót

Eftirfarandi fullkomið, keyrsluhæft dæmi samsvarar [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Hleyping milli þráða, aðstoðarútleysti og tímabundin skráning á einum macOS atburðahvarfi.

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

  /// Tími sem leyfir sendandanum að keyra.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Bili milli tveggja hleypinga sendanda.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Stutt bíóþakmark við lok sýnis.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Fjöldi atriða sem framleiðandi stýrir inn við hverja hleypingu.
  const ITEM_CNT: usize = 3;

  /// Aðstoðarstofnan sem hvarfiðýtjar út undan og eftir hvert bíó.
  struct DrainHook {
    /// Fjöldi atriða sem framleiðandi hefur stýrt en hvarfið hefur ekki frjálst.
    pending: Arc<AtomicUsize>,
    /// Fjöldi atriða sem þessi hoki frjálsar á líftíma hvarfa.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Keyra sýni.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS getur ekki fest þráða-id, stöðun beiðir þjónustugæðaskilgreining fyrir valnum kjarna í staðinn,
    // og bætir Mach-geymlu aðalgreiningar við.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Hvarfið haldar aðeins veikri tilvísun, stofnan sjálf ákvarðar sína líftíma.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Venjulegir vörðumþráðir halda ekki hvarfi, þar af leiðandi stígur bara hleypingatalið,
    // og stýrir vinnu í aðstoðarútleysti.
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
    // Hleyping sem kemur áður en hvarf er aftur í hvíld mun aðeins gera næsta hvarf að
    // óblokkuðu leitar, þar af leiðandi heldur sendandi áfram að hreisa þar til raunveruleg hleypingatog er innsafnað.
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

    // Grunnuppbygging geymir enga kjarna breytingu, þar af leiðandi skrefar hreinsun ekki neitt.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Mörkuð bíó kemur aftur þegar kerran rennur úr sér jafnvel ef ekki er lokið.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Hvíldar endurheimt frjálsar puffer sem sprik útleysti skildi eftir.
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

### Grunnrekill og þverþráða vakning

- `MacPlatform` frágreinir `Platform`, `probe_topo` skvinnur `MacTopo`, `new_driver` býr til `Rc<MacDriver>` hleðda að núverandi þráði og `MacWake` sem er hægt að senda milli þráða, og reynir að setja núverandi þráð í `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` virkar jafngild; `new_with_tick` tekur bíóskala beint.
- `MacDriver` frágreinir `IoDriver` og veitir `flush_submit`, `submit_wait`, `reclaim_idle` og `local_wake`. `submit_wait(None)` bíður eftir lokun, hleypingu eða merkju; `Some(d)` takmarkar bíó. Eftir að skölun er sett er ónúll bíó hækkað í næsta skölu; án sköla eða núll bíó heldur upprunalegri tíma; yfir `i32::MAX` sekúndur skörun er stungin.
- `MacDriver` hefur einnig `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` og `register_aux_drain`. Með `net` virkum veitir `ready_live_cnt` og `ready_seg_cnt`; með `fs` virkum veitir `fs_pool_started` og `fs_pool`.
- `AuxDrain::drain` skilar fjölda færslna sem unnar voru í þessari umferð. `submit_wait` tæmir skráðar uppsprettur einu sinni fyrir svefn og aftur eftir að það snýr til baka, þannig að færslur sem kjarnaþráðurinn ýtir inn þurfa ekki að bíða tímamælis, og færslur sem aðrir þræðir ýta inn berast með vakningunni.
- `MacWake` innleiðir `RemoteWake`, má kalla `wake` á hvaða þræði sem er. Eftir að handfangið er lokað verður kallið aðgerðalaust; þegar marklúppan er í keyrslu er aðeins sameiginlega merkinu breytt, og aðeins þegar markið er aðgerðalaust er `EVFILT_USER` kveikt.

### Staðfræðikönnun og klukka

- `MacTopo` innleiðir `Topology`, les `hw.nperflevels` auk `hw.perflevel{level}.logicalcpu` og `hw.perflevel{level}.physicalcpu`, merkir stig núll sem afkastakjarna og hin sem skilvirknikjarna; þegar þetta tré vantar er fallið aftur á `hw.logicalcpu`, `hw.ncpu` og `hw.physicalcpu`.
- `pin_current` stillir `QOS_CLASS_USER_INTERACTIVE` eða `QOS_CLASS_UTILITY` eftir kjarnategund og skrifar skyndiminnisnálægðarmerki með `thread_affinity_policy`; `pin_verify` les nálægðarstefnuna til baka og notar þjónustugæðaábendingu þessa þráðs þegar kjarninn styður ekki fyrirspurn.
- `probe_page_byte` les fyrst `hw.pagesize`, skiptir yfir í `hio_buf::page_byte()` við mistök, síðan í 4 KiB; `probe_low_power` les aðeins `HIO_LOW_POWER`, vantar eða `0` er `false`, mistök í skoðun opna ekki óvart vinnuhring.
- `profile_env` sameinar grunnblað, lágvél og forræða í `ProfileEnv`; macOS hefur ekki NUMA né cgroup, báðir staðir halda lokuðu.
- `background_worker_init` er hægt að skila beint í `hio_exec::BlockingCfg::with_worker_init`; við búnað `MacDriver` er sú sömu forritunin notuð til að setja núverandi þráð í samskiptaflokk. Báðir nota `pthread_set_qos_class_np` til að setja núverandi þráð; við mistök heldur bara arftekinn flokkur.
- `MacClock` innleiðir `Clock`, `now_ns` og `mono_now_ns` lesa bæði `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Þessi klukka er veitt af commpage, sýnataka fer ekki inn í kerfiskall og helst einhneig í líftíma ferlisins.
- `platform` einingin er aðeins til staðar í macOS byggingum, `IS_NATIVE` er ávallt satt.

### Vörðum aðlaganlegir stig

- Blaðstærð miðar við `hw.pagesize`, `io_align` tekur `max(4 KiB, page_byte)`; 16 KiB blað Apple Silicon takmarkar því bæði beina I/O puffer og framútilögnu bil.
- Atburðahvarf heldur sjálfgefið nákvæmum bíó boðanda; þegar `new_with_tick` skvinnur ónúll skölu er mörkuð tímalímið hækkað í þá skölu, núll tímalími gerir þó aðeins eina óblokkuðar leitar.
- P/E kjarnar skilgreindir af `hw.perflevel*`, vantar hverjum fjöldur skiptir yfir í aflkjarna; atburðahvarf tekur samskiptaflokk, lokandi þráðir geta sett verkfæri flokk, stilling getur mistekist án óhagstæðis í keyrslu, þráðir sem nú eiga kjarna flokk halda honum.
- Lágvél er skvinnin boðandinn með `HIO_LOW_POWER` (ekki tómt og ekki `0` er virkt); eftir setningu neðir keyrslutíminn `Interrupt` og lokar NAPI, macOS-bakendinn giskar ekki sjálfstætt á rafhlöðustöðu.

### Almenn socket og biðminni

`net` einkennið þarf að vera virkt.

- `UnboundSock` umlykur lýsingu sem er ekki enn orðin hluti af lúppu, innleiðir `AsRawFd` og `AsFd`, hægt er að skoða samskiptafjölskyldu og tegund með `domain`, `sock_type`, og flytja hann milli kjarna eftir gildi.
- `MacSock` er socket sem lúppa hefur þegar ættleitt, býður `raw_fd`, `domain`, `sock_type` og `AsRawFd`. Þessi tegund er ekki færanleg milli þráða og skilar tilbúnu hólfi við eyðingu.
- `MacBufPool` og `MacManagedBuf` eru tegundarheiti fyrir `hio_buf::ManagedBufPool` og `ManagedBuf` og deila útfærslu við aðra bakenda. Geymslan býður upp á `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` og `mapped_byte_cnt`; buffertegundin býður upp á `len`, `cap`, `is_empty`, `class`, `as_slice` og útfærir `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` og `SetLen`.
- `MacDriver` útfærir `NetDriver` og býður upp á `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` og sjálfgefna `sock_drop`. Nýir lýsirar eru allir stilltir sem óhindrandi með `FD_CLOEXEC` og `SO_NOSIGPIPE`, og samkvæmt `SockCfg` er beitt á endurhætuðu netheimilum, `TCP_NODELAY`, innsendingar- og útvarpsbuffert og `IPV6_V6ONLY`. Einnig eru til `suspend_sock` og `resume_sock`: við tómarýmisgöng er aðeins fjarlægt sjávar sía aðalhlaupsins og höndlinn og tilbúnarásin varðveitt; við endurvakningu er endurtekið á staðnum án endurheimta eða úthlutanings tilbúnnar stöðu.
- Vistfangskóðun skrifast í `sin_len` eða `sin6_len`; við afkóðun er fyrst staðfest að lengdin nægi fyrir vistfangafjölskylduna og samsvarandi afbrigði, síðan er sviðunum lesið.

### TCP-flutningur og sending skráa

- Þegar `tcp` einkennið er virkt innleiðir `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- `tcp_connect_with` kallar `connectx` til að senda fyrsta pakka ásamt SYN; þegar kjarninn hafnar tengingunni er villan send beint áfram án þess að venjuleg `connect`-tilraun yfirskrifar upphaflegu orsökuna. Þegar óhindruð tenging er lokið er `SO_ERROR` notað til að greina árangur frá höfnun.
- Vektorsending og -móttaka notar `readv` og `writev`; allt að 16 `iovec` eru á staflanum, umfram það er flutt á hrúguna og takmarkað af `IOV_MAX`. `tcp_send_zc` hefur ekki núllafritsslóð á Darwin og er eins og `tcp_send`.
- `tcp_recv_managed` les bætavísbendinguna sem tilbúinn atburður ber, endurskoðar hana þegar þörf krefur með `FIONREAD` og einum `MSG_PEEK`, og lánar síðan minnstu mögulegu sundlaugarblokk samkvæmt vísbendingunni; þegar vísbendingin stenst ekki er blokkinni skilað í sundlaugina og sofnað á ný.
- Þegar bæði `fs` og `tcp` eru virk heldur `MacDriver::send_file_fd` berum lýsararaðgangi og miðlar innanhúss til sameiginlegs grindarkóða `send_file_range`; `SendFileDriver::send_file_raw` þýðir skráarhöndlun í lýsara og notar sama aðgangspunkt. Staðfesting, framlát rita-merktar og villugreining eru í hio_reactor; þessi crate framkvæmir aðeins eina `sendfile`: eitt skref með allri eftirstandandi magni (`SendFileHost::TRANSFER_MAX` er `u64::MAX`). Darwin skilar við `EAGAIN` eða stöðvun vegna merkis jafnvel fjölda bíta sem þegar voru sendir, og það magn er notað sem framför í þessu skrefi og miðlað til grindarkóðans.
- Núll lengd skilar `Ok(0)` áður en geymsla fer fram: `sendfile` túlkar það sem sendingu til enda skráarinnar. Þegar lengdin er meiri en núll er fjarlægð sem fer yfir hámark `off_t` skilgreind sem `InvalidInput`; bilið er skorið við `off_t::MAX` án þess að yfirferð verði neikvæð fjarlægð. Eftir hvert bið er marklýsari endurgreindur; lokað höndlun skilar `EBADF` áður en kjarninn er kallaður.

### UDP-lotuvinnsla og ECN

`udp` einkennið þarf að vera virkt.

- `MacDriver` útfærir `UdpDriver`, með samstilltri stillingu (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), óhindruðri einpakka- og hópafylkjaskil (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) og óhindruðum fljótleiðum (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Hámark hópafylkis ræðst af getu hópafylkisins. `recvmsg_x` og `sendmsg_x` eru greind einu sinni með `dlsym(RTLD_DEFAULT, ...)` við fyrstu notkun á viðeigandi hlaupsþræði og geymd í þræðisértækri einingu; hópafylkjaaðgangarnir lesa því ekki atómleg gildi. Ef tákn vantar eða skilar `ENOSYS`, `ENOTSUP` eða `EOPNOTSUPP` er farið aftur í `recvmsg` og `sendmsg` fyrir hvern pakka. Ef `HIO_MAC_UDP_NO_MSG_X` er stillt í þróunarútgáfu er afturleiðin neyðisleg; breytan og táknin eru lesin saman einu sinni fyrir hvern hlaupsþráð.
- `udp_send_connected` og `try_send_connected` sleppa áfangaaðgangi á tengdum sokkum til að koma í veg fyrir að XNU hafni tengingunni með `EISCONN` vegna greinilegs áfangaaðgangs; `udp_recv_connected` og `try_recv_connected` sleppa upprunaaðgangi og skila aðeins fjölda bíta, í samræmi við tengdu merkingu kjarnans.
- `MsghdrX` er skilgreint í samræmi við `struct msghdr_x` XNU, og þýðingartíma fullyrðingar festa hverja reitahliðrun opinbers `msghdr`, auk heildarstærðar og jöfnunar, við þá byggingu.
- Móttökuhliðin les umferðarflokk hvers pakka gegnum `IP_RECVTOS` eða `IPV6_RECVTCLASS` og tekur neðstu tvo bitana sem ECN-kóðapunkt; `set_tos_ecn` skrifar í `IP_TOS` og `IPV6_TCLASS` hvort fyrir sig.
- Lotusending tengdra socket-a les fyrst jafningjann með `getpeername` og ber hann saman fyrir hvern pakka; ef hann passar ekki er skilað `EISCONN`, svo `sendmsg_x` hunsar ekki áfangastaðinn þegjandi á hraðslóð tengingarinnar.
- `set_gro` tekur við beiðni en framkvæmir enga samruna, `gso_max_seg` skilar 1; `udp_send_gso` sendir hvern hluta sem sjálfstæðan gagnapakka í lotukallið.

### Unix-lén socket

`uds` einkennið þarf að vera virkt.

- `MacDriver` innleiðir `UdsDriver` og býður `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`.
- Slóðin verður að vera ekki tóm skráarkerfisslóð: óhlutbundin nöfn þar sem fyrsta bætið er NUL eru hafnað, innri NUL og slóðir ásamt lokandi NUL sem komast ekki fyrir í `sun_path` að lengd eru einnig villur; í kóðun er `sun_len` skrifað og lengdin nær yfir vistfangafjölskyldu, slóð og lokandi NUL.
- Þegar `uds_bind` rekst á `EADDRINUSE` tengist það fyrst slóðinni með gagnapakkasond: aðeins úreltar færslur sem enn eru socket-skrár og skila `ECONNREFUSED` eru eytt og reynt aftur, virkir hlustendur, venjulegar skrár, möppur og táknpóstar (symlinks) haldast óbreyttir.

### Seinkað losun höndlana

- Höndlur fyrir skráarstýringu og festingarstýringu eru eytt á meðan þær eru lánaðar af hlaupi; rásin og lýsarinir eru sendir í þræðisértæka seinkunarbiðstöð `hio_slab::DeferQueue` og lokaðir í næstu `submit_wait`. Lýsarinir haldast opnir þar til `EV_DELETE` er lokið, til að koma í veg fyrir að nýjar stýringar sem endurnýta sama lýsara séu eyttar.
- Þegar `MacSignal` er eytt á meðan það er lánað af hlaupi er rásin og kynslóðamerktin sett í þræðisértæka seinkunarbiðstöð; næsta `submit_wait` lýkur rásalosun, `EV_DELETE` og lækkun ármagnsins á ferðastigi. Þegar hlaupið er lokað eru afgangsefni biðstöðvarinnar fyrir þetta hlaup einfaldlega höndluð, þar sem lokunin hefur þegar losað allt samfellingri.
- Þegar tækniboð frelsunaröð er tóm er sleppt við veikri tilvísunarsöfnun og eigandaskoðun, hvíldarhvarf kostar ekki þessa kostnað lengur.
- `MacDirWatch` framkallar aðeins óhreinar atburði á möppustigi (`name` er tómar, engin hópúthlutan), og kallandinn samvirkar við `FsBulkDirDriver` til endurskönnunar; `EVFILT_VNODE` í XNU veitir ekki nöfn undireininga, svo höndlunin vistar ekki slóðir og ber heldur ekki með sér stöðu skjámynda. Þegar aðeins er áskráð `RENAME`, er jafnframt áskráð `NOTE_WRITE` fyrir möppuna; nafnbreyting á einingu innan möppunnar veldur því að ein `RenameTo`-endurskönnunarvísun með tómu nafni er skilað.
- `getfsstat` fyrir festitöfluna og `pathconf` fyrir hvern festipunkt eru öll afhent `MacDriver::fs_pool`; lokuð köll á netfestingu eða ytri volúma í dvíllágu loka ekki viðburðarhringþræðinum.
- Innfestingarfylgja skráir `EVFILT_FS` fyrst í `mount_watch_open`; fyrsta `mount_watch_next` setur aðeins upp grunnviðmið. Í hverri eftirfarandi umferð er `dirty` hreinsað fyrst, síðan tekin ný skjámynd og mismunurinn sameinaður; aðeins ef engar breytingar eru til staðar er biðin sett í bið. Tilkynningar sem berast á meðan skjámyndun stendur vaka næstu umferð strax í stað þess að þær verði gultraðar. Samhliða biðir á sömu höndlun fá skjámyndanúmer í þeirri röð sem þær eru skráðar inn; gömul skjámynd sem endurheimtist eftir uppfærðri skjámynd er hafnað og grunnviðmiðið er ekki fært aftur.
- Biðir á möppum skráa waker eftir biðmerkjum: fyrsta biðin er innfelld, en ef samkeppnisástand verður til er `GenSlab<Waker>` notað tregbundið; við afnám er aðeins eigin skráning fjarlægð, en atburður vakar allar lifandi biðir, og `pending` er samt aðeins tekið af einum biðanda; biðarslotar fyrir innfestingu skrá `WaitSet` eftir biðanda, en samhliða biðir og afnám fjarlægja aðeins eigin skráningu.
- `dir_watch_close` og `mount_watch_close` sannreyna eiganda handlingsins; köll milli `MacDriver` skila `InvalidInput`; höndil sem hefur verið neytt er enn losað af eigandahringnum við eyðingu.

### Skráaraðgerðir og disksundlaug

Það þarf að virkja eiginleikann `fs` eða `watch`; skönnun möppu- og festitöflna hjá `watch` endurnýtir sömu diskasafn.

- `MacFile` býður `raw_fd`, `AsRawFd` og `Debug`. Lýsingar eru geymdar sem `Rc<OwnedFd>`; aðgerðir sem eru í gangi eiga sínar eigin klónir, og eftir að future er afturkallað og handfanginu hent er lokað af síðasta eigandanum.
- `hio_fsblock::FsPool` er vaknað af `MacDriver::fs_pool` við þörf. `submit` skvinnur `FsFuture`, `submit_batch` skvinnur `Vec<FsFuture<R>>` í inngangsrað, úttak er allsamt `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` og `worker_qos` notaðar til athugunar.
- `FsOp` býður `nop`, `callback`, auk óöruggra smiðja `read_at`, `write_at` þar sem kallandinn verður að tryggja að lýsingin og biðminnið haldist lifandi. Ef future er hent snemma er farið stutta leið með hættumerki hringrásarhólfs; yfirgefin hleðsla bíður við hlið hólfsins og kjarnaþráðurinn losar hana þegar tæmingaratburðurinn kemur.
- Milli kjarnaþráðsins og verkþráða eru tvær 256-hólfa hringrásir með einum framleiðanda og einum neytanda, hvor vísirinn tekur eina 128 bæta skyndiminnislínu; áður en verkþræðir sofna og áður en kjarnaþráðurinn bankar á bjölluna er framkvæmd `SeqCst` girðing til að koma í veg fyrir að endurröðun geymslu og hleðslu á ARM64 tapi vakningunni. Verkþræðir grípa panic í aðgerðum og birta lok með villu, svo hringrásarhólf glatist ekki varanlega.
- `MacDriver` frágreinir `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, sjálfgefin `file_drop`, og `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin hefur ekki `O_DIRECT`; `Cap::direct_io` er satt, við opnað er `F_NOCACHE` notað til að loka samnýtri pöflumunatöflu lýsingandi, hafað á vísun skilur opnun; `no_cache` reynir aðeins að loka geymlu. Venjulegt lesa og skrifa fara í vinnuþráði með `pread` og `pwrite`, lengd í einu ekki yfir `i32::MAX`; handfang með `O_APPEND` skiptir yfir í `write` því XNU skilur aftengingarmerkingu á `pwrite`.
- `SyncMode::Data` og `SyncMode::Barrier` í `file_sync` nota `F_BARRIERFSYNC`, `SyncMode::Full` notar `F_FULLFSYNC`; ef bindið styður ekki viðkomandi skipun er fallið aftur á `fsync`. `fs_sync_dir` opnar möppuna með `O_DIRECTORY` og keyrir síðan `F_FULLFSYNC`.
- `file_alloc` hækkar `[off, off + len)` að `io_align` út, síðan `F_PREALLOCATE` og `F_PEOFPOSMODE` til að tryggja upp í markslit, fyrst krefst samfelldar, við mistök eyðir samfelldu og reynir aftur; hækkan sem rennur yfir `i64::MAX` heldur upprunalegu bili til bilskoðunar, upphaflega ógild beiðning skvinnur ógilt inntak, engin vinstul.
- Lýsandi opnað með `F_NOCACHE` fer ekki í gegnum samnýta geymlu; lesa og skrifa puffer og skrárbil áttu að ligga á `io_align` mörkum; pufferhliðin er tryggd af `hio_buf::AlignedBuf`, `file_advise` notar `F_RDAHEAD` til að snúa áfram lesi, `Advise::DontNeed` skvinnur beint.

### Þverbygging fyrir önnur stýrikerfi en macOS

Á vörðum sem ekki eru macOS eru keyrslur, net og skrárahlutir ekki uppbúninn, `platform` hluti er ekki til, crate heldur aðeins tómu rótarhluta. Ytri vinnusvæði getur því lokið fjölplatform uppbúningi og skoðun á Linux, Windows og öðrum umhverfum.

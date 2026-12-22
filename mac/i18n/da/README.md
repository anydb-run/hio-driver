# hio_mac

macOS-bagenden af hio-runtime, implementeret direkte på `kqueue`-grænitsnittets `kevent64`, udbyder topologi- og servicekvalitetsstyring, tværgående trådvågenhed, socket-beredskabs-cache, TCP, UDP, Unix-domænesokker samt en filpool der startes efter behov – alt til single-core-udførelselsloopet.

macOS har ingen `eventfd`, og asynkron indsendelse på sokker er ikke mulig. `hio_mac` bærer loopet på én `kqueue`-deskriptor, og indsendelse, reaping og vågenhed konvergerer alle i samme sti; almindelige filer kan ikke drev af `kqueue` og overlades til en filpooltråd der startes efter behov.

## Kerneegenskaber

- Enhedsbeskrivelse-hændelsesloop: submission, indhøstning og vækkelse deler én `kqueue`; ændringer leveres til kernen i partier på 128 med læsning af `EV_ERROR`-kvitteringer, og hændelsespartiets maks. grænse er ligeledes 128.
- Kantudløst beredskab: Ved første adoption tilpasses `EVFILT_READ` og `EVFILT_WRITE` (med `EV_CLEAR`) i et mellemlager, der som batch indsendes som registreringer til næste `submit_wait`; i steady-state indsendes der yderligere ændringer ikke. Håndteringswrapperen deler motorens `hio_reactor::Sock` og forbinder direkte til `Rc<SockReady>`-single-core-cache; hot-path er ulåst. Efter succesfuld indsendelse skrives `set_registered(true)` direkte ud fra det forbrugte præfiks – uden at dekode `udata` eller slå op i en tabel; parfilterets markør-omkostning er uafhængig af ændringens længde. Det forbrugte præfiks fremskives af `change_head`-markøren, og halen flyttes ikke længere. Når præfikset afbrydes midt i et par, forbliver dette par i afventende tilstand, og kun det forbrugte antal trækkes fra; ved frigivelse af en socket tilstødes kun dennes ændringer som tombstone, og den tilhørende afventende post fjernes – halen komprimeres én gang ved næste indsendelse, uden omindexering af resterende indlæg pr. socket.
- Partitioneret forskudt frigivelse: Når en deskriptor lukkes, mens den er lånt af et loop, grupperes frigørelsesposter efter tilhørende loop og køes; hver runde henter kun sit eget loops gruppe, afventende frigørelsesposter fra andre loops indgår ikke i scannet, og grupper fra forsvundne loops frigøres samlet af den aktuelle tråd før kernelens afslutning.
- Grundside og adaptiv justering: `getattrlistbulk`-batchbufferten afrundes opad efter `hio_buf::page_byte()`; `F_PREALLOCATE`-intervallet afrundes udad efter `hio_buf::io_align()` (grundside på mindst 4 KiB), og 4 KiB anses ikke længere for Apple Silicons sidestørrelse.
- Tværgående trådvækkelse: `MacWake` indeholder et fælles vådt flag og en registreret `EVFILT_USER`; når målløbet kører, ændres kun flaget, og først når målet er i dvale eller om kort tid falder i dvale, anvendes `NOTE_TRIGGER` for at indgå i kernen.
- Servicekvalitetsplacering: `MacTopo` udleder ydelseskerner og effektivitetskerner fra `hw.perflevel*`; ved placering sættes `pthread`-servicekvalitetsklasse, og Mach-cacheaffinitetshint tilføjes; event-loopet får `QOS_CLASS_USER_INTERACTIVE`, blokerende arbejdstråde kan få `QOS_CLASS_UTILITY` via `background_worker_init` – ved kernelens afvisning bevares kun den arvede klasse; diskpoolens worker-klasse udledes af `hio_fsblock` selv.
- Valgfri diskpool: `hio_fsblock::FsPool` startes ved første filoperation; arbejdstråden bor i ydelseskernen med `QOS_CLASS_USER_INITIATED`, hvilket undgår synkron burst med tværgående cluster-vågenhedsforringelse; kerne og arbejdstråd kommunikerer via to 128-byte-justerede single-producer-single-forbruger-ringbuffere, ringslots er begrænset til én cache-line (`FsOp` ≤ 48 byte, `SubJob` og `DoneJob` ≤ 64 byte), inaktive `OpenPath`- og `IovSet`-bokse genbruges via poolen.
- Synkron destruktør: `MacFile` og `MacSock`'s `Drop` frigiver beskrivelsen og tilstandsregistreringen direkte via standard `file_drop` / `sock_drop` i kaldertråden, allokerer ikke opgaver og er ikke afhængig af at løkken kører.
- Ortogonale funktionssnit: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty` og `signal` er hver for sig porteglatet, og de relevante primitiver tilføjes efter behov.

## Funktionsgating

- Standardtomme funktioner: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (inklusive aktivering af `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, delt klarhedstabel i `hio_reactor`
- `tcp` (inklusive aktivering af `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementering af `TcpDriver`, forbindelse etablering med `connectx`, vektoriseret modtagelse og afsendelse samt styret pakkeoptagelse baseret på oplysningerne i `kevent64_s::data`
- `idle` (inklusive aktivering af `tcp`, `hio_posix/idle`, `hio_slab/idle`): `IdlePoll`, en privat engangs-`kqueue`-poller til batchovervågning ved inaktivitet
- `udp` (inklusive aktivering af `net`, `hio_posix/udp`, `hio_reactor/udp`): implementering af `UdpDriver`, batchmodtagelse og -afsendelse, ECN-modtagelse og -afsendelse samt validering af destinationsadresser for tilsluttede sokler
- `uds` (inklusive aktivering af `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (atomar overførsel af flere handles via `SCM_RIGHTS`)
- `fs` (inklusive aktivering af `hio_fsblock`, `hio_posix/fs`): `MacFile`, `FsOp`/`FsPool` i `hio_fsblock`, komplet sæt asynkrone filfunktioner samt `FsExtDriver`, `FsBulkDirDir` (`getattrlistbulk`)
- `watch` (inklusive aktivering af `hio_posix/fs`, `hio_fsblock` og `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/rør) og `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); scanning af kataloger og monteringsstabeller udføres begge på en diskpulje
- `shm` (inklusive aktivering af `hio_posix/shm`): `ShmDriver` og `MacShm` (`shm_open` + `mmap`)
- `proc` (inklusive aktivering af `hio_posix/proc`): `ProcSpawnDriver` (videreførelse via `posix_spawnp` på en whitelist, `Suspend`/`Resume`/`Kill`)
- `tty` (inklusive aktivering af `hio_posix/tty`): `TtyDriver` og `MacRawGuard`
- `signal` (inklusive aktivering af `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` og `MacSignal` (`EVFILT_SIGNAL`)

Når både `fs` og `tcp` er aktiveret samtidig, implementerer `MacDriver` desuden `SendFileHost` og `SendFileDriver`, som sender filintervaller til sokler via Darwins `sendfile`.

## Filstruktur

- `src/lib.rs`: modulorganisation, funktionsgating og offentlig export på crate-roden.
- `src/tune.rs`: Platform-uafhængig ren udledning: servicekvalitetsklasse-mapping, ventetid-timeout afrundet til tick, `io_align`-intervallafrunding og udledningsfallback; kan unit-testes på ikke-Darwin-værter.
- `src/topo.rs`: `MacTopo` topologiudledning og servicekvalitetsplacering, base side og lavt strøms foråring, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: fælles vådt flag og `EVFILT_USER`-vækkelse implementeret i `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` og `kevent64`-begivenhedssløjfen samt delte klarhedstilstand `ReactorInner`; midlertidige lister eliminerer flytning af sokler én ad gangen ved hjælp af `change_head`-markør og gravestensmarkører, `compact_dead_change` komprimerer samlet ved næste indsendelse, frigivelse og skriveinteresseændringer registreres i `hio_slab::DeferQueue`, og `hio_posix::aux` genbruges til hjælpeoprydning og -registrering.
- `src/watch.rs`: implementering af `WatchDriver` til overvågning af kataloger, processers afslutning og rå deskriptorer; pladstabellen genbruger `hio_slab::GenSlab`, overvågningstokens reserverer det øverste bit som watch-markør, og lukkede handles sendes til forsinkelseskøen `DeferQueue`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`-implementering, samt `NetDriver` / `NetStdDriver`-videregivelse til delte motor.
- `src/tcp.rs`: viderestyring i `TcpDriver`, forbindelse etablering med `connectx`, implementering af `SendFileHost` (én `sendfile`, øvre grænse `u64::MAX`) samt `writev`-spredt afsendelse i `StreamVecHost`.
- `src/udp.rs`: `UdpDriver`-videregivelse og `UdpBatchHost`s `recvmsg_x`/`sendmsg_x`-batchbehandling samt per-pakke-fallback.
- `src/uds.rs`: `UdsDriver`-videregivelse; Unix-domæne-adresser, binding og genanvendelse af forældede stier ydes af den delte motor og `hio_posix::uds`.
- `src/fs.rs`: Opaque `MacFile`-håndteringer, `FsBlockHost`-binding, `FsDriver` og `SendFileDriver`-videregivelse; `file_alloc` afrunder intervallet efter `io_align` før overdragelse til diskpoolen, diskpool og generelle filoperationer kommer fra `hio_fsblock`, POSIX fil-hjælp kommer fra `hio_posix`.
- `src/fs_bulk.rs`: `FsBulkDirDriver`s `getattrlistbulk`-batchscanning og volumeninformation; batchbuffer afrundes op til base side.
- `src/fs_ext.rs`: spredt læsning og skrivning, områdelåse, links og tidsstempler i `FsExtDriver`.
- `src/net_ext.rs`: sokkeloptimering, ikke-forbrugende kig og spredte datagrammer i `NetExtDriver`.
- `src/uds_pass.rs`: overførsel af flere handles via `SCM_RIGHTS` samt `MAX_PASS_FD`.
- `src/mount.rs`: øjebliksbilleder af monteringsstabeller med `EVFILT_FS` + `getfsstat` samt sammenføjning af forskelle (genbrug af `hio_trait::diff_mount_li`; ændringer i både tilbageværende og samlet kapacitet medregnes ikke som genmontering); pladshuller genbruges via `hio_slab::GenSlab`, og blokstørrelse, samlet kapacitet samt ledig kapacitet hentes direkte fra `statfs`; filtre registreres før det første øjebliksbillede, og både øjebliksbilleder og `pathconf` udføres på en diskpulje.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` og `tcp.rs` dækker stavede commits, beredskabstabeller, platformsdetektion, signalkvittering samt målfortolkning af forsinket frigivelse og lukning af handles; integrationsprøvninger som `tests/net_ready.rs` ligger i rodkataloget `tests/`.
- `examples/wake_cancel.rs`: demo for tværgående trådvækkelse, aux-drain, stillet submission og idle-genopretning.

## Brug og grænseflader

Følgende komplette, kørbare eksempel svarer til [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Tværgående trådvågenhed, aux-drain og tilpasset indsendelse på ét enkelt macOS event-loop.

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

  /// Tid, som demoen tillader afsenderen at køre.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Interval mellem to vågenheder fra afsenderen.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Kort ventegrænse for afslutning af demoen.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Antal poster, producenteren skubber pr. vågenhed.
  const ITEM_CNT: usize = 3;

  /// Loopet dræner aux-kilder før og efter hver vent.
  struct DrainHook {
    /// Antal poster, producenteren har skubbet, men loopet endnu ikke har frigivet.
    pending: Arc<AtomicUsize>,
    /// Antal poster, dette hook har frigivet i loopets levetid.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Kører demoen.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS kan ikke fikse tråd-id, så ved placering bedes der om den valgte kernels servicekvalitetsklasse,
    // med Mach-cacheaffinitetshint vedlagt.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Loopet holder kun svage referencer; kilden styrer sin egen levetid.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Almindelige OS-tråde holder ikke loopet, så de øger kun vågenhedsantallet,
    // og skubber arbejde til aux-drain.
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
    // Vågenheder, der når frem før loopet resetter til inaktiv, gør blot næste runde til en
    // ikke-blokerende scan uden kernet events, så afsenderen våger vedvarende, indtil en vågenheds-event reapes.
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

    // Grundlæggende byggeri tilpasser ingen kernet-ændringer, så flush indsender intet.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Bunden vent returneres ved tidsudløb, selv ved manglende fuldførelse.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Inaktiv reclamation frigiver buffere tilbage fra drænet burst.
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

### Grundlæggende driver og tværgående trådvækkelse

- `MacPlatform` implementerer `Platform`, `probe_topo` returnerer `MacTopo`, `new_driver` opretter en til den aktuelle tråd bundne `Rc<MacDriver>` og et tværgående tråde-gennemførbart `MacWake`, og forsøger at sætte den aktuelle tråd til `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` er ækvivalent og brugbart; `new_with_tick` modtager ventetid-tick direkte.
- `MacDriver` implementerer `IoDriver` og udbyder `flush_submit`, `submit_wait`, `reclaim_idle` og `local_wake`. `submit_wait(None)` venter på fuldførelse, vågenhed eller signal; `Some(d)` begrænser ventetiden; med installeret tick rundes ikke-null-vente op til tick, uden tick eller null-vente bevarer oprindelig tid, timeout over `i32::MAX` sekunder afklares.
- `MacDriver` har desuden `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` og `register_aux_drain`. Med `net` aktiveret udbydes `ready_live_cnt` og `ready_seg_cnt`; med `fs` aktiveret udbydes `fs_pool_started` og `fs_pool`.
- `AuxDrain::drain` returnerer antallet af indlæg behandlet i runden. `submit_wait` dræner registrerede kilder én gang før dvale og igen efter returnering, så indlæg fra kerne-tråden behøver ikke at vente på en timer, mens indlæg fra andre tråde ankommer sammen med vækkelsen.
- `MacWake` implementerer `RemoteWake`, og `wake` kan kaldes fra vilken tråd. Når handtaget er lukket, bliver kaldet en no-op; når målløbet kører, sættes kun det fælles flag, og `EVFILT_USER` udløses kun når målet er i idle-tilstand.

### Topologiopdagelse og ur

- `MacTopo` implementerer `Topology`, læser `hw.nperflevels` samt `hw.perflevel{level}.logicalcpu` og `hw.perflevel{level}.physicalcpu`, mærker niveau nul som ydeevnekern og de øvrige som effektivitetskern; mangler træet, bruges `hw.logicalcpu`, `hw.ncpu` og `hw.physicalcpu` som fallback.
- `pin_current` sætter `QOS_CLASS_USER_INTERACTIVE` eller `QOS_CLASS_UTILITY` baseret på kerne-type og skriver cache-affinitetsmærker via `thread_affinity_policy`; `pin_verify` læser affinitetspolitikken tilbage, og når kernen ikke understøtter forespørgsel, bruges i stedet trådens kvalitetstjenestehint.
- `probe_page_byte` læser `hw.pagesize` med forrang, falder tilbage til `hio_buf::page_byte()` ved fejl, og yderligere tilbage til 4 KiB; `probe_low_power` læser kun `HIO_LOW_POWER` – fraværelse eller `0` giver `false`, og det åbnes ikke forkert busy-polling ved foråringsskele.
- `profile_env` kombinerer base side, lavt strøm og forudindstilling til `ProfileEnv`; macOS har ingen NUMA og ingen cgroup, begge forbliver deaktiveret.
- `background_worker_init` kan direkte gives til `hio_exec::BlockingCfg::with_worker_init`; `MacDriver` sætter den aktuelle tråd til interaktiv klasse ved oprettelse via samme primitive. Begge bruger `pthread_set_qos_class_np` til at sætte den aktuelle tråd – ved fejl bevares kun den arvede klasse.
- `MacClock` implementerer `Clock`; både `now_ns` og `mono_now_ns` læser `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Uret leveres af commpage, sampling foregår uden systemkald, og ur forbliver monoton gennem processens levetid.
- `platform`-modulen eksisterer kun i macOS-builds; `IS_NATIVE` er altid sand.

### Hverv-adapterede gear

- Side-størrelse fastsættes af `hw.pagesize`, `io_align` tager `max(4 KiB, page_byte)`; Apple Silicons 16 KiB sider begrænser dermed både direct I/O-buffer og præalocerede intervaller.
- Event-loopet bevarer som standard kaldpartnerens præcise ventetid; med ikke-null tick via `new_with_tick` rundes bunden timeout op til tick, null-timeout foretager kun én ikke-blokerende scan.
- P/E-kerner afgøres af `hw.perflevel*`; ved fraværelse falder alle tilbage til ydelseskerner; event-loopet får interaktiv klasse, blokerende tråde kan installere util-klasse – indstilling kan sikkert fejle i kørende, og tråde med allerede fastgjorte kerner bevarer deres kernel-klasse.
- Lavt strøm erklæres af starteren via `HIO_LOW_POWER` (ikke-tom og ikke `0` = aktiveret); ved aktivering tvinger runtime `Interrupt` og slår NAPI fra – macOS-bagenden gætter ikke selv på batteristatus.

### Generelle socketer og buffere

Kræver at `net`-funktionen er aktiveret.

- `UnboundSock` kapsler en beskrivelse der endnu ikke er tildelt et loop, implementerer `AsRawFd` og `AsFd`; protokollefamilie og type kan tjekkes via `domain` og `sock_type`, og kan flyttes værbaseret mellem kerner.
- `MacSock` er en socket, der er adopteret af loopet, og tilbyder `raw_fd`, `domain`, `sock_type` og `AsRawFd`. Typen kan ikke overføres tværgående tråde; ved destruktionsdrift returneres beredskabsslotet.
- `MacBufPool` og `MacManagedBuf` er henholdsvis typealiaser for `hio_buf::ManagedBufPool` og `ManagedBuf` og deler samme implementering med de øvrige backends. Puljen udbyder `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` og `mapped_byte_cnt`; bufferten udbyder `len`, `cap`, `is_empty`, `class` og `as_slice` og implementerer `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` og `SetLen`.
- `MacDriver` implementerer `NetDriver` og udbyder `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` samt standard `sock_drop`. Nye deskriptorer sættes konsekvent til ikke-blokerende, `FD_CLOEXEC` og `SO_NOSIGPIPE`, og adressegenbrug, `TCP_NODELAY`, sende- og modtagebuffere samt `IPV6_V6ONLY` anvendes efter `SockCfg`. Derudover findes `suspend_sock` og `resume_sock`: ved inaktiv docking fjernes kun filteret fra hovedløkken, mens håndtaget og klarhedssloten bevares; ved docking-opløsning genknyttes forbindelsen på stedet uden ny optagelse eller tildeling af klarhedstilstand.
- Adresskodering skriver til `sin_len` eller `sin6_len`; ved dekodering valideres først at længden dækker adressfamilie og tilsvarende variant, før felterne læses.

### TCP-overførsel og filsend

- Når `tcp`-funktionen er aktiveret, implementerer `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- `tcp_connect_with` kalder `connectx` for at sende den første pakke sammen med SYN; når kernen afviser, bobles fejlen direkte op uden at en almindelig `connect`-genforsøg overskriver den oprindelige årsag. Når den asynkron forbindelsesoprettelse er færdig, skelnes der mellem succes og afvisning via `SO_ERROR`.
- Vektorbaseret send/modtag bruger `readv` og `writev`; op til 16 `iovec` placeres på stakken, derover flyttes de til heap og begrænses af `IOV_MAX`. `tcp_send_zc` har ingen zero-copy-pas på Darwin og opfører sig som `tcp_send`.
- `tcp_recv_managed` læser bytehintet fra beredskabshændelsen; efterverificerer ved behov med `FIONREAD` og én `MSG_PEEK`, og låner derefter en poolblok af minimal størrelse ifølge hintet. Når hintet fejler, returneres poolblokken og der falder igen i dvale.
- Når både `fs` og `tcp` er aktiveret, bevarer `MacDriver::send_file_fd` en rå deskriptorindgang og videresender internt til den delte grundfunktion `send_file_range`; `SendFileDriver::send_file_raw` fortolker filhåndtaget som en deskriptor og benytter derefter samme indgang. Validering, skrivbar-positionstilbagetrækning og fejlklassificering foretages i hio_reactor; denne crate udfører kun én `sendfile`: den resterende mængde sendes i ét kald (`SendFileHost::TRANSFER_MAX` er `u64::MAX`), og Darwin skriver også de allerede fremskredne bytes tilbage ved `EAGAIN` eller signalafbrydning; dette tal overgives til grundfunktionen som fremskridt for trinnet.
- Nul længde returnerer `Ok(0)` før afkortning: `sendfile` ville fortolke det som afsendelse til filens slutning. Når længden er større end nul, rapporteres `InvalidInput`, hvis offset overstiger `off_t`-grænsen; intervallet afkortes ved `off_t::MAX` uden omslyngning til negativt offset; efter hver venteperiode fortolkes måldeskriptoren på ny, og allerede lukkede håndtag returnerer `EBADF` før kernen kaldes.

### UDP-partibehandling og ECN

Kræver at `udp`-funktionen er aktiveret.

- `MacDriver` implementerer `UdpDriver` med synkron konfiguration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynkron enkelt- og batchpakke send/modtag (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) samt ikke-blokerende hurtigstier (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Den øvre grænse pr. batch bestemmes af batchkapaciteten. `recvmsg_x` og `sendmsg_x` opslås én gang via `dlsym(RTLD_DEFAULT, ...)` ved første brug i den tilhørende loop-tråd og cachelagres i en trådlokal celle, så batchindgange ikke læser atomære værdier; når symbolet mangler eller der returneres `ENOSYS`, `ENOTSUP` eller `EOPNOTSUPP`, nedgraderes det pr. pakke til `recvmsg` og `sendmsg`. En fejlfindingskonfiguration med `HIO_MAC_UDP_NO_MSG_X` kan tvinge nedgraderingsstien; variabel og symbol læses sammen én gang pr. loop-tråd.
- `udp_send_connected` og `try_send_connected` udelader destinationsadressen på allerede oprettede sokler for at undgå, at XNU afviser en eksplicit adresse med `EISCONN`; `udp_recv_connected` og `try_recv_connected` udelader kildeadressen og returnerer kun antallet af bytes, i overensstemmelse med kernens semantik for oprettede sokler.
- `MsghdrX` erklæres i henhold til XNUs `struct msghdr_x`; compile-time-assertioner fastlåser hver felt-offset i den offentlige `msghdr` samt det samlede størrelse og alignment på strukturen.
- Modtageren læser per-pakke trafikklasse via `IP_RECVTOS` eller `IPV6_RECVTCLASS`, og de to laveste bits udgør ECN-kodepunkt; `set_tos_ecn` skriver henholdsvis til `IP_TOS` og `IPV6_TCLASS`.
- Partibaseret send på tilsluttede socketer læser først modparten via `getpeername` og sammenligner pakkevis; ved uoverensstemmelse rapporteres `EISCONN` for at undgå at `sendmsg_x` stilhedt ignorerer destinationsadressen på den tilsluttede hurtigsti.
- `set_gro` accepterer forespørgslen, men udfører ikke samling; `gso_max_seg` returnerer 1; `udp_send_gso` overleverer hvert segment som uafhængigt datagram til partikaldet.

### Unix-domænesocketer

Kræver at `uds`-funktionen er aktiveret.

- `MacDriver` implementerer `UdsDriver` og tilbyder `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`.
- Stien skal være en ikke-tom filsystemsti: abstrakte navne med NUL som første byte afvises; interne NUL'er samt stier hvor stien plus afsluttende NUL ikke passer i `sun_path`'s længde giver også fejl. Ved kodering skrives `sun_len`, hvor længden dækker adressfamilie, sti og afsluttende NUL.
- `uds_bind` ved `EADDRINUSE` forsøger først en datagram-probe-forbindelse til stien: kun forældede indlægs der stadig er socket-filer og returnerer `ECONNREFUSED` slettes og forsøges igen; aktive lyttere, almindelige filer, kataloger og symbolske links forbliver uændrede.

### Forsinket frigivelse af håndtag

- Når håndtag for katalogovervågning og monteringsovervågning destrueres, mens løkkestanden er lånt, overdrages slottet og deskriptoren til den trådlokale `hio_slab::DeferQueue`-forsinkede kø og lukkes ved næste `submit_wait`-runde; deskriptoren holdes åben, indtil `EV_DELETE` er afsluttet, så en ny overvågning, der genbruger samme deskriptorsymbol, ikke slettes.
- Når `MacSignal` destrueres, mens løkkestanden er lånt, skubbes slottet og generationsmarkøren ind i den trådlokale forsinkede kø, og næste `submit_wait`-runde afslutter slotfrigivelse, `EV_DELETE` og reducering af procesniveauets arm-tæller; når løkken lukkes, kasseres eventuelle resterende køposter i denne løkke direkte, da nedlukningen allerede har frigivet dem samlet.
- Ved tom socket-friholdskø hoppes svagreferencenedsætning og ejersammenligning – inaktive runde bærer ikke længere disse omkostninger.
- `MacDirWatch` udløser kun snavshændelser på katalogniveau (`name` er tomt, nul heap-allokeringer), og kaldende kode samarbejder med `FsBulkDirDriver` om at genskanne; XNU's `EVFILT_VNODE` angiver ikke underfilnavne, så handle gemmer derfor ikke stier og medbringer heller ikke snapshotstatus. Ved kun at abonnere på `RENAME` abonnerer man samtidig på `NOTE_WRITE` for kataloget, og omdøbning af poster i kataloget udløser dermed en genindlæsningsbesked `RenameTo` med tomt navn.
- `getfsstat` for monteringstabellen og `pathconf` for hvert monteringspunkt overlades helt til `MacDriver::fs_pool`; blokerende kald på netværksmonteringer eller eksterne voluminer i dvale blokerer ikke hændelsesløkkens tråd.
- Monteringslytteren registrerer først `EVFILT_FS` i `mount_watch_open`; den første `mount_watch_next` etablerer kun baselinen. Derefter ryddes `dirty` i hver cyklus, hvorefter et nyt snapshot tages og differenser slås sammen; kun ved ingen ændringer sættes ventningen i dvale. Notifikationer, der ankommer under et snapshot, vækker næste cyklus straks i stedet for at blive slugt. Samtidige ventninger på samme handle nummereres efter snapshotnumre i indsendelsesrækkefølge; gamle snapshots, der gendannes efter et nyere snapshot, kasseres, så baselinen rykker ikke tilbage.
- Katalogventninger registrerer en waker via ventningsmarkør: den første ventning sker inline, og først ved konkurrence bruges `GenSlab<Waker>` inert. Annullering fjerner kun den egen registrering; en hændelse vækker alle aktive ventninger, mens `pending` fortsat kun hentes af én venter. Monteringsventningspladser registrerer `WaitSet` efter venter; samtidige ventninger og annulleringer fjerner kun den egen registrering.
- `dir_watch_close` og `mount_watch_close` verificerer håndtagets ejerskab; kald på tværs af `MacDriver` returnerer `InvalidInput`; et forbrugt håndtag frigives stadig af sin ejers løkke ved destruktion.

### Filoperationer og diskpool

Funktionen `fs` eller `watch` skal aktiveres; `watch`'s katalog- og monteringstabelsscanning genbruger den samme diskpulje.

- `MacFile` tilbyder `raw_fd`, `AsRawFd` og `Debug`. Beskrivelsen opbevares som `Rc<OwnedFd>`; in-flight-operations holder deres egen klon, og selv efter at future er annulleret og handtaget er smidt ud, lukkes den af den sidste ejer.
- `hio_fsblock::FsPool` startes efter behov via `MacDriver::fs_pool`. `submit` returnerer `FsFuture`, `submit_batch` returnerer `Vec<FsFuture<R>>` i inputrækkefølge, alle output er `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` og `worker_qos` bruges til observation.
- `FsOp` tilbyder `nop`, `callback` samt usikre konstruktører `read_at` og `write_at` der forudsætter at kaller sikrer at beskrivelse og buffer overlever. Når future smides for tidligt, kortsluttes via ringens slot-aflysningflag; forladte laster parkeres ved siden af slotet og frigives af kerne-tråden ved dræning af fuldførelses-hændelser.
- Mellem kerne- og arbejds-tråden er der to 256-slot single-producer-single-forbruger-ringe, hvor hver indeks bruger én 128-byte cache-linje; arbejds-tråden udfører en `SeqCst`-barriere før dvale og kerne-tråden før dørknald, for at undgå at ARM64-reakkuration af store/load medfører mistet vækkelse. Arbejds-tråden fanger operation-panics og udsender fejlfuldførelse for at undgå permanent tab af ringslot.
- `MacDriver` implementerer `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin har ingen `O_DIRECT`, `Cap::direct_io` er sand; ved åbning slås deskriptorens unified buffer-cache fra med `F_NOCACHE` – afvisning af dette hint gør åbningens fejl; `no_cache` slår cache fra med bedste bestræbelse. Almindelige læs/skriv overlades til arbejdstråd via `pread` og `pwrite` henholdsvis, enkeltlængde maks `i32::MAX`; håndteringer med `O_APPEND` bruger `write` i stedet, da XNU kasserer append-semantik på `pwrite`.
- `file_sync`'s `SyncMode::Data` og `SyncMode::Barrier` bruger `F_BARRIERFSYNC`, `SyncMode::Full` bruger `F_FULLFSYNC`; når volumet ikke understøtter kommandoen, faldes tilbage til `fsync`. `fs_sync_dir` åbner katalog med `O_DIRECTORY` og udfører derefter `F_FULLFSYNC`.
- `file_alloc` afrunder `[off, off + len)` udad efter `io_align` først, reserverer så til målslutning med `F_PREALLOCATE` og `F_PEOFPOSMODE` – først med kontinuitet, og uden kontinuitet ved fejl; ved afrunding over `i64::MAX` bevares det oprindelige interval til intervaltjek, oprindeligt ud for intervallet giver ugyldig input – ingen overflow.
- Deskriptorer åbnet via `F_NOCACHE` går ikke gennem unified cache; læs/skriv-buffer og filintervaller bør ligge på `io_align`-grænser; buffer-siden garanteres af `hio_buf::AlignedBuf`, `file_advise` bruger `F_RDAHEAD` til sekventiel præ-læsning, mens `Advise::DontNeed` returneres direkte.

### Ikke-macOS cross-build

På ikke-macOS-mål kompileres driver-, net- og filmoduler ikke, `platform`-modulet eksisterer ikke, crate'en bevarer kun et tomt rod-modulet. Overliggende workspace kan dermed fuldføre cross-platform kompilation og check på Linux, Windows m.fl.

# hio_mac

De macOS-backend van de hio-runtime, rechtstreeks gebaseerd op de `kevent64`-interface van `kqueue`, voorziet de single-core-uitvoerloop van topologie- en QoS-beheer, cross-thread-ontwaking, socket-ready-caching, TCP, UDP, Unix-domainsockets en een op aanvraag gestart bestandspool.

macOS heeft geen `eventfd` en kan geen asynchrone submit voor sockets initiëren. `hio_mac` draagt de loop via een `kqueue`-descriptor; submit, harvest en ontwaking convergeren allemaal naar hetzelfde pad; reguliere bestanden kunnen niet door `kqueue` worden gedreven en worden overgelaten aan de op aanvraag gestarte bestandspool-thread.

## Kerneigenschappen

- Enkele-descriptor eventcyclus: submit, oogsten en wake-up delen één `kqueue`; wijzigingen worden in batches van 128 aan de kernel doorgegeven en `EV_ERROR`-bevestigingen worden gelezen, de maximale batchgrootte voor events is eveneens 128.
- Edge-triggered readiness: bij eerste adoptie worden `EVFILT_READ` en `EVFILT_WRITE` (`EV_CLEAR`) getempd en in bulk geregistreerd via de volgende `submit_wait`; in steady-state worden geen wijzigingen meer gesubmit. De handle-wrapper deelt `hio_reactor::Sock` van de engine en is rechtstreeks gekoppeld aan de `Rc<SockReady>` single-core cache; de hot path is lock-vrij. Na een succesvolle submit wordt op basis van het geconsumeerde prefix direct `set_registered(true)` geschreven, zonder `udata` te decoderen of een tabelopslag te raadplegen; de markeeroverhead van gepaarde filters is onafhankelijk van de wijzigingslengte. Het geconsumeerde prefix wordt voortgezet door de `change_head`-cursor; de staart wordt niet meer verplaatst. Als het prefix halverwege een paar wordt afgekapt, blijft dat paar pending en wordt alleen het geconsumeerde aantal afgetrokken; bij het vrijgeven van een socket wordt alleen een tombstone geplaatst op diens wijzigingen en het bijbehorende pending-item verwijderd; de staart wordt in één keer gecomprimeerd bij de volgende submit, in plaats van voor elke socket de overige indices opnieuw te ordenen.
- Gepartitioneerde vertraagde vrijgave: wanneer een descriptor wordt gesloten door een gelende loop, worden vrijgave-items gegroepeerd per bijbehorende loop in een wachtrij geplaatst; elke ronde neemt alleen de eigen groep op, pending items van andere loops worden niet meegescand, en de groepen van verdwenen loops worden door de huidige thread uniform vrijgegeven nadat de kernel is afgerond.
- Basispagina en adaptieve uitlijning: de batchbuffer van `getattrlistbulk` wordt naar boven afgerond volgens `hio_buf::page_byte()`; het bereik van `F_PREALLOCATE` wordt naar buiten afgerond volgens `hio_buf::io_align()` (een basispagina van niet minder dan 4 KiB); 4 KiB wordt niet langer beschouwd als de paginagrootte van Apple Silicon.
- Cross-thread wake-up: `MacWake` houdt een gedeelde wake-up-vlag en een geregistreerde `EVFILT_USER`; terwijl de doellycus actief is wordt alleen de vlag gewijzigd, pas wanneer de doellycus slaapt of op het punt staat te slapen, wordt via `NOTE_TRIGGER` naar de kernel gestuurd.
- QoS-placing: `MacTopo` parseert prestatiekerns en efficiëntiekerns uit `hw.perflevel*`; bij placing wordt de `pthread`-QoS-klasse ingesteld en een Mach-cache-affiniteitshint toegevoegd; de eventloop gebruikt `QOS_CLASS_USER_INTERACTIVE`, blokkerende werkthreads kunnen via `background_worker_init` `QOS_CLASS_UTILITY` krijgen; bij kernel-weigering blijft alleen de geërfde klasse behouden; de worker-klasse van de diskpool wordt door `hio_fsblock` zelf gedetecteerd.
- Optionele diskpool: `hio_fsblock::FsPool` wordt gestart bij de eerste bestandoperatie; de werkthread resideert op prestatiekerns met `QOS_CLASS_USER_INITIATED` en vermijdt de cross-cluster ontwakingslatente van synchrone uitbarstingen; de core en de werkthread communiceren via twee 128-byte-gealigneerde single-producer-single-consumer-ringen; ringslots zijn beperkt tot één cache-lijn (`FsOp` ≤ 48 bytes, `SubJob` en `DoneJob` ≤ 64 bytes); idle `OpenPath`- en `IovSet`-boxen worden teruggegeven naar de pool voor hergebruik.
- Synchronische destructie: de `Drop` van `MacFile` en `MacSock` maakt via de standaard `file_drop` / `sock_drop` op het aanroepende thread de descriptors en readiness-registraties direct vrij; er wordt geen taak toegewezen en er is geen afhankelijkheid van een draaiende lus.
- Orthogonale feature-slices: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty` en `signal` worden elk afzonderlijk via feature-gates aangestuurd, waarbij de bijbehorende primitieven naar behoefte worden geïntroduceerd.

## Feature-gates

- Standaard lege features: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (inclusief inschakeling van `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, gedeelde gereedheidstabel van `hio_reactor`
- `tcp` (inclusief inschakeling van `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementatie van `TcpDriver`, verbinding opzetten via `connectx`, vectorgewijs verzenden en ontvangen, beheerde pakketontvangst op basis van de hint in `kevent64_s::data`
- `idle` (inclusief inschakeling van `tcp`, `hio_posix/idle`, `hio_slab/idle`): `IdlePoll`, een private eenmalige `kqueue`-poller voor gebruik bij idle-batchmonitoring
- `udp` (inclusief inschakeling van `net`, `hio_posix/udp`, `hio_reactor/udp`): implementatie van `UdpDriver`, batchgewijs verzenden en ontvangen, ECN-verzending en -ontvangst, validatie van de bestemming van verbonden sockets
- `uds` (inclusief inschakeling van `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (atomaire overdracht van meerdere handles via `SCM_RIGHTS`)
- `fs` (inclusief inschakeling van `hio_fsblock`, `hio_posix/fs`): `MacFile`, `FsOp`/`FsPool` van `hio_fsblock`, een volledige set asynchrone bestandsoperaties en `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (inclusief inschakeling van `hio_posix/fs`, `hio_fsblock` en `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipes) en `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); scans van directories en de mounttabel worden op de disk pool uitgevoerd
- `shm` (inclusief inschakeling van `hio_posix/shm`): `ShmDriver` en `MacShm` (`shm_open` + `mmap`)
- `proc` (inclusief inschakeling van `hio_posix/proc`): `ProcSpawnDriver` (overerving van de whitelist via `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (inclusief inschakeling van `hio_posix/tty`): `TtyDriver` en `MacRawGuard`
- `signal` (inclusief inschakeling van `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` en `MacSignal` (`EVFILT_SIGNAL`)

Wanneer `fs` en `tcp` tegelijk zijn ingeschakeld, implementeert `MacDriver` bovendien `SendFileHost` en `SendFileDriver`, en stuurt het via Darwin `sendfile` bestandsbereiken naar sockets.

## Bestandslay-out

- `src/lib.rs`: moduleorganisatie, feature-gates en openbare exporten op crate-wortelniveau.
- `src/tune.rs`: platform-onafhankelijke zuivere afleiding: QoS-klasse-mapping, afwacht-timeout afgerond naar tikmarkering, `io_align`-intervalafronding en detectie-fallback; kan eenheden getest worden op een niet-Darwin-host.
- `src/topo.rs`: `MacTopo` topologie-ontleding en QoS-placing, basale pagina- en low-power-detectie, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: gedeelde wake-up-vlag en de `EVFILT_USER`-wake-up-implementatie `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` en de `kevent64`-eventloop, gedeelde gereedheidsstatus `ReactorInner`; de tijdelijke lijst gebruikt de `change_head`-cursor en tombstonemarkeringen om het verplaatsen per socket te elimineren, `compact_dead_change` comprimeert in één keer bij de volgende commit, vrijgave en wijzigingen aan schrijfinteresse gaan naar `hio_slab::DeferQueue`, en het auxiliair leegmaken van registraties en hergebruik daarvan maakt gebruik van `hio_posix::aux`.
- `src/watch.rs`: implementatie van `WatchDriver` voor het monitoren van directories, procesbeëindiging en onbewerkte descriptors; de slotentabel hergebruikt `hio_slab::GenSlab`, het monitoringtoken behoudt de watch-markering in de hoge bits, en gesloten handles gaan naar de uitgestelde wachtrij `DeferQueue`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`-implementatie, en forward van `NetDriver` / `NetStdDriver` naar de gedeelde engine.
- `src/tcp.rs`: doorsturen via `TcpDriver`, verbinding opzetten via `connectx`, implementatie van `SendFileHost` (één `sendfile`, limiet `u64::MAX`) en `writev`-scatterverzending van `StreamVecHost`.
- `src/udp.rs`: `UdpDriver`-forward en `recvmsg_x`/`sendmsg_x`-batchverwerking van `UdpBatchHost` met per-pakket-fallback.
- `src/uds.rs`: `UdsDriver`-forward; Unix-domain-adressen, binding en herstel van verouderde paden worden geleverd door de gedeelde engine en `hio_posix::uds`.
- `src/fs.rs`: niet-transparante `MacFile`-handle, `FsBlockHost`-binding, `FsDriver` en `SendFileDriver`-forward; `file_alloc` rondt intervallen af op `io_align` voordat ze naar de diskpool gaan; diskpool en generieke bestandoperaties komen van `hio_fsblock`, POSIX-bestandshulpmiddelen van `hio_posix`.
- `src/fs_bulk.rs`: `getattrlistbulk`-bulkscan en volume-infolees van `FsBulkDirDriver`; de bulkbuffer wordt naar boven afgerond op de basale pagina.
- `src/fs_ext.rs`: verspreide lees- en schrijfoperaties, bereiksloten, links en tijdstempels van `FsExtDriver`.
- `src/net_ext.rs`: socketafstemming, niet-consumptieve peeking en verspreide datagrammen van `NetExtDriver`.
- `src/uds_pass.rs`: overdracht van meerdere handles via `SCM_RIGHTS` en `MAX_PASS_FD`.
- `src/mount.rs`: snapshots van de mounttabel en samenvoegen van verschillen via `EVFILT_FS` + `getfsstat` (hergebruik van `hio_trait::diff_mount_li`; veranderingen in resterende en totale capaciteit worden niet als hermount geteld); handleslots hergebruiken `hio_slab::GenSlab`, blokgrootte, totale capaciteit en beschikbare capaciteit komen rechtstreeks uit `statfs`; filters worden geregistreerd vóór de eerste snapshot, en zowel snapshots als `pathconf` worden op de disk pool uitgevoerd.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` en `tcp.rs` dekken de doelanalyse voor tijdelijk opslaan van commits, de gereedheidstabel, platformdetectie, signaalbevestiging, vertraagde vrijgave en het sluiten van handles; integratietests zoals `tests/net_ready.rs` bevinden zich in de rootmap `tests/`.
- `examples/wake_cancel.rs`: demo van cross-thread wake-up, aux-drain, opgestelde submit en idle-herwinning.

## Gebruik en interfaces

Het volgende volledige, uitvoerbare voorbeeld komt overeen met [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Cross-thread-ontwaking, auxiliary-drain en getempde submit op een enkele macOS-eventloop.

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

  /// Tijd die de sender in de demo mag draaien.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Interval tussen twee ontwakingen van de sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Kort wachtime maximum om de demo te beëindigen.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Aantal items dat de producer bij elke ontwaking instoot.
  const ITEM_CNT: usize = 3;

  /// Auxiliaire bronnen die de loop voor en na elke wacht actie dreineert.
  struct DrainHook {
    /// Aantal items dat de producer heeft ingestoort maar de loop nog niet heeft vrijgegeven.
    pending: Arc<AtomicUsize>,
    /// Aantal items dat deze hook vrijgeeft binnen de levensduur van de loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Voer de demo uit.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS kan een thread-id niet vastleggen; bij placing wordt i.p.v. de QoS-klasse van de gekozen core aangevraagd,
    // en er een Mach-cache-affiniteitshint aan toegevoegd.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // De loop houdt alleen zwakke referenties; de bron beheert zelf haar levensduur.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Normale OS-threads houden de loop niet vast, dus ze verhogen alleen de ontwakkingsteller,
    // en stoten werk voor de auxiliary-drain in.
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
    // Ontwakingen die arriveren voordat de loop naar idle reset, laten de volgende ronde
    // alleen een non-blocking scan zonder kernel-events zijn, dus de sender blijft ontwaken totdat daadwerkelijk een ontwakkingsevent wordt geëste.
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

    // Een basisbuild temp geen kernel-wijzigingen, dus de flush levert niets op.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Een gebonden wacht keert terug na tijdverloop, ook indien niet compleet.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle-opruiming vrijgeeft buffers die achterbleven uit gedraineerde uitbarstingen.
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

### Basisdriver en cross-thread wake-up

- `MacPlatform` implementeert `Platform`, `probe_topo` geeft `MacTopo` terug, `new_driver` creëert een aan de huidige thread gebonden `Rc<MacDriver>` en een cross-thread overdraagbare `MacWake`, en probeert de huidige thread te configureren naar `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` is equivalent bruikbaar; `new_with_tick` accepteert de wacht-tik rechtstreeks.
- `MacDriver` implementeert `IoDriver` en biedt `flush_submit`, `submit_wait`, `reclaim_idle` en `local_wake`. `submit_wait(None)` wacht op voltooiing, ontwaking of signaal; `Some(d)` beperkt de wachttijd; na tik-installatie wordt een niet-nul wacht naar boven afgerond op die tik, een niet-geïnstalleerde tik of nul-wacht behoudt de oorspronkelijke duur, en timeouts langer dan `i32::MAX` seconden worden afgekapt.
- `MacDriver` heeft daarnaast `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` en `register_aux_drain`. Met `net` ingeschakeld: `ready_live_cnt`, `ready_seg_cnt`; met `fs` ingeschakeld: `fs_pool_started` en `fs_pool`.
- `AuxDrain::drain` retourneert het aantal verwerkte items in deze ronde. `submit_wait` leegt de geregistreerde bronnen één keer voor het inslapen en één keer na het terugkeren, zodat items die de core-thread pusht geen timer hoeven af te wachten, en items die andere threads pushen samen met de wake-up aankomen.
- `MacWake` implementeert `RemoteWake`; `wake` kan vanuit elke thread worden aangeroepen. Na het sluiten van de handle wordt de oproep een no-op; terwijl de doellycus actief is wordt alleen de gedeelde vlag gezet, en pas wanneer de doellycus idle is wordt `EVFILT_USER` getriggerd.

### Topologiedetectie en klok

- `MacTopo` implementeert `Topology`, leest `hw.nperflevels` alsook `hw.perflevel{level}.logicalcpu` en `hw.perflevel{level}.physicalcpu`, markeert niveau nul als prestatiekern en de overige niveaus als efficiëntiekern; wanneer deze boom ontbreekt wordt teruggesmvallen op `hw.logicalcpu`, `hw.ncpu` en `hw.physicalcpu`.
- `pin_current` stelt op basis van kerntype `QOS_CLASS_USER_INTERACTIVE` of `QOS_CLASS_UTILITY` in en schrijft via `thread_affinity_policy` cache-affiniteitslabels; `pin_verify` leest het affiniteitsbeleid terug en schakelt over op de servicequalityhint van de huidige thread wanneer de kernel dit niet kan opvragen.
- `probe_page_byte` leest bij voorkeur `hw.pagesize`, fallback naar `hio_buf::page_byte()`, daarna 4 KiB; `probe_low_power` leest alleen `HIO_LOW_POWER`, afwezig of `0` betekent `false`, zodat een detectiefout geen onbedoelde busy-polling inschakelt.
- `profile_env` combineert basale pagina, low-power en preset tot `ProfileEnv`; macOS heeft geen NUMA en cgroup, beide blijven uitgeschakeld.
- `background_worker_init` kan rechtstreeks doorgegeven worden aan `hio_exec::BlockingCfg::with_worker_init`; bij het creëren van `MacDriver` wordt dezelfde primitiv gebruikt om de huidige thread naar de interaktieve klasse te zetten. Beide gebruiken `pthread_set_qos_class_np` voor de huidige thread; bij falen blijft alleen de geërfde klasse behouden.
- `MacClock` implementeert `Clock`; zowel `now_ns` als `mono_now_ns` lezen `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Deze klok wordt door de commpage geleverd; het bemonsteren komt niet in een systeemcall en blijft monotoon over de levensduur van het proces.
- Het `platform`-module bestaat alleen in macOS-builds; `IS_NATIVE` is altijd waar.

### Hardware-gebaseerde adaptieve profielen

- Paginagrootte is gebaseerd op `hw.pagesize`; `io_align` is `max(4 KiB, page_byte)`; de 16 KiB-pagina's van Apple Silicon bepalen zo zowel directe I/O-buffers als voorallocatie-intervallen.
- De eventloop behoudt standaard de exacte wachttijd van de aanroeper; met een niet-nul tik via `new_with_tick` wordt een gebonden timeout naar boven afgerond op die tik; een nul-timeout doet alleen één non-blocking scan.
- P/E-kerns worden bepaald door `hw.perflevel*`; bij ontbreken vallen alle terug op prestatiekerns; de eventloop gebruikt de interaktieve klasse, blokkerende threads kunnen de utility-klasse installeren; het instellen kan veilig falen tijdens het draaien, threads met bestaande kernbinding behouden hun kernklasse.
- Low-power wordt door de starter gedeclareerd via `HIO_LOW_POWER` (niet-leeg en niet `0` betekent ingeschakeld); indien gezet, forceert de runtime `Interrupt` en schakelt NAPI uit; de macOS-backend raadt de batterijstatus niet zelf af.

### Generieke sockets en buffers

Vereist de `net`-feature.

- `UnboundSock` omsluit een descriptor die nog niet aan een cyclus is toegewezen, implementeert `AsRawFd` en `AsFd`, biedt `domain` en `sock_type` om protocolfamilie en type te inspecteren, en kan per waarde tussen cores worden verplaatst.
- `MacSock` is een door de cyclus geadopteerde socket; biedt `raw_fd`, `domain`, `sock_type` en `AsRawFd`. Dit type is niet thread-safe en geeft bij destructie het readiness-slot terug.
- `MacBufPool` en `MacManagedBuf` zijn respectievelijk typealiassen voor `hio_buf::ManagedBufPool` en `ManagedBuf` en delen dezelfde implementatie met de andere backends. De pool biedt `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` en `mapped_byte_cnt`; de buffers bieden `len`, `cap`, `is_empty`, `class` en `as_slice` en implementeren `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` en `SetLen`.
- `MacDriver` implementeert `NetDriver` en biedt `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` en de standaard `sock_drop`. Nieuwe descriptors worden uniform ingesteld op niet-blokkerend, `FD_CLOEXEC` en `SO_NOSIGPIPE`; volgens `SockCfg` worden adreshergebruik, `TCP_NODELAY`, verzend- en ontvangstbuffers en `IPV6_V6ONLY` toegepast. Daarnaast zijn er `suspend_sock` en `resume_sock`: bij inactieve parkeerstatus wordt alleen de filter uit de hoofdloop verwijderd, waarbij de handle en het gereedheidsslot behouden blijven; bij hervatting wordt de socket ter plekke opnieuw gekoppeld, zonder opnieuw te adopteren of een gereedheidsstatus toe te wijzen.
- Adressencoding schrijft `sin_len` of `sin6_len`; bij decoding wordt eerst geverifieerd dat de lengte voldoende is om de adresfamilie en de bijbehorende variant te dekken, daarna worden de velden gelezen.

### TCP-transmissie en bestandsverzending

- Bij ingeschakelde `tcp`-feature implementeert `MacDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` en `tcp_shutdown`.
- `tcp_connect_with` roept `connectx` aan om het eerste pakket samen met de SYN te verzenden; wanneer de kernel dit weigert, wordt de fout direct naar boven doorggeven, zonder dat een gewone `connect`-poging de oorspronkelijke oorzaak overschrijft. Na voltooiing van de asynchrone verbinding wordt met `SO_ERROR` onderscheid gemaakt tussen succes en weigering.
- Vector I/O gebruikt `readv` en `writev`; tot 16 `iovec`-items worden op de stack geplaatst, daarbovenop op de heap, met als limiet `IOV_MAX`. `tcp_send_zc` heeft op Darwin geen zero-copy-pad en is identiek aan `tcp_send`.
- `tcp_recv_managed` leest de bytehint uit het readiness-event, controleert indien nodig met `FIONREAD` en een `MSG_PEEK`-oproep, en leent vervolgens een poolblok van de minimale vereiste grootte op basis van de hint; wanneer de hint onjuist is, wordt het poolblok teruggegeven en wordt er opnieuw ingeslapen.
- Wanneer zowel `fs` als `tcp` zijn ingeschakeld, behoudt `MacDriver::send_file_fd` de invoerpunt voor onbewerkte descriptors en stuurt intern door naar de gedeelde `send_file_range`-skeletstructuur; `SendFileDriver::send_file_raw` lost de bestandshandle op tot een descriptor en volgt daarna hetzelfde invoerpunt. Validering, het terugtrekken van het schrijfbaarheidsbit en foutclassificatie bevinden zich in hio_reactor; deze crate voert slechts één `sendfile` uit: in een enkele aanroep wordt het resterende volume overgedragen (`SendFileHost::TRANSFER_MAX` is `u64::MAX`). Darwin schrijft bij `EAGAIN` of onderbreking door een signaal eveneens het aantal reeds verzonden bytes terug; dit getal wordt als de voortgang van deze stap aan de skeletstructuur doorgegeven.
- Een lengte van nul geeft vóór het afknellen `Ok(0)` terug: `sendfile` zou dit interpreteren als verzenden tot het einde van het bestand. Bij een lengte groter dan nul leidt een offset die de bovengrens van `off_t` overschrijdt tot `InvalidInput`; het interval wordt afgekapt bij `off_t::MAX` en spoelt niet terug naar een negatieve offset. Na elke wachtpauze wordt de doeldescriptor opnieuw opgelost; een reeds gesloten handle levert vóór de kernelaanroep `EBADF` op.

### UDP-batchverwerking en ECN

Vereist de `udp`-feature.

- `MacDriver` implementeert `UdpDriver`, inclusief synchrone configuratie (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynchrone verzending en ontvangst van enkele pakketten en batches (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) en niet-blokkerende snelle paden (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- De bovengrens per batch wordt bepaald door de batchcapaciteit. `recvmsg_x` en `sendmsg_x` worden via `dlsym(RTLD_DEFAULT, ...)` bij het eerste gebruik in de betreffende lus-thread één keer opgelost en in een thread-lokale cel gecached; de batch-invoerpunten lezen daarom geen atomaal getal. Ontbreekt het symbool of levert het `ENOSYS`, `ENOTSUP` of `EOPNOTSUPP` op, dan wordt per pakket teruggevallen op `recvmsg` en `sendmsg`. Een debug-build met `HIO_MAC_UDP_NO_MSG_X` zet dwingt het terugvalpad af; de omgevingsvariabele en het symbool worden samen één keer per lus-thread gelezen.
- `udp_send_connected` en `try_send_connected` laten bij een verbonden socket het doeleadres weg om te voorkomen dat XNU een expliciet adres met `EISCONN` weigert; `udp_recv_connected` en `try_recv_connected` laten het bronadres weg en retourneren uitsluitend het aantal bytes, in overeenstemming met de verbondensemantiek van de kernel.
- `MsghdrX` is gedeclareerd conform de XNU `struct msghdr_x`; compile-time-asserts pinnen elke veldoffset van het openbare `msghdr` evenals de totale grootte en uitlijning op deze struct.
- De ontvanger leest per pakket de traffic class via `IP_RECVTOS` of `IPV6_RECVTCLASS` en gebruikt de twee laagste bits als ECN-codepunt; `set_tos_ecn` schrijft respectievelijk naar `IP_TOS` en `IPV6_TCLASS`.
- Batchverzending via verbonden sockets leest eerst via `getpeername` de tegenpartij op en vergelijkt per pakket; bij een mismatch wordt `EISCONN` gerapporteerd, om te voorkomen dat `sendmsg_x` op de verbinding-fast-path het bestemmingsadres stilletjes negeert.
- `set_gro` accepteert het verzoek maar voert geen aggregatie uit; `gso_max_seg` retourneert 1; `udp_send_gso` behandelt elk segment als een onafhankelijk datagram en doorgeeft ze aan de batchoproep.

### Unix-domainsockets

Vereist de `uds`-feature.

- `MacDriver` implementeert `UdsDriver` en biedt `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` en `uds_shutdown`.
- Het pad moet een niet-lege bestandssysteempad zijn: abstracte namen met een NUL als eerste byte worden geweigerd; interne NUL-tekens en paden die samen met de afsluitende NUL niet in `sun_path` passen geven eveneens een fout; bij encoding wordt `sun_len` geschreven, waarbij de lengte de adresfamilie, het pad en de afsluitende NUL dekt.
- Bij `EADDRINUSE` probeert `uds_bind` eerst via een datagramprobeer naar het pad te verbinden: alleen verouderde items die nog steeds een socketbestand zijn en `ECONNREFUSED` retourneren worden verwijderd en opnieuw geprobeerd; actieve luisters, gewone bestanden, mappen en symbolische links blijven ongewijzigd.

### Vertraagde vrijgave van handles

- Handles voor mappemontage en mountmontage worden destructieerd wanneer de lusstatus geleend is; de sloten en de descriptor worden dan overgedragen aan de thread-lokale `hio_slab::DeferQueue`-wachtrij en in de volgende `submit_wait`-ronde gesloten. De descriptor blijft open tot `EV_DELETE` is voltooid, zodat een nieuwe monitor die dezelfde descriptor-symbool hergebruikt niet per ongeluk wordt verwijderd.
- `MacSignal` wordt destructieerd wanneer de lusstatus geleend is; de slot en het generatiemerk worden dan op de thread-lokale vertraagde wachtrij geplaatst, waar de volgende `submit_wait`-ronde de slot vrijgeeft, `EV_DELETE` uitvoert en de procesniveau-armingteller verlaagt. Bij het sluiten van de lus worden de resterende wachtrij-items van die lus direct verworpen, omdat de afsluiting deze al uniform heeft vrijgegeven.
- Wanneer de socket-vrijgave-wachtrij leeg is, wordt de zwakke referentie-demotie en eigenaar-vergelijking overgeslagen; idle-rondes dragen deze overhead niet meer.
- `MacDirWatch` genereert alleen directory-niveau vuile events (`name` leeg, nul heap-allocatie); de aanroeper scant opnieuw in samenwerking met `FsBulkDirDriver`; de `EVFILT_VNODE` van XNU levert geen kindbestandsnamen op, dus het handle slaat geen pad op en draagt geen snapshot-status. Bij een abonnement uitsluitend op `RENAME` wordt tegelijkertijd op de `NOTE_WRITE` van het directory geabonneerd; het hernoemen van items in het directory genereert hierdoor één `RenameTo`-rescan-hint met lege naam.
- `getfsstat` van de mount-tabel en `pathconf` van elk mountpunt worden volledig overgedragen aan `MacDriver::fs_pool`; blokkerende aanroepen op netwerkmounts of in slaapstand zijnde externe volumes zullen de eventloop-thread niet vastzetten.
- De mount-monitor registreert in `mount_watch_open` eerst `EVFILT_FS`; de eerste `mount_watch_next` stelt alleen de baseline vast. Daarna wordt in elke ronde eerst `dirty` gewist, vervolgens een nieuwe snapshot genomen en het verschil samengevoegd; alleen bij afwezigheid van wijzigingen wordt de wacht opgeschort. Meldingen die tijdens de snapshot binnenkomen, zorgen dat de volgende ronde onmiddellijk wordt gewekt in plaats van genegeerd te worden. Gelijktijdige wachtoperaties op hetzelfde handle krijgen een snapshotnummer volgens de volgorde van indiening; oude snapshots die later worden hersteld dan een recentere snapshot worden verworpen, zodat de baseline niet wordt teruggedraaid.
- Wachtoperaties op mappen registreren de waker via een wachttoken: de eerste wachtoperatie wordt inline uitgevoerd, pas bij een raceconditie wordt op een luie manier `GenSlab<Waker>` gebruikt. Bij annulering wordt alleen de eigen registratie verwijderd; een event wekt alle actieve wachtoperaties, terwijl `pending` nog steeds alleen door één wachter wordt opgehaald. Voor mount-wachtrijen wordt per wachter een `WaitSet` geregistreerd; gelijktijdige wachtoperaties en annuleringen verwijderen telkens alleen de eigen registratie.
- `dir_watch_close` en `mount_watch_close` verifiëren de eigenaar van de handle; een aanroep die over `MacDriver`-grenzen heen gaat retourneert `InvalidInput`; een reeds verbruikte handle wordt nog steeds door de eigenaarsloop vrijgegeven tijdens destructie.

### Bestandsoperaties en schijfpool

De `fs`- of `watch`-feature moet worden ingeschakeld; voor `watch` worden de map- en mount-tabelscans hergebruikt vanuit dezelfde schijfpool.

- `MacFile` biedt `raw_fd`, `AsRawFd` en `Debug`. De descriptor wordt opgeslagen als `Rc<OwnedFd>`; in-flight operaties houden hun eigen kloon, en zelfs na het annuleren van een future en het weggooien van de handle wordt de descriptor gesloten door de laatste houder.
- `hio_fsblock::FsPool` wordt op aanvraag gestart via `MacDriver::fs_pool`. `submit` geeft `FsFuture` terug, `submit_batch` geeft een in invoerorde gerangschikte `Vec<FsFuture<R>>`; de outputs zijn allemaal `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` en `worker_qos` dienen voor observatie.
- `FsOp` biedt `nop` en `callback`, alsmede de onveilige constructoren `read_at` en `write_at` die van de aanroeper vereisen dat de descriptor en buffers levend blijven. Wanneer een future vroegtijdig wordt weggegooid, wordt via de annuleringsvlag van de ring-slot kortgesloten; de opgegeven payload wordt geparkeerd naast het slot, waar de core-thread hem vrijgeeft bij het ledigen van voltooiingsevents.
- Tussen de core en de werkthreads bestaan twee 256-slot single-producer single-consumer-ringen, waarbij elke index een 128-byte cache-line belegt; zowel de werkthread voor het inslapen als de core-thread voor het signaleren van de wake-up voeren een `SeqCst`-barrière uit, om herordening van stores en loads op ARM64 die een wake-up zou laten missen te voorkomen. Werkthreads vangen panics in operaties op en publiceren een foutvoltooiing, zodat ring-slots niet permanent verloren gaan.
- `MacDriver` implementeert `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, de standaard `file_drop`, plus `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin heeft geen `O_DIRECT`; `Cap::direct_io` is waar; bij openen wordt `F_NOCACHE` gebruikt om de unified-buffer-cache van de descriptor uit te schakelen; weigering van deze hint zou de openen laten falen; `no_cache` probeert de cache alleen uit te schakelen. Normale lezen en schrijven worden respectievelijk via `pread` en `pwrite` naar de werkthread doorgegeven, per aanroep niet langer dan `i32::MAX`; handles met `O_APPEND` gebruiken in plaats daarvan `write`, omdat XNU de append-semantiek bij `pwrite` negeert.
- `SyncMode::Data` en `SyncMode::Barrier` van `file_sync` gebruiken `F_BARRIERFSYNC`; `SyncMode::Full` gebruikt `F_FULLFSYNC`; wanneer de volume het betreffende commando niet ondersteunt, wordt teruggesvallen op `fsync`. `fs_sync_dir` opent de map met `O_DIRECTORY` en voert daarna `F_FULLFSYNC` uit.
- `file_alloc` rondt eerst `[off, off + len)` naar buiten af op `io_align`, reserveert daarna via `F_PREALLOCATE` en `F_PEOFPOSMODE` tot het einde van het doel; eerst vereist het continuïteit en probeert het zonder continuïteit bij falen; als afronding `i64::MAX` zou overschrijden, wordt het oorspronkelijke interval behouden voor de range-check te beslissen; oorspronkelijk out-of-bounds verzoeken geven ongeldige invoer terug zonder om te wrappen.
- Via `F_NOCACHE` geopende descriptors gaan niet door de unified cache; lees-/schrijf-buffers en bestandsintervallen moeten op `io_align`-grenzen liggen; de bufferzijde is gegarandeerd door `hio_buf::AlignedBuf`; `file_advise` schakelt sequentiële voorlezen in/uit via `F_RDAHEAD`, en `Advise::DontNeed` keert direct terug.

### Niet-macOS cross-builds

Op niet-macOS targets worden de driver-, netwerk- en bestandsmodules niet gecompileerd; het `platform`-module bestaat niet; de crate bevat alleen een lege root-module. Bovenliggende workspaces kunnen zo cross-platform compilatie en checks op Linux, Windows e.d. voltooien.

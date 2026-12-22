# hio_linux

Het Linux-backend van de hio-runtime, dat zowel een `io_uring`-completeringsgerichte eventloop als een `epoll`-readinessgerichte eventloop aanbiedt en een enkele-core uitvoercyclus voorziet van topologietectie, thread-overbruggende wakeup, vaste bestandsslots, TCP, kernel TLS, UDP-batching en segmentaggregatie, Unix-domain sockets en asynchrone bestandsprimitives.

Een release kiest automatisch het backend op basis van de draaiomgeving: nieuwe kernels gebruiken `io_uring`, oudere kernels of beperkte containers vallen terug op `epoll`. Beide loops delen dezelfde set publieke types; `LinuxDriver` en alle handles zijn compileertijd-enums van het backend, zodat het protocolniveau de daadwerkelijke implementatie niet hoeft te kennen.

Completeringsgerichte kernelaardvragen houden buffers en beschrijfstate vast tot ze terugkeren, terwijl gewone systeemthreads aan geen enkele ring toekomen. `hio_linux` fixeert ring-instanties, in-vlug slots en bufferpools aan een enkele werk-core en deelt alleen de wakeup-handle `LinuxWake` over threads; wakeup geeft voorkeur aan een gedeeld atomaal wake-flag en werk-cores in hetzelfde proces kunnen completeringsgebeurtenissen rechtstreeks via de messagering bezorgen.

## Keren kenmerken

- Dubbel-backend-automatische adaptatie: `LinuxBackend` onderscheidt automatisch, geforceerde `io_uring` en geforceerde `epoll`; de automatische modus bewaart detectieresultaten in een procesniveau tri-state-cache (onbekend, beschikbaar, niet-beschikbaar). Bij onbekend eerst `io_uring_disabled` controleren en daadwerkelijk een ring aanmaken; succes wordt als beschikbaar geregistreerd, capaciteitsafwijzing als niet-beschikbaar; bij beschikbaar direct een ring aanmaken, als het runtime wordt gedeactiveerd dan als niet-beschikbaar registreren; bij niet-beschikbaar direct `epoll` gebruiken. Tijdelijke resource-schulding veroorzaakt alleen fallback, de cache blijft ongewijzigd.
- Op falen direct fallback: als `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` of `EINVAL` teruggeeft, wordt het als permanent niet-beschikbaar geregistreerd en overgeschakeld naar `epoll`; systemen met `io_uring_disabled=2` worden niet gedetecteerd. Overige fouten buiten tijdelijke schulding om worden ongewijzigd naar boven doorgegeven en niet in cache bewaard.
- Handles geven bij backend-overgang onmiddellijk een fout: een socket of bestand uit een `epoll`-loop aan de `io_uring`-driver doorgeven levert `InvalidInput` op; descriptors die niet tot die loop behoren worden niet geraakt.
- Kerninterface zonder encapsulatie: submitqueue-items, completionqueue-items en gedeelde ringkoppen worden bytevoorbyte gemappt conform de kernel-ABI, geverifieerd door compileertijd-grootte- en offset-asserties, zonder derden-encapsulatiebibliotheek.
- Progressieve functiesonderhandeling: ringinitialisatie valt op `EINVAL`-vlaggen terug conform de kernelversie-ondersteuning; opcode-onderzoeken en ringdescriptorregistratie worden zo ver mogelijk ingeschakeld en bij ontbreken teruggevallen op de generieke route.
- Hybride cross-core-activering: `LinuxWake` bevat de wakevlag, `eventfd` en de doelringdescriptor; wanneer de doolkern niet slaapt, wordt geen systeemcall getriggerd. Cross-workerkern-activering geeft voorkeur aan `IORING_OP_MSG_RING`-nulhandle-bezorging, gewone threads vallen terug op `eventfd`.
- Asynchrone annulering en verlaten-item-herstel: wanneer `OpFuture` in de in-richting-toestand wordt losgelaten, wordt buffereigendom overgedragen naar de slotcontext en wordt asynchrone annulering ingekwalificeerd. Na de vertraagde kernelteruggang worden de buffer, het buffer-ring-leenblok of het nieuwe ontvangstdescriptor vrijgegeven.
- Enkele submit-wacht: wake-up-polling en staged submissions stappen via dezelfde `submit_and_wait(1, ...)` de kernel in; de wachtronde betaalt niet langer een extra systeemcall voor de submit.
- Herbruik van scratch-buffer: short-path open en kleine scatter-gather delen de `ScratchPool` van de driver; de padbuffer en `iovec`-tabel worden per ronde hergebruikt, en de herstel bij inactiviteit wordt gedauwd via de retentie-grens.
- Enkele slot-opzoeking: completion-events gebruiken één `get_checked_mut` om zowel de generatie te valideren als de slot te verwerven; vrijgegeven of verlopen completions worden rechtstreeks verworpen, zonder dubbele tabelopzoeking.
- Synchronede destructie: `LinuxFile` en `LinuxSock` delen een single-core `Rc<OwnedFd>`; in-flight operaties houden elk een kloon vast; `Drop` annuleert veilig in het aanroepende thread via de standaard `file_drop` / `sock_drop`, zonder taken in de wachtrij te plaatsen.
- Conditionele idle-terugwinning: `has_dirty_reclaim` wordt alleen true als de slab herstelbare pagina's bevat, een herstelhook geregistreerd is of de staged-buffer de retentie-grens overschrijdt; de idle-loop kan daardoor onbeperkt blokkeren zonder te spinnen.
- Orthogonale feature-slices: `uring`, `poll` en `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` worden elk onafhankelijk gated gecompileerd; niet-Linux-targets worden als lege library gecompileerd, zodat bovenstaande workspaces cross-platform checks kunnen voltooien.
- Hardware- en omgevingsdetectie: bij de gedeelde topologiedetectie wordt tijdens één enkele doorloop de `cpu_capacity` van elke toegestane CPU gelezen; de snapshot geeft direct de uiteindelijke Perf/Eff-classificatie (de `/sys/devices/cpu_atom/cpus`-lijst en de extremen van `cpu_capacity`; als beide afwezig zijn, wordt Perf aangenomen). De `tune`-module bepaalt de CPU-toewijzing door de voorouderlijke keten van `cpu.max` in de cgroup v2 van het huidige proces (of `cpu.cfs_quota_us` onder de v1-mounts `cpu,cpuacct`) te volgen, en detecteert de energiebesparende modus aan de hand van de ACPI-platformniveaus of de batterijstatus. `ProfileEnv` wordt samengesteld door de runtime-builder van `hio` en bevat alleen de basispaginalgte en voorinstellingen; toewijzing, energiebesparing en de topologiesnapshot worden bij het afleiden van `HardwareProfile` meegerekend. `probe_eff_cpu_li` levert binnen dezelfde detectiecyclus een lijst met energie-efficiënte cores; `confine_eff_cpu` beperkt blokkerende workers tot deze verzameling; `bind_local_numa` stelt `MPOL_PREFERRED` in voor het NUMA-knooppunt van de eerste toegestane core. Aanroepers die de topologie al bezitten, gebruiken in plaats daarvan `bind_local_numa_node` om het knooppunt direct op te geven; als de kernel dit niet ondersteunt, de rechten onvoldoende zijn of het knooppunt buiten de geldige reeks valt, wordt `false` geretourneerd zonder dat dit als fout wordt beschouwd.
- Gedeelde Linux-primitives: topologie, klok, signaalmotor, batch-directory-scans, procesafleiding, shared memory, bestandswatchers en kernel TLS zijn centraal geïmplementeerd in [hio_linux_sys](https://docs.rs/hio_linux_sys); deze crate doneert alleen contractbinding en herexport.

## Functiegating

- Standaardfuncties (`uring`, `poll`): beide backends kunnen worden gekozen
- `uring` (inschakelt tevens `hio_uring`): de `io_uring`-completiecirkel en de constante operationele codes van de ruwe ring van `hio_uring`
- `poll` (inschakelt tevens `hio_epoll`): de `epoll`-klaarheidscyclus
- `net` (inschakelt tevens `hio_posix/net` en beide `net`-backends): de door beide backends gedeelde `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` en `LinuxManagedBufRaw`; de tabel met vaste bestandssleuven voor `io_uring`
- `tcp` (inschakelt tevens `net`, `hio_posix/tcp` en beide `tcp`-backends): `TcpDriver`; beheerde ontvangstbuffers in de `io_uring`-ring (inclusief aanvulling bij `ENOBUFS`) en `SEND_ZC`; `epoll`-gebaseerde aansturing van verzending en ontvangst
- `ktls` (inschakelt tevens `hio_linux_sys/ktls`): sleutelinstallatie via `SOL_TLS` / `TCP_ULP`; wanneer `tcp` tegelijkertijd is ingeschakeld, implementeert `LinuxSock` `AsKtlsFd`; na inschakeling van deze functie rapporteert `ktls_supported` het detectieresultaat, en `install_ktls` installeert de verzend- en ontvangstsleutels via `install_ktls_stream`
- `udp` (inschakelt tevens `net`, `hio_posix/udp` en beide `udp`-backends): `UdpDriver`, batchgewijze verzending en ontvangst, `set_ttl` / `dont_frag_ok` en een niet-blokkerend snelpad voor piekverkeer; `io_uring` biedt bovendien GSO/GRO-segmentatie en -aggregatie
- `uds` (inschakelt tevens `net`, `hio_posix/uds` en beide `uds`-backends): implementatie van `UdsDriver` en asynchrone totstandbrenging, verzending en ontvangst van `AF_UNIX`-paden en abstracte sockets
- `fs` (inschakelt tevens `hio_posix/fs`, `hio_linux_sys/fs` en beide `fs`-backends): `LinuxFile`, gefixeerde lees- en schrijfoperaties via `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, vooraf toegewezen ruimte en mapbeheer
- `signal` (inschakelt tevens `hio_posix/signal`, `hio_linux_sys/signal` en beide `signal`-backends): `SignalDriver` en `LinuxSignal`; beide backends delen de `sigaction`-verwerker en de sleuf voor het ontwaakdescriptoor
- `shm` (inschakelt tevens `hio_linux_sys/shm` en beide `shm`-backends): `ShmDriver` en `LinuxShm`
- `proc` (inschakelt tevens `hio_linux_sys/proc` en beide `proc`-backends): `ProcSpawnDriver`, `proc_spawn` en `proc_kill`
- `tty` (inschakelt tevens `hio_posix/tty` en beide `tty`-backends): `TtyDriver` en `PosixRawGuard`
- `watch` (inschakelt tevens `hio_linux_sys/watch` en beide `watch`-backends): `WatchDriver`, mapbewaking, wachten op procesbeëindiging, wachten op ruwe descriptoren en `LinuxMountWatch` / `LinuxMountWatchHandle`

Minimaal `uring` of `poll` vereist; anders faalt de Linux-target-compile. Bij gelijktijdige `fs` en `tcp` implementeert `LinuxDriver` additioneel `SendFileDriver`: `io_uring` gebruikt pipe-pool `splice`, `epoll` gebruikt `sendfile`.

## Bestandsindeling

Deze crate bevat alleen backendselectie en de portabele handle-laag; de implementaties van beide eventloops bevinden zich in hun respectieve backend-crates.

- `src/lib.rs`: module-indeling, functiegating en publieke exporten op crate-root.
- `src/tune.rs`: P/E-kernertypen en efficiency-core-lijst, cgroup CPU-quota, laagverbruiksstatus en NUMA-lokale binding-detectie.
- `src/select/mod.rs`: selectie van `LinuxBackend`, eenmalige detectie en doorsturing van contracten tussen `LinuxDriver` / `LinuxWake` / `LinuxPlatform` en de verschillende handle-enum's; declaratieve macro's zoals `forward!`, `forward_pair!` en `forward_async_triple!` genereren doorstuurimplementaties op basis van de varianten.
- `src/select/cache.rs`: een op procesniveau gebaseerde cache met drie statussen voor de beschikbaarheid van `io_uring` (onbekend, beschikbaar, niet beschikbaar); alle werkcores delen de conclusie van dezelfde detectie.
- `src/select/fut.rs`: futures worden rechtstreeks naar de backend gestuurd zonder een extra coroutine-laag, waardoor een extra pollingronde en een herhaalde toestandsmachine worden overgeslagen.
- `src/select/net.rs`: de door beide backends gedeelde `UnboundSock`, `LinuxSock`, `LinuxBufPool` en `LinuxManagedBuf` / `LinuxManagedBufRaw`, evenals de sleutelinstallatie van `AsKtlsFd` in `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: forwarden de respectievelijke driver-contracten naar `io_uring` of `epoll` op basis van de actieve backend.
- Topologie, klok, signaalengine, batchsgewijze mappescans, procesafleiding, gedeeld geheugen, bestandsmonitoring en kernel-TLS worden geïmplementeerd door hio_linux_sys; de crate-root exporteert enkel `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` en de kTLS-interface.
- De `io_uring`-completeringsgerichte implementatie (kernel ABI, ring, annulering, wakeup, sockets, buffer-ring en bestandsprimitives) bevindt zich in [hio_uring](https://docs.rs/hio_uring).
- De `epoll`-readinessgerichte implementatie bevindt zich in [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: cross-thread-activering, asynchrone no-op en timeout-bufferteruggave demonstratie.

## Gebruik en interface

Het volgende complete, draaibare voorbeeld komt overeen met `examples/wake_cancel.rs`:

```rust
//! Gemengde wakeup, asynchrone nop en time-out bufferteruggave op een enkele Linux eventloop.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// io_uring-lus.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Uitvoerdemonstratie.
  pub fn run() -> io::Result<()> {
    // Ruwe nop en time-out slots bestaan alleen in de completeringsgerichte backend.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Gewone systeemthreads bezitten geen ring en kunnen alleen de event-teller verhogen.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asynchrone nop wordt via dezelfde loop voltooid.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Time-out houdt de buffer levend en geeft deze na verloop ongewijzigd terug.
    let mut timeout = pin!(uring(&driver).timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Backendselectie

- `LinuxBackend::Auto` detecteert standaard automatisch: de omgevingsvariabele `HIO_LINUX_BACKEND` heeft voorrang, daarna wordt `/proc/sys/kernel/io_uring_disabled` gelezen, en tot slot een daadwerkelijke `io_uring_setup` uitgevoerd ter verificatie; een succesvol aangemaakte ring wordt direct in gebruik genomen, er wordt geen extra detectie-ring aangemaakt.
- `HIO_LINUX_BACKEND` accepteert `auto`, `uring`, `io_uring`, `epoll` en `poll`; andere waarden geven `InvalidInput` terug.
- `LinuxDriver::with_backend` forceert expliciet de backend; een niet-gecompileerde backend geeft `Unsupported` terug.
- `LinuxDriver::backend` geeft de daadwerkelijk gebruikte `IoUring` of `Epoll` terug.
- `LinuxPlatform::new_driver` is equivalent aan `LinuxDriver::new`, met automatische modus.

### Basisdriver en cross-core-activering

- `LinuxPlatform` implementeert `Platform` en creeert via `new_driver` een aan de huidige thread gebonden `Rc<LinuxDriver>` en een cross-thread overdraagbare `LinuxWake`.
- `LinuxDriver` implementeert `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) en biedt `cfg`, `live_slot_cnt`, `as_uring` en `as_epoll`. Voltooiingsmethoden en lusobservatiemethoden (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) behoren tot de specifieke lus en worden aangeroepen nadat `UringDriver` via `as_uring()` is verkregen.
- `LinuxWake` implementeert `RemoteWake`; `wake` is voor gewone threads, `wake_from_core` geeft voorkeur aan messagering-rectstreekbezorging wanneer de aanroepende thread de driver bezit en beide ends `io_uring` zijn, anders valt terug op `eventfd`.

### Topologiedetectie en klok

- `LinuxTopo` implementeert `Topology`, leest systeem-CPU's, NUMA-nodes, hyperthreading-groepen en cpuset/cgroup-beperkingen en biedt kernaffiniteitsbinding.
- `LinuxClock` implementeert `Clock`; `mono_now_ns` retourneert een monotone nanosecondetijdstempel.
- `platform::IS_NATIVE` geeft aan of de huidige build voor een Linux-platform bestemd is.

### Generieke sockets en vaste bestandstabel

Verlangt de `net`-functie te activeren.

- `UnboundSock` encapsuleert een onderliggende socket-descriptor die nog niet aan een specifieke eventloop is gebonden (implementeert `AsRawFd` en `AsFd`; `domain` / `sock_type` toont protocolfamilie en type) en kan via `sock_adopt` naar de doelcore worden gemigreerd.
- `LinuxSock` bestaat uit `io_uring`- of `epoll`-varianten en biedt `raw_fd`, `domain`, `sock_type` en `detach_fd`; de `io_uring`-variant heeft bovendien een vaste bestandsslot-index `fixed_idx`, die bij eigendom-destructie het slot automatisch annuleert en de descriptor sluit.
- `LinuxBufPool`, `LinuxManagedBuf` en `LinuxManagedBufRaw` bieden ontvangstbuffers die per pagina-arena worden beheerd, observeren `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` en `mapped_byte_cnt`, en kunnen direct een buffer huren via `alloc` (met retourwaarde `IoResult`). Wanneer `tcp` tegelijkertijd wordt ingeschakeld, heeft de `io_uring`-variant bovendien `pbuf_active`, `pbuf_inc` en `enobuf_cnt`; deze drie observaties retourneren `None` op de `epoll`-pool (een gereed-backend heeft geen provided buffer ring), terwijl de voltooiingspool altijd concrete waarden retourneert. De `epoll`-variant huurt buffers naar behoefte op basis van byte-aanwijzingen van de kernel.
- Beide backends van `LinuxDriver` implementeren `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, standaard `sock_drop`); vaste bestands-tabel-observatie (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) geeft onder `epoll` nul terug.

### TCP-transmissie en kernel-encryptie

- Wanneer de `tcp`-functie is geactiveerd, implementeert `LinuxDriver` `TcpDriver`, dekkend `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (ondersteunt TFO-verbindingsopbouw), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` en `tcp_shutdown`.
- Wanneer `tcp` en `ktls` tegelijkertijd worden ingeschakeld, worden de constanten `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` en de `TlsCryptoInfo`-structuurfamilie geëxporteerd. De `AsKtlsFd`-implementatie van `LinuxSock` rapporteert via `ktls_supported` het gecachte resultaat van `probe_kernel_tls`, en `install_ktls` injecteert verzend- en ontvangst-sleutels nadat `install_ktls_stream` niet-streamende handlers heeft geweigerd.

### UDP-batchverwerking en segmentaggregatie

Verlangt de `udp`-functie te activeren.

- `LinuxDriver` implementeert `UdpDriver`, inclusief synchrone configuratie (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynchrone verzending en ontvangst van individuele pakketten en batches (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) en niet-blokkerende snelle paden (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- De bovengrens per batch wordt bepaald door de batchcapaciteit; de maximale GSO-payload per pakket convergeert per protocolfamilie naar 65507 bytes voor IPv4 / 65487 bytes voor native IPv6 (nadat de `gso_max_seg`-sonde is mislukt of is gedegradeerd, wordt 1 geretourneerd). Wanneer de kernel `UDP_SEGMENT` niet ondersteunt of een foutmelding geeft bij overschrijding, wordt automatisch opgesplitst of wordt het `sendmmsg`-pad gebruikt voor verzending.

### Unix-domainsockets

Verlangt de `uds`-functie te activeren.

- `LinuxDriver` implementeert `UdsDriver`, biedt `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` en `uds_shutdown`, met ondersteuning voor pad- en abstracte-namespace-sockets.

### Bestandsoperaties en zero-copy-verzending

- Bij activering van de `fs`-feature wordt `LinuxFile` geëxporteerd (`raw_fd` en `AsRawFd`), `LinuxDriver` implementeert `FsDriver`, `Cap::direct_io` is waar, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (onder `io_uring` gaan `SyncMode::Data` en `SyncMode::Barrier` via `IORING_FSYNC_DATASYNC`, onder `epoll` corresponderend `fdatasync`, `SyncMode::Full` via `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standaard `file_drop`, alsook `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Bij gelijktijdige `fs` en `tcp` implementeert `LinuxDriver` `SendFileDriver::send_file_raw`: `io_uring` cacheert gepaarde pipes per core en verplaatst asynchroon bestandsintervallen naar streaming-sockets via `splice`; `epoll` gebruikt `sendfile(2)` voor dezelfde zero-copy-verzending.
- `io_uring` ondersteunt vaste buffers: `register_buf_li` registreert `IORING_REGISTER_BUFFERS` met een `IoSliceRaw`-lijst, `file_read_fixed_at` en `file_write_fixed_at` gebruiken slot-index voor `READ_FIXED` / `WRITE_FIXED`, wat de per-overdracht page-lock-overhead scheelt; `unregister_buf_li` annuleert en bij driver-destructie wordt het automatisch geannuleerd vóór het sluiten van de ring.
- `register_buf_li` is een `unsafe`-methode: tijdens registratie moeten buffer-adres en -lengte geldig blijven en mogen niet worden vrijgegeven of heralloceerd. De `epoll`-backend heeft geen vaste buffer-tabel; registratie geeft `Unsupported` terug, annulering is een no-op.

### Niet-Linux kruiscompile

Onder niet-Linux-targets worden geen driver-, netwerk- of bestandstypes geëxporteerd; het crate-lichaam is leeg, zodat bovenstaande workspaces cross-platform compilatie en checks kunnen voltooien op macOS, Windows e.d.

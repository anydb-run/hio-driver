# hio_linux

hio-runtimeens Linux-bagende, som samtidig tilbyder en `io_uring`-baseret færdighedsorienteret eventløkke og en `epoll`-baseret klarhedsorienteret eventløkke, og leverer topologidetektering, tværgående trådvågning, faste filslotte, TCP, kerne-TLS, UDP-batch og segmentaggregering, Unix-domænesocket samt asynkrone filprimitiver til en enkeltkernekøreløkke.

Et release-artifact vælger automatisk bagende efter køremiljøet: nye kernel bruger `io_uring`, ældre kernel eller begrænsede containere falder tilbage til `epoll`. Begge løkker deler samme sæt af offentlige typer, `LinuxDriver` og alle handles er kompileringsperiode-enum'er for bagende, så protokollaget ikke behøver at kende den faktiske implementering.

Færdighedsbaserede kerneforespørgelser holder buffere og beskrivelsestilstand indtil returnering, og almindelige systemtråde tilhører ingen ring. `hio_linux` fastgør ringinstansen, in-flight slotte og bufferpool på en enkelt workerkerne, og deler kun vågningshandlet `LinuxWake` tværgående; vågning foregår primært via en delt atomar vågneflag, og workerkernen i samme proces kan levere færdighedshændelser direkte via beskedringen.

## Kerneverden

- Automatisk tilpasning til begge bagender: `LinuxBackend` skelner mellem automatisk, tvungen `io_uring` og tvungen `epoll`; automatisk tilstand gemmer detektionskonklusionen i en procesniveau tri-state cache (ukendt, tilgængelig, utilgængelig). Når ukendt, tjekkes først `io_uring_disabled`, derefter oprettes en ring faktisk; succes markeres som tilgængelig, evneafvisning markeres som utilgængelig; når tilgængelig, oprettes ringen direkte, hvis den forhindres under kørsel, markeres den som utilgængelig; når utilgængelig, bruges `epoll` direkte. Midlertidig resursmangel falder kun tilbage uden at ændre cachede.
- Fejl med det samme falder tilbage: når `io_uring_setup` returnerer `ENOSYS`, `EPERM`, `EACCES` eller `EINVAL`, markeres det som permanent utilgængeligt og skifter til `epoll`; systemer med `io_uring_disabled=2` detekteres ikke. Andre fejl end midlertidig resursmangel kastes op som de er uden caching.
- Handle tværs af bagender giver øjeblikkelig fejl: at give en `epoll`-løkkens socket eller fil til `io_uring`-driveren giver `InvalidInput`, uden at røre deskriptorer, der ikke tilhører den løkke.
- Nul-encapsulerede kernegrænseflader: sendekø-entries, færdiggørelseskø-entries og delte ringehoveder kortlægges byte for byte efter kerne-ABI og verificeres af compile-time størrelse- og offset-assertioner, uden tredje parts wrapper-biblioteker.
- Gradvis funktionsforhandling: ringinitialisering trækker `EINVAL`-flag tilbage efter kerneversionssupportgrad; opkodedetektering og ringdeskriptorregistrering aktiveres i det omfang muligt med tilbagespilning til generel sti ved fravær.
- Hybrid tværkerne wake-up: `LinuxWake` holder vågen-flag, `eventfd` og målringdeskriptor; når målkerne ikke er i dvale udløses intet systemskald, tværs af arbejdskerner foretrækkes `IORING_OP_MSG_RING` nul-håndtagsaflevering, almindelige tråde trækker tilbage til `eventfd`.
- Asynkron annullering og orphan-genvindelse: `OpFuture` overdrager buffer-ejerrettigheder til slot-kontekst og rangerer asynkron annullering, når løbende status kastes; efter kerneforsinket returnering frigives buffer, buffer-ring udlånsblok eller ny modtagelsesdeskriptor.
- Samlet indsendelse og afventning: Polling af opvågninger og parkerede indsendelser følger med samme `submit_and_wait(1, ...)` ind i kernen, så venteomgangen ikke længere bruger et ekstra systemkald på indsendelsen.
- Genbrug af midlertidige buffere: Åbning af korte stier og små scatter/gather-operationer deler driverens `ScratchPool`; stibuffere og `iovec`-tabeller genbruges mellem omgange, og i inaktive perioder genindvindes de gradvist, så fastholdelsesgrænsen overholdes.
- Et enkelt slotopslag: Fuldførelseshændelser bruger ét `get_checked_mut`-kald til både at validere generationen og hente slotten; fuldførelser for frigivne eller forældede slots kasseres direkte uden yderligere tabelopslag.
- Synkron destruktion: `LinuxFile` og `LinuxSock` deler et enkelttrådet `Rc<OwnedFd>`, og hver igangværende operation har sin egen klon; `Drop` annullerer sikkert og frigiver via standardmetoderne `file_drop` / `sock_drop` på den kaldende tråd uden at sætte opgaver i kø.
- Betinget genindvinding i inaktive perioder: `has_dirty_reclaim` er kun sand, når slabben indeholder sider, der kan genindvindes, når der er registreret en genindvindingshook, eller når de midlertidige buffere overskrider fastholdelsesgrænsen; tomgangsløkken kan derfor blokere på ubestemt tid uden aktiv venten.
- Ortogonale featureskiver: `uring`, `poll` samt `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` er hver for sig uafhængigt compile-gated; ikke-Linux-mål kompileres som tomme biblioteker, hvilket sikrer at øvre workspaces kan gennemføre tværplatformsjek.
- Hardware- og miljødetektering: Den fælles topologidetektering læser `cpu_capacity` for hver tilladt CPU i én samlet gennemløb, og øjebliksbilledet giver direkte den endelige Perf/Eff-klassificering (`/sys/devices/cpu_atom/cpus`-listen og `cpu_capacity`-ekstremværdier; hvis intet af dette forefindes, behandles det som Perf); `tune`-modulet afgør CPU-kvoten ved at følge forfaderkæden for denne proces' cgroup v2 `cpu.max` (eller v1 `cpu,cpuacct`-monteringens `cpu.cfs_quota_us`), og afgør lavstrømsstatus ud fra ACPI-platformens niveau eller batteristatus; `ProfileEnv` samles af `hio`'s runtime-builder og medbringer kun grundlæggende sidestørrelse og forudindstillinger, mens kvote, lavstrømsstatus og topologiøjebliksbilledet omregnes ved udledningen af `HardwareProfile`. `probe_eff_cpu_li` angiver listen over energieffektive kerner inden for samme detektering, `confine_eff_cpu` begrænser blokerende workers til denne samling, og `bind_local_numa` indstiller `MPOL_PREFERRED` på NUMA-noden for den første tilladte kerne; kaldere, der allerede har topologien, bruger i stedet `bind_local_numa_node` til direkte at angive noden. Hvis kernen ikke understøtter det, rettighederne er utilstrækkelige, eller noden ligger uden for gyldigt interval, returneres `false` uden fejl.
- Delte Linux-primitiver: topologi, ure, signalemotor, batch katalogscanning, procesafledning, delt hukommelse, filovervågning og kerne-TLS implementeres centralt i [hio_linux_sys](https://docs.rs/hio_linux_sys), og dette crate udfører kun kontraktbinding og geneksport.

## Funktionsportering

- Standardfunktioner (`uring`, `poll`): Begge backends kan vælges
- `uring` (medaktiverer `hio_uring`): `io_uring`-kompletteringscirkel og de rå ringoperationkoder i `hio_uring`
- `poll` (medaktiverer `hio_epoll`): `epoll`-klarhedscirkel
- `net` (medaktiverer `hio_posix/net`, begge `net`-backends): De to backends deler `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` og `LinuxManagedBufRaw`; `io_uring`-tabel med faste filpladser
- `tcp` (medaktiverer `net`, `hio_posix/tcp`, begge `tcp`-backends): `TcpDriver`; `io_uring`-buffercirkel til håndtering af modtagne pakker (inkl. genopfyldning ved `ENOBUFS`) og `SEND_ZC`; `epoll`-klarhedsdrift til send/modtag
- `ktls` (medaktiverer `hio_linux_sys/ktls`): Nøgleinstallation via `SOL_TLS` / `TCP_ULP`; når `tcp` også er aktiveret, implementerer `LinuxSock` `AsKtlsFd`; efter aktivering af denne funktion rapporterer `ktls_supported` detekteringsresultatet, og `install_ktls` installerer sende- og modtagerøgle via `install_ktls_stream`
- `udp` (medaktiverer `net`, `hio_posix/udp`, begge `udp`-backends): `UdpDriver`, bulk-sende og -modtagelse, `set_ttl` / `dont_frag_ok` samt ikke-blokerende hurtigsti til spidsbelastninger; `io_uring` understøtter desuden GSO/GRO-segmentering og -aggregering
- `uds` (medaktiverer `net`, `hio_posix/uds`, begge `uds`-backends): Implementering af `UdsDriver`, asynkron oprettelse af forbindelser samt send/modtag for `AF_UNIX`-stier og abstrakte sokler
- `fs` (medaktiverer `hio_posix/fs`, `hio_linux_sys/fs`, begge `fs`-backends): `LinuxFile`, `FsDriver` med læs/skriv ved fast offset, `O_DIRECT`, `fsync`/`fdatasync`, forhåndsallokering og kataloghåndtering
- `signal` (medaktiverer `hio_posix/signal`, `hio_linux_sys/signal`, begge `signal`-backends): `SignalDriver`, `LinuxSignal`; begge backends deler `sigaction`-behandlere og wake-up-deskriptorpladser
- `shm` (medaktiverer `hio_linux_sys/shm`, begge `shm`-backends): `ShmDriver` og `LinuxShm`
- `proc` (medaktiverer `hio_linux_sys/proc`, begge `proc`-backends): `ProcSpawnDriver`, `proc_spawn` og `proc_kill`
- `tty` (medaktiverer `hio_posix/tty`, begge `tty`-backends): `TtyDriver` og `PosixRawGuard`
- `watch` (medaktiverer `hio_linux_sys/watch`, begge `watch`-backends): `WatchDriver`, katalogovervågning, venten på procesafslutning, venten på rå deskriptorer samt `LinuxMountWatch` / `LinuxMountWatchHandle`

Mindst `uring` eller `poll` kræves, ellers fejler Linux-måls kompilerings. Når `fs` og `tcp` aktiveres sammen, implementerer `LinuxDriver` yderligere `SendFileDriver`: `io_uring` bruger pipe-pool `splice`, `epoll` bruger `sendfile`.

## Filsstruktur

Dette crate bevarer kun bagendevælg og portable hændelseslag; de to eventløkkers implementeringer ligger i deres respektive bagendecrates.

- `src/lib.rs`: moduleorganisering, funktionsportering og publike eksport fra crate-roden.
- `src/tune.rs`: P/E kerntype og effektivitetskerneliste, cgroup CPU-kvote, lavforbrugstilstand og NUMA-lokalt binding detektering.
- `src/select/mod.rs`: Valg af `LinuxBackend`, engangsdetektering samt kontraktvideregivelse mellem `LinuxDriver` / `LinuxWake` / `LinuxPlatform` og de forskellige handle-enummerationer; deklarative makroer som `forward!`, `forward_pair!`, `forward_async_triple!` genererer videregivelsesimplementeringer pr. variant.
- `src/select/cache.rs`: Procesniveau-cache med tre tilstande for `io_uring`-tilgængelighed (ukendt, tilgængelig, utilgængelig); alle arbejdscores deler konklusionen fra den samme detektering.
- `src/select/fut.rs`: Direkte fremsendelse af future efter backend uden et ekstra coroutine-lag, hvilket undgår endnu en pollingrunde og en duplikeret tilstandsmaskine.
- `src/select/net.rs`: De to backends deler `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw`; desuden nøgleinstallation via `AsKtlsFd` i `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Forwarder hver driverkontrakt til `io_uring` eller `epoll` efter nuværende bagende.
- Topologi, klokke, signalmotor, batchvis katalogscanning, procesafledning, delt hukommelse, filovervågning og kernel-TLS implementeres af hio_linux_sys; crate-roden geneksporterer kun `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` og kTLS-grænsefladen.
- `io_uring` færdighedsorienteret implementering (kerne ABI, ring, annullering, vågning, socket, bufferet ring og filprimitiver) ligger i [hio_uring](https://docs.rs/hio_uring).
- `epoll` klarhedsorienteret implementering ligger i [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: tværtråds wake-up, asynkron no-op og timeout-buffer-aflevering demonstration.

## Brug og interface

Følgende komplet kørbart eksempel svarer til `examples/wake_cancel.rs`:

```rust
//! Blandet vågning, asynkron no-op og timeoutbuffer-aflevering på en enkelt Linux eventløkke.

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

  /// ```rust
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Kør demonstration.
  pub fn run() -> io::Result<()> {
    // Rå no-op og timeout-slots eksisterer kun i færdighedsbaserede bagender.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Almindelige systemtråde holder ikke en ring, og kan derfor kun hæve hændelsessætning.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asynkron no-op gennemføres via den samme løkke.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timeout holder buffere aktive, og ved udløb levereres de tilbage som de er.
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

### Bagendevælg

- `LinuxBackend::Auto` detekterer automatisk som standard: miljøvariabel `HIO_LINUX_BACKEND` har højeste forrang, derefter læses `/proc/sys/kernel/io_uring_disabled`, og til sidst valideres med en enkelt reel `io_uring_setup`; vellykket oprettet ring bruges direkte uden at oprette en ekstra detekteringsring.
- `HIO_LINUX_BACKEND` accepterer `auto`, `uring`, `io_uring`, `epoll` og `poll`, andre værdier returnerer `InvalidInput`.
- `LinuxDriver::with_backend` kan eksplicit tvinge bagende; forespørgsel af ikke-kompileret bagende returnerer `Unsupported`.
- `LinuxDriver::backend` returnerer det faktisk brugte `IoUring` eller `Epoll`.
- `LinuxPlatform::new_driver` er ækvivalent med `LinuxDriver::new`, bruger automatisk tilstand.

### Grundlæggende driver og tværkerne wake-up

- `LinuxPlatform` implementerer `Platform` og opretter via `new_driver` en `Rc<LinuxDriver>` bundet til den aktuelle tråd samt et tværtråds-`LinuxWake`.
- `LinuxDriver` implementerer `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) og tilbyder `cfg`, `live_slot_cnt`, `as_uring` og `as_epoll`. Færdiggørelsesmetoder og løkkeobservatormetoder (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) hører til den konkrete løkke og kaldes, efter at `UringDriver` er hentet via `as_uring()`.
- `LinuxWake` implementerer `RemoteWake`, `wake` er til almindelige tråde, `wake_from_core` bruger beskedringens direkte levering når kaldtråden holder driveren og begge ender er `io_uring`, ellers falder tilbage til `eventfd`.

### Topologiopdagelse og ur

- `LinuxTopo` implementerer `Topology` og læser system-CPU'er, NUMA-noder, hypertrådsgrupper og cpuset/cgroup-begrænsninger samt tilbyder kerne-afhængighedsbinding.
- `LinuxClock` implementerer `Clock`; `mono_now_ns` returnerer monoton nanosekunds-tidsstempel.
- `platform::IS_NATIVE` angiver om den aktuelle build er Linux-platform-rettet.

### Generelle sokler og faste filtabeller

Kræver `net`-funktion aktiveret.

- `UnboundSock` kapsler en endnu ikke bundet til en specifik eventløkke underliggende socket-deskriptor (implementerer `AsRawFd` og `AsFd`, `domain` / `sock_type` undersøger protokolfamilie og type), kan migreres til målkerne via `sock_adopt`.
- `LinuxSock` består af `io_uring`- eller `epoll`-variant, tilbyder `raw_fd`, `domain`, `sock_type` og `detach_fd`; `io_uring`-varianten har også faste filslottes indeks `fixed_idx`, der ved eigenhedsafslutning automatisk afregistrerer slotten og lukker deskriptoren.
- `LinuxBufPool`, `LinuxManagedBuf` og `LinuxManagedBufRaw` tilbyder modtagelsesbuffere administreret efter sidearenaer og observerer `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` og `mapped_byte_cnt`; de kan desuden direkte `alloc`-e en lejet blok (returnerer `IoResult`). Når `tcp` samtidig aktiveres, har `io_uring`-varianten yderligere `pbuf_active`, `pbuf_inc` og `enobuf_cnt`; de tre observationer returnerer `None` på `epoll`-puljen (klarstyringen backend har ingen provided buffer ring), mens færdiggørelsespuljen altid returnerer konkrete værdier; `epoll`-varianten lejer efter behov baseret på kernelens byteanvisninger.
- Begge bagender af `LinuxDriver` implementerer `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, default `sock_drop`); faste filtabelovervågning (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) returnerer nul under `epoll`.

### TCP-overførsel og kernekryptering

- Når `tcp`-funktion er aktiveret, implementerer `LinuxDriver` `TcpDriver` med `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO-forbindelsesunderstøttelse), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- Når `tcp` og `ktls` aktiveres samtidig, eksporteres konstanterne `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION` og `TLS_CIPHER_*` samt strukturerne i `TlsCryptoInfo`-serien. `LinuxSock`-implementeringen af `AsKtlsFd` rapporterer cacheresultatet af `probe_kernel_tls` via `ktls_supported`, og `install_ktls` indsprøjter sende- og modtagenøgler efter at have afvist ikke-streaming-håndtag via `install_ktls_stream`.

### UDP-parti og segmentaggregering

Kræver `udp`-funktion aktiveret.

- `LinuxDriver` implementerer `UdpDriver`, herunder synkron konfiguration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynkron modtagelse og afsendelse af enkelt- og batchpakker (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) samt ikke-blokerende hurtigstier (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Den øvre grænse for en enkelt batch bestemmes af batchkapaciteten, mens den øvre grænse for belastningen i en enkelt GSO-pakke konvergerer mod 65507 byte for IPv4 og 65487 byte for native IPv6 (hvis sondingen af `gso_max_seg` mislykkes eller nedgraderes, returneres 1). Når kernelen ikke understøtter `UDP_SEGMENT` eller rapporterer en grænseoverskridelse, opdeles data automatisk, eller afsendelsen skifter til `sendmmsg`-stien.

### Unix-domænesokler

Kræver `uds`-funktion aktiveret.

- `LinuxDriver` implementerer `UdsDriver` med `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`; understøtter sti- og abstrakte navnerum-sokler.

### Filoperationer og nul-kopieringssending

- Når `fs`-feature er aktiveret, eksporteres `LinuxFile` (`raw_fd` og `AsRawFd`), `LinuxDriver` implementerer `FsDriver`, `Cap::direct_io` er sand, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (under `io_uring` går `SyncMode::Data` og `SyncMode::Barrier` via `IORING_FSYNC_DATASYNC`, under `epoll` svarer til `fdatasync`, `SyncMode::Full` går via `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Når `fs` og `tcp` aktiveres sammen, implementerer `LinuxDriver` `SendFileDriver::send_file_raw`: `io_uring` cacherer kernen indre parvis pipe og transporterer filområder asynkront til streamende socket via `splice`, `epoll` bruger i stedet `sendfile(2)` til at udføre den samme zero-copy-sending.
- `io_uring` understøtter faste buffere: `register_buf_li` registrerer `IORING_REGISTER_BUFFERS` med `IoSliceRaw`-liste, `file_read_fixed_at` og `file_write_fixed_at` bruger slottes indeks til `READ_FIXED` / `WRITE_FIXED`, undgåer side-låse-omkostningerne for hver overførsel; `unregister_buf_li` afregistrerer, og driver-afslutning afregistrerer også automatisk før lukning af ringen.
- `register_buf_li` er en `unsafe`-metode: i registreringsperioden skal bufferadresser og længde forblive gyldige, må ikke frigøres eller omallokeres. `epoll`-bagenden har ingen fast bufferetabel, registrering returnerer `Unsupported`, afregistrering er en no-op.

### Ikke-Linux kryds-build

Under ikke-Linux-mål eksporteres der ingen drivere, netværk eller filtyper, crate-kroppen er tom, hvilket sikrer at øvre workspaces kan gennemføre tværplatformskompile og -check på macOS, Windows osv.

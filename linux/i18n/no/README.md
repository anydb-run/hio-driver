# hio_linux

Linux-bakken for hio-runtime. Tilbyr både en `io_uring`-fullføringsbasert eventløkke og en `epoll`-readybasert eventløkke, og gir enkeltkjerne-utføringssløyfen topologideteksjon, tråddvers oppvåkning, fikserte filslott, TCP, kjerne-TLS, UDP-batching og segmentagregasjon, Unix-domainsokler samt asynkrone filprimitiver.

En utgivelse velger automatisk backend basert på kjøringsmiljø: nyere kjerner bruker `io_uring`, eldre kjerner eller begrensede containere faller tilbake til `epoll`. Begge eventløkkene deler samme sett med offentlige typer; `LinuxDriver` og de enkelte handler er enumerasjoner av kompileringsfase-backend, slik at protokollagget ikke trenger å kjenne til faktisk implementasjon.

Fullføringsbaserte kjerneforespørsler holder i buffere og beskrivningsstatus inntil de returneres, mens vanlige systemtråder ikke tilhører noen ring. `hio_linux` fester ringens instans, aktive slott og bufferpool til en enkeltarbeidskjerne, og deler kun oppvåkningshandleren `LinuxWake` tråddvers. Oppvåkning foregår foretrukket via et delt atomt våkent flagg; arbeidskjerne i samme prosess kan levere fullføringshendelser direkte via meldingsringen.

## Kjerneegenskaper

- Automatisk dual-backend-tilpasning: `LinuxBackend` skiller mellom automatisk, tvungen `io_uring` og tvungen `epoll`. Automatisk modus lagrer deteksjonsresultatet i en prosessnivå tre-tilstands-cache (ukjent, tilgjengelig, utilgjengelig). Ved ukjent: først sjekkes `io_uring_disabled`, deretter bygges faktisk ring; vellykket registrering markerer tilgjengelig, evneavvisning markerer utilgjengelig. Ved tilgjengelig: ring bygges direkte; om deaktivert under kjøring endres til utilgjengelig. Ved utilgjengelig: går direkte til `epoll`. Midlertidig resursmangel faller tilbake uten å endre cache.
- Ved feil faller tilbake: når `io_uring_setup` returnerer `ENOSYS`, `EPERM`, `EACCES` eller `EINVAL` registreres det som permanent utilgjengelig og byttes til `epoll`. Systemer med `io_uring_disabled=2` utfører ikke deteksjon. Feil utover midlertidig mangel overføres opp uendret og cachees ikke.
- Handler gir øyeblikkelig feil ved backendkryss: å gi en socket eller fil fra en `epoll`-løkke til `io_uring`-driveren gir `InvalidInput` og berører ikke deskriptor som ikke tilhører den aktuelle løkken.
- Null-innkapsling av kjernegrunnleggingsgrensesnitt: inngangsrekkeposter, utførelsesrekkeposter og felles ringhode er byte-for-byte kartlagt etter kjerne-ABI, validert ved kompileringstids størrelse- og offset-assertjoner, uten tredjeparts-innkapslingsbibliotek.
- Gradvis funksjonsforhandling: ringinitiering trekker tilbake `EINVAL`-flagg etter kjernens versjonsstøtte, operaskode-detektering og ringbeskriverregistrering aktiveres på best tilgjengelige nivå og faller tilbake til den generelle stien ved manglende støtte.
- Hybrid tværkjern-oppvåkning: `LinuxWake` inneholder våkenhetsflagg, `eventfd` og mottakers ringbeskriver; når mottakerkjernen ikke er i dvale utløses ingen systemsjikkal, tværarbeidskjern-oppvåkning foregår prioritert via `IORING_OP_MSG_RING` nullhåndter-levering, vanlige tråder faller tilbake til `eventfd`.
- Asynkron avbrytelse og foreldreløs gjenvinning: `OpFuture` overdrar bufferopphav til slottekstrakt og legger inn asynkron avbrytelse i kø når en aktiv tilstand forkastes, deretter frigjøres buffere, buffer-ringlån eller ny mottatt beskriver etter kjernens forsinkede retur.
- Énkel innsending og vent: oppvåkspolling og bufferede innsendinger går inn i kjernen via samme `submit_and_wait(1, ...)`, slik at venterunden ikke lenger må betale et ekstra systemkall for innsendingen.
- Gjenbruk av midlertidige buffere: Korte stisoppgivelser og små spred-samle-operasjoner deler `ScratchPool` i driveren, stibuffer og `iovec`-tabeller gjenbrukes mellom runder, og gjenvinnes tråkkontrollert når ledig, inntil beholdningsgrensen.
- Énkel sporeoppslag: Fullføringshendelser bruker én `get_checked_mut` for samtidig å validere generasjon og hente sporet; frigitte eller utgåtte fullføringer forkastes direkte uten gjentatt tabellslags.
- Synkron frigjøring: `LinuxFile` og `LinuxSock` deler en enkelkjernet `Rc<OwnedFd>`, hver pågående operasjon holder en klon; `Drop` frigjør via standard `file_drop` / `sock_drop` avbrytningssikkert på kallertråden, uten å stille opp oppgaver i køen.
- Betinget lediggjenvinning: `has_dirty_reclaim` settes kun til sann når slaben har gjenvinnbare sider, en gjenvinningshakk er registrert, eller den midlertidige bufferen overskrider beholdningsgrensen, slik at ledigsløyka kan blokkere uende langt uten å spenke.
- Ortogonale funksjonskutt: `uring`, `poll` samt `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` kompileres hver for seg med uavhengig gatering; ikke-Linux-mål kompileres til tom library, slik at øverste workspace kan fullføre cross-plattform-sjekk.
- Maskinvare- og miljødeteksjon: Den felles topologideteksjonen leser `cpu_capacity` for hver tillatt CPU i én og samme gjennomgang. Øyeblikksbildet gir direkte den endelige Perf/Eff-klassifiseringen (listen `/sys/devices/cpu_atom/cpus` og ekstremverdiene for `cpu_capacity`; dersom ingen av delene inneholder informasjon, regnes det som Perf). `tune`-modulen avgjør CPU-kvoten ved å følge forfedrekjeden til `cpu.max` i prosessens cgroup v2 (eller `cpu.cfs_quota_us` under v1-monteringene `cpu,cpuacct`), og avgjør lavstrømsmodus ut fra ACPI-plattformens effektnivåer eller batteristatus. `ProfileEnv` settes sammen av `hio`-kjørebildets konstruktør og inneholder bare grunnleggende sidestørrelse og forhåndsinnstillinger. Kvote, lavstrømsmodus og topologiøyeblikksbilder omregnes ved utledningen av `HardwareProfile`. `probe_eff_cpu_li` leverer en liste over energieffektive kjerner i én og samme deteksjon. `confine_eff_cpu` begrenser blokkerende arbeidere til denne mengden. `bind_local_numa` setter `MPOL_PREFERRED` på NUMA-noden til den første tillatte kjernen; kallere som allerede har topologien, bruker i stedet `bind_local_numa_node` til å angi noden direkte. Dersom kjernen ikke støtter funksjonen, rettighetene er utilstrekkelige eller noden ligger utenfor gyldig område, returneres `false` uten at operasjonen mislykkes.
- Delte Linux-primitiver: topologi, klokke, signalmotor, batchkatalogskanning, prosessavledelse, delt minne, filvakt og kjerne-TLS implementeres sentralt i [hio_linux_sys](https://docs.rs/hio_linux_sys); denne crate-en gjør kun kontraktbinding og gjeneksport.

## Funksjonsportering

- Standardfunksjoner (`uring`, `poll`): Begge backendene kan velges
- `uring` (inkluderer aktivering av `hio_uring`): `io_uring`-slutningssirkelen og konstantene for rå ringoperasjoner i `hio_uring`
- `poll` (inkluderer aktivering av `hio_epoll`): `epoll`-klarhetssirkelen
- `net` (inkluderer aktivering av `hio_posix/net` og begge `net`-backendene): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` og `LinuxManagedBufRaw` som deles av begge backendene; tabell for faste filspor i `io_uring`
- `tcp` (inkluderer aktivering av `net`, `hio_posix/tcp` og begge `tcp`-backendene): `TcpDriver`; `io_uring`-ring for vertskap for mottakspakker (inkludert gjenfylling ved `ENOBUFS`) og `SEND_ZC`, mens `epoll`-klarhetsdriften håndterer både sending og mottak
- `ktls` (inkluderer aktivering av `hio_linux_sys/ktls`): installasjon av nøkler via `SOL_TLS` / `TCP_ULP`; når `tcp` også er aktivert, implementerer `LinuxSock` `AsKtlsFd`. Etter aktivering av denne funksjonen rapporterer `ktls_supported` deteksjonsresultatet, og `install_ktls` installerer sende- og mottaksnøkler via `install_ktls_stream`
- `udp` (inkluderer aktivering av `net`, `hio_posix/udp` og begge `udp`-backendene): `UdpDriver`, massevis av sending og mottak, `set_ttl` / `dont_frag_ok` samt en blokkeringsfri hurtigsti for pulser; `io_uring` tilbyr dessuten GSO/GRO-segmentering og -aggregering
- `uds` (inkluderer aktivering av `net`, `hio_posix/uds` og begge `uds`-backendene): implementasjon av `UdsDriver` samt asynkron oppretting av forbindelser og sending/mottak for `AF_UNIX`-stier og abstrakte sokler
- `fs` (inkluderer aktivering av `hio_posix/fs`, `hio_linux_sys/fs` og begge `fs`-backendene): `LinuxFile`, punktbestemte lesing og skriving i `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, forhåndsallokering og kataloghåndtering
- `signal` (inkluderer aktivering av `hio_posix/signal`, `hio_linux_sys/signal` og begge `signal`-backendene): `SignalDriver` og `LinuxSignal`; begge backendene deler `sigaction`-behandlere og spor for vekkedeskriptorer
- `shm` (inkluderer aktivering av `hio_linux_sys/shm` og begge `shm`-backendene): `ShmDriver` og `LinuxShm`
- `proc` (inkluderer aktivering av `hio_linux_sys/proc` og begge `proc`-backendene): `ProcSpawnDriver`, `proc_spawn` og `proc_kill`
- `tty` (inkluderer aktivering av `hio_posix/tty` og begge `tty`-backendene): `TtyDriver` og `PosixRawGuard`
- `watch` (inkluderer aktivering av `hio_linux_sys/watch` og begge `watch`-backendene): `WatchDriver`, katalogovervåking, venting på prosessavslutning, venting på råe deskriptorer samt `LinuxMountWatch` / `LinuxMountWatchHandle`

Minst én av `uring` eller `poll` må være aktivert, ellers mislykkes Linux-målkompileringen. Ved samtidig aktivering av `fs` og `tcp` implementerer `LinuxDriver` i tillegg `SendFileDriver`: `io_uring` bruker pipepool `splice`, `epoll` bruker `sendfile`.

## Filsammensetning

Denne crate-en beholder kun backendvalg og portabel handler-lag; implementasjonene av de to eventløkkene ligger i sine respektive backend-crate.

- `src/lib.rs`: modulorganisasjon, funksjonsportering og crate-rot offentlige eksporter.
- `src/tune.rs`: P/E-kjernetyper og energieffektive kjerneliste, cgroup CPU-kvotter, lavstrømstilstand og NUMA-lokal binding deteksjon.
- `src/select/mod.rs`: valg av `LinuxBackend`, engangsdeteksjon samt kontraktvidersending for `LinuxDriver` / `LinuxWake` / `LinuxPlatform` og de ulike handle-enumene; deklarative makroer som `forward!`, `forward_pair!` og `forward_async_triple!` genererer vidersendingsimplementasjoner etter variant.
- `src/select/cache.rs`: prosessnivå-cache med tre tilstander for tilgjengeligheten til `io_uring` (ukjent, tilgjengelig, utilgjengelig); alle arbeidskjerner deler resultatet fra én og samme deteksjon.
- `src/select/fut.rs`: fremtidige operasjoner sendes direkte til backenden uten et ekstra korutinnpakningslag, noe som sparer én ekstra pollingrunde og unngår en duplisert tilstandsautomat.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool` og `LinuxManagedBuf` / `LinuxManagedBufRaw` som deles av begge backendene, samt installasjon av `AsKtlsFd`-knappen i `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: videresender de enkelte driverkontrakter til `io_uring` eller `epoll` basert på gjeldende backend.
- Topologi, klokke, signalmotor, massevisning av kataloger, prosessavledning, delt minne, filovervåking og kjerner TLS implementeres av hio_linux_sys. Crate-rotten eksporterer bare `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` og kTLS-grensesnittet på nytt.
- `io_uring`-fullføringsbasert implementasjon (kjerne-ABI, ring, avbrudd, oppvåkning, sokler, buffer-ring og filprimitiver) finnes i [hio_uring](https://docs.rs/hio_uring).
- `epoll`-readybasert implementasjon finnes i [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: tværtråds oppvåkning, asynkron tomoperasjon og timeout buffer returnering demonstrasjon.

## Bruk og grensesnitt

Følgende fullt kjørbar tilsvarende er `examples/wake_cancel.rs`:

```rust
//! Blandet oppvåkning, asynkron nulloperasjon og timeout-bufferreturnering på en enkelt Linux-eventløkke.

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

  /// io_uring-løkke.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Kjør demonstrasjon.
  pub fn run() -> io::Result<()> {
    // Rå nulloperasjon og timeout-slott finnes kun i fullføringsbackend.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Vanlige systemtråder holder ikke i ringen, og kan derfor bare øke hendelsesantallet.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asynkron nulloperasjon fullføres via samme løkke.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timeout holder bufferen i live; den returneres uendret ved utløp.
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

### Backendvalg

- `LinuxBackend::Auto` utfører automatisk deteksjon som standard: miljøvariabelen `HIO_LINUX_BACKEND` har foretrekk, dernest leses `/proc/sys/kernel/io_uring_disabled`, og til slutt verifiseres med en ekte `io_uring_setup`; vellykket etablert ring settes i bruk direkte uten å lage ekstra deteksjonsring.
- `HIO_LINUX_BACKEND` godtar `auto`, `uring`, `io_uring`, `epoll` og `poll`; andre verdier returnerer `InvalidInput`.
- `LinuxDriver::with_backend` kan eksplicit tvunge backend; å be om backend som ikke er kompillt inn returnerer `Unsupported`.
- `LinuxDriver::backend` returnerer faktisk brukt `IoUring` eller `Epoll`.
- `LinuxPlatform::new_driver` er ekvivalent med `LinuxDriver::new` og bruker automatisk modus.

### Basisdriver og tværkjern oppvåkning

- `LinuxPlatform` implementerer `Platform`, og via `new_driver` oppretter en `Rc<LinuxDriver>` bundet til gjeldende tråd og en `LinuxWake` som kan overleses tvers over tråder.
- `LinuxDriver` implementerer `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) og tilbyr `cfg`, `live_slot_cnt`, `as_uring` og `as_epoll`. Ferdigstillingsmetodene og løkkeobservasjonsmetodene (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) tilhører den konkrete løkken og kalles etter at `UringDriver` er hentet med `as_uring()`.
- `LinuxWake` implementerer `RemoteWake`; `wake` er for vanlige tråder, mens `wake_from_core` foretrekker direkte meldingsring-levering når kallertråden holder i driveren og begge ender er `io_uring`, ellers faller tilbake til `eventfd`.

### Topologiutforsking og klokket

- `LinuxTopo` implementerer `Topology`, leser system-CPU, NUMA-noder, hypertråds grupper og cpuset/cgroup restriksjoner, og tilbyr kjernaffinitetsbinding.
- `LinuxClock` implementerer `Clock`, `mono_now_ns` returnerer monoton nanosekund tidsstempel.
- `platform::IS_NATIVE` indikerer om gjeldende byggeretning er for Linux-plattform.

### Generelle sokler og fast filtabell

Krever aktivert `net` funksjon.

- `UnboundSock` kapsler en underliggende sokledeskriptor som ennå ikke er bundet til en bestemt eventløkke (implementerer `AsRawFd` og `AsFd`; `domain` / `sock_type` avdekker protokollfamilie og type) og kan migreres til mål kjerne via `sock_adopt`.
- `LinuxSock` består av `io_uring`- eller `epoll`-variant og tilbyr `raw_fd`, `domain`, `sock_type` og `detach_fd`; `io_uring`-varianten har i tillegg fiksert filslott-indeks `fixed_idx`, som ved eierskapsdekonstruksjon automatisk avregistrerer slottet og lukker deskriptoren.
- `LinuxBufPool`, `LinuxManagedBuf` og `LinuxManagedBufRaw` tilbyr mottaksbuffer som administreres etter sidearenaer, og lar deg observere `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` og `mapped_byte_cnt`. Du kan direkte `alloc`-e en leid buffer (returverdien er `IoResult`). Når `tcp` også er aktivert, har io_uring-varianten i tillegg `pbuf_active`, `pbuf_inc` og `enobuf_cnt`. De tre observasjonene returnerer `None` på epoll-buffertanken (en ferdigstilt backend har ingen provided buffer ring), mens ferdigstillingsbuffertanken alltid returnerer konkrete verdier. epoll-varianten leier buffer ved behov basert på kjernens bytevarsler.
- Begge `LinuxDriver`-backend implementerer `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, standard `sock_drop`); fiksert filtabell-observasjon (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) returnerer null under `epoll`.

### TCP-overføring og kjernekryptering

- Når `tcp`-funksjonen er aktivert, implementerer `LinuxDriver` `TcpDriver`, som omfatter `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (støtter TFO-oppkobling), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- Når både `tcp` og `ktls` er aktivert, eksporteres konstantene `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION` og `TLS_CIPHER_*`, i tillegg til strukturrekkene i `TlsCryptoInfo`. `AsKtlsFd`-implementasjonen i `LinuxSock` rapporterer hurtigbufferresultatet fra `probe_kernel_tls` via `ktls_supported`, og `install_ktls` injiserer sende- og mottaksnøkler etter å ha avvist ikke-strømhandlede objekter via `install_ktls_stream`.

### UDP-brosingering og segmentaggregering

Krever aktivert `udp` funksjon.

- `LinuxDriver` implementerer `UdpDriver`, som omfatter synkron konfigurasjon (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynkron mottak og sending av enkeltpakker og partier (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) samt hurtigstier uten blokkering (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Den øvre grensen for et enkelt parti bestemmes av partikapasiteten. Den øvre grensen for lasten i en enkelt GSO-pakke konvergerer etter protokollfamilie til 65507 byte for IPv4 og 65487 byte for opprinnelig IPv6 (hvis sondingen av `gso_max_seg` mislykkes eller nedgraderes, returneres 1). Hvis kjernen ikke støtter `UDP_SEGMENT` eller rapporterer en feil fordi grensen overskrides, deles pakken automatisk opp eller overgang gjøres til `sendmmsg`-stien for sending.

### Unix-domnesokler

Krever aktivert `uds` funksjon.

- `LinuxDriver` implementerer `UdsDriver`, som tilbyr `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`, med støtte for stier og abstrakte navnerom-sokler.

### Filoperasjoner og nullkopierings-sending

- Når `fs`-egenskapen er aktivert eksporteres `LinuxFile` (`raw_fd` og `AsRawFd`); `LinuxDriver` implementerer `FsDriver`: `Cap::direct_io` er sann, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (under `io_uring` går `SyncMode::Data` og `SyncMode::Barrier` via `IORING_FSYNC_DATASYNC`, under `epoll` tilsvarer `fdatasync`; `SyncMode::Full` går via `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standard `file_drop`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Ved samtidig aktivering av `fs` og `tcp` implementerer `LinuxDriver` `SendFileDriver::send_file_raw`: `io_uring` buffrer parvise røyr innenfor kjernen og flytter asynkront filintervall til stream-sokler via `splice`; `epoll` bruker i stedet `sendfile(2)` for samme zero-copy-sending.
- `io_uring` støtter fikserte buffere: `register_buf_li` registrerer `IORING_REGISTER_BUFFERS` med en `IoSliceRaw`-liste; `file_read_fixed_at` og `file_write_fixed_at` går via slott-indeks `READ_FIXED` / `WRITE_FIXED`, noe som sparer side-sperringskostnad per overføring; `unregister_buf_li` avregistrerer, og driverdekonstruksjon avregistrerer også automatisk før ringen lukkes.
- `register_buf_li` er en `unsafe`-metode: bufferens adresse og lengde må forblide gyldige i registreringsperioden og kan ikke frigjøres eller tildeles på nytt. `epoll`-backend har ingen fiksert buffer-tabell; registrering returnerer `Unsupported` og avregistrering er en tomoperasjon.

### Ikke-Linux kryssbygger

For ikke-Linux-mål eksporteres ingen driver-, nett- eller filtyper; crate-kroppen er tom, slik at øverste workspace kan fullføre cross-plattform-kompilering og -sjekk i miljøer som macOS, Windows osv.

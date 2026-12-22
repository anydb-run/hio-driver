# hio_linux

Bakeenden til hio-runtime for Linux, som samtidig gjev både ei `io_uring`-fullføringsbasert hendingsløype og ei `epoll`-klarheitsbasert hendingsløype, og som gjev den enkelskjotna kjøreløypa tilgang til topologistudiar, trådkryssande vakking, faste filslotter, TCP, kjern-TLS, UDP-part med segmenteringsaggregering, Unix-domènesokklar og asynkrone filprimitivar.

Ein utgjeving vel automatisk bakeende etter kjørsmiljø: nyare kjernar går via `io_uring`, eldre kjernar eller begrensa container faller tilbake til `epoll`. Dei to løypane delar same sett med offentlege typar; `LinuxDriver` og alle hankelar er enumnerasjone for bakeende, fastsett ved kompilerings-tid, og protokollaglettre treng ikkje vite kva implementasjon som faktisk er i bruk.

Fullføringsbaserte kjernforespurningar held buffer og deskriptorstatus inntil dei vender tilbake, medan vanlege systemtrådar ikkje tilhøyrer nokon ring. `hio_linux` festar ringsinstans, pågåande slotter og bufferpulje til éin arbeidskjarnar, og delar berre vakkehankelen `LinuxWake` over trådar; vakkingar går med høgste prioritet via eit delt atomar vakenflagg, og arbeidskjarnar i same prosess kan levere fullføringshendings direkte via meldingsrings.

## Kjerneeigenskapar

- Automatisk tilpassing av to bakeende: `LinuxBackend` skil automatisk, tvinga `io_uring` og tvinga `epoll`; automatisk modus lagrar utforskingskonklusjon i ein prosessnivå-trestats cache (ukjent, tilgjengeleg, utilgjengeleg). Når ukjent: først sjekke `io_uring_disabled`, deretter opprette ein ring i praksis; suksess blir merkt tilgjengeleg, kapasitetavslag blir merkt utilgjengeleg. Når tilgjengeleg: ringen opprettast direkte; dersom deaktivert under kjøring, endrast merket til utilgjengeleg. Når utilgjengeleg: går direkte via `epoll`. Midlertidig ressursmangel gir berre tilbakesving og endrar ikkje cache.
- Feilslag gir umiddelbar tilbakesving: når `io_uring_setup` gjev `ENOSYS`, `EPERM`, `EACCES` eller `EINVAL`, blir det merkt permanent utilgjengeleg og bytt over til `epoll`; system med `io_uring_disabled=2` blir ikkje utforska. Andre feil enn midlertidig mangel kastast upåverka og blir ikkje cachea.
- Hankelar over bakeende gir umiddelbar feil: å gje ei `epoll`-løype-sokkel eller fil til ein `io_uring`-driver gjev `InvalidInput`, og rører ikkje deskriptorar som ikkje tilhøyrer den løypa.
- Utan innkapsla kjernegrensesnitt: innsendingsskogposter, fullføringskogposter og delte ringhodes blir bytemappa etter kjernens ABI og verifisert med kompileringsstørrelsar og offset-assertjonar, utan tredjeparts-innkapslingsbibliotek.
- Gradvis eigenskapsforhandling: ringeinitering trekker tilbake `EINVAL`-flagg etter kjernaversjonssupport; operatorkode-sonding og ringdeskriptorregistrering blir aktiverte på beste mogeleg måte og trekkjast tilbake til den generelle stien når dei manglar.
- Blanda vakking mellom kjernar: `LinuxWake` held vakteflagg, `eventfd` og målringdeskriptor; når målkjernen ikkje er i dvale, blir inga systemkall utløyst, mellom arbeidskjernar vert nullhandtlevering via `IORING_OP_MSG_RING` prioritert, og vanlege trådar fell tilbake til `eventfd`.
- Asynkron annullering og gjenvinning av foreldralause objekt: når `OpFuture` i aktiv tilstand blir forkasta, overleveres eigarskapen til bufer til slotkonteksten og asynkron annullering blir sett i køen; etter at kjernen seinare returnerer, blir bufer, bufferringlån eller nyopptatte skildarar frigjorde.
- Enkel sending-venting: oppvakningspolling og midlagra sending går inn i kjernen med same `submit_and_wait(1, ...)`, og venterunden kostar ikkje lenger eit ekstra systemkall for sendinga.
- Gjenbruk av midlærbuffar: kortveg-opening og små scatter-gather deler `ScratchPool` i drivaren, veggbuff og `iovec`-tabell gjenbrukast over rundane, og ved inaktivitet gjenvinnast trøgt med haldgrense som tak.
- Éin enkelt sledd-søk: fullføringshendingar brukar eitt `get_checked_mut` for å samstundes verifisere generasjon og hente sleddet; allereie frigitte eller utgåtte fullføringer kastast rett ut utan att-søk i tabellen.
- Synkron destruksjon: `LinuxFile` og `LinuxSock` deler ein kjernes `Rc<OwnedFd>`, aktive operasjonar hald kvar sine klonar; `Drop` via standard `file_drop` / `sock_drop` frigir avbrotssikkert i kallelstraaden utan å køberre oppgåver.
- Vilkårsstyrt inaktiv gjenvinning: `has_dirty_reclaim` verð sann berre når slab har gjenvinnbare sider, eit gjenvinningshøke er registrert, eller midlærbuffen overstig haldgrensen, slik at spenningssyklus kan blokkere i uendeleg tid utan å spenne.
- Ortogonal trekkdelar: `uring`, `poll` og `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` er kvar for seg port-kompilert; mål utan Linux kompilarast som tom bibliotek, og sikrar at øvre arbeidsområde kan fullføre tverrplattformssjekk.
- Maskinvare- og miljødetektering: Den delte topologidetekteringa les `cpu_capacity` for kvar tillaten CPU i same gjennomløp, og øyeblikksbiletet gjev den endelege Perf/Eff-klassifiseringa direkte (liste over `/sys/devices/cpu_atom/cpus` og ekstremverdiane for `cpu_capacity`; dersom ingenting finst, blir det rekna som Perf); `tune`-modulen følgjer forfedre-kjeda til `cpu.max` i cgroup v2 for denne prosessen (eller `cpu.cfs_quota_us` under v1-monteringa av `cpu,cpuacct`) for å avgjere CPU-kvoten, og fastsetjer låg-effektmodus ut frå ACPI-plattformnivå eller batteristatus; `ProfileEnv` blir sett saman av `hio`-kjørebildaren og ber berre med grunnleggjande sidestorleik og førehandsinnstillingar, medan kvote, låg-effektmodus og topologiøyeblikksbilete blir omrekna ved utleiing av `HardwareProfile`. `probe_eff_cpu_li` gjev ei liste over energieffektive kjernar i same detektering, `confine_eff_cpu` avgrensar blokkerande workerar til denne mengda, og `bind_local_numa` set `MPOL_PREFERRED` på NUMA-noden til den første tillatne kjernen; kallarar som allereie har topologien, bruker i staden `bind_local_numa_node` til å spesifisere noden direkte; dersom kjernen ikkje støttar det, rettane er utilstrekkelege eller noden ligg utanfor området, blir `false` returnert utan feil.
- Felles Linux-primitivar: topologi, klokkar, signalmotor, partvis katalogskanning, prosessfødsla, delt minne, filovervakings og kjern-TLS er sentralt implementerte i [hio_linux_sys](https://docs.rs/hio_linux_sys); denne crate-er gjer berre avtalebinding og gjennomeksport.

## Eigenskapskontroll

- Standardfunksjonalitet (`uring`, `poll`): To backendar kan veljast
- `uring` (samstundes med at `hio_uring` blir aktivert): Fullføringsbasert sirkel for `io_uring` og råe ringoperasjonskoder i `hio_uring`
- `poll` (samstundes med at `hio_epoll` blir aktivert): Klaringsbasert sirkel for `epoll`
- `net` (samstundes med at `hio_posix/net` og begge `net`-backendane blir aktiverte): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` og `LinuxManagedBufRaw` som begge backendane deler; fast filslotttabell for `io_uring`
- `tcp` (samstundes med at `net`, `hio_posix/tcp` og begge `tcp`-backendane blir aktiverte): `TcpDriver`; `io_uring` med ringbuffer-styring for mottak av pakkar (inkludert gjenfylling ved `ENOBUFS`) og `SEND_ZC`; klaringsbasert sending og mottak med `epoll`
- `ktls` (samstundes med at `hio_linux_sys/ktls` blir aktivert): Nøkkelinstallasjon via `SOL_TLS` / `TCP_ULP`; når `tcp` òg er aktivert, implementerer `LinuxSock` `AsKtlsFd`; etter at denne funksjonaliteten er aktivert, rapporterer `ktls_supported` detekteringsresultatet, og `install_ktls` installerer sende- og mottaksnøkklar gjennom `install_ktls_stream`
- `udp` (samstundes med at `net`, `hio_posix/udp` og begge `udp`-backendane blir aktiverte): `UdpDriver`, massesending og -mottak, `set_ttl` / `dont_frag_ok` og ikkje-blokkerande hurtigveg for spurtar; `io_uring` har dessutan GSO/GRO-segmentering og -aggregering
- `uds` (samstundes med at `net`, `hio_posix/uds` og begge `uds`-backendane blir aktiverte): Implementeringa av `UdsDriver`, samt asynkron oppretting av samband og sending/mottak for `AF_UNIX`-stiar og abstrakte sokkar
- `fs` (samstundes med at `hio_posix/fs`, `hio_linux_sys/fs` og begge `fs`-backendane blir aktiverte): `LinuxFile`, positionsbasert lesing og skriving med `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, førehandsallokering og kataloghandtering
- `signal` (samstundes med at `hio_posix/signal`, `hio_linux_sys/signal` og begge `signal`-backendane blir aktiverte): `SignalDriver` og `LinuxSignal`; begge backendane deler `sigaction`-handterarar og spor for vekkingdeskriptorar
- `shm` (samstundes med at `hio_linux_sys/shm` og begge `shm`-backendane blir aktiverte): `ShmDriver` og `LinuxShm`
- `proc` (samstundes med at `hio_linux_sys/proc` og begge `proc`-backendane blir aktiverte): `ProcSpawnDriver`, `proc_spawn` og `proc_kill`
- `tty` (samstundes med at `hio_posix/tty` og begge `tty`-backendane blir aktiverte): `TtyDriver` og `PosixRawGuard`
- `watch` (samstundes med at `hio_linux_sys/watch` og begge `watch`-backendane blir aktiverte): `WatchDriver`, overvaking av katalogar, venting på prosessavslutting, venting på råe deskriptorar og `LinuxMountWatch` / `LinuxMountWatchHandle`

Minst `uring` eller `poll` er nødvendig; ellers feilar Linux-målet ved kompilering. Når både `fs` og `tcp` er slått på, implementerer `LinuxDriver` i tillegg `SendFileDriver`: `io_uring` går via pipepulje `splice`, `epoll` går via `sendfile`.

## Filstuktur

Denne crate-er halde berre bakeendevale og portabel hankellag; implementasjonar av dei to hendingsløypene ligg i respektive bakeende-crate.

- `src/lib.rs`: modulorganisasjon, eigenskapskontroll og offentlege eksportar på crate-rotnivå.
- `src/tune.rs`: P/E-kjernetype og energi-effektive kjarneliste, cgroup CPU-kvote, lågstrømstilstand og NUMA-lokal binding-utforsking.
- `src/select/mod.rs`: Val av `LinuxBackend`, éin gongs detektering og videresending av kontraktar mellom `LinuxDriver` / `LinuxWake` / `LinuxPlatform` og dei ulike handle-enuma; deklarative makroar som `forward!`, `forward_pair!` og `forward_async_triple!` genererer videresendingar ut frå variantane.
- `src/select/cache.rs`: Prosessnivå-cache med tre tilstandar for tilgjengelegheit til `io_uring` (ukjend, tilgjengeleg, utilgjengeleg); alle arbeidskjernar deler konklusjonen frå same detektering.
- `src/select/fut.rs`: Direkte vidareføring av future etter backend, utan eit ekstra koroutine-lag, noko som sparer ein ekstra rundspøking og ein duplisert tilstandsautomat.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` som begge backendane deler, samt nøkkelsert installasjon av `AsKtlsFd` i `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Videresender driveravtalene etter gjeldande bakeende til `io_uring` eller `epoll`.
- Topologi, klokkar, signalmotor, batchskanning av katalogar, prosessavleiring, delt minne, filovervaking og TLS i kjernen er implementerte av hio_linux_sys. Crate-rotten eksporterer berre `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` og kTLS-grensesnittet på nytt.
- `io_uring`-fullføringsbasert implementasjon (kjern-ABI, ring, avlysing, vakking, sokklar, bufferring og filprimitivar) finnast i [hio_uring](https://docs.rs/hio_uring).
- `epoll`-klarheitsbasert implementasjon finnast i [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demonstrasjon av tværtråds vakking, asynkron tomoperasjon og tidstut-buffergjengjeving.

## Bruk og grensesnitt

Følgjande fullstendig køyrbar demonstrasjon svarer til `examples/wake_cancel.rs`:

```rust
//! Blanda vakking, asynkron no-op og tidsavgrensa buffer-tilbakegjeving på éin Linux-hendingsløype.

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

  /// io_uring-løkkje.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Kjør demonstrasjonen.
  pub fn run() -> io::Result<()> {
    // Rå no-op og tidsavgrensa slott eksisterer berre i fullføringsbasert bakeende.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Vanlege systemtrådar held ikkje ring, og kan berre auke hendings telling.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asynkron no-op fullførast via same løype.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Tidsavgrensing held buffer i live, og gjev den tilbake uendra etter utløp.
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

### Bakeendevale

- `LinuxBackend::Auto` utforskar automatisk som standard: miljøvariabelen `HIO_LINUX_BACKEND` har høgste prioritet, deretter les ein `/proc/sys/kernel/io_uring_disabled`, og til slutt verifiserer med éin reell `io_uring_setup`; suksessstippa ring set direkte i bruk, utan ekstra utforsking-ring.
- `HIO_LINUX_BACKEND` aksepterer `auto`, `uring`, `io_uring`, `epoll` og `poll`; andre verdiar gjev `InvalidInput`.
- `LinuxDriver::with_backend` kan eksplisitt tvinge bakeende; forespurnar om ikkje-kompilert bakeende gjev `Unsupported`.
- `LinuxDriver::backend` returnerer det faktiske brukt `IoUring` eller `Epoll`.
- `LinuxPlatform::new_driver` er ekvivalent med `LinuxDriver::new`, og brukar automatisk modus.

### Grunndriver og vakking mellom kjernar

- `LinuxPlatform` implementerer `Platform` og skaper via `new_driver` ein `Rc<LinuxDriver>` bunden til gjeldande tråd og ein `LinuxWake` som kan overførast mellom trådar.
- `LinuxDriver` implementerer `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) og tilbyr òg `cfg`, `live_slot_cnt`, `as_uring` og `as_epoll`. Fullføringsmetodar og ring-obsertasjonsmetodar (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) høyrer til ein bestemt løkkje og kallast etter at ein har henta `UringDriver` med `as_uring()`.
- `LinuxWake` implementerer `RemoteWake`; `wake` er for vanlege trådar, medan `wake_from_core` har prioritet for meldingsring-direktelevering når kallelstråden held driveren og begge endar er `io_uring`, elles fell det tilbake til `eventfd`.

### Topologidetektering og klokke

- `LinuxTopo` implementerer `Topology`, les systemet sine CPU-ar, NUMA-nodar, hyperthreading-grupper og cpuset/cgroup-restruksjonar og gir kjerne-affinitetbinding.
- `LinuxClock` implementerer `Clock`; `mono_now_ns` returnerer monotont nanosekundtidsstempel.
- `platform::IS_NATIVE` viser om gjeldande bygg er retta mot Linux-plattformen.

### Generelle sokklar og faste filtabellar

Krev at `net`-eigenskapen er opna.

- `UnboundSock` kapslar den underliggjande sokkeldeskriptoren som enno ikkje er bunden til ein spesifikk hendingsløype (implementerer `AsRawFd` og `AsFd`; `domain` / `sock_type` viser protokkelfamilie og type), og kan migrerast til målkjarnar via `sock_adopt`.
- `LinuxSock` er samansett av `io_uring`- eller `epoll`-variant, og gjev tilgjengeleg `raw_fd`, `domain`, `sock_type` og `detach_fd`; `io_uring`-varianten har i tillegg fast filslott-indeks `fixed_idx`, og ved eigedomdestruksjon blir slottet automatisk avregistrert og deskriptoren lukka.
- `LinuxBufPool`, `LinuxManagedBuf` og `LinuxManagedBufRaw` tilbyr mottakspuffer handsama etter sidarenaar, med obsertasjonane `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` og `mapped_byte_cnt`, og ein kan direkte `alloc`-e ein leigd blokk (returnerer `IoResult`). Når `tcp` er aktivert samstundes, har `io_uring`-varianten i tillegg `pbuf_active`, `pbuf_inc` og `enobuf_cnt`. Desse tre obsertasjonane returnerer `None` på `epoll`-poolen (readiness-basert backend har ingen provided buffer ring), medan fullføringspoolen alltid returnerer konkrete verdiar. `epoll`-varianten leiger etter behov basert på kjernens bytevarsel.
- Båe `LinuxDriver`-bakeende implementerer `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, standard `sock_drop`); fast filtabell-sjå (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) returnerer null under `epoll`.

### TCP-overføring og kryptering i kjernen

- Når `tcp`-eigenskapen er opna, implementerer `LinuxDriver` `TcpDriver` som dekkjer `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (support for TFO-tilkobling), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- Når både `tcp` og `ktls` er aktiverte, blir `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, konstantane `TLS_CIPHER_*` og strukturrekkja `TlsCryptoInfo` eksporterte. `AsKtlsFd`-implementasjonen i `LinuxSock` rapporterer det bufrade resultatet av `probe_kernel_tls` med `ktls_supported`, medan `install_ktls` etter å ha avvist ikkje-strømbaserte handtak via `install_ktls_stream` injiserer sende- og mottakingsnøklar.

### UDP-batching og segmentaggregering

Krev at `udp`-eigenskapen er opna.

- `LinuxDriver` implementerer `UdpDriver`, med synkron konfigurasjon (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynkron sending og mottak av enkeltpakkar og batchar (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) og ein ikkje-blokkerande hurtigveg (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Den øvste grensa for éin batch blir avgjord av batchkapasiteten. Den maksimale nyttelasta for éin GSO-pakke blir redusert etter protokollfamilie til 65507 byte for IPv4 og 65487 byte for opphavleg IPv6 (om `gso_max_seg`-sonderinga mislykkast eller blir nedgradert, returnerer han 1). Dersom kjernen ikkje støttar `UDP_SEGMENT` eller gjev ein feil ved overskriding, blir pakka automatisk delt opp eller sendinga blir bytt til `sendmmsg`-vegen.

### Unix-domnesokklar

Krev at `uds`-eigenskapen er opna.

- `LinuxDriver` implementerer `UdsDriver` med `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`; støttar stigar og abstrakte namnerom-sokklar.

### Filoperasjonar og nullkopioverføring

- Når `fs`-trekket er slått på, blir `LinuxFile` (`raw_fd` og `AsRawFd`) eksportert, og `LinuxDriver` implementerer `FsDriver`: `Cap::direct_io` er sann, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (under `io_uring` går `SyncMode::Data` og `SyncMode::Barrier` via `IORING_FSYNC_DATASYNC`, under `epoll` samsvarar det med `fdatasync`, `SyncMode::Full` går via `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standard `file_drop`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Når både `fs` og `tcp` er slått på, implementerer `LinuxDriver` `SendFileDriver::send_file_raw`: `io_uring` cache-er parvise røyr innanfor kjernen og flyttar filintervall asynkront via `splice` til stream-sokkel; `epoll` bruker i staden `sendfile(2)` for same kopifrie sending.
- `io_uring` støttar faste buffer: `register_buf_li` registrerer `IORING_REGISTER_BUFFERS` med ein `IoSliceRaw`-liste, `file_read_fixed_at` og `file_write_fixed_at` går via `READ_FIXED` / `WRITE_FIXED` etter slottindeks og unngår kostnaden ved å låse sider ved kvar overføring; `unregister_buf_li` avregistrerer, og ved drivardestruksjon blir det automatisk avregistrert før ringen lukkast.
- `register_buf_li` er ein `unsafe`-metode: i registreringsperioden må bufferadresse og lengd halde seg gyldige, og kan ikkje fratrekkjast eller tilordnast på nytt. `epoll`-bakeende har ingen fast buffer-tabell; registring gjev `Unsupported`, og avregistrering er ein tom operasjon.

### Ikkje-Linux kryssbygg

På mål utan Linux blir ikkje drivar-, nett- og filtypar eksportert; crate-hovudet er tomt, slik at øvre arbeidsområde kan fullføre tverrplattformskompilering og -sjekk i miljø som macOS, Windows osv.

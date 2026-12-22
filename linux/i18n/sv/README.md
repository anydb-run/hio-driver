# hio_linux

hio-runtidens Linux-bakände, som tillhandahåller både en `io_uring`-baserad kompletionsbaserad evenemangslöpp och en `epoll`-baserad readynessbaserad evenemangslöpp, samt förser kärnbasexekveringsloopen med topologistopning, trådövergående vaknande, fasta filfäst, TCP, kärnTLS, UDP-satsning och segmentaggregering, Unix-domänsocklar samt asynkrona filprimitiv.

En release väljer automatiskt bakände baserat på exekveringsmiljön: nyare kärnor använder `io_uring`, äldre kärnor eller begränsade containrar faller tillbaka till `epoll`. Båda loopen delar samma offentliga typer; `LinuxDriver` och respektive handtag är kompileringsstadsbaserade räknare för bakändet, och protokollnivån behöver inte känna till den faktiska implementationen.

Kompletionsbaserade kärnansökningar behåller buffert och deskriptortillstånd fram till retur, medan vanliga systemtrådar inte tillhör någon ring. `hio_linux` fixerar ringinstansen, utestående fäst och buffertpoolen till en enda arbetskärn, och delar endast vaknandehandtaget `LinuxWake` mellan trådar; vaknande prioriterar den delade atomära vakentflaggan, och arbetskärnar inom samma process kan leverera kompletionshändelser direkt via meddelandelingen.

## Kernfunktioner

- Automatisk anpassning till dubbelbakände: `LinuxBackend` skiljer på automatiskt, tvingad `io_uring` och tvingad `epoll`; i automatläge lagras kartläggningsresultatet i en processnivå tristat-cache (okänd, tillgänglig, otillgänglig). Vid okänd status kontrolleras först `io_uring_disabled` och därefter skapas ringen, framgång registreras som tillgänglig, funktionsavslag som otillgänglig; vid tillgänglig status skapas ringen direkt, om den blir inaktiverad vid körtid ändras den till otillgänglig; vid otillgänglig status används `epoll` direkt. Ögonblickliga resursbrister faller bara tillbaka utan att ändra cachet.
- Vid fel faller omedelbart tillbaka: när `io_uring_setup` returnerar `ENOSYS`, `EPERM`, `EACCES` eller `EINVAL` registreras det som permanent otillgängligt och byter till `epoll`; system med `io_uring_disabled=2` kartläggs inte. Övriga fel utom ögonblickliga brister släpps upp obehandlade och cachas inte.
- Handtag mellan bakändar ger omedelbart fel: att överlämna en sockel eller fil från en `epoll`-loop till en `io_uring`-drivrutin returnerar `InvalidInput`, och deskriptorer som inte tillhör den loopen rörs inte.
- Okapslade kärngränssnitt: inlämningssköns poster, slutförandeskön poster och gemensamma ringhuvuden är byte för byte kartlagda enligt kärnans ABI och verifieras med dimensionerings- och offsetassertioner vid kompileringssteg, utan tredje parts kapslingsbibliotek.
- Progressiv funktionsförhandling: rings initialisering återfaller till `EINVAL`-flaggor baserat på kärnversiovens stödgrad, och operatorkodskanning samt ringbeskrivningsregistrering aktiveras i största möjliga utsträckning med återfall till den generella vägen vid saknade funktioner.
- Hybrid vakning över kärnor: `LinuxWake` håller vaketflagga, `eventfd` och målringens beskrivare; inget systemanrop utlöses när målkärnan inte sover, vakning mellan arbetskärnor går i första hand via `IORING_OP_MSG_RING`-nollhandtagsleverans, och vanliga trådar faller tillbaka till `eventfd`.
- Asynkron avbokning och återhämtning av föräldralösa objekt: `OpFuture` överlåter buffertägandet till slottskontexten och ställer en asynkron avbokning i kö när det pågående tillståndet kastas bort, varpå buffertar, lånade block ur bufferringen eller nyligen mottagna beskrivare släpps efter kärnans fördröjda retur.
- Ens submissionsvänt: Väckpollning och temporära submissions expedieras till kerneln via densamma `submit_and_wait(1, ...)`, och väntvärden utför inte längre ett ytterligare ssystemanrop för submission.
- Återanvändning av temporär buffert: Kortvägsöppning och små scatter-gather-operationer delar samma `ScratchPool` inom drivern, vägbufferr och `iovec`-tabeller återanvänds per väntvärd, och vid ledighet återvinns de med begränsad hastighet utifrån behållningsgränsen.
- Ens slotsökning: Slutförande händelser använder en enda `get_checked_mut` för att samtidigt validera generationsnummer och få slott; frigjorda eller föråldra slutförande händelser kasseras direkt utan att söka i tabellen igen.
- Synkron destruktion: `LinuxFile` och `LinuxSock` delar en gemensam `Rc<OwnedFd>`, där pågående operationer håller var sin klon; `Drop` friges på ett avbrytessäkert sätt i den anropande tråden via de default `file_drop` / `sock_drop`, utan att köa uppgifter.
- Konditionerad återvinning vid ledighet: `has_dirty_reclaim` ställs sann endast när slabas har återvinningsbara sidor, en återvinningshook är registrerad eller den temporära bufferten överskrider behållningsgränsen, vilket gör att den tomgående löpslingan kan blockera oändligt utan att spinna.
- Ortogona funktionalitetsskivor: `uring`, `poll` samt `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` kompileras vardera oberoende portgate; icke-Linux-mål kompileras till tomma bibliotek, vilket säkerställer att överliggande arbetsområden kan slutföra plattformsoberoende kontroll.
- Hårdvaru- och miljödetektering: Den delade topologidetekteringen läser `cpu_capacity` för varje tillåten CPU i samma genomgång; ögonblicksbilden ger direkt den slutgiltiga Perf/Eff-klassificeringen (om varken `/sys/devices/cpu_atom/cpus`-listan eller extremvärden för `cpu_capacity` finns, betraktas det som Perf); `tune`-modulen följer förfaderskedjan för processens cgroup v2 `cpu.max` (eller v1 `cpu,cpuacct`-monteringens `cpu.cfs_quota_us`) för att avgöra CPU-kvot, och avgör lågeffektläge utifrån ACPI-plattformstillstånd eller batteristatus; `ProfileEnv` sammanställs av `hio` körningsbyggare och bär endast grundläggande sidstorlek och förinställningar, medan kvot, lågeffektläge och topologiögonblicksbild omräknas vid härledning av `HardwareProfile`. `probe_eff_cpu_li` ger listan över energieffektiva kärnor i samma detektering, `confine_eff_cpu` begränsar blockerande workers till den samlingen, `bind_local_numa` ställer in `MPOL_PREFERRED` för NUMA-noden för den första tillåtna kärnan; anropare som redan har topologin använder istället `bind_local_numa_node` för att direkt ange noden; returnerar `false` istället för att misslyckas när kärnan inte stödjer det, behörigheterna är otillräckliga eller noden ligger utanför intervallet.
- Delade Linux-primitiv: topologi, klocka, signalmotor, satsbaserad katalogskanning, processavledning, delat minne, filbevaktning och kärnTLS implementeras centraliserat i [hio_linux_sys](https://docs.rs/hio_linux_sys); denna crate utför endast kontraktbindning och återexport.

## Funktionsgating

- Standardfunktioner (`uring`, `poll`): Två backendar att välja mellan
- `uring` (med aktivering av `hio_uring`): `io_uring`-kompletteringscykel och `hio_uring`-konstanter för råa ringoperationer
- `poll` (med aktivering av `hio_epoll`): `epoll`-beredskapscykel
- `net` (med aktivering av `hio_posix/net` och de två backendarnas `net`): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` som delas av båda backendarna; `io_uring`-tabell för fasta filplatser
- `tcp` (med aktivering av `net`, `hio_posix/tcp` och de två backendarnas `tcp`): `TcpDriver`; `io_uring`-hantering av buffringringar för mottagning (inklusive `ENOBUFS`-återfyllning) och `SEND_ZC`, `epoll`-beredskapsdriven sändning och mottagning
- `ktls` (med aktivering av `hio_linux_sys/ktls`): `SOL_TLS` / `TCP_ULP`-nyckelinstallation; när `tcp` också är aktiverat implementerar `LinuxSock` `AsKtlsFd`, och efter att denna funktion aktiverats rapporterar `ktls_supported` detekteringsresultatet, medan `install_ktls` installerar sänd- och mottagningsnycklar via `install_ktls_stream`
- `udp` (med aktivering av `net`, `hio_posix/udp` och de två backendarnas `udp`): `UdpDriver`, batchvis sändning och mottagning, `set_ttl` / `dont_frag_ok` samt snabbvägar för icke-blockerande burst; `io_uring` har dessutom GSO/GRO-segmentering och aggregering
- `uds` (med aktivering av `net`, `hio_posix/uds` och de två backendarnas `uds`): `UdsDriver`-implementering samt asynkron anslutning, sändning och mottagning för `AF_UNIX`-sökvägar och abstrakta sockets
- `fs` (med aktivering av `hio_posix/fs`, `hio_linux_sys/fs` och de två backendarnas `fs`): `LinuxFile`, `FsDriver` för punktvisa läs- och skrivoperationer, `O_DIRECT`, `fsync`/`fdatasync`, förallokering och kataloghantering
- `signal` (med aktivering av `hio_posix/signal`, `hio_linux_sys/signal` och de två backendarnas `signal`): `SignalDriver`, `LinuxSignal`; båda backendarna delar `sigaction`-hanterare och väckningsdeskriptorplatser
- `shm` (med aktivering av `hio_linux_sys/shm` och de två backendarnas `shm`): `ShmDriver` och `LinuxShm`
- `proc` (med aktivering av `hio_linux_sys/proc` och de två backendarnas `proc`): `ProcSpawnDriver`, `proc_spawn` och `proc_kill`
- `tty` (med aktivering av `hio_posix/tty` och de två backendarnas `tty`): `TtyDriver` och `PosixRawGuard`
- `watch` (med aktivering av `hio_linux_sys/watch` och de två backendarnas `watch`): `WatchDriver`, katalogövervakning, väntan på processavslutning, väntan på råa deskriptorer samt `LinuxMountWatch` / `LinuxMountWatchHandle`

Antingen `uring` eller `poll` krävs minst, annars misslyckas Linux-målets kompilering. Vid samtidigt aktiverat `fs` och `tcp` implementerar `LinuxDriver` dessutom `SendFileDriver`: `io_uring` använder pippool `splice`, `epoll` använder `sendfile`.

## Filsstruktur

Denna crate innehåller endast bakändeval och portabelt handtagslager; implementationen av de två evenemangslöparen ligger i respektive bakände-crate.

- `src/lib.rs`: modulorganisation, funktionsgating och pubika exporteringar från crate-rötten.
- `src/tune.rs`: P/E-kärntyp och energieffektivkärnlista, cgroup CPU-kvot, lågeffektstatus samt NUMA-lokal bindningskartläggning.
- `src/select/mod.rs`: Val av `LinuxBackend`, engångsdetektering samt vidarebefordran av kontrakt mellan `LinuxDriver` / `LinuxWake` / `LinuxPlatform` och olika handtagsuppräkningar; deklarativa makron som `forward!`, `forward_pair!`, `forward_async_triple!` genererar vidarebefordringsimplementationer baserat på varianter.
- `src/select/cache.rs`: Processnivå-cache med tre tillstånd för `io_uring`-tillgänglighet (okänd, tillgänglig, otillgänglig); alla arbetskärnor delar samma detekteringsresultat.
- `src/select/fut.rs`: Skickar futures direkt till backenden utan att kapsla in dem i en extra korutin, vilket undviker en onödig pollning och en duplicerad tillståndsmaskin.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` som delas av båda backendarna, samt nyckelbaserad installation av `AsKtlsFd` på `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: förmedlar respektive drivrutinkontrakt till `io_uring` eller `epoll` baserat på aktuell bakände.
- Topologi, klocka, signalmotor, masskatalogskanning, processavkommande, delat minne, filövervakning och kärn-TLS implementeras av hio_linux_sys; crate-roten återexporterar endast `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` samt kTLS-gränssnittet.
- `io_uring`-kompletionsbaserad implementation (kärn-ABI, ring, avbrott, vaknande, socklar, buffertling och filprimitiv) finns i [hio_uring](https://docs.rs/hio_uring).
- `epoll`-readynessbaserad implementation finns i [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demonstration av vakning över trådar, asynkrona noop-operationer samt buffertåterlämning vid tidsgräns.

## Användning och gränssnitt

Följande fullständigt körbart exempel motsvarar `examples/wake_cancel.rs`:

```rust
//! Blandat vaknande, asynkron no-op och timeoutbaserad buffertåterlämning på en Linux-evenemangslöpp.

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

  /// io_uring-loop.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Kör demonstration.
  pub fn run() -> io::Result<()> {
    // Rå no-op och timeoutfäst finns endast i kompletionsbaserade bakändar.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Vanliga systemtrådar innehåller ingen ring och kan därför endast höja evenemangsräkningen.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asynkron no-op slutförs via samma loop.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timeout bevarar bufferten aktiv; vid utgång returneras den i oförändrat skick.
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

### Bakändeval

- `LinuxBackend::Auto` kartlägger automatiskt som standard: miljövariabeln `HIO_LINUX_BACKEND` har företräde, därefter läses `/proc/sys/kernel/io_uring_disabled`, och slutligen verifieras med en faktisk `io_uring_setup`; framgångsrikt upprättad ring används direkt utan att en extra kartläggningsring skapas.
- `HIO_LINUX_BACKEND` accepterar `auto`, `uring`, `io_uring`, `epoll` och `poll`; andra värden returnerar `InvalidInput`.
- `LinuxDriver::with_backend` kan explicita tvinga bakände; begäran av en bakände som inte kompilerats in returnerar `Unsupported`.
- `LinuxDriver::backend` returnerar den faktiskt använda `IoUring` eller `Epoll`.
- `LinuxPlatform::new_driver` är ekvivalent med `LinuxDriver::new` och använder automatläge.

### Grundläggande drivrutin och vakning över kärnor

- `LinuxPlatform` implementerar `Platform` och skapar via `new_driver` en `Rc<LinuxDriver>` bunden till aktuell tråd samt en `LinuxWake` som kan överföras mellan trådar.
- `LinuxDriver` implementerar `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) och tillhandahåller `cfg`, `live_slot_cnt`, `as_uring` samt `as_epoll`. Slutförandemetoder och loop-observationsmetoder (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) tillhör den specifika loopen och anropas efter att `UringDriver` hämtats via `as_uring()`.
- `LinuxWake` implementerar `RemoteWake`; `wake` används av vanliga trådar, medan `wake_from_core` prioriterar direktinmatning via meddelandelingen när anropande tråd innehåller drivrutinen och båda ändar är `io_uring`, annars faller tillbaka på `eventfd`.

### Topologiskanning och klocka

- `LinuxTopo` implementerar `Topology`, läser systemets CPU:er, NUMA-noder, hyperthreadgrupper samt cpuset/cgroup-begränsningar och tillhandahåller kärnaffinitetsbinding.
- `LinuxClock` implementerar `Clock`, där `mono_now_ns` returnerar ett monotont nanosekundstidsstämpel.
- `platform::IS_NATIVE` indikerar om aktuell byggd version riktar sig mot Linux-plattformen.

### Allmänna sockar och fasta filtabellen

Kräver att funktionen `net` är aktiverad.

- `UnboundSock` kapslar in underliggande sockel-deskriptor som ännu inte är bunden till en specifik evenemangslöpp (implementerar `AsRawFd` och `AsFd`; `domain` / `sock_type` visar protokollfamilj och typ) och kan migreras till målkärnan via `sock_adopt`.
- `LinuxSock` består av en `io_uring`- eller `epoll`-variant och tillhandahåller `raw_fd`, `domain`, `sock_type` och `detach_fd`; `io_uring`-varianten har dessutom fast filfästindex `fixed_idx`, som automatiskt avregistreras och deskriptorn stängs vid ägandeförstörning.
- `LinuxBufPool`, `LinuxManagedBuf` och `LinuxManagedBufRaw` tillhandahåller mottagningsbuffertar hanterade per sid-arena, observerar `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` samt `mapped_byte_cnt` och kan direkt `alloc`-hyra en buffert (returnerar `IoResult`); när `tcp` är aktiverat har `io_uring`-varianten dessutom `pbuf_active`, `pbuf_inc` och `enobuf_cnt`. De tre observationerna returnerar `None` på `epoll`-poolen (en redo-backend saknar provided buffer ring), medan slutförandepoolen alltid returnerar konkreta värden; `epoll`-varianten hyr vid behov baserat på kärnans byte-anvisningar.
- Båda bakändar för `LinuxDriver` implementerar `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, standard `sock_drop`); fast filtabellobservation (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) returnerar noll under `epoll`.

### TCP-överföring och kärnchiffrering

- När funktionen `tcp` är aktiverad implementerar `LinuxDriver` `TcpDriver` och omfattar `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (stöder TFO-anslutning), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` samt `tcp_shutdown`.
- När både `tcp` och `ktls` är aktiverade exporteras `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, konstanterna `TLS_CIPHER_*` samt strukturer i `TlsCryptoInfo`-serien. `LinuxSock`-implementeringen av `AsKtlsFd` rapporterar det cachelagrade resultatet från `probe_kernel_tls` via `ktls_supported`, och `install_ktls` injicerar sänd- och mottagningsnycklar efter att ha avvisat icke-strömhandtag via `install_ktls_stream`.

### UDP-batchning och segmentaggregatoring

Kräver att funktionen `udp` är aktiverad.

- `LinuxDriver` implementerar `UdpDriver`, vilket omfattar synkron konfiguration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynkron enpakets- och batch-sändning/mottagning (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) samt icke-blockerande snabba vägar (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Övre gränsen per batch bestäms av batchkapaciteten; den maximala GSO-nyttolasten per paket konvergerar beroende på protokollfamilj till 65507 byte för IPv4 respektive 65487 byte för nativ IPv6 (returnerar 1 om `gso_max_seg`-sonderingen misslyckas eller nedgraderas); om kärnan inte stöder `UDP_SEGMENT` eller om ett överskridningsfel uppstår delas paketet automatiskt upp eller sändningen växlas till `sendmmsg`-vägen.

### Unix-domänsockar

Kräver att funktionen `uds` är aktiverad.

- `LinuxDriver` implementerar `UdsDriver` och tillhandahåller `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` samt `uds_shutdown`, med stöd för sökvägs- och abstrakta namnrymdssockar.

### Filoperationer och nollkopi-sändning

- Vid aktiverad `fs`-funktion exporteras `LinuxFile` (`raw_fd` och `AsRawFd`); `LinuxDriver` implementerar `FsDriver`: `Cap::direct_io` är sann, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (under `io_uring` går `SyncMode::Data` och `SyncMode::Barrier` via `IORING_FSYNC_DATASYNC`, under `epoll` motsvarar `fdatasync`, `SyncMode::Full` går via `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standard `file_drop`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Vid samtidigt aktiverat `fs` och `tcp` implementerar `LinuxDriver` `SendFileDriver::send_file_raw`: `io_uring` cachar kärninom parade pipar och flyttar asynkront filintervall till strömsockel via `splice`, medan `epoll` använder `sendfile(2)` för samma nollkopieringssändning.
- `io_uring` stöder fasta buffertar: `register_buf_li` registrerar `IORING_REGISTER_BUFFERS` med `IoSliceRaw`-lista, `file_read_fixed_at` och `file_write_fixed_at` går via `READ_FIXED` / `WRITE_FIXED` enligt fästindex, vilket undviker sidlåskostnaden per överföring; `unregister_buf_li` avregistrerar, och drivrutinsförstörning avregistrerar automatiskt innan ring stängs.
- `register_buf_li` är en `unsafe`-metod: under registreringen måste buffertens adress och längd förbliva giltiga och får inte släppas eller omallokeras. `epoll`-bakändet har ingen fast buffertabell; registrering returnerar `Unsupported` och avregistrering är en tomoperation.

### Icke-Linux-krysskompiletering

För icke-Linux-mål exporteras inga drivrutins-, nät- eller filtyper; crate-kroppen är tom, vilket säkerställer att överliggande arbetsområden kan slutföra plattformsoberoende kompilering och kontroll i miljöer som macOS, Windows m.fl.

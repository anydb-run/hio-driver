# hio_linux

Linux-eftirlitið fyrir hio-keyrishingarrúmið; veitir bæði `io_uring` lokiðskenndan atburðahring og `epoll` tæðskenndan atburðahring, og veitir einum kjarnavinnsluhringi tópuskynjun, kviknað milli þræða, fasta skráarsleiti, TCP, kjarna-TLS, UDP-boltavinnslu og spenndsköpun, Unix svæðissokkla og skráa-asynkronum prýmum.

Útgáfa veljar bakenda sjálkra eftir keyrsumhverfi: nýr kjarnar nota `io_uring`, eldri kjarnar eða takmörkuðir íbúðir falla aftur á `epoll`. Báðir hringir deila sömu opinberum tegundum; `LinuxDriver` og allir höndlar eru samsetningartímatölur bakenda, og samgögnalag þarf ekki að vera vitið við raunverulega framkvæmd.

Lokiðskenndir kjarnaöfnum halda í bússla og lýsandi ástand þar til þau eru skilað, og venjulegir kerfisleiðar tilheyra ekki nokkrum hringi. `hio_linux` festir hringdæmi, þreytandi sleiti og bússla við einn vinnukjarna og deilir aðeins kviknahöndlinum `LinuxWake` milli þræða; kviknun notar fyrst deilt atóm kviknamerki og vinnukjarnar í sama ferli geta skilað lokiðartíma beint með sendiferli.

## Helstu eiginleikar

- Sjálfvirk viðlagning beggja bakenda: `LinuxBackend` greinir sjálft, óhjálrætt `io_uring` og óhjálrætt `epoll`; sjálfvirkur hamur geymir skynjunarniðurstöður í ferlasviðs þristaða geymslu (óþekkt, tækt, ótækt). Þegar ástandið er óþekkt er `io_uring_disabled` skoðað fyrst og hringur reynir síðan að stofna; árangur merkt sem tækt, getnaþyggjandi merkt sem ótækt; þegar tækt er hringur stofnað beint, og ef ógilt í keyrslutíma er það endurmerkt sem ótækt; þegar ótækt er `epoll` notað beint. Hröskort endurskipar bakenda án þess að breyta geymslu.
- Fallið skiptir bakenda: þegar `io_uring_setup` skilar `ENOSYS`, `EPERM`, `EACCES` eða `EINVAL` er merkt sem varanlega ótækt og skipt yfir í `epoll`; kerfi með `io_uring_disabled=2` eru ekki skynjað. Önnur villu en hraðskortur eru skilað upphækkun án geymslu.
- Höndlun skiptir bakenda gefur spretta villu: þegar sockli eða skrá úr `epoll`-hringi er gefin `io_uring`-eftirliti fæst `InvalidInput`, og lýsari sem tilheyrir ekki hringinum er ekki snertið.
- Núll-húpakjarnalag: skipunarraðgreinir, lokaðraðgreinir og sameiginlegur hringhaus er skv. kjarna-ABI byte-fyrir-byte, staðfest með safntíma stærð og fráviks-skýringum, án þriðja ataka hús.
- Forfengjanlegur eiginleikaburður: hringupphaf er afturhæft eftir `EINVAL` merki miðað við kjarnaútgáfu stuðning, skilaboðaröðunargreining og hringlýskra skráning eru beðin að virkjun og afturhæfð í almennum brauð þegar vantar.
- Blönduð kjarnayfirborðsvökun: `LinuxWake` heldur vökumarki, `eventfd` og markhúslýsku; þegar markkjarninn hvíll ekki er kerfallið ekki spennt, yfir starfskjarna er `IORING_OP_MSG_RING` núll-handfangsskipting notuð fyrst, venjulegir þráðar afturhæfðir `eventfd`.
- Samhæmdur endurhleðsla og einingargjaf: `OpFuture` yfirfærir bússkipta eigandarétt í slóðsamhengi og raðstæður samhæmdri endurhleðslu þegar í gangi ástand er hulið, bússkipti, bússkiptahring lánsblock eða ný móttaklýska er freistað eftir kjarna seinkaða skilafærslu.
- Einfald innstillingar bíð: Vaknapólun og staðsett innstilling fara inn í kjarnann með sömu `submit_and_wait(1, ...)` boði – bíðsnúningur bærir ekki lengur viðbæðinn kerfabúskall fyrir innstillingu.
- Endurnýting tímabilsbifs: Stutt leið opnun og lítil dreift-samfærsla deila `ScratchPool` í stjórnanda; leiðarbíf og `iovec`-tafla endurnýtast milli snúninga og uppgagnun er þróttuð eftir geymsluhlið í hvíld.
- Einfald slóðleit: Fullnægingarátburður notar eitt `get_checked_mut`-kall til að staðfesta kynslóð og ná slóð samtímis; frekkuð eða útrunnin fullnæging er skorið burt án endurtekinna tafluleita.
- Samþýtt niðurgreining: `LinuxFile` og `LinuxSock` deila einum `Rc<OwnedFd>`; aðgerðir í ferðinni halda hver afrit; `Drop` losar hætta-öryggilega á köllandi þráði með sjálfgefnu `file_drop` / `sock_drop`, án þess að raða verkefni.
- Skilyrðabundin hvíld-uppgagnun: `has_dirty_reclaim` er sett í `true` aðeins þegar slab hefur endurnýjanlegar síður, uppgagna-krókur er skráður eða staðsett bíf er yfir geymsluhlið – tómi hringur getur því stoppað óendanlega án tóma hringdar.
- Högrétt eiginleikaskurðir: `uring`, `poll` og `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` eru hvert fyrir sig sjálfstæðar gáttir; non-Linux markmiðin eru samsett sem tómar skránir, þannig að ofanverkefni geti klárað krósplatforms-skoðun.
- Græsl og umhverfiskönnun: Sameiginleg toppóloakönnun les `cpu_capacity` hvers leyfilega CPU í einni umferð; skjámyndin gefur beint löglega Perf/Eff-flokkingu (ef bæði listi `/sys/devices/cpu_atom/cpus` og öfgagildi `cpu_capacity` vantar, er talið Perf); `tune`-einingin ákvarðar CPU-áskrift með því að fylgja forföðurkeðju `cpu.max` í cgroup v2 þessa ferlis (eða `cpu.cfs_quota_us` undir v1-festingum `cpu,cpuacct`) og greinir aflsparnaðarstillingu út frá ACPI-stöðu pallsins eða rafhlöðustöðu; `ProfileEnv` er sett saman af keyrslubyggingaraðila `hio` og ber aðeins grunnstærð síðu og fyrirframstillt; áskrift, aflsparnaður og toppóloaskjámynd eru reiknuð inn þegar `HardwareProfile` er leitt út. `probe_eff_cpu_li` gefur lista yfir orkunámsamleg kjarna í sömu könnun, `confine_eff_cpu` takmarkar hindraða verkamann við þann hóp, `bind_local_numa` stillir `MPOL_PREFERRED` á NUMA-hnút fyrsta leyfilega kjarnans; aðilar sem þegar búa yfir toppóloa nota `bind_local_numa_node` til að tilgreina hnút beint; ef kjarninn styður ekki, heimildir eru ófullnægjandi eða hnútur er utan marka, er `false` skilað án bilunar.
- Deildir Linux-prímur: tópur, klukkur, boðavelar, mörgreiningarsköpun, ferlasprenging, deild minni, skráaútgáði og kjarna-TLS eru samsett miðlaðar í [hio_linux_sys](https://docs.rs/hio_linux_sys); þessi crate gerir aðeins samsvarasamskipti og endurútboðun.

## Eiginleikahliðarræðsla

- Sjálfgefnir eiginleikar (`uring`, `poll`): bæði bakendanir valdir
- `uring` (virkar líka `hio_uring`): klárleikahringur `io_uring` og fastar fyrir frumstæðar hringrekstraraðgerðir `hio_uring`
- `poll` (virkar líka `hio_epoll`): klærðahringur `epoll`
- `net` (virkar líka `hio_posix/net`, `net` beggja bakenda): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` sem báðar bakendanir deila; föst skrárstaðatala `io_uring`
- `tcp` (virkar líka `net`, `hio_posix/tcp`, `tcp` beggja bakenda): `TcpDriver`; `io_uring` hjáminnishringur fyrir móttöku pakka (þar á meðal endurtilfærslu `ENOBUFS`) og `SEND_ZC`, `epoll` klærðastýrð sending og móttaka
- `ktls` (virkar líka `hio_linux_sys/ktls`): uppsetning lykla með `SOL_TLS` / `TCP_ULP`; ef `tcp` er líka virkt útfærir `LinuxSock` `AsKtlsFd`; eftir að þessi eiginleiki er virkjaður greinir `ktls_supported` niðurstöður könnunar og `install_ktls` setur inn sendingar- og móttöku lykla í gegnum `install_ktls_stream`
- `udp` (virkar líka `net`, `hio_posix/udp`, `udp` beggja bakenda): `UdpDriver`, hópviðskipti við sendingu og móttöku, `set_ttl` / `dont_frag_ok` og óhindraður flýtiferill fyrir skammtímaáreiti; `io_uring` hefur einnig GSO/GRO-skiptingu og samruna
- `uds` (virkar líka `net`, `hio_posix/uds`, `uds` beggja bakenda): útfærsla `UdsDriver`, `AF_UNIX`-slóðir og ósamhliða tenging, sending og móttaka fyrir abstraktar sokklar
- `fs` (virkar líka `hio_posix/fs`, `hio_linux_sys/fs`, `fs` beggja bakenda): `LinuxFile`, `FsDriver` með aðstöðubundnum lestra og skriftum, `O_DIRECT`, `fsync`/`fdatasync`, fyrirframúthlutun og möppustýring
- `signal` (virkar líka `hio_posix/signal`, `hio_linux_sys/signal`, `signal` beggja bakenda): `SignalDriver`, `LinuxSignal`; báðar bakendanir deila `sigaction`-vinnslumanni og stað vökunarlýsingar
- `shm` (virkar líka `hio_linux_sys/shm`, `shm` beggja bakenda): `ShmDriver` og `LinuxShm`
- `proc` (virkar líka `hio_linux_sys/proc`, `proc` beggja bakenda): `ProcSpawnDriver`, `proc_spawn` og `proc_kill`
- `tty` (virkar líka `hio_posix/tty`, `tty` beggja bakenda): `TtyDriver` og `PosixRawGuard`
- `watch` (virkar líka `hio_linux_sys/watch`, `watch` beggja bakenda): `WatchDriver`, vöktun mappa, bið eftir lokun ferla, bið eftir frumstæðum lýsingum og `LinuxMountWatch` / `LinuxMountWatchHandle`

Minnst einn af `uring` eða `poll` er nauðsynlegur, annars mistekst Linux-samsetning. Þegar bæði `fs` og `tcp` eru virk, `LinuxDriver` framkvæmir einnig `SendFileDriver`: `io_uring` notar leiðasla `splice`, `epoll` notar `sendfile`.

## Skráarlag

Þessi crate varðveitir aðeins bakenda-val og flæðandi höndlunslag; framkvæmdir atburðahringjanna liggja í hver sinnar bakenda-crate.

- `src/lib.rs`: eininga skipan, eiginleikahliðarræðsla og crate rót opinn útflutningur.
- `src/tune.rs`: Perf/Eff kjarnategundir og orkuárangskjarna-listi, cgroup CPU-hlutfall, lág orku ástand og NUMA staðbundin tengingar skynjun.
- `src/select/mod.rs`: val á `LinuxBackend`, einu sinni könnun, samskiptiáframhald milli `LinuxDriver` / `LinuxWake` / `LinuxPlatform` og ýmissa handföngulista; lýsingarhópar eins og `forward!`, `forward_pair!`, `forward_async_triple!` mynda áframhaldsútfærslur eftir útgáfu.
- `src/select/cache.rs`: þriggja ástanda vinnslustigsgeymsla fyrir tiltækni `io_uring` (óþekkt, tiltæk, ótiltæk); allir vinnukjarnar deila niðurstöðu sömu könnunar.
- `src/select/fut.rs`: sendir future beint eftir bakenda án þess að vefja því inn í eina ferilslagið, sem spara viðbótarkönnun og endurtekna ástandavél.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` sem báðar bakendanir deila, auk lyklauppsetningar `AsKtlsFd` í `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: samsvarasamskipti fyrir hvert eftirlit send til `io_uring` eða `epoll` eftir semstandi bakenda.
- Topólógía, klukka, merkjastjórnkerfi, hópafarskipan skráasafna, ferlaframing, sameiginlegt minni, skráarvöktun og kjarna-TLS eru útfærð í hio_linux_sys; rót crate-a endurfluttir einungis `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` og kTLS-viðmót.
- `io_uring` lokiðskennd framkvæmd (kjarna-ABI, hringur, hætting, kviknun, sokklar, bússluhringur og skráaprímur) er í [hio_uring](https://docs.rs/hio_uring).
- `epoll` tæðskennd framkvæmd er í [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: yfir þráða vökun, samhæmd engin-hending og tímaútrunn bússkipti afturgjaf sýning.

## Notkun og gildi

Nánast fullkomin keyranleg dæmi samsvarar `examples/wake_cancel.rs`:

```rust
//! Blandað kviknun, asynkron þagnarskipti og tímauppgangsbússla-fyrirkomlun í einum Linux atburðahringi.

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

  /// io_uring-hringrás.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Keyrslusýni.
  pub fn run() -> io::Result<()> {
    // Rauð þagnarskipti og tímauppgangssleiti finnast aðeins í lokiðskenndum bakenda.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Venjulegir kerfisleiðar halda ekki hringi, þannig að þeir geta aðeins hækkað atburðatal.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asynkront þagnarskipti fer í gegnum sama hring.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Tímauppgangur heldur bússlu í lifandi, og henni er skilað óbreytt þegar hún rennur út.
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

### Bakenda-val

- `LinuxBackend::Auto` skynjar sjálkra sjálfgefið: umhverfismál `HIO_LINUX_BACKEND` hefur forgang, síðan er lesið `/proc/sys/kernel/io_uring_disabled`, og að lokum er reynað með einni raunhæfri `io_uring_setup`; hringur sem reynist vel er beittur um leið án þess að stofna skynjunarhring.
- `HIO_LINUX_BACKEND` tekur við `auto`, `uring`, `io_uring`, `epoll` og `poll`; önnur gildi skila `InvalidInput`.
- `LinuxDriver::with_backend` getur óhjálrætt átt við bakenda; ósamsettur bakendi skilar `Unsupported`.
- `LinuxDriver::backend` skilar raunverulega notuðum `IoUring` eða `Epoll`.
- `LinuxPlatform::new_driver` er jafngilt við `LinuxDriver::new` og notar sjálfvirkum ham.

### Grunnstýri og yfir-kjarna vökun

- `LinuxPlatform` framkvæmir `Platform`, með `new_driver` erð myndar bindandi núverandi þráð `Rc<LinuxDriver>` og yfir þráða getur sendur `LinuxWake`.
- `LinuxDriver` útfærir `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) og veitir einnig `cfg`, `live_slot_cnt`, `as_uring` og `as_epoll`. Lokuðar stöðuaðferðir og hringrásarathuganir (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) eiga við tiltekna hringrás og eru kallaðar eftir að `UringDriver` hefur verið fengin með `as_uring()`.
- `LinuxWake` framkvæmir `RemoteWake`; `wake` er til venjulegra þræða, `wake_from_core` notar sendiferli beint þegar hringandi þráður heldur eftirlit og báðar endar eru `io_uring`, annars fellur aftur á `eventfd`.

### Toppól greining og klukka

- `LinuxTopo` framkvæmir `Topology`, les kerfallið CPU, NUMA hnútar, yfirþráðshópar og cpuset/cgroup takmörkun og veitir kjarna nágranna festingu.
- `LinuxClock` framkvæmir `Clock`, `mono_now_ns` skilur einleiðandi núts sekúndu tíma merki.
- `platform::IS_NATIVE` sýnir hvort núverandi safn er stefnt að Linux vettvangi.

### Almenn takkaföt og fast skráatöfla

Kræfur `net` eiginleika.

- `UnboundSock` pakkar grunn sockla lýsara sem ekki er tengd viðtilteknum atburðahringi (framkvæmir `AsRawFd` og `AsFd`; `domain` / `sock_type` sýna samskiptafjölskyldu og tegund); hægt er að flytja á markkjarna með `sock_adopt`.
- `LinuxSock` samanstendur af `io_uring` eða `epoll` formi, veitir `raw_fd`, `domain`, `sock_type` og `detach_fd`; `io_uring` form hefur líka fasta skráarsleita-vistur `fixed_idx` og skráir sleituna og loka lýsaran sjálkra við eignargjörð.
- `LinuxBufPool`, `LinuxManagedBuf` og `LinuxManagedBufRaw` veita móttökuhlaðsvið stjórnað með síðusvæðum, með athugunum `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` og `mapped_byte_cnt`, og er hægt að leiga beint `alloc`-svæði (skilar `IoResult`). Þegar `tcp` er virkt samhliða eiga `io_uring`-afbrigðin auk þess `pbuf_active`, `pbuf_inc` og `enobuf_cnt`; þessar þrjár athuganir skila `None` á hlaðsviði `epoll` (tilbúin bakendaútfærsla hefur ekki provided buffer ring), en lokuðar stöðuhlaðsvið skila alltaf tilteknum gildum. `epoll`-afbrigðin leigir svæði að þörfum miðað við upplýsingar kjarnans um bíta.
- Báðir `LinuxDriver` bakendar framkvæma `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, sjálfgefin `sock_drop`); fast skráartöflu athugaslanir (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) skila núlli undir `epoll`.

### TCP flutningur og kjarna dulkóðun

- Þegar `tcp` eiginleiki er virkaður, `LinuxDriver` framkvæmir `TcpDriver`, umfjallar `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO tenging stuðningur), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- Þegar `tcp` og `ktls` eru virk samtímis, eru fluttir út `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, fastar `TLS_CIPHER_*` og `TlsCryptoInfo`-flokkaflutningar. `AsKtlsFd`-útfærsla `LinuxSock` skilar með `ktls_supported` geymdri útkomu `probe_kernel_tls`, en `install_ktls` hafnar óflæðisbundnum handföngum með `install_ktls_stream` og setur inn sendingar- og móttöku lykla.

### UDP hópkjarla og skiptingarsöfnun

Kræfur `udp` eiginleika.

- `LinuxDriver` útfærir `UdpDriver`, sem felur í sér samstillta stillingu (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), ósamstillta sendingu og móttöku einstakra pakka og hópa (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) og óhindraða hraðleiðir (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Hámarkshópur ræðst af getu hóps; hámarksþyngd GSO-pakka stefnir eftir netfjölskyldu í 65507 bait fyrir IPv4 / 65487 bait fyrir upprunalegt IPv6 (ef prófun `gso_max_seg` mistekst eða er lækkuð skilar hún 1). Þegar kjarninn styður ekki `UDP_SEGMENT` eða gefur villu vegna yfirferðar er pakki skiptur sjálfkrafa eða skipt yfir á `sendmmsg`-leiðina til að senda.

### Unix svæðistakkaföt

Kræfur `uds` eiginleika.

- `LinuxDriver` framkvæmir `UdsDriver`, veitir `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`, stuðningur við braut og fræðileg navnasvæði takkaföt.

### Skráa aðgerðir og núll-skrefi sending

- Þegar `fs` eiginleiki er virkur er boðið upp á `LinuxFile` (`raw_fd` og `AsRawFd`), `LinuxDriver` framkvæmir `FsDriver`, `Cap::direct_io` satt, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (undir `io_uring` `SyncMode::Data` og `SyncMode::Barrier` ganga í gegnum `IORING_FSYNC_DATASYNC`, undir `epoll` samsvarar `fdatasync`, `SyncMode::Full` gangar í gegnum `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, sjálfgefin `file_drop`, og `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Þegar bæði `fs` og `tcp` eru virk, `LinuxDriver` framkvæmir `SendFileDriver::send_file_raw`: `io_uring` geymir kjarnanndri leiðapör og flytur skráarsvið sjálkra í straumsockla með `splice`, `epoll` notar `sendfile(2)` fyrir sömu núll-skjásendingu.
- `io_uring` styður fasta bússlu: `register_buf_li` skráir `IORING_REGISTER_BUFFERS` með `IoSliceRaw` lista, `file_read_fixed_at` og `file_write_fixed_at` ganga í gegnum `READ_FIXED` / `WRITE_FIXED` eftir sleita-vistum og sparar síðu-læsingarkostnað við hverja flutning; `unregister_buf_li` afskráir, og við eftirlitsgjörð er afskráð sjálkra áður en hringur er lokaður.
- `register_buf_li` er `unsafe` aðgerð: bússluvismur og lengd verða að vera gild í skráningarástandi, ekki hægt að leysa eða endurúthluta. `epoll`-bakendi hefur enga fasta bússlutöflu; skráning skilar `Unsupported`, afskráning er tóm.

### ÓLinux kryddisafn

Undir non-Linux markmiðum eru enga eftirlit, net og skráategundir boðin upp á; crate-höfuð er tómt, þannig að ofanverkefni geti klárað krósplatforms-samsetningu og skoðun í macOS, Windows o.s.frv.

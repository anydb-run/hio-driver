# hio_linux

hio exekutatze-unearen Linux atzeko planoa, `io_uring` osatze-estilo gertaera-zikloa eta `epoll` prest-estilo gertaera-zikloa aldi berean emanez; nukle bakarreko exekuzio-zikloarentzat topo-detekzioa, hila arteko oihartzuna, fitxategi finko slotak, TCP, kernel TLS, UDP parteka-prozesatzea eta segmentu-agregazioa, Unix domeinu soketeak eta fitxategi asinkro primitiboak eskainiz.

Argitalpen bakoitzak exekuzio-ingurunearen arabera automatikoki atzeko planoa hautatzen du: kernel berriek `io_uring` erabiltzen dute, zaharrek edo murriztutako kontainerrek `epoll`-era itzultzen dira. Bi zikloek publizitza-ak mota berak partekatzen dituzte; `LinuxDriver` eta eskuineko euskarri guztiak konpilazio-unean atzeko planoko enum-ak dira, protokolo gerokatza ez du ezarpenaren zehaztasunik jakitea behar.

Osatze-estiloeko kernel eskaerek buferak eta deskribazio-egoera mantentzen dituzte itzulita arte; sistemaren hila arruntak ez du ziklorik. `hio_linux`-k ziklo-instantzia, zorian dauden slotak eta bufer-poola lan-nukle bakarrean finkatzen ditu, eta hila artean partekatzen den oihartzun-eskuineko euskarria `LinuxWake` da; oihartzuna lehenetsiz modu atomiko partekatuko esan-leiagatik doa, prozesu bereko lan-nukleak mezuen ziklotik gertaera-osatzea zuzenean bidali dezake.

## Ezaugarri nagusiak

- Atzeko planen bikoiztze automatikoa: `LinuxBackend`-k automatikoa, `io_uring` behartua eta `epoll` behartua bereizten ditu; auto-moduak detekzio-emaia prozesu mailako hirutasuneko lehenetsi-biltegian gordetzen du (ezezaguna, erabilgarria, erabilgarri ez). Ezezaguna denean, `io_uring_disabled` lehenik egiaztatu eta gero ziklo erreal bat sortu; arrakastaz, erabilgarri gisa idatzi, gaitasun ukera erabilgarri ez gisa; erabilgarra denean zikloa zuzenean sortu, exekuzio-unean desgaituta badago erabilgarri ez gisa idatzi; erabilgarri ez denean zuzenean `epoll`-ra jo. Baliabide faltun bat-batena bakarrik itzulera egiten du, lehenetsi-biltegia ez aldatuz.
- Failarekin itzulera: `io_uring_setup`-ek `ENOSYS`, `EPERM`, `EACCES` edo `EINVAL` itzuliko badu, irazteke erabilgarri ez gisa markatu eta `epoll`-ra aldatu; `io_uring_disabled=2` duten sistemetan ez da detekziorik egiten. Baliabide faltun bestelako erroreak alda gabe gora igotzen dira eta ez dira lehenetsi-biltegian gordetzen.
- Euskarriek atzeko planen artean berehala akatsa: `epoll` zikloaren sokeeta edo fitxategi bat `io_uring` gidariari ematea `InvalidInput` ematen du; ziklo horrenak ez diren deskriptorerak ukitu gabe.
- Nukleo-interface zuriak, zaparraztakerik gabe: bidalketa-ilarako elementuak, osapen-ilarako elementuak eta partekatutako erre-habeak nukleo ABIan byte-z-byte mapatuak, konpilazio-denborako tamaina eta desplazamendu-asserzioek egiaztatuz, hirugarrenen inguratze-libururik gabe.
- Ezaugarri hitzartze graduala: erre-hasieratzeak nukleo-bertsioaren euskararen arabera `EINVAL` banderak atzera erakusten ditu, eragiketa-kode detekzioa eta erre-deskribatzaile erregistroa ahal den heinean gaituta, falta bada bide orokorrera itzulita.
- Nukle arteko despertaketa hibrida: `LinuxWake`-k esnari-ikurra, `eventfd` eta helburu erre-deskribatzailea edaten ditu; helburu nuklea lo egonez gero ez du deitu-sistema eragiten, nukle lan artean `IORING_OP_MSG_RING` zero-ekoizpen mezuen bidez gureago da, ohiko hilek `eventfd`-ra itzultzen dira.
- Asinkro-utzi eta orpha-berreskuratzea: `OpFuture` airean dagoen egoera baztertzean bufer-jabetza txoko-testuingurura igarotzen du eta asinkro-utzi ilaratzen du, nukleo-atzerapen-itzulian buferak, bufer-erre maletak edo jasotze-deskribatzaile berriak askatzen ditu.
- Bidalketa bakarreko itxaroten: dezarpen-polinkea eta behin-behineko bidalketa `submit_and_wait(1, ...)` deitu berean sartzen dira nukleora; itxaroten rola ez du bidalketak sistema-deitura gehigarri bat ordaintzen.
- Buffer behin-behinekoak berriro erabiltzea: bide laburreko irekierak eta sakabanatu-pilatu txikiak gidatzaileko `ScratchPool` partekatzen dute; bide-buffer eta `iovec` taulak rolen arabera berriro erabiltzen dira, eta inaktiboan mantentze-mugara arte berreskurtzen dira.
- Slot bakarreko bilaketa: amaitu-gertaerak `get_checked_mut` deitu bakarriz kudea aldi berean egiaztatzen du eta slot lortzen du; askatutako edo iraungitutako amaituak zuzenean baztertzen dira, taula berriro bilatu gabe.
- Desagerpen sinkronikoa: `LinuxFile`-k eta `LinuxSock`-k nukle bakarreko `Rc<OwnedFd>` partekatzen dute; bidalean dauden eragiketa bakoitzak kopuru bat darama; `Drop`-k lehenetsitako `file_drop` / `sock_drop` bidez deitu-hiletan seguru deuseztatzen du, ez du zereginak ilaratzen.
- Inaktibo-baldintzatuko berreskura: `has_dirty_reclaim` soilik egia jartzen da slab-ek berreskura daitekeen orriak agertzen direnean, berreskura-hookak erregistratuta badaude, edo behin-behineko buffer-a mantentze-muga gainditzen duenean; bukle hutsa mugagabe blokeatu dezake huts egin gabe.
- Ezaugarri ortogonaleen mataldiak: `uring`, `poll` eta `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` konpilatzen dira bereizita; ez-Linux helburuetan liburu hutsa konpilatzen da, goiko mailako lan-guneak platforma arteko egiaztapena burutzeko.
- Hardware- eta ingurune-detekzioa: topologia partekatuaren detekzioak, ibilbide berean, baimendutako CPU bakoitzaren `cpu_capacity` irakurtzen du; snapshot-ak zuzenean ematen du Perf/Eff sailkapen finala (`/sys/devices/cpu_atom/cpus` zerrenda eta `cpu_capacity`-ren muturreko balioak; informaziorik ez badago, Perf gisa hartzen da). `tune` moduluak prozesu honen cgroup v2-ko `cpu.max`-aren (edo v1-eko `cpu,cpuacct` muntaiaren peko `cpu.cfs_quota_us`-aren) arbaso-kateari jarraituz erabakitzen du CPU kuota, eta ACPI plataformako mailatik edo bateriaren egoeratik abiatuta kontsumo baxuko modua; `ProfileEnv` `hio`-ren exekuzio-eraikitzaileak osatzen du, eta oinarrizko orri-tamaina eta aurrezarpenak baino ez ditu eramaten; kuota, kontsumo baxuko modua eta topologiaren snapshot-a `HardwareProfile` eratorritakoan kalkulatzen dira. `probe_eff_cpu_li`-k detekzio berean ematen du eraginkortasun-nukleoen zerrenda, `confine_eff_cpu`-k blokeatutako worker-ak multzo horretara mugatzen ditu, `bind_local_numa`-k lehen baimendutako nukleoaren NUMA nodoari `MPOL_PREFERRED` ezartzen dio, eta topologia jadanik duten deitzaileek `bind_local_numa_node` erabiltzen dute nodoa zuzenean zehazteko; kernelak onartzen ez duenean, baimenik ez dagoenean edo nodoa mugatik kanpo dagoenean `false` itzultzen du, huts egin gabe.
- Linux primitibo partekatuek: topologia, ordua, seinale motorra, zuzeneko direktorio eskanatzea, prozesu jaiotzea, memoria partekatua, fitxategi-ikuskapena eta kernel TLS [hio_linux_sys](https://docs.rs/hio_linux_sys) moduan zentralizatuta inplementatuta daude; crate honek kontratu lotura eta berriro esportazioa egiten ditu soilik.

## Ezaugarri-banderek

- Ezaugarri lehenetsiak (`uring`, `poll`): bi backend aukeran
- `uring` (`hio_uring` ere pizten du): `io_uring`-en osaketa-begizta eta `hio_uring`-en begizta gordinaren eragiketa-kodeen konstanteak
- `poll` (`hio_epoll` ere pizten du): `epoll`-en prestutasun-begizta
- `net` (`hio_posix/net` eta bi backenden `net` ere pizten ditu): bi backendek partekatutako `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`; `io_uring`-en fitxategi-tarteen taula finkoa
- `tcp` (`net`, `hio_posix/tcp` eta bi backenden `tcp` ere pizten ditu): `TcpDriver`; `io_uring`-en buffer-begiztak hartzea kudeatzen du (`ENOBUFS` berriz betetzea barne) eta `SEND_ZC`; `epoll`-en prestutasunak bidalketa eta harrera gidatzen ditu
- `ktls` (`hio_linux_sys/ktls` ere pizten du): `SOL_TLS` / `TCP_ULP` gakoen instalazioa; `tcp` ere piztuta dagoenean `LinuxSock`-ek `AsKtlsFd` inplementatzen du; ezaugarri hau piztu ondoren `ktls_supported`-ek detekzio-emaitza ematen du, eta `install_ktls`-k `install_ktls_stream` bidez instalatzen ditu bidalketa- eta harrera-gakoak
- `udp` (`net`, `hio_posix/udp` eta bi backenden `udp` ere pizten ditu): `UdpDriver`, bidalketa eta harrera masiboa, `set_ttl` / `dont_frag_ok` eta blokeatu gabeko burst bide azkarra; `io_uring`-ek gainera GSO/GRO segmentazio-bateratzea du
- `uds` (`net`, `hio_posix/uds` eta bi backenden `uds` ere pizten ditu): `UdsDriver` inplementazioa, `AF_UNIX` bidea eta socket abstraktuen konexio, bidalketa eta harrera asinkronoak
- `fs` (`hio_posix/fs`, `hio_linux_sys/fs` eta bi backenden `fs` ere pizten ditu): `LinuxFile`, `FsDriver`-en irakurketa/idazketa puntualak, `O_DIRECT`, `fsync`/`fdatasync`, aurrez-esleipena eta direktorioen kudeaketa
- `signal` (`hio_posix/signal`, `hio_linux_sys/signal` eta bi backenden `signal` ere pizten ditu): `SignalDriver`, `LinuxSignal`; bi backendek `sigaction` kudeatzailea eta esnatze-deskriptoreen tarteak partekatzen dituzte
- `shm` (`hio_linux_sys/shm` eta bi backenden `shm` ere pizten ditu): `ShmDriver` eta `LinuxShm`
- `proc` (`hio_linux_sys/proc` eta bi backenden `proc` ere pizten ditu): `ProcSpawnDriver`, `proc_spawn` eta `proc_kill`
- `tty` (`hio_posix/tty` eta bi backenden `tty` ere pizten ditu): `TtyDriver` eta `PosixRawGuard`
- `watch` (`hio_linux_sys/watch` eta bi backenden `watch` ere pizten ditu): `WatchDriver`, direktorioen zaintza, prozesuen irteeraren zainketa, deskriptore gordinen zainketa eta `LinuxMountWatch` / `LinuxMountWatchHandle`

Gutxienez `uring` edo `poll` bat behar da, bestela Linux helburua konpilazioan failatuko du. `fs` eta `tcp` aldi berean aktibatuta badira, `LinuxDriver`-rek `SendFileDriver` berriago inplementatzen du: `io_uring`-rek pipeline-pool bidez `splice` egiten du, `epoll`-rek `sendfile` erabiltzen du.

## Fitxategi antolaketa

Crate honek atzeko planaren aukeraketa eta euskarri portable geroka mantentzen ditu soilik; bi gertaera-zikloen inplementazioak berauten atzeko plan crateetan daude.

- `src/lib.rs`: moduluen antolaketa, ezaugarri-banderek eta crate erroaren esportazio publikoak.
- `src/tune.rs`: P/E nukle mota eta energia-efizientziako nukle zerrenda, cgroup CPU kotaketa, bide baxuko egoera eta NUMA lokal lotura detekzioa.
- `src/select/mod.rs`: `LinuxBackend`-en hautaketa, behin egindako detekzioa, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` eta handle-en zenbaketen kontratu-birbidalketa; `forward!`, `forward_pair!`, `forward_async_triple!` eta antzeko makro deklaratzaileek birbidalketa-inplementazioak sortzen dituzte aldaeren arabera.
- `src/select/cache.rs`: prozesu-mailako `io_uring` erabilgarritasunaren hiru egoerako cache-a (ezezaguna, erabilgarria, erabilezina), lan-nukleo guztiek detekzio-konklusio bera partekatzen dute.
- `src/select/fut.rs`: backend-aren arabera future-a zuzenean bidaltzen du, korutina-geruza bat bildu gabe, inkesta bat eta egoera-makina errepikatua aurreztuz.
- `src/select/net.rs`: bi backendek partekatutako `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw`, eta `LinuxSock`-en `AsKtlsFd` gakoen instalazioa.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: gidari kontratu bakoitza atzeko plan uneko arabera `io_uring` edo `epoll`-ra aurrebidaltzen du.
- Topologia, orduak, seinale-motorrak, direktorioen bilaketa multzoak, prozesuen deribazioa, memoria partekatua, fitxategi-zaintza eta nukleo TLS hio_linux_sys moduluak inplementatzen ditu; cratearen erroak `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` eta kTLS interfazeak birkargatzen ditu soilik.
- `io_uring` osatze-estilo inplementazioa (kernel ABI, zikloa, uzte-egitea, oihartzuna, sokeetak, bufer zikloa eta fitxategi primitiboak) [hio_uring](https://docs.rs/hio_uring) daude.
- `epoll` prest-estilo inplementazioa [hio_epoll](https://docs.rs/hio_epoll) daude.
- `examples/wake_cancel.rs`: hile arteko despertaketa, asinkro egin-ezera eta muga-ordura bufer bueltaren adibidea.

## Erabileraren eta interfazeak

Hurrengo osoko funtzionamenduko adibidea `examples/wake_cancel.rs`-rekin bat dator:

```rust
//! Linux gertaera-ziklo bakarrean nahasita oihartzuna, asinkro egin-rik egin ez eta muga bufer itzulketa.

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

  /// io_uring zirkulua.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Demo funtzioa.
  pub fn run() -> io::Result<()> {
    // Egin-rik egin ez arrunta eta muga slotak osatze-estilo atzeko planan soilik daude.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Sistemaren hila arruntak ez du ziklorik, beraz gertaera-zenbaketa igo soilik egin dezake.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asinkro egin-rik ekin ez ziklo berean osatzen da.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Mugak bufer bizirik mantentzen du, iritsita ondoren alda gabe itzultzen du.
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

### Atzeko planaren aukeraketa

- `LinuxBackend::Auto` lehenetsi detekzioa: ingurumen aldagai `HIO_LINUX_BACKEND` lehenetsiz, ondoren `/proc/sys/kernel/io_uring_disabled` irakurten da, azkenik `io_uring_setup` erreal batek balioztatzen du; arrakastaz sortutako zikloa zuzenean erabiltzen da, detekzio-ziklo gehigarria sortu gabe.
- `HIO_LINUX_BACKEND`-k `auto`, `uring`, `io_uring`, `epoll` eta `poll` onartzen ditu; beste balioek `InvalidInput` itzultzen dute.
- `LinuxDriver::with_backend`-ek atzeko planoa zuzenean behar daiteke; konpilatu gabeko atzeko planoa eskatzeak `Unsupported` itzultzen du.
- `LinuxDriver::backend`-ek erabiltzen den `IoUring` edo `Epoll` itzultzen du.
- `LinuxPlatform::new_driver` `LinuxDriver::new` baliokidea da, auto modua erabiltzen du.

### Oinarrizko gidaria eta nukle arteko despertaketa

- `LinuxPlatform`-k `Platform` inplementatzen du, `new_driver` bidez hile unearrari lotutako `Rc<LinuxDriver>` eta hile artean pasatzen den `LinuxWake` sortzen ditu.
- `LinuxDriver`-ek `IoDriver` inplementatzen du (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), eta `cfg`, `live_slot_cnt`, `as_uring` eta `as_epoll` eskaintzen ditu. Amaitze-metodoak eta zirkulu-behiketa-metodoak (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) zirkulu zehatzari dagozkio, eta `as_uring()` bidez `UringDriver` lortu ondoren deitzen dira.
- `LinuxWake`-k `RemoteWake` inplementatzen du; `wake` hila arruntentzat, `wake_from_core` deileak gidaria du eta bi aldeak `io_uring` badira mezuen ziklo zuzeneko mezuekin lehenetsi egiten du, bestela `eventfd`-era itzultzen da.

### Topologia detekzioa eta erlojua

- `LinuxTopo`-k `Topology` inplementatzen du, sisteman CPUak, NUMA nodoak, gaindun taldeak eta cpuset/cgroup murrizketak irakurtzen ditu eta nuklo-afinitate lotura eskaintzen du.
- `LinuxClock`-k `Clock` inplementatzen du, `mono_now_ns` mono-toniko nano-segundo zigilu-tenbora ematen du.
- `platform::IS_NATIVE` uneko eraikuntza Linux plataforma helburu duen edo ez adierazten du.

### Unibertsal socketak eta fitxategi-taula finkoa

`net` ezaugarria gaitu behar da.

- `UnboundSock` gertaera-ziklo zehatz batean ez lotutako sokeeta deskriptore oina inguratzen du (`AsRawFd` eta `AsFd` inplementatuz, `domain` / `sock_type` protocoloaren familia eta mota ikusteko); `sock_adopt` bidez helburu nukleara migratu daiteke.
- `LinuxSock` `io_uring` edo `epoll` aldakizunak osatzen du; `raw_fd`, `domain`, `sock_type` eta `detach_fd` eskaintzen ditu. `io_uring` aldakizunak fitxategi finko slot indezia `fixed_idx` ere badu; jabetza destruitzean slot-a automatikoki deskisteatzen eta deskriptorea itxiten du.
- `LinuxBufPool`, `LinuxManagedBuf` eta `LinuxManagedBufRaw`-k orrialdeen arrenan kudeatutako jasotze-buferrak eskaintzen dituzte; `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` eta `mapped_byte_cnt` behar daitezke, eta zuzenean `alloc` bidez aloka daiteke bat (`IoResult` itzultzen du). `tcp` aktibatuta dagoenean, `io_uring` barianteak, gainera, `pbuf_active`, `pbuf_inc` eta `enobuf_cnt` ditu; hiru behaketek `epoll`-aren poolan `None` itzultzen dute (prestatutako atzealdeek ez dute provided buffer ring), eta amaitze-poolak beti itzultzen ditu balio zehatzak; `epoll` barianteak, berriz, nukleoaren byte-adierazpenen arabera alokatzen ditu behar direnean.
- `LinuxDriver`-ren bi atzeko planek `NetDriver` inplementatzen dute (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, lehenetsitako `sock_drop`); fitxategi taula finko behaketa (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll`-n zerua itzultzen du.

### TCP transferentzia eta nukleo-zifratzea

- `tcp` ezaugarria gaituta, `LinuxDriver`-k `TcpDriver` inplementatzen du, `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO elkarrizketa euskaratuz), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` eta `tcp_shutdown` barne.
- `tcp` eta `ktls` aldi berean aktibatuta daudenean, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` konstanteak eta `TlsCryptoInfo` sailaren strukturak esportatzen dira. `LinuxSock`-eko `AsKtlsFd` inplementazioak `ktls_supported` bidez ematen du `probe_kernel_tls`-en cacheko emaitza, eta `install_ktls`-ek, `install_ktls_stream` bidez fluxurik gabeko deskribatzaileak baztertu ondoren, sartzen ditu bidalketa- eta jasotze-gakoak.

### UDP partida-prozesamendua eta segmentu-elkartzea

`udp` ezaugarria gaitu behar da.

- `LinuxDriver`-ek `UdpDriver` inplementatzen du, konfigurazio sinkronoa (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), pakete bakarreko eta multzoko jasotze- eta bidalketa asinkronoa (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), eta bide azkar ez-blokeatzailea (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) barne.
- Multzo bakoitzaren gehienezko tamaina multzoaren edukierak zehazten du; GSO pakete bakarreko kargaren gehienezko tamaina protokolo-familiaren arabera IPv4-ko 65507 byte-ra edo IPv6 natiboaren 65487 byte-ra murrizten da (`gso_max_seg` proba huts egiten duenean edo maila jaisten denean, 1 itzultzen da). Nukleoak `UDP_SEGMENT` ez badu onartzen edo muga gainditzeagatik errorea ematen badu, automatikoki zatitzen dira edo `sendmmsg` bideara aldatzen da bidaltzeko.

### Unix domeinu socketak

`uds` ezaugarria gaitu behar da.

- `LinuxDriver`-k `UdsDriver` inplementatzen du, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` eta `uds_shutdown` eskaintzen, bide eta abstraktu izen-espazio socketak euskaratuz.

### Fitxategi eragiketak eta zero-kopiatze bidalketa

- `fs` ezaugarria aktibatuta `LinuxFile` esportatzen da (`raw_fd` eta `AsRawFd`); `LinuxDriver`-k `FsDriver` inplementatzen du, `Cap::direct_io` egia denean, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring`-n `SyncMode::Data` eta `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` bidez, `epoll`-n dagokion `fdatasync`, `SyncMode::Full` `fsync` bidez), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, lehenetsitako `file_drop`, eta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `fs` eta `tcp` aldi berean aktibatuta badira, `LinuxDriver`-k `SendFileDriver::send_file_raw` inplementatzen du: `io_uring`-k nukle barruko pipeline-pareak cachean gordetzen ditu eta `splice` bidez fitxategi tartea asinkro gisa itsasteko sokeetara garatzen du; `epoll`-k `sendfile(2)` erabiltzen du zero-kopia bide bera burutzeko.
- `io_uring`-k bufer finkoak onartzen ditu: `register_buf_li` `IoSliceRaw` zerrenda bidez `IORING_REGISTER_BUFFERS` erregistratzen du, `file_read_fixed_at` eta `file_write_fixed_at` slot indeiziaren bidez `READ_FIXED` / `WRITE_FIXED` bidez joaten dira, transferentzia bakoitzeko orrialde-muine gastua ekidetzeko; `unregister_buf_li` deskisteatzen du, gidari destruitzean zikloa itxi aurretik automatikoki deskisteatuko da.
- `register_buf_li` `unsafe` modua da: erregistro denburuan bufer helbidea eta luzeak baliozkoak izan behar dira, askatu edo berri-berdezina ezin dira. `epoll` atzeko planak ez du bufer finko taularik; erregistroak `Unsupported` itzultzen du, deskisteak huts-egintza da.

### Linux ez dena xutara-eraikuntza

Ez-Linux helburuetan gidariak, sare eta fitxategi motak ez dira esportatzen; crate gorputza hutsa da, goiko lan-guneak macOS, Windows eta antzeko inguruneetan platforma arteko konpilazioa eta egiaztapena burutzeko.

# hio_epoll

Paş-xanîya amade-bûna Linux a karanîna hio. Ew xulana bûyeran a yek-nav bi nîşanderek tenê yek `epoll` hilgira û dirandina nav-hêlk, topoloji û demjimêr, rêveberiya amadebûna sokeretan, TCP, UDP, sokeretên qada Unix, operasyonên pelan, guhdariya sînyalan û şandina `sendfile` peyda dike.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) dikare rasterast vê crate-ê bikar bîne; di moda xweber de jî, dema kernel `io_uring` piştgirî nake (wekî ji 5.1 kêmtir) an destûrên konteynerê sînordar in, dikare vegere vê crate-ê. Her du heman cureyên giştî û peymana ajokerê ya [hio_trait](https://docs.rs/hio_trait) parve dikin; qata jorîn ne hewce ye ku backenda rastîn nas bike.

`epoll` nikare pelên asayî bi dest bigire; bixwehiyên girêdayî dîskê li hêlka hevpar a havza dîskê ya li gorî hewcekirinê tên danîn, bûyerên temamkirinê bi dirandinê vegere xulana bûyeran.

## Taybetmendiyên sereke

- Xulana bûyeran bi nîşanderek tenê: `epoll_create1` xulavê çêdike, `epoll_pwait2` amadebûnê bi derbasbûna demê ya nanosecond berhev dike (kernalên kevn berdewî `epoll_wait` a bi millîsanî ya berê ve yekgirtî vedigere), her giraşê herî zû 128 bûyer, piştî veqetandina bêkar 32 cih tên paşdekirin.
- Trikkirina bi qeraxê: dema soket tê pejirandin, carekê eleqeya xwendinê ya `EPOLLIN | EPOLLET | EPOLLRDHUP` tê qeydkirin; qeraxa aliyê xwendinê tenê guherîna rastîn a rewşê ragihîne. `EPOLLET` li gorî hêmanên qeydkirî kar dike, ne li gorî bitên bûyerê; ji ber vê yekê eleqeya nivîsandinê ya `EPOLLOUT` jî bi qeraxê tê trikkirin: dema nivîskar cara yekem raweste, ew tê zêdekirina heman qeydkirinê û bi domdarî dimîne; piştî vê, her car ku di dema nivîsandinê de `EAGAIN` derkeve, kernel qeraxeke nû ya amadebûna nivîsandinê ragihîne; rawestana domdar a nivîsandinê êdî `EPOLL_CTL_MOD` çênake. Ji bo her soketê, awayê eleqeyê yê ku kernel qeyd kiriye tê tomarkirin û tenê di cihê yekem de qeyd tê guhertin; heke guhertin têk biçe, bitên amadebûna bîrgehê tên paqijkirin û xeletî tê radestkirina bendana paşîn; qet wekî amade nayê hesibandin.
- Kontrolkirina cache a amadebûna aliyê xwînê: dema xwinek ji qada tamponê kêmtir be, nîşan dide ku sokeret tofandayî ye, rasterast `RD_READY` / `RD_ASSUMED` ji hev vediqet, carê paşîn ê werandînê li `epoll_pwait2` dikeve; dema xwîna temam pencere vegire, bîtên cache tên paşdekirin, kernalê ser-tetîqkirî nika ji bo heman rewşa xwendar-bûyî dîsa nake raporekê; bîtên cache carê paşîn ê werandînê rasterast ber bi kernalê ve dibin û ne li cihê nav-dawî diqetin. Encama sifir byte (nîv-agirtina alîka din) jî bîtên cache paşde dike, xwînên paşîn hîn jî rasterast 0 vedigirin. Belgeya modûlê vê invariantê ya "tofanî heta `EAGAIN` an pencereya temam paşde kirin" nîşan dide.
- Bîrgeha amadebûnê û piştrastkirina nifşan: pakêta handle-ê `Sock` a motorê parvekirî ya [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) nivîsar dike û rasterast `Rc<SockReady>` digire; di rêya germ de bitên bîrgehê dixwîne, ne ajokerê deyn dike û ne jî tabloyê kontrol dike. `SockReadyTable` ji bo her slotê nifşa `ReadyKey` piştrast dike; bûyerên kernelê yên dereng li slotên berê hatine berdan an ji nû ve hatine bikaranîn nagihîjin.
- Nîv-agirtin û veqetandina xeletiyên qelsbûyî: `EPOLLRDHUP` wekî `RD_EOF` tê tomar kirin, tenê nîşan dide ku alîka din aliyê nûsînê girtiye, çavên nûsînê na dirandîne; dema `WouldBlock` tê rûxistin, bîtên cache û `RD_ERR` qelsbûyî ji hev vediqetin, xeletiyên hîn jî hene ji hêla `EPOLLERR` a paşîn ve tên raporkirin.
- Bê şandina sînyalê: rêya `send` hemû bi `MSG_NOSIGNAL` re ye, reset a alîka din wekî xeletî vedigere, `SIGPIPE` nayê çêkirin.
- Çavpeyveya meşûr a sokeretan: dema `DriverCfg.net_busy_poll_us` ne-sifir be, sokeretên qebûnkirî (di nav de `sock_from_std_tcp` / `sock_from_std_udp`) carekê `SO_BUSY_POLL` lê dikin, û li gorî navê niha yê hêlka bixwehîkar `SO_INCOMING_CPU` lê dikin, da ku stoka torê nîv-pervekirina pakêtên werandî yên vê sokeretê li heman navê bisekîne. Dema kernal ne piştgirî dike an red dike ser vebijêrkekê, tenê rêya nîv-pervekirina giştî dimîne, qebûnkirin hîn jî serkeftî ye.
- Dirandina nav-hêlk: `EpollWake` ji `eventfd` û `AwakeFlag` a hevpar pêk tê. Dema xulana armanc di karanînê de ye tenê nîşanê dide, tenê dema armanc nêzî xewê ye hejmartinê dinivîse; dirandina piştî girtina xulavê bê-kirî ye.
- Giraşa paşoke ya bê-xwedîbûnê: rewşa amadebûna sînyalan li ser `EpollDriver` cache tê; dema guhdarî tune ye giraşa temam xwedîbûna rewşa sînyalan derbas dike; çar rêzên berdana-dereng a xwecihî-hêlk pêşîn valîtî kontrol dikin, giraşa valî ne daxûlîstina referansa lawaz dike ne jî xwedîbûna rêzê digire.
- Dubarekirina tabloya nifşî ya cihan: cihên guhdariya pellan / pêvajoyan / nîşanderên xwecihî û guhdariya montkirinê ji hêla `GenSlab` a [hio_slab](https://docs.rs/hio_slab) ve tên parvekirin, li gorî nîşan û nifşê O(1) tên diyarkirin, bûyerên dereng ên kernalê ne cihên berdanî an dubarekirî nakin.
- Qeydkirina domdar a guhdarîkirina parvekirî: guhdarîkirina peldankê ya ajokerê bi xwe yek desendera `inotify` parve dike; di bikaranîna yekem de carekê tê qeydkirin, paşê tenê eleqeya yekcarî ji nû ve tê sazkirin, û piştî qedandina bendanê qeydên kernelê nayên zêdekirin an jêbirin. `LinuxDirWatch` ya derve di her bendanê de desendera xwe bi slotekî serbixwe qeyd dike; bi girtinê re bi desenderê ve tê berdan, û her rêya hevdem wakerê xwe heye. Rêza berdana dereng xwedîtiya desenderê bi xwe re digire; jêbirina dereng êdî qeyda nû ya bi heman hejmarê û ji nû ve hatî bikaranîn bi xeletî nadele.
- Dubarekirina bingeha hevpar: [hio_posix](https://docs.rs/hio_posix) havza hêlkanên pelan û alîkarî sokeretan peyda dike, [hio_linux_sys](https://docs.rs/hio_linux_sys) topoloji, demjimêr, motorê sînyalan, scan a kûp ji pellan, çêkirina pêvajoyî, bîra hevpar, guhdariya pelan û polling a nîşanderên xwecihî peyda dike, her du paş-xaniyên Linux heman sepandinê parve dikin.
- Kopîkirina sifir di nav kernelê de: dema `fs` û `tcp` herdu jî tên vekirin, `SendFileHost` tê pêkanîn; bi rêya `libc::sendfile` navbera pelê tê şandin bo soketa herikbar, û sînorê her qutiyê ji `TRANSFER_MAX` ê vê hookê tê diyarkirin (1 MiB). Berî her bangê li her qutiyê, bitê amadebûna nivîsandinê ya bîrgehê tê kontrolkirin; tenê heke ne amade be, pêvajoyê radiweste. Piştî ku tampona şandinê tijî bibe, şandin di gera din a amadebûna nivîsandinê de berdewam dike.
- Nûvekirina hemser: `Drop` ya `EpollSock` li hêlka bixwehîkar bê-ezîm bixwepêjandina tê derxistin, cihê vedan, nîşanderê girtin û karê li cihê dirandin; `EpollFile` bi `Rc<OwnedFd>` nîşanderê parve dike, operasyonên di rê de her yek klonek xwedî dike, xwedîdarê dawî digire. Qata jorîn bi `sock_drop` / `file_drop` a default destê rasterast avê dide, berdan karê ne belav dike.
- Slice'ên taybetmendiyên ortogonal: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` — her yek bi awayekî serbixwe hatiye girtin, prensîbên têkildar bi awayê hewce tên dahûrîn; armancên ne-Linux hîn jî dikarin bên kompîlkirin.

## Kontrolkirina taybetmendiyan

- Taybetmendiyên vala yên standard: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (bi vekirina `hio_posix/net`, `hio_reactor/net`, `hio_buf` re): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, rewşa amadebûna soketê û `NetDriver` / `NetStdDriver`
- `tcp` (bi vekirina `net`, `hio_posix/tcp`, `hio_reactor/tcp` re): pêkanîna `TcpDriver`, şandin û wergirtina vektorî, pakêtên wergirtî yên bi rêvebirî ku li gorî polên mezinahiya adaptev têne kirêkirin
- `udp` (bi vekirina `net`, `hio_posix/udp`, `hio_reactor/udp` re): pêkanîna `UdpDriver`, şandin û wergirtina komî, ECN di şandin û wergirtinê de û şandina parçebandî
- `uds` (bi vekirina `net`, `hio_posix/uds`, `hio_reactor/uds` re): pêkanîna `UdsDriver`, soketên bi navên rê û navên mekanîzmayên abstrakt
- `fs` (bi vekirina `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` re): `EpollFile`, `FsDriver`, `FsExtDriver`, motorê parvekirî yê [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)
- `ktls` (bi vekirina `hio_linux_sys/ktls` re): dema `tcp` jî tê vekirin, `EpollSock` `AsKtlsFd` pêk tîne; `ktls_supported` encama tespîtkirinê ragihîne, û `install_ktls` bi rêya `install_ktls_stream` mifteyên şandin û wergirtinê saz dike
- `signal` (bi vekirina `hio_posix/signal`, `hio_linux_sys/signal` re): `SignalDriver`; handle-ê sînyalê `LinuxSignal` a hio_linux_sys e
- `shm` (bi vekirina `hio_linux_sys/shm` re): `ShmDriver` û `EpollShm`
- `proc` (bi vekirina `hio_linux_sys/proc` re): `ProcSpawnDriver`, `proc_spawn` û `proc_kill`
- `tty` (bi vekirina `hio_posix/tty` re): `TtyDriver` û `EpollRawGuard`
- `watch` (bi vekirina `hio_linux_sys/watch` re): `WatchDriver`, guhdarîkirina peldankan, bendana derketina pêvajoyan, bendana desenderên raw û guhdarîkirina tabloya montajê bi `EpollMountWatch`

Dema `fs` û `tcp` herdu jî tên vekirin, `EpollDriver` herwiha `SendFileHost` û `SendFileDriver` pêk tîne.

## Rêzkirina pelan

- `src/lib.rs`: rêzkirina modûlan, kontrolkirina taybetmendiyan û derxistina alîkar a bingeha crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, guhera bûyerên `epoll`, rewşa amadebûna hevpar `ReactorInner`, valakirina alîkar û rêzika demdirêj a `hio_slab::DeferQueue` (guherîna berdewaya nivîsandinê, berdana soket/çavdêrî).
- `src/wake.rs`: `EpollWake` ya ji `eventfd` û `AwakeFlag` pêkhatî.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, sepandina `ReactorHost`, veguhastina `NetDriver` / `NetStdDriver` ber bi motorê hevpar ve, û kontrolkirina cache a amadebûna aliyê xwînê (`note_stream_read`).
- `src/tcp.rs`: Veguhastina `TcpDriver` û şandina belavkirî ya `MSG_NOSIGNAL` a `StreamVecHost`.
- `src/udp.rs`: Veguhastina `UdpDriver` û berdana pakêt bi pakêt a `UdpBatchHost`.
- `src/uds.rs`: Veguhastina `UdsDriver`; rê û navbera abstrakt ji hêla motorê hevpar ve tên kodkirin.
- `src/fs.rs`: Destê nepê `EpollFile`, girêdana `FsBlockHost` û veguhastina `FsDriver`; operasyonên giştî ji hêla `hio_fsblock::op` ve tên peydakirin.
- `src/fs_ext.rs`: `FsExtDriver`, xwîn û nûsîna scatter-gather, kilîta qadê, girêdan û nîşana demê.
- `src/fs_bulk.rs`: Scan a kûp ji pellan û xweşnasîya agahiyên cildan a hio_linux_sys li havza dîskê tê danîn da ku were kirin.
- `src/signal.rs`: `SignalDriver`, girêdana qeydnameya sînyalê ya asta pêvajoyî a hio_linux_sys.
- `src/watch.rs`: `WatchDriver` û tabloya nifşî ya cihan a li ser `GenSlab`; çava pellan, derketina pêvajoyî û nîşanderên xwecihî.
- `src/mount.rs`: Tabloya montajê guhdarîya `EpollMountWatch` û tabloya şiyên montajê ya li ser bingeha `GenSlab` dike; her yek ji berdêvanên pir-kanalî li ser heman guhdarîyê bi `hio_slab::wait::WaitSet` tomar bûne; betalkirin tenê xwe radike, û gava bûyer digihîje, hemû berdêvanên sax tên hişyarkirin.
- `src/proc.rs`: `ProcSpawnDriver`, girêdana sepandina çêkirina pêvajoyî a hio_linux_sys.
- `src/shm.rs`: `ShmDriver` û `EpollShm`.
- `src/splice.rs`: pêkanîna `SendFileHost`, bi sînorê 1 MiB yê her carê û yek `libc::sendfile`; `SendFileDriver` daxuyanî dişîne bo `send_file_range` ya skeleta parvekirî, û dubarekirin û paşveçûn di hio_reactor de tên kirin.
- `src/net_ext.rs`: Tûnkirina sokeretan û derxistina destên xwecihî yên `NetExtDriver`.
- `src/uds_pass.rs`: Veguhastina nîşanderên pir, `MAX_PASS_FD` û alîkarî şandin û werandinê ji motorê hevpar tên.
- `src/tty.rs`: Moda xwecihî ya terminalê û xwîn û nûsîna pîvanê.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` û `epoll.rs` li ser girtina amadebûnê, tabloya slotan û rêzika demdirêjê gihîştinê peyda dike; testên entegrasyonê li gira `tests/` ne.
- Topoloji û demjimêr ji hêla hio_linux_sys ve tên peydakirin, vê crate dîsa ne derdixe.

## Bikaranîn û rûber

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Hêlka din dikare EpollWake bike clone û paşê wake bixwepêje.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Driver bingehîn û dirandina nav-hêlk

- `EpollPlatform` `Platform` di sepinde: `probe_topo` `LinuxTopo` a hio_linux_sys vedigere, `new_driver` `Rc<EpollDriver>` a girêdayî hêlka niha û `EpollWake` a ku dikare di nav hêlkanan de were clone çêdike. `EpollDriver::new` xweş e, avakirin hemû ji vê deriyê diçe.
- `EpollDriver` `IoDriver` di sepinde: `flush_submit` (modela amadebûnê rêza şandinê tune ye, hejmara sînyalên di vê giraşê de qelibandî vedigere), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (nîşanderê `epoll` vedigere) û `local_wake`.
- `EpollDriver::cfg()` `DriverCfg` ya derbasdar vedigire: berî avakirinê parametran piştrast dike; `SqPoll`, `IoPoll` û `napi` wekî bendana qutkirinê têne normalîzekirin; budçeya pollkirina mijûl a soketê û `setup_tier` bê guhertin dimînin; `register_aux_drain` hooka alîkar a valakirinê bi referansa lawaz tomark dike; piştî vekirina `fs`, `fs_pool_started` û `fs_pool` bi rêzê raporê didin û koma dîskê ya vê çerxê dest pê dikin.
- `EpollWake` `RemoteWake` di sepinde, `wake` dikare li ser hêlka her çend were xwepêjandin. Dest ji hêla `new_driver` ve tê çêkirin, clone heman `eventfd` parve dike; piştî girtina xulavê bixwehî wekî bê-kirî diguhere.
- `hio_posix::aux::AuxDrain::drain` hejmara termên di vê giraşê de tên kirin vedigere. `submit_wait` pêşîn û paşî vegertinê carekê çavkaniyên qeydkirî tofan dike, termên ku hêlka navê dide nav de hewce nabe ku binişê demjimêrê.

### Topoloji û demjimêr

- `LinuxTopo` a hio_linux_sys `Topology` di sepinde, CPUyên lojîkî yên destûrdar hêz dike û `pin_current`, `pin_verify` danîna nav peyda dike.
- `LinuxClock` a hio_linux_sys `Clock` di sepinde, `now_ns` demjimêra monoton dixwîne; `mono_now_ns` nîşana demê ya nanosecond a heman demjimêrê vedigere.
- `platform::IS_NATIVE` nîşan dide ka avakirina niha ji bo platforma Linux e yan na.

### Sokeret û tampon

Hewceye ku taybetmendiya `net` were vekirin.

- `UnboundSock` nîşanderên ku hîn ji bo xulekê nehatine girêdan qur dike, `AsRawFd` û `AsFd` di sepinde, bi `domain`, `sock_type` malbata protokolê û cure dikare were dîtin, û bi nirxê ber bi navê armanc ve tê veguhastin.
- `EpollSock` sokereta ku ji hêla xulavê ve hate qebûnkirin e, `raw_fd`, `domain`, `sock_type` û `AsRawFd` peyda dike. Vê cure hêlk di navberê de nayê bikaranîn; piştî girtinê `raw_fd` `-1` vedigere.
- `EpollBufPool` û `EpollManagedBuf` bi rêz navên cureyî yên `ManagedBufPool` û `ManagedBuf` di [hio_buf](https://docs.rs/hio_buf) de ne, bi paş-xaniyên din heman sepandinê parve dikin.
- `EpollDriver` `NetDriver` di sepinde: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` û `sock_drop` a giştî; hûn `NetStdDriver` jî di sepinde, `sock_from_std_tcp` û `sock_from_std_udp` peyda dike.
- Nîşanderên nû hemû wekî ne-asteng û `FD_CLOEXEC` tên danîn, û li gorî `SockCfg` vebijêrkên wekî dubarekirina navnîşanê, tampona şandin û werandinê û `IPV6_V6ONLY` tên sepandin.

### TCP û şandina pelan

Hewceye ku taybetmendiya `tcp` were vekirin.

- `EpollDriver` `TcpDriver` di sepinde: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` û `tcp_shutdown`.
- `tcp_connect_with` pêşîn girêdana asayî temam dike û paşê pakêta yekem dişîne; girêdana asînkrone bi amadebûna nûsbar-bûyî wekî nîşan bikar tîne, û bi `SO_ERROR` serkeftin û redkirin veqetîne.
- `tcp_recv_managed` tenê amadebûna xwînê ya ji kernalê hildiber digire, li gorî her sokeretê 3 bîtên pîvana xwe-veguherbar (K1/K2/K4/K16/K64, destpêk K4) blokek ji havzê kirî: dema xwîna temam qada blokê be yek qat berê diçe, piştî xwînên bi domdarî kurt yek qat paş de diçe, `EAGAIN` qatê di cihê xwe de bihêlê. Rêya germ nika `FIONREAD` naxwepêje, nika jî `MSG_PEEK` ji bo kontrolkirina serê qelsbûyî hewce nabe; `FIONREAD` tenê wekî deriyê xweşnasiyê ya alîkar a `NetExtDriver::sock_fionread` tên paşdekirin.
- Werandina vektora `readv` bikar tîne, şandina vektora `sendmsg` bi `MSG_NOSIGNAL` bikar tîne, 16 `iovec` an kêmtir li ser navxê ve tên danîn, zêdetir ji wê li heap tê veguhestin û bi `UIO_MAXIOV` ve tête sînirkirin. `tcp_send_zc` li `epoll` rêya zero-copy nîne, wekî `tcp_send` e.
- Dema ku `fs` û `tcp` bi hev re tên çalakkirin, `SendFileDriver::send_file_raw` navbera pelê dide skeleta hevpar `send_file_range`; kontrolkirin, dûrxistina bita binivîsandinê û dabeşkirina xeletiyan hemû di hio_reactor de tên kirin, û ev crate tenê carekê `sendfile` dike. Dema dirêjahî sifir be, berî kurtkirinê `Ok(0)` vedigere; `sendfile` vê wekî şandin heta dawiya pelê şîrove dike. Dirêjahî li gorî navbera ku `i64` dikare temsîl bike tê kurtkirin, û derbasbûna sînorê ofsetê tenê dema ku dirêjahî ji sifirê mezintir be tê ragihandin.
- Piştî vekirina `ktls`, implementasyona `AsKtlsFd` ya `EpollSock` encama kêşbûyî ya `probe_kernel_tls` bi `ktls_supported` ragihîne; `install_ktls` piştî ku bi `install_ktls_stream` handle-ên ne-herikbarî red dike, mifteyên şandin û wergirtinê saz dike; bita kapasîteyê ya `ktls` di `EpollDriver` de wekî `all(tcp, ktls)` e, gava nehatibe vekirin, false ye.

### Veguhastina UDP

Hewceye ku taybetmendiya `udp` were vekirin.

- `EpollDriver` `UdpDriver` împlemantasyon dike: sazkirina syncron `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; şandin û ragirtina asînkron `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; rêya bilez a ne-girêdayî `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Sînorê her komekê ji kapasîteya komê tê diyarkirin. Di şandin û wergirtina komî de pêşî tê hewlkirin ku bi carekê `recvmmsg` an `sendmmsg` tevahiya komê bê temamkirin; heke kernelê ew nebe, tê veguherandin bo `recvmsg` û `sendmsg`-a pakêt bi pakêt.
- `set_gro` `UDP_GRO` datîne; `gso_max_seg` bi ceribandineke yekcarî piştgiriya `UDP_SEGMENT` vedikole û li gorî malpera adresê sînorê herikînê vedigere (IPv4 65507, IPv6 65487). Heke ceribandin an vegerandina rewşê têk biçe, 1 vedigere. `udp_send_gso` parçeyan di `sendmsg`-eke yekcarî ya bi `UDP_SEGMENT` de digihîne hev; hejmara parçeyan ji kapasîteya parçekirinê ve girêdayî ye.
- Navnîşana armanc a sokereta girêdayî ji aliyê alîka din a bi qebûnkirin û `udp_connect` tomarkirî ve tê kontrolkirin, şandina kûpî `getpeername` ji bo her kûpê naxwepêje; dema navnîşana armanc ne li hev were `EISCONN` red dike.

### Sokeretên qada Unix

Hewceye ku taybetmendiya `uds` were vekirin.

- `EpollDriver` `UdsDriver` di sepinde: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` û `uds_shutdown`, piştgiriya rêyên sîstema pelan û navên abstrakt ên byteyê yekem NUL heye.
- `uds_bind` dema rûbûna `EADDRINUSE` de pêşîn rêyê lêkolîn dike; tenê termên qelsbûyî yên hîn jî pelê sokeretê bin û girêdanê red bikin tên jêbirin û dîsa têne hewl dan, guhdarên çalak û pelên asayî wekî ne di cihê xwe de dimînin.

### Operasyonên pelan

Hewceye ku taybetmendiya `fs` were vekirin.

- `EpollFile` `raw_fd`, `AsRawFd` û `Debug` peyda dike. Piştî girtinê `raw_fd` `-1` vedigere.
- `EpollDriver` `FsDriver` di sepinde: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` a giştî, û `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` piştgiriya `O_DIRECT` û nîşana girtina cache dike; xwîn û nûsîna bi cihê `pread` û `pwrite` bikar tîne, nêzêkîna pelê hevpar naherike; `SyncMode::Data` û `Barrier` ya `file_sync` bi `fdatasync` diçe, `Full` bi `fsync` diçe.
- `EpollDriver` `FsExtDriver` di sepinde: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` û `fs_set_time`.

### Sînyal

Hewceye ku taybetmendiya `signal` were vekirin.

- `EpollDriver` `SignalDriver` di sepinde, `Cap::signal` wekî `POSIX_SUPPORTED` e, û `signal_open`, `signal_next` û `signal_close` peyda dike; destê sînyalê `hio_linux_sys::signal::LinuxSignal` e, bi paş-xanîya `io_uring` heman qeydkirin û derbarê sînyalan ya asta pêvajoyî parve dike.
- Rewşa amadebûnê li ser driver cache tê; `signal_open` rast dike, `signal_close` û girtina xulavê li gorî rewşa rastîn nûve dike; giraşên bê guhdarî rewşa sînyalan na xwedî digirin.

### Avakirina multi-platform

Li binê armancên ne-Linux laşê crate valî ye, cureyên driver, tor, pel û sînyal hene tune. Ji ber vê yekê work-spaceya jorîn dikare li hawîrdorên wekî macOS, Windows karanîna multi-platform û lêkolînê temam bike.

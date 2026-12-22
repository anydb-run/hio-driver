# hio_epoll

Stèidh deiseil Linux airson runtime hio. Tha e a' cumail loop tachartasan aon-chruinn air aon lorgaire `epoll`, a' toirt seachad ciamha eadar-tnagach, togalach is uaireadan, riaghladh deiseil socaid, TCP, UDP, socaidean raon Unix, obraichean faidhle, leantainn comharran is cur `sendfile`.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) Faodar an crate seo a chleachdadh gu dìreach, no, ann am modh fèin-obrachail, tuiteam air ais chun a' crate seo nuair nach eil an criathra a' toirt taic do `io_uring` (mar eis., nas ìsle na 5.1) no nuair a tha ceadan a' chunntair cuingealaichte. Tha an dà chleachdadh a' roinn an aon sheata de sheòrsaichean poblach agus cùmhnant dràibhidh [hio_trait](https://docs.rs/hio_trait), agus mar sin chan fheum pròtacalan an t-sreath àrd fios a bhith aca dè an cùl-taice a th' ann.

Chan urrainn do `epoll` faidhlichean cumanta a stiùrachd; thèil gairmean a thaobh disga a chur thar do phòla disga cho-roinnte a dh'fheumas a bhith air a thòiseachadh air feum, agus thig tachartasan crìochnachaidh air ais don loop tachartasan le ciamha.

## Prìomh fheartan

- Loop tachartasan aon-lorgaire: chruthaicheas `epoll_create1` an loop, gheibh `epoll_pwait2` deiseil le cuing diugh (thèil niadh nas sine a chur air ais gu `epoll_wait` le millidiog air a chur suas), gu mòr 128 tachartas ann an aon shiubhal, agus 32 àite glèidhte às dèidh aiseag saor.
- Trigheadaireachd oir: nuair a thèarraigear an socket, clàraichear ùidh-leughaidh `EPOLLIN | EPOLLET | EPOLLRDHUP` aon turas; chan eil an taobh leughaidh-oir ach a' còmhdach fìor ghluasadan staid. Tha `EPOLLET` a' gabhail baili a rèir an nì chlàraichte, chan a rèir bhith thachartais; mar sin, tha ùidh-sgrìobhaidh `EPOLLOUT` cuideachd na thrigheadaireachd oir: nuair a stadaicheas an sgrìobhadair airson a' chiad uair, thathar ga chur a-steach don aon chlàradh agus a' cumail ann gu maireannach. Às dèidh sin, gach turas a bhuaireas `EAGAIN` fèin-dhealbhachd, thug an criathra oir sgrìobhail ùr; ann an staid sheasmhach, chan eil stad sgrìobhaidh a' cruthachadh `EPOLL_CTL_MOD`. Airson gach socket, clàraichear pàtran ùidh a chlàraich an criathra; chan atharraichear an clàradh ach aig a' chiad uidheamachadh; ma dh'fhailligheas atharrachadh, sguabaidh e na bitichean deisealachd tasgaichte às agus thèid an mearachd a ghabhal don ath feitheamh, gun a bhith a-riamh ga mheas mar dheiseal.
- Gàire deiseil leughaidh: nuair a tha leughadh nas giorra na comas an àmhainn, tha sin a' dearbhadh gu bheil an socaid air a thomhath, thèil `RD_READY` / `RD_ASSUMED` a sguabadh sa bhad, agus stàlaicheas an ath-thoil air `epoll_pwait2`; nuair a tha an uinneag lom làn, tha bit còmhda a' fuireach, chan aibidh niadh trigrigeadh-oir an aon staid leughailte a chur an cèile a-rithist, is bidh bit còmhda a' leigeil leis an ath-thoil fhalbhadh gu dìreach don niadh gun a bhith a' cur stad gu bràth. Thèil bit còmhda a ghleidheadh cuideachd air toradh niallas (leath-dhùnadh an eile), is leanadh leughaidhean a leanabh a' tilleadh 0 gu dìreach. Tha an riaghailt seasmhach "tomhath gu `EAGAIN` no uinneag lom làn glèidhte" air a sgrìobhadh ann an doc an tagraidh.
- Tasgadh deisealachd agus dearbhadh ginealaich: tha an t-umhach handle a' roinn `Sock` on einnsein [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) aig a bheil e a' cumail `Rc<SockReady>` gu dìreach; air a' phàirt the, leughaidh e am bit tasgaidh gun dràibhear a ghabhail air iasad no clàr a rannsachadh; nì `SockReadyTable` dearbhadh ginealaich `ReadyKey` airson gach slota, agus cha ruig tachartasan criathrag dàilte slotaichean a chaidh a leigeil ma sgaoil no ath-chleachdadh.
- Leath-dhùnadh is earradh fàs air an sgaradh: thèil `EPOLLRDHUP` a chlàradh mar `RD_EOF`, a' ciallachadh gu bheil an eile a' dèanamh dàimh air taobh na sgrìobhaidh a dhùnadh, gun a bhith a' ciamha fèithearan sgrìobhaidh; nuair a thèig `WouldBlock`, thèil bit còmhda is `RD_ERR` fàs air an sguabadh, is bidh earradh nach eil fhathast ann air a chur an cèile leis an ath `EPOLLERR`.
- Gun chomharra cur: bidh slighe `send` uile a' giùlan `MSG_NOSIGNAL`, thèil ath-thòiseachadh an eile air a thilleadh mar earradh, chan eil `SIGPIPE` air a dhèanamh.
- Polladh binn socaid: nuair nach eil `DriverCfg.net_busy_poll_us` niallas, thèil socaidean air an glacadh (gach `sock_from_std_tcp` / `sock_from_std_udp`) `SO_BUSY_POLL` a shuidheachadh aon uair, is `SO_INCOMING_CPU` a shuidheachadh a rèir a' chruinn far a bheil an t-tnagach làithreach, gus an leig an creak-lìonaidh ris a' phaca a ghabhail air an aon chruinn. Nuair nach eil an niadh a' taic no a' cur às do roghainn sam bith, thèil slighe earrach àbhaisteach a chumail, is bidh an glacadh fhathast a' soirbheachadh.
- Ciamha eadar-tnagach: tha `EpollWake` air a dhèanamh de `eventfd` is `AwakeFlag` co-roinnte. Anns a' loop-targaid a' ruith, thèil an t-suidhe a chur a-mhàin; chan eil an cunntaire air a sgrìobhadh ach nuair a tha an targaid a' dol aodach; tha ciamha às dèidh an loop a dhùnadh na ghnìomh niallas.
- Siubhal glan gun àile: tha staid sgrìobhaidh comharran air a chòmhda ann an `EpollDriver`, nuair nach eil leantainn ann, thèil an t-siubhal gu lèir a leum thar àile staid chomharran; bidh ceithir sreath sgiathadh eanta-tnagach a' dearbhadh niallas an toiseach, chan eil siubhal niallas a' dèanamh tuiteam iomraidh lag no a' gabhail àile sreath.
- Ath-choileachadh clàr àitean gin: thèil àitean leantainn cunntais / pròiseas / lorgaire tùsail is leantainn ceangail a dhìon le `GenSlab` [hio_slab](https://docs.rs/hio_slab), air an sònrachadh le innseach is gin O(1), chan builleach tachartas niadh a dhìreach air àite air a leigeil ma sgàth no air a chleachdadh a-rithist.
- Clàradh maireannach co-roinnte airson èisteachd: bidh èisteachd a' chatalog aig an dràibhear fhèin a' roinn aon dhhearbh-aithne `inotify`; aig a' chiad chleachdadh, thèid a chlàradh aon turas, agus às dèidh sin thèid dìreach an ùidh aon-ùine ath-uidheamachadh — cha tèil clàradh an criathrag a chur ris no a thoirt air falbh às dèidh don fhreagairt crìochnachadh. Bidh `LinuxDirWatch` taobh a-muigh a' clàradh a dhearbhair fhèin ann an slota fa leth gach turas a bhios e a' feitheamh; nuair a thèid a dhùnadh, thèid a leigeil ma sgaoil còmhla ris an dearbh-aithne, agus bidh waker fa leth aig gach còmhlan co-shìnte. Tha an sreath leigeil-ma-sgaoil dàilte a' giùlan seilbh an dearbh-aithne, agus mar sin cha tèil clàradh ùr le h-àireamh ath-chleachdte a sguabadh às gu mearachdach le dì-chlàradh dàilte.
- Ath-choileachadh bunait cho-roinnte: bidh [hio_posix](https://docs.rs/hio_posix) a' toirt seachad pòla-tnagach faidhlichean is cuideachadh socaid, bidh [hio_linux_sys](https://docs.rs/hio_linux_sys) a' toirt seachad togalach, uaireadan, innse comharran, scan cunntais balaidh, giùlan pròiseis, cuimhne cho-roinnte, leantainn faidhlichean is polladh lorgaire tùsail, bidh an dà stàrd Linux a' cleachdadh an aon chudromachd.
- Neoni-copaidh taobh a-staigh an criathrag: nuair a thèil `fs` agus `tcp` a chur a' chaochladh aig an aon àm, cuiridh e `SendFileHost` an gnìomh. Cleachdaidh e `libc::sendfile` gus raon faidhle a chur gu socket sruthach; thèil an uachdar aon-ghairm a mhìneachadh le `TRANSFER_MAX` an hook seo (1 MiB). Mus tèil gach bloc a ghairm, thèil am bit sgrìobhail tasgaichte a sgrùdadh an toiseach; cha stad an gnìomh ach mura h-eil e deiseal. Nuair a bhios am bufer cur-seachad làn, cumaidh an ath chuairt deisealachd sgrìobhail air a' chur air adhart.
- Dì-chriochachd co-chothromach: bidh `Drop` air `EpollSock` a' toirt às an ùidh gu sàbhailte an aghaidh cràdh air a' t-tnagach gairm, a' tilleadh an àite, a' dùnadh an lorgaire, is a' ciamha gnìomhan a dh'fhalbh; bidh `EpollFile` a' roinn an lorgaire le `Rc<OwnedFd>`, bidh gach obrach anns an t-slighe a' cumail cothang, bidh an t-uidhear mu dheireadh a' dùnadh. Leughadh ùr airson a' chumail a' phaca-tagra le `sock_drop` / `file_drop` a' mheudachadh, chan eil tasgadh a' toirt seachad gnìomhan.
- Slicean feartan orthogonal: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – gach fear air a gheatachadh gu neo-eisimeileach, prìomh-eileamaidean co-fhreagairch air an toirt a-steach mar a tha feum orra; faodaidh spursan nach e Linux a tha orra fhathast a bhith air an co-dhèanamh.

## Gatanachd feartan

- Feartan falamh àbhaisteach: `EpollPlatform`、`EpollDriver`、`EpollWake`
- `net` (a' cur a' chaochladh air `hio_posix/net`、`hio_reactor/net`、`hio_buf` cuideachd): `UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`、staid dheisealachd nan socket, agus `NetDriver` / `NetStdDriver`
- `tcp` (a' cur a' chaochladh air `net`、`hio_posix/tcp`、`hio_reactor/tcp` cuideachd): giùlan `TcpDriver`、cur-seachad is gabhail le vectar、agus pacaidhean a bharrachadh le riaghladh a rèir sheòrsa mheud atharrachail
- `udp` (a' cur a' chaochladh air `net`、`hio_posix/udp`、`hio_reactor/udp` cuideachd): giùlan `UdpDriver`、cur-seachad is gabhail ann am buidhnean、ECN airson cur-seachad is gabhail, agus cur-seachad roinnte
- `uds` (a' cur a' chaochladh air `net`、`hio_posix/uds`、`hio_reactor/uds` cuideachd): giùlan `UdsDriver`、socketan le slighean agus ainm-spàsaidh abstrach
- `fs` (a' cur a' chaochladh air `hio_posix/fs`、`hio_linux_sys/fs`、`hio_fsblock` cuideachd): `EpollFile`、`FsDriver`、`FsExtDriver`、a' roinn einnsein [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)
- `ktls` (a' cur a' chaochladh air `hio_linux_sys/ktls` cuideachd): nuair a thèil `tcp` a chur a' chaochladh aig an aon àm, cuiridh `EpollSock` `AsKtlsFd` an gnìomh; innisidh `ktls_supported` toradh an dearbhaidh, agus stàlaichidh `install_ktls` na h-uacharan cur-seachaidh is gabhail tro `install_ktls_stream`
- `signal` (a' cur a' chaochladh air `hio_posix/signal`、`hio_linux_sys/signal` cuideachd): `SignalDriver`; is e `LinuxSignal` bho hio_linux_sys an handle comharradh
- `shm` (a' cur a' chaochladh air `hio_linux_sys/shm` cuideachd): `ShmDriver` agus `EpollShm`
- `proc` (a' cur a' chaochladh air `hio_linux_sys/proc` cuideachd): `ProcSpawnDriver`、`proc_spawn` agus `proc_kill`
- `tty` (a' cur a' chaochladh air `hio_posix/tty` cuideachd): `TtyDriver` agus `EpollRawGuard`
- `watch` (a' cur a' chaochladh air `hio_linux_sys/watch` cuideachd): `WatchDriver`、èisteachd catalog、feitheamh ri crìochnachadh pròiseis、feitheamh ri dearbh-aithne thùsail, agus èisteachd ri clàr-ùmhlachaidh `EpollMountWatch`

Nuair a thèil `fs` agus `tcp` a chur a' chaochladh aig an aon àm, cuiridh `EpollDriver` `SendFileHost` agus `SendFileDriver` ris cuideachd.

## Suidheachadh faidhill

- `src/lib.rs`: eagrachadh tagraidhean, gatanachd feartan is àrachadh poblach aig freumh a' chràta.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, cearcall-tachartas `epoll`, staid deiseil co-roinneil `ReactorInner`, fhalbhaidh taiceil is còig-geàrr `hio_slab::DeferQueue` (atharrachaidhean ùidh sgrìobhaidh, sgaoileadh sòcais/àiseach).
- `src/wake.rs`: `EpollWake` air a dhèanamh de `eventfd` is `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, cudromachadh `ReactorHost`, tionndadh `NetDriver` / `NetStdDriver` gu innse cho-roinnte, is gatanachd còmhda deiseil taobh leughaidh (`note_stream_read`).
- `src/tcp.rs`: tionndadh `TcpDriver` is cur sgaoilte `MSG_NOSIGNAL` aig `StreamVecHost`.
- `src/udp.rs`: tionndadh `UdpDriver` is tuiteam paca air phaca aig `UdpBatchHost`.
- `src/uds.rs`: tionndadh `UdsDriver`; slighean is raon àbhaisgte air an codadh leis an innse cho-roinnte.
- `src/fs.rs`: paca-tagra `EpollFile` neo-thrasta, ceangal `FsBlockHost` is tionndadh `FsDriver`; obrachan coitcheann air an toirt seachad le `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, leughadh/sgrìobhadh sgaoile-cruinneachaidh, cianntaidhean raoin, ceanglaichean is mionaid-ama.
- `src/fs_bulk.rs`: a' cur scan cunntais balaidh is fiosrachadh vùil bho hio_linux_sys don phòla disga gus a choileanadh.
- `src/signal.rs`: `SignalDriver`, a' ceangal clàradh comharran pròiseis bho hio_linux_sys.
- `src/watch.rs`: `WatchDriver` is clàr àitean tagain stèidhichte air `GenSlab`; leantainn cunntais, feith pròiseas a dhol à bith is feith lorgaire tùsail.
- `src/mount.rs`: cluasgaiche clàr-montachaidh `EpollMountWatch` is clàr shliotan-montachaidh stèidhichte air `GenSlab`; air an aon chluasgaiche, tha aon `hio_slab::wait::WaitSet` clàraichte aig gach feitheamh, agus nuair a chuirear às chan eil ach am fear fhèin air a thoirt air falbh; nuair a ruigeas tachartas, dùisgeas e a h-uile feitheamh a tha fhathast beò.
- `src/proc.rs`: `ProcSpawnDriver`, a' ceangal cudromachadh giùlan pròiseis bho hio_linux_sys.
- `src/shm.rs`: `ShmDriver` is `EpollShm`.
- `src/splice.rs`: giùlan `SendFileHost`、le uachdar aon-ghairm 1 MiB agus aon ghairm `libc::sendfile`; cuiridh `SendFileDriver` an gairm air adhart gu `send_file_range` co-roinnte, agus thèil ath-ghairmean agus lùghdachadh teannaidh a dhèanamh ann an hio_reactor.
- `src/net_ext.rs`: stèidh-riaghladh socaid is àrachadh paca-tagra tùsail aig `NetExtDriver`.
- `src/uds_pass.rs`: cur thar iomadh lorgaire, `MAX_PASS_FD` is cuideachadh cur/thoill bhon innse cho-roinnte.
- `src/tty.rs`: modh tùsail teirminnail is leughadh/sgrìobhadh meud.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` is `epoll.rs` a' còmhdach geatachadh deiseil, clàr-slota is còig-geàrr; tha deuchainnean co-cheangailte ann an freumh `tests/`.
- Tha togalach is uaireadan air an toirt seachad le hio_linux_sys, chan eil a' chràta seo a' àrach iad a-rithist.

## Cleachdadh is eòine

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Faodaidh tnagach eile EpollWake a chopiesachd is wake a ghairm.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Stàrd bhunasach is ciamha eadar-tnagach

- Bidh `EpollPlatform` a' cur cudromachadh air `Platform`: thèil `probe_topo` `LinuxTopo` bho hio_linux_sys a thilleadh, bidh `new_driver` a' cruthachadh `Rc<EpollDriver>` ceangailte ris an tnagach làithreach is `EpollWake` a ghabhas a chopiesachd eadar-tnagach. Tha `EpollDriver::new` prìobhaideach, bidh gach cruthachadh a' dol tro an t-athraiche sin.
- Bidh `EpollDriver` a' cur cudromachadh air `IoDriver`: `flush_submit` (chan eil còrd làimhseachaidh aig an modail deiseil, a' tilleadh àireamh seachadairean comharran a chaidh a ghliobadh sa shiubhal seo), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (a' tilleadh lorgaire `epoll`) is `local_wake`.
- `EpollDriver::cfg()` a' tilleadh `DriverCfg` a tha a' dol an gnìomh: mus tèid a thogail, thèid na paramadairean a dhearbhadh; thèid `SqPoll`, `IoPoll` is `napi` a chur gu co-ionnan ri feitheamh le bhacadh, agus thèid buidsett rothaireachd trang nan socaid is `setup_tier` a chumail mar a tha; clàraicheas `register_aux_drain` chòmhlan chuideachaidh airson falamhachadh le iomradh lag; às dèidh `fs` a chur an gnìomh, nì `fs_pool_started` is `fs_pool` cunntas air is tòisichidh iad air a' phuill-dhiosg aig a' chuairt seo fa leth.
- Bidh `EpollWake` a' cur cudromachadh air `RemoteWake`, faodar `wake` a ghairm air tnagach sam bith. Chaidh a' phaca-tagra a ghineadh le `new_driver`, bidh copiasan a' roinneadh an aon `eventfd`; bidh gairmean às dèidh an loop a dhùnadh na ghnìomh niallas.
- Bidh `hio_posix::aux::AuxDrain::drain` a' tilleadh àireamh earrannan air an toir an siubhal seo. Bidh `submit_wait` a' tomhathadh aon uair roimh aodach is aon uair às dèidh tilleadh air tùsan air an clàradh, chan fheum earrannan a chur a-steach leis an tnagach cridhe feitheamh air uaireadair.

### Togalach is uaireadan

- Bidh `LinuxTopo` bho hio_linux_sys a' cur cudromachadh air `Topology`, a' leughadh CPUan loidsigeach a chaidh an cur an cèile is a' toirt seachad `pin_current`, `pin_verify` gus ceangal ris an chruinn.
- Bidh `LinuxClock` bho hio_linux_sys a' cur cudromachadh air `Clock`, bidh `now_ns` a' leughadh an uaireadain mhonotonaich; bidh `mono_now_ns` a' tilleadh mionaid-ama diugh dhen aon uaireadair.
- Bidh `platform::IS_NATIVE` a' comharrachadh an e plataform Linux a tha a' cruth-àireachadh làithreach air.

### Socaid is àmhainn

Feumaidh feart `net` a bhith air.

- Bidh `UnboundSock` a' gairmeachadh lorgaire nach eil fhathast air a mheasgachd ri loop sam bith, a' cur cudromachadh air `AsRawFd` is `AsFd`, faodar teaghlaichean pròtacail is seòrsa a shealltainn le `domain`, `sock_type`, agus a ghluasad luach gu cruinn-targaid.
- Tha `EpollSock` na sho-caid a chaidh a ghlacadh leis a' loop, a' toirt seachad `raw_fd`, `domain`, `sock_type` is `AsRawFd`. Chan eil an t-seòrsa seo a' dol thar-tnagach; às dèidh a dhùnadh bidh `raw_fd` a' tilleadh `-1`.
- Tha `EpollBufPool` is `EpollManagedBuf` na ainmean seòrsa ann an [hio_buf](https://docs.rs/hio_buf) airson `ManagedBufPool` is `ManagedBuf`, a' roinn an aon chudromachadh ris na cinn-eile.
- Bidh `EpollDriver` a' cur cudromachadh air `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` is `sock_drop` àbhaisteach; a' cur cudromachadh a bharrachd air `NetStdDriver`, a' toirt seachad `sock_from_std_tcp` is `sock_from_std_udp`.
- Tha lorgairean ùra air an suidheachadh uile gu neo-bhlocach is `FD_CLOEXEC`, is roghainnean mar ath-choileachadh seòlaidh, àmhainn cur/thoill is `IPV6_V6ONLY` air an cur an sàs a rèir `SockCfg`.

### TCP is cur faidhle

Feumaidh feart `tcp` a bhith air.

- Bidh `EpollDriver` a' cur cudromachadh air `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` is `tcp_shutdown`.
- Bidh `tcp_connect_with` a' crìochnachadh ceangal cumanta an toiseach, an uair sin a' cur a' chiù phaca; tha ceangal asioncronach a' cleachdadh deiseil-sgrìobhail mar chomharra, is `SO_ERROR` a' sgaradh eadar soirbheachas is dìon.
- Bidh `tcp_recv_managed` a' gabhail ach leughadh-deiseil a chaidh an niadh a chur, a' gabhail blocaichean a' phòla a rèir gin 3-bit ghotharach meud air gach socaid (K1/K2/K4/K16/K64, tùs K4): nuair a tha leughadh làn comas a' bhloca, thig e a-nas àirde aon gheàrdh; às dèidh leughaidhean giorra leantainneach, thig e a-nas ìsle aon gheàrdh; bidh `EAGAIN` a' cumail a' gheàir. Chan eil slighe teth a' gairm `FIONREAD` tuilleadh, is chan eil `MSG_PEEK` a dh'fheumas oir dhath a chomharrachadh; tha `FIONREAD` air a ghleidheadh a-mhàin mar eòine lorg cumhachd phoblach `NetExtDriver::sock_fionread`.
- Bidh toill bheactarach a' cleachdadh `readv`, bidh cur bheactar a' cleachdadh `sendmsg` le `MSG_NOSIGNAL`; 16 `iovec` no nas lugha air a' bhrag, nas motha air an glusadh chun a' chòmh is fo chrìoch `UIO_MAXIOV`. Chan eil slighe niallas-chothang aig `tcp_send_zc` air `epoll`, tha e co-ionann ri `tcp_send`.
- Nuair a thèid `fs` is `tcp` a chur an drùidht aig an aon àm, bheir `SendFileDriver::send_file_raw` raon na faide don chnaidhm choimhearsaich `send_file_range`; tha an dearbhadh, a' chur-fuadach bho bhit sgrìobhail, is roinneadh mhearachdan uile ann an hio_reactor, bidh am crate seo dìreach a' dèanamh aon `sendfile`. Bidh fad neoni a' tilleadh `Ok(0)` mus tèid a chur air crìoch, bho `sendfile` a' tuigsinn sin mar chur chun deireadh na faide; bidh an fad air a ghearradh gu raon a ghabhas a chur an cèill mar `i64`, is chan eil mearachd air offset a thar crìche ach nuair a tha an fad nas motha na neoni.
- Às dèidh `ktls` a chur an gnìomh, nì càrt `AsKtlsFd` aig `EpollSock` cunntas air toradh cache `probe_kernel_tls` tro `ktls_supported`; às dèidh do `install_ktls` diùltadh làimhsealaichean nach eil stoidhliche tro `install_ktls_stream`, stàlaichidh e iuchraichean tarraing is cur; tha bit comais `ktls` aig `EpollDriver` co-ionann ri `all(tcp, ktls)`; ma chan eil e air a chur an gnìomh, tha e fals.

### Gluasad UDP

Feumaidh feart `udp` a bhith air.

- `EpollDriver` a' cur an gnìomh `UdpDriver`: sònrachadh sincronach `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; cur a-steach/a-mach asincronach `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; slighe luath gun bhloc `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Tha uachdar aon bhaids air a dhearbhadh le còmhdaireachd a' bhaids. Tha iolraid bhaids roghnach aon `recvmmsg` no `sendmmsg` a chleachdadh airson a' bhaids gu lèir a chrìochnachadh, a' tilleadh gu `recvmsg` is `sendmsg` pacaig air pacaig nuair nach eil an niùclas air a chur an gnìomh.
- Bidh `set_gro` a chur `UDP_GRO` an drùidht; tha `gso_max_seg` a' lorg taic `UDP_SEGMENT` le aon sheata deuchainn, a' tilleadh uachdar na chuing a rèir teaghlach seòladaireachd (IPv4 65507, IPv6 65487), a' tilleadh 1 nuair a dh'fhailligheas an deuchainn no a' chur-fuadach; bidh `udp_send_gso` a' cur nan roinnean ann an aon `sendmsg` le `UDP_SEGMENT`, is tha àireamh nan roinnean fo chuing còmhdaireachd roinneachd.
- Bidh seòladh-targaid socaid cheangailte air a dhearbhadh le pàirtí a chaidh a chòmhda aig glacadh is `udp_connect`, chan eil cur bhalaidh a' gairm `getpeername` gu balaidean; nuair nach eil seòladh-targaid a' freagairt, thèil dìon le `EISCONN`.

### Socaidean raon Unix

Feumaidh feart `uds` a bhith air.

- Bidh `EpollDriver` a' cur cudromachadh air `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` is `uds_shutdown`, a' taic slighean siostam-faidhlichean is ainmean àbhaisgte le NUL mar a' chiù bhiote.
- Nuair a lorgas `EADDRINUSE`, nì `uds_bind` deuchainn air a' chlò an toiseach; chan eil ach earrann dhathach nach eil fhathast na fhaidhle-shocaid is a dhìonas ceangal air a cur às is a dhèanamh a-rithist; bidh luchd-èisteachd gnìomhach is faidhlichean cumanta air an cumail far a bheil iad.

### Obraichean faidhle

Feumaidh feart `fs` a bhith air.

- Bidh `EpollFile` a' toirt seachad `raw_fd`, `AsRawFd` is `Debug`. Às dèidh a dhùnadh bidh `raw_fd` a' tilleadh `-1`.
- Bidh `EpollDriver` a' cur cudromachadh air `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` àbhaisteach, is `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Bidh `file_open` a' taic `O_DIRECT` is comhairle dhùn còmhda; bidh leughadh/sgrìobhadh le suim a' cleachdadh `pread` is `pwrite`, gun a bhith a' gluasad comasan-coitcheann faidhle; bidh `SyncMode::Data` is `Barrier` aig `file_sync` a' gabhail `fdatasync`, bidh `Full` a' gabhail `fsync`.
- Bidh `EpollDriver` a' cur cudromachadh air `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` is `fs_set_time`.

### Comharran

Feumaidh feart `signal` a bhith air.

- Bidh `EpollDriver` a' cur cudromachadh air `SignalDriver`, tha `Cap::signal` na `POSIX_SUPPORTED`, is a' toirt seachad `signal_open`, `signal_next` is `signal_close`; is e `hio_linux_sys::signal::LinuxSignal` a th' ann am paca-tagra comharran, a' roinn an aon chlàradh is dealbhadairean comharran pròiseis ris an stàrd `io_uring`.
- Tha staid sgrìobhaidh air a chòmhda air an stàrd; bidh `signal_open` a' cur gu fìor, bidh `signal_close` is a dhùnadh a' chuibhneachaidh a' ùrachadh a rèir staid fhìor; chan eil siubhail gun leantainn a' gabhail àile staid chomharran.

### Cruth-àireachd eadar-phlataform

Air targaichean neo-Linux tha prìomh chuid a' chràta fosgach, chan eil seòrsaichean stàrd, lìonaidh, faidhle no comharran ann. Faodaidh an sgìre-obrach àrd air sgòr sin cruth-àireachd is sgrùdadh eadar-phlataform a chrìochnachadh ann an àiteachan mar macOS, Windows msaa.

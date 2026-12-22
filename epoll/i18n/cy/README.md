# hio_epoll

Penefnbariad Linux baroder y rhedegyn hio. Mae'n carchu cylch digwyddiadau un-caernïol ar ddisgrifwr `epoll` unigol, gan darparu deffro croes-ffrwyth, tobyleg a chloci, rheoli baroder sietiau, TCP, UDP, sietiau Unix domain, gweithrediadau ffeil, gwylio signalau a chanolfod `sendfile`.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) Gellir defnyddio'r crate hwn yn uniongyrchol, neu, yn y modd awtomatig, gwrthdroi ato pan na gefnogir `io_uring` gan y kernel (er enghraifft, fersiwn is na 5.1) neu pan fo hawliau'r cynhwysydd yn gyfyngedig. Mae'r ddau yn rhannu'r un set mathau cyhoeddus a chontract gyriant [hio_trait](https://docs.rs/hio_trait), felly nid oes angen i rotocodau'r haen uwch wybod pa gefndir yw'r un wirioneddol.

Ni all `epoll` gyrru ffeiliau arferol; caiff galwadau sy'n ymwneud â disgiau eu trosglwyddo i ffrwyth tawel disgiau cyffredin a wnaethpwyd ar ofn, gydag digwyddiadau cwblhau'n dychwelyd i'r cylch digwyddiadau ar ddeffro.

## Nodweddau craidd

- Cylch digwyddiadau un-dysgrifwr: mae `epoll_create1` yn creu'r cylch, mae `epoll_pwait2` yn casglu baroder gydag amser ddigwyd nanosecond (gyda gwrthrych hyn yn disgyn i `epoll_wait` gydag amser ddigwyd milieiliad wedi'i gylchu i fyny), hyd at 128 o ddigwyddiadau fesul cylch, gyda 32 o safleoedd yn cael eu cadw ar ôl adennu gwag.
- Ysgogiad ymylol: wrth fabwysiadu soced, cofrestrir diddordeb darllen unwaith gyda `EPOLLIN | EPOLLET | EPOLLRDHUP`; dim ond pan fydd y cyflwr mewn gwirionedd yn newid y cyflwynir hysbysiad gan yr ymyl darllen. Mae `EPOLLET` yn gweithredu yn ôl y cofrestriad, nid yn ôl bit digwyddiad, felly mae diddordeb ysgrifennu `EPOLLOUT` hefyd yn ysgogi yn ymylol: pan fydd yr ysgrifennydd yn stopio am y tro cyntaf, ychwanegir ef at yr un cofrestriad ac mae'n aros yno; ar ôl hynny, bob tro y bydd ysgrifennu yn wynebu `EAGAIN`, bydd y kernel yn cyflwyno ymyl ysgrifennadwy newydd, ac ni fydd sefyllfaoedd sefydlog lle mae ysgrifennu wedi stopio neu'n aros yn achosi `EPOLL_CTL_MOD` bellach. Mae pob soced yn cofnodi'r patrymau diddordeb a gofrestrwyd gan y kernel, ac dim ond pan gaiff eu gosod am y tro cyntaf y newidir y cofrestriad; os fethir newid, caiff y bit parod yn y storfa ei glirio a'r gwall ei drosglwyddo i'r arolygiad nesaf, heb ei ystyried byth yn barod.
- Llywio grynchi baroder ochr darl: prynhynny darll sydd yn llai na chymdeithaswch y stwff, tynnir bod y siet wedi'i gwacaru, caiff `RD_READY` / `RD_ASSUMED` eu glirio ar unwaith, ac mae'r derbyn nesaf yn sefydlu ar `epoll_pwait2`; prynhynny darll y fan gyfan o'r ffenestr, mae'r bit grynchi'n cael ei gadw, nid yw gwrthrych targyffwr ymyl yn ailadrodd yr un cyflwr darl-adwy, ac mae'r bit grynchi'n canu i'r derbyn nesaf fynd yn union i'r gwrthrych heb sefydlu am byth. Mae canlyniad zer byth (clodd gan y gwyddog) hefyd yn cadw'r bit grynchi, a chafniadau nesaf yn parhau i ddychwelyd 0 yn union. Mae dogfennaeth y modwl yn nodi'r angydnaws "cwacaru hyd at `EAGAIN` neu gadw ffenestr llawn" hon.
- Storfa parod a chadarnhau cenedlaethol: mae'r pwynt clymu yn rhannu `Sock` o [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) y beiriant, ac yn dal `Rc<SockReady>` yn uniongyrchol; yn y llwybr poeth, darllenir y bit storfa heb fenthyg y gyriant na chwilio'r tabl; mae `SockReadyTable` yn cadarnhau cenedlaeth `ReadyKey` ar gyfer pob slot, fel nad yw digwyddiadau kernel sy'n cyrraedd yn hwyr yn taro slotiau sydd eisoes wedi'u rhyddhau neu wedi'u hailddefnyddio.
- Clodd a gwallau hewydol gwyliedig: mae `EPOLLRDHUP` yn cael ei nodi fel `RD_EOF`, yn dangos dim ond bod y gwyddog wedi cau'r ochr ysgrif, heb deffro aros ysgrif; prynhynny cyfarwys `WouldBlock`, caiff y bit grynchi a `RD_ERR` hewydol eu glirio, ac mae gwallau sy'n parhau i fod yn cael eu hysbysu gan `EPOLLERR` nesaf.
- Anfon heb signal: mae llwybr `send` yn unedig gyda `MSG_NOSIGNAL`, mae ailgychu gan y gwyddog yn cael ei ddychwelyd fel gwall, heb greu `SIGPIPE`.
- Plellfeyr digys sietiau: prynhynny nad yw `DriverCfg.net_busy_poll_us` yn sero, caiff sietiau a ddargysgu (gan gynnwys `sock_from_std_tcp` / `sock_from_std_udp`) `SO_BUSY_POLL` ei osod unwaith, ac yn ôl y caernïol lle mae'r ffrwyth galw ar y pryd mae `SO_INCOMING_CPU` yn cael ei osod, gan gadw i'r steg ryddegos gyrru interriwtsyn sof y siet hwn ar yr un caernïol. Os nad yw'r gwrthrych yn cefnogaethu neu'n gwrthod unrhyw opsiwn, rhoddir y llwybr interriwtsyn rhagosodedig ar gyfer, ac mae dargysgu'n dal yn llwyddiannus.
- Deffro croes-ffrwyth: mae `EpollWake` wedi'i ffurffu o `eventfd` a `AwakeFlag` cyffredin. Prynhynny y cylch targed yn gweithredu, mae'n gosod y rhif; dim ond prynhynny y cylch targed ar fin cysuro y caiff y cyfrifnydd ei ysgrifennu; mae deffro ar ôl cau'r cylch yn weithred gwag.
- Cylch glân sero-loen: mae cyflwr gwylio signalau wedi'i grynchi ar `EpollDriver`, prynhynny nad oes gwylio, caiff y cylch cyfan beidio â lenu cyflwr signalau; ceir gwirio na chwedlo'r chwech tawel hwadlog leol-gylch yn gyntaf, a chylch wag yn gwneud dim daddasu loen gwan na lenu tawel.
- Aildefnydd tablw cyfnodau: mae safleoedd gwylio cyfeiriadur / proses / disgrifwr gwreiddiol a gwylio gosod yn cael eu cadw gan `GenSlab` [hio_slab](https://docs.rs/hio_slab), yn lleol yn O(1) yn ôl mynyth ac cyfnod, nid yw digwyddiadau hwyr o'r gwrthrych yn taro safle sydd eisoes wedi'i ryddhau neu'n ei aildefnyddio.
- Cofrestriad parhaus gwrando rhannu: mae gwrando ar ddirfeydd sydd gan y gyriant ei hun yn rhannu un disgrifiadur `inotify`; pan gaiff ei ddefnyddio am y tro cyntaf, caiff ei gofrestru unwaith, ac ar ôl hynny dim ond diddordeb unwaith a adnewyddir, heb ychwanegu na dileu cofrestriadau kernel ar ôl i'r aros ddod i ben; mae `LinuxDirWatch` allanol yn cofrestru ei ddisgrifiadur ei hun mewn slot ar wahân bob tro y mae'n aros, ac wrth cau ryddheir y cofrestriad ynghyd â'r disgrifiadur, gyda waker ar wahân ar gyfer pob llwybr cydamserol; mae'r ciw rhyddhau oedi yn dal perchnogaeth y disgrifiadur, felly ni chaiff cofrestriad newydd sy'n aildefnyddio'r un rhif ei ddileu'n anghywir gan anghofrestru sy'n cyrraedd yn hwyr.
- Aildefnydd sylfaen gyffredin: mae [hio_posix](https://docs.rs/hio_posix) yn darparu tawel ffrwythau ffeil a chymorth sietiau, mae [hio_linux_sys](https://docs.rs/hio_linux_sys) yn darparu tobyleg, cloci, einjen signalau, synhwyra cyfeiriadur batch, cynnal prosesau, cof cysylltiedig, gwylio ffeil a phlellfeyr disgrifwr gwreiddiol, gyda'r ddau benefnbariad Linux yn rhannu'r un gweithredu.
- Dim copiwr yn y kernel: pan gaiff `fs` a `tcp` eu hariannu ar yr un pryd, cyflawnir `SendFileHost`, sy'n defnyddio `libc::sendfile` i anfon cyfnod o ffeil i soced ffrydio; pennir y terfyn ar gyfer un trosglwyddiad gan `TRANSFER_MAX` y hook hwn (1 MiB); cyn bob galwad bloc, gwirir y bit ysgrifennadwy yn y storfa yn gyntaf, ac dim ond os nad yw'n barod y stopir; pan fydd y bwffer anfon yn llawn, parhau'r trosglwyddiad yn y rownd ysgrifennu barod nesaf.
- Datddefradu cydamser: mae `Drop` ar `EpollSock` yn dymaturo diddordeb, yn dychwelyd y safle, yn cau'r disgrifwr a'n deffro tasgau sefydlog mewn diogelwch canslo ar y ffrwyth galw; mae `EpollFile` yn rhannu'r disgrifwr trwy `Rc<OwnedFd>`, gyda gweithrediadau ar y daith yn dal gopïau, ac yn cael y ddalwr olaf eu cau. Mae'r haen uwch yn gadael y dalem trwy'r `sock_drop` / `file_drop` rhagosodedig, heb dascwl gweithredu.
- Slysgiau nodweddiadol ogyryddol: mae `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` pob un wedi'i rhwygudo'n annibynnol, gan gyflwyno'r meini cyfatebol ar ddiofyn; mae targedau llain na Linux yn dal i gyfansoddi.

## Rheoli nodwedd

- Nodweddion gwag rhagosbar: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (ynghyd ag hariannu `hio_posix/net`, `hio_reactor/net`, `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, cyflwr parod socedau a `NetDriver` / `NetStdDriver`
- `tcp` (ynghyd ag hariannu `net`, `hio_posix/tcp`, `hio_reactor/tcp`): gweithrediad `TcpDriver`, anfon a derbyn fectorau, a phacio derbyniol a reolir trwy rent blociau yn ôl dosbarth maint addasol
- `udp` (ynghyd ag hariannu `net`, `hio_posix/udp`, `hio_reactor/udp`): gweithrediad `UdpDriver`, anfon a derbyn ar y cyd, anfon a derbyn ECN, a thrydarthiad anfon
- `uds` (ynghyd ag hariannu `net`, `hio_posix/uds`, `hio_reactor/uds`): gweithrediad `UdsDriver`, socedau llwybr a gofod enw abstract
- `fs` (ynghyd ag hariannu `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, gan rannu'r beiriant [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)
- `ktls` (ynghyd ag hariannu `hio_linux_sys/ktls`): pan gaiff `tcp` ei hariannu hefyd, mae `EpollSock` yn gweithredu `AsKtlsFd`; mae `ktls_supported` yn adrodd canlyniadau'r canfod, ac mae `install_ktls` yn gosod allweddi anfon a derbyn trwy `install_ktls_stream`
- `signal` (ynghyd ag hariannu `hio_posix/signal`, `hio_linux_sys/signal`): `SignalDriver`, lle mae'r deil signal yn `LinuxSignal` o `hio_linux_sys`
- `shm` (ynghyd ag hariannu `hio_linux_sys/shm`): `ShmDriver` a `EpollShm`
- `proc` (ynghyd ag hariannu `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` a `proc_kill`
- `tty` (ynghyd ag hariannu `hio_posix/tty`): `TtyDriver` a `EpollRawGuard`
- `watch` (ynghyd ag hariannu `hio_linux_sys/watch`): `WatchDriver`, gwrando ar ddirfeydd, aros am ddianc prosesau, aros am ddisgrifiaduron crai, a gwrando ar dtabl fowntio `EpollMountWatch`

Pan gaiff `fs` a `tcp` eu hariannu ar yr un pryd, mae `EpollDriver` hefyd yn gweithredu `SendFileHost` a `SendFileDriver`.

## Trefniant ffeil

- `src/lib.rs`: trefniant modwlau, rheoli nodwedd ac allforiad cyhoeddus gwreiddiol y crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, cylch digwyddiadau `epoll`, cyflwr baroddeb rhannol `ReactorInner`, gwacáu cymorth a chwestiell diweddigedig `hio_slab::DeferQueue` (newid diddordeb ysgrifennu, rhyddhau sset/glywsynnau).
- `src/wake.rs`: `EpollWake` wedi'i ffurffu o `eventfd` a `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, gweithredu `ReactorHost`, trosglwyddo `NetDriver` / `NetStdDriver` i'r einjen cyffredin, a llywio grynchi baroder ochr darl (`note_stream_read`).
- `src/tcp.rs`: trosglwyddo `TcpDriver` ac anfon gwasgar `MSG_NOSIGNAL` ar `StreamVecHost`.
- `src/udp.rs`: trosglwyddo `UdpDriver` a disgyniad pecynnus ar `UdpBatchHost`.
- `src/uds.rs`: trosglwyddo `UdsDriver`; mae llwybr a namespace absolt yn cael eu codi gan y einjen cyffredin.
- `src/fs.rs`: dalem `EpollFile` anhysbryd, cysyllt `FsBlockHost` a throsglwyddo `FsDriver`; mae gweithrediadau cyffredinol yn cael eu darparu gan `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, darll/anfon gwasgar a chasglu, clethio cylchran, cysyllt a stamp amser.
- `src/fs_bulk.rs`: rhoi synhwyra cyfeiriadur batch a hysbysiad cylchran o hio_linux_sys i'r tawel disgiau eu gweithredu.
- `src/signal.rs`: `SignalDriver`, yn cysylltu cofrestr signalau lefel proses hio_linux_sys.
- `src/watch.rs`: `WatchDriver` a thablw tocwnau yn seiliedig ar `GenSlab`; aros cyfeiriadur, gorffen proses a phlellfeyr disgrifwr gwreiddiol.
- Mae'r tabl montio yn gwylio `EpollMountWatch` a thabl slotiau montio sy'n seiliedig ar `GenSlab`; mae gan bob un o'r arolygon aml-lwybr ar yr un gwranno un `hio_slab::wait::WaitSet` wedi'i gofnodi, ac mae canslo dim ond yn tynnu ei hun; pan ddaw digwyddiad, mae'n ysgogi pob arolyg sydd byw.
- `src/proc.rs`: `ProcSpawnDriver`, yn cysylltu gweithredu cynnal prosesau hio_linux_sys.
- `src/shm.rs`: `ShmDriver` a `EpollShm`.
- `src/splice.rs`: gweithrediad `SendFileHost`, gyda therfyn un trosglwyddiad o 1 MiB ac un galwad `libc::sendfile`; mae `SendFileDriver` yn trosglwyddo at y craidd gyffredin `send_file_range`, gyda ailgeisio ac ymddeoliad mewn `hio_reactor`.
- `src/net_ext.rs`: tywydd siet a allforiad dalem gorfen `NetExtDriver`.
- `src/uds_pass.rs`: pasio disgrifwrau lluosog, mae `MAX_PASS_FD` a chymorth anfon/darll o'r einjen cyffredin.
- `src/tty.rs`: modd gorffen terminal a darll/anfon maint.
- `tests/unit/`: mae `net.rs`, `mount.rs`, `watch.rs` a `epoll.rs` yn gorchuddio rhwygodi baroddeb, tablau slotiau a chwestiell diweddigedig; mae prawf integreiddio yn y cartref `tests/`.
- Mae tobyleg a chloci yn cael eu darparu gan hio_linux_sys, nid yw'r crate hwn yn ailallforio.

## Defnydd a rhyngwyneb

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Gall ffrwythau eraill gloi EpollWake yna galw wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Drif sylfaenol a deffro croes-ffrwyth

- Mae `EpollPlatform` yn gweithredu `Platform`: mae `probe_topo` yn dychwelyd `LinuxTopo` o hio_linux_sys, mae `new_driver` yn creu `Rc<EpollDriver>` wedi'i gysylltu â'r ffrwyth presennol a `EpollWake` a gellir ei gloi ar draws ffrwythau. Mae `EpollDriver::new` yn breifat, mae adeiladu yn mynd trwy'r fynedfa hon yn unedig.
- Mae `EpollDriver` yn gweithredu `IoDriver`: `flush_submit` (nid oes dorf cynnal yn y model baroder, yn dychwelyd nifer y signalau sydd wedi'u gwahardd yn y cylch hwn), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (yn dychwelyd disgrifwr `epoll`) a `local_wake`.
- Mae `EpollDriver::cfg()` yn dychwelyd y `DriverCfg` sy'n dod i rym: cyn ei adeiladu, gwirir y paramedrau; mae `SqPoll`, `IoPoll` a `napi` yn cael eu normalu i arolyg torri, tra bod cyllideb arolyg prysur y soced a `setup_tier` yn cael eu cadw fel y maent; mae `register_aux_drain` yn cofnodi crochen tynnu cymorth â gwyliediadau gwan; ar ôl galluogi `fs`, mae `fs_pool_started` a `fs_pool` yn adrodd a dechrau pool ddisg y cylch hwn, yn y drefn honno.
- Mae `EpollWake` yn gweithredu `RemoteWake`, gellir galw `wake` ar unrhyw ffrwyth. Mae'r dalem yn cael ei gynhyrchu gan `new_driver`, mae gloi yn rhannu'r un `eventfd`; ar ôl cau'r cylch, mae galw yn troi'n weithred gwag.
- Mae `hio_posix::aux::AuxDrain::drain` yn dychwelyd nifer y manylion a brosesuwyd yn y cylch hwn. Mae `submit_wait` yn gwacaru gwahoddiadau cofrestredig unwaith cyn cysuro ac unwaith ar ôl dychwelyd, nid oes angen ar fynegion a gansoddir gan y prif ffrwyth aros i'r amserlen.

### Tobyleg a chloci

- Mae `LinuxTopo` o hio_linux_sys yn gweithredu `Topology`, yn darll CPUau rhyngweithiol a ganiateir eu defnyddio ac yn darparu `pin_current`, `pin_verify` i gysylltu caernïol.
- Mae `LinuxClock` o hio_linux_sys yn gweithredu `Clock`, mae `now_ns` yn darll cloci unigrychiol; mae `mono_now_ns` yn dychwelyd stamp amser nanosecond yr un cloci.
- Mae `platform::IS_NATIVE` yn dangos a yw'r adeiladu presennol yn targedu platfform Linux.

### Sietiau a chwble

Mae'n rhaid cau `net`.

- Mae `UnboundSock` yn rhwyddo disgrifwr nad yw eto wedi'i gysylltu â chylch penodol, yn gweithredu `AsRawFd` a `AsFd`, gellir gweld deulu a math protocolau gyda `domain`, `sock_type`, ac yn cael ei gario i'r caernïol targed yn ôl gwerth.
- Mae `EpollSock` yn siet a ddargysguwyd gan y cylch, yn darparu `raw_fd`, `domain`, `sock_type` a `AsRawFd`. Nid yw'r math hwn yn croes-ffrwyth; ar ôl cau, mae `raw_fd` yn dychwelyd `-1`.
- Mae `EpollBufPool` a `EpollManagedBuf` yn aliadau math ar `ManagedBufPool` a `ManagedBuf` yn [hio_buf](https://docs.rs/hio_buf) yn unigol, yn rhannu'r un gweithredu â phenefnbariad eraill.
- Mae `EpollDriver` yn gweithredu `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` a'r `sock_drop` rhagosodedig; hefyd yn gweithredu `NetStdDriver`, yn darparu `sock_from_std_tcp` a `sock_from_std_udp`.
- Mae disgrifwrau newydd yn cael eu gosod yn unedig fel anghlo a `FD_CLOEXEC`, ac yn cael eu gweithredu yn ôl `SockCfg` gydag opsiynau aildefnyddio cyfeiriad, cwbl anfon/darll a `IPV6_V6ONLY` a rhywun.

### TCP a chanfon ffeil

Mae'n rhaid cau `tcp`.

- Mae `EpollDriver` yn gweithredu `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`.
- Mae `tcp_connect_with` yn cwblhau cysylltiad arferol yna'n anfon y phec cyntaf; mae cysylltiad asinc yn defnyddio baroder ysgrifosod fel signal, ac yn gwahaniaethu llwyddiad a gwrthod gyda `SO_ERROR`.
- Mae `tcp_recv_managed` yn derbyn baroder darl a ddarparir gan y gwrthrych dim ond, yn rhentio blockiau tawel yn ôl classau maint cyd-adeiladu 3 bit fesul siet (K1/K2/K4/K16/K64, cynnar K4): prynhynny darll i grynchi'r block, codi un radd; ar ôl darlliadau byr cyfain, tynnu un radd; mae `EAGAIN` yn cadw'r radd. Nid yw'r llwybr poeth yn galw `FIONREAD` mwyach, na chais `MSG_PEEK` i adolygu ymylau hen; mae `FIONREAD` wedi'i gadw dim ond fel rhyngwyneb ymchwilio gallu cyhoeddus `NetExtDriver::sock_fionread`.
- Mae derbyn fectorol yn defnyddio `readv`, anfon fectorol yn defnyddio `sendmsg` gyda `MSG_NOSIGNAL`, hyd at 16 o `iovec` ar y stec, ar ôl hynny'n symud i'r bryn ac wedi'u cyfyngu gan `UIO_MAXIOV`. Nid oes llwybr zero-clipu ar `epoll` ar `tcp_send_zc`, yn debyg i `tcp_send`.
- Pan fo `fs` a `tcp` wedi'u hanfon ar yr un pryd, mae `SendFileDriver::send_file_raw` yn trosglwyddo'r cyfnod ffeil i'r craidd cydweithredol `send_file_range`; mae gwirio, osgoi'r bit ysgrifennadwy a dosbarthu camgymeriadau'n digwydd yn hio_reactor, ac nid yw'r crate hwn ond yn gwneud un `sendfile`. Mae hyd sero'n dychwelyd `Ok(0)` cyn y clampio, ac mae `sendfile` yn ei ddehongli fel anfon i ben y ffeil; caiff y hyd ei dorri i'r cyfnod y gall `i64` ei gynrychioli, ac nid yw camgymeriad o symudfa'n cael ei godi ond pan fo'r hyd yn fwy na sero.
- Ar ôl galluogi `ktls`, mae gweithrediad `AsKtlsFd` o `EpollSock` yn defnyddio `ktls_supported` i adrodd canlyniad storio `probe_kernel_tls`, ac mae `install_ktls`, ar ôl gwrthod delwyr nad ydynt yn llif trwy `install_ktls_stream`, yn gosod allweddion derbyn a anfon; mae bit gallu `ktls` o `EpollDriver` yn hafal i `all(tcp, ktls)`, ac os nad yw wedi'i alluogi, mae'n ffals.

### Trosglwyddo UDP

Mae'n rhaid cau `udp`.

- `EpollDriver` yn gweithredu `UdpDriver`: gosod cyncord `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; anfon/cymryd anghynerth `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; llwybr cyflym anghatlas `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Penderfynir uchafswm pob batch gan gapasiti'r batch. Ar gyfer derbyn ac anfon mewn batch, defnyddir un `recvmmsg` neu `sendmmsg` i gwblhau'r batch cyfan yn gyntaf; os nad yw'r craidd wedi'i grynhoi, ceir disgyn i `recvmsg` a `sendmsg` fesul pecyn.
- Mae `set_gro` yn gosod `UDP_GRO`; mae `gso_max_seg` yn defnyddio un gosod prawf i ganfod cefnogaeth `UDP_SEGMENT`, gan ddychwelyd yr uchafswm llwyth yn ôl yr arfaeth cyfeiriad (IPv4 65507, IPv6 65487), ac yn dychwelyd 1 pan fo'r prawf neu'r ailosod yn methu; mae `udp_send_gso` yn cyfuno'r segmentau i un `sendmsg` sy'n defnyddio `UDP_SEGMENT`, gyda nifer y segmentau yn cael ei gyfyngu gan gapasiti'r segmentau.
- Mae cyfeiriad targed siet cysylltiedig yn cael ei gadarnhau gan y gwyddog a grynchiwyd gan dargysgu a `udp_connect`, nid yw anfon batch yn galw `getpeername` fesul batch; prynhynny nad yw cyfeiriad targed yn cyfateb, caiff ei wrthod yn unffurff â `EISCONN`.

### Sietiau Unix domain

Mae'n rhaid cau `uds`.

- Mae `EpollDriver` yn gweithredu `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`, yn cefnogaethu llwybr system ffeil a enw absolt gyda NUL fel y byth cyntaf.
- Prynhynny bod `uds_bind` yn cyfarwys `EADDRINUSE`, caiff y llwybr ei archwilio yn gyntaf; dim ond eitemiau hen sydd yn dal i fod yn ffeil siet a'n gwrthod cysylltu sy'n cael eu dileu ac eu ceisio eto; mae gwyliwyr gweithredig a ffeiliau cyffredinol yn parhau fel maen nhw.

### Gweithrediadau ffeil

Mae'n rhaid cau `fs`.

- Mae `EpollFile` yn darparu `raw_fd`, `AsRawFd` a `Debug`. Ar ôl cau, mae `raw_fd` yn dychwelyd `-1`.
- Mae `EpollDriver` yn gweithredu `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, y `file_drop` rhagosodedig, a `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Mae `file_open` yn cefnogaethu `O_DIRECT` ac awgrym grynchi gwan; mae darll/anfon leoledig yn defnyddio `pread` a `pwrite`, heb symud lludfa ffeil gyffredin; mae `SyncMode::Data` a `Barrier` o `file_sync` yn mynd trwy `fdatasync`, mae `Full` yn mynd trwy `fsync`.
- Mae `EpollDriver` yn gweithredu `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` a `fs_set_time`.

### Signalau

Mae'n rhaid cau `signal`.

- Mae `EpollDriver` yn gweithredu `SignalDriver`, mae `Cap::signal` yn `POSIX_SUPPORTED`, ac yn darparu `signal_open`, `signal_next` a `signal_close`; mae dalem signalau yn `hio_linux_sys::signal::LinuxSignal`, yn rhannu'r un cofrestr signalau a proseswr lefel proses â phenefnbariad `io_uring`.
- Mae cyflwr gwylio wedi'i grynchi ar y drif, mae `signal_open` yn gosod yn wir, mae `signal_close` a chau'r cylch yn diweddaru yn ôl y cyflwr go iawn; nid yw cylchoedd heb wylio yn lenu cyflwr signalau.

### Adeiladu croes-platfform

O dan targed na Linux, mae corff y crate yn wag, nid oes mathau drif, rhwyd, ffeil na signalau. Felly gellir i'r gylchwaith uwch gwblhau cyfansoddiad ac archwilio croes-platfform mewn amgylcheddau fel macOS a Windows.

# hio_linux

Cynffurf Linux amser gweithio hio, sy'n darparu cylch digwyddiadau cwblhau `io_uring` a chylch digwyddiadau parod `epoll` ar y cyfandir, gan ddarparu i'r cylch gweithrediad un-craig: darganfod tobyddogaeth, deffro rhwng-holion, slotiau ffeil sefydlog, TCP, TLS y cnos, batsh a chyfuno segmentau UDP, sgetis maes Unix a phrymau ffeil anghydymffurfiol.

Mae canlyniad un rholl yn dewis y cynffurf yn awtomatig yn ôl yr amgylchedd gweithredol: mae cnos newydd yn defnyddio `io_uring`, ac mae cnos hynach neu ganteiner cyfyngedig yn disgyn i `epoll`. Mae'r ddau gylch yn rhannu un set o fathau cyhoeddus; mae `LinuxDriver` a phob llawesyn yn enum o gynffurf cyfnod cyflwyno, felly nid oes angen i'r haen brotocol adnabu'r weithrediad go iawn.

Mae cais cwblhau'r cnos yn dal yr arfwedd a'r statud disgrifio hyd nes iddo ddychwelyd, ac nid yw hol system arferol yn perthyn i unrhyw groffa. Mae `hio_linux` yn sefydlogi enghreifftiau groffa, slotiau mewn taith a phool arfwedd ar un craig weith, ac yn rhannu dim ond llawesyn deffro `LinuxWake` rhwng-holion; mae deffro yn rhodio ar arwydd atomig deffr rhannol yn gyntaf, a gall craig gwaith yr un broses gyrraedd digwyddiadau cwblhau yn uniongyrchol trwy groffa negeseuon.

## Nodweddion allweddol

- Amodio awtomatig ddwy gynffurf: mae `LinuxBackend` yn gwahaniaethu rhwng modd awtomatig, gorfod `io_uring` a gorfod `epoll`; mae modd awtomatig yn cadw canlyniad y darganfod mewn cysylltiad tri-statws lefel broses (anhysbys, ar gael, ddim ar gael). Pan fo anhysbys, gwerthwch `io_uring_disabled` yn gyntaf yna adeiladu groffa'n wir, cofnodi ar gael ar lwyddiant a chofnodi ddim ar gael ar wrthod gallu; pan fo ar gael, adeiladu groffa'n uniongyrchol, os caiff ei anghyfreithu ar amser gweithio cofnodi ddim ar gael; pan fo ddim ar gael, mynd ar `epoll` yn uniongyrchol. Dim ond trysimeiddio adnoddau trawsamser sy'n disgyn, heb newid y cysylltiad.
- Disgyn ar fethiant: pan fydd `io_uring_setup` yn dychwelyd `ENOSYS`, `EPERM`, `EACCES` neu `EINVAL` caiff ei gofnodi fel ddim ar gael bob amser a thrawsnewid i `epoll`; nid yw systemau â `io_uring_disabled=2` yn darganfod. Mae gwallau eraill y tu allan i drysimeiddio trawsamser yn cael eu pasio yn eu hymwyneb heb eu cysyllti.
- Gwall ar olwg rhwng gynffurf: rhoi sgetis neu ffeil cylch `epoll` i'r cyrrwr `io_uring` yn rhoi `InvalidInput`, heb gysylltu disgrifiorau nad ydynt yn perthyn i'r groffa honno.
- Rhyngwyneb cenhedol heb ffwcio: mae eitemau'r ateb gylch, eitemau'r gorffen gylch a phen y cylch rhannol wedi'u mapio fesul byte yn ôl ABI'r cenhedol, wedi'u dilysu gan ddatganiadau maint ac ôl-bennod gweithredol, heb ddefnyddio amgylchyn trydydd-ochr.
- Cysondeb nodwedd gwyllt: mae cynllunio'r cylch yn troi yn ôl i'r baner `EINVAL` yn ôl cefnogaeth fersiwn y cenhedol, mae archwilio cod gweithred ac cofrestru disgrifiad y cylch yn cael eu rhoi ar waith yn anystadlon ac yn troi yn ôl i'r llwybr cyffredin pan nad oes gan nhw.
- Deffro cyfunol traws-niwcleus: mae `LinuxWake` yn dal baner ysbrydus, `eventfd` a disgrifiad y cylch targed; nid yw'n deffro galw system pan nad yw'r niwcleus targed yn gysgu, mae traws-niwcleus gweithredol yn rhedeg drwy ddiffug `IORING_OP_MSG_RING` heb dâl yn gyntaf, mae hydrec system arferol yn troi yn ôl i `eventfd`.
- Canslo anweithredol ac ailgyllid llifai: pan gaiff `OpFuture` ei daisio mewn cyflwr yn-sylwedd, mae'n symud eiddogrwydd y storiwedd i gynnwys y slot ac yn iau cwestiwn canslo anweithredol, wedyn i'r cenhedol yn oedi dychwelyd yn rhyddhau'r storiwedd, bloc y cenhedol storiwedd neu disgrifiad derbyn newydd.
- Un cyflud arhos: mae archwilio gwybu a chyflud stadiad yn mynd i mewn i'r cragen gyda'r un `submit_and_wait(1, ...)`, ac nid yw'r tro arhos bellach yn talu galwad system ychwanegol am y cyflud.
- Ailddefnyddio buffor dros dro: mae agor llwybr byr a gwasgariad-casgliad bach yn rhannu `ScratchPool` y gyrrydd, mae bufforau llwybr a thablau `iovec` yn cael eu hailddefnyddio fesul tro, ac ar wag caiff ailddal ei reoleiddio gan derfyn cadw.
- Un chwilio slef: mae digwyddiad cwblhau yn defnyddio un `get_checked_mut` i wirio genhedlaeth ac ennill y slef ar y cyd; caiff cwblhannau wedi'u rhyddhau neu wedi'i ddadweddio eu gwertho yn uniongyrchol, heb ail chwilio tabl.
- Diddodiad cyfoes: mae `LinuxFile` a `LinuxSock` yn rhannu un niwcle `Rc<OwnedFd>`, mae gweithrediadau ar y daith bob un yn dal glon; mae `Drop` yn rhyddhau'n ddiogel o ran diddymeru ar y gwellen galw trwy'r `file_drop` / `sock_drop` rhagosodedig, heb dargyllo tasgau.
- Ailddal amodol ar wag: dim ond pan fo tudalennau adferadwy yn ymddangos yn y slab, pan fo crogl ar adfer wedi'i gofrestru, neu pan fydd buffor stadiad yn trechu terfyn cadw, y mae `has_dirty_reclaim` yn cael ei osod yn wir; felly gall cylchoedd gwag rwystro'n ddiddorol heb bwrando.
- Tranches nodweddion rhychwantig: mae `uring`, `poll` a `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` bob un yn annibynnol gyfrif ar eu trwydded ar gyfer cyflwyno; mae targedddau nad ydynt yn Linux yn cael eu cyflwyno fel llyfrgell wag, gan sicrhau bod y gwaith gwyrdd uchaf yn gallu gwblhau gwirio croes-llwyfannol.
- Canfod caledrwd a amgylchedd: mae canfod topoleg gyffredin yn darllen `cpu_capacity` pob CPU a ganiateir yn un pas, ac mae'r llun yn rhoi'r dosbarthiad Perf/Eff terfynol yn uniongyrchol (rhestr `/sys/devices/cpu_atom/cpus` a gwerthoedd eithafol `cpu_capacity`; os nad oes gwybodaeth o'r ddau, ystyrir ei fod yn Perf); mae'r modiwl `tune` yn dilyn cadwyn rag-ghenhedlu `cpu.max` cgroup v2 y broses hon (neu `cpu.cfs_quota_us` o dan osodiad `cpu,cpuacct` v1) i benderfynu cyfran CPU, ac yn penderfynu modd isel-bŵer o lefel platfform ACPI neu statws y batri; mae `ProfileEnv` yn cael ei adeiladu gan adeiladur rhedeg `hio`, gan gario maint tudalen sylfaenol a chynsodiadau yn unig, a chyfran, modd isel-bŵer a llun topoleg yn cael eu cyfrifo wrth ddeillio `HardwareProfile`. Mae `probe_eff_cpu_li` yn rhoi rhestr gronynnau effeithlonrwydd ynni yn yr un canfod, mae `confine_eff_cpu` yn cyfyngu gweithwyr blocio i'r set honno, mae `bind_local_numa` yn gosod `MPOL_PREFERRED` ar gyfer nod NUMA'r gronyn cyntaf a ganiateir; mae galwyr sydd eisoes yn dal topoleg yn newid i `bind_local_numa_node` i nodi'r nod yn uniongyrchol; mae'n dychwelyd `false` heb fethiant pan fo'r kernel heb gefnogaeth, hawliau annigonol, neu nod y tu hwnt i'r ffiniau.
- Prymau Linux rhannol: mae tobyddogaeth, clociau, injan arwyddion, sganno batsh catellogau, geni prosesau, coflin rhannol, gwylio ffeiliau a TLS y cnos yn cael eu gweithredu'n ganolog gan [hio_linux_sys](https://docs.rs/hio_linux_sys); mae'r crae hon yn gwneud dim ond rhwymhau contract a hail-allbwn.

## Gwefusau nodwedd

- Nodweddion rhagosodedig (`uring`, `poll`): y ddau gefndir ar gael i'w dewis
- `uring` (yn galluogi `hio_uring` hefyd): cylch cwblhau `io_uring` a chysonion cod gweithred craidd cylch `hio_uring`
- `poll` (yn galluogi `hio_epoll` hefyd): cylch parodrwydd `epoll`
- `net` (yn galluogi `hio_posix/net` a `net` y ddau gefndir hefyd): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` a rannir gan y ddau gefndir; tabl slotiau ffeil sefydlog `io_uring`
- `tcp` (yn galluogi `net`, `hio_posix/tcp` a `tcp` y ddau gefndir hefyd): `TcpDriver`; derbyn pecynnau gan gylch byffer `io_uring` (gan gynnwys atgyfnerthu `ENOBUFS`) a `SEND_ZC`, anfon a derbyn â gylchu parodrwydd `epoll`
- `ktls` (yn galluogi `hio_linux_sys/ktls` hefyd): gosod allweddi `SOL_TLS` / `TCP_ULP`; pryn `tcp` hefyd yn cael ei agor, mae `LinuxSock` yn weithredu `AsKtlsFd`, ar ôl galluogi'r nodwedd hon mae `ktls_supported` yn adrodd canlyniadau'r canfod, mae `install_ktls` yn gosod allweddion anfon a derbyn drwy `install_ktls_stream`
- `udp` (yn galluogi `net`, `hio_posix/udp` a `udp` y ddau gefndir hefyd): `UdpDriver`, anfon a derbyn yn swmp, `set_ttl` / `dont_frag_ok` a llwybr cyflym brys heb ei rwystro; mae gan `io_uring` hefyd uno a rhannu GSO/GRO
- `uds` (yn galluogi `net`, `hio_posix/uds` a `uds` y ddau gefndir hefyd): gweithrediad `UdsDriver`, llwybrau `AF_UNIX` a chysylltu, anfon a derbyn asyncronaidd trwy socedau craidd
- `fs` (yn galluogi `hio_posix/fs`, `hio_linux_sys/fs` a `fs` y ddau gefndir hefyd): `LinuxFile`, darllen a ysgrifennu pwyntiol `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, rhag-dynodi a rheoli cyfeiriaduron
- `signal` (yn galluogi `hio_posix/signal`, `hio_linux_sys/signal` a `signal` y ddau gefndir hefyd): `SignalDriver`, `LinuxSignal`; mae'r ddau gefndir yn rhannu proseswr `sigaction` a slot disgrifwr ysgytwu
- `shm` (yn galluogi `hio_linux_sys/shm` a `shm` y ddau gefndir hefyd): `ShmDriver` a `LinuxShm`
- `proc` (yn galluogi `hio_linux_sys/proc` a `proc` y ddau gefndir hefyd): `ProcSpawnDriver`, `proc_spawn` a `proc_kill`
- `tty` (yn galluogi `hio_posix/tty` a `tty` y ddau gefndir hefyd): `TtyDriver` a `PosixRawGuard`
- `watch` (yn galluogi `hio_linux_sys/watch` a `watch` y ddau gefndir hefyd): `WatchDriver`, gwylio cyfeiriaduron, aros am ddianc prosesau, aros am ddisgrifiaduron craidd a `LinuxMountWatch` / `LinuxMountWatchHandle`

Angen o leiaf `uring` neu `poll` un ohonynt, fel arall bydd cyflwyno targed Linux yn methu. Pan fo `fs` a `tcp` wedi'u hagor ar y cyfandir, mae `LinuxDriver` yn gweithredu `SendFileDriver` yn ychwanegol: mae `io_uring` yn defnyddio `splice` ar bwl pibellau mewn craig, mae `epoll` yn defnyddio `sendfile`.

## Trefniant ffeiliau

Mae'r crae hon yn cadw dim ond dewis cynffurf a haen llawesynau prynol; mae gweithrediad y ddau gylch digwyddiadau wedi'i leoli yn eu crae gynffurf sefyllfadd.

- `src/lib.rs`: trefniant modiwlaidd, gwefusau nodwedd a allforiad cyhoeddus gofenod y crate.
- `src/tune.rs`: mathau craig P/E a rhestr craigiau egni effeithiol, rhwymaeth CPU cgroup, statud pwer isel a darganfod cyteitl NUMA lleol.
- `src/select/mod.rs`: dewis `LinuxBackend`, canfod unwaith, parhau contractau `LinuxDriver` / `LinuxWake` / `LinuxPlatform` a pob amrywiad hawli; mae macroau datganiadol fel `forward!`, `forward_pair!`, `forward_async_triple!` yn cynhyrchu gweithrediadau parhau yn ôl yr amrywiad.
- `src/select/cache.rs`: storfa gach trystatad argaeledd `io_uring` ar lefel y broses (anhysbys, ar gael, heb ei gael), mae pob gronyn gweithio yn rhannu'r un casgliad canfod.
- `src/select/fut.rs`: anfon future yn syth yn ôl y gefndir, heb ofod corutin ychwanegol, gan osgoi un trothwy ychwanegol a gweithdrefn cyflwr ailadroddol.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` a rannir gan y ddau gefndir, ynghyd â gosod allweddi `AsKtlsFd` `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: cyflenwi contractau cyrrwyr yn ôl y cynffurf cyfredol i `io_uring` neu `epoll`.
- Mae topoleg, cloc, injell signaliau, sganio cyfresol cyfeiriaduron, deilliad prosesau, cof rhanbarthol, gwylio ffeiliau a TLS y kernel wedi'u gwneuthur gan hio_linux_sys; dim ond `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` a rhyngwyneb kTLS a ailallweddir gan racen gwreiddiol y crate.
- Mae gweithrediad cwblhau `io_uring` (ABI cnos, groffa, canslo, deffro, sgetis, groffa arfwedd a phrymau ffeil) wedi'i leoli yn [hio_uring](https://docs.rs/hio_uring).
- Mae gweithrediad parod `epoll` wedi'i leoli yn [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: dangos deffro traw-hydrec, gweithred gwag anweithredol a throi'n ôl araf storiwedd.

## Defnydd a rhyngwyneb

Y dangoslen gweithredol llawn a ganlynol yn cyfateb i `examples/wake_cancel.rs`:

```rust
//! Ar gylch digwyddiadau Linux sengl: cymysgu deffro, gweithredoedd nwa anghydymffurfiol a chyflwyno arfwedd ar ddaled.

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

  /// Cylch io_uring.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Dangos gweithrediad.
  pub fn run() -> io::Result<()> {
    // Mae gweithred nwa craidd a slotiau daled yn unig bodoli ar y cynffurf cwblhau.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Nid yw holion system arferol yn dal groffa, felly gallant godi cyfrif digwyddiadau dim ond.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Mae gweithred nwa anghydymffurfiol yn cael ei gwblhau drwy'r un cylch.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Mae daled yn cadw'r arfwedd yn fyw, wedi'i chyflwyno'n wledig ar ddaled.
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

### Dewis cynffurf

- Mae `LinuxBackend::Auto` yn darganfod yn awtomatig yn rhagosodiol: amrynodeb amgylchedd `HIO_LINUX_BACKEND` yn flaenorol, yn ail darllen `/proc/sys/kernel/io_uring_disabled`, ar y diwedd gwerthynnu gydag `io_uring_setup` go iawn; mae groffa a adeiladwyd yn llwyddiannus yn cael ei defnyddio'n uniongyrchol, heb greu groffa darganfod ychwanegol.
- Mae `HIO_LINUX_BACKEND` yn derbyn `auto`, `uring`, `io_uring`, `epoll` a `poll`; mae gwerthoedd eraill yn dychwelyd `InvalidInput`.
- Mae `LinuxDriver::with_backend` yn gallu gorfod cynffurf yn glir; mae cynffurf nad yw wedi'i gyflwyno yn dychwelyd `Unsupported`.
- Mae `LinuxDriver::backend` yn dychwelyd `IoUring` neu `Epoll` sy'n cael ei ddefnyddio'n wir.
- Mae `LinuxPlatform::new_driver` yn gyfwerth â `LinuxDriver::new`, yn defnyddio modd awtomatig.

### Gweithred sylfaenol a deffro traws-niwcleus

- Mae `LinuxPlatform` yn gweithredu `Platform`, gan greu `Rc<LinuxDriver>` sy'n cysylltu'r hydrec gyfredol a `LinuxWake` sy'n gallu trosglwyddo traw-hydrec trwy `new_driver`.
- Mae `LinuxDriver` yn gweithredu `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), ac yn darparu `cfg`, `live_slot_cnt`, `as_uring` a `as_epoll`. Mae'r dulliau cwblhau a dulliau arsylwi'r cylch (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) yn perthyn i gylch penodol, ac yn cael eu galw ar ôl cael `UringDriver` drwy `as_uring()`.
- Mae `LinuxWake` yn gweithredu `RemoteWake`, mae `wake` ar gyfer defnydd holion arferol, mae `wake_from_core` yn rhodio ar groffa negeseuon yn uniongyrchol pan fo'r hol alw yn dal y gyrrwr ac mae'r ddau ben yn `io_uring`, os na, disgyn i `eventfd`.

### Archwilio deallgof a chloc

- Mae `LinuxTopo` yn gweithredu `Topology`, yn darllen CPU'r system, nodaï NUMA, grwpiau uwch-hydrec a chanralliadau cpuset/cgroup ac yn darparu cysylltu cynlliant niwcleus.
- Mae `LinuxClock` yn gweithredu `Clock`, mae `mono_now_ns` yn dychwelyd marc amser nanocrannog unigol.
- Mae `platform::IS_NATIVE` yn nodi a yw'r adeilad cyfredol yn wynebu platfform Linux.

### Sosit cyffredinol a thabl ffeil sefydlog

Angen agor y nodwedd `net`.

- Mae `UnboundSock` yn amgáu disgrifior sgetis is-llawer sydd heb ei gysylltu i gylch digwyddiadau penodol (yn gweithredu `AsRawFd` a `AsFd`, `domain` / `sock_type` i edrych ar deuluad a math protocol), gall cael ei symud i graig targed trwy `sock_adopt`.
- Mae `LinuxSock` yn cael ei gyfuno o amrylliadau `io_uring` neu `epoll`, yn darparu `raw_fd`, `domain`, `sock_type` a `detach_fd`; mae'r amrylliad `io_uring` hefyd â chyffurddlun slot ffeil sefydlog `fixed_idx`, sy'n dychlyd y slot yn awtomatig a'n cau'r disgrifior wrth dadlunio priodwedd.
- Mae `LinuxBufPool`, `LinuxManagedBuf` a `LinuxManagedBufRaw` yn darparu byffer derbyn a reolir yn ôl arena tudalennau, gan arsylwi `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, a gallant hefyd `alloc` i rentu un yn uniongyrchol (gan ddychwelyd `IoResult`); pan fydd `tcp` yn cael ei agor ar yr un pryd, mae gan y amryliad `io_uring` hefyd `pbuf_active`, `pbuf_inc` a `enobuf_cnt`. Mae'r tri arsylwad hyn yn dychwelyd `None` ar y pool `epoll` (nid oes gan y cefndir parod ring byffer a ddarperir), tra bod y pool cwblhau bob amser yn dychwelyd gwerth benodol; mae'r amryliad `epoll` yn rentu yn ôl angen ar sail awgrymiadau baid y kernel.
- Mae y ddau gynffurf `LinuxDriver` yn gweithredu `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` rhagosodiol); mae gwylio tablw ffeil sefydlog (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) yn dychwelyd sero dan `epoll`.

### Trosglwyddo TCP ac amguedd y cenhedol

- Ar agor y nodwedd `tcp`, mae `LinuxDriver` yn gweithredu `TcpDriver`, gan gynnwys `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (yn cefnogaeth TFO i gysylltu), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`.
- Pan fydd `tcp` a `ktls` yn cael eu hagor ar yr un pryd, mae'n allweddoli `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, cysonion `TLS_CIPHER_*` a'r gyfres o strwythurau `TlsCryptoInfo`. Mae gweithrediad `AsKtlsFd` o `LinuxSock` yn adrodd canlyniad storio `probe_kernel_tls` drwy `ktls_supported`, ac mae `install_ktls`, ar ôl gwrthod delweddau nad ydynt yn fflwyr drwy `install_ktls_stream`, yn mewnosod allweddi derbyn a anfon.

### Prosesio traws UDP a chynnullu segmentau

Angen agor y nodwedd `udp`.

- Mae `LinuxDriver` yn gweithredu `UdpDriver`, gan gynnwys cyfluniad cydamserol (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), derbyn a anfon un pecyn ac ar y cyd yn anghydamserol (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), a llwybrau cyflym heb aros (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Mae terfyn y gorsaf unigol yn cael ei benderfynu gan allu'r gorsaf; mae terfyn llwyth pecyn unigol GSO yn cyd-fynd â'r teulu protoffil i 65507 bait ar IPv4 / 65487 bait ar IPv6 brodorol (ar ôl i'r probe `gso_max_seg` fethu neu ostwng, mae'n dychwelyd 1); pan na fydd y kernel yn cefnogi `UDP_SEGMENT` neu pan fydd gwall dros y terfyn, mae'n rhannu'n awtomatig neu'n newid i'r llwybr `sendmmsg` i anfon.

### Sosit ddomen Unix

Angen agor y nodwedd `uds`.

- Mae `LinuxDriver` yn gweithredu `UdsDriver`, gan darparu `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`, yn cefnogaeth sosit llwybr ac enw-sbaes hychdan.

### Gweithred ffeil ac anfon heb gopïo

- Ar agor y nodwedd `fs`, caiff `LinuxFile` (`raw_fd` a `AsRawFd`) ei ail-allbwn, mae `LinuxDriver` yn gweithredu `FsDriver`, mae `Cap::direct_io` yn wir, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (dan `io_uring` mae `SyncMode::Data` a `SyncMode::Barrier` yn mynd ar `IORING_FSYNC_DATASYNC`, dan `epoll` mae'r cyfwerth `fdatasync`, `SyncMode::Full` yn mynd ar `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` rhagosodiol, a `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Pan fo `fs` a `tcp` wedi'u hagor ar y cyfandir, mae `LinuxDriver` yn gweithredu `SendFileDriver::send_file_raw`: mae `io_uring` yn cysylltu pwl pibellau par mewn craig ac yn cludo parth ffeil i sgetis llif drwy `splice` yn anghydymffurfiol, mae `epoll` yn defnyddio `sendfile(2)` i gwblhau'r un anfon zero-copy.
- Mae `io_uring` yn cefnogi arfwedd sefydlog: mae `register_buf_li` yn cofrestru `IORING_REGISTER_BUFFERS` â rhestr `IoSliceRaw`, mae `file_read_fixed_at` a `file_write_fixed_at` yn mynd ar `READ_FIXED` / `WRITE_FIXED` yn ôl cyffurddlun slot, yn osgoi cost clo tudalen bob trosglwyddiad; mae `unregister_buf_li` yn dychlyd, mae dadluniad y gyrrwr hefyd yn dychlyd yn awtomatig cyn cau'r groffa.
- Mae `register_buf_li` yn ddull `unsafe`: rhaid i gyfeiriad a hyd yr arfwedd gadw'n weithredol yn ystod cofrestru, na ellir ei rhyddhau neu ei ail-gynllunio. Nid oes tablw arfwedd sefydlog gan y cynffurf `epoll`, mae cofrestru yn dychwelyd `Unsupported`, mae dychlyd yn weithred wag.

### Adeiladu croes an-Linux

Dan targedddau nad ydynt yn Linux, nid yw cyrrwyr, mathau rhwydwaith na mathau ffeil yn cael eu hail-allbwn; mae prif rhan y crae yn wag, gan sicrhau bod y gwaith gwyrdd uchaf yn gallu gwblhau cyflwyno a gwireddu croes-llwyfannol mewn amgylcheddau fel macOS, Windows, a.m.

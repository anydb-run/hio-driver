# hio_linux

Backend-i Linux i kohës së ekzekutimit hio, ofron njëkohësisht cikël ngjarkime me përfundim `io_uring` dhe cikël ngjarkime me gati `epoll`, duke furnizuar ciklin ekzekutiv me bërthamë të vetme me zbulim topologjie, zgjim ndërrrejesh, vende fiksueshme skedarish, TCP, TLS bërthamor, trajtim në lotet dhe agregim ndarjesh UDP, soketa Unix domain dhe primitive asinkrone skedarish.

Një publikim zgjedh automatikisht backend-in sipas mjedisit të ekzekutimit: bërthamat e reja përdorin `io_uring`, bërthamat e vjetra ose qelat e kufizuara rikthehen te `epoll`. Të dyja cikat ngjarkime ndajnë të njëjtën koleksion tipe publike, `LinuxDriver` dhe të gjitha dorezat janë enumra backend-i në kohë kompilimi, shtresa e protokollit nuk kërkon njohuri të implementimit real.

Kërkesat e bërthamës me përfundim mbajnë buferin dhe gjendjen e përshkrimit deri në kthim, ndërsa rrejet e zakonshme të sistemit nuk përkasin asnjë unazë. `hio_linux` fiksuesht unazën, slotet në zhvillim dhe pëlhëren e buferave te një bërthamë e vetme pune, ndan midis rrejeve vetëm dorëzën e zgjimit `LinuxWake`; zgjimi përparëson përmes flamurit atomik të përbashkët të zgjuar, bërthama e punës në të njëjtën proces mund të dërgojë ngjarje përfundimi drejtpërdrejt përmes unazës së mesazheve.

## Karakteristika kryesore

- Përshtatje automatike me dy backend-e: `LinuxBackend` dallon modalitetin automatik, detyrimin `io_uring` dhe detyrimin `epoll`; modaliteti automatik ruaj përfundimin e zbulimit në një kosh tre-gjendje në nivel procesi (e panjohur, e disponueshme, e padisponueshme). Kur është e panjohur, fillimisht kontrollohet `io_uring_disabled` pastaj ndërtohet unaza në mënyrë reale, suksesi shënohet si i disponueshëm, refuzimi i aftësisë si i padisponueshëm; kur është i disponueshëm ndërtohet unaza direkt, ndalimi gjatë ekzekutimit shënohet si i padisponueshëm; kur është i padisponueshëm shkojnë direkt te `epoll`. Mungesa e përkohshme resurse thjesht rikthen, nuk ndryshon koshin.
- Dështimi rikthen menjëherë: kur `io_uring_setup` kthen `ENOSYS`, `EPERM`, `EACCES` ose `EINVAL` shënohet si përfundimisht i padisponueshëm dhe kalohet te `epoll`; sistemet me `io_uring_disabled=2` nuk zbulohen. Gabimet e tjera përveç mungesës së përkohshme resurse kthehen siç janë lart dhe nuk koshin.
- Dorezat raportojnë gabim menjëherë midis backend-eve: duke i dorëzuar soketin ose skedarin e ciklit `epoll` driverit `io_uring` jep `InvalidInput`, pa prekur përshkruesit që nuk përkasin atë cikël.
- Interfacedet e brendshme pa mbështjellje: itemet e radhës së dërgimit, itemet e radhës së përfundimit dhe koka e ndarë e unazës mapohen bajt-për-bajt sipas ABI-s së brendshme, të verifikuara nga assert-et e madhësisë dhe zhvendosjes në kohën e kompilimit, pa kaluar te bibliotekat e mbështjelljes së palëve të treta.
- Negociim progresiv i veçorive: initializimi i unazës rëzikon shenjën `EINVAL` sipas nivelit të mbështetjes së versionit të brendshme; skanimi i kodeve operacioni dhe regjistrimi i përshkruesve të unazës aktivizohen me përpjekje dhe kthehen te rruga e përgjithshme kur mungojnë.
- Ndezje e përzierë midis bërësve: `LinuxWake` mban shenjën e ndezur, `eventfd` dhe përshkruesin e unazës së objektivit; kur bërësi i objektivit nuk është në gjumë, nuk aktivizohet thirrje sistemet; midis bërësve të punës prioriteton depozitimin me dorë zero përmes `IORING_OP_MSG_RING`, gërmat e zakonshme rëzikon `eventfd`.
- Anulim asinkron dhe grumbullim i gërmave të palidhura: `OpFuture` kur gjendja në pritje hiqet, transferon pronësinë e buferit te konteksti i vendit dhe radhon anulimin asinkron; pas rikthimit të vonuar nga brendshmi, çlihon buferin, bllokun e huaxhe unazës së buferëve ose përshkruesin e ri të marrjes.
- Ndalim i vetëm: rrjedha e zgjuarit dhe dorëzimi i përkohshëm hyjnë në bërthorë bashkë me të njëjtin `submit_and_wait(1, ...)`; cikli i pritjes nuk pagjon më një thirrje sistemi shtesë për dorëzimin.
- Përdorim përsëri i buferave të përkohshëm: hapja e rrugëve të shkurtra dhe grumbullimi i shpërndarë i vogël ndajnë `ScratchPool` brenda drivurit; buferi i rrugës dhe tabela `iovec` ri-përdoren nga cikli në cikel, ndërsa në pranim të lirë riciklohen me kufizim sipas kufirit të rezervës.
- Kërkim i vetëm vendi: ngjarjet e përfundimit përdorin një thirrje të `get_checked_mut` që njëkohësisht verifikon brezin dhe merr vendin; përfundimet e liruara ose të skaduara hedhen direkt, pa ripërsëritje kërkimi në tabelë.
- Dekonstrukim sinkron: `LinuxFile` dhe `LinuxSock` ndajnë `Rc<OwnedFd>` me bërthorë të vetme; veprimet në progres mbajnë secila një kopje; `Drop` liron në mënyrë të sigurt kundrejt anulimit në golin e thirrjes përmes `file_drop` / `sock_drop` të parapërcaktuarit, pa futur punë në radhë.
- Riciklim kushtor në pranim të lirë: `has_dirty_reclaim` vërtetohet vetëm kur në slab ka faqe të riciklueshme, kur është regjistruar hook ricikrimi ose kur buferi i përkohshëm tejetë kufirin e rezervës; cikli i zbrazët prandaj mund të bllokojë pafundsisht pa bërë punë zbrazët.
- Prizma të veçuar vetish: `uring`, `poll` dhe `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` secila me portë të pavarur kompilimi; objektivat jo-Linux kompilojnë si librari bosh, duke siguruar që hapësira e punës sipërme të kryejë kontrollin ndërplatformë.
- Zbulimi i harduerit dhe i mjedisit: zbulimi i përbashkët i topologjisë lexon `cpu_capacity`-në e çdo CPU-je të lejuar gjatë së njëjtës kalimi; instantaneja jep drejtpërdrejt klasifikimin përfundimtar Perf/Eff (lista `/sys/devices/cpu_atom/cpus` dhe vlerat ekstreme të `cpu_capacity`-së; nëse nuk ka asnjë të dhënë, konsiderohet Perf); moduli `tune` përcakton kuotën e CPU-së duke ndjekur zinxhirin e parëzave të `cpu.max`-it të cgroup v2 të procesit aktual (ose `cpu.cfs_quota_us` nën montimin v1 `cpu,cpuacct`), dhe modalitetin e konsumit të ulët nga nivelet e platformës ACPI ose gjendja e baterisë; `ProfileEnv` ndërtohet nga konstruktuesi i ekzekutimit të `hio`-së dhe mbart vetëm madhësinë bazë të faqes dhe paracaktimet; kuota, konsumi i ulët dhe instantaneja e topologjisë përshtaten gjatë nxjerrjes së `HardwareProfile`-së. `probe_eff_cpu_li` jep listën e bërthamave me efikasitet energjetik brenda të njëjtit zbulim, `confine_eff_cpu` i kufizon punëtorët bllokues në këtë bashkësi, `bind_local_numa` vendos `MPOL_PREFERRED` për nyjen NUMA të bërthamës së parë të lejuar; thirrësit që tashmë e kanë topologjinë përdorin `bind_local_numa_node` për të specifikuar drejtpërdrejt nyjen; kur bërthama nuk e mbështet, lejet nuk mjaftojnë ose nyja del jashtë kufijve, kthehet `false` pa dështim.
- Primitive të përbashkëta Linux: topologjia, ora, motori i sinjaleve, skanim i lotet direktorish, lindje procesi, memorie e përbashkët, monitorim skedarish dhe TLS bërthamor implementohen në qendër nga [hio_linux_sys](https://docs.rs/hio_linux_sys), ky crate bën vetëm lidhjen e kontratës dhe ri-eksportin.

## Portat e veçorive

- Karakteristikat parazgjedhëse (`uring`, `poll`): mund të zgjidhet një nga dy backend-et
- `uring` (aktivizon edhe `hio_uring`): cikël i përfundimit i `io_uring`-ut dhe konstantet e kodëve bruto të operacionit të unazës së `hio_uring`-ut
- `poll` (aktivizon edhe `hio_epoll`): cikël i gatishmërisë i `epoll`-it
- `net` (aktivizon edhe `hio_posix/net` dhe `net` në të dy backend-et): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` të përbashkëta për të dy backend-et; tabela e skedarëve me pozicione fikse e `io_uring`-ut
- `tcp` (aktivizon edhe `net`, `hio_posix/tcp` dhe `tcp` në të dy backend-et): `TcpDriver`; marrja e paketave me unazë përkohje të drejtuar nga `io_uring` (përfshirë rip plotësimin kur shfaqet `ENOBUFS`) dhe `SEND_ZC`; dërgimi dhe marrja të drejtuar nga gatishmëria e `epoll`-it
- `ktls` (aktivizon edhe `hio_linux_sys/ktls`): instalimi i çelësave përmes `SOL_TLS` / `TCP_ULP`; kur është aktivizuar edhe `tcp`, `LinuxSock` implementon `AsKtlsFd`; pas aktivizimit të kësaj karakteristike, `ktls_supported` raporton rezultatin e zbulimit, ndërsa `install_ktls` i instalon çelësat e dërgimit dhe marrjes përmes `install_ktls_stream`
- `udp` (aktivizon edhe `net`, `hio_posix/udp` dhe `udp` në të dy backend-et): `UdpDriver`, dërgim dhe marrje në grupe, `set_ttl` / `dont_frag_ok` dhe rruga e shpejtë jo-blokuese për dërgime të papritura; `io_uring` ofron gjithashtu ndarje dhe bashkim GSO/GRO
- `uds` (aktivizon edhe `net`, `hio_posix/uds` dhe `uds` në të dy backend-et): implementimi i `UdsDriver`, krijim i lidhjeve asinkrone, dërgim dhe marrje përmes rrugëve `AF_UNIX` dhe soketeve abstrakte
- `fs` (aktivizon edhe `hio_posix/fs`, `hio_linux_sys/fs` dhe `fs` në të dy backend-et): `LinuxFile`, lexim dhe shkrim me pozicion të caktuar i `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, paracaktim i hapësirës dhe menaxhim i katalogjeve
- `signal` (aktivizon edhe `hio_posix/signal`, `hio_linux_sys/signal` dhe `signal` në të dy backend-et): `SignalDriver`, `LinuxSignal`; të dy backend-et përdorin përbashkët përpunuesin `sigaction` dhe pozicionet e deskriptorëve të zgjimit
- `shm` (aktivizon edhe `hio_linux_sys/shm` dhe `shm` në të dy backend-et): `ShmDriver` dhe `LinuxShm`
- `proc` (aktivizon edhe `hio_linux_sys/proc` dhe `proc` në të dy backend-et): `ProcSpawnDriver`, `proc_spawn` dhe `proc_kill`
- `tty` (aktivizon edhe `hio_posix/tty` dhe `tty` në të dy backend-et): `TtyDriver` dhe `PosixRawGuard`
- `watch` (aktivizon edhe `hio_linux_sys/watch` dhe `watch` në të dy backend-et): `WatchDriver`, monitorim i katalogjeve, pritje e daljes së proceseve, pritje e deskriptorëve bruto, `LinuxMountWatch` / `LinuxMountWatchHandle`

Kërkon të paktën njërin mes `uring` ose `poll`, përndryshe kompilimi për objektivat Linux dështon. Kur hapen njëherësh `fs` dhe `tcp`, `LinuxDriver` implementon shtesë `SendFileDriver`: `io_uring` përdor unazën e çarjeve `splice`, `epoll` përdor `sendfile`.

## Ndarrja e skedarëve

Ky crate mban vetëm zgjedhjen e backend-it dhe shtresën e dorezave portable, implementimet e dy cikleve ngjarkime ndodhin në crate-t e tyre respective backend.

- `src/lib.rs`: organizimi i modulave, portat e veçorive dhe eksportet e hapura të rrënjës së crate-it.
- `src/tune.rs`: tipe bërthamash P/E dhe lista e bërthamave me energoefikasitet, kota CPU cgroup, gjendje energjie të ulët dhe zbulim lidhjeje NUMA lokale.
- `src/select/mod.rs`: zgjedhja e `LinuxBackend`, zbulim njëherësh, përcjellja e kontratave ndërmjet `LinuxDriver` / `LinuxWake` / `LinuxPlatform` dhe numëratorëve të ndryshëm të handle-ve; makrot deklarative `forward!`, `forward_pair!`, `forward_async_triple!` etj. gjenerojnë implementime përcjellëse sipas variantit.
- `src/select/cache.rs`: kështjellë e tri gjendjeve të disponueshmërisë së `io_uring`-ut në nivel procesi (e panjohur, e disponueshme, e papërdorshme); të gjitha bërthamat punëtore ndajnë të njëjtin konkluzion zbulimi.
- `src/select/fut.rs`: përcjellje e drejtpërdrejtë e future-ve sipas backend-it, pa shtresë shtesë korutinash, duke shmangur një kontroll të dytë dhe një makinë gjendjesh të përsëritur.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` të përbashkëta për të dy backend-et, si dhe instalimi i çelësit `AsKtlsFd` i `LinuxSock`-ut.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: transferim i kontratave të driverave sipas backend-it aktual te `io_uring` ose `epoll`.
- Topologjia, ora, motori i sinjaleve, skanimi në masë i direktorive, derivimi i proceseve, memoria e përbashkët, monitorimi i skedarëve dhe TLS-ja e bërthamës realizohen nga hio_linux_sys; rrënjë e crate-it vetëm ri-eksporton `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` dhe ndërfaqen e kTLS.
- Implementimi me përfundim `io_uring` (ABI bërthame, unazë, anulim, zgjim, soketa, unaza buferash dhe primitive skedarish) ndodhet në [hio_uring](https://docs.rs/hio_uring).
- Implementimi me gati `epoll` ndodhet në [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demonstrim i ndezjes midis gërmave, operacioni asinkron i bosh dhe kthim i buferit me kufizim kohe.

## Përdorimi dhe interfacedet

Shembull i plotë i ekzekutueshëm më poshtë përket `examples/wake_cancel.rs`:

```rust
//! Zgjim i përzier, operacion asinkron bosh dhe kthim buferi me kohëlimit mbi një cikël ngjarkime Linux të vetëm.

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

  /// Cikli io_uring.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Demonstrim ekzekutimi.
  pub fn run() -> io::Result<()> {
    // Operacionet bosh të para dhe slotet me kohëlimit ekzistojnë vetëm te backend-i me përfundim.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Rrejet e zakonshme të sistemit nuk mbajnë unazë, prandaj vetëm mund të rrisin numrin e ngjarjeve.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Operacioni asinkron bosh përfundohet përmes të njëjtit cikël.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Kohëlimiti mban buferin gjallë, pas skadimit kthehet siç ishte.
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

### Zgjedhja e backend-it

- `LinuxBackend::Auto` zbulon automatikisht si parazgjedhje: ndryshuesi i mjedisit `HIO_LINUX_BACKEND` ka përparësi, pastaj lexon `/proc/sys/kernel/io_uring_disabled`, në fund verifikon me një `io_uring_setup` reale; unaza e ndërtuar me sukses përdoret menjëherë, nuk krijohet unazë e shtesë zbulimi.
- `HIO_LINUX_BACKEND` pranon `auto`, `uring`, `io_uring`, `epoll` dhe `poll`, vlerat e tjera kthejnë `InvalidInput`.
- `LinuxDriver::with_backend` mund të detyrojë backend-in eksplikisht; kërkesa për backend që nuk është kompiluar kthen `Unsupported`.
- `LinuxDriver::backend` kthen `IoUring` ose `Epoll` që përdoret realisht.
- `LinuxPlatform::new_driver` është ekuivalente me `LinuxDriver::new`, përdor modalitetin automatik.

### Drejtuesi bazë dhe ndezja midis bërësve

- `LinuxPlatform` implementon `Platform`, duke krijuar me `new_driver` një `Rc<LinuxDriver>` të lidhur me gërmën aktuale dhe një `LinuxWake` të transferueshme midis gërmave.
- `LinuxDriver` implementon `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) dhe ofron `cfg`, `live_slot_cnt`, `as_uring` dhe `as_epoll`. Metodat e përfundimit dhe ato të vëzhgimit të unazës (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) i përkasin ciklit konkret dhe thirren pasi `UringDriver` merret përmes `as_uring()`.
- `LinuxWake` implementon `RemoteWake`, `wake` përdoret nga rrejet e zakonshme, `wake_from_core` kur rrja e thirrëse mban driverin dhe të dyja anët janë `io_uring` përparëson drejtpërdrejt me unazën e mesazheve, përndryshe rikthehet te `eventfd`.

### Zbulimi i topologjisë dhe ora

- `LinuxTopo` implementon `Topology`, lexon CPU-ta sistemit, nodet NUMA, grupet e hiperthelës dhe kufizimet cpuset/cgroup dhe ofron lidhjen e afinitetit të bërësve.
- `LinuxClock` implementon `Clock`, `mono_now_ns` kthen shenjën monotonike të nanosekondave.
- `platform::IS_NATIVE` tregon nëse ndërtimi aktual është i orientuar për platformën Linux.

### Soketat e përgjithshme dhe tabela fikse e skedarëve

Kërkon hapjen e veçorisë `net`.

- `UnboundSock` inkapsulon përshkruesin e poshtëm të soketit që nuk është lidhur ende me një cikël ngjarkime specifik (implementon `AsRawFd` dhe `AsFd`, `domain` / `sock_type` shohin familjen dhe tipin e protokollit), mund të migrimet te bërthama e synuar përmes `sock_adopt`.
- `LinuxSock` përbëhet nga varianti `io_uring` ose `epoll`, ofron `raw_fd`, `domain`, `sock_type` dhe `detach_fd`; varianti `io_uring` ka edhe treguesin e vendit fiksueshëm `fixed_idx`, i cili me shkatërrimin e pronësisë anulon automatikisht vendin dhe mbyll përshkruesin.
- `LinuxBufPool`, `LinuxManagedBuf` dhe `LinuxManagedBufRaw` ofrojnë bufferë pranimi të menaxhuar sipas arenave me faqe; mund të vëzhgojnë `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` dhe mund të marrin drejtpërdrejt me `alloc` një bllok me qira (duke kthyer `IoResult`); kur hapet edhe `tcp`, varianti `io_uring` ka gjithashtu `pbuf_active`, `pbuf_inc` dhe `enobuf_cnt`. Tre vëzhgimet kthejnë `None` mbi rezervuarin e `epoll`-it (prapavija e gatshme nuk ka provided buffer ring), ndërsa rezervuari i përfundimit kthen gjithmonë një vlerë konkrete; varianti `epoll` merr me qira sipas nevojës, bazuar në sinjalet e bajtëve nga bërthama.
- Të dyja backend-et e `LinuxDriver` implementojnë `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, parazgjedhja `sock_drop`); vëzhgimi i tabelës fiksueshme skedarish (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) kthen zero nën `epoll`.

### Transporti TCP dhe kodimi i brendshëm

- Pas hapjes së veçorisë `tcp`, `LinuxDriver` implementon `TcpDriver`, duke përfshirë `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (mbështes lidhjen TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` dhe `tcp_shutdown`.
- Kur `tcp` dhe `ktls` hapen njëkohësisht, eksportohen konstantet `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` dhe seria e strukturave `TlsCryptoInfo`. Implementimi `AsKtlsFd` i `LinuxSock` raporton me `ktls_supported` rezultatin e mbajtur në kosh të `probe_kernel_tls`, ndërsa `install_ktls`, pasi refuzon me anë të `install_ktls_stream` dorezat që nuk janë rrjedhë, injekton çelësat e dërgimit dhe pranimit.

### Lote UDP dhe grumbullimi i segmenteve

Kërkon hapjen e veçorisë `udp`.

- `LinuxDriver` implementon `UdpDriver`, duke përfshirë konfigurimin sinkron (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), dërgimin dhe pranimin asinkron të paketave të vetme dhe të grupeve (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), si dhe rrugët e shpejta pa bllokim (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Kufiri i sipërm i një grupi përcaktohet nga kapaciteti i grupit; kufiri i ngarkesës së paketës së vetme GSO konvergon sipas familjes së protokollit në 65507 bajtë për IPv4 / 65487 bajtë për IPv6 origjinal (pas dështimit ose uljes së nivelit të sondimit të `gso_max_seg`, kthehet 1); kur bërthama nuk e mbështet `UDP_SEGMENT` ose raporton gabim për tejkalimin e kufirit, ndarja automatike ose kalimi drejt rrugës `sendmmsg` përdoret për dërgimin.

### Soketa Unix

Kërkon hapjen e veçorisë `uds`.

- `LinuxDriver` implementon `UdsDriver`, ofron `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` dhe `uds_shutdown`, mbështes soketat me rrugë dhe me hapësira emrimit abstrakt.

### Operacionet e skedarëve dhe dërgim pa kopjim

- Kur hapet vetia `fs`, eksportohet `LinuxFile` (`raw_fd` dhe `AsRawFd`), `LinuxDriver` implementon `FsDriver`, `Cap::direct_io` e vërtetë, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (nën `io_uring` `SyncMode::Data` dhe `SyncMode::Barrier` shkojnë përmes `IORING_FSYNC_DATASYNC`, nën `epoll` përkatësi `fdatasync`, `SyncMode::Full` shkon përmes `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, parazgjedhja `file_drop`, si dhe `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Kur hapen njëherësh `fs` dhe `tcp`, `LinuxDriver` implementon `SendFileDriver::send_file_raw`: `io_uring` cashon çarjet çift brenda bërthamës dhe transporton asinkronisht intervalin e skedarit te soketi me rrjedhje përmes `splice`, `epoll` përdor `sendfile(2)` për të kryer dërgim të njëjtë zero-kopi.
- `io_uring` mbështet bufera fiksueshme: `register_buf_li` regjistron `IORING_REGISTER_BUFFERS` me listë `IoSliceRaw`, `file_read_fixed_at` dhe `file_write_fixed_at` shkojnë përmes `READ_FIXED` / `WRITE_FIXED` sipas treguesit të vendit, kursinë koston e bllokimit faqeve për çdo transferim; `unregister_buf_li` anulon, shkatërrimi i driverit e anulon edhe para mbylljes së unazës.
- `register_buf_li` është metodë `unsafe`: gjatë regjistrimit adresa dhe gjatësia e buferit duhet të mbeten të vlefshme, nuk duhet të lirohen ose rihyjnë. Backend-i `epoll` nuk ka tabelë buferash fiksueshme, regjistrimi kthen `Unsupported`, anulimi është operacion bosh.

### Ndërtimi i kryqëzuar jo-Linux

Nën objektivat jo-Linux nuk eksportohen tipe driverash, rrjesh dhe skedarish, trupi i crate-it është bosh, duke siguruar që hapësira e punës sipërme mund të përfundojë kompilimin dhe kontrollin ndërplatformë në macOS, Windows dhe mjedise të tjera.

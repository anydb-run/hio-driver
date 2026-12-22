# hio_epoll

Linux-prunta fona subfako de la hio-runtumo. Ĝi portas unukernan eventcirklon per unu `epoll`-priskribilo kaj ofertas interfadan wekon, topologion kaj horloĝojn, prunta administrado de ŝlosiljetoj, TCP, UDP, Unix-domaajn ŝlosiljetojn, dosieroperaciojn, aŭskultadon de signaloj kaj `sendfile`-sendadon.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) povas rekta uzi ĉi tiun crate, aŭ, en aŭtomata reĝimo, fali al ĉi tiu crate kiam la kerno ne subtenas `io_uring` (ekzemple sub 5.1) aŭ kiam kontenera rajtoj estas limigitaj. Ambaŭ kompartas la saman publikan tiparon kaj la [hio_trait](https://docs.rs/hio_trait) ŝoforan kontrakton; la supra protokolo ne bezonas scii la faktan malantaŭon.

`epoll` ne povas peli normalajn dosierojn; diskaj vokiĝoj estas transdatigitaj al la komuna diskpoola fadeno, komencata laŭ bezono; finitaj eventoj revenas al la eventcirklo per la weko.

## Kernaj trajtoj

- Undeskrivila eventcirklo: `epoll_create1` kreas la cirklon; `epoll_pwait2` rikoltas pruntojn per nanosekunda tempoĉeso (malnovaj kerneloj rifalas al `epoll_wait` kun al-ĝispreta milisekundo); maksimume 128 eventojn po rondo; post libera rekonado konserviĝas 32 slotoj.
- Randa ekscito: Kiam soketo estas adoptita, oni registras unufoje la legintereson `EPOLLIN | EPOLLET | EPOLLRDHUP`; la lega rando raportas nur verajn statŝanĝojn. `EPOLLET` validas laŭ la registrita elemento, ne laŭ la eventobito, do la skriba intereso `EPOLLOUT` ankaŭ estas randa ekscito: ĝi enmetiĝas en la saman registradon ĉe la unua blokado de la skribanto kaj restas loĝe; post tio, ĉiufoje kiam skribo renkontas `EAGAIN`, la kerno raportas novan skribeblan randon, kaj stata skribbloko ne plu produktas `EPOLL_CTL_MOD`. Ĉiu soketo registras la interesan modelon jam registritan de la kerno kaj modifas la registradon nur je la unua ekipado; fielo de modifo forigas la kaŝmemoran pretbiton kaj transdonas la eraron al la sekva atendado, nun neniam traktante ĝin kiel pretan.
- Legflava prunta kaŝmem-krancxo: kiam unufoje legita dato estas pli malgranda ol la intermemoraj kapacito, tio prувas ke la ŝlosiljeto estas elfigita; tuj purigi `RD_READY` / `RD_ASSUMED`, la sekva ricevo haltos ĉe `epoll_pwait2`; kiam la lego plenas la tutan fenestron, la kaŝmem-biton konservas – la randa-ekigita kerno ne plu raportos la saman legeblan staton, kaj la kaŝmem-bito perlas la sekvan ricevon rekte en la kernon sen permanenta haltado. Nul-byta rezulto (la kontraŭflanko duonferma) ankaŭ konservas la kaŝmem-biton; postaj legoj daŭre reiras 0. La modula dokumento klarigas ĉi tiun invarion: "elfigi ĝis `EAGAIN` aŭ konservi plenan fenestron".
- Preta kaŝmemoro kaj generacia validigo: La manĝil-ŝelo kompartas la [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock` de la sama inĝeno kaj rekte tenas `Rc<SockReady>`; la varma vojo legas la kaŝmemorajn bitojn, ne pruntas la ŝoforon kaj ne serĉas en tabelo; `SockReadyTable` validas la `ReadyKey` generacion por ĉiu foso, kaj malfrua kerna evento ne trafos liberigitan aŭ reuzitan foson.
- Duonferma kaj ekspirintaj eraroj izolitaj: `EPOLLRDHUP` registriĝas kiel `RD_EOF`, signifante nur ke la kontraŭflanko fermis la skribflaŭkon, ne vekante skribatendantojn; ĉe `WouldBlock`, la kaŝmem-bito kaj la ekspirinta `RD_ERR` puriĝas; ankoraŭ ekzistantaj eraroj raportos pere de la sekva `EPOLLERR`.
- Sendado sen signalo: la `send`-vojo unue portas `MSG_NOSIGNAL`; ĉe kontraŭflanka reseto la eraro reiras kiel eraro, ne generante `SIGPIPE`.
- Ŝlosiljeta okupata rulumado: kiam `DriverCfg.net_busy_poll_us` ne estas nulo, la adoptitaj ŝlosiljetoj (inkluzive de `sock_from_std_tcp` / `sock_from_std_udp`) unufoje metas `SO_BUSY_POLL` kaj laŭ la kerno, kie la vokanta fadeno nun estas, metas `SO_INCOMING_CPU`, tiel ke la reto-stako lasu la malduran interrompon de la ricevado de tiu ŝlosiljeto sur la sama kerno. Kiam la kerno ne subtenas aŭ rifuzas ajnan opcion, nur la defaŭta interroma vojo restas; la adoptado daŭre sukcesas.
- Interfadena weko: `EpollWake` konsistas el `eventfd` kaj kompartumita `AwakeFlag`. Dum la cirklo de la celo estas en ekzekuto, nur la flago metas; la kontilo skribas nur kiam la celo baldaŭ dormos; post la fermito de la cirklo, weko estas nula operacio.
- Pura rondo kun nulaj pruntoj: la signalo-defenda stato kaŝmemiĝas sur `EpollDriver`; kiam nenio aŭskultas, la tuta rondo saltas la signalo-statan pruntadon. La kvar fadena-lokaj ŝarĝitaj liberigo-vojeroj unue kontrolas malplenecon; en malplena rondo ne estas malforta-referenca deklaso ne vojeraj pruntoj.
- Generacia slot-tabla reuzo: la slotoj por dosieraro-/proceso-/bruta priskribila aŭskultado kaj montita aŭskultado estas mantenataj de la `GenSlab` de [hio_slab](https://docs.rs/hio_slab), lokaligitaj laŭ indekso kaj generacio en O(1); malfruaj kernaj eventoj ne trafos liberigitajn aŭ reuzitajn slotojn.
- Kompartita loĝa registrado por aŭskultilo: La propra kataloga aŭskultilo de la ŝoforo kompartas unu `inotify` priskribilon; ĝi registriĝas unufoje je la unua uzo kaj poste nur rearmedas unufojan intereson; la atendfiniĝo ne plu aldonas aŭ forigas kernajn registradojn; eksteraj `LinuxDirWatch` registras sian priskribilon en sendependa foso por ĉiu atendado, kaj fermito liberas kun la priskribilo; ĉiu konkvivalenta vojo havas propran vekaĵon; la malfrualibera vico portas la priskribilan havaĵon, kaj malfrua nuligo ne erare forigos novan registradon, kiu reuzas la saman numeron.
- Reuzo de kompartumita bazo: [hio_posix](https://docs.rs/hio_posix) ofertas dosieran faden-poolon kaj ŝlosiljetan helpon; [hio_linux_sys](https://docs.rs/hio_linux_sys) ofertas topologion, horloĝojn, signalan motoron, grupan dosieraroskopon, procezan derivadon, kompartumitan memoron, dosieran aŭskultadon kaj brutan priskribilan rulumadon. Ambaŭ Linux-aj fonaj subfakoj kompartumas la saman implementon.
- Kerna nulkopio: Kiam `fs` kaj `tcp` estas samtempe aktivitaj, oni realigas `SendFileHost`, per `libc::sendfile` sendante dosierintervalon en fluan soketon; la unufoja limo estas difinita per `TRANSFER_MAX` de tiu haketo (1 MiB); antaŭ ĉiu bloko vokas, unue kontroli la kaŝmemoran skribeblan biton kaj bloki nur kiam ne preta; post plena sendubufro, la sekva skribo-preteco daŭrigas la sendon.
- Sinkrona detruo: la `Drop` de `EpollSock` ĉe la vokanta fadeno sekure (nulankeble) forregistras interesojn, redonas la sloton, fermas la priskribilon kaj wekas haltitajn taskojn; `EpollFile` kompartumas la priskribilon per `Rc<OwnedFd>`; ĉiu daŭra operacio tenas klodon, kaj la lasta tenanto fermas. Supraj niveloj rekte forlasas la manĝilon per la defaŭltaj `sock_drop` / `file_drop`; liberigo ne sendas taskojn。
- Ortogonala trajto-fascio: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – ĉiu aparte ŝaltata, alportante korespondajn primumojn laŭ bezono; alivaj celoj ol Linux ankaŭ kompilableblas.

## Trajtopartoj

- Defaŭta malplena feature: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (kun aktiviĝo de `hio_posix/net`, `hio_reactor/net`, `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, soketa preta stato kaj `NetDriver` / `NetStdDriver`
- `tcp` (kun aktiviĝo de `net`, `hio_posix/tcp`, `hio_reactor/tcp`): `TcpDriver` realigo, vektora send- kaj ricevado, administrata ricevado per lukitaj blokoj laŭ adaptaj grandecoklasoj
- `udp` (kun aktiviĝo de `net`, `hio_posix/udp`, `hio_reactor/udp`): `UdpDriver` realigo, grupsend- kaj -ricevo, ECN send- kaj ricevado kaj segmentita sendado
- `uds` (kun aktiviĝo de `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver` realigo, voja kaj abstrakta namspaca soketoj
- `fs` (kun aktiviĝo de `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, kompartita [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) inĝeno
- `ktls` (kun aktiviĝo de `hio_linux_sys/ktls`): Kiam `tcp` estas samtempe aktivigita, `EpollSock` realigas `AsKtlsFd`, `ktls_supported` raportas la sondrezulton, kaj `install_ktls` instalas send- kaj ricevajn ĉifrojn per `install_ktls_stream`
- `signal` (kun aktiviĝo de `hio_posix/signal`, `hio_linux_sys/signal`): `SignalDriver`, la signalo-manĝilo estas `LinuxSignal` de hio_linux_sys
- `shm` (kun aktiviĝo de `hio_linux_sys/shm`): `ShmDriver` kaj `EpollShm`
- `proc` (kun aktiviĝo de `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` kaj `proc_kill`
- `tty` (kun aktiviĝo de `hio_posix/tty`): `TtyDriver` kaj `EpollRawGuard`
- `watch` (kun aktiviĝo de `hio_linux_sys/watch`): `WatchDriver`, kataloga aŭskultado, procesa eliriĝo-atendo, matura priskribila atendo kaj monta tablo aŭskultado `EpollMountWatch`

Kiam `fs` kaj `tcp` estas samtempe aktivitaj, `EpollDriver` plue realigas `SendFileHost` kaj `SendFileDriver`.

## Dosieraj aranĝoj

- `src/lib.rs`: modula organizado, trajtopartaj krancxoj kaj publikaj elportoj ĉe la crate-rako.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` event-ciklo, komuna prepariĝ-stato `ReactorInner`, helpa malplenigo kaj `hio_slab::DeferQueue` malfrua vico (skribo-interesa ŝanĝo, soĉeta/askultanta elliberigo).
- `src/wake.rs`: `EpollWake` konsistanta el `eventfd` kaj `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost`-implemento, transigo de `NetDriver` / `NetStdDriver` al la kompartumita motoro, kaj legflava prunta kaŝmem-krancxo (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver`-transigo kaj `StreamVecHost` disigita sendado per `MSG_NOSIGNAL`.
- `src/udp.rs`: `UdpDriver`-transigo kaj `UdpBatchHost` paka-paka rifaldiĝo.
- `src/uds.rs`: `UdsDriver`-transigo; voja kaj abstraktaj nomspacoj estas kodigitaj de la kompartumita motoro.
- `src/fs.rs`: opaka `EpollFile` manĝilo, `FsBlockHost`-ligo kaj `FsDriver`-transigo; ĝenerala operacio estas provata de `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, disigita/kolekta lego kaj skribo, intervala ŝlosilo, ligiloj kaj horstampoj.
- `src/fs_bulk.rs`: transigas la grupan dosieraroskopon kaj volumnaj informojn de hio_linux_sys al la diskpoola ekzekuto.
- `src/signal.rs`: `SignalDriver`, liganta al la proceza-nivela signala registaro de hio_linux_sys.
- `src/watch.rs`: `WatchDriver` kaj `GenSlab`-baza markoslotaro; dosierara, proceza eliriĝa kaj brutpriskribila atendado.
- La montotablo aŭskultas `EpollMountWatch` kaj enhavas montokavan tabelon bazitan sur `GenSlab`; po unu `hio_slab::wait::WaitSet` estas registrita por ĉiu el la pluraj atendantoj sur la sama aŭskultanto, nuligo forigas nur sin mem, kaj alveno de evento vekiĝigas ĉiujn ankoraŭ vivantajn atendantojn.
- `src/proc.rs`: `ProcSpawnDriver`, liganta al la proceza derivado de hio_linux_sys.
- `src/shm.rs`: `ShmDriver` kaj `EpollShm`.
- `src/splice.rs`: `SendFileHost` realigo, unufoja limo 1 MiB kaj unufoja `libc::sendfile`; `SendFileDriver` transdonas al la kompartita skeleto `send_file_range`, ripeto kaj retrofalo en hio_reactor.
- `src/net_ext.rs`: ŝlosiljeta agordo de `NetExtDriver` kaj elportado de naturaj manĝiloj.
- `src/uds_pass.rs`: plurpriskribila transigo; `MAX_PASS_FD` kaj send/ricevado-helpoj venas el la kompartumita motoro.
- `src/tty.rs`: terminala bruta reĝimo kaj grandeca lego/skribo.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` kaj `epoll.rs` kovras prepariĝ-ŝaltadon, fosan tabelon kaj malfruajn vicojn; integraj testoj situas en la radodirektorio de `tests/`.
- Topologio kaj horloĝoj estas provataj de hio_linux_sys; ĉi tiu crate ne re-eksporas ilin.

## Uzado kaj interfacoj

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Alia fadeno povas kloni EpollWake kaj voki wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Baza piloto kaj interfadena weko

- `EpollPlatform` implementas `Platform`: `probe_topo` reiras `LinuxTopo` de hio_linux_sys; `new_driver` kreas `Rc<EpollDriver>` ligitan al la nuna fadeno kaj `EpollWake`-kloneblan inter fadenoj. `EpollDriver::new` estas privata; konstruado iras unue tra tiu enira punkto.
- `EpollDriver` implementas `IoDriver`: `flush_submit` (la prunta modelo ne havas sendvoĵeron; reiras la nombron de tiurondaj ŝlosilitaj signalaj liveroj), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (reiras la `epoll` priskribilon) kaj `local_wake`.
- `EpollDriver::cfg()` redonas la efektivan `DriverCfg`: antaŭ konstruado la parametroj estas kontrolitaj; `SqPoll`, `IoPoll` kaj `napi` estas normaligitaj al interromp-atendo, la buĝeto por soketa okupita sondado kaj `setup_tier` restas senŝanĝe; `register_aux_drain` registras helpan malplenigan hokon per malforta referenco; post aktivigo de `fs`, `fs_pool_started` kaj `fs_pool` respektive raportas kaj startigas la diskon de ĉi tiu ciklo.
- `EpollWake` implementas `RemoteWake`; `wake` estas vokebla en ajna fadeno. La manĝilo estas generata de `new_driver`; klonoj kompartumas la saman `eventfd`; post la fermito de la cirklo, vokiĝo fariĝas nula operacio。
- `hio_posix::aux::AuxDrain::drain` reiras la nombron de tiurondaj pritraktitaj eroj. `submit_wait` elfigas la registritajn fontojn unufoje antaŭ dormo kaj unufoje post reveno; eroj ŝovita de kernaj fadenoj ne bezonas atendi horloĝilojn.

### Topologio kaj horloĝo

- `LinuxTopo` de hio_linux_sys implementas `Topology`, legas la permesitajn logikajn CPU-enojn kaj ofertas `pin_current` kaj `pin_verify` por kerna fiksado.
- `LinuxClock` de hio_linux_sys implementas `Clock`; `now_ns` legas la monotonan horloĝon; `mono_now_ns` reiras nanosekutan horstemon de la sama horloĝo.
- `platform::IS_NATIVE` indikas ĉu la nuna konstruo celas Linuxan platformon.

### Ŝlosiljetoj kaj intermemoroj

Bezonas malfermi la `net` trajton.

- `UnboundSock` envolvas priskribilon ankoraŭ ne apartenanta al ajna cirklo; implementas `AsRawFd` kaj `AsFd`; la protokolaro kaj tipo videblas per `domain` kaj `sock_type`; la valoro estas transeblable al la celta kerno.
- `EpollSock` estas ŝlosiljeto jam adoptita de cirklo; ofertas `raw_fd`, `domain`, `sock_type` kaj `AsRawFd`. Tiu tipo ne estas interfadene uzebla; post fermado `raw_fd` reiras `-1`.
- `EpollBufPool` kaj `EpollManagedBuf` estas respektive tipoaliĝoj por `ManagedBufPool` kaj `ManagedBuf` en [hio_buf](https://docs.rs/hio_buf); ili kompartumas la saman implementon kun aliaj fonaj subfakoj.
- `EpollDriver` implementas `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` kaj la defaŭlta `sock_drop`; ankaŭ implementas `NetStdDriver`, oferte `sock_from_std_tcp` kaj `sock_from_std_udp`.
- Nova priskribilo unue metas neblokecon kaj `FD_CLOEXEC`; laŭ `SockCfg` aplikas adresan reuzadon, send/ricev-memorejojn kaj `IPV6_V6ONLY`-ajn opciojn.

### TCP kaj dosiersendado

Bezonas malfermi la `tcp` trajton.

- `EpollDriver` implementas `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` kaj `tcp_shutdown`.
- `tcp_connect_with` unue finas la normalan ligan konektadon, tiam sendas la unuan pakaĵon; asinkrona konektado uzas skribeblan prunto kiel signalon kaj `SO_ERROR` por distingi sukceson de rifuzo.
- `tcp_recv_managed` akceptas nur kernajn legpruntajn liverojn; ĝi lulas poolblokojn laŭ 3-bitaj adaptaj grandecaj klasoj po ŝlosiljeto (K1/K2/K4/K16/K64, komence K4): kiam bloko estas legplena, grimpas unu nivelon; post daŭraj mallongaj legoj, malsupras unu nivelon; `EAGAIN` tenas la nivelon. La varmvojo plu ne vokas `FIONREAD` kaj ne bezonas `MSG_PEEK` por rekontroli malnovajn randojn; `FIONREAD` restas nur kiel publika kapablakontrolo por `NetExtDriver::sock_fionread`.
- Vektorricevo uzas `readv`; vektorsendo uzas `sendmsg` kun `MSG_NOSIGNAL`; ĝis 16 `iovec`-eroj restas sur la stako; pli ol tio transloĝiĝas al la heapo kaj limiĝas de `UIO_MAXIOV`. `tcp_send_zc` sur `epoll` ne havas nul-kopian vojon; ĝi funkcias kiel `tcp_send`.
- Kiam `fs` kaj `tcp` estas samtempe aktivigitaj, `SendFileDriver::send_file_raw` transdonas la dosierintervalon al la komuna skeleto `send_file_range`; kontrolado, retiriĝo de la skribebla bito kaj erarklasifiko ĉiuj okazas en hio_reactor, dum ĉi tiu kradaro faras nur unu `sendfile`. Nula longo antaŭ la ĉizado redonas `Ok(0)`; `sendfile` interpretas tion kiel sendon ĝis la fino de la dosiero. La longo estas ĉizita laŭ la per `i64` reprezentigebla intervalo; superpaso de la ofseto raportas eraron nur kiam la longo estas pli granda ol nulo.
- Post aktivigo de `ktls`, la `AsKtlsFd`-realigo de `EpollSock` raportas per `ktls_supported` la buferitan rezulton de `probe_kernel_tls`; `install_ktls`, post kiam `install_ktls_stream` rifuzas ne-fluajn pritraktantojn, instalas la sendajn kaj ricevajn ŝlosilojn; la kapableca bitumo `ktls` de `EpollDriver` egalas al `all(tcp, ktls)`, kaj estas falsa se ne aktivigita.

### UDP-transporto

Bezonas malfermi la `udp` trajton.

- `EpollDriver` realas `UdpDriver`: sinkrona konfiguro `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asinkrona send-recevo `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; neblosa rapida vojo `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- La supraj limo por unu grupo estas determinata de la grupo-kapacito. Por grupo-recevo kaj -sendado, oni unue provas fini la tutan grupon per unu `recvmmsg` aŭ `sendmmsg`; se la kerno ne realigas tion, oni revenas al paŝo-je-paŝo `recvmsg` kaj `sendmsg` por ĉiu pakaĵo.
- `set_gro` agordas `UDP_GRO`; `gso_max_seg` per unu prova seto detektas la subtenon por `UDP_SEGMENT` kaj redonas la maksimuman utilŝarĝon laŭ la adresfamilio (IPv4 65507, IPv6 65487); se la detektado aŭ restarigo malsukcesas, ĝi redonas 1; `udp_send_gso` kunigas la segmentojn en unu `sendmsg` kun `UDP_SEGMENT`, kaj la nombro de segmentoj estas limigita de la segmenta kapacito.
- Ĉe ligita ŝlosiljeto, la celo-adreso kontrolas laŭ la kontraŭflankoj kaŝmemitaj dum adoptado kaj `udp_connect`; grupsendado ne vokas `getpeername` po grupo; ĉe nekonformeco de la celo-adreso, rifuzo faras kiel `EISCONN`.

### Unix-domaaj ŝlosiljetoj

Bezonas malfermi la `uds` trajton.

- `EpollDriver` implementas `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` kaj `uds_shutdown`; subtenas dosiersistemajn vojojn kaj abstraktajn nomojn kies unua bajto estas NUL.
- `uds_bind`, renonte `EADDRINUSE`, unue esploras la vojon; nur malnovaj eroj, kiuj estas ankoraŭ ŝlosiljetodosieroj kaj rifuzas konektadon, forigantas kaj reprovataj; aktivaj aŭskultantoj kaj ordinaraj dosieroj restas netaŭpitaj.

### Dosieroperacioj

Bezonas malfermi la `fs` trajton.

- `EpollFile` ofertas `raw_fd`, `AsRawFd` kaj `Debug`. Post fermado `raw_fd` reiras `-1`.
- `EpollDriver` implementas `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, la defaŭlta `file_drop`, kaj `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` subtenas `O_DIRECT` kaj indikojn por forigo de kaŝmemo; pozicia lego kaj skribo uzas `pread` kaj `pwrite`, ne movante la komunan dosierkursoron; `SyncMode::Data` kaj `Barrier` de `file_sync` iras tra `fdatasync`; `Full` iras tra `fsync`.
- `EpollDriver` implementas `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` kaj `fs_set_time`.

### Signaloj

Bezonas malfermi la `signal` trajton.

- `EpollDriver` implementas `SignalDriver`; `Cap::signal` estas `POSIX_SUPPORTED`; ofertas `signal_open`, `signal_next` kaj `signal_close`. La signalo-manĝilo estas `hio_linux_sys::signal::LinuxSignal`, kompartumante kun la `io_uring` fona subfako la saman procezan-nivelan signalan registradon kaj traktiston.
- La defenda stato kaŝmemiĝas sur la piloto: `signal_open` metas veran, `signal_close` kaj la fermito de la cirklo rifreŝas laŭ la realeca stato; rondoj sen aŭskultado ne pruntas la signalan staton.

### Intersistema konstruo

Sub ne-Linuxaj celo, la crate-korpo estas malplena; pilotaj, retaj, dosieraj kaj signalaj tipoj ne ekzistas. Supraj laborfaroj povas do pleni intersistemajn kompilon kaj kontrolojn en macOS, Windows kaj aliaj medioj.

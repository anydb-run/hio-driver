# hio_epoll

hio exekutatzailearen Linux prestutasun-backenda. `epoll` deskriptore bakarrak mononu gertaera-zikloa eramaten du, eta hilo arteko esnartzea, topologia eta erloia, socket prestutasun-kudeaketa, TCP, UDP, Unix domeinuako socketak, fitxategi-eragiketak, seinale-misalaketa eta `sendfile` bidalketak ematen ditu.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) crate hau zuzenean erabil daiteke, edo, modu automatikoan, nukleoak `io_uring` ez badu babesten (adibidez, 5.1 baino bertsio zaharragoa bada) edo kontainer baten baimenak mugatuta daudenean, crate honetara itzul daiteke. Bi aukerek mota publiko berak eta [hio_trait](https://docs.rs/hio_trait) gidariaren kontratuak partekatzen dituzte; goiko mailako protokoloek ez dute atzeko plataforma benetazkoa ezagutu behar.

`epoll` ezin du fitxategi arruntak gidatu; diskoarekin lotutako deiak partekatutako disko-hilo-piletara bidaltzen dira behar bezala abiarazita, eta osatze-gertaerak esnartzearen bidez itzultzen dira gertaera-ziklori.

## Ezaugarri nuklearrak

- Deskriptore bakarreko gertaera-zikloa: `epoll_create1` zikloa sortzen du, `epoll_pwait2` nanosegundo-ordainpekin jasotzen ditu prestutasunak (nukleo zaharretan milisegundo gorako `epoll_wait`-ra itzul), ziklo bakoitzeko gehienez 128 gertaera, atsedenean 32 leku gordetzen dira.
- Margen-aktibazioa: soketa bat onartzean, behin erregistratzen da `EPOLLIN | EPOLLET | EPOLLRDHUP` irakurketa-interesa; irakurketa-aldeko margoak benetako egoera-aldaketa baino ez du jakinarazten. `EPOLLET` erregistratutako elementuaren arabera aktibatzen da, ez gertaeraren bitaren arabera; beraz, `EPOLLOUT` idazketa-interesa ere margo-aktibazioa da: idazleak lehen aldiz gelditzen denean, erregistro berean sartzen da eta betiko geratzen da; ondoren, `EAGAIN` topatzen den bakoitzean, nukleoak idazteko aukera berriaren margoa jakinarazten du, eta egoera egonkorrean idazteari uzteak ez du `EPOLL_CTL_MOD` sortzen. Soketa bakoitzak nukleoak erregistratutako interes-modua gordetzen du, eta erregistroa lehen aldiz konfiguratu denean bakarrik aldatzen du; aldaketa huts eginez gero, prestutasun-kutxako bitak garbitzen dira eta errorea hurrengo itxaropenari ematen zaio, inoiz prestutzat jo gabe.
- Irakurketa-aldeko prestutasun-cachearen ateak: irakurketak bolumen-tamaina baino laburragoa bada socket-a hutsa dela frogatzen du, berehala `RD_READY` / `RD_ASSUMED` ezabatzen dira, hurrengo jasokira `epoll_pwait2`-n gelditzen da; bolumen guztia betetzean cache-bitea mantentzen da, ertz-gaitasuneko nukleok ez du irakurketa-prestutasun bera berriro jakinarazten, cache-bitek hurrengo jasokira nukleora zuzenean sartzea ahalbidetzen dute geldorik geratu gabe. Byte zerorako emaitza (aurreko aldearen erdia itxita) ere cache-bitea mantentzen du, hurrengo irakurketek 0 zuzenean itzultzen jarraitzen dute. Modulua-dokumentazioan "hutsatu `EAGAIN`-ra edo bolumen guztia betetzeko" inbariante hau zehaztu da.
- Prestutasun-kutxa eta belaunaldien egiaztapena: eskuizabala-ontziak motorraren [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock` partekatua du eta zuzenean gordetzen du `Rc<SockReady>`; bide beroan kutxako bita irakurtzen du, gidaria maileguan hartu edo taula kontsultatu gabe. `SockReadyTable`-k `ReadyKey` belaunaldia egiaztatzen du atal bakoitzerako; beraz, berandu iritsitako nukleo-gertaerek ez dute askatutako edo berrerabilitako atal bat jotzen.
- Erdia itxi eta zeharritako errore isolamendua: `EPOLLRDHUP` `RD_EOF` gisa izendatzen da, aurreko aldearen idazketa-aldea itxi zela soilik adierazten du, ez du idazteko-zainak pizten; `WouldBlock` aurkitzean cache-biteak eta zeharritako `RD_ERR` ezabatzen dira, oraindik dauden erroreak hurrengo `EPOLLERR`-k jakinarazten ditu.
- Seinaleik gabeko bidalketak: `send` bidea `MSG_NOSIGNAL` berez eramaten du, aurreko aldeak berriro pizteak erroreak itzultzen du, `SIGPIPE` ez du sortzen.
- Socket bizirik begiratu: `DriverCfg.net_busy_poll_us` ez-bakarra bada, onartutako socketak (barne `sock_from_std_tcp` / `sock_from_std_udp`) behin bakarrik `SO_BUSY_POLL` ezartzen du, eta deilekuko hiloaren unean dagoen nukleora `SO_INCOMING_CPU` ezartzen du, sare-sakabanak socket horren jaso-soft-erreflexua nuklo berean uzteko. Nukleak aukera horietako bat ez duenean edo ukatzean default-erreflexu bidea mantentzen da, onartzeak arrakasta izaten jarraitzen du.
- Hilo arteko esnartzea: `EpollWake` `eventfd` eta partekatutako `AwakeFlag` osatzen du. Helburu-zikloa martxan dagoenean flaga soilik ezartzen da, helburua lo egitera geratzen denean kontatzailea idazten da; zikloa itxita dagoenean esnartzea ez-egindarria da.
- Garbiki ziklo mailegatze-gabea: seinale-defentsa egoera `EpollDriver`-en cachean gordetzen da, misalatzerik gabe ziklo osoan seinale-egoera mailegatzeak saltatzen dira; hileko lokal lau berriro-askatze taula lehengoan hutsik egiten dira, hutsik zikloak ez du weak-ref murrizketarik ez taula mailegatzerik egiten.
- Belaunaldi-slot taula berrerasoko: zuzenean / prozesu / deskriptore-zurruneako misalaketa eta muntazio-misalaketa slotak [hio_slab](https://docs.rs/hio_slab) `GenSlab`-ek kudeatzen ditu, indize eta belaunaldi O(1) kokapenarekin, gertaera berretxiek ez dute askatu edo berriz erabili diren slotak jo.
- Entzundaketa partekatuen erregistro iraunkorra: gidariaren bereziaren direktorio-entzundakoa `inotify` deskribatzaile bat partekatzen du; lehen aldiz erabiltzean behin erregistratzen da, eta ondoren interes bakarrekoak besterik ez dira berrindartzen; itxaropena amaitzean, ez dira nukleo-erregistroak gehitu edo kendu. Kanpoko `LinuxDirWatch`-ek, itxaropen bakoitzean, atal independente batean bere deskribatzailea erregistratzen du; ixtean, deskribatzailearekin batera askatzen da, eta prozesu paralelo bakoitzak bere waker-a du. Atzeratutako askapen-ilarak deskribatzailearen jabetza eramaten du; beraz, berandu iritsitako deserregistroek ez dute zenbaki berrerabilitako erregistro berriak akats batez ezabatzen.
- Oin partekatua berrerasoko: [hio_posix](https://docs.rs/hio_posix) fitxategi-hilo-piloiak eta socket laguntzak ematen ditu, [hio_linux_sys](https://docs.rs/hio_linux_sys) topologia, erloia, seinale-motorra, zuzeneko eskaneatze, prozesu-jaio, partekatutako memoria, fitxategi-misalaketa eta deskriptore-zurruneako begirada ematen ditu, bi Linux backendek bere exekutze bera partekatzen dute.
- Nukleoko zero-kopia: `fs` eta `tcp` aldi berean aktibatuta daudenean, `SendFileHost` inplementatzen da. `libc::sendfile` bidez fitxategi-tartea fluxu-soketara bidaltzen da; deialdi bakoitzaren gehiengo-muga harko `TRANSFER_MAX`-ek zehazten du (1 MiB). Bloke bakoitza deitu aurretik, kutxako idazteko aukera egiaztatzen da; prest ez badago, gelditzen da. Bidalketa-buferra betetzen denean, hurrengo idazte-prestutasunak transmisioa jarraitzen du.
- Deskonpilo sinkronikoa: `EpollSock`-en `Drop` deilekuko hilean desegin-egoera seguru de-erregistroa, slot-erregela, deskriptorea ixtea eta geldituta dauden zainak esnartzea; `EpollFile` `Rc<OwnedFd>` deskriptorea partekatzen du, prozesutan dauden eragiketako bakoitzak bere klonia du, azken jabeak ixten du. Goikoak default `sock_drop` / `file_drop` bidez euskarriak zuzenean baztertzen ditu, askatzeak ez du zain banatzen.
- Ezaugarri ortogonalen zatiketak: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` bakoitza bereziki kudeatuta, behar den arabera primitive dagokinak sartu; Linux ez den helburuak oraindik konpilatu daitezke.

## Ezaugarri gateak

- Lehenetsitako ezaugarri hutsak: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (`hio_posix/net`, `hio_reactor/net` eta `hio_buf` ere aktibatuz): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, soketen prestutasun-egoera eta `NetDriver` / `NetStdDriver`
- `tcp` (`net`, `hio_posix/tcp` eta `hio_reactor/tcp` ere aktibatuz): `TcpDriver` inplementazioa, bektore bidezko bidalketa eta jasotzea, tamaina moldakorreko kategoria bakoitzeko alokamentuarekin kudeatutako pakete-jasotzea
- `udp` (`net`, `hio_posix/udp` eta `hio_reactor/udp` ere aktibatuz): `UdpDriver` inplementazioa, taldeka bidalketa eta jasotzea, ECN bidalketa eta jasotzea eta zatikaturiko bidalketak
- `uds` (`net`, `hio_posix/uds` eta `hio_reactor/uds` ere aktibatuz): `UdsDriver` inplementazioa, bideetako eta izen-espazio abstraktuetako soketak
- `fs` (`hio_posix/fs`, `hio_linux_sys/fs` eta `hio_fsblock` ere aktibatuz): `EpollFile`, `FsDriver`, `FsExtDriver`, [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) motorra partekatuta
- `ktls` (`hio_linux_sys/ktls` ere aktibatuz): `tcp` ere aktibatuta dagoenean, `EpollSock`-ek `AsKtlsFd` inplementatzen du; `ktls_supported`-k detekzio-emaitza jakinarazten du, eta `install_ktls`-k, `install_ktls_stream` bidez, bidalketa eta jasotzeko giltzak instalatzen ditu
- `signal` (`hio_posix/signal` eta `hio_linux_sys/signal` ere aktibatuz): `SignalDriver`; seinalearen eskuizabala hio_linux_sys-eko `LinuxSignal` da
- `shm` (`hio_linux_sys/shm` ere aktibatuz): `ShmDriver` eta `EpollShm`
- `proc` (`hio_linux_sys/proc` ere aktibatuz): `ProcSpawnDriver`, `proc_spawn` eta `proc_kill`
- `tty` (`hio_posix/tty` ere aktibatuz): `TtyDriver` eta `EpollRawGuard`
- `watch` (`hio_linux_sys/watch` ere aktibatuz): `WatchDriver`, direktorio-entzundakoa, prozesuen irteeraren itxaropena, deskribatzaile krudelen itxaropena eta muntaketa-taularen entzundakoa `EpollMountWatch`

`fs` eta `tcp` aldi berean aktibatuta daudenean, `EpollDriver`-ek `SendFileHost` eta `SendFileDriver` ere inplementatzen ditu.

## Fitxategi antolamendua

- `src/lib.rs`: moduluen antolaketa, ezaugarri-gateak eta crate root publiko esportazioak.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` gertaera-zikloa, geroztasun-egoera partekatua `ReactorInner`, laguntzaile huts egitea eta `hio_slab::DeferQueue` atzeratutako ilara (idatzi-interes aldaketa, socket/entzunari askatzea).
- `src/wake.rs`: `eventfd` eta `AwakeFlag` osatzen duten `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` exekuzioa, `NetDriver` / `NetStdDriver` motor partekatura aurrerakoa, eta irakurketa-aldeko prestutasun-cachearen ateak (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` aurrerakoa eta `StreamVecHost`-en `MSG_NOSIGNAL` sakabanak bidalketak.
- `src/udp.rs`: `UdpDriver` aurrerakoa eta `UdpBatchHost`-en pakete-bakarrik itzulera.
- `src/uds.rs`: `UdsDriver` aurrerakoa; bide eta abstraktu-namespaceak motor partekatuak kodeatzen ditu.
- `src/fs.rs`: ez-gara `EpollFile` euskarria, `FsBlockHost` lotura eta `FsDriver` aurrerakoa; eragiketa orokorrak `hio_fsblock::op` ematen ditu.
- `src/fs_ext.rs`: `FsExtDriver`, sakabanak irakurketa/idazketa, tarteko blokeoak, esteka eta data-markak.
- `src/fs_bulk.rs`: hio_linux_sys zuzeneko eskaneatzea eta bolumen-info kudeaketa disko-piloiarekin exekutatzen du.
- `src/signal.rs`: `SignalDriver`, hio_linux_sys prozesu-mailako seinale-erregistroa konektatzen du.
- `src/watch.rs`: `WatchDriver` eta `GenSlab`-etan oinarritutako token-slot taula; zuzenean, prozesu-aiteratze eta deskriptore-zurruneako zain.
- `src/mount.rs`-en: muntatze-taularen entzuleak `EpollMountWatch` baliatzen du eta `GenSlab`-an oinarritutako muntatze-zuloen taula; entzule berean itxaron bakoitzak `hio_slab::wait::WaitSet` erregistratura bana du, bertan behera uzteak berea bakarrik kentzen du, eta gertaera iristean bizirik dauden itxaron guztiak esnatzen dira.
- `src/proc.rs`: `ProcSpawnDriver`, hio_linux_sys prozesu-jaio exekuzioarekin lotuta.
- `src/shm.rs`: `ShmDriver` eta `EpollShm`.
- `src/splice.rs`: `SendFileHost` inplementazioa, deialdi bakoitzeko 1 MiB-ko gehiengo-mugarekin eta `libc::sendfile` deialdi bakarrarekin; `SendFileDriver`-ek `send_file_range` hezurre partekaturari bideratzen dio, eta saiakera-berrikuntzak eta atzerapenak hio_reactor-k kudeatzen ditu.
- `src/net_ext.rs`: `NetExtDriver`-en socket optimizazioa eta euskarri natibo esportazioa.
- `src/uds_pass.rs`: deskriptore asko pasatzea, `MAX_PASS_FD` eta bidalketa/laguntza motor partekatuak datoz.
- `src/tty.rs`: terminal modu zurrunak eta tamaina irakurketa/idazketa.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` eta `epoll.rs` geroztasun kontrola, slot-taula eta atzeratutako ilarak estaltzen dituzte; integratze probak `tests/` erroan daude.
- Topologia eta erloia hio_linux_sys-emaitzenak dira, crate honek ez du berriro esportatzen.

## Erabilera eta interfazea

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Beste hilek EpollWake klonatu eta wake deitu dezakete.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Oin gidaria eta hilo arteko esnartzea

- `EpollPlatform` `Platform` exekutatzen du: `probe_topo` hio_linux_sys `LinuxTopo` itzultzen du, `new_driver` hileko lotutako `Rc<EpollDriver>` eta hilo artean klonatuko den `EpollWake` sortzen du. `EpollDriver::new` pribatua da, eraikuntza sarrera bera dabil.
- `EpollDriver` `IoDriver` exekutatzen du: `flush_submit` (prestutasun modeloak ez du bidalketa ilara, ziklo honetan blokeatutako seinale-kopurua itzultzen du), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (`epoll` deskriptorea itzultzen du) eta `local_wake`.
- `EpollDriver::cfg()`-k indarrean dagoen `DriverCfg` itzultzen du: eraiki aurretik parametroak egiaztatzen dira; `SqPoll`, `IoPoll` eta `napi` etenean itxarotera normalizatzen dira, soketeen ahozko itxaropen-bizikletaren aurrekontua eta `setup_tier` jatorrizko moduan gordetzen dira; `register_aux_drain`-ek erreferentzia ahuleko laguntzaile-hustutze-ankra erregistratzen du; `fs` aktibatzean, `fs_pool_started`-ek eta `fs_pool`-ek, hurrenez hurren, ziklo honetako disko-pila jakinarazten eta abiarazten dute.
- `EpollWake` `RemoteWake` exekutatzen du, `wake` edozein hiletan deitu daiteke. Euskarriak `new_driver` sortzen ditu, klonak `eventfd` berea partekatzen du; zikloa itxita deialdia ez-eginda bihurtzen da.
- `hio_posix::aux::AuxDrain::drain` ziklo honetan prozesatutako sarrera-kopurua itzultzen du. `submit_wait` lo-begian eta itzulera ondoren erregistro-iturriak huts egiten du, hileko nukleak sartutako sarrerak ez zaiten denbora-markak.

### Topologia eta erloia

- hio_linux_sys `LinuxTopo` `Topology` exekutatzen du, logika CPU erabilgarriak irakurtzen ditu eta `pin_current`, `pin_verify` nuklo-erloak ematen ditu.
- hio_linux_sys `LinuxClock` `Clock` exekutatzen du, `now_ns` monotono-erloia irakurten du; `mono_now_ns` erloia bereko nanosegundo-marka itzultzen du.
- `platform::IS_NATIVE` build orain Linux helbururakoan dagoela adierazten du.

### Socketak eta bufferak

`net` ezaugarria piztu behar da.

- `UnboundSock` ziklori lotutako deskriptorea biltzen du, `AsRawFd` eta `AsFd` exekutatzen ditu, `domain`, `sock_type` protokolo-familia eta mota ikusteko erabil daitezke, eta balio bidez helburu-nukleara eraman daiteke.
- `EpollSock` zikloak onartutako socket bat da, `raw_fd`, `domain`, `sock_type` eta `AsRawFd` ematen ditu. Mota hau ezin da hila artean pasa; ixtean `raw_fd` `-1` itzultzen du.
- `EpollBufPool` eta `EpollManagedBuf` [hio_buf](https://docs.rs/hio_buf)-ko `ManagedBufPool` eta `ManagedBuf` mota-izenak dira, beste backendekin bere exekutzea partekatzen dute.
- `EpollDriver` `NetDriver` exekutatzen du: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` eta default `sock_drop`; `NetStdDriver` ere, `sock_from_std_tcp` eta `sock_from_std_udp` ematen ditu.
- Deskriptore berriak blokeatu gabe eta `FD_CLOEXEC` ezarrita, eta `SockCfg` bidez helbide-birrasoko, bidalketa/laguntza-izozta eta `IPV6_V6ONLY` aukerak aplikatzen dira.

### TCP eta fitxategi-bidalketa

`tcp` ezaugarria piztu behar da.

- `EpollDriver` `TcpDriver` exekutatzen du: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` eta `tcp_shutdown`.
- `tcp_connect_with` lehenik ohikoa konektatzea amaitzen du eta ondoren lehen paketea bidaltzen du; asinkro konektatzeak idazteko prestutasun seinala ematen du, eta `SO_ERROR` arrakasta eta ukazio bereizteko.
- `tcp_recv_managed` nukleak emandako irakurketa-prestutasunak soilik onartzen ditu, socket bakoitzeko 3 bit auto-tamaina klasea (K1/K2/K4/K16/K64, lehenengoa K4) izotza blokeak lortzeko: bloke-tamaina betean igo, jarraian labur irakurketan jeitsi, `EAGAIN` maila mantentzen du. Bide berroan `FIONREAD` ez da deitzen, ez `MSG_PEEK` ertz zaharrak berresteko; `FIONREAD` `NetExtDriver::sock_fionread` gaitasun-eskura publikoa mantentzen da.
- Bektore irakurketa `readv` erabiltzen du, bektore bidalketa `MSG_NOSIGNAL`-dun `sendmsg`, 16 `iovec` baino gutxiago stackean, gehiago heapera eta `UIO_MAXIOV` mugatuta. `tcp_send_zc` `epoll`-en ez du kopia-gabe biderik, `tcp_send`-ekin bera da.
- `fs` eta `tcp` aldi berean gaituta daudenean, `SendFileDriver::send_file_raw`-ek fitxategi-tartea `send_file_range` hezur partekatuari pasatzen dio; balidatzea, idazgarritasun-bitaren atzerarazpena eta erroreen sailkapena `hio_reactor`-en egiten dira, eta crate honek `sendfile` dei bakarra egiten du. Zero luzerak `Ok(0)` itzultzen du mozketa egin aurretik, eta `sendfile`-k fitxategiaren amaieraraino bidaltze gisa interpretatzen du hori; luzera `i64`-k adieraz dezakeen tartera mozten da, eta desplazamenduak muga gainditzeak errorea ematen du luzera zero baino handiagoa denean soilik.
- `ktls` aktibatzean, `EpollSock`-eko `AsKtlsFd` implementazioak `ktls_supported` bidez `probe_kernel_tls`-en cacheko emaitza jakinarazten du; `install_ktls`-k, `install_ktls_stream` bidez, ez-fluxuko deskribatzaileak baztertuta, bidalketa- eta jasotze-gakoa instalatzen du; `EpollDriver`-ren `ktls` gaitasun-bitak `all(tcp, ktls)`-en berdina da, eta aktibatuta ez badago, faltsua da.

### UDP transmisioa

`udp` ezaugarria piztu behar da.

- `EpollDriver`-ek `UdpDriver` inplementatzen du: sinkronoki konfiguratzen `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asinkronoki bidali eta jaso `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; blokeo gabeko bide azkarra `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Tiro bakar baten gehieneko muga tiraren edukierak zehazten du. Tirak bidali eta jasotzeko, lehenik `recvmmsg` eta `sendmmsg` erabiltzen dira tira osoa dei bakarrean amaitzeko; nukleoak horiek inplementatuta ez daudenean, paketez pakete `recvmsg` eta `sendmsg` erabiltzera egiten da atzera.
- `set_gro`-k `UDP_GRO` ezartzen du; `gso_max_seg`-k, saiakera bakar batez, `UDP_SEGMENT`-en euskarria detektatzen du, eta karga-erabilgarriaren gehieneko balioa itzultzen du helbide-familia arabera (IPv4: 65507, IPv6: 65487); detekzioak edo berrezarpenak huts egiten badu, 1 itzultzen du; `udp_send_gso`-k segmentuak `UDP_SEGMENT` duen `sendmsg` dei bakar batean bateratzen ditu, eta segmentu-kopurua segmentazio-edukieraren mugek baldintzatzen dute.
- Konendutako socket-en helburu-helbidea onartzean eta `udp_connect` cache-eko aurreko aldeak balidatzen du, bat-bidalketak ez du `getpeername` bat-bat deitzen; helburu-helbidea ez-batdatu ordea `EISCONN` ukitzea.

### Unix domeinuako socketak

`uds` ezaugarria piztu behar da.

- `EpollDriver` `UdsDriver` exekutatzen du: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` eta `uds_shutdown`, fitxategi-sistemaren bideak eta lehen byte NUL abstraktu izenak lagundu.
- `uds_bind` `EADDRINUSE` topatzean bide lehenik probatzen da; soilik socket fitxategi izaten jarraitzen duen eta konektatzea ukatzen duen zahar erregistroa ezabatzen da berriz saiatzeko, aktibo misalariak eta fitxategi arruntak jaso daudela mantentzen dira.

### Fitxategi eragiketak

`fs` ezaugarria piztu behar da.

- `EpollFile` `raw_fd`, `AsRawFd` eta `Debug` ematen ditu. Ixtean `raw_fd` `-1` itzultzen du.
- `EpollDriver` `FsDriver` exekutatzen du: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, eta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` `O_DIRECT` eta cache-itxi hintak lagundu; kokatu irakurketa/idazketa `pread` eta `pwrite` erabiltzen du, fitxategi partekatutako kursora mugatu gabe; `file_sync` `SyncMode::Data` eta `Barrier` `fdatasync` bidez, `Full` `fsync` bidez.
- `EpollDriver` `FsExtDriver` exekutatzen du: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` eta `fs_set_time`.

### Seinaleak

`signal` ezaugarria piztu behar da.

- `EpollDriver` `SignalDriver` exekutatzen du, `Cap::signal` `POSIX_SUPPORTED`, eta `signal_open`, `signal_next` eta `signal_close` ematen ditu; seinale-euskarria `hio_linux_sys::signal::LinuxSignal` da, `io_uring` backendarekin bere prozesu-mailako seinale erregistroa eta kudeaketa partekatzen du.
- Defentsa-egoera gidarian cachean mantentzen da, `signal_open` egia ezartzen du, `signal_close` eta zikloa ixtean benetako egoerarekin eguneratzen du; misalatzerik gabeko zikloak ez du seinale-egoera mailegatzen.

### Plataforma arteko eraikuntza

Ez-Linux helburuetan crate-gorputza hutsa da, gidari, sare, fitxategi eta seinale motak ez dira daude. Goiko workspakek macOS, Windows eta ingurune besteetan plataforma arteko konpilazioa eta egiaztapena burutzeko aukera.

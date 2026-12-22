# hio_epoll

Linux-undbúnaðarbakendi hio-keyrslutímans. Hann keyrir einnar kjarna atburðarhring með einum `epoll`-lýsara og veitir vekju milli thræða, topólofíu og klúkkur, undbúnaðarstjórnun terva, TCP, UDP, Unix-svæðisterver, skráarágerðir, merkjamóttöku og `sendfile`-sendingu.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) Hægt er að nota þetta crate beint, eða í sjálfvirkum ham falla aftur til þess þegar kjarninn styður ekki `io_uring` (til dæmis undir 5.1) eða heimildir í ílátum eru takmarkaðar. Báðir kostirnir deila sömu opinberu gerðum og drifsamningi [hio_trait](https://docs.rs/hio_trait), þannig að ytri protókol þurfa ekki að vera meðvituð af raunverulegum bakenda.

`epoll` getur ekki drifið venjulegar skrár; diskaaðgerðir eru sendar á sameiginlegan diskpólþræð sem er ræstur eftir þörf, og lokaðir atburðir snúa til baka í atburðarhringinn í gegnum vekju.

## Helstu eiginleikar

- Einn lýsari atburðarhring: `epoll_create1` myndar hringinn, `epoll_pwait2` safnar undbúnaði með nanósekúndu frekjan (gömul kjarnar falla á `epoll_wait` með uppgrúnnum millisekúndum), að hámarki 128 atburðir á hring, 32 slóðir varðveittar eftir óvirknisendurvinning.
- Jaðarvakt: Þegar tengi er tekið yfir er lestraráhugi skráður einu sinni með `EPOLLIN | EPOLLET | EPOLLRDHUP`, og lestra-hliðin tilkynnir aðeins raunverulegar ástandsskiptingar. `EPOLLET` tekur gildi eftir skráðum atriðum, ekki eftir atburðarbitum, þess vegna er skrifáhugi `EPOLLOUT` einnig jaðarvaktar: þegar skrifari stöðvast í fyrsta sinn er hann samþættur í sömu skráningu og helst þar, og í hvert sinn sem skrif rekast á `EAGAIN` tilkynnir kjarninn nýjan skrifanlegan jaðar, en stöðug ástandsviðvögnun skrafa veldur ekki lengur `EPOLL_CTL_MOD`. Fyrir hvert tengi er skráð hvaða áhugamynstur kjarninn hefur skráð, og skráningin er aðeins breytt við fyrstu uppsetningu; ef breyting mistekst eru skyndiminni-bitar eyttir og villunni sleppt á næstu bið, aldrei talin vera tilbúin.
- Lestu-skilundbúnaðar búnaðarskipan: Þegar ein lesning er styttri en bústaorkapacitetið sýnir það að tervurinn er tæmdur, eyða strax `RD_READY` / `RD_ASSUMED`, næsta móttök stæðist við `epoll_pwait2`; þegar heilt vindu er lesið varðveita búnaðarbituna, skilavirkur kjarninn skilaboar ekki sömu læsanlegu stöðu aftur og búnaðarbitin leyfir næstu móttöku að fara beint í kjarnann án varanlegrar stöðunar. Núllbýtileikar (hallokan af móttaka) varðveita líka búnaðarbituna, síðari lestrar halda áfram að skila 0 beint. Einingarskipan skráir þessa óyggjanlegu „tæma til `EAGAIN` eða varðveita heilt vindu".
- Tilbúinheits-skyndiminni og kynslóðarvottun: Handfangið inniheldur sameiginlegan `Sock` úr [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) vélbúnaðinum og heldur beint á `Rc<SockReady>`; í heitu leiðinni er lesið úr skyndiminni-bitunum án þess að lána drifið eða leita í töflu. `SockReadyTable` vottar `ReadyKey`-kynslóð fyrir hvert slot, svo seinkaðir atburðir frá kjarnanum ná ekki til slots sem hafa þegar verið leyst eða endurnýjuð.
- Hallokan og útgilda villa einangrun: `EPOLLRDHUP` er tekið sem `RD_EOF`, tókst aðeins að móttakandi lokaði skrifhliðinni og vekur ekki skrifbæin; þegar `WouldBlock` kemur upp er búnaðarbit og útgilda `RD_ERR` eytt og villur sem eru enn til staðar skilaðar af næstu `EPOLLERR`.
- Engin merkjasending: `send` slóð ber alltaf `MSG_NOSIGNAL`, móttakanda endurstilling skilað sem villa og engin `SIGPIPE` mynst.
- Tervuhraðapoling: Þegar `DriverCfg.net_busy_poll_us` er ónúll stilla tekinn um tervar (inkl. `sock_from_std_tcp` / `sock_from_std_udp`) `SO_BUSY_POLL` einu sinni og stilla `SO_INCOMING_CPU` eftir núverandi kjarna kalliðis thræð, svo netið haldi tervanum móttöku softirq á sama kjarna. Ef kjarninn styður ekki eða neitar valmynd heldur aðeins sjálfgefin interrupt slóð, tekja heldur áfram.
- Vekja milli thræða: `EpollWake` samanstendur af `eventfd` og sameiginlegri `AwakeFlag`. Markaður hringur keyrir, setja aðeins flaggið; skrifa talva aðeins þegar markaður er að sofa; vekja eftir hringlög er engin áhrif.
- Hrein núlllán hring: Merkja vopnun stöðu er búnað á `EpollDriver`, engin hlustun og hringur sleppur merkja stöðu láni; fjórir thræðalegir seinkaðir frjálsunarræðir skoða tómt fyrst, tóma hringur gerir ekki veiku-vísun niður eða raðalán.
- Kynslóð slóðartafla endurnýting: Skrá / ferla / hrá lýsara hlustir og mount hlust slóðir viðhaldið af [hio_slab](https://docs.rs/hio_slab) `GenSlab`, O(1) leit með vísun og kyn; síðkomnir kjarna atburðir hitta ekki frjálsaðar eða endurnýttar slóðir.
- Sameiginleg varanleg skráning fyrir hlustun: Eiginleg skráarhlustun drifsins deilir einum `inotify`-lýsingaraðila; við fyrstu notkun er skráð einu sinni, síðan er aðeins endurhert einu sinni áhugi, og eftir að biðinni lýkur eru engar nýjar skráningar eða eyðingar í kjarnanum. Ytri `LinuxDirWatch` skráir eigin lýsingaraðila í sjálfstæðu slot við hverja bið, og þegar lokið er er lýsingaraðilinn leystur; hver samþróaðan inntökustiga hefur eigið waker. Biðaða losunarröðin ber eignarrétt lýsingaraðila, svo seinkað eyðing eyðir ekki óvart nýrri skráningu sem endurnýtir sama númer.
- Endurnýta sameiginlegan grunn: [hio_posix](https://docs.rs/hio_posix) veitir skrá thræðapól og terva hjálpar, [hio_linux_sys](https://docs.rs/hio_linux_sys) veitir topólofíu, klúkkur, merkja vél, batch skrásköpun, ferla frumun, sameiginlegt minni, skrá hlust og hrá lýsara poling; bæir Linux bakendur deila sömu framkvæmd.
- Nullafritun í kjarnanum: Þegar bæði `fs` og `tcp` eru virk er útfært `SendFileHost`. Með `libc::sendfile` eru skráarsvæði send í streymistengi, og hámark fyrir eina köllun ákvarðar `TRANSFER_MAX` þessa tengis (1 MiB). Fyrir hvert blokk er fyrst athugað hvort skrif séu tilbúin í skyndiminni; aðeins ef ekki er stöðvað. Þegar sendibuffrið fyllist heldur næst skrif-tilbúinleiki áfram sendingunni.
- Samlagð eyðing: `EpollSock` `Drop` afskráir áhuga, skilar slóð, lokar lýsara og vekkir stæðis verknir á kalliðis thræð með hegðunaröryggsleika; `EpollFile` deilir lýsara með `Rc<OwnedFd>`, í gangi aðgerðir halda hver klón og síðasti eigandi lokar. Ytri hleðslur sleppa beint með sjálfgefinu `sock_drop` / `file_drop`, frjálsun sendir ekki verknir.
- Þáttaeiginleikahliðar: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – hver á sínum gátt; samsvarandi forritunareiningar hentar eftir þörf; mál sem ekki eru Linux geta samt samfæst.

## Eiginleikahlátting

- Sjálfgefnir eiginleikar: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (virkjar einnig `hio_posix/net`, `hio_reactor/net`, `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, tilbúinheitsástand tengja og `NetDriver` / `NetStdDriver`
- `tcp` (virkjar einnig `net`, `hio_posix/tcp`, `hio_reactor/tcp`): útfærsla `TcpDriver`, vektorviðskipti fyrir sendingu og móttöku, og umsýslusöfnun motta pakka með búnaði aðlagaðra stærðarflokka
- `udp` (virkjar einnig `net`, `hio_posix/udp`, `hio_reactor/udp`): útfærsla `UdpDriver`, hópviðskipti fyrir sendingu og móttöku, ECN-sending og -mótaka og sundurliðuð sending
- `uds` (virkjar einnig `net`, `hio_posix/uds`, `hio_reactor/uds`): útfærsla `UdsDriver`, tengi fyrir slóðir og abstrakt nafnrými
- `fs` (virkjar einnig `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, sem deila [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) vélbúnaðinum
- `ktls` (virkjar einnig `hio_linux_sys/ktls`): þegar `tcp` er líka virkt útfærir `EpollSock` `AsKtlsFd`; `ktls_supported` tilkynnir niðurstöður athugunar, og `install_ktls` setur upp sendingar- og móttökulykla með `install_ktls_stream`
- `signal` (virkjar einnig `hio_posix/signal`, `hio_linux_sys/signal`): `SignalDriver`, þar sem signal-handfangið er `LinuxSignal` úr hio_linux_sys
- `shm` (virkjar einnig `hio_linux_sys/shm`): `ShmDriver` og `EpollShm`
- `proc` (virkjar einnig `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` og `proc_kill`
- `tty` (virkjar einnig `hio_posix/tty`): `TtyDriver` og `EpollRawGuard`
- `watch` (virkjar einnig `hio_linux_sys/watch`): `WatchDriver`, skráarhlustun, bið eftir að ferli lokist, bið eftir upprunalegum lýsingaraðilum og `EpollMountWatch` fyrir hlustun á festitöflu

Þegar bæði `fs` og `tcp` eru virk útfærir `EpollDriver` aukalega `SendFileHost` og `SendFileDriver`.

## Skráaruppröfn

- `src/lib.rs`: Einingargluggi, eiginleikahlátting og crate rót almenngreind útflutning.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` atburðarhringur, sameiginleg klárstaða `ReactorInner`, aðstoðar-afvörun og `hio_slab::DeferQueue` frelsaðar raðir (skriftingaráhugabreytingar, losun sokka og hljóðara).
- `src/wake.rs`: `EpollWake` samsett af `eventfd` og `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` framkvæmd, `NetDriver` / `NetStdDriver` endursending til sameiginlegar vélar, og lestu-skilundbúnaðar búnaðarskipan (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` endursending og `StreamVecHost` `MSG_NOSIGNAL` víxla senda.
- `src/udp.rs`: `UdpDriver` endursending og `UdpBatchHost` pakk-fyrir-pakka afturfærslu.
- `src/uds.rs`: `UdsDriver` endursending; slóð og efri nafnrými kóðað af sameiginlegri vélinni.
- `src/fs.rs`: Hraunfræðileg `EpollFile` haldur, `FsBlockHost` tenging og `FsDriver` endursending; almennar aðgerðir veittar af `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, dreif-samanstæð lestrar/skrif, bilalás, tengsl og tímafrágreiningar.
- `src/fs_bulk.rs`: Senda hio_linux_sys batch skrásköpun og vottavissuleit til diskpól.
- `src/signal.rs`: `SignalDriver`, tengi hio_linux_sys ferla merkjalist.
- `src/watch.rs`: `WatchDriver` og `GenSlab` slóðartafla; skrá, ferla úttaka og hrá lýsara bíó.
- `src/mount.rs`: Fylgitalbla-hlustun `EpollMountWatch` og fylgislotslisti á `GenSlab`-grunni; hver fjölbið á sama hlustunarpunkti hefur eina skráða `hio_slab::wait::WaitSet`, afbókun fjarlægir aðeins eigin innskráningu, og atburðatjón vekur alla lifandi biðjendur.
- `src/proc.rs`: `ProcSpawnDriver`, tengi hio_linux_sys ferla frumun.
- `src/shm.rs`: `ShmDriver` og `EpollShm`.
- `src/splice.rs`: útfærsla `SendFileHost`, með hámarki 1 MiB fyrir eina köllun og einni `libc::sendfile`; `SendFileDriver` beinir til sameiginlegs grunnkóða `send_file_range`, en endurtilraunir og frestun eru í hio_reactor.
- `src/net_ext.rs`: `NetExtDriver` terva stilling og frumlegur haldur útflutningur.
- `src/uds_pass.rs`: Fjöl-lýsara senda, `MAX_PASS_FD` og sendimóttaka hjálpar frá sameiginlegri vélinni.
- `src/tty.rs`: Tölvuskrá rauður hamur og stærðar lestrar/skrif.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` og `epoll.rs` þrekka klárgátt, sleðitöflur og frelsaðar raðir; samstillingarprófanir staðsettar í rótamóttökunni `tests/`.
- Topólofía og klúkkur veittar af hio_linux_sys, þessi crate útflutir ekki aftur.

## Notkun og gögn

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Önnur thræð geta klónað EpollWake og kallað wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Grunnstjóri og vekja milli thræða

- `EpollPlatform` framkvæmir `Platform`: `probe_topo` skilar `LinuxTopo` frá hio_linux_sys, `new_driver` myndar `Rc<EpollDriver>` bundna við núverandi thræð og `EpollWake` sem er hægt að klóna milli thræða. `EpollDriver::new` er lokað og myntun fer alltaf gegnum þennan inngang.
- `EpollDriver` framkvæmir `IoDriver`: `flush_submit` (undbúnaðarskipun hefur enga skráðaröð, skilar fjölda merki senda frá þessum hring), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (skilar `epoll` lýsara) og `local_wake`.
- `EpollDriver::cfg()` skilar gildandi `DriverCfg`: áður en framleiðsla er framkvæmd eru tilsvarin gild, `SqPoll`, `IoPoll` og `napi` eru samræmd sem afbrotabíð, en fjölbið-áætlan netfletta og `setup_tier` eru haldin óbreytt; `register_aux_drain` skráir veika tilvísun sem hjálparfætur tómtækis; þegar `fs` er virkjað tilkynnar `fs_pool_started` diskasafn þessarar lykkju og `fs_pool` ræsir það.
- `EpollWake` framkvæmir `RemoteWake`, `wake` hægt að kalla á hvaða thræð. Haldurinn myndaður af `new_driver`, klón deila sama `eventfd`; kalla eftir hringlög verður engin áhrif.
- `hio_posix::aux::AuxDrain::drain` skilar fjölda auka frá þessum hring. `submit_wait` tæmir skráðir aðgildir einu sinni fyrir og eftir sömn, auka frá kjarna thræð þurfa ekki að bíða frekja.

### Topólofía og klúkkur

- hio_linux_sys `LinuxTopo` framkvæmir `Topology`, les leyfðar lógíska CPU og veitir `pin_current`, `pin_verify` kjarna binding.
- hio_linux_sys `LinuxClock` framkvæmir `Clock`, `now_ns` les efnis klukku; `mono_now_ns` skilar sömu klukku nanósekúndu tíma.
- `platform::IS_NATIVE` tilgreinur hvort núverandi byggja sé fyrir Linux vettvang.

### Tervar og bústrar

Kræfur `net` eiginleiki.

- `UnboundSock` hvelfur lýsara sem á ekki undir neina hring, framkvæmir `AsRawFd` og `AsFd`, getur séð netfjölskyldu og tegund með `domain`, `sock_type`, og flytt eftir gildi í markkjarna.
- `EpollSock` er tervur tekinn um af hringi, veitir `raw_fd`, `domain`, `sock_type` og `AsRawFd`. Tegundin getur ekki farið milli thræða; eftir lokun `raw_fd` skilar `-1`.
- `EpollBufPool` og `EpollManagedBuf` eru tegndaliasar fyrir `ManagedBufPool` og `ManagedBuf` í [hio_buf](https://docs.rs/hio_buf), deila sömu framkvæmd með öðrum bakendum.
- `EpollDriver` framkvæmir `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` og sjálfgefinn `sock_drop`; framkvæmir líka `NetStdDriver`, veitir `sock_from_std_tcp` og `sock_from_std_udp`.
- Nýir lýsarar stilltir alltaf á óspennandi og `FD_CLOEXEC`, og setta `SockCfg` stillingar sem netstæðis endurnýting, sendimóttakabústrar og `IPV6_V6ONLY`.

### TCP og skrársending

Kræfur `tcp` eiginleiki.

- `EpollDriver` framkvæmir `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- `tcp_connect_with` endar venjulega tengingu fyrst og sendur þá fyrsta pakkann; ósamstillt tenging notar skrifanleg undbúnaður sem merkimiða og `SO_ERROR` til að greina á milli árangurs og endursendingar.
- `tcp_recv_managed` tekur aðeins inn kjarnans skilað lestu undbúnað, leigir bústa úr af 3-bita sjálfstillt stærðskópa (K1/K2/K4/K16/K64, upphaflegur K4): fulla blokk stækkar stig, samfelld stutt lestur minnkar stig, `EAGAIN` heldur stigi. Hitastraumur kallar ekki lengur `FIONREAD` og þarf ekki lengur `MSG_PEEK` til að afturathuga gömul skil; `FIONREAD` haldið einungis sem `NetExtDriver::sock_fionread` almenngreind getur skilyrði.
- Vígur móttaka notar `readv`, vígur senda notar `sendmsg` með `MSG_NOSIGNAL`, 16 eða færri `iovec` á stakki, fleiri fært á hólfinn og takmarkað af `UIO_MAXIOV`. `tcp_send_zc` hefur enga núllfærslu slóð á `epoll`, sama og `tcp_send`.
- Þegar `fs` og `tcp` eru virkjuð samtímis, sendir `SendFileDriver::send_file_raw` skráarsviðið yfir í sameiginlega grunninn `send_file_range`; staðfesting, afturhald við óritanlega staði og villuflokkun fara öll fram í hio_reactor, en þessi crate framkvæmir aðeins eina `sendfile`. Ef lengdin er núll er `Ok(0)` skilað áður en skorun á sér stað, og `sendfile` túlkar það sem að senda til enda skráarinnar; lengdin er skorin samkvæmt því sviði sem `i64` getur táknað, og færi yfir mörk skráarinnar veldur aðeins villu þegar lengdin er meiri en núll.
- Þegar `ktls` er virkjað tilkynnar `AsKtlsFd`-útfærsla `EpollSock` skamma-úrslit `probe_kernel_tls` með `ktls_supported`, og `install_ktls` hafnar, í gegnum `install_ktls_stream`, handföngum sem ekki eru streymisbundin og setur sendi- og móttökulykla; getustafurinn `ktls` í `EpollDriver` jafngildir `all(tcp, ktls)` og er falskt ef ekki virkjað.

### UDP-útsending

Kræfur `udp` eiginleiki.

- `EpollDriver` útfærir `UdpDriver`: samstilltar stillingar `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; ó-samstillt sending og móttöka `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; ósperrandi flýtiumferðir `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Hámark fyrir eina lotu ræðst af getu lotunnar. Við sendingu og móttöku í lotum er fyrst reynt að klára alla lotuna með einni `recvmmsg` eða `sendmmsg`; ef kjarninn styður það ekki er farið yfir í að senda og taka við einum pakka í einu með `recvmsg` og `sendmsg`.
- `set_gro` stillir `UDP_GRO`; `gso_max_seg` prófar stuðning við `UDP_SEGMENT` með einni tilraunstillingu og skilar hámarki gagnahlepps eftir netfjölskyldu (65507 fyrir IPv4 og 65487 fyrir IPv6). Ef prófunin eða endurstillingin mistekst er 1 skilað; `udp_send_gso` sameinar skiptingu í eina `sendmsg` með `UDP_SEGMENT`, en fjöldi skipta takmarkast af getu skiptingarinnar.
- Marka net tengda tervs er sannvottað af móttaka sem var búnað við tekningu og `udp_connect`, batch senda kallar ekki `getpeername` batch fyrir batch; ósamræmi marknet skilað sem `EISCONN`.

### Unix-svæðisterver

Kræfur `uds` eiginleiki.

- `EpollDriver` framkvæmir `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`, styður skráslóðir og efri nafnrými sem byrjar á NUL.
- `uds_bind` við `EADDRINUSE` prófar fyrst slóð; aðeins uppfarnir hlutir sem eru enn tervaskrár og hafa hafnað tengingu verða eytt og endurprófað, virk hlustun og venjulegar skrár óbreyttar.

### Skráarágerðir

Kræfur `fs` eiginleiki.

- `EpollFile` veitir `raw_fd`, `AsRawFd` og `Debug`. Eftir lokun `raw_fd` skilar `-1`.
- `EpollDriver` framkvæmir `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, sjálfgefinn `file_drop`, og `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` styður `O_DIRECT` og bústafrjálsun ábending; staðsett lestur og skrif nota `pread` og `pwrite`, hreyfa ekki sameiginlegan skráarmarka; `file_sync` `SyncMode::Data` og `Barrier` fara með `fdatasync`, `Full` með `fsync`.
- `EpollDriver` framkvæmir `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` og `fs_set_time`.

### Merki

Kræfur `signal` eiginleiki.

- `EpollDriver` framkvæmir `SignalDriver`, `Cap::signal` er `POSIX_SUPPORTED` og veitir `signal_open`, `signal_next` og `signal_close`; merkja haldur er `hio_linux_sys::signal::LinuxSignal` og deilir sömum ferlamerkjalist og meðhöndli með `io_uring` bakenda.
- Vopnun stöðu búnað á stjórnunni, `signal_open` setur satt, `signal_close` og hringlög uppfærir eftir raunverulega stöðu; hringur án hlustunar sleppur merkja stöðu.

### Fjölvettvangsbyggsla

Ó-Linux markmiðum er crate ríkislíkami tomur, stjórnun, net, skrá og merkja tegundir til staðar ekki. Ytri vinnusvæði geta þannig lokið fjölvetta byggslu og athugun í macOS, Windows og öðrum umhverfum.

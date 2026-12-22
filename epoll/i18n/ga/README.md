# hio_epoll

Cúil-bhealach gáireachta Linux don rithsreabhadh hio. Tá lúb suime airde ar aon táscaire `epoll` amháin, ag soláthar cuimhneachaidh tras-sreáfán, tíopológachta agus uaireoraí, bainistíochta gáireachta soicéad, TCP, UDP, soicéid réaltaí Unix, oibríochtaí comhaid, gluais comharthaí agus seoladh `sendfile`.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) Is féidir an crate seo a úsáid go díreach, nó, i mód uathoibríoch, dul ar ais chuig an crate seo nuair nach dtacaíonn an chroí le `io_uring` (mar shampla, leagan faoi bhun 5.1) nó nuair a bhíonn srianta ar chumhachtaí an choinníle. Comhroinneann an dá leagan an tsraith chéanna cineálacha poiblí agus conartha tiomána [hio_trait](https://docs.rs/hio_trait); ní gá do na prótacail uachtair a bheith eolasach faoin gcúlra iarbhír.

Ní féidir le `epoll` comhaid ghnátha a thiomnú; seoltar gairmí a bhaineann le hata do shreáfán iascaíocht comhroinnte a thosaíonn ar dhíog, agus fágann torthaí críochnaithe le cuimhneachadh ar an lúb suime.

## Príomhghnéithe

- Lúb suime táscair amháin: cruthaíonn `epoll_create1` an lúb, agus tállann `epoll_pwait2` gáireachtaí le huimhreach mícheannaithe i mnaonúin (estoigh chroílaoch níos sine chuig `epoll_wait` le huimhir mhílaoibrithe in-ard), uiread is 128 suime amháin sa chuar, agus coinnítear 32 suíomh tar éh aisiompáirte fuara.
- Tríghríosú imeachta: nuair a ghlactar le socket, cláraítear suim léite `EPOLLIN | EPOLLET | EPOLLRDHUP` uair amháin; ní thuairiscíonn imeacht an taobh léite ach fíor-athruithe stádais. Feidhmíonn `EPOLLET` de réir an eintitis chláraithe, ní de réir bhit na n-imeachtaí; mar sin, bíonn suim scríbhneoireachta `EPOLLOUT` tríghríosaithe ag imeacht freisin: nuair a stopann an scríbhneoir den chéad uair, cuirtear isteach sa chlárú céanna agus fanann sé ann; ina dhiaidh sin, gach uair a bhuaileann scríbhneoireacht `EAGAIN`, tuairiscíonn an chroí imeacht nua inrochtana don scríbhneoireacht, agus ní ghintear `EPOLL_CTL_MOD` tuilleadh nuair a stopann an scríbhneoireacht i staid sheasta. Cláraítear patrúin na suime atá ar clárú ag an gcroí do gach socket, agus ní athraítear an clárú ach an chéad uair a chuirtear i bhfeidhm; mura n-éiríonn leis an athrú, scriostar na bitanna réidh stóráilte agus cuirtear an earráid faoi bhráid an chéad choinníú eile, gan é a mheas mar réidh riamh.
- Gátáil coinniu gáireachta taobh léite: nuair a bhíonn léamh níos giorra ná toilleadh an bhosca, cruthaítear go bhfuil an soicéad folamhaithe, agus scriostar `RD_READY` / `RD_ASSUMED` láithreach, an chéad fháil eile ina seasamh ar `epoll_pwait2`; nuair a líonn an léamh an fuinneog slán, coinnítear an suíomh coinnithe, ní dheimhneoidh an croí a chruithníonn imill an staid léite chéanna arís, agus fanann an suíomh coinnithe chun an chéad fháil eile a chur isteach go díreach sa chroí gan fanacht bhuan. Fanann toradh nialasbhearte (leath-dhúnadh an pháirtí eile) an suíomh coinnithe freisin, leanann léamhaí eile ag filleadh 0 go díreach. Sreabhann an doiciméad modúile an neamhshárú seo "folamhaigh go dtí `EAGAIN` nó coinneigh fuinneog shlán".
- Stóráil réidh agus deimhniú glúine: coinníonn an pacáiste láimhseála `Sock` ó [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) an inneall, agus tá `Rc<SockReady>` á choinneáil go díreach; léitear na bitanna stórála ar an gconair thé, gan tiománaí a iasacht ná tábla a chuardach. Déanann `SockReadyTable` deimhniú glúine `ReadyKey` do gach sliotán, ionas nach mbuailfidh imeachtaí déanacha ón gcroí sliotáin a scaoileadh nó a athúsáid.
- Scaradh earráide leath-dhúntha agus móta: taifeadtar `EPOLLRDHUP` mar `RD_EOF`, léiríonn sé ach go dhún an páirtí eile an taobh scríofa, ní chuaighníonn sé fáil scríobha; nuair a bhfuil `WouldBlock` ann, scriostar suíomhanna coinnithe agus `RD_ERR` móta, agus tuairteoidh an chéad `EPOLLERR` an earráid atá ann fós.
- Seoladh gan comhartha: bíonn `MSG_NOSIGNAL` ag gach cosán `send` go comhionann, fanann athshocrú an páirtí eile mar earráid, ní chruthaítear `SIGPIPE`.
- Aiscréam soicéad: nuair a bhíonn `DriverCfg.net_busy_poll_us` neamhnialasach, suiteáiltear `SO_BUSY_POLL` uair amháin ar soicéid inbháilte (seachas `sock_from_std_tcp` / `sock_from_std_udp`), agus suiteáiltear `SO_INCOMING_CPU` de réir an chroí ar a bhfuil an sreáfán gairmthe, chun go mbeidh an stacadán gréasáin fágaidh an tairbhreacht bog an soicéid ar an gcroí chéanna. Nuair nach dtacaíonn an croí nó nach nglacann sé le haon rogha, fanann an cosán loighreacha réamhshocraithe, agus fhanann an t-inbháil rathúil.
- Cuimhneachadh tras-sreáfán: déantar `EpollWake` as `eventfd` agus `AwakeFlag` comhroinnte. Fiaclann an lúb sprioc ar thabhairt, ní scríobhtar an t-athbhríochán ach nuair a bhfuil an lúb ar thine a chlaoladh; is gníomh nialas é cuimhneachadh tar éh dhúnadh an lúib.
- Cuar glan gan iompar: coinnítear staid shnáithithe comharthaí ar `EpollDriver`, nuair nach bhfuil aon éisteacht, léimtar an cuar iomlán gan iompar staid chomharthaí; seiceáiltear ceithre chosán moillithe scaoilte sreafaighne sula ndéantar aon iompar, agus ní dhéantar diúltú tagairtí lag ná iompar cosáin ar chuar folamh.
- Aicriú tábla suíomh giniúine: rialaíonn `GenSlab` ó [hio_slab](https://docs.rs/hio_slab) suíomhanna do chuardaigh chomhaid / cinnte / táscairí amhail agus do ghluais ceangaltábláin, sainaithníonn O(1) de réir innéirse agus giniúine, ní bhuaighfidh torthaí croí mallta suíomh saor nó aicrithe.
- Clárú maireachtála comhroinnte don éisteacht: comhroinneann éisteacht fillteáin an tiománaí féin tuairisceoir `inotify` amháin; cláraítear uair amháin é ar an úsáid chéanna, agus ina dhiaidh sin ní athchumthaítear ach suimeanna aonuaire. Ní chuirtear clárú an chroí le ná ní bhaintear é nuair a thagann an coinníú chun deiridh. Gach uair a choinníonn `LinuxDirWatch` seachtrach, cláraíonn sé a thuairisceoir féin i sliotán neamhspleách; nuair a dhúnfar é, scaoiltear é in éineacht leis an tuairisceoir, agus tá waker ar leith ag gach comhthráthacht. Iompraíonn an seicheamh moill-scaoilte úinéireacht an tuairisceora, mar sin ní scriosfar clárú nua a athúsáideann an uimhir chéanna de thaisme le linn dífhoinsithe déanach.
- Comhroinnte bunús: soláthraíonn [hio_posix](https://docs.rs/hio_posix) pool sreafáin chomhaid agus cúnamh soicéad, soláthraíonn [hio_linux_sys](https://docs.rs/hio_linux_sys) tíopológacht, uaireoir, innillín comharthaí, scanadh comhaid baibhe, sáthuithe cine, cuimhne chomhroinnte, gluais comhaid agus athscrúdú táscairí amhail, agus roinneann an dá chúl-bhealach Linux an t-ábhar céanna.
- Neamhshaothrú sa chroí: nuair a chuirtear `fs` agus `tcp` ar siúl ag an am céanna, cuirtear `SendFileHost` i bhfeidhm, a sheolann raon comhaid chuig socket sruthaithe trí `libc::sendfile`; tugtar an uasteorainn in aghaidh gach glaoch ag `TRANSFER_MAX` an gháin seo (1 MiB). Sula nglactar le gach bloc, seiceáiltear an bit inrochtana stórála do scríbhneoireacht; mura bhfuil sé réidh, fanann an próiseas ann. Nuair a bheidh an bufer seolta lán, leanfar an t-iompar sa chéad bhabhta eile nuair a bheidh an scríbhneoireacht réidh.
- Díscaoilteacht shioncronach: déanann `Drop` ar `EpollSock` an t-athrú sábháilte ar an sreáfán gairmthe: dí-chláraigh suidhimm, filleadh an suíomh, dún an táscaire agus cuimhnigh ceisteanna ina seasamh; roinneann `EpollFile` an táscaire trí `Rc<OwnedFd>`, coinníonn gach oibríocht atá ar siúl cóip, agus dúnann an coinneadair dheiridh. Baineann an t-íris uachtar na láimhse a dhúnadh trí `sock_drop` / `file_drop` réamhshocraithe go díreach, ní sheolann scaoileadh ceist ar bith.
- Codáin tréithe cothromcheart: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` — tá gáire ar gach ceann acu ar leith, na príomhphrúnaí oiriúnacha a chur isteach de réir riachtanais; is féidir spriocanna neamh-Linux a chompáil fós.

## Gátáil gnéithe

- Saintréithe folmha réamhshocraithe: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (agus `hio_posix/net`, `hio_reactor/net`, `hio_buf` á gcur ar siúl): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, staid réidh socket agus `NetDriver` / `NetStdDriver`
- `tcp` (agus `net`, `hio_posix/tcp`, `hio_reactor/tcp` á gcur ar siúl): cur i bhfeidhm `TcpDriver`, seoladh agus glacadh veicteora, agus pacáistí glactha bainistíochta a dháileann bloic de réir aicme méide in-oiriúnaithe
- `udp` (agus `net`, `hio_posix/udp`, `hio_reactor/udp` á gcur ar siúl): cur i bhfeidhm `UdpDriver`, seoladh agus glacadh in bhuaiceanna, seoladh agus glacadh ECN, agus seoladh roinnte
- `uds` (agus `net`, `hio_posix/uds`, `hio_reactor/uds` á gcur ar siúl): cur i bhfeidhm `UdsDriver`, socketanna pais agus spásanna ainmneacha abstrachta
- `fs` (agus `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` á gcur ar siúl): `EpollFile`, `FsDriver`, `FsExtDriver`, agus inneall [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) á chomhroinnt
- `ktls` (agus `hio_linux_sys/ktls` á chur ar siúl): nuair a chuirtear `tcp` ar siúl freisin, cuirtear `AsKtlsFd` i bhfeidhm ag `EpollSock`; tuairiscíonn `ktls_supported` torthaí an bhrathaidh, agus suiteálann `install_ktls` na heochracha seolta agus glactha trí `install_ktls_stream`
- `signal` (agus `hio_posix/signal`, `hio_linux_sys/signal` á gcur ar siúl): `SignalDriver`, agus is é `LinuxSignal` ó `hio_linux_sys` an láimhseála comhartha
- `shm` (agus `hio_linux_sys/shm` á chur ar siúl): `ShmDriver` agus `EpollShm`
- `proc` (agus `hio_linux_sys/proc` á chur ar siúl): `ProcSpawnDriver`, `proc_spawn` agus `proc_kill`
- `tty` (agus `hio_posix/tty` á chur ar siúl): `TtyDriver` agus `EpollRawGuard`
- `watch` (agus `hio_linux_sys/watch` á chur ar siúl): `WatchDriver`, éisteacht fillteáin, fanacht le haghaidh éalú próisis, fanacht le haghaidh tuairisceoirí bunaidh, agus éisteacht ar thábla naisc `EpollMountWatch`

Nuair a chuirtear `fs` agus `tcp` ar siúl ag an am céanna, cuirtear `SendFileHost` agus `SendFileDriver` i bhfeidhm go breise ag `EpollDriver`.

## Cora comhaid

- `src/lib.rs`: eagrú modúil, gátáil gnéithe agus easchur poiblí fréamh an chrate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, lúib sheiceáin `epoll`, staid réidhtheachta chomhroinnte `ReactorInner`, dréanú cuidiúil agus cúipean moillithe `hio_slab::DeferQueue` (athruithe suime scríbhne, dílith sogsanna/muintín).
- `src/wake.rs`: `EpollWake` déanta as `eventfd` agus `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, socráíocht `ReactorHost`, seoladh `NetDriver` / `NetStdDriver` chuig an innillín chomhroinnte, agus gátáil coinniu gáireachta taobh léite (`note_stream_read`).
- `src/tcp.rs`: seoladh `TcpDriver` agus seoladh scaipthe `MSG_NOSIGNAL` ag `StreamVecHost`.
- `src/udp.rs`: seoladh `UdpDriver` agus estoigh cainéal ar cainéal ag `UdpBatchHost`.
- `src/uds.rs`: seoladh `UdsDriver`; codlaíonn an innillín chomhroinnte cosáin agus spás ainm astraighte.
- `src/fs.rs`: láimhse `EpollFile` neamhshoiléir, ceangal `FsBlockHost` agus seoladh `FsDriver`; soláthraíonn `hio_fsblock::op` oibríochtaí ginearálta.
- `src/fs_ext.rs`: `FsExtDriver`, léamh/scríobh scaipthe, glasáil sláinte, naisc agus stampaí ama.
- `src/fs_bulk.rs`: seoltar scanadh comhaid baibhe agus eolas toire ó hio_linux_sys don phool aice chun oibriú.
- `src/signal.rs`: `SignalDriver`, ceangailte le clárlann comharthaí cine ó hio_linux_sys.
- `src/watch.rs`: `WatchDriver` agus tábla suíomh tugán bunaithe ar `GenSlab`; gluais comhaid, fanacht críochnú cine agus fanacht táscairí amhail.
- I `src/mount.rs`, éisteann an clár feistithe le `EpollMountWatch` agus le clár sliotán feistithe bunaithe ar `GenSlab`; ar an éisteacht chéanna, tá an clárú `hio_slab::wait::WaitSet` amháin ag gach fanacht ilchainéal, ní dhéanann an cealú ach é féin a bhaint, agus nuair a thagann eachtra, dúisítear na fanachtaí beo go léir.
- `src/proc.rs`: `ProcSpawnDriver`, ceangailte le socráíocht sáthuithe cine ó hio_linux_sys.
- `src/shm.rs`: `ShmDriver` agus `EpollShm`.
- `src/splice.rs`: cur i bhfeidhm `SendFileHost`, le huasteorainn 1 MiB in aghaidh gach glaoch agus `libc::sendfile` amháin; aiseolasann `SendFileDriver` chuig `send_file_range` coiteann an fhráma; déantar athdhéanamh agus cúiteamh i `hio_reactor`.
- `src/net_ext.rs`: oiriúnú soicéad agus easchur láimhse úile ó `NetExtDriver`.
- `src/uds_pass.rs`: aistriú il-táscairí, `MAX_PASS_FD` agus cúnamh seolta/faolta ón innillín chomhroinnte.
- `src/tty.rs`: mód amhail teirminéil agus léamh/scríobh méide.
- `tests/unit/`: cuimsíonn `net.rs`, `mount.rs`, `watch.rs` agus `epoll.rs` gáireachtáil réidhtheachta, tábla suímh agus cúipean moillithe; atá tástálacha comhcheangail ina n-áit fhréamh `tests/`.
- Soláthraíonn hio_linux_sys tíopológacht agus uaireoir; ní dhéanann an crate seo a leath-phriúil arís.

## Úsáid agus comhéagsa

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Is féidir le sreáfán eile EpollWake a chópáil agus wake a ghráim.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Tiomóir bunúsach agus cuimhneachadh tras-sreáfán

- Socraíonn `EpollPlatform` `Platform`: a thabhairt ar ais `LinuxTopo` ó hio_linux_sys le `probe_topo`, a chruthú `Rc<EpollDriver>` ceangailte leis an sreáfán reatha agus `EpollWake` a bhfuil féidir a chópáil tras-sreáfán le `new_driver`. Is príobháil `EpollDriver::new`; is é an t-ionadún amháin é seo.
- Socraíonn `EpollDriver` `IoDriver`: `flush_submit` (níl aon chosán seolta ag an mhúnla gáireachta, a thabhairt ar ais líon seoltaí comharthaí a glacaidh an cuar seo), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (a thabhairt ar ais táscaire `epoll`) agus `local_wake`.
- Aiseolaíonn `EpollDriver::cfg()` an `DriverCfg` atá i bhfeidhm: sula dtógtar, seiceáiltear na paraiméadair; caighdeánaithear `SqPoll`, `IoPoll` agus `napi` mar fhanacht bhrisc; coinnítear buiséad pollaithe bhrúiteach do shocéid agus `setup_tier` gan athrú; cláraíonn `register_aux_drain` crocach díthomhais cúntaíocht le tagairt lag; nuair a bhfuil `fs` curtha ar siúl, tuairiscíonn `fs_pool_started` agus cuireann `fs_pool` ar siúl foireann diosca an timthrialla seo go leithiúil.
- Socraíonn `EpollWake` `RemoteWake`, is féidir `wake` a ghráim ar aon sreáfán. Cruthaítear an láimhse ag `new_driver`, coinníonn cóipeanna an chéanna `eventfd`; tar éh dhúnadh an lúib, éiríonn gairm ina ghníomh nialas.
- A thabhairt ar ais líon eón a obraíodh sa chuar seo ó `hio_posix::aux::AuxDrain::drain`. Déanann `submit_wait` folamhú ceann amháin de fhoinsí cláraithe sula mbeidh sé ina chlaol agus tar éh fhillte, gan gá le heón a chuirtear isteach ag an sreáfán lárnach feithim ar uaireoir.

### Tíopológacht agus uaireoir

- Socraíonn `LinuxTopo` ó hio_linux_sys `Topology`, a léann CPU lógacha ceadaithe agus a chuireann `pin_current`, `pin_verify` ar fáil.
- Socraíonn `LinuxClock` ó hio_linux_sys `Clock`, a léann an t-uaireoir aon-ghníomhach le `now_ns`; a thabhairt ar ais an t-ainmhnán naonúin den uaireoir céanna le `mono_now_ns`.
- A léiriú ag `platform::IS_NATIVE` an bhfuil an tógtha reatha dírithe ar ghníomhaíocht Linux.

### Soicéid agus boscaí

Ní mór an gné `net` a bheith ar oscailt.

- Cuibheánnaíonn `UnboundSock` táscaire nach bhfuil ghlacaithe ag lúb fhéin, socraíonn `AsRawFd` agus `AsFd`, féidir `domain` agus `sock_type` a úsáid chun an t-íris phrótacáil agus an cineál a fheiceáil, agus a aistriú go luach chuig an gcroí sprioc.
- Is soicéad atá inbháilte ag lúb é `EpollSock`, a chuireann `raw_fd`, `domain`, `sock_type` agus `AsRawFd` ar fáil. Ní féidir an cineál seo a aistriú tras-sreáfán; tar éh dhúnadh, a thabhairt ar ais `-1` ó `raw_fd`.
- Is eilíseacha cineálacha iad `EpollBufPool` agus `EpollManagedBuf` do `ManagedBufPool` agus `ManagedBuf` i [hio_buf](https://docs.rs/hio_buf), ag roinnt an socráíochta chéanna le cúil-bhealaigh eile.
- Socraíonn `EpollDriver` `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` agus `sock_drop` réamhshocraithe; socraíonn sé `NetStdDriver` freisin, a chuireann `sock_from_std_tcp` agus `sock_from_std_udp` ar fáil.
- Sainítear gach táscaire nua mar neamhbhlocáilte agus `FD_CLOEXEC`, agus cuirtear roghanna mar athúsáid seolta, boscaí seolta/faolta agus `IPV6_V6ONLY` i bhfeidhm de réir `SockCfg`.

### TCP agus seoladh comhaid

Ní mór an gné `tcp` a bheith ar oscailt.

- Socraíonn `EpollDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` agus `tcp_shutdown`.
- Déanann `tcp_connect_with` an ceangal coitianta ar dtús agus ansin an chéad phacáiste a sheoladh; úsáideann an t-athchumhaisteacht gáireacht scríobhach mar chomhartha, agus a dhéanamh `SO_ERROR` chun rath agus díbhaint a scaradh.
- Glacann `tcp_recv_managed` ach gáireacht léite a chuireann an croí ar fáil, agus a dhéanamh cluaise meáchain uathoibríoch aontae (K1/K2/K4/K16/K64, tosaigh K4) do gach soicéad: nuair a bhíonn bloic lán á léamh, ardú céim; tar éh léamh gairid leanúnach, túsú céim; fanann `EAGAIN` ar an gcéanna céim. Ní ghearrann an cosán teann `FIONREAD` arís, agus ní gá `MSG_PEEK` chun imill chosanta a dheimhniú; fanann `FIONREAD` ach mar aghaidheamh tacaíochta poiblí `NetExtDriver::sock_fionread`.
- Úsáideann fáil veicteareach `readv`, seoladh veicteareach `sendmsg` le `MSG_NOSIGNAL`, níos lú ná 16 `iovec` ar an stac, os cionn sin ar an bpoill agus srianta le `UIO_MAXIOV`. Níl cosán gáireachta tríd an gcroí ag `tcp_send_zc` ar `epoll`, agus tá sé mar an gcéanna le `tcp_send`.
- Nuair a chuirtear `fs` agus `tcp` ar siúl ag an am céanna, cuirtear an raon comhaid isteach sa chraiceann comhroinnte `send_file_range` ag `SendFileDriver::send_file_raw`; déantar an fíorú, an t-athluascadh bithe scríofa agus an catagóiriú earráidí go léir in hio_reactor, agus ní dhéanann an crate seo ach `sendfile` amháin. Nuair atá an fad nialasach, seoltar `Ok(0)` ar ais sula nglactar leis; léiríonn `sendfile` é sin mar sheoladh go deireadh an chomhaid. Gearrtar an fad de réir an raoin is féidir a léiriú le `i64`, agus ní thugtar earráid as aiscinn as teorainneacha an t-aiscinn ach amháin nuair atá an fad níos mó ná nialas.
- Tar éis `ktls` a chur ar siúl, tuairiscíonn cur chuige `AsKtlsFd` de `EpollSock` toradh cósáin `probe_kernel_tls` trí `ktls_supported`; diailíonn `install_ktls`, trí `install_ktls_stream`, láimhseálaithe nach sruthanna iad, ansin suiteálann sé eochracha seolta is glactha; is ionann bit cumrach `ktls` de `EpollDriver` agus `all(tcp, ktls)`; mura bhfuil sé curtha ar siúl, is bréag é.

### Seoladh UDP

Ní mór an gné `udp` a bheith ar oscailt.

- Rinneann `EpollDriver` `UdpDriver`: cumraíocht shionchrónach `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; gluaiseacht asionchrónach `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; bealaí tapa neamhbloic `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Sainítear uasteorainn na sraithe de réir acmhainneachta na sraithe. Ina chás seolta/glactha sraithe, baintear úsáid ar dtús as `recvmmsg` nó `sendmmsg` amháin chun an tsraith iomlán a chríochtú; má tá an croí gan a chur i bhfeidhm, téitear ar ais chuig `recvmsg` agus `sendmsg` do gach pacáiste.
- Socraíonn `set_gro` `UDP_GRO`; úsáideann `gso_max_seg` suimeáil triail amháin chun tacaíocht `UDP_SEGMENT` a thástáil, agus seolann sé uasteorainn an luchtaithe de réir teaghlaigh seolta (65507 do IPv4 agus 65487 do IPv6); má theipeann ar an dtástáil nó ar an athshocrú, seoltar 1 ar ais. Comhcheanglaíonn `udp_send_gso` na codanna in `sendmsg` amháin le `UDP_SEGMENT`; tá líon na gcodanna srianta de réir acmhainneachta an rannaithe.
- Déanann an seoladach a chaidhmítear ar an soicéad ceangailte an páirtí a sheiceáil a choinníonn an t-inbháil agus `udp_connect`, ní ghlaann seoladh baibhe `getpeername` baibh ar baibh; nuair nach maiteann an seoladach, díbháin `EISCONN` fós.

### Soicéid réaltaí Unix

Ní mór an gné `uds` a bheith ar oscailt.

- Socraíonn `EpollDriver` `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` agus `uds_shutdown`, a thacaíonn cosáin chóimheáin chomhaid agus ainmneacha astraighte a bhfuil an chéad bhiait NUL.
- Nuair a bhuaileann `uds_bind` `EADDRINUSE`, déanann sé an cosán a thaifead sula dtosaíonn; ní scriostar ach iontrálaí seandála a bhfuil fós comhad soicéid agus a dhiúltaithe an ceangal, agus fanann éisteoirí gníomhacha agus comhaid ghinearálta mar atá siad.

### Oibríochtaí comhaid

Ní mór an gné `fs` a bheith ar oscailt.

- A chuireann `EpollFile` ar fáil `raw_fd`, `AsRawFd` agus `Debug`. Tar éh dhúnadh, a thabhairt ar ais `-1` ó `raw_fd`.
- Socraíonn `EpollDriver` `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` réamhshocraithe, agus `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Tacaíonn `file_open` le `O_DIRECT` agus leasadh cacháil a dhúnadh; úsáideann léamh/scríobh suímh `pread` agus `pwrite`, gan an cuirteoir comhaid chomhroinnte a shuath; tá `SyncMode::Data` agus `Barrier` ag `file_sync` a n-athrú chuig `fdatasync`, agus `Full` chuig `fsync`.
- Socraíonn `EpollDriver` `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` agus `fs_set_time`.

### Comharthaí

Ní mór an gné `signal` a bheith ar oscailt.

- Socraíonn `EpollDriver` `SignalDriver`, is é `POSIX_SUPPORTED` `Cap::signal`, agus a chuireann `signal_open`, `signal_next` agus `signal_close` ar fáil; is é láimhse comhartha ná `hio_linux_sys::signal::LinuxSignal`, ag roinnt an chlárlainne comharthaí cine agus an t-éifeachtóir céanna le cúil-bhealach `io_uring`.
- Coinnítear an t-staid shnáithithe ar an dtiomóir, déanann `signal_open` é fíor, déanann `signal_close` agus dúnadh an lúib é a nuashéanú de réir an staid fíor; ní dhéanann cuar gan aon éisteacht iompar staid chomharthaí.

### Tógtha tras-phlánaíochta

Ar spriocanna neamh-Linux, tá an chorp crate folamh, ní bhíonn tiomóirí, gréasáin, comhaid ná cineálacha comharthaí ann. Dá bhrí sin, is féidir leis an t-iarnáil uachtar comhlódú agus seiceáil trasphlánaíochta a dhéanamh i ngníomhaíochtaí mar macOS, Windows, etc.

# hio_linux

Cúl-bhealach Linux don réamhrith hio, a sholáthraíonn ciorcal tionscnacha comhlánaithe `io_uring` agus ciorcal tionscnacha réidh `epoll`, agus a chuireann ar fáil don chlár aon-chruacha: tásáil toipeolaíochta, tógáil tras-hreath, suíomh comhaid shéinge, TCP, TLS croíleata, próiseáil bheartaíochta agus cuimsiú gearrthe UDP, sioscaigh réimimh Unix, agus bunphrionsail asioncronacha comhaid.

Roghnaíonn foilseachán amháin an cúl-bhealach go huathoibríoch de réir timpeallachta rith: téann croíleata nua ar `io_uring`, agus téann croíleata seana nó comhchur srianta ar ais chuig `epoll`. Roinneann an dá chiorcal an dáimh chéanna cineálacha poiblí, agus is comhdaithreach cúl-bhalaigh ag am compháirthe iad `LinuxDriver` agus gach lámhshlabhra, mar sin ní gá don sraith comhaid an cur i bhfeidhm fíor a aithint.

Coinníonn iarrataí croíleata comhlánaithe na buafair agus stádas an tsonraigh go dtí go nfilltear iad ar ais, agus níl aon chlach ar an gcórais ghnátha ceangailte le cláire ar bith. Cuirtear sampla an chliain, na suíomhanna ar siúl, agus an pool buafair ar chruach oibre amháin ag `hio_linux`, agus roinnear lámhshlabhra tógála `LinuxWake` tras-hreath amháin; tugtar tairbhe don mhrat comhairim chandamach comhroinnte ar dtús, agus is féidir le cruach oibre sa chéim chéanna tionscnacha comhlánaithe a sheoladh go díreach tríd an gcláire mianach.

## Príomhghnéithe

- Oiriúnú uathoibríoch don dá chúl-bhealach: aithníonn `LinuxBackend` an mód uathoibríoch, `io_uring` fhorzaithe, agus `epoll` fhorzaithe; sa mhód uathoibríoch, stóráiltear tairseach na tásála i gcaibhniúin trí-ghléisiúil ar leibhéal an phróisis (annam, in úsáid, neamh-in úsáid). Nuair atá sé in-annam, déantar tairseach ar `io_uring_disabled` ar dtús ansin cláire fíor a thógáil; má thagann sé de ghaí, sonraítear mar in úsáid, má dhíochloítear, sonraítear mar neamh-in úsáid; nuair atá sé in úsáid, tógtar an chláire díreach, agus má dhéantar é a dhíchumasú rithimh, athraítear go neamh-in úsáid; nuair atá sé neamh-in úsáid, téar go díreach chuig `epoll`. Ní dhíolaineacht ghearr-áras ach amháin a bhaineann le casadh, ní athraíonn sí an chaibhniún.
- Casadh ar theip: nuair a fhilleann `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` nó `EINVAL`, sonraítear é mar neamh-in úsáid go buan agus déantar aistriú chuig `epoll`; ní dhéantar tásáil ar chórais ina bhfuil `io_uring_disabled=2`. Tugtar earráidí eile, seachas díolaineacht ghearr-áras, aníos mar atá siad gan caibhniú.
- Earráid láithreach tras-chúl-bhealach: má chuirtear siocsach nó comhad ó chlár `epoll` faoi láimh do chrithe `io_uring`, gheofar `InvalidInput`, agus ní léimhtar ar an ndescrioptóir nach bhfuil ceangailte leis an gclár sin.
- Comhéadan eithne gan fhilleadh: mapáiltear míreanna submission queue, míreanna completion queue agus ceanntáisc fáinne roinnte beart ar bheart de réir ABI na heithne, agus deimhnítear le dearbhuithe méide agus fritháirimh ag am tiomsúcháin iad, gan dul trí leabharlann fhillte thríú páirtí.
- Comhchainteanna gnéithe céimseanacha: filltear ar bhratacha `EINVAL` le linn túsú fáinne de réir a mhéid a thacaíonn an eithne leo; iarrtar cuardach cóid oibríochta agus clárú tuairisceoirí fáinne a chumasú chomh mór agus is féidir, agus filltear ar chonair ghinearálta nuair nach mbíonn siad ar fáil.
- Múscailt hibrideach thraschroí: coinníonn `LinuxWake` comhartha dúisithe, `eventfd` agus tuairisceoir an fháinne sprice; ní spreagtar aon ghlao córais nuair nach bhfuil an eithne sprice ina codladh; idir eithní oibre téitear ar dtús trí sheachadadh náid-láimhseálaí le `IORING_OP_MSG_RING`, agus filleann gnáthshnáithe ar `eventfd`.
- Cealú neamhshioncronach agus aisghabháil dílleachtaí: nuair a chaitear an staid idir lámha de `OpFuture`, aistrítear úinéireacht maoláin chuig comhthéacs an tsliotáin agus scuatar cealú neamhshioncronach; tar éis filleadh moillithe ón eithne, scaoiltear an maolán, bloc a fuarthas ar iasacht ón bhfáinne mhaolán nó tuairisceoir nua-glactha.
- Feithimh aonseachbhailíochta: téann pollú deighilte agus seachbhailíochtaí sealadacha isteach sa ghnéas tríd an `submit_and_wait(1, ...)` céanna, ní págann an turas feithimh glaoch córas eile ar son seachbhailíochta.
- Athúsáid bhuaile sealadach: roinneann oscailtí bealaí gairid agus díscriogáil-ghabháil bheag an `ScratchPool` laistigh den tiomóir; athúsáitear buaile bealaí agus táblaí `iovec` de réir thuras, agus déanann an athbhreithniú saor a mhúnlaíocht de réir na gceartanna coimeáda.
- Aonlorgáil slóite: úsáideann tachairtí déanta aon `get_checked_mut` chun gléas a fhíordhéanamh agus slot a fháil ag an am céanna; scaoiltear déantaí slánaithe nó trécha go díreach, gan an tábla a chuardach arís.
- Díchomhaireamh comhshamhaithe: roinneann `LinuxFile` agus `LinuxSock` aon `Rc<OwnedFd>` aonghnéasach, coinníonn gach oibríocht sa sruth a clón; scríobhann `Drop` trí `file_drop` / `sock_drop` réamhshocaithe go sábháilte sa hennéad glaoigh, gan tasc a chur i gceann.
- Athbhreithniú saor coinníollach: déantar `has_dirty_reclaim` fíor amháin nuair atá leathanach athbhreithnitheach ag an slab, nuair atá rábaí athbhreithnithe arna clárú, nó nuair a sháraíonn an buaile staitseach na gceartanna coimeáda; mar sin is féidir leis an imlhá saor blocáil go héigeanta gan cuairt.
- Gearraigh saintréithe aonortha: `uring`, `poll`, agus `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` — gach ceann acu faoi smacht compháirtheonacha neamhspleácha; ar spriocphointí neamh-Linux, comhpháirtear é mar chlaonleabhar folamh, a chinneann go bhféadfaidh an spás oibre uachtarach seiceáil tras-phlataform a dhéanamh.
- Sonraíocht chrua-earraí agus timpeallachta: léann sonraíocht topolaíochta roinnte `cpu_capacity` gach CPU a cheadaítear le linn aon chuardaigh amháin; tugann an grianghraf go díreach an rangú deiridh Perf/Eff (liosta `/sys/devices/cpu_atom/cpus` agus foircneacha `cpu_capacity`; má níl aon fhaisnéis ann, meastar gur Perf é); leanann modúl `tune` shlabhra sinsearach `cpu.max` cgroup v2 an phróisis seo (nó `cpu.cfs_quota_us` faoi mhóint `cpu,cpuacct` v1) chun cead CPU a chinneadh, agus déanann sé modh ísealchumhachta a chinneadh ó leibhéil ardáin ACPI nó ó staid na ceallraí; comhdhéanann an tógálaí rith ag `hio` `ProfileEnv`, agus ní iompraíonn sé ach méid bunleathanaigh agus réamhshocruithe; ríomhtar cead, modh ísealchumhachta agus grianghraf topolaíochta agus `HardwareProfile` á thiomáint. Tugann `probe_eff_cpu_li` liosta na gcroíthe éifeachtúlachta fuinnimh le linn an tsontais amháin; cuireann `confine_eff_cpu` na hoibrithe blocáilte faoi leis an gcruinniú sin; socraíonn `bind_local_numa` `MPOL_PREFERRED` ar nóid NUMA an chroí chéanna a cheadaítear; úsáideann gluaisc a bhfuil an topolaíocht acu cheana féin `bind_local_numa_node` chun an nóid a shonrú go díreach; má ní thacaíonn an chroíleagan leis, má níl leor ceadanna ann, nó má tá an nóid as raon, filltear `false` seachas teip.
- Bunphrionsail Linux comhroinnte: toipeolaíocht, cloig, innlín comhartha, scanadh comhthaigh bheartaíochta, cruthú próiseas, cuimhne chomhroinnte, faire comhaid, agus TLS croíleata — á gcur san áireamh go lúchramhach ag [hio_linux_sys](https://docs.rs/hio_linux_sys); ní dhéanann an crate seo ach ceangal comhaontais agus ath-asgabháil.

## Geataí Gnéithe

- Gnéithe réamhshocraithe (`uring`, `poll`): is féidir an dá chúlra a roghnú
- `uring` (agus `hio_uring` á ghníomhachtú freisin): cearcall chomhlíonta `io_uring` agus tairisigh oibríochtaí fáinne bunúsacha `hio_uring`
- `poll` (agus `hio_epoll` á ghníomhachtú freisin): cearcall réidhe `epoll`
- `net` (agus `hio_posix/net` agus an dá chúlra `net` á ngníomhachtú freisin): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` a roinneann an dá chúlra; tábla sliotán comhaid seasta `io_uring`
- `tcp` (agus `net`, `hio_posix/tcp` agus an dá chúlra `tcp` á ngníomhachtú freisin): `TcpDriver`; bainistiú fáinne buafairí `io_uring` le haghaidh glacadh pacáistí (lena n-áirítear athchur `ENOBUFS`) agus `SEND_ZC`; glacadh agus seoladh tiománta réidhe `epoll`
- `ktls` (agus `hio_linux_sys/ktls` á ghníomhachtú freisin): suiteáil eochracha `SOL_TLS` / `TCP_ULP`; nuair a ghníomhachtaítear `tcp` freisin, léiríonn `LinuxSock` `AsKtlsFd`; tar éis an ghné seo a ghníomhachtú, tuairiscíonn `ktls_supported` torthaí an tsontais, agus suiteálann `install_ktls` eochracha glactha agus seolta trí `install_ktls_stream`
- `udp` (agus `net`, `hio_posix/udp` agus an dá chúlra `udp` á ngníomhachtú freisin): `UdpDriver`, glacadh agus seoladh mórthoimhseacháin, `set_ttl` / `dont_frag_ok` agus bealach tapa neamhbhlocálaithe do phoist; roinnt agus comhtháthú GSO/GRO ag `io_uring` freisin
- `uds` (agus `net`, `hio_posix/uds` agus an dá chúlra `uds` á ngníomhachtú freisin): cur i bhfeidhm `UdsDriver`, conairí `AF_UNIX` agus nascadh, glacadh agus seoladh asioncasach do shocéid abstrachtacha
- `fs` (agus `hio_posix/fs`, `hio_linux_sys/fs` agus an dá chúlra `fs` á ngníomhachtú freisin): `LinuxFile`, léamh agus scríobh pointithe `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, réamhshocrú agus bainistiú filíochta
- `signal` (agus `hio_posix/signal`, `hio_linux_sys/signal` agus an dá chúlra `signal` á ngníomhachtú freisin): `SignalDriver`, `LinuxSignal`; próiseálaithe `sigaction` agus sliotáin tuairiscithe spreagtha a roinneann an dá chúlra
- `shm` (agus `hio_linux_sys/shm` agus an dá chúlra `shm` á ngníomhachtú freisin): `ShmDriver` agus `LinuxShm`
- `proc` (agus `hio_linux_sys/proc` agus an dá chúlra `proc` á ngníomhachtú freisin): `ProcSpawnDriver`, `proc_spawn` agus `proc_kill`
- `tty` (agus `hio_posix/tty` agus an dá chúlra `tty` á ngníomhachtú freisin): `TtyDriver` agus `PosixRawGuard`
- `watch` (agus `hio_linux_sys/watch` agus an dá chúlra `watch` á ngníomhachtú freisin): `WatchDriver`, faireachas filíochta, fanacht le haghaidh éalú próisis, fanacht le haghaidh tuairiscithe bunúsacha agus `LinuxMountWatch` / `LinuxMountWatchHandle`

Teastaíonn `uring` nó `poll` ar a laghad, nó teipeann compháiriú ar sprioc Linux. Nuair a bhíonn `fs` agus `tcp` oscailte in éineacht, cuireann `LinuxDriver` `SendFileDriver` i bhfeidhm ina theannta sin: `splice` trí phool piobaí do `io_uring`, `sendfile` do `epoll`.

## Leagan Amach na gComhad

Ní choinníonn an crate seo ach roghnú cúl-bhalaigh agus sraith lámhshlabhairt inistriontaí; tá cur i bhfeidhm na dá chiorcal tionscnacha i gcrate cúl-bhalaigh gach ceann acu.

- `src/lib.rs`: eagrú modúl, geataíocht ghnéithe agus onnmhairí poiblí fhréamh an chráta.
- `src/tune.rs`: Cineálacha P/E croíleata agus liosta croíleataí fuinnimh, cotaí cgroup CPU, stádas ísealfuinnimh agus tásáil ceangail áitiúil NUMA.
- `src/select/mod.rs`: roghnú `LinuxBackend`, sonraíocht aon-uaire, conarthaí seolta `LinuxDriver` / `LinuxWake` / `LinuxPlatform` agus eilímintí láimhseála éagsúla; gineann macróna ráiteachais cosúil le `forward!`, `forward_pair!`, `forward_async_triple!` cur i bhfeidhm seolta de réir an t-athraitheora.
- `src/select/cache.rs`: taisce trí-staide ar leibhéal próisis maidir le hearnáil `io_uring` (anaithnid, ar fáil, ar éigean ar fáil); roinneann gach croí oibre an toradh céanna ón tsontas amháin.
- `src/select/fut.rs`: seolann future go díreach de réir an chúlra, gan corrlach cothromaithe a chur isteach, rud a chuireann deireadh le cuardach breise agus le meaisín-staid dhúblach.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` a roinneann an dá chúlra, chomh maith le suiteáil eochair `AsKtlsFd` de `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: aistriú comhaontais gach tiomána de réir an chúl-bhalaigh reatha chuig `io_uring` nó `epoll`.
- Is féidir topolaíocht, clog, inneall comharthaí, scanadh comhadairbhí slabhra, díorthú próisis, cuimhne chomhroinnte, monatóireacht comhad agus TLS an chroíleacain a chur chun feidhme le hio_linux_sys; ní dhíorthaíonn bun an crate ach `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` agus comhéadan kTLS.
- Tá an cur i bhfeidhm comhlánaithe `io_uring` (ABI croíleata, cláire, cealaí, tógáil, sioscaigh, buaiclár buafair agus bunphrionsail chomhaid) suite ag [hio_uring](https://docs.rs/hio_uring).
- Tá an cur i bhfeidhm réidh `epoll` suite ag [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: taispeántas ar mhúscailt thras-snáithe, ar oibríocht neamhní neamhshioncronach agus ar fhilleadh maoláin faoi theorainn ama.

## Úsáid agus Comhéadan

Freagraíonn an sampla iomlán inseolta seo a leanas do `examples/wake_cancel.rs`:

```rust
//! Tógáil mhuilíneach, oibríocht nialas asioncronach, agus filleadh buafair ama-srianta ar chlár tionscnacha Linux aonair.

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

  /// Lúib io_uring.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Taispeántas rith.
  pub fn run() -> io::Result<()> {
    // Níl oibríocht nialas bhunaidh agus suíomh ama-srianta ann ach ar chúl-bhealach comhlánaithe.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Ní choinníonn clach an chórais ghnátha aon chlár, mar sin is féidir léi an t-íomarca tionscnacha a ardú amháin.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Cuirtear an oibríocht nialas asioncronach ar an gciorcal céanna.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Coinníonn an t-ama-srianta an bhufair beo, agus filleann sí ar a shon ar an dtaobh sin nuair a éiríonn sí isteach.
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

### Roghnú cúl-bhalaigh

- Déanann `LinuxBackend::Auto` tásáil uathoibríoch mar réamhshocrú: tugtar tairbhe don athéagar comhcháith `HIO_LINUX_BACKEND` ar dtús, ansin léitear `/proc/sys/kernel/io_uring_disabled`, agus deiridh sé le tásáil fíor `io_uring_setup` amháin; úsáideann an cláire a thógtar rathach go díreach, gan cláire tásála a bhunaíonn.
- Glacann `HIO_LINUX_BACKEND` le `auto`, `uring`, `io_uring`, `epoll`, agus `poll`; filleadh `InvalidInput` do luachanna eile.
- Is féidir le `LinuxDriver::with_backend` cúl-bhealach a fhoriú go soiléir; filleadh `Unsupported` nuair a iarrtar cúl-bhealach nach bhfuil comhpháirteáilte.
- Fillid `LinuxDriver::backend` an t`IoUring` nó an t`Epoll` a úsáidtear i ndáirí.
- Is ionann `LinuxPlatform::new_driver` agus `LinuxDriver::new`, ag baint úsáide as an mód uathoibríoch.

### Tiománaí Bunúsach agus Múscailt Thraschroí

- Cuireann `LinuxPlatform` `Platform` i bhfeidhm, agus trí `new_driver` cruthaíonn sé `Rc<LinuxDriver>` atá ceangailte leis an snáithe reatha agus `LinuxWake` is féidir a aistriú thar shnáithe.
- Cuireann `LinuxDriver` feidhmiú ar `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), agus soláthraíonn sé `cfg`, `live_slot_cnt`, `as_uring` agus `as_epoll`. Baineann na modhanna críochnaithe agus na modhanna breathnóireachta ciorcail (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) leis an gciorcal sonrach; tar éis `UringDriver` a fháil trí `as_uring()`, is féidir iad a ghairm.
- Cuireann `LinuxWake` `RemoteWake` i bhfeidhm, `wake` ar fáil do chlachaí gnáth, agus tugann `wake_from_core` foráil ar sheoladh díreach tríd an gcláire mianach nuair a bhíonn an gairithe ag coinníoll an chrithe agus an dá thaobh `io_uring`; ar an gcúis eile, téann sé ar ais chuig `eventfd`.

### Braiteolaíocht Tóipeolaíochta agus Clog

- Cuireann `LinuxTopo` `Topology` i bhfeidhm; léann sé CPU an chórais, nóid NUMA, grúpaí hipear-snáithe agus srianta cpuset/cgroup, agus soláthraíonn sé ceangal cleamhnais le heithní.
- Cuireann `LinuxClock` `Clock` i bhfeidhm; filleann `mono_now_ns` stampa ama nanaosecondach monataonach.
- Léiríonn `platform::IS_NATIVE` an bhfuil an tógáil reatha dírithe ar ardán Linux.

### Sóicéid Ghinearálta agus Tábla Comhad Seasta

Ní mór an ghné `net` a oscailt.

- Cuimsíonn `UnboundSock` an t-descrioptóir siocsachta bunaidh nach bhfuil ceangailte le clár tionscnacha ar leith fós (cuireann `AsRawFd` agus `AsFd` i bhfeidhm, `domain` / `sock_type` chun teaghlach comhaid agus cineál a fheiceáil), agus is féidir é a aistriú chuig an gcruach sprioc le `sock_adopt`.
- Comhdhéanta `LinuxSock` as athrú `io_uring` nó `epoll`, ag soláthar `raw_fd`, `domain`, `sock_type`, agus `detach_fd`; tá innéacs suímh comhaid shéinge `fixed_idx` ag an athrú `io_uring`, agus dí-chláraithear an suíomh go huathoibríoch nuair a dhísheasúnn an chleamhnú agus dúnann sé an t-descrioptóir.
- Soláthraíonn `LinuxBufPool`, `LinuxManagedBuf` agus `LinuxManagedBufRaw` buafanna glactha a bhainistiú de réir réimsí leathanach, agus cuireann siad `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` agus `mapped_byte_cnt` ar fáil le breathnú; is féidir `alloc` a úsáid go díreach chun buaif a fháil ar iasacht (ag tarraingt `IoResult` ar ais). Nuair a bhíonn `tcp` ar siúl, tá `pbuf_active`, `pbuf_inc` agus `enobuf_cnt` ar fáil ag an leagan `io_uring` freisin; tarraingíonn na trí bhreathnóireacht `None` ar ais ón bpoll `epoll` (ní bhíonn ciorcal buafanna soláthraithe ag an gcúlra réidh), agus tarraingíonn an poll críochnaithe luachanna sonracha i gcónaí ar ais. Déanann an leagan `epoll` iasacht de réir mar is gá, bunaithe ar thagairtí baithe an chroíleacain.
- Cuireann an dá chúl-bhealach do `LinuxDriver` `NetDriver` i bhfeidhm (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` mar réamhshocrú); filleadh nialas don bhailíocht tábla comhaid shéinge (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) faoi `epoll`.

### Iompar TCP agus Criptiú Eithne

- Tar éis an ghné `tcp` a oscailt, cuireann `LinuxDriver` `TcpDriver` i bhfeidhm, lena n-áirítear `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (a thacaíonn le nascadh TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` agus `tcp_shutdown`.
- Nuair a bhíonn `tcp` agus `ktls` ar siúl ag an am céanna, díorthaítear `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, na tairisigh `TLS_CIPHER_*` agus sraith struchtúir `TlsCryptoInfo`. Déanann `AsKtlsFd` de chuid `LinuxSock` torthaí taisce `probe_kernel_tls` a thuairisciú trí `ktls_supported`, agus tar éis do `install_ktls` láimhseálaithe nach srutha a dhiúltú trí `install_ktls_stream`, insíonn sé na hiascáin sheolta agus glactha isteach.

### Baiscphróiseáil UDP agus Comhiomlánú Deighleog

Ní mór an ghné `udp` a oscailt.

- Cuireann `LinuxDriver` feidhmiú ar `UdpDriver`, lena n-áirítear cumraíocht chomhuaineach (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), glacadh agus seoladh asionasach páirceanna aonair agus slabhra (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), agus bealaí tapa neamhbhlocáilte (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Socraítear uasteorainn gach buidhne de réir toillte an bhuidhne; coinníonn uasteorainn luchtaithe GSO do phacáiste amháin de réir teaghlaigh an phrotacail go dtí 65507 baithe do IPv4 / 65487 baithe do IPv6 dúchasach (nuair a theipeann ar an bpróba `gso_max_seg` nó nuair a dhéantar í a ísleáil, tugtar 1 ar ais); nuair nach dtacaíonn an chroíleacán le `UDP_SEGMENT` nó nuair a tharlaíonn earráid mar gheall ar shárú na teorann, déantar an t-achar a roinnt go huathoibríoch nó aistriú go dtí bealach `sendmmsg` chun é a sheoladh.

### Sóicéid Fearainn Unix

Ní mór an ghné `uds` a oscailt.

- Cuireann `LinuxDriver` `UdsDriver` i bhfeidhm, agus soláthraíonn sé `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` agus `uds_shutdown`; tacaíonn sé le sóicéid chonair agus le sóicéid ainmspáis theibí.

### Oibríochtaí Comhad agus Seoladh Gan Chóipeáil

- Nuair a oscailtear an saintréith `fs`, asgabháiltear `LinuxFile` (`raw_fd` agus `AsRawFd`), cuireann `LinuxDriver` `FsDriver` i bhfeidhm, `Cap::direct_io` fíor, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (faoi `io_uring`, téann `SyncMode::Data` agus `SyncMode::Barrier` ar `IORING_FSYNC_DATASYNC`, faoi `epoll`, freagraíonn siad do `fdatasync`, téann `SyncMode::Full` ar `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` mar réamhshocrú, in éineacht le `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Nuair a oscailtear `fs` agus `tcp` in éineacht, cuireann `LinuxDriver` `SendFileDriver::send_file_raw` i bhfeidhm: caithann `io_uring` piobaí páirteacha sa chruach agus iompraíonn sé limistéar comhaid go siocsach seolta beo le `splice`, agus déanann `epoll` an chéanna seoladh gan chóip trí `sendfile(2)`.
- Tacaíonn `io_uring` le buafair shéinge: cláraíonn `register_buf_li` `IORING_REGISTER_BUFFERS` le liosta `IoSliceRaw`, téann `file_read_fixed_at` agus `file_write_fixed_at` ar `READ_FIXED` / `WRITE_FIXED` de réir innéacs an tsuímh, ag sábháil chostas gléas leathainn gach aistriú; dí-chláraithear le `unregister_buf_li`, agus dí-chláraithear go huathoibríoch roimh an gcláire a dhúnamh nuair a dhísheasúnn an crithe.
- Is modh `unsafe` é `register_buf_li`: le linn an chláraithe, caithfidh seoladh agus fad an bhufair a bheith bailí, ní féidir iad a scaoileadh ná a athdhíriú. Níl tábla buafair shéinge ag cúl-bhealach `epoll`, filleadh `Unsupported` don chláradh, agus is oibríocht nialas é an dí-chláradh.

### Tras-thógáil Neamh-Linux

Ar spriocphointí neamh-Linux, ní asgabháiltear cineálacha crithe, eangartha agus comhaid, agus tá corp an chrate folamh, a chinneann go bhféadfaidh an spás oibre uachtarach compháiriú agus seiceáil tras-phlataform a chríochú i dtimpeallachtaí ar nós macOS agus Windows.

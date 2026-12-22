[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Cúlchuid Windows don rúnama hio, dírithe ar chreach uirlisí MSVC, curtha ar bhonn portanna críochnaithe agus `IoRing` Windows 11 go díreach, ag soláthar toipeolaíocht ghrúpa próiseoraí, tógáil idir-shnáithe, TCP, UDP, socas Windows chladaigh Unix agus príomha chomhaid do chairn ghníomhaíochta aon-chroí.

Ní dhéanann portanna críochnaithe Windows idirdhealú idir cineálacha eachtraí; is féidir ilchuntas críochnaithe a bhailiú ag an am céanna i ngeall aonair. Cruthaíonn `hio_win` porta príobháideach le comhéagaimh 1 do gach cairn, agus cuireann sé seoladh, bailiú agus tógáil le chéile in aon snáithe; nuair a bhíonn níos mó ná 64 chriomh-lógach ann, codlaítear comhoiriúnacht de réir ghrúpa próiseoraí. Ar Windows 11, cuireann an sraith chomhaid na heachtraí críochnaithe `IoRing` trasna `NtAssociateWaitCompletionPacket` isteach san ábhalta porta céanna, agus tionóltar oibríochtaí neamh-thacaite ar an gcriomh sean chun Overlapped.

## Príomghnéithe

- Grúpa ilphróiseoraí: léann `WinTopo` núicléanna, nodanna NUMA agus comhoiriúnacht ghrúpa trí `GetLogicalProcessorInformationEx`, agus scagann sé próiseoirí atá inrochtana don phróiseas le `GetProcessGroupAffinity`; codlaítear aitheanta CPU mar `uimhearghrúpa << 6 | suíomh sa ghrúpa`, agus glaochann sé `SetThreadGroupAffinity` nuair a chuirtear i gceist.
- Suíonna críochnaithe gan dáile: cinn gach oibríocht ar an mbealach suíon 64 bhipéidín, ailínithe le rioga cásála; cuimilíonn na 32 bhipéidín ar dtús an `OVERLAPPED` 64-bit go díreach, agus is é seolta a fhilleann an criomh an seolta suíon féin. Déanann cásáil bhonn-phéidín 4KB an seolta a réamhshcríobhú arís go suíon; scarfaimid seoltaí seachtracha nó sáithí gan iad a réamhshcríobhú. Bailíonn `GetQueuedCompletionStatusEx` go hard 256 rún in aon gheall aonair.
- Tógáil gan ghlaoch chórais: cuimsíonn `WinWake` comhar idir an tseoltóir agus an cairn sprioc le clár choiúnach thrí-stad (ag rith, ar an eolas, saor); nuair atá an cairn sprioc ag rith nó nuair atá fógra ag fanacht, athraíonn sé an t-clár adamhach amháin; ní chuirtear rún tógála isteach le `PostQueuedCompletionStatus` ach nuair atá an sprioc saor cheana.
- Réamhshcríobhú mall comhfhoinsí: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` — iad gach ceann á gceistiú uair amháin de réir dreamh seoltaí laistigh de gach cairn, agus an toradh caite i gcásáil, fiú ar earráid. Ag túsphionóil, scrúdaítear gach dreamh seoltaí le `XP1_IFS_HANDLES`; nuair atá taca ann, suiteáiltear `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` agus `FILE_SKIP_SET_EVENT_ON_HANDLE`, agus ní seoltar níos mó rún nuair a chríochnaíonn go sínc.
- Gabháil ábhaltach: déanann `tcp_recv_managed` fanacht ar inléiteacht le `WSARecv` nialas-bhipéidíní, gan aon bhuailt a úsáid; ansin, léann sé an uimhir bhipéidíní inléite le `FIONREAD`, éiríonn sé ar an mbaic is gaire de chuid na gclás saíde, agus léann sé go léir ag an am céanna.
- Cóimhreachú agus cruinniú UDP: soláthraíonn `UDP_SEND_MSG_SIZE` cóimhreachú ar thaobh an sheolta (USO), 512 ghearrán ar a lú i ngeall aonair, uas-ualach IPv4 65507 bhipéidín, IPv6 65487; oscailtear cruinniú ar thaobh an ghabhála (URO) le `UDP_RECV_MAX_COALESCED_SIZE`; díchodlaítear `UDP_COALESCED_INFO` agus catagóir sreabhadh ón gcásáil rialaithe `WSAMSG` le seiceálacha teorainneacha. Nuair a nglactar an socas, dúnann `SIO_UDP_CONNRESET` tuairiscí earráid port neamh-inrochtana ICMP.
- Socas Windows chladaigh Unix: socas sreafa `AF_UNIX` ó Windows 10 amach, codlaítear slínte in UTF-8 agus críochnaithe le NUL, déanta slí bhal, ainm abstracta, NUL inmheánach agus slínte ró-fhada; ceanglaíonn an t-úsáideoir in aghaidh sin agus nár cheangail a fhreagrach. Nuair a bhuaíonn `WSAEADDRINUSE`, ní dhíoltar ach socas-úsáid sáithí a bhfuil athrúnú ann fós agus ar a dtugann ceangal sáraigh `WSAECONNREFUSED`.
- Príomha chomhaid agus comhtháirgí: glanann `IoRing` Windows 11 le léamha scríobh suíomhaithe agus athnuachaint; déanann scríobh cur, oibríochtaí meiteashonra agus criomhanna sean Overlapped; cuirtear glaochanna blocáinacha mar oscailt slí thar am, athscríobh faid, agus lístreach comhtháirgí don `FsOffload` aon-shnáithe a thosaíonn ar an n-úsáid chéadú. Cuirtear earrán chomhaid isteach sa socas le `TransmitFile`, uas 0x7FFF_FFFE bhipéidín ag an ngeall aonair.

## Dréachtú gine

| Ainm gine | Dréachtaithe in aghaidh | Comas nua |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Gine bhána réamhshocraithe | Níon | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | Níon | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` curtha i bhfeidhm |
| `tcp` | `net` | `TcpDriver` curtha i bhfeidhm, ceangal le `AcceptEx`/`ConnectEx`, seoladh/gabháil veicteach, gabháil ábhaltach |
| `udp` | `net` | `UdpDriver` curtha i bhfeidhm, seoladh/gabháil bhraiste 64 paicéad, USO/URO, ECN |
| `uds` | `net` | `UdsDriver` curtha i bhfeidhm, codáil slínte `AF_UNIX` agus áisiú slínte sáithí |
| `fs` | Níon | `WinFile`, `IoRingSummary`, `FsDriver` curtha i bhfeidhm, scrúdú `IoRing` agus `FsOffload` |
| `signal` | Níon | `WinSignal`, `SignalDriver` curtha i bhfeidhm, `simulate_ctrl_event` |

Nuair a dhreachtáiltear `fs` agus `tcp` in aghaidh, cuirtear `SendFileDriver` i bhfeidhm go breise ag `WinDriver`, agus soláthraítear `send_file_handle` agus `send_file_raw`, a dhéanann aistriú comhaid go socas le `TransmitFile`.

## Leagan amach comhaid

- `src/lib.rs`: eagraíocht modúl, dréachtú gine agus aschur poiblí fréamh-crate.
- `src/error.rs`: `WinError` agus a thiontú go `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, tábla suíon, cásáil seoltaí péidíní agus bailiú portanna críochnaithe.
- `src/topo.rs`: `WinTopo`, scrúdú ghrúpa próiseoraí agus NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: clár thrí-stad cúiseacha agus tógáil le `PostQueuedCompletionStatus`, cuimsíonn `WinWake`.
- `src/ioring.rs`: luchtú dinimiciúil `IoRing`, `IoRingBridge`, `IoRingSummary` agus comhghábháil phacéid ag fanacht le críochnú.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, cásáil leathnaithe Winsock agus codáil seoltaí.
- `src/tcp.rs`: `TcpDriver` curtha i bhfeidhm, `AcceptEx`/`ConnectEx`, seoladh/gabháil veicteach, gabháil ábhaltach agus `TransmitFile`.
- `src/udp.rs`: `UdpDriver` curtha i bhfeidhm, seoladh/gabháil bhraiste, teachtaireachtaí rialaithe USO/URO agus tionóltáil paicéad ar phaicéad.
- `src/uds.rs`: `UdsDriver` curtha i bhfeidhm, codáil seoltaí áitiúil agus áisiú slínte sáithí.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` agus príomha Overlapped chomhaid.
- `src/signal.rs`: ascríobh eachtraí an choirceála agus `WinSignal`.
- `examples/wake_cancel.rs`: taispeáint ar thógáil idir-shnáithe, folamhú tacaíochta, seoladh seal agus áisiú saor.

## Úsáid agus comhéagán

Is é seo sampla iomlán oibrithe a dhéanann freagairt do `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one Windows loop.

#[cfg(target_os = "windows")]
use std::io;

#[cfg(target_os = "windows")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};
  use hio_win::{AuxDrain, WinClock, WinPlatform, WinTopo, mono_now_ns};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = WinPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Windows addresses at most 64 CPUs per processor group, so placement uses
    // the group-aware affinity the topology encoded into the CPU identifier.
    WinTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = WinPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = WinClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel record, so the sender keeps
    // ringing until one wake record was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake record must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // No operation is staged for the kernel, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation returns every slot and abandoned payload.
    driver.reclaim_idle();
    assert_eq!(driver.live_slot_cnt(), 0, "every slot must be released");
    assert_eq!(driver.orphan_cnt(), 0, "no abandoned future may remain");
    Ok(())
  }
}

#[cfg(target_os = "windows")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "windows"))]
fn main() {}
```

### Tiomóir bunúsach agus tógáil idir-shnáithe

- Cuimsíonn `WinPlatform` `Platform`; fhilleann `probe_topo` `WinTopo`; cruthaíonn `new_driver` `Rc<WinDriver>` atá ceangailte leis an snáithe reatha agus `WinWake` a ghlacfaidh aistriú idir-shnáithe; tá `WinDriver::new` in-ionann ar fáil.
- Cuimsíonn `WinDriver` `IoDriver`: folmhaíonn `flush_submit` foinsí tacaíochta agus seoladh comharthaí ar dtús; nuair atá `fs` oscailte, folmhaíonn sé feadán cearnach. Fanann `submit_wait(None)` le críochnú, tógáil nó comhartha; ceanglaíonn `Some(d)` fad an fanacht, ní dhéanann fad nialas ach aon bhailiú neamh-bhlocáin. Aisíonn `reclaim_idle` leathanna suíon a bhfuil saor, ualaí oireach agus rúcaí laige sáithí; soláthraítear `has_dirty_reclaim`, `raw_poll_handle` agus `local_wake` freisin.
- Tá `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` agus `nop_with_buf` ar `WinDriver`; nuair atá `net` oscailte, tá `wsa_ext_query_cnt` ar fáil.
- Filleann `AuxDrain::drain` líon na n-eadarbhéidí a láimhseáladar san luath aonair. Dhéanann `submit_wait` folamhú ar na foinsí cláraithe roimh dul isteach sa chriomh agus in a dhiaidh an fhilleadh, mar sin ní gá do n-eadarbhéidí a chuir an snáithe chroíche isteach fanacht le taimir; tagann eadarbhéidí a chuir snáithí eile isteach le tógáil in aghaidh.
- Cuimsíonn `WinWake` `RemoteWake`; féadfar `wake` a ghlaoch ó aon snáithe. Tar éh an lámh a dúnadh, éiríonn glaoch oibríocht nialasach; nuair atá an cairn sprioc ag rith nó nuair atá fógra ag fanacht, athraítear an chomhchlár amháin; ní seoltar rún tógála ach nuair atá an sprioc saor. Comhairíonn `post_cnt` líon na seoladh a dhúnn isteach sa chriomh.

### Scrúdú toipeolaíochta agus an chloch

- Cuimsíonn `WinTopo` `Topology`; léann sé núicléanna, nodanna NUMA agus grúpaí próiseoraí, scagann sé de réir ghrúpaí inrochtana don phróiseas, agus ordnaíonn sé `allowed_cpu_li` de réir nód, núicléad fisiceach, uimhir. Ceanglaíonn `pin_current` an snáithe reatha le comhoiriúnacht ghrúpa; léann `pin_verify` uimhear ghrúpa agus maisc agus déanann sé seiceáil.
- Cuimsíonn `WinClock` `Clock`; léann `now_ns` agus `mono_now_ns` an t-ábhar ghníomhaíochta; léann an minicíocht uair amháin ag an bhfostaireacht chéadú agus cásálann; úsáidtear luach idirmheánach 128-bit chun trasnú a sheachaint.
- Níl an módul `platform` ann ach i mbraisteadh Windows; tá `IS_NATIVE` go buan fíor.

### Socais ghinearálta agus bualta

Ní mór gine `net` a dhreachtú.

- Fascann `UnboundSock` cur síos nach bhfuil bailiú faoi chairn fós; cuimsíonn `AsRawSocket` agus `AsSocket`; féadfar an dream protocol agus an cineál a fheiceáil le `domain` agus `sock_type`, agus féadtar é a aistriú de réir luacha idir-shnáithe.
- Is é `WinSock` socas a ghlac an cairn; soláthraíonn `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` agus `is_bound`; cuimsíonn `AsRawSocket`; nuair atá `tcp` oscailte, cuimsíonn `AsKtlsFd` freisin. Ag díghréimniú, cealaítear gach oibríocht ar an mbealach faoin lámh ar dtús, ansin dúntar an cur síos.
- Soláthraíonn `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` agus `mapped_byte_cnt`; soláthraíonn `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice`, agus cuimsíonn `Deref<[u8]>` agus `AsRef<[u8]>`.
- Cuimsíonn `WinDriver` `NetDriver` agus soláthraíonn `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` agus `sock_close`. Oscailtear gach socas ar an mbealach trasnúil, neamh-ochtartha, agus s

### Aistríomh TCP

- Nuair a dhreachtáiltear gine `tcp`, cuimsíonn `WinDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` agus `tcp_shutdown`.
- Glacann `tcp_accept_unbound` le `AcceptEx`; osclaítear an cur síos nua lasmuigh den porta, is féidir é a aistriú go nód eile ar dtús agus ansin a ghlanadh; déanann `tcp_connect` agus `tcp_connect_with` ceangal le `ConnectEx`, agus seolann an dara ceann an paicéad tosaigh in éineacht leis an lámhdhabháil.
- Críoch na seoladh/gabháil veicteacha 16 `WSABUF` inlíne; nuair a sháraítear, aistríonn chuig an stoic. Tá `tcp_send_zc` comhionann le `tcp_send`; ní dhéanann seoladh trasnúil aon chopaí den bhualtán glaoigh an úsáideora.
- Fanann `tcp_recv_managed` ar inléiteacht le `WSARecv` nialas-bhipéidíní; ar leughadh `FIONREAD`, glacann sé an bhaic is lú den pholach de réir an hairle; nuair a thugann léitheoir eile na sonraí, tabhairtear an bhaic pholach ar ais agus fanann sé arís。
- Nuair a dhreachtáiltear `fs` agus `tcp` in aghaidh, úsáideann `WinDriver::send_file_handle` agus `SendFileDriver::send_file_raw` `TransmitFile` chun gluaisiú ar bhonn píosa, uas 0x7FFF_FFFE bhipéidín in aon phíosa; nuair a chríochnaíonn an chomhaid go luath, filleann líon na mbipéidíní a seoladh.

### Próiseáil bhaisteadh agus cóimhreachú UDP

Ní mór gine `udp` a dhreachtú.

- Cuimsíonn `WinDriver` `UdpDriver`, ábharthach: socruithe sínc (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), seoladh/gabháil paicéad aonair agus baisteadh neamh-shínc (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), agus bealaí tapa neamh-bhlocáin (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Is í uas-mhéid an bhaisteadh 64 dhatagra, agus is é 512 ghearrán ar a mhéad i seoladh cóimhreachaithe。Léann `gso_max_seg` `UDP_SEND_MSG_SIZE` chun a mheas an bhfuil taca USO ag an bhforlaoitheoir; nuair atá taca ann, filleann an buiséad uallaigh iomlán, murach sin filleann 1; tionóltar earráidí neamh-thaca do chóimhreachú nó as teorainn go huathoibríoch chuig seoladh paicéad ar phaicéad。
- Oscailtear cruinniú gabhála le `UDP_RECV_MAX_COALESCED_SIZE` trí `set_gro`; deonann forlaoitheoirí neamh-inláimhsithe an socruit sin。Seiceáiltear gach iontráil sa bhuailtín rialaithe na dteachtaireachtaí gabhála de réir fhaide agus idirmhíonachta; nuair a ghearrtar nó a chorraítear, stopann an díchódecáil。
- Scríobhann `set_tos_ecn` `IP_TOS` do IPv4 agus `IPV6_TCLASS` do IPv6; ón gcatagóir sreabhadh atá ceangailte le `IP_RECVTOS` nó `IPV6_RECVTCLASS` ar an taobh ghabhála, glactar an dá bhith íochtarach mar phointí cód ECN.
- Ar ghlanadh an tsocais dhatagraigh, chuireann `SIO_UDP_CONNRESET = FALSE` stop le hearráid port neamh-inrochtana ICMP a léiriú mar `WSAECONNRESET` i ngabhálacha ina dhiaidh sin; osclaítear `IP_RECVTOS` ar an am céanna, agus do IPv6, osclaítear `IPV6_RECVTCLASS` agus `IP_RECVTOS` ina bhreac。

### Socais chladaigh Unix

Ní mór gine `uds` a dhreachtú.

- Cuimsíonn `WinDriver` `UdsDriver` agus soláthraíonn `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` agus `uds_shutdown`。
- Ní mór don tslí a bheith ar fhoinsí cóimheán chomhaid a gcodlaítear in UTF-8; diúltaítear slí bhá, ainm abstracta a bhfuil a chéad bhipéidín NUL, NUL inmheánach, agus faid a bhfuil an NUL críochnaithe san áireamh nach n-íocta i `sun_path`。
- Téann Windows i gceist go bhfuil seolta áitiúil ag an tsocas sprioc roimh `ConnectEx`; mar sin, ceanglaíonn an t-úsáideoir seolta folamh trí bhhipéidín ar dtús。Ag gach glacadh, ghlacadh `AcceptEx` stóras seoltaí iomláin ar an dá thaobh in éineacht leis an méid aghaidhe a iarrann an doiciméad。
- Ar bhrú `WSAEADDRINUSE`, seiceálann `uds_bind` an t-eadarbhéid: ní dhíoltar ach comhad socais a bhfuil pointe athrúnaithe ann fós agus ar a dtugann ceangal tástála `WSAECONNREFUSED`, agus ansin déantar iarraidh arís; aistitheoirí gníomhacha, comhaid gnáth, comhtháirgí agus naisc shimboolacha fanann gan athrú。

### Oibríochtaí comhaid agus seoladh gan cóip

Ní mór gine `fs` a dhreachtú.

- Cuimsíonn `WinFile` `AsRawHandle` agus `Debug`. Stóráiltear an lámh mar `Rc<OwnedHandle>`; bíonn gach oibríocht ar an mbealach ag iúil a chlóin féin; tar éh an todhchaí a chealú agus an luach a scaradh, déanann an cothóir deireanach an lámh a dhúnadh。
- Cuimsíonn `WinDriver` `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, agus `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Cuirtear `file_read_at` agus `file_write_at` isteach i `IoRing` nuair atá inláimhsithe; déanann scríobh cur agus láimhí neamh-thacaite Overlapped。Tosaíonn `file_sync` ar athnuacháil cearnach, agus má theip, cuirtear chuig `FsOffload`。Déanann `file_set_len` agus `file_alloc` oibríocht trí `SetFileInformationByHandle` le `FileEndOfFileInfo` agus `FileAllocationInfo`; ní mhéadaíonn an dara ceann ach a chuireann, ní laghdaíonn。Ní athraíonn `file_advise` sonraí, filleann sé rath go díreach。
- Feabhsaíonn `overlapped_read_at` agus `overlapped_write_at` ar an mbealach porta críochnaithe, chun an t-éadan tionóilt a dhíriú ar chriomh a thacaíonn le haill。Breathnaíonn `fs_offload_pending_cnt` agus `fs_offload_orphan_cnt` ar thascanna neamhchríochnaithe agus ar chinn a cheadaíodh ach nach glactar。
- Tosaíonn `FsOffload` ar an nglaoch bhlocáin chomhaid chéadú; déanann aon-shnáithe oscailt, athnuachaint, athrú faid, réamhshann, meiteashonra agus oibríochtaí comhtháirgí。Tarlaíonn tascanna trí an canáil; filleann an toradh críochnaithe agus tógáil amháin ar an gcairn; nuair a fhágann an cairn, dúntar an chanáil ar dtús agus ansin fanann an snáithe go dtí deireadh。
- Filleann `ioring_info` `Option<IoRingSummary>`; déanann `version`, `sq_size`, `cq_size` agus `can_read`, `can_write`, `can_flush`, `can_cancel` cur síos ar an aill reath; comhairíonn `ioring_sentinel_cnt` agus `ioring_cqe_cnt` rúicíní tógála agus eilimintí críochnaithe。Nuair nach bhfuil an t-ail inláimhsithe, fanann gach oibríocht ar fhithisiú Overlapped。

### Comharthaí coirceála

Ní mór gine `signal` a dhreachtú.

- Is é `WinSignal` lámh ascríobh eachtraí an choirceála; cuimsíonn `WinDriver` `SignalDriver`: filleann `signal_supported` `SignalSet::SHUTDOWN`, ábharthach: gáire, aschur, dúnadh, dhí-asgabháil agus críochnú (`CTRL_CLOSE_EVENT` léirmhínithe mar `SignalKind::Close`; `SignalKind::Hangup` ar aon taobh Unix, filleann neamh-thaca anseo); seiceálann `signal_open` an tacar iarratais, fanann `signal_next` ar an seoladh eile。Níl ach thamail láige ag an lámh ar an cairn sin; tar éh an chairn a scrios, filleann an glaoch earráid; má úsáidtear an lámh trí thiomóir cairn eile, diúltaítear; scaoileann `signal_close` an ascríobh go haidimh。Roimh lámh nua a oscailt, bailíonn seoladh eachtracha; ní athshreabhaítear eachtraí uaidhe。

### Tógáil easaigh neamh-Windows

Ar sprioc neamh-Windows, ní chompailtear na módail tiomóra, naiseonna, comhaid agus comharthaí; aslaítear `WinError` agus `From<WinError> for io::Error` amháin, agus ní bhíonn an módul `platform` ann。Mar sin, is féidir leis an spás oibre uachtarach tógáil agus seiceáil trasplatfórm a chríochnú i Linux, macOS agus comhtháthí eile。

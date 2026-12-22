[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Backend-ê Windows-ê ji bo hio runtime, li hemberî zincîra amûrên MSVC, raster li ser port-ê qedandinê û `IoRing`-a Windows 11 hatî avakirin, ji bo loop-ê yek-îşk-çalak topolojiya kom-îşkeran, vekirina navber-xêzî, TCP, UDP, socketên Unix-domain û fonksiyonên pelan peyda dike.

Portên qedandinê yên Windows cureyên bûyerê ji hev cuda nakin; careke çawê dikare çend çapên qedandinê bi hev re berewre. `hio_win` ji bo her loop-ê portekî taybetî bi paralellîtî 1 çêdike, pêxistin, berewrkirin û vekirinê li xêzekî wekhev kom dike; dema hêzkerên lojîkî zêdetirî 64 in, nêzîkbûn li gorî kom-îşkeran tê kodkirin. Qata pelan li Windows 11 bûyerên qedandina `IoRing` bi rêya `NtAssociateWaitCompletionPacket` dixe heman port; navziman-ên kevn û operasyonên ne-piştgirî ser Overlapped vedigerin.

## Taybetmendiyên sereke

- Gelek kom-îşker: `WinTopo` bi rêya `GetLogicalProcessorInformationEx` hêzkerên navîn, node-ên NUMA û nêzîkbûna koman dibêje, û bi `GetProcessGroupAffinity` hêzkerên ne-wehûşbar ji procésê dikeve derve; nîşana CPU wekî `kom-# << 6 | bit-ê kom-xweser` tê kodkirin, dema di cihê de `SetThreadGroupAffinity` tê sepandin.
- Çapên qedandinê bi belavkirina sifir: her operasyona li rê ser yek çapê 64 baytî, hevwateyî-xêl-ê cache-ê kom dike, 32 baytên berê tam li ser `OVERLAPPED`-a 64-bit digiringe; adresa ku navziman vedigire bixwe adresa çapê ye; cache-ya bingeh-ê pel-ê 4KB adresa dîsa li çap-ê dixe, adresa biyanî an dawîkirî rasterast tê berdan bê ku were dest pê kirin. Careke `GetQueuedCompletionStatusEx` zêdetirîn 256 çap berewre.
- Vekirina bê bixweberîya sîstemî: `WinWake` bi nîşana hevpar a sê-aynî (çalak, agahîdar-kirî, bêkar) koordîna şandevan û loop-ê armanc dike; dema loop-ê armanc çalak be an agahîdareke pêşxistî hebe, tenê nîşana atomyî diguherîne; tenê dema armanc bibe bêkar bi `PostQueuedCompletionStatus` nîşana vekirinê dixe.
- Vekirinê dereng a nîşanderên fireh: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` hemû li gorî malbata nûseran di her loop-ê de carek têne pirsîn û encam tê cache kirin, ser-nerkeftin jî tê cache kirin. Di destpêkirinê de bi `XP1_IFS_HANDLES` malbatên nûseran têne kontrol kirin; dema piştgirî hebe, `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` û `FILE_SKIP_SET_EVENT_ON_HANDLE` têne danîn, qedandina sererastî dîvê nîşana ne-vedigihîne.
- Wergirtina birêvebirî: `tcp_recv_managed` pê bi bayta sifir `WSARecv` çaw dike ji bo xwendin-barî, ne buffer-ê dagir dike; paşê bi `FIONREAD` hejmara baytên xwendin-barî dibêje, li gorî nîşankirinê qata nêzîktirîn-ê mezinahiyê dipirse, û careke xwendin dike.
- Parçeyî û hevgirtina UDP: `UDP_SEND_MSG_SIZE` parçeyî li aliyê şandinê (USO) pêşkêş dike, carekê zêdetirîn 512 parçe, sînora barê IPv4 65507 bayt, IPv6 65487 bayt; `UDP_RECV_MAX_COALESCED_SIZE` hevgirtina aliyê wergirtinê (URO) destpêk dike, `UDP_COALESCED_INFO` û cûreya rêyê ji buffer-ên kontrola `WSAMSG` li gorî kontrola sînoran têne der-şifre kirin. Dema socket bên vegirtin, bi `SIO_UDP_CONNRESET` ragihandina şer-ê port-nexweşbarê ICMP tê girtin.
- Unix-domain socket: socketên rûwî yên `AF_UNIX` ji Windows 10 ve, rê li gorî UTF-8 tê kodkirin û bi NUL digihîje dawiyê; rêya vala, nav-ên destûrdar, NUL-navîn û rêyên zêde dirêj tên newestîn; karanîn berî girêdanê sê-bayta vala-ya nûserê xwe ve girê dide. Dema `WSAEADDRINUSE` de, tenê pel-ên socket-ên kevn ku hîn li xala nû-pêşbaxşînê ne û girêdana kontrolê `WSAECONNREFUSED` vedigere tên derxistin.
- Fonksiyonên pelan û pircikarî: `IoRing`-a Windows 11 xwendin û nivîsana bi cih û nûvekirinê serwer dike; zêdekirina nivîsînê, operasyonên metadata û navziman-ên kevn ser Overlapped diçin; bixweberîyên wekî rêya dem-kevişandî, guherandina dirêjahî û pircikarîya rêyên pelan bi thread-ê yekane `FsOffload`-ê ku di carê yekem de tê destpêkirin tê destûr dan. `TransmitFile` perçeya pelê dixe nav socket, sînora carekê 0x7FFF_FFFE bayt.

## Girtina taybetmendiyan

| Nav-ê taybetmendiye  | Bi hev ve vekirîn | Hêza zêde |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Taybetmendiya vala bingehîn | Ne | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Ne       | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, encumdarîya `NetDriver` |
| `tcp`      | `net`    | Encumdarîya `TcpDriver`, girêdana `AcceptEx`/`ConnectEx`, wergirtin û şandina vektorî, wergirtina birêvebirî |
| `udp`      | `net`    | Encumdarîya `UdpDriver`, wergirtin û şandina kom-ê 64 paket, USO/URO, ECN |
| `uds`      | `net`    | Encumdarîya `UdsDriver`, kodkirina rêya `AF_UNIX` û vegerandina rêyên kevn |
| `fs`       | Ne       | `WinFile`, `IoRingSummary`, encumdarîya `FsDriver`, kontrola `IoRing` û `FsOffload` |
| `signal`   | Ne       | `WinSignal`, encumdarîya `SignalDriver`, `simulate_ctrl_event` |

Dema ku `fs` û `tcp` bi hev ve vebûnin, `WinDriver` bi awayê zêde `SendFileDriver` encumdar dike, û `send_file_handle` û `send_file_raw` pêşkêş dike, bi `TransmitFile` veguhastina pelê bo socket-ê temam dike.

## Avahîya pelan

- `src/lib.rs`: rêzkirina modulan, girtina taybetmendiyan û derxistina giştî ya root-ê crate.
- `src/error.rs`: `WinError` û veguherandina bo `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, tabloya çapan, cache-ya adresa pelê û berewrkirina port-ê qedandinê.
- `src/topo.rs`: `WinTopo`, kontrola kom-îşkeran û NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: nîşana vekirina sê-aynî û vekirina `PostQueuedCompletionStatus`, encumdarîya `WinWake`.
- `src/ioring.rs`: barkirina dynamîk a `IoRing`, `IoRingBridge`, `IoRingSummary` û girêdana pakêt-ê çawê qedandinê.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, cache-ya fireh-ên Winsock û kodkirina nûseran.
- `src/tcp.rs`: encumdarîya `TcpDriver`, `AcceptEx`/`ConnectEx`, wergirtin û şandina vektorî, wergirtina birêvebirî û `TransmitFile`.
- `src/udp.rs`: encumdarîya `UdpDriver`, wergirtin û şandina kom-ê, nîşana kontrola USO/URO û vegerandina pakêt-bi-pakêt.
- `src/uds.rs`: encumdarîya `UdsDriver`, kodkirina nûserê xwe û vegerandina rêyên kevn.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` û fonksiyonên pelan ên Overlapped.
- `src/signal.rs`: mînûbariya bûyerên console û `WinSignal`.
- `examples/wake_cancel.rs`: nîşandana vekirina navber-xêzî, valakirina alîkar, pêxistina paşgeh û vegerandina bêkarî.

## Bikaranîn û navçeyên

Nirxandina tam-ê çal-ker a jêr ve li `examples/wake_cancel.rs` digihîje:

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

### Driver-ê bingehîn û vekirina navber-xêzî

- `WinPlatform` `Platform` encumdar dike, `probe_topo` `WinTopo` vedigere, `new_driver` `Rc<WinDriver>`-ê ku bi xêza niha ve girêdayî ye û `WinWake`-ê ku dikare navber-xêzî were veguhestin, çêdike; `WinDriver::new` bi awayê wekhev tê bikaranîn.
- `WinDriver` `IoDriver` encumdar dike: `flush_submit` pê çavkaniyên alîkar û wergihandina sînyalan vala dike, dema `fs` vekirî be paşê qat-ê zînareyî nûve dike; `submit_wait(None)` heta qedandin, vekirin an sînyal çaw dike, `Some(d)` dema çawê bi dem-ê sînorkirî ve diyar dike, dema sifir tenê carek berewrkirina ne-bixweber dike; `reclaim_idle` pel-ên çap-ê bêkar, barkirinên yate û hûk-ên lawaz-ê dawîkirî vedigire; bi awayê zêde `has_dirty_reclaim`, `raw_poll_handle` û `local_wake` jî heye.
- `WinDriver` bi xwe `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` û `nop_with_buf` hildigire; dema `net` were vekirin `wsa_ext_query_cnt` jî pêşkêş dike.
- `AuxDrain::drain` hejmara entiriyên ku di vê carê de hatine berê kirin vedigere. `submit_wait` berî dikeve nav navziman û piştî vegerê carek her çavkaniya mînûbar-kirî vala dike, ji ber vê yekê entiriyên ku xêza sereke dixe ne hewceye ku çawa demê bike, entiriyên ku xêzên din dixin bi vekirinê re digihîjin.
- `WinWake` `RemoteWake` encumdar dike, `wake` li her xêz-ê de tê bikaranîn. Piştî girtina dest-ê bixweberîyê dibe vala-operasyon; dema loop-ê armanc çalak be an agahîdar-ê pêşxistî hebe, tenê nîşana hevpar diguherîne, tenê dema armanc bibe bêkar nîşana vekirinê dixe. `post_cnt` hejmara wergihandinan ku rastî di nav navziman de çûn hejmartin.

### Kontrola topolojiyê û demê

- `WinTopo` `Topology` encumdar dike, hêzkerên navîn, node-ên NUMA û kom-îşkeran dibêje, li gorî kom-ên procés-ê wehûşbar dikeve derve, û bi node, hêzker-ê fîzîkî û hejmarê `allowed_cpu_li` rêz dike. `pin_current` bi nêzîkbûna kom-îşkeran xêza niha ve girê dide, `pin_verify` kom-# û nîşan-ê xwîn-ê vebêjin û kontrol dike.
- `WinClock` `Clock` encumdar dike, `now_ns` û `mono_now_ns` her du hejmar-ê performansa dibêjin; frekansa tenê di carê yekem de tê bixwîn û cache kirin, veguherandin bi 128-bit-navber de ji zêdebûnê reşid dike.
- Modûla `platform` tenê di avakirina Windows-ê de heye, `IS_NATIVE` hîm-dem rast e.

### Socket û buffer-ên giştî

Taybetmendiya `net` divê were vekirin.

- `UnboundSock` nîşana ku hîn neyê dayîna loop-ê ve girêdayî ye, `AsRawSocket` û `AsSocket` encumdar dike, bi `domain` û `sock_type` malbata protokolê û cureya wê dikare were xwendin, û dikare navber-xêzî bi nirxê were veguhestin.
- `WinSock` socket-ê ku hate vegirtin bi loop-ê ye, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` û `is_bound` pêşkêş dike, `AsRawSocket` encumdar dike; dema `tcp` were vekirin jî `AsKtlsFd` encumdar dike. Dema dewar-kirinê pê hemû operasyonên li rê yên vê dest-ê tên newestîn, paşê nîşana tê girtin.
- `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` û `mapped_byte_cnt` pêşkêş dike; `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` pêşkêş dike, û `Deref<[u8]>` û `AsRef<[u8]>` encumdar dike.
- `WinDriver` `NetDriver` encumdar dike, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` û `sock_close` pêşkêş dike. Hemû socket bi awayê over-lap, ne-mîras tên vekirin û wekî ne-bixweber tên danîn; dema vegirtinê bi port-ê vê loop-ê ve girê didin, û li gorî `SockCfg` nûser-ê ve-digirtin, `TCP_NODELAY`, buffer-ên wergirtin û şandinê û `IPV6_V6ONLY` tên sepandin.

### Veguhastina TCP

- Dema taybetmendiya `tcp` were vekirin, `WinDriver` `TcpDriver` encumdar dike: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` û `tcp_shutdown`.
- `tcp_accept_unbound` bi `AcceptEx` wergirtin dike, nîşana nû li derveyî port-ê tê vekirin, dikare pê li hêzker-ên din were veguhestin û paşê were vegirtin; `tcp_connect` û `tcp_connect_with` bi `ConnectEx` girêdan çêdikin, yê dawî pakêta yekem bi destpêk-ê re dişîne.
- Wergirtin û şandina vektorî sînor-ê 16 `WSABUF`-ên navîn-î hildigire, zêdetirî wê li heap-ê ve diçe; `tcp_send_zc` wekî `tcp_send` e, şandina over-lap bi xwe buffer-ê xweber-ê ne dîsa kopî dike.
- `tcp_recv_managed` bi bayta sifir `WSARecv` çaw dike ji bo xwendin-barî, piştî xwendina `FIONREAD` li gorî nîşankirinê qata biçûktirîn-ê pool-ê dipirse; dema bar hat bi xwendina din ve were standin, qata pool-ê vedigere û dîsa çaw dike.
- Dema ku `fs` û `tcp` bi hev ve vebûnin, `WinDriver::send_file_handle` û `SendFileDriver::send_file_raw` bi `TransmitFile` perçe-bi-perçe vediguhêjin, sînora perçeyekê 0x7FFF_FFFE bayt; dema pel berî demê dawî bibe, hejmara baytên ku hatine şandin vedigere.

### Kom-ê UDP û parçeyî

Taybetmendiya `udp` divê were vekirin.

- `WinDriver` `UdpDriver` encumdar dike, navbera sînav-ê sererastî (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), wergirtin û şandina pakêt-ek û kom-ê ne-sererastî (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) û rêya zû-ya ne-bixweber (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) hildigire.
- Sînora kom-ekê 64 datagram e, şandina parçeyî zêdetirîn 512 parçe. `gso_max_seg` `UDP_SEND_MSG_SIZE` dibêje da ku bibîne ka peydakirî piştgirî dide USO an na; heke bide, hemû budceta barê vedigere, neka 1 vedigere; şerên ne-piştgirî-ya parçeyî an der-çûna sînorê bi xweber vedigere şandina pakêt-bi-pakêt.
- `set_gro` bi `UDP_RECV_MAX_COALESCED_SIZE` hevgirtina wergirtinê ve dixe; peydakirî ne-wehûşbar vê danînê paşguh dike. Buffer-ên kontrola peyama wergirtinê li gorî dirêjahî û cihê her yek têne kontrol kirin, dema kût-ker an xerab be der-şifre-kirin rawest dide.
- `set_tos_ecn` bo IPv4 `IP_TOS` dinivîse, bo IPv6 `IPV6_TCLASS` dinivîse; aliyê wergirtinê ji cûreya rêyê ya ku bi `IP_RECVTOS` an `IPV6_RECVTCLASS` hatiye zêdekirin du bitên jêrîn wekî xala ECN digire.
- Socketên datagram dema vegirtinê bi `SIO_UDP_CONNRESET = FALSE` asteng dike ku port-ên ne-xweşbarê ICMP di wergirtinên paş de wekî `WSAECONNRESET` xuya bibe; bi hev re `IP_RECVTOS` ve dixe, IPv6 jî `IPV6_RECVTCLASS` û `IP_RECVTOS` ve dixe.

### Unix-domain socket

Taybetmendiya `uds` divê were vekirin.

- `WinDriver` `UdsDriver` encumdar dike, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` û `uds_shutdown` pêşkêş dike.
- Rê divê bibe rêya sîstema pelan a ku dikare bi UTF-8 were kodkirin; rêya vala, nav-ê destûrdar yê ku bayta yekem NUL e, NUL-navîn, û dirêjahîya ku bi NUL-dawî li `sun_path` nayê nav, hemû tên newestîn.
- Windows hewce dike ku socket-ê armanc-ê `ConnectEx` pê nûsera xwe hebe, ji ber vê yekê karanîn pê sê-bayta vala-ya nûserê xwe ve girê dide; `AcceptEx` di her wergirtinê de cih-ê nûserên temam ji her du aliyan û valahîya ku destûrnavekî dixwaze bihêle.
- `uds_bind` dema `WSAEADDRINUSE`-ê rasişîne, vê entiriyê kontrol dike: tenê pel-ê socket-ê ku hîn li xala nû-pêşbaxşînê ye û girêdana kontrolê `WSAECONNREFUSED` vedigere, piştî were derxistin dîsa tê ceribandin; guncavên çalak, pelên asayî, pircikar û girêdanên sembolîk wekî ne tên bihîstin.

### Operasyonên pelan û şandina bê-kopî

Taybetmendiya `fs` divê were vekirin.

- `WinFile` `AsRawHandle` û `Debug` encumdar dike. Dest-ê bi `Rc<OwnedHandle>` tê parastin, her operasyona li rê ser klona xwe hildigire, piştî newestîna future û berdana nirxê hîn jî paş-ê dawî dest-ê digire.
- `WinDriver` `FsDriver` encumdar dike: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, û jî `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` û `file_write_at` dema wehûşbar be li `IoRing`-ê tên pêxistin, zêdekirina nivîsînê û dest-ên pel-ên ne-piştgirî ser Overlapped diçin; `file_sync` pê nûvekirina zînareyî bikar tîne, şerê bi `FsOffload` ve dixe; `file_set_len` û `file_alloc` bi `SetFileInformationByHandle`-ê `FileEndOfFileInfo` û `FileAllocationInfo` tên temamkirin, yê dawî tenê cih-ê ji-dekirî mezin dike ne biçûk dike; `file_advise` bar-ê neguherîne, rasterast serkeftî vedigere.
- `overlapped_read_at` û `overlapped_write_at` bi awayê zor-ê ser rêya port-ê qedandinê diçin, da ku şaxa vegerandinê li navziman-ê ku zînare piştgirî dide were ceribandin. `fs_offload_pending_cnt` û `fs_offload_orphan_cnt` kar-ên ne-temam û newestî-ne-berewrkirî dibînin.
- `FsOffload` di carê yekem bixweberîya pelan de dest pê dike, thread-ê yekane vekirin, heman, guherandina dirêjahî, ji-dekirina paş-ve, metadata û operasyonên pircikarê dike; kar bi kanala ve tên veguhastin, encam-ê qedandinê û careke vekirinê vegerê loop-ê, dema loop derkeve pê kanala tê girtin û paşê çawa thread-ê dawîbûnê.
- `ioring_info` `Option<IoRingSummary>` vedigere, tê de `version`, `sq_size`, `cq_size` û jî `can_read`, `can_write`, `can_flush`, `can_cancel` zînare-ê niha diyar dikin; `ioring_sentinel_cnt` û `ioring_cqe_cnt` nîşana vekirinê û entiriyên qedandinê hejmartin. Dema zînare ne-wehûşbar be hemû operasyon vedigere vegerandina Overlapped.

### Sînyalên console

Taybetmendiya `signal` divê were vekirin.

- `WinSignal` dest-ê mînûbariya bûyerên console ye, `WinDriver` `SignalDriver` encumdar dike: `signal_supported` `SignalSet::SHUTDOWN` vedigere, destpêkirin, derketin, girtin, newestîn û dawîkirinê vedigire ( `CTRL_CLOSE_EVENT` wekî `SignalKind::Close` tê veguherandin, `SignalKind::Hangup` tenê ji Unix-ê tê peyda kirin, li vir ne-piştgirî vedigere); `signal_open` kom-ê xwestî kontrol dike, `signal_next` çaw dike ji bo wergihandina paşîn. Dest-ê tenê nîşana lawaz ya loop-ê xwe hildigire, piştî dewar-kirina loop-ê bixweberîyê şer vedigere; bi driver-ê loop-ekî din bikaranîna vê dest-ê tê newestîn, `signal_close` bi-ay-î mînûbariyê berda dike. Berî vekirina dest-ekî nû, wergihandin-ên kevn tên berewrkirin, bûyer li ser wê dîsa nayên lîstin.

### Avakirina xerç-ve-ne-Windows

Li lûtkeyên ne-Windows, modûlên driver, tor, pelan û sînyalan nayên avakirin, tenê `WinError` û `From<WinError> for io::Error` tên derxistin, modûla `platform` jî ne heye. Ji ber vê yekê cih-ê jorîn dikare li Linux, macOS û hwd. avakirin û kontrolkirina navber-êlîk-î bi temamî bikar bîne.

[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

An cùl-fhinnsgneach Windows airson an runtime hio, air a dh'ainmeachadh don inneal-gnìomhaighe MSVC, air a chur an gnìomh gu dìreach air port crìochnachaidh agus `IoRing` Windows 11, a' toirt seachad toip-eòlas grùpa pròiseasairean, sgèileadh eadar-theada, TCP, UDP, seòcaidean raon Unix agus prìomhan faill do lùb-runn aon-charbaid.

Chan eil port crìochnachaidh Windows a' dearbhadh seòrsa tachairt; faodar iomadh clàr-crìochnachaidh a chruinneachadh ann an aon sheachnadh. Cruthaicheas `hio_win` phort prìobhaideach le co-obraichteachd 1 airson gach lùb, a' co-mheasgachadh cur, cruinneachadh agus sgèileadh san aon theada; nuair a tha barrachd air 64 phròiseasairear loidsicheach, thathas a' còdachadh a' cheangail a-rèir grùpa pròiseasairean. Air Windows 11, bheir an sreath-fhaill tachairean crìochnachaidh `IoRing` thairis air `NtAssociateWaitCompletionPacket` dhan aon phort; air cnàimhan nas sine no obair nach eil air a cur ris, thilleas e gu Overlapped.

## Prìomh fheartan

- Grùpa pròiseasairean iom-laid: Lèuas `WinTopo` tro `GetLogicalProcessorInformationEx` na càrbaidean, na nodan NUMA agus ceangail an ghrùpa, agus a' sioladh pròiseasairean nach eil rim faighinn don phròiseas tro `GetProcessGroupAffinity`; thathas a' còdachadh comharra CPU mar `àireamh ghrùpa << 6 | bitt san ghrùpa`, a' gairm `SetThreadGroupAffinity` aig àm suidheachaidh.
- Slot crìochnachaidh gun mhìneach: Tha gach obair a-nis a' gabhail aon stèidh 64-bhithe, co-chothromach ris an t-sreath-taisg, le na 32 bhitt chuidse a' còmhdach `OVERLAPPED` 64-bhit gu tur; 's e seòladh na stèidhe a thugas air ais e. Tha puinntean seòlaidh-dhuilleag 4KB a' fuasgladh seòlaidhean air ais don stèidh; thathas a' toirt air falbh seòlaidhean à seilbh no seann aonaid gun iomradh. Cha thoir aon `GetQueuedCompletionStatusEx` barrachd air 256 clàr a chruinneachadh.
- Sgèileadh gun ghairm siostaim: Co-òrdanaicheas `WinWake` eadar an t-iseachan agus an lùb-targaid tro shoidhne roinnte le trì staid — a' ruith, air a chur an cèill, sgaoilte. Nuair a tha an lùb-targaid a' ruith no tha brath air a shiubh, thathas a' cur air falbh an t-soidhne atomach a-mhàin; chan eil `PostQueuedCompletionStatus` air a chur ach nuair a tha an targaid mu thràtha sa staid sgaoilte.
- Fuasgladh slaodach airson innse: Tha `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` air an sgrùdadh aon uair san aon lùb a-rèir teaghlach seòlaidh agus air an cumail; thathas a' cumail an t-earradh cuideachd. Aig tòiseachadh, thathas a' dèanamh saidheans air gach teaghlach le `XP1_IFS_HANDLES`; nuair a tha e rim faighinn, thathas a' suidheachadh `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` agus `FILE_SKIP_SET_EVENT_ON_HANDLE`, gun a bhith a' cur clàr nuair a dh'fheuchas e gu sioncronach.
- Fàsachadh seilbh: Bidh `tcp_recv_managed` a' feitheinn ri leughadh le `WSARecv` neoni-bhit gun bhuinn a' cur a-mach; an uair sin a' leughadh le `FIONREAD` an àireamh-bhithean lùgh, a' toirt a' chlas-mheudh as fhaisge air an t-seudan, agus an uair sin a' leughadh aon-uair.
- Roinn agus cuanach UDP: Bheir `UDP_SEND_MSG_SIZE` roinn air an taobh-cur (USO), suas ri 512 roinn aon-uair, le cèill-àrdachd 65507 bhitt airson IPv4 agus 65487 airson IPv6; bheir `UDP_RECV_MAX_COALESCED_SIZE` cuanach air an taobh-fhasach (URO), agus thathas a' dealcodeadh `UDP_COALESCED_INFO` agus clàr-fasgaidh bho bhùs-smachd `WSAMSG` a-rèir sgrùdadh crìochan. Aig a' cho-fhaigheal seòcaide, thathas a' dùnadh aithris mearachd port neo-roghnach ICMP tro `SIO_UDP_CONNRESET`.
- Seòcaidean raon Unix: Seòcaidean sruth `AF_UNIX` bhon Windows 10 air adhart; thathas a' còdachadh slighe le UTF-8 agus a' crìochnachadh le NUL, a' cur air falbh slighean falamh, ainmean chorporra, NUL a-staigh agus slighean ro fhada; bidh an clìeant a' ceangal a' cheithir-bhit fhalamh mus ceangail e. Nuair a tha `WSAEADDRINUSE`, dh'fhalbhas e faill seòcaide a dh'fhalbhas air an robh fhathast na phuing-ath-rùnachaidh a-mhàin le ceangal-deuchainn a' tilleadh `WSAECONNREFUSED`.
- Prìomhan faill agus catalog: Bidh `IoRing` Windows 11 a' gabhail àite leughadh/sgrìobhadh agus ùrachadh; bheir cur-ris, obair-metada agus cnàimhan nas sine slighe Overlapped; bheir gairmean bloigeach mar leugh slighe àm, sgrìobhadh dleastanas, aistear catalog, msaa. don t-seirbhiseach `FsOffload` aon-theada a thòisicheas aig a' chiad chleachdadh. Bheir `TransmitFile` seachaid faill gu seòcaid, le cèill 0x7FFF_FFFE bhitt aon-uair.

## Staidhearan feartan

| Ainm a' fhearta    | A' cur ris | Comas ùr                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Feart fiala àbhaisteach | Fiala | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Fiala    | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, cùisean `NetDriver`                           |
| `tcp`      | `net`    | Cùis `TcpDriver`, ceangal `AcceptEx`/`ConnectEx`, cur/fàsachadh vector, fàsachadh seilbh                                   |
| `udp`      | `net`    | Cùis `UdpDriver`, 64-phacadh cur/fàsachadh, USO/URO, ECN                                                         |
| `uds`      | `net`    | Cùis `UdsDriver`, còdachadh slighe `AF_UNIX` agus tilleadh slighean seann                                                  |
| `fs`       | Fiala    | `WinFile`, `IoRingSummary`, cùis `FsDriver`, deuchainn `IoRing` agus `FsOffload`                            |
| `signal`   | Fiala    | `WinSignal`, cùis `SignalDriver`, `simulate_ctrl_event`                                             |

Nuair a tha `fs` agus `tcp` fosgla aig an aon àm, thathas a' cur ri `WinDriver` cùis `SendFileDriver`, agus a' toirt seachad `send_file_handle` agus `send_file_raw`, a' cur faill gu seòcaid tro `TransmitFile`.

## Leabharlann faill

- `src/lib.rs`: earrangadh modulan, staidhearan feartan agus earrann pubail aig freumh a' crate.
- `src/error.rs`: `WinError` agus an tionndadh gu `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, clàr-stèidhe, puinnte seòlaidh-dhuilleag agus cruinneachadh port crìochnachaidh.
- `src/topo.rs`: `WinTopo`, lorg grùpa pròiseasairean agus NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: Soidhne sgèilte le trì staid agus sgèileadh tro `PostQueuedCompletionStatus`, a' ciallachd `WinWake`.
- `src/ioring.rs`: Luchdadh dinimiceach `IoRing`, `IoRingBridge`, `IoRingSummary` agus co-cheangal pacaid feitheidh.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, taisg sònrachaidh Winsock agus còdachadh seòlaidh.
- `src/tcp.rs`: Cùis `TcpDriver`, `AcceptEx`/`ConnectEx`, cur/fàsachadh vector, fàsachadh seilbh agus `TransmitFile`.
- `src/udp.rs`: Cùis `UdpDriver`, cur/fàsachadh baidh, mion-chunntas smachd USO/URO agus tilleadh pacaid-a-phacadh.
- `src/uds.rs`: Cùis `UdsDriver`, còdachadh seòlaidh ionadail agus tilleadh slighean seann.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` agus prìomhan faill Overlapped.
- `src/signal.rs`: Soidhne tachairt clàr agus `WinSignal`.
- `examples/wake_cancel.rs`: Comharra-sgrìobh de sgèileadh eadar-theada, sgaoileadh co-àidh, cur a-steach agus cruinneachadh sgaoilte.

## Cleachdadh agus earrann

Tha an cùis-luaidh làn-ruithneach a-nis co-cheangailte ri `examples/wake_cancel.rs`:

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

### Bun-uidheam agus sgèileadh eadar-theada

- Ciallaicheas `WinPlatform` `Platform`, thugras `probe_topo` `WinTopo`, bidh `new_driver` a' cruthachadh `Rc<WinDriver>` air a cheangal ris an t-theada làithreach agus `WinWake` a ghabhas gluasad eadar theada; thathas a' faighinn an aon toraidh le `WinDriver::new`.
- Ciallaicheas `WinDriver` `IoDriver`: Bidh `flush_submit` a' toirt air falbh tùsan co-àidh agus còmhdhail chomharra airson toiseach, a' fuasgladh cuan-cèirbhear nuair a tha `fs` fosgla; bidh `submit_wait(None)` a' feitheinn gus crìochnachadh, sgèileadh no comharra, bidh `Some(d)` a' crìochachd fad an t-seachnaid, bidh seachnadh naid a' dèanamh aon chruinneachadh neo-bhloigeach; bidh `reclaim_idle` a' tilleadh duilleag-stèidh sgaoilte, cosgais mhì-mhalairteach agus criathragan lag a dh'fhalbhas; thathas a' toirt seachad `has_dirty_reclaim`, `raw_poll_handle` agus `local_wake` cuideachd.
- Tha `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` agus `nop_with_buf` aig `WinDriver`; nuair a tha `net` fosgla, thathas a' toirt seachad `wsa_ext_query_cnt`.
- Thugras `AuxDrain::drain` an àireamh-eileamaidean a chaidh pròiseas anns an t-seachnadh seo. Bidh `submit_wait` a' toirt air falbh tùsan clàraichte aon uair mus tèid e a-steach don chiarnag agus a-rithist nuair a thilleas e, mar sin cha bhi eileamaidean a chuir an t-teada-bun a-steach a' feitheinn ri cloc-àmh, ach bheir eileamaidean e theada eile a' ruighinn còmhla ris an sgèileadh.
- Ciallaicheas `WinWake` `RemoteWake`, ghabhas `wake` a ghairm ann an teada sam bith. Nuair a thathar air an làmh a dhùnadh, bidh a' ghairm neo-ghnìomhach; nuair a tha an lùb-targaid a' ruith no tha brath air a shiubh, thathas a' cur air falbh an t-soidhne roinnte a-mhàin, chan eil clàr sgèilte air a chur ach nuair a tha an targaid sa staid sgaoilte. Tha `post_cnt` a' cunntadh na thachair fìor-ghnìomhach a-steach don chiarnag.

### Lorg toip-eòlas agus uaireadair

- Ciallaicheas `WinTopo` `Topology`, a' leughadh càrbaidean pròiseasairean, nodan NUMA agus grùpa pròiseasairean, a' sioladh a-rèir grùpa rianachd an phròiseis, agus a' seòrsachadh `allowed_cpu_li` le nod, càrbaide fisigeach, àireamh. Bidh `pin_current` a' ceangal an t-theada làithreach le ceangail grùpa, bidh `pin_verify` a' leughadh a-rithist àireamh grùpa agus màsc gus dearbhadh.
- Ciallaicheas `WinClock` `Clock`, bidh `now_ns` agus `mono_now_ns` a' leughadh cunntadair feachd; thathas a' leughadh an tricead aon uair a-mhàin aig a' chiad sgrùdadh agus ga chumail, a' cleachdadh luach eadar-mheadhan 128-bhit gus àrd-ùireadh a sheachnadh.
- Chan eil modull `platform` ann ach ann an togalaichean Windows, tha `IS_NATIVE` fìor gu bràth.

### Seòcaidean coitcheann agus puinntean

Feumar an feart `net` a chur ris.

- Tha `UnboundSock` a' cuairteachadh tuairnis nach eil fathast air lùb sam bith, a' ciallachd `AsRawSocket` agus `AsSocket`, faodar teaghlach protocol agus seòrsa fhaicinn tro `domain`, `sock_type`, agus ghabhas e gluasad le luach eadar theada.
- Tha `WinSock` na shèocaid air a fhaighinn le lùb, a' toirt seachad `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` agus `is_bound`, a' ciallachd `AsRawSocket`; nuair a tha `tcp` fosgla, thathas a' ciallachd `AsKtlsFd` cuideachd. Nuair a thèid a chur às, thathas a' cur air falbh gach obair a-nis air an làmh an toiseach, an uair sin a' dùnadh an tuairnis.
- Bheir `WinBufPool` seachad `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` agus `mapped_byte_cnt`; bheir `WinManagedBuf` seachad `len`, `cap`, `is_empty`, `class`, `as_slice`, agus a' ciallachd `Deref<[u8]>` agus `AsRef<[u8]>`.
- Ciallaicheas `WinDriver` `NetDriver`, a' toirt seachad `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` agus `sock_close`. Tha gach seòcaid air fhosgladh ann an dòigh dhà-rèirichte, neo-oir-ait, air a shuidheachadh neo-bhloigeach; aig a' cho-fhaigheal, thathas ga cheangal ri port na lùb-fhasanta, agus a' cleachdadh `SockCfg` airson ath-chleachdadh seòlaidh, `TCP_NODELAY`, puinntean cur/fàsachadh agus `IPV6_V6ONLY`.

### Gluasad TCP

- Nuair a tha `tcp` fosgla, thathas a' ciallachd `WinDriver` a' ciallachd `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` agus `tcp_shutdown`.
- Bidh `tcp_accept_unbound` a' cleachdadh `AcceptEx` airson fàsachadh, 's e tuairnis ùr a thèid a fosgladh a-muigh a' phort, faodar a ghluasad gu càrbaide eile mus faigh e; bidh `tcp_connect` agus `tcp_connect_with` a' cur ceangal tro `ConnectEx`, bidh an dàrna a' cur a' chiad phacadh leis an làmh-sgrìobhadh.
- Tha cur/fàsachadh vector air a chrìochnachadh le 16 `WSABUF` fo-theada, nuair a dh'fhaodas e bhith nas motha, thathas a' gluasad don t-suath; tha `tcp_send_zc` co-ionann ri `tcp_send`, cha dhèan dè-dhàthadh cur cuime eile.
- Bidh `tcp_recv_managed` a' feitheinn ri leughadh le `WSARecv` neoni-bhit, a' leughadh `FIONREAD` an uair sin a' toirt a' phuing-buidse as lugha aon-uidheachd; nuair a dh'fhalbhas an dàta le leughadair eile, thathas a' tilleadh a' phuing-buidse don phuinn agus a' toirt a-rithist.
- Nuair a tha `fs` agus `tcp` fosgla aig an aon àm, bidh `WinDriver::send_file_handle` agus `SendFileDriver::send_file_raw` a' cleachdadh `TransmitFile` airson cur mion-uidheachd, le cèill 0x7FFF_FFFE bhitt aon-uidheachd; nuair a dh'fhalbhas an t-fhaill ro sheinn, thilleas e an àireamh-bhithean a chaidh cur.

### Baidh-sgrìobhadh agus roinn UDP

Feumar an feart `udp` a chur ris.

- Ciallaicheas `WinDriver` `UdpDriver`, a' gabhail a-steach còrr sioncronach (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), fàsachadh/cur pacaid aon-uair is baidh neo-sioncronach (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) agus slighe luath neo-bhloigeach (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- 'S e 64 dathagram an cèill baidh aon-uair, agus 512 roinn airson cur roinneil. Bidh `gso_max_seg` a' leughadh `UDP_SEND_MSG_SIZE` gus faicinn a bheil an t-solaraiche a' toirt taic ris USO; ma tha, thilleas e an buidseit-luad gu tur; ma tha, thilleas 1; air mearachd roinneil neo cèill thilleas e gu cur pacaid-a-phacadh gu fèin-ghluasadach.
- Bidh `set_gro` a' cur an cuanach fhasach tro `UDP_RECV_MAX_COALESCED_SIZE`; bheir solaraiche nach eil rim faighinn e air falbh. Tha buill-smachd mion-fasachaidh air an dearbhadh a-rèir faid is gluasad, ma tha e ro ghoirid no briste, stadaidh e a' dhiodeachd.
- Bidh `set_tos_ecn` a' sgrìobhadh `IP_TOS` airson IPv4 agus `IPV6_TCLASS` airson IPv6; bidh an t-iseachan a' gabhail dà bhit-ìosal na clàra-fasgaidh a chaidh a chur ris tro `IP_RECVTOS` no `IPV6_RECVTCLASS` mar phuing-còd ECN.
- Aig a' cho-fhaigheal, bidh seòcaid dathagram a' dùnadh `SIO_UDP_CONNRESET = FALSE` gus cùis mearachd port neo-roghnach ICMP a sheachnadh mar `WSAECONNRESET` ann an fhasachadh roimhe; thathas a' cur `IP_RECVTOS` aon uair, airson IPv6 thathas a' cur `IPV6_RECVTCLASS` agus `IP_RECVTOS` cuideachd.

### Seòcaidean raon Unix

Feumar an feart `uds` a chur ris.

- Ciallaicheas `WinDriver` `UdsDriver`, a' toirt seachad `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` agus `uds_shutdown`.
- Feumaidh slighe a bhith na shlighe-fhaill as urrainn a còdachadh le UTF-8; thathas a' cur air falbh slighe fhalamh, ainm chorporra le NUL mar a' chiad bhit, NUL a-staigh, agus fad nach eil a' freagairt ann an `sun_path` le NUL-crìochnachaidh.
- Feumaidh Windows gum bi seòladh ionadail aig an seòcaid-targaid `ConnectEx`, mar sin bidh an clìeant a' ceangal a' cheithir-bhit fhalamh airson toiseach; bheir `AcceptEx` stòr seòlaidh gu tur dhan dà thaobh aig gach fàsachadh le cuan a' mhìneachaidh aig a bheil an sgrìobhadh a' toirt taic.
- Nuair a gheibh `uds_bind` `WSAEADDRINUSE`, thathas a' sgrùdadh an nì: chan eil ach faill seòcaide a dh'fhalbhas air an robh fhathast na phuing-ath-rùnachaidh le ceangal-deuchainn a' tilleadh `WSAECONNREFUSED` air a thoirt air falbh a-rithist; thathas a' cur a-steach luchd-lìn gnìomhach, faill cumanta, catalogan agus ceanglaichean sim.

### Oibrichidhean faill agus cur asgaidh-cuime

Feumar an feart `fs` a chur ris.

- Ciallaicheas `WinFile` `AsRawHandle` agus `Debug`. Tha an làmh air a shàbhaladh mar `Rc<OwnedHandle>`, tha gach obair a-nis a' cumail a' chothla a fhèin, agus eadhon nuair a thathas a' cur air falbh an t-fiutear agus a' toirt air falbh an luach, dh'fhalbhas e leis a' chiad chumadair mu dheireadh.
- Ciallaicheas `WinDriver` `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, cuideachd `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Bidh `file_read_at` agus `file_write_at` a' cur gu `IoRing` nuair a tha e rim faighinn, bheir cur-ris agus làmh nach eil air a chur ris slighe Overlapped; bidh `file_sync` a' cur e air adhart le ùrachadh cèirbhear, agus ma dh'fhaileas e, bheir e e gu `FsOffload`; bidh `file_set_len` agus `file_alloc` a' caitheamh `FileEndOfFileInfo` agus `FileAllocationInfo` tro `SetFileInformationByHandle`, chan eil an dàrna ach a' leasachadh an stòr ris nach eil e a' lughdachadh; bidh `file_advise` a' tilleadh soirbheachas gun a dhol a-steach don dàta.
- Bidh `overlapped_read_at` agus `overlapped_write_at` a' gabhail slighe port crìochnachaidh gu tur, gus an urrainnear earrannan tilleadh a dhearbhadh air cnàimh a tha a' cur ris a' chèirbhear. Tha `fs_offload_pending_cnt` agus `fs_offload_orphan_cnt` a' mion-sgrùdadh obrachan neo-chrìochnaichte is air an cur air falbh ach nach deach cruinneachadh.
- Bidh `FsOffload` a' tòiseachadh aig a' chiad gairm bhloigeach faill, aon theada a' ruith fosgladh, sioncronachadh, atharrachadh fada, ro-sgeul, metada agus obair-chatalog; bidh tasgaidh a' ruighinn tro shliog, bheir toradh crìochnaichte is aon sgèileadh a-rithist dhan lùb, bidh an lùb a' dùnadh an t-sliog airson toiseach mus feum e an t-theada a chrìochnachadh.
- Thugras `ioring_info` `Option<IoRingSummary>`, far a bheil `version`, `sq_size`, `cq_size` agus `can_read`, `can_write`, `can_flush`, `can_cancel` a' mìneachadh a' chèirbhear làithreach; tha `ioring_sentinel_cnt` agus `ioring_cqe_cnt` a' cunntadh clàran sgèilte is nì crìochnachaidh. Nuair nach eil an cèirbhear rim faighinn, cumaidh gach obair tilleadh Overlapped.

### Comharran clàr

Feumar an feart `signal` a chur ris.

- Tha `WinSignal` na làmh-soidhne tachairt clàr, thathas a' ciallachd `WinDriver` a' ciallachd `SignalDriver`: thugras `signal_supported` `SignalSet::SHUTDOWN`, a' còmhdach stùird, falbh, dùnadh, fuasgladh agus stad (`CTRL_CLOSE_EVENT` air a mhì-mhapachadh gu `SignalKind::Close`, chan eil `SignalKind::Hangup` rim faighinn ach bho Unix, agus a' tilleadh neo-thaic an seo); bidh `signal_open` a' dearbhadh an t-seata a tha air a rùnd, bidh `signal_next` a' feitheinn ris an ath chòmhdhal. Chan eil an làmh ach riaghailt-lag an lùb-fasanta, bidh a gairmean a' tilleadh mearachd an dèidh an lùb a dh'fhalbhas; gairmean tro buntainn eile e air a chur air falbh, tha `signal_close` a' fuasgladh an t-soidhne gu h-iodomatach. Mus tòisich e làmh ùr, thathas a' cruinneachadh còmhdailean seann, cha tèid tachairt a chur air ais oirre.

### Togalach crìochnaichteach nach e Windows

Air targaid nach e Windows, chan eil modullan uidheim, lìonra, faill no comharra gan togail, chan eil ach `WinError` agus `From<WinError> for io::Error` ga ro-phasgadh, chan eil modull `platform` ann. Mar sin faodas am meadhan-obrachaidh àrd togalach crìochnaichteach agus sgrùdadh a chrìochnachadh ann an àiteachan Linux, macOS, msaa.

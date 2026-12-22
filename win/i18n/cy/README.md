[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Cefndir Windows y weithredydd hio, wedi'i gyfeirio at gadwyn offer MSVC, wedi'i weithredu'n uniongyrchol ar sail porthau gwblhau a `IoRing` Windows 11, sy'n darparu topoleg grŵpau prosesydd, gwyfadio rhwng hennïau, TCP, UDP, sgeti Sefydledd Unix ac ymgebyddau ffeil i gylch gweithredu un-craidd.

Nid yw porthau gwblhau Windows yn gwahaniaethu rhwng mathau digwyddiadau; gall un arosdal gasglu nifer o gofnodion gwblhau ar yr un pryd. Mae `hio_win` yn creu porth preifat â chyfoedded o 1 ar gyfer pob cylch, gan gyfuniwl cyllid, casglu a gwyfadio i'r un hen; pan fo'n fwy na 64 prosesydd rhyngweithiol, codir cysyniad yn ôl grŵp prosesydd. Ar Windows 11, mae'r haen ffeil yn llifo digwyddiadau gwblhau `IoRing` i'r un porth drwy `NtAssociateWaitCompletionPacket`, ac mae cnydau hŷn a gweithrediadau heb eu cefnogi'n ddiswyddo i Overlapped.

## Nodweddion craidd

- Aml grŵp prosesydd: Mae `WinTopo` yn darllen craeinau prosesydd, nŵdau NUMA a chysyniad grŵp drwy `GetLogicalProcessorInformationEx`, ac yn defnyddio `GetProcessGroupAffinity` i hidlo proseswyr ddim ar gael i'r broses; caiff adnabyddydd y CPU ei godi fel `rhif grŵp << 6 | safle mewn grŵp`, ac mae `SetThreadGroupAffinity` yn cael ei alw ar adeiladu.
- Slotiau gwblhau dim-gynllun: Mae pob gweithred ar y ffordd yn cymryd slot 64 oibyte, alinedeiddio llinell buffer, lle mae'r 32 oibyte cyntaf yn cael `OVERLAPPED` 64-bit yn union, ac mae'r cyfeirnod a dychwela'r cennyn yn cyfateb i gyfeirnod y slot; mae buffer sylfaen tudalen 4KB yn datrys cyfeiriadau'n ôl i slotiau, ac mae cyfeiriadau allanol neu hŷn yn cael eu dyswadu'n uniongyrchol heb eu drefnu. Gall un `GetQueuedCompletionStatusEx` gasglu hyd at 256 o gofnodion.
- Gwyfadio dim alw system: Mae `WinWake` yn cydlynu'r anfonwr a'r cylch targed gydag arwydd tair-gyflwr rhannol o weithredu, hysbysu, ac orffwyr; pan fo'r cylch targed yn gweithredu neu mae hysbyseb ar y ffordd eisoes presennol, dim ond y flwch atomig yw'n cael ei newid, ac nid yw record gwyfadio'n cael ei chyllid hyd nes y mae'r targed wedi mynd i orffwyrdrwy `PostQueuedCompletionStatus`.
- Datgloi araf bwytynnau ehangu: Mae `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` i gyd yn cael eu holi unwaith mewn pob cylch yn ôl teulu cyfeiriadau ac eu canlyniadau'n cael eu storio, gan gynnwys methiant. Ar ddechrau, mae `XP1_IFS_HANDLES` yn profi pob teulu cyfeirnod, ac os yn cael eu cefnogi, osodir `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` a `FILE_SKIP_SET_EVENT_ON_HANDLE`, felly nid yw gwblhau cydgyrchol bellach yn postio cofnodion.
- Derbyn rhagweithredol: Mae `tcp_recv_managed` yn aros am ddarllenadwyedd gyda `WSARecv` sero oibyte yn gyntaf, heb ddefnyddio buffer; yna mae'n darllen nifer yr oibytiau darllenadwy drwy `FIONREAD`, yn brydoli'r dosbarth maint agosaf yn ôl yr awgrymiad, ac yn darllen unwaith yn unig.
- Segmentiadau a chydlyniad UDP: Mae `UDP_SEND_MSG_SIZE` yn darparu segmentiad ochr anfon (USO), hyd at 512 segment mewn un gweithred, â uchafswm llwyth o 65507 oibyte ar gyfer IPv4 a 65487 oibyte ar gyfer IPv6; mae `UDP_RECV_MAX_COALESCED_SIZE` yn agor cyfuno ochr derbyn (URO), a `UDP_COALESCED_INFO` a dosbarth traffig yn cael eu datgodi o buffer rheoli `WSAMSG` gyda gwerthwysiad ffiniau. Ar dderbyniad sgeti, trowch adrodd gwall ICMP porth anganweledig i ffwrdd drwy `SIO_UDP_CONNRESET`.
- Sgeti Sefydledd Unix: Sgeti llif `AF_UNIX` o Windows 10 ymlaen, gyda llwybr wedi'i godi fel UTF-8 a chwblhau gyda NUL, gan wrthod llwybrau gwag, enwau holltestrig, NUL mewnol a llwybrau gormodol; mae cleientiaid yn rhwymo cyfeiriad gwag tair-oibyte cyn cysylltu. Ar `WSAEADDRINUSE`, dim ond ffeil sgeti hŷn sydd wedi aros fel pwynt ail-ddatgloi ac sy'n dychwelyd `WSAECONNREFUSED` ar brofi cysylltiad sy'n cael ei dileu.
- Ymgebyddau ffeil a chatalog: Mae `IoRing` Windows 11 yn derbyn darllen/sgrifennu lleol a chlirio, mae ysgrifennu ychwanegu, gweithrediadau metadat a chnydau hŷn yn ddiswyddo i Overlapped; galwadau blocio fel agor llwybr amser-fur, ail-greu hyd, ac rhestru catalog yn cael eu rhoi i `FsOffload` un-hen sy'n dechrau ar ddefnydd cyntaf. Mae `TransmitFile` yn llwytho cyfanwedd ffeil i sgeti, gyda uchafswm o 0x7FFF_FFFE oibyte y gweithred.

## Rheoli nodwedd

| Enw nodwedd  | Cysylltiedig | Gallu newydd                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Nodwedd wag rhagosodiadol | Dim       | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Dim       | Gweithredu `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`                           |
| `tcp`      | `net`    | Gweithredu `TcpDriver`, cysylltu `AcceptEx`/`ConnectEx`, anfon/darllen fector, derbyn rhagweithredol                                   |
| `udp`      | `net`    | Gweithredu `UdpDriver`, lenni anfon/darllen o 64 bwc, USO/URO, ECN                                                         |
| `uds`      | `net`    | Gweithredu `UdsDriver`, codi llwybr `AF_UNIX` ac adfer llwybr hŷn                                                  |
| `fs`       | Dim       | `WinFile`, `IoRingSummary`, gweithredu `FsDriver`, profi `IoRing` a `FsOffload`                            |
| `signal`   | Dim       | `WinSignal`, gweithredu `SignalDriver`, `simulate_ctrl_event`                                             |

Pan fo `fs` a `tcp` i gyd wedi'u hagleuo, mae `WinDriver` yn gweithredu `SendFileDriver` yn ychwanegol, ac yn darparu `send_file_handle` a `send_file_raw`, gan ddefnyddio `TransmitFile` i gwblhau cludo ffeil i sgeti.

## Trefniant ffeiliau

- `src/lib.rs`: trefnu meini, rheoli nodwedd a chynnydd cyhoeddus craidd y crate.
- `src/error.rs`: `WinError` a chynnydd i `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, tabl slotiau, buffer cyfeirnod tudalen a chasglu porth gwblhau.
- `src/topo.rs`: `WinTopo`, profi grŵp prosesydd a NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: arwydd gwyryd tair-gyflwr a gwyfadio `PostQueuedCompletionStatus`, gweithredu `WinWake`.
- `src/ioring.rs`: llwytho dynaidd `IoRing`, `IoRingBridge`, `IoRingSummary` a chysylltu perygl cwblhau aros.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, buffer ymhellwch Winsock a chodi cyfeiriadau.
- `src/tcp.rs`: gweithredu `TcpDriver`, `AcceptEx`/`ConnectEx`, anfon/darllen fector, derbyn rhagweithredol a `TransmitFile`.
- `src/udp.rs`: gweithredu `UdpDriver`, anfon/darllen lenni, negeseuon rheoli USO/URO a ddisgyddio bwc-wr-bwc.
- `src/uds.rs`: gweithredu `UdsDriver`, codi cyfeiriadau lleol ac adfer llwybr hŷn.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` ac ymgebyddau ffeil Overlapped.
- `src/signal.rs`: tanysgrifio digwyddiadau consôl a `WinSignal`.
- `examples/wake_cancel.rs`: dangos gwyfadio rhwng hennïau, gwacthau ategol, cyllid drosamser ac adfer orffwyrdrwy.

## Defnydd a rhyngwyneb

Mae'r enghraifft llawn weithredol a ganlyn yn cyfateb i `examples/wake_cancel.rs`:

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

### Cynhwyswyr sylfaenol a gwyfadio rhwng hennïau

- Mae `WinPlatform` yn gweithredu `Platform`, mae `probe_topo` yn dychwelyd `WinTopo`, mae `new_driver` yn creu `Rc<WinDriver>` wedi'i rhwymo i'r hen cyfredol a `WinWake` y gellir ei drosgludo rhwng hennïau; gellir defnyddio `WinDriver::new` yn gyfwerth.
- Mae `WinDriver` yn gweithredu `IoDriver`: mae `flush_submit` yn gwacthau ffynonellau ategol a chyllid signal yn gyntaf, ac yn glirio cwist cylchregol pan fo `fs` wedi'i hagleuo; mae `submit_wait(None)` yn aros am gwblhau, gwyfadio neu signal, mae `Some(d)` yn cyfyngu hyd y gormes, mae hyd sero yn gwneud dim ond un casgliad an-blocio; mae `reclaim_idle` yn adfer tudalennau slot orffwydd, llwyth gwrthrychau a gwyli wrth strachol; yn darparu hefyd `has_dirty_reclaim`, `raw_poll_handle` a `local_wake`.
- Mae gan `WinDriver` ei hun `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` a `nop_with_buf`; ar ôl agor `net`, darperir `wsa_ext_query_cnt`.
- Mae `AuxDrain::drain` yn dychwelyd nifer yr eitemau a weithredir ym mhob cylch. Mae `submit_wait` yn gwacthau ffynonellau cofrestredig unwaith cyn mynd i mewn i'r cennyn ac unwaith ar ôl dychwelyd, felly nid oes angen i eitemau a hwsthawyd gan yr hen graidd aros am amseror; mae eitemau a hwsthawyd gan hennïau eraill yn cyrraedd gyda'r gwyfadio.
- Mae `WinWake` yn gweithredu `RemoteWake`, gellir alw `wake` ar unrhyw hen. Ar ôl cau'r destun, mae galwadau yn dod yn weithred wag; pan fo'r cylch targed yn gweithredu neu mae hysbyseb ar y ffordd eisoes presennol, dim ond y flwch rhannol yw'n cael ei newid, ac yn unig pan fo'r targed yn orffwydd yw record gwyfadio'n cael ei chyllid. Mae `post_cnt` yn cyfrif nifer y cyllidion sy'n mynd yn union i'r cennyn.

### Profi topoleg a chloc

- Mae `WinTopo` yn gweithredu `Topology`, yn darllen craeinau prosesydd, nŵdau NUMA a grwpiau prosesydd, yn hidlo yn ôl grwpiau sydd ar gael i'r broses, ac yn trefnu `allowed_cpu_li` yn ôl nŵd, craen ffisegol a rhif. Mae `pin_current` yn rhwymo'r hen cyfredol drwy gysyniad grŵp, mae `pin_verify` yn darllen yn ôl rhif grŵp a masg i wirio.
- Mae `WinClock` yn gweithredu `Clock`, mae `now_ns` a `mono_now_ns` i
- Mae'r modwl `platform` yn bodoli dim ond mewn adeiladau Windows, mae `IS_NATIVE` bob amser yn wir.

### Sgeti a buffer cyffredinol

Rhaid agor y nodwedd `net`.

- Mae `UnboundSock` yn amgraffu disgrifiwr nad oes cylch wedi'i ymatebod iddo eto, yn gweithredu `AsRawSocket` a `AsSocket`, gellir defnyddio `domain` a `sock_type` i edrych ar deulu'r protocol a'r math, ac mae'n gysur adleoliad gwerth drwy hen.
- Mae `WinSock` yn sgeti wedi'i derbyn gan gylch, sy'n darparu `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` a `is_bound`, yn gweithredu `AsRawSocket`; ar ôl agor `tcp`, mae'n gweithredu `AsKtlsFd` hefyd. Wrth ddifod, cansloir pob gweithred ar y ffordd ar y destun yna yn gyntaf, yna cau'r disgrifiwr.
- Mae `WinBufPool` yn darparu `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` a `mapped_byte_cnt`; mae `WinManagedBuf` yn darparu `len`, `cap`, `is_empty`, `class`, `as_slice`, ac yn gweithredu `Deref<[u8]>` a `AsRef<[u8]>`.
- Mae `WinDriver` yn gweithredu `NetDriver`, sy'n darparu `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` a `sock_close`. Caiff pob sgeti eu hagor ar sail a thrwy gorffennu, wedi'u gosod yn an-blocio; ar dderbyniad, rhwymir ymddiriedolaeth i borth y cylch presennol, ac yn dilyn `SockCfg` cynhwysir ailddefnyddio cyfeiriad, `TCP_NODELAY`, buffer anfon/darllen a `IPV6_V6ONLY`.

### Cludo TCP

- Ar ôl agor y nodwedd `tcp`, mae `WinDriver` yn gweithredu `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`.
- Mae `tcp_accept_unbound` yn derbyn drwy `AcceptEx`, mae disgrifiwr newydd yn cael ei agor y tu allan i'r porth, gellir ei throsgludo at gryn arall cyn ymatebod; mae `tcp_connect` a `tcp_connect_with` yn defnyddio `ConnectEx` i adeiladu cysylltiad, mae'r diwethaf yn anfon y pwc cyntaf gyda'r llaw-dwys。
- Mae anfon a derbyn fector yn cyfateb i 16 `WSABUF` mewnol fel terfannau, pan fo'n fwy mae'n symud i'r stogyn; mae `tcp_send_zc` yn gysur â `tcp_send`, nid yw anfon ar sail ei hun yn copiwl buffer yr alw.
- Mae `tcp_recv_managed` yn aros am darllenadwy gyda `WSARecv` sero oibyte, ar ôl darllen `FIONREAD` mae'n brydoli'r bloc pŵl maint-minimum yn ôl yr awgrymiad; pan fo data wedi'i gymryd gan darllenwr arall, cyfleu'r bloc pŵl a chychwyn aros eto.
- Pan fo `fs` a `tcp` i gyd wedi'u hagleuo, mae `WinDriver::send_file_handle` a `SendFileDriver::send_file_raw` yn defnyddio `TransmitFile` i gludo mewn blociau, gyda uchafswm o 0x7FFF_FFFE oibyte fesul bloc; pan fo ffeil yn gorffen yn gynnar, dychwelydd nifer yr oibytiau a anfonwyd.

### Gweithrediad UDP mewn lenni a segmentiad

Rhaid agor y nodwedd `udp`.

- Mae `WinDriver` yn gweithredu `UdpDriver`, gan gynnwys gosodiad cydgyrchol (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), anfon a darllen pwc sengl a lenni angyrchyd (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) a llwybr cyflym an-blocio (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Mae uchafswm len sengl yn 64 datagram, mae anfon segmentig yn caniatáu hyd at 512 segment。Mae `gso_max_seg` yn darllen `UDP_SEND_MSG_SIZE` i bennu a yw'r cyflennydd yn cefnogi USO; pan fydd hynny'n wir dychwela gyfanswm y budged llwyth, ar naill ffordd dychwela 1; caiff gwallau heb gefnoga segment neu dros-terfannu eu ddisgyddio'n awtomatig i anfon pwc-wr-bwc。
- Mae `set_gro` yn newid cyfuno derbyn drwy `UDP_RECV_MAX_COALESCED_SIZE`; mae cyflenwyr anghynhwys yn anwybyddu'r gosodiad。Caiff bufferau rheoli neges derbyn eu gwerthwysio un wr un yn ôl hyd ac offset; ar ddatgynhad neu ddifrod, stopir ddatgodi。
- Mae `set_tos_ecn` yn ysgrifennu `IP_TOS` ar gyfer IPv4 a `IPV6_TCLASS` ar gyfer IPv6; mae'r derbyniwr yn cymryd dau bit isaf dosbarth traffig a ychwanegir gan `IP_RECVTOS` neu `IPV6_RECVTCLASS` fel pwynt cod ECN。
- Mae sgeti datagram yn atal gwall porth ICMP anganweledig yn ymddangos fel `WSAECONNRESET` yn y derbyniadau dilynol drwy `SIO_UDP_CONNRESET = FALSE` ar dderbyniad; gweithredir hefyd `IP_RECVTOS`, ac ar gyfer IPv6 caiff `IPV6_RECVTCLASS` a `IP_RECVTOS` eu hagleuo'n ychwanegol。

### Sgeti Sefydledd Unix

Rhaid agor y nodwedd `uds`.

- Mae `WinDriver` yn gweithredu `UdsDriver`, sy'n darparu `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`。
- Mae'n rhaid i'r llwybr fod yn llwybr system ffeil y gellir ei godi fel UTF-8; caiff llwybr gwag, enw holltestrig gyda NUL fel y cyntaf, NUL mewnol, a hyd na fydd ffitio gyda NUL terfynol mewn `sun_path` eu gwrthod。
- Mae Windows yn gofyn bod cyfeirnod lleol ar sgeti targed `ConnectEx` cyn cysylltu, felly mae cleientiaid yn rhwymo cyfeiriad gwag tair oibyte yn gyntaf; ar bob derbyniad, mae `AcceptEx` yn cadw storfle cyflawn ar gyfer cyfeiriadau pob ochr a'r gwaharddedig a ofynir gan ddogfennau。
- Wrth i `uds_bind` darparu `WSAEADDRINUSE`, mae'n archwilio'r eitem: dim ond ffeil sgeti sydd wedi aros fel pwynt ail-ddatgloi a sy'n dychwelyd `WSAECONNREFUSED` ar brofi cysylltiad yw'n cael ei dileu cyn ailbrawf; mae gwrthywion weithredol, ffeiliau arferol, catalogau a doleni symbolig yn aros fel maen nhw。

### Gweithrediadau ffeil ac anfon dim-gopiwl

Rhaid agor y nodwedd `fs`.

- Mae `WinFile` yn gweithredu `AsRawHandle` a `Debug`。Caiff destunau eu cadw fel `Rc<OwnedHandle>`, mae pob gweithred ar y ffordd yn dal ei gophyn ei hun, ar ôl canslo'r future a goll y gwerth, mae'r ddarpar olaf yn ei cau。
- Mae `WinDriver` yn gweithredu `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, a `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`。
- Mae `file_read_at` a `file_write_at` yn cyllid i `IoRing` pan fo ar gael, mae ysgrifennu ychwanegu a destunau ffeil heb eu cefnogi'n ddiswyddo i Overlapped; mae `file_sync` yn pennu pafio cylchregol yn gyntaf, ac ar fethiant yn pasio at `FsOffload`; mae `file_set_len` a `file_alloc` yn cael eu cwblhau drwy `FileEndOfFileInfo` a `FileAllocationInfo` o `SetFileInformationByHandle`, mae'r diwethaf yn ehangu'r rhagbarodol ond dim yn lledio; nid yw `file_advise` yn newid data, mae'n dychwelyd llwyddiant yn uniongyrchol。
- Mae `overlapped_read_at` a `overlapped_write_at` yn gorfodi llwybr porth gwblhau, gan wneud hi'n hawdd gorodi'r cangen ateb yn y krenell sy'n cefnogi'r cylch。Mae `fs_offload_pending_cnt` a `fs_offload_orphan_cnt` yn monitro tasgau heb eu cwblhau a thu canslo ond heb eu casglu。
- Mae `FsOffload` yn dechrau ar y galwad ffeil blociol gyntaf, mae un hen yn gweithredu agor, cysoni, newid hyd, rhag-ysbrydoli, metadat a gweithrediadau catalog; mae tasgau'n cael eu pasio drwy sianel, mae canlyniadau cwblhau a gwyfadio unwaith yn dychwelyd i'r cylch, pan fo'r cylch yn terfynnu, caiff y sianel ei chau yn gyntaf yna aros am ben yr hen。
- Mae `ioring_info` yn dychwelyd `Option<IoRingSummary>`, lle mae `version`, `sq_size`, `cq_size` a `can_read`, `can_write`, `can_flush`, `can_cancel` yn disgrifio'r cylch presennol; mae `ioring_sentinel_cnt` a `ioring_cqe_cnt` yn cyfrif cofnodion gwyfadio ac eitemau cwblhau。Pan fo'r cylch anganweledig, mae pob gweithred yn dal i adrasio Overlapped。

### Signalau consôl

Rhaid agor y nodwedd `signal`.

- Mae `WinSignal` yn destun tanysgrifio digwyddiadau consôl, mae `WinDriver` yn gweithredu `SignalDriver`: mae `signal_supported` yn dychwelyd `SignalSet::SHUTDOWN`, yn gorchuddio tarriad, gadael, cau, dianoddef ac oedi (`CTRL_CLOSE_EVENT` wedi'i fapio i `SignalKind::Close`, mae `SignalKind::Hangup` yn unig ar gael ar Unix, yn dychwelyd angynhwysol yma); mae `signal_open` yn gwerthwysio'r set a ofynnir, mae `signal_next` yn aros am y tro nesaf。Mae'r destun yn cyfeirio'n wan at y cylch presennol, mae galwadau ar ôl difodi'r cylch yn dychwelyd gwall; defnydd o'r destun drwy gynhwysydd cylch arall yn cael ei wrthod, mae `signal_close` yn rhyddhau'r tanysgrifiad yn bwer。Cyn agor destun newydd, casglir cyflwyniadau hanesyddol, nid yw digwyddiadau'n ail-chyflwyno iddo。

### Adeiladu croes an-Windows

Ar niddiadau an-Windows, nid yw meini cynhwysydd, rhwydwaith, ffeil a signal yn cael eu cyfansoddi; dim ond `WinError` a `From<WinError> for io::Error` sydd wedi'u cynnal, a'r modwl `platform` hefyd yn absennol。Oherwydd hyn gall y gweithle uchod gyflawni cyfansoddiad ac archwilio croes-platffurml ar Linux, macOS ac amgylchiadau eraill。

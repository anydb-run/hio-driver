[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Бэкэнд Windows для рантайму hio, арыентаваны на набор інструментаў MSVC, рэалізаваны непасрэдна на аснове пастоў завяршэння і `IoRing` у Windows 11; забяспечвае цыкл выканання на адно ядро топалогіяй працэсарных груп, паміжпаточным прабуджэннем, TCP, UDP, Unix-палявымі сокетамі і файл-прамітывамі.

Пасты завяршэння ў Windows не адрозніваюць тыпы падзей: адно чаканне можа адначасова захапіць некалькі запісаў завяршэння. `hio_win` стварае для кожнага цыкла прыватны пост з ступенню канкурэнтнасці 1, збіраючы падачу, захапленне і прабуджэнне ў адным патку; калі колькасць лагічных працэсараў перавышае 64, прывязка кадзіруецца па працэсарнай групе. Файл-слаіст на Windows 11 накіроўвае падзеі завяршэння `IoRing` праз `NtAssociateWaitCompletionPacket` у той жа пост; на старых ядрах і для нядэманаваных аперацый выкарыстоўваецца фалбэк на Overlapped.

## Асноўныя рысы

- Многапрацэсарныя групы: `WinTopo` чытае ядры працэсараў, NUMA-вузлы і групавую прывязку праз `GetLogicalProcessorInformationEx` і адсеевае недаступныя працэсары праз `GetProcessGroupAffinity`; ідэнтыфікатары ЦП кадзіруюцца як `组号 << 6 | 组内位`, пры размяшчэнні выклікаецца `SetThreadGroupAffinity`.
- Нулявыя выдзяленні слотаў завяршэння: кожная актыўная аперацыя займае слот памерам 64 байты, выраўнаны па лініі кэш; першыя 32 байты дакладна пакрываюць 64-бітавы `OVERLAPPED`, а адрас, вярнуты ядром, з'яўляецца адрасам слота; кэш базавых адрасаў старонак па 4 КБ вяртае адрасы назад да слотаў, чужыя або састарэлыя адрасы адкідаюцца без разыменнавання. Адным выклікам `GetQueuedCompletionStatusEx` захапляецца да 256 запісаў.
- Прабужэнне без сістэмных выклікаў: `WinWake` каардынуе адпраўніка і цыкл-мэта трыстановым агульным сцяжком (у працы, паведамленая, свабодная); калі цыкл-мэта працуе або ўжо мае чакальнае паведамленне, мяняецца толькі атамны сцяжок; запіс прабуджэння паставляецца праз `PostQueuedCompletionStatus` толькі калі мэта перайшла ў стан бездзейнасці.
- Адкладзенае вырашэнне пашыраных паказальных: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` — усе запытваюцца па адной на сям'ю адрасаў у межах кожнага цыкла, вынік кэшавыцца ў тым ліку і пры сарванні. Пры ініцыялізацыі кожная сям'я адрасаў правяраецца праз `XP1_IFS_HANDLES`; пры падтрымцы ўсталёўваюцца `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` і `FILE_SKIP_SET_EVENT_ON_HANDLE`, каб сінхронныя завяршэнні больш не паставілі запісаў.
- Ахоўванае атрымванне: `tcp_recv_managed` спачатку чакае чытаннасць нулям-байтам `WSARecv`, без выдзялення буфера; потым праз `FIONREAD` чытае колькасць даступных байтоў, адымае найбліжэйшы клас памераў па падказцы і чытае ў адзін заход.
- UDP-сегментацыя і аб'ядноўванне: `UDP_SEND_MSG_SIZE` забяспечвае сегментацыю на баку адпраўкі (USO), да 512 сэгментаў за раз, верхні ліміт IPv4 — 65507 байтоў, IPv6 — 65487 байтоў; `UDP_RECV_MAX_COALESCED_SIZE` уключае аб'ядноўванне на баку прыёму (URO); `UDP_COALESCED_INFO` і клас трафу дэкoduецца з кантральных буфераў `WSAMSG` з праверкай меж. Пры ўсынаўленні сокета праз `SIO_UDP_CONNRESET` адключаецца паведамленне пра памылку недасягнутага порта ICMP.
- Unix-палявыя сокеты: паточныя сокеты `AF_UNIX` пачатку з Windows 10; сцежкі кадзіруюцца ў UTF-8 і завершаюцца NUL, адкідаюцца пустая сцежка, абстрактныя назвы, унутраныя NUL і занадта доўгія сцежкі; кліент перад злучэннем спачатку прывязвае трохбайтавы пусты адрас. Пры `WSAEADDRINUSE` выдаляюцца толькі састарэлыя файлы сокетаў, якія засталіся пунктамі перааналізу і для якіх прабнае злучэнне вяртае `WSAECONNREFUSED`.
- Файл- і каталог-прамітывы: на Windows 11 `IoRing` выконвае пазіцыйнае чытанне/запіс і ачyszчэнне; дапоўныя запісы, метададныя аперацыі і старыя ядры ідуць праз Overlapped; блочныя выклікі (тайм-аўт адкрыцця, змена даўжыні, пералічэнне каталогаў) пераводзяцца ў адно-паточны `FsOffload`, які ствараецца пры першым выкарыстанні. `TransmitFile` пераносіць фэйлы файлаў у сокеты, аднаразовы ліміт — 0x7FFF_FFFE байтоў.

## Рэжымы функцый

| Імя функцыі | Салегальна ўключаецца | Новае магчымасць                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Пустая функцыя па замованні | Няма | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Няма | Рэалізацыя `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`                           |
| `tcp`      | `net`    | Рэалізацыя `TcpDriver`, злучэнне праз `AcceptEx`/`ConnectEx`, вектарнае адпраўленне/прыём, ахоўванае прыём                                   |
| `udp`      | `net`    | Рэалізацыя `UdpDriver`, партыйны прыём/адпраўленне 64 пакетаў, USO/URO, ECN                                                         |
| `uds`      | `net`    | Рэалізацыя `UdsDriver`, кадзіраванне `AF_UNIX`-сцежак і выдаленне састарэлых сцежак                                                  |
| `fs`       | Няма | Рэалізацыя `WinFile`, `IoRingSummary`, `FsDriver`, выяўленне `IoRing` і `FsOffload`                            |
| `signal`   | Няма | Рэалізацыя `WinSignal`, `SignalDriver`, `simulate_ctrl_event`                                             |

Калі адначасова ўключаны `fs` і `tcp`, `WinDriver` дадаткова рэалізуе `SendFileDriver` і працуе `send_file_handle` і `send_file_raw`, пераносячы файл у сокеты праз `TransmitFile`.

## Архітэктура файлаў

- `src/lib.rs`: арганізацыя модуляў, рэжымы функцый і публічныя экспарты караня crate.
- `src/error.rs`: `WinError` і пераўтварэнне ў `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, табліца слотаў, кэш адрасаў старонак і захапленне пастоў завяршэння.
- `src/topo.rs`: `WinTopo`, выяўленне працэсарных груп і NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: трыстановы сцяжок прабуджэння і прабуджэнне праз `PostQueuedCompletionStatus`, рэалізацыя `WinWake`.
- `src/ioring.rs`: дынамічная загрузка `IoRing`, `IoRingBridge`, `IoRingSummary` і сувязь з пакётамі чакання-завяршэння.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, кэш пашыленняў Winsock і кадзіраванне адрасаў.
- `src/tcp.rs`: рэалізацыя `TcpDriver`, `AcceptEx`/`ConnectEx`, вектарнае ўвод/вывад, ахоўванае прыём і `TransmitFile`.
- `src/udp.rs`: рэалізацыя `UdpDriver`, партыйны ўвод/вывад, кантральныя паведамленні USO/URO і фалбэк папакетна.
- `src/uds.rs`: рэалізацыя `UdsDriver`, кадзіраванне лакальных адрасаў і выдаленне састарэлых сцежак.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` і файл-прамітывы Overlapped.
- `src/signal.rs`: падпіска на кансальныя падзеі і `WinSignal`.
- `examples/wake_cancel.rs`: дэманстрацыя паміжпаточнага прабуджэння, аўсаўняння дапаможных, стагаванай падачы і захаплення свабодных слотаў.

## Выкарыстанне і інтэрфейс

Паслядоўны цалкам працаздольны прыклад адпавядае `examples/wake_cancel.rs`:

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

### Асноўны драйвер і паміжпаточнае прабуджэнне

- `WinPlatform` рэалізуе `Platform`, `probe_topo` вяртае `WinTopo`, `new_driver` стварае `Rc<WinDriver>`, звязаны з бягучым патком, і `WinWake`, які можна перадаваць паміж паткамі; `WinDriver::new` эквівалентны.
- `WinDriver` рэалізуе `IoDriver`: `flush_submit` спачатку асаўняе дапаможныя крыніцы і дастаўку сігналаў, пры ўключаным `fs` таксама ачышчае кольцоўы радок; `submit_wait(None)` чакае да завяршэння, прабуджэння або сігналу, `Some(d)` абмяжоўвае час чакання, нульовая доўжыня робіць адзін не-блакуючы захап; `reclaim_idle` захапляе свабодныя старонкі слотаў, сяркацкія нагрузкі і састарэлыя слабыя хаку; таксама працуе `has_dirty_reclaim`, `raw_poll_handle` і `local_wake`.
- `WinDriver` мае ўбудаваныя `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` і `nop_with_buf`; пры ўключаным `net` працуе і `wsa_ext_query_cnt`.
- `AuxDrain::drain` вяртае колькасць апрацаваных запісаў у гэтым раўндзе. `submit_wait` асаўняе зарэгістраваныя крыніцы адной разам перад паступленнем у ядро і адной разам пасля вяртання, таму запісы, дададзеныя цэнтральным патком, не чакаюць таймера, а запісы іншых паткоў прыходзяць разам з прабуджэннем.
- `WinWake` рэалізуе `RemoteWake`, `wake` можна выклікаць з любога патка. Пасля замыкання сэнчага выклікі становяцца пустымі; калі цыкл-мэта працуе або ўжо мае чакальнае паведамленне, мяняецца толькі агульны сцяжок; запіс прабуджэння паставляецца толькі калі мэта бездзейнічае. `post_cnt` лічыць фактычныя паставленні ў ядро.

### Выяўленне топалогіі і гадзінніка

- `WinTopo` рэалізуе `Topology`, чытае ядры працэсараў, NUMA-вузлы і працэсарныя групы, адсеевае па даступных для працэсу групах і сартавае `allowed_cpu_li` па вузле, фізічным ядры і нумарацыі. `pin_current` прывязвае бягучы паток праз групавую афінітнасць, `pin_verify` чытае назад нумар групы і маску для праверкі.
- `WinClock` рэалізуе `Clock`, `now_ns` і `mono_now_ns` абодва чытаюць лічыльнік перфармансу; частата чытаецца і кэшавецца толькі пры першым запыце, пералік выкарыстоўвае 128-бітаўнае прамежнае значэнне, каб пазбегнуць перавышэння.
- Модуль `platform` існуе толькі ў Windows-будовах, `IS_NATIVE` заўсёды праўдзівы.

### Агульныя сокеты і буферы

Патрабуе ўключанага функцыяналу `net`.

- `UnboundSock` інкапсулявае дэскрыптар, яшчэ не належыць цыклу, рэалізуе `AsRawSocket` і `AsSocket`, дазваляе прагледзець сям'ю пратаколу і тып праз `domain`, `sock_type`, і можна пераносіць па значэнні паміж паткамі.
- `WinSock` — сокеты, ужо ўсыноўлены цыклом, працуе `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` і `is_bound`, рэалізуе `AsRawSocket`; пры ўключаным `tcp` таксама рэалізуе `AsKtlsFd`. Пры разбурэнні спачатку адмяняе ўсе актыўныя аперацыі па сэнчагу, потым закрывае дэскрыптар.
- `WinBufPool` працуе `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` і `mapped_byte_cnt`; `WinManagedBuf` працуе `len`, `cap`, `is_empty`, `class`, `as_slice` і рэалізуе `Deref<[u8]>` і `AsRef<[u8]>`.
- `WinDriver` рэалізуе `NetDriver`, працуе `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` і `sock_close`. Усе сокеты адчыняюцца ў перакрываючым, не-спадчыльным рэжыме і ўсталёўваюцца ў не-блакуючы; пры ўсынаўленні яны прывязваюцца да поста бягучага цыкла, і па `SockCfg` даводзяцца паўторнае выкарыстанне адрасаў, `TCP_NODELAY`, буферы адпраўкі/прыёму і `IPV6_V6ONLY`.

### TCP-транспарт

- Пры ўключаным функцыянале `tcp` `WinDriver` рэалізуе `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` і `tcp_shutdown`.
- `tcp_accept_unbound` прымае праз `AcceptEx`, новы дэскрыптар адчыняецца па-за постам і можа быць перанесены на іншае ядро перад ўзыноўленнем; `tcp_connect` і `tcp_connect_with` злучаюць праз `ConnectEx`, другі адпраўляе першы пакет разам з рукашчапаваннем.
- Вектарнае ўвод/вывад абмяжоўваецца 16 убудаваных `WSABUF`; па-за тым пераносіцца ў купу; `tcp_send_zc` такі ж, як `tcp_send`, перакрываючы адпраўленне само не копіюе буфер выклікальніка.
- `tcp_recv_managed` чакае чытаннасць нулям-байтам `WSARecv`, чытае `FIONREAD` і адымае блокі пула мінімальнага памеру па падказцы; калі дадзеныя ўзяты іншым чытальнікам, блок пула вяртаецца і чаканне вырашаецца нанова.
- Калі адначасова ўключаны `fs` і `tcp`, `WinDriver::send_file_handle` і `SendFileDriver::send_file_raw` пераносяць файл у сокеты блёкам праз `TransmitFile`, ліміт на блок — 0x7FFF_FFFE байтоў; пры прэдачасным сканчэнні файла вяртаецца колькасць адпраўленых байтоў.

### UDP-партыйнае апрацоўванне і сегментацыя

Патрабуе ўключанага функцыяналу `udp`.

- `WinDriver` рэалізуе `UdpDriver`, уключае сінхронную канфігурацыю (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асінхроннае аднапакетнае і партыйнае ўвод/вывад (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) і не-блакуючыя хуткія шляхі (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Лімйт на партыю — 64 даграм, сегментнае адпраўленне да 512 сэгментаў. `gso_max_seg` чытае `UDP_SEND_MSG_SIZE`, каб пераканацца, што прадэцярбоднік падтрымлівае USO; пры падтрымцы вяртае поўны бюджэт назадады, у выпадку непадтрымкі вяртае 1; памылкі непадтрымкі сегментацыі або перавышэння ліміту аўтаматычна пераходзяць у папакетнае адпраўленне.
- `set_gro` пераключае аб'ядноўванне прыёму праз `UDP_RECV_MAX_COALESCED_SIZE`; прадэцярбоднікі без падтрымкі ігнаруюць гэтыя налады. Кантральныя буферы прыёму правяраюцца запіска-па-запісцы па даўжыні і зрухе; сцінанне або пашкоджанне спыняе дэкадзіраванне.
- `set_tos_ecn` запісвае `IP_TOS` для IPv4 і `IPV6_TCLASS` для IPv6; бака прыёму бярэ два ніжнія біты як код-пункт ECN з класа трафу, дададзенага праз `IP_RECVTOS` або `IPV6_RECVTCLASS`.
- Пры ўзыноўленні даграм-сокетаў праз `SIO_UDP_CONNRESET = FALSE` забараняецца праява ICMP-недастасягнення порта як `WSAECONNRESET` у наступных прыёмах; адначасова ўключаецца `IP_RECVTOS`, для IPv6 дадаткова `IPV6_RECVTCLASS` і `IP_RECVTOS`.

### Unix-палявыя сокеты

Патрабуе ўключанага функцыяналу `uds`.

- `WinDriver` рэалізуе `UdsDriver`, працуе `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` і `uds_shutdown`.
- Сцежка павінна быць файл-сістэмнай сцежкай, якую можна закадзіраваць у UTF-8; пустая сцежка, абстрактная назва з пачатковым NUL-байтам, унутраныя NUL і даўжыня, якая разам з канечным NUL не ўлізівае ў `sun_path`, — усё адкідаецца.
- Windows патрабуе, каб сокеты-мэта `ConnectEx` мелі лакальны адрас, таму кліент спачатку прывязвае трохбайтавы пусты адрас; `AcceptEx` пры кожным прыёме рэзервуе поўнае сховішча адрасаў абодвух бакоў плюс запас, патрабаваны дакументацыяй.
- Пры `WSAEADDRINUSE` `uds_bind` правервае запіс: выдаляюцца і паўтараюцца толькі файлы сокетаў, якія засталіся пунктамі перааналізу і для якіх прабнае злучэнне вяртае `WSAECONNREFUSED`; актыўныя слухачы, звычайныя файлы, каталогі і сімвальныя спасылкі застатляюцца.

### Файлавыя аперацыі і адпраўленне без капіравання

Патрабуе ўключанага функцыяналу `fs`.

- `WinFile` рэалізуе `AsRawHandle` і `Debug`. Сэнчак захоўваецца ў `Rc<OwnedHandle>`; кожная актыўная аперацыя трымае ўласную копію, пасля адмены future і скідання значэння апошні трымальнік усё раўна закрывае сэнчак.
- `WinDriver` рэалізуе `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, а таксама `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` і `file_write_at` даюцца ў `IoRing`, калі ён даступны; дапоўныя запісы і няздольныя файл-сэнчагі ідуць праз Overlapped; `file_sync` пераважна выкарыстоўвае кольцоўвае ачyszчэнне, пры сарванні перадаецца ў `FsOffload`; `file_set_len` і `file_alloc` выконваюцца праз `SetFileInformationByHandle` з `FileEndOfFileInfo` і `FileAllocationInfo` адпаведна, другое павялічвае толькі рэзерв без скарачэння; `file_advise` не мяняе дадзеныя і вяртае поспех непасрэдна.
- `overlapped_read_at` і `overlapped_write_at` прымусова ідуць праз пост завяршэння, карысна для замацавання фалбэк-галонак на ядрах з падтрымкай кольцоў. `fs_offload_pending_cnt` і `fs_offload_orphan_cnt` назіраюць за няпоўненымі і адмененымі, але яшчэ не захапленымі задачамі.
- `FsOffload` ствараецца пры першым блакуючым файлавым выкліку, выконвае адкрыцце, сінхраізацыю, змену даўжыні, прадарэзервіраванне, метададныя і каталагавыя аперацыі ў адным патку; задачы дастаўляюцца праз канал, вынікі завяршэння і адно прабуджэнне вяртаюцца ў цыкл; пры выхадзе з цыкла спачатку зачыняецца канал, потым чакаецца паток.
- `ioring_info` вяртае `Option<IoRingSummary>`, дзе `version`, `sq_size`, `cq_size` і `can_read`, `can_write`, `can_flush`, `can_cancel` апісваюць бягучае кольцо; `ioring_sentinel_cnt` і `ioring_cqe_cnt` лічаць запісы прабуджэння і пункты завяршэння. Калі кольцо недаступнае, усе аперацыі захоўваюць фалбэк на Overlapped.

### Кансальныя сігналы

Патрабуе ўключанага функцыяналу `signal`.

- `WinSignal` — сэнчак падпіскі на кансальныя падзеі; `WinDriver` рэалізуе `SignalDriver`: `signal_supported` вяртае `SignalSet::SHUTDOWN`, пакрывае перабіраць, выхад, закрыцце, адрагiстраваць і спыненне (`CTRL_CLOSE_EVENT` адпавядае `SignalKind::Close`, `SignalKind::Hangup` даступны толькі ў Unix, тут вяртаецца няпадтрымліваецца); `signal_open` правервае запытаны набор, `signal_next` чакае наступную дастаўку. Сэнчак слаба спасылкаецца на ўласны цыкл; пасля разбурэння цыкла выклікі вяртаюць памылку; выкарыстанне сэнчага праз драйвер іншага цыкла адхіляецца, `signal_close` ідэмпатэнтна вызваляе падпіску. Перад адкрыццём новага сэнчага захапляюцца гістарычныя дастаўкі; падзеі не праводзяцца на яго нанова.

### Крыжавы будаваанне для не-Windows

На не-Windows мэтных пляцоўках модулі драйвера, сеткі, файлаў і сігналаў не кампілююцца; экспартуюцца толькі `WinError` і `From<WinError> for io::Error`, модуль `platform` не існуе. Такім чынам, вышэйшайшая работная вобласць можа завершыць крос-платформенную кампіляцыю і праверкі на Linux, macOS і іншых асяроддзях.

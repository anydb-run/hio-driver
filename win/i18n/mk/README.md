[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Windows бекендот на hio runtime-от, насочен кон MSVC алатки, директно изграден врз порт за завршување и Windows 11 `IoRing`, обезбедувајќи на едно-ядро извршувацкиот циклус топологија на процесорски групи, меѓунитенско разбудување, TCP, UDP, Unix доменски сокови и филски примитиви.

Windows портот за завршување не разликува типове настани; со едно чекање истовремено може да се соберат повеќе записи за завршување. `hio_win` за секој циклус креира приватен порт со паралелизација 1, собирајќи ги поднесувањето, собирањето и разбудувањето во иста нитка; кога логичките процесори надминат 64, афинитетот се кодира по процесорски групи. Филскиот слој на Windows 11 ги вклучува настаните за завршување на `IoRing` во истиот порт преку `NtAssociateWaitCompletionPacket`; постари кернели и неподдржани операции преминуваат на Overlapped.

## Основни карактеристики

- Повеќе процесорски групи: `WinTopo` ги чита процесорските јадра, NUMA чворови и групна афинитет преку `GetLogicalProcessorInformationEx` и ги филтрира процесорите недостпни за процесот со `GetProcessGroupAffinity`; CPU идентификаторите се кодираат како `број_група << 6 | бит_во_групата`, а при поставување се повикува `SetThreadGroupAffinity`.
- Нула-алокациски слотови за завршување: секоја незавршена операција зазема еден 64-бајтен, cache-line порамнет слот; првите 32 бајта точно покриваат 64-битен `OVERLAPPED`, а адресата што ја враќа кернелот е адресата на слотот; 4KB page base-адресна кеша ја решава адресата назад на слотот, а туѓи или застарени адреси се отфрлаат без декосереференцирање. Едно повикање на `GetQueuedCompletionStatusEx` собира најмногу 256 записи.
- Разбудување без системски повикувања: `WinWake` ги согласува испраќачот и циклусот-цел со три-состојбен заеднички застав (активен, известено, мирен); кога циклусот-цел работи или веќе има извештено известување, се менува само атомскиот застав, а запись за разбудување се испорачува преку `PostQueuedCompletionStatus` само кога целта вошла во мирен режим.
- Лено резолвирање на проширени показувачи: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` се прашуваат поеднаш по циклус за секоја адреса-фамилија и се кешираат (и неуспешните). При иницијализација, секоја адреса-фамилија се истражува преку `XP1_IFS_HANDLES`; кога е поддржано, се поставуваат `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` и `FILE_SKIP_SET_EVENT_ON_HANDLE`, така што синхроните завршувања повеќе не испорачуваат записи.
- Управувано примање: `tcp_recv_managed` прво чека читливост со zero-byte `WSARecv` без заземање на бафер; потоа со `FIONREAD` ја чита бројката на читливи бајти, зема најблиска големина-класа според подготката, и чита одеднаш.
- UDP сегментација и спојување: `UDP_SEND_MSG_SIZE` обезбедува сегментација на страната на испраќачот (USO), максимално 512 сегменти по повик, IPv4 оптоварен лимит 65507 бајта, IPv6 65487 бајта; `UDP_RECV_MAX_COALESCED_SIZE` го вклучува спојувањето на страната на примањето (URO), `UDP_COALESCED_INFO` и класата на промет се декодираат од `WSAMSG` контролни бафери со гранична валидација. При усвојување на сок, `SIO_UDP_CONNRESET` го затвара извештавањето за ICMP порт-недостигнат грешки.
- Unix доменски сокови: `AF_UNIX` стрим сокови од Windows 10 наваму; патеките се UTF-8 кодирани и завршуваат со NUL; празни патеки, апстрактни имиња, внатрешни NUL и премногу долги патеки се одбиваат; клиентот пред конекција врзува три-бајтен празна адреса. При `WSAEADDRINUSE` се бришат само застарени сок-файлови што сè уште се ре-парс-точки и чие проба-конекција врати `WSAECONNREFUSED`.
- Филски и директориски примитиви: Windows 11 `IoRing` ги обработува позиционираните читања/пишувања и освежувања; апликативни напишувања, метадатски операции и постари кернели одат преку Overlapped; блокирачки повици како отворување со тајмаут, промена должина и еумерација на директори се предаваат на едно-нитка `FsOffload` стартната при прво користење. `TransmitFile` ги испраќа филските опсези во сок, максимално 0x7FFF_FFFE бајта по повик.

## Врати за функционалности

| Име на функционалност | Се активира и | Нови можности |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Појавна празна функционалност | Нема | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | Нема | Имплементација на `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` |
| `tcp` | `net` | Имплементација на `TcpDriver`, `AcceptEx`/`ConnectEx` конекции, векторски I/O, управувано примање |
| `udp` | `net` | Имплементација на `UdpDriver`, пакетен I/O до 64, USO/URO, ECN |
| `uds` | `net` | Имплементација на `UdsDriver`, `AF_UNIX` патека-кодирање и опземање на застарени патеки |
| `fs` | Нема | `WinFile`, `IoRingSummary`, имплементација на `FsDriver`, `IoRing` проба и `FsOffload` |
| `signal` | Нема | `WinSignal`, имплементација на `SignalDriver`, `simulate_ctrl_event` |

Кога истовремено се активирани `fs` и `tcp`, `WinDriver` дополнително ја имплементира `SendFileDriver` и обезбедува `send_file_handle` и `send_file_raw`, користејќи `TransmitFile` за пренос од фил во сок.

## Организација на фајлови

- `src/lib.rs`: организација на модули, врати за функционалности и јавни извози од crate коренот.
- `src/error.rs`: `WinError` и конверзија кон `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, табела на слотови, page-адресна кеша и собирање од порт за завршување.
- `src/topo.rs`: `WinTopo`, проба на процесорски групи и NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: три-состојбен буден застав и `PostQueuedCompletionStatus` разбудување, имплементација на `WinWake`.
- `src/ioring.rs`: динамично вчитување на `IoRing`, `IoRingBridge`, `IoRingSummary` и асоцијација на wait-completion пакет.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock екстензија-кеша и адресно кодирање.
- `src/tcp.rs`: имплементација на `TcpDriver`, `AcceptEx`/`ConnectEx`, векторски I/O, управувано примање и `TransmitFile`.
- `src/udp.rs`: имплементација на `UdpDriver`, пакетен I/O, USO/URO контролни пораки и по-пакетен повраток.
- `src/uds.rs`: имплементација на `UdsDriver`, локално адресно кодирање и опземање на застарени патеки.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` и Overlapped филски примитиви.
- `src/signal.rs`: конзолна настан-субскрипција и `WinSignal`.
- `examples/wake_cancel.rs`: демо за меѓунитенско разбудување, асистентско исцрпување, стагирано поднесување и опземање на мирен капацитет.

## Користење и интерфејс

Следниот целосен работен пример одговара на `examples/wake_cancel.rs`:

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

### Базен драјвер и меѓунитенско разбудување

- `WinPlatform` го имплементира `Platform`, `probe_topo` враќа `WinTopo`, `new_driver` креира `Rc<WinDriver>` врзан за тековната нитка и `WinWake` што може да се пренесе меѓу нитки; `WinDriver::new` е еквивалентно достапен.
- `WinDriver` го имплементира `IoDriver`: `flush_submit` прво ги исцрпува асистентските извори и сигнални испорки, па кога е активирано `fs` ги освежува прстен-редовите; `submit_wait(None)` чека завршување, разбудување или сигнал, `Some(d)` ја ограничува должината на чекањето, нула-должина прави едно не-блокирачко собирање; `reclaim_idle` го опзема мирниот слот-пагинг, осиромени натовари и застарени слаби куки; дополнително обезбедува `has_dirty_reclaim`, `raw_poll_handle` и `local_wake`.
- `WinDriver` носи `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` и `nop_with_buf`; со активирано `net` дополнително обезбедува `wsa_ext_query_cnt`.
- `AuxDrain::drain` враќа број на обработени ставки во тековниот круг. `submit_wait` ги исцрпува регистрираните извори еднаш пред влез во кернелот и еднаш по враќањето, па ставки подигнати од јадрената нитка нема потреба да чекаат тајмер, додека ставки од други нитки пристигнуваат заедно со разбудувањето.
- `WinWake` го имплементира `RemoteWake`; `wake` може да се повика од било која нитка. По затворање на рачката, повикот станува празна операција; кога циклусот-цел работи или веќе има извештено известување, се менува само заедничкиот застав, а запись за разбудување се испорачува само кога целта е мирна. `post_cnt` ги брои реалните кернел-испорки.

### Тополошка проба и часовник

- `WinTopo` го имплементира `Topology`, ги чита процесорските јадра, NUMA чворови и процесорски групи, филтрира по групи достапни за процесот и ги сортира `allowed_cpu_li` по чвор, физичко јадро и број. `pin_current` ја врзува тековната нитка преку групна афинитет; `pin_verify` ја чита назад группата и маска за валидација.
- `WinClock` го имплементира `Clock`; и `now_ns` и `mono_now_ns` читаат од перформанс-бројачот; фреквенцијата се чита и кешира само при прво прашување, а пресметкава се користи 128-битна меѓувредност за да се избегне преполнување.
- Модулот `platform` постои само во Windows изградби; `IS_NATIVE` секогаш е вистинито.

### Генерички сокови и бафери

Потребно е активна `net` функционалност.

- `UnboundSock` ја инкапсулира описната рачка сè уште не-придворена за циклус, го имплементира `AsRawSocket` и `AsSocket`, овозможува гледање на протокол-фамилија и тип преку `domain` и `sock_type`, и може да се премести меѓу нитки по вредност.
- `WinSock` е сок усвоен од циклус, обезбедува `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` и `is_bound`, го имплементира `AsRawSocket`; со активирано `tcp` дополнително го имплементира `AsKtlsFd`. При деструкција прво се откажуваат сите незавршени операции на рачката, па се затвора описот.
- `WinBufPool` обезбедува `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` и `mapped_byte_cnt`; `WinManagedBuf` обезбедува `len`, `cap`, `is_empty`, `class`, `as_slice` и го имплементира `Deref<[u8]>` и `AsRef<[u8]>`.
- `WinDriver` го имплементира `NetDriver`, обезбедувајќи `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` и `sock_close`. Сите сокови се отвораат како overlapped и не-наследни и се поставуваат во не-блокирачки режим; при усвојување се врзуваат на портот на тековниот циклус, и според `SockCfg` се применуваат адреса-повторна употреба, `TCP_NODELAY`, испраќачки/примачки бафери и `IPV6_V6ONLY`.

### TCP пренос

- Со активирано `tcp`, `WinDriver` го имплементира `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`.
- `tcp_accept_unbound` користи `AcceptEx` за примање; новиот опис се отвора надвор од портот и може прво да се пресели на друго јадро пред усвојување; `tcp_connect` и `tcp_connect_with` користат `ConnectEx` за конекција, вториот ја испраќа првата порака заедно со ракастисот.
- Векторскиот I/O користи до 16 inline `WSABUF` ставки; над тоа се поместува на терен; `tcp_send_zc` е идентичен со `tcp_send` бидејќи overlapped испраќањето не ги копира баферите на повикувачот.
- `tcp_recv_managed` чека читливост со zero-byte `WSARecv`, чита `FIONREAD` и зема најмал пул-блок според подготката; ако податоците се земаат од друг читач, пул-блокот се враќа и се чека повторно.
- Кога истовремено се активни `fs` и `tcp`, `WinDriver::send_file_handle` и `SendFileDriver::send_file_raw` користат `TransmitFile` за пренос по парчиња, максимално 0x7FFF_FFFE бајта по парче; кога филот завршува прерано, се враќа бројот на испратени бајта.

### UDP пакетна обработка и сегментација

Потребна е `udp` функционалност.

- `WinDriver` го имплементира `UdpDriver`, вклучувајќи синхронски поставки (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхронски еден-пакет и пакетни I/O (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) и не-блокирачки брзи патеки (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Лимит по пакет е 64 датаграми; сегментното испраќање поддржува до 512 сегменти. `gso_max_seg` чита `UDP_SEND_MSG_SIZE` за да провери дали провајдерот го поддржува USO; ако поддржува, враќа цел оптоварен буџет, ако не, враќа 1; грешки за неподдржана сегментација или над-лимит автоматски се поврнуваат на по-пакетно испраќање.
- `set_gro` го вклучува/исклучува примачкото спојување преку `UDP_RECV_MAX_COALESCED_SIZE`; недостапни провајдери го игнорираат поставувањето. Контролните бафери на примачка порака се валидираат ставка по ставка по должина и офсет; декодирањето застанува при сечење или оштета.
- `set_tos_ecn` пишува `IP_TOS` за IPv4 и `IPV6_TCLASS` за IPv6; примачкиот крај ги зема долниот две битови од класата на промет прикачена преку `IP_RECVTOS` или `IPV6_RECVTCLASS` како ECN код-точка.
- Датаграм соковите при усвојување се поставуваат со `SIO_UDP_CONNRESET = FALSE` за да спречат ICMP порт-недостигнат да се манифестира како `WSAECONNRESET` на подошни примања; истовремено се вклучува `IP_RECVTOS`, а за IPv6 дополнително `IPV6_RECVTCLASS` и `IP_RECVTOS`.

### Unix доменски сокови

Потребна е `uds` функционалност.

- `WinDriver` го имплементира `UdsDriver`, обезбедувајќи `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` и `uds_shutdown`.
- Патеката мора да биде файлов-системска патека кодирливата како UTF-8; празни патеки, апстрактни имиња со прв NUL, внатрешни NUL и должини кои заедно со конечниот NUL не влегуваат во `sun_path` се одбиваат.
- Windows бара `ConnectEx` цел-соковот прво да има локална адреса, па клиентот прво врзува три-бајтен празна адреса; `AcceptEx` секој пат резервира целосна адреса-складиште за двете страни и документираниот маргин.
- Кога `uds_bind` се соочува со `WSAEADDRINUSE`, ја проверува ставката: се бришат само сок-файлови што сè уште се ре-парс-точки и чие проба-конекција врати `WSAECONNREFUSED`, па се обидува повторно; активни слушачи, обични файлови, директори и симболички линкови остануваат неменети.

### Филски операции и zero-copy пренос

Потребна е `fs` функционалност.

- `WinFile` го имплементира `AsRawHandle` и `Debug`. Рачките се чуваат како `Rc<OwnedHandle>`; секоја незавршена операција држи своја копија, и откако future-от се откаже и вредноста се фрли, последниот држател и така ја затвора.
- `WinDriver` го имплементира `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, како и `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` и `file_write_at` поднесуваат кон `IoRing` кога е достапен; апликативни напишувања и неподдржани филски рачки преминуваат на Overlapped; `file_sync` претпочита прстен-освежување, а при неуспех предава кон `FsOffload`; `file_set_len` и `file_alloc` се извршуваат со `SetFileInformationByHandle` преку `FileEndOfFileInfo` и `FileAllocationInfo` соодветно, вториот само ја проширува резервата без да ја намалува; `file_advise` не менува податоци, директно враќа успех.
- `overlapped_read_at` и `overlapped_write_at` принудуваат порт-за-завршување патека, овозможувајќи лесно закрепнување на повратната гранка на кернели со прстен за верификација. `fs_offload_pending_cnt` и `fs_offload_orphan_cnt` го набљудуваат неотпораното и откажаното-несобераното.
- `FsOffload` се стартнува при прва блокирачка филска операција, работи во една нитка за отворување, синхронизација, промена должина, пре-алокација, метадата и директориски операции; задачите пристигнуваат преку канал, резултатот од завршувањето и едно разбудување се враќаат во циклусот, а при излез од циклусот прво се затвора каналот па се чека нитката да заврши.
- `ioring_info` враќа `Option<IoRingSummary>`, каде `version`, `sq_size`, `cq_size` и `can_read`, `can_write`, `can_flush`, `can_cancel` го опишуваат тековниот прстен; `ioring_sentinel_cnt` и `ioring_cqe_cnt` ги бројат записи за разбудување и ставови за завршување. Кога прстенот не е достапен, сите операции остануваат со Overlapped повраток.

### Конзолни сигнали

Потребна е `signal` функционалност.

- `WinSignal` е рачка за конзолна настан-субскрипција; `WinDriver` го имплементира `SignalDriver`: `signal_supported` враќа `SignalSet::SHUTDOWN`, покривајќи интерпција, излез, затворање, одјавување и терминација (`CTRL_CLOSE_EVENT` се мапира на `SignalKind::Close`, `SignalKind::Hangup` се нуди само од Unix и тука враќа неподдржано); `signal_open` го валидира побараниот скуп, `signal_next` чека следна испорака. Рачката само слабо се референцира на сопствениот циклус; по уништување на циклусот, повици враќаат грешка; користење преку друг циклусен драјвер се одбива; `signal_close` идемпотентно ја ослободува субскрипцијата. Пред отворање нова рачка, се собираат историски испорки; настаните не се преигруваат врз неа.

### Не-Windows крос-изградби

За не-Windows цели, драјвер, мрежни, филски и сигнални модули не се компилираат; се извозува само `WinError` и `From<WinError> for io::Error`, а модулот `platform` не постои. Горниот workspace така може да ги заврши крос-платформените компајлирања и проверки на Linux, macOS и слично.

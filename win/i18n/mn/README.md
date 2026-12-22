[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio цацрахын Windows хант, MSVC хэрэгслийн цувайд зориулсан, бүрэн порт болон Windows 11 `IoRing`-д шууд үндэслэсэн гүйцэтгэл; цэгцэн гүйцэтгэл эргэлтэд процессорын бүлгийн топи, хосуул хоорондын сэдрүүлэлт, TCP, UDP, Unix域н сокет болон файлын үндсэн элементүүдийг хангаж өгнө.

Windows-ийн бүрэн порт нь үйл явдлын төрлийг ялгаж болохгүй, нэг хүлээлтийн үед олон бүрэн бичлэгийг зэрэг цуглуулж чадна. `hio_win` нь эргэлт бүрт concurrency 1-тэй хувийн порт бүрдүүж, илгээлт, цуглуулт болон сэдрүүлэлтийг нэг хосуулд нэгтгэдэг; логик процессор 64-ийг хэтэрсэн үед афина нь процессорын бүлгийн кодлалоор тодорхойлогдоно. Файлын давхарга Windows 11 дээр `IoRing`-ийн бүрэн үйл явдлыг `NtAssociateWaitCompletionPacket`-ээр ижил порт руу нэгтгэдэг, хуучин kernel болон дэмжигдэхгүй үйлдлүүд Overlapped руу буцна.

## Үндсэн онцлогууд

- Олон процессорын бүлэг: `WinTopo` нь `GetLogicalProcessorInformationEx`-ээр процессорын цэг, NUMA цэг болон бүлгийн афина мэдээллийг уншиж, `GetProcessGroupAffinity`-ээр хэрэглэгчид ашиглах боломжгүй процессоруудыг шүүрдэг; CPU илтгэгч нь `бүлгийн дугаар << 6 | бүлгийн дотоод байрлал` хэлбэрээр кодлогддог, байрлуулах үед `SetThreadGroupAffinity`-г дуудна.
- Тэг-аллагатай бүрэн слот: явж буй үйлдэл бүр 64 байтын, кэш баганатай нийцсэн слот ханамал авна; эхний 32 байт нь 64-бит `OVERLAPPED`-ийг яг даалгаж, kernel-ээс буцаж ирэх хаяг болон слотын хаяг болно; 4KB хуудасны суурь кэш нь хаягийг слот руу буцааж шинжлэдэг, гадаад эсвэл хуучирсан хаягийг шууд хаяж бясэллал хийхгүй. Нэг `GetQueuedCompletionStatusEx` дээрх цуглуулт ихдээ 256 бичлэг авна.
- Системийн дуудлагатайгүй сэдрүүлэлт: `WinWake` нь үйлчилж буй, мэдэгдсэн, хоосон гэсэн гурван төлөвтэй хуваасан тэмдгийг илгээгч ба зорилтот эргэлтийн хооронд зүйлээр хяналт тавьдаг; зорилтот эргэлт үйлчилж эсвэл хүлээх мэдэгдэлтэй үед зөвхөн атом тэмдгийг өөрчлөх, зорилтот хоосон төлөнд орсноос хойш л `PostQueuedCompletionStatus`-ээр сэдрүүлэх бичлэгийг илгээнэ.
- Өргөтгөсөн зэргүүд бяс-ором: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` нь хаягийн бүлэг бүрт эргэлт бүрд нэг удаа асуулж үр дүнг кэшлэдэг, алдаа ч кэшлэгдэнэ. Үүсгэх үед `XP1_IFS_HANDLES`-ээр хаягийн бүлэг бүрийг шалгаж, дэмжигдсэн үед `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` болон `FILE_SKIP_SET_EVENT_ON_HANDLE`-ийг тохиоодог, синхрон бүрэн үйлдэл бүрэн бичлэг илгээхгүй болно.
- Удирдсан хүлээлт: `tcp_recv_managed` нь эхлээд тэг-байт `WSARecv`-ээр уншихад бэлэн хүлээх, буфер хангахгүй; дараа нь `FIONREAD`-ээр уншж болох байтуудыг уншиж, зааврын ойрхойн хэмжээний бүлгийг зээлж, нэг удаад уншина.
- UDP хуваах ба нэгтгэх: `UDP_SEND_MSG_SIZE` нь илгээлтын хувааг (USO) хангаж, нэгдээ 512 хэсэг хүртэл, IPv4 ачааллын дээд хязгаар 65507 байт, IPv6-д 65487 байт; `UDP_RECV_MAX_COALESCED_SIZE` нь хүлээлтийн нэгтгэл (URO)-ыг нээх, `UDP_COALESCED_INFO` болон урсгалын төрлөө `WSAMSG` удирдлагын буферээс хязгаар шалгалтаар кодлооор бясэлнэ. Сокетыг удирдсандаа `SIO_UDP_CONNRESET`-ээр ICMP порт илгээгдэхгүй алдааны мэдэгдлүүдийг хаана.
- Unix域н сокет: Windows 10-аас хойш `AF_UNIX` урсгалын сокет, зам UTF-8 кодлогдсон бөгөөд NUL-ээр дүүрэгдэг, хоосон зам, абстракт нэр, дотоод NUL, хэт урт замыг хорлоно; хэрэглэгч холбохын өмнө гурван-байтын хоосон хаягийг холбож эхлэнэ. `WSAEADDRINUSE` үед зөвхөн дахин шийдвэрлэх цэг үлдсэн бөгөөд шалгах холболт `WSAECONNREFUSED` үзүүлсэн хуучин сокет файлуудыг устгах.
- Файл болон каталогийн үндсэн элементүүд: Windows 11-ийн `IoRing` нь байрлал унших/бичих болон сэргээлт хариуцна, нэмэх бичлэг, metadata үйлдлүүд болон хуучин kernel-үүд Overlapped руу явна; тайлбалтай зам, өргөний өөрчлөлт, каталог цэсэлгэх гэх мэт барилгах дуудлууд эхний ашиглалтад эхлүүлэх цэгцэн хосуулт `FsOffload`-д өгөгдөнө. `TransmitFile` нь файлын интервалыг сокет руу илгээх, нэг удаагийн дээд хязгаар 0x7FFF_FFFE байт.

## Онцлогийн хяналт

| Онцлогийн нэр     | Завсархан нээх | Шинэ чадвар |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Хуучин хоосон онцлог | Үгүй | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | Үгүй | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` гүйцэтгэл |
| `tcp` | `net` | `TcpDriver` гүйцэтгэл, `AcceptEx`/`ConnectEx` холболт, вектор илгээлт/хүлээлт, удирдсан хүлээлт |
| `udp` | `net` | `UdpDriver` гүйцэтгэл, 64 багц илгээлт/хүлээлт, USO/URO, ECN |
| `uds` | `net` | `UdsDriver` гүйцэтгэл, `AF_UNIX` зам кодлэл болон хуучин зам цуглуулт |
| `fs` | Үгүй | `WinFile`, `IoRingSummary`, `FsDriver` гүйцэтгэл, `IoRing` шалгалт болон `FsOffload` |
| `signal` | Үгүй | `WinSignal`, `SignalDriver` гүйцэтгэл, `simulate_ctrl_event` |

`fs` болон `tcp`-г зэрэг нээсэн үед, `WinDriver` нэмж `SendFileDriver` гүйцэтгэдэг, `send_file_handle` болон `send_file_raw`-ыг хангаж, `TransmitFile`-ээр файл-сокет шилжүүлгийг бүтээх.

## Файлын байрлал

- `src/lib.rs`: модулийн бүтэц, онцлогийн хяналт болон crate суурь нийлүүлэлт.
- `src/error.rs`: `WinError` болон `io::Error` руу хөрвүүлэлт.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, слотын хүснэгт, хуудасны хаягийн кэш болон бүрэн порт цуглуулт.
- `src/topo.rs`: `WinTopo`, процессорын бүлэг болон NUMA шалгалт, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: гурван төлөвтэй сэдрүүлэлтийн тэмдэг болон `PostQueuedCompletionStatus` сэдрүүлэлт, `WinWake` гүйцэтгэл.
- `src/ioring.rs`: `IoRing` динамик ачаалал, `IoRingBridge`, `IoRingSummary` болон хүлээлтийн бүрэн пакет холболт.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock өргөтгөлийн кэш болон хаягийн кодлэл.
- `src/tcp.rs`: `TcpDriver` гүйцэтгэл, `AcceptEx`/`ConnectEx`, вектор илгээлт/хүлээлт, удирдсан хүлээлт болон `TransmitFile`.
- `src/udp.rs`: `UdpDriver` гүйцэтгэл, багц илгээлт/хүлээлт, USO/URO удирдлагын мессеж болон пакет бүрээр буцаалт.
- `src/uds.rs`: `UdsDriver` гүйцэтгэл, локал хаягийн кодлэл болон хуучин зам цуглуулт.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` болон Overlapped файлын үндсэн элементүүд.
- `src/signal.rs`: консольн үйл явдлын асуудал болон `WinSignal`.
- `examples/wake_cancel.rs`: хосуул хоорондын сэдрүүлэлт, туслах цуглуулт, түр хадгалсан илгээлт болон хоосон цуглуултын жишээ.

## Хэрэглээ болон интерфейс

Дараах бүрэн ажилладаг жишээ нь `examples/wake_cancel.rs`-тэй тохирч байна:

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

### Үндсэн драйвер болон хосуул хоорондын сэдрүүлэлт

- `WinPlatform` нь `Platform` гүйцэтгэдэг, `probe_topo` нь `WinTopo` буцаана, `new_driver` нь одоогийн хосуулд холбогдсон `Rc<WinDriver>` болон хосуул хооронд дамжуулж болох `WinWake` бүрдүүлдэг; `WinDriver::new` нөхцөл бүрдэлтэй.
- `WinDriver` нь `IoDriver` гүйцэтгэдэг: `flush_submit` нь эхлээд туслах эх ба хэрэг мэдэгдлүүдийг цуглуулна, `fs` нээсэн үед гатрын күүйг нэмж цуглуулна; `submit_wait(None)` нь бүрэн, сэдрүүлэлт эсвэл хэргийг хүлээх, `Some(d)` нь хүлээлтийн хугацааг хязгаарлах, тэг хугацаа нь нэг удаа барилгахгүй цуглуулт хийх; `reclaim_idle` нь хоосон слотын хуудас, эзэнгүй ачаалал болон хуучирсан сул гүүдийг цуглуулна; мөн `has_dirty_reclaim`, `raw_poll_handle`, `local_wake` хангаж өгнө.
- `WinDriver` өөрөө `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop`, `nop_with_buf`-ийг агуулна; `net` нээсэн үед `wsa_ext_query_cnt` хангаж өгнө.
- `AuxDrain::drain` нь энэ нэг цуглуултэд хангасан бичлэгийн тоо буцаана. `submit_wait` нь kernel дотор орохоос өмнө болон буцаж ирсний дараа бүрт бүртгэсэн эхүүдийг цуглуулна, тул гүйцэтгэл хосуулд нэмсэн бичлэгүүд цаг хуваалтанд хүлээхгүй, бусад хосуулд нэмсэн бичлэгүүд сэдрүүлэлттэй хамт ирнэ.
- `WinWake` нь `RemoteWake` гүйцэтгэдэг, `wake`-ийг ямар ч хосуулд дуудж болно. Хуудас хаясны дараа дуудалт хоосон үйлдэл болно; зорилтот эргэлт үйлчилж эсвэл хүлээх мэдэгдэлтэй үед зөвхөн хуваасан тэмдгийг өөрчлөх, зорилтот хоосон үед л сэдрүүлэх бичлэгийг илгээнэ. `post_cnt` нь kernel дотор үнэхээр илгээсэн тооцлыг тоолно.

### Топи шалгалт ба цаг

- `WinTopo` нь `Topology` гүйцэтгэдэг, процессорын цэг, NUMA болон процессорын бүлгийг уншиж, хэрэглэгчийн боломжт бүлэгээр шүүрж, цэг, физик цэг, дугаарын эрэмбээр `allowed_cpu_li`-ийг эрэмбэлэнэ. `pin_current` нь бүлгийн афинаар одоогийн хосуулыг холбох, `pin_verify` нь бүлгийн дугаар ба маскаг буцаагаад шалгах.
- `WinClock` нь `Clock` гүйцэтгэдэг, `now_ns` болон `mono_now_ns` нь бүрд эрчимжийн тоолуур уншдаг; давтагдах зэрг зөвхөн эхний асуултад уншаж кэшлэдэг, хөрвүүлэлт нь 128-бит дундаж утгаар оролцоог хамгаална.
- `platform` модуль зөвхөн Windows бүтээлд байдаг, `IS_NATIVE` үргэлж үнэн.

### Ерөнхий сокет ба буфер

`net` онцлог нээх шаардлагатай.

- `UnboundSock` нь ямар ч эргэлтэд тохироогүй дүрсэлбэрийг оролддог, `AsRawSocket` болон `AsSocket` гүйцэтгэдэг, `domain`, `sock_type`-ээр хаягийн бүлэг болон төрлийг харах боломжтой, хосуул хооронд утгаар шилжүүлж болно.
- `WinSock` нь эргэлтэд удирдсан сокет, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success`, `is_bound` хангаж, `AsRawSocket` гүйцэтгэдэг; `tcp` нээсэн үед нэмж `AsKtlsFd` гүйцэтгэнэ. Бүрэн үед эхлээд тухайн хуудсын бүх явж буй үйлдлүүдийг цуцлан, дараа нь дүрсэлбэрийг хаана.
- `WinBufPool` нь `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt`, `mapped_byte_cnt` хангаж, `WinManagedBuf` нь `len`, `cap`, `is_empty`, `class`, `as_slice` хангаж, `Deref<[u8]>` болон `AsRef<[u8]>` гүйцэтгэдэг.
- `WinDriver` нь `NetDriver` гүйцэтгэдэг, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` хангаж өгнө. Бүх сокетүүд давхцалтай, өвлөгдөхгүй хэлбэрээр нээгдэж, барилгахгүй тохиргоогддог; удирдсандаа энэ эргэлтийн порт руу холбож, `SockCfg`-ээр хаягийн дахин ашиглалт, `TCP_NODELAY`, илгээлт/хүлээлтийн буфер болон `IPV6_V6ONLY`-ийг хэрэгжүүлнэ.

### TCP дамжил

- `tcp` онцлог нээсэн үед, `WinDriver` нь `TcpDriver` гүйцэтгэдэг: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, `tcp_shutdown`.
- `tcp_accept_unbound` нь `AcceptEx`-ээр хүлээнэ, шинэ дүрсэлбэр порт гадна нээгдэж, эхлээд бусад цэг руу шилжүүлж дараа нь удирдаж болно; `tcp_connect` болон `tcp_connect_with` нь `ConnectEx`-ээр холбогдоно, хойд нь эхний багыг гарчлалтай нэгэн дэвжиг.
- Вектор илгээлт/хүлээлт нь 16 дотоод `WSABUF`-ээр хязгаарлагдана, илүү их үед heap-д шилжнэ; `tcp_send_zc` нь `tcp_send`-тэй ижил, давхцалтай илгээлт өөрөө дуудлагчийн буферийг хуулахгүй.
- `tcp_recv_managed` нь тэг-байт `WSARecv`-ээр уншихад бэлэн хүлээх, `FIONREAD` уншихад зааврын хамгийн бага хэмжээний багцыг зээлж; өөр уншигчид авсан үед багцыг буцааж дахин хүлээх.
- `fs` болон `tcp`-г зэрэг нээсэн үед, `WinDriver::send_file_handle` болон `SendFileDriver::send_file_raw` нь `TransmitFile`-ээр блок бүрд шилжүүлнэ, нэг блокийн дээд хязгаар 0x7FFF_FFFE байт; файл тугааранаас хурдан дууссан үед илгээсэн байтуудыг буцаана.

### UDP багц болон хувааг

`udp` онцлог нээх шаардлагатай.

- `WinDriver` нь `UdpDriver` гүйцэтгэдэг, синхрон тохиргоо (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхрон дараалсан ба багц илгээлт/хүлээлт (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), барилгахгүй хурдан зам (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) агуулна.
- Нэг багцын дээд хязгаар 64 датаграм, хувааг илгээлт ихдээ 512 хэсэг. `gso_max_seg` нь `UDP_SEND_MSG_SIZE`-ийг уншиж USO дэмжлэгтэй эсэхийг шалгана, дэмжсэн үед бүтэн ачааллын бүртгэлийг, муугаар 1-ийг буцаана; хувааг дэмжигдэхгүй эсвэл хэтэрсэн алдаа автоматаар пакет бүрээр илгээлтэд буцна.
- `set_gro` нь `UDP_RECV_MAX_COALESCED_SIZE`-ээр хүлээлтийн нэгтгэлийг нээх; боломжгүй дэмжигчид энэ тохиргоог үл оролцуулна. Хүлээсэн мессежийн удирдлагын буфер нь урт ба зөрүүгээр нэг нэгээр шалгагдана, огтлол эсвэл гэмтэл үед бясэлэлтийг зогсоно.
- `set_tos_ecn` нь IPv4-д `IP_TOS`, IPv6-д `IPV6_TCLASS` бичих; хүлээгч тал `IP_RECVTOS` эсвэл `IPV6_RECVTCLASS`-ээр нэмэгдсэн урсгалын төрлөөс доод хоёр битийг ECN код цэг хэлбэрээр авна.
- Датаграм сокет удирдсандаа `SIO_UDP_CONNRESET = FALSE`-ээр ICMP порт илгээгдэхгүйг дараагийн хүлээлтийн `WSAECONNRESET` хэлбэрээр мэдэгдэхээс сэргийлнэ; зэрэгцээ `IP_RECVTOS` нээх, IPv6-д `IPV6_RECVTCLASS` болон `IP_RECVTOS` нэмж нээх.

### Unix域н сокет

`uds` онцлог нээх шаардлагатай.

- `WinDriver` нь `UdsDriver` гүйцэтгэдэг, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, `uds_shutdown` хангаж өгнө.
- Зам нь UTF-8 кодлогдох файлын системийн зам байх ёстой; хоосон зам, эхний байт нь NUL байсан абстракт нэр, дотоод NUL, `sun_path`-д дүүрэгдсэн NUL-тэй хамт явсан урт бүгдийг хорлоно.
- Windows-д `ConnectEx`-ийн зорилтын сокет эхлээд локал хаягтай байх шаардлагатай тул хэрэглэгч эхлээд гурван-байтын хоосон хаягийг холбож эхлэнэ; `AcceptEx` нь бүрэн хүлээлт бүрд хоёр талын бүтэн хаягийн хадгалалт болон баримтын шаардсан илүүдлийг урьдчилан задалж байна.
- `uds_bind` нь `WSAEADDRINUSE`-ийг урьдчилан шалгаж: зөвхөн дахин шийдвэрлэх цэг үлдсэн бөгөөд шалгах холболт `WSAECONNREFUSED` үзүүлсэн сокет файлуудыг устгаж дахин оролддог; идэвхтэй сонсогч, энгийн файл, каталог, symbol link-ийг өөрчлөхгүй.

### Файлын үйлдэл ба тэг-копи илгээлт

`fs` онцлог нээх шаардлагатай.

- `WinFile` нь `AsRawHandle` болон `Debug` гүйцэтгэдэг. Хуудас нь `Rc<OwnedHandle>`-ээр хадгалагдана, бүрэн явж буй үйлдэл өөрийн клонуудыг хадгална, future-ийг цуцлаж утгыг хаясны дараа ч сүүлийн эзэн хаана.
- `WinDriver` нь `FsDriver` гүйцэтгэдэг: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, мөн `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` болон `file_write_at` нь боломжтой үед `IoRing`-д илгээнэ, нэмэх бичлэг болон дэмжигдэхгүй файлын хуудас Overlapped руу явна; `file_sync` нь эхлээд гатрын сэргээлт ашиглах, алдаа үед `FsOffload`-д өгнө; `file_set_len` болон `file_alloc` нь `SetFileInformationByHandle`-ийн `FileEndOfFileInfo` болон `FileAllocationInfo`-ээр биелэнэ, хойд нь зөвхөн урьдчилгааг нэмэгдүүлнэ, багасгахгүй; `file_advise` нь өгөгдлийг өөрчлөхгүй, шууд амжилт буцаана.
- `overlapped_read_at` болон `overlapped_write_at` нь шаардлагатай бүрэн порт зам ашиглах, буцаалтын салааг дэмжигч kernel дээр хэмнэхэд хялбар. `fs_offload_pending_cnt` болон `fs_offload_orphan_cnt` нь дуусгаагүй болон цуцлагдаж ч цуглуугаагүй ажлуудыг ажиглана.
- `FsOffload` нь эхний барилгах файлын дуудлагад эхлэнэ, цэгцэн хосуулд нээх, синхрончлох, урт өөрчлөх, урьдчилгаа, metadata болон каталог үйлдлүүдийг гүйцэтгэнэ; ажил болон хананаар ирнэ, бүрэн үр дүн болон нэг сэдрүүлэлт эргэлтэд буцаана, эргэлт дууссан үед эхлээд хананг хааж дараа нь хосуулыг хүлээнэ.
- `ioring_info` нь `Option<IoRingSummary>` буцаана, `version`, `sq_size`, `cq_size` болон `can_read`, `can_write`, `can_flush`, `can_cancel` нь одоогийн гатрыг дурдана; `ioring_sentinel_cnt` болон `ioring_cqe_cnt` нь сэдрүүлэх бичлэг болон бүрэн элементүүдийг тоолно. Гатрыг ашиглах боломжгүй үед бүх үйлдлүүд Overlapped буцаалт хэвээр байна.

### Консолийн хэрэг

`signal` онцлог нээх шаардлагатай.

- `WinSignal` нь консольн үйл явдлын асуудлын хуудас, `WinDriver` нь `SignalDriver` гүйцэтгэдэг: `signal_supported` нь `SignalSet::SHUTDOWN` буцаана, тасал, гарах, хаах, logout, дуусгах (`CTRL_CLOSE_EVENT` нь `SignalKind::Close` руу хөрвүүлдэг, `SignalKind::Hangup` нь зөвхөн Unix-аас, энд дэмжигдэхгүй гэж буцаана); `signal_open` нь хүссэн сүүлийг шалгана, `signal_next` нь дараагийн илгээлтийг хүлээнэ. Хуудас нь эзэн эргэлтийг зөвхөн сул зэргээр холбосон, эргэлт устсан дараа дуудалт алдаа буцаана; бусад эргэлтийн драйверээр энэ хуудсыг ашиглах хорлогдсон, `signal_close` нь идempotent бөгөөд асуудлыг чөлөөлнө. Шинэ хуудас нээхын өмнө хуучин илгээлтийг цуглуулна, үйл явдал дараа нь бүтэн дахин тодорхойлохгүй.

### Windows бус кросс бүтээл

Windows бус зорилтод драйвер, сүлжээ, файл, хэрэг модулиуд бүтээхгүй, зөвхөн `WinError` болон `From<WinError> for io::Error`-ийг нийлүүлнэ, `platform` модуль байхгүй. Дээрх workspace нь Linux, macOS гэх мэт орчинд платформ хоорондын бүтээл болон шалгалтыг хангаж болно.

[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Windows-бэкенд рантайма hio для инструментальной цепочки MSVC, реализованный непосредственно на основе портов завершения и `IoRing` Windows 11; предоставляет одиночному циклу выполнения топологию групп процессоров, пробуждение между потоками, примитивы TCP, UDP, сокетов Unix-домена и файлов.

Порт завершения Windows не различает типы событий — за одно ожидание можно собрать несколько записей завершения. `hio_win` создаёт для каждого цикла приватный порт с конкурентностью 1, концентрируя отправку, сбор и пробуждение в одном потоке; при более чем 64 логических процессорах привязка кодируется по группам процессоров. Файловый слой в Windows 11 направляет события завершения `IoRing` в тот же порт через `NtAssociateWaitCompletionPacket`, а на старых ядрах и для неподдерживаемых операций используется откат на Overlapped.

## Основные особенности

- Множество групп процессоров: `WinTopo` считывает ядра процессоров, NUMA-узлы и групповую привязку через `GetLogicalProcessorInformationEx` и фильтрует недоступные для процесса процессоры с помощью `GetProcessGroupAffinity`; идентификатор CPU кодируется как `номер_группы << 6 | бит_в_группе`, при размещении вызывается `SetThreadGroupAffinity`.
- Слоты завершения без аллокаций: каждая ожидающая операция занимает 64-байтовый слот, выровненный по кэш-строке; первые 32 байта точно покрывают 64-битный `OVERLAPPED`, адрес, возвращаемый из ядра, является адресом слота; кэш базовых адресов 4КБ-страниц разрешает адрес обратно в слот, чужие или устаревшие адреса отбрасываются без разыменовывания. Один вызов `GetQueuedCompletionStatusEx` собирает не более 256 записей.
- Пробуждение без системных вызовов: `WinWake` координирует отправителя и целевой цикл с помощью общего трёхсостоянного флага (выполняется / уведомлено / idle); если целевой цикл выполняется или уже есть ожидающее уведомление, меняется только атомарный флаг, запись пробуждения подаётся через `PostQueuedCompletionStatus` лишь когда целевой цикл перешёл в состояние idle.
- Ленивое разрешение расширенных указателей: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` запрашиваются по семье адресов один раз в каждом цикле, результаты кэшируются, включая случаи сбоя. При инициализации через `XP1_IFS_HANDLES` обнаруживается поддержка каждой семьи адресов; при наличии выставляются `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` и `FILE_SKIP_SET_EVENT_ON_HANDLE`, синхронное завершение больше не подаёт записи.
- Управляемое получение: `tcp_recv_managed` сначала ждёт читаемости через `WSARecv` нулевой длины без занятия буфера; затем через `FIONREAD` считывается количество доступных байтов, по подсказке заимствуется ближайший класс размерности, и данные считываются одним разом.
- Сегментация и слияние UDP: `UDP_SEND_MSG_SIZE` обеспечивает сегментацию на стороне отправки (USO), не более 512 сегментов за раз, максимальный полезный负荷 IPv4 — 65507 байт, IPv6 — 65487 байт; `UDP_RECV_MAX_COALESCED_SIZE` включает слияние на стороне приёма (URO), `UDP_COALESCED_INFO` и класс трафика декодируются из контрольного буфера `WSAMSG` с проверкой границ. При принятии сокета `SIO_UDP_CONNRESET` отключает передачу ошибок ICMP «порт недостижим».
- Сокеты Unix-домена: потоковые сокеты `AF_UNIX` начиная с Windows 10; путь кодируется в UTF-8 и завершается NUL; пустые пути, абстрактные имена, внутренние NUL и пути, превышающие лимит, отклоняются. Клиент перед подключением привязывает трёхбайтовый пустой адрес. При `WSAEADDRINUSE` удаляется только устаревший файл сокета, который всё ещё является точкой переопределения и на пробную связь отвечает `WSAECONNREFUSED`.
- Файловые и каталожные примитивы: `IoRing` в Windows 11 обеспечивает позиционное чтение/запись и сброс; дописывание, операции с метаданными и ядра старых версий идут через Overlapped; блокирующие вызовы — открытие с таймаутом, изменение длины, перечисление каталога — передаются однопоточному `FsOffload`, запускаемому при первом использовании. `TransmitFile` передаёт диапазон файла в сокет, максимум 0x7FFF_FFFE байт за один вызов.

## Функциональные флаги

| Название флага | Активируется вместе | Новые возможности |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Пустой флаг по умолчанию | нет | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | нет | Реализации `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` |
| `tcp` | `net` | Реализация `TcpDriver`, подключение через `AcceptEx`/`ConnectEx`, векторная отправка/приём, управляемое получение |
| `udp` | `net` | Реализация `UdpDriver`, пакетная отправка/приём по 64 пакета, USO/URO, ECN |
| `uds` | `net` | Реализация `UdsDriver`, кодирование путей `AF_UNIX` и очистка устаревших путей |
| `fs` | нет | `WinFile`, `IoRingSummary`, реализация `FsDriver`, обнаружение `IoRing` и `FsOffload` |
| `signal` | нет | `WinSignal`, реализация `SignalDriver`, `simulate_ctrl_event` |

При одновременном включении `fs` и `tcp` `WinDriver` дополнительно реализует `SendFileDriver` и предоставляет `send_file_handle` и `send_file_raw` для передачи файла в сокет через `TransmitFile`.

## Структура файлов

- `src/lib.rs`: организация модулей, функциональные флаги и публичные экспорты корня crate.
- `src/error.rs`: `WinError` и преобразование в `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, таблица слотов, кэш адресов страниц и сборка с порта завершения.
- `src/topo.rs`: `WinTopo`, обнаружение групп процессоров и NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: трёхсостоянный флаг пробуждения и механизм `PostQueuedCompletionStatus`, реализация `WinWake`.
- `src/ioring.rs`: динамическая загрузка `IoRing`, `IoRingBridge`, `IoRingSummary` и ассоциация пакетов ожидания завершения.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, кэш расширений Winsock и кодирование адресов.
- `src/tcp.rs`: реализация `TcpDriver`, `AcceptEx`/`ConnectEx`, векторная отправка/приём, управляемое получение и `TransmitFile`.
- `src/udp.rs`: реализация `UdpDriver`, пакетная отправка/приём, управляющие сообщения USO/URO и попопавный откат.
- `src/uds.rs`: реализация `UdsDriver`, кодирование локальных адресов и очистка устаревших путей.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` и Overlapped-примитивы файлов.
- `src/signal.rs`: подписка на события консоли и `WinSignal`.
- `examples/wake_cancel.rs`: демонстрация пробуждения между потоками, вспомогательного дренирования, отложенной отправки и освобождения неиспользуемых ресурсов.

## Использование и интерфейс

Следующий полный исполняемый пример соответствует `examples/wake_cancel.rs`:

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

### Базовый драйвер и пробуждение между потоками

- `WinPlatform` реализует `Platform`; `probe_topo` возвращает `WinTopo`; `new_driver` создаёт `Rc<WinDriver>`, привязанный к текущему потоку, и `WinWake`, передаваемый между потоками; `WinDriver::new` эквивалентно доступно.
- `WinDriver` реализует `IoDriver`: `flush_submit` сначала дренирует вспомогательные источники и сигнальные доставки, при включённом `fs` дополнительно промывает кольцевую очередь; `submit_wait(None)` ждёт завершения, пробуждения или сигнала, `Some(d)` ограничивает длительность ожидания, нулевая длительность выполняет один неблокирующий сбор; `reclaim_idle` освобождает неиспользуемые страницы слотов, осиротевшие нагрузки и устаревшие слабые хуки; также предоставляются `has_dirty_reclaim`, `raw_poll_handle` и `local_wake`.
- `WinDriver` включает `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` и `nop_with_buf`; при включённом `net` дополнительно доступен `wsa_ext_query_cnt`.
- `AuxDrain::drain` возвращает количество обработанных за текущий проход записей. `submit_wait` дренирует зарегистрированные источники один раз перед входом в ядро и один раз после возврата, поэтому записи, добавленные из основного потока, не ждут таймера, а записи из других потоков поступают вместе с пробуждением.
- `WinWake` реализует `RemoteWake`; `wake` может вызываться из любого потока. После закрытия дескриптора вызов становится no-op; если целевой цикл выполняется или уже есть ожидающее уведомление, меняется только общий флаг, запись пробуждения подаётся лишь когда целевой цикл в состоянии idle. `post_cnt` считает количество доставок, реально вошедших в ядро.

### Обнаружение топологии и часы

- `WinTopo` реализует `Topology`, считывает ядра процессоров, NUMA-узлы и группы процессоров, фильтрует по доступным для процесса группам и сортирует `allowed_cpu_li` по узлу, физическому ядру и номеру. `pin_current` привязывает текущий поток через групповую привязку, `pin_verify` читает обратно номер группы и маску для проверки.
- `WinClock` реализует `Clock`; `now_ns` и `mono_now_ns` читают счётчик производительности; частота читается и кэшируется только при первом запросе, пересчёт использует 128-битное промежуточное значение для избежания переполнения.
- Модуль `platform` существует только в сборках для Windows; `IS_NATIVE` всегда истинный.

### Общие сокеты и буферы

Требуется включить флаг `net`.

- `UnboundSock` инкапсулирует дескриптор, ещё не привязанный к циклу, реализует `AsRawSocket` и `AsSocket`; семейство протокола и тип доступны через `domain` и `sock_type`; значение можно перемещать между потоками.
- `WinSock` — принятый циклом сокет; предоставляет `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` и `is_bound`, реализует `AsRawSocket`; при включённом `tcp` дополнительно реализует `AsKtlsFd`. При уничтожении сначала отменяются все ожидающие операции данного дескриптора, затем закрывается дескриптор.
- `WinBufPool` предоставляет `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` и `mapped_byte_cnt`; `WinManagedBuf` предоставляет `len`, `cap`, `is_empty`, `class`, `as_slice` и реализует `Deref<[u8]>` и `AsRef<[u8]>`.
- `WinDriver` реализует `NetDriver`, предоставляя `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` и `sock_close`. Все сокеты открываются в overlapped-режиме без наследования и устанавливаются в неблокирующий режим; при принятии сокет привязывается к порту данного цикла, и по `SockCfg` применяются повторное использование адреса, `TCP_NODELAY`, буферы отправки/приёма и `IPV6_V6ONLY`.

### Передача TCP

- При включённом флаге `tcp` `WinDriver` реализует `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`.
- `tcp_accept_unbound` принимает через `AcceptEx`; новый дескриптор открывается вне порта, его можно сначала переместить на другой процессор, а затем принять; `tcp_connect` и `tcp_connect_with` устанавливают соединение через `ConnectEx`, второй отправляет первый пакет вместе с рукопожатием.
- Векторная отправка/приём ограничена 16 встроенными `WSABUF`; при превышении данные перемещаются в кучу. `tcp_send_zc` идентичен `tcp_send` — overlapped-отдача сама по себе не копирует буфер вызывающего.
- `tcp_recv_managed` ждёт читаемости через `WSARecv` нулевой длины, после `FIONREAD` заимствует блок пула минимального размера по подсказке; если данные забираются другим получателем, блок пула возвращается и ожидание повторяется.
- При одновременном включении `fs` и `tcp` `WinDriver::send_file_handle` и `SendFileDriver::send_file_raw` переносят данные по частям через `TransmitFile`, максимум 0x7FFF_FFFE байт на часть; при досрочном окончании файла возвращается количество переданных байт.

### Пакетная обработка и сегментация UDP

Требуется включить флаг `udp`.

- `WinDriver` реализует `UdpDriver`, включающий синхронную настройку (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхронное одиночное и пакетное получение/отправку (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) и неблокирующие быстрые пути (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Максимум на пакет — 64 датаграмм, сегментная отправка — не более 512 сегментов. `gso_max_seg` читает `UDP_SEND_MSG_SIZE` для определения поддержки USO провайдером: при поддержке возвращается полный бюджет полезного负荷, иначе — 1; при ошибках неподдерживаемой сегментации или превышения лимита автоматически откатывается на попопавную отправку.
- `set_gro` включает слияние приёма через `UDP_RECV_MAX_COALESCED_SIZE`; недоступный провайдер игнорирует эту настройку. Контрольные буферы приёмных сообщений проверяются по длине и смещению поштучно; при усечении или повреждении декодирование останавливается.
- `set_tos_ecn` записывает `IP_TOS` для IPv4 и `IPV6_TCLASS` для IPv6; на стороне приёма из класса трафика, прикреплённого через `IP_RECVTOS` или `IPV6_RECVTCLASS`, берутся два младших бита как код ECN.
- При принятии датаграммного сокета `SIO_UDP_CONNRESET = FALSE` предотвращает проявление ICMP «порт недостижим» как `WSAECONNRESET` при последующем приёме; одновременно включается `IP_RECVTOS`, для IPv6 дополнительно `IPV6_RECVTCLASS` и `IP_RECVTOS`.

### Сокеты Unix-домена

Требуется включить флаг `uds`.

- `WinDriver` реализует `UdsDriver`, предоставляя `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` и `uds_shutdown`.
- Путь должен быть файловой путью, кодируемой в UTF-8; пустые пути, абстрактные имена с NUL в первом байте, внутренние NUL и длина, не вписывающаяся в `sun_path` вместе с завершающим NUL, отклоняются.
- Windows требует, чтобы целевой сокет `ConnectEx` имел локальный адрес, поэтому клиент сначала привязывает трёхбайтовый пустой адрес; `AcceptEx` при каждом приёме резервирует полное хранилище адресов обеих сторон и запас, требуемый документацией.
- При `WSAEADDRINUSE` в `uds_bind` проверяется данный пункт: удаляется и повторяется попытка только для файла сокета, который всё ещё является точкой переопределения и на пробную связь отвечает `WSAECONNREFUSED`; активные слушатели, обычные файлы, каталоги и символьные ссылки остаются без изменений.

### Файловые операции и отправка без копирования

Требуется включить флаг `fs`.

- `WinFile` реализует `AsRawHandle` и `Debug`. Дескриптор хранится как `Rc<OwnedHandle>`; каждая ожидающая операция держит собственную копию, после отмены future и уничтожения значения дескриптор закрывает последний владелец.
- `WinDriver` реализует `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, а также `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` и `file_write_at` при наличии возможности отправляются в `IoRing`; дописывание и неподдерживаемые дескрипторы файлов идут через Overlapped. `file_sync` в первую очередь использует кольцевой сброс, при сбое передаётся в `FsOffload`. `file_set_len` и `file_alloc` выполняются через `SetFileInformationByHandle` с `FileEndOfFileInfo` и `FileAllocationInfo` соответственно; второе только расширяет резервирование, но не сужает. `file_advise` не изменяет данные и сразу возвращает успех.
- `overlapped_read_at` и `overlapped_write_at` принудительно идут через порт завершения, что позволяет закрепить ветку отката на ядре, поддерживающем кольцо, для верификации. `fs_offload_pending_cnt` и `fs_offload_orphan_cnt` показывают количество незавершённых и отменённых, но не собранных задач.
- `FsOffload` запускается при первом блокирующем файловом вызове, однопоточно выполняет открытие, сброс, изменение длины, предварительное резервирование, метаданные и каталожные операции; задачи доставляются через канал, результат завершения и одно пробуждение возвращаются в цикл; при выходе цикла сначала закрывается канал, затем ожидается завершение потока.
- `ioring_info` возвращает `Option<IoRingSummary>`, где `version`, `sq_size`, `cq_size` а также `can_read`, `can_write`, `can_flush`, `can_cancel` описывают текущее кольцо; `ioring_sentinel_cnt` и `ioring_cqe_cnt` подсчитывают записи пробуждения и элементы завершения. При недоступности кольца все операции сохраняют откат на Overlapped.

### Сигналы консоли

Требуется включить флаг `signal`.

- `WinSignal` — дескриптор подписки на события консоли; `WinDriver` реализует `SignalDriver`: `signal_supported` возвращает `SignalSet::SHUTDOWN`, охватывая прерывание, выход, закрытие, отключение и завершение (`CTRL_CLOSE_EVENT` отображается как `SignalKind::Close`, `SignalKind::Hangup` доступен только в Unix и здесь возвращается как неподдерживаемый); `signal_open` проверяет запрашиваемое множество, `signal_next` ждёт следующую доставку. Дескриптор держит лишь слабую ссылку на свой цикл; после уничтожения цикла вызовы возвращают ошибку; использование дескриптора через драйвер другого цикла отклоняется; `signal_close` идемпотентно освобождает подписку. Перед открытием нового дескриптора собираются исторические доставки, события не дублируются на него.

### Кросс-сборка для не-Windows

Для не-Windows целевых платформ модули драйвера, сети, файлов и сигналов не компилируются; экспортируются только `WinError` и `From<WinError> for io::Error`, модуль `platform` также отсутствует. Благодаря этому верхний workspace может выполнять кросс-платформенную компиляцию и проверку в средах Linux, macOS и др.

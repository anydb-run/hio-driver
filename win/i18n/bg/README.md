[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Windows backend на runtime-а на hio, насочен към MSVC инструменталния комплект, реализиран директно въз основа на портове за завършване и `IoRing` на Windows 11, предоставящ топология на процесорни групи, междунитно будене, TCP, UDP, Unix домейн сокети и файлови примитиви за единствено-ядрен изпълнителен цикъл.

Портовете за завършване на Windows не разграничават типове събития – едно очакване едновременно може да събере множество записи за завършване. `hio_win` създава privatен порт с конкурентност 1 за всеки цикъл, концентрирайки изпращане, събиране и будене в същия ниш; при логически процесори над 64, afinитетът се кодира по процесорна група. Файловият слой на Windows 11 каналзира събитията за завършване на `IoRing` през `NtAssociateWaitCompletionPacket` в същия порт; по-стари ядра и неподдържани операции отстъпват към Overlapped.

## Основни характеристики

- Многупроцесорни групи: `WinTopo` прочита процесорни ядра, NUMA възли и afinитет на групи чрез `GetLogicalProcessorInformationEx` и филтрира процесорите, недостъпни за процеса, чрез `GetProcessGroupAffinity`; идентификаторът на CPU се кодира като `группа_no << 6 | бит_във_группата`, а разполагането извиква `SetThreadGroupAffinity`.
- Слотове за завършване с нулево разпределение: всяка операция в ход заема слот от 64 байта, подравнен по кешова линия; първите 32 байта точно покриват 64-битов `OVERLAPPED`, а адресът, върнат от ядрото, е адресът на слота; кеш на 4KB-страничен базов адрес разкрива адреса обратно към слота, а чужди или остарели адреси се отхвърлят директно без дефериране. Едно извикване на `GetQueuedCompletionStatusEx` събира максимум 256 записа.
- Будене без системно извикване: `WinWake` координира изпращача и целевия цикъл с тристоянен споделен флаг (активен, уведомен, свободен); когато целевият цикъл е активен или вече има изчаквано уведомление, се променя само атомарният флаг; само когато целта е прехванала в свободно състояние се изпраща запис за будене чрез `PostQueuedCompletionStatus`.
- Лениво разрешаване на разширени указатели: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` се изпитват по веднъж на адресно семейство в рамките на всеки цикъл и резултатите се кешират, включително провалите. При инициализацията се използва `XP1_IFS_HANDLES` за разпознаване на всяко адресно семейство; при поддръжка се задават `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` и `FILE_SKIP_SET_EVENT_ON_HANDLE`, така че синхронното завършване вече не изпраща записи.
- Управлявано получаване: `tcp_recv_managed` първо изчаква четимост с нулево-байтов `WSARecv`, без да заема буфер; после с `FIONREAD` прочита броя четими байтове, позаема най-близкия клас размери според подсказката и прочита всичко наведнъж.
- UDP сегментиране и сливане: `UDP_SEND_MSG_SIZE` осигурява сегментиране на изпращащата страна (USO), максимум 512 сегмента за едно извикване, горна граница за IPv4 натоварване 65 507 байта, за IPv6 – 65 487 байта; `UDP_RECV_MAX_COALESCED_SIZE` включва сливане на приемащата страна (URO); `UDP_COALESCED_INFO` и класът на трафика се декодират от контролните буфери на `WSAMSG` с проверка на граници. При приключване на сокета се изключва докладване на ICMP „порт недостъпен" чрез `SIO_UDP_CONNRESET`.
- Unix домейн сокети: `AF_UNIX` поток-сокети от Windows 10 нататък; пътищата се кодират в UTF-8 и завършват с NUL, отхвърлят се празни пътища, абстрактни имена, вътрешни NUL и прекалено дълги пътища; клиентът първо приключва трибайтов празен адрес преди свързване. При `WSAEADDRINUSE` се изтриват само остарели сокет-файлове, които все още са точки за пре-разрешаване и при които проучващо свързване върна `WSAECONNREFUSED`.
- Файлови и директорийни примитиви: `IoRing` на Windows 11 изпълнява позиционно четене/записване и изчистване; допишане, метаданни операции и по-стари ядра минават през Overlapped; блокиращи извиквания като отваряне с таймаут, промяна на дължина, изчисляване на директория се предават на едно-нишов `FsOffload`, стартирано при първа употреба. `TransmitFile` предава файлови интервали в сокет, горна граница на едно извикване 0x7FFF_FFFE байта.

## Функционални гейтове

| Име на функционалност | Свързано включване | Нови възможности |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| По подразбиране празна функционалност | Няма | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Няма | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, реализация на `NetDriver` |
| `tcp`      | `net`    | Реализация на `TcpDriver`, свързване чрез `AcceptEx`/`ConnectEx`, векторно предаване/приемане, управлявано получаване |
| `udp`      | `net`    | Реализация на `UdpDriver`, пакетно предаване/приемане от 64, USO/URO, ECN |
| `uds`      | `net`    | Реализация на `UdsDriver`, кодиране на `AF_UNIX` пътища и почистване на остарели пътища |
| `fs`       | Няма | `WinFile`, `IoRingSummary`, реализация на `FsDriver`, разпознаване на `IoRing` и `FsOffload` |
| `signal`   | Няма | `WinSignal`, реализация на `SignalDriver`, `simulate_ctrl_event` |

При едновременно включване на `fs` и `tcp`, `WinDriver` допълнително реализира `SendFileDriver` и предоставя `send_file_handle` и `send_file_raw`, като използва `TransmitFile` за прехвърляне от файл към сокет.

## Структура на файловете

- `src/lib.rs`: организация на модулите, функционални гейтове и публични експортни на корена на crate.
- `src/error.rs`: `WinError` и преобразуване към `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, таблица на слотовете, кеш на странични адреси и събиране от портове за завършване.
- `src/topo.rs`: `WinTopo`, разпознаване на процесорни групи и NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: тристоянен флаг за будност и будене чрез `PostQueuedCompletionStatus`, реализация на `WinWake`.
- `src/ioring.rs`: динамично зареждане на `IoRing`, `IoRingBridge`, `IoRingSummary` и асоциация на очакващи пакети за завършване.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, кеш на Winsock разширения и кодиране на адреси.
- `src/tcp.rs`: реализация на `TcpDriver`, `AcceptEx`/`ConnectEx`, векторно предаване/приемане, управлявано получаване и `TransmitFile`.
- `src/udp.rs`: реализация на `UdpDriver`, пакетно предаване/приемане, USO/URO контролни съобщения и пакетно отстъпване.
- `src/uds.rs`: реализация на `UdsDriver`, кодиране на локални адреси и почистване на остарели пътища.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` и Overlapped файлови примитиви.
- `src/signal.rs`: абонамент за конзолни събития и `WinSignal`.
- `examples/wake_cancel.rs`: демонстрация на междунитно будене, спомагателно изчистване, отложено изпращане и почистване на свободни ресурси.

## Използване и интерфейс

Следният пълно работещ пример съответства на `examples/wake_cancel.rs`:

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

### Базов драйвер и междунитно будене

- `WinPlatform` реализира `Platform`, `probe_topo` връща `WinTopo`, `new_driver` създава `Rc<WinDriver>`, обвързан на текущия ниш, и прехвърляемо между нишове `WinWake`; `WinDriver::new` е еквивалентно наличен.
- `WinDriver` реализира `IoDriver`: `flush_submit` първо изчиства спомагателните източници и доставките на сигнали, при включено `fs` допълнително изчиства пръстеновидната опашка; `submit_wait(None)` чака завършване, будене или сигнал, `Some(d)` ограничава времето за очакване, нулево време извършва едно нерегулярно събиране; `reclaim_idle` почиства свободни страници на слотове, сиротски натоварвания и изтекли слаби хъук; допълнително предлага `has_dirty_reclaim`, `raw_poll_handle` и `local_wake`.
- `WinDriver` по себе си предоставя `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` и `nop_with_buf`; при включено `net` се предоставя `wsa_ext_query_cnt`.
- `AuxDrain::drain` връща броя обработени елементи в настоящия кръг. `submit_wait` изчиства регистрираните източници веднъж преди влизане в ядрото и веднъж след връщането му, така че елементите, пушнати от основния ниш, не изчакват таймер, докато елементите от други нишове пристигат заедно с буденето.
- `WinWake` реализира `RemoteWake`, `wake` може да се извиква от всеки ниш. След затваряне на дръжката извикването става noop; когато целевият цикъл е активен или вече има изчаквано уведомление, се променя само споделеният флаг; само когато целта е свободна се изпраща запис за будене. `post_cnt` броя фактическите доставки, постигнали ядрото.

### Разпознаване на топологията и часовник

- `WinTopo` реализира `Topology`, прочита процесорни ядра, NUMA възли и процесорни групи, филтрира по наличните за процеса групи и сортира `allowed_cpu_li` по възел, физическо ядро, номер. `pin_current` закрепя текущия ниш с afinитет на групата, `pin_verify` прочита обратно номера на групата и маска за валидация.
- `WinClock` реализира `Clock`, `now_ns` и `mono_now_ns` четат брояча за производителност; честотата се прочита и кешира само при първо изпитване, преобразуването използва 128-битна междинна стойност за избягване на препълване.
- Модулът `platform` съществува само в Windows изграждане; `IS_NATIVE` е винаги вярно.

### Общи сокети и буфери

Изисква включена функционалност `net`.

- `UnboundSock` инкапсулира дескриптор, все още необърнат към някой цикъл, реализира `AsRawSocket` и `AsSocket`, позволява проверка на семейството и типа чрез `domain`, `sock_type` и може да се премества по стойност между нишове.
- `WinSock` е сокет, вече приключен от цикъл, предлага `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` и `is_bound`, реализира `AsRawSocket`; при включено `tcp` допълнително реализира `AsKtlsFd`. При разпадане първо се анулират всички операции в ход върху дръжката, после се затваря дескрипторът.
- `WinBufPool` предоставя `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` и `mapped_byte_cnt`; `WinManagedBuf` предоставя `len`, `cap`, `is_empty`, `class`, `as_slice` и реализира `Deref<[u8]>` и `AsRef<[u8]>`.
- `WinDriver` реализира `NetDriver`, предлагайки `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` и `sock_close`. Всички сокети се отварят наскралящащо, не-наследени и се задават като не-блокиращи; при приключване се обвързват към порта на текущия цикъл и според `SockCfg` се прилагат повторна употреба на адрес, `TCP_NODELAY`, предаващи/приемащи буфери и `IPV6_V6ONLY`.

### TCP предаване

- При включено `tcp`, `WinDriver` реализира `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` и `tcp_shutdown`.
- `tcp_accept_unbound` приема чрез `AcceptEx`; новият дескриптор се отваря извън порта и може да се премести на друго ядро преди приключване; `tcp_connect` и `tcp_connect_with` използват `ConnectEx` за установяване на връзка, последното изпраща първия пакет заедно с ръкостискането.
- Векторното предаване/приемане използва 16 вътрешни `WSABUF` като лимит; над това се премества в куп; `tcp_send_zc` е същото като `tcp_send` – наскралящото предаване по себе си вече не копира буфера на извикващата страна.
- `tcp_recv_managed` изчаква четимост с нулево-байтов `WSARecv`, прочита `FIONREAD` и после позаема най-малкия блок от пула според подсказката; ако данните са взети от друг читател, блока се връща в пула и се изчака отново.
- При едновременно включване на `fs` и `tcp`, `WinDriver::send_file_handle` и `SendFileDriver::send_file_raw` използват `TransmitFile` за по-блоково прехвърляне, лимит на блок 0x7FFF_FFFE байта; при преждевременно край на файла се връща броят изпратени байтове.

### UDP пакетизация и сегментиране

Изисква включена функционалност `udp`.

- `WinDriver` реализира `UdpDriver`, включително синхронна конфигурация (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхронно едно-пакетно и пакетно предаване/приемане (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) и не-блокиращи бързи пътища (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Лимит на пакет е 64 датаграми; сегментното предаване – максимум 512 сегмента. `gso_max_seg` прочита `UDP_SEND_MSG_SIZE`, за да определи дали доставчикът поддържа USO; при поддръжка връща цялостния бюджет за натоварване, в противен случай връща 1; грешки за неподдържано сегментиране или над лимит автоматично отстъпват към пакетно изпращане.
- `set_gro` превключва сливането на приема с `UDP_RECV_MAX_COALESCED_SIZE`; недостъпни доставчици игнорират тази настройка. Контролните буфери на приетите съобщения се валидират елемент по елемент за дължина и отместване; при предрезане или повреда декодирането спира.
- `set_tos_ecn` записва `IP_TOS` за IPv4 и `IPV6_TCLASS` за IPv6; приемащата страна взима двете ниски бита на придружаващия клас на трафика чрез `IP_RECVTOS` или `IPV6_RECVTCLASS` като ECN кодова точка.
- Датаграмните сокети при приключване използват `SIO_UDP_CONNRESET = FALSE`, за да предотвратят ICMP „порт недостъпен" да се прояви като `WSAECONNRESET` в последващите приемания; едновременно се включва `IP_RECVTOS`, за IPv6 допълнително `IPV6_RECVTCLASS` и `IP_RECVTOS`.

### Unix домейн сокети

Изисква включена функционалност `uds`.

- `WinDriver` реализира `UdsDriver`, предлагайки `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` и `uds_shutdown`.
- Пътят трябва да е файлов опис, кодируем в UTF-8; отхвърлят се празни пътища, абстрактни имена с NUL първи байт, вътрешни NUL и дължини, които с включения завършек NUL не попухват в `sun_path`.
- Windows изисква целевият сокет на `ConnectEx` първо да има локален адрес, затова клиентът приключва трибайтов празен адрес преди свързване; `AcceptEx` при всяко приемане резервира пълно съхранение на адреси за двете страни плюс резерв, изискван от документацията.
- `uds_bind` при `WSAEADDRINUSE` проверява записът: изтриват се и се опитват отново само сокет-файлове, които все още са точки за пре-разрешаване и при които проучващото свързване връща `WSAECONNREFUSED`; активни слушатели, обикновени файлове, директории и символични връзки остават нетронати.

### Файлови операции и предаване без копиране

Изисква включена функционалност `fs`.

- `WinFile` реализира `AsRawHandle` и `Debug`. Дръжката се пази като `Rc<OwnedHandle>`; всяка операция в ход държи собствен клон; след като future-ът е анулиран и стойността е хвърлена, последният държач я затваря.
- `WinDriver` реализира `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, както и `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` и `file_write_at` се подават в `IoRing`, когато е наличен; допишане и неподдържани файлови дръжки минават през Overlapped; `file_sync` предпочита пръстеново изчистване, при провал преминава към `FsOffload`; `file_set_len` и `file_alloc` използват `SetFileInformationByHandle` съответно с `FileEndOfFileInfo` и `FileAllocationInfo`, последната само разширява резервирането без да го намалява; `file_advise` не променя данните и директно връща успех.
- `overlapped_read_at` и `overlapped_write_at` принудително използват пътя през порта за завършване, което улеснява закрепване на отстъпващата клока на ядро, поддържащо пръстен, за верификация. `fs_offload_pending_cnt` и `fs_offload_orphan_cnt` наблюдават незавършените и анулираните, но несъбрани задачи.
- `FsOffload` стартира при първото блокиращо файлово извикване; единичен ниш изпълнява отваряне, синхронизация, промяна на дължина, предварително застрахване, метаданни и директорийни операции; задачите пристигат през канал, резултатът от завършването и едно будене се връщат в цикъла; при изход на цикъла първо се затваря каналът, после се изчака ниша.
- `ioring_info` връща `Option<IoRingSummary>`, където `version`, `sq_size`, `cq_size` и `can_read`, `can_write`, `can_flush`, `can_cancel` описват текущия пръстен; `ioring_sentinel_cnt` и `ioring_cqe_cnt` броят записи за будене и елементи на завършване. При недостъпен пръстен всички операции остават на Overlapped отстъпване.

### Конзолни сигнали

Изисква включена функционалност `signal`.

- `WinSignal` е дръжка за абонамент на конзолни събития; `WinDriver` реализира `SignalDriver`: `signal_supported` връща `SignalSet::SHUTDOWN`, покриващ прекъсване, изход, затваряне, разрегистриране и терминация (`CTRL_CLOSE_EVENT` се картографира в `SignalKind::Close`, `SignalKind::Hangup` се осигурява само от Unix и тук връща „неподдържано"); `signal_open` валидира поискания набор, `signal_next` изчаква следващата доставка. Дръжката само слабо референцира съответстващия цикъл; след унищожаване на цикъла извикването връща грешка; използването на дръжката през драйвер на друг цикъл се отхвърля; `signal_close` идемпотентно освобождава абонамента. Преди отваряне на нова дръжка първо се събират предишните доставки; събитията не се пресъздават върху нея.

### Крос-изграждане за не-Windows

При не-Windows цели не се компилират модулите за драйвер, мрежа, файлове и сигнали; експортират се само `WinError` и `From<WinError> for io::Error`, а модулът `platform` не съществува. Горният работен обхват така може да завърши кросплатформено компилиране и проверки в Linux, macOS и подобни среди.

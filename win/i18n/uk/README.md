[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Windows-бекенд рантайму hio, орієнтований на інструментарій MSVC, реалізований безпосередньо на базі портів завершення та `IoRing` Windows 11, що забезпечує окремому циклу виконання на ядро топологію процесорних груп, пробудження між потоками, TCP, UDP, Unix-доменні сокети та примітиви роботи з файлами.

Порти завершення в Windows не розрізняють типи подій: одне очікування одночасно збирає кілька записів завершення. `hio_win` створює для кожного циклу приватний порт з рівнем паралелізму 1, конструюючи надсилання, збирання та пробудження в одному потоці; коли логічних процесорів більше за 64, афінітність кодується за процесорними групами. Шар робочих систем на Windows 11 направляє події завершення `IoRing` у той самий порт через `NtAssociateWaitCompletionPacket`; на старіших ядрах та для непідтримуваних операцій відбувається відкриття на Overlapped.

## Основні особливості

- Кілька процесорних груп: `WinTopo` через `GetLogicalProcessorInformationEx` читає ядра процесорів, NUMA-вузли та афінітність груп, а також за допомогою `GetProcessGroupAffinity` фільтрує недоступні для процесу процесори; ідентифікатор CPU кодується як `номер_групи << 6 | біт_у_групі`, при розміщенні викликається `SetThreadGroupAffinity`.
- Безалокаційні слоти завершення: кожна активна операція займає 64-байтовий слот, вирівняний за кеш-рядком, перші 32 байти точно покривають 64-бітовий `OVERLAPPED`, адресу, яку повертає ядро, є адресою слота; кеш базових адрес сторінок 4КБ відновлює адресу до слота, чужі або застарілі адреси відкидаються безпосередньо без розшифрування. Одне викликання `GetQueuedCompletionStatusEx` збирає не більше 256 записів.
- Пробудження без системних викликів: `WinWake` координує відправника та цільовий цикл за допомогою спільного прапорця із трьома станами — запущено, повідомлено, вільно; якщо цільовий цикл запущений або вже має чекане повідомлення, змінюється лише атомарний прапорець, запис про пробудження надсилається через `PostQueuedCompletionStatus` лише тоді, коли ціль перейшла у стан простою.
- Ліниве розв'язування розширених вказівників: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` шукаються по родинці адрес в межах кожного циклу, результат кешується, помилки — також. Під ініціалізацією за допомогою `XP1_IFS_HANDLES` здійснюється опитування кожної родини адрес; при підтримці встановлюються `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` та `FILE_SKIP_SET_EVENT_ON_HANDLE`, синхронне завершення більше не надсилає записів.
- Кероване отримання: `tcp_recv_managed` спершу виконує нульобайтове `WSARecv`, щоб чекати на читність, не виділяючи буфер; потім через `FIONREAD` читає кількість доступних для читання байтів, запозичує найближчий клас розміру за підказкою та читає за один раз.
- Розподіл та об'єднання UDP: `UDP_SEND_MSG_SIZE` забезпечує сегментацію на стороні відправника (USO), не більше 512 сегментів на виклик, максимум вантажу для IPv4 — 65507 байтів, для IPv6 — 65487 байтів; `UDP_RECV_MAX_COALESCED_SIZE` вмикає об'єднання на стороні отримувача (URO), `UDP_COALESCED_INFO` та клас трафіку декодуються з контрольних буферів `WSAMSG` з перевіркою меж. При приєднанні сокету за допомогою `SIO_UDP_CONNRESET` вимикається повідомлення про ICMP-недоступність порту.
- Unix-доменні сокети: потокові сокети `AF_UNIX` починаючи з Windows 10, шлях кодується в UTF-8 і завершується NUL; порожні шляхи, абстрактні імені, внутрішні NUL та довжина, що не вміщується в `sun_path` разом із завершальним NUL, відхиляються; клієнт перед підключенням спочатку прив'язує трибайтову порожню адресу. При `WSAEADDRINUSE` видаляються лише застарілі файли сокетів, які залишаються точками повторного аналізу, і проєктне підключення до яких повертає `WSAECONNREFUSED`.
- Примітиви файлів і каталогів: `IoRing` у Windows 11 виконує позиційні читання/записи та витісання; дописування, метадані та старі ядра — через Overlapped; блокуючі виклики (отримання з таймаутом, зміна довжини, перелік каталогу) делеговані однопоточному `FsOffload`, що стартує за першим використанням. `TransmitFile` передає ділянку файлу в сокет, максимум за один виклик — 0x7FFF_FFFE байтів.

## Перемикання функцій

| Назва функції | Увімковує разом | Нові можливості |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Функція за замовчуванням (порожня) | Неє | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Неє       | Реалізація `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` |
| `tcp`      | `net`    | Реалізація `TcpDriver`, підключення через `AcceptEx`/`ConnectEx`, векторний обмін даними, кероване отримання |
| `udp`      | `net`    | Реалізація `UdpDriver`, пакетний обмін до 64 пакетів, USO/URO, ECN |
| `uds`      | `net`    | Реалізація `UdsDriver`, кодування шляхів `AF_UNIX` та очищення застарілих шляхів |
| `fs`       | Неє       | Реалізація `WinFile`, `IoRingSummary`, `FsDriver`, опитування `IoRing` та `FsOffload` |
| `signal`   | Неє       | Реалізація `WinSignal`, `SignalDriver`, `simulate_ctrl_event` |

При одночасному увімкненні `fs` та `tcp` `WinDriver` додатково реалізує `SendFileDriver` і надає `send_file_handle` та `send_file_raw` для передачі файлів у сокети через `TransmitFile`.

## Структура файлів

- `src/lib.rs`: організація модулів, перемикання функцій та публічні експорти на рівні кореня crate.
- `src/error.rs`: `WinError` та конвертація в `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, таблиця слотів, кеш адрес сторінок та збирання портів завершення.
- `src/topo.rs`: `WinTopo`, опитування процесорних груп та NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: тристановий прапорець пробудження та пробудження через `PostQueuedCompletionStatus`, реалізація `WinWake`.
- `src/ioring.rs`: динамічне завантаження `IoRing`, `IoRingBridge`, `IoRingSummary` та асоціація пакетів очікування завершення.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, кеш розширень Winsock та кодування адрес.
- `src/tcp.rs`: реалізація `TcpDriver`, `AcceptEx`/`ConnectEx`, векторний обмін даними, кероване отримання та `TransmitFile`.
- `src/udp.rs`: реалізація `UdpDriver`, пакетний обмін даними, контрольні повідомлення USO/URO та відкриття на поканальне надсилання.
- `src/uds.rs`: реалізація `UdsDriver`, кодування локальних адрес та очищення застарілих шляхів.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` та примітиви Overlapped для файлів.
- `src/signal.rs`: підписка на консольні події та `WinSignal`.
- `examples/wake_cancel.rs`: демонстрація пробудження між потоками, допоміжного спорожнення, поступового надсилання та звільнення вільних ресурсів.

## Використання та інтерфейс

Нижче наведено повний робочий приклад, що відповідає `examples/wake_cancel.rs`:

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

### Базовий драйвер та пробудження між потоками

- `WinPlatform` реалізує `Platform`, `probe_topo` повертає `WinTopo`, `new_driver` створює `Rc<WinDriver>`, прив'язане до поточного потоку, та `WinWake`, що може передаватися між потоками; `WinDriver::new` — еквівалентний варіант.
- `WinDriver` реалізує `IoDriver`: `flush_submit` спочатку спорожнює допоміжні джерела та доставки сигналів, при увімкненому `fs` — витісняє кільцеву чергу; `submit_wait(None)` чекає на завершення, пробудження або сигнал, `Some(d)` обмежує тривалість очікування, нульова тривалість виконує лише одне неблокуюче збирання; `reclaim_idle` звільняє вільні сторінки слотів, сиротні навантаження та застарілі слабкі гачки; також надає `has_dirty_reclaim`, `raw_poll_handle` та `local_wake`.
- `WinDriver` вбудовано надає `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` та `nop_with_buf`; при увімкненому `net` додатково — `wsa_ext_query_cnt`.
- `AuxDrain::drain` повертає кількість оброблених записів цього раунду. `submit_wait` спорожнює зареєстровані джерела один раз перед входом у ядро та один раз після повернення, тому записи, надіслані ядровим потоком, не чекають таймера, а записи з інших потоків прибувають разом із пробудженням.
- `WinWake` реалізує `RemoteWake`, `wake` можна викликати з будь-якого потоку. Після закриття дескриптора виклики стають нетивими; якщо ціль запущена або вже має чекане повідомлення, змінюється лише спільний прапорець; запис про пробудження надсилається, лише коли ціль у стані простою. `post_cnt` рахує кількість надісланих записів, що фактично увійшли в ядро.

### Опитування топології та годинник

- `WinTopo` реалізує `Topology`, читає ядра процесорів, NUMA-вузли та процесорні групи, фільтрує за групами, доступними процесові, та сортує `allowed_cpu_li` за вузлом, фізичним ядром та номером. `pin_current` прив'язує поточний потік через афінітність групи, `pin_verify` читає назад номер групи та маску для перевірки.
- `WinClock` реалізує `Clock`; `now_ns` та `mono_now_ns` читають лічильник продуктивності; частота зчитується лише при першому запиті та кешується, перетворення використовує 128-бітове проміжне значення для уникнення переповнення.
- Модуль `platform` існує лише в Windows-сборках, `IS_NATIVE` завжди дорівнює true.

### Універсальні сокети та буфери

Потребує увімкненої функції `net`.

- `UnboundSock` інкапсулює дескриптор, що ще не належить жодному циклу, реалізує `AsRawSocket` та `AsSocket`, дозволяє перевірити родину протоколів і тип через `domain` та `sock_type`, може передаватися за значенням між потоками.
- `WinSock` — це сокет, уже приєднаний до циклу; надає `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` та `is_bound`, реалізує `AsRawSocket`; при увімкненому `tcp` додатково реалізує `AsKtlsFd`. Під час знищення спочатку скасовуються всі активні операції для цього дескриптора, потім дескриптор закривається.
- `WinBufPool` надає `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` та `mapped_byte_cnt`; `WinManagedBuf` надає `len`, `cap`, `is_empty`, `class`, `as_slice` та реалізує `Deref<[u8]>` і `AsRef<[u8]>`.
- `WinDriver` реалізує `NetDriver`, надає `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` та `sock_close`. Усі сокети відкриваються в режимі overlap з флагом non-inheritable та встановлюються в неблокуючий режим; при приєднанні прив'язуються до порту поточного циклу, за `SockCfg` застосовуються повторне використання адрес, `TCP_NODELAY`, буфери надсилання/отримання та `IPV6_V6ONLY`.

### TCP-транспорт

- При увімкненій функції `tcp` `WinDriver` реалізує `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` та `tcp_shutdown`.
- `tcp_accept_unbound` отримує через `AcceptEx`, новий дескриптор відкривається поза портом і може бути спочатку переміщений на інше ядро перед приєднанням; `tcp_connect` та `tcp_connect_with` встановлюють з'єднання через `ConnectEx`, останній відсилає перший пакет разом із рукостисканням.
- Векторний обмін даними обмежений 16 вбудованими записами `WSABUF`, за межами — перехід у кучу; `tcp_send_zc` ідентичний `tcp_send` — перекладений запис сам по собі не копіює буфер викликача.
- `tcp_recv_managed` чекає на читність через нульобайтове `WSARecv`, читає `FIONREAD`, потім запозичує найменший блок пула за підказкою; якщо дані вже взяті іншим читачем, блок пула повертається та очікування поновлюється.
- При одночасно увімкнених `fs` та `tcp` `WinDriver::send_file_handle` та `SendFileDriver::send_file_raw` використовують `TransmitFile` для передачі частинами, максимум на частину — 0x7FFF_FFFE байтів; якщо файл завершується заздалегідь, повертається кількість надісланих байтів.

### Пакетна обробка та сегментація UDP

Потребує увімкненої функції `udp`.

- `WinDriver` реалізує `UdpDriver`, включаючи синхронну конфігурацію (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхронний одно- та пакетний обмін даними (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) та неблокуючі швидкі шляхи (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Максимум на пакет — 64 датаграм, сегментоване надсилання до 512 сегментів. `gso_max_seg` читає `UDP_SEND_MSG_SIZE`, щоб перевірити підтримку USO постачальником; якщо підтримується, повертає повний бюджет вантажу, інакше — 1; помилки від несправності сегментації або перевищення межі автоматично повертаються на поканальне надсилання.
- `set_gro` вмикає об'єднання отримання через `UDP_RECV_MAX_COALESCED_SIZE`; недоступні постачальники ігнорують цей параметр. Контрольні буфери отриманих повідомлень перевіряються по кожному запису за довжиною та зсувом; обрив або пошкодження припиняє декодування.
- `set_tos_ecn` записує `IP_TOS` для IPv4 та `IPV6_TCLASS` для IPv6; отримувач бере два молодші біти класу трафіку з `IP_RECVTOS` або `IPV6_RECVTCLASS` як кодову точку ECN.
- Датаграмні сокети при приєднанні встановлюють `SIO_UDP_CONNRESET = FALSE`, щоб ICMP-недоступність порту не проявлялася як `WSAECONNRESET` у подальших отриманнях; одночасно вмикається `IP_RECVTOS`, для IPv6 додатково `IPV6_RECVTCLASS` та `IP_RECVTOS`.

### Unix-доменні сокети

Потребує увімкненої функції `uds`.

- `WinDriver` реалізує `UdsDriver`, надає `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` та `uds_shutdown`.
- Шлях має бути файловою системою, що кодується в UTF-8; порожні шляхи, абстрактні імені з початковим NUL, внутрішні NUL та довжина, що не вміщується в `sun_path` разом із завершальним NUL, — все відхиляється.
- Windows вимагає, щоб цільовий сокет `ConnectEx` спочатку мав локальну адресу, тому клієнт прив'язує трибайтову порожню адресу; `AcceptEx` при кожному отриманні резервує повне сховище адрес для обох сторін із задокументованим запасом.
- При зустрічі `WSAEADDRINUSE` в `uds_bind` перевіряється запис: видаляються лише файли сокетів, які залишаються точками повторного аналізу, і проєктне підключення до яких повертає `WSAECONNREFUSED`; активні слухачі, звичайні файли, каталоги та символічні посилання лишаються незмінними.

### Файлові операції та передача без копіювання

Потребує увімкненої функції `fs`.

- `WinFile` реалізує `AsRawHandle` та `Debug`. Дескриптор зберігається як `Rc<OwnedHandle>`, кожна активна операція тримає власну копію; після скасування future та знищення значення останній тримач закриває його.
- `WinDriver` реалізує `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, а також `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` та `file_write_at` при наявності надсилаються до `IoRing`; дописування та непідтримувані дескриптори файлів відкриваються на Overlapped; `file_sync` переважно використовує витісання кільця, за невдачею передається `FsOffload`; `file_set_len` та `file_alloc` виконуються через `SetFileInformationByHandle` з `FileEndOfFileInfo` та `FileAllocationInfo` відповідно, останній лише розширює резервування без звуження; `file_advise` не змінює дані, повертає успіх безпосередньо.
- `overlapped_read_at` та `overlapped_write_at` примусово використовують шлях через порт завершення, що полегшує закріплення відкриття на ядрі з підтримкою кільця для перевірки. `fs_offload_pending_cnt` та `fs_offload_orphan_cnt` спостерігають незавершені та скасовані, але незібрані завдання.
- `FsOffload` стартує за першим блокуючим файльовим викликом, однопотічно виконує відкриття, синхронізацію, зміну довжини, попереднє резервування, метадані та каталоги; завдання надходять через канал, результати завершення та пробудження повертаються в цикл; при виході циклу канал закривається першим, потім очікується завершення потоку.
- `ioring_info` повертає `Option<IoRingSummary>`, де `version`, `sq_size`, `cq_size` та `can_read`, `can_write`, `can_flush`, `can_cancel` описують поточне кільце; `ioring_sentinel_cnt` та `ioring_cqe_cnt` рахують записи про пробудження та елементи завершення. Якщо кільце недоступне, всі операції лишаються на відкритті Overlapped.

### Консольні сигнали

Потребує увімкненої функції `signal`.

- `WinSignal` — це дескриптор підписки на консольні події, `WinDriver` реалізує `SignalDriver`: `signal_supported` повертає `SignalSet::SHUTDOWN`, що покриває переривання, завершення, закриття, вихід з сесії та термінацію (`CTRL_CLOSE_EVENT` відповідає `SignalKind::Close`, `SignalKind::Hangup` надається лише Unix, тут повертається «непідтримується»); `signal_open` перевіряє запитуваний набір, `signal_next` чекає наступну доставку. Дескриптор лише слабко посилкається на власний цикл; після знищення циклу виклики повертають помилку; використання дескриптора через драйвер іншого циклу відхиляється, `signal_close` ідемпотентно звільняє підписку. Перед відкриттям нового дескриптора спочатку збираються попередні доставки; події не повторюються на ньому.

### Кросплатформна збірка без Windows

На цілях поза Windows модулі драйвера, мережі, файлів та сигналів не компілюються; експортується лише `WinError` та `From<WinError> for io::Error`, модуль `platform` також відсутній. Це дає верхнім робочим просторам можливість завершувати кросплатформну компіляцію та перевірки в середовищах Linux, macOS тощо.

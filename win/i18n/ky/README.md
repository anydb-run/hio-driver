[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio runtime-инин Windows бекени, MSVC курал чынжысына багытталган, түз аякташуу порттору менен Windows 11 `IoRing` негизинде иштелип чыккан, бир ядролук аткаруу циклине процессор тобунун түйүнүгүн, тирелер аралык ойгонтурууну, TCP, UDP, Unix аймактык сокеттерди жана файл примитивдерин сунуштайт.

Windows-тун аякташуу порттору окуя түрүн айырбалабайт, бир күтүүдө бир нече аякташуу жазууну бир убакта жугууга болот. `hio_win` ар бир цикл үчүн бир убакта 1 параллелдүүлүгү бар приваттук порт түзөт, жөнөтүү, жугуу жана ойгонтурууну бир тиреге топтойт; логикалык процесорлор 64дөн ашканда, аффинизация процессор тобу боюнча коддолот. Файл катмары Windows 11-де `IoRing`-дин аякташуу окуяларын `NtAssociateWaitCompletionPacket` аркылуу ошол эле портко кийизет, байыркы ядролор жана колдоого алынбаган амалдар Overlapped-ке кайтышат.

## Негизги өзгөчөлүктөр

- Көп процессор тобу: `WinTopo` `GetLogicalProcessorInformationEx` аркылуу процессор ядролорун, NUMA түйүндөрүн жана тобу аффинизациясын окуйт, ошондой эле `GetProcessGroupAffinity` менен процесске колдонула албаган процесорлорду сүзөт; CPU идентификатору `тобу_нөмүрү << 6 | топ_ички_бит` түрүндө коддолот, жайгаштырганда `SetThreadGroupAffinity` чакырылат.
- Нөл бөлүү аякташуу жазуулары: ар бир жүрүшкөн амал 64 байт, кэш жолуна караңгактандырылган жазууну ээлейт, алгачкы 32 байт так 64 биттик `OVERLAPPED`-ти камтыйт, ядродон кайткан дарек - жазуунун дареги; 4KB бет негизи кэши даректи жазууга чечет, бөтөн же мөөнөтү өткөн даректер түздөн-түз ыргытылып дефэрэнс жасалбайт. Бир `GetQueuedCompletionStatusEx` көбү менен 256 жазууну жугат.
- Системалык чакыруусуз ойгонтуруу: `WinWake` жүрүү, билдирүү жасалган, бош - үч абалдуу орток белги аркылуу жөнөтүүчү менен максат циклин координатат; максат цикли жүрүшүндө же күтүүдө билдирүү болсо болгону атомдук белгини өзгөртөт, максат бош абалга киргенде гана `PostQueuedCompletionStatus` менен ойгонтуруу жазуусун жөнөтөт.
- Кеңейтилген көрсөткүчтөрдү кечирүү чечүү: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` - баары дарек үйү боюнча ар бир цикл ичинде бир жолу суранып натыйжаны кэшке сактайт, кыйлоолук да кэшке сакталат. Баштоо учурунда `XP1_IFS_HANDLES` аркылуу ар бир дарек үйү сыналат, колдоого алынганда `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` жана `FILE_SKIP_SET_EVENT_ON_HANDLE` коюлат, синхрондук аяктоолор кайра жазууну жөнөтпөйт.
- Башкаруу алуу: `tcp_recv_managed` алгач нөл байт `WSARecv` менен окууга даяр болгону күтөт, буферди ээлемейт; андан соң `FIONREAD` менен окула турган байт санын аныктап, кезектеги эң жакын өлчөм класын эмитет, бир жолу окуйт.
- UDP сегментация жана бириктирүү: `UDP_SEND_MSG_SIZE` жөнөтүү тарап сегментациясын (USO) камсыздайт, бир жолу көбү менен 512 сегмент, IPv4 жүктүн жогорку чектери 65507 байт, IPv6 үчүн 65487 байт; `UDP_RECV_MAX_COALESCED_SIZE` кабыл алуу тарап бириктирүүнү (URO) ачат, `UDP_COALESCED_INFO` жана трафик класы `WSAMSG` контролдук буферинен чектери текшерүү менен декоддолот. Сокет ысымдалганда `SIO_UDP_CONNRESET` аркылуу ICMP порт жеткиликсиз катасын билдирүү өчүрүлөт.
- Unix аймактык сокеттер: Windows 10дан баштап `AF_UNIX` агымы сокеттери, жол UTF-8 кодоо менен NUL менен аяктайт, бош жолду, абстракттуу аталышты, ички NULду жана ашыкча узун жолду четтетет; клиент байланышканга чейин үч байт бош даректи ысындайт. `WSAEADDRINUSE` болсо болгону дагы реанализизация чекити болуп жаткан жана сыноо байланышы `WSAECONNREFUSED` кайтарган эски сокет файлдары гана жок кылынат.
- Файл жана каталог примитивдери: Windows 11-дин `IoRing`-и даректелген окуу-жазуу жана жаңылоону камсыздайт, кошуу жазуу, метамаалымат амалдары жана байыркы ядролор Overlapped-тен өтөт; ачуу убактысы өткөн жолдор, узундукту өзгөртүү, каталогдорду санашуу сыяктуу блоктоочу чакыруулар биринчи колдонулганда ишке киргизилген бир тирири `FsOffload`-ка тапшырылат. `TransmitFile` файл интервалын сокетко жөнөтөт, бир жолу жогорку чекити 0x7FFF_FFFE байт.

## Функцияларды башкаруу

| Функция аталышы     | Байланышты ачуу | Жаңы мүмкүнчүлүк |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Болжолдуу функция | Жок | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Жок | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` иштелими |
| `tcp`      | `net`    | `TcpDriver` иштелими, `AcceptEx`/`ConnectEx` байланыш, вектордук жөнөтүү-кабыл алуу, башкаруу алуу |
| `udp`      | `net`    | `UdpDriver` иштелими, 64 пакеттик топтук жөнөтүү-кабыл алуу, USO/URO, ECN |
| `uds`      | `net`    | `UdsDriver` иштелими, `AF_UNIX` жол кодоосу жана эски жолду кайра жугуу |
| `fs`       | Жок | `WinFile`, `IoRingSummary`, `FsDriver` иштелими, `IoRing` сыноосу жана `FsOffload` |
| `signal`   | Жок | `WinSignal`, `SignalDriver` иштелими, `simulate_ctrl_event` |

Бир убакта `fs` жана `tcp` ачылганда, `WinDriver` кошумча `SendFileDriver` иштейт жана `send_file_handle` менен `send_file_raw` берет, `TransmitFile` аркылуу файлдан сокетко өткөрүүнү аткарат.

## Файл жайгашуусу

- `src/lib.rs`: модуль уюшу, функцияларды башкаруу жана crate тамыры ачык экспорттору.
- `src/error.rs`: `WinError` жана `io::Error`-га өтүү.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, жазуулар таблицасы, бет дарек кэши жана аякташуу портун жугуу.
- `src/topo.rs`: `WinTopo`, процессор тобу жана NUMA сыноосу, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: үч абалдуу ойгон белгиси жана `PostQueuedCompletionStatus` ойгонтуруу, `WinWake` иштелими.
- `src/ioring.rs`: `IoRing` динамдык жүктөө, `IoRingBridge`, `IoRingSummary` жана күтүү аякташуу пакетин айкалыштыруу.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock кеңейтүү кэши жана дарек кодоосу.
- `src/tcp.rs`: `TcpDriver` иштелими, `AcceptEx`/`ConnectEx`, вектордук жөнөтүү-кабыл алуу, башкаруу алуу жана `TransmitFile`.
- `src/udp.rs`: `UdpDriver` иштелими, топтук жөнөтүү-кабыл алуу, USO/URO контролдук билдирүүлөр жана пакеттик кайтуу.
- `src/uds.rs`: `UdsDriver` иштелими, жергиликтүү дарек кодоосу жана эски жолду кайра жугуу.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` жана Overlapped файл примитивдери.
- `src/signal.rs`: консоль окуяларын жазылуу жана `WinSignal`.
- `examples/wake_cancel.rs`: тирелер аралык ойгонтуруу, жардамчы жугуу, убактылуу жөнөтүү жана бош жугуу көрсөтмөсү.

## Колдонуу жана интерфейстер

Төмөндөгү толук иштесе болгон мисал `examples/wake_cancel.rs` менен дал келет:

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

### Негизги драйвер жана тирелер аралык ойгонтуруу

- `WinPlatform` `Platform` иштейт, `probe_topo` `WinTopo` кайтарады, `new_driver` учурдагы тиреге байланган `Rc<WinDriver>` жана тирелер аралык өткөрүлгөн `WinWake` түзөт; `WinDriver::new` теңдеш колдонууга ыңгайлуу.
- `WinDriver` `IoDriver` иштейт: `flush_submit` алгач жардамчы булактарды жана сигнал жөнөтүүлөрдү бошотот, `fs` ачылганда алсымдык кызматты тазалайт; `submit_wait(None)` аяктоо, ойгонтуруу же сигнал болгонго чейин күтөт, `Some(d)` күтүү убактысын чектейт, нөл убакыт бир жолу блоктобогон жугууну гана жасайт; `reclaim_idle` бош жазуу беттерин, жетим жүктөрдү жана мөөнөтү өткөн алсым гырактарды жугат; кошумча `has_dirty_reclaim`, `raw_poll_handle` жана `local_wake` берет.
- `WinDriver` өзүнчө `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` жана `nop_with_buf` берет; `net` ачылганда `wsa_ext_query_cnt` кошулат.
- `AuxDrain::drain` бул мезгилде иштелген кирүү санын кайтарады. `submit_wait` ядрога киргенге чейин жана кайтканда катталган булактарды ар биринен бир жолу бошотот, ошондуктан негизги тире ийген кирүүлөр таймерди күтпөстөн жетет, башка тирелер ийген кирүүлөр ойгонтуруу менен бирге жетет.
- `WinWake` `RemoteWake` иштейт, `wake` каалаган тиреде чакырыла турат. Кол жабылгандан кийин чакыруу боштукка айланат; максат цикли жүрүшүндө же күтүүдө билдирүү болсо болгону орток белгини өзгөртөт, максат бош болгондо гана ойгонтуруу жазуусун жөнөтөт. `post_cnt` чындык менен ядрога кирген жөнөтүүлөрдү эсептейт.

### Түйүнүк сыноосу жана саат

- `WinTopo` `Topology` иштейт, процессор ядролорун, NUMA түйүндөрүн жана процессор топтомун окуп, процесске жеткилик жетимдер боюнча сүзөт, жана түйүн, физикалык ядро, нөмөр боюнча `allowed_cpu_li`-ни иреттейт. `pin_current` тобу аффинизациясы менен учурдагы тирени байлайт, `pin_verify` тобу нөмөрүн жана масканы кайра окуп текшерет.
- `WinClock` `Clock` иштейт, `now_ns` жана `mono_now_ns` экөө тең ишмердүүлүк эсептегин окуйт; жыштык болгону биринчи сурамда окуп кэшке сакталат, которуу 128 биттик орто маани менен аткарылып, ташууну болтурган.
- `platform` модулу болгону Windows курамдарында гана бар, `IS_NATIVE` дайым чын.

### Жалпы сокеттер жана буферлер

`net` функциясын ачуу керек.

- `UnboundSock` дагы циклге таандык эмес дескрипторду камтыйт, `AsRawSocket` жана `AsSocket` иштейт, `domain`, `sock_type` менен протокол үйүн жана түрүн көрүүгө болот, тирелер аралык маани боюнча өткөрүлөт.
- `WinSock` - цикл тараптан ысымдалган сокет, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` жана `is_bound` берет, `AsRawSocket` иштейт; `tcp` ачылганда кошумча `AsKtlsFd` иштейт. Жок кылганда алгач ошол колдун жүрүшкөн баардык амалдарын убактысыз жыйынтыктайт, андан соң дескрипторду жабыт.
- `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` жана `mapped_byte_cnt` берет; `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` берет жана `Deref<[u8]>` менен `AsRef<[u8]>` иштейт.
- `WinDriver` `NetDriver` иштейт, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` жана `sock_close` берет. Баардык сокеттер ортолук, мурастары эмес түрдө ачылып блоктобогонго коюлат; ысымдаганда ушул циклдин портко байланып, `SockCfg` боюнча дарек кайра колдонуу, `TCP_NODELAY`, жөнөтүү-кабыл алуу буферлери жана `IPV6_V6ONLY` колдонулат.

### TCP жөнөтүү

- `tcp` функциясы ачылганда, `WinDriver` `TcpDriver` иштейт: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` жана `tcp_shutdown`.
- `tcp_accept_unbound` `AcceptEx` менен кабыл алат, жаңы дескриптор порттон тышкарда ачылып, башка ядролорго өткөрүп андан ысымдаганга болот; `tcp_connect` жана `tcp_connect_with` `ConnectEx` менен байланыш түзөт, экинчиси биринчи пакети кол туш менен бирге жөнөтөт.
- Вектордук жөнөтүү-кабыл алуу 16 ички `WSABUF` чегинде, андан ашканда жепке көчүрүлөт; `tcp_send_zc` `tcp_send`-ге окшош, ортолук жөнөтүү өзү колдонуучу буферин көчүрбөйт.
- `tcp_recv_managed` нөл байт `WSARecv` менен окууга даяр болгону күтөт, `FIONREAD` окуганда кезектеги эң кичине өлчөмдүү пул блокун эмитет; маалымат башка окуучу тараптан алынганда пул блокту кайтарып кайра күтөт.
- `fs` жана `tcp` бир убакта ачылганда, `WinDriver::send_file_handle` жана `SendFileDriver::send_file_raw` `TransmitFile` менен блоктош өткөрөт, бир блок жогорку чекити 0x7FFF_FFFE байт; файл эрте аяктаганда жөнөтүлгөн байт санын кайтарады.

### UDP топтук иштеш жана сегментация

`udp` функциясын ачуу керек.

- `WinDriver` `UdpDriver` иштейт, синхрондук конфигурация (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхрондук бир пакет жана топтук жөнөтүү-кабыл алуу (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) жана блоктобогон тез жол (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) камтыйт.
- Бир топтук көбү менен 64 датаграмма, сегменттеген жөнөтүү көбү менен 512 сегмент. `gso_max_seg` `UDP_SEND_MSG_SIZE` окуп пайда берүүчү USO-ду колдошубузду аныктайт, колдошкондо бүт жүк бюджетын кайтарады, жок болсо 1; сегментация колдоого алынбаган же чектен ашкан каталар автоматтык түрдө пакеттик жөнөтүүгө кайтат.
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE` менен кабыл алуу бириктирүүнү калыптат; жеткиликсиз пайда берүүчүлөр бул коюуну эске албайт. Кабыл алуу билдирүүсүнүн контролдук буферлери узундугу жана офсети боюнча ар бирин текшерип, кесилген же бузулганда декодоо токтойт.
- `set_tos_ecn` IPv4 үчүн `IP_TOS` жазат, IPv6 үчүн `IPV6_TCLASS` жазат; кабыл алуучу тарап `IP_RECVTOS` же `IPV6_RECVTCLASS` кошкон трафик класынан төмөнкү эки битти ECN коду катары алат.
- Датаграмма сокеттери ысымдалганда `SIO_UDP_CONNRESET = FALSE` менен ICMP порт жеткиликсиздин кийинки кабыл алууда `WSAECONNRESET` катары көрүнүшүнө тоскоол болот; ошондой эле `IP_RECVTOS` ачылат, IPv6 үчүн кошумча `IPV6_RECVTCLASS` жана `IP_RECVTOS` ачылат.

### Unix аймактык сокеттер

`uds` функциясын ачуу керек.

- `WinDriver` `UdsDriver` иштейт, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` жана `uds_shutdown` берет.
- Жол UTF-8 кодоого ыңгайлуу файлдагы системанын жолу болушу керек; бош жол, биринчи байты NUL болгон абстракттуу аталыш, ички NUL жана аяктоочу NUL менен бирге `sun_path`-ка кийилбеген узундуктар четтетилет.
- Windows `ConnectEx` максат сокетинде жергиликтүү дарек болушун талап кылат, ошондуктан клиент алгач үч байт бош даректи ысындайт; `AcceptEx` ар кабыл алууда эки тараптын толук дарек сактоосун жана документтешүү талап кылган кошууну резервдейт.
- `uds_bind` `WSAEADDRINUSE` кездешкенде ошол кирүүнү текшерет: дагы реанализизация чекити болуп жаткан жана сыноо байланышы `WSAECONNREFUSED` кайтарган сокет файлдары гана жок кылып кайра аракет кылат; активдүү уккучулар, кадимки файлдар, каталогдор жана символдук линктер өзгөргөн бойдон калат.

### Файл амалдары жана нөл көчүрүү жөнөтүү

`fs` функциясын ачуу керек.

- `WinFile` `AsRawHandle` жана `Debug` иштейт. Кол `Rc<OwnedHandle>` менен сакталат, ар бир жүрүшкөн амал өзүнүн клону сактайт, future жок кылып маанини өткөргөндөн кийин дагы акыркы сактоочу жабыт.
- `WinDriver` `FsDriver` иштейт: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ошондой эле `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` жана `file_write_at` жеткилик болгонда `IoRing`-ке жөнөтүлөт, кошуу жазуу жана колдоого алынбаган файл колдору Overlapped-тен өтөт; `file_sync` алгач алсымдык жаңылоону колдонот, ийгиликсиз болсо `FsOffload`-ка тапшырат; `file_set_len` жана `file_alloc` `SetFileInformationByHandle`-дин `FileEndOfFileInfo` жана `FileAllocationInfo` менен аяктайт, экинчиси болгону резервин чоңойтуу менен кичирейтпөйт; `file_advise` маалыматты өзгөртпөйт, түздөн-түз ийгилик кайтарады.
- `overlapped_read_at` жана `overlapped_write_at` аякташуу порт жолун колдонууну милдеттөйт, алсымдык тармактарды алсымдык колдогон ядролордо текшерүүгө ыңгайлаштырат. `fs_offload_pending_cnt` жана `fs_offload_orphan_cnt` аяктаган жана жок кылып жугуп калган тапшырмаларды байкайт.
- `FsOffload` биринчи блоктоочу файл чакыруусунда ишке кирет, бир тирири ачуу, синхрондоштуруу, узундук өзгөртүү, алдын ала бөлүү, метаданё жана каталог амалдарын аткарат; тапшырмалар канал аркылуу жетет, аяктоо натыйжасы жана бир ойгонтуруу циклге кайтат, цикл чыкканда алгач канал жабылып андан тириринин аякташы күтүлөт.
- `ioring_info` `Option<IoRingSummary>` кайтарады, анда `version`, `sq_size`, `cq_size` жана `can_read`, `can_write`, `can_flush`, `can_cancel` учурдагы алсымдыкты сүрөттөйт; `ioring_sentinel_cnt` жана `ioring_cqe_cnt` ойгонтуруу жазууларын жана аякташуу элементтерин эсептейт. Алсымдык жеткиликсиз болсо баардык амалдар Overlapped алсымдыкка калат.

### Консоль сигналдары

`signal` функциясын ачуу керек.

- `WinSignal` консоль окуяларын жазылуу көлөгөсү, `WinDriver` `SignalDriver` иштейт: `signal_supported` `SignalSet::SHUTDOWN` кайтарады, бул үзүү, чыгуу, жабуу, киргизүү жана токтоо (`CTRL_CLOSE_EVENT` `SignalKind::Close`-гө салынат, `SignalKind::Hangup` болгону Unix-тен берилет, бул жерде колдоого алына элек); `signal_open` суранган жыйынтыкты текшерет, `signal_next` кийинки жөнөтүүнү күтөт. Кол өз циклдине алсым гана байланышат, цикл жок кылынганда чакыруу ката кайтарады; башка циклдин драйвери аркылуу ошол колду колдонуу четтетилет, `signal_close` жазылууну бир жолу гана бошотот. Жаңы кол ачылганда алгач мурунку жөнөтүүлөр жугуп, окуялар ага кайра жөнөтүлбөйт.

### Windows эмес крест-курам

Windows эмес максаттарда драйвер, тармак, файл жана сигнал модулдери курамдабайт, болгону `WinError` жана `From<WinError> for io::Error` экспорттолот, `platform` модулу да жок. Жогорку workspace ошону менен Linux, macOS ж.б. чөйрөлөрдө ар-платформалык курамдаштырууну жана текшерүүнү аткара алат.

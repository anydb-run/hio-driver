[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio эшләү вакытының Windows арчагы, MSVC коралларына карап төзелгән, тулыландыру портлары һәм Windows 11 `IoRing` нигезендә турыдан-туры гамәл ителгән; бер ядролы эш циклына процессор төркемнәре топологиясе, потоклар аша уяту, TCP, UDP, Unix домен сокетлары һәм файл примитивларын бирә.

Windows-та тулыландыру портлары вакыйга төрен аермый, бер көтүдә берничә тулыландыру язүне берьюлы җыеп була ала. `hio_win` һәр цикл өчен конкурентлыгы 1 булган аерым порт тудыра, тапшыру, җыю һәм уятуны бер потокка җыя; логик процессорлар саны 64-тән артканда, тыңлану процессор төркеме буенча кодлана. Файл катламы Windows 11-дә `IoRing` тулыландыру вакыйгаларын `NtAssociateWaitCompletionPacket` аша шул ук портка җыя, карт ядролар һәм ярамый операцияләр Overlapped-ка кире кайта.

## Төп үзенчәлекләр

- Күп процессор төркеме: `WinTopo` `GetLogicalProcessorInformationEx` аша процессор ядроларын, NUMA төеннәрен һәм төркем тыңлануын укый, `GetProcessGroupAffinity` аша процесска ярамый процессорларны аердыра; CPU билгеләүчесе `төркем_номер << 6 | төркем_эчендә_бит` итеп кодлана, урнаштыргач `SetThreadGroupAffinity` чакырыла.
- Нуль бүлеүле тулыландыру слотлары: һәр юлдагы операция 64 байтлы, кэш-сызыкка туры китерелгән бер слотны эшли, беренче 32 байт нәкъ 64 битле `OVERLAPPED`-ны каплый, ядро кире кайтарган адрес ул слот адресы булып тора; 4KB страница базасы кәше адресны слотка кире чыгара, чит яки борынгы адреслар турыдан-туры ташлана, референс бозылмый. Бер `GetQueuedCompletionStatusEx` иң күбе 256 язүне җый ала.
- Система чакырусыз уяту: `WinWake` өч халәтле (эшләүче, хәбәр ителгән, ял итүче) уртак билге аша җибәрүче һәм максат циклын координатлый; максат цикл эшләгәндә яки хәбәр ителгән булганда бары тик атомик билге үзгәртелә, максат ял халәтенә күчкәндә генә `PostQueuedCompletionStatus` аша уяту язүе тапшырыла.
- Киңәйтелгән указатель медлелек белән чыгарылу: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` һәр адрес гаиләсе буенча һәр цикл эчендә бер тапкыр тикшерелә һәм нәтиҗә кәшедә саклана, яңылышлар да кәшедә саклана. Башлангычлауда `XP1_IFS_HANDLES` һәр адрес гаиләсен эзли, ярамалса `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` һәм `FILE_SKIP_SET_EVENT_ON_HANDLE` куела, синхрон тулыландырулар язү тапшырмый.
- Идарә ителгән кабул: `tcp_recv_managed` башта нуль байтлы `WSARecv` аша укылырлыкны көтә, буферны эшләми; аннары `FIONREAD` аша укылыр байтлар санын укый, күрсәтмә буенча иң якын зурлык класын ала, бер тапкырлык укып ала.
- UDP сегментлау һәм берләштерү: `UDP_SEND_MSG_SIZE` җибәрү ягы сегментлау (USO) бирә, бер тапкыр иң күбе 512 сегмент, IPv4 йөкләмә чиге 65507 байт, IPv6 — 65487 байт; `UDP_RECV_MAX_COALESCED_SIZE` кабул ягы берләштерүен (URO) ача, `UDP_COALESCED_INFO` һәм трафик класы `WSAMSG` контроль буферларыннан чик тикшерү белән декодлана. Сокет кабул итүдә `SIO_UDP_CONNRESET` аша ICMP порт ирешелмәс хата хәбәр итүе ябыла.
- Unix домен сокетлары: Windows 10-тан башлап `AF_UNIX` агым сокетлары, юллар UTF-8-да кодлана һәм NUL белән тәмамлана, буш юллар, абстракт исемнәр, эчке NUL һәм озынлык чиге узган юллар батырыла; клиент бәйләнүдән алдынгы өч байтлы буш адреска ябышыла. `WSAEADDRINUSE` очракта бары тик тагын кабат эшкәртү ноктасы булып торган һәм тикшерү бәйләнеше `WSAECONNREFUSED` кире кайтарган борынгы сокет файллары генә сылып ташлана.
- Файл һәм директория примитивлары: Windows 11-дә `IoRing` билгеләнгән урында укыру/язу һәм тазартуны башкара, өстәмә язу, метабәйләм операцияләре һәм карт ядролар Overlapped-тан кылыла; ачу вакыт чыгу юллары, озынлык үзгәртү, директория санару кебек блок итүчеләр беренче кулланышта башланган бер потлы `FsOffload`-ка тапшырыла. `TransmitFile` файл аралыгын сокетка җибәрә, бер тапкыр чиге 0x7FFF_FFFE байт.

## Функция күчәрләре

| Функция исеменә | Бергә ачылу | Яңа мөмкинлекләр                                                                                      |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Өстәмәсез функция | Юк       | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Юк       | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` гамәл итү                       |
| `tcp`      | `net`    | `TcpDriver` гамәл итү, `AcceptEx`/`ConnectEx` бәйләү, вектор җибәрү/кабул, идарә ителгән пакет кабул   |
| `udp`      | `net`    | `UdpDriver` гамәл итү, 64 пакетлы партия җибәрү/кабул, USO/URO, ECN                                    |
| `uds`      | `net`    | `UdsDriver` гамәл итү, `AF_UNIX` юл кодлау һәм борынгы юлларны җыю                                     |
| `fs`       | Юк       | `WinFile`, `IoRingSummary`, `FsDriver` гамәл итү, `IoRing` эзләү һәм `FsOffload`                      |
| `signal`   | Юк       | `WinSignal`, `SignalDriver` гамәл итү, `simulate_ctrl_event`                                        |

`fs` һәм `tcp` бер үк ачылганда, `WinDriver` өстәмә рәвештә `SendFileDriver` гамәл итә, `send_file_handle` һәм `send_file_raw` бирә, `TransmitFile` аша файлдан сокетка күчерүне тәмамлый.

## Файл урнаштыруы

- `src/lib.rs`: модуль оештыру, функция күчәрләре һәм crate тамыры җәмәгать экспортлары.
- `src/error.rs`: `WinError` һәм `io::Error`-га әйләнерелү.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, слотлар таблицасы, страница адреслары кәше һәм тулыландыру портыннан җыю.
- `src/topo.rs`: `WinTopo`, процессор төркемнәре һәм NUMA эзләү, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: өч халәтле уяу билгесе һәм `PostQueuedCompletionStatus` аша уяту, `WinWake` гамәл итә.
- `src/ioring.rs`: `IoRing` динамик йөкләү, `IoRingBridge`, `IoRingSummary` һәм көтү-тулыландыру пакетларын бәйләү.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock киңәйтмә кәше һәм адрес кодлау.
- `src/tcp.rs`: `TcpDriver` гамәл итү, `AcceptEx`/`ConnectEx`, вектор җибәрү/кабул, идарә ителгән пакет кабул һәм `TransmitFile`.
- `src/udp.rs`: `UdpDriver` гамәл итү, партия җибәрү/кабул, USO/URO контроль хатлар һәм пакет-базагында кире кайту.
- `src/uds.rs`: `UdsDriver` гамәл итү, локаль адрес кодлау һәм борынгы юлларны җыю.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` һәм Overlapped файл примитивлары.
- `src/signal.rs`: консоль вакыйгалары язылуы һәм `WinSignal`.
- `examples/wake_cancel.rs`: потоклар аша уяту, ярдәмче тазау, вакытлы тапшыру һәм ял итүне җыю күрсәтүе.

## Куллану һәм интерфейс

Түбәндәге тулы эшләүче үрнәк `examples/wake_cancel.rs`-ка туры килә:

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

### Нигез драйвер һәм потоклар аша уяту

- `WinPlatform` `Platform` гамәл итә, `probe_topo` `WinTopo` кире кайтара, `new_driver` әлеге потка ябышкан `Rc<WinDriver>` һәм потенциалар аша тапшырыла торган `WinWake` тудыра; `WinDriver::new` эквивалент буларак кулланылырга мөмкин.
- `WinDriver` `IoDriver` гамәл итә: `flush_submit` башта ярдәмче чыганаклар һәм сигнал тапшыруларын таза, `fs` ачылганда ишәр тирә тизлеген таза; `submit_wait(None)` тулыландыру, уяту яки сигналны көтә, `Some(d)` көтү озынлыгын чикли, нуль озынлык бер тапкыр блок итмәүче җыу кыла; `reclaim_idle` ял итүче слотлар страницаларын, ятим йөкләмәләрне һәм ирегән зәвыр крюкларын кире кайтара; шулай ук `has_dirty_reclaim`, `raw_poll_handle` һәм `local_wake` бирә.
- `WinDriver` үзе `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` һәм `nop_with_buf` бирә; `net` ачылгач `wsa_ext_query_cnt` тә бирә.
- `AuxDrain::drain` бу түңерештә эшкәтелгән элементлар санын кире кайтара. `submit_wait` ядрога керердән алдынгы һәм кире кайтканнан соң теркәлгән чыганакларны бер тапкыр таза, шуңа күрә төп потенциалар эткен элементлар тимер көтмәскә кирәк тә түгел, башка потенциалар эткен элементлар уяту белән бергә җитә.
- `WinWake` `RemoteWake` гамәл итә, `wake` теләсә кайсы потенциалда чакырылырга мөмкин. Саклагыч ябылгач чакыру буш гамәлгә әверелә; максат цикл эшләгәндә яки көтелгән хәбәр булганда бары тик уртак билге үзгәртелә, максат ял иткәндә генә уяту язүе тапшырыла. `post_cnt` чын ядрода тапшырулар санын исәпли.

### Топология эзләү һәм сәгать

- `WinTopo` `Topology` гамәл итә, процессор ядроларын, NUMA төеннәрен һәм процессор төркемнәрен укый, процесс ярамалы төркемнәр буенча аердыра, `allowed_cpu_li`-ны төен, физик ядро, номер буенча тәртипкә китерә. `pin_current` төркем тыңлануы белән әлеге потенциалны бәйли, `pin_verify` төркем номерын һәм масканы укып тикшерә.
- `WinClock` `Clock` гамәл итә, `now_ns` һәм `mono_now_ns` икесе дә өстеңлек счетчыгын укый; ешлык бары тик беренче тикшерүдә укылып кәшедә саклана, әйләнерелүдә 128 битле уртача кыйммәт кулланып ташыруны алдына ала.
- `platform` модуле бары тик Windows төзелешендә генә бар, `IS_NATIVE` һәрвакыт чын.

### Гомуми сокетлар һәм буферлар

`net` функциясен ачу кирәк.

- `UnboundSock` әлегә бер циклгә бик башарылмаган саклагычны урамлый, `AsRawSocket` һәм `AsSocket` гамәл итә, `domain`, `sock_type` аша протокол гаиләсен һәм төрен күреп була, потенциалар аша кыйммәт буенча күчәргә мөмкин.
- `WinSock` цикл тарафыннан кабул ителгән сокет, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` һәм `is_bound` бирә, `AsRawSocket` гамәл итә; `tcp` ачылгач өстәмә рәвештә `AsKtlsFd` тә гамәл итә. Юк иткәндә башта шундагы саклагычның барлык юлдагы операцияләрен боза, аннары саклагычны яба.
- `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` һәм `mapped_byte_cnt` бирә; `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` бирә, `Deref<[u8]>` һәм `AsRef<[u8]>` гамәл итә.
- `WinDriver` `NetDriver` гамәл итә, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` һәм `sock_close` бирә. Барлык сокетлар тирә, мираслык булмаган рәвештә ачылып блок итмәүчегә куйыла; кабул иткәндә әлеге цикл портына ябышыла, `SockCfg` буенча адрес кабат куллану, `TCP_NODELAY`, җибәрү/кабул буферлары һәм `IPV6_V6ONLY` куела.

### TCP күчерү

- `tcp` функциясен ачкач, `WinDriver` `TcpDriver` гамәл итә: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` һәм `tcp_shutdown`.
- `tcp_accept_unbound` `AcceptEx` аша кабул итә, яңа саклагыч порттан тыш ачыла, башта башка ядрога күчереп аннан соң кабул итергә мөмкин; `tcp_connect` һәм `tcp_connect_with` `ConnectEx` аша бәйләү төзи, соңгысы беренче пакетны бәйләшү белән җибәрә.
- Вектор җибәрү/кабул 16 эчке `WSABUF` белән чикләнә, аннан артык кечерәүгә күчә; `tcp_send_zc` `tcp_send` белән бер үк, тирә җибәрү үзе чакыручы буферен кабатлый.
- `tcp_recv_managed` нуль байтлы `WSARecv` аша укылырлыкны көтә, `FIONREAD` укып күрсәтмә буенча иң кечкенә зурлыктагы пул блокын ала; мәгълүматны башка укучы алып киткәндә пул блокын кире кайтарıp яңадан көтә.
- `fs` һәм `tcp` бер үк ачылганда, `WinDriver::send_file_handle` һәм `SendFileDriver::send_file_raw` `TransmitFile` аша блокларга бүлеп күчерә, бер блок чиге 0x7FFF_FFFE байт; файл алдан тәмамланганда җибәрелгән байтлар санын кире кайтара.

### UDP партия эшкәртү һәм сегментлау

`udp` функциясен ачу кирәк.

- `WinDriver` `UdpDriver` гамәл итә, синхрон кыстыру (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхрон бер пакет һәм партия җибәрү/кабул (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) һәм блок итмәүче тиз юл (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) үзә.
- Бер партия чиге 64 датаграмма, сегментлы җибәрү иң күбе 512 сегмент. `gso_max_seg` `UDP_SEND_MSG_SIZE`-ны укып провайдер USO-ны ярамый-ирмәсен бәяли, ярамый бөтен йөкләмә бюджетын кире кайтара, юк икән 1 кире кайтара; сегментлау ярамый яки чик узган хаталар автоматик рәвештә пакет-базагында җибәрүгә кире кайта.
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE` аша кабул берләштерүен ача/яба; ярамый провайдер бу кыстыруды игътибарга алмый. Кабул ителгән хатның контроль буферлары озынлык һәм оффсет буенча элемент-базагында тикшерелә, киселү яки бозылу очракта декодлау туктатыла.
- `set_tos_ecn` IPv4 өчен `IP_TOS`-ка языла, IPv6 өчен `IPV6_TCLASS`-ка языла; кабул ягы `IP_RECVTOS` яки `IPV6_RECVTCLASS` өстәлгән трафик класының иң түбән ике битен ECN код ноктасы итеп ала.
- Датаграм сокетлары кабул итүдә `SIO_UDP_CONNRESET = FALSE` аша ICMP порт ирешелмәс хатасының соңгы кабулда `WSAECONNRESET` буларак күренүен туктата; шул ук вакытта `IP_RECVTOS` ачыла, IPv6 өчен өстәмә рәвештә `IPV6_RECVTCLASS` һәм `IP_RECVTOS` та ачыла.

### Unix домен сокетлары

`uds` функциясен ачу кирәк.

- `WinDriver` `UdsDriver` гамәл итә, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` һәм `uds_shutdown` бирә.
- Юл UTF-8-да кодлап була торган файл-система юлы булырга тиеш; буш юл, беренче байты NUL булган абстракт исем, эчке NUL, шулай ук соңгы NUL белән `sun_path`-ка сыймый торган озынлык батырыла.
- Windows-та `ConnectEx` максат сокетында башта локаль адрес булуын таләп итә, шуңа күрә клиент башта өч байтлы буш адреска бәйли; `AcceptEx` һәр кабулда ике яктан да тулы адрес саклаучысын һәм документация таләп иткән өстәмә урынны бүлә.
- `uds_bind` `WSAEADDRINUSE` очракта шул элементны тикшерә: бары тик тагын да кабат эшкәртү ноктасы булып торган һәм тикшерү бәйләнеше `WSAECONNREFUSED` кире кайтарган сокет файлы гына сылып ташланганнан соң кабатлана; актив тыңлаучы, гади файл, директория һәм символ бәйләнеш үз җаенда кала.

### Файл операцияләре һәм нуль-копияле җибәрү

`fs` функциясен ачу кирәк.

- `WinFile` `AsRawHandle` һәм `Debug` гамәл итә. Саклагыч `Rc<OwnedHandle>` аша саклана, һәр юлдагы операция үз клонын тота; future-ны бозып кыйммәтне ташлаганнан соң да соңгы тотучы япа.
- `WinDriver` `FsDriver` гамәл итә: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, шулай ук `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` һәм `file_write_at` ярамалса `IoRing`-га тапшырыла, өстәмә язу һәм ярамый файл саклагычлары Overlapped-ка күчә; `file_sync` башта тирә тазартуын кулланыр, яңылышканда `FsOffload`-ка тапшырыла; `file_set_len` һәм `file_alloc` `SetFileInformationByHandle`-ның `FileEndOfFileInfo` һәм `FileAllocationInfo` аша тәмамлана, соңгысы бары тик резервы киңәйтә, киметми; `file_advise` мәгълүматны үзгәртми, турыдан-туры уңышны кире кайтара.
- `overlapped_read_at` һәм `overlapped_write_at` мәҗбүри рәвештә тулыландыру порт юлыннан кылыла, кире кайту тармагын тирә ярамый ядрода тикшерү өчен ыңгай. `fs_offload_pending_cnt` һәм `fs_offload_orphan_cnt` тәмамланмаган һәм бозылган, ләкин җыелмаган вазифаларны күзәтә.
- `FsOffload` беренче блок итүче файл чакыруында башлана, бер потенциалда ачу, синхронлаштыру, озынлык үзгәртү, алдан бүлеү, метабәйләм һәм директория операцияләрен башкара; вазифалар канал аша килә, тәмамлану нәтиҗәсе һәм бер уяту циклга кире кайта, цикл чыгышканда башта канал ябыла, аннары потенциал тәмамлануы көтелә.
- `ioring_info` `Option<IoRingSummary>` кире кайтара, анда `version`, `sq_size`, `cq_size` һәм `can_read`, `can_write`, `can_flush`, `can_cancel` әлеге тирәне тасвирлый; `ioring_sentinel_cnt` һәм `ioring_cqe_cnt` уяту язүләрен һәм тулыландыру элементларын исәпли. Тирә ярамый булганда барлык операцияләр Overlapped кире кайтуын саклый.

### Консоль сигналлары

`signal` функциясен ачу кирәк.

- `WinSignal` консоль вакыйгалары язылу саклагычы, `WinDriver` `SignalDriver` гамәл итә: `signal_supported` `SignalSet::SHUTDOWN` кире кайтара, өзелү, чыгу, ябу, чыгу һәм тәмамлауны каплый (`CTRL_CLOSE_EVENT` `SignalKind::Close`-ка бәйли, `SignalKind::Hangup` бары тик Unix-та бирелә, монда ярамый итеп кире кайтара); `signal_open` таләп җыентыгын тикшерә, `signal_next` киләсе тапшыруны көтә. Саклагыч бары тик зәвыр референс белән башкарылган циклгә бәйле, цикл юк ителгәннән соң чакыру хата кире кайтара; башка цикл драйверы аша шул саклагычны куллану батырыла, `signal_close` идемпотент рәвештә язылуды азат итә. Яңа саклагыч ачардан алдынгы тарихи тапшырулар җыела, вакыйгалар аңа кабат уйнауы башылып китми.

### Windows түгел аралаш төзелеш

Windows түгел максатлар астында драйвер, челтәр, файл һәм сигнал модулләре компиляцияләнгән юк, бары тик `WinError` һәм `From<WinError> for io::Error` экспортлана, `platform` модуле юк. Югары эш мәйданы шуңа күрә Linux, macOS һ.б. тирәлектә аралаш платформа компиляциясен һәм тикшерүне тәмамлый ала.

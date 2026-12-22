[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio ішкі ортасының Windows арты, MSVC құралдар жиынтығына бағытталған; толықтыру порттары мен Windows 11 `IoRing` негізінде тікелей іске асырылған; бір ядролы орындау айналымына процессор тобының топологиясын, арна арасындағы оятуды, TCP, UDP, Unix аймақтық сокеттер мен файл примитивтерін ұсынады.

Windows толықтыру порты оқиға түрлерін бөлмейді, бір күту арқылы бірнеше толықтыру жазбасын бір уақытта жинауға болады. `hio_win` әр айналымға қарайлықтылығы 1 болған жеке порт құрайды; тапсыру, жинау мен ояту бір арнаға шоғырланады; логикалық процессорлар 64-тен асқанда, сәйкестік процессор тобы арқылы кодталады. Файл деңгейі Windows 11-де `IoRing` толықтыру оқиғаларын `NtAssociateWaitCompletionPacket` арқылы сол портқа қосады; ескі ядролар мен қолдау көрсетілмеген операциялар Overlapped-ке қайтады.

## Негізгі ерекшеліктер

- Көп тобты процессорлар: `WinTopo` `GetLogicalProcessorInformationEx` арқылы процессор ядросын, NUMA түйіндері мен топ сәйкестігін оқиды; `GetProcessGroupAffinity` арқылы процесске қолжетімсіз процессорларды сүзеді; CPU анықтамашасы `топ_номері << 6 | топ_ішіндегі_бит` түрінде кодталады; орналастыру кезінде `SetThreadGroupAffinity` шақырылады.
- Нөлдік бөлу толықтыру ұяшықтары: әр кезектегі операция 64 байттық, кэш жолына теңестірілген ұяшықты иемденеді; алғашқы 32 байт нақты 64 биттік `OVERLAPPED`-ты қамтиды, ядро қайтаратын мекенжай ұяшық мекенжайы; 4KB бет негізді кэш мекенжайларды ұяшыққа қайта шешеді, бөтен немесе ескі мекенжайлар анықтама жасамай тікелей тасталады. Бір `GetQueuedCompletionStatusEx` көбіне 256 жазбаны жинай алады.
- Жүйелік шақырусыз ояту: `WinWake` жіберуші мен мақсат айналымды үш күйлі ортақ белгімен (жұмыста, хабарланған, бос) үйлестіреді; мақсат айналым жұмыста болса немесе хабарлама кезекте тұрса, тек атомдық белгі өзгертіледі; тек мақсат бос күйге өткен кезде ғана `PostQueuedCompletionStatus` арқылы ояту жазбасы жеткізіледі.
- Кеңейтілген нұсқау шама кешігуі: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` әр мекенжай отбасы бойынша әр айналымда бір рет сұраныс жасалып нәтижелер кэжде сақталады, сәтсіздіктер де кэжде ұстаалады. Бастапқы ретте әр мекенжай отбасы `XP1_IFS_HANDLES` арқылы зерттелінеді; қолдау көрсетілгенде `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` және `FILE_SKIP_SET_EVENT_ON_HANDLE` орнатылады, синхронды толықтырулар тағы жазбалар жеткізбейді.
- Басқарылатын қабылдау: `tcp_recv_managed` алдымен нөлдік байтты `WSARecv` арқылы оқылғыштықты күтеді, буферді иемденбейді; сосын `FIONREAD` арқылы оқылғыш байттар санын оқиды, нұсқау бойынша ең жақын өлшем классын иемденеді және бір ретте оқиды.
- UDP бөлімдеу мен біріктіру: `UDP_SEND_MSG_SIZE` жіберуші жағынан бөлімдеуді (USO) қамтамасыз етеді, бір шақыруда ең көбі 512 сегмент, IPv4 жүктеме шегі 65507 байт, IPv6 үшін 65487 байт; `UDP_RECV_MAX_COALESCED_SIZE` қабылдаушы жағынан біріктіруді (URO) қосады, `UDP_COALESCED_INFO` мен трафик класы `WSAMSG` басқару буферлерінен шекара тексерісімен декодталады. Сокетті қабылдау кезінде `SIO_UDP_CONNRESET` арқылы ICMP порт қолжетімсіз қатесі хабарламасын өшеді.
- Unix аймақтық сокеттер: Windows 10-нан бастапғы `AF_UNIX` ағын сокеттер, жолдар UTF-8 кодтауымен және NUL аяқтауымен қамтамасыз етіледі; бос жолдар, абстрактілі атаулар, ішкі NUL және тым ұзын жолдар қабылданбайды; клиент қосылыс алдында үш байттық бос мекенжайды байлайды. `WSAEADDRINUSE` кезінде тек әлі қайта талдау нүктесі болып отырған және зерттеу қосылысы `WSAECONNREFUSED` қайтарған ескі сокет файлдары ғана өшіріледі.
- Файл мен каталог примитивтері: Windows 11-де `IoRing` позициялы оқу/жазу мен тазалауды атқарады; қоспалы жазу, метаданалық операциялар және ескі ядролар Overlapped арқылы; ашу уақыты аянуы, ұзындықты өзгерту, каталогтарды санау сияқты блоктаушы шақырулар алғаш қолдануда басталатын бір арналы `FsOffload`-ке тапсырылады. `TransmitFile` файл аралықтарын сокетке жібереді, бір тасымал шегі 0x7FFF_FFFE байт.

## Функциялар есігі

| Функция атауы | Бірге қосылатын | Жаңа мүмкіндік                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Әдепкі бос функция | Жоқ | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | Жоқ | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` іске асыруы |
| `tcp` | `net` | `TcpDriver` іске асыруы, `AcceptEx`/`ConnectEx` қосылыс, векторлық қабылдау/жіберу, басқарылатын қабылдау |
| `udp` | `net` | `UdpDriver` іске асыруы, 64 пакеттік топтық қабылдау/жіберу, USO/URO, ECN |
| `uds` | `net` | `UdsDriver` іске асыруы, `AF_UNIX` жол кодтауы және ескі жолдарды жинау |
| `fs` | Жоқ | `WinFile`, `IoRingSummary`, `FsDriver` іске асыруы, `IoRing` зерттеу және `FsOffload` |
| `signal` | Жоқ | `WinSignal`, `SignalDriver` іске асыруы, `simulate_ctrl_event` |

`fs` мен `tcp` екеуі бір мезгілде қосылғанда, `WinDriver` қосымша ретінде `SendFileDriver` іске асырады және `send_file_handle` пен `send_file_raw` ұсынады; файлды сокетке тасымалдау `TransmitFile` арқылы орындалады.

## Файл құрылымы

- `src/lib.rs`: модуль ұйымдастыруы, функция есіктері және crate түбіндегі ашық экспорттар.
- `src/error.rs`: `WinError` және `io::Error`-ға айналдыру.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, ұяшық кестесі, бет мекенжай кэші және толықтыру портын жинау.
- `src/topo.rs`: `WinTopo`, процессор тобы мен NUMA зерттеу, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: үш күйлі ояну белгісі мен `PostQueuedCompletionStatus` оятуы, `WinWake` іске асыруы.
- `src/ioring.rs`: `IoRing` динамді жүктеу, `IoRingBridge`, `IoRingSummary` және күту толықтыру пакетін байланыстыру.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock кеңейту кэші және мекенжай кодтауы.
- `src/tcp.rs`: `TcpDriver` іске асыруы, `AcceptEx`/`ConnectEx`, векторлық қабылдау/жіберу, басқарылатын қабылдау және `TransmitFile`.
- `src/udp.rs`: `UdpDriver` іске асыруы, топтық қабылдау/жіберу, USO/URO басқару хабарламалары және пакет-пакет қайта оралу.
- `src/uds.rs`: `UdsDriver` іске асыруы, жергілікті мекенжай кодтауы және ескі жолдарды жинау.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` және Overlapped файл примитивтері.
- `src/signal.rs`: консоль оқиғаларын жазылу және `WinSignal`.
- `examples/wake_cancel.rs`: арна арасындағы ояту, көмекші тазалау, кезеңдік тапсыру және бос куді жинау көрінісі.

## Қолдану және интерфейс

Төмендегі толық іске қосылатын мысал `examples/wake_cancel.rs` сәйкес:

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

### Негізгі драйвер және арна арасындағы ояту

- `WinPlatform` `Platform` іске асырады, `probe_topo` `WinTopo` қайтарады, `new_driver` ағымдағы арнаға байланған `Rc<WinDriver>` мен арналар арасында өткізілетін `WinWake` құрайды; `WinDriver::new` теңдес ретінде қолдануға болады.
- `WinDriver` `IoDriver` іске асырады: `flush_submit` алдымен көмекші дереккөздер мен сигнал жеткізуді босатады, `fs` қосылғанда сақиналық кезекті тазалайды; `submit_wait(None)` толықтыру, ояту немесе сигналды күтеді, `Some(d)` күту ұзақтығын шектейді, нөлдік ұзақтық бір рет блоктауыш емес жинауды жасайды; `reclaim_idle` бос ұяшық беттерін, жетім жүктемелер мен мерзімі өткен әлсіз ілгектерді жинайды; сонымен қатар `has_dirty_reclaim`, `raw_poll_handle` және `local_wake` ұсынады.
- `WinDriver` `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` және `nop_with_buf` қоса келеді; `net` қосылғанда `wsa_ext_query_cnt` ұсынылады.
- `AuxDrain::drain` осы айналымда өңделген жазбалар санын қайтарады. `submit_wait` ядроға кіру алдында және қайтарылғаннан кейін тіркелген дереккөздерді бір реттен босатады, сондықтан ядро арнасы енгізген жазбалар таймерді күтпейді; басқа арналар енгізген жазбалар оятумен бірге жетеді.
- `WinWake` `RemoteWake` іске асырады, `wake` кез келген арнадан шақыруға болады. Сипаттаушы жабылғаннан кейін шақыру ештеңе жасамайды; мақсат айналым жұмыста болса немесе кезекте хабарлама тұрса, тек ортақ белгі өзгертіледі; ояту жазбасы тек мақсат бос кезде ғана жеткізіледі. `post_cnt` нақты ядроға жеткізілген жазбалар санын санайды.

### Топологияны зерттеу және сағат

- `WinTopo` `Topology` іске асырады, процессор ядроларын, NUMA түйіндері мен процессор топтарын оқиды, процесске қолжетімді топтармен сүзеді және `allowed_cpu_li`-ді түйін, физикалық ядро, нөмір бойынша реттейді. `pin_current` ағымдағы арнаны топ сәйкестігімен байлайды, `pin_verify` топ нөмірін және масканы оқып, сәйкестендіреді.
- `WinClock` `Clock` іске асырады, `now_ns` пен `mono_now_ns` екеуі де өнімділік санауғышын оқиды; жиілік тек алғашқы сұраныста оқылып кэжде сақталады; айналдыру 128 битті аралық мәнді пайдаланады, тым асып кетуден сақтайды.
- `platform` модулі тек Windows құрылыстарында ғана бар; `IS_NATIVE` әрқашан ақиқат.

### Жалпы сокеттер және буферлер

`net` функциясын қосу қажет.

- `UnboundSock` әлі айналымға жатпаған сипаттаушыны қаптайды, `AsRawSocket` мен `AsSocket` іске асырады, `domain`, `sock_type` арқылы халықпена және түрін көруге болады, арналар арасында мәнді түрде ауыстыруға болады.
- `WinSock` айналымға қабылданған сокет, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` және `is_bound` ұсынады, `AsRawSocket` іске асырады; `tcp` қосылған кезде қосымша `AsKtlsFd` іске асырады. Жою кезінде сипаттаушыдағы барлық кезектегі операциялар алдымен үзіліп, сосын сипаттаушы жабылады.
- `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` және `mapped_byte_cnt` ұсынады; `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` ұсынады және `Deref<[u8]>` пен `AsRef<[u8]>` іске асырады.
- `WinDriver` `NetDriver` іске асырады: `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` және `sock_close` ұсынады. Барлық сокеттер қабаттас, мұрасталмайтын режимде ашылып, блоктауыш емес ретке келтіріледі; қабылдауда айналым портына байланыстырылады, `SockCfg` арқылы мекенжайды қайта пайдалану, `TCP_NODELAY`, қабылдау/жіберу буферлері және `IPV6_V6ONLY` қолданылады.

### TCP тасымалы

- `tcp` функциясы қосылғанда, `WinDriver` `TcpDriver` іске асырады: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` және `tcp_shutdown`.
- `tcp_accept_unbound` `AcceptEx` арқылы қабылдайды; жаңа сипаттаушы порттан тыс ашылады, алдымен басқа ядроға ауыстырылып, содан кейін қабылдануы мүмкін; `tcp_connect` пен `tcp_connect_with` қосылыс орнату үшін `ConnectEx` пайдаланады; екіншісі алғашқы пакетті алақайтап жолмен бірге жібереді.
- Векторлық қабылдау/жіберу 16 ішкі `WSABUF` шеңберінде; одан асқанда жинау алаңына көшіріледі; `tcp_send_zc` `tcp_send`-мен бірдей — қабаттас жіберу өзі шақырушы буферін көшірмейді.
- `tcp_recv_managed` нөлдік байтты `WSARecv` арқылы оқылғыштықты күтеді, `FIONREAD` оқылғаннан кейін нұсқау бойынша ең кіші өлшемді пул блогын иемденеді; деректер басқа оқушы алып кетсе, пул блогы қайтарылып, күту қайта басталады.
- `fs` мен `tcp` екеуі бір мезгілде қосылғанда, `WinDriver::send_file_handle` және `SendFileDriver::send_file_raw` `TransmitFile` арқылы бөліктеп тасымалдайды; бір бөлік шегі 0x7FFF_FFFE байт; файл алдын ала аяқталса, жіберілген байттар саны қайтарылады.

### UDP топтастыру және бөлімдеу

`udp` функциясын қосу қажет.

- `WinDriver` `UdpDriver` іске асырады: синхронды баптау (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), асинхронды жалпақ пакет пен топтық қабылдау/жіберу (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) және блоктауыш емес жылжы жолдар (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Бір топ шегі 64 дерекпакеге; бөлімделген жіберу ең көбі 512 сегмент. `gso_max_seg` `UDP_SEND_MSG_SIZE` оқып, қамсызданушы USO-ны қолдай ма деп анықтайды; қолдаса, бүкіл жүктеме бюджетін қайтарады; қолданбаса, 1 қайтарады; бөлімдеу қолдау көрмеген немесе шегінен асып кеткен қателер автоматты түрде пакет-пакет жіберуге қайтады.
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE` арқылы қабылдаушы жағынан біріктіруді қосады; қолдау көрсетілмеген қамсызданушылар бұл баптауды елемейді. Кабылданған хабарламалардың басқару буферлері ұзындығы мен ығысуы бойынша бірең-бірең тексеріледі; қысқартылған немесе бұзылған жағдайда декодтоя тоқтайды.
- `set_tos_ecn` IPv4 үшін `IP_TOS`, IPv6 үшін `IPV6_TCLASS` жазады; қабылдаушы `IP_RECVTOS` немесе `IPV6_RECVTCLASS` арқылы қосылған трафик класының төменгі екі битін ECN кодтық нүктесі ретінде алады.
- Дерекпаке сокеттері қабылданғанда `SIO_UDP_CONNRESET = FALSE` арқылы ICMP порт қолжетімсіздің келесі қабылдауда `WSAECONNRESET` ретінде көрінуін болдырмайды; `IP_RECVTOS` сонымен қатар қосылады, IPv6 үшін қосымша `IPV6_RECVTCLASS` және `IP_RECVTOS` қосылады.

### Unix аймақтық сокеттер

`uds` функциясын қосу қажет.

- `WinDriver` `UdsDriver` іске асырады: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` және `uds_shutdown` ұсынады.
- Жолдар UTF-8-ға кодталатын файл жүйесі жолдары болуы тиіс; бос жолдар, басы NUL болатын абстрактілі атаулар, ішкі NUL және соңғы NUL-мен қоса `sun_path`-ке сыймайтын ұзындықтар барлығы қабылданбайды.
- Windows `ConnectEx` мақсат сокетінің алдымен жергілікті мекенжайы болуын талап етеді, сондықтан клиент қосылыс алдында үш байттық бос мекенжайды байлайды; `AcceptEx` әр қабылдауда екі жақтың толық мекенжай сақтауы мен құжаттама талап ететін артықшылықты бөледі.
- `uds_bind` `WSAEADDRINUSE` кездескенде жазбаны тексереді: тек әлі қайта талдау нүктесі болып отырған және зерттеу қосылысы `WSAECONNREFUSED` қайтарған сокет файлдары ғана өшіріліп қайта қойылады; белсенді тыңдаушылар, қарапайым файлдар, каталогтар және символдық сілтемелер өз орнында қалады.

### Файл операциялары және нөлдік көшірумен жіберу

`fs` функциясын қосу қажет.

- `WinFile` `AsRawHandle` және `Debug` іске асырады. Сипаттаушы `Rc<OwnedHandle>` түрінде сақталады; әр кезектегі операция өз клонін ұстайды, futures-ті үзіліп мәні тасталғаннан кейін соңғы ұстаушы жа
- `WinDriver` `FsDriver` іске асырады: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` және `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` мен `file_write_at` қолжетімді болғанда `IoRing`-ке тапсырылады; қоспалы жазу мен қолдау көрсетілмеген файл сипаттаушылары Overlapped арқылы жүреді; `file_sync` алдымен сақиналық тазалауды қолданады, сәтсіз болса `FsOffload`-ке тапсырылады; `file_set_len` пен `file_alloc` `SetFileInformationByHandle` арқылы `FileEndOfFileInfo` және `FileAllocationInfo` негізінде орындалады, екіншісі қорытындыны ғана кеңейтіп, кішірейтпейді; `file_advise` деректерге өзгеріс енгізбей, тікелей сәттілік қайтарады.
- `overlapped_read_at` мен `overlapped_write_at` толықтыру порт жолын мәжбүрлеп қолданады, осы арқылы қайта оралу тармағын сақина қолдайтын ядроларда тексеруге ыңғайлы. `fs_offload_pending_cnt` және `fs_offload_orphan_cnt` орындалмаған және үзілген, бірақ әлі жиналмаған тапсырмаларды бақылайды.
- `FsOffload` алғашқы блоктаушы файл шақыруы кезінде іске қосылады; бір арнада ашу, синхрондау, ұзындықты өзгерту, алдын ала бөлу, метаданалық және каталог операцияларын орындайды; тапсырмалар канал арқылы жеткізіледі, толықтыру нәтижелері мен бір ретті ояту айналымға оралады; айналым аяқталғанда алдымен канал жабылып, сосын арна аяқталуын күтеді.
- `ioring_info` `Option<IoRingSummary>` қайтарады; мұндағы `version`, `sq_size`, `cq_size` және `can_read`, `can_write`, `can_flush`, `can_cancel` ағымдағы сақинаны сипаттайды; `ioring_sentinel_cnt` мен `ioring_cqe_cnt` ояту жазбалары мен толықтыру элементтерін санайды. Сақина қолжетімсіз болғанда барлық операциялар Overlapped қайта оралуын сақтайды.

### Консоль сигналдары

`signal` функциясын қосу қажет.

- `WinSignal` консоль оқиғаларына жазылу сипаттаушысы; `WinDriver` `SignalDriver` іске асырады: `signal_supported` `SignalSet::SHUTDOWN` қайтарады, бұл үзілу, шығу, жабу, тіркелуден шығу және тоқтатуны қамтиды (`CTRL_CLOSE_EVENT` `SignalKind::Close`-қа сәйкестендіріледі, `SignalKind::Hangup` тек Unix-те ғана қолжетімді, мұнда қолдау көрсетілмейді); `signal_open` сұраныс жиынтығын тексереді, `signal_next` келесі жеткізуді күтеді. Сипаттаушы иеленген айналымды тек әлсіз сілтемемен ұстайды; айналым жоюдан кейін шақыру қателік қайтарады; басқа айналымның драйвері арқылы осы сипаттаушыны қолдану қабылданбайды; `signal_close` қайтымды жазылымды босатады. Жаңа сипаттаушы ашылмас бұрын тарихи жеткізулер жиналады; оқиғалар оған қайта ойнатылмайды.

### Windows емес кросс-құрылыс

Windows емес нысандарда драйвер, желі, файл және сигнал модульдері құрастырылмайды; тек `WinError` және `From<WinError> for io::Error` экспортталады, `platform` модулі де болмайды. Жоғарғы деңдегі жұмыс алаңы сондықтан Linux, macOS және басқа орталарда аралық құрылым жинау мен тексеруден өте алады.

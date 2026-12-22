[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio-ի runtime-ի Windows backend-ը, ուղղված MSVC գործիքաշղթային, ուղղակիորեն կառուցված I/O ավարտման բնակարանների և Windows 11-ի `IoRing`-ի հիման վրա, մեկ փոփոխչի կատարման ցիկլին ապահովում է փոփոխիչների խմբերի տոպոլոգիա, թեկանց արթնում, TCP, UDP, Unix դոմենային սոկետներ և ֆայլային պրիմիտիվներ:

Windows-ի I/O ավարտման բնակարանները չեն տարբերում իրադարձաների տեսակները, մեկ սպասման ժամանակ հնարավոր է միաժամանակ հավաքել մի քանի ավարտման ձայնագրություն: `hio_win`-ը յուրաքանչյուր ցիկլի համար ստեղծում է անհատական բնակարան՝ 1 համադրացու կարգի հետ, և զրագրումը, հավաքումը և արթնումը կենտրոնացնում է մեկ թելում։ Եթե իրական փոփոխիչների քանակը գերազանցում է 64-ը, անկիվությունը կոդավորվում է ըստ փոփոխիչների խմբի: Ֆայլային շերտը Windows 11-ում `IoRing`-ի ավարտման իրադարձները `NtAssociateWaitCompletionPacket`-ի միջոցով միացնում է նույն բնակարանին, հին kernel-ներում և անջատված օպերացիաներում հետ են գնում Overlapped:

## Հիմնական հատկանիշներ

- Բազմախումբ փոփոխիչներ. `WinTopo`-ն `GetLogicalProcessorInformationEx`-ի միջոցով կարդում է փոփոխիչների միջուկները, NUMA հանգրվանները և խմբային անկիվությունը, իսկ `GetProcessGroupAffinity`-ով հեռացնում է գործընթացի համար անհասանելի փոփոխիչները։ CPU-ի նույնիսքը կոդավորվում է որպես `խմբի համար << 6 | խմբի ներսում դիրքը`, տեղադրման ժամանակ կանչվում է `SetThreadGroupAffinity`-ն:
- Զրոյական հատկացման ավարտման բջիջներ. Յուրաքանչյուր ուղղորդված օպերացիա զբաղեցնում է 64 բայտանոց, cache-line-ով դեպեքացված բջիջ, որի առաջին 32 բայտը ճիշտ համապատասխանում է 64 բիթանոց `OVERLAPPED`-ին, kernel-ից վերադարձրված հասցեն բջջի հասցեն է։ 4KB էջերի հիմքային հասցեների կեշը հասցեն վերադարձնում է բջյուն, արտաքին կամ ժամկետանցած հասցեները անմիջապես նետվում են առանց dereference-ի: Մեկ `GetQueuedCompletionStatusEx`-ով ամենաշատը հավաքվում է 256 ձայնագրություն:
- Զրոյական համակարգային կանչով արթնում. `WinWake`-ն աշխատող, ծանուցված, անգործ վիճակների քառանց համատարած փեյրով համադրում է ուղարկողին և թիրախային ցիկլը։ Եթե թիրախային ցիկլը աշխատում է կամ արդեն կանդ կանգնած ծանուցում կա, փոխվում է միայն ատոմային փեյրը, միայն թիրախը մտնելուց հետո անգործ վիճակ, `PostQueuedCompletionStatus`-ով ուղարկվում է արթնման ձայնագրություն:
- Ընդլայնված ցուցիչների աղետյալ դիմացուցում։ `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` բոլորը ըստ հասցեային ընտանիքի յուրաքանչյուր ցիկլում մեկ անգամ հարցվում են և արդյունքը կեշվում, ձախողման դեպքում նույնպես կեշվում է։ Հաջորդման ժամանակ `XP1_IFS_HANDLES`-ով հարցվում են յուրաքանչյուր հասցեային ընտանիքները, աջակցելի դեպքում կարգադրվում են `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` և `FILE_SKIP_SET_EVENT_ON_HANDLE` փեյրերը, համատեղ ավարտումների դեպքում ձայնագրություն չի ուղարկվում։
- Կառավարվող ընդունում. `tcp_recv_managed`-ն սկզբում զրոյական բայտի `WSARecv`-ով սպասում է ընթեռելիությանը՝ չզբաղեցնելով բուֆեր, ապա `FIONREAD`-ով կարդում է ընթեռելի բայտերի քանակը, ցույց տված մեծության ամենափոքր դասից փոստում է բուֆեր, և մեկգույն կարդում է տվյալները:
- UDP բաժանում և միաձուլում. `UDP_SEND_MSG_SIZE`-ը ապահովում է ուղարկման կողմի բաժանում (USO), մեկ անգամ ամենաշատը 512 հատված, IPv4 նպատակի վերին սահմանը 65507 բայտ է, IPv6-ի՝ 65487 բայտ։ `UDP_RECV_MAX_COALESCED_SIZE`-ը միացնում է ընդունման կողմի միաձուլում (URO), `UDP_COALESCED_INFO`-ն և հոսքի դասը `WSAMSG` ղեկավարական բուֆերից արտերևակառավարված վավերացումով դեկոդավորվում են: Սոկետի հիմնելիս `SIO_UDP_CONNRESET`-ով փակվում է ICMP պորտ անհասանելիության սխալի հաղորդումը:
- Unix դոմենային սոկետներ. Windows 10-ից սկսած `AF_UNIX` հոսքային սոկետներ, ուղու հասցեն կոդավորվում է UTF-8-ով և ավարտվում NUL-ով, արգելվում են դատարկ ուղիներ, ատրակտիվ անվանումներ, ներքին NUL և գերաձեվ ուղիներ։ Վերապահողը կապից առաջ կապում է երեք բայտանոց դատարկ հասցե: `WSAEADDRINUSE` դեպքում ջնջվում են միայն այն հնացած սոկետային ֆայլերը, որոնք դեռ վերաքննության կետ են և պրոբային կապը վերադարձնում է `WSAECONNREFUSED`։
- Ֆայլային և թղթերի պրիմիտիվներ. Windows 11-ում `IoRing`-ը կատարում է դիրքային ընթերցում/գրում և թարմացում, միացում, թվային օպերացիաներ և հին kernel-ներում օպերացիաները գնում են Overlapped: Բացման ժամկետանց ուղիներ, երկարության փոփոխություն, թղթերի անվանում և այլ թուլացնող կանչերը հանձնվում են առաջին օգտագործման ժամանակ արագացված մեկթելային `FsOffload`-ին։ `TransmitFile`-ը ֆայլային տիրույթը սոկետ է ուղարկում, մեկ անգամի վերին սահմանը 0x7FFF_FFFE բայտ է:

## Հատկանիշների կառավարում

| Հատկանիշի անուն | Լրացուցիչ միացված | Նոր հնարավորություններ                                                         |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Տակավին դատարկ հատկանիշ | Ոչնչով | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Ոչնչով | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` իրականացում                         |
| `tcp`      | `net`    | `TcpDriver` իրականացում, `AcceptEx`/`ConnectEx` կապ, վեկտորային ուղարկում/ընդունում, կառավարվող ընդունում                                   |
| `udp`      | `net`    | `UdpDriver` իրականացում, 64 փաթեթի բաշ ուղարկում/ընդունում, USO/URO, ECN                                                         |
| `uds`      | `net`    | `UdsDriver` իրականացում, `AF_UNIX` ուղու կոդավորում և հնացած ուղիների հավաքում                                                  |
| `fs`       | Ոչնչով | `WinFile`, `IoRingSummary`, `FsDriver` իրականացում, `IoRing` հարցում և `FsOffload`                            |
| `signal`   | Ոչնչով | `WinSignal`, `SignalDriver` իրականացում, `simulate_ctrl_event`                                             |

`fs` և `tcp` հատկանիշները միաժամանակ միացված լինելիս, `WinDriver`-ը լրացուցիչ իրականացնում է `SendFileDriver`-ը և ապահովում `send_file_handle` և `send_file_raw`, `TransmitFile`-ով ֆայլից սոկետ փոխանցում:

## Ֆայլային տեղադրություն

- `src/lib.rs`. Մոդուլային կազմակերպում, հատկանիշների կառավարում և crate արմատի հանրային արտահանում:
- `src/error.rs`. `WinError` և `io::Error`-ի փոխակապակցում:
- `src/iocp.rs`. `WinPlatform`, `WinDriver`, `AuxDrain`, բջիջների աղյուսակ, էջային հասցեների կեշ և ավարտման բնակարանից հավաքում:
- `src/topo.rs`. `WinTopo`, փոփոխիչների խմբերի և NUMA հարցում, `WinClock`, `mono_now_ns`:
- `src/wake.rs`. Տրիպետական արթնման փեյր և `PostQueuedCompletionStatus` արթնում, `WinWake` իրականացում:
- `src/ioring.rs`. `IoRing` դինամիկ բեռնում, `IoRingBridge`, `IoRingSummary` և սպասման ավարտման փաթեթի կապ:
- `src/net.rs`. `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock ընդլայնումների կեշ և հասցեային կոդավորում:
- `src/tcp.rs`. `TcpDriver` իրականացում, `AcceptEx`/`ConnectEx`, վեկտորային ուղարկում/ընդունում, կառավարվող ընդունում և `TransmitFile`:
- `src/udp.rs`. `UdpDriver` իրականացում, բաշ ուղարկում/ընդունում, USO/URO ղեկավարական հաղորդագրություններ և փաթեթ առաձգում:
- `src/uds.rs`. `UdsDriver` իրականացում, տեղական հասցեների կոդավորում և հնացած ուղիների հավաքում:
- `src/fs.rs`. `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` և Overlapped ֆայլային պրիմիտիվներ:
- `src/signal.rs`. Տեղեկատվական զարգամանի հաղորդագրության բաժանորդագրում և `WinSignal`:
- `examples/wake_cancel.rs`. Թեկանց արթնում, օժանդական դատարկում, միջանկյալ զրագրում և անգործության հավաքում ցուցադրություն:

## Օգտագործում և ինտերֆեյս

Ստորև ներկայացված ամբողջական իրականացվող օրինակը համապատասխանում է `examples/wake_cancel.rs`-ին։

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

### Հիմնական վարորդ և թեկանց արթնում

- `WinPlatform`-ը իրականացնում է `Platform`-ը, `probe_topo`-ն վերադարձնում է `WinTopo`, `new_driver`-ը ստեղծում է ըստ ներկա թելի կապված `Rc<WinDriver>` և թեկանց փոխանցվող `WinWake`: `WinDriver::new`-ը համարժեք հնարավոր է օգտագործել:
- `WinDriver`-ը իրականացնում է `IoDriver`-ը. `flush_submit`-ը սկզբում դատարկում է օժանդական աղբյուրները և ազդանշանների մատակարարումը, `fs` հատկանիշը միացված լինելիս լվում է օղակաձև ցուցակը։ `submit_wait(None)`-ը սպասում է ավարտման, արթնման կամ ազդանշանի, `Some(d)`-ը սահմանափակում է սպասման տևողությունը, զրոյական տևողությունը կատարում է մեկանգամյա ոչ թուլացնող հավաքում։ `reclaim_idle`-ը հավաքում է անգործ բջիջային էջերը, որբ փաթեթները և ժամկետանցած թուլ թիթերը։ Լրացուցիչ ապահովվում են `has_dirty_reclaim`, `raw_poll_handle` և `local_wake`:
- `WinDriver`-ը ինքնուրույն ունի `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` և `nop_with_buf`: `net` հատկանիշը միացնելուց հետո ապահովվում է `wsa_ext_query_cnt`:
- `AuxDrain::drain`-ը վերադարձնում է այս փուլում մշակված մուտքերի քանակը։ `submit_wait`-ը թուլացնում է գրանցված աղբյուրները մեկ անգամ մուտքից առաջ և մեկ անգամ վերադարձից հետո, ուստի ֆունդամենտալ թելից մուտք գործված մուտքերը սպասում ժամանակացույցի չեն, իսկ այլ թելերից մուտք գործված մուտքերը հասնում են արթնման հետ մեկտեղ:
- `WinWake`-ը իրականացնում է `RemoteWake`-ը, `wake`-ը կարելի է կանչել ցանկացած թելից։ Տոմսի փակումից հետո կանչը դառնում է դատարկ օպերացիա։ Թիրախային ցիկլը աշխատում է կամ արդեն կանդ կանգնած ծանուցում կա, դեպքում փոխվում է միայն համատարած փեյրը, թիրախը անգործ լինելիս ուղարկվում է արթնման ձայնագրություն։ `post_cnt`-ը հաշվարկում է իրականում kernel մուտք գործած ուղարկումների քանակը:

### Տոպոլոգիայի հարցում և ժամացույց

- `WinTopo`-ն իրականացնում է `Topology`-ը, կարդում է փոփոխիչների միջուկները, NUMA հանգրվանները և փոփոխիչների խմբերը, ըստ գործընթացի հասանելի խմբերի հարմարում է, և `allowed_cpu_li`-ն կարգավորվում է ըստ հանգրվանի, ֆիզիկական միջուկի, համարի։ `pin_current`-ը խմբային անկիվությամբ կապում է ներկա թելը, `pin_verify`-ն կարդում է խմբի համարը և միակը վերապահում է:
- `WinClock`-ը իրականացնում է `Clock`-ը, `now_ns`-ը և `mono_now_ns`-ը և՛ կարդում են ինտենսիվության հաշիչը։ Հաճախությունը կարդում է միայն առաջին հարցման ժամանակ և կեշում, հաշվարկը կատարվում է 128 բիթանոց միջանկյալ արժեքով՝ փոխանցում խուսափելու համար:
- `platform` մոդուլը գոյություն ունի միայն Windows build-երում, `IS_NATIVE`-ը միշտ ճշմարիտ է:

### Համընդհանուր սոկետներ և բուֆերներ

`net` հատկանիշը պետք է միացված լինի:

- `UnboundSock`-ը փաթեթավորում է դեռ չընդունված որևէ ցիկլի համար դեսկրիպտոր, իրականացնում է `AsRawSocket` և `AsSocket`, կարելի է `domain` և `sock_type`-ով դիտարկել ատրակտիվ ընտանիքը և տեսակը, և թեկանց արժեքով տեղափոխել:
- `WinSock`-ը ցիկլից հիմնված սոկետ է, ապահովում է `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` և `is_bound`, իրականացնում է `AsRawSocket`: `tcp` հատկանիշը միացնելուց հետո լրացուցիչ իրականացնում է `AsKtlsFd`: Տրոհման ժամանակ սկզբում չեղարկվում են այդ տոմսի բոլոր ուղղորդված օպերացիաները, ապա փակվում է դեսկրիպտորը:
- `WinBufPool`-ը ապահովում է `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` և `mapped_byte_cnt`: `WinManagedBuf`-ը ապահովում է `len`, `cap`, `is_empty`, `class`, `as_slice`, իրականացնում է `Deref<[u8]>` և `AsRef<[u8]>`:
- `WinDriver`-ը իրականացնում է `NetDriver`-ը, ապահովում է `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` և `sock_close`: Ցանկացած սոկետ բացվում է օվերլափ, ոչ ժառանգված եղանակով և ամուր է ոչ թուլացնող ռեժիմի: Հիմնելիս կապվում է այս ցիկլի բնակարանին, և `SockCfg`-ի համաձայն կիրառվում է հասցեի վերաօգտագործում, `TCP_NODELAY`, ուղարկման/ընդունման բուֆերներ և `IPV6_V6ONLY`:

### TCP փոխանցում

- `tcp` հատկանիշը միացնելուց հետո `WinDriver`-ը իրականացնում է `TcpDriver`-ը. `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` և `tcp_shutdown`:
- `tcp_accept_unbound`-ը `AcceptEx`-ով ընդունում է, նոր դեսկրիպտորը բացվում է բնակարանի արտաքուրում, կարելի է նախ տեղափոխել այլ միջուկ և հետո հիմնել։ `tcp_connect`-ը և `tcp_connect_with`-ը `ConnectEx`-ով կապ են հաստատում, վերջինը առաջին փաթեթը ուղարկում է ձեռքբեռնման հետ մեկտեղ:
- Վեկտորային ուղարկում/ընդունումը սահմանափակվում է 16 ներդրված `WSABUF`-ով, գերազանցելիս տեղափոխվում է հիշողության հավաքատեղ։ `tcp_send_zc`-ը և `tcp_send`-ը նույնական են, օվերլափ ուղարկումը իրենը չի պատճենում կանչողի բուֆերը:
- `tcp_recv_managed`-ը զրոյական բայտի `WSARecv`-ով սպասում է ընթեռելիությանը, `FIONREAD` կարդալուց հետո ցույց տված ամենափոքր չափի բալքը փոստում է բաժանմունքից։ Եթե տվյալները շատաթուլացվում են այլ կարդողի կողմից, բալքը վերադարձվում է բաժանմունքին և նորից սպասում:
- `fs` և `tcp` հատկանիշները միաժամանակ միացված լինելիս, `WinDriver::send_file_handle`-ը և `SendFileDriver::send_file_raw`-ը `TransmitFile`-ով բլոկային փոխանցում են կատարում, մեկ բլոկի վերին սահմանը 0x7FFF_FFFE բայտ է։ Ֆայլը ժամանակից շուտ ավարտվելիս վերադարձվում է ուղարկված բայտերի քանակը:

### UDP բաշ մշակում և բաժանում

`udp` հատկանիշը պետք է միացված լինի:

- `WinDriver`-ը իրականացնում է `UdpDriver`-ը, ներառում է համատեղ կարգավորում (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ասինխրոն մեկ-փաթեթ և բաշ ուղարկում/ընդունում (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) և ոչ թուլացնող արագ ուղի (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`):
- Մեկ բաշի վերին սահմանը 64 դաթագրամ է, բաժանված ուղարկումը ամենաշատը 512 հատված։ `gso_max_seg`-ը կարդում է `UDP_SEND_MSG_SIZE`-ը՝ որոշելու, թե ապահովողը աջակցում է USO-ի, աջակցելի դեպքում վերադարձնում է ամբողջ նպատակի բյուջեն, իսկ հակառակ դեպքում՝ 1։ Բաժանման ոչ աջակցության կամ սահմանի գերազանցման սխալները ավտոմատ կերպով հետ են գնում փաթեթ առաձգում:
- `set_gro`-ը `UDP_RECV_MAX_COALESCED_SIZE`-ով արգելակում է ընդունման միաձուլումը։ Անհասանելի ապահովողը անտեսում է այդ կարգավորումը։ Ընդունված հաղորդագրության ղեկավարական բուֆերը ստուգվում է երկարությամբ և շեղմամբ յուրաքանչյուր մուտքի համար, կարճված կամ վնասված դեպքում դեկոդավորումը կանգ է առնում:
- `set_tos_ecn`-ը IPv4-ի համար գրում է `IP_TOS`, IPv6-ի համար՝ `IPV6_TCLASS`։ Ընդունող կողմը `IP_RECVTOS` կամ `IPV6_RECVTCLASS`-ով ավելված հոսքի դասից վերցնում է չորս ամենացածր բիթերը որպես ECN կոդավորում:
- Դաթագրամային սոկետները հիմնելիս `SIO_UDP_CONNRESET = FALSE`-ով արգելվում է ICMP պորտ անհասանելիությունը հետագա ընդունումներում դրսևորվել որպես `WSAECONNRESET`։ Նույն ժամանակ միացվում է `IP_RECVTOS`, IPv6-ի համար լրացուցիչ միացվում են `IPV6_RECVTCLASS` և `IP_RECVTOS`:

### Unix դոմենային սոկետներ

`uds` հատկանիշը պետք է միացված լինի:

- `WinDriver`-ը իրականացնում է `UdsDriver`-ը, ապահովում է `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` և `uds_shutdown`:
- Ուղու հասցեն պետք է լինի UTF-8 կոդավորվող ֆայլային համակարգի ուղի։ Դատարկ ուղի, առաջին բայտը NUL լինող ատրակտիվ անուն, ներքին NUL և ավարտի NUL-ով միասին `sun_path`-ում չհամապատասխանող երկարությունը՝ բոլորը մերժվում են:
- Windows-ը պահանջում է, որ `ConnectEx`-ի թիրախային սոկետը նախ լինի տեղական հասցե, ուստի վերապահողը նախ կապում է երեք բայտանոց դատարկ հասցե։ `AcceptEx`-ը յուրաքանչյուր ընդունման ժամանակ ապահովում է երկու կողմերի ամբողջական հասցեների պահոցը և փաստաթղթերի պահանջած պատվածքը:
- `uds_bind`-ը `WSAEADDRINUSE` հանդիպելիս ստուգում է այդ մուտքը։ Միայն այն հնացած սոկետային ֆայլերը, որոնք դեռ վերաքննության կետ են և պրոբային կապը վերադարձնում է `WSAECONNREFUSED`, ջնջվում են և փորձը կրկնվում։ Ակտիվ լսողները, ընդհանուր ֆայլերը, թղթերը և սիմվոլային կապերը պահվում են անփոփոխ:

### Ֆայլային օպերացիաներ և զրոյական պատճենմամբ ուղարկում

`fs` հատկանիշը պետք է միացված լինի:

- `WinFile`-ը իրականացնում է `AsRawHandle` և `Debug`։ Տոմսը պահվում է `Rc<OwnedHandle>`-ով, յուրաքանչյուր ուղղորդված օպերացիա պահում է իր իսկական պատճենը, future-ը չեղարկելիս և արժեքը նետելիս փակումը կատարում է վերջին պահողը:
- `WinDriver`-ը իրականացնում է `FsDriver`-ը. `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ինչպես նաև `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`:
- `file_read_at`-ը և `file_write_at`-ը հասանելի լինելիս զրագրվում են `IoRing`-ի, միացում և անաջակցվող ֆայլային տոմսեր գնում են Overlapped: `file_sync`-ը առաջնորդում է օղակային թարմացում, ձախողման դեպքում հանձնում է `FsOffload`-ին։ `file_set_len`-ը և `file_alloc`-ը կատարվում են `SetFileInformationByHandle`-ի `FileEndOfFileInfo` և `FileAllocationInfo` օգտագործմամբ, վերջինը մեծացնում է ապահովված տիրույթը, բայց չի նվազեցնում։ `file_advise`-ը տվյալներ չի փոխում, ուղղակիորեն վերադարձնում է հաջողություն:
- `overlapped_read_at`-ը և `overlapped_write_at`-ը պատճառաբանում են ավարտման բնակարանի ուղին, որպեսզի հետ գնացած ճյուղը կարելի է փորձարկել օղակ աջակցող kernel-ի վրա։ `fs_offload_pending_cnt`-ը և `fs_offload_orphan_cnt`-ը դիտարկում են անավարտ և չեղարկված, բայց չհավաքված քայլերը:
- `FsOffload`-ը արագվում է առաջին թուլացնող ֆայլային կանչի ժամանակ, մեկ թելով կատարում է բացում, համաժամանակացում, երկարության փոփոխում, նախակատար ապահովում, թվային և թղթային օպերացիաներ։ Քայլերը ուղարկվում են զտիչով, ավարտման արդյունքն ու մեկ արթնումը վերադառնում են ցիկլ, ցիկլի դուրս եկեղեցելիս սկզբում փակվում է զտիչը, ապա սպասվում է թելի ավարտը:
- `ioring_info`-ը վերադարձնում է `Option<IoRingSummary>`: դրա մեջ `version`, `sq_size`, `cq_size` և `can_read`, `can_write`, `can_flush`, `can_cancel` նկարագրում են ներկա օղակը։ `ioring_sentinel_cnt`-ը և `ioring_cqe_cnt`-ը հաշվարկում են արթնման ձայնագրություններն ու ավարտման տարրերը։ Օղակը անհասանելի լինելիս բոլոր օպերացիաները պահում են Overlapped հետ գնում:

### Տեղեկատվական զարգամանի ազդանշաններ

`signal` հատկանիշը պետք է միացված լինի:

- `WinSignal`-ը տեղեկատվական զարգամանի իրադարձային բաժանորդագրության տոմս է։ `WinDriver`-ը իրականացնում է `SignalDriver`-ը. `signal_supported`-ը վերադարձնում է `SignalSet::SHUTDOWN`, ընդգրկում է ընդհատում, դուրս գալ, փակել, անժամանակավորվել և դադարեցնել (`CTRL_CLOSE_EVENT`-ը ներկայացվում է որպես `SignalKind::Close`, `SignalKind::Hangup`-ը ընդամենը Unix-ում է ապահովվում, այստեղ վերադարձվում է անաջակցված)։ `signal_open`-ը ստուգում է պահանջվող բազմությունը, `signal_next`-ը սպասում է հաջորդ մատակարարմանը։ Երկարադիրը թույլ կապիչ կապի միայն սեփական ցիկլին, ցիկլի փքումից հետո կանչը վերադարձնում է սխալ։ Այլ ցիկլի վարորդի միջոցով այդ տոմսի կիրառումը մերժվում է, `signal_close`-ը հոմոմոտ է բաժանորդագրության ազատման: Նոր տոմս բացելուց առաջ հավաքվում են իրականացր

### Չ-Windows cross-build

Չ-Windows նպատակներում վարորդները, ցանցը, ֆայլային և ազդանշանային մոդուլները չեն կոմպիլվում, արտահանվում է միայն `WinError`-ը և `From<WinError> for io::Error`-ը, `platform` մոդուլը նույնպես չի գոյություն ունենում։ Արտաքին workspace-ը հետևաբար կարող է Linux, macOS և այլն շրջանակներում կատարել cross-platform կոմպիլացիա և ստուգում։

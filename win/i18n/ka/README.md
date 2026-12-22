[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio runtime-ის Windows ბექენდი MSVC ტულჩეინისთვის, პირდაპირ დაფუძნებული დასრულების პორტებზე და Windows 11-ის `IoRing`-ზე; ერთკერძიან შესრულების ციკლს აწვდის პროცესორული ჯგუფის ტოპოლოგიას, თრედებს შორის გამოღვიძებას, TCP, UDP, Unix domain სოკეტებსა და ფაილის პრიმიტივებს.

Windows-ის დასრულების პორტი არ ავარაულებს მოვლენის ტიპებს; ერთი მოლოდის დროს შესაძლებელია რამდენიმე დასრულების ჩანაწერის ერთდროული მოყვანა. `hio_win` ყოველ ციკლს ქმნის კონკურენტულობით 1-ის პირადი პორტს, და აკონცენტრებს წარმოშობას, მოყვანასა და გამოღვიძებას იმავე თრედში; ლოგიკური პროცესორი 64-ზე მეტია, აფინია პროცესორული ჯგუფით კოდირდება. ფაილის მოდულისთვის Windows 11-ზე `IoRing`-ის დასრულების მოვლენები `NtAssociateWaitCompletionPacket`-ის მეშვეობით იგივე პორტში იშრობება; ძველი კერნელები და არადასტურებული ოპერაციები Overlapped-ზე უბრუნდება.

## ძირითადი მახასიათებლები

- მრავალპროცესორული ჯგუფები: `WinTopo` `GetLogicalProcessorInformationEx`-ით კითხულობს პროცესორულ ბირთვებს, NUMA კვანცებსა და ჯგუფის აფინიას, ხოლო `GetProcessGroupAffinity`-ით ფილტრავს პროცესისთვის მიუწვდომელ პროცესორებს; CPU-ის იდენტიფიკატორი კოდირდება როგორც `ჯგუფის ნომერი << 6 | ჯგუფის შიგნითი ბითი`, განთავსებისას გამოიწვევა `SetThreadGroupAffinity`.
- ნულოვანი ალოკაციის დასრულების სლოტები: თითოეულ აქტიურ ოპერაციას უკავშირდება 64 ბაითიანი, კეში-რიგზე გათანაბრებული სლოტი; პირველი 32 ბაიტი ზუსტად მოიცავს 64 ბიტის `OVERLAPPED`-ს, კერნელის მიერ დაბრუნებული მისამართი სწორედ სლოტის მისამართია; 4KB გვერდის ბაზის კეში მისამართს სლოტში აიყვანს, უცხო ან არაქმელი მისამართები პირდაპირ იგდება, მისამართზე დეზერენცია არ ხდება. ერთი `GetQueuedCompletionStatusEx`-ით მაქსიმუმ 256 ჩანაწერი იმოდება.
- სისტემური მწოდნის გარე გამოღვიძება: `WinWake` სამსაფეხიანო (მუშავობა, შეტყობნალობა, უქმობა) გაზიარებული დროშით აკოორდინებს გამგზავნს და მიმღებ ციკლს; როცა მიმღები ციკლი მუშავობს ან უკვე მოლოდნის შეტყობნალობა აქვს, მხოლოდ ატომური დროშა იცვლება, ხოლო მხოლოდ იმ შემთხვევაში, როცა მიმღები უკვე უქმოდა, `PostQueuedCompletionStatus`-ით გამოღვიძების ჩანაწერი იგზავნება.
- გაფართოებული მითითებლების ახალი განმარტება: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` ყველა მისამართის ოჯახის მიხედვით ყოველ ციკლში ერთხელ მკვლე და შედეგი კეშირდება, წარუმატებლობაც კეშირდება. ინიციალიზაციისას `XP1_IFS_HANDLES`-ით თითოეული მისამართის ოჯახი მკვლე; მხარდაჭერისას `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` და `FILE_SKIP_SET_EVENT_ON_HANDLE` იდგება, სინქრონული დასრულება უკვე ჩანაწერს არ აგზავნის.
- განათვალისწინებული მიღება: `tcp_recv_managed` ჯერ ნულოვანი ბაითის `WSARecv`-ით მკითხავად მოიცლის, ბუფერს არ იკავებს; შემდეგ `FIONREAD`-ით კითხულობს მკითხავ ბაითების რაოდენობას, მიხივნით აუქრობს ყველაზე მიახლოებელ ზომის კლასს და ერთჯერად კითხულობს.
- UDP სეგმენტაცია და გაერთიანება: `UDP_SEND_MSG_SIZE` სწვრთნის მხარეს სეგმენტაციას (USO) აძლევს, ერთჯერად მაქსიმუმ 512 სეგმენტი; IPv4 მუხტის ზედა ზღვარი 65507 ბაიტი, IPv6-სთვის 65487 ბაიტი; `UDP_RECV_MAX_COALESCED_SIZE` მიღების მხარეს გაერთიანებას (URO) აკტიურებს, `UDP_COALESCED_INFO` და ტრაფიკის კლასი `WSAMSG` კონტროლის ბუფერიდან საზღვრების შემოწმებით ადოდება. სოკეტის გატარებისას `SIO_UDP_CONNRESET`-ით ICMP პორტის მიუწვდომლობის შეცდომის აქტივობა იხურება.
- Unix domain სოკეტები: Windows 10-იდან `AF_UNIX` სტრიმული სოკეტები; მარშრუტი UTF-8-ით კოდირდება და NUL-ით სრულდება, ცარიელი მარშრუტი, NUL-ით დაწყებული აბსტრაქტიული სახელი, შიგნითი NUL და ზედმეტად ხანგრძლივი მარშრუტი უარდება; კლიენტი შეერთებისას ჯერ სამბაითიან ცარიელ მისამართს იკავებს. `WSAEADDRINUSE`-ის დროს მხოლოდ იმ სტაბილური სოკეტის ფაილი წაიფერება, რომელიც კვლავ რე-რესოლუციის წერტილია და პრობის შეერთება `WSAECONNREFUSED`-ს აბრუნებს.
- ფაილისა და კატალოგის პრიმიტივები: Windows 11-ის `IoRing` პოზიციაზე კითხვა-წერასა და რეფრეშს იღებს; დანამატური ჩაწერა, მეტა-მონაცემთა ოპერაციები და ძველი კერნელები Overlapped-ზე იწარმოება; ბლოკირებადი მწოდნები, როგორიცაა გახსნის ტაიმ-აუტი, სიგრძის ცვლილება, კატალოგის ენუმერაცია, პირველი გამოყენებისას დაწყებული ერთთრედიანი `FsOffload`-ზე იდევნება. `TransmitFile` ფაილის ინტერვალს სოკეტში იძლევა, ერთჯერადი ზღვარი 0x7FFF_FFFE ბაიტი.

## ფუნქციის კარიბჭეები

| ფუნქციის სახელი | თანა-აქტივაცია | ახალი შესაძლებლობა |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| ნაგულისხმები ცარიელი ფუნქცია | არანაირი | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | არანაირი | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` განხორციელება |
| `tcp` | `net` | `TcpDriver` განხორციელება, `AcceptEx`/`ConnectEx` შეერთება, ვექტორული გამოგზავნა/მიღება, განათვალისწინებული პაკეტების მიღება |
| `udp` | `net` | `UdpDriver` განხორციელება, 64 პაკეტის ბატჩი გამოგზავნა/მიღება, USO/URO, ECN |
| `uds` | `net` | `UdsDriver` განხორციელება, `AF_UNIX` მარშრუტის კოდირება და სტაბილური მარშრუტის დაბრუნება |
| `fs` | არანაირი | `WinFile`, `IoRingSummary`, `FsDriver` განხორციელება, `IoRing` მკვლევა და `FsOffload` |
| `signal` | არანაირი | `WinSignal`, `SignalDriver` განხორციელება, `simulate_ctrl_event` |

როდესაც `fs` და `tcp` ერთდროულადაა ჩართული, `WinDriver` დამატებით ახორციელებს `SendFileDriver`-ს და წარმოადგენს `send_file_handle` და `send_file_raw`-ს, `TransmitFile`-ით ფაილიდან სოკეტში გადატანას ახორციელებს.

## ფაილის სტრუქტურა

- `src/lib.rs`: მოდულის ორგანიზაცია, ფუნქციის კარიბჭეები და კრეიტის ფესვზე საჯარო ექსპორტი.
- `src/error.rs`: `WinError` და `io::Error`-ად კონვერტაცია.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, სლოტის ცხრილი, გვერდის მისამართის კეში და დასრულების პორტის მოყვანა.
- `src/topo.rs`: `WinTopo`, პროცესორული ჯგუფებისა და NUMA-ის მკვლევა, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: სამსაფეხიანო გამოღვიძების დროშა და `PostQueuedCompletionStatus` გამოღვიძება, `WinWake`-ის განხორციელება.
- `src/ioring.rs`: `IoRing` დინამიური დატვირთვა, `IoRingBridge`, `IoRingSummary` და მოლოდის დასრულების პაკეტის ასოციაცია.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock გაფართოებების კეში და მისამართის კოდირება.
- `src/tcp.rs`: `TcpDriver` განხორციელება, `AcceptEx`/`ConnectEx`, ვექტორული გამოგზავნა/მიღება, განათვალისწინებული პაკეტების მიღება და `TransmitFile`.
- `src/udp.rs`: `UdpDriver` განხორციელება, ბატჩი გამოგზავნა/მიღება, USO/URO კონტროლის შეტყობინებები და პაკეტ-პაკეტზე უკან დაბრუნება.
- `src/uds.rs`: `UdsDriver` განხორციელება, ლოკალური მისამართის კოდირება და სტაბილური მარშრუტის დაბრუნება.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` და Overlapped ფაილის პრიმიტივები.
- `src/signal.rs`: კონსოლის მოვლენების სუბსკრიფცია და `WinSignal`.
- `examples/wake_cancel.rs`: თრედებს შორის გამოღვიძება, ფარგული წყაროს გასუფთავება, დაგვიანებული წარმოშობა და უქმის დაბრუნების დემონსტრაცია.

## გამოყენება და ინტერფეისი

ქვემოთ მოცემული სრული შესრულებადი მაგალითი შეესაბამება `examples/wake_cancel.rs`-ს:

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

### ბაზისური დრაივერი და თრედებს შორის გამოღვიძება

- `WinPlatform` ახორციელებს `Platform`-ს, `probe_topo` ბრუნავს `WinTopo`-ს, `new_driver` ქმნის მიმდინარე თრედს დაკავშირებულ `Rc<WinDriver>`-ს და თრედებს შორის გადასაცემ `WinWake`-ს; `WinDriver::new` ეკვივალენტურად გამოიყენება.
- `WinDriver` ახორციელებს `IoDriver`-ს: `flush_submit` ჯერ აწმენდს ფარგულ წყაროებსა და სიგნალის გადაცემას, `fs` ჩართული იქნება, ასევე ბეჯერულ რიგს აწმენდს; `submit_wait(None)` მოიცლის დასრულებას, გამოღვიძებას ან სიგნალს, `Some(d)` მოლოდის ხანგრძლივობას აზღუდავს, ნულოვანი ხანგრძლივობა ერთხელ არაბლოკირებულად იმოდება; `reclaim_idle` უქმე სლოტის გვერდებს, ორფანულ მუხტს და არაქმელ ღრუბლად მეთოდებს იბრუნებს; გარდა ამისა, წარმოადგენს `has_dirty_reclaim`-ს, `raw_poll_handle`-ს და `local_wake`-ს.
- `WinDriver` აქვს `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` და `nop_with_buf`; `net` ჩართულობის შემდეგ წარმოადგენს `wsa_ext_query_cnt`-ს.
- `AuxDrain::drain` ბრუნავს ამ წრეში დაამუშავებელი ჩანაწერების რაოდენობას. `submit_wait` კერნელში შესვლისას და დაბრუნებისას თითოხან აწმენდს მრეგისტრირებულ წყაროებს, ამიტომ კერძო თრედის მიერ შეტანილი ჩანაწერები ტაიმერის მოლოდინს არ საჭიროებენ, სხვა თრედების მიერ შეტანილი ჩანაწერები გამოღვიძებისას ერთდროულად აღწევენ.
- `WinWake` ახორციელებს `RemoteWake`-ს, `wake` ნებისმიერ თრედში გამოიწვევა. დესკრიპტორის ჩართულობის შემდეგ შეწოდება ცარიელი ოპერაციად იქცევა; მიმღები ციკლი მუშავობს ან უკვე მოლოდნის შეტყობნალობა აქვს, მხოლოდ გაზიარებული დროშა იცვლება, მხოლოდ უქმობისას გამოღვიძების ჩანაწერი იგზავნება. `post_cnt` კერნელში ნამდვილად შესული გადაცემების რაოდენობას ითვლის.

### ტოპოლოგიის მკვლევა და საათი

- `WinTopo` ახორციელებს `Topology`-ს, კითხულობს პროცესორულ ბირთვებს, NUMA კვანცებსა და პროცესორულ ჯგუფებს, პროცესისთვის ხელმისაწვდომი ჯგუფებით ფილტრავს, და `allowed_cpu_li`-ს კვანცით, ფიზიკური ბირთვით და ნომრით სორტირებს. `pin_current` ჯგუფის აფინიით მიმდინარე თრედს აკავშირებს, `pin_verify` ჯგუფის ნომერსა და მასკას ხელახლა კითხულობს და შემოწმებს.
- `WinClock` ახორციელებს `Clock`-ს, `now_ns` და `mono_now_ns` ორივე წარმადობის მრიცხველს კითხულობს; სიხშირე მხოლოდ პირველი მოთხოვნისას კითხულდება და კეშირდება, გარდაქმნაში 128 ბიტიანი შუალედური მნიშვნელობა იყენება ზედმეტი გადაზომის თავიდან ასაცილებლად.
- `platform` მოდული მხოლოდ Windows-ის სივარცლულებში არსებობს, `IS_NATIVE` ყოველთვის მართალია.

### უნივერსალური სოკეტები და ბუფერები

`net` ფუნქციის ჩართვა აუცილებელია.

- `UnboundSock` ჯერ არავის ციკლს მიუკუთვებულ დესკრიპტორს აკაჩუბებს, ახორციელებს `AsRawSocket`-ს და `AsSocket`-ს, `domain`-ით და `sock_type`-ით პროტოკოლის ოჯახისა და ტიპის ნახვა შესაძლებელია, და თრედებს შორის მნიშვნელობით გადატანა მოხდება.
- `WinSock` ციკლს მიღებული სოკეტია, წარმოადგენს `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` და `is_bound`, ახორციელებს `AsRawSocket`-ს; `tcp` ჩართულობის შემდეგ ამახრციელებს `AsKtlsFd`-საც. დესტრუქტორი ჯერ ამ დესკრიპტორის ყველა აქტიურ ოპერაციას აუქმებს, შემდეგ დესკრიპტორს იხურებს.
- `WinBufPool` წარმოადგენს `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` და `mapped_byte_cnt`; `WinManagedBuf` წარმოადგენს `len`, `cap`, `is_empty`, `class`, `as_slice`, ახორციელებს `Deref<[u8]>` და `AsRef<[u8]>`.
- `WinDriver` ახორციელებს `NetDriver`-ს, წარმოადგენს `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` და `sock_close`. ყველა სოკეტი ოვერლეპს, არა-მემკვიდრეობითი რეჟიმით იხსნება და არაბლოკირებადდება; გატარებისას მიმდინარე ციკლის პორტს დაეკავება, და `SockCfg`-ით მისამართის ხელახლა გამოყენება, `TCP_NODELAY`, გამოგზავნა/მიღების ბუფერები და `IPV6_V6ONLY` იყენება.

### TCP გადაცემები

- `tcp` ფუნქციის ჩართულობის შემდეგ, `WinDriver` ახორციელებს `TcpDriver`-ს: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` და `tcp_shutdown`.
- `tcp_accept_unbound` `AcceptEx`-ით მიიღებს, ახალი დესკრიპტორი პორტის გარეთ იხსნება, ჯერ სხვა ბირთვში გადატანა და შემდეგ გატარება შესაძლებელია; `tcp_connect` და `tcp_connect_with` `ConnectEx`-ით შეერთებას ქმნის, მეორე პირველ პაკეტს ხელდაკანა მონაკვეთში აგზავნის.
- ვექტორული გამოგზავნა/მიღება 16 ზედად `WSABUF`-ის შეზღუდვას აკეთებს, ზედმეტი სტეკზე გადაიდის; `tcp_send_zc` და `tcp_send` იგივეა, ოვერლეპული გამოგზავნა თავისთავად მომხმარებლის ბუფერს აღარ აკოპირებს.
- `tcp_recv_managed` ნულოვანი ბაითის `WSARecv`-ით მკითხავად მოიცლის, `FIONREAD` კითხვის შემდეგ მიხივნით მინიმალური ზომის პულის ბლოკს აუქრობს; მონაცემები სხვა მკითხველმა წაიღო, პულის ბლოკი დაბრუნდება და ხელახლა მოისმის.
- `fs` და `tcp` ერთდროულად ჩართული იქნება, `WinDriver::send_file_handle` და `SendFileDriver::send_file_raw` `TransmitFile`-ით ბლოკებად გადატანას ახორციელებს, ერთი ბლოკის ზღვარი 0x7FFF_FFFE ბაიტი; ფაილის წინასწარ დასრულებისას გაგზავნილი ბაითების რაოდენობა ბრუნდება.

### UDP ბატჩი დამუშავება და სეგმენტაცია

`udp` ფუნქციის ჩართვა აუცილებელია.

- `WinDriver` ახორციელებს `UdpDriver`-ს, შეიცავს სინქრონულ კონფიგურაციას (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), ასინქრონულ ერთპაკეტსა და ბატჩი გამოგზავნა/მიღებას (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) და არაბლოკირებულ სწრაფ პარს (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- ერთი ბატჩის ზღვარი 64 დატაგრამია, სეგმენტირებული გამოგზავნა მაქსიმუმ 512 სეგმენტი. `gso_max_seg` `UDP_SEND_MSG_SIZE`-ს კითხულობს, რათა განსაზღვროს, პროვაიდერი USO-ს მხარდაჭერს თუ არა; მხარდაჭერისას მთლიანი მუხტის ბიუჯეტი ბრუნდება, სხვა შემთხვევაში 1; სეგმენტაციის არმხარდაჭერის ან ზღვარის გადაჭარბების შეცდომა ავტომატურად პაკეტ-პაკეტზე უბრუნდება.
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE`-ით მიღების გაერთიანებას აკტიურებს; მიუწვდომი პროვაიდერები ამ პარამეტრს იგნორირებს. მიღებული შეტყობინების კონტროლის ბუფერი სიგრძესა და მიმართებით ჩანაწერი-ჩანაწერად შემოწმდება, მკვეთრად შემთრევა ან დაზიანებისას დეკოდირება წყდება.
- `set_tos_ecn` IPv4-ისთვის `IP_TOS`-ში წერს, IPv6-ისთვის `IPV6_TCLASS`-ში; მიმღები მხრიდან `IP_RECVTOS` ან `IPV6_RECVTCLASS`-ით დართული ტრაფიკის კლასიდან ბოლო ორი ბიტი ECN კოდად იღება.
- დატაგრამული სოკეტი გატარებისას `SIO_UDP_CONNRESET = FALSE`-ით ICMP პორტის მიუწვდომლობის შემდგომი მიღებისას `WSAECONNRESET`-ად გამოვლენას ღობს; ერთდროულად `IP_RECVTOS` ჩართულია, IPv6-სთვის დამატებით `IPV6_RECVTCLASS` და `IP_RECVTOS` იწოფება.

### Unix domain სოკეტები

`uds` ფუნქციის ჩართვა აუცილებელია.

- `WinDriver` ახორციელებს `UdsDriver`-ს, წარმოადგენს `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` და `uds_shutdown`.
- მარშრუტი UTF-8-ში კოდირებადი ფაილური სისტემის მარშრუტი უნდა იყოს; ცარიელი მარშრუტი, NUL-ით დაწყებული აბსტრაქტიული სახელი, შიგნითი NUL და `sun_path`-ში NUL-ით ერთად არმეტოფი სიგრძე უარდება.
- Windows-ის მოთხოვნაა, რომ `ConnectEx`-ის მიმღები სოკეტს ჯერ ლოკალური მისამართი ჰქონდეს, ამიტომ კლიენტი ჯერ სამბაითიან ცარიელ მისამართს იკავებს; `AcceptEx` ყოველი მიღებისას ორივე მხარის სრული მისამართის შენახვასა და დოკუმენტაციით მოთხოლილ სარჩოებს ავთორობს.
- `uds_bind`-ს `WSAEADDRINUSE`-ის დროს ეჭვი ეპარება მითითებულ ჩანაწერს: მხოლოდ იმ სოკეტის ფაილი წაიფერება და ხელახლა დაეჯერება, რომელიც კვლავ რე-რესოლუციის წერტილია და პრობის შეერთება `WSAECONNREFUSED`-ს აბრუნებს; აქტიური სმენითი, ჩვეულებრივი ფაილი, კატალოგი და სიმბოლური ბმულები შეიცვალის.

### ფაილის ოპერაციები და ნულოვანი კოპირებითი გამოგზავნა

`fs` ფუნქციის ჩართვა აუცილებელია.

- `WinFile` ახორციელებს `AsRawHandle`-ს და `Debug`-ს. დესკრიპტორი `Rc<OwnedHandle>`-ით ინახება, თითოეულ აქტიურ ოპერაციას საკუთარი კლონის აქვს, future-ის გაუქმებისა და მნიშვნელობის გაშვების შემდეგ ბოლო მფლობელი იხურება.
- `WinDriver` ახორციელებს `FsDriver`-ს: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ასევე `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` და `file_write_at` ხელმისაწვდომობისას `IoRing`-ში იგზავნება, დანამატური ჩაწერა და არადასტურებული ფაილის დესკრიპტორები Overlapped-ზე გადაიქცევიან; `file_sync` პრიორიტეტულად ბეჯერი რეფრეშს იყენებს, წარუმატებლობის შემდეგ `FsOffload`-ზე გადასცემს; `file_set_len` და `file_alloc` `SetFileInformationByHandle`-ის `FileEndOfFileInfo`-ს და `FileAllocationInfo`-ს იყენებს, მეორე მხოლოდ რეზერვის გაზრდას ახორციელებს და არა შემცირებას; `file_advise` მონაცემებს არ ცვლის, პირდაპირ წარმატებას აბრუნებს.
- `overlapped_read_at` და `overlapped_write_at` აუცილებლად დასრულების პორტის გზას იყენებენ, რაც ხელს უწყობს უკან დაბრუნების არის დადასტურებას ბეჯერზე მხარდაჭერილ კერნელზე. `fs_offload_pending_cnt` და `fs_offload_orphan_cnt` დაუ
- `FsOffload` პირველი ბლოკირებადი ფაილის ოპერაციისას ინიცირდება, ერთი თრედი განაახლებს გახსნას, სინქრონიზაციას, სიგრძის ცვლილებას, წინასწარ დასაქმებას, მეტა-მონაცემთა და კატალოგის ოპერაციებს; ამოცანები არხით მიწოდებულია, დასრულების შედეგი და ერთი გამოღვიძება ციკლში ბრუნდება; ციკლის დასრულებისას ჯერ არხი იხურება, შემდეგ თრედის დასასრულს ვსალოდნება.
- `ioring_info` ბრუნავს `Option<IoRingSummary>`-ს, რომელშიც `version`, `sq_size`, `cq_size` და `can_read`, `can_write`, `can_flush`, `can_cancel` მიმდინარე ბეჯერს აღწერს; `ioring_sentinel_cnt` და `ioring_cqe_cnt` გამოღვიძების ჩანაწერებსა და დასრულების ელემენტებს ითვლის. ბეჯერის მიუწვდომლობისას ყველა ოპერაცია Overlapped უკან დაბრუნებაზე რჩება.

### კონსოლის სიგნალები

`signal` ფუნქციის ჩართვა აუცილებელია.

- `WinSignal` კონსოლის მოვლენების სუბსკრიფცია-დესკრიპტორია; `WinDriver` ახორციელებს `SignalDriver`-ს: `signal_supported` ბრუნავს `SignalSet::SHUTDOWN`-ს, რომელიც ფარავს შეწყვეტას, გასვლას, დახურვას, დაჯავშნასა და დასრულებას (`CTRL_CLOSE_EVENT` დაკავშირებულია `SignalKind::Close`-თან, `SignalKind::Hangup` მხოლოდ Unix-ით არის მიწოდებული და აქ არადასტურებლად ბრუნდება); `signal_open` მოთხოვნილ სიმრავლეს ამოწმებს, `signal_next` შემდეგ გადაცემას მოისწონს. დესკრიპტორი მხოლოდ მსუსტებით მოითხოვს მფლობელ ციკლს, ციკლის განადგურების შემდეგ შეწოდება შეცდომას აბრუნებს; სხვა ციკლის დრაივერით ამ დესკრიპტორის გამოყენება უარდება, `signal_close` იდემპოტენტურად ათავისუფლებს სუბსკრიფციას. ახალი დესკრიპტორის გახსნისას ჯერ წარსულ გადაცემებს იმოდის, მოვლენები მასზე არ არეკვალდება.

### არა-Windows ჯვარედინი კომპილაცია

არა-Windows მიზნებისთვის დრაივერის, ქსელის, ფაილისა და სიგნალის მოდულები არ კომპილდება; ექსპორტირდება მხოლოდ `WinError` და `From<WinError> for io::Error`, `platform` მოდულიც არ არსებობს. ზედაპირიანი workspace შესაბამისად Linux, macOS და სხვა გარემოებში ზედმეტი პლატფორმული კომპილაციასა და შემოწმებას ახორციელებს.

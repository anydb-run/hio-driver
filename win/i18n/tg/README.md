[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Қисми қафоии Windows барои runtime-и hio, мутобиқи занҷири асбобҳои MSVC, мустақиман асосёфта ба completion port ва `IoRing`-и Windows 11, ки ба хатти иҷрои якҳаста топологияи гурӯҳҳои процессорӣ, бедоркунии байнирӯҳонӣ, TCP, UDP, сокетҳои доминии Unix ва праймерҳои файлоиро пешниҳод мекунад.

Completion port-и Windows намуди рӯйдодро фарқ намекунад, дар як интизорӣ метавон чанд сабти completion-ро ҳамзамон ҷамъ кард. `hio_win` барои ҳар хат completion port-и махсус бо дараҷаи ҳамзамонии 1 месозад, submit, harvest ва wakeup-ро ба як рӯҳон ҷамъ мекунад; агар шумораи равандбарони логикӣ аз 64 зиёд бошад, affinity бо коди гурӯҳи процессорӣ ифода мешавад. Қабати файлӣ дар Windows 11 рӯйдодҳои completion-и `IoRing`-ро тавассути `NtAssociateWaitCompletionPacket` ба ҳамон completion port ҷамъ мекунад; дар kernel-ҳои қадим ва амалиёти нодастрас баргашт ба Overlapped амал мекунад.

## Хусусиятҳои асосӣ

- Гурӯҳҳои бешуори процессорӣ: `WinTopo` тавассути `GetLogicalProcessorInformationEx` ядроҳои процессорӣ, нодаҳои NUMA ва affinity-и гурӯҳро мекушояд ва бо `GetProcessGroupAffinity` равандбарҳои барои раванд дастрас набударо филтр мекунад; идентификатори CPU бо `рақами гурӯҳ << 6 | бити дохили гурӯҳ` кодгузорӣ мешавад, ҳангоми ҷойгиркунӣ `SetThreadGroupAffinity` даъо карда мешавад.
- Слоти completion бе тақсимоти ҳофиза: ҳар амали дар ҳаракат буда як слоти 64 байтӣ, мутобиқи қатори cache-ро ишғол мекунад, 32 байти аввал дақиқан 64-битаи `OVERLAPPED`-ро пӯшида мекунад, адресе, ки kernel бармегардонад, адреси слот аст; cache-и асосҳои саҳифаҳои 4KB адресро ба слот бармегардонад, адресҳои бегона ё хайршода бе референсгирӣ мустақиман тарк карда мешаванд. Як даъои `GetQueuedCompletionStatusEx` то 256 сабсро ҷамъ мекунад.
- Бедоркунӣ бе даъои системавӣ: `WinWake` бо нишонаи муштараки сеҳолат (коркунанда, огоҳшуда, хомӯш) мувофиқати байни равонкунанда ва хати мақсаднокро танзим мекунад; агар хати мақсаднок дар ҳолати кор бошад ё огоҳии дар интизорӣ вуҷуд дошта бошад, танҳо нишонаи атомӣ тағйир дода мешавад, танҳо ҳангоми воридшавии мақсаднок ба ҳолати хомӯшӣ бо `PostQueuedCompletionStatus` сабти бедоркунӣ расонида мешавад.
- Тафсири дер-кунандаи нишондиҳандаҳои васеъшуда: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` ҳама барои ҳар оилаи адрес дар дохили ҳар хат як бор пурсида мешаванд ва натиҷа cache карда мешавад, ҳатто нокомӣ cache мешавад. Дар ибодат бо `XP1_IFS_HANDLES` оилаҳои адрес муайян карда мешаванд, агар дастгирӣ карда шаванд, `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` ва `FILE_SKIP_SET_EVENT_ON_HANDLE` танзим мешаванд, анҷоми синхронӣ дигар сабтро расониданӣ нест.
- Гирифтани идорашаванда: `tcp_recv_managed` аввал бо `WSARecv`-и сифрбайтӣ дар интизори хонданӣ аст, буферро ишғол намекунад; сипас бо `FIONREAD` шумораи байтҳои хонданӣ-ро мекушояд, мувофиқи тавсия класси андозаи наздикро истифода мебарад ва сипас якбора мекушояд.
- Тақсимот ва якҷоякунии UDP: `UDP_SEND_MSG_SIZE` тақсимоти ҷони расонӣ (USO)-ро пешниҳод мекунад, дар як амал то 512 қисм, ҳадди баланди пардагирии IPv4 65507 байт, IPv6 65487 байт; `UDP_RECV_MAX_COALESCED_SIZE` якҷоякунии ҷони гирифтӣ (URO)-ро фаъол мекунад, `UDP_COALESCED_INFO` ва намуди трафик аз bufferи идоракунии `WSAMSG` бо санҷиши сарҳуд decode карда мешаванд. Дар ҷазби сокет бо `SIO_UDP_CONNRESET` бахшидани хатои порти дастнораси ICMP хомӯш карда мешавад.
- Сокетҳои доминии Unix: сокетҳои streaming-и `AF_UNIX` аз Windows 10 баъд, роҳ бо UTF-8 кодгузорӣ мешавад ва бо NUL тамом мегардад, роҳи холӣ, номи абстрактӣ, NUL-и дохилӣ ва роҳҳои хеле дароз ҷазъ карда мешаванд; пеш аз пайвастшавии мизоҷонӣ аввал адреси холӣ-и себайтӣ bind мешавад. Дар ҳолати `WSAEADDRINUSE` танҳо файли сокетҳои кӯҳна, ки ҳанӯз нуқтаи бозтафсир бошанд ва пайвасти санҷишӣ `WSAECONNREFUSED` баргардонад, дур карда мешаванд.
- Праймерҳои файлӣ ва каталогӣ: `IoRing`-и Windows 11 хондан/навиштани даромад бо андоза ва таҷдидро ба уҳда мегирад, навиштани иловагӣ, амалиёти metadata ва kernel-ҳои қадим аз Overlapped мегзаранд; даъоҳои блоккунанда ба монанди кушодани роҳ бо таймер, тағйири дарозӣ, аморзании каталог ба `FsOffload`-и як-рӯҳонӣ супурда мешаванд, ки дар аввалин истифода ибодат мешавад. `TransmitFile` бахши файлро ба сокет мефиристад, ҳадди як маротиба 0x7FFF_FFFE байт.

## Дарвозакунии хусусиятҳо

| Номи хусусият | Якҷоя фаъолшавӣ | Имконҳои нав                                                                                        |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Хусусияти холӣ пешфарз | Не       | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Не       | Иҷрои `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`                           |
| `tcp`      | `net`    | Иҷрои `TcpDriver`, пайвасти `AcceptEx`/`ConnectEx`, расонӣ/гирифтани векторӣ, гирифтани идорашаванда                                   |
| `udp`      | `net`    | Иҷрои `UdpDriver`, расонӣ/гирифтани 64-бастагӣ, USO/URO, ECN                                                         |
| `uds`      | `net`    | Иҷрои `UdsDriver`, кодгузории роҳи `AF_UNIX` ва ҷамъоварии роҳҳои кӯҳна                                                  |
| `fs`       | Не       | Иҷрои `WinFile`, `IoRingSummary`, `FsDriver`, муайянкунии `IoRing` ва `FsOffload`                            |
| `signal`   | Не       | Иҷрои `WinSignal`, `SignalDriver`, `simulate_ctrl_event`                                             |

Вақте ки `fs` ва `tcp` якҷоя фаъол бошанд, `WinDriver` иловагӣ `SendFileDriver`-ро иҷро мекунад ва `send_file_handle` ва `send_file_raw`-ро пешниҳод мекунад, бо `TransmitFile` интиқоли файл ба сокет анҷом дода мешавад.

## Сохтори файлҳо

- `src/lib.rs`: ташкили модулиҳо, дарвозакунии хусусиятҳо ва сабки суратҳои китобхона (crate root).
- `src/error.rs`: `WinError` ва табдил ба `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, ҷадвали слотҳо, cache-и адреси саҳифа ва ҷамъоварии completion port.
- `src/topo.rs`: `WinTopo`, муайянкунии гурӯҳҳои процессорӣ ва NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: нишонаи сеҳолатии бедорӣ ва бедоркунӣ бо `PostQueuedCompletionStatus`, иҷрои `WinWake`.
- `src/ioring.rs`: боркунии динамикии `IoRing`, `IoRingBridge`, `IoRingSummary` ва алоқаи пакети интизорӣ.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, cache-и васеъкунии Winsock ва кодгузории адресҳо.
- `src/tcp.rs`: Иҷрои `TcpDriver`, `AcceptEx`/`ConnectEx`, расонӣ/гирифтани векторӣ, гирифтани идорашаванда ва `TransmitFile`.
- `src/udp.rs`: Иҷрои `UdpDriver`, расонӣ/гирифтани бастаҳо, паёмҳои идоракунии USO/URO ва баргашти паём-ба-паёмӣ.
- `src/uds.rs`: Иҷрои `UdsDriver`, кодгузории адреси маҳаллӣ ва ҷамъоварии роҳҳои кӯҳна.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` ва праймерҳои файлӣ бо Overlapped.
- `src/signal.rs`: Обуна ба рӯйдодҳои консол ва `WinSignal`.
- `examples/wake_cancel.rs`: Намоиши бедоркунии байнирӯҳонӣ, хомӯшкунии иловагӣ, пахши муваққатӣ ва баргардонии хомӯшӣ.

## Истифода ва интерфейс

Намунаи пурра ва иҷрошавандаи зерин мувофиқи `examples/wake_cancel.rs` аст:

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

### Driver-и асосӣ ва бедоркунии байнирӯҳонӣ

- `WinPlatform` `Platform`-ро иҷро мекунад, `probe_topo` `WinTopo`-ро бармегардонад, `new_driver` `Rc<WinDriver>`-ро, ки ба рӯҳони ҷорӣ пайваст аст, ва `WinWake`-ро, ки байни рӯҳонҳо гузаронида мешавад, месозад; `WinDriver::new` ҳамдаст аст.
- `WinDriver` `IoDriver`-ро иҷро мекунад: `flush_submit` аввал манбаъҳои иловагӣ ва расонишҳои сигналро хомӯш мекунад, агар `fs` фаъол бошад, сипас қатори доирагӣ-ро хомӯш мекунад; `submit_wait(None)` то анҷом, бедоркунӣ ё сигнал интизор мешавад, `Some(d)` давомнокии интизориро муайян мекунад, давомнокии сифрӣ танҳо як ҷамъоварии но-блоккунанда анҷом медиҳад; `reclaim_idle` саҳифаҳои слотҳои хомӯш, борҳои ҷудосуда ва хукҳои даъвоноки хайршударо бармегардонад; иловагӣ `has_dirty_reclaim`, `raw_poll_handle` ва `local_wake` пешниҳод мешавад.
- `WinDriver` худаш `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` ва `nop_with_buf`-ро дорад; агар `net` фаъол бошад, `wsa_ext_query_cnt` пешниҳод мешавад.
- `AuxDrain::drain` шумораи вурудҳое, ки дар ин давра коркард шудаанд, бармегардонад. `submit_wait` пеш аз воридшавӣ ба kernel ва баъд аз баргашт ҳарду маротиба манбаъҳои бунёдшударо хомӯш мекунад, бинобар ин вурудҳое, ки рӯҳони асосӣ паҳн мекунад, ба таймер интизор намешаванд, вурудҳое, ки рӯҳонҳои дигар мефиравонанд, бо бедоркунӣ якҷоя мерасанд.
- `WinWake` `RemoteWake`-ро иҷро мекунад, `wake` дар ҳар рӯҳон даъо карда мешавад. Баъди бастани handle даъо ба корӣ-намехурдагӣ (no-op) табдил меёбад; агар хати мақсаднок кор кунад ё огоҳии дар интизорӣ бошад, танҳо нишонаи муштарак тағйир меёбад, танҳо ҳангоми хомӯш будани мақсаднок сабти бедоркунӣ расонида мешавад. `post_cnt` шумораи расонишҳое, ки дар хақиқат ба kernel ворид шудаанд, ҳисоб мекунад.

### Муайянкунии топология ва соат

- `WinTopo` `Topology`-ро иҷро мекунад, ядроҳои процессорӣ, нодаҳои NUMA ва гурӯҳҳои процессориро мекушояд, мувофиқи гурӯҳҳои дастраси раванд филтр мекунад ва `allowed_cpu_li`-ро бо ордери нода, ядрои физикӣ, рақам партобида мекунад. `pin_current` рӯҳони ҷориро бо affinity-и гурӯҳ пайваст мекунад, `pin_verify` рақами гурӯҳ ва ниқобро барои санҷиш мекушояд.
- `WinClock` `Clock`-ро иҷро мекунад, `now_ns` ва `mono_now_ns` ҳарду ҳисобкуни перформансро мекушоянд; давлат (frequency) танҳо дар аввалин пурсиш омода шуда cache карда мешавад, табдил бо қимати миёнаи 128-бита барои пешгирии overflow иҷро мешавад.
- Модули `platform` танҳо дар сохтори Windows вуҷуд дорад, `IS_NATIVE` ҳамеша дуруст аст.

### Сокетҳо ва буферҳои умумӣ

Лозим аст, ки хусусияти `net` фаъол бошад.

- `UnboundSock` тасвифкунанда-ро, ки ҳанӯз ба ҳеҷ хат оид нест, мекунҷад, `AsRawSocket` ва `AsSocket`-ро иҷро мекунад, бо `domain` ва `sock_type` оила ва намуди протоколро муайян кардан мумкин аст ва бо қимат (by value) байни рӯҳонҳо интиқол дода мешавад.
- `WinSock` сокетест, ки хат ҷазб кардааст, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` ва `is_bound` пешниҳод мекунад, `AsRawSocket`-ро иҷро мекунад; агар `tcp` фаъол бошад, иловагӣ `AsKtlsFd`-ро иҷро мекунад. Дар таҳримот (destructor) аввал ҳама амалиёти дар ҳаракат буда-и ин handle бекор карда мешаванд, сипас тасвифкунанда баста мешавад.
- `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ва `mapped_byte_cnt`-ро пешниҳод мекунад; `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice`-ро пешниҳод мекунад, `Deref<[u8]>` ва `AsRef<[u8]>`-ро иҷро мекунад.
- `WinDriver` `NetDriver`-ро иҷро мекунад, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ва `sock_close`-ро пешниҳод мекунад. Ҳама сокетҳо бо ҷузъияти (overlap), ноомед (non-inheritable) кушода мешаванд ва но-блоккунанда танзим мешаванд; ҳангоми ҷазб ба completion port-и хати ҷорӣ пайваст мешаванд ва мувофиқи `SockCfg` такрори адрес, `TCP_NODELAY`, buffer-ҳои расонӣ/гирифтӣ ва `IPV6_V6ONLY` татбиқ мешаванд.

### Интиқоли TCP

- Агар хусусияти `tcp` фаъол бошад, `WinDriver` `TcpDriver`-ро иҷро мекунад: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ва `tcp_shutdown`.
- `tcp_accept_unbound` бо `AcceptEx` қабул мекунад, тасвифкунандаи нав берун аз completion port кушода мешавад, метавонад аввал ба ядрои дигар интиқол дода шавад ва сипас ҷазб карда шавад; `tcp_connect` ва `tcp_connect_with` бо `ConnectEx` пайвастӣ месозанд, дуюмӣ паёми аввалинро бо дастдошт (handshake) мефиристад.
- Расонӣ/гирифтани векторӣ бо 16 `WSABUF`-и inline сарҳуд дорад, ағаз пас ба heap интиқол дода мешавад; `tcp_send_zc` бо `tcp_send` якхела аст, расонии overlap худ buffer-и даъоандозро такрор намекунад.
- `tcp_recv_managed` бо `WSARecv`-и сифрбайтӣ дар интизори хонданӣ аст, `FIONREAD`-ро мекушояд ва мувофиқи тавсия блоку хурдтарин андозаи pool-ро истифода мебарад; агар маълумотро дигар донишҷӯ (reader) гирифта бошад, блоку pool баргашта, дубора интизор мешавад.
- Агар `fs` ва `tcp` якҷоя фаъол бошанд, `WinDriver::send_file_handle` ва `SendFileDriver::send_file_raw` бо `TransmitFile` қисмат-қисмат интиқол медиҳанд, ҳадди як қисм 0x7FFF_FFFE байт; агар файл пештар тамом шавад, шумораи байтҳои расидашуда баргашта мешавад.

### Бастакунии UDP ва тақсимот

Лозим аст, ки хусусияти `udp` фаъол бошад.

- `WinDriver` `UdpDriver`-ро иҷро мекунад, дар баргирандаи танзими синхронӣ (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), расонӣ/гирифтани асимпӣ-якбаста ва бастаҳо (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ва роҳи тез-но-блоккунанда (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Ҳадди як баста 64 датаграмма аст, тақсимоти расонӣ то 512 қисм. `gso_max_seg` бо `UDP_SEND_MSG_SIZE` муайян мекунад, ки оё provider USO-ро дастгирӣ мекунад, агар ҳа, тамоми буҷети пардагириро бармегардонад, агар на, 1 баргашта мешавад; хатои нодастрасии тақсимот ё зиёд аз ҳад авто-баъд-ба-баъдӣ (per-packet fallback) мекунад.
- `set_gro` бо `UDP_RECV_MAX_COALESCED_SIZE` якҷоякунии гирифтиро фаъол мекунад; provider-ҳои нодастрас ин танзимо хомӯш мекунанд. Bufferи идоракунии паёми гирифтӣ дарозӣ ва offset-ро як-як санҷиш мекунад, ҳангоми қатъ ё вайроншавӣ decode хомӯш карда мешавад.
- `set_tos_ecn` барои IPv4 `IP_TOS`-ро, барои IPv6 `IPV6_TCLASS`-ро менависад; ҷони гирифтӣ ду битаи поёнӣ аз намуди трафикеро, ки аз `IP_RECVTOS` ё `IPV6_RECVTCLASS` илова карда мешавад, ҳамчун кодаи ECN мегирад.
- Сокети датаграмма дар вақти ҷазб бо `SIO_UDP_CONNRESET = FALSE` аз зоҳиршавии хатои порти дастнораси ICMP дар шакли `WSAECONNRESET`-и гирифтҳои оянда пешгирӣ мекунад; ҳамзамон `IP_RECVTOS` фаъол карда мешавад, барои IPv6 иловагӣ `IPV6_RECVTCLASS` ва `IP_RECVTOS`.

### Сокетҳои доминии Unix

Лозим аст, ки хусусияти `uds` фаъол бошад.

- `WinDriver` `UdsDriver`-ро иҷро мекунад, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ва `uds_shutdown`-ро пешниҳод мекунад.
- Роҳ бояд роҳи файлстӣ бошад, ки бо UTF-8 кодгузорӣ карда мешавад; роҳи холӣ, номи абстрактӣ бо байти аввали NUL, NUL-и дохилӣ ва дарозӣ-е, ки бо NUL-и охирӣ дар `sun_path` ҷойгир нахоҳад шуд, ҳама ҷазъ карда мешаванд.
- Windows талаб мекунад, ки сокет-и мақсади `ConnectEx` аввал адреси маҳаллӣ дошта бошад, бинобар ин мизоҷонӣ аввал адреси холӣ-и себайтӣ bind мекунад; `AcceptEx` ҳар қабулро барои ҷони дуюм (peer) захираи пурраи адрес ва ҳадди лозимии ҳуҷҷатӣ пешгӯйӣ мекунад.
- `uds_bind` ҳангоми `WSAEADDRINUSE` вурудро санҷиш мекунад: танҳо файли сокет-е, ки ҳанӯз нуқтаи бозтафсир бошад ва пайвасти санҷишӣ `WSAECONNREFUSED` баргардонад, пас аз дуркунии худ такрор мешавад; оминдагони фаъол, файлҳои оддӣ, каталогҳо ва линкҳои символикӣ бенағар монда мешаванд.

### Амалиёти файлӣ ва расонии бе-нусл (zero-copy)

Лозим аст, ки хусусияти `fs` фаъол бошад.

- `WinFile` `AsRawHandle` ва `Debug`-ро иҷро мекунад. Handle бо `Rc<OwnedHandle>` нигоҳ дошта мешавад, ҳар амали дар ҳаракат буда clone-и худашро дорад, пас аз бекор кардани future ва тарк кардани қимат охирин дорадагӣ онро мепӯшад.
- `WinDriver` `FsDriver`-ро иҷро мекунад: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ва `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` ва `file_write_at` агар дастрас бошанд ба `IoRing` супурда мешаванд, навиштани иловагӣ ва handle-ҳои файлҳои нодастрас аз Overlapped мегзаранд; `file_sync` афзалият ба таҷдиди доирагӣ (ring flush) медиҳад, нокомӣ ба `FsOffload` супурда мешавад; `file_set_len` ва `file_alloc` бо `FileEndOfFileInfo` ва `FileAllocationInfo`-и `SetFileInformationByHandle` анҷом дода мешаванд, дуюмӣ танҳо захираи пешакӣ-ро зиёд мекунад, хурд намекунад; `file_advise` маълумотро тағйир намедиҳад, мустақиман муваффақиятро бармегардонад.
- `overlapped_read_at` ва `overlapped_write_at` мутлақо аз роҳи completion port мегзаранд, барои санҷиши шохаҳои баргашт дар kernel-е, ки доирагиро дастгирӣ мекунад. `fs_offload_pending_cnt` ва `fs_offload_orphan_cnt` вазифаҳои ноанҷомида ва бекоркарда-аммо-ғарз-нагиридаро мушоҳида мекунанд.
- `FsOffload` дар аввалин даъои блоккунандаи файлӣ ибодат мешавад, як-рӯҳона кушодан, синк, тағйири дарозӣ, пеш-захира, metadata ва амалиёти каталогро иҷро мекунад; вазифаҳо тавассути канал расонида мешаванд, натиҷаи анҷом ва як бедоркунӣ ба хат баргашта мешавад, ҳангоми баромади хат аввал канал баста, сипас поёни рӯҳон интизор мешавад.
- `ioring_info` `Option<IoRingSummary>`-ро бармегардонад, ки дар он `version`, `sq_size`, `cq_size` ва `can_read`, `can_write`, `can_flush`, `can_cancel` доираи ҷориро тавсиф мекунанд; `ioring_sentinel_cnt` ва `ioring_cqe_cnt` сабтҳои бедоркунӣ ва элементҳои completion-ро ҳисоб мекунанд. Агар доира дастрас набошад, ҳама амалиёатҳо ба Overlapped баргашт мекунад.

### Сигналҳои консолӣ

Лозим аст, ки хусусияти `signal` фаъол бошад.

- `WinSignal` handle-и обуна ба рӯйдодҳои консолӣ аст, `WinDriver` `SignalDriver`-ро иҷро мекунад: `signal_supported` `SignalSet::SHUTDOWN`-ро бармегардонад, ки қатъ, хат, бастан, баромадан ва тамомкунӣ (terminate)-ро фаро мегирад (`CTRL_CLOSE_EVENT` ба `SignalKind::Close` табдил дода мешавад, `SignalKind::Hangup` танҳо аз Unix фароҳам омада мешавад, дар ин ҷо нодастрасӣ баргашта мешавад); `signal_open` маҷмӯи даъоро санҷиш мекунад, `signal_next` дар интизори расониши оянда аст. Handle танҳо ишораи даъвонок (weak reference) ба хати соҳиб дорад, пас аз нобудшавии хат даъо хатаро бармегардонад; истифодаи ин handle аз рӯйи driver-и дигар хат рад карда мешавад, `signal_close` қобилияти идераки обунаро дорад. Пеш аз кушодани handle-и нав, расонишҳои гузашта ҷамъ карда мешаванд, рӯйдодҳо дубора ба он нарасонида мешаванд.

### Сохтори cross-compile барои ғайр аз Windows

Дар мақсадҳои ғайр аз Windows, модулҳои driver, шабака, файл ва сигнал сохта намешаванд, танҳо `WinError` ва `From<WinError> for io::Error` сабки (export) мешаванд, модули `platform` ҳам вуҷуд надорад. Саҳи (workspace)-и болоин бинобар ин дар муҳити Linux, macOS ва ғайра сохтори байнаплатформавӣ ва санҷишро анҷом додан мумкин аст.

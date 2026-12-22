[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio işçi zamanı üçün Windows arxa ucu, MSVC alət zəncirinə yönəlmişdir, tamamlanma portu və Windows 11 `IoRing`-ə birbaşa əsaslanır, tək nüvə icra dairəsinə prosesor qrupu topologiyası, axınlar-arası oyanma, TCP, UDP, Unix domen soyetləri və fayl primitivləri təmin edir.

Windows-un tamamlanma portu hadisə növünü fərqləndirmir, bir gözləmə dövründə birdəfəlik bir neçə tamamlanma qeydini toplaya olar. `hio_win` hər dairə üçün paralellik dərəcəsi 1 olan private port yaradır, göndəriş, toplama və oyanma əməliyyatlarını eyni axına bərkidir; məntiqi prosessorların sayı 64-dən çox olduqda, affinitivlik prosesor qrupuna görə kodlaşdırılır. Fayl qatı Windows 11-də `IoRing`-in tamamlanma hadisələrini `NtAssociateWaitCompletionPacket` vasitəsilə eyni porta yönləndirir, köhnə kernel və dəstəklənməyən əməliyyatlar Overlapped-ə geriyadüşür.

## Əsas xüsusiyyətlər

- Çoxlu prosesor qrupu: `WinTopo` `GetLogicalProcessorInformationEx` vasitəsilə prosesor nüvələrini, NUMA düyülərini və qrup affinitivliyini oxuyur, `GetProcessGroupAffinity` ilə proses üçün əlçatmaz prosessorları filtrləyir; CPU müəyyən edicisi `qrup nömrəsi << 6 | qrup daxilində mövqə` kimi kodlaşdırılır, yerləşdirilmə zamanı `SetThreadGroupAffinity` çağırılır.
- Sıfır təyinatlı tamamlanma yuvaları: hər in-proces əməliyyat 64 bayt, keş xəttinə hizalaşdırılmış bir yuvanı zəbt edir, ilk 32 bayt 64-bit `OVERLAPPED`-i tam örtür, kernelin qaytardığı ünvan yuva ünvanıdır; 4KB səhifə əsas ünvan keşi ünvanı yuvaya qaytarır, xarici və ya müddəti bitmiş ünvanlar demaskalanmadan birbaşa atılır. Bir `GetQueuedCompletionStatusEx` maksimum 256 qeydi toplaya bilər.
- Sistem çağırışsız oyanma: `WinWake` işləmə, bildirmə və boşda üç vəziyyətli bölüşünən bayraq göndərən tərəfi və hədəf dairəni koordinasiya edir; hədəf dairə işləyir və ya gözləyən bildiriş mövcuddursa cəmi atom bayraq dəyişdirilir, hədəf boşda vəziyyətə düşdükdən sonra yalnız `PostQueuedCompletionStatus` vasitəsilə oyanma qeydi yerləşdirilir.
- Genişləndirilmiş işarəci gecikmiş təhlili: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` hər ünvan qrupuna görə hər dairə daxilində bir dəfə sorğulanır və nəticə keşdə saxlanılır, uğursuzluq da keşlənir. İntiqadda `XP1_IFS_HANDLES` ilə hər ünvan qrupu yoxlanılır, dəstəklənərsə `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` və `FILE_SKIP_SET_EVENT_ON_HANDLE` quraşdırılır, sinxron tamamlanma artıq qeyd yerləşdirmir.
- İdarəolunan qəbul: `tcp_recv_managed` əvvəlcə sıfır bayt `WSARecv` ilə oxunmağa gözləyir, bufer zəbt etmir; sonra `FIONREAD` ilə oxuna bilən bayt sayını oxuyur, təklifə əsasən ən yaxın ölçü sinfini icarəyə alır və birbaşa oxuyur.
- UDP parçalanması və birləşdirilməsi: `UDP_SEND_MSG_SIZE` göndərmə tərəfdə parçalanma (USO) təmin edir, bir dəfə maksimum 512 parça, IPv4 yük limiti 65507 bayt, IPv6 üçün 65487 bayt; `UDP_RECV_MAX_COALESCED_SIZE` qəbul tərəfdə birləşdirməni (URO) aktivləşdirir, `UDP_COALESCED_INFO` və trafik kateqoriyası `WSAMSG` idarə buferindən sərhədlərin yoxlanılması ilə dekodlaşdırılır. Soyet qəbulu zamanı `SIO_UDP_CONNRESET` ilə ICMP portuna çatılamaz xəta bildirişi bağlanır.
- Unix domen soyetləri: Windows 10-dan etibarən `AF_UNIX` axın soyetləri, yol UTF-8 kodlanır və NUL ilə bitir, boş yol, abstrakt ad, daxili NUL və həddindən artıq uzun yol rədd olunur; müştəri qoşulmazdan əvvəl üç bayt boş ünvanı bağlayır. `WSAEADDRINUSE` olduqda yalnız yenidən təsirləndirmə nöqtəsi qalıb və probya qoşulma `WSAECONNREFUSED` qaytaran köhnə soyet faylı silinir.
- Fayl və kataloq primitivləri: Windows 11-də `IoRing` mövqeləndirilmiş oxuma/yazma və təravətləndirməni daşıyır, əlavə yazma, metadata əməliyyatları və köhnə kernel Overlapped istifadə edir; açma zamanı timeout yolu, uzunluğun dəyişdirilməsi, kataloq siyahıya alınması kimi bloklama çağırışları ilk istifadədə başladılan tək axın `FsOffload`-a həvalə olunur. `TransmitFile` fayl intervalını soyetə ötürür, bir dəfə maksimum 0x7FFF_FFFE bayt.

## Xüsusiyyət qapıları

| Xüsusiyyət adı     | Birgə açılır | Yeni qabiliyyətlər                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Sıfır defolt xüsusiyyət | Yox       | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Yox       | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` realizasiyası                           |
| `tcp`      | `net`    | `TcpDriver` realizasiyası, `AcceptEx`/`ConnectEx` qoşulma, vektor oxuma/göndərmə, idarəolunan qəbul                                   |
| `udp`      | `net`    | `UdpDriver` realizasiyası, 64 paket partiyalı oxuma/göndərmə, USO/URO, ECN                                                         |
| `uds`      | `net`    | `UdsDriver` realizasiyası, `AF_UNIX` yol kodlaması və köhnə yolların geri qaytarılması                                                  |
| `fs`       | Yox       | `WinFile`, `IoRingSummary`, `FsDriver` realizasiyası, `IoRing` probya və `FsOffload`                            |
| `signal`   | Yox       | `WinSignal`, `SignalDriver` realizasiyası, `simulate_ctrl_event`                                             |

`fs` və `tcp` eyni anda açılanda, `WinDriver` əlavə `SendFileDriver` realizasiyası təmin edir və `send_file_handle` ilə `send_file_raw` təklif edir, `TransmitFile` vasitəsilə fayldan soyetə ötürməni tamamlayır.

## Fayl quruluşu

- `src/lib.rs`: modul strukturu, xüsusiyyət qapıları və crate kökündə ictimai eksportlar.
- `src/error.rs`: `WinError` və `io::Error`-a çevrilmə.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, yuva cədvəli, səhifə ünvan keşi və tamamlanma portu toplaması.
- `src/topo.rs`: `WinTopo`, prosesor qrupu və NUMA probya, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: üç vəziyyətli ayıq bayraq və `PostQueuedCompletionStatus` oyanması, `WinWake` realizasiyası.
- `src/ioring.rs`: `IoRing` dinamik yükləmə, `IoRingBridge`, `IoRingSummary` və gözləmə tamamlanma paketinin əlaqələndirilməsi.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock genişləmə keşi və ünvan kodlaması.
- `src/tcp.rs`: `TcpDriver` realizasiyası, `AcceptEx`/`ConnectEx`, vektor oxuma/göndərmə, idarəolunan qəbul və `TransmitFile`.
- `src/udp.rs`: `UdpDriver` realizasiyası, partiyalı oxuma/göndərmə, USO/URO idarə mesajları və paket-üstün geriyadüşmə.
- `src/uds.rs`: `UdsDriver` realizasiyası, yerli ünvan kodlaması və köhnə yol geri qaytarılması.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` və Overlapped fayl primitivləri.
- `src/signal.rs`: konsol hadisə abunəliyi və `WinSignal`.
- `examples/wake_cancel.rs`: axınlar-arası oyanma, köməkçi boşaldma, gözləmə göndərişi və boşda geri qaytarma nümayişi.

## İstifadə və interfeys

Aşağıdakı tam icra olunan nümunə `examples/wake_cancel.rs`-ə uyğun gəlir:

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

### Əsas sürücü və axınlar-arası oyanma

- `WinPlatform` `Platform` realizasiya edir, `probe_topo` `WinTopo` qaytarır, `new_driver` cari axına bağlanmış `Rc<WinDriver>` və axınlar arasında keçirilə bilən `WinWake` yaradır; `WinDriver::new` ekvivalent olaraq istifadə oluna bilər.
- `WinDriver` `IoDriver` realizasiya edir: `flush_submit` əvvəlcə köməkçi mənbələri və siqnal çatdırışlarını boşaldır, `fs` açılanda çevrəni təmizləyir; `submit_wait(None)` tamamlanma, oyanma və ya siqnal üçün gözləyir, `Some(d)` gözləmə müddətini məhdudlaşdırır, sıfır müddət yalnız bir dəfə blok etməyən toplama edir; `reclaim_idle` boş yuva səhifələrini, yetim yükləri və müddəti bitmiş zəif qancaları geri qaytarır; əlavə `has_dirty_reclaim`, `raw_poll_handle` və `local_wake` təklif olunur.
- `WinDriver` öz daxili olaraq `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` və `nop_with_buf` təklif edir; `net` açılanda `wsa_ext_query_cnt` əlçatan olur.
- `AuxDrain::drain` bu dövrdə işlənən giriş sayını qaytarır. `submit_wait` kernelə keçməzdən əvvəl və qayıtdıqdan sonra qeydə alınmış mənbələri bir dəfə boşaldır, beləliklə nüvə axınları tərəfindən təklif olunan girişlər vaxt sayğacı gözləmədən işlənir, digər axınlar tərəfindən təklif olunan girişlər oyanma ilə birlikdə gəlir.
- `WinWake` `RemoteWake` realizasiya edir, `wake` istənilən axından çağırıla bilər. Mütləq bağlandıqdan sonra çağırış no-op-a çevrilir; hədəf dairə işləyir və ya gözləyən bildiriş mövcuddursa cəmi bölüşünən bayraq dəyişdirilir, hədəf boşda olduqda oyanma qeydi yerləşdirilir. `post_cnt` həqiqətən kernelə gedən çatdırışma sayını hesablayır.

### Topologiya probya və saat

- `WinTopo` `Topology` realizasiya edir, prosesor nüvələrini, NUMA düyülərini və prosesor qruplarını oxuyur, proses üçün əlçatan qruplara görə filtrləyir və `allowed_cpu_li`-ni düyü, fiziki nüvə, nömrə əsasında sıralayır. `pin_current` qrup affinitivliyi ilə cari axanı bağlayır, `pin_verify` qrup nömrəsini və maskanı oxuyub yoxlayır.
- `WinClock` `Clock` realizasiya edir, `now_ns` və `mono_now_ns` hər ikisi performans sayğacını oxuyur; tezlik yalnız ilk sorğuda oxunub keşləyilir, çevirmə 128 bit ara dəyərdən istifadə edərək overflow qarşısını alır.
- `platform` modulu yalnız Windows quruluşunda mövcuddur, `IS_NATIVE` həmişə doğrudur.

### Universal soyetlər və buferlər

`net` xüsusiyyəti açılmalıdır.

- `UnboundSock` hələ heç bir dairəyə aid edilməmiş deskrriptoru kapsullayır, `AsRawSocket` və `AsSocket` realizasiya edir, `domain` və `sock_type` ilə protokol qrupunu və növünü baxmaq olar, axınlar arasında qiymət üzrə köçürülə bilər.
- `WinSock` dairə tərəfindən qəbul edilmiş soyetdir, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` və `is_bound` təklif edir, `AsRawSocket` realizasiya edir; `tcp` açılanda əlavə `AsKtlsFd` realizasiya edilir. Tərk zamanı əvvəlcə həmin mütləyin bütün in-proces əməliyyatları ləğv olunur, sonra deskrriptor bağlanır.
- `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` və `mapped_byte_cnt` təklif edir; `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` təklif edir və `Deref<[u8]>` ilə `AsRef<[u8]>` realizasiya edir.
- `WinDriver` `NetDriver` realizasiya edir, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` və `sock_close` təklif edir. Bütün soyetlər örtüklü, irs keçməyən şəkildə açılır və qeyri-bloklamağa quraşdırılır; qəbul zamanı bu dairənin portuna bağlanır və `SockCfg`-ə əsasən ünvan təkraristifadəsi, `TCP_NODELAY`, oxuma/göndərmə buferləri və `IPV6_V6ONLY` tətbiq olunur.

### TCP ötürmə

- `tcp` xüsusiyyəti açılanda, `WinDriver` `TcpDriver` realizasiya edir: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` və `tcp_shutdown`.
- `tcp_accept_unbound` `AcceptEx` ilə qəbul edir, yeni deskrriptor port dışında açılır, əvvəlcə digər çəklərə köçürülə bilər, sonra qəbul edilir; `tcp_connect` və `tcp_connect_with` `ConnectEx` ilə qoşulma qurur, sonuncu ilkin paketi əl sıxışısla birlikdə göndərir.
- Vektor oxuma/göndərmə 16 daxili `WSABUF` sərhədindədir, həddən çox olanda yığmaya köçürülür; `tcp_send_zc` `tcp_send`-e bərabərdir, örtüklü göndərmə özü çağıran tərəfin buferini artıq kopyalamır.
- `tcp_recv_managed` sıfır bayt `WSARecv` ilə oxunmağa gözləyir, `FIONREAD` oxunduqdan sonra təklifə əsasən minimum ölçülü hovuz bloku icarəyə alır; data digər oxucular tərəfindən götürülsə hovuz bloku qaytarılır və yenidən gözləyir.
- `fs` və `tcp` eyni anda açılanda, `WinDriver::send_file_handle` və `SendFileDriver::send_file_raw` `TransmitFile` ilə bloklara bölərək ötürür, bir blok üçün limit 0x7FFF_FFFE bayt; fayl əvvəlcədən bitərsə göndərilmiş bayt sayı qaytarılır.

### UDP partiyalı emal və parçalanma

`udp` xüsusiyyəti açılmalıdır.

- `WinDriver` `UdpDriver` realizasiya edir, sinxron qurğular (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinxron tək paket və partiyalı oxuma/göndərmə (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) və qeyri-bloklamaq sürətli yol (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) daxil olmaqla.
- Bir partiyada maksimum 64 datagram, parçalı göndərmədə maksimum 512 parça. `gso_max_seg` `UDP_SEND_MSG_SIZE` oxuyub provayderin USO-nu dəstəkləyib-dəstəkləmədiyini yoxlayır, dəstəklənərsə bütün yük büdcəsini qaytarır, əks halda 1; parçalanmanın dəstəklənməməsi və ya limitdən keçmə xətaləri avtomoton paket-üstün göndərməyə geriyadüşür.
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE` ilə qəbul birləşdirməsini aktivləşdirir; mövcud olmayan provayder bu quraşdırmayı nəzərə almır. Qəbul mesajının idarə buferi uzunluq və ofsetə görə ardıcılıqla yoxlanır, kəsilmə və ya pozulma zamanı dekoding dayandırılır.
- `set_tos_ecn` IPv4 üçün `IP_TOS`-a, IPv6 üçün `IPV6_TCLASS`-a yazır; qəbul tərəfi `IP_RECVTOS` və ya `IPV6_RECVTCLASS`-da əlavə olunan trafik kateqoriyasının aşağı iki bitini ECN kod nöqtəsi kimi alır.
- Datagram soyetləri qəbul zamanı `SIO_UDP_CONNRESET = FALSE` ilə ICMP portuna çatılamaz xatanın sonrakı qəbullarda `WSAECONNRESET` kimi görünməsini əngəlləyir; eyni vaxtda `IP_RECVTOS` aktivləşdirilir, IPv6 üçün əlavə `IPV6_RECVTCLASS` və `IP_RECVTOS` açılır.

### Unix domen soyetləri

`uds` xüsusiyyəti açılmalıdır.

- `WinDriver` `UdsDriver` realizasiya edir, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` və `uds_shutdown` təklif edir.
- Yol UTF-8-ə kodlanabilən fayl sistem yoludur; boş yol, ilk baytı NUL olan abstrakt ad, daxili NUL və son NUL-dan `sun_path`-a sığmayan uzunluq rədd olunur.
- Windows tələb edir ki, `ConnectEx`-in hədəf soyeti əvvəlcə yerli ünvanı olsun, buna görə müştəri əvvəlcə üç bayt boş ünvanı bağlayır; `AcceptEx` hər qəbulda hər iki tərəfin tam ünvan saxlanışını və sənadda tələb olunan qalığı ayrır.
- `uds_bind` `WSAEADDRINUSE`-ə rast gəlsə həmin qeydiyyatı yoxlayır: yalnız yenidən təsirləndirmə nöqtəsi qalıb və probya qoşulma `WSAECONNREFUSED` qaytaran soyet faylı silindikdən sonra yenidən cəhd edilir; aktiv dinləyicilər, adətən fayllar, kataloqlar və simvolik keçidlər olduğu qalır.

### Fayl əməliyyatları və sıfır kopya göndərmə

`fs` xüsusiyyəti açılmalıdır.

- `WinFile` `AsRawHandle` və `Debug` realizasiya edir. Mütləq `Rc<OwnedHandle>` kimi saxlanılır, hər in-proces əməliyyat öz klonunu saxlayır, future ləğv olunduqdan və qiymət atıldıqdan sonra son tutucu tərəfindən bağlanır.
- `WinDriver` `FsDriver` realizasiya edir: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, eləcə də `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` və `file_write_at` mövcud olduqda `IoRing`-ə göndərilir, əlavə yazma və dəstəklənməyən fayl mütləqləri Overlapped-yə yönləndirilir; `file_sync` əvvəlcə çevrə təravətləndirməsindən istifadə edir, uğursuz olduqda `FsOffload`-a həvalə olunur; `file_set_len` və `file_alloc` `SetFileInformationByHandle`-ın `FileEndOfFileInfo` və `FileAllocationInfo` ilə tamamlanır, sonuncusu yalnız ayrılmış sahəni artırır, kiçilmir; `file_advise` datanı dəyişmir, birbaşa uğur qaytarır.
- `overlapped_read_at` və `overlapped_write_at` məcburi tamamlanma portu yolundan keçir, geriyadüşmə budağını dəstəkləyən kernel üzərində sınaq üçün asanlaşdırır. `fs_offload_pending_cnt` və `fs_offload_orphan_cnt` bitmiş və ləğv olunmuş, lakin toplanmamış tapşırıqları müşahidə edir.
- `FsOffload` ilk bloklama fayl çağırışında başlanır, tək axın açma, sinxronizasiya, uzunluq dəyişdirmə, əvvəlcədən ayrılma, metadata və kataloq əməliyyatlarını icra edir; tapşırıqlar kanal vasitəsilə çatdırılır, tamamlanma nəticəsi və bir oyanma dairəyə qaytarılır, dairə çıxdıqda əvvəlcə kanal bağlanır, sonra axının sonunu gözləyir.
- `ioring_info` `Option<IoRingSummary>` qaytarır, burada `version`, `sq_size`, `cq_size` və `can_read`, `can_write`, `can_flush`, `can_cancel` cari haqha təsvir edir; `ioring_sentinel_cnt` və `ioring_cqe_cnt` oyanma qeydlərini və tamamlanma elementlərini sayır. Haqqh əlçatmaz olduqda bütün əməliyyatlar Overlapped geriyadüşməsi qoruyur.

### Konsol siqnalları

`signal` xüsusiyyəti açılmalıdır.

- `WinSignal` konsol hadisə abunəlik mütləğidir, `WinDriver` `SignalDriver` realizasiya edir: `signal_supported` `SignalSet::SHUTDOWN` qaytarır, fasilə, çıxış, bağlanma, tətbiqetmə və ləğv (`CTRL_CLOSE_EVENT` `SignalKind::Close` kimi əks olunur, `SignalKind::Hangup` yalnız Unix tərəfindən təklif olunur, burada dəstəklənməz qaytarılır) daxildir; `signal_open` istənilən toplusunu yoxlayır, `signal_next` növbəti çatdırışma üçün gözləyir. Mütləq aid olduğu dairəyə yalnız zəif istinad saxlayır, dairə ləğv olunduqdan sonra çağırış xəta qaytarır; digər dairələrin sürücüsü bu mütləyi istifadə etməyə icazə verilmir, `signal_close` idempotent şəkildə abunəliyi azad edir. Yeni mütləq açmazdan əvvəl tarixi çatdırışmalar toplanır, hadisələr onun üzərinə yenidən çalınmır.

### Qeyri-Windows çarpaz quruluş

Qeyri-Windows hədəflərdə sürücü, şəbəkə, fayl və siqnal modulları kompilyasiya olunmur, yalnız `WinError` və `From<WinError> for io::Error` eksport olunur, `platform` modulu da mövcud deyil. Yuxarıdakı iş sahəsi beləliklə Linux, macOS və digər mühitlərdə platforma-arası kompilyasiya və yoxlanışını tamamlaya bilər.

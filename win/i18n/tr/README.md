[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio çalışma zamanı için Windows backend'i, MSVC araç zincirine yönelik, doğrudan tamamlama portu ve Windows 11 `IoRing` üzerine kurulu; tek çekirdekli çalıştırma döngüsüne işlemci grubu topolojisi, iş parçacığı arası uyandırma, TCP, UDP, Unix alan yuvaları ve dosya temel işlemleri sağlar.

Windows'taki tamamlama portu olay türünü ayırt etmez; bir bekleme sırasında birden fazla tamamlama kaydı eşzamanlı olarak hasat edilebilir. `hio_win`, her döngü için eşzamanlılığı 1 olan özel bir port oluşturur; gönderimi, hasadı ve uyandırmayı aynı iş parçacığına çeker. Mantıksal işlemci sayısı 64'ü aştığında, yakınlık işlemci grubu kodlamasına göre yapılır. Dosya katmanı, Windows 11'de `IoRing` tamamlama olaylarını `NtAssociateWaitCompletionPacket` yoluyla aynı porta yönlendirir; eski çekirdekler ve desteklenmeyen işlemler Overlapped'e geri döner.

## Temel Özellikler

- Çoklu işlemci grubu: `WinTopo`, `GetLogicalProcessorInformationEx` ile işlemci çekirdeklerini, NUMA düğümlerini ve grup yakınlığını okur; ardından `GetProcessGroupAffinity` ile sürecin kullanamayacağı işlemcileri filtreler. CPU kimliği `组号 << 6 | 组内位` biçiminde kodlanır; yerleştime `SetThreadGroupAffinity` çağrılır.
- Sıfır atamalı tamamlama yuvaları: Her devam eden işlem, 64 baytlık, önbellek satırına hizalanmış bir yuva kaplar; ilk 32 bayt tam olarak 64 bitlik `OVERLAPPED` yapısını kapsar, çekirdeğin geri döndürdüğü adres yuva adresidir. 4KB sayfa taban adresi önbelleği adresi yuvasına geri çözümler; yabancı veya süresi dolmuş adresler referans verilmeden doğrudan atılır. Tek bir `GetQueuedCompletionStatusEx` çağrısında en fazla 256 kayıt hasat edilir.
- Sistem çağrısız uyandırma: `WinWake`, çalışıyor/bildirildi/beklemede üç durumluk ortak bayrakla gönderen tarafı ve hedef döngüyü koordine eder; hedef döngü çalışıyorsa veya bekleyen bir bildirim varsa yalnızca atomik bayrak değişir, hedef beklemede durumuna geçtiğinde yalnızca `PostQueuedCompletionStatus` ile uyandırma kaydı gönderilir.
- Genişletilmiş imleç tembel çözümleme: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` fonksiyonları adres ailesine göre her döngü içinde bir kez sorgulanır ve sonuç önbelleğe alınır; başarısızlıklar da önbelleğe alınır. Başlatma sırasında `XP1_IFS_HANDLES` ile her adres ailesi keşfedilir; destekleniyorsa `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` ve `FILE_SKIP_SET_EVENT_ON_HANDLE` ayarlanır, senkron tamamlamada artık kayıt gönderilmez.
- Yönetilen alma: `tcp_recv_managed` önce sıfır baytlık `WSARecv` ile okunabilirlik için bekler, tampon harcamaz; ardından `FIONREAD` ile okunabilir bayt sayısını okur, ipucuna en yakın boyut sınıfını ödünç alır ve tek seferde okur.
- UDP segmentasyonu ve birleştirme: `UDP_SEND_MSG_SIZE`, gönderim tarafı segmentasyonunu (USO) sağlar; tek işlemde en fazla 512 segment, IPv4 yükleme üst sınırı 65507 bayt, IPv6 için 65487 bayt. `UDP_RECV_MAX_COALESCED_SIZE`, alma tarafı birleştirmeyi (URO) etkinleştirir. `UDP_COALESCED_INFO` ve trafik sınıfı, `WSAMSG` kontrol tamponundan sınır doğrulamasıyla kod çözülür. Yuva benimsenirken `SIO_UDP_CONNRESET` ile ICMP port erişilemezlik hatası bildirimleri kapatılır.
- Unix alan yuvaları: Windows 10'dan itibaren `AF_UNIX` akış yuvaları; yollar UTF-8 ile kodlanır ve NUL ile biter. Boş yollar, soyut adlar, iç NUL'lar ve aşırı uzun yollar reddedilir. İstemci bağlanmadan önce üç baytlık boş adrese bağlanır. `WSAEADDRINUSE` durumunda yalnızca hâlâ yeniden çözümleme noktası olan ve keşif bağlantısı `WSAECONNREFUSED` dönen bayat yuva dosyaları silinir.
- Dosya ve dizin temel işlemleri: Windows 11'de `IoRing` konumlanmış okuma/yazma ve senkronizasyonu üstlenir; eklemeli yazma, özet bilgi işlemleri ve eski çekirdekler Overlapped üzerinden gider. Zaman aşımı açma, boyut değiştirme, dizin listeleme gibi bloklayan çağrılar, ilk kullanımda başlatılan tek iş parçacıklı `FsOffload`'e devredilir. `TransmitFile`, dosya aralığını yuvaya aktarır; tek işlemde üst sınır 0x7FFF_FFFE bayt.

## Özellik Kapıları

| Özellik adı | Birlikte etkin | Yeni yetenekler                                                                              |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Varsayılan boş özellik | Yok | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Yok | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` uygulamaları                   |
| `tcp`      | `net`    | `TcpDriver` uygulaması, `AcceptEx`/`ConnectEx` bağlantı kurma, vektörlü gönd./alma, yönetilen paket alma |
| `udp`      | `net`    | `UdpDriver` uygulaması, 64 paketli toplu gönd./alma, USO/URO, ECN                                   |
| `uds`      | `net`    | `UdsDriver` uygulaması, `AF_UNIX` yol kodlaması ve bayat yol toplama                                |
| `fs`       | Yok | `WinFile`, `IoRingSummary`, `FsDriver` uygulaması, `IoRing` keşfi ve `FsOffload`                    |
| `signal`   | Yok | `WinSignal`, `SignalDriver` uygulaması, `simulate_ctrl_event`                                       |

`fs` ve `tcp` birlikte etkinleştirildiğinde, `WinDriver` ek olarak `SendFileDriver` uygular; `send_file_handle` ve `send_file_raw` ile `TransmitFile` kullanarak dosyadan yuvaya aktarım gerçekleştirir.

## Dosya Yerleşimi

- `src/lib.rs`: Modül organizasyonu, özellik kapıları ve crate kökünde herkese açık dışa aktarım.
- `src/error.rs`: `WinError` ve `io::Error`'a dönüştürme.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, yuva tablosu, sayfa adres önbelleği ve tamamlama portu hasadı.
- `src/topo.rs`: `WinTopo`, işlemci grubu ve NUMA keşfi, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: Üç durumluk uyanık bayrak ve `PostQueuedCompletionStatus` uyandırma, `WinWake` uygulaması.
- `src/ioring.rs`: `IoRing` dinamik yüklemesi, `IoRingBridge`, `IoRingSummary` ve bekleme tamamlama paketi birleştirme.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock genişletme önbelleği ve adres kodlaması.
- `src/tcp.rs`: `TcpDriver` uygulaması, `AcceptEx`/`ConnectEx`, vektörlü gönd./alma, yönetilen paket alma ve `TransmitFile`.
- `src/udp.rs`: `UdpDriver` uygulaması, toplu gönd./alma, USO/URO kontrol mesajları ve paket bazlı geri dönüş.
- `src/uds.rs`: `UdsDriver` uygulaması, yerel adres kodlaması ve bayat yol toplama.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` ve Overlapped dosya temel işlemleri.
- `src/signal.rs`: Konsol olay aboneliği ve `WinSignal`.
- `examples/wake_cancel.rs`: İş parçacığı arası uyandırma, yardımcı boşaltma, ertelenmiş gönderim ve boş yuva toplama demosu.

## Kullanım ve Arayüz

Aşağıdaki tam çalıştırılabilir örnek `examples/wake_cancel.rs` ile eşleşir:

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

### Temel Sürücü ve İş Parçacığı Arası Uyandırma

- `WinPlatform`, `Platform` uygulaması; `probe_topo` bir `WinTopo` döndürür, `new_driver` geçerli iş parçacığına bağlı bir `Rc<WinDriver>` ve iş parçacıkları arasında aktarılabilecek bir `WinWake` oluşturur; `WinDriver::new` eşdeğer olarak kullanılabilir.
- `WinDriver`, `IoDriver` uygulaması: `flush_submit` önce yardımcı kaynakları ve sinyal iletilerini boşaltır, `fs` etkinse halka kuyruğu da boşaltır; `submit_wait(None)` tamamlama, uyandırma veya sinyal bekler, `Some(d)` bekleme süresini sınırlar, sıfır süre yalnızca tek bir blok yapmayan hasat yapar; `reclaim_idle` boş yuva sayfalarını, yetim yükleri ve süresi dolmuş zayıf kancaları toplar; ayrıca `has_dirty_reclaim`, `raw_poll_handle` ve `local_wake` sağlar.
- `WinDriver` `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` ve `nop_with_buf`'u içinden getirir; `net` etkinleştirildikten sonra `wsa_ext_query_cnt` sağlar.
- `AuxDrain::drain` bu turda işlenen kayıt sayısını döndürür. `submit_wait`, çekirdeğe girmeden önce ve döndükten sonra kayıtlı kaynakları birer kez boşaltır; dolayısıyla çekirdek iş parçacığının eklediği kayıtlar zamanlayıcı beklemez, diğer iş parçacıklarının eklediği kayıtlar uyanmayla birlikte ulaşır.
- `WinWake`, `RemoteWake` uygulaması; `wake` herhangi bir iş parçacığında çağrılabilir. Sap kapandıktan sonra çağrı no-op haline gelir; hedef döngü çalışıyorsa veya bekleyen bildirim varsa yalnızca ortak bayrak değişir, hedef beklemedeyse uyandırma kaydı gönderilir. `post_cnt` gerçekten çekirdeğe ulaşan gönderim sayısını sayar.

### Topoloji Keşfi ve Saat

- `WinTopo`, `Topology` uygulaması; işlemci çekirdeklerini, NUMA düğümlerini ve işlemci gruplarını okur, sürecin kullanılabilir gruplarına göre filtreler ve `allowed_cpu_li`'ni düğüm, fiziksel çekirdek, numara sırasına göre dizer. `pin_current` grup yakınlığıyla geçerli iş parçacığını bağlar, `pin_verify` grup numarasını ve maskesini okuyarak doğrular.
- `WinClock`, `Clock` uygulaması; `now_ns` ve `mono_now_ns` performans sayaçlarını okur; frekans yalnızca ilk sorguda okunur ve önbelleğe alınır, dönüştürme taşmayı önlemek için 128 bit ara değer kullanır.
- `platform` modülü yalnızca Windows derlemelerinde vardır, `IS_NATIVE` her zaman doğrudur.

### Genel Yuva ve Tampon

`net` özelliğinin etkin olması gerekir.

- `UnboundSock`, henüz bir döngüye atanmamış betimleyiciyi sarmalar; `AsRawSocket` ve `AsSocket` uygular, `domain` ve `sock_type` ile protokol ailesi ve türü görüntülenebilir, iş parçacıkları arasında değer bazında taşınabilir.
- `WinSock`, bir döngü tarafından benimsenmiş yuvadır; `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` ve `is_bound` sağlar, `AsRawSocket` uygular; `tcp` etkinleştirilirse ayrıca `AsKtlsFd` uygular. Yıkım sırasında önce bu sapın tüm devam eden işlemleri iptal edilir, ardından betimleyici kapatılır.
- `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ve `mapped_byte_cnt` sağlar; `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` sağlar ve `Deref<[u8]>` ile `AsRef<[u8]>` uygular.
- `WinDriver`, `NetDriver` uygulaması; `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ve `sock_close` sağlar. Tüm yuvalar örtüşen, devralınmayan biçimde açılır ve bloklayan olmayan moda ayarlanır; benimsenirken geçerli döngü portuna bağlanır ve `SockCfg`'ye göre adres yeniden kullanımı, `TCP_NODELAY`, gönd./alma tamponları ve `IPV6_V6ONLY` uygulanır.

### TCP Aktarım

- `tcp` özelliği etkinleştirildikten sonra, `WinDriver`, `TcpDriver` uygulaması: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ve `tcp_shutdown`.
- `tcp_accept_unbound`, `AcceptEx` ile alır; yeni betimleyici port dışında açılır, önce diğer çekirdeklere taşınıp sonra benimsenebilir. `tcp_connect` ve `tcp_connect_with`, `ConnectEx` ile bağlantı kurar; ikincisi ilk paketi el sıkışmayla birlikte gönderir.
- Vektörlü gönd./alma 16 satır içi `WSABUF` sınırına kadar gider, aşınca yığına taşınır; `tcp_send_zc`, `tcp_send` ile aynıdır, örtüşen gönderim zaten çağıran tarafın tamponunu kopyalamaz.
- `tcp_recv_managed`, sıfır baytlık `WSARecv` ile okunabilirlik için bekler, `FIONREAD`'ı okuduktan sonra ipucuna göre en küçük boyutlu havuz bloğunu ödünç alır; veri başka bir okuyucu tarafından alındığında havuz bloğu iade edilir ve yeniden beklenir.
- `fs` ve `tcp` birlikte etkinleştirildiğinde, `WinDriver::send_file_handle` ve `SendFileDriver::send_file_raw`, `TransmitFile` ile blok blok aktarım yapar; blok başına üst sınır 0x7FFF_FFFE bayttır; dosya erken biterse gönderilen bayt sayısı döndürülür.

### UDP Toplu İşleme ve Segmentasyon

`udp` özelliğinin etkin olması gerekir.

- `WinDriver`, `UdpDriver` uygulaması; senkron yapılandırma (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asenkron tek paket ve toplu gönd./alma (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ve blok yapmayan hızlı yollar (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) içerir.
- Toplu üst sınırı 64 datagram, segmentli gönderim en fazla 512 segmenttir. `gso_max_seg`, `UDP_SEND_MSG_SIZE` okuyarak sağlayıcının USO'yu destekleyip desteklemediğini belirler; destekleniyorsa tüm yükleme bütçesini, değilse 1 döndürür; segmentasyon desteklenmiyorsa veya sınır aşımı hatası oluşursa otomatik olarak paket bazlı gönderime geri dönülür.
- `set_gro`, `UDP_RECV_MAX_COALESCED_SIZE` ile alma tarafı birleştirmeyi açar; kullanılamayan sağlayıcılar bu ayarı yoksayar. Alınan mesajın kontrol tamponları uzunluk ve ofsete göre tek tek doğrulanır; kesinti veya bozulma durumunda kod çözme durdurulur.
- `set_tos_ecn`, IPv4 için `IP_TOS`, IPv6 için `IPV6_TCLASS` yazar; alma tarafı, `IP_RECVTOS` veya `IPV6_RECVTCLASS` ile eklenen trafik sınıfının alt iki bitini ECN kod noktası olarak okur.
- Datagram yuvaları benimsenirken `SIO_UDP_CONNRESET = FALSE` ile ICMP port erişilemezlik hatasının sonraki almada `WSAECONNRESET` olarak görülmesi engellenir; ayrıca `IP_RECVTOS` etkinleştirilir, IPv6 için ek olarak `IPV6_RECVTCLASS` ve `IP_RECVTOS` açılır.

### Unix Alan Yuvaları

`uds` özelliğinin etkin olması gerekir.

- `WinDriver`, `UdsDriver` uygulaması; `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ve `uds_shutdown` sağlar.
- Yol, UTF-8'e kodlanabilir bir dosya sistemi yolu olmalıdır; boş yol, ilk baytı NUL olan soyut adlar, iç NUL'lar ve son NUL dâhil `sun_path` içine sığmayan uzunluklar reddedilir.
- Windows, `ConnectEx` hedef yuvasının önce yerel bir adrese sahip olmasını gerektirir; bu nedenle istemci önce üç baytlık boş adrese bağlanır. `AcceptEx` her almada her iki tarafın tam adres depolamasını ve belgenin gerektirdiği payı ayrı tutar.
- `uds_bind`, `WSAEADDRINUSE` durumunda öğeyi denetler: yalnızca hâlâ yeniden çözümleme noktası olan ve keşif bağlantısı `WSAECONNREFUSED` dönen yuva dosyaları silinip yeniden denenir; aktif dinleyiciler, düz dosyalar, dizinler ve simgesel bağlantılar olduğu gibi kalır.

### Dosya İşlemleri ve Sıfır Kopyalı Gönderim

`fs` özelliğinin etkin olması gerekir.

- `WinFile`, `AsRawHandle` ve `Debug` uygular. Sap, `Rc<OwnedHandle>` olarak saklanır; her devam eden işlem kendi klonunu tutar, future iptal edilip değer atılsa bile son elindeki tarafından kapatılır.
- `WinDriver`, `FsDriver` uygulaması: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` ve `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` ve `file_write_at`, mümkün olduğunda `IoRing`'e gönderilir; eklemeli yazma ve desteklenmeyen dosya sapları Overlapped üzerinden gider; `file_sync` önce halka senkronizasyonunu dener, başarısız olursa `FsOffload`'e devredilir; `file_set_len` ve `file_alloc`, `SetFileInformationByHandle` ile `FileEndOfFileInfo` ve `FileAllocationInfo` kullanılarak tamamlanır, ikincisi yalnızca ayrılan alanı büyütür, küçültmez; `file_advise` veri değiştirmez, doğrudan başarı döndürür.
- `overlapped_read_at` ve `overlapped_write_at`, zorunlu olarak tamamlama portu yolunu kullanır; bu, geri dönüş dalını halka destekleyen çekirdekte sabitleyip doğrulamayı kolaylaştırır. `fs_offload_pending_cnt` ve `fs_offload_orphan_cnt`, tamamlanmamış ve iptal edilip henüz hasat edilmemiş görevleri gözlemler.
- `FsOffload`, ilk bloklayan dosya çağrısında başlatılır; tek iş parçacığıyla açma, senkronizasyon, boyut değiştirme, ön ayırma, özet bilgi ve dizin işlemlerini gerçekleştirir. Görevler kanal üzerinden iletilir, tamamlama sonucu ve tek uyandırma döngüye döner; döngü sonlandığında önce kanal kapatılır, ardından iş parçacığının bitmesi beklenir.
- `ioring_info`, `Option<IoRingSummary>` döndürür; içinde `version`, `sq_size`, `cq_size` ile `can_read`, `can_write`, `can_flush`, `can_cancel` mevcut halkayı betimler; `ioring_sentinel_cnt` ve `ioring_cqe_cnt`, uyandırma kayıtlarını ve tamamlama öğelerini sayar. Halka kullanılamadığında tüm işlemler Overlapped geri dönüşünü korur.

### Konsol Sinyalleri

`signal` özelliğinin etkin olması gerekir.

- `WinSignal`, konsol olay aboneliği sapıdır; `WinDriver`, `SignalDriver` uygulaması: `signal_supported`, `SignalSet::SHUTDOWN` döndürür; kesme, çıkış, kapatma, oturum kapatma ve sonlandırma kapsamındadır (`CTRL_CLOSE_EVENT` → `SignalKind::Close` olarak eşlenir, `SignalKind::Hangup` yalnızca Unix tarafından sağlanır, burada desteklenmiyor olarak döner); `signal_open` istenen kümeyi doğrular, `signal_next` bir sonraki iletimi bekler. Sap, bağlı olduğu döngüyü yalnızca zayıf referansla tutar; döngü imha edildikten sonra çağrı hata döndürür; başka bir döngünün sürücüsüyle bu sap kullanılmaya çalışılırsa reddedilir, `signal_close` eşgüdümlü olarak aboneliği serbest bırakır. Yeni sap açılmadan önce geçmiş iletiler hasat edilir, olaylar yeni sapa yeniden oynatılmaz.

### Windows Dışı Çapraz Derleme

Windows dışı hedeflerde sürücü, ağ, dosya ve sinyal modülleri derlenmez; yalnızca `WinError` ve `From<WinError> for io::Error` dışa aktarılır, `platform` modülü de yoktur. Üst katman çalışma alanı bu sayede Linux, macOS vb. ortamlarda platformlar arası derleme ve kontrolü tamamlayabilir.

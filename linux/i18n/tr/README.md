# hio_linux

hio çalışma zamanının Linux arka ucu; hem `io_uring` tamamlama tabanlı olay döngüsü hem de `epoll` hazırlık tabanlı olay döngüsü sunar. Tek çekirdekli yürütme döngüsüne topoloji algılama, işler arası uyandırma, sabit dosya yuvaları, TCP, çekirdek TLS, UDP toplu işleme ve segment birleştirme, Unix alan soketleri ve dosya eşzamansız temel işlemler sağlar.

Bir dağıtım paketi çalışma ortamına göre arka ucu otomatik olarak seçer: yeni çekirdekler `io_uring` kullanır, eski çekirdekler veya kısıtlı konteynerler `epoll`'a düşer. Her iki döngü de aynı ortak tipleri paylaşır; `LinuxDriver` ve tüm sapalar derleme zamanı arka ucunun birer sayacıdır, protokol katmanı gerçek uygulamanın farkında olmak zorunda değildir.

Tamamlama tabanlı çekirdek istekleri dönmelerinden önce tamponları ve betim durumunu sürekli tutar; sıradan sistem işleri ise hiçbir halka ile ilişkili değildir. `hio_linux`, halka örneklerini, uçuşta yuvaları ve tampon havuzlarını tek bir çalışma çekirdeğine sabitler; yalnızca işler arası uyandırma sapası `LinuxWake` paylaşılır. Uyandırma öncelikli olarak paylaşılan atomik uyanık bayrağı üzerinden yapılır; aynı süreçteki çalışma çekirdekleri tamamlama olaylarını doğrudan mesaj halkası iletebilir.

## Temel Özellikler

- Çift arka uç otomatik uyum: `LinuxBackend` otomatik, zorunlu `io_uring` ve zorunlu `epoll` modlarını ayırt eder. Otomatik mod, algılama sonucunu süreç düzeyinde üç durumlu önbelleğe kaydeder (bilinmiyor, kullanılabilir, kullanılamaz). Bilinmiyorsa önce `io_uring_disabled` kontrol edilir, ardından gerçekte halka oluşturulur; başarıda kullanılabilir olarak, yetenek reddedilmesinde kullanılamaz olarak kaydedilir. Kullanılabilirse doğrudan halka oluşturulur; çalışma zamanında devre dışı bırakılırsa kullanılamaz olarak değiştirilir. Kullanılamazsa doğrudan `epoll` üzerinden gider. Geçici kaynak eksikliği yalnızca düşürme yapar, önbelleği değiştirmez.
- Hatalarda anında düşürme: `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` veya `EINVAL` döndürdüğünde kalıcı olarak kullanılamaz kaydedilir ve `epoll`'a geçilir. `io_uring_disabled=2` olan sistemlerde algılama yapılmaz. Geçici eksiklik dışındaki diğer hatalar olduğu gibi yukarı iletilir ve önbelleğe alınmaz.
- Saplar arka uçlar arasında anında hata verir: `epoll` döngüsüne ait bir soketi veya dosyayı `io_uring` sürücüsüne vermek `InvalidInput` üretir; o döngüye ait olmayan tanımlayıcılara dokunulmaz.
- Sıfır sarmalayıcı çekirdek arayüzü: gönderim kuyruğu öğeleri, tamamlama kuyruğu öğeleri ve paylaşılan halka başı, çekirdek ABI'sine bayt bayt eşitlenir; derleme dönemi boyut ve ofset iddiaları ile doğrulanır, üçüncü taraf sarmalayıcı kütüphane kullanılmaz.
- Kademeli özellik müzakeresi: halka başlatma, çekirdek sürüm destek seviyesine göre `EINVAL` bayraklarını düşürür; işlem kodu keşfi ve halka betikçisi kaydı, mümkün olduğunca etkinleştirilir ve mevcut değilse genel yola düşer.
- Hibrit çekirdekler arası uyandırma: `LinuxWake`, uyanık bayrağını, `eventfd` ve hedef halka betikçisini tutar; hedef çekirdek uyku hâlinde değilse sistem çağrısı tetiklenmez, iş çekirdekleri arası öncelik `IORING_OP_MSG_RING` sıfır sapayla iletmeye aittir, sıradan iş parçacıkları `eventfd`'ye düşer.
- Asenkron iptal ve yetim geri kazanımı: `OpFuture`, yoldaki durum terk edildiğinde tampon sahipliğini yuva bağlamına devreder ve asenkron iptali sıraya koyar; çekirdek gecikmeli dönüşten sonra tamponu, tampon halkası ödünç bloğunu veya yeni kabul betikçisini serbest bırakır.
- Tek gönderim bekleme: Uyandırma yoklaması ve bekleyen gönderimler aynı `submit_and_wait(1, ...)` ile çekirdeğe alınır; bekleme turu artık gönderim için ek bir sistem çağrısı ödemez.
- Geçici tampon yeniden kullanımı: Kısa yol açma ve küçük dağıtım-toplama işlemleri sürücü içindeki `ScratchPool`'u paylaşır; yol tamponu ve `iovec` tablosu tur bazında yeniden kullanılır, boşta iken saklama sınırına göre sınırlı hızda geri alınır.
- Tek slot araması: Tamamlanma olayları tek `get_checked_mut` çağrısıyla nesli doğrulayıp slotu alır; serbest bırakılmış veya süresi dolmuş tamamlamalar doğrudan atılır, tablo tekrar aranmaz.
- Eşzamanlı sonlandırma: `LinuxFile` ve `LinuxSock` ortak tek `Rc<OwnedFd>` paylaşır; uçuştaki işlemler klon tutar; `Drop`, varsayılan `file_drop` / `sock_drop` üzerinden çağrı yapan iş parçacığında iptal güvenliğiyle serbest bırakır, kuyruğa görev koymaz.
- Koşullu boşta geri alma: `has_dirty_reclaim`, yalnızca slab'ta geri alınabilir sayfa varsa, geri alma kancası kayıtlıysa veya geçici tampon saklama sınırını aşıyorsa true yapar; bu sayede boşta döngü boş dönmeden sonsuza dek bekleyebilir.
- Ortogonal özellik dilimleri: `uring`, `poll` ile `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` birbirinden bağımsız olarak derleme zamanı kapılıdır; Linux dışı hedefler boş kütüphane olarak derlenir, üst düzey çalışma alanının platformlar arası denetimi tamamlayabilmesini sağlar.
- Donanım ve ortam algılama: Paylaşılan topoloji algılaması, tek bir taramada izin verilen her CPU'nun `cpu_capacity` değerini okur; anlık görüntü doğrudan nihai Perf/Eff sınıflandırmasını verir (`/sys/devices/cpu_atom/cpus` listesi ve `cpu_capacity` uç değerleri; ikisinden de bilgi yoksa Perf kabul edilir); `tune` modülü, mevcut sürecin cgroup v2 `cpu.max` (veya v1 `cpu,cpuacct` bağlamasındaki `cpu.cfs_quota_us`) ebeveyn zinciri boyunca CPU kotasını belirler, ACPI platform güç seviyesinden veya pil durumundan düşük güç modunu tespit eder; `ProfileEnv`, `hio` çalışma zamanı oluşturucusu tarafından derlenir ve yalnızca temel sayfa boyutu ile ön ayarları taşır; kota, düşük güç ve topoloji anlık görüntüsü, `HardwareProfile` türetilirken dikkate alınır. `probe_eff_cpu_li` aynı algılama geçişinde enerji-verimli çekirdek listesini verir, `confine_eff_cpu` bloklanan worker'ları bu kümeyle sınırlar, `bind_local_numa` ilk izin verilen çekirdeğin NUMA düğümü için `MPOL_PREFERRED` ayarlar; topolojiyi zaten elinde tutan çağrıcılar düğümü doğrudan belirtmek için `bind_local_numa_node` kullanır; çekirdek desteklemiyor, izin yetersiz veya düğüm aralık dışıysa hata yerine `false` döndürülür.
- Ortak Linux temel işlemleri: topoloji, saat, sinyal motoru, toplu dizin tarama, süreç türetme, ortak bellek, dosya izleme ve çekirdek TLS [hio_linux_sys](https://docs.rs/hio_linux_sys) tarafından merkezi olarak uygulanır; bu crate yalnızca sözleşme bağlama ve yeniden dışa aktarım yapar.

## Özellik Kapıları

- Varsayılan özellikler (`uring`, `poll`): Çift arka uçtan biri seçilebilir
- `uring` (`hio_uring` özelliğini de etkinleştirir): `io_uring` tamamlama tabanlı döngü ve `hio_uring` ham halka işlem kodu sabitleri
- `poll` (`hio_epoll` özelliğini de etkinleştirir): `epoll` hazır olma tabanlı döngü
- `net` (`hio_posix/net` ve her iki arka uçtaki `net` özelliklerini de etkinleştirir): Her iki arka uç tarafından ortak kullanılan `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`; `io_uring` sabit dosya yuvası tablosu
- `tcp` (`net`, `hio_posix/tcp` ve her iki arka uçtaki `tcp` özelliklerini de etkinleştirir): `TcpDriver`; `io_uring` arabellek halkasıyla yönetilen paket alma (`ENOBUFS` yeniden doldurma dahil) ve `SEND_ZC`, `epoll` hazır olma sürücülü alım/gönderim
- `ktls` (`hio_linux_sys/ktls` özelliğini de etkinleştirir): `SOL_TLS` / `TCP_ULP` anahtar kurulumu; `tcp` ile birlikte etkinleştirildiğinde `LinuxSock` `AsKtlsFd` işlevini gerçekleştirir, bu özellik açıldığında `ktls_supported` algılama sonucunu raporlar, `install_ktls` alım/gönderim anahtarlarını `install_ktls_stream` üzerinden kurar
- `udp` (`net`, `hio_posix/udp` ve her iki arka uçtaki `udp` özelliklerini de etkinleştirir): `UdpDriver`, toplu alım/gönderim, `set_ttl` / `dont_frag_ok` ve engelsiz ani hızlı yol; `io_uring` ayrıca GSO/GRO parçalama/birleştirme desteğine sahiptir
- `uds` (`net`, `hio_posix/uds` ve her iki arka uçtaki `uds` özelliklerini de etkinleştirir): `UdsDriver` uygulaması, `AF_UNIX` yolları ve soyut soketler için asenkron bağlantı kurma, alım/gönderim
- `fs` (`hio_posix/fs`, `hio_linux_sys/fs` ve her iki arka uçtaki `fs` özelliklerini de etkinleştirir): `LinuxFile`, `FsDriver` konumlandırılmış okuma/yazma, `O_DIRECT`, `fsync`/`fdatasync`, ön tahsis ve dizin yönetimi
- `signal` (`hio_posix/signal`, `hio_linux_sys/signal` ve her iki arka uçtaki `signal` özelliklerini de etkinleştirir): `SignalDriver`, `LinuxSignal`; her iki arka uç `sigaction` işleyicisini ve uyandırma tanımlayıcı yuvalarını ortak kullanır
- `shm` (`hio_linux_sys/shm` ve her iki arka uçtaki `shm` özelliklerini de etkinleştirir): `ShmDriver` ve `LinuxShm`
- `proc` (`hio_linux_sys/proc` ve her iki arka uçtaki `proc` özelliklerini de etkinleştirir): `ProcSpawnDriver`, `proc_spawn` ve `proc_kill`
- `tty` (`hio_posix/tty` ve her iki arka uçtaki `tty` özelliklerini de etkinleştirir): `TtyDriver` ve `PosixRawGuard`
- `watch` (`hio_linux_sys/watch` ve her iki arka uçtaki `watch` özelliklerini de etkinleştirir): `WatchDriver`, dizin izleme, süreç çıkışını bekleme, ham tanımlayıcı bekleme ve `LinuxMountWatch` / `LinuxMountWatchHandle`

En az `uring` veya `poll`'den biri gereklidir, aksi hâlde Linux hedefinde derleme başarısız olur. `fs` ve `tcp` aynı anda açıldığında `LinuxDriver` ek olarak `SendFileDriver` uygular: `io_uring` boru havuzunda `splice` kullanır, `epoll` `sendfile` kullanır.

## Dosya Düzeni

Bu crate yalnızca arka uç seçimi ve taşınabilir sapa katmanını barındırır; iki olay döngüsünün uygulaması ilgili arka uç crate'lerinde yer alır.

- `src/lib.rs`: Modül organizasyonu, özellik kapıları ve crate kök genel dışa aktarımı.
- `src/tune.rs`: P/E çekirdek türü ve enerji verimliliği çekirdeği listesi, cgroup CPU kotası, düşük güç durumu ve NUMA yerel bağlama algılama.
- `src/select/mod.rs`: `LinuxBackend` seçimi, tek seferlik algılama, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` ve ilgili tanımlayıcı numaralandırmaları arasındaki sözleşme aktarımı; `forward!`, `forward_pair!`, `forward_async_triple!` gibi bildirim makroları varyanta göre aktarım uygulamaları üretir.
- `src/select/cache.rs`: Süreç düzeyinde `io_uring` kullanılabilirliği için üç durumlu önbellek (bilinmiyor, kullanılabilir, kullanılamıyor); her iş çekirdeği aynı algılama sonucunu paylaşır.
- `src/select/fut.rs`: Arka uca göre future doğrudan iletir, ek bir coroutine katmanı sarmalamaz; böylece fazladan bir tarama ve tekrar eden durum makinesini ortadan kaldırır.
- `src/select/net.rs`: Her iki arka uç tarafından ortak kullanılan `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` ve `LinuxSock`'ın `AsKtlsFd` anahtar kurulumu.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Her sürücü sözleşmesini geçerli arka uca göre `io_uring` veya `epoll`'a yönlendirir.
- Topoloji, saat, sinyal motoru, toplu dizin taraması, süreç türetme, paylaşılan bellek, dosya izleme ve çekirdek TLS hio_linux_sys tarafından uygulanır; crate kökü yalnızca `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` ve kTLS arayüzlerini yeniden dışa aktarır.
- `io_uring` tamamlama tabanlı uygulaması (çekirdek ABI, halka, iptal, uyandırma, soket, tampon halkası ve dosya temel işlemleri) [hio_uring](https://docs.rs/hio_uring) içinde yer alır.
- `epoll` hazırlık tabanlı uygulaması [hio_epoll](https://docs.rs/hio_epoll) içinde yer alır.
- `examples/wake_cancel.rs`: İş parçacıkları arası uyandırma, asenkron boş işlem ve zaman aşımı tampon iadesi örneği.

## Kullanım ve Arayüz

Aşağıdaki tam çalışır örnek `examples/wake_cancel.rs` dosyasına karşılık gelir:

```rust
//! Tek bir Linux olay döngüsünde karışık uyandırma, eşzamansız boş işlem ve zaman aşımı tampon iadesi.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// io_uring döngüsü.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Çalıştırma demo'su.
  pub fn run() -> io::Result<()> {
    // Ham boş işlem ve zaman aşımı yuvası yalnızca tamamlama tabanlı arka uçta bulunur.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Sıradan sistem işleri halka tutmadığından yalnızca olay sayacını artırabilir.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Eşzamansız boş işlem aynı döngü aracılığıyla tamamlanır.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Zaman aşımı tamponun canlı kalmasını sağlar, süre dolunca orijinal hâliyle iade edilir.
    let mut timeout = pin!(uring(&driver).timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Arka Uç Seçimi

- `LinuxBackend::Auto` varsayılan olarak otomatik algılama yapar: öncelik ortam değişkeni `HIO_LINUX_BACKEND`'dedir, ardından `/proc/sys/kernel/io_uring_disabled` okunur, son olarak gerçek bir `io_uring_setup` ile doğrulama yapılır; başarıyla oluşturulan halka doğrudan kullanıma verilir, ek algılama halkası oluşturulmaz.
- `HIO_LINUX_BACKEND` `auto`, `uring`, `io_uring`, `epoll` ve `poll` değerlerini kabul eder; diğer değerler `InvalidInput` döndürür.
- `LinuxDriver::with_backend` arka ucu açıkça zorlayabilir; derlenmemiş bir arka uç istenirse `Unsupported` döner.
- `LinuxDriver::backend` fiilen kullanılan `IoUring` veya `Epoll`'u döndürür.
- `LinuxPlatform::new_driver`, `LinuxDriver::new` ile eşdeğerdır ve otomatik modu kullanır.

### Temel Sürücü ve Çekirdekler Arası Uyandırma

- `LinuxPlatform`, `Platform` uygulamasını sağlar; `new_driver` ile mevcut iş parçacığına bağlı `Rc<LinuxDriver>` ve iş parçacıkları arası aktarılabilen `LinuxWake` oluşturulur.
- `LinuxDriver`, `IoDriver`'ı (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) uygular ve `cfg`, `live_slot_cnt`, `as_uring` ile `as_epoll` üyelerini sağlar. Tamamlama yöntemleri ve döngü gözlem yöntemleri (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) belirli döngülere aittir; `as_uring()` ile `UringDriver` örneği alındıktan sonra çağrılır.
- `LinuxWake`, `RemoteWake` uygular; `wake` sıradan işler içindir, `wake_from_core` ise çağıran işin sürücüyü tuttuğu ve her iki ucun da `io_uring` olduğu durumda öncelikli olarak mesaj halkasıyla doğrudan iletim yapar, aksi hâlde `eventfd`'ye düşer.

### Topoloji Keşfi ve Saat

- `LinuxTopo`, `Topology` uygulamasını sağlar; sistem CPU'larını, NUMA düğümlerini, aşırı iş parçacıklı grupları ve cpuset/cgroup kısıtlamalarını okuyarak çekirdek yakınlık bağlaması sunar.
- `LinuxClock`, `Clock` uygulamasını sağlar; `mono_now_ns` monoton nanosaniye zaman damgası döndürür.
- `platform::IS_NATIVE`, geçerli derlemenin Linux platformuna yönelik olup olmadığını belirtir.

### Genel Soketler ve Sabit Dosya Tablosu

`net` özelliğinin etkin olması gerekir.

- `UnboundSock`, henüz belirli bir olay döngüsüne bağlı olmayan alt katman soket tanımlayıcısını kapsar (`AsRawFd` ve `AsFd` uygular, `domain` / `sock_type` protokol ailesi ve türü için); `sock_adopt` ile hedef çekirdeğe taşınabilir.
- `LinuxSock`, `io_uring` veya `epoll` varyantlarından oluşur; `raw_fd`, `domain`, `sock_type` ve `detach_fd` sunar. `io_uring` varyantında ayrıca sabit dosya yuvası indeksi `fixed_idx` vardır; sahiplik çözümlendiğinde yuva otomatik olarak kayıttan çıkarılır ve tanımlayıcı kapatılır.
- `LinuxBufPool`, `LinuxManagedBuf` ve `LinuxManagedBufRaw`, sayfa arenaları üzerinden yönetilen alım arabellekleri sunar; `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` ve `mapped_byte_cnt` değerlerini gözlemler ve doğrudan bir arabellek `alloc` ile kiralanabilir (dönüş değeri `IoResult` şeklindedir). `tcp` etkinleştirildiğinde `io_uring` varyantı ayrıca `pbuf_active`, `pbuf_inc` ve `enobuf_cnt` üyelerini sunar; bu üç gözlem `epoll` havuzlarında `None` döndürür (hazır arka uçlarda sağlanan arabellek döngüsü yoktur), tamamlama havuzları ise her zaman somut değerler döndürür. `epoll` varyantı, çekirdek tarafından sağlanan bayt ipuçlarına göre gerektiğinde arabellek kiralar.
- `LinuxDriver`'ın her iki arka ucu da `NetDriver` uygular (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, varsayılan `sock_drop`); sabit dosya tablosu gözlemleri (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll` altında sıfır döner.

### TCP Aktarımı ve Çekirdek Şifreleme

- `tcp` özelliği etkinleştirildikten sonra `LinuxDriver`, `TcpDriver` uygulamasını sağlar; `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO bağlantı kurulumu desteği), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ve `tcp_shutdown` kapsar.
- `tcp` ve `ktls` aynı anda etkinleştirildiğinde `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` sabitleri ile `TlsCryptoInfo` serisi yapılar dışa aktarılır. `LinuxSock`'un `AsKtlsFd` uygulaması, `ktls_supported` aracılığıyla `probe_kernel_tls` önbellek sonucunu bildirir; `install_ktls`, `install_ktls_stream` üzerinden akış dışı tanımlayıcıları reddettikten sonra gönderim ve alım anahtarlarını enjekte eder.

### UDP Toplu İşleme ve Segment Agregasyonu

`udp` özelliğinin etkin olması gerekir.

- `LinuxDriver`, `UdpDriver` arayüzünü uygular; buna senkron yapılandırma (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asenkron tek paket ve toplu alım/gönderim (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ile blokalamasız hızlı yollar (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) dahildir.
- Toplu işlem üst sınırı, toplu kapasiteye göre belirlenir; GSO tek paket yük üst sınırı, protokol ailesine göre IPv4'te 65507 bayt / yerel IPv6'da 65487 bayt olarak sınırlanır (`gso_max_seg` sorgulaması başarısız olursa veya geri düşürülürse 1 döndürülür). Çekirdek `UDP_SEGMENT`'i desteklemiyorsa veya sınır aşıldığında hata döndürüyorsa, otomatik olarak parçalama yapılır veya `sendmmsg` yoluyla gönderim gerçekleştirilir.

### Unix Alan Soketleri

`uds` özelliğinin etkin olması gerekir.

- `LinuxDriver`, `UdsDriver` uygulamasını sağlar; `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ve `uds_shutdown` sunar, yol ve soyut ad alanı soketlerini destekler.

### Dosya İşlemleri ve Kopyasız Gönderim

- `fs` özelliği açıldığında `LinuxFile` (`raw_fd` ve `AsRawFd`) dışa aktarılır; `LinuxDriver` `FsDriver` uygular, `Cap::direct_io` doğru, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` altında `SyncMode::Data` ve `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` kullanır, `epoll` altında karşılığı `fdatasync`, `SyncMode::Full` `fsync` kullanır), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, varsayılan `file_drop`, ayrıca `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `fs` ve `tcp` aynı anda açıldığında `LinuxDriver` `SendFileDriver::send_file_raw` uygular: `io_uring`, çekirdek içinde eşleştirilmiş boru havuzunu önbellekleme yoluyla `splice` ile dosya aralıklarını eşzamansız olarak akış soketine aktarır; `epoll` aynı sıfır kopyalı gönderimi `sendfile(2)` ile tamamlar.
- `io_uring` sabit tampon destekler: `register_buf_li`, `IoSliceRaw` listesiyle `IORING_REGISTER_BUFFERS` kaydeder; `file_read_fixed_at` ve `file_write_fixed_at`, yuva indeksine göre `READ_FIXED` / `WRITE_FIXED` kullanır, böylece her transferdeki sayfa kilitleme maliyeti ortadan kalkar. `unregister_buf_li` kaydı siler; sürücü çözümlendiğinde halka kapatılmadan önce otomatik olarak kayıt silinir.
- `register_buf_li` bir `unsafe` yöntemdir: kayıt sırasında tampon adresi ve uzunluğu geçerli kalmalı, serbest bırakılamaz veya yeniden atanamaz. `epoll` arka ucunda sabit tampon tablosu yoktur; kayıt `Unsupported` döner, kayıt silme boş işlemdir.

### Linux Dışı Çapraz Derleme

Linux dışı hedeflerde sürücü, ağ ve dosya tipleri dışa aktarılmaz; crate gövdesi boş kalır, böylece üst düzey çalışma alanının macOS, Windows gibi ortamlarda platformlar arası derleme ve denetimi tamamlayabilmesi sağlanır.

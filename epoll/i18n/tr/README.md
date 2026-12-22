# hio_epoll

hio çalışma zamanının Linux için hazırlık bildirim tabanlı arka ucu. Tek bir `epoll` betimleyicisi üzerinden tek çekirdekli olay döngüsünü taşır; işler arası uyandırma, topoloji ve saat, soket hazırlık yönetimi, TCP, UDP, Unix yuva soketi, dosya işlemleri, sinyal dinleme ve `sendfile` ile gönderim sağlar.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) Bu crate doğrudan kullanılabilir; otomatik modda çekirdeğin `io_uring` desteklememesi (ör. 5.1 öncesi) ya da konteyner izinlerinin kısıtlı olması durumunda bu crate'e geri düşülür. İkisi de aynı açık tür setini ve [hio_trait](https://docs.rs/hio_trait) sürücü sözleşmesini paylaşır; üst katman protokolleri fiili arka ucu farkında olmak zorunda değildir.

`epoll` normal dosyaları sürdüremez; disk ile ilgili çağrılar, ihtiyaç halinde başlatılan paylaşımlı disk havuzu iş parçacığına devredilir, tamamlanma olayları uyandırma ile olay döngüsüne döner.

## Temel Özellikler

- Tek betimleyici olay döngüsü: `epoll_create1` döngüyü oluşturur, `epoll_pwait2` nanosaniye zaman aşımıyla hazırlıkları toplar (eski çekirdeklerde yukarı yuvarlanan milisaniye `epoll_wait`'e geri düşer), tek turda en fazla 128 olay, boşta geri kazanım sonrası 32 slot korunur.
- Kenar tetiklemesi: Soket devralındığında `EPOLLIN | EPOLLET | EPOLLRDHUP` okuma ilgisi bir kez kaydedilir; okuma tarafındaki kenarlar yalnızca gerçek durum geçişlerini bildirir. `EPOLLET` olay bitine göre değil, kayıtlı öğeye göre geçerlidir; bu yüzden yazma ilgisi `EPOLLOUT` da kenar tetiklemelidir: yazıcı ilk kez durduğunda aynı kayda dahil edilip kalıcı hâle gelir, bundan böyle her yazmada `EAGAIN` ile karşılaşınca çekirdek yeni yazılabilir kenarı bildirir; kararlı durumda yazma bekleme işlemleri artık `EPOLL_CTL_MOD` üretmez. Her soket, çekirdeğe kaydedilmiş ilgi kalıbını tutar ve yalnızca ilk kurulumda kaydı değiştirir; değişiklik başarısız olursa önbellekteki hazır bayrağı temizlenir ve hata bir sonraki bekleme işlemine devredilir, asla hazır sayılmaz.
- Okuma tarafı hazırlık önbellek kapısı: bir okuma tampon kapasitesinden kısa olursa soketin boşaldığı kanıtlanır, hemen `RD_READY` / `RD_ASSUMED` temizlenir, bir sonraki alma `epoll_pwait2`'de bekler; tam pencere okunursa önbellek biti korunur, kenar tetiklemeli çekirdek aynı okunabilir durum için tekrar bildirim yapmaz, önbellek biti bir sonraki almanın doğrudan çekirdeğe gitmesini sağlar ve kalıcı beklemeye düşmesini engeller. Sıfır bayt sonucu (karşı taraf yarım kapatma) da önbellek bitini korur, sonraki okumalar doğrudan 0'a devam eder. Modül dokümanı bu "boşalt `EAGAIN`'e kadar ya da tam pencereyi koru" değişmezini belirtir.
- Hazır önbelleği ve nesil doğrulaması: İşaretçi sarmalayıcısı, paylaşılan motorun [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock` yapısını doğrudan `Rc<SockReady>` olarak tutar; sıcak yol önbellek bayrağını okur, sürücü ödünç almaz veya tablo araması yapmaz. `SockReadyTable` her yuva için `ReadyKey` neslini doğrular; gecikmiş çekirdek olayları, serbest bırakılmış ya da yeniden kullanılmış yuvalara isabet etmez.
- Yarım kapatma ve süresi geçmiş hata izolasyonu: `EPOLLRDHUP` `RD_EOF` olarak kaydedilir, yalnızca karşı tarafın yazma tarafını kapattığını gösterir, yazma bekleyenleri uyandırmaz; `WouldBlock` karşılaşıldığında önbellek biti ve süresi geçmiş `RD_ERR` temizlenir, hâlâ mevcut olan hatalar bir sonraki `EPOLLERR` ile bildirilir.
- Sinyalsiz gönderim: `send` yolu birleşik olarak `MSG_NOSIGNAL` taşır, karşı taraf sıfırlaması hata olarak döner, `SIGPIPE` üretilmez.
- Soket meşgul anlık denetimi: `DriverCfg.net_busy_poll_us` sıfır değilse, sahiplenilen soketler (`sock_from_std_tcp` / `sock_from_std_udp` dahil) tek seferde `SO_BUSY_POLL` ayarlar ve çağıran işin o anki çekirdeğine göre `SO_INCOMING_CPU`'yu belirler, böylece ağ yığını o soketin gelen paket yumuşak yığın kesmelerini aynı çekirdekte tutar. Çekirdek herhangi bir seçeneği desteklemiyor ya da reddediyorsa yalnızca varsayılan yığın kesme yolu korunur, sahiplenme yine de başarılı olur.
- işler arası uyandırma: `EpollWake`, `eventfd` ve paylaşımlı `AwakeFlag`'tan oluşur. Hedef döngü çalışıyorsa yalnızca bayrak konur, hedef hemen uyuyacaksa sayaç yazılır; döngü kapatıldıktan sonraki uyandırmalar boştur.
- Temiz turda sıfır ödünç: sinyal devriye durumu `EpollDriver` üzerinde önbelleğe alınır, dinleme yoksa tüm tur sinyal durumu ödünç almadan atlanır; dört işel ertelenmiş boşaltma kuyruğu önce boşluk kontrolü yapar, boş tur zayıf referans düşürme yapmaz ve kuyruk ödünçü almaz.
- Nesil slot tablosu yeniden kullanımı: dizin / proses / ham betimleyici dinleme ve bağlama dinleme slotları [hio_slab](https://docs.rs/hio_slab) `GenSlab`'i tarafından yönetilir, endeks ve nesille O(1) konumlanır, geç kalan çekirdek olayları serbest bırakılmış ya da yeniden kullanılmış slotlara isabet etmez.
- Paylaşılan dinleme kalıcı kaydı: Sürücünün kendi dizin dinlemesi tek bir `inotify` betimleyicisini paylaşır; ilk kullanımda bir kez kaydedilir, sonrasında yalnızca tek seferlik ilgi yeniden donatılır, bekleme bitince çekirdek kayıtlarına ekleme veya silme yapılmaz. Dış `LinuxDirWatch` her beklemede kendi betimleyicisini bağımsız bir yuvaya kaydeder; kapatıldığında betimleyiciyle birlikte serbest bırakılır, çoklu eşzamanlı işlemlerin her birinin kendi waker'ı vardır. Gecikmiş serbest bırakma kuyruğu betimleyicinin sahipliğini taşır; gecikmiş kayıptan çıkarma, aynı numaranın yeniden kullanıldığı yeni kayıtları yanlışlıkla silmez.
- Paylaşımlı altyapı yeniden kullanımı: [hio_posix](https://docs.rs/hio_posix) dosya işi havuzu ve soket yardımcıları sağlar, [hio_linux_sys](https://docs.rs/hio_linux_sys) topoloji, saat, sinyal motoru, toplu dizin taraması, proses türetme, paylaşımlı bellek, dosya dinleme ve ham betimleyici anlık denetim sağlar; iki Linux arka ucu aynı uygulamayı paylaşır.
- Çekirdek içi sıfır kopyalama: `fs` ve `tcp` birlikte etkinleştirildiğinde `SendFileHost` uygulanır; `libc::sendfile` aracılığıyla dosya aralığı akış soketine gönderilir, tek işlem üst sınırı bu kancanın `TRANSFER_MAX` değeriyle (1 MiB) belirlenir. Her blok çağrılmadan önce önbellekteki yazılabilir bayrağı kontrol edilir; hazır değilse işlem durdurulur, gönderme tamponu dolduğunda bir sonraki yazma hazır olunca aktarım devam eder.
- Eşzamanlı imha: `EpollSock`'in `Drop`'u çağıran işte iptale güvenli olarak ilgisini kayıttan çıkarır, slotu geri verir, betimleyiciyi kapatır ve bekleyen görevleri uyandırır; `EpollFile` `Rc<OwnedFd>` ile betimleyiciyi paylaşır, devam eden işlemler klon tutar, son tutan kapatır. Üst katman varsayılan `sock_drop` / `file_drop` ile tutamacı doğrudan atar, bırakma görevi dağıtmaz.
- Ortogonal özellik dilimleri：`net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` ayrı ayrı kontrol edilir, ilgili primitifler ihtiyaç halinde içe aktarılır; Linux dışı hedefler hâlâ derlenebilir。

## Özellik Kapıları

- Varsayılan boş özellikler: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (bağlanti olarak `hio_posix/net`, `hio_reactor/net`, `hio_buf` de etkinleştirilir): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, soket hazır durumu ve `NetDriver` / `NetStdDriver`
- `tcp` (bağlanti olarak `net`, `hio_posix/tcp`, `hio_reactor/tcp` de etkinleştirilir): `TcpDriver` uygulaması, vektörel gönderme-alma, uyarlanabilir boyut sınıflarına göre blok kiralanan yönetilen paket alma
- `udp` (bağlanti olarak `net`, `hio_posix/udp`, `hio_reactor/udp` de etkinleştirilir): `UdpDriver` uygulaması, toplu gönderme-alma, ECN gönderme-alma ve parçalı gönderme
- `uds` (bağlanti olarak `net`, `hio_posix/uds`, `hio_reactor/uds` de etkinleştirilir): `UdsDriver` uygulaması, yol ve soyut ad alanı soketleri
- `fs` (bağlanti olarak `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` de etkinleştirilir): `EpollFile`, `FsDriver`, `FsExtDriver`, [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) motorunu paylaşır
- `ktls` (bağlanti olarak `hio_linux_sys/ktls` de etkinleştirilir): `tcp` ile birlikte açıldığında `EpollSock`, `AsKtlsFd` uygulamasını sağlar; `ktls_supported` algılama sonucunu bildirir, `install_ktls` anahtarları `install_ktls_stream` üzerinden kurar
- `signal` (bağlanti olarak `hio_posix/signal`, `hio_linux_sys/signal` de etkinleştirilir): `SignalDriver`, sinyal işaretcisi hio_linux_sys'in `LinuxSignal` yapısıdır
- `shm` (bağlanti olarak `hio_linux_sys/shm` de etkinleştirilir): `ShmDriver` ve `EpollShm`
- `proc` (bağlanti olarak `hio_linux_sys/proc` de etkinleştirilir): `ProcSpawnDriver`, `proc_spawn` ve `proc_kill`
- `tty` (bağlanti olarak `hio_posix/tty` de etkinleştirilir): `TtyDriver` ve `EpollRawGuard`
- `watch` (bağlanti olarak `hio_linux_sys/watch` de etkinleştirilir): `WatchDriver`, dizin dinlemesi, süreç çıkış bekleme, ham betimleyici bekleme ve bağlama tablosu dinlemesi `EpollMountWatch`

`fs` ve `tcp` birlikte etkinleştirildiğinde `EpollDriver` ek olarak `SendFileHost` ve `SendFileDriver` uygulamalarını sağlar.

## Dosya Düzeni

- `src/lib.rs`: modül organizasyonu, özellik kapıları ve crate kökünde halka dışa aktarma.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` olay döngüsü, ortak hazır durumu `ReactorInner`, yardımcı boşaltma ve `hio_slab::DeferQueue` ertelenmiş kuyruk (yazma ilgisini değiştirme, soket/dinleyici serbest bırakma).
- `src/wake.rs`: `eventfd` ve `AwakeFlag`'tan oluşan `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` uygulaması, `NetDriver` / `NetStdDriver`'in paylaşımlı motora iletme ve okuma tarafı hazırlık önbellek kapısı (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` iletme ve `StreamVecHost`'un `MSG_NOSIGNAL` saçaklı gönderimi.
- `src/udp.rs`: `UdpDriver` iletme ve `UdpBatchHost`'un paket-paket geri dönüşü.
- `src/uds.rs`: `UdsDriver` iletme; yol ve soyut ad alanı paylaşımlı motor tarafından kodlanır.
- `src/fs.rs`: saydam olmayan `EpollFile` tutamacı, `FsBlockHost` bağlamı ve `FsDriver` iletme; genel işlemler `hio_fsblock::op` tarafından sağlanır.
- `src/fs_ext.rs`: `FsExtDriver`, dağınık-yoğurmlu okuma/yazma, aralık kilidi, bağlantı ve zaman damgası.
- `src/fs_bulk.rs`: hio_linux_sys'in toplu dizin taramasını ve depolama alanı bilgi sorgusunu disk havuzuna iletir.
- `src/signal.rs`: `SignalDriver`, hio_linux_sys'in proses düzeyi sinyal kayıt tablosunu bağlar.
- `src/watch.rs`: `WatchDriver` ve `GenSlab` tabanlı belirteç slot tablosu; dizin, proses çıkış ve ham betimleyici bekleme.
- `src/mount.rs`: Mount tablosu, `EpollMountWatch` ile `GenSlab` tabanlı montaj yuvası tablosunu dinler; aynı dinleyici üzerindeki çoklu bekleme işlemlerinin her birinin bir `hio_slab::wait::WaitSet` kaydı bulunur, iptal yalnızca kendisini kaldırır, olay ulaştığında tüm canlı bekleme işlemleri uyanır.
- `src/proc.rs`: `ProcSpawnDriver`, hio_linux_sys'in proses türetme uygulamasını bağlar.
- `src/shm.rs`: `ShmDriver` ve `EpollShm`.
- `src/splice.rs`: `SendFileHost` uygulaması, tek işlem üst sınırı 1 MiB ve tek bir `libc::sendfile` çağrısı; `SendFileDriver` paylaşılan iskelet `send_file_range`'e yönlendirir; yeniden deneme ve geri çekme hio_reactor tarafından yönetilir.
- `src/net_ext.rs`: `NetExtDriver` soket ayarları ve yerel tutamaç dışa aktarma.
- `src/uds_pass.rs`: çoklu betimleyici aktarımı, `MAX_PASS_FD` ve alım/gönderim yardımcıları paylaşımlı motordan gelir.
- `src/tty.rs`: uçbirim ham mod ve boyut okuma/yazma.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` ve `epoll.rs` hazır kontrol kapısı, yuva tablosu ve ertelenmiş kuyruğu kapsar; entegrasyon testleri `tests/` kök dizininde.
- Topoloji ve saat hio_linux_sys tarafından sağlanır, bu crate tekrar dışa aktarmaz.

## Kullanım ve Arayüz

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Diğer işler EpollWake'i klonlayıp wake çağırabilir.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Temel Sürücü ve İşler Arası Uyandırma

- `EpollPlatform` `Platform`'u uygular: `probe_topo` hio_linux_sys'in `LinuxTopo`'sunu döndürür, `new_driver` çağrılış işine bağlı `Rc<EpollDriver>` ve işler arası klonlanabilir `EpollWake` oluşturur. `EpollDriver::new` özel, kurulum bu giriş noktasından geçer.
- `EpollDriver` `IoDriver`'ı uygular: `flush_submit` (hazırlık modelinde gönderim kuyruğu yoktur, bu turda kilitlenmiş sinyal dağıtım sayısını döndürür), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (`epoll` betimleyicisini döndürür) ve `local_wake`.
- `EpollDriver::cfg()`, etkin olan `DriverCfg`'yi döndürür: Oluşturmadan önce parametreler doğrulanır, `SqPoll`, `IoPoll` ve `napi` kesme bekleme moduna normalize edilir; soket yoğunluklu anketleme bütçesi ile `setup_tier` olduğu gibi korunur; `register_aux_drain`, zayıf referanslı yardımcı boşaltma kancasını kaydeder; `fs` etkinleştirildikten sonra, `fs_pool_started` ve `fs_pool` sırasıyla bu döngünün disk havuzunu bildirir ve başlatır.
- `EpollWake` `RemoteWake`'i uygular, `wake` herhangi bir işten çağrılabilir. Tutamaç `new_driver` tarafından üretilir, klonlar aynı `eventfd`'i paylaşır; döngü kapatıldıktan sonra çağrılar boşa düşer.
- `hio_posix::aux::AuxDrain::drain` bu turda işlenen girdi sayısını döndürür. `submit_wait` uyuma öncesi ve dönüş sonrası kayıtlı kaynakları birer kez boşaltır, çekirdek işe itilen girdiler zamanlayıcı beklenmeksizin işlenir.

### Topoloji ve Saat

- hio_linux_sys'in `LinuxTopo`'su `Topology`'yi uygular, kullanılabilir mantıksal CPU'ları okur ve `pin_current`, `pin_verify` çekirdeğe sabitleme sağlar.
- hio_linux_sys'in `LinuxClock`'u `Clock`'u uygular, `now_ns` monoton saati okur; `mono_now_ns` aynı saatin nanosaniye zaman damgasını döndürür.
- `platform::IS_NATIVE` mevcut derlemenin Linux platformuna yönelik olup olmadığını belirtir.

### Soket ve Tampon

`net` özelliğinin açık olması gerekir.

- `UnboundSock`, henüz bir döngüye ait olmayan betimleyiciyi kapsar, `AsRawFd` ve `AsFd` uygular, `domain`, `sock_type` ile protokol ailesi ve türü sorgulanabilir, değer olarak hedef çekirdeğe taşınır.
- `EpollSock`, döngü tarafından sahiplenmiş sokettir, `raw_fd`, `domain`, `sock_type` ve `AsRawFd` sağlar. Bu tür işler arasında geçirilemez; kapatıldıktan sonra `raw_fd` `-1` döndürür.
- `EpollBufPool` ve `EpollManagedBuf`, [hio_buf](https://docs.rs/hio_buf) içindeki `ManagedBufPool` ve `ManagedBuf`'ün tür takma adlarıdır, diğer arka uçlarla aynı uygulamayı paylaşır.
- `EpollDriver` `NetDriver`'ı uygular: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` ve varsayılan `sock_drop`; ayrıca `NetStdDriver` uygular, `sock_from_std_tcp` ve `sock_from_std_udp` sağlar.
- Yeni betimleyiciler birleşik olarak engellenemez ve `FD_CLOEXEC` yapılır, `SockCfg`'ye göre adres yeniden kullanımı, alım/gönderim tamponu ve `IPV6_V6ONLY` gibi seçenekler uygulanır.

### TCP ve Dosya Gönderimi

`tcp` özelliğinin açık olması gerekir.

- `EpollDriver` `TcpDriver`'ı uygular: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ve `tcp_shutdown`.
- `tcp_connect_with` önce normal bağlantıyı kurar sonra ilk paketi gönderir; asenkron bağlantıda yazılabilir hazırlık sinyal olarak kullanılır, `SO_ERROR` başarıyı reddedeni ayırt eder.
- `tcp_recv_managed` yalnızca çekirdek tarafından iletilen okuma hazırlığını kabul eder, soket başına 3 bit uyarlanabilir boyut sınıfı (K1/K2/K4/K16/K64, başlangıç K4) ile havuz bloğu kiralar: blok kapasitesini doldurursa bir üst dereceye geçer, üst üste kısa okumalardan sonra bir alt dereceye düşer, `EAGAIN` derecede sabit kalır. Sıcak yol artık `FIONREAD` çağrmaz, eskimiş kenarı doğrulamak için `MSG_PEEK`'e gerek kalmaz; `FIONREAD` yalnızca `NetExtDriver::sock_fionread` halka yetenek sorgu arayüzü olarak kalır.
- Vektörlü alım `readv`, vektörlü gönderim `MSG_NOSIGNAL`'li `sendmsg` kullanır, 16 ve altı `iovec` yığın üstünde tutulur, aşarsa yığana taşınır ve `UIO_MAXIOV` sınırına tabidir. `tcp_send_zc` `epoll`'de kopyasız yol yoktur, `tcp_send` ile aynıdır.
- `fs` ve `tcp` aynı anda etkinleştirildiğinde `SendFileDriver::send_file_raw`, dosya aralığını paylaşılan iskelet `send_file_range`'a devreder; doğrulama, yazılabilir bit geri çekilmesi ve hata sınıflandırması `hio_reactor` tarafında yapılır, bu crate yalnızca bir kez `sendfile` çağırır. Sıfır uzunluk, kırpma uygulanmadan önce `Ok(0)` döndürür; `sendfile` bunu dosyanın sonuna gönderme olarak yorumlar. Uzunluk, `i64` ile temsil edilebilen aralıkla kırpılır; ofset taşması yalnızca uzunluk sıfırdan büyük olduğunda hata verir.
- `ktls` etkinleştirildikten sonra, `EpollSock`'un `AsKtlsFd` uygulaması, `ktls_supported` aracılığıyla `probe_kernel_tls`'nin önbelleklenmiş sonucunu bildirir; `install_ktls`, `install_ktls_stream` üzerinden akış dışı tanımlayıcıları reddettikten sonra gönderme ve alma anahtarlarını yükler; `EpollDriver`'ın yetenek biti `ktls`, `all(tcp, ktls)`'e eşittir, etkinleştirilmemişse sahte değerini alır.

### UDP Aktarımı

`udp` özelliğinin açık olması gerekir.

- `EpollDriver`, `UdpDriver` uygulaması: senkron yapılandırma `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asenkron gönderim/algılama `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; engelleyici olmayan hızlı yol `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Tek toplu işin üst sınırı, toplu iş kapasitesi tarafından belirlenir. Toplu gönderim/alım, öncelikle tek bir `recvmmsg` veya `sendmmsg` çağrısıyla tüm toplu işi tamamlamaya çalışır; çekirdek bu işlevselliği desteklemiyorsa paket bazlı `recvmsg` ve `sendmsg` çağrılarına geri düşer.
- `set_gro`, `UDP_GRO` bayrağını ayarlar; `gso_max_seg`, tek bir denemeli ayarla `UDP_SEGMENT` desteğini tespit eder ve adres ailesine göre yük üst sınırını döndürür (IPv4 65507, IPv6 65487); tespit veya sıfırlama başarısız olursa 1 döndürür; `udp_send_gso`, segmentleri `UDP_SEGMENT` bayraklı tek bir `sendmsg` çağrısında birleştirir, segment sayısı segmentasyon kapasitesiyle sınırlıdır.
- Bağlı soketlerde hedef adres, sahiplenme ve `udp_connect` ile önbelleğe alınan karşı taraf ile doğrulanır, toplu gönderimde parti başına `getpeername` çağrılmaz; hedef adres eşleşmezse yine `EISCONN` ile reddedilir.

### Unix Yuv (Unix Domain Socket)

`uds` özelliğinin açık olması gerekir.

- `EpollDriver` `UdsDriver`'ı uygular: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ve `uds_shutdown`, dosya sistemi yolu ve ilk baytı NUL olan soyut adları destekler.
- `uds_bind` `EADDRINUSE` ile karşılaşırsa önce yolu dener; yalnızca hâlâ soket dosyası olup bağlantıyı reddeden eski girdi silinir ve yeniden denenir, etkin dinleyici ve sıradan dosyalar olduğu gibi kalır.

### Dosya İşlemleri

`fs` özelliğinin açık olması gerekir.

- `EpollFile` `raw_fd`, `AsRawFd` ve `Debug` sağlar. Kapatıldıktan sonra `raw_fd` `-1` döndürür.
- `EpollDriver` `FsDriver`'ı uygular: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, varsayılan `file_drop`, ayrıca `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` `O_DIRECT` ve önbellek kapatma ipucunu destekler; konumlandırılmış okuma/yazma `pread` ve `pwrite` kullanır, paylaşımlı dosya imleciyi oynatmaz; `file_sync`'in `SyncMode::Data` ve `Barrier`'i `fdatasync`'e, `Full`'u `fsync`'e gider.
- `EpollDriver` `FsExtDriver`'ı uygular: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` ve `fs_set_time`.

### Sinyal

`signal` özelliğinin açık olması gerekir.

- `EpollDriver` `SignalDriver`'ı uygular, `Cap::signal` `POSIX_SUPPORTED` değerindedir ve `signal_open`, `signal_next` ile `signal_close` sağlar; sinyal tutamacı `hio_linux_sys::signal::LinuxSignal`'dır, `io_uring` arka ucu ile aynı proses düzeyi sinyal kayıt tablosu ve işlemcisi paylaşıldı.
- Devriye durumu sürücüde önbelleğe alınır, `signal_open` doğruyu koyar, `signal_close` ve döngü kapatma gerçek duruma göre yeniler; dinleme olmayan turlarda sinyal durumu ödünç alınmaz.

### Çok Platformlu Derleme

Linux dışı hedeflerde crate gövdesi boştur, sürücü, ağ, dosya ve sinyal türleri mevcut değildir. Üst katman çalışma alanı bu sayede macOS, Windows gibi ortamlarda çok platformlu derleme ve kontrol yapabilir.

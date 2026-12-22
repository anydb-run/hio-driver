# hio_epoll

hio icra zamanının Linux hazırlıq tipli arxa planı. Tək `epoll` tsviri ilə tək nüvə hadisə dövrünü daşıyır, ümud xəttli oyanma, topologiya və saat, soket hazırlıq idarəetməsi, TCP, UDP, Unix domen soketləri, fayl əməliyyatları, siqnal dinləmə və `sendfile` göndəriş təklif edir.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) bu crate-dən birbaşa istifadə edilə bilər; avtomatik rejimdə isə nüvə `io_uring`-i dəstəkləmədikdə (məsələn, 5.1-dən aşağı) və ya konteyner icazələri məhdud olduqda bu crate-ə geri qayıdılır. Hər ikisi eyni açıq növlər və [hio_trait](https://docs.rs/hio_trait) sürücü müqaviləsini paylaşır, yuxarı səviyyə protokolları faktiki arxa ucu bilməyə ehtiyac duymur.

`epoll` adətən faylları idarə edə bilməz, disklə bağlı çağırışlar lazımlı olduqda başlayan ortaq disk havuzu xətlərinə ötürülür, tamamlandım hadisələri oyanma ilə hadisə dövrünə qayıdır.

## Əsas xüsusiyyətlər

- Tək tsvir hadisə dövrü: `epoll_create1` dövrü yaradır, `epoll_pwait2` nanosekund zamanlimiti ilə hazırlıq toplayır (qədim kernel millisekund yuxarı yuvarlaqlaşdırmaqla `epoll_wait`-a düşür), tək dövrdə maksimum 128 hadisə, boşqaba yığınca 32 yer saxlanılır.
- Kənar tetikləmə: soket qəbul edildikdə bir dəfə `EPOLLIN | EPOLLET | EPOLLRDHUP` oxu marağı qeydiyyatdan keçirilir; oxu tərəfindəki kənar yalnız real vəziyyət keçidini bildirir. `EPOLLET` hadisə bitinə deyil, qeydiyyat maddəsinə əsasən qüvvəyə daxil olur, ona görə də yazma marağı `EPOLLOUT` da kənar tetikləməlidir: yazan tərəf ilk dəfə dayananda eyni qeydə daxil edilir və daimi qalır; bundan sonra hər `EAGAIN`-də nüvə yeni yazıla bilən kənarı bildirir, sabit vəziyyətdə yazma dayanması artıq `EPOLL_CTL_MOD` yaratmır. Hər soket nüvədə qeydə alınmış maraq rejimini qeydə alır və qeydiyyatı yalnız ilk dəfə qurarkən dəyişir; dəyişiklik uğursuz olarsa, keşdəki hazırlıq bitləri təmizlənir və xəta növbəti gözləməyə ötürülür, heç vaxt hazırlıq kimi qəbul edilmir.
- Oxuma tərəfi hazırlıq keşinin qapısı: bir oxuma bufer tutumundan qısa olduqda, soketin boşaldıldığını sübut edir, dərhal `RD_READY` / `RD_ASSUMED`-i təmizləyir, növbəti qəbul `epoll_pwait2`-də dayanır; pəncərəni dolduran oxuma keş bitlərini saxlayır, kənar tətikli kernel eyni oxuna bilən hal üçün təkrar məlumat verməz, keş bitləri növbəti qəbulun birbaşa kernelə daxil olmasını təmin edir və daimi dayana bilməz. Sıfır bayt nəticəsi (qarşı tərəfin yarıbağlanması) da keş bitlərini saxlayır, sonrakı oxumalar davam etdirərək 0 qaytarır. Modül sənədində bu "boşaltma `EAGAIN`-a qədər və ya tam pəncərəni saxlama" invariantı qeyd olunub.
- Hazırlıq keşişi və nəsillərin yoxlanılması: tutacaq, paylaşılan mühərrikin [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) modulundakı `Sock`-u bürüyür və birbaşa `Rc<SockReady>` saxlayır; isti yolda keş bitini oxuyur, sürücüdən borc almır və cədvələ baxmır. `SockReadyTable` hər yuva üçün `ReadyKey` nəslini yoxlayır; gecikmiş nüvə hadisələri artıq sərbəst buraxılmış və ya yenidən istifadə olunan yuvalara uyğun gəlmir.
- Yarıbağlama və qədim xəta təcridi: `EPOLLRDHUP` `RD_EOF` kimi qeydə alınır, yalnız qarşı tərəfin yazma tərəfini bağlamasını göstərir, yazma gözləmələrini oyaq etmir; `WouldBlock`-ə düçar olduqda keş bitləri və qədim `RD_ERR` təmizlənir, hələ mövcud olan xəta növbəti `EPOLLERR`-də məlumatlandırılır.
- Siqnalsız göndəriş: `send` yolu vahid şəkildə `MSG_NOSIGNAL` daşıyır, qarşı tərəfin sıfırlanması xəta kimi qaytarılır, `SIGPIPE` yaranmır.
- Soket məşğul sorğusu: `DriverCfg.net_busy_poll_us` sıfır olmadıqda, qəbul olunan soketlər (`sock_from_std_tcp` / `sock_from_std_udp` daxil) `SO_BUSY_POLL`-i bir dəfə qurur, çağırış xəttinin cari nüvəsində `SO_INCOMING_CPU`-ni təyin edir, şəbəkə stəkanının bu soketin qəbul yumşaq kəsişməsini eyni nüvədə saxlamasını təmin edir. Kernel heç bir parametrləri dəstəkləməz və ya rədd etsə, yalnız oxşu kəsişmə yolu saxlanılır, qəb uğur qazandır.
- Ümud xəttli oyanma: `EpollWake` `eventfd` və ortaq `AwakeFlag`-dan ibarətdir. Mövzunun dövrü işləyərkən yalnız amblemi qoyur, mövzu yuxuya düşmək üzrə olduqda sayğaca yaza; dövr bağlandıqdan sonra oyanma boş əməliyyatdır.
- Temiz dövr sıfır borc: Siqnal qoruma vəziyyəti `EpollDriver`-da keşdə saxlanılır, dinləmə yoxdursa bütün dövr siqnal vəziyyəti borcunu atlayır; dörd xətt yerli gecikmiş azadlıq növbələri əvvəl boşluq yoxlayır, boş dövr zəif istinad düşməsi etmir və növbə borcunu almayıb.
- Nesil yer cədvəli yenidən istifadə: qatalog / proses / xam tsvir dinləməsi və quraşdırma dinləməsi yerləri [hio_slab](https://docs.rs/hio_slab) `GenSlab`-i tərəfindən idarə olunur, indeks və nesil ilə O(1) mədələyərək, gecikmiş kernel hadisələri azad edilmiş və ya yenidən istifadə edilmiş yerləri ələ keçirə bilməz.
- Paylaşılan dinləmənin daimi qeydiyyatı: sürücünün öz qovluq dinləməsi bir `inotify` təsvirçisini paylaşır; ilk istifadədə bir dəfə qeydiyyatdan keçirilir, sonrakı dəfələrdə yalnız bir dəfəlik maraq yenidən qurulur, gözləmə bitdikdə nüvə qeydiyyatına əlavə və ya silmə aparılmır. Xarici `LinuxDirWatch` hər gözləmədə öz təsvirçisini ayrıca yuvada qeydiyyatdan keçirir; bağlandıqda təsvirçi ilə birlikdə sərbəst buraxılır və paralel gözləmələrin hər birinin öz waker-i olur. Gecikdirilmiş sərbəst buraxma növbəsi təsvirçinin mülkiyyətini daşıyır; gecikmiş ləğv isə eyni nömrəni yenidən qeydiyyatdan keçirmiş yeni qeydi səhvən silmir.
- Ortaq sərhəddən yenidən istifadə: [hio_posix](https://docs.rs/hio_posix) fayl xətt havuzu və soket köməkçilərini təqdim edir, [hio_linux_sys](https://docs.rs/hio_linux_sys) topologiya, saat, siqnal mühərriki, qələmli qatalog axtarışı, proses törəməsi, ortaq yaddaş, fayl dinləməsi və xam tsvir sorğusu təklif edir, iki Linux arxa planı eyni tətbiqi paylaşır.
- Nüvədaxili sıfır köçürmə: `fs` və `tcp` eyni anda aktivləşdirildikdə `SendFileHost` həyata keçirilir; `libc::sendfile` vasitəsilə fayl intervalı axın soketinə göndərilir, bir çağırışdakı maksimum həcm həmin qəlpənin `TRANSFER_MAX` parametri ilə (1 MiB) müəyyən edilir. Hər blok çağırışından əvvəl keşdəki yazıla bilən biti yoxlanılır, hazır deyilsə gözləmə başlanır; göndərmə buferi dolduqda növbəti yazma hazırlığı ötürməni davam etdirir.
- Simliktik destruksiya: `EpollSock`-in `Drop`-i çağırış xəttində ləğv təhlükəsizliyi ilə marağı ləğv edir, yer qaytarır, tsviri bağlayır və dayanmış tapşırıqları oyaq edir; `EpollFile` `Rc<OwnedFd>` ilə tsviri paylaşır, qalib tapşırıqlar hər biri klonu saxlayır, son sahib bağlayır. Yuxarı qat standart `sock_drop` / `file_drop` vasitəsilə müəyyən edən birbaşa atılır, azadlıq tapşırıq yönləndirmir.
- Ortogonal xüsusiyyət dilimləri: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – hər biri xüsusiyyət qapısı ilə idarə olunur, uyğun primitivlər tələbə daxil edilir; qeyri-Linux obyektlər üçün kompilasiya hələ də mümkündür.

## Xüsusiyyət qapıları

- Varsayılan boş xüsusiyyətlər: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (əlaqədar olaraq `hio_posix/net`, `hio_reactor/net` və `hio_buf` da aktivləşir): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, soket hazırlıq vəziyyəti və `NetDriver` / `NetStdDriver`
- `tcp` (əlaqədar olaraq `net`, `hio_posix/tcp` və `hio_reactor/tcp` da aktivləşir): `TcpDriver` həyata keçirilməsi, vektorlu al-ver, uyğunlaşan ölçü sinifləri üzrə blokların icarəyə verildiyi idarə olunan paket qəbulu
- `udp` (əlaqədar olaraq `net`, `hio_posix/udp` və `hio_reactor/udp` da aktivləşir): `UdpDriver` həyata keçirilməsi, toplu al-ver, ECN al-veri və seqmentləşdirilmiş göndərmə
- `uds` (əlaqədar olaraq `net`, `hio_posix/uds` və `hio_reactor/uds` da aktivləşir): `UdsDriver` həyata keçirilməsi, yol və abstrakt ad fəzası soketləri
- `fs` (əlaqədar olaraq `hio_posix/fs`, `hio_linux_sys/fs` və `hio_fsblock` da aktivləşir): `EpollFile`, `FsDriver`, `FsExtDriver`, paylaşılan [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) mühərriki
- `ktls` (əlaqədar olaraq `hio_linux_sys/ktls` da aktivləşir): `tcp` də aktiv olduqda `EpollSock` `AsKtlsFd`-ni həyata keçirir; `ktls_supported` aşkarlama nəticəsini bildirir, `install_ktls` isə `install_ktls_stream` vasitəsilə al-ver açarlarını quraşdırır
- `signal` (əlaqədar olaraq `hio_posix/signal` və `hio_linux_sys/signal` da aktivləşir): `SignalDriver`; siqnal tutacağı hio_linux_sys-in `LinuxSignal`-idir
- `shm` (əlaqədar olaraq `hio_linux_sys/shm` da aktivləşir): `ShmDriver` və `EpollShm`
- `proc` (əlaqədar olaraq `hio_linux_sys/proc` da aktivləşir): `ProcSpawnDriver`, `proc_spawn` və `proc_kill`
- `tty` (əlaqədar olaraq `hio_posix/tty` da aktivləşir): `TtyDriver` və `EpollRawGuard`
- `watch` (əlaqədar olaraq `hio_linux_sys/watch` da aktivləşir): `WatchDriver`, qovluq dinləməsi, prosesin bitməsinin gözlənilməsi, ilkin təsvirçilərin gözlənilməsi və qoşma cədvəlinin dinlənilməsi üçün `EpollMountWatch`

`fs` və `tcp` eyni anda aktivləşdirildikdə `EpollDriver` əlavə olaraq `SendFileHost` və `SendFileDriver`-i həyata keçirir.

## Fayl yerləşdirməsi

- `src/lib.rs`: modul quruluşu, xüsusiyyət qapıları və crate kökü ictimai ixracı.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` hadisə dövrü, ortaq hazırlıq statusu `ReactorInner`, köməkçi boşaltma və `hio_slab::DeferQueue` təxirə salınmış növbə (yazı marağı dəyişmələri, soket/dinləmə azad edilməsi).
- `src/wake.rs`: `eventfd` və `AwakeFlag`-dan ibarət `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` tətbiqi, `NetDriver` / `NetStdDriver` ortaq mühərriyə yönləndirməsi, həmçinin oxuma tərəfi hazırlıq keş qapısı (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` yönləndirməsi və `StreamVecHost`-un `MSG_NOSIGNAL` ilə səpili göndərişi.
- `src/udp.rs`: `UdpDriver` yönləndirməsi və `UdpBatchHost`-un paket-paket geri dönüşü.
- `src/uds.rs`: `UdsDriver` yönləndirməsi; yol və abstrad ad sahəsi ortaq mühərrik tərəfindən kodlaşdırılır.
- `src/fs.rs`: qamaşıqlı `EpollFile` müəyyən edəni, `FsBlockHost` baqı və `FsDriver` yönləndirməsi; ümumi əməliyyatlar `hio_fsblock::op` tərəfindən təqdim olunur.
- `src/fs_ext.rs`: `FsExtDriver`, səpili toplanma oxu-yazı, interval qıfılları, linklər və vuruş qeydləri.
- `src/fs_bulk.rs`: hio_linux_sys-in qələmli qatalog axtarışı və həcm məlumatı sorğusu disk havuzuna həyata keçirilir.
- `src/signal.rs`: `SignalDriver`, hio_linux_sys-in proses səviyyəli siqnal qeydiyyatına bağlanır.
- `src/watch.rs`: `WatchDriver` və `GenSlab` əsaslı token yer cədvəli; qatalog, proses bitməsi və xam tsvir gözləməsi.
- `src/mount.rs`: montaj cədvəli `EpollMountWatch`-ı və `GenSlab` əsaslı montaj yuvası cədvəlini dinləyir; eyni dinləmə üzrə çoxkanallı gözləmələrin hər biri üçün ayrı `hio_slab::wait::WaitSet` qeydiyyatı mövcuddur, ləğv zamanı yalnız öz qeydi silinir, hadisə gəldikdə isə bütün sağ qalan gözləmələr oyadılır.
- `src/proc.rs`: `ProcSpawnDriver`, hio_linux_sys-in proses törəməsi tətbiqinə bağlanır.
- `src/shm.rs`: `ShmDriver` və `EpollShm`.
- `src/splice.rs`: `SendFileHost` həyata keçirilməsi — bir dəfədə maksimum 1 MiB və bir `libc::sendfile` çağırışı; `SendFileDriver` paylaşılan skelet `send_file_range`-a ötürmə aparır, təkrar cəhd və geri çəkilmə isə hio_reactor-da həyata keçirilir.
- `src/net_ext.rs`: `NetExtDriver` soket tənzimləməsi və xam müəyyən edən ixracı.
- `src/uds_pass.rs`: Ədli tsvir keçirməsi, `MAX_PASS_FD` və göndə-qəb köməkçiləri ortaq mühərrikdən gəlir.
- `src/tty.rs`: Terminal xam rejim və ölçü oxu-yazı.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` və `epoll.rs` hazırlıq qapısını, slot cədvəlini və təxirə salınmış növbəni əhatə edir; inteqrativ testlər `tests/` kök qovluğunda yerləşir.
- Topologiya və saat hio_linux_sys tərəfindən təqdim olunur, bu crate təkrar ixrac etmir.

## İstifadə və interfeys

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Digər xətlər EpollWake klonu edib wake çağıra bilər.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Əsas sürücü və ümud xəttli oyanma

- `EpollPlatform` `Platform`-ı tətbiq edir: `probe_topo` hio_linux_sys-in `LinuxTopo`-sunu qaytarır, `new_driver` cari xəttə bağlı `Rc<EpollDriver>` və ümud xəttli klonlanıla bilən `EpollWake` yaradır. `EpollDriver::new` şəxsidir, quruluş vahid olaraq bu girişdən keçir.
- `EpollDriver` `IoDriver`-ı tətbiq edir: `flush_submit` (hazırlıq modelində təqdimat növbəsi yoxdur, bu dövrün kilidlənmiş siqnal çatdırma sayını qaytarır), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (`epoll` tsvirini qaytarır) və `local_wake`.
- `EpollDriver::cfg()` işə düşən `DriverCfg` obyektini qaytarır: quruluştan əvvəl parametrlər yoxlanılır, `SqPoll`, `IoPoll` və `napi` kəsilmə gözləməsinə standartlaşdırılır, soketlərin məşğul dövrə proqnozlaşdırılması və `setup_tier` isə olduğu kimi saxlanılır; `register_aux_drain` zəif istinadlı köməkçi boşaltma qarmaqlarını qeydiyyatdan keçirir; `fs` aktivləşdirildikdən sonra `fs_pool_started` və `fs_pool` müvafiq olaraq bu dövrəyə aid disk hovuzunu bildirir və işə salır.
- `EpollWake` `RemoteWake`-ı tətbiq edir, `wake` istənilən xəttədən çağırıla bilər. Müəyyən edən `new_driver` tərəfindən yaradılır, klonlar eyni `eventfd`-i paylaşır; dövr bağlandıqdan sonra çağırış boş əməliyyata çevrilir.
- `hio_posix::aux::AuxDrain::drain` bu dövrü işlənən məqam sayını qaytarır. `submit_wait` yuxuya düşməzdən əvvəl və qayıtdıqdan sonra qeydə alınmış mənbələri bir dəfədən boşaldır, mərkəzi xətt daxil etdiyi məqamlar zaman sayğacı gözləmir.

### Topologiya və saat

- hio_linux_sys-in `LinuxTopo`-su `Topology`-ni tətbiq edir, icazəli məntiqi CPU-ları oxuyur və `pin_current`, `pin_verify` nüvə bağlamasını təklif edir.
- hio_linux_sys-in `LinuxClock`-u `Clock`-u tətbiq edir, `now_ns` monoton saatı oxuyur; `mono_now_ns` eyni saatın nanosekund vuruş qeydini qaytarır.
- `platform::IS_NATIVE` cari quruluşun Linux platformasına yönəldiyini göstərir.

### Soketlər və buferlər

`net` xüsusiyyətinin qurulması tələb olunur.

- `UnboundSock` hələ bir dövrə aid edilməmiş tsviri sarıyır, `AsRawFd` və `AsFd`-i tətbiq edir, `domain`, `sock_type` ilə protokol ailəsini və növünü göstərə bilər və dəyər əsasılı hədəf nüvəsinə köçürülər.
- `EpollSock` bir dövr tərəfindən qəbul edilmiş soketdir, `raw_fd`, `domain`, `sock_type` və `AsRawFd` təklif edir. Bu tip ümud xəttli deyil; bağlandıqdan sonra `raw_fd` `-1` qaytarır.
- `EpollBufPool` və `EpollManagedBuf` [hio_buf](https://docs.rs/hio_buf)-da `ManagedBufPool` və `ManagedBuf` üçün tip aliqlarıdır, digər arxa planlarla eyni tətbiqi paylaşır.
- `EpollDriver` `NetDriver`-ı tətbiq edir: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` və standart `sock_drop`; həmçinin `NetStdDriver` tətbiq edir, `sock_from_std_tcp` və `sock_from_std_udp` təklif edir.
- Yeni tsvirlər vahid şəkildə blok etməmə və `FD_CLOEXEC` təyin olunur, `SockCfg` əsasından ünvan təkrar istifadəsi, göndə-qəb buferi və `IPV6_V6ONLY` kimi parametrlər tətbiq olunur.

### TCP və fayl göndərişi

`tcp` xüsusiyyətinin qurulması tələb olunur.

- `EpollDriver` `TcpDriver`-ı tətbiq edir: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` və `tcp_shutdown`.
- `tcp_connect_with` əvvəl adəti qoşulmanı tamamlayır sonra ilk paketi göndərir; asinxron qoşulma yazıla bilən hazırlıqdan siqnal alır və `SO_ERROR` ilə uğur və rəddi ayırır.
- `tcp_recv_managed` yalnız kernelin çatdırdığı oxuma hazırlığını qəbul edir, hər soket üçün 3 bit uyğunlaşdırıcı ölçü sinfi (K1/K2/K4/K16/K64, başlanğıc K4) ilə havuz bloku icarə alır: blok tutumunu dolduran oxuma bir sinf artırır, ardıcaldı qısa oxuma bir sinf azaldır, `EAGAIN` sinfi saxlayır. İsti yol `FIONREAD` çağırmaır, `MSG_PEEK` ilə qədim kənar yoxlanışı da lazım deyil; `FIONREAD` yalnız `NetExtDriver::sock_fionread` ictimai qabiliyyət sorğu interfeysi kimi saxlanılır.
- Vektor qəb `readv`, vektor göndəriş `MSG_NOSIGNAL` ilə `sendmsg` istifadə edir, 16-dan az `iovec` stekdə saxlanılır, üstü halda yığa köçürülür və `UIO_MAXIOV` məhdudiyyətinə tabi olur. `tcp_send_zc` `epoll`-da sıfır kopya yolu yoxdur, `tcp_send` ilə eynidir.
- `fs` və `tcp` eyni vaxtda aktiv olduqda, `SendFileDriver::send_file_raw` fayl diapazonunu ümumi skelet `send_file_range`-ə ötürür; yoxlama, yazıla bilən bitin geri çəkilməsi və xəta təsnifatı hio_reactor-da həyata keçirilir, bu crate isə yalnız bir dəfə `sendfile` çağırır. Sıfır uzunluq kısılmasından əvvəl `Ok(0)` qaytarılır; `sendfile` bunu faylın sonuna qədər göndərmə kimi başa düşür; uzunluq `i64` ifadə oluna bilən diapazona görə kəsilir; ofset sərhədlərdən kənarda yalnız uzunluq sıfırdan böyük olduqda xəta verir.
- `ktls` aktivləşdirildikdən sonra `EpollSock`-un `AsKtlsFd` implementasiyası `ktls_supported` vasitəsilə `probe_kernel_tls`-in keş nəticəsini bildirir, `install_ktls` isə `install_ktls_stream` vasitəsilə axın tipli olmayan tutacaqları rədd etdikdən sonra göndərmə və qəbul açarlarını quraşdırır; `EpollDriver`-in `ktls` imkan bayrağı `all(tcp, ktls)` ifadəsinə bərabərdir və `ktls` aktivləşdirilmədikdə false qiymətini alır.

### UDP ötürmə

`udp` xüsusiyyətinin qurulması tələb olunur.

- `EpollDriver` `UdpDriver`-i həyata keçirir: sinxron konfiqurasiya `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asinxron göndəriş/qəbuz `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; bloklayıcı olmayan sürətli yol `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Tək partiya yuxarı həddi partiya tutumundan asılıdır. Partiya göndəriş-qəbulu əsasən bir dəfə `recvmmsg`, `sendmmsg` ilə bütün partiyanı tamamlayır; kerneldə həyata keçirilmədikdə paket-paket `recvmsg`, `sendmsg`-yə geri dönülür.
- `set_gro` `UDP_GRO`-nu qoyur; `gso_max_seg` bir sınaq quraşdırması ilə `UDP_SEGMENT` dəstəyini yoxlayır, ünvan ailəsinə görə yük yuxarı sərhədini qaytarır (IPv4 65507, IPv6 65487), yoxlama və ya sıfırlama uğursuz olduqda 1 qaytarır; `udp_send_gso` bölmələri bir dəfə `UDP_SEGMENT` ilə `sendmsg`-də birləşdirir, bölmə sayı bölmə tutumu ilə məhdudlaşdırılır.
- Qoşulmuş soketin məqsəd ünvanı qəb və `udp_connect` keşindəki qarşı tərəf tərəfindən yoxlanılır, qələm göndəriş hər qələmdə `getpeername` çağırmaır; məqsəd ünvanı üst-üstə düşməz `EISCONN` ilə rədd edilir.

### Unix domen soketləri

`uds` xüsusiyyətinin qurulması tələb olunur.

- `EpollDriver` `UdsDriver`-ı tətbiq edir: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` və `uds_shutdown`, fayl sistemi yolu və birinci baytı NUL olan abstrad adları dəstəkləyir.
- `uds_bind` `EADDRINUSE`-ə düşəndə əvvəl yolu kəşf edir; yalnız hələ soket faylı olan və qoşulmayıb qalan köhnə qeydlər silinib təkrarlanır, aktiv dinləyicilər və adətən fayllar əvvəlki vəziyyətində qalır.

### Fayl əməliyyatları

`fs` xüsusiyyətinin qurulması tələb olunur.

- `EpollFile` `raw_fd`, `AsRawFd` və `Debug` təklif edir. Bağlandıqdan sonra `raw_fd` `-1` qaytarır.
- `EpollDriver` `FsDriver`-ı tətbiq edir: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standart `file_drop`, həmçinin `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` `O_DIRECT` və keşi bağlama göstərişlərini dəstəkləyir; mövqeyi oxu-yazı `pread` və `pwrite` istifadə edir, ortaq fayl imlecini hərəkət etdirmir; `file_sync`-in `SyncMode::Data` və `Barrier` `fdatasync`-dan keçir, `Full` `fsync`-dan keçir.
- `EpollDriver` `FsExtDriver`-ı tətbiq edir: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` və `fs_set_time`.

### Siqnallar

`signal` xüsusiyyətinin qurulması tələb olunur.

- `EpollDriver` `SignalDriver`-ı tətbiq edir, `Cap::signal` `POSIX_SUPPORTED`-dur, `signal_open`, `signal_next` və `signal_close` təklif edir; siqnal müəyyən edəni `hio_linux_sys::signal::LinuxSignal`-dir, `io_uring` arxa planı ilə eyni proses səviyyəli siqnal qeydiyyatı və emalatçısını paylaşır.
- Qoruma vəziyyəti sürücüdə keşdə saxlanılır, `signal_open` həqiqi edir, `signal_close` və dövr bağlananda real vəziyyətə görə yenilənir; dinləmə olmayan dövr siqnal vəziyyəti borcunu almayıb.

### Ümudplatformalı quruluş

Linux olmayan məqsədlərdə crate əsas mövzusu boşdur, sürücü, şəbəkə, fayl və siqnal tipləri mövcud deyil. Yuxarı qat iş sahəsi buna görə macOS, Windows və s. mühitlərdə ümudplatformalı kompilasiya və yoxlama tamamlaya bilər.

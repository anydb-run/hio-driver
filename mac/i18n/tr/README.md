# hio_mac

hio çalışma zamanının macOS arka ucu, doğrudan `kqueue`'un `kevent64` arayüzü üzerine inşa edilmiş olup tek çekirdekli yürütme döngüsüne topoloji ve hizmet kalitesi yönetimi, işler arası uyandırma, soket hazırlık önbelleği, TCP, UDP, Unix alan soketleri ve gereksinime göre başlatılan dosya havuzunu sağlar.

macOS'ta `eventfd` yoktur ve soketlere asenkron gönderim başlatılamaz. `hio_mac`, döngüyü tek bir `kqueue` tanımlayıcıyla taşır; gönderim, hasat ve uyandırma tümü aynı yoldan geçirilir; sıradan dosyalar `kqueue` tarafından sürülemeyeceğinden, gereksinime göre başlatılan dosya havuzu işlerine devredilir.

## Temel Özellikler

- Tek betikleyicili olay döngüsü: gönderim, hasat ve uyanma tek bir `kqueue` paylaşır; değişiklikler 128'erli partiler halinde çekirdeğe iletilir ve `EV_ERROR` yanıtı okunur, olay parti sınırı da 128'dir.
- Kenar tetikli hazırlık: İlk edinimde `EVFILT_READ` ve `EVFILT_WRITE` (`EV_CLEAR`) geçici olarak saklanır, bir sonraki `submit_wait` turunda toplu gönderimle kayıt yapılır; kararlı durumda alıp-verme artık değişiklik göndermez; sarmalayıcı paylaşılan motorun `hio_reactor::Sock`'ini sarar, doğrudan `Rc<SockReady>` tek çekirdekli önbelleğe bağlanır, sıcak yol kilitsizdir. Gönderim başarıya ulaştığında tüketilen önek doğrudan `set_registered(true)` yazar, artık `udata` çözümlenmez veya tablo aranmaz; eşleşen filtrelerin işaret maliyeti değişiklik uzunluğundan bağımsızdır; tüketilen önek `change_head` imleciyle ileriye taşınır, kuyruk artık kaydırılmaz. Önek eşin ortasında kesildiğinde o eş beklemede kalır ve yalnızca tüketilen sayıda düşülür; soketi serbest bırakmak yalnızca onun değişikliklerine mezar işareti koyar ve ilgili beklemede öğeyi kaldırır, kuyruk bir sonraki gönderimde tek seferde sıkıştırılır, artık her soket için diğer dizinler yeniden sıralanmaz.
- Bölgelendirilmiş ertelenmiş serbest bırakma: Tanımlayıcı ödünç alınan döngü kapatıldığında, serbest bırakma öğeleri ait oldukları döngüye göre gruplandırılarak sıraya konur; her turda yalnızca kendi döngüsünün grubu alınır, diğer döngülerin bekleyen serbest bırakma öğeleri taramaya katılmaz, kaybolmuş döngülerin grupları çekirdek tamamlanmadan önce bu iş tarafından topluca serbest bırakılır.
- Taban sayfa ve hizalama uyarlaması: `getattrlistbulk` toplu tamponları `hio_buf::page_byte()`'e göre yukarı yuvarlanır; `F_PREALLOCATE` aralıkları `hio_buf::io_align()` (4 KiB'den küçük olmayan taban sayfa) ile dışa doğru yuvarlanır, artık 4 KiB Apple Silicon sayfa boyutu olarak kabul edilmez.
- İş parçacıkları arası uyanma: `MacWake`, paylaşılan uyanık bayrağını ve kayıtlı `EVFILT_USER`'ı tutar; hedef döngü çalışırken yalnızca bayrak değiştirilir, hedef uyku durumundayken veya uykuya geçerken yalnızca o zaman `NOTE_TRIGGER` ile çekirdeğe girilir.
- Hizmet kalitesi yerleşimi: `MacTopo` performans çekirdeklerini ve verimlilik çekirdeklerini `hw.perflevel*`'den ayrıştırır, yerleşimde `pthread` hizmet kalitesi sınıfını ayarlar ve Mach önbellek yakınlık ipucunu ekler; olay döngüsü `QOS_CLASS_USER_INTERACTIVE` alır, engelleyici işler `background_worker_init` üzerinden `QOS_CLASS_UTILITY` alabilir, çekirdek reddettiğinde yalnızca miras alınan sınıf korunur; disk havuzu işlerinin sınıfı `hio_fsblock` tarafından kendi kendine keşfedilir.
- İsteğe bağlı disk havuzu: `hio_fsblock::FsPool` ilk dosya işleminde başlatılır, iş işleri performans çekirdeğinde `QOS_CLASS_USER_INITIATED` sınıfıyla konaklar, eşzamanlı patlamaların küme arası uyandırma gecikmesini ödemesini önler; çekirdek ve iş işleri, 128 bayt hizalı iki adet tek üretici-tek tüketici halkası üzerinden iletişim kurar, halka yuvaları tek önbellek satırıyla sınırlandırılmıştır (`FsOp` ≤ 48 bayt, `SubJob` ve `DoneJob` ≤ 64 bayt), boşta olan `OpenPath` ve `IovSet` kutuları havuza geri dönüp yeniden kullanılır.
- Senkron yıkım: `MacFile` ve `MacSock`'un `Drop`'u, varsayılan `file_drop` / `sock_drop` üzerinden çağrılan işte tanımlayıcıları ve hazır durum kayıtlarını doğrudan serbest bırakır; görev atamamaz, döngünün çalışmasına da bağımlılık duymaz.
- Ortogonal özellik dilimleri: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty`, `signal` her biri kendi kapısıyla kontrol edilir, ilgili primitifler ihtiyaç halinde getirilir.

## Özellik Etkinleştirme

- Varsayılan boş özellikler: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (birlikte `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab` etkinleştirilir): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor` paylaşılan hazır durum tablosu
- `tcp` (birlikte `net`, `hio_posix/tcp`, `hio_reactor/tcp` etkinleştirilir): `TcpDriver` uygulaması, `connectx` bağlantı kurma, vektörel iletim/alma, `kevent64_s::data` ipucuyla yönetilen paket alma
- `idle` (birlikte `tcp`, `hio_posix/idle`, `hio_slab/idle` etkinleştirilir): `IdlePoll`, boşta toplu dinleme için özel tek kullanımlık `kqueue` sorgulayıcı
- `udp` (birlikte etkinleştirilen `net`, `hio_posix/udp`, `hio_reactor/udp`): `UdpDriver` uygulaması, toplu gönderme/alma, ECN gönderme/alma, bağlantı soketi hedef doğrulaması
- `uds` (birlikte etkinleştirilen `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS` ile çoklu tutamaç atomik aktarımı)
- `fs` (birlikte etkinleştirilen `hio_fsblock`, `hio_posix/fs`): `MacFile`, `hio_fsblock` modülünün `FsOp`/`FsPool` bileşenleri, tam asenkron dosya desteği ve `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (birlikte etkinleştirilen `hio_posix/fs`, `hio_fsblock` ve `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/borular) ve `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); dizin ve bağlama tablosu taramaları disk havuzu üzerinde
- `shm` (`hio_posix/shm` de etkinleştirilir): `ShmDriver` ve `MacShm` (`shm_open` + `mmap`)
- `proc` (`hio_posix/proc` de etkinleştirilir): `ProcSpawnDriver` (`posix_spawnp` beyaz liste kalıtımı, `Suspend`/`Resume`/`Kill`)
- `tty` (`hio_posix/tty` de etkinleştirilir): `TtyDriver` ve `MacRawGuard`
- `signal` (`hio_posix/signal`, `parking_lot`, `hio_slab` de etkinleştirilir): `SignalDriver` ve `MacSignal` (`EVFILT_SIGNAL`)

`fs` ve `tcp` aynı anda etkinleştirildiğinde `MacDriver` ek olarak `SendFileHost` ve `SendFileDriver` uygular; Darwin `sendfile` ile dosya aralıklarını sokete aktarır.

## Dosya Yapısı

- `src/lib.rs`: Modül organizasyonu, özellik etkinleştirme ve crate kökünde kamuya açık dışa aktarma.
- `src/tune.rs`: Platformdan bağımsız saf türetme: hizmet kalitesi sınıfı eşlemesi, bekleme zaman aşımının işaret çizgisine yuvarlanması, `io_align` aralık yuvarlaması ve keşif geri dönüşü, Darwin dışı konak makinesinde birim test edilebilir.
- `src/topo.rs`: `MacTopo` topoloji ayrıştırma ve hizmet kalitesi yerleşimi, temel sayfa ve düşük güç keşfi, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: Paylaşılan uyanık bayrağı ve `EVFILT_USER` uyanma uygulaması `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` ve `kevent64` olay döngüsü; paylaşılan hazır durumu `ReactorInner`; geçici depolama listesi `change_head` imleci ve tombstone işaretleriyle soket bazında taşımaları ortadan kaldırır, `compact_dead_change` bir sonraki gönderimde tek seferde sıkıştırma yapar, serbest bırakma ve yazma ilgi değişiklikleri `hio_slab::DeferQueue` kuyruğuna girer, yardımcı boşaltma kaydı `hio_posix::aux` modülünü yeniden kullanır.
- `src/watch.rs`: Dizin, süreç çıkışı ve ham betimleyici izlemesi için `WatchDriver` uygulaması; slot tablosu `hio_slab::GenSlab` modülünü yeniden kullanır, izleme belirteci üst bitlerdeki watch işaretini korur, kapatılan tutamaçlar `DeferQueue` gecikmeli kuyruğuna girer.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost` uygulamaları, ayrıca paylaşılan motora `NetDriver` / `NetStdDriver` yönlendirmesi.
- `src/tcp.rs`: `TcpDriver` yönlendirmesi, `connectx` bağlantı kurma, `SendFileHost` uygulaması (tek `sendfile` çağrısı, üst sınır `u64::MAX`) ve `StreamVecHost`'ün `writev` ile parçalı gönderimi.
- `src/udp.rs`: `UdpDriver` yönlendirmesi ve `UdpBatchHost`'un `recvmsg_x`/`sendmsg_x` toplu işleme ve paket bazında geri dönüşü.
- `src/uds.rs`: `UdsDriver` yönlendirmesi; Unix alan adresi, bağlanma ve eski yol geri dönüşümü paylaşılan motor ve `hio_posix::uds` tarafından sağlanır.
- `src/fs.rs`: Şeffaf olmayan `MacFile` sarmalayıcı, `FsBlockHost` bağı, `FsDriver` ve `SendFileDriver` yönlendirmesi; `file_alloc`, disk havuzuna devretmeden önce aralığı `io_align`'e göre yuvarlar, disk havuzu ve genel dosya işlemleri `hio_fsblock`'ten, POSIX dosya yardımcıları `hio_posix`'ten gelir.
- `src/fs_bulk.rs`: `FsBulkDirDriver`'un `getattrlistbulk` toplu taraması ve bölge bilgisi okuma; toplu tampon temel sayfaya yukarı yuvarlanır.
- `src/fs_ext.rs`: `FsExtDriver`'ün parçalı okuma/yazma, aralık kilidi, bağlantı ve zaman damgası işlevleri.
- `src/net_ext.rs`: `NetExtDriver`'ün soket ayarlaması, tüketimsiz gözetleme ve parçalı veri paketi işlevleri.
- `src/uds_pass.rs`: `SCM_RIGHTS` ile çoklu tutamaç aktarımı ve `MAX_PASS_FD`.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat` ile bağlama tablosu anlık görüntüsü ve fark birleştirme (`hio_trait::diff_mount_li` modülü yeniden kullanılır; kalan ve toplam kapasite değişiklikleri yeniden bağlama olarak sayılmaz); tutamaç slotları `hio_slab::GenSlab` modülünü yeniden kullanır; blok boyutu, toplam kapasite ve kullanılabilir kapasite doğrudan `statfs`'ten alınır; filtre ilk anlık görüntüden önce kaydedilir, anlık görüntü ve `pathconf` işlemi disk havuzunda yürütülür.
- `tests/unit/` dizinindeki `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` ve `tcp.rs`; geçici commit'lerin, hazırlık tablolarının, platform tespitinin, sinyal geri bildirimlerinin, geciktirilmiş serbest bırakmanın ve kapatma tanımlayıcılarının hedef çözümlemesini kapsar; `tests/net_ready.rs` gibi entegrasyon testleri ise `tests/` kök dizininde yer alır.
- `examples/wake_cancel.rs`: İş parçacıkları arası uyanma, yardımcı boşaltma, geçici gönderim ve atıl geri toplama gösterimi.

## Kullanım ve Arayüz

Aşağıdaki tam çalışabilir örnek [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs) dosyasına karşılık gelir:

```rust
//! Tek macOS olay döngüsündeki işler arası uyandırma, yardımcı tahliye ve geçici gönderim.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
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

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Gönderene çalışmasına izin verilen süre.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Gönderenin iki uyandırma arasındaki aralığı.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Demoyu sonlandıran kısa bekleme sınırı.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Üreticinin her uyandırmada ittiği öğe sayısı.
  const ITEM_CNT: usize = 3;

  /// Döngünün her bekleme öncesi ve sonrası tahliye ettiği yardımcı kaynaklar.
  struct DrainHook {
    /// Üreticinin ittiği ancak döngünün henüz serbest bırakmadığı öğe sayısı.
    pending: Arc<AtomicUsize>,
    /// Bu kancanın döngü yaşam döngüsü boyunca serbest bıraktığı öğe sayısı.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Demoyu çalıştır.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS iş kimliğini sabitleyemez, yerleştirmede seçilen çekirdeğin hizmet kalitesi sınıfı istenir,
    // yanında Mach önbellek yakınlık ipucu eklenir.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Döngü yalnızca zayıf referans tutar, kaynak kendi yaşam döngüsünü kendisi yönetir.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Sıradan işletim sistemi işleri döngüyü tutmaz, bu yüzden yalnızca uyandırma sayacı artırılır,
    // ve yardımcı tahliye için iş itilir.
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

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // Döngü boşta duruma sıfırlanmadan önce varılan uyandırmalar, bir sonraki turun çekirdek olayı olmayan
    // engelleyici olmayan tarama olmasına yol açar, bu yüzden gönderici gerçek bir uyandırma olayı hasat edilene
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // kadar sürekli uyandırır.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Temel derlemede hiçbir çekirdek değişiklik saklanmaz, bu yüzden tahliye hiçbir şey göndermez.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Sınırlı bekleme tamamlanmasa bile zamanlayıcı dolduğunda geri döner.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Temel Sürücü ve İş Parçacıkları Arası Uyanma

- `MacPlatform` `Platform`'ı uygular, `probe_topo` `MacTopo` döndürür, `new_driver` mevcut işe bağlı `Rc<MacDriver>` ve işler arası geçirilebilir `MacWake` oluşturur, mevcut işi `QOS_CLASS_USER_INTERACTIVE`'a ayarlamaya çalışır. `MacDriver::new` eşdeğer olarak kullanılabilir; `new_with_tick` bekleme işaret çizgisini doğrudan alır.
- `MacDriver` `IoDriver`'ı uygular, `flush_submit`, `submit_wait`, `reclaim_idle` ve `local_wake` sunar. `submit_wait(None)` tamamlanma, uyandırma veya sinyale kadar bekler, `Some(d)` bekleme süresini sınırlar; işaret çizgisi kurulduktan sonra sıfırdan farklı bekleme o çizgiye yukarı yuvarlanır, işaret çizgisi kurulmamışsa veya bekleme sıfırsa süre aynen kalır, `i32::MAX` saniyeyi aşan zaman aşımı kesilir.
- `MacDriver`'da ayrıca `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` ve `register_aux_drain` vardır. `net` açıldığında `ready_live_cnt`, `ready_seg_cnt`; `fs` açıldığında `fs_pool_started` ve `fs_pool` sunulur.
- `AuxDrain::drain`, bu turda işlenen girdi sayısını döndürür. `submit_wait`, uyku öncesi ve dönüş sonrası kayıtlı kaynakları birer kez boşaltır; bu sayede çekirdek iş parçacığının gönderdiği girdiler zamanlayıcı beklemez, diğer iş parçacıklarının gönderdiği girdiler uyanma ile birlikte ulaşır.
- `MacWake`, `RemoteWake`'u uygular; `wake`, herhangi bir iş parçacığında çağrılabilir. İşaretçi kapatıldıktan sonra çağrı no-op'a dönüşür; hedef döngü çalışırken yalnızca paylaşılan bayrak ayarlanır, hedef atıl durumdayken `EVFILT_USER` tetiklenir.

### Topoloji Keşfi ve Saat

- `MacTopo`, `Topology`'yi uygular; `hw.nperflevels` ile `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu` okunur, seviye sıfır çekirdekleri performans çekirdeği, kalanları verimlilik çekirdeği olarak işaretlenir; bu ağaç yoksa `hw.logicalcpu`, `hw.ncpu` ve `hw.physicalcpu` değerlerine geri dönülür.
- `pin_current`, çekirdek tipine göre `QOS_CLASS_USER_INTERACTIVE` veya `QOS_CLASS_UTILITY` ayarlar ve `thread_affinity_policy` ile önbellek yakınlık etiketini yazar; `pin_verify`, yakınlık politikasını geri okur, çekirdek sorgulamayı desteklemiyorsa kendi iş parçacığının kalite hizmet ipucunu kullanır.
- `probe_page_byte` öncelikle `hw.pagesize`'i okur, başarısızda `hio_buf::page_byte()`'a, orada da başarısızda 4 KiB'ye düşer; `probe_low_power` yalnızca `HIO_LOW_POWER`'u okur, yoksa veya `0` ise `false`, keşif başarısızlığında yanlışlıkla aktif döngüye geçmez.
- `profile_env` temel sayfa, düşük güç ve ön ayarları `ProfileEnv`'a birleştirir; macOS'ta NUMA ve cgroup yok, her iki kapalı kalır.
- `background_worker_init` doğrudan `hio_exec::BlockingCfg::with_worker_init`'e geçirilebilir; `MacDriver` oluşturulurken aynı ilkel ile mevcut iş etkileşimli sınıfa ayarlanır. İkisi de `pthread_set_qos_class_np` ile mevcut işi ayarlar, başarısızlıkta yalnızca miras alınan sınıf korunur.
- `MacClock`, `Clock`'u uygular; `now_ns` ve `mono_now_ns` ikisi de `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)` okur. Bu saat commpage tarafından sağlanır, örneklem alma sistem çağrısına girmez ve süreç yaşam döngüsü boyunca monoton kalır.
- `platform` modülü yalnızca macOS derlemelerinde bulunur; `IS_NATIVE` her zaman doğrudur.

### Donanım Uyumlu Kademe

- Sayfa boyutu `hw.pagesize`'e göre belirlenir, `io_align` `max(4 KiB, page_byte)` alır; Apple Silicon'ın 16 KiB sayfaları bu nedenle hem doğrudan GÇP tamponlarını hem de önceden ayırma aralıklarını sınırlar.
- Olay döngüsü varsayılan olarak çağıranın kesin beklemesini korur; `new_with_tick` ile sıfırdan farklı işaret çizgisi verildiğinde, sınırlı zaman aşımı o çizgiye yukarı yuvarlanır, sıfır zaman aşımı hâlâ tek bir engelleyici olmayan tarama yapar.
- P/E çekirdekleri `hw.perflevel*` ile belirlenir, yoksa tümü performans çekirdeğine düşer; olay döngüsü etkileşimli sınıfı alır, engelleyici işler araç sınıfı kurabilir, ayarlama çalışırken güvenli şekilde başarısız olabilir, mevcut çekirdek bağlaması olan işler kendi çekirdek sınıfını korur.
- Düşük güç, başlatan tarafından `HIO_LOW_POWER` ile ilan edilir (boş değil ve `0` değilse etkin); ayarlandıktan sonra çalışma zamanı `Interrupt`'ı zorlar ve NAPI'yi kapatır, macOS arka ucu pil durumunu kendisi tahmin etmez.

### Genel Soketler ve Tamponlar

`net` özelliğinin etkinleştirilmesi gerekir.

- `UnboundSock`, henüz bir döngüye atanmamış betikleyicileri kapsar; `AsRawFd` ve `AsFd` uygular, `domain` ve `sock_type` ile protokol ailesi ve türü görüntülenebilir ve çekirdekler arasında değer bazında taşınır.
- `MacSock`, döngü tarafından sahiplenilmiş bir sokettir; `raw_fd`, `domain`, `sock_type` ve `AsRawFd` sağlar. Bu tür iş parçacıkları arasında aktarılamaz; bozulurken hazırlık yuvası iade edilir.
- `MacBufPool` ve `MacManagedBuf`, sırasıyla `hio_buf::ManagedBufPool` ve `ManagedBuf` için oluşturulmuş tip takma adlarıdır ve diğer arka uçlarla aynı uygulamayı paylaşır. Havuz `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` ve `mapped_byte_cnt` değerlerini sağlar; arabellekler ise `len`, `cap`, `is_empty`, `class`, `as_slice` üyelerini sunar ve `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` ile `SetLen` arayüzlerini uygular.
- `MacDriver`, `NetDriver` arayüzünü uygular ve `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` ile varsayılan `sock_drop` işlevlerini sunar. Yeni oluşturulan tanımlayıcılar tek tip olarak engelsiz, `FD_CLOEXEC` ve `SO_NOSIGPIPE` olarak ayarlanır; ayrıca `SockCfg` yapılandırmasına göre adres yeniden kullanımı, `TCP_NODELAY`, gönderme ve alma arabellekleri ile `IPV6_V6ONLY` ayarları uygulanır. Ek olarak `suspend_sock` ve `resume_sock` işlevleri de bulunur: boşta bekleme sırasında yalnızca ana döngüden filtre kaldırılır, tanımlayıcı ve hazırlık yuvası korunur; beklemeden çıkışta ise tanımlayıcı olduğu yerde yeniden bağlanır, yeniden sahiplenme veya hazırlık durumu tahsisi yapılmaz.
- Adres kodlamada `sin_len` veya `sin6_len` yazılır; kod çözmede önce uzunluğun adres ailesini ve ilgili varyantı kapsaması için yeterli olup olmadığı doğrulanır, sonra alanlar okunur.

### TCP Aktarımı ve Dosya Gönderimi

- `tcp` özelliği etkinleştirildiğinde, `MacDriver` `TcpDriver`'ı uygular: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ve `tcp_shutdown`.
- `tcp_connect_with`, ilk paketi SYN ile birlikte göndermek için `connectx` çağrısını kullanır; çekirdek bağlantıyı reddederse bu hata doğrudan yukarıya iletilir, normal `connect` denemeleriyle tekrarlanmaz ve orijinal nedenin üzerine yazılmaz. Asenkron bağlantı kurulduktan sonra başarı ile reddetme durumu `SO_ERROR` aracılığıyla ayırt edilir.
- Vektörlü alım-veriş `readv` ve `writev` kullanır; 16'dan az `iovec` yığında, aşanlar yığana taşınır ve `IOV_MAX` sınırıyla kısıtlanır. `tcp_send_zc` Darwin'de sıfır kopya yoluna sahip değildir, `tcp_send` ile aynıdır.
- `tcp_recv_managed`, hazırlık olayının taşıdığı bayt ipucunu okur, gerekirse `FIONREAD` ve tek bir `MSG_PEEK` ile doğrular, ardından ipucuna göre en küçük boyutlu havuz bloğunu ödünç alır; ipucu tutmazsa havuz bloğu iade edilir ve yeniden uyku başlar.
- `fs` ve `tcp` aynı anda etkinleştirildiğinde, `MacDriver::send_file_fd` ham tanımlayıcı giriş noktasını korur ve dahili olarak paylaşılan `send_file_range` iskeletine yönlendirir; `SendFileDriver::send_file_raw` ise dosya tanımlayıcısını bir tanımlayıcıya çözümledikten sonra aynı giriş noktasını kullanır. Doğrulama, yazılabilirlik bayrağından kaçınma ve hata sınıflandırması hio_reactor tarafından yapılır; bu crate yalnızca tek bir `sendfile` çağrısı gerçekleştirir: kalan verinin tamamını tek seferde aktarır (`SendFileHost::TRANSFER_MAX` değeri `u64::MAX` olarak ayarlanmıştır). Darwin, `EAGAIN` veya sinyal kesintisi durumunda bile aktarılan bayt sayısını geri döndürür; bu değer, bu adımın ilerleme miktarı olarak iskelete iletilir.
- Sıfır uzunluk, veri alınmadan önce `Ok(0)` döndürür: `sendfile` bunu dosyanın sonuna kadar yazma olarak yorumlar. Uzunluk sıfırdan büyük olduğunda, ofset `off_t` üst sınırını aşarsa `InvalidInput` hatası verilir; aralık `off_t::MAX` konumunda kesilir ve negatif ofsete taşmaz. Her beklemeden sonra hedef tanımlayıcı yeniden çözümlenir; kapatılmış bir tanımlayıcı, çekirdek çağrısından önce `EBADF` hatası döndürür.

### UDP Toplu İşleme ve ECN

`udp` özelliğinin etkinleştirilmesi gerekir.

- `MacDriver`, `UdpDriver` arayüzünü uygular. Bu uygulama senkron yapılandırmaları (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asenkron tek paket ve toplu alım/gönderim işlevlerini (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ve engelsiz hızlı yolları (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) içerir.
- Bir toplu işlemin üst sınırı, toplu işlem kapasitesi tarafından belirlenir. `recvmsg_x` ve `sendmsg_x`, ait oldukları döngü iş parçacığında ilk kullanıldığında `dlsym(RTLD_DEFAULT, ...)` aracılığıyla bir kez çözülür ve iş parçacığına özel alanda önbelleğe alınır; bu nedenle toplu işlem giriş noktaları atomik sayacı okumaz. Sembol eksikse veya `ENOSYS`, `ENOTSUP` ya da `EOPNOTSUPP` dönerse, her pakete ayrı ayrı `recvmsg` ve `sendmsg` ile geri dönülür. Hata ayıklama derlemelerinde `HIO_MAC_UDP_NO_MSG_X` ayarı, geri dönme yolunun zorla kullanılmasını sağlar; bu durumda değişken ve sembol, döngü iş parçacığına göre bir kez okunur.
- `udp_send_connected` ve `try_send_connected`, XNU'nun açık adresi `EISCONN` hatasıyla reddetmesini önlemek için bağlı soketlerde hedef adresi atlar; `udp_recv_connected` ve `try_recv_connected` ise kaynak adresini atlar ve yalnızca bayt sayısını döndürerek çekirdeğin bağlı soket semantiğiyle uyumlu hale gelir.
- `MsghdrX`, XNU'nun `struct msghdr_x`'ine göre beyan edilir; derleme zamanı ileri sürmeleri, halka açık `msghdr`'ın her alanının ofsetini ve tüm yapının boyutunu ile hizalamasını bu yapıya sabitler.
- Alıcı taraf, `IP_RECVTOS` veya `IPV6_RECVTCLASS` ile pakete özgü trafik sınıfını okur ve alt iki biti ECN kod noktası olarak alır; `set_tos_ecn` sırasıyla `IP_TOS` ve `IPV6_TCLASS`'a yazar.
- Bağlı soketlerdeki toplu gönderimde önce `getpeername` ile karşı taraf okunur ve paket bazlı karşılaştırılır; eşleşmezse `EISCONN` raporlanır, böylece `sendmsg_x`'ın bağlı hızlı yolda hedef adresi sessizce görmezden gelmesi önlenir.
- `set_gro` isteği kabul eder ama birleştirme yapmaz; `gso_max_seg` 1 döndürür; `udp_send_gso`, her segmenti bağımsız datagram olarak toplu çağrıya iletir.

### Unix Alan Soketleri

`uds` özelliğinin etkinleştirilmesi gerekir.

- `MacDriver`, `UdsDriver`'ı uygular; `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ve `uds_shutdown` sağlar.
- Yol, boş olmayan bir dosya sistemi yolu olmalıdır: ilk baytı NUL olan soyut adlar reddedilir; iç NUL ile yol ve sondaki NUL'u `sun_path` uzunluğuna sığdıramama da hata verir; kodlamada `sun_len` yazılır, uzunluk adres ailesini, yolu ve sondaki NUL'u kapsar.
- `uds_bind`, `EADDRINUSE` karşılaştığında önce datagram sondasıyla bu yola bağlanır: yalnızca hâlâ soket dosyası olan ve `ECONNREFUSED` dönen eski girdiler silinir ve yeniden denenir; aktif dinleyiciler, sıradan dosyalar, dizinler ve simgesel bağlantılar olduğu gibi kalır.

### Tanımlayıcıların geciktirilmiş serbest bırakılması

- Dizin ve bağlama izleme tanımlayıcıları, döngü durumu ödünç alındığında ayrıştırılır; bu işlem sırasında yuva ile tanımlayıcı, iş parçacığına özel `hio_slab::DeferQueue` geciktirme kuyruğuna aktarılır ve bir sonraki `submit_wait` çağrısında kapatılır. Tanımlayıcı, `EV_DELETE` işlemi tamamlanana kadar açık tutulur; böylece aynı tanımlayıcı sembolünün yeniden kullanıldığı yeni bir izleyicinin silinmesi engellenir.
- `MacSignal`, döngü durumu ödünç alındığında ayrıştırılır; yuva ile nesil etiketi, iş parçacığına özel geciktirme kuyruğuna eklenir. Yuva serbest bırakma, `EV_DELETE` işlemi ve süreç düzeyindeki arm sayacının azaltılması bir sonraki `submit_wait` çağrısında tamamlanır. Döngü kapatıldığında ise o döngüde kalan kuyruk öğeleri doğrudan atılır, çünkü kapatma işlemi tüm kaynakları tek tip olarak serbest bırakmıştır.
- Soket serbest bırakma kuyruğu boşsa zayıf referans düşürme ve sahip karşılaştırma atlanır, boşta turlar bu maliyeti ödemez.
- `MacDirWatch` yalnızca dizin düzeyinde kirli olaylar üretir (`name` boştur, sıfır yığın tahsisi), çağırıcı taraf `FsBulkDirDriver` ile birlikte yeniden tarama yapar; XNU'da `EVFILT_VNODE` alt öğe dosya adlarını sağlamaz, bu nedenle tanımlayıcı yolu saklamaz ve anlık görüntü durumunu taşımaz. Yalnızca `RENAME` olayına abonelik yapıldığında, dizin için `NOTE_WRITE` olayına da otomatik abonelik kurulur; bu sayede dizin içindeki bir girdinin yeniden adlandırılması, boş adlı bir `RenameTo` yeniden tarama uyarısı üretir.
- Bağlama tablosundaki `getfsstat` ve her bağlama noktasındaki `pathconf` işlemlerinin tamamı `MacDriver::fs_pool` tarafından yürütülür; ağ bağlamaları veya uyku modundaki harici birimlerdeki engelleme türü çağrılar olay döngüsü iş parçacığını bloke etmez.
- Bağlama izleme, `mount_watch_open` içinde önce `EVFILT_FS` kaydını oluşturur; ilk `mount_watch_next` çağrısı yalnızca temel çizgiyi belirler; sonraki her turda önce `dirty` temizlenir, ardından yeni bir anlık görüntü alınarak fark birleştirme yapılır ve yalnızca değişiklik yoksa beklemeye geçilir; anlık görüntü sırasında gelen bildirimler bir sonraki turun derhal uyanmasını sağlar, yutulmaz. Aynı tanımlayıcı üzerindeki eşzamanlı bekleme işlemleri, gönderim sırasına göre anlık görüntülere numara atar; güncellenmiş bir anlık görüntüden sonra geri yüklenen eski anlık görüntüler atılır ve temel çizgi geriye gitmez.
- Dizin beklemeleri, bekleme belirteçlerine göre waker kaydeder: ilk bekleme satır içi yapılır, yalnızca çakışma durumunda `GenSlab<Waker>` tembelce devreye girer; iptal yalnızca kendi kaydını kaldırır, olay tetiklendiğinde tüm canlı beklemeler uyanır ve `pending` değerini hâlâ tek bir bekleyen alır; bağlama bekleme yuvaları, bekleyenlere göre `WaitSet` kaydeder; eşzamanlı bekleme ve iptal yalnızca kendi kayıtlarını kaldırır.
- `dir_watch_close` ve `mount_watch_close`, handle sahibini doğrular; `MacDriver` arası çağrılar `InvalidInput` döndürür; tüketilen handle'lar, sahibinin döngüsü tarafından çözümleme sırasında serbest bırakılır.

### Dosya İşlemleri ve Disk Havuzu

`fs` veya `watch` özelliklerinden birinin etkinleştirilmesi gerekir; `watch`'un dizin ve bağlama tablosu taramaları aynı disk havuzunu yeniden kullanır.

- `MacFile`, `raw_fd`, `AsRawFd` ve `Debug` sağlar. Betikleyici `Rc<OwnedFd>` olarak saklanır; yolda olan işlemler kendi klonlarını tutar, future iptal edilip işaretçi atılsa bile son sahip tarafından kapatılır.
- `hio_fsblock::FsPool`, `MacDriver::fs_pool` tarafından gereksinime göre başlatılır. `submit` `FsFuture` döndürür, `submit_batch` girdi sırasına göre sıralanmış `Vec<FsFuture<R>>` döndürür, çıktılarının tümü `(FsOutcome, R)`'tür; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ve `worker_qos` gözlem için kullanılır.
- `FsOp`, `nop` ve `callback` ile betikleyicinin ve tamponun canlılığını çağrıcının garantilemesini gerektiren güvensiz kurucular `read_at` ve `write_at` sağlar. Future erken atılırsa halka yuvası iptal bayrağına göre kısa devre yapılır; terk edilen yük yuva yanında konaklar, çekirdek iş parçacığı tamamlanma olaylarını boşaltırken serbest bırakır.
- Çekirdek ile iş iş parçacıkları arasında iki adet 256 yuvalı tek üretici tek tüketici halkası vardır; iki indeks, her biri 128 baytlık bir önbellek satırını işgal eder. İş iş parçacıkları uykuya girmeden önce ve çekirdek iş parçacığı zili çalmadan önce `SeqCst` bariyeri çalıştırılır, böylece ARM64'te saklama-yükleme yeniden sıralamasından kaynaklanan uyanma kaybı önlenir. İş iş parçacıkları işlem paniklerini yakalar ve hata tamamlamasını yayınlar, böylece halka yuvası kalıcı olarak kaybolmaz.
- `MacDriver` `FsDriver`'ı uygular: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, varsayılan `file_drop`, ayrıca `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin'de `O_DIRECT` yoktur, `Cap::direct_io` doğrudur, açma sırasında tanımlayıcının birleşik önbellek önbelleği `F_NOCACHE` ile kapatılır, bu ipucunun reddedilmesi açmayı başarısız eder; `no_cache` yalnızca önbelleği kapatmaya çalışır. Sıradan okuma/yazma sırasıyla `pread` ve `pwrite` ile iş işine devredilir, tek seferlik uzunluk `i32::MAX`'i aşmaz; `O_APPEND`'li sarmalayıcılar XNU'nun `pwrite`'da ekleme semantiğini düşürmesi nedeniyle `write` kullanır.
- `file_sync`'da `SyncMode::Data` ve `SyncMode::Barrier` `F_BARRIERFSYNC` kullanır, `SyncMode::Full` `F_FULLFSYNC` kullanır; destek hacmi ilgili komutu desteklemiyorsa `fsync`'e geri dönülür. `fs_sync_dir`, dizini `O_DIRECTORY` ile açıp `F_FULLFSYNC` çalıştırır.
- `file_alloc` önce `[off, off + len)`'i `io_align`'e dışa doğru yuvarlar, ardından `F_PREALLOCATE` ve `F_PEOFPOSMODE` ile hedef sonuna kadar yer ayırır, önce süreklilik ister, başarısızda sürekliliği kaldırıp tekrar dener; yuvarlama `i64::MAX`'i aşarsa orijinal aralık aralık denetlemesine bırakılır, zaten sınırları aşan istek geçersiz girdi döner, taşma olmaz.
- `F_NOCACHE` ile açılan tanımlayıcı birleşik önbellekten geçmez, okuma/yazma tamponları ve dosya aralıkları `io_align` sınırlarına düşmeli; tampon tarafı `hio_buf::AlignedBuf` tarafından garanti edilir, `file_advise` sıralı önceden okumayı `F_RDAHEAD` ile açar/kapar, `Advise::DontNeed` doğrudan döner.

### macOS Dışı Çapraz Derleme

macOS dışı hedeflerde sürücü, ağ ve dosya modülleri derlenmez, `platform` modülü de mevcut değildir, crate yalnızca boş kök modülünü korur. Üst düzey çalışma alanı bu sayede Linux, Windows vb. ortamlarda platformlar arası derleme ve denetim tamamlayabilir.

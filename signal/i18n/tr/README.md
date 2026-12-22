# hio_signal

hio'nun platformlar arası süreç sinyal dinleme, sıcak yeniden yükleme ve zarif durdurma kütüphanesi.

Alt katmandaki farklı işletim sistemleri `hio_trait::SignalDriver` aracılığıyla dışa yönelik birleşik bir sinyal sözleşmesi sunar. Bunun üzerinde `hio_signal`, platform farklılıklarını gizleyerek kalıcı çoklu sinyal akışı, tek seferlik asenkron bekleme, birleşik hizmet kontrol akışı `Control`, iş parçacıkları arası kilitsiz yeniden yükleme ve durdurma bayrakları ile senkron destekli geri çağırma dinlemesi sağlar.

Yenileme ve kapanış, sözleşme katmanında iki ayrık sinyal kümesidir: Unix `SIGHUP` ile yeniler, Windows konsol kapanma olayıyla kapatır. Daemon'lar bu nedenle kapanma penceresini sıcak yenileme ile karıştırmaz, kopmayı da kapanışla karıştırmaz.

`watch_with`, `ShutdownFlag::watch` veya `ReloadFlag::watch` çağrıldığında, dönüşten önce işletim sistemi sinyal işlemcisi kaydı senkron olarak tamamlanır. Sinyal dönüşten hemen sonra ulaşırsa, arka uç tarafından tutacak kuyruğuna yerleştirilir ve asenkron görevin ilk zamanlamasından önceki pencere aralığında kaybolmaz.

## Performans Değerlendirmesi

${ ./bench.md }

## Temel Özellikler

- Platform koşullu derleme yok: Her şey `SignalDriver` ve `SignalSet` üzerine birleşik olarak yazılır; yalnızca `chan` özelliği (varsayılan olarak kapalı) `hio_chan` kanal köprüsünü kontrol eder.
- Sürekli beklemede sinyal kaybı olmaz: `Signal`, yaşam süresi boyunca abone olunan sinyalleri sürekli kilitleyerek tutar; iki `recv` arasında ulaşan olaylar bir sonraki beklemede derhal döner.
- Birleşik kontrol akışı: `Control`, tek bir `recv` ile hem yenileme hem de kapanış sinyallerini eşzamanlı olarak alır ve sinyal kategorisine göre `ControlEvent` olarak çözer; aynı sinyal her iki kümede birden bulunuyorsa yenileme olarak ele alınır.
- İş parçacığı arası kilitli yoklama: `ShutdownFlag`, kapatma olup olmadığını ve spesifik `SignalKind` değerini tek bayt atomik durumla kaydeder; `ReloadFlag`, monoton artan kuşak numaralarıyla çoklu iş parçacığının her birinin kendi imlecini koruyarak yenilemeyi denetlemesini sağlar.
- Senkron destekli yarış durumu koruması: Arka plan dinlemesi, görev türetmeden önce açılır; mevcut iş parçacığı `hio_exec` yürütücüsünü çalıştırmıyorsa tutamaç derhal serbest bırakılır ve `SignalError::NoRuntime` döndürülür.

## Dosya Düzeni

| Dosya               | İçerik                                                                              |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Paket düzeyinde özet ve kamusal simge dışa aktarımı.                                |
| `src/error.rs`      | `SignalError` hata tanımı ve `io::Error` dönüşümü.                                   |
| `src/signal.rs`     | Kalıcı sinyal akışı `Signal`, tek seferlik asenkron bekleme ve birleşik kontrol akışı `Control`. |
| `src/flag.rs`       | Kapanış bayrağı `ShutdownFlag`, yenileme kuşağı `ReloadFlag`, görev bekçisi `SignalWatch` ve geri çağırma dinleme. |
| `src/chan.rs`       | `chan` özelliği altındaki kanal köprüsü; sinyalleri `hio_chan` akışı olarak iletir.                              |
| `examples/watch.rs` | Simüle arka uçta birleşik kontrol akışı, yenileme kuşağı yoklaması ve kapanış bayrağının demo gösterimi. |

## Kullanım ve Arayüz

```rust
//! Belirleyici simüle arka uçta birleşik hizmet kontrol akışını yürütür: tek bir [`Control`] tutacağı ile yenileme ve kapanış olaylarını dağıtır,
//! [`ReloadFlag`] ile iş parçacığı arası yenileme kuşağını izler, [`ShutdownFlag`] ile kapanış sinyallerini kaydeder.

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// Yoklama iş parçacığının yenileme sinyali için bekleme zaman aşımı üst sınırı.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // İki bayrak da paylaşılan atomik durumdur; iş parçacığı bağımsız bir imleçle yenileme kuşağını yoklayabilir, çalıştırıcı
  // dinleme tutacağını korumaya devam eder; iş parçacığını başlatmadan önce ilk kuşak değerini okuyun, iş parçacığı geç başlarsa ilk yenilemeyi kaçırmamak için.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // Tek bir kontrol tutacağı iki tür sinyali eşzamanlı işler: yenileme gelirse çalışmaya devam eder, kapanış gelirse çıkış yapar.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Sinyal kaydı, ilk await'ten önce senkron olarak tamamlanır; dönüşten hemen sonra ulaşan sinyaller arka uç tarafından kuyruğa alınır, kaybolmaz.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // Sinyalleri tek tek enjekte edin ve iki enjeksiyon arası çalıştırıcıyı çalıştırarak her iletimin ayrı ayrı gözlemlenmesini sağlayın.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

Demo, belirleyici simüle arka uçta çalışır; çıktı `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` biçimindedir. `polled`, yoklama iş parçacığının gözlemlediği kuşaktır; ikinci yenilemeyi görmek daha uzun süre beklenmesi gerektiği için değer `Some(1)` veya `Some(2)` olabilir.

## Arayüz

### Kalıcı Sinyal Akışı

`Signal<D>`; `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` ve `close` sağlar.

- `open`, kümenin boş olmadığını ve tüm sinyallerin mevcut arka uç tarafından desteklenip desteklenmediğini sıkı şekilde doğrular; aksi halde sırasıyla `SignalError::EmptySet` veya `SignalError::Unsupported` döndürür.
- `open_supported`, istenen küme ile arka uç yetkinliklerinin kesişimini alır; kesişim boşsa `SignalError::Unsupported` döndürür. `shutdown`, `SignalSet::TERM`'e; `shutdown_all`, `SignalSet::SHUTDOWN`'a; `reload`, `SignalSet::RELOAD`'a karşılık gelir.

### Tek Seferlik Asenkron Bekleme

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` ve `reload`, tek bir `await` süresince tutacağı donar ve dönüşte veya iptal ederken serbest bırakır. `wait_any`, giriş kümesini sıkı şekilde doğrular; diğer yardımcı işlevler kümeyi otomatik olarak mevcut platform tarafından desteklenen alt küme olarak filtreler.

### Birleşik Hizmet Kontrol Akışı

`Control<D>`, bir yenileme kümesini ve bir kapanış kümesini aynı dinleme tutacığında birleştirir.

- `open`, varsayılan kombinasyonu kullanır: `SignalSet::SHUTDOWN` kapanış, `SignalSet::RELOAD` yenileme.
- `with_set`, özel iki küme alır; birleşim kümesi boşsa `SignalError::EmptySet`, arka uç hiçbirini desteklemiyorsa `SignalError::Unsupported` döndürür.
- `set`, fiilen donan sinyal kümesini döndürür.
- `recv`, bir sonraki olayı bekler; `ControlEvent::Reload` veya `ControlEvent::Shutdown(SignalKind)` döndürür. Kümelerin kesişimi varsa ilgili sinyal `Reload` olarak ele alınır; bu nedenle özel kümelerin ayrık kalması gerekir, aksi halde kapanış sinyali yenilemeye indirgenir.
- `recv`, `&mut self` alır; aynı tutamaçla aynı anda iki `await` başlatılamaz ve sürücünün yalnızca bir uyandırıcı kaydetmesi sözleşmesi tip sistemi tarafından garanti edilir.
- `close`, dinleme tutacağını serbest bırakır.

### İş Parçacığı Arası Kapanış ve Yenileme Bayrakları

`ShutdownFlag`; `new`, `hit`, `kind`, `set`, `set_kind`, `reset` ile mevcut yürütücüye bağlanan `watch`, `watch_shutdown` ve `watch_shutdown_all` yöntemlerini sunar.

`ReloadFlag`, monoton kuşak sayacıdır; `new`, `epoch`, `trigger`, `changed`, `watch` ve `watch_set` sağlar. `changed(&mut seen)`, kuşak ileri giderse imleci günceller ve `true` döndürür. Birden fazla iş parçacığı her biri kendi imlecini tutarak aynı yenilemeyi bağımsız gözlemleyebilir; iki yoklama arasında ulaşan birden fazla yenileme tek gözlemde birleştirilir, ancak kuşak değeri kaybolmaz.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` ve `watch_control_with` `SignalWatch` döndürür. `watch_control_with`, `ControlEvent` üzerinden geri çağırma yapar; `Control`'ü senkron olarak açıp olayları tek tek iletmeyle eşdeğerdir. `SignalWatch` ayrıştırıldığında görevden ayrılır ancak dinlemeyi etkin tutar; ayrıca `cancel`, `abort` veya `is_finished` çağrılarak aktif olarak iptal edilebilir ve durumu sorgulanabilir.

### Kanal Köprüsü

`chan` özelliği etkinleştirildiğinde sinyaller `hio_chan` asenkron akışı olarak iletilebilir.

- `watch_to_chan`, sinyal setini açar ve her `SignalKind`'i çağıran tarafından sağlanan `MAsyncTx`'e yazar.
- `watch_chan`, `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)` türünde `SignalKindChan` döndürür.
- `watch_control_chan`, `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)` türünde `ControlChan` döndürür.
- `watch_shutdown_close` ve `watch_shutdown_all_close`, durdurma sırasında alt akışı bildirmek için hem dinleme tutamacını hem de kanal kapatma tutamacını döndürür; ilk iletim, arka plan hatası veya dinlemenin iptal edilmesi/durdurulması durumunda kapatma bildirimi yayınlanır.

Alıcı tarafın tamamı serbest bırakıldığında veya `SignalWatch::cancel`/`abort` çağrıldığında, iletim görevi bir sonraki iletimde sonlanır.

### Hatalar

`SignalError` dört durum türünü ayırır: `Io` alt katman sistem hatalarını şeffaf şekilde iletir, `EmptySet` boş sinyal kümesini belirtir, `Unsupported` arka planın istenen sinyali desteklemediğini belirtir, `NoRuntime` mevcut iş parçacığının `hio_exec` yürütme bağlamında olmadığını belirtir; ayrıca `From<SignalError> for io::Error` uygulanır.

## Performans Değerlendirmesi Detayları

${ ./bench/detail.md }

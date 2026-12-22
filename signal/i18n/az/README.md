# hio_signal

hio-nun platformalar arası proses siqnal monitorinqi, isti yeniləmə və səlis dayandırma kitabxanası.

Aşağı səviyyədə müxtəlif əməliyyat sistemləri `hio_trait::SignalDriver` vasitəsilə xaricə vahid siqnal müqaviləsi təqdim edir. Bunun əsasında `hio_signal` platforma fərqlərini gizlədərək davamlı çoxsiqnallı axınları, birdəfəlik asinkron gözləməni, vahid xidmət idarəetmə axını `Control`-u, treddərarası kilidsiz yeniləmə və dayandırma bayraqlarını, eləcə də sinxron gücləndirilmiş geri çağırma monitorinqini təmin edir.

Yeniləmə və bağlanma müqavilə səviyyəsində qarşılıqlı istisna edən iki siqnal çoxluğudur: Unix-də `SIGHUP` yeniləmə üçün, Windows-da konsol bağlanma hadisəsi bağlanma üçün istifadə olunur. Nəzarətçi proses belə bağlanan pəncərəni sıxı yeniləmə ilə səhvən eyniləşdirmir, eləcə də qırışma hadisəsini bağlanma ilə səhvən eyniləşdirmir.

`watch_with`, `ShutdownFlag::watch` və ya `ReloadFlag::watch` çağırışı qayıdışdan əvvəl sinxron şəkildə əməliyyat sistemi siqnal prosessor qeydiyyatını tamamlayır. Siqnal qayıdışdan dərhal sonra çatdıqda belə, backend onu handle növbəsinə yerləşdirir, beləliklə asinxron tapşırıqın ilk plana alınmazdan əvvəlki pəncərədə itmə əməliyyatı baş vermir.

## Performans qiymətləndirməsi

${ ./bench.md }

## Əsas xüsusiyyətlər

- Platforma-asılı kompilyasiya yoxdur: kod `SignalDriver` və `SignalSet` üzərində vahid şəkildə yazılır; yalnız `chan` xüsusiyyəti (varsayılan olaraq qapalı) `hio_chan` kanal körpüsünü idarə edir.
- Davamlı gözləmədə siqnal itmir: `Signal` öz ömrü ərzində abunə olunan siqnalları davamlı şəkildə qidalanmış (latched) saxlayır, iki `recv` arasına düşən hadisələr növbəti gözləmədə dərhal qayıdış verir.
- Vahid idarəetmə axını: `Control` tək `recv`-i ilə eyni anda yeniləmə və bağlanma siqnallarını qəbul edir, siqnal kateqoriyasına görə `ControlEvent`-ə ayrılır; eyni siqnal hər iki çoxluğa düşdükdə yeniləmə kimi emal olunur.
- Çox-portalqın, lock-free polinq: `ShutdownFlag` tək bayt atomi vəziyyətlə bağlanmanın baş verib-vermədiyini və konkret `SignalKind`-i qeyd edir, `ReloadFlag` isə monoton artırılan əsr ilə çoxlu portalqınların hər birinin müstəqil kursor saxlamasına və yeniləməni yoxlamasına imkan verir.
- Yarış vəziyyətlərini qarşısını alan sinxron gücləndirmə: arxa plan monitorinqi tapşırıqlar yaradılmamışdan əvvəl aktivləşdirilir; cari treddə `hio_exec` icraçısı işləmirsə, tutacaq dərhal buraxılır və `SignalError::NoRuntime` qaytarılır.

## Fayl yerləşdirməsi

| Fayl                | Məzmun                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Paket səviyyəsində ümumi baxış və ictimai simvol eksportu.                                                            |
| `src/error.rs`      | `SignalError` səhv tərif və `io::Error` çevirmə.                                         |
| `src/signal.rs`     | Davamlı siqnal axını `Signal`, tək dəfəlik asinxron gözləmə və vahid idarəetmə axını `Control`.                         |
| `src/flag.rs`       | Bağlanma bayrağı `ShutdownFlag`, yeniləmə əsri `ReloadFlag`, tapşırıq qoruyucusu `SignalWatch` və geri dönüş dinləməsi. |
| `src/chan.rs`       | `chan` xüsusiyyəti altında kanal körpüsü, siqnalları `hio_chan` axınına ötürür.                              |
| `examples/watch.rs` | Simulyasiya backend-ində vahid idarəetmə axını, yeniləmə əsri polinqi və bağlanma bayrağının demonstrasiyası.                          |

## İstifadə və interfeys

```rust
//! Deterministik simulyasiya backend-ində vahid xidmət idarəetmə axını işə salmaq: tək [`Control`] handle-i vasitəsilə yeniləmə və bağlanma hadisələrini yaymaq,
//! [`ReloadFlag`] ilə cross-thread yeniləmə əsrini izləmək, [`ShutdownFlag`] ilə bağlanma siqnalını qeyd etmək.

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

/// Polinq portalqının yeniləmə siqnalı gözləmə üçün vaxt məhdudiyyəti.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // İki bayraq da bölüşülən atomi vəziyyətdir, iş portalqınları müstəqil kursor ilə yeniləmə əsrini polinq edə bilər, icracı isə dinləmə
  // handle-ini saxlayır; portalqın başlatmazdan əvvəl başlanğıc əsri oxuyun, portalqın gec başlayanda ilk yeniləməni ötməmək üçün.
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

  // Tək idarəetmə handle-i hər iki növ siqnalı eyni anda emal edir: yeniləmə gəldikdə iş davam etdirilir, bağlanma gəldikdə çıxış edilir.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Siqnal qeydiyyatı ilk await-dən əvvəl sinxron şəkildə tamamlanır, qayıdışdan dərhal çatdan siqnal backend tərəfindən növbəyə qoyulur, itmir.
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

  // Siqnalları bir-bir injeksiya edin və iki injeksiya arasınca icracıyı sürün, hər çatdırılmanın ayrı-ayrılıqda müşahidə olunmasını təmin edin.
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

Demo deterministik simulyasiya backend-ində işləyir, çıxış `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` formasında olur. `polled` polinq portalqının müşahidə etdiyi əsrdir, daha uzun gözlədikdə ikinci yeniləməni görə bilər, ona görə `Some(1)` və ya `Some(2)` ola bilər.

## Interfeys

### Davamlı siqnal axını

`Signal<D>` `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` və `close` təmin edir.

- `open` çoxluğun boş olmadığını və bütün siqnalların cari backend tərəfindən dəstəklənildiyini sərt yoxlayır, əks halda müvafiq olaraq `SignalError::EmptySet` və ya `SignalError::Unsupported` qaytarır.
- `open_supported` istəmə çoxluğunu backend qabiliyyəti ilə kəsişməyə salır, kəsişmə boşdursa `SignalError::Unsupported` qaytarır; `shutdown` `SignalSet::TERM`-ə, `shutdown_all` `SignalSet::SHUTDOWN`-a, `reload` isə `SignalSet::RELOAD`-a uyğundur.

### Tək dəfəlik asinxron gözləmə

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` və `reload` tək `await` ərzində handle-i silahlayır və qayıdışda və ya ləğvdə azad edir. `wait_any` giriş çoxluğunu sərt yoxlayır, digər rahat funksiyalar avtomatik olaraq cari platformada dəstəklənən alt çoxluğa filtrlənir.

### Vahid xidmət idarəetmə axını

`Control<D>` bir yeniləmə çoxluğunu və bir bağlanma çoxluğunu eyni dinləmə handle-inə birləşdirir.

- `open` defolt kombinasiyadan istifadə edir: `SignalSet::SHUTDOWN` bağlanma, `SignalSet::RELOAD` yeniləmə.
- `with_set` fərdi iki çoxluğu qəbul edir; birləşmə boşdursa `SignalError::EmptySet`, backend heç birini dəstəkləməzsə `SignalError::Unsupported` qaytarır.
- `set` əslində silahlanan siqnal çoxluğunu qaytarır.
- `recv` növbəti hadisəni gözləyir, `ControlEvent::Reload` və ya `ControlEvent::Shutdown(SignalKind)` qaytarır. Çoxluqların kəsişməsi varsa həmin siqnal `Reload` kimi emal olunur, ona görə fərdi çoxluqlar bir-birinə toxunmayan olmalıdır, əks halda bağlanma siqnalı yeniləməyə endirilir.
- `recv` metodu `&mut self` qəbul edir, eyni tutacaq üzərində eyni anda iki `await` başlatmaq mümkün deyil; sürücünün yalnız bir oyanma qeydiyyatı aparması müqaviləsini tip sistemi təmin edir.
- `close` dinləmə handle-ini azad edir.

### Cross-thread bağlanma və yeniləmə bayraqları

`ShutdownFlag` `new`, `hit`, `kind`, `set`, `set_kind`, `reset` metodlarını, eləcə də cari icraçı ilə bağlanan `watch`, `watch_shutdown` və `watch_shutdown_all` metodlarını təqdim edir.

`ReloadFlag` monoton əsr sayğacıdır, `new`, `epoch`, `trigger`, `changed`, `watch` və `watch_set` təmin edir. `changed(&mut seen)` əsr irəli atanda kursoru yeniləyərək `true` qaytarır; çoxlu portalqınlar hər biri öz kursorunu saxlayaraq eyni yeniləməni müstəqil müşahidə edə bilər, iki polinq arasına düşən çoxlu yeniləmələr bir müşahidəyə birləşdirilir, lakin əsr dəyəri itmir.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` və `watch_control_with` metodları `SignalWatch` qaytarır. `watch_control_with` `ControlEvent` üzrə geri çağırma edir və `Control`-u sinxron şəkildə aktivləşdirib hadisələri bir-bir ötürməyə bərabərdir. `SignalWatch` destruktorda tapşırığı ayırır, lakin monitorinqi aktiv saxlayır; həmçinin `cancel`, `abort` və ya `is_finished` çağıraraq müdaxiləni aktiv şəkildə ləğv etmək və vəziyyəti yoxlamaq mümkündür.

### Kanal körpüsü

`chan` xüsusiyyəti aktivləşdirildikdən sonra siqnallar `hio_chan` asinkron axınına ötürülə bilər.

- `watch_to_chan` siqnal çoxluğunu aktivləşdirir və hər bir `SignalKind`-i çağırıcının təqdim etdiyi `MAsyncTx`-ə yazır.
- `watch_chan` metodu `SignalKindChan` qaytarır, yəni `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)` forması.
- `watch_control_chan` metodu `ControlChan` qaytarır, yəni `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)` forması.
- `watch_shutdown_close` və `watch_shutdown_all_close` eyni zamanda monitorinq tutacağı ilə kanalın bağlanma tutacağını qaytararaq dayandırma zamanı aşağı axındakı tərəflərə bildiriş göndərməyə imkan verir; ilk çatdırılma, arxa plan xətası və ya monitorinqin ləğv/dayandırılması hallarının hər biri bağlanma hadisəsini yayır.

Qəbul edən tərəflərin hamısı tutacaqları buraxdıqdan və ya `SignalWatch::cancel`/`abort` metodlarını çağırdıqdan sonra ötürmə tapşırığı növbəti çatdırılma zamanı başa çatır.

### Səhvlər

`SignalError` dörd vəziyyəti fərqləndirir: `Io` aşağı səviyyəli sistem xətasını şəffaf şəkildə ötürür, `EmptySet` boş siqnal çoxluğunu, `Unsupported` arxa planın tələb olunan siqnalı dəstəkləmədiyini, `NoRuntime` isə cari treddə `hio_exec` icra kontekstinin olmadığını bildirir; eləcə də `From<SignalError> for io::Error` reallaşdırılır.

## Performans qiymətləndirməsinin təfərrüatları

${ ./bench/detail.md }

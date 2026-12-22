# hio_signal

hio ialah pustaka pemantauan isyarat proses rentas platform, pemuatan semula panas, dan penutupan elegan.

Di lapisan bawah, sistem operasi yang berbeza menyediakan kontrak isyarat seragam kepada luaran melalui `hio_trait::SignalDriver`. Di atas lapisan ini, `hio_signal` menyembunyikan perbezaan platform dan menyediakan aliran berbilang isyarat berterusan, penantian asinkron sekali guna, aliran kawalan perkhidmatan seragam `Control`, penanda pemuatan semula dan penutupan tanpa kunci rentas bebenang, serta pemantauan balik panggilan yang diperkukuh secara segerak.

Pada peringkat kontrak, muat semula dan penutupan ialah dua set isyarat yang saling eksklusif: Unix menggunakan `SIGHUP` untuk muat semula, manakala Windows menggunakan peristiwa penutupan konsol sebagai isyarat penutupan. Oleh itu, proses daemon tidak akan tersalah anggap penutupan tetingkap sebagai pemuatan semula panas, mahupun hangup sebagai penutupan.

Panggilan kepada `watch_with`, `ShutdownFlag::watch` atau `ReloadFlag::watch` melengkapkan pendaftaran pengendali isyarat sistem pengendalian secara segerak sebelum kembali. Sekalipun isyarat tiba serta-merta selepas fungsi kembali, backend akan memasukkannya ke dalam giliran pemegang; isyarat itu tidak akan hilang dalam tempoh sebelum tugas asinkron dijadualkan buat kali pertama.

## Penilaian prestasi

${ ./bench.md }

## Ciri-ciri teras

- Tiada kompilasi bersyarat platform: penulisan disatukan ke arah `SignalDriver` dan `SignalSet`; hanya ciri `chan` (ditutup secara lalai) mengawal jambatan saluran `hio_chan`.
- Penantian berterusan tanpa kehilangan isyarat: `Signal` terus menyimpan isyarat yang dilanggan sepanjang jangka hayatnya, dan peristiwa yang tiba antara dua panggilan `recv` akan dipulangkan serta-merta pada penantian berikutnya.
- Aliran kawalan seragam: `Control` menggunakan satu `recv` untuk menerima isyarat muat semula dan penutupan serentak, lalu mentafsirkannya sebagai `ControlEvent` mengikut kategori isyarat; jika isyarat yang sama terdapat dalam kedua-dua set, ia dilayan sebagai muat semula.
- Pengundian tanpa kunci merentas thread: `ShutdownFlag` menggunakan keadaan atom satu bait untuk merekodkan sama ada penutupan telah berlaku dan `SignalKind` khususnya, manakala `ReloadFlag` menggunakan generasi yang meningkat secara monoton untuk membolehkan berbilang thread masing-masing mengekalkan kursor bagi memeriksa muat semula.
- Penyegerakan perkukuh mencegah perlumbaan: pemantauan bahagian belakang diaktifkan sebelum penciptaan tugasan; jika bebenang semasa tidak menjalankan pelaksana `hio_exec`, pemegang akan dilepaskan serta-merta dan `SignalError::NoRuntime` dikembalikan.

## Susun atur fail

| Fail | Kandungan |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs` | Gambaran keseluruhan peringkat pakej dan eksport simbol awam. |
| `src/error.rs` | Definisi ralat `SignalError` dan penukaran kepada `io::Error`. |
| `src/signal.rs` | Aliran isyarat berterusan `Signal`, penantian asinkron sekali guna dan aliran kawalan seragam `Control`. |
| `src/flag.rs` | Bendera penutupan `ShutdownFlag`, generasi muat semula `ReloadFlag`, pengawal tugas `SignalWatch` dan pendengaran panggil balik. |
| `src/chan.rs`       | Jambatan saluran di bawah ciri `chan`, menghantar isyarat sebagai aliran `hio_chan`.                              |
| `examples/watch.rs` | Demonstrasi yang menjalankan aliran kawalan seragam, pengundian generasi muat semula dan bendera penutupan pada backend olokan. |

## Penggunaan dan antara muka

```rust
//! Jalankan aliran kawalan perkhidmatan seragam pada backend olokan deterministik: gunakan satu pemegang [`Control`] untuk mengagihkan peristiwa muat semula dan penutupan,
//! gunakan [`ReloadFlag`] untuk menjejaki generasi muat semula merentas thread dan [`ShutdownFlag`] untuk merekodkan isyarat penutupan.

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

/// Had atas tamat masa bagi thread pengundian yang menunggu isyarat muat semula.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Kedua-dua bendera ialah keadaan atom yang dikongsi; thread pekerja boleh menggunakan kursor bebas untuk mengundi generasi muat semula, manakala pelaksana terus memegang
  // pemegang pendengaran; baca generasi awal sebelum memulakan thread supaya muat semula pertama tidak terlepas jika thread dimulakan lewat.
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

  // Satu pemegang kawalan mengendalikan kedua-dua jenis isyarat: terus berjalan apabila menerima muat semula dan keluar apabila menerima penutupan.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Pendaftaran isyarat diselesaikan secara segerak sebelum await pertama; isyarat yang tiba serta-merta selepas pemulangan akan digilirkan oleh backend dan tidak akan hilang.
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

  // Suntik isyarat satu demi satu dan gerakkan pelaksana antara setiap suntikan untuk memastikan setiap penghantaran diperhatikan secara berasingan.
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

Demonstrasi ini berjalan pada backend olokan deterministik dan menghasilkan output seperti `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` ialah generasi yang diperhatikan oleh thread pengundian; muat semula kedua hanya dapat dilihat selepas menunggu lebih lama, jadi nilainya mungkin `Some(1)` atau `Some(2)`.

## Antara muka

### Aliran isyarat berterusan

`Signal<D>` menyediakan `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` dan `close`.

- `open` mengesahkan dengan ketat bahawa set itu tidak kosong dan semua isyarat disokong oleh backend semasa; jika tidak, ia masing-masing memulangkan `SignalError::EmptySet` atau `SignalError::Unsupported`.
- `open_supported` mendapatkan persilangan antara set yang diminta dengan keupayaan backend, dan memulangkan `SignalError::Unsupported` jika persilangan itu kosong; `shutdown` sepadan dengan `SignalSet::TERM`, `shutdown_all` sepadan dengan `SignalSet::SHUTDOWN`, dan `reload` sepadan dengan `SignalSet::RELOAD`.

### Penantian asinkron sekali guna

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` dan `reload` mengaktifkan pemegang sepanjang satu `await` dan melepaskannya apabila kembali atau dibatalkan. `wait_any` mengesahkan set input dengan ketat, manakala fungsi kemudahan yang lain secara automatik menapisnya kepada subset yang disokong pada platform semasa.

### Aliran kawalan perkhidmatan seragam

`Control<D>` menggabungkan satu set muat semula dan satu set penutupan dalam pemegang pendengaran yang sama.

- `open` menggunakan gabungan lalai: `SignalSet::SHUTDOWN` untuk penutupan dan `SignalSet::RELOAD` untuk muat semula.
- `with_set` menerima dua set tersuai; jika kesatuannya kosong, `SignalError::EmptySet` dipulangkan, dan jika backend tidak menyokong satu pun, `SignalError::Unsupported` dipulangkan.
- `set` memulangkan set isyarat yang sebenarnya diaktifkan.
- `recv` menunggu peristiwa seterusnya dan memulangkan `ControlEvent::Reload` atau `ControlEvent::Shutdown(SignalKind)`. Jika set-set itu bersilang, isyarat tersebut dilayan sebagai `Reload`; oleh itu, set tersuai harus kekal tidak bersilang, jika tidak isyarat penutupan akan diturunkan taraf menjadi muat semula.
- `recv` mengambil `&mut self`; pemegang yang sama tidak boleh memulakan dua `await` serentak, dan kontrak pemacu yang hanya mendaftar satu pengaktif dijamin oleh sistem jenis.
- `close` melepaskan pemegang pendengaran.

### Bendera penutupan dan muat semula merentas thread

`ShutdownFlag` menyediakan `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, serta `watch`, `watch_shutdown`, `watch_shutdown_all` yang terikat pada pelaksana semasa.

`ReloadFlag` ialah pembilang generasi monoton yang menyediakan `new`, `epoch`, `trigger`, `changed`, `watch` dan `watch_set`. `changed(&mut seen)` mengemas kini kursor dan memulangkan `true` apabila generasi meningkat; setiap thread boleh memegang kursornya sendiri untuk memerhatikan peristiwa muat semula yang sama secara bebas. Beberapa muat semula yang tiba antara dua pengundian akan digabungkan menjadi satu pemerhatian, tetapi nilai generasi tidak akan hilang.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` dan `watch_control_with` mengembalikan `SignalWatch`. `watch_control_with` membuat balik panggilan mengikut `ControlEvent`, setara dengan membuka `Control` secara segerak dan kemudian memajukan setiap peristiwa. Apabila `SignalWatch` dimusnahkan, ia memutuskan hubungan tugasan tetapi mengekalkan pemantauan aktif; `cancel`, `abort` atau `is_finished` juga boleh dipanggil untuk menarik balik perlindungan dan menyemak status secara aktif.

### Jambatan saluran

Selepas ciri `chan` diaktifkan, isyarat boleh dimajukan sebagai aliran asinkron `hio_chan`.

- `watch_to_chan` membuka set isyarat dan menulis setiap `SignalKind` ke dalam `MAsyncTx` yang disediakan oleh pemanggil.
- `watch_chan` mengembalikan `SignalKindChan`, iaitu `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` mengembalikan `ControlChan`, iaitu `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` dan `watch_shutdown_all_close` turut mengembalikan pemegang pemantauan dan pemegang penutupan saluran, yang digunakan untuk memaklumkan bahagian hilir semasa penutupan; penghantaran pertama, ralat bahagian belakang, atau pembatalan/penghentian pemantauan akan menyiarkan penutupan.

Selepas semua penerima dilepaskan atau memanggil `SignalWatch::cancel`/`abort`, tugasan penerusan akan berakhir pada penghantaran seterusnya.

### Ralat

`SignalError` membezakan empat jenis keadaan: `Io` memajukan ralat sistem bawah secara telus, `EmptySet` menandakan set isyarat kosong, `Unsupported` menandakan bahagian belakang tidak menyokong isyarat yang diminta, dan `NoRuntime` menandakan bebenang semasa tidak berada dalam konteks pelaksanaan `hio_exec`; ia juga melaksanakan `From<SignalError> for io::Error`.

## Butiran penilaian prestasi

${ ./bench/detail.md }

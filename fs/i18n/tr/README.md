# hio_fs

hio'nun asenkron dosya sistemi katmanı.

Tek bir açma, bir çift sabit nokta transferi ve bir serbest operasyon setiyle depolama motorunun diske yönelik tüm gereksinimlerini kapsar: ofsete göre okuma/yazma, üç kademeli kalıcılık, alan ayırma, önbellek ipucu, dizin oluşturma, yeniden adlandırma ve listeleme.

Tüm arayüzde hiçbir işletim sistemi koşullu derlemesi yoktur; aynı çağrı hem bellek simülasyonunu hem de kqueue, io_uring ve IOCP arka uçlarını sürükleyebilir.

Açma seçenekleri belirli bir sürücüye bağlanır ve doğrudan `File` döndürür. `File`, sabit nokta kiralama özelliğini uygular; genel yardımcılar belirli sürücü türünü adlandırmak zorunda değildir.

`DirectBufWriter`, herhangi bir uzunluktaki küçük dilimleri tam sektöre birleştirir ve tamponsuz açılmış dosyaya yazar. `FileBufReader` ve `FileBufWriter` her seferinde tampon havuzundan yalnızca bir blok kiralar; tutucu kullanımdan çekildiğinde tamponu işgal etmez.

`send_file`, dosya ile soket aynı sürücüye ait olduğunda yalnızca çekirdek transferini başlatır; `send_file_fallback`, sendfile desteği olmayan arka uçlar için havuzlanmış ara aktarım sağlar.

Tüm yol parametreleri kendi bağımsız yaşam döngülerine sahiptir. Kısa ömürlü yerel yollar doğrudan herhangi bir işleme verilebilir; sürücünün ödünç alımı uzatılmak zorunda değildir.

Varsayılan olarak `std` etkinleştirilir; `Path`/`OsString` kolay arayüzü ile `std::io::Error` arasında dönüşüm sağlar. Devre dışı bırakıldığında `no_std + alloc` ile derlenir, yol `PathArg` üzerinden geçirilir. `ext`, genişletilmiş metadata, aralık kilitleri, dağınık birleşik I/O ve bağlantı işlemlerini etkinleştirir; `watch`, `FileWatch`'u etkinleştirir. Her ikisi de `std` gerektirir.

## Performans Değerlendirmesi

${ ./bench.md }

## Temel Özellikler

- Sürücü bağlamdır: `OpenOpt::new(driver)` sürücüyü hafızada tutar, `open` doğrudan `File` döndürür; `File` aynı anda `AsyncReadAtRent`, `AsyncWriteAtRent` ve `AsDriverFile` özelliklerini uygular, ofsete göre okuma imleci ilerletmez ve birden çok okuyucu aynı tutucuyu paylaşabilir.
- Üç kademeli senkronizasyon: `sync_data` yalnızca veriyi diske yazar, `sync_barrier` meta verileri de dahil eder, `sync_all` cihaz yazma tamponuna kadar gider (macOS'ta `F_FULLFSYNC`).
- Sektör otomatik birleştirme: `DirectBufWriter` içsel olarak sektör hizalı bir tampon tutar; tam sektör dolunca derhal diske yazar, `flush` sırasında `FlushMode`'a göre son bloğu tamamlar — sıfır doldurma veya orijinal sektörü okuyup kuyruk baytlarını koruma. Sıcak yolda yığın ayırma yoktur.
- Havuzlu akış okuma/yazma: `FileBufReader` ve `FileBufWriter`, [BufPool](https://docs.rs/hio_buf) üzerinden ihtiyaca göre blok ödünç alır, boşaltıldığında derhal iade eder, boşta tutamaclar bellek işgal etmez.
- Çapraz bağımlılıksız sıfır kopya: `send_file` yalnızca `SendFileDriver`, `AsDriverFile` ve `AsDriverSock` kısıtlamalarına bağlıdır; önce dosyanın ve soketin aynı sürücüden geldiğini doğrular, ardından arka uca `sendfile`, `SPLICE` veya `TransmitFile` tetiklemesi bırakır; bu paket dolayısıyla hiçbir ağ protokol paketinin bağımlılığı yoktur.
- Handle doğrusal sahipliği: `close` handle'ı tüketir ve sürücünün asenkron kapatmasını bekler; destructor ise `file_drop` üzerinden handle'ı çağıran iş parçacığında eşzamanlı olarak serbest bırakır, sıfır tahsis, yürütücüye de bağımlı değildir.

## Dosya Yerleşimi

- `src/error.rs`: `FsError`'un `Io`, `InvalidSectorSize`, `DriverMismatch` varyantları, `Result` takma adı ve `std::io::Error`'a dönüşümü.
- `src/opt.rs`: `OpenOpt` zincirli yapılandırıcı; okuma/yazma, oluşturma, yalnızca oluşturma, kısaltma, ekleme, doğrudan yazma, önbelleksiz ve yetenek bitlerini kapsar.
- `src/file.rs`: `File` için açma, sabit nokta transferleri, doldurarak okuma ve boşaltarak yazma, senkronizasyon, kısaltma, alan ayırma, ipucu, meta veri ve kapatma.
- `src/op.rs`: Tüm dosya okuma/yazma ve dizin yönetimi serbest işlevleri; sürücü ve yol alır.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` ve `DEFAULT_MAX_INFLIGHT_COST`; I/O sınıfına göre in-flight baytları sınırlar.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` ve `FileBufWriter`, ortak kesinti yeniden deneme ve geçici depolama döngüsü.
- `src/ext.rs`: `ext` özelliği altındaki genişletilmiş işlemler; zaman damgası, inode, aralık kilidi ve sabit bağlantı, sembolik bağlantı içerir.
- `src/watch.rs`: `watch` özelliği altındaki `FileWatch`; dizin izlemeyi tek bir dosya adına daraltır.
- `src/send_file.rs`: `send_file` ve `send_file_fallback`.
- `examples/fs_direct.rs`: Tamponsuz yazma ile tek sayılı parçaların yazılması, ardından havuzlu okuyucuyla geri okunarak doğrulanan eksiksiz örnek.

## Kullanım ve Arayüz

Aşağıdaki eksiksiz çalıştırılabilir örnek `examples/fs_direct.rs` ile eşleşir:

```rust
//! Sektöre hizalı yazıcı ile tek sayı uzunluklu parçaları tamponlanmamış dosyaya yazın, ardından havuzlu okuyucuyla geri okuyun.
//!
//! Sanal arka uç örneği tamamını bellekte tutar, böylece gerçek tanımlayıcılara dokunmadan herhangi bir ortamda çalıştırılabilir. Her future
//! aşağıdaki küçük döngü tarafından sürdürülür, yürütücü crate gerektirmez.

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// Yazıcıya verilen parça boyutları, hiçbiri sektöre hizalı değil.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Örnek yazımın hedef dizini.
const DIR: &str = "/demo";

/// Döngü adımları arasında `fut` için sorgu yapın, tamamlanana kadar sürdürün.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // Arka uç destek beyanından önce, sanal arka uç tamponlanmamış açmayı reddeder.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // İstediğiniz uzunlukta parçalar, akış halinde tam sektörlere birleştirilir.
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // Son sektörün sıfır dolgusunu mantıksal uzunluğa kırpın.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Tek bir havuz bloğu üzerinden geri okuyun, tam olarak o baytları alın.
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## Arayüz

### Açma

`OpenOpt`'un her yöntemi yapılandırıcıyı tüketir ve geri döndürür; `open`, yapılandırıcıyı ödünç alarak açmayı tamamlar. `direct(true)`, arka ucun yerel olarak tamponsuz transferi başlatmasını gerektirir; cihaz bunu karşılayamazsa açma sessizce sayfa önbelleğine düşmek yerine doğrudan başarısız olur, bu sayede çağıran tarafın gerileme dalı her zaman erişilebilirdir.

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt` altta yatan `hio_trait::OpenOpt`'u alır, `driver` bağlanmış sürücüyü alır.

### Sabit Nokta Transfer ve Depolama Yönetimi

`File::read_at` ve `write_at` her biri tek bir aktarım başlatır, fiilen iletilen bayt sayısını ve tamponu döndürür. `read_exact_at` ve `write_all_at` iç döngü ile çalışır; her adımda yalnızca henüz işlenmemiş bir dilimi aynı tamponun görünümü olarak iletir, baştan sona bayt kopyalamaz. `readv_at` ve `writev_at`, sürücünün `FsExtDriver` uygulamasını gerektirir; dağınık birleşik tamponu kabul eder ve `&self` ile çağrılır. `read_to_end(off, prealloc_max)`, belirtilen ötelemeden dosya sonuna kadar okur.

`sync_data`, `sync_barrier` ve `sync_all` üç kademe kalıcılığa karşılık gelir; `set_len` kısaltır veya genişletir, `allocate` dosyayı uzatmadan alan yedekler, `advise` erişim deseni konusunda ipucu verir, `stat` meta veriyi okur, `close` handle'ı tüketir ve serbest bırakmayı bekler; destructor ise `file_drop` üzerinden eşzamanlı olarak iade eder, her iki yol da tanımlayıcı sızıntısı yaşamaz.

`File::open` salt okunur olarak açar, `File::create` yazar ve kısaltır, `File::from_raw` arka uçta zaten açık olan tutucuyu devralır.

### I/O Planlayıcı

`IoSched`, `IoClass` ve `IoOpKind`'a göre in-flight baytları sınırlar; bütçeyi aşan istekler önce askıya alınır, tamamlanan I/O'ların kota iadesi yapıldıktan sonra serbest bırakılır.

- `new(max_inflight_cost)` ve `with_default` planlayıcı oluşturur; `DEFAULT_MAX_INFLIGHT_COST` 4 MiB'dir.
- `acquire`, `IoPermitFut` döndürür; `IoPermit` elde edilince işlem başlatılabilir.
- `read_at`, `write_at`, `readv_at` ve `writev_at` izin dahilinde ilgili sabit konumlu aktarımları gerçekleştirir; dördü de yalnızca `&File<D>` alır ve aynı tutamaç üzerinde farklı ofsetlerdeki okuma/yazma işlemleri eşzamanlı olarak yapılabilir; `readv_at` ve `writev_at` ayrıca `FsExtDriver` gerektirir.
- `set_share`, `share` ve `set_class_cfg`, her I/O sınıfının payını ve maliyet parametrelerini ayarlar.

### Genişletilmiş İşlemler

`ext` etkinleştirildikten sonra `hio_fs::ext`; `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` ve `unsafe fn from_raw` sağlar. Aralık kilidi ve bağlantı işlemleri `FsExtDriver` gerektirir.

`watch` etkinleştirildikten sonra `FileWatch::open` sürücü, yol ve `WatchFilter` kabul eder; `next`, dizin olaylarını çağırıcının sağladığı `Vec<DirEvent>`'e yazar, `close` izlemeyi serbest bırakır.

### Sektör Yazma

`DirectBufWriter::new` 4KB sektör kullanır; `with_sector`, 4KB'den küçük olmayan herhangi bir 2'nin kuvvetini kabul eder, geçersiz değer `FsError::InvalidSectorSize` döndürür.

`write` herhangi bir uzunlukta dilim kabul eder, tam sektör dolunca derhal diske yazar; `flush` son bloğu tamamlar, sonrasında yazmaya devam edilebilir; `close` tamamlar, gerekirse yazılan uzunluğa kısaltır ve kapatır. Yazma başarısız olursa sektör içsel olarak geçici olarak saklanır, bir sonraki `write` veya `flush` önce yeniden dener; çağıran taraf yeniden göndermek zorunda değildir.

`flush_mode` tamamlama yöntemini seçer: `FlushMode::ZeroPad` yalnızca sıfır doldurma yapar, `FlushMode::ReadModifyWrite` önce orijinal sektörü okuyarak mantıksal sondan sonraki mevcut baytları korur. `sync_on_flush`, her diske yazmanın cihaz yazma tamponuna kadar gitmesini sağlar. `exact_len`, dosya uzunluğunu mantıksal yazma uzunluğuna eşit kılar; yalnızca sıfır doldurmada etkilidir — oku-değiştir-yaz zaten sektör kuyruğunu korumak içindir.

### Havuzlu Akış Okuma/Yazma

`FileBufReader::new` 64KB blok kullanır; `with_class`, `SizeClass` belirtir. `fill_buf` mevcut pencereyi ödünç alır, `consume` öneki iade eder, `read` ve `read_exact` baytları doğrudan çağıran dilimine kopyalar. Pencere boşalınca tampon anında iade edilir; `release_idle`, henüz boşalmamış pencereyi de tampon havuzuna geri verir ve dosya ofsetini okunmamış baytlara geri sarar, sonraki okuma onları yeniden alır.

`FileBufWriter::new` ve `with_class` aynı şekilde kullanılır. `write_all` baytları havuz bloğuna geçici olarak yerleştirir, dolu olunca işler; `flush` kalan baytları işler ve tamponu iade eder. Kısa okuma, durduğu ofsetten devam eder; `Interrupted` içsel olarak yeniden denenebilir, tampon bloğu bu yüzden yeniden ödünç alınmaz.

Tamponsuz dosyalar için `DirectBufWriter` kullanın: havuzlu yazar `flush` sırasında bir sektörden kısa bir uzunluk sunabilir.

### Sıfır Kopya Dosya Aktarımı

`send_file`, `AsDriverFile` ve `AsDriverSock` alır; ikisinin de aynı sürücüye ait olduğunu doğruladıktan sonra istenen uzunluk iletilene veya dosya sonuna ulaşılana kadar döngü halinde çekirdek transferi başlatır ve gerçek aktarılan bayt sayısını döndürür.

`send_file_fallback`, yalnızca `AsyncWriteRent` destekleyen aktarımlar içindir: 64KB dilimlerle tampon havuzundan blok kiralar, okuyunca hemen yazar, blok her işlemeden sonra iade edilir. Her okumanın yazılabilir aralığı istenen aralığa daraltılır; sürücü aralık dışında okuma yapmaz.

### Serbest Operasyonlar

`read` tüm dosyayı okur, `write` tüm dosyayı yazar, `metadata` yolun meta verilerini okur; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` ve `read_dir` aynı adlı dizin işlemlerine karşılık gelir; `list_file_li` yalnızca dizin altındaki normal dosyaların adlarını döndürür.

## Performans Değerlendirmesi Ayrıntıları

${ ./bench/detail.md }

# hio_fs

hio-nun asinxron fayl sistemi qatı.

O, tək bir açma, cüt sabit mövqe ötürmələri və sərbəst əməliyyatlar toplusu ilə yaddaş motorunun diskdən bütün tələblərini qarşılayır: mövqeyə görə oxuma-yazma, üç pilləli dayanıqlı saxlanma, məkan ehtiyatı, keş göstərişləri, kataloq yaratma, ad dəyişmə və siyahılama.

Bütün interfeysdə heç bir əməliyyat sistemi şərti kompilasiyası yoxdur; eyni çağırma həm yaddaş simulyasiyasını, həm də kqueue, io_uring və IOCP arxa uçlarını idarə edə bilir.

Açma parametrləri müəyyən sürücüyə bağlanır və birbaşa `File` qaytarır. `File` sabit mövqe icarə xüsusiyyətini həyata keçirir; ümumi köməkçilər konkret sürücü tipini qeyd etməyə məcbur deyillər.

`DirectBufWriter` ixtiyari uzunluqlu kiçik dilimləri tam sektora birləşdirib keşsiz rejimdə açılmış fayla yazır. `FileBufReader` və `FileBufWriter` hər dəfə keş havuzundan yalnız bir blok götürür; işarəçi istifadədə dayananda keşi tutmur.

`send_file` yalnız fayl və soket eyni sürücüyə mənsub olduqda əməliyyat sistemi daxili ötürməsini başlatır; `send_file_fallback` sendfile-ı olmayan arxa uçlar üçün havuzlaşdırılmış ara ötürmə təmin edir.

Bütün yol parametrləri müstəqil ömür dövrünə malikdir. Qısa ömürlü lokal yollar istənilən əməliyyata birbaşa verilir, sürücünün icarəsini uzatmağa ehtiyac yoxdur.

Ön hazırlıqda `std` açıqdır; `Path`/`OsString` rahat interfeysi və `std::io::Error` arasında qarşılıqlı çevirmə təmin olunur. Bağlandıqda `no_std + alloc` ilə qurulur, yollar `PathArg` vasitəsilə ötürülür. `ext` genişləndirilmiş metadata, aralıq qüvvləri, dağılma-toplama I/O və bağlantı əməliyyatlarını, `watch` isə `FileWatch`-ı aktivləşdirir; ikisi də `std` tələb edir.

## Performans qiymətləndirməsi

${ ./bench.md }

## Əsas xüsusiyyətlər

- Sürücü kontekstdir: `OpenOpt::new(driver)` sürücünü yadda saxlayır, `open` birbaşa `File` qaytarır; `File` həm `AsyncReadAtRent`, həm `AsyncWriteAtRent`, həm də `AsDriverFile`-i həyata keçirir, mövqeyə görə oxuma imleçni irəli aparmır, bir neçə oxuyucu eyni işarəçini ortaq istifadə edə bilər.
- Üç pilləli sinxronizasiya: `sync_data` yalnız məlumatları diskə yazır, `sync_barrier` metadata ilə birlikdə diskə yazır, `sync_all` isə qurğunun yazma keşinə qədər gedir (macOS-da `F_FULLFSYNC`).
- Sektor avtomatik birləşdirməsi: `DirectBufWriter` daxili sektor uyğun keş bloku saxlayır, tam sektor dolduqda dərhal diskə yazır; `flush` zamanı `FlushMode`-ə görə son blok tamamlanır — ya sıfır doldurma, ya da orijinal sektorun son byte-larını saxlamaq üçün oxunub geri yazılır. İsti yolunda yığma aloqasiyası yoxdur.
- Hovuzlaşdırılmış axınlıq oxuma/yazma: `FileBufReader` və `FileBufWriter` [BufPool](https://docs.rs/hio_buf)-dan tələb olunduqda blok ödənir, boşaldıqda qaytarılır; boşdur tutacaqlar yaddaş tutmur.
- Xarici asılılıqsız sıfır kopya: `send_file` yalnız `SendFileDriver`, `AsDriverFile` və `AsDriverSock`-a müraciət edir; əvvəl fayl və soketin eyni sürücüdən gəldiyini yoxlayır, sonra arxa uca `sendfile`, `SPLICE` və ya `TransmitFile`-ni tetikləyir; bu paket heç bir şəbəkə protokol paketindən asılı deyil.
- Handle xətti mülkiyyəti: `close` handle-i istehlak edir və sürücünün qeyri-sinxron bağlanmasını gözləyir; destruksor isə `file_drop` vasitəsilə çağırış xəttində sinxron şəkildə handle-i azad edir, sıfır alokasiya, icraçıdan asılı deyil.

## Fayl düzülüşü

- `src/error.rs`: `FsError`-in `Io`, `InvalidSectorSize`, `DriverMismatch` budaqları, `Result` təxaləsi və `std::io::Error`-ə çevrilmə.
- `src/opt.rs`: `OpenOpt` zəncirvari qurucu; oxuma-yazma, yaradma, tətbiqi yaradma, kəsmə, əlavəetmə, birbaşa yazma, keşsiz rejim və icazə bitlərini əhatə edir.
- `src/file.rs`: `File`-in açılması, sabit mövqe ötürmələri, doldurma oxuma və boşaldma yazma, sinxronizasiya, kəsmə, ehtiyat, göstəriş, metadata və bağlanma.
- `src/op.rs`: Bütün fayl oxuma-yazma və kataloq idarəetməsi üçün sərbəst funksiyalar; sürücü və yolu qəbul edir.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` və `DEFAULT_MAX_INFLIGHT_COST`; I/O kateqoriyasına görə aktiv baytları məhdudlaşdırır.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` və `FileBufWriter`; ortaq fasilələnməyə qarşı təkrar müəssəfəsi və müvəqqəti saxlama dövrü.
- `src/ext.rs`: `ext` xüsusiyyəti altındakı genişləndirilmiş əməliyyatlar: timestamp, inode, aralıq qüvvləri və səthələmə (hard link), simvolik bağlantı.
- `src/watch.rs`: `watch` xüsusiyyəti altındakı `FileWatch`; kataloq nəzarətini tək fayl adına daraldır.
- `src/send_file.rs`: `send_file` və `send_file_fallback`.
- `examples/fs_direct.rs`: Keşsiz rejimdə sektorla bərabər olmayan parçaların yazılması və sonradan havuzlaşdırılmış oxuyucu ilə oxunub yoxlanmasının tam nümayişi.

## İstifadə və interfeys

Aşağıdakı tam icra olunan nümunə `examples/fs_direct.rs`-a uyğun gəlir:

```rust
//! Sektor uyğun yazmaçı ilə tək uzunluqlu parçaları buferlənməmiş fayla yazır, sonra hovuzlaşdırılmış oxuçu ilə geri oxuyur.
//!
//! Simulyasiya backendi bütün nümunəni yadda saxlayır, ona görə real deskriptorlara toxunmadan istənilən mühitdə işlətmək mümkündür. Hər bir gələcək (future)
//! aşağıdakı kiçik dövr tərəfindən idarə olunur, icraçı crate tələb olunmur.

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

/// Yazmaçının verdiyi parça ölçüləri, heç biri sektor uyğun deyil.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Nümunənin yazdığı kataloq.
const DIR: &str = "/demo";

/// Dövr addımları arasında `fut`-u sorğulaşdırır, onun tamamlanana qədər idarə edir.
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
  // Backend dəstəyi elan etməzdən əvvəl simulyasiya backendi buferlənməmiş açmanı rədd edəcək.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // İstənilən uzunluqdakı parçalar axınla tam sektora birləşdirilir.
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
  // Son sektordakı sıfır doldurulması loji uzunluğa kəsilir.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Bir hovuz bloku ilə bir dəfə geri oxunur, tam olaraq həmin baytlar alınır.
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

## Interfeys

### Açma

`OpenOpt`-un hər metodu qurucunu sarf edib qaytarır, `open` qurucusu icarə götürərək açmanı tamamlayır. `direct(true)` arxa uçdan yerli keşsiz ötürməni tələb edir; qurğudə bu mümkün olmadıqda açma birbaşa uğursuz olur, səssizcə səhifə keşinə qaytarmır, beləliklə çağırma tərəfinin aşağı pillə filialı həmişə əlçatan olur.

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

`raw_opt` əsas `hio_trait::OpenOpt`-ı çıxarır, `driver` bağlı sürücünü çıxarır.

### Sabit mövqe ötürmələri və yaddaş idarəetməsi

`File::read_at` və `write_at` hər biri bir ötürmə başlatır, faktiki bayt sayını və buferi qaytarır. `read_exact_at` və `write_all_at` daxili dövrə ilə işləyir; hər addımda yalnız hələ işlənməmiş segmenti eyni buferin görünüşünə verir, bütün prosessdə bayt kopyalanmır. `readv_at` və `writev_at` sürücünün `FsExtDriver`-ı reallaşdırmasını tələb edir, dağılma-toplama buferlərini qəbul edir və `&self` ilə çağırılır; `read_to_end(off, prealloc_max)` göstərilmiş ofsetdən faylın sonuna qədər oxuyur.

`sync_data`, `sync_barrier`, `sync_all` üç dərəcəli davamlılığa uyğun gəlir; `set_len` kəsir və ya genişləndirir, `allocate` boşluq ayırır amma faylın uzunluğunu artırmır, `advise` erişim rejimini göstərir, `stat` metadata oxuyur, `close` handle-i istehlak edir və azad olunmasını gözləyir; destruksor isə `file_drop` vasitəsilə sinxron qaytarır, hər iki kanal descriptor sızıntısı vermir.

`File::open` yalnız-oxuma rejimində açır, `File::create` yazıb kəsir, `File::from_raw` isə arxa uçda artıq açılmış işarəçini qəbul edir.

### I/O Planlaşdırması

`IoSched` `IoClass` və `IoOpKind` əsasında aktiv baytları məhdudlaşdırır; büdcəni aşan istəklər əvvəl gözləttdilir, bitmiş I/O kvotanı qaytardıqdan sonra icazə verilir.

- `new(max_inflight_cost)` və `with_default` planeləşdirici yaradır; `DEFAULT_MAX_INFLIGHT_COST` 4 MiB-dir.
- `acquire` `IoPermitFut` qaytarır; `IoPermit` gözlənildikdən sonra əməliyyat başlata bilərsiniz.
- `read_at`、`write_at`、`readv_at`、`writev_at` icazə daxilində müvafiq sabit nöqtəli ötürmələri həyata keçirir; dördü də yalnız `&File<D>` qəbul edir və eyni tutqac üzərində müxtəlif ofsetlərdəki oxu-yazma əməliyyatları paralel aparıla bilər; `readv_at` və `writev_at` ayrıca `FsExtDriver` tələb edir.
- `set_share`, `share`, `set_class_cfg` hər I/O kateqoriyasının payını və xərcciliq parametrlərini tənzimləyir.

### Genişləndirilmiş əməliyyatlar

`ext` aktivləşdirildikdə, `hio_fs::ext` `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` və `unsafe fn from_raw` təmin edir. Aralıq qüvvləri və bağlantı əməliyyatları `FsExtDriver` tələb edir.

`watch` aktivləşdirildikdə, `FileWatch::open` sürücünü, yolu və `WatchFilter`-i qəbul edir; `next` kataloq hadisələrini çağırıcı tərəfindən təmin edilən `Vec<DirEvent>`-ə yazır, `close` isə nəzarəti buraxır.

### Sektor yazma

`DirectBufWriter::new` 4KB sektor istifadə edir, `with_sector` 4KB-dan böyük və ya bərabər istənilən 2-in qüvvəsini qəbul edir; qeyri-qanuni qiymət `FsError::InvalidSectorSize` qaytarır.

`write` ixtiyari uzunluq dilimini qəbul edir, tam sektor dolduqda diskə yazır; `flush` son bloku tamamlayır, sonradan da yazma davam etdirilə bilər; `close` tamamlayır, tələb olunduqda yazma uzunluğuna kəsir və bağlayır. Yazma uğursuz olduqda bu sektor hələ daxili saxlanılır; növbəti `write` və ya `flush` əvvəl yenidən cəhd edər, çağırma tərəfi yenidən təqdim etməyə ehtiyac duymur.

`flush_mode` tamamlama üsulunu seçir: `FlushMode::ZeroPad` yalnız sıfır doldurma edir, `FlushMode::ReadModifyWrite` əvvəl orijinal sektorun son byte-larını qorumaq üçün oxuyub geri yazır. `sync_on_flush` hər disk yazmasının qurğunun yazma keşinə qədər gedməsini təmin edir. `exact_len` fayl uzunluğunun loqiki yazma uzunluğuna bərabər olmasını təmin edir, yalnız sıfır doldurma rejimində təsirli olur — oxu-dəyiş-yazma məqsədi elə sektorun sonunu saxlamaq üçündür.

### Havuzlaşdırılmış axın oxuma-yazma

`FileBufReader::new` 64KB blok istifadə edir, `with_class` `SizeClass`-i göstərir. `fill_buf` cari pəncərəni icarəyə çıxarır, `consume` önbəlayı qaytarır, `read` və `read_exact` birbaşa çağırma tərəfinin diliminə kopyalayır. Pəncərə boşaldıqda keş dərhal qaytarılır; `release_idle` hələ tam oxunmamış pəncərəni də keş havuzuna qaytarır və fayl mövqeyi oxunmamış byte-lara geri çəkər, növbəti oxuma yenidən onları götürər.

`FileBufWriter::new` və `with_class` eyni qaydada işləyir. `write_all` byte-ları havuz blokunda müvəqqəti saxlayır, dolduqda təsdiqləyir; `flush` qalan byte-ları təsdiqləyib keşi qaytarır. Qısa oxuma dayanmış mövqedən davam edir, `Interrupted` daxili yenidən cəhd olunur, keş blok buna görə yenidən icarəyə götürülmür.

Keşsiz fayllar üçün `DirectBufWriter`-dan istifadə edin: havuzlaşdırılmış yazıçı `flush` zamanı sektordan qısa uzunluq təsdiqləyə bilər.

### Sıfır kopya fayl ötürməsi

`send_file` `AsDriverFile` və `AsDriverSock` qəbul edir; ikisinin eyni sürücüyə mənsub olduğunu yoxlayandan sonra dövrü əməliyyat sistemi daxili ötürmələrini başlatır, tələb olunan uzunluq çatana və ya fayl sonuna çatana qədər, faktiki ötürülmüş byte sayını qaytarır.

`send_file_fallback` yalnız `AsyncWriteRent`-i olan ötürmələr üçün nəzərdə tutulub: 64KB ilə keş havuzundan blok götürür, oxuduqdan dərhal yazır, blok hər təsdiqdən sonra qaytarılır. Hər oxumanın yazıla bilən məhdudiyyəti tələb olunan intervala daraldılır, sürücü intervaldan kənara oxumur.

### Sərbəst əməliyyatlar

`read` bütün faylını oxuyur, `write` bütün faylı üzərinə yazır, `metadata` yolun metadata-nı oxuyur, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` və `read_dir` eyni adlı kataloq əməliyyatlarına uyğun gəlir, `list_file_li` isə yalnız kataloq altındakı adət faylların adlarını qaytarır.

## Performans qiymətləndirməsinin təfərrüatları

${ ./bench/detail.md }

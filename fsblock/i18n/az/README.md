# hio_fsblock

hio hazır rejimi arxa tərəflərinin ortaq bloklanma fayl motoru, Linux `epoll` və macOS `kqueue` əsasında: tənbəl başlanğıc tək işçi işğən disk hovuzu, işğən-ler arası ləğv-güvəni fayl tutmaqları, eləcə də `FsDriver` və `FsExtDriver`-in ümumi tədbiqi.

Hazır dövrü adi faylları birbaşa idarə edə bilmədiyi üçün, bütün bloklanma ehtimalı olan çağırışlar disk hovuzunun işçi işğəninə yönləndirilir. Motor bir yerdə cəmləşdirildikdə, iki arxa tərəf yalnız hadisə dövrü və hazır cədvəlini saxlayır, artıq ayrayay fayl sisteminin kodu saxlanmır.

## Əsas xüsusiyyətlər

- Gecikdirilmiş başlanışlı disk havuzi: `FsPool` yeganə iş axınını yalnız ilk fayl əməliyyatı zamanı yaradır; təmiz şəbəkə dövrü disk iş axınını və halqa yaddaşını tutmur.
- Boşaltma hörtəsi: `FsPool` `hio_trait::AuxDrain`-i həyata keçirir (`hio_posix::aux` tərəfindən yenidən ixrac olunur), hazırlıq dövrəsi yatmadan əvvəl tamamlanmış elementləri boşaltır.
- Tək keş xəttı halqa yeri: Çip və işçi işğən iki 128 B düzlənmiş tək istehsalçı/tək istehlakçı halqası ilə tapşırıq təqdim edir; `FsOp`, `SubJob` və `DoneJob` hamısı tək keş xəttinə məhdudlaşdırılır.
- Ləğv-güvəni tutmaqlar: `BlockFile` tavsifəni `Rc<OwnedFd>` ilə ortaq şəkildə saxlayır; gələcəkdə atıldıqda getməkdəki əməliyyatlar tavsifəni hələ də sabitləşdirir, yalnız son sahib həqiqi bağlayır.
- Buferlər öz Çipində qalır: Süqulmuş buferlər [hio_slab](https://docs.rs/hio_slab) qorucusu tərəfindən tamamlandıqda və ya ləğv olunduqda yenidən qurulur və azad edilir; tərk olunmuş yük yerinin yanında dayanır və həmişə onu yaradan Çipdə parçalanır.
- Birləşdirilmiş fayl razılaşması: `FsBlockHost` arxa tərəf dövrünü və disk hovuzunu abstraktlaşdırır; `op` modulu ümumi şəkildə open/read/write/sync/alloc/advise/stat, qovluq əməliyyatları, səpəl-məhdud oxuma-yazma, bayt-dəstə qıflları və bağlantı əməliyyatlarını həyata keçirir.
- Əlavə yazma mənası: Əlavə tutmağın səpəl yazmaları `writev`-dən keçir; `O_APPEND` XNU-da `pwritev` səbəbindən atılmır, sürüşmə parametri isə mövcud məzmunu əvəz etmir.
- Platform fərqləri cəmləşdirilmişdir: `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` kimi Linux və Darwin fərqləri `hio_posix`-in `cfg` qollarında saxlanılır; bu paket yalnız proqramlaşdırma və tutmaq ömrünü idarə edir.

## Xüsusiyyət qapıları

| Xüsusiyyət adı     | Əlaqəli açılma | Yeni bacarıqlar                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Standart boş xüsusiyyət | Yox       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Qeyri-Unic məqsədlər heç bir modulu yığmır, crate normallıqla yığılmağa davam edir; bütün workspace dilim yoxlaması üçün asanlaşdırır.

## Fayl yerləşdirməsi

- `src/lib.rs`: modül təşkilatı və platform qapıları.
- `src/pool.rs`: tənbəl başlanğıc disk hovuzu, iki SPSC halqası, təqdimetmə, ləğv, bərpa və işçi işğən.
- `src/file.rs`: ləğv-ler arası ortaq tavsifəni tutan `BlockFile` tutmağı.
- `src/op/`: `FsBlockHost`, `file.rs` / `dir.rs`-də ümumi `FsDriver`/`FsExtDriver` əməliyyatları, eləcə də `macros.rs`-də `impl_fsblock_file!`, `fs_driver_impl!` və `fs_ext_driver_impl!`.

## İstifadə və interfeys

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimal oyanma tutmağı: disk hovuzu əməliyyatı tamalandıqdan sonra məxsus hadisə dövrünü oyaşdırmaq üçün istifadə olunur.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Qurulma zamanı işçi işğən başlatılır; sonrakı fayl əməliyyatları iki SPSC halqasına yönləndirilir.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Disk hovuzu

`FsPool::start` yeganə iş axınını işə salır; `submit` və `submit_batch` `FsFuture` qaytarır, future atılanda əməliyyat ləğv olunur. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` və `worker_qos` iş vəziyyətini açıqlayır, `reclaim_idle` isə boş yuvaları geri alır.

### Fayl tutmaqları

`BlockFile::from_owned_fd` tavsifəni sarıqlayır; `cloned_fd` getməkdəki əməliyyatların hər biri `Rc<OwnedFd>` tutur; `detach_fd` bağlamadan əvvəl tavsifəni ayırır; `belongs_to` tutmağın cari sürücüyə aid olub-olmadığını yoxlayır.

### Sürücü əməliyyatları

`FsBlockHost` arxa cərg dövrəsini və disk havuzunu abstraktlaşdırır; `hio_fsblock::op`-dəki `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` kimi ümumi funksiyalar sorğuları havuza təqdim edir və tam `FsDriver`/`FsExtDriver` həyata keçirməsini qaytarır. `run_fd_blocking` bir kətanı `Rc<OwnedFd>` tutmuş vəziyyətdə işçi işğalına daxil edir, `file_target` isə əvvəlcə sap mülkiyyətini yoxlayır, sonra təsvircini götürür.

`()` və ya `bool` qaytaran əməliyyatlar `run_blocking_unit_with` / `run_blocking_bool_with` vasitəsilə icra olunur (`run_fd_blocking_unit` / `run_fd_blocking_bool` onların deskriptor versiyalarıdır): nəticə tamamlanmış əməliyyatla birlikdə qaytarılır və ayrıca nəticə yuvası ayrılmır.

Parçalama oxu-yazması buferi birbaşa havuzlənmiş seqment cədvəlinə parçalayır; seqment cədvəlinin yerləşdirilməsi nüvənin `iovec` strukturu ilə eynidir, sətir məzmun həcmindən artıq vektorlar üçün də artıq aralıq dilim cədvəli qurulmur.

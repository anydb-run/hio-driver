# hio_bare

hio-nun bare-metal və unikernel backend-i. O, əməliyyat sistemi çağırışlarını plaka səviyyəli kodun təmin etdiyi `BarePlatHook` bloku ilə əvəz edir: monoton saat, `wfi` ilə uzun müddətli yuxu və nüvələrarası kəsilmələr, həmçinin iki blok cihazı və şəbəkə kartı üçün tamamlanma dövrələri. Disklərin siyahıya alınması, qoşulma izləməsi, paylaşılan yaddaş, tapşırıqların təcridi, konsol və siqnallar kimi sahə imkanları qoşulub-çıxarıla bilən sahə qarmaqları vasitəsilə əldə edilir; bütün cihazları eyni interfeysə yerləşdirməyə ehtiyac yoxdur.

Draqver yalnız `core` və `alloc`-dan asılıdır və `target_os = "none"` üzərində birbaşa kompilasiya oluna bilər. Göndərişlər hələ də dairəvi iş parçasının nəzarətində qalır: işləmə zamanı göndəriş növbəsindən təsvirciləri götürür və cihazı proqramlaşdırır, cihaz tamamlandıqda çəngəlinin tamamlanma halqasına `BareDoneItem` yerləşdirir, çəngəl isə yalnız allocsız, bloklu qüfəsiz fasilə tərəfi əməliyyatlarını yerinə yetirir. Sahə çəngəlləri sahibi nüvədə sinxron işləyir, lövhə səviyyəli qüfəni qısa müddətə saxlaya bilər, amma bloklaya və yuxuya getmək olmaz.

## Əsas xüsusiyyətlər

- İki göndəriş halqası və iki tamamlanma halqası: blok cihaz və şəbəkə istəkləri ayrı növbələşdirilir, lövhə səviyyəli kod növbədən təsvirciləri götürür, fasilə tərəfi slot açarı ilə tamamlanmanı qaytarır.
- Tələb üzrə böyüyən slot cədvəli: draqverin başlanması zamanı slotlar əvvəlcədən ehtiyat olunmur, tutum ilk yazı zamanı səhifə üzrə `sq_cap` limitinə qədər böyüyür, slot ünvanı bütün təsvirci həyat dövrü müddətində sabit qalır.
- Nəsil nömrəsi yenidən istifadədən qorunur: slot sərbəst buraxıldıqda nəsil nömrəsi artırılır, tapşırıq ləğv edildikdə gecikmiş tamamlanma nəsil nömrəsinin uyğun olmaması səbəbindən köhnə tamamlanma kimi sayılır, yenidən istifadə olunan slotda təsbit olunmur.
- Sıfır itkili oyandırma: oyandırma kodu ilə tamamlanma sayı bir `AtomicU64` daxilində sıxılır; bir CAS əməliyyatı ilə bildiriş götürülür və nəsillər irəlilədilir. Yuxuya getməzdən əvvəl eyni kritik bölgədə yoxlama aparılır, uzun gözləmələr üçün `wfi` və nüvələrarası kəsilmələrdən istifadə olunur.
- Perpendikulyar xüsusiyyətlər: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` hər biri müstəqildir; hamısı standart olaraq bağlıdır, istənilən kombinasiya `aarch64-unknown-none` və `x86_64-unknown-none` üçün kompilasiya olun bilər.
- Yenilənə bilən sahə qanadları: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` `BareDriver::set_*_hook` vasitəsilə quraşdırılır; qanad çatışmadıqda uyğun imkan `Unsupported` qaytarır, `cap()` də uyğun imkanı bağlayır.
- Mənəvənə münasibət yoxlaması: montaj dinləməsi və siqnal dinləməsi mənəvənləri sahibi kimlik daşıyır, başqa draqverə verildikdə `InvalidInput` qaytarır, qeyri-münasib slotlara təsadüfən təsir etmir.
- Standart kitabxanadan asılılıq yoxdur: sürücünün daxili xətaları əl ilə yazılmış `Display`-i həyata keçirir və `hio_trait::IoError`-ə çevrilir, cihazın ilkin status kodu qorunur; sahə xüccətləri birbaşa `IoResult` qaytarır, ictimai interfeys daxili xəta enumunu kəşf etmir.

## Xüsusiyyət qapıları

| Xüsusiyyət adı | Birlikdə aktivləşdirir | Yeni imkanlar |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Susmaya görə boş | Yoxdur | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` və `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Yoxdur | `ShmDriver`, `BareShmRegion`, `BareShmHook` və düzlənmə sabitləri |
| `proc` | Yoxdur | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` yalnız bərpa oluna bilən slot cədvəlinə ehtiyac duyan dilimlərdə daxil edilir; `shm` və `proc` tamamilə domen qarmaqları tərəfindən həyata keçirilir və bu asılılığı özünə cəlb etmir.

## Fayl quruluşu

| Fayl                     | Məzmun                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Modül exportları və ictimai interfeys.                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` və portativ `BareNullHook`.           |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, deskriptor növbələri və ehtiyaca görə böyüyən slot cədvəli. |
| `src/future.rs`          | Tamamlanmanı gözləyən əməliyyat tapşırığı: vəziyyət, sabit uzunluqlu nəticə, oxuma buferi və yazma buferi.                 |
| `src/error.rs`           | Daxili xəta təsnifatı və tamamlanma vəziyyətinin dekodu.                                         |
| `src/event_queue.rs`     | Montaj, qovluq və konsol üçün ortaq hadisə növbəsi.                                   |
| `src/op.rs`              | Təsvirci əməl kodları, seçim bitləri və tamamlanma bayraqları.                                   |
| `src/fs.rs`              | `FsDriver` həyata keçirməsi və `BareFile`.                                       |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` həyata keçirməsi: toplu qovluq və yığır məlumatları.                           |
| `src/net.rs`             | `NetDriver` həyata keçirməsi, `BareSock`, `BareUnboundSock` və `BareBufPool`.    |
| `src/watch.rs`           | `WatchDriver` həyata keçirməsi, `BareDirWatch` və qovluq hadisə növbəsi.                  |
| `src/mount.rs`           | `MountWatchDriver` həyata keçirməsi, `BareMountWatch` və istilik qoşma hadisə növbəsi.         |
| `src/shm.rs`             | `ShmDriver` həyata keçirməsi və `BareShmRegion`.                                 |
| `src/proc.rs`            | `ProcSpawnDriver` həyata keçirməsi və çıqqıq vəziyyəti sorğusu.                               |
| `src/tty.rs`             | `TtyDriver` həyata keçirməsi, `BareRawGuard` və konsol hadisə növbəsi.                  |
| `src/signal.rs`          | `SignalDriver` həyata keçirməsi, `BareSignal` və fasilə bit xəritəsi çatdırılması.                   |
| `tests/bare_sim.rs`      | Dəqiqləşdirilmiş simulasiya: tamamlanma daxiletməsi, nüvələr arası fasilələr, vaxt limiti və ləğv.                         |
| `tests/bare_ext_sim.rs`  | Sahə çəngəl simulyasiyası: yığır siyahılaması, montaj, ortaq səhifələr, tapşırıqlar, konsol və siqnallar.             |

## İstifadə və interfeys

Lövhə səviyyəli kod əvvəlcə çəngəli həyata keçirir, sonra draqveri dairəvi iş parçasına verir:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Lövhə çəngəli skeleti: hər metod uyğun aparatı oxuyur və idarə edir.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Lövhə sayğacını oxu
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Oyadma nəsil nömrəsini yenidən yoxla, sonra wfi və ya hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Nüvələr arası fasiləni tetiklə
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Gözləyən blok tamamlanmalarını out_li-ya köçür
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Gözləyən şəbəkə tamamlanmalarını out_li-ya köçür
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Dairəvi iş parçası əvvəlcə müvəqqəti təsvirciləri buraxır, onlarla cihazı proqramlaşdırır, sonra tamamlanmanı və ya nüvələr arası oyadmanı gözləyir.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // item_li[..n] ilə blok cihazı proqramlaşdır.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` `Arc<dyn BarePlatHook>` qəbul edir, lövhə səviyyəli kod eyni çəngəlinin fasilə daxiletməsi üçün əlini saxlaya bilər, dairəvi iş parçası isə `Rc<BareDriver>`-i saxlamaya davam edir.

### Draqver

- `new` / `new_on`: `DriverCfg` əsasında draqver və oyadma əlini yaradır, mənfi prosessor standart olaraq sıfırdır.
- `with_shared_hook`: Ortak çəngəllə draqver yaradır, lövhə tərəfinin fasilə giriş nöqtəsini saxlaması üçün rahatlıq təmin edir.
- `now_ns`: Lövhə monoton saatını oxuyur, eyni zamanda `Clock`-u ödəyir.
- `flush_submit`: Müvəqqəti təsvirciləri götürülə bilən göndəriş növbəsinə köçürür; `submit_all` falsifdirsə, hər dəfə maksimum 32 ədəd köçürür.
- `drain_blk_submit_li` / `drain_net_submit_li`: Cihaz kateqoriyasına görə təsvirciləri çıxarır, yazılmış ədədi qaytarır.
- `submit_wait`: əvvəlcə ərizə təqdim edilir, sonra iki tamamlanma dövrəsi boşaldılır; tamamlanma olmadıqda vaxt aşımına görə `wfi`-yə keçilir, nüvələrarası kəsilmə ilə oyandırıldıqda isə sıfır qaytarılır.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: uçuşdakı slotların, köhnəlmiş tamamlanmaların, ləğvdən sonra tamamlanma tərəfindən azad edilən yetimlərin, müvəqqəti saxlanılan deskriptorların və alınmağı gözləyən deskriptorların sayğacları.
- `local_wake`: Bu dairəyə aid `BareWake` qaytarır.
- `BareQueue` blok cihazı və şəbəkə təqdimat növbələrini fərqləndirir; `slot_leak_cnt` sürücü məhv edilərkən hələ də qaytarılmamış slotları bildirir, lövhə səviyyəsində testlərin sızmanı yoxlaması üçün nəzərdə tutulub.

### Platforma və topologiya

- `BarePlatform<H>` `Platform` həyata keçirir: `probe_topo` tək nüvəli `BareTopo` qaytarır, `new_driver` `H::default()` ilə çəngəl qurur; işləmə zamanı parametrlər tələb edən lövhələr birbaşa `BareDriver::new_on` istifadə edir.
- `BareTopo::new` (və `Default`) tək nüvəli homogen performans topologiyası qurur, `with_cpu_li` lövhənin öz prosessor cədvəlini qəbul edir; `pin_current` cari nüvəni qeyd edir, `pin_verify` qeydi yoxlayır.
- `BareWake` `RemoteWake`-i həyata keçirir: `wake` oyandırma kodunu artırır və nüvələrarası kəsilməni tetikləyir; `wake_from_core` isə mənbə nüvəsinin mülkiyyətçi nüvə olduğu halda yalnız emal gözlənilən bayrağı qoyur, kəsilmə tetikləmir.

### Fayl sistemi

`fs` aktiv olduqda `FsDriver` həyata keçirilir, əl tipi `BareFile`-dir, `Cap::direct_io` doğrudur.

- Açalma, oxuma, yazma, sinxronlaşdırma, uzunluq tənzimləmə, öncədən ayırma, giriş məsləhəti və bağlama hamısı blok göndəriş növbəsindən keçir, buferlər və yollar tamamlanmadan əvvəl tapşırığın əlindədir.
- `file_stat` və `fs_stat` cihazın qaytarıb yazdığı `FileStat`-ı slot nəticə buferindən kopyalayır; nəticə buferi sabit 128 baytdır.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` və `fs_sync_dir` yalnız vəziyyəti qaytarır.
- `fs_read_dir` `Unsupported` qaytarır: qovluq qeydləri dəyişən uzunluqlu fayl adları daşıyır, sabit uzunluqlu təsvirci ABI bunu ifadə edə bilmir, lövhənin öz qeyd formatı lazımdır.

### Şəbəkə

`net` aktiv olduqda `NetDriver` həyata keçirilir.

- `sock_open` cütləşmiş soket nömrəsini bölüşdürür və şəbəkə göndəriş növbəsinə idarə təsvircisini çatdırır, seçim bitləri `op` modulunda göstərilir; `sock_adopt` əl bağlanmamış əli dairəyə aid `BareSock`-a çevirir.
- `buf_pool_new` `BareBufPool` qaytarır, parça sayını və parça başına bayt sayını qeydə alır; parça sayı və ya parça başına bayt sayı sıfırdırsa rədd edilir. `ManagedBuf` `Vec<u8>`-dir.
- `sock_close` şəbəkə tamamlanma halqasından keçir, tamamlanıb əl qaytarılır.

### Dinləmə

`watch` aktiv olduqda `WatchDriver` həyata keçirilir.

- `dir_watch_open` yolu və filtr bitlərini saxlayır, boş filtr rədd edir; lövhə dairəvi iş parçasında qovluq dəyişikliklərini alandan sonra `inject_dir_event` çağırır, draqver hadisələri qeydə alır və uyğun tapşırığı oyadır.
- Dinləmə əli məhv olanda öz hadisələrini və gözləyənlerini silir, açıq `dir_watch_close` edilməsinə baxmayaraq qalıq qalmır.
- `dir_watch_next` bu dinləmənin bütün hadisələrini tək çağırışla götürür; eyni dinləmə bir neçə tapşırıq tərəfindən eyni anda gözlənə bilər, hər gözləmə müstəqil qeydiyyatdan keçir, ləğv yalnız özünü silir və qalıq hadisə saxlanmır.
- `dir_watch_close` idempotentdir, bağlandıqdan sonra hadisələr atılır, sonrakı gözləmələr `Closed` qaytarır.
- `proc_wait_exit` və `raw_fd_wait` şəbəkə tamamlanma dövrəsindən istifadə edir və müvafiq olaraq çıxış vəziyyəti ilə hazır olma bayrağını dekodlayır; ilkin təsvirçi üçün izləmə desriptoru `BareRawHandle`-dir. Alt proses çıxdıqda plaka şəbəkə dövrəsinə `PROC_WAIT` tamamlanmasını göndərir, sinxron sorğu budağı yoxdur.

### Sahə çəngəlləri

Bütün domen qarmaqları `&'static dyn` formasında sürücü daxilində saxlanılır və `set_*_hook` ilə qoşulur. Qoşulmamış qarmaqlar uyğun çağırışın `Unsupported` qaytarmasına səbəb olur, `IoDriver::cap()` uyğun biti təmizləyir; `CAP` sabiti hələ də kompilyasiya vaxtı xüsusiyyətlərini əks etdirir. `BareNullHook` platforma qarmaqlarının tamamilə boş tətbiqidir və testlərlə hələ aparatla birləşdirilməmiş lövhə səviyyəsində işə salma üçün istifadə olunur.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` və `volume_info` `FsBulkDirDriver`-i dəstəkləyir; `mount_list` montaj dinləməsi üçün ilkin surət təmin edir. Qovluq qeydləri lövhə səviyyəli oxunmamış yığır təbəqəsindən birbaşa hasil olunur, blok təsvircisindən keçmir.
- `MountWatchDriver` (`watch`): `mount_watch_open` ilk açılışda hook vasitəsilə snapshot toxumaq; lövhə `inject_mount_event` ilə hot-plug hadisəsini bildirir, sürücü snapshot-ı yeniləyir və bütün gözləyən tapşırıqları oyandırır, eyni dinləmə bir neçə eyni anda gözləməni dəstəkləyir. Tək dinləmənin yığılan hadisələri 8-dən çox olduqda, onlar tək `Overflow`-a yığılır, çağırışçı `mount_list`-i yenidən oxumalıdır. Handle sahib ID-si daşıyır, başqa sürücüyə ötürüldükdə `InvalidInput` qaytarılır.
- `BareShmHook` (`shm`): `shm_alloc` ehtiyat fiziki səhifə hovuzundan birbaşa xəritələnmiş baza ünvanını və fiziki tutacağı qaytarır; sürücü düzlənməni və uzunluğu yoxlayır, `BareShmRegion` məhv edilərkən `shm_free` vasitəsilə kvotanı qaytarır. Susmaya görə düzlənmə 4 KiB-dir (`BARE_SHM_ALIGN`), `shm_create_aligned` 16 KiB-ə qədər dəstəkləyir (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` `shm_adopt` vasitəsilə artıq köçürülmüş sahəni öz üzərinə götürür, susmaya görə `Unsupported` qaytarır.
- `BareProcHook` (`proc`): `spawn` pid və standart axın boru xətti desriptorunu qaytarır, `signal` isə `ProcSignal` göndərir. Alt proses çıxdıqda plaka şəbəkə dövrəsinə `PROC_WAIT` tamamlanmasını göndərir, `proc_wait_exit` isə `ProcExitStatus`-u dekodlayır.
- `BareConsoleHook` (`tty`): `info` `TtyInfo` qaytarır, `set_raw` keçiddən əvvəlki ilkin vəziyyəti qaytarır; `BareRawGuard` dağılmaqda həmin vəziyyəti dəqi bərpa edir, təhlükəsiz şəkildə iç-içə yığışdırıla bilər. Lövhə `inject_tty_event` ilə düymə basışını, abort düyməsini və ya pəncərə ölçüsünün dəyişməsini bildirir, `tty_next_event` bütün gözləyən tapşırıqları oyandırır, eyni konsol bir neçə eyni anda gözləməni dəstəkləyir; tək hadisə limiti `BARE_TTY_EVENT_MAX`-dır, hadisə tipləri `BareTtyEvent` / `BareTtyEventKind`-dir.
- `BareSignalHook` (`signal`): kəsilmə proseduru yalnız atomik bit xəritəsində bit qoyur, `take_pending` isə dövrə nüvəsində bütün gözlənilənləri boşaldır. Sürücü hər bir siqnalı onu soruşan izləməyə kilidləyir və tapşırığı oyadır; təkrarlanan siqnallar birləşdirilir. `inject_signal` dövrə axını tərəfindən birbaşa siqnal göndərmək üçün istifadə olunur. İzləmə desriptoru da mülkiyyətçiliyi yoxlayır, xarici desriptorlar `InvalidInput` qaytarır.

## Təsvirci ABI

`BareSubmitItem` `#[repr(C)]` 12 sahəli təsvircidir (`_pad` açıq doldurma sahəsi daxil), `slot_key` sıfır olduqda yalnız idarə edir, tamamlanma qaytarılmır. `op` modulu sabit əməl kodlarını göstərir:

- Fayl əməlləri 1-dən 16-yə qədər, şəbəkə əməlləri 32 və 33, dinləmə əməlləri 48 və 49.
- `flag` açalma seçimlərini, sinxronlaşdırma səviyyəsini, giriş məsləhətini və ya hazırlıq istiqamətini daşıyır; `handle` fayl, soket, dinləmə və ya proses əlidir; `off` və `arg0`, `arg1` ofsetlərə və əlavə skalyarlara sahibdir; `addr` və `len` girişi təsvir edir, `out_addr` və `out_len` sabit uzunluqlu çıxışı təsvir edir.

`BareDoneItem` `#[repr(C)]` 16 baytlı qeyddir: `slot_key` slotu qaytarır, `res` bayt sayı, əl və ya mənfi vəziyyətdir, `flag` hazırlıq və ya çıqqıq bayrağıdır. Mənfi vəziyyət `IoError`-ə əks olunur, ilkin kod saxlanılır.

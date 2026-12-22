# hio_linux_sys

hio işləmə vaxtı üçün Linux-ə xasus sistem primitivləri təməli, `io_uring` tamamlanma tipi və `epoll` hazırlıq tipi arx planları tərəfindən ortaq istifadə olunur: topologiya axtarışı, monoton saat, kernel TLS, kataloqun toplu skanlanması, proses törəməsi, anonim ortaq yaddaş, siqnal mexanizmi, həmçinin `inotify` və `pidfd`-ə əsaslanan fayl və proses monitorinqi.

İki Linux arx planının tamamlanma mexanizmi fərqlidir, lakin alt təhər sistem çağırışları demək olar ki, eynidir. Bu primitivlər bir yerdə mərkəmləşdirilir; arx plan yalnız hadisə dövrü və müqavilə bağlamasını saxlayır, kernel fərqləri `cfg` və xüsusiyyət qaplaması ilə ifadə olunur.

## Əsas xüsusiyyətlər

- Topologiya bir dəfədə oxunur: `probe_cpu_li` yalnız kernelin qeyd etdiyi əlaqə maskasını və sysfs xüsusiyyətlərini oxuyur, konteyner cpuset və `taskset` məhdudiyyətləri təbii şəkildə tətbiq olunur; böyük-kiçik nüvələr, NUMA düyünləri və SMT eyni nüvə qrupları birlikdə təhlil edilir, `LinuxTopo` və `LinuxClock` birbaşa `Topology` və `Clock`-u həyata keçirir.
- Nüvəyə bağlama və saatın ayrılığı: `pin_current` əlaqə maskasını və yaddaş siyasətini qurur, `confine_current` axını CPU qrupuna məhdudlaşdırır və proqramlaşdırma elastikliyini saxlayır, `pin_verify` cari axının yalnız hədəf CPU-ya bağlandığını yoxlayır, `mono_now_ns` `CLOCK_MONOTONIC` nanosaniyələrini oxuyur.
- Kernel TLS-in kernel ABI-yə olduğu kimi xəritələndirilir: `TlsCryptoInfo` və üç növ qeyd açarı strukturu `linux/tls.h`-dəki kimi bayt-bayt yerləşdirilir, ölçülər, hizalanmalar və ofsetlər kompilyasiya zamanı yoxlanılan iddialarla təsdiqlənir, açar baytları destruktorda `volatile` yazma ilə sıfırlanır. `probe_kernel_tls` axtarış nəticəsini proses daxilində bir dəfə keşləyir; `install_ktls_stream` axın tipli olmayan desriptorları rədd etdikdən sonra işi `install_ktls_key`-ə ötürür, uğurlu halda mümkün qədər `TLS_TX_ZEROCOPY` (kernel tərəfindən `TLS_TX_ZEROCOPY_RO`, 5.19+) və `TLS_RX_EXPECT_NO_PAD` (6.0+) xüsusiyyətlərini aktivləşdirir; köhnə kernel-lərdə bu xüsusiyyətlərin dəstəklənməməsi quraşdırmaya təsir etmir.
- Proses səviyyəli siqnal mexanizmi: `sigaction` prosessoru yalnız qüfləsüz nəsil sayğacını artırır və qeydə alınan oyanma deskriptoruna yazır; `LinuxSignalState` nəsilə görə çatdırılmanı gözləmə bitinə qırır, `0 -> 1` quraşdırma və `1 -> 0` bərpası bir proses müharicəsini ortaq paylaşırlar.
- Bir keçidli kataloq skanlaması: `read_dir_bulk` bir kataloq desriptoru üzərində `getdents64`-ü dövri şəkildə çağırır, hər bir qeydin meta məlumatlarını eyni desriptor üzərində `statx` ilə tamamlayır, köhnə kernel-lərdə isə `fstatat`-a keçir; partiyalı buferlər iplik-özünlə əlaqəli olaraq təkrar istifadə olunur, yalnız ilk ayrılan zaman sıfırlanır. `volume_info` məlumatları `statfs` və `FS_IOC_GETFLAGS` vasitəsilə boşluq və böyük/kiçik hərflərin birləşdirilməsi barədə məlumat əldə etmək üçün istifadə olunur.
- Yarışmasız proses törəməsi: yol axtarışı, mühit birləşdirməsi, parametrlərin kodlanması, irs düşən deskriptorların yoxlanışı və standart axın qoşulması `fork`-dan əvvəl tamamlanır; uşaq proses yalnız asinxron siqnal təhlükəsiz sistem çağırışlarından keçir, `execve` uğursuzluğu close-on-exec xəta borusu ilə geri ötürülür və uşaq proses yığılır.
- Möhürlənmiş anonim ortaq yaddaş: `shm_create` `memfd_create` ilə ayrılır və `F_SEAL_SHRINK` ilə möhürlənir, `/dev/shm` ad konfliktindən və çöküntü qalıqlarından yayınır; `shm_from_raw` mülkiyyəti ələ almaqdan əvvəl deskriptorun etibarliliyini yoxlayır.
- Yeganə deskriptor monitorinqi: `LinuxDirWatch` yalnız bir qeyd-siz `inotify` deskriptoru və bir nüvə watch identifikatoru saxlayır; hadisə adları ilkin baytlar üzrə təhlil edilir; `open_pidfd` və `reap_pidfd` alt prosesin bitməsini `pidfd` vasitəsilə gözləyir, köhnə nüvələrdə isə `waitpid`-ə keçid edilir. Eyni tutma üzərindəki bir neçə gözləmənin hər biri ayrıca qeydiyyata alınır, ləğv yalnız həmin dəfəki qeydiyyatı ləğv edir; sorğu liderliyinin ötürülməsi tamamlanmamış qeydiyyat tokeninə əsasən növbəti sağ qalan gözləməçiyə ötürülür.

## Xüsusiyyət qaplaması

| Xüsusiyyət adı | Birgə açılır     | Yeni qabiliyyət                                                                                |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Varsayılan boş xüsusiyyət | Yoxdur              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) və `topo` modulu (topologiya, nüvə bağlama, `parse_cpu_list`, monoton saat) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                 |
| `ktls`    | Yoxdur               | `ktls` modulu: `SOL_TLS`, `TCP_ULP`, `TLS_*` sabitləri, qeyd açarı strukturları, `probe_kernel_tls`, `install_ktls_stream` və `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
`shm`     | `hio_posix/shm`  | `LinuxShm`、`shm_create`、`unsafe shm_from_raw`                                                 |
`signal`  | `hio_posix/signal`、`hio_slab`、`parking_lot` | `LinuxSignal`、`LinuxSignalState` və yenidən ixrac olunan `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Linux olmayan hədəflər üçün heç bir modul kompilyasiya edilmir, lakin crate yenə də normal qurulur; bu, bütün iş sahəsinin dilimlərinin yoxlanmasını asanlaşdırır.

## Fayl düzülüşü

- `src/lib.rs`: modul təşkili və xüsusiyyət qaplaması.
- `src/topo.rs`: afinlik maskası, sysfs-dəki böyük və kiçik nüvələrin və NUMA-nın təhlili, nüvəyə bağlama, bir keçiddə sıfır ayırma aparan `parse_cpu_list`, cari CPU, `LinuxTopo`, `LinuxClock` və `mono_now_ns`.
- `src/eventfd.rs`: İki Linux arx planının ortaq istifadə etdiyi oyanma sayğacının yaradılması və boşaldılması.
- `src/volume.rs`: həcm bloku həndəsəsi və böyük-kiçik hərif qatlanması axtarışı, toplu kataloq skanlaması və montaj snapşotu üçün ortaq.
- `src/ktls.rs`: nüvə TLS sabitləri, qeyd açarı strukturu, `probe_kernel_tls`, `install_ktls_stream` və `install_ktls_key` (`ktls` xüsusiyyəti).
- `src/signal.rs`: `sigaction` prosessoru, oyanma deskriptoru yuvaları, proses səviyyəli reyestr və siqnal əməliyyatları (`signal` xüsusiyyəti).
- `src/fs_bulk.rs`: `getdents64` toplu skanlaması və `statx` meta məlumatı (`fs` xüsusiyyəti).
- `src/proc.rs`: yarışmasız `fork`/`execve` törəməsi, deskriptor ağ siyahısı və siqnal çatdırılması (`proc` xüsusiyyəti).
- `src/shm.rs`: `memfd` möhürlənmiş ortaq yaddaşın ayrılması, idxalı və xəritələnməsi (`shm` xüsusiyyəti).
- `src/watch.rs`: `inotify` kataloq izləməsi, `pidfd` proses çıxışının gözlənilməsi və xam deskriptor sorğu maskası (`watch` xüsusiyyəti); `drive_dir_watch`, `wait_proc_exit` və `wait_raw_fd` iki Linux backend-inin yalnız qalan gözləmə axını fərqlərini birləşdirir.
- `src/mount.rs`: `/proc/self/mountinfo` an görüntüsü, sıralanmış fərqlər və `LinuxMountWatch` quraşdırma izləməsi (`watch` xüsusiyyəti).

## İstifadə və interfeys

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Yalnız kernelin əlaqə maskasının icazə verdiyi loqik nüvələri qaytarır, konteyner cpuset və taskset təbii şəkildə tətbiq olunur.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Cari axını bağlayır və geri oxuma yoxlaması aparır.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monoton nanosaniyəli saat, başlanğıc nöqtəsi ixtiyari, yalnız eyni saatın oxunuşları ilə müqayisə oluna bilər.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologiya və saat

`probe_cpu_li` icazə verilən loqik nüvələri qaytarır; `LinuxTopo` və `LinuxClock` müvafiq olaraq `Topology` və `Clock`-u həyata keçirir. `pin_current` axını bağlayır, `confine_current` axını nüvə qrupuna məhdudlaşdırır və proqramlaşdırma elastikliyini saxlayır, `pin_verify` geri oxuma yoxlaması aparır.

### Kernel TLS

`TlsCryptoInfo` və qəbul/ötürmə qeyd açarları `linux/tls.h` düzülüşünə uyğun yerləşdirilir; `probe_kernel_tls` bir dəfə aparılan aşkarlama nəticəsini keşdə saxlayır, `install_ktls_stream` əvvəlcə axın descriptörünü yoxlayır, sonra isə `install_ktls_key` soketdə açarı quraşdırır.

### Kataloq və proses monitorinqi

`LinuxDirWatch::open` `inotify` monitorinqini yaradır, `drain_event_li` hadisələri ilkin baytlar üzrə təhlil edir; `open_pidfd` və `reap_pidfd` alt prosesin bitməsini gözləyir, köhnə nüvələrdə isə `waitpid`-ə keçid edilir. Ortaq deskriptoru sorğu ilə izləyən tutma bağlandıqda oyanma siqnalı alır və bağlanma vəziyyətini qaytarır; nüvə monitorinqinin ləğvi istənilən oyanma geri çağırışından əvvəl baş verir, geri çağırışda eyni yol üzrə monitorinqin yenidən açılması etibarlılığını qoruyur.

### Ortaq yaddaş

`shm_create` `memfd_create` ilə ayrılır və `F_SEAL_SHRINK` ilə möhürlənir, `shm_from_raw` deskriptoru ələ almaqdan əvvəl etibarliliyini yoxlayır.

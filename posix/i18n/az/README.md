# hio_posix

hio runtime-ın POSIX ümumi təməli, Linux və macOS backendlərinin ortaq adi Unix qabiliyyətlərini əhatə edir: sistem çağırışlarının təkrarlanması, socket ünvanları və parametrləri, Unix domeni socketləri, fayl sistemi çağırışları və siqnal xəritəməsi. Linux-a xas topologiya kəşfiyyatı, siqnal mühərriki, partlayış kataloq skanlaması, proses yaradılması və fayl monitorinqi [hio_linux_sys](https://docs.rs/hio_linux_sys) tərəfindən təmin edilir; ortaq yaddaş xəritələməsi və alt proses mühit kodlaşdırmasının portativ hissəsi burada saxlanılır; bloklama fayl hovuzu və ümumi fayl müqaviləsi [hio_fsblock](https://docs.rs/hio_fsblock) tərəfindən təmin edilir.

İki sistem backendinin hazırlıq dövrü fərqlidir, lakin əsas sistem çağırışları demək olar ki, eynidir. Bu kodları bir yerdə saxlamaqla backendlər yalnız öz tamamlanma mexanizmlərini saxlayırlar, kernel uyğunluq fərqləri `cfg` şaxələri ilə mərkəzləşdirilmiş şəkildə ifadə olunur.

## Əsas xüsusiyyətlər

- Bir dəfə kodlanmış socket ünvanı: `SockAddrBuf` həm Linux-un sabit uzunluq ünvanlarını, həm də Darwin-in `sin_len` önbəndini dəstəkləyir; bind, connect, accept və ad sorğuları ortaq istifadə olunur.
- Təkrarlanan Unix domen soket nüsxələrini aradan qaldırın: `SockAddrUn`, `bind_fd`, `reclaim_stale` fayl yollarını, Linux abstrakt adlandırma məkanını və qalıq soketlərin aşkarlanmasını vahid şəkildə idarə edir.
- Bərkidilmiş siqnal xəritəməsi: POSIX siqnal nömrələri ilə `SignalKind` arasında çevirmə yalnız bir yerdə saxlanılır. Linux-un `sigaction` prosessoru, oyanma deskriptor slotları və proses səviyyəli qeydiyyat hio_linux_sys-da daşınır; macOS `kqueue` öz quraşdırma və ötürmə mexanizmlərini saxlayır.
- Portativ ortaq yaddaş: `PosixShm` `MAP_SHARED` xəritələməsi, dəstək obyektinin uzunluq yoxlaması, deskriptor qeydiyyatı və sərbəst buraxılmasını bərkidilmiş şəkildə işləyir; yaradma üsulu hələ də hər backend tərəfindən təmin edilir.
- Alt proses təməli: `encode_env_pair` / `build_envp` fork və ya `posix_spawn`-dan əvvəl mühit kodlaşdırmasını tamamlayır, `proc_kill` standart siqnalları bərkidilmiş şəkildə göndərir.
- Zəif qarmaqların qeydiyyatı: `AuxList` zəif qarmaqları saxlamaq üçün [hio_slab](https://docs.rs/hio_slab) kitabxanasının `WeakHookList` strukturundan istifadə edir; hər dövrdə sağ qalan qarmaqları `Rc`-yə yüksəldərək çağırıcıya təhvil verir; geri çağırma icazə müddəti bitdikdən sonra işləyir, daxilolma imkanlı dövrədir və ölmüş qarmaqlar eyni boşaltma zamanı kəsilir.

## Xüsusiyyət qapıları

- Default olaraq boş xüsusiyyətlər: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, tam ədəd soket seçimləri, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext`-in canlılıq, linger, yayım, TTL, multicast, `sock_fionread`, toplu ötürmə limiti və köməkçi məlumat funksiyaları
- `tcp` (`net` modulunu da aktivləşdirir): `connect_in_progress` / `take_sock_error` (`uds` ilə ortaq)
- `udp` (`net` modulunu da aktivləşdirir): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux-da ayrıca `UdpAux`, `set_gro` və `GSO_OFF` / `GSO_STUCK` vəziyyətləri var
- `uds` (`net` modulunu da aktivləşdirir): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `uds_pass`-in `CmsgPassBuf` strukturu (`MAX_PASS_FD` limiti `hio_trait` müqaviləsində müəyyən edilir) və `SCM_RIGHTS` idarəetmə mesajlarının kodlaşdırılması, dekodlaşdırılması və yoxlama köməyi; `extract_pass_fd_into` çağırıcının təsvirçilər siyahısına birbaşa əlavə olunur və müvəqqəti `Vec` tələb etmir
- `fs`: POSIX açma/sinxronlaşdırma/önşəkiləndirmə/tövsiyə/aranlıq kilidi/link köməyi
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Unix-dan başqa hədəflərdə heç bir modul tərcümə olunmur, crate normal şəkildə quraşdırıla bilər, bu da bütün workspace üçün dilim yoxlaması əlverişli edir.

## Fayl düzilişi

- `src/lib.rs`: modul quruluşu və xüsusiyyət qapıları.
- `src/err.rs`: xəta tutma, siqnal kəsilməsi təkrarlanması və keçid argumenti quruluşu.
- `src/aux.rs`: köməkçi tamamlanma hook qeydiyyatı `AuxList` (əsası `hio_slab::WeakHookList`) və oyanma siyahısının geri qaytarılması.
- `src/guard.rs`: xam deskriptor köməkçiləri `check_raw_fd` və `set_cloexec`.
- `src/net.rs`: soket ünvanları, ad axtarışı, tam ədəd seçimləri, konfiqurasiyanın tətbiqi və ötürmə-qəbul ölçülərinin pillələndirilməsi.
- `src/net_ext.rs`: canlılıq, linger, yayım, TTL, multicast, `sock_fionread`, toplu ötürmə limiti və köməkçi məlumatların dekodlaşdırılması.
- `src/udp.rs`: Linux datagram soketlərinin GSO/GRO aşkarlama vəziyyəti olan `UdpAux` və `set_gro`.
- `src/uds.rs`: Unix domeni socket ünvanları, açma, bağlama və qalıq fayl geri qaytarılması.
- `src/uds_pass.rs`: `SCM_RIGHTS` vasitəsilə təsvirçilərin ötürülməsi, `CmsgPassBuf` idarəetmə buferi, yoxlama və idarəetmə mesajlarının kodlaşdırılması, dekodlaşdırılması köməyi.
- `src/fs.rs`: POSIX fayl və kataloq sistem çağırışları köməkçiləri.
- `src/signal.rs`: POSIX siqnal nömrələri və siqnal növü xəritəməsi, bütün backendlər və hio_linux_sys üçün ortaq istifadə.
- `src/shm.rs`: `MAP_SHARED` xəritələməsi və ortaq yaddaş deskriptorlarının qeydiyyatı.
- `src/proc.rs`: alt proses mühit kodlaşdırması və siqnal göndərməsi.
- `src/tty.rs`: terminal məlumatlarının sorğulanması və ilkin rejim qoruyucusu.

## İstifadə və interfeys

Aşağıdakı nümunə üçün `net` xüsusiyyəti aktiv olmalıdır:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4 və IPv6 ünvanlarını bir dəfə kodla, bind, connect, accept eyni buferi ortaq istifadə edir.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Sistem çağırışları siqnal ilə kəsildikdə təkrarla, digər xətlər olduğu kimi qaytarılır.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Bağlanmış deskriptorları rədd et, -1-in kernelə ötürülməsinə mane ol.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socket ünvanları

`SockAddrBuf` həm Linux-un sabit uzunluqlu ünvanlarını, həm də Darwin-in `sin_len` prefiksini eyni anda saxlaya bilir; `from_addr`, `as_ptr`, `addr_len` və `to_addr` bind, connect, accept və ad axtarışını əhatə edir. Ünvan yaddaşı ehtiyaca görə ilkinləşdirilir: `from_addr` yalnız fəal variantı yazır, `to_addr` isə uzunluğa uyğun olaraq yalnız yazılmış prefiksi oxuyur; göndərmə yolu artıq yaddaşın son hissəsini təmizləmir.

### Soket optimallaşdırması

`net` modulu ünvan kodlaşdırma və tam ədəd seçimləri üçün əsas funksiyaları təmin edir; `net_ext` bunların üzərində canlılıq, linger, yayım, TTL, IPv4 multicast, `sock_fionread` və `sock_peer` funksiyalarını həyata keçirir. `apply_sock_cfg` `SockCfg` konfiqurasiyasını təsvirçiyə tətbiq edir, `connect_in_progress` və `take_sock_error` asinxron bağlantı qurulmasını idarə edir; `udp` aktivləşdirildikdə `set_sock_tos` / `set_sock_ttl` də əlavə olunur və ünvan ailəsinə uyğun olaraq IPv4 və ya IPv6 sahələrinə yazılır.

### Datagramların yükü azaltması

`UdpAux` hər bir Linux datagram soketi üçün `UDP_SEGMENT` aşkarlama vəziyyətini keşdə saxlayır: `GSO_OFF` nüvənin bunu rədd etdiyini və ya söndürüldüyünü, `GSO_STUCK` isə neytral sıfırlamanın uğursuz olduğunu və nüvənin bundan sonra aşkarlanan seqment uzunluğuna görə parçalama apardığını bildirir; hər iki vəziyyət deaktiv sayılır və `gso_max_seg` müvafiq olaraq 1 və `GSO_PROBE_SEG` qaytarır. `set_gro` qəbul tərəfində birləşdirməni açır və ya bağlayır; nüvə bu seçimi dəstəkləmədikdə əvvəlki davranış qorunur.

### Sistem çağırışlarının təkrarlanması

`retry_eintr` `EINTR` qaytarıldığında closure-u yenidən işlədir, `retry_eintr_size` `isize` qaytaran sistem çağırışlarını işləyir; digər xətlər dərhal `IoError` kimi qaytarılır, `interrupted` və `would_block` təkrarlama ilə hazırlığı fərqləndirmək üçün istifadə olunur.

### Deskriptor köməkçiləri

`check_raw_fd` kernelə ötürülməzdən əvvəl bağlanmış deskriptorları rədd edir, `set_cloexec` deskriptoru bağlananda sərbəst buraxma kimi işarə edir.

### Təsvirçilərin ötürülməsi

`uds_pass` modulu `SCM_RIGHTS` vasitəsilə təsvirçilərin ötürülməsini qablaşdırır: `CmsgPassBuf` söz səviyyəsində hizalanmış idarəetmə buferi təmin edir və bir mesaj müqavilədəki `MAX_PASS_FD` sayından çox təsvirçi daşıya bilmir. `validate_send_pass` və `validate_recv_pass` sistem çağırışına keçməzdən əvvəl yükün uzunluğunu, tutucu siyahısını və qəbul tutumunu yoxlayır; `fill_pass_cmsg` `SCM_RIGHTS` mesajını `CmsgPassBuf`-a yazarkən ikinci sərhəd yoxlaması aparmır; `extract_pass_fd_li` təsvirçiləri çıxarır və Linux-dan kənar platformalarda `FD_CLOEXEC` bayrağını qoyur. `MSG_CTRUNC` kəsilməsi və ya asinxron ləğv (`close_pass_fd_li`) baş verdikdə, artıq quraşdırılmış təsvirçilər O(1) yaddaşla və heç bir yığın ayırma olmadan bağlanır.

### Zəif hook qeydiyyatı

`AuxList` `Weak<dyn AuxDrain>` vasitəsilə boşaltma qoşmalarını qeydiyyata alır, `register` əlavə edir, `take_live` canlı qoşmaları yüksəldir, `give_back` geri qaytarır, `reclaim_idle` tutuma görə ölmüş elementləri kəsir, `has_idle_capacity` hadisələr dövrünün boşaltma ehtiyacını müəyyənləşdirməsi üçün xidmət edir, `wake_li` isə borclanma başa çatdıqdan sonra geri çağırmanı icra edir.

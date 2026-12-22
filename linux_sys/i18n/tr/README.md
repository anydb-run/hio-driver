# hio_linux_sys

hio çalışma zamanının Linux'a özgü sistem primitif tabanı; `io_uring` tamamlama tabanlı ve `epoll` hazırlık tabanlı arka uçlarca ortak olarak paylaşılan: topoloji keşfi, monoton saat, çekirdek TLS, dizin toplu taraması, süreç türetme, anonim paylaşımlı bellek, sinyal motoru, ayrıca `inotify` ve `pidfd` temelli dosya ve süreç dinleyicisi.

İki Linux arka ucunun tamamlama mekanizması farklıdır, ancak alttaki sistem çağrıları neredeyse aynıdır. Bu primitifleri tek bir noktada toplatarak arka uçlar yalnızca olay döngüsü ve sözleşme bağlamını korur; çekirdek farklılıklar `cfg` ve özellik kapıları ile ifade edilir.

## Temel Özellikler

- Topoloji tek seferde okunur: `probe_cpu_li` yalnızca çekirdeğin bildirdiği yakınlık maskesi ve sysfs özelliklerini okur, konteyner cpuset ve `taskset` kısıtlamaları doğal olarak geçerlidir; büyük/küçük çekirdekler, NUMA düğümleri ve SMT aynı çekirdek grupları birlikte ayrıştırılır, `LinuxTopo` ve `LinuxClock` doğrudan `Topology` ve `Clock` uygulamalarını gerçekleştirir.
- Çekirdek bağlama ve saat ayrılır: `pin_current` yakınlık maskesi ve bellek stratejisini ayarlar, `confine_current` iş parçacığını bir CPU grubunda sınırlar ve zamanlayış esnekliğini korur, `pin_verify` mevcut iş parçacığının yalnızca hedef CPU'ya bağlı olduğunu doğrular, `mono_now_ns` `CLOCK_MONOTONIC` nanosaniyelerini okur.
- Çekirdek TLS, çekirdek ABI'sini birebir eşler: `TlsCryptoInfo` ve üç kayıt anahtarı yapısı `linux/tls.h`'a göre bayt bayt yerleştirilir; boyut, hizalama ve ofsetler derleme zamanı kesme ile doğrulanır. Anahtar baytları, imha sırasında `volatile` yazma ile sıfırlanır. `probe_kernel_tls`, algılama sonucunu işlem içinde bir kez önbelleğe alır; `install_ktls_stream`, akışlı olmayan tanımlayıcıları reddettikten sonra `install_ktls_key`'e devreder. Başarı durumunda mümkünse `TLS_TX_ZEROCOPY` (çekirdek `TLS_TX_ZEROCOPY_RO`, 5.19+) ve `TLS_RX_EXPECT_NO_PAD` (6.0+) etkinleştirilir; eski çekirdeklerde bu seçenekler reddedilse bile kurulum etkilenmez.
- Süreç düzeyi sinyal motoru: `sigaction` işlemcisi yalnızca kilitli olmayan nesil sayacıyı artırır ve kayıtlı uyandırma betiğini yazar; `LinuxSignalState`, nesle göre teslimatı bekleyen birite kilitleyerek, `0 -> 1` kurulumu ve `1 -> 0` geri dönüşü bir süreç işlemini paylaşır.
- Tek geçişli dizin taraması: `read_dir_bulk`, bir dizin tanımlayıcısı üzerinde `getdents64` döngüsü çalıştırır. Her girdi için aynı tanımlayıcı üzerinden `statx` ile meta veriler tamamlanır; eski çekirdeklerde `fstatat`'a geri dönülür. Toplu tamponlar, iş parçacığı yerel olarak yeniden kullanılır ve yalnızca ilk tahsis sırasında sıfırlanır. `volume_info`, `statfs` ve `FS_IOC_GETFLAGS` ile alan ve büyük/küçük harf eşleşmesini belirler.
- Yarışsız süreç türetme: yol arama, ortam birleştirme, parametre kodlama, devralma betiği doğrulama ve standart akış bağlantıları tümü `fork` öncesinde tamamlanır; alt süreç yalnızca asenkron sinyal güvenli sistem çağrılarını kullanır, `execve` başarısız olursa close-on-exec hata borusu üzerinden geri iletilir ve alt süreç geri toplanır.
- Mühürlenmiş anonim paylaşımlı bellek: `shm_create`, `memfd_create` ile ayırır ve `F_SEAL_SHRINK` ile mühürler, `/dev/shm` isim çakışması ve çökme artıklarını önler; `shm_from_raw`, mülkiyeti devralmadan önce betik geçerliliğini dener.
- Tek tanımlayıcılı dinleme: `LinuxDirWatch` yalnızca tek bir bloklamayan `inotify` tanımlayıcısı ve bir çekirdek watch belirteci tutar; olay adları ham bayt olarak ayrıştırılır; `open_pidfd` ve `reap_pidfd`, alt süreçlerin çıkışını `pidfd` ile bekler, eski çekirdeklerde `waitpid`'e geri döner. Aynı tutamak üzerindeki birden çok bekleme ayrı ayrı kaydedilir; iptal yalnızca bu kaydı geri alır; yoklama liderliği devri tamamlanmadıysa, kayıt belirtecine göre sıradaki canlı bekleyiciye devredilir.

## Özellik Kapıları

| Özellik Adı | Bağlantılı Açılan | Yeni Yetenek                                                                                  |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Varsayılan boş özellik | Yok              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) ve `topo` modülü (topoloji, çekirdek bağlama, `parse_cpu_list`, monoton saat) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Yok               | `ktls` modülü: `SOL_TLS`, `TCP_ULP`, `TLS_*` sabitleri, kayıt anahtarı yapıları, `probe_kernel_tls`, `install_ktls_stream` ve `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` ve yeniden dışa aktarılan `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Linux olmayan hedefler için hiçbir modül derlenmez; crate yine de normal şekilde oluşturulabilir, böylece tüm çalışma alanı dilimlerinin kontrol edilmesi kolaylaşır.

## Dosya Düzeni

- `src/lib.rs`: Modül organizasyonu ve özellik kapıları.
- `src/topo.rs`: Yakınlık maskeleri, sysfs üzerinden büyük/küçük çekirdek ve NUMA ayrıştırma, çekirdek bağlama, tek geçişli sıfır tahsisli `parse_cpu_list`, mevcut CPU, `LinuxTopo`, `LinuxClock` ve `mono_now_ns`.
- `src/eventfd.rs`: İki Linux arka ucunun ortak olarak kullandığı uyandırma sayaç oluşturma ve boşaltma.
- `src/volume.rs`: Birim blok geometrisi ve büyük/küçük harf katlama keşfi; toplu dizin taraması ve bağlama görüntüsü ile ortak kullanım.
- `src/ktls.rs`: Çekirdek TLS sabitleri, kayıt anahtarı yapıları, `probe_kernel_tls`, `install_ktls_stream` ve `install_ktls_key` (`ktls` özelliği).
- `src/signal.rs`: `sigaction` işlemcisi, uyandırma betiği yuvası, süreç düzeyi kayıt tablosu ve sinyal tutamacı (`signal` özelliği).
- `src/fs_bulk.rs`: `getdents64` toplu taraması ve `statx` meta verisi (`fs` özelliği).
- `src/proc.rs`: Yarışsız `fork`/`execve` türetme, betik beyaz listesi ve sinyal teslimi (`proc` özelliği).
- `src/shm.rs`: `memfd` mühürlü paylaşımlı belleğin ayrılması, ithalatı ve eşlemesi (`shm` özelliği).
- `src/watch.rs`: `inotify` dizin izleme, `pidfd` süreç çıkışı bekleme ve ham tanımlayıcı yoklama maskesi (`watch` özelliği); `drive_dir_watch`, `wait_proc_exit` ve `wait_raw_fd`, iki Linux arka ucu arasında kalan bekleme akışı farklılıklarını bir araya toplar.
- `src/mount.rs`: `/proc/self/mountinfo` anlık görüntüsü, sıralı fark alma ve `LinuxMountWatch` ile bağlama dinlemesi (`watch` özelliği).

## Kullanım ve Arayüz

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Sadece çekirdek yakınlık maskesinin izin verdiği mantıksal çekirdekleri döndürür, konteyner cpuset ve taskset doğal olarak geçerlidir.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Mevcut iş parçacığını bağlar ve geri okuyarak doğrular.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monoton nanosaniye saati, orijini keyfidir, yalnızca aynı saatin okumalarıyla karşılaştırılabilir.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topoloji ve Saat

`probe_cpu_li` izin verilen mantıksal çekirdekleri döndürür; `LinuxTopo` ve `LinuxClock` sırasıyla `Topology` ve `Clock` uygulamalarını gerçekleştirir. `pin_current` iş parçacığını bağlar, `confine_current` iş parçacığını bir çekirdek grubunda sınırlar ve zamanlayış esnekliğini korur, `pin_verify` geri okuyarak doğrular.

### Çekirdek TLS

`TlsCryptoInfo` ile gönderme ve alma kayıt anahtarları `linux/tls.h`'a göre yerleştirilir. `probe_kernel_tls` algılama sonucunu bir kez önbelleğe alır; `install_ktls_stream` önce akışlı tanımlayıcıyı doğrular, ardından `install_ktls_key` aracılığıyla anahtarı soket üzerine kurar.

### Dizin ve Süreç Dinleyicisi

`LinuxDirWatch::open`, `inotify` dinlemesini oluşturur; `drain_event_li` olayları ham bayt olarak ayrıştırır; `open_pidfd` ve `reap_pidfd`, alt süreçlerin çıkışını bekler, eski çekirdeklerde `waitpid`'e geri döner. Paylaşılan tanımlayıcıyı yoklayan tutamak kapatıldığında uyandırma alır ve kapatma durumunu döndürür; çekirdek dinlemesinin kaydı herhangi bir uyandırma geri çağrısından önce yapılır, geri çağrıda aynı yolun dinlemesinin yeniden açılması geçerliliğini korur.

### Paylaşımlı Bellek

`shm_create`, `memfd_create` ile ayırır ve `F_SEAL_SHRINK` ile mühürler, `shm_from_raw` betiği devralmadan önce geçerliliğini doğrular.

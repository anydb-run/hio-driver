# hio_posix

hio çalışma zamanının POSIX ortak tabanı, Linux ve macOS geri uçlarında paylaşılan standart Unix yetkinliklerini toplar: sistem çağrısı yeniden denemesi, soket adresleri ve seçenekleri, Unix domain soketleri, dosya sistemi çağrıları ve sinyal eşlemesi. Linux'a özgü topoloji keşfi, sinyal motoru, toplu dizin tarama, süreç türetme ve dosya dinleme [hio_linux_sys](https://docs.rs/hio_linux_sys) tarafından sağlanır; ortak bellek eşlemesi ve alt süreç ortam kodlamasının taşınabilir kısmı burada bırakılır; bloklayan dosya havuzu ve genel dosya sözleşmesi [hio_fsblock](https://docs.rs/hio_fsblock) tarafından sağlanır.

İki sistem geri ucunun hazırlık döngüsü farklıdır, ancak alt katman sistem çağrıları neredeyse aynıdır. Bu kodları tek bir yerde toplayarak geri uçların yalnızca kendi tamamlama mekanizmalarını korumasını sağlanır; çekirdek uyum farkları `cfg` dallarında merkezi olarak ifade edilir.

## Temel Özellikler

- Soket adresini tek seferde kodlama: `SockAddrBuf`, hem Linux'un sabit uzunluklu adreslerini hem de Darwin'in `sin_len` önekini destekler; bind, connect, accept ve ad sorgusu ortak kullanır.
- Tekrarlanan Unix alan soket kopyalarını ortadan kaldırma: `SockAddrUn`, `bind_fd` ve `reclaim_stale` dosya yollarını, Linux soyut ad alanını ve kalıntı soket tespitini birleşik olarak yönetir.
- Sinyal eşlemesinin birleştirilmesi: POSIX sinyal numaraları ile `SignalKind` dönüşümü yalnızca tek bir yerde sürdürülür. Linux'un `sigaction` işleyicileri, uyarım descriptörü yuvaları ve süreç düzeyi kayıt defteri hio_linux_sys tarafından taşınır; macOS `kqueue` kendi kurulum ve aktarım mekanizmasını korur.
- Taşınabilir ortak bellek: `PosixShm`, `MAP_SHARED` eşlemesini, yedek nesne uzunluk doğrulamasını, descriptör devralma ve serbest bırakmayı birleştirir; oluşturma yöntemi hâlâ her geri uç tarafından sağlanır.
- Alt süreç temeli: `encode_env_pair` / `build_envp`, fork veya `posix_spawn` öncesinde ortam kodlamasını tamamlar; `proc_kill` standart sinyal gönderimini birleştirir.
- Zayıf kanca kayıt defteri: `AuxList`, zayıf kancaları depolamak için [hio_slab](https://docs.rs/hio_slab) kütüphanesinin `WeakHookList` yapısını kullanır; her turda hayatta kalan kancalar `Rc` referansına yükseltilerek çağırıcıya verilir. Geri çağırmalar, ömür borçlanması sona erdikten sonra çalışır ve yeniden girilebilir döngülerde bulunur; ölü kancalar ise aynı boşaltma işlemiyle birlikte temizlenir.

## Özellik Kapıları

- Varsayılan boş özellikler: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, tamsayı soket seçenekleri, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext` ise canlılık, linger, yayın, TTL, çoklu yayın, `sock_fionread`, toplu işlem üst sınırı ve yardımcı veri desteği sağlar.
- `tcp` (`net` modülünü de etkinleştirir): `connect_in_progress` / `take_sock_error` (`uds` ile ortak kullanılır)
- `udp` (`net` modülünü de etkinleştirir): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux ayrıca `UdpAux`, `set_gro` ile `GSO_OFF` / `GSO_STUCK` durumlarını sunar.
- `uds` (`net` modülünü de etkinleştirir): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `uds_pass` modülündeki `CmsgPassBuf` (`MAX_PASS_FD` sınırı `hio_trait` sözleşmesinde tanımlanmıştır) ile `SCM_RIGHTS` kontrol mesajlarının kodlama/çözme ve doğrulama desteği; `extract_pass_fd_into` çağırıcının dosya tanımlayıcı listesine doğrudan ekleme yapar, geçici bir `Vec` gerektirmez.
- `fs`: POSIX açma/senkronizasyon/ön tahsis/öneri/aralık kilidi/bağlantı desteği.
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Unix dışı hedeflerde hiçbir modül derlenmez; crate yine de başarıyla oluşturulur, böylece tüm çalışma alanı dilim kontrolü kolaylaşır.

## Dosya Düzeni

- `src/lib.rs`: Modül organizasyonu ve özellik kapıları.
- `src/err.rs`: Hata yakalama, sinyal kesintisi yeniden denemesi ve geçersiz parametre inşası.
- `src/aux.rs`: Yardımcı tamamlama kanca kayıt defteri `AuxList` (alt katman `hio_slab::WeakHookList`) ve uyarım listesinin geri kazanımı.
- `src/guard.rs`: Ham descriptör yardımcıları `check_raw_fd` ve `set_cloexec`.
- `src/net.rs`: Soket adresi, ad sorgulama, tamsayı seçenekleri, yapılandırma uygulaması ile gönderme/okuma boyut sınıflandırması.
- `src/net_ext.rs`: Canlılık, linger, yayın, TTL, çoklu yayın, `sock_fionread`, toplu işlem üst sınırı ve yardımcı veri çözme.
- `src/udp.rs`: Linux veri paketleri için GSO/GRO tespit durumu `UdpAux` ve `set_gro`.
- `src/uds.rs`: Unix domain soket adresi, açma, bağlama ve kalan dosya geri kazanımı.
- `src/uds_pass.rs`: `SCM_RIGHTS` dosya tanımlayıcı aktarımı, `CmsgPassBuf` kontrol arabelleği, doğrulama ve kontrol mesajı kodlama/çözme desteği.
- `src/fs.rs`: POSIX dosya ve dizin sistem çağrısı yardımcıları.
- `src/signal.rs`: POSIX sinyal numarası ve sinyal türü eşlemesi; her geri uç ve hio_linux_sys tarafından ortak kullanılır.
- `src/shm.rs`: `MAP_SHARED` eşlemesi ve ortak bellek descriptörü devralma.
- `src/proc.rs`: Alt süreç ortam kodlaması ve sinyal gönderimi.
- `src/tty.rs`: Terminal bilgisi sorgulama ve ham mod koruyucusu.

## Kullanım ve Arayüz

Aşağıdaki örnek `net` özelliğinin etkinleştirilmesini gerektirir:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4 ve IPv6 adreslerini tek seferde kodlar; bind, connect, accept aynı tamponu paylaşır.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Sistem çağrması sinyal tarafından kesintiye uğrarsa yeniden dener; diğer hataları olduğu gibi döndürür.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Kapatılmış descriptörleri reddeder, -1 değerini çekirdeğe iletmez.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Soket Adresi

`SockAddrBuf`, Linux'un sabit uzunluklu adreslerini ve Darwin'in `sin_len` önekini aynı anda barındırır; `from_addr`, `as_ptr`, `addr_len` ve `to_addr` bind, connect, accept ve ad sorgulama işlemlerini kapsar. Ad depolama isteğe göre başlatılır: `from_addr` yalnızca aktif varyantları yazar, `to_addr` ise uzunluğa göre yalnızca yazılmış öneki okur; gönderme yolunda artık depolamanın son kısmı temizlenmez.

### Soket ayarları

`net` modülü, adres kodlama ve tamsayı seçenekleri için temel işlevleri sağlar; `net_ext` bu temel üzerinde canlılık, linger, yayın, TTL, IPv4 çoklu yayın, `sock_fionread` ve `sock_peer` işlevlerini uygular. `apply_sock_cfg`, `SockCfg` yapılandırmasını dosya tanımlayıcısına uygular; `connect_in_progress` ve `take_sock_error` asenkron bağlantı kurma işlemlerini yönetir. `udp` etkinleştirildiğinde ayrıca `set_sock_tos` / `set_sock_ttl` işlevleri, adres ailesine göre IPv4 veya IPv6 alanlarını yazar.

### Veri paketi boşaltma

`UdpAux`, her Linux veri paketi soketinin `UDP_SEGMENT` tespit durumunu önbelleğe alır: `GSO_OFF`, çekirdeğin reddettiği veya özelliğin kapalı olduğu anlamına gelir; `GSO_STUCK` ise nötr sıfırlamanın başarısız olduğu ve çekirdeğin bundan sonra tespit edilen segment uzunluğuna göre parçalama yapacağı anlamına gelir. Her iki durum da devre dışı kabul edilir ve `gso_max_seg` sırasıyla 1 ile `GSO_PROBE_SEG` değerini döndürür. `set_gro`, alım tarafındaki birleştirmeyi açar veya kapatır; çekirdek bu seçeneği desteklemiyorsa mevcut davranış korunur.

### Sistem Çağrısı Yeniden Denemesi

`retry_eintr`, `EINTR` döndüğünde kapanı yeniden çalıştırır; `retry_eintr_size`, `isize` döndüren sistem çağrılarını işler; diğer hatalar derhal `IoError` olarak döndürülür; `interrupted` ve `would_block` yeniden deneme ile hazırlığı ayırt etmek için kullanılır.

### Descriptör Yardımcıları

`check_raw_fd`, çekirdeğe iletmeden önce kapatılmış descriptörleri reddeder; `set_cloexec`, descriptörü kapatınca serbest bırakılacak şekilde işaretler.

### Dosya tanımlayıcı aktarımı

`uds_pass` modülü, `SCM_RIGHTS` dosya tanımlayıcı aktarımını kapsar: `CmsgPassBuf`, kelime hizalamalı bir kontrol arabelleği sağlar ve tek bir mesajda sözleşmede belirtilen `MAX_PASS_FD` kadar dosya tanımlayıcısı taşınabilir. `validate_send_pass` ve `validate_recv_pass`, sistem çağrılarına geçmeden önce yük uzunluğunu, tanımlayıcı listesini ve alım kapasitesini doğrular; `fill_pass_cmsg`, `SCM_RIGHTS` mesajını `CmsgPassBuf` içine yazar ve ikinci bir sınır kontrolü yapmaz. `extract_pass_fd_li` tanımlayıcıları çıkarır ve Linux dışı platformlarda `FD_CLOEXEC` bayrağını ayarlar; `MSG_CTRUNC` kesilmesi veya asenkron iptal (`close_pass_fd_li`) durumunda, kurulan tanımlayıcılar O(1) alanda ve sıfır yığın tahsisiyle kapatılır.

### Zayıf Kanca Kayıt Defteri

`AuxList`, boşaltma kancalarını kaydetmek için `Weak<dyn AuxDrain>` kullanır; `register` ile ekler, `take_live` ile aktif kancaları yükseltir, `give_back` ile geri verir, `reclaim_idle` ile kapasiteye göre ölü öğeleri kısaltır, `has_idle_capacity` ile olay döngüsünün boşaltma gerekip gerekmediğini belirlemesini sağlar ve `wake_li` ile ödünç alma sona erdiğinde geri çağırmayı çalıştırır.

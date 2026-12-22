# hio_reactor

hio üçün hərəkətə hazırlıq arxa ucları tərəfindən paylaşılan soket mühərriki; Linux `epoll` və macOS `kqueue` əsasında qurulub: tək nüvəli hazırlıq yaddaşı, nəsillər üzrə hazırlıq cədvəli, axın / datagramma / Unix domeninin bütün əməliyyatları, eləcə də idarə olunan bufer hovuzlarının qaytarılma qarmaqları.

İki arxa ucların hazırlıq gözləməsi, `EAGAIN` yenidən cəhdi, toplu metadata dekodlaması və bufer icarə məntiqi tamamilə eynidir; fərq yalnız qeydiyyat çağırışlarında və az sayda strategiya sabitlərinə düşür. Mühərrik bir yerdə cəmləndikdən sonra arxa uclar yalnız hadisə dövrünü, açıq handle növlərini və platforma sistem çağırışlarını saxlayır.

## Əsas xüsusiyyətlər

- Tək nüvəli hazırlıq yaddaşı: hər soket öz yaddaşında hazırlıq bayrağını və oyanıtma vasitəsini saxlayır; isti yol birbaşa handle oxuyur, nə sürücüdən faydalanır, nə də cədvələ müraciət edir; dövr yalnız zəif yuvaları saxlayaraq nüvə hadisələrini yenidən handle-ə çevirir.
- Parçalı nəsillər üzrə hazırlıq cədvəli: yuvalar `READY_PER_SEG` ölçüsü ilə parçalara bölünür, nəsillər artaraq və sıfıra qayıdaraq dəyişir; bu, köhnə hadisələrin yenidən istifadə olunan yuvalara düşməsinin qarşısını alır. Son hissədəki boş parçalar geri qaytarma turunda kəsilir, orta hissədəki boş parçalar yerində yenidən istifadə olunur, fəal dövr isə geri qaytarma zamanlayıcısı tərəfindən oyadılmır.
- Statik monostatlama girişi: `ReactorHost` yalnız qeydiyyatı, yazma hazırlığına qarşı müdafiəni, geri qaytarma qarmaqlarını və platforma strategiyasını təsvir edir; `Sock<H>`, `SockReadyTable` kimi ortaq növlər kompilyasiya zamanı hər arxa uclar üçün monostatlama olunur, dinamik paylanma yoxdur.
- Birləşdirilmiş protokol reallaşdırması: axın, datagramma, Unix domeni, genişləndirilmiş seçimlər və `SCM_RIGHTS` desriptor ötürülməsi üçün yalnız bir kod yazılır; arxa uclar yalnız `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!` və `net_driver_impl!` makrolarına istinad edir, müqavilə ötürülməsi kompilyasiya zamanı yaradılır.
- Platforma fərqlərinin cəmlənməsi: Linux-un tələb üzrə yazma hazırlığı, `MSG_NOSIGNAL` və `MSG_CMSG_CLOEXEC` xüsusiyyətləri, eləcə də Darwin-in daimi fəaliyyət göstərən iki filtri, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` xüsusiyyətləri `ReactorHost` sabitləri və `UdpBatchHost` / `StreamVecHost` / `SendFileHost` qarmaqlarına çevrilir; `SendFileHost` yalnız bir dəfəlik limiti və bir nüvə çağırışını elan edir.
- İdarə olunan buferlər öz nüvələrində qalır: bufer hovuzu yalnız zəif geri qaytarma qarmaqlarını (`hio_slab::WeakHookList`) qeydə alır; faktiki bloklar hələ də hovuzun mülkiyyətində qalır və onları yaradan nüvədə geri qaytarılır, boş bağlantılar oxu buferi tutmur.
- Bağlı datagrammalar: `udp_send_connected` / `try_send_connected` məqsəd ünvanını atlayaraq birbaşa `send` istifadə edir və beləliklə bağlı soketlərdə `EISCONN` xətasının qarşısını alır.
- Qarşı tərəf yaddaşı: qəbul və `udp_connect` bağlı datagramma soketlərinin qarşı tərəfini qeydə alır; göndərmə zamanı məqsəd ünvanını yoxlamaq üçün ondan istifadə olunur və hər çağırışda `getpeername` işlədilmir. Bağlantı uğursuz olduqda nüvədən yenidən oxunur, yaddaş yalnız real vəziyyəti əks etdirir.
- Datagramma optimallaşdırmasının mərkəzləşdirilməsi: `SockReady` Linux `UdpAux`-un GSO yoxlama vəziyyətini saxlayır; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` və `dont_frag_ok` `hio_posix::udp` və `hio_posix::net`-ə ötürülür, iki arxa uclar eyni soket üçün eyni nəticəni əldə edir.
- Spekulativ oxu sürətli yolu: idarə olunan paketlər nüvə yaddaşında oxu hazırlığı hələ də etibarlı olduqda əvvəlcə oxu cəhd edilir, sonra dayanılır; tam pəncərəni dolduran məlumatlar növbəti nüvə hadisəsini gözləməyə ehtiyac duymur; rədd edilmiş maraq dəyişiklikləri isə yenə də əvvəlcə xəta kimi bildirilir.

## Xüsusiyyətlərin idarə edilməsi

- Varsayılan olaraq boş: `ReactorInner` (şəbəkə hissəsi daxil edilmədikdə boş vəziyyətdədir)
- `net` (`hio_posix/net`, `hio_buf`, `hio_slab`, `libc` modulalarını da aktivləşdirir): `ReactorHost`, `Sock`, `UnboundSock`, hazırlıq cədvəli, axınla al-ver və genişləndirilmiş seçimlər
- `tcp` (`net`, `hio_posix/tcp`, `hio_posix/fs` modulalarını da aktivləşdirir): TCP bağlama / dinləmə / bağlantı, idarə olunan qəbul, dağıdılmış al-ver, `StreamVecHost` və fayl göndərmə skeleti `send_file_range`
- `udp` (`net`, `hio_posix/udp` modulalarını da aktivləşdirir): datagramma al-veri, toplu pəncərə, ECN, GSO (Linux üçün; macOS-da ekvivalent boş əməliyyat), `UdpBatchHost`
- `uds` (`net`, `hio_posix/uds` modulalarını da aktivləşdirir): Unix domeni bağlama / bağlantı / dinləmə və `SCM_RIGHTS` desriptor ötürülməsi

Unix olmayan hədəflər üçün heç bir modul kompilyasiya edilmir; crate yenə də normal qurulur, bu da bütün iş sahəsinin dilimləyərək yoxlanmasına imkan verir.

## Fayl quruluşu

- `src/lib.rs`: modul təşkilatı və platforma idarəetməsi.
- `src/host.rs`: `ReactorHost` müqaviləsi və `ReactorInner` üçün ortaq vəziyyət.
- `src/ready.rs`: `SockReady` yaddaşı (Linux GSO yoxlama vəziyyəti və datagramma qarşı tərəf yaddaşı daxil), `ReadyEvent` dekodlaması və `SockReadyTable` nəsillər cədvəli.
- `src/net.rs`: `Sock`, `UnboundSock`, soketlərin açılması / qəbul edilməsi / bağlanması, hazırlıq gözləməsi, idarə olunan bufer hovuzu və qarşı tərəf yaddaşına giriş.
- `src/op.rs`: bütün soket əməliyyatları üçün ortaq hazırlıq yenidən cəhd dövrü (hazırlıq bayrağı → sistem çağırışı → `EINTR` yenidən cəhd / `EAGAIN` dayanma).
- `src/send_file.rs`: `SendFileHost` qarmaqları və `send_file_range`; fayl aralıqlarının yoxlanılması, yazıla bilən bitin geri çəkilməsi, qısa ötürülmələrin toplanması, fayl sonunun müəyyənləşdirilməsi və xəta təsnifatı bu yerdə cəmlənir.
- `src/tcp.rs`: axın əməliyyatları və `StreamVecHost` dağıdılmış göndərmə qarmaqları.
- `src/udp.rs`: datagramma toplu cədvəli, ECN dekodlaması, GSO pəncərəsi, bağlı göndərmə və `UdpBatchHost` qarmaqları.
- `src/uds.rs`: Unix domeni axın əməliyyatları.
- `src/net_ext.rs`: genişləndirilmiş soket seçimləri, istehlak edilməyən nəzarət oxumaları və dağıdılmış datagrammalar.
- `src/uds_pass.rs`: `SCM_RIGHTS` desriptor ötürülməsi.
- `tests/unit/ready.rs`: hazırlıq yaddaşı və nəsillər üzrə yuva cədvəlinin vahid testləri; `tests/ready.rs`, `tests/udp.rs` və `tests/tcp_vec.rs` açıq yolları əhatə edir.

## İstifadə və interfeyslər

Aşağıdakı nümunələr üçün `net` xüsusiyyəti aktivləşdirilməlidir:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Hələl dövrə aid olmayan soketi açıb, xətlər arası hədəf çəhdə köçürdüb qəbul etmək olar.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Soket billəsi

`UnboundSock` qeydə alınmamış descriptoru ifadə edir, xətlər arası köçürülə bilər; `sock_adopt` hədəf çəhdə qəbul edir, `sock_from_std_tcp` və `sock_from_std_udp` standart kitabxana billəsini ələ keçirir. `Sock<H>` yalnız bir çəhdə aiddir, `ready` daxili hazır kəşfini qaytarır, `belongs_to` mənsubiyyəti yoxlayır.

### Hazır cədvəli

`SockReadyTable` parçalana bilən yuvalar və kodlarla billələri saxlayır, `ReadyKey` nüvə hadisə açarını kodlaşdırır; `SockReady` oxuma/yazma hazırlığını, EOF və səhv bitlərini kəşfdə saxlayır, isti yol billəni birbaşa oxuyur, sürücüdən istifadə etmir.

### Fayl göndərmə

`tcp` xüsusiyyəti aktivləşdirilməlidir. `send_file_range` fayl intervalını axın soketininə ötürür, hər blok üçün bir nüvə çağırışı, yük istifadəçi fəzasından keçmir:

- Billə mənsubiyyəti və bağlanma yoxlaması hər hansı gözləmədən əvvəl aparılır: billə bu dövrə aid deyilsə və ya descripturun bağlanması hallarında birbaşa xəta verilir.
- Yalnız axın soketləri qəbul edilir, datagram billəsi `InvalidInput` qaytarır.
- Sıfır uzunluq kəsimdən əvvəl `Ok(0)` qaytarılır: `sendfile` sıfır uzunluğu faylın sonuna göndərmə kimi şərh edir, bu nüvəyə ötürülə bilməz, ona görə də offset həddi aşmış olsa belə uzunluq sıfırdırsa xəta verilmir.
- Uzunluq nüvənin işarəli offset üçün qalan təmsil oluna bilən intervalla kəsilir, offset bu diapazondan kənarda olarsa xəta verilir, kəsildikdən sonra sıfır olduqda eyni `Ok(0)` qaytarılır.
- Hər turda əvvəl kəşfdəki yazıla bilən bit yoxlanılır, hazır deyilsə yazma hazırlığına gözlənilir, yanlış oyanış mütləq uğursuzluqda nəticələnən nüvə çağırışına səbəb olmaz.
- Hər blok `off + göndərilmiş`-dən başlayır, uzunluq `SendFileHost::TRANSFER_MAX`-dan üstün olmur; hər tur gözləməsindən sonra hədəf descripturu yenidən təhrir edilir, bağlanmış billə köhnə descripturu nüvəyə ötürməz.
- Əvvəl bu addımda irəliləmə miqdarı topladılır, sonra fayl sonu yoxlanılır: çağırış uğurlu olsa da irəliləmə olmadıqda, göndərilmiş miqadara əsasən tamamlanır.
- `EINTR` birbaşa təkrar olunur, `WouldBlock` yazıla bilən biti təmizləyib növbəti tura qədər dayanır, qalan xətalar yuxarı atılır.
- Backend yalnız `SendFileHost::TRANSFER_MAX` və `send_file_step` təqdim edir: birincisi tək blok yuxarı həddi, ikincisi nüvə çağırış nəticəsini və irəlilətdiyi bayt sayını qaytarır, siqnal kəsintisi də olduğu kimi yuxarı ötürülür, sinifləndirmə birlikdə skelet tərəfindən həyata keçirilir.

### Backend inteqrasiyası

`ReactorHost` yalnız qeydiyyatı, yazma hazırlığının təchizatını, toplama qanadını və platforma siyasətini təsvir edir; `ReactorInner` ortaq vəziyyəti və zəif toplama qanadını saxlayır. Hər backend `ReactorHost`-u tətbiq etdikdə axın, datagram və Unix domen əməliyyatları bu crate tərəfindən monomorfizasiya edilərək yaradılır.

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` `*Driver` üçün ötürmə tətbiqi yaradır, backend yalnız açıq billələri, platforma sistem çağırışlarını və azsayda qanadları saxlayır; qəbul zamanı descripturun tənzimlənməsi `ReactorHost::tune_adopted` üzərinə düşür, susayda heç bir dəyişiklik edilmir. Unix domen və fayl sisteminin müqaviləsi `uds_driver_impl!` və `hio_fsblock::fs_driver_impl!` tərəfindən yaradılır.

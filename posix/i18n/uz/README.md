# hio_posix

hio runtime POSIX umumiy asosi — Linux va macOS orqa qismlari o'rtasidagi umumiy Unix qobiliyatlarni o'z ichiga oladi: tizim chaqiriqlarini takrorlash, soket manzillari va parametrlari, Unix domen soketlari, fayl tizimi chaqiriqlari va signal xaritalash. Linux'ga xos topologiya aniqlash, signal dvigateli, jihatlangan katalog skanerlash, jarayon hosil qilish va fayl kuzatish [hio_linux_sys](https://docs.rs/hio_linux_sys) tomonidan ta'minlanadi; umumlashtirilgan xotira xaritasi va bola jarayon muhit kodlashining ko'chiriladigan qismi shu yerda qoladi; bloklanadigan fayl puuli va umumiy fayl shartnomasi [hio_fsblock](https://docs.rs/hio_fsblock) tomonidan ta'minlanadi.

Ikki tizim orqa qismining tayyorlik sikllari turlicha bo'lsa-da, pastki tizim chaqiriqlari deyarli bir xil. Ushbu kodlar bitta joyda jamlanadi; har bir orqa qism faqat o'z tugash mexanizmini saqlab qoladi, yadro moslashidagi farqlar esa `cfg` tarmoqlari orqali markazlashtirib ifodalangan.

## Asosiy xususiyatlar

- Soket manzilini bitta marta kodlash: `SockAddrBuf` Linuxning o'lchami berilgan manzillari hamda Darvin `sin_len` old qismini bir vaqtda qo'llab-quvvatlaydi; bind, connect, accept va nom so'rovlari uchta ham bir xil bug'ishdan foydalanadi.
- Unix domenli soketlarning takroriy nusxalarini yo'qotish: `SockAddrUn`, `bind_fd` va `reclaim_stale` fayl yo'llari, Linux abstrakt nomlash makoni hamda qoldiq soketlarni aniqlashni yagona usulda qayta ishlaydi.
- Bir xil signal xaritalash: POSIX signal raqamlari va `SignalKind` o'rtasidagi konversiya faqat bitta nusxada saqlanadi. Linux `sigaction` ishlovchi, uyg'otish deskriptor joyi va jarayon darajadagi ro'yxatdan o'tish hio_linux_sys da; macOS `kqueue` o'z o'rnatish va uzatish mexanizmini saqlab qoladi.
- Ko'chiriladigan umumlashgan xotira: `PosixShm` `MAP_SHARED` xaritasi, zaxira obyekt uzunligini tekshirish, deskriptorlarni qabul qilish va chiqarishni bitta joyda amalga oshiradi; yaratish usuli har bir orqa qism tomonidan ta'minlanadi.
- Bola jarayon asosi: `encode_env_pair` / `build_envp` fork yoki `posix_spawn` dan oldin muhit kodlashni yakunlaydi; `proc_kill` standart signal yetkazishni bitta joyda amalga oshiradi.
- Kuchsiz hooklar reyestri: `AuxList` [hio_slab](https://docs.rs/hio_slab) kutubxonasining `WeakHookList` xususiyatidan foydalanib kuchsiz hooklarni saqlaydi; har bir davrda tirik hooklar `Rc` ga yangilanib chaqiruvchiga topshiriladi. Qayta chaqiruvlar qarz olish muddati tugagach bajariladi, siklga qayta kirish mumkin; o'lgan hooklar esa bir vaqtning o'zida to'liqlash paytida olib tashlanadi.

## Xususiyatlar boshqaruvi

- Standart bo'sh xususiyatlar: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, butun sonli soket parametrlari, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext` esa saqlab turish, linger, broadkast, TTL, multicast, `sock_fionread`, yirik paket chegarasi va yordamchi ma'lumotlar funksiyalari.
- `tcp` (`net` modulini ham yoqadi): `connect_in_progress` / `take_sock_error` (`uds` bilan umumiy)
- `udp` (`net` modulini ham yoqadi): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux'da bundan tashqari `UdpAux`, `set_gro` hamda `GSO_OFF` / `GSO_STUCK` holatlari mavjud.
- `uds` (`net` modulini ham yoqadi): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `uds_pass` tarkibidagi `CmsgPassBuf` (`MAX_PASS_FD` chegarasi `hio_trait` shartnomasida belgilangan) hamda `SCM_RIGHTS` boshqaruv xabarlarini kodlash-dekodlash va tekshirish yordamchilari; `extract_pass_fd_into` chaqiruvchining deskriptorlar ro'yxatiga bevosita qo'shadi va vaqtinchalik `Vec` talab qilmaydi.
- `fs`: POSIX ochish/sinxronlashtirish/oldindan ajratish/tavsiya berish/diapazonli qulflar/havolalar yordamchilari
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

No' Unix maqsadlar uchun hech qanday modul kompilyatsiya qilinmaydi; crate normal qurilishni davom ettiradi, butun ish maydoni uchun qirqish tekshiruvi osonlashadi.

## Fayllar joylashuvi

- `src/lib.rs`: Modul tashkili va xususiyatlar boshqaruvi.
- `src/err.rs`: Xatolik qabuli, signal uzilishini takrorlash va noto'g'ri argumentlarni tuzish.
- `src/aux.rs`: Yordamchi tugash huk ro'yxati `AuxList` (pastki qatlam `hio_slab::WeakHookList`) va uyg'otish ro'yxatini to'plash.
- `src/guard.rs`: Xom deskriptor yordamchi `check_raw_fd` va `set_cloexec`.
- `src/net.rs`: soket manzili, nomni qidirish, butun sonli parametrlar, sozlamalarni qo'llash hamda uzatish va qabul hajmlarini toifalarga ajratish.
- `src/net_ext.rs`: saqlab turish, linger, broadkast, TTL, multicast, `sock_fionread`, yirik paket chegarasi va yordamchi ma'lumotlarni dekodlash.
- `src/udp.rs`: Linux datagrammali soketlar uchun GSO/GRO aniqlash holatini saqlaydigan `UdpAux` va `set_gro`.
- `src/uds.rs`: Unix domen soket manzillari, ochish, bog'lash va qoldiq fayllarni to'plash.
- `src/uds_pass.rs`: `SCM_RIGHTS` orqali deskriptorlarni uzatish, `CmsgPassBuf` boshqaruv buferi, tekshiruv hamda boshqaruv xabarlarini kodlash-dekodlash yordamchilari.
- `src/fs.rs`: POSIX fayl va katalog tizim chaqiriqlari yordamchi.
- `src/signal.rs`: POSIX signal raqamlari va signal turlarini xaritalash; har bir orqa qism va hio_linux_sys uchun umumiy.
- `src/shm.rs`: `MAP_SHARED` xaritasi va umumlashgan xotira deskriptorlarini qabul qilish.
- `src/proc.rs`: Bola jarayon muhit kodlashi va signal yetkazish.
- `src/tty.rs`: terminal ma'lumotlarini qidirish va xom rejim himoyasi.

## Ishlatish va interfeys

Quyidagi misol uchun `net` xususiyati yoqilishi kerak:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4 va IPv6 manzillarni bitta marta kodlash; bind, connect, accept bitta bug'ishdan foydalanadi.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Tizim chaqiriqi signal tomonidan uzilsa, takrorlanadi; boshqa xatolar o'z holatida qaytariladi.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Yopilgan deskriptorlarni rad etadi, -1 ni yadroga topshirishdan ehtiyotlanadi.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Soket manzillari

`SockAddrBuf` Linux'ning o'zgarmas uzunlikdagi manzillari va Darwin'ning `sin_len` prefikslarini bir vaqtda sig'adi; `from_addr`, `as_ptr`, `addr_len` va `to_addr` bind, connect, accept hamda nom qidirish operatsiyalarini qoplaydi. Manzil saqlash kerak bo'lganda dastlabki holatga keltiriladi: `from_addr` faqat faol variantlarga yozadi, `to_addr` esa uzunlikka qarab faqat yozilgan prefiksni o'qiydi; uzatish yo'li endi saqlash hududining oxirini tozalamaydi.

### Soketlarni optimallashtirish

`net` moduli manzillarni kodlash va butun sonli parametrlar uchun asosiy funksiyalarni ta'minlaydi; `net_ext` ular asosida saqlab turish, linger, broadkast, TTL, IPv4 multicast, `sock_fionread` va `sock_peer` funksiyalarini amalga oshiradi. `apply_sock_cfg` `SockCfg` sozlamalarini deskriptorga qo'llaydi, `connect_in_progress` va `take_sock_error` esa asinxron ulanishni qayta ishlaydi; `udp` yoqilgach, `set_sock_tos` / `set_sock_ttl` ham qo'shiladi va ular manzil oilasiga qarab IPv4 yoki IPv6 maydonlariga yozadi.

### Datagrammalarni yengiltatish

`UdpAux` har bir Linux datagrammali soketi uchun `UDP_SEGMENT` aniqlash holatini keshda saqlaydi: `GSO_OFF` yadro rad etganini yoki funksiyani o'chirganini bildiradi, `GSO_STUCK` esa neytral qayta tiklash muvaffaqiyatsiz bo'lganini va yadro bundan keyin aniqlangan segment uzunligi bo'yicha paketlarni bo'lishini bildiradi. Har ikki holat ham o'chirilgan deb hisoblanadi, `gso_max_seg` esa mos ravishda 1 va `GSO_PROBE_SEG` qiymatini qaytaradi. `set_gro` qabul tomonidagi birlashtirishni yoqadi yoki o'chiradi; yadro bu parametrni qo'llab-quvvatlamasa, avvalgi xatti-harakat saqlanib qoladi.

### Tizim chaqiriqlarini takrorlash

`retry_eintr` `EINTR` qaytarsa, funksiyani qayta ishlaydi; `retry_eintr_size` `isize` qaytaruvchi tizim chaqiriqlarini qamrab oladi; boshqa xatolar darhol `IoError` sifatida qaytariladi; `interrupted` va `would_block` takrorlash va tayyorlikni farqlash uchun ishlatiladi.

### Deskriptor yordamchi

`check_raw_fd` yadroga topshirishdan oldin yopilgan deskriptorlarni rad etadi; `set_cloexec` deskriptorni yopilganda avtomatik chiqariladigan deb belgilaydi.

### Deskriptorlarni uzatish

`uds_pass` moduli `SCM_RIGHTS` orqali deskriptorlarni uzatishni o'rab oladi: `CmsgPassBuf` so'z chegarasiga moslashtirilgan boshqaruv buferini ta'minlaydi va bitta xabarda shartnomada belgilangan `MAX_PASS_FD` ta deskriptordan ortiq bo'lmaydi. `validate_send_pass` va `validate_recv_pass` tizim chaqiruvi boshlanishidan oldin yuk uzunligi, identifikatorlar ro'yxati hamda qabul sig'imini tekshiradi; `fill_pass_cmsg` `SCM_RIGHTS` xabarini `CmsgPassBuf` ichiga yozadi va qo'shimcha chegaraviy tekshiruv o'tkazmaydi. `extract_pass_fd_li` deskriptorlarni ajratib oladi va Linux bo'lmagan platformalarda `FD_CLOEXEC` belgisini qo'shadi; `MSG_CTRUNC` kesilishi yoki asinxron bekor qilish (`close_pass_fd_li`) yuzbersa, o'rnatilgan deskriptorlar O(1) xotira va noldan heap ajratmasdan yopiladi.

### Zaif huk ro'yxati

`AuxList` `Weak<dyn AuxDrain>` orqali bo‘shatish hooklarini ro‘yxatga oladi, `register` ularni qo‘shadi, `take_live` yashovchan hooklarni yangilaydi, `give_back` ularni qaytaradi, `reclaim_idle` sig‘im asosida o‘lgan elementlarni kesib tashlaydi, `has_idle_capacity` voqealar sikliga bo‘shatish zarurligini aniqlash imkonini beradi, `wake_li` esa qarz olish tugagach callback’ni ishga tushiradi.

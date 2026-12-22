# hio_reactor

hio tayyorlik asosidagi backendlar uchun umumiy soket mexanizmi bo'lib, Linux `epoll` va macOS `kqueue` da qayta foydalaniladi: yadroli tayyorlik keshi, avlodli tayyorlik jadvali, oqim / datagramma / Unix domeni uchun barcha operatsiyalar hamda boshqariladigan buferlar omborini qaytarish hooklari.

Ikkala backendning tayyorlikni kutish, `EAGAIN` asosida qayta urinish, yirik metama'lumotlarni dekodlash va buferlarni ijaraga olish mantiqlari mutlaqo bir xil; farq faqat ro'yxatga olish chaqiruvlari va bir nechta strategik doimiy qiymatlarda. Mexanizm bitta joyga jamlanib qoyilgach, backend faqat voqealar sikli, oshkor qilingan handle turlari va platforma tizim chaqiruvlarini saqlab qoladi.

## Asosiy xususiyatlar

- Yadroli tayyorlik keshi: har bir soket o'z tayyorlik biti va uyg'otgichini keshda saqlaydi; issiq yo'l handle'ni bevosita o'qiydi, na drayverdan foydalanadi, na jadvalni tekshiradi; sikl faqat yadro voqealarini handle'larga qaytaradigan kuchsiz slotlarni saqlab qoladi.
- Bo'laklangan avlodli tayyorlik jadvali: slotlar `READY_PER_SEG` bo'yicha bo'laklarga taqsimlanadi, avlod raqami oshib boradi va qayta boshlanadi, bu esa eski voqealarning qayta foydalanilgan slotlarga tushib qolishining oldini oladi; oxirgi bo'sh bo'laklar qayta tiklash bosqichida kesib tashlanadi, o'rtadagi bo'sh bo'laklar joyida qayta foydalaniladi, faol sikl esa qayta tiklash taymeri tomonidan uyg'otilmaydi.
- Statik bir holatli ulanish: `ReactorHost` faqat ro'yxatga olish, tayyorlikni yozib belgilash, qayta tiklash hooklari va platforma strategiyasini tavsiflaydi; `Sock<H>`, `SockReadyTable` kabi umumiy turlar har bir backend uchun kompilyatsiya vaqtida bir holatli qilib yaratiladi, dinamik taqsimot mavjud emas.
- Birlashtirilgan protokol amalga oshirish: oqimlar, datagrammalar, Unix domeni, kengaytirilgan variantlar va `SCM_RIGHTS` deskriptorlarini uzatish uchun faqat bitta kod yoziladi; backendlar faqat `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` makrolariga havola qiladi, shartnoma uzatishlari kompilyatsiya vaqtida hosil qilinadi.
- Platforma farqlarining yagona markazlashuvi: Linux'ning ehtiyoj bo'yicha yozish tayyorligi, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC` xususiyatlari hamda Darwin'ning doimiy ikki filtr, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` xususiyatlari `ReactorHost` doimiy qiymatlari va `UdpBatchHost` / `StreamVecHost` / `SendFileHost` hooklariga birlashtiriladi; `SendFileHost` faqat bir martalik yuqori chegarani va bitta yadro chaqiruvi e'lon qiladi.
- Boshqariladigan buferlar tegishli yadroda qoladi: buferlar ombori faqat kuchsiz qayta tiklash hooklarini (`hio_slab::WeakHookList`) ro'yxatga oladi, amaldagi bloklar esa ombor egasida qoladi va ularni yaratgan yadroda qayta tiklanadi; bo'sh ulanishlar o'qish buferlarini egallamaydi.
- Ulangan datagrammalar: `udp_send_connected` / `try_send_connected` maqsad manzilini tashlab, bevosita `send` orqali yuboradi, shu tariqa ulangan soketlarda `EISCONN` xatosining oldini oladi.
- Qarshi tomon keshi: qabul qilish va `udp_connect` ulangan datagramma soketining qarshi tomonini qayd etadi; yuborishda u maqsad manzilini tekshirish uchun ishlatiladi, shu sababli har safar `getpeername` chaqirilmaydi; ulanish muvaffaqiyatsiz bo'lsa, yadro ma'lumotlari qayta o'qiladi, kesh esa faqat haqiqiy holatni aks ettiradi.
- Datagramma optimallashtirishining yagona manbai: `SockReady` Linux `UdpAux` ning GSO tekshiruv holatini saqlaydi; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` va `dont_frag_ok` `hio_posix::udp` hamda `hio_posix::net` ga uzatiladi, natijada ikkala backend bir xil soket uchun bir xil xulosaga keladi.
- Spekulativ o'qishning tezkor yo'li: boshqariladigan qabul paketlari keshlangan yadro o'qish tayyorligi hali ham amal qilayotgan bo'lsa, avval o'qish sinovdan o'tkaziladi, keyin faqat to'xtatiladi; butun oynani to'ldirib qolgan ma'lumotlar keyingi yadro voqeasini kutishni talab qilmaydi; rad etilgan qiziqish o'zgarishlari ham avval xato sifatida bildiriladi.

## Xususiyatlar nazorati

- Standart bo'sh: `ReactorInner` (tarmoq qismi bo'lmasa, bo'sh holatda)
- `net` (`hio_posix/net`, `hio_buf`, `hio_slab`, `libc` ni ham yoqadi): `ReactorHost`, `Sock`, `UnboundSock`, tayyorlik jadvali, oqimli yuborish-qabul va kengaytirilgan variantlar
- `tcp` (`net`, `hio_posix/tcp`, `hio_posix/fs` ni ham yoqadi): TCP bog'lanish / tinglash / ulanish, boshqariladigan qabul, hajmli yuborish-qabul, `StreamVecHost` va fayllarni yuborish skeleti `send_file_range`
- `udp` (`net`, `hio_posix/udp` ni ham yoqadi): datagramma yuborish-qabul, yirik oynalar, ECN, GSO (Linux; macOS'da ekvivalent bo'sh operatsiya), `UdpBatchHost`
- `uds` (`net`, `hio_posix/uds` ni ham yoqadi): Unix domeni bog'lanish / ulanish / tinglash va `SCM_RIGHTS` deskriptorlarini uzatish

Unix bo'lmagan maqsadlar uchun hech qanday modul kompilyatsiya qilinmaydi, biroq crate baribir muvaffaqiyatli yig'iladi; bu butun workspace bo'ylab bo'lakli tekshiruvlarni osonlashtiradi.

## Fayllar joylashuvi

- `src/lib.rs`: modullar tashkil etilishi va platforma nazorati.
- `src/host.rs`: `ReactorHost` shartnomasi va `ReactorInner` uchun umumiy holat.
- `src/ready.rs`: `SockReady` keshi (Linux GSO tekshiruv holati va datagramma qarshi tomon keshini o'z ichiga oladi), `ReadyEvent` dekodlashi va `SockReadyTable` avlodli jadvali.
- `src/net.rs`: `Sock`, `UnboundSock`, soketlarni ochish / qabul qilish / yopish, tayyorlikni kutish va boshqariladigan buferlar ombori, qarshi tomon keshiga kirish.
- `src/op.rs`: barcha soket operatsiyalari uchun umumiy tayyorlikni qayta urinish sikli (tayyorlik biti → tizim chaqiruvi → `EINTR` da qayta urinish / `EAGAIN` da to'xtash).
- `src/send_file.rs`: `SendFileHost` hooki va `send_file_range`; fayl oraliqlarini tekshirish, yozish mumkinligini cheklash, qisqa uzatmalarni jamlash, fayl oxirini aniqlash va xatolarni tasniflash — barchasi shu yerda jamlanadi.
- `src/tcp.rs`: oqim operatsiyalari va `StreamVecHost` hajmli yuborish hooklari.
- `src/udp.rs`: datagramma yirik jadvali, ECN dekodlashi, GSO oynasi, ulangan holatda yuborish va `UdpBatchHost` hooki.
- `src/uds.rs`: Unix domeni oqim operatsiyalari.
- `src/net_ext.rs`: kengaytirilgan soket variantlari, iste'mol qilinmaydigan ko'z-ko'z qilish va hajmli datagrammalar.
- `src/uds_pass.rs`: `SCM_RIGHTS` deskriptorlarini uzatish.
- `tests/unit/ready.rs`: tayyorlik keshi va avlodli slotlar jadvalining birlik testlari; `tests/ready.rs`, `tests/udp.rs` va `tests/tcp_vec.rs` oshkor qilingan yo'llarni qamrab oladi.

## Ishlatish va interfeyslar

Quyidagi misollar uchun `net` xususiyatini yoqish kerak:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Hali aylanmaga tegishli bo'lmagan soketni ochish; qavatlar orasida ko'chirib, maqsad yadroda qabul qilinadi.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Soket oynaklari

`UnboundSock` hali ro'yxatdan o'tmagan deskriptorni ifoda etadi, qavatlar orasida ko'chirilishi mumkin; `sock_adopt` maqsad yadroda qabul qiladi, `sock_from_std_tcp` va `sock_from_std_udp` standart kutubxona oynaklarini o'z oldiga oladi. `Sock<H>` faqat bitta yadroga tegishli, `ready` o'z ichidagi tayyorlik keshini qaytaradi, `belongs_to` tegishlilikni tekshiradi.

### Tayyorlik jadvali

`SockReadyTable` segmentlangan kataklar va kodsorovlar orqali oynaklarni saqlaydi; `ReadyKey` yadro hodisasi kalitini kodlaydi; `SockReady` o'qish/yozish tayyorligi, EOF va xato belgilarini keshlaydi, issiq yo'l oynakni to'g'ridan-to'g'ri o'qiydi, daryovachdan o'zlashtirmaydi.

### Fayl yuborish

`tcp` xususiyatini yoqish talab qilinadi. `send_file_range` fayl oralig'ini oqim soketiga yuboradi, har blok uchun bitta yadro chaqirivi, yuklama foydalanuvchi fazasidan o'tmaydi:

- Oynak tegishligi va yopish tekshiruvi har qanday kutuvdan oldin amalga oshiriladi: oynak shu aylanmaga tegishli bo'lmasa yoki deskriptor allaqachon yopilgan bo'lsa, to'g'ridan-to'g'ri xato qaytariladi.
- Faqat oqim soketlari qabul qilinadi, datagram oynaklari `InvalidInput` qaytaradi.
- Nol uzunlik qisqartirishdan oldin `Ok(0)` qaytariladi: `sendfile` nol uzunlikni fayl oxirigacha yuborish deb talqin qiladi, yadroga topshirib bo'lmaydi, shuning uchun ofset cheklovdan tashqarida bo'lsa ham uzunlik nol bo'lsa xato chiqmaydi.
- Uzunlik yadro imzali ofsetning qolgan ifodalanish oraliqi bo'yicha qisqartiriladi; ofset shu oraliqdan oshsa xato chiqadi, qisqartirish natijasida nol bo'lsa ham `Ok(0)` qaytariladi.
- Har aylanishda avval keshlangan yozuv imkoniyati belgisi tekshiriladi, tayyor bo'lmasa yozuv tayyorligini kutadi; asarsiz uyg'onish albatta muvaffaqiyatsiz bo'ladigan yadro chaqiruviga olib kelmaydi.
- Har blok `off + yuborilgan` dan boshlanadi, uzunlik `SendFileHost::TRANSFER_MAX` dan oshmasligi kerak; har aylanish kutishdan keyin maqsad deskriptori qayta aniqlanadi, yopilgan oynak eski deskriptorni yadroga topshirmaydi.
- Avval shu bosqich yutug'ini to'plash, keyin fayl oxirini aniqlash: chaqiruv muvaffaqiyatli bo'lsa ham yutuq bo'lmasa, yuborilgan hajm bo'yicha tugatiladi.
- `EINTR` to'g'ridan-to'g'ri takrorlanadi, `WouldBlock` yozuv imkoniyati belgisini tozalab keyingi aylanishgacha pauzaga o'tadi, qolgan xatolar yuqoriga uzatiladi.
- Backend faqat `SendFileHost::TRANSFER_MAX` va `send_file_step` ni taqmin etadi: birincisi yagona blok cheklovi, ikkinchisi yadro chaqirivi natijasi va uning yutqazgan baytlarini qaytaradi, signal uzilishi ham o'z holida hisobot qilinadi, tasniflash barcha skelet tomonidan yagona bajariladi.

### Backend ulanishi

`ReactorHost` faqat ro'yxatga olish, yozuv tayyorligini sozlash, qaytarib olish maxraji va platforma strategiyasini tasvirlaydi; `ReactorInner` umumiy holat va zaif qaytarib olish maxrajinini saqlaydi. Har bir backend `ReactorHost` ni amalga oshirgach, oqim, datagram va Unix domeni operatsiyalari shu crate tomonidan monomorfizatsiya qilinadi.

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` `*Driver` ning oldinga yo'naltirish amaliyotlarini generatsiya qiladi; backend faqat ochiq oynaklari, platforma tizim chaqiruvlari va kam maxrajlarni saqlab qoladi; qabul qilish paytidagi deskriptor sozlamalari `ReactorHost::tune_adopted` tomonidan bajariladi, ertabingda hech qanday o'zgartirish qilinmaydi. Unix domeni va fayl tizimi shartnomalari `uds_driver_impl!` va `hio_fsblock::fs_driver_impl!` tomonidan generatsiya qilinadi.

# hio_epoll

hio ish vaqti uchun Linux tayyorlik orqa qismi. U bitta `epoll` deskriptori asosida yagona yadroli hodisalar siklini ta'minlaydi, cross-thread uyg'otish, topologiya va soat, soket tayyorlik boshqaruvi, TCP, UDP, Unix soha soketlari, fayl amallari, signal kuzatuvi va `sendfile` orqali yuborish imkoniyatlarini taqdim etadi.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) crate'ni bevosita ishlatish mumkin; shuningdek, avtomatik rejimda yadro `io_uring`'ni qo'llab-quvvatlamasa (masalan, 5.1'dan past) yoki konteyner huquqlari cheklangan bo'lsa, bu crate'ga qaytadi. Ikkalasi bir xil oshkor turlar to'plami va [hio_trait](https://docs.rs/hio_trait) haydovchi shartnomasidan baham foydalanadi; yuqori qatlam protokollari amaldagi backendni bilib olishi shart emas.

`epoll` oddiy fayllarni harakatlantira olmaydi, disk bilan bog'liq chaqirishlar zarur bo'lganda ishga tushiriladigan umumiy disk pool paravoniga yo'naltiriladi, tamomiy hodisalar uyg'otish orqali hodisalar sikliga qaytadi.

## Asosiy xususiyatlar

- Yagona deskriptorli hodisalar sikli: `epoll_create1` orqali sikl yaratiladi, `epoll_pwait2` nanosekundlik o'tish muddati bilan tayyorlikni yig'adi (eski yadrolarda millisekundlarga yaxlitlangan `epoll_wait` ga qaytadi), bitta aylanishda ko'p bo'lsa 128 ta hodisa, bo'sh qaytarilgandan so'ng 32 ta slot saqlanadi.
- Chet qo'zg'atish: soket qabul qilinganda bir marta `EPOLLIN | EPOLLET | EPOLLRDHUP` o'qish qiziqishi ro'yxatga olinadi; o'qish tomonidagi chet faqat haqiqiy holat o'tishini bildiradi. `EPOLLET` voqea bitlari bo'yicha emas, balki ro'yxatga olingan elementlar bo'yicha kuchga kiradi, shu sababli yozish qiziqishi `EPOLLOUT` ham chet qo'zg'atishiga ega: u yozuvchi ilk bor to'xtaganida shu ro'yxatga olingan elementga qo'shib turib qo'yiladi; shundan keyin har yozishda `EAGAIN` yuzaga kelsa, yadro yangi yoziladigan chetni bildiradi; barqaror holatda yozish to'xtashini kutish `EPOLL_CTL_MOD` qo'zg'atmaydi. Har bir soket uchun yadro tomonidan ro'yxatga olingan qiziqish rejimi qayd etiladi va ro'yxatga olish faqat ilk sozlashda o'zgartiriladi; o'zgartirish muvaffaqiyatsiz bo'lsa, tayyorlik bitlari keshdan tozalanadi va xato keyingi kutishga o'tkaziladi — hech qachon tayyorlik deb hisoblanmaydi.
- O'qish tomonidagi tayyorlik keshi eshigi: bir o'qish bufer sig'imidan qisqa bo'lsa, soket bo'shatilgani isbotlanadi, darhol `RD_READY` / `RD_ASSUMED` tozalanadi, keyingi qabul `epoll_pwait2` da to'xtaydi; o'qish to'liq oynani to'lsa, kesh bitlari saqlanadi, chet tetiklovchi yadro bir xil o'qilish holati uchun qayta qaytarmaydi, kesh bitlari keyingi qabulning yadroga bevosita kirishini ta'minlaydi va doimiy to'xtab qolishdan qutqaradi. Nul bayt natija (qarshi taraf yarim yopish) ham kesh bitlarini saqlaydi, keyingi o'qishlar to'g'ridan-to'g'ri 0 qaytaradi. Modul hujjatlarida bu "bo'shatish `EAGAIN` gacha yoki to'liq oynani saqlash" invarianti aniq yozilgan.
- Tayyorlik keshi va avlod tekshiruvi: tutqich qadoqlanishi dvigatelning [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock`'ini baham foydalanadi va bevosita `Rc<SockReady>`'ni saqlaydi; issiq yo'lakda kesh bitlari o'qiladi, haydovchi qarzga olinmaydi va jadvalga murojaat qilinmaydi. `SockReadyTable` har bir uya uchun `ReadyKey` avlodini tekshiradi; kechikkan yadro voqealari allaqachon ozod qilingan yoki qayta ishlatilgan uyalarga tushmaydi.
- Yarim yopish va muddati o'tgan xatolarni ajratish: `EPOLLRDHUP` `RD_EOF` deb belgilanadi, bu faqat qarshi taraf yozish tomonini yopgani bildiradi, yozish kutuvchilarini uyg'otmaydi; `WouldBlock` uchrashganda kesh bitlari va muddati o'tgan `RD_ERR` tozalanadi, hali mavjud xatolar keyingi `EPOLLERR` orqali xabar qilinadi.
- Signalsiz yuborish: `send` yo'li barchasida `MSG_NOSIGNAL` bilan birga keltiriladi, qarshi taraf reseti xato sifatida qaytadi, `SIGPIPE` hosil qilinmaydi.
- Soket shoshilinch poll: `DriverCfg.net_busy_poll_us` nol bo'lmasa, qabul qilingan soketlar (shu jumladan `sock_from_std_tcp` / `sock_from_std_udp`) bir marta `SO_BUSY_POLL` ni o'rnatadi va chaqiruvchi paravonning joriy yadrosi bo'yicha `SO_INCOMING_CPU` ni sozlaydi, shunda tarmoq stog'i ushbu soket uchun qabul qilish soft-interruptsini bir xil yadroda qoldiradi. Yadro ixtiyori birortasini qo'llab-quvmagan yoki rad etgan bo'lsa, faqat muqobil interrupt yo'li saqlanadi, qabul qilish hali ham muvaffaqiyatli bo'ladi.
- Cross-thread uyg'otish: `EpollWake` `eventfd` va umumiy `AwakeFlag` dan iborat. Maqsad sikli ishlashda faqat bayroq o'rnatiladi, maqsad uxlash arafasida hisoblagich yoziladi; sikl yopilgandan keyin uyg'otish bo'sh amal bo'ladi.
- Toza aylanishda nol ijarasi: signal qo'riqlash holati `EpollDriver` da keshlanadi, kuzatuv bo'lmasa butun aylanish signal holatidan ijaraga olmaydi; to'rtta paravon mahalliy kechiktirilgan bo'shatish navbati avval bo'shligini tekshiradi, bo'sh aylanishda zaif referens pasaytirilmasi ham qilinmaydi va navbat ijarasi olinmaydi.
- Avlodli slot jadvalini qayta ishlatish: katalog / jarayon / xom deskriptor kuzatuvi va montaj kuzatuvi slotlari [hio_slab](https://docs.rs/hio_slab) ning `GenSlab` orqali boshqariladi, indeks va avlod bo'yicha O(1) aniqliqda joylanadi, kechikkan yadro hodisalari bo'shatilgan yoki qayta ishlatilgan slotlarni tutmaydi.
- Baham kuzatuv va doimiy ro'yxatga olish: haydovchining o'z katalog kuzatuvi bitta `inotify` deskriptorini baham foydalanadi; ilk foydalanishda bir marta ro'yxatga olinadi, keyinchalik faqat bir martalik qiziqish qayta sozlanadi; kutish tugagach yadro ro'yxatiga yangi element qo'shilmaydi yoki olib tashlanmaydi. Tashqi `LinuxDirWatch` har safar kutishda o'z deskriptorini alohida uyaga ro'yxatga oladi; yopilganda deskriptor bilan birga ozod qilinadi; ko'p kanalli bir vaqtdagi ishlashda har birining o'z waker'i bo'ladi. Kechiktirilgan ozod qilish navbati deskriptorning egalik huquqini olib yuradi, shu sababli kechikkan bekor qilish bir xil raqamli yangi ro'yxatga olishni xato o'chirmaydi.
- Umumiy poydevorni qayta ishlatish: [hio_posix](https://docs.rs/hio_posix) fayl paravonlari guri va soket yordamchilarini taqdim etadi, [hio_linux_sys](https://docs.rs/hio_linux_sys) topologiya, soat, signal dvigateli, to'plamli katalog skanirlash, jarayon hosil qilish, umumiy xotira, fayl kuzatuvi va xom deskriptor pollni taqdim etadi, ikkala Linux orqa qismi bir xil amalni qo'llaydi.
- Yadro ichida nol nusxalash: `fs` va `tcp` bir vaqtda yoqilganda `SendFileHost` amalga oshiriladi; `libc::sendfile` orqali fayl intervali oqimli soketga yuboriladi, bir marta uchun yuqori chegara ushbu ilgakning `TRANSFER_MAX` qiymati bilan belgilanadi (1 MiB). Har bir blok chaqirilishidan oldin keshdagi yozish mumkinligi biti tekshiriladi, tayyor bo'lmasa faqat to'xtab turiladi; yuborish buferi to'lgach, keyingi yozish tayyorlik aylanishida uzilish davom ettiriladi.
- Sinxron yemirish: `EpollSock` ning `Drop` chaqiruvchi paravonda bekhof qilib qiziqishni ro'yxatdan olib tashlaydi, slotni qaytaradi, deskriptorni yopadi va to'xtagan vazifalarni uyg'otadi; `EpollFile` `Rc<OwnedFd>` orqali deskriptorni baham ko'radi, davom etayotgan amallar har biri nusxasini tutadi, oxirgi egalovchi yopadi. Yuqori qatlam muqobil `sock_drop` / `file_drop` orqali qo'lni to'g'ridan-to'g'ri tashlaydi, yemirish vazifa yo'naltirmaydi.
- Ortoqonional xususiyat bo'limlari: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` har biri alohida eshiklanadi, kerak bo'lganda mos primitivlar qo'shiladi; Linux bo'lmagan maqsadlarda ham kompilyatsiya qilingan.

## Xususiyatlar eshiklari

- Standart bo'sh xususiyatlar: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (`hio_posix/net`, `hio_reactor/net`, `hio_buf` ham yoqiladi): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, soket tayyorlik holati hamda `NetDriver` / `NetStdDriver`
- `tcp` (`net`, `hio_posix/tcp`, `hio_reactor/tcp` ham yoqiladi): `TcpDriver` amalga oshirilishi, vektorli yuborish-qabul qilish, moslashuvchan o'lcham sinflari bo'yicha ijaraga olingan boshqariladigan paket qabuli
- `udp` (`net`, `hio_posix/udp`, `hio_reactor/udp` ham yoqiladi): `UdpDriver` amalga oshirilishi, to'plamli yuborish-qabul qilish, ECN yuborish-qabul qilish hamda bo'laklab yuborish
- `uds` (`net`, `hio_posix/uds`, `hio_reactor/uds` ham yoqiladi): `UdsDriver` amalga oshirilishi, yo'l va abstrakt nomlanish makoni soketlari
- `fs` (`hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` ham yoqiladi): `EpollFile`, `FsDriver`, `FsExtDriver`, [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) dvigateli baham foydalaniladi
- `ktls` (`hio_linux_sys/ktls` ham yoqiladi): `tcp` ham yoqilganda `EpollSock` `AsKtlsFd`'ni amalga oshiradi; `ktls_supported` aniqlash natijasini bildiradi; `install_ktls` `install_ktls_stream` orqali yuborish-qabul qilish kalitlarini o'rnatadi
- `signal` (`hio_posix/signal`, `hio_linux_sys/signal` ham yoqiladi): `SignalDriver`; signal tutqichi hio_linux_sys'ning `LinuxSignal`'i
- `shm` (`hio_linux_sys/shm` ham yoqiladi): `ShmDriver` va `EpollShm`
- `proc` (`hio_linux_sys/proc` ham yoqiladi): `ProcSpawnDriver`, `proc_spawn` va `proc_kill`
- `tty` (`hio_posix/tty` ham yoqiladi): `TtyDriver` va `EpollRawGuard`
- `watch` (`hio_linux_sys/watch` ham yoqiladi): `WatchDriver`, katalog kuzatuvi, jarayon tugashini kutish, dastlabki deskriptorlarni kutish hamda ulanishlar jadvalini kuzatuvchi `EpollMountWatch`

`fs` va `tcp` bir vaqtda yoqilganda, `EpollDriver` qo'shimcha ravishda `SendFileHost` va `SendFileDriver`'ni ham amalga oshiradi.

## Fayl joylashuvi

- `src/lib.rs`: modul tashkiloti, xususiyat eshiklari va crate ildiz ochiqlangan eksportlar.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` hodisalar sikli, umumiy tayyorlik holati `ReactorInner`, yordamchi bo'shatish va `hio_slab::DeferQueue` kechiktirilgan navbat (yozish maroqi o'zgarishlari, soket/monitoring bo'shatish).
- `src/wake.rs`: `eventfd` va `AwakeFlag` dan iborat `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` amali, `NetDriver` / `NetStdDriver` umumiy dvigatelga yo'naltirish, shuningdek o'qish tomonidagi tayyorlik keshi eshigi (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` yo'naltirish va `StreamVecHost` ning `MSG_NOSIGNAL` bilan sochib yuborish.
- `src/udp.rs`: `UdpDriver` yo'naltirish va `UdpBatchHost` ning paketma-paket qaytish.
- `src/uds.rs`: `UdsDriver` yo'naltirish; yo'l va abstrakt nomlash fazosini umumiy dvigatel kodoirlaydi.
- `src/fs.rs`: shaffof `EpollFile` qo'li, `FsBlockHost` bog'lanish va `FsDriver` yo'naltirish; universal amallar `hio_fsblock::op` orqali taqdim etiladi.
- `src/fs_ext.rs`: `FsExtDriver`, sochib/ajratib o'qish-yozish, oralig' qulfalari, havolalar va vaqt mohlari.
- `src/fs_bulk.rs`: hio_linux_sys ning to'plamli katalog skanirlash va hajm ma'lumotlari so'rovlarni disk poolga yo'naltiradi.
- `src/signal.rs`: `SignalDriver`, hio_linux_sys ning jarayon darajasidagi signal ro'yxatidan foydalanadi.
- `src/watch.rs`: `WatchDriver` va `GenSlab` asosidagi token slot jadvali; katalog, jarayon yakun va xom deskriptor kutilishi.
- `src/mount.rs`: mounting jadvali `EpollMountWatch` hamda `GenSlab` asosidagi mounting yuvalaklari jadvalini kuzatadi; bir xil kuzatuvdagi ko‘p yo‘nalishli kutishlarning har biriga `hio_slab::wait::WaitSet` orqali yozuv ro‘yxatga olinadi, bekor qilish faqat o‘zini olib tashlaydi, voqea kelganda barcha yashovchi kutishlar uyg‘onadi.
- `src/proc.rs`: `ProcSpawnDriver`, hio_linux_sys ning jarayon hosil qilish amali bilan bog'lanadi.
- `src/shm.rs`: `ShmDriver` va `EpollShm`.
- `src/splice.rs`: `SendFileHost` amalga oshirilishi — bir marta uchun yuqori chegara 1 MiB va bitta `libc::sendfile` chaqiruvi; `SendFileDriver` esa baham skelet `send_file_range`'ga o'tkazadi; qayta urinish va kechiktirish hio_reactor'da bajariladi.
- `src/net_ext.rs`: `NetExtDriver` ning soket sozlash va xom qo'l eksporti.
- `src/uds_pass.rs`: ko'p deskriptor uzatish, `MAX_PASS_FD` va yuborish/qabul qilish yordamchilari umumiy dvigateldan olinadi.
- `src/tty.rs`: terminal xom rejim va o'lcham o'qish-yozish.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` va `epoll.rs` tayyorlik eshiklashi, slot jadvali va kechiktirilgan navbatni qamrab oladi; integratsion testlar `tests/` ildiz papkasida joylashgan.
- Topologiya va soat hio_linux_sys orqali taqdim etiladi, bu crate ularni qayta eksport qilmaydi.

## Foydalanish va interfeys

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Boshqa paravon EpollWake ni klonlab wake ni chaqirishi mumkin.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Asosiy haydovchi va cross-thread uyg'otish

- `EpollPlatform` `Platform` ni amalga oshiradi: `probe_topo` hio_linux_sys ning `LinuxTopo` si qaytaradi, `new_driver` joriy paravonga bog'langan `Rc<EpollDriver>` va cross-thread klonlanadigan `EpollWake` ni yaratadi. `EpollDriver::new` maxsus, konstruksiyalar barchasi ushbu kirish nuqtasi orqali amalga oshiriladi.
- `EpollDriver` `IoDriver` ni amalga oshiradi: `flush_submit` (tayyorlik modelida submit navbati yo'q, aylanishda qulflangan signal yetkazish sonini qaytaradi), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (`epoll` deskriptorini qaytaradi) va `local_wake`.
- `EpollDriver::cfg()` amalda ishlatilayotgan `DriverCfg` ni qaytaradi: tuzilishdan oldin parametrlar tekshiriladi, `SqPoll`, `IoPoll` va `napi` uzilish kutishiga standartlashtiriladi, soket band aylanish byudjeti hamda `setup_tier` o‘zgarishsiz saqlanadi; `register_aux_drain` kuchsiz havola asosidagi yordamchi bo‘shatish ilgakini ro‘yxatga oladi; `fs` yoqilgach, `fs_pool_started` va `fs_pool` mos ravishda ushbu siklning disk massivining holatini bildiradi va uni ishga tushiradi.
- `EpollWake` `RemoteWake` ni amalga oshiradi, `wake` ixtiyoriy paravonda chaqirilishi mumkin. Qo'l `new_driver` tomonidan yaratiladi, klon bir xil `eventfd` ni baham ko'radi; sikl yopilgandan keyin chaqirish bo'sh amalga aylanadi.
- `hio_posix::aux::AuxDrain::drain` aylanishda ishlangan bandlar sonini qaytaradi. `submit_wait` uxlashdan oldin va qaytgach ro'yxatlangan manbalarni bir martadan bo'shatadi, yadro paravonlari to'lgan bandlar taymer kutishini talab qilmaydi.

### Topologiya va soat

- hio_linux_sys ning `LinuxTopo` si `Topology` ni amalga oshiradi, ishlatilishga ruxs etilgan mantiqiy CPU larni o'qiydi va `pin_current`, `pin_verify` orqali yadroga bog'lashni taqdim etadi.
- hio_linux_sys ning `LinuxClock` i `Clock` ni amalga oshiradi, `now_ns` monoton soatni o'qiydi; `mono_now_ns` bir xil soatning nanosekundli timestampini qaytaradi.
- `platform::IS_NATIVE` joriy qurilishning Linux platformasi uchun yo'qligini ko'rsatadi.

### Soketlar va buferlar

`net` xususiyati yoni bo'lishi kerak.

- `UnboundSock` biror siklga qabul qilinmagan deskriptorni o'rab oladi, `AsRawFd` va `AsFd` ni amalga oshiradi, `domain`, `sock_type` orqali protokol oilasi va turini ko'rish mumkin, qiymat bo'yicha maqsad yadrosiga ko'chiriladi.
- `EpollSock` sikl tomonidan qabul qilingan soket, `raw_fd`, `domain`, `sock_type` va `AsRawFd` ni taqdim etadi. Ushbu tur cross-thread bo'lmaydi; yopilgandan keyin `raw_fd` `-1` qaytaradi.
- `EpollBufPool` va `EpollManagedBuf` [hio_buf](https://docs.rs/hio_buf) da mos ravishda `ManagedBufPool` va `ManagedBuf` tiplik aliaskalari, boshqa orqa qismlar bilan bir xil amalni baham ko'radi.
- `EpollDriver` `NetDriver` ni amalga oshiradi: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` va muqobil `sock_drop`; shuningdek `NetStdDriver` ni amalga oshiradi, `sock_from_std_tcp` va `sock_from_std_udp` ni taqdim etadi.
- Yangi deskriptorlar barchasi bloksiz va `FD_CLOEXEC` ga sozlanadi, `SockCfg` bo'yicha manzil qayta ishlatish, yuborish/qabul qilish buferlari va `IPV6_V6ONLY` kabi sozlamalar qo'llanadi.

### TCP va fayl yuborish

`tcp` xususiyati yoni bo'lishi kerak.

- `EpollDriver` `TcpDriver` ni amalga oshiradi: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` va `tcp_shutdown`.
- `tcp_connect_with` avval oddiy ulanishni yakunlaydi, keyin birinchi paketni yuboradi; asinxron ulanish yozilish tayyorligini signal sifatida oladi, `SO_ERROR` orqali muvaffaqiyat va rad etishni ajratadi.
- `tcp_recv_managed` faqat yadro tomonidan yetkazilgan o'qish tayyorligini qabul qiladi, har bir soket uchun 3 bitli moslashuvchan o'lcham sinfi (K1/K2/K4/K16/K64, boshlang'ich K4) bo'yicha pool blokini ijaraga oladi: blok sig'imi to'liq o'qilganda sinfni ko'taradi, uzluksiz qisqa o'qishlarda sinfni pasaytiradi, `EAGAIN` da sinfni saqlaydi. Issiq yo'lakda `FIONREAD` chaqirilmaydi va eskirgan chet uchun `MSG_PEEK` tekshiruvi talab qilinmaydi; `FIONREAD` faqat `NetExtDriver::sock_fionread` ochiqlangan qobiliyat so'rov interfeysi sifatida saqlanadi.
- Vektorli qabul `readv`, vektorli yuborish `MSG_NOSIGNAL` bilan `sendmsg` dan foydalanadi, 16 tadan kam `iovec` stackda joylashtiriladi, ortig'i heapga ko'chiriladi va `UIO_MAXIOV` bilan cheklanadi. `tcp_send_zc` `epoll` da nol nusxalash yo'liga ega emas, `tcp_send` bilan bir xil.
- `fs` va `tcp` bir vaqtda yoqilganda, `SendFileDriver::send_file_raw` fayl oralig'ini umumiy skelet `send_file_range` ga topshiradi; tekshiruv, yozish mumkinligi belgisini cheklash va xatolarni tasniflash hio_reactor da amalga oshiriladi, bu crate esa faqat bir marta `sendfile` chaqiradi. Nol uzunlik qisqartirishdan oldin `Ok(0)` qaytariladi, `sendfile` esa buni fayl oxirigacha yuborish deb talqin qiladi; uzunlik `i64` ifodalanadigan oralig'da kesiladi, ofset chegaradan oshish faqat uzunlik noldan katta bo'lganda xato beradi.
- `ktls` yoqilgach, `EpollSock` dagi `AsKtlsFd` implementatsiyasi `ktls_supported` orqali `probe_kernel_tls` ning keshlangan natijasini bildiradi, `install_ktls` esa `install_ktls_stream` orqali oqim bo‘lmagan deskalarni rad etgach, uzatish va qabul qilish kalitlarini o‘rnatadi; `EpollDriver` ning `ktls` qobiliyat biti `all(tcp, ktls)` ga teng, yoqilmagan bo‘lsa — `false` qiymatini qaytaradi.

### UDP uzatish

`udp` xususiyati yoni bo'lishi kerak.

- `EpollDriver` `UdpDriver` ni implementatsiya qiladi: sinxron sozlash `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asinxron qabul-yuborish `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; bloksiz tezkor yo'l `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Bir partiya yuqori chegarasini partiya sig'imi belgilaydi. Partiyaning qabul va uzatishda avval butun partiyani bir marta `recvmmsg` yoki `sendmmsg` orqali bajarishga harakat qilinadi; yadro qo'llab-quvvatlamasa, paket-paket `recvmsg` va `sendmsg` ga o'tiladi.
- `set_gro` `UDP_GRO` ni o'rnatadi; `gso_max_seg` bir marta sinov orqali `UDP_SEGMENT` qo'llab-quvvatlanishini aniqlaydi va manzil oilasiga qarab yuklama yuqori chegarasini qaytaradi (IPv4 65507, IPv6 65487), sinov yoki qayta sozlash muvaffaqiyatsiz bo'lsa 1 qaytaradi; `udp_send_gso` segmentlarni `UDP_SEGMENT` belgisi bilan bir marta `sendmsg` ga birlashtiradi, segmentlar soni segmentlash sig'imi bilan cheklanadi.
- Ulangan soketning manzil manzilini qabul qilish va `udp_connect` keshlangan qarshi taraf bilan tekshiriladi, to'plamli yuborish to'plamma-to'plam `getpeername` chaqirmaydi; manzil mos kelmasa ham `EISCONN` bilan rad etiladi.

### Unix soha soketlari

`uds` xususiyati yoni bo'lishi kerak.

- `EpollDriver` `UdsDriver` ni amalga oshiradi: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` va `uds_shutdown`, fayl tizimi yo'li va birinchi belgisi NUL bo'lgan abstrakt nomlarni qo'llab-quvvatlaydi.
- `uds_bind` `EADDRINUSE` uchrashganda avval yo'lni tekshiradi; faqat hali ham soket fayli bo'lib qolgan va ulanishni rad etgan eskirgan yozuvlar o'chirilib qayta uriladi, faol kuzatuvchilar va oddiy fayllar o'zgarmas qoldiriladi.

### Fayl amallari

`fs` xususiyati yoni bo'lishi kerak.

- `EpollFile` `raw_fd`, `AsRawFd` va `Debug` ni taqdim etadi. Yopilgandan keyin `raw_fd` `-1` qaytaradi.
- `EpollDriver` `FsDriver` ni amalga oshiradi: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, muqobil `file_drop`, shuningdek `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` `O_DIRECT` va keshni o'chirish ko'rsatmalarini qo'llab-quvvatlaydi; aniq o'rinlashtirilgan o'qish-yozish `pread` va `pwrite` dan foydalanadi, umumiy fayl kursorini siljitmaydi; `file_sync` ning `SyncMode::Data` va `Barrier` rejimlari `fdatasync` orqali, `Full` rejimi `fsync` orqali ishlaydi.
- `EpollDriver` `FsExtDriver` ni amalga oshiradi: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` va `fs_set_time`.

### Signal

`signal` xususiyati yoni bo'lishi kerak.

- `EpollDriver` `SignalDriver` ni amalga oshiradi, `Cap::signal` `POSIX_SUPPORTED` qiymatiga teng, shuningdek `signal_open`, `signal_next` va `signal_close` ni taqdim etadi; signal qo'li `hio_linux_sys::signal::LinuxSignal` hisoblanadi, `io_uring` orqa qismi bilan bir xil jarayon darajasidagi signal ro'yxati va qayta ishlovchini baham ko'radi.
- Qo'riqlash holati haydovchida keshlanadi, `signal_open` halqani true ga o'tkazadi, `signal_close` va siklni yopishda haqiqiy holatga ko'ra yangilanadi; kuzatuv bo'lmagan aylanishlarda signal holatidan ijaraga olinmaydi.

### Cross-platform qurilish

Non-Linux maqsadlarda crate asosiy qismi bo'sh, haydovchi, tarmoq, fayl va signal tiplari mavjud emas. Yuqori qatlam ishma yoki muhitlar shu sababli macOS, Windows kabi muhitlarda cross-platform kompilyatsiya va tekshiruvni yakunlashi mumkin.

# hio_linux

hio runtime'ining Linux backendi, bir vaqtda `io_uring` tugash turlidagi va `epoll` tayyorlik turlidagi hodisa sikllarini taqdim etadi; bitta yadorda ishlaydigan ijro sikli uchun topologiya aniqlash, potoklararo uyg'otish, doimiy fayl o'rni, TCP, yadro TLS, UDP partiya qayta ishlash va bo'limlashuv jamlash, Unix soha soketlari hamda fayl asinxron primitivlarini taqdim etadi.

Bir release runtime muhiti asosida backendni avtomatik tanlaydi: yangi yadro `io_uring` dan foydalanadi, eski yadro yoki cheklangan konteynerlar `epoll` ga orqaga qaytadi. Ikkala sikl bir xil ochiq turlarni ulashadi; `LinuxDriver` va har bir handle kompilyatsiya davridagi backend enum'iga teng, protokoli qatlam real implementatsiyani anglash majburiyatiga ega emas.

Tugash turlidagi yadro so'rovlari qaytishgacha bufer va tavsif holatini ushlab turadi, oddiy tizim potoki esa hech qanday halqaga tegishli emas. `hio_linux` halqa instansiya, yo'lda bo'lgan slotlar va bufer havuzini bitta ish yadrosiga mahkamlaydi, faqat potoklararo uyg'otish handle `LinuxWake` ni ulashadi; uyg'otish birinchi navbatda umumiy atomik uyg'onish belgisi orqali amalga oshiriladi, bir jarayondagi ish yadrosi to'g'ridan-to'g'ri xabar halqasi orqali tugash hodisalarini yetkazadi.

## Asosiy xususiyatlar

- Ikkala backend avtomatik moslashuvi: `LinuxBackend` avtomatik, majburiy `io_uring` va majburiy `epoll` ni farqlaydi; avtomatik rejim aniqlash natijasini jarayon darajasidagi uch holatli keshga saqlaydi (noma'lum, mavjud, mavjud emas). Noma'lum bo'lganda avval `io_uring_disabled` ni tekshiradi, so'ng real halqa yaratadi; muvaffaqiyat mavjud deb, qobiliyatsizlik rad etish mavjud emas deb yoziladi; mavjud bo'lganda to'g'ridan-to'g'ri halqa yaratiladi, runtime'da bloklansa mavjud emas deb o'zgartiriladi; mavjud emas bo'lganda to'g'ridan-to'g'ri `epoll` ga o'tiladi. Vaqtinchalik resurs yetishmasligi faqat orqaga qaytish, keshni o'zgartirmaydi.
- Muvaffaqiyatsizlik darhol orqaga qaytish: `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` yoki `EINVAL` qaytarsa doimiy mavjud emas deb belgilanadi va `epoll` ga o'tiladi; `io_uring_disabled=2` tizimida aniqlash o'tkazilmaydi. Vaqtinchalik yetishmaslikdagi qolgan xatolar o'z holicha yuqoricha tashlatiladi va keshlanmaydi.
- Handlelar orasidagi backendlarda darhol xato: `epoll` sikli soket yoki faylni `io_uring` haydovchisiga topshirsangiz `InvalidInput` qaytadi, shu siklgan tegishli bo'lmagan deskriptorlarga tegilmaydi.
- Qoplamsiz yadro interfeysi: submit navbat bandlari, complete navbat bandlari va umumiy halqa boshi yadro ABI ga mos ravishda baytma-bayt xaritalanadi, kompilyatsiya davridagi o'lcham va offset da'voslari orqali tekshiriladi, uchinchi tomon qoplam kutubxonalari orqali o'tmaydi.
- Bosqichma-bosqich xususiyat muzolari: halqa tashkil etish yadro versiyasining qo'llab-quvvatlash darajasiga qarab `EINVAL` bayroqlarini ortga qaytaradi, operatsiya kodlarini aniqlash va halqa deskriptorlarini ro'yxatdan o'tkazish mumchin darajada yoqiladi, mavjud bo'lmaganda umumiy yo'lga qaytadi.
- Aralash inter-yadro uyg'otish: `LinuxWake` uyg'ongan bayroq, `eventfd` va maqsad halqa deskriptorini saqlaydi; maqsad yadro uxlamagan holda tizim chaqiruv ishlatilmaydi, ishchi yadrolar orasida `IORING_OP_MSG_RING` nol-handle yetkazish afzal ko'riladi, oddiy potoklar esa `eventfd` ga qaytadi.
- Asinxron bekor qilish va yetim qaytarish: `OpFuture` yo'ldagi holatda tashlanganda buffer egalligini slot kontekstiga o'tkazadi va asinxron bekor qilishni navbatiga qo'shadi, yadro kechikib qaytargach buffer, buffer halqasidan olingan blok yoki yangi qabul deskriptori bo'shatiladi.
- Yagona submit-wait: wake-polling va staged submit bitta `submit_and_wait(1, ...)` orqali kernelga kiradi; kutish raftari endi submit uchun qo'shimcha tizim chaqiruvini to'lamaydi.
- Vaqtinchalik buffer qayta ishlatish: qisqa yo'l ochish va kichik scatter-gather haydovchi ichidagi `ScratchPool` ni ulashadi; yo'l bufferi va `iovec` jadvali raftarlar bo'yicha qayta ishlatiladi, bo'sh holatda saqlash chegarasi bo'yicha sekinlashtirilgan tarqatish.
- Bir martalik slot qidiruv: completion event bitta `get_checked_mut` orqali generatsiyani tekshirib slotni oladi; ochilgan yoki muddati o'tgan yakuniy hodisalar to'g'ridan-to'g'ri tashlanadi, jadval qayta so'ralmaydi.
- Sinxron destruksiya: `LinuxFile` va `LinuxSock` yadro `Rc<OwnedFd>` ni ulashadi, yo'ldagi amallar har biri klonni ushlaydi; `Drop` default `file_drop` / `sock_drop` orqali chaqiruvchi thread'da bekor qilishga xavfsiz tarqatadi, vazifa navbatiga qo'shilmaydi.
- Shartli bo'sh tarqatish: `has_dirty_reclaim` faqat slab'da qayta tarqatish mumkin bo'lgan sahifa paydo bo'lganda, tarqatish hook ro'yxatga olinganda yoki vaqtinchalik buffer saqlash chegarasidan oshganda true qilinadi; bo'sh aylanish avarasi shuning uchun cheksiz bloklini ham bo'sh aylanmaydi.
- Ortogon xususiyat bo'limlari: `uring`, `poll` va `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` har biri mustaqil eshik kontrolli bilan kompilyatsiya qilinadi; Linux bo'lmagan maqsadlar bo'sh kutubxona sifatida kompilyatsiya qilinadi, bu yuqori darajadagi ish maydonining kross-platform tekshiruvini amalga oshirishini ta'minlaydi.
- Aparat ta'minoti va muhitni aniqlash: umumiy topologiya aniqlashi bir martalik o'tishda ruxsat etilgan har bir CPU ning `cpu_capacity` qiymatini o'qiydi; snaphot bevosita yakuniy Perf/Eff tasnifini beradi (`/sys/devices/cpu_atom/cpus` ro'yxati va `cpu_capacity` cheklovlari; ikkalasi ham ma'lumotsiz bo'lsa, Perf deb hisoblanadi); `tune` moduli joriy jarayon cgroup v2 `cpu.max` (yoki v1 `cpu,cpuacct` joylashtirishi ostidagi `cpu.cfs_quota_us`) bobolari zanjiri bo'ylab CPU kvotani aniqlaydi, ACPI platforma darajasi yoki batareya holatidan past quvvat rejimini belgilaydi; `ProfileEnv` ni `hio` ish ishlab chiqaruvchisi yig'adi, u faqat asosiy sahifa hajmi va oldindan sozlamalarni olib keladi, kvota, past quvvat va topologiya snaphoti `HardwareProfile` ni keltirib chiqarishda hisobga olinadi. `probe_eff_cpu_li` bir xil aniqlash ichida energoefektiv yadro ro'yxatini beradi, `confine_eff_cpu` bloklanadigan ishchilarni shu to'plamga cheklaydi, `bind_local_numa` birinchi ruxsat etilgan yadro uchun NUMA tugi `MPOL_PREFERRED` ni sozlaydi, topologiyani allaqachon tutayotgan chaqiruvchilar `bind_local_numa_node` orqali tuguni to'g'ridan-to'g'ri belgilashadi; yadro qo'llab-quvvatlamayotganda, ruxsat yetishmasligida yoki tugi chegaradan chiqib ketganda `false` qaytariladi va xatolik chiqmaydi.
- Umumiy Linux primitivlari: topologiya, soat, signal dvigateli, partiya katalog skanerlashi, jarayon hosil qilish, umumiy xotira, fayl kuzatuv va yadro TLS [hio_linux_sys](https://docs.rs/hio_linux_sys) da markazlashgan holda implementatsiya qilinadi, ushbu crate faqat shartnoma bog'lash va qayta eksportni bajaradi.

## Xususiyat gate'lari

- Standart xususiyatlar (`uring`, `poll`): ikki backend tanlash mumkin
- `uring` (`hio_uring` ham birga yoqiladi): `io_uring` yakuniy sikli va `hio_uring` ning xom halqa operatsiya kodlari doimiy qiymatlari
- `poll` (`hio_epoll` ham birga yoqiladi): `epoll` tayyorlik sikli
- `net` (`hio_posix/net`, ikkala backend `net` ham birga yoqiladi): ikkala backend uchun umumiy `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`; `io_uring` doimiy fayl slot jadvali
- `tcp` (`net`, `hio_posix/tcp`, ikkala backend `tcp` ham birga yoqiladi): `TcpDriver`; `io_uring` bufer halqa boshqaruvi orqali paket qabul qilish (`ENOBUFS` qayta to'ldirish bilan) va `SEND_ZC`, `epoll` tayyorlik asosida qabul-yuborish
- `ktls` (`hio_linux_sys/ktls` ham birga yoqiladi): `SOL_TLS` / `TCP_ULP` kalit o'rnatish; `tcp` birga yoqilganda `LinuxSock` `AsKtlsFd` ni amalga oshiradi, bu xususiyat yoqilgandan keyin `ktls_supported` aniqlash natijalarini hisobot qiladi, `install_ktls` orqali `install_ktls_stream` yordamida qabul-yuborish kalitlarini o'rnatadi
- `udp` (`net`, `hio_posix/udp`, ikkala backend `udp` ham birga yoqiladi): `UdpDriver`, to'plam qabul-yuborish, `set_ttl` / `dont_frag_ok` va bloklanmagan portlovchi tez yo'l; `io_uring` da qo'shimcha GSO/GRO bo'limlash va birlashtirish
- `uds` (`net`, `hio_posix/uds`, ikkala backend `uds` ham birga yoqiladi): `UdsDriver` amalga oshirishi, `AF_UNIX` yo'llar va abstrakt soketlar orqali asinxron ulanish qabul-yuborish
- `fs` (`hio_posix/fs`, `hio_linux_sys/fs`, ikkala backend `fs` ham birga yoqiladi): `LinuxFile`, `FsDriver` aniq nuqta o'qish-yozish, `O_DIRECT`, `fsync`/`fdatasync`, oldindan ajratish va katalog boshqaruvi
- `signal` (`hio_posix/signal`, `hio_linux_sys/signal`, ikkala backend `signal` ham birga yoqiladi): `SignalDriver`, `LinuxSignal`; ikkala backend umumiy `sigaction` protsessori va uyg'otish deskriptor sloti
- `shm` (`hio_linux_sys/shm`, ikkala backend `shm` ham birga yoqiladi): `ShmDriver` va `LinuxShm`
- `proc` (`hio_linux_sys/proc`, ikkala backend `proc` ham birga yoqiladi): `ProcSpawnDriver`, `proc_spawn` va `proc_kill`
- `tty` (`hio_posix/tty`, ikkala backend `tty` ham birga yoqiladi): `TtyDriver` va `PosixRawGuard`
- `watch` (`hio_linux_sys/watch`, ikkala backend `watch` ham birga yoqiladi): `WatchDriver`, katalog kuzatuvi, jarayon yakunlanishini kutish, xom deskriptorni kutish va `LinuxMountWatch` / `LinuxMountWatchHandle`

Kamida `uring` yoki `poll` dan biri kerak, aks holda Linux maqsadi uchun kompilyatsiya muvaffaqiyatsiz bo'ladi. `fs` va `tcp` ni bir vaqtda yoqishda, `LinuxDriver` qo'shimcha `SendFileDriver` ni implementatsiya qiladi: `io_uring` pipe havuzi orqali `splice` ishlatadi, `epoll` `sendfile` dan foydalanadi.

## Fayl tuzilishi

Ushbu crate faqat backend tanlash va portativ handle qatlamini saqlaydi, ikkala hodisa siklining implementatsiyasi alohida backend crate'larda joylashgan.

- `src/lib.rs`: modul tuzilishi, xususiyat gate'lari va crate ildizidagi ochiq eksport.
- `src/tune.rs`: P/E yadro turlari va energo samarali yadrolar ro'yxati, cgroup CPU kvotasi, past quvvat holati va NUMA lokal bog'lash aniqlashi.
- `src/select/mod.rs`: `LinuxBackend` tanlash, bir martalik aniqlash, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` va har bir tutqich enumi uchun shartnomani o'tkazib berish; `forward!`, `forward_pair!`, `forward_async_triple!` kabi deklarativ makrolar variant bo'yicha o'tkazib berish implementatsiyasini generatsiya qiladi.
- `src/select/cache.rs`: jarayon darajasidagi `io_uring` mavjudlik uch holatli keshi (noma'lum, mavjud, mavjud emas), har bir ish yadrosi bir xil aniqlash xulosasini ulashadi.
- `src/select/fut.rs`: backend bo'yicha to'g'ridan-to'g'ri future tashlash, korutina qatlamini qo'shmaslik, qo'shimcha polling va takroriy holat mashinasini yechib tashlash.
- `src/select/net.rs`: ikkala backend uchun umumiy `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw`, hamda `LinuxSock` da kalit orqali `AsKtlsFd` o'rnatish.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Har bir haydovchi shartnomasini joriy backend bo'yicha `io_uring` yoki `epoll` ga oldiradi.
- Topologiya, soat, signal dvijoki, kataklarni ommaviy skanerlash, jarayonlarni keltirib chiqarish, umumiylashtirilgan xotira, fayllarni kuzatish va yadro TLS hio_linux_sys tomonidan amalga oshiriladi; crate ildizi faqat `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` va kTLS interfeyslarini qayta eksport qiladi.
- `io_uring` tugash turlidagi implementatsiya (yadro ABI, halqa, bekor qilish, uyg'otish, soketlar, bufer halqasi va fayl primitivlari) [hio_uring](https://docs.rs/hio_uring) da joylashgan.
- `epoll` tayyorlik turlidagi implementatsiya [hio_epoll](https://docs.rs/hio_epoll) da joylashgan.
- `examples/wake_cancel.rs`: potoklar orasida uyg'otish, asinxron nop va timeout buffer qaytarish demo.

## Ishlatish va interfeys

Quyida keltirilgan to'liq ishlatish mumkin bo'lgan misol `examples/wake_cancel.rs` ga mos keladi:

```rust
//! Bitta Linux hodisa sikli ustida aralash uyg'otish, asinxron noop va muddati o'tgan bufer qaytarish.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// io_uring sikli.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Ishlatish namoyishi.
  pub fn run() -> io::Result<()> {
    // Xom noop va muddat sloti faqat tugash turlidagi backendda mavjud.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Oddiy tizim potoki halqa ushlab turmaydi, shuning uchun faqat hodisa sonini oshiradi.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asinxron noop xuddi shu sikl orqali bajariladi.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Muddat bufer tirik qoldiradi, muddati o'tgach o'z holicha qaytariladi.
    let mut timeout = pin!(uring(&driver).timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Backend tanlash

- `LinuxBackend::Auto` standart ravishda avtomatik aniqlaydi: muhit o'zgaruvchisi `HIO_LINUX_BACKEND` birinchi navbatda, so'ng `/proc/sys/kernel/io_uring_disabled` o'qiladi, oxirg'ida bitta real `io_uring_setup` orqali tasdiqlanadi; muvaffaqiyatli yaratilgan halqa to'g'ridan-to'g'ri ishga qo'yiladi, qo'shimcha aniqlash halqasi yaratilmaydi.
- `HIO_LINUX_BACKEND` `auto`, `uring`, `io_uring`, `epoll` va `poll` qiymatlarini qabul qiladi, boshqa qiymatlar uchun `InvalidInput` qaytariladi.
- `LinuxDriver::with_backend` orqali backendni aniq ko'rsatish mumkin; kompilyatsiya qilinmagan backend so'roviga `Unsupported` qaytariladi.
- `LinuxDriver::backend` haqiqatan ishlatilayotgan `IoUring` yoki `Epoll` ni qaytaradi.
- `LinuxPlatform::new_driver` `LinuxDriver::new` ga teng, avtomatik rejim ishlatiladi.

### Asosiy driver va inter-yadro uyg'otish

- `LinuxPlatform` `Platform` ni implementatsiya qiladi, `new_driver` orqali joriy potokka bog'langan `Rc<LinuxDriver>` va potoklar orasida uzatiladigan `LinuxWake` ni yaratadi.
- `LinuxDriver` `IoDriver` ni (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) amalga oshiradi hamda `cfg`, `live_slot_cnt`, `as_uring` va `as_epoll` ni taqdim etadi. Yakunlovchi usullar va halqa kuzatuv usullari (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) muayyan siklga tegishli bo'lib, `as_uring()` orqali `UringDriver` olingach chaqiriladi.
- `LinuxWake` `RemoteWake` ni implementatsiya qiladi, `wake` oddiy potoklar uchun, `wake_from_core` chaqiruvchi potok haydovchini ushlab turib ikkala uch ham `io_uring` bo'lsa xabar halqasi orqali to'g'ridan-to'g'ri yetkazishga afzallik beradi, aks holda `eventfd` ga orqaga qaytadi.

### Topologiya aniqlash va soat

- `LinuxTopo` `Topology` ni implementatsiya qiladi, tizim CPU, NUMA tugunlari, giperthrading guruhlari va cpuset/cgroup cheklovlarni o'qib, yadro affinlash bog'lashini taqdim etadi.
- `LinuxClock` `Clock` ni implementatsiya qiladi, `mono_now_ns` monoton nanosekund vaqt belgisini qaytaradi.
- `platform::IS_NATIVE` joriy build Linux platformasiga yo'naltirilganligini ko'rsatadi.

### Universal soket va mustahamlashgan fayl jadvali

`net` xususiyati yoqilishi shart.

- `UnboundSock` aniq hodisa sikliga bog'lanmagan quvvat soket deskriptorini o'raydi (`AsRawFd` va `AsFd` ni implementatsiya qiladi, `domain` / `sock_type` orqali protokoli oilasi va turini ko'rish mumkin), `sock_adopt` orqali maqsad yadrosiga ko'chirish mumkin.
- `LinuxSock` `io_uring` yoki `epoll` variantlaridan tashkil topadi, `raw_fd`, `domain`, `sock_type` va `detach_fd` ni taqdim etadi; `io_uring` varianti doimiy fayl o'rni indeksi `fixed_idx` ga ega, ega huquqini bekor qilganda slot avtomatik ro'yxatdan o'tkaziladi va deskriptor yopiladi.
- `LinuxBufPool`, `LinuxManagedBuf` va `LinuxManagedBufRaw` sahifa arenasida boshqariladigan qabul buferlarini taqdim etadi; `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` va `mapped_byte_cnt` ni kuzatadi, shuningdek to'g'ridan-to'g'ri `alloc` orqali bir bufer ijaraga olish mumkin (`IoResult` qaytariladi); `tcp` birga yoqilganda `io_uring` variantida qo'shimcha ravishda `pbuf_active`, `pbuf_inc` va `enobuf_cnt` mavjud bo'lib, bu uchta kuzatuv `epoll` puflarida `None` qaytaradi (tayyorlik backendida provided buffer ring yo'q), yakunlovchi puf esa doim aniq qiymat qaytaradi; `epoll` varianti yadro baytlar ko'rsatmasi orqali ehtiyoj bo'yicha ijaraga olinadi.
- `LinuxDriver` ning ikkala backend ham `NetDriver` ni implementatsiya qiladi (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, standart `sock_drop`); doimiy fayl jadvali kuzatuvi (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll` ostida nol qaytaradi.

### TCP transfer va yadro shifrlash

- `tcp` xususiyati yoqilgach, `LinuxDriver` `TcpDriver` ni implementatsiya qiladi, `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO ulanishni qo'llaydi), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` va `tcp_shutdown` ni o'z ichiga oladi.
- `tcp` va `ktls` bir vaqtda yoqilganda, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` konstantalari hamda `TlsCryptoInfo` turkumidagi tuzilmalar eksport qilinadi. `LinuxSock` ning `AsKtlsFd` implementatsiyasi `ktls_supported` orqali `probe_kernel_tls` ning keshlangan natijasini bildiradi; `install_ktls` esa `install_ktls_stream` orqali oqim bo'lmagan deskriptorlarni rad etgach, uzatish va qabul qilish kalitlarini kiritadi.

### UDP to'plamlash va segment birlashtirish

`udp` xususiyati yoqilishi shart.

- `LinuxDriver` `UdpDriver` ni amalga oshiradi; unga sinxron sozlamalar (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asinxron yakka paket hamda ommaviy qabul-uzatish (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) va to'sib qo'yilmagan tezkor yo'llar (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) kiradi.
- Bir ommaviy yuborishdagi yuqori chegarani ommaviy yuborish sig'imi belgilaydi; GSO yakka paketining yuklama yuqori chegarasi protokollar oilasiga qarab IPv4 uchun 65507 bayt / asl IPv6 uchun 65487 baytgacha kamayadi (`gso_max_seg` tekshiruvi muvaffaqiyatsiz bo'lsa yoki darajasi pasaytirilsa, 1 qaytariladi); yadro `UDP_SEGMENT`ni qo'llab-quvvatlamasa yoki chegaradan oshish xatosi yuz bersa, paket avtomatik ravishda bo'linadi yoki `sendmmsg` yo'liga o'tkazilib yuboriladi.

### Unix domen soketlari

`uds` xususiyati yoqilishi shart.

- `LinuxDriver` `UdsDriver` ni implementatsiya qiladi, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` va `uds_shutdown` ni taqdim etadi, yo'l va abstrakt namespace soketlarini qo'llaydi.

### Fayl operatsiyalari va nol-copy yuborish

- `fs` xususiyati yoqilgach `LinuxFile` (`raw_fd` va `AsRawFd`) eksport qilinadi, `LinuxDriver` `FsDriver` ni implementatsiya qiladi: `Cap::direct_io` haqiqiy bo'lganda, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` da `SyncMode::Data` va `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` orqali, `epoll` da mos ravishda `fdatasync`, `SyncMode::Full` `fsync` orqali), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standart `file_drop`, shuningdek `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `fs` va `tcp` ni bir vaqtda yoqishda, `LinuxDriver` `SendFileDriver::send_file_raw` ni implementatsiya qiladi: `io_uring` yadro ichidagi jujli pipe'larni keshga oladi va `splice` orqali fayl oralig'ini oqim soketiga asinxron ko'chiradi, `epoll` xuddi shunday nol nusxalash yuborishni `sendfile(2)` orqali bajaradi.
- `io_uring` doimiy buferlarni qo'llab-quvvatlaydi: `register_buf_li` `IoSliceRaw` ro'yxati orqali `IORING_REGISTER_BUFFERS` ni ro'yxatga oladi, `file_read_fixed_at` va `file_write_fixed_at` slot indeksi bo'yicha `READ_FIXED` / `WRITE_FIXED` dan foydalanadi, har bir uzatishdagi sahifa qulflash xarajatini yo'qotadi; `unregister_buf_li` ro'yxatdan chiqaradi, haydovchi bekor qilinganda halqa yopilishidan oldin avtomatik ro'yxatdan chiqariladi.
- `register_buf_li` `unsafe` usul: ro'yxatga olish davomida bufer manzili va uzunligi faol bo'lishi shart, ozod qilish yoki qayta ajratish mumkin emas. `epoll` backendida doimiy bufer jadvali yo'q, ro'yxatga olish `Unsupported` qaytaradi, ro'yxatdan chiqarish bo'sh amaliyot.

### Linux bo'lmagan cross-build

Linux bo'lmagan maqsadlarda haydovchi, tarmoq va fayl turlari eksport qilinmaydi, crate tana qismi bo'sh, bu yuqori darajadagi ish maydoni macOS, Windows va boshqa muhitlarda kross-platform kompilyatsiya va tekshiruvni amalga oshirishini ta'minlaydi.

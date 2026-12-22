[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio ish vaqtining Windows orqasi, MSVC asboblar zanjiriga moʻljallangan, toʻgʻridan-toʻgʻri toʻliq portlar va Windows 11 `IoRing` asosida amalga oshirilgan, yadro bajaruv aylanishiga protsessor guruhi topologiyasi, xuddalar orqali uygʻotish, TCP, UDP, Unix soha soketlari va fayl primitivlarini taqdim etadi.

Windows toʻliq portlari hodisalar turini farqlamaydi, bitta kutish davomida bir nechta toʻliq yozuvni bir vaqtda yigʻish mumkin. `hio_win` har bir aylanish uchun birgalik darajasi 1 boʻlgan xususiy port yaratadi, topshirish, yigʻish va uygʻotishni bitta xuddaga toʻplaydi; mantiqiy protsessorlar soni 64 tadan oshganda, moslashuv protsessor guruhi kodi asosida kodlanadi. Fayl qatlami Windows 11 da `IoRing` toʻliq hodisalarini `NtAssociateWaitCompletionPacket` orqali shu portga yoʻnaladi, eski yadro va qoʻllab-quvvatlanmagan amallar Overlapped ga qaytariladi.

## Asosiy xususiyatlar

- Koʻp protsessor guruhlari: `WinTopo` `GetLogicalProcessorInformationEx` orqali protsessor yadrolari, NUMA tarmoqlari va guruh moslashuvini oʻqiydi, `GetProcessGroupAffinity` yordamida jarayon uchun ishlaydigan protsessorlarni filtrlaydi; CPU identifikatori `guruh_no << 6 | guruhdagi_bit` shaklida kodlanadi, joylashtirganda `SetThreadGroupAffinity` chaqiriladi.
- Nol ajratish toʻliq slotlari: har bir davom etayotgan amal bitta 64 baytli, kesh satriga moslangan slotni egallaydi, dastlabki 32 bayt aniq 64 bitli `OVERLAPPED`ni qamrab oladi, yadro qaytaradigan manzil shu slot manzili; 4KB sahifa asosiy manzil keshi manzildi slotga qayta tahlil qiladi, tashqi yoki muddati oʻtgan manzillar bekor qilinadi va ishora olinmaydi. Bitta `GetQueuedCompletionStatusEx` eng koʻpi bilan 256 yozuv yigʻadi.
- Tizim chaqiruvlarsiz uygʻotish: `WinWake` ishlayotgan, xabar berilgan, boʻsh holatdagi uch holatli umumiy belgi orqali yuboruvchi va maqsad aylanishini moslashtiradi; maqsad aylanish ishlayotgan yoki kutyotgan xabar mavjud boʻlsa faqat atom belgi oʻzgartiriladi, faqat maqsad boʻsh holatga oʻtganda `PostQueuedCompletionStatus` orqali uygʻotish yozuvi yuboriladi.
- Kengaytirilgan koʻrsatkichlarning kechikishli tahlili: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` har bir manzil oilasi boʻyicha har bir aylanish ichida bir marta soʻraladi va natija keshga saqlanadi, xato boʻlsa ham keshga saqlanadi. Boshlanishda `XP1_IFS_HANDLES` yordamida har bir manzil oilasi tekshiriladi, qoʻllab-quvvatlanadigan boʻlsa `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` va `FILE_SKIP_SET_EVENT_ON_HANDLE` belgilanadi, sinxron toʻliq boʻlish yozuvni yubormaydi.
- Boshqariladigan qabul qilish: `tcp_recv_managed` avval nol baytli `WSARecv` orqali oʻqish mumkinligini kutadi, bufer band qilmaydi; soʻngra `FIONREAD` orqali oʻqiladigan baytlar sonini oʻqiydi, tavsiyaga koʻra eng yaqin oʻlcham sinfini ijaraga oladi va bir marta oʻqib oladi.
- UDP boʻlinishi va birlashtirishi: `UDP_SEND_MSG_SIZE` yuborish tomonidagi boʻlinishni (USO) taqdim etadi, bir marta eng koʻpi bilan 512 boʻlim, IPv4 yuklama yuqori chegarasi 65507 bayt, IPv6 uchun 65487 bayt; `UDP_RECV_MAX_COALESCED_SIZE` qabul tomonidagi birlashtirishni (URO) yoqadi, `UDP_COALESCED_INFO` va trafik toifasi `WSAMSG` boshqaruv buferidan chegaralarni tekshirib dekodlanadi. Soket qabul qilishda `SIO_UDP_CONNRESET` orqali ICMP port yetishmasligi xatoliklarini bildirish oʻchiriladi.
- Unix soha soketlari: Windows 10 dan boshlab `AF_UNIX` oqim soketlari, yoʻl UTF-8 kodlanadi va NUL bilan tugaydi, boʻsh yoʻl, abstrakt nom, ichki NUL va juda uzun yoʻllar rad etiladi; mijoz ulanishdan oldin uch baytli boʻsh manzil bogʻlanadi. `WSAEADDRINUSE` da faqat hali ham qayta tahlil nuqtasi boʻlib qolgan va sinov ulanishi `WSAECONNREFUSED` qaytarayotgan eskirgan soket fayllari oʻchiriladi.
- Fayl va katalog primitivlari: Windows 11 da `IoRing` oʻrnatilgan oʻqish-yozish va yangilanishni bajaradi, qoʻshish yozuvi, metadata amallari va eski yadro Overlapped orqali amalga oshiriladi; ochish vaqti oʻtgan yoʻli, uzunlikni oʻzgartirish, katalog roʻyxatini olish kabi bloklovchi chaqiruvlar birinchi foydalanishda ishga tushirilgan bitta xuddali `FsOffload` ga topshiriladi. `TransmitFile` fayl intervalini soketga yuboradi, bir marta yuqori chegarasi 0x7FFF_FFFE bayt.

## Xususiyatlar toʻsigʻi

| Xususiyat nomi | Birga yoqiladigan | Yangi imkoniyatlar |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Standart boʻsh xususiyat | Yoʻq | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | Yoʻq | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` amallari |
| `tcp` | `net` | `TcpDriver` amali, `AcceptEx`/`ConnectEx` ulanish, vektor qabul-yuborish, boshqariladigan paket qabul qilish |
| `udp` | `net` | `UdpDriver` amali, 64 paketli partiya qabul-yuborish, USO/URO, ECN |
| `uds` | `net` | `UdsDriver` amali, `AF_UNIX` yoʻl kodlashi va eskirgan yoʻlni qayta yigʻish |
| `fs` | Yoʻq | `WinFile`, `IoRingSummary`, `FsDriver` amallari, `IoRing` aniqlash va `FsOffload` |
| `signal` | Yoʻq | `WinSignal`, `SignalDriver` amallari, `simulate_ctrl_event` |

`fs` va `tcp` bir vaqtda yoqilganda, `WinDriver` qoʻshimcha ravishda `SendFileDriver` ni amalga oshiradi, `send_file_handle` va `send_file_raw` ni taqdim etadi, `TransmitFile` yordamida fayldan soketga oʻtkazishni bajaradi.

## Fayl joylashuvi

- `src/lib.rs`: modul tuzilishi, xususiyatlar toʻsigʻi va crate ildizidagi ochiq eksportlar.
- `src/error.rs`: `WinError` va `io::Error` ga oʻtish.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, slot jadvali, sahifa manzil keshi va toʻliq port yigʻish.
- `src/topo.rs`: `WinTopo`, protsessor guruhlari va NUMA aniqlash, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: uch holatli uygʻoq belgisi va `PostQueuedCompletionStatus` orqali uygʻotish, `WinWake` amali.
- `src/ioring.rs`: `IoRing` dinamik yuklash, `IoRingBridge`, `IoRingSummary` va kutish toʻliq paket bogʻlanishi.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock kengaytirish keshi va manzil kodlash.
- `src/tcp.rs`: `TcpDriver` amali, `AcceptEx`/`ConnectEx`, vektor qabul-yuborish, boshqariladigan paket qabul qilish va `TransmitFile`.
- `src/udp.rs`: `UdpDriver` amali, partiya qabul-yuborish, USO/URO boshqaruv xabarlari va paketma-paket qaytarish.
- `src/uds.rs`: `UdsDriver` amali, lokal manzil kodlashi va eskirgan yoʻlni qayta yigʻish.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` va Overlapped fayl primitivlari.
- `src/signal.rs`: konsol hodisalar obunasi va `WinSignal`.
- `examples/wake_cancel.rs`: xuddalar orqali uygʻotish, yordamchi boʻshatish, vaqtincha topshirish va boʻsh slot qayta yigʻish namoyishi.

## Ishlatish va interfeys

Quyidagi toʻliq ishlaydigan namuna `examples/wake_cancel.rs` ga mos keladi:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one Windows loop.

#[cfg(target_os = "windows")]
use std::io;

#[cfg(target_os = "windows")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};
  use hio_win::{AuxDrain, WinClock, WinPlatform, WinTopo, mono_now_ns};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = WinPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Windows addresses at most 64 CPUs per processor group, so placement uses
    // the group-aware affinity the topology encoded into the CPU identifier.
    WinTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = WinPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = WinClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel record, so the sender keeps
    // ringing until one wake record was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake record must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // No operation is staged for the kernel, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation returns every slot and abandoned payload.
    driver.reclaim_idle();
    assert_eq!(driver.live_slot_cnt(), 0, "every slot must be released");
    assert_eq!(driver.orphan_cnt(), 0, "no abandoned future may remain");
    Ok(())
  }
}

#[cfg(target_os = "windows")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "windows"))]
fn main() {}
```

### Asosiy haydovchi va xuddalar orqali uygʻotish

- `WinPlatform` `Platform` ni amalga oshiradi, `probe_topo` `WinTopo` ni qaytaradi, `new_driver` joriy xudda bogʻlangan `Rc<WinDriver>` va xuddalar orqali uzatish mumkin boʻlgan `WinWake` ni yaratadi; `WinDriver::new` ekvivalent sifatida ishlatiladi.
- `WinDriver` `IoDriver` ni amalga oshiradi: `flush_submit` avval yordamchi manbalarni va signal yetkazuvlarni boʻshatadi, `fs` yoqilganda halqa navbatini ham tozalaydi; `submit_wait(None)` toʻliqlik, uygʻotish yoki signalni kutadi, `Some(d)` kutish vaqtini cheklaydi, nol vaqt faqat bitta bloklovmas yigʻishni bajaradi; `reclaim_idle` boʻsh slot sahifalari, yetim yuk va muddati oʻtgan zaif ivichlarni qayta yigʻadi; qoʻshimcha ravishda `has_dirty_reclaim`, `raw_poll_handle` va `local_wake` taqdim etiladi.
- `WinDriver` oʻzida `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` va `nop_with_buf` ni saqlaydi; `net` yoqilgandan soʻng `wsa_ext_query_cnt` taqdim etiladi.
- `AuxDrain::drain` joriy davrda qayta ishlangan bandlar sonini qaytaradi. `submit_wait` yadro ichiga kirishdan oldin va qaytib kelgandan keyin roʻyxatga olingan manbalarni bir martadan boʻshatadi, shuning uchun asosiy xudda qoʻshiladigan bandlar taymer kutmaydi, boshqa xuddalardan qoʻshiladigan bandlar uygʻotish bilan birga keladi.
- `WinWake` `RemoteWake` ni amalga oshiradi, `wake` istalgan xudda chaqiriladi. Asos yopilgach chaqiruv boʻsh amalga aylanadi; maqsad aylanish ishlayotgan yoki kutyotgan xabar mavjud boʻlsa faqat umumiy belgi oʻzgartiriladi, maqsad boʻsh boʻlganda uygʻotish yozuvi yuboriladi. `post_cnt` haqiqiy yadro ichiga kirgan yetkazuvlar sonini hisoblaydi.

### Topologiya aniqlash va soat

- `WinTopo` `Topology` ni amalga oshiradi, protsessor yadrolarini, NUMA tarmoqlarini va protsessor guruhlarni oʻqiydi, jarayon uchun ishlaydigan guruhlarga koʻra filtrlaydi, `allowed_cpu_li` ni tarmoq, fizik yadro, raqam boʻyicha saralaydi. `pin_current` guruh moslashuvi yordamida joriy xuddani bogʻlaydi, `pin_verify` guruh raqami va niqobni oʻqib tekshiradi.
- `WinClock` `Clock` ni amalga oshiradi, `now_ns` va `mono_now_ns` ikkalasi ham samaradorlik hisoblagichini oʻqiydi; chastota faqat birinchi soʻrovda oʻqilib keshga saqlanadi, almashtirishda 128 bitli oʻrta qiymat ishlatiladi va ofisordan qochiladi.
- `platform` moduli faqat Windows yigʻishida mavjud, `IS_NATIVE` doim roʻy.

### Umumiy soketlar va buferlar

`net` xususiyati yoqilishi kerak.

- `UnboundSock` hali biror aylanishga tegishli boʻlmagan deskriptorni oʻrab oladi, `AsRawSocket` va `AsSocket` ni amalga oshiradi, `domain` va `sock_type` orqali protokol oilasi va turini koʻrish mumkin, xuddalar orqali qiymat boʻyicha koʻchirish mumkin.
- `WinSock` aylanish tomonidan qabul qilingan soket, `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` va `is_bound` ni taqdim etadi, `AsRawSocket` ni amalga oshiradi; `tcp` yoqilgandan soʻng qoʻshimcha ravishda `AsKtlsFd` ni amalga oshiradi. Destruktor qoshida avval shu asosdagi barcha davom etayotgan amallarni bekor qiladi, soʻng deskriptorni yopadi.
- `WinBufPool` `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` va `mapped_byte_cnt` ni taqdim etadi; `WinManagedBuf` `len`, `cap`, `is_empty`, `class`, `as_slice` ni taqdim etadi, `Deref<[u8]>` va `AsRef<[u8]>` ni amalga oshiradi.
- `WinDriver` `NetDriver` ni amalga oshiradi, `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` va `sock_close` ni taqdim etadi. Barcha soketlar qoplamali, meros olinmas ushda ochiladi va bloklovmasga sozlanadi; qabul qilishda shu aylanish portiga bogʻlanadi, `SockCfg` asosida manzil qayta ishlash, `TCP_NODELAY`, qabul-yuborish buferlari va `IPV6_V6ONLY` qoʻllanadi.

### TCP transporti

- `tcp` xususiyati yoqilgandan soʻng, `WinDriver` `TcpDriver` ni amalga oshiradi: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` va `tcp_shutdown`.
- `tcp_accept_unbound` `AcceptEx` orqali qabul qiladi, yangi deskriptor port tashqarisida ochiladi, avval boshqa yadroga koʻchirilgach qabul qilish mumkin; `tcp_connect` va `tcp_connect_with` `ConnectEx` orqali ulanish yaratadi, ikkinchisi birinchi paketni qoʻl berish bilan birga yuboradi.
- Vektor qabul-yuborish 16 ta inline `WSABUF` chegarasi bilan cheklanadi, oshganda toʻplamga koʻchiriladi; `tcp_send_zc` `tcp_send` bilan bir xil, qoplamali yuborish oʻzi chaqiruvchi buferini qayta nusxalamaydi.
- `tcp_recv_managed` nol baytli `WSARecv` orqali oʻqish mumkinligini kutadi, `FIONREAD` ni oʻqigach, tavsiyaga koʻra eng kichik oʻlchamdagi havuz blokini ijaraga oladi; maʼlumot boshqa oʻquvchi tomonidan olinganda havuz blokini qaytaradi va qayta kutadi.
- `fs` va `tcp` bir vaqtda yoqilganda, `WinDriver::send_file_handle` va `SendFileDriver::send_file_raw` `TransmitFile` yordamida blokma-blok oʻtkazadi, bir blok yuqori chegarasi 0x7FFF_FFFE bayt; fayl oldin tugaganda yuborilgan baytlar soni qaytariladi.

### UDP partiya ishlash va boʻlinish

`udp` xususiyati yoqilishi kerak.

- `WinDriver` `UdpDriver` ni amalga oshiradi, sinxron sozlamalar (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinxron yopum va partiya qabul-yuborish (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) hamda bloklovmas tezkor yoʻllar (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) ni oʻz ichiga oladi.
- Bir partiya yuqori chegarasi 64 ta datagram, boʻlingan yuborish eng koʻpi bilan 512 boʻlim. `gso_max_seg` `UDP_SEND_MSG_SIZE` ni oʻqib, taqdimotchi USO ni qoʻllab-quvvatlaydiganini aniqlaydi, qoʻllab-quvvatlasa butun yuklama byudjetini qaytaradi, aks holda 1 ni qaytaradi; boʻlinish qoʻllab-quvvatlanmas yoki chegara oshilganda avtomatik paketma-paket yuborishga qaytadi.
- `set_gro` `UDP_RECV_MAX_COALESCED_SIZE` orqali qabul tomonidagi birlashtirishni yoqadi; ishlatilmaydigan taqdimotchi shu sozlamani eʼtiborsiz qoldiradi. Qabul xabarlarning boshqaruv buferlari uzunlik va siljish boʻyicha bandma-band tekshiriladi, qisqarish yoki buzilishda dekodlash toʻxtatiladi.
- `set_tos_ecn` IPv4 uchun `IP_TOS` ni, IPv6 uchun `IPV6_TCLASS` ni yozadi; qabulchi `IP_RECVTOS` yoki `IPV6_RECVTCLASS` orqali qoʻshilgan trafik toifasi pastki ikki bitini ECN kod nuqtasi sifatida oladi.
- Datagram soket qabul qilishda `SIO_UDP_CONNRESET = FALSE` orqali ICMP port yetishmasligi keyingi qabulda `WSAECONNRESET` koʻrinishida paydo boʻlishi toʻsiladi; bir vaqtda `IP_RECVTOS` yoqiladi, IPv6 uchun qoʻshimcha ravishda `IPV6_RECVTCLASS` va `IP_RECVTOS` yoqiladi.

### Unix soha soketlari

`uds` xususiyati yoqilishi kerak.

- `WinDriver` `UdsDriver` ni amalga oshiradi, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` va `uds_shutdown` ni taqdim etadi.
- Yoʻl UTF-8 kodlash mumkin boʻlgan fayl tizimi yoʻli boʻlishi kerak; boʻsh yoʻl, birinchi bayti NUL boʻlgan abstrakt nom, ichki NUL va NUL tugatish bilan birga `sun_path` ga sigʻmaydigan uzunliklar rad etiladi.
- Windows `ConnectEx` uchun maqsad soketning avval lokal manzili boʻlishini talab qiladi, shuning uchun mijoz avval uch baytli boʻsh manzilni bogʻlaydi; `AcceptEx` har qabulda ikkala tomon toʻliq manzil saqlash joyi va hujjat talab qiladigan ortiqcha hajmni ajratib oladi.
- `uds_bind` `WSAEADDRINUSE` ga duch kelganda shu yozuvni tekshiradi: faqat hali ham qayta tahlil nuqtasi boʻlib qolgan va sinov ulanishi `WSAECONNREFUSED` qaytarayotgan soket fayli oʻchirilib qayta urinish qilinadi; faol dinovchi, oddiy fayl, katalog va simbolik havolalar oʻz oʻrnida qoladi.

### Fayl amallari va nol nusxali yuborish

`fs` xususiyati yoqilishi kerak.

- `WinFile` `AsRawHandle` va `Debug` ni amalga oshiradi. Asos `Rc<OwnedHandle>` koʻrinishida saqlanadi, har bir davom etayotgan amal oʻz nushasini ushlab turadi, future bekor qilinib qiymat tashlangandan soʻng ham oxirgi egasi tomonidan yopiladi.
- `WinDriver` `FsDriver` ni amalga oshiradi: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, shuningdek `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` va `file_write_at` imkoni boʻlsa `IoRing` ga topshiriladi, qoʻshish yozuvi va qoʻllab-quvvatlanmagan fayl asoslari Overlapped orqali amalga oshiriladi; `file_sync` avval halqa yangilanishini afzal qiladi, xato boʻlsa `FsOffload` ga topshiriladi; `file_set_len` va `file_alloc` `SetFileInformationByHandle` ning `FileEndOfFileInfo` va `FileAllocationInfo` orqali bajariladi, ikkinchisi faqat ajratilgan joyini kengaytiradi, kamaytirmaydi; `file_advise` maʼlumotni oʻzgartirmaydi, toʻgʻridan-toʻgʻri muvaffaqiyatni qaytaradi.
- `overlapped_read_at` va `overlapped_write_at` toʻliq port yoʻlida majburlanadi, qaytarish tarmogʻini halqa qoʻllab-quvvatlaydigan yadorda tekshirish osonligi uchun. `fs_offload_pending_cnt` va `fs_offload_orphan_cnt` tugallanmagan va bekor qilingan, lekin hali yigʻilmagan vazifalarni kuzatadi.
- `FsOffload` birinchi bloklovchi fayl chaqiruvida ishga tushadi, bitta xudda ochish, sinxronlash, uzunlikni oʻzgartirish, oldindan ajratish, metadata va katalog amallarini bajaradi; vazifalar kanal orqali yetkaziladi, yakuniy natija va bitta uygʻotish aylanishga qaytadi, aylanish tugaganda avval kanal yopiladi, soʻng xudda tugash kutiladi.
- `ioring_info` `Option<IoRingSummary>` ni qaytaradi, unda `version`, `sq_size`, `cq_size` hamda `can_read`, `can_write`, `can_flush`, `can_cancel` joriy halqani tavsiflaydi; `ioring_sentinel_cnt` va `ioring_cqe_cnt` uygʻotish yozuvlari va toʻliq bandlarni hisoblaydi. Halqa mavjud boʻlmasa barcha amallar Overlapped qaytarishda qoladi.

### Konsol signallari

`signal` xususiyati yoqilishi kerak.

- `WinSignal` konsol hodisalar obunasi asosidir, `WinDriver` `SignalDriver` ni amalga oshiradi: `signal_supported` `SignalSet::SHUTDOWN` ni qaytaradi, bu uzilish, chiqish, yopish, roʻyxatdan chiqarish va tugatishni qamrab oladi (`CTRL_CLOSE_EVENT` `SignalKind::Close` ga oʻtkaziladi, `SignalKind::Hangup` faqat Unix tomonidan taqdim etiladi, shu yerda qoʻllab-quvvatlanmaydi deb qaytariladi); `signal_open` soʻralgan toʻplamni tekshiradi, `signal_next` keyingi yetkazuvni kutadi. Asos faqat zaif ishora orqali tegishli aylanishni ushlab turadi, aylanish yoʻq qilingach chaqiruv xatoni qaytaradi; boshqa aylanish haydovchisi orqali shu asosdan foydalanish rad etiladi, `signal_close` idempotent ravishda obunani ozod qiladi. Yangi asos ochilishdan oldin tarixiy yetkazuvlar yigʻiladi, hodisalar u ustiga qayta oʻynatilmasligi taʼminlanadi.

### Windows boʻlmagan xaracha yigʻish

Windows boʻlmagan maqsadlar uchun haydovchi, tarmoq, fayl va signal modullari yigʻilmaydi, faqat `WinError` va `From<WinError> for io::Error` eksport qilinadi, `platform` moduli ham mavjud emas. Yuqori darajadagi ish maydoni shu sababli Linux, macOS va boshqa muhitlarda platformalararo yigʻish va tekshiruvni yakunlashi mumkin.

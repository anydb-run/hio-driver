# hio_bare

hio'ning bare-metal va unikernel backend'i. U operatsion tizim chaqiruvlarini platadagi kod ta'minlaydigan `BarePlatHook` bilan almashtiradi: monotonik soat, `wfi` orqali uzoq uyqu va yadroaro uzatmalar, shuningdek, blok qurilma va tarmoq kartasi uchun ikkita tugatish halqasi. Dyisklarni sanab chiqish, ulashni kuzatish, umumiy xotira, vazifa izolyatsiyasi, konsol va signallar kabi soha imkoniyatlari esa pluggable soha hook'lari orqali ulanadi — barcha qurilmalarni bitta interfeysga tiqib solish shart emas.

Driverlar faqat `core` va `alloc` ga bog'liq, `target_os = "none"` da to'g'ridan-to'g'ri kompilyatsiya qilinadi. Topshirishlar hali ham sikl tok tomonidan boshqariladi: runtime topshirish navbatidan deskriptorlarni oladi va qurilmaga dasturlaydi; qurilma yakunlanganda xokning yakuniy halqasiga `BareDoneItem` qayta yoziladi, xok esa faqat ajratmasdan, bloklamagan qulfsiz ustirish tomon amallarini bajaryadi. Sohaviy xoklar egalik yadroda sinxron ijro etiladi; qisqa vaqt platali qulfni ushlab turishi mumkin, lekin bloklay yoki uxlamasligi kerak.

## Asosiy xususiyatlar

- Ikkita topshirish halqasi va ikkita yakuniy halqa: blok qurilma va tarmoqa so'rovlari alohida navbatga turadi; platali kod navbat bo'yicha deskriptorlarni oladi, ustirish tomon esa slot kaliti bo'yicha yakunni qayta yozadi.
- Kerak bo'lganda o'sishdagi slot jadvali: driver ishga tushganda slot ajratilmaydi; sig'at birinchi yozuvda sahifa asosida `sq_cap` yuqori chegaragacha o'sadi, slot manzili deskriptorning butun hayot davri davomida barqaror bo'lib qoladi.
- Kod qayta ishlatishdan himoya: slot qo'yib yuborilganda kod oshadi; vazifa bekor qilingandan keyin kechikkan yakun kod mos kelmasligi sababli eskirgan yakun sifatida hisoblanadi va qayta ishlatilgan slotga tegmaydi.
- Yo'qotmasdan uyg'otish: uyg'onish kodi va tugatish hisobi bir `AtomicU64` ichiga yoziladi; bir martalik CAS orqali bildirishnoma qabul qilinib, avlod raqami oshiriladi. Uyqu oldidan ayni bir kritik sohada tekshiruv bajariladi, uzoq kutishda `wfi` bilan yadroaro uzatma qo'llanadi.
- Perpendikulyar xususiyatlar: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` har biri mustaqil; barchasi defolt holatda o'chiq bo'lib, istalgan kombinatsiya `aarch64-unknown-none` va `x86_64-unknown-none` ga kompilyatsiya qilinadi.
- Domen plug-in gilovlari: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` orqali `BareDriver::set_*_hook` yordamida oʻrnatiladi; gilov mavjud boʻlmasa, mos imkoniyat `Unsupported` qaytaradi, `cap()` ham shu imkoniyatni oʻchiradi.
- Dum tegishliligini tekshirish: mount kuzatuvchi va signal kuzatuvchi dumlari egalik identifikatorini olib yuradi; boshqa driverga berilganda `InvalidInput` qaytadi va tasodifan bog'liq bo'lmagan slotlarga ta'sir qilmaydi.
- Standart kutubxona boʻyicha bogʻliqlik yoʻq: tayanch ichki xatolar qoʻlda yozilgan `Display` ni amalga oshiradi va `hio_trait::IoError` ga aylantiriladi, qurilma asl holat kodi saqlanib qoladi; soha ilgaklari toʻgʻridan-toʻgʻri `IoResult` ni qaytaradi, ochiq interfeyslar ichki xato enumlarini ochib bermaydi.

## Xususiyat darvozalari

| Xususiyat nomi | Birga yoqiladi | Yangi imkoniyatlar |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Odatiy bo'sh | Yo'q | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` va `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Yo'q | `ShmDriver`, `BareShmRegion`, `BareShmHook` va tekislash konstantalari |
| `proc` | Yo'q | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` faqat qayta ishlatiladigan slot jadvali kerak bo'lgan bo'laklarda kiritiladi; `shm` va `proc` to'liq sohaga oid ilgaklar tomonidan bajariladi va bu bog'liqlikni jalb qilmaydi.

## Fayllar joylashuvi

| Fayl                     | Kontent                                                             |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Modullar eksporti va ochiq interfeys.                               |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` va portativ `BareNullHook`.         |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, deskriptorlar navbati va talab bo'yicha o'sadigan slot jadvali. |
| `src/future.rs`          | Yakunlashni kutuvchi operatsion vazifa: holat, doimiy uzunlikdagi natija, o'qish va yozish bufferi. |
| `src/error.rs`           | Ichki xato tasniflari va yakun holatini dekodlash.                  |
| `src/event_queue.rs`     | Mount, katalog va konsol uchun umumiy hodisa navbati.               |
| `src/op.rs`              | Deskriptor operatsiya kodlari, variant bitlari va yakun belgi bitlari. |
| `src/fs.rs`              | `FsDriver` implementatsiyasi va `BareFile`.                         |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` implementatsiyasi: to'plam katalog va hajm ma'lumotlari. |
| `src/net.rs`             | `NetDriver` implementatsiyasi, `BareSock`, `BareUnboundSock` va `BareBufPool`. |
| `src/watch.rs`           | `WatchDriver` implementatsiyasi, `BareDirWatch` va katalog hodisa navbati. |
| `src/mount.rs`           | `MountWatchDriver` implementatsiyasi, `BareMountWatch` va issiq ulash-hurilish hodisa navbati. |
| `src/shm.rs`             | `ShmDriver` implementatsiyasi va `BareShmRegion`.                   |
| `src/proc.rs`            | `ProcSpawnDriver` implementatsiyasi va chiqish holati so'rovi.       |
| `src/tty.rs`             | `TtyDriver` implementatsiyasi, `BareRawGuard` va konsol hodisa navbati. |
| `src/signal.rs`          | `SignalDriver` implementatsiyasi, `BareSignal` va ustirish bitmap uzatish. |
| `tests/bare_sim.rs`      | Deterministik simulatsiya: yakun kiritish, yadroaro ustirish, muddat o'tish va bekor qilish. |
| `tests/bare_ext_sim.rs`  | Sohaviy xok simulatsiyasi: hajm saralash, mount, umumiy sahifa, vazifa, konsol va signal. |

## Ishlatish va interfeys

Platali kod avval xokni implementatsiya qiladi, so'ng driverni sikl tokka topshiradi:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Platali xok iskeleti: har bir metod mos qurilmadan o'qiydi yoki unga dasturlaydi.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Platali taymerni o'qish
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // uyg'onish kodini qayta tekshirish, so'ng wfi yoki hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Yadroaro ustirishni qo'sha boshlash
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Kutilayotgan blok yakunlarini out_li ga o'tkazish
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Kutilayotgan tarmoqa yakunlarini out_li ga o'tkazish
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Sikl tok avval vaqtincha saqlangan deskriptorlarni tozalaydi, ular bilan qurilmaga dasturlaydi, so'ng yakun yoki yadroaro uyg'onishni kutadi.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // item_li[..n] bilan blok qurilmaga dasturlash.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` `Arc<dyn BarePlatHook>` ni qabul qiladi; platali kod ustirish kiritish uchun bir xil xokning duminini saqlab qoladi, sikl tok esa `Rc<BareDriver>` ni ushlab turishda davom etadi.

### Driver

- `new` / `new_on`: `DriverCfg` bo'yicha driver va uyg'onish duminini yaratadi; mantiqiy protsessor defolt nol.
- `with_shared_hook`: umumiy xok bilan driver yaratadi; platali tomon uchun ustirish kirish nuqtasini saqlab qolish qulay.
- `now_ns`: platali monoton soatni o'qiydi; `Clock` talabini ham qondiradi.
- `flush_submit`: vaqtincha deskriptorlarni olinadigan topshirish navbatiga o'tkazadi; `submit_all` yolg'on bo'lganda har safarda ko'pi bilan 32 tasi o'tkaziladi.
- `drain_blk_submit_li` / `drain_net_submit_li`: qurilma turiga ko'ra deskriptorlarni olib chiqadi; yozilgan sonni qaytadi.
- `submit_wait`: avval topshiriq yuboriladi, keyin ikkita tugatish halqasi bo'shatiladi; tugatish bo'lmasa, vaqt chegarasi asosida `wfi` ga o'tiladi, yadroaro uzatma orqali uyg'onilganda nol qaytariladi.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: ish jarayonidagi slotlar, eskirgan tugallanishlar, bekor qilingandan keyin tugallanish tomonidan bo'shatilgan yetimlar, vaqtincha saqlangan deskriptorlar va olinishi kutilayotgan deskriptorlar hisoblagichlari.
- `local_wake`: ushbu siklga qaratilgan `BareWake` ni qaytadi.
- `BareQueue` blok qurilmalari va tarmoq yuborish navbatlarini farqlaydi; `slot_leak_cnt` drayver yo'q qilinayotganda hali qaytarilmagan slotlar haqida xabar beradi, bu plata darajasidagi testlar sizib chiqishni tekshirishi uchun xizmat qiladi.

### Platforma va topologiya

- `BarePlatform<H>` `Platform` ni implementatsiya qiladi: `probe_topo` yadroli `BareTopo` qaytadi, `new_driver` `H::default()` bilan xokni quradi; ish vaqti parametrlari kerak bo'lgan platlar to'g'ridan-to'g'ri `BareDriver::new_on` dan foydalanadi.
- `BareTopo::new` (va `Default`) bir yadroli bir jinsli unumdorlik topologiyasini quradi, `with_cpu_li` plata bilan birga keladigan protsessorlar jadvalini qabul qiladi; `pin_current` joriy yadroni qayd etadi, `pin_verify` qaydni tekshiradi.
- `BareWake` `RemoteWake` ni amalga oshiradi: `wake` uyg'onish kodini oshirib, yadroaro uzatmani ishga tushiradi; `wake_from_core` manba yadro egasi yadro bilan bir xil bo'lsa, faqat bajarilishi kutilayotgan belgini qo'yadi va uzatmani ishga tushirmaydi.

### Fayl tizimi

`fs` yoqilganda `FsDriver` implementatsiya qilinadi; dum turi `BareFile`, `Cap::direct_io` rost.

- Ochish, o'qish, yozish, sinxronlashtirish, uzunlikni moslash, oldindan ajratish, kirish taklifi va yopish barcha blok topshirish navbatidan o'tadi; bufferlar va yo'llar yakunlanishgacha vazifa tomonidan saqlanadi.
- `file_stat` va `fs_stat` qurilma yozib qaytargan `FileStat` ni slot natija bufferidan nusxalaydi; natija bufferi doimiy 128 bayt.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` va `fs_sync_dir` faqat holatni qayta yozadi.
- `fs_read_dir` `Unsupported` qaytadi: katalog yozuvlari o'zgaruvchan uzunlikdagi nomlarga ega, doimiy deskriptor ABI ifodalay olmaydi; plat o'z yozuv formatini ishlatishi kerak.

### Tarmoqa

`net` yoqilganda `NetDriver` implementatsiya qilinadi.

- `sock_open` mos socket raqamini bo'laklaydi va tarmoqa topshirish navbatiga boshqaruv deskriptorini yuboradi; variant bitlari `op` modulida. `sock_adopt` bog'lanmagan dumni sikl egasi `BareSock` ga aylantiradi.
- `buf_pool_new` `BareBufPool` qaytadi; bo'laklar soni va har bo'lak bayt sonini yozadi. Bo'laklar soni yoki har bo'lak bayt soni nol bo'lsa rad etiladi. `ManagedBuf` `Vec<u8>`.
- `sock_close` tarmoqa yakuniy halqasidan o'tadi; yakunlangandan keyin dum qaytariladi.

### Kuzatuvchi

`watch` yoqilganda `WatchDriver` implementatsiya qilinadi.

- `dir_watch_open` yo'l va filtrlash bitlarini saqlaydi; bo'sh filtrlashni rad etadi. Plat sikl tokda katalog o'zgarishini oldingach `inject_dir_event` ni chaqiradi; driver hodisani lanches qiladi va mos vazifani uyg'onadi.
- Kuzatuvchi dum distruktorida o'z hodisalari va kuzatuvchilari tozalanadi; `dir_watch_close` chaqirilmagan bo'lsa ham qoldiqlar qolmaydi.
- `dir_watch_next` bir marta chaqirilganda shu kuzatuvning barcha hodisalarini olib ketadi; bir xil kuzatuvni bir vaqtda bir nechta vazifa kutishi mumkin, har bir kutuv alohida ro'yxatga olinadi, bekor qilish faqat o'zini olib tashlaydi va qolgan hodisalar bo'lmaydi.
- `dir_watch_close` idempotent; yopilgandan keyingi hodisalar tashlanadi, keyingi kutish `Closed` qaytadi.
- `proc_wait_exit` va `raw_fd_wait` tarmoq tugatish halqasidan o'tib, mos ravishda chiqish holatini hamda tayyorlik belgisini dekodlaydi; asl deskriptor kuzatuv handle'i `BareRawHandle` hisoblanadi. Qo'shimcha jarayon tugaganda plata tarmoq halqasiga `PROC_WAIT` tugatishini yuboradi, sinxron so'rov tarmog'i mavjud emas.

### Sohaviy xoklar

Sohaga oid ilgaklar drayver ichida `&'static dyn` ko'rinishida saqlanadi va `set_*_hook` orqali o'rnatiladi. O'rnatilmagan ilgaklar tegishli chaqiruvning `Unsupported` qaytarishiga olib keladi, `IoDriver::cap()` tegishli bitni tozalaydi; `CAP` konstantasi baribir kompilyatsiya vaqtidagi xususiyatlarni aks ettiradi. `BareNullHook` — platforma ilgaklarining to'liq bo'sh implementatsiyasi bo'lib, testlar va hali apparatga ulanmagan plata darajasidagi yuklash uchun xizmat qiladi.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` va `volume_info` `FsBulkDirDriver` ni qo'llab-quvvatlaydi; `mount_list` mount kuzatuvchi uchun boshlang'ich snopshot beradi. Katalog yozuvlari platali o'qish uchun hajm qatlami to'g'ridan-to'g'ri ishlab chiqadi; blok deskriptoridan o'tmaydi.
- `MountWatchDriver` (`watch`): `mount_watch_open` birinchi marta ochilganda g'aka orqali snapshot to'ldiradi; plaka `inject_mount_event` orqali issiq ulashni xabar beradi, haydovchi snapshot yangilaydi va barcha kutuvchi vazifalarni uyg'otadi, bir xil kuzatuv bir nechta parallel kutuvni qo'llab-quvvatlaydi. Bir kuzatuvda to'plangan hodisalar 8 tadan oshsa, ular bir `Overflow` ga qisqartiriladi, chaqiruvchi `mount_list` ni qayta o'qishi lozim. Rujsa egalik belgisini saqlaydi, boshqa haydovchiga berilsa `InvalidInput` qaytaradi.
- `BareShmHook` (`shm`): `shm_alloc` zahiralangan jismoniy sahifalar hovuzidan to'g'ridan-to'g'ri xaritalash bazaviy manzili va jismoniy handle'ni qaytaradi; drayver tekislash va uzunlikni tekshiradi, `BareShmRegion` yo'q qilinayotganda `shm_free` orqali kvotani qaytaradi. Odatiy tekislash 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` 16 KiB gacha (`BARE_SHM_ALIGN_MAX`) qo'llab-quvvatlaydi; `shm_from_raw` `shm_adopt` orqali o'tkazilgan hududni o'z zimmasiga oladi, odatiy holatda `Unsupported` qaytaradi.
- `BareProcHook` (`proc`): `spawn` pid va standart oqimlar kanali handle'ini qaytaradi, `signal` esa `ProcSignal` ni yuboradi; qo'shimcha jarayon tugaganda plata tarmoq halqasiga `PROC_WAIT` tugatishini yuboradi, uni `proc_wait_exit` `ProcExitStatus` sifatida dekodlaydi.
- `BareConsoleHook` (`tty`): `info` `TtyInfo` qaytaradi, `set_raw` almashishdan oldingi xom holatni qaytaradi; `BareRawGuard` yechilishida shu holatni aniq tiklaydi, xavfsiz jumlaklash mumkin. Plaka `inject_tty_event` orqali tugma bosilishini, to'xtatish tugmasini yoki oyna o'lchamining o'zgarishini xabar beradi, `tty_next_event` barcha kutuvchi vazifalarni uyg'otadi, bir xil konsol bir nechta parallel kutuvni qo'llab-quvvatlaydi; bitta hodisa yuqori chegarasi `BARE_TTY_EVENT_MAX`, hodisa turi `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): uzatmani qayta ishlash dasturi faqat atomar bit kartasidagi bitni qo'yadi, `take_pending` esa aylanma yadroda ularni bo'shatadi; driver har bir signalni uni so'ragan kuzatuvga qayd etib, vazifani uyg'otadi, takroriy signallar esa birlashtiriladi. `inject_signal` aylanma oqim tomonidan bevosita yuborish uchun xizmat qiladi. Kuzatuv handle'i ham egasini tekshiradi, tashqi handle'lar `InvalidInput` qaytaradi.

## Deskriptor ABI

`BareSubmitItem` `#[repr(C)]` 12 maydonli deskriptor (`_pad` aniq to'ldiruvchi maydon bilan); `slot_key` nol bo'lsa faqat boshqaruv qiladi, yakun qaytarilmaydi. `op` moduli barqaror operatsiya kodlarini beradi:

- Fayl operatsiyalari 1 dan 16 gacha, tarmoqa operatsiyalari 32 va 33, kuzatuv operatsiyalari 48 va 49.
- `flag` ochish variantlari, sinxronlashtirish darajasi, kirish taklifi yoki tayyor yo'nalishni olib yuradi; `handle` fayl, socket, kuzatuvchi yoki jarayon dumi; `off` va `arg0`, `arg1` siljitish va qo'shimcha skalyarlarni olib yuradi; `addr` va `len` kirishni, `out_addr` va `out_len` doimiy chiqishni tasvirlaydi.

`BareDoneItem` `#[repr(C)]` 16 baytlik yozuv: `slot_key` slotga ko'rsatadi; `res` baytlar soni, dum yoki manfiy holat; `flag` tayyor yoki chiqish belgisi. Manfiy holat `IoError` ga xaritalanadi; asl kod saqlanadi.

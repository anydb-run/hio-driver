# hio_fsblock

hio ready-asosli orqa tomonlar uchun umumiy bloklovchi fayl mexanizmi; Linux `epoll` va macOS `kqueue` orqali qayta ishlatiladi: kechiktirilgan ishga tushiriladigan yagona ishchi trada disk xavfsi, trada orali bekor qilish xavfsiz fayl sarlavhalari, shuningdek `FsDriver` va `FsExtDriver` ning umumiy amaliyoti.

Tayyorlik sikli oddiy fayllarni to'g'ridan-to'g'ri boshqara olmaydi, shuning uchun bloklanishi mumkin bo'lgan barcha chaqiruvlar disk xavfsi ishchi tradasiga topshiriladi. Mexanizmi bir joyda jamlanganidan so'ng, ikkala orqa tomon faqat voqea sikli va tayyorlik jadvalini saqlab qoldi, har birida alohida fayl tizimi kodini saqlab qolmadi.

## Asosiy xususiyatlar

- Disk havuzining kechiktirilgan ishga tushirilishi: `FsPool` yagona ishchi potokni faqat birinchi fayl operatsiyasida yaratadi; sof tarmoq sikllari disk potoklari va halqa xotirasini band qilmaydi.
- Drain kanalak: `FsPool` `hio_trait::AuxDrain` ni implement qiladi (`hio_posix::aux` orqali qayta eksport qilingan), tayyorlik sikli uxlashdan oldin tugallangan elementlarni bo'shatadi.
- Yagona kesh qatori halqa o'rni: Asosiy va ishchi trada ikkita 128 B tenglashtirilgan yagona ishlab chiqaruvchi/yagona iste'molchi halqa orqali vazifalar almashadi; `FsOp`, `SubJob` va `DoneJob` barchasi yagona kesh qatorida cheklangan.
- Bekor qilish xavfsiz sarlavha: `BlockFile` `Rc<OwnedFd>` orqali deskriptorni umumlashtiradi; kelajakda tashlab ketilganda ham yo'lga tushgan amaliyotlar deskriptorni mahkamlab qoladi, faqat so'nggi egaligi haqiqatan yopadi.
- Bufer tegishli yadroda qoladi: Yechilgan buferlarni [hio_slab](https://docs.rs/hio_slab) himoyasi bajarilganda yoki bekor qilinganda qayta tiklaydi va chiqaradi; tashlab qo'yilgan yuk slot yonida to'xtatib qo'yiladi va doimo uni yaratgan yadroda yo'q qilinadi.
- Birlashtirilgan fayl sharti: `FsBlockHost` orqa tomon sikli va disk xavfsini abstraktlaydi; `op` moduli generic open/read/write/sync/alloc/advise/stat, katalog amaliyotlari, hash o'qish-yozish, bayt diapazoni qulfi va havola amaliyotlarini amalga oshiradi.
- Qo'shib yozish semantikasi: Qo'shish sarlavhasi hash yozuvi `writev` orqali boradi; `O_APPEND` `pwritev` tufayli XNU da tashlab ketilmasligi va ofset parametri mavjud kontentni yopmasligi ta'minlanadi.
- Platforma farqlari ichki: `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` kabi Linux va Darwin farqlari `hio_posix` ning `cfg` tarmog'ida saqlanadi; bu paket faqat jadval tizimi va sarlavha hayotiy aylanishidan mas'ul.

## Xususiyatlar eshigi

| Xususiyat nomi | Birga yoqiladi | Yangi imkoniyatlar |
| ---------- | -------- | -------------------------------------------------------------- |
| Standart bo'sh xususiyat | Yo'q       | `FsPool`、`FsOp`、`FsFuture`、`FsOutcome`、`BlockFile`、`FsBlockHost`、`run_fd_blocking`、`detached_worker_cnt` |

Non-Unik maqsadlar hech qanday modulni kompilyatsiya qilmaydi; crate hali ham normal quriladi, bu butun ish joyi bo'yicha kesim tekshiruvini osonlashtiradi.

## Fayl joylashtirishi

- `src/lib.rs`: modullar tashkili va platforma eshigi.
- `src/pool.rs`: kechiktirilgan disk xavfsi, ikkita SPSC halqa, topshirish, bekor qilish, qayta tiklash va ishchi trada.
- `src/file.rs`: bekor qilish orali umumiy deskriptorni `BlockFile` sarlavhasi.
- `src/op/`: `FsBlockHost`, `file.rs` / `dir.rs` dagi generic `FsDriver`/`FsExtDriver` amallari, shuningdek `macros.rs` dagi `impl_fsblock_file!`, `fs_driver_impl!` va `fs_ext_driver_impl!`.

## Ishlatish va interfeys

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimal uyg'otish sarlavhasi: disk xavfsi amaliyotni tugatgandan keyin unga tegishli voqea siklini uyg'otish uchun ishlatiladi.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konstruksiya ishchi trada ishga tushiradi; keyingi fayl amaliyotlari ikkita SPSC halqaga yagona topshiriladi.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Disk xavfsi

`FsPool::start` yagona ishchi potokni ishga tushiradi; `submit` va `submit_batch` `FsFuture` qaytaradi, future tashlab yuborilsa amaldan voz kechiladi. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` va `worker_qos` ishlash holatini ko‘rsatadi, `reclaim_idle` bo‘sh slotlarni qayta tiklaydi.

### Fayl sarlavhasi

`BlockFile::from_owned_fd` deskriptorni o'raydi; `cloned_fd` yo'lga tushgan har bir amaliyot `Rc<OwnedFd>` ni bir tadanaydi; `detach_fd` yopishdan oldin deskriptorni chiqaradi; `belongs_to` sarlavha joriy driverga tegishli yoki yo'qini aniqlaydi.

### Driver amaliyotlari

`FsBlockHost` orqa sikl va disk puolini soyalashtiradi; `hio_fsblock::op` dagi `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` kabi generic funksiyalar so'rovlarni pog'onaga yuboradi va to'liq `FsDriver`/`FsExtDriver` implementatsiyalarini qaytaradi. `run_fd_blocking` closure'ga `Rc<OwnedFd>` ni ushlab turib ishchi parvoziga kirish imkonini beradi; `file_target` avval tutqich egalligini tekshiradi, so'ngra deskriptorni oladi.

`()` yoki `bool` qaytaruvchi amallar `run_blocking_unit_with` / `run_blocking_bool_with` orqali bajariladi (`run_fd_blocking_unit` / `run_fd_blocking_bool` ularning deskriptorli versiyalari): natija bajarilgan element bilan birga qaytariladi, natija sloti alohida ajratilmaydi.

Sochilgan o‘qish-yozish buferlarni to‘g‘ridan-to‘g‘ri havuzlashirilgan segmentlar jadvalida ajratadi; segmentlar jadvalidining tuzilishi yadro `iovec` tuzilishi bilan mos, qator sig‘imidan oshgan vektorlar uchun oraliq kesimlar jadvalidi tuzilmaydi.

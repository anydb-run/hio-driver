# hio_linux_sys

hio runtime'ining Linux'ga maxsus tizim primitivlari asosi, `io_uring` yakunlash turidagi backend va `epoll` tayyorlik turidagi backend tomonidan birga ishlatiladi: topologiya aniqlash, monoton soat, yadro TLS, katalogni massaviy skanerlash, jarayon yuritish, anonim umumiy xotira, signal dvigateli, hamda `inotify` va `pidfd` asosidagi fayl va jarayon kuzatuvi.

Ikkita Linux backend'ning yakunlash mexanizmi turlicha, lekin ostidagi tizim chaqirilishlari deyarli bir xil. Shu primitivlarni bir joyga to'plab, backend'da faqat voqea sikli va shartnoma bog'lanishlari saqlanadi, yadro farqlari `cfg` va xususiyat eshikchalari orqali ifodalanadi.

## Asosiy xususiyatlar

- Topologiya bir o'qishda to'liq o'qiladi: `probe_cpu_li` faqat yadro hisobotidagi yaqinlik maskasini va sysfs xususiyatlarini o'qiydi, konteyner cpuset va `taskset` cheklovlari tabiiy ravishda amalga kiradi; kichik va katta yadro, NUMA tugi va SMT xuddi yadro guruhi birga tahlil qilinadi, `LinuxTopo` va `LinuxClock` to'g'ridan-to'g'ri `Topology` va `Clock` ni amalga oshiradi.
- Yadroga bog'lash va soat ajratilgan: `pin_current` yaqinlik maskasini va xotira strategiyasini sozlaydi, `confine_current` potokni bir guruh CPU'da cheklaydi va jadval elastikligini saqlaydi, `pin_verify` joriy potok faqat maqsadli CPU'ga bog'langanini tekshiradi, `mono_now_ns` `CLOCK_MONOTONIC` nanosoni o'qiydi.
- Ядро TLS ядро ABI ни асл ҳолида мослаштиради: `TlsCryptoInfo` ва уч хил ёзув калити тузилмаси `linux/tls.h` дагидай байтма-байт жойлаштирилади, ўлчами, мувофиқлаштирилиши ва силжиши компиляция пайтидаги даъволар орқали текширилади, калит байтлари деструкторда `volatile` ёзув орқали нолга тўлдирилади. `probe_kernel_tls` жараён ичида аниқлаш натижасини бир марта кэшлайди; `install_ktls_stream` оқимли бўлмаган дескрипторни рад этгач `install_ktls_key` га ўтказилади, муваффақиятдан кейин имкон қадар `TLS_TX_ZEROCOPY` (ядрода `TLS_TX_ZEROCOPY_RO`, 5.19+) ва `TLS_RX_EXPECT_NO_PAD` (6.0+) белгилари ёқилади; эски ядроларда рад этилиш ўрнатишга таъсир қилмайди.
- Jarayon darajadagi signal dvigateli: `sigaction` qayta ishlovchisi faqat qulflamas avlod hisoblagichini oshiradi va ro'yxatga olingan uyg'otish deskriptoriga yozadi; `LinuxSignalState` avlodga ko'ra yetkazishni kutilayotgan bitga yopib qo'yadi, `0 -> 1` o'rnatish va `1 -> 0` tiklash bir jarayon qonuniyati bilan baham ko'radi.
- Каталогни бир ўтишда сканерлаш: `read_dir_bulk` бир каталог дескрипторида `getdents64` ни цикл қилади, ҳар бир элементнинг метамулоотатларини ўша дескриптордаги `statx` орқали тўлдиради; эски ядроларда `fstatat` га қайтади. Пакет буферлари поток-махсус воситаларда қайта ишлатилади ва фақат биринчи марта ажратилиб нолга тўлдирилади. `volume_info` фазо ва катта-кичик ҳарфларни бир хиллаштиришни `statfs` ҳамда `FS_IOC_GETFLAGS` орқали аниқлайди.
- Poygali emas jarayon yuritish: yo'l qidiruv, muhit birlashtirish, parametr kodlash, meros qilingan deskriptorlarni tekshirish va standart oqim ulashlari hammasi `fork` dan oldin bajariladi; farzand jarayon faqat asinxron signal xavfsiz tizim chaqirilishlaridan foydalanadi, `execve` muvaffaqiyatsizligi close-on-exec xatolik kanali orqali qaytariladi va farzand jarayon yig'iladi.
- Muhrlangan anonim umumiy xotira: `shm_create` `memfd_create` orqali ajratadi va `F_SEAL_SHRINK` bilan muhrlaydi, `/dev/shm` nom to'qnashuvi va qulash qoldiqlaridan saqlanadi; `shm_from_raw` egallikka o'tishdan oldin deskriptor yaroqliligini aniqlaydi.
- Бир дескрипторли кузатув: `LinuxDirWatch` фақат бир блокловсиз `inotify` дескриптори ва бир ядро watch идентификаторини сақлайди, воқеа номи дастлабки байтлар бўйича талқин қилинади; `open_pidfd` ва `reap_pidfd` фарзанд жараённинг тугашини `pidfd` орқали кутади, эски ядроларда эса `waitpid` га қайтилади. Бир хил дескриптордаги кўплаб кутишлар ҳар бири алоҳида рўйхатга олинади, бекор қилиш фақат шу сафарги рўйхатни бекор қилади; polling етакчилигини ўтказиш тугамаганда, рўйхатга олинган жетон асосида навбатдаги яшовчи кутишга ўтказилади.

## Xususiyat eshikchalari

| Xususiyat nomi    | Birga ochiladigan         | Yangi qobiliyatlar                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Демак, бўш хусусият | Йўқ              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) ва `topo` модули (топология, ядроларга боғлаш, `parse_cpu_list`, монотон соат) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Йўқ               | `ktls` модули: `SOL_TLS`, `TCP_ULP`, `TLS_*` константалари, ёзув калити тузилмалари, `probe_kernel_tls`, `install_ktls_stream` ва `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
`signal`  | `hio_posix/signal`、`hio_slab`、`parking_lot` | `LinuxSignal`、`LinuxSignalState` hamda qayta eksport qilingan `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Linux bo‘lmagan maqsadlar uchun hech qanday modul kompilyatsiya qilinmaydi, biroq crate baribir normal ishlab chiqariladi; bu butun ish maydoni bo‘ylab bo‘laklarni tekshirishni osonlashtiradi.

## Fayl joylashuvi

- `src/lib.rs`: modul tashkiloti va xususiyat eshikchalari.
- `src/topo.rs`: yaqinlik maskasi, sysfs’dagi katta va kichik yadro tahlili hamda NUMA, yadroga bog‘lash, bir martalik noldi ajratishli `parse_cpu_list`, joriy CPU, `LinuxTopo`, `LinuxClock` va `mono_now_ns`.
- `src/eventfd.rs`: ikkala Linux backend uchun umumiy uyg'otish hisoblagichini yaratish va bo'shatish.
- `src/volume.rs`: hajm blok geometriyasi va katta-kichik harflar birikkanligi aniqlash, massaviy katalog skanerlash va montaj snapshot'lar uchun umumiy.
- `src/ktls.rs`: yadro TLS doimiylari, yozuv kalitlari strukturalari, `probe_kernel_tls`, `install_ktls_stream` va `install_ktls_key` (`ktls` xususiyati).
- `src/signal.rs`: `sigaction` qayta ishlovchisi, uyg'otish deskriptor sloti, jarayon darajasidagi reyestri va signal qo'lli (`signal` xususiyati).
- `src/fs_bulk.rs`: `getdents64` massaviy skanerlash va `statx` metadateni (`fs` xususiyati).
- `src/proc.rs`: poygali emas `fork`/`execve` yuritish, deskriptor oq ro'yxati va signal yetkazish (`proc` xususiyati).
- `src/shm.rs`: `memfd` muhrlangan umumiy xotirani ajratish, import qilish va xaritalash (`shm` xususiyati).
- `src/watch.rs`: `inotify` katalogini kuzatish, `pidfd` jarayonining chiqishini kutish va raw deskriptorlarni polling qilish maskasi (`watch` xususiyati); `drive_dir_watch`, `wait_proc_exit` va `wait_raw_fd` ikkita Linux backendida qolgan kutish jarayonidagi yagona farqlarni jamlaydi.
- `src/mount.rs`: `/proc/self/mountinfo` snayperi, tartiblangan tafovutlar va `LinuxMountWatch` orqali ulanishlarni kuzatish (`watch` xususiyati).

## Ishlatish va interfeys

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Faqat yadro yaqinlik maskasi ruxsat etgan mantiqiy yadro qaytaradi, konteyner cpuset va taskset tabiiy ravishda amalga kiradi.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Joriy potokni bog'laydi va o'qib chiqish orqali tekshiradi.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monoton nanosekund soat, boshlanish nuqtasi ixtiyoriy, faqat xuddi shu soat o'qimlari bilan taqqoslanishi mumkin.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologiya va soat

`probe_cpu_li` ruxsat etgan mantiqiy yadro qaytaradi; `LinuxTopo` va `LinuxClock` mos ravishda `Topology` va `Clock` ni amalga oshiradi. `pin_current` potokni bog'laydi, `confine_current` potokni bir guruh yadroda cheklaydi va jadval elastikligini saqlaydi, `pin_verify` o'qib chiqish orqali tekshiradi.

### Yadro TLS

`TlsCryptoInfo` hamda uzatiladigan va qabul qilinadigan yozuv kalitlari `linux/tls.h` dagi joylashuvga muvofiq tuzilgan; `probe_kernel_tls` bir marta olingan tekshiruv natijasini keshda saqlaydi, `install_ktls_stream` esa avval oqim deskriptorini tekshiradi, so‘ng `install_ktls_key` kalitni soketga o‘rnatadi.

### Katalog va jarayon kuzatuvi

`LinuxDirWatch::open` `inotify` кузатувини яратади, `drain_event_li` воқеаларни дастлабки байтлар бўйича талқин қилади; `open_pidfd` ва `reap_pidfd` фарзанд жараённинг тугашини кутади, эски ядроларда эса `waitpid` га қайтилади. Polling да уярли дескрипторни кузатаётган дескриптор ёпилганда, уйғониш сигнали олинади ва ёпилган ҳолат қайтарилади; ядро кузатувини бекор қилиш ҳар қандай уйғониш колбэкидан олдин амалга оширилади, колбекда айни йўл учун кузатувни қайта очиш жорий бўлиб қолади.

### Umumiy xotira

`shm_create` `memfd_create` orqali ajratadi va `F_SEAL_SHRINK` bilan muhrlaydi, `shm_from_raw` deskriptorga o'tishdan oldin yaroqliligini tekshiradi.

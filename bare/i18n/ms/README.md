# hio_bare

Backend bare-metal dan unikernel hio. Ia menggantikan panggilan sistem operasi dengan `BarePlatHook` yang disediakan oleh kod peringkat papan: jam monotonik, tidur lama `wfi` dan gangguan antara teras, serta dua gelung penyelesaian untuk peranti blok dan kad rangkaian. Keupayaan domain seperti penyenaraian volum, pendengaran pemasangan, memori kongsi, pengasingan tugas, konsol dan isyarat disambungkan melalui cangkuk domain boleh pasang, tanpa perlu memasukkan semua peranti ke dalam antara muka yang sama.

Pemandu hanya bergantung pada `core` dan `alloc`, dan boleh dikompil terus pada `target_os = "none"`. Penyerahan tetap dikuasai oleh benang kitaran: ketika masa larian, deskriptor diambil daripada barisan penyerahan dan peranti diprogram; setelah peranti siap, `BareDoneItem` diisi semula ke dalam gelung siap hook, dan hook hanya melakukan operasi sisi gangguan tanpa peruntukan dan tanpa kunci penyekat. Hook domain dilaksanakan secara serentak pada nukleus pemilik, boleh memegang kunci aras papan seketika, tetapi tidak boleh menyekat atau tidur.

## Ciri teras

- Dua gelung penyerahan dan dua gelung siap: permintaan peranti blok dan rangkaian dikejar secara berasingan, kod aras papan mengambil deskriptor mengikut barisan, dan sisi gangguan mengisi semula siap mengikut kunci slot.
- Peningkatan jadual slot mengikut keperluan: pemandu tidak melarangkan slot semasa permulaan, keupayaan bertambah mengikut halaman bersama penulisan pertama sehingga had `sq_cap`, dan alamat slot kekal stabil sepanjang kitaran hidup deskriptor.
- Nombor jilid mencegah pemakaian semula: ketika slot dibebaskan, nombor jilid ditambah; siap yang lewat selepas pembatalan tugas dikira sebagai siap usang kerana nombor jilid tidak sepadan, dan tidak akan menepati slot yang telah dipakainya semula.
- Kebangkitan tanpa kehilangan: kod kebangkitan dan kiraan penyelesaian dimuatkan ke dalam satu `AtomicU64`, dengan satu CAS tunggal untuk menuntut pemberitahuan dan memajukan generasi; sebelum tidur, semakan dibuat dalam kawasan kritikal yang sama, manakala penantian lama menggunakan `wfi` bersama gangguan antara teras.
- Ciri ortogonal: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` masing-masing berdikari; semua dimatikan secara lalai, dan boleh digabungkan bebas untuk dikompil ke `aarch64-unknown-none` dan `x86_64-unknown-none`.
- Cangkuk domain boleh dilakapkan: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` dilakapkan melalui `BareDriver::set_*_hook`; apabila tiada cangkuk, keupayaan berkaitan akan mengembalikan `Unsupported`, dan `cap()` juga akan mematikan keupayaan tersebut.
- Pengesahan pemilikan pemegang: pemegang pemantau pendakapan dan pemantau isyarat membawa pengecam pemilik; apabila diserahkan kepada pemandu lain untuk digunakan, `InvalidInput` dikembalikan, dan tidak akan mengeserong slot tidak berkaitan.
- Tiada kebergantungan pada pustaka standard: ralat dalaman pemacu melaksanakan `Display` secara tulisan tangan dan menukarkannya kepada `hio_trait::IoError`, mengekalkan kod status asal peranti; hook domain secara langsung mengembalikan `IoResult`, antara muka awam tidak mendedahkan enum ralat dalaman.

## Gating ciri

| Nama ciri | Diaktifkan bersama | Keupayaan baharu |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Lalai kosong | Tiada | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` dan `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Tiada | `ShmDriver`, `BareShmRegion`, `BareShmHook` dan pemalar penjajaran |
| `proc` | Tiada | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` hanya diperkenalkan dalam hirisan yang memerlukan jadual slot boleh dikitar semula; `shm` dan `proc` dipikul sepenuhnya oleh cangkuk domain, tidak menarik masuk kebergantungan tersebut.

## Susunan fail

| Fail                     | Kandungan                                                            |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Eksport modul dan muka suruh awam.                                   |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` dan `BareNullHook` yang boleh dialihkan. |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, baris gilir deskriptor dan jadual slot yang berkembang mengikut keperluan. |
| `src/future.rs`          | Tugas operasi menunggu siap: status, hasil panjang tetap, penimbal baca dan penimbal tulis. |
| `src/error.rs`           | Pengelasan ralat dalaman dan penyahkodan status siap.                |
| `src/event_queue.rs`     | Barisan peristiwa dikongsi antara pendakapan, direktori dan konsol.  |
| `src/op.rs`              | Kod operasi deskriptor, bit pilihan dan bit tanda siap.              |
| `src/fs.rs`              | Pelaksanaan `FsDriver` dan `BareFile`.                               |
| `src/fs_bulk.rs`         | Pelaksanaan `FsBulkDirDriver`: direktori pukal dan maklumat jilid.   |
| `src/net.rs`             | Pelaksanaan `NetDriver`, `BareSock`, `BareUnboundSock` dan `BareBufPool`. |
| `src/watch.rs`           | Pelaksanaan `WatchDriver`, `BareDirWatch` dan barisan peristiwa direktori. |
| `src/mount.rs`           | Pelaksanaan `MountWatchDriver`, `BareMountWatch` dan barisan peristiwa penyisipan/pencabutan panas. |
| `src/shm.rs`             | Pelaksanaan `ShmDriver` dan `BareShmRegion`.                         |
| `src/proc.rs`            | Pelaksanaan `ProcSpawnDriver` dan pertanyaan status keluar.          |
| `src/tty.rs`             | Pelaksanaan `TtyDriver`, `BareRawGuard` dan barisan peristiwa konsol.|
| `src/signal.rs`          | Pelaksanaan `SignalDriver`, `BareSignal` dan penghantaran petak bit gangguan. |
| `tests/bare_sim.rs`      | Simulasi deterministik: penyuntikan siap, gangguan antaranukleus, tamat masa dan pembatalan. |
| `tests/bare_ext_sim.rs`  | Simulasi hook domain: pengenumerasi jilid, pendakapan, halaman perkongsian, tugas, konsol dan isyarat. |

## Penggunaan dan Muka Suruh

Kod aras papan terlebih dahulu melaksanakan hook, kemudian menyerahkan pemandu kepada benang kitaran:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Rangka hook aras papan: setiap kaedah membaca atau menggerakkan perkakasan sepadan.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Baca pemasa aras papan
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Sahkan semula nombor jilid pengaktifan, kemudian wfi atau hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Picu gangguan antaranukleus
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Alihkan siap blok yang tertunda ke out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Alihkan siap rangkaian yang tertunda ke out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Benang kitaran terlebih dahulu mengosongkan deskriptor bersemak, menggunakannya untuk memprogram peranti, kemudian menunggu siap atau pengaktifan antaranukleus.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Program peranti blok menggunakan item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` menerima `Arc<dyn BarePlatHook>`, kod aras papan boleh mengekalkan pemegang hook yang sama untuk penyuntikan gangguan, manakala benang kitaran terus memegang `Rc<BareDriver>`.

### Pemandu

- `new` / `new_on`: mewujudkan pemandu dan pemegang pengaktifan mengikut `DriverCfg`, pemproses logik lalai sifar.
- `with_shared_hook`: mewujudkan pemandu dengan hook berkongsi, memudahkan sisi aras papan mengekalkan laluan masuk gangguan.
- `now_ns`: membaca jam monoton aras papan, sekaligus memenuhi `Clock`.
- `flush_submit`: mengalihkan deskriptor bersemak ke barisan penyerahan yang boleh diambil; apabila `submit_all` palsu, setiap kali paling banyak 32 butir dialihkan.
- `drain_blk_submit_li` / `drain_net_submit_li`: mengeluarkan deskriptor mengikut kategori peranti, mengembalikan bilangan butir ditulis.
- `submit_wait`: hantar dahulu, kemudian kosongkan kedua-dua gelung penyelesaian; jika tiada penyelesaian, masuk ke `wfi` mengikut masa tamat, dan jika dibangunkan oleh gangguan antara teras, ia mengembalikan sifar.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: kiraan bagi slot dalam perjalanan, penyempurnaan lapuk, anak yatim yang dilepaskan oleh penyempurnaan selepas pembatalan, deskriptor sementara dan deskriptor yang menunggu untuk diambil.
- `local_wake`: mengembalikan `BareWake` yang menunjuk ke kitaran ini.
- `BareQueue` membezakan baris gilir penyerahan peranti blok dan rangkaian; `slot_leak_cnt` melaporkan slot yang masih belum dipulangkan semasa pemusnahan pemacu, untuk ujian peringkat papan menyemak kebocoran.

### Platform dan Topologi

- `BarePlatform<H>` melaksanakan `Platform`: `probe_topo` mengembalikan `BareTopo` nukleus tunggal, `new_driver` membina hook dengan `H::default()`; papan yang memerlukan parameter masa larian terus gunakan `BareDriver::new_on`.
- `BareTopo::new` (dan `Default`) membina topologi prestasi homogen satu teras, `with_cpu_li` menerima jadual pemproses bawaan papan; `pin_current` merekodkan teras semasa, `pin_verify` menyemak rekod.
- `BareWake` melaksanakan `RemoteWake`: `wake` menambah kod kebangkitan dan mencetuskan gangguan antara teras; `wake_from_core` hanya menetapkan tanda untuk diproses apabila teras sumber ialah teras pemilik, tanpa mencetuskan gangguan.

### Sistem fail

Selepas membolehkan `fs`, `FsDriver` dilaksanakan, jenis pemegang ialah `BareFile`, `Cap::direct_io` bernilai benar.

- Buka, baca, tulis, serentak, larasan panjang, peruntukan awal, cadangan akses dan tutup semua melalui barisan penyerahan blok; penimbal dan laluan dipegang oleh tugas sebelum siap.
- `file_stat` dan `fs_stat` menyalin `FileStat` yang ditulis balik oleh peranti daripada penimbal hasil slot; penimbal hasil tetap 128 bait.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` dan `fs_sync_dir` hanya mengisi semula status.
- `fs_read_dir` mengembalikan `Unsupported`: rekod direktori membawa nama fail panjang berubah, ABI deskriptor panjang tetap tidak dapat menyatakannya, papan memerlukan format rekodnya sendiri.

### Rangkaian

Selepas membolehkan `net`, `NetDriver` dilaksanakan.

- `sock_open` membahagikan nombor soket dan menghantar deskriptor kawalan ke barisan penyerahan rangkaian, bit pilihan lihat modul `op`; `sock_adopt` menukar pemegang belum terikat kepada `BareSock` yang dimiliki kitaran.
- `buf_pool_new` mengembalikan `BareBufPool`, merekodkan bilangan segmen dan bilangan bait setiap segmen; bilangan segmen atau bilangan bait setiap segmen sifar ditolak. `ManagedBuf` ialah `Vec<u8>`.
- `sock_close` melalui gelung siap rangkaian, setelah siap pemegang dikembalikan.

### Pemantauan

Selepas membolehkan `watch`, `WatchDriver` dilaksanakan.

- `dir_watch_open` menyimpan laluan dan bit penapisan, menolak penapisan kosong; papan setelah mengambil perubahan direktori pada benang kitaran memanggil `inject_dir_event`, pemandu menguncikan peristiwa dan mengaktifkan tugas sepadan.
- Apabila pemegang pemantau dihancurkan, peristiwa dan penunggunya dibersihkan; walaupun `dir_watch_close` tidak dipanggil secara eksplisit pun, tiada baki.
- `dir_watch_next` mengambil semua peristiwa bagi watch tersebut dalam satu panggilan; watch yang sama boleh ditunggu secara serentak oleh beberapa tugasan, setiap penunggu didaftarkan secara berasingan, pembatalan hanya menyingkirkan dirinya sendiri tanpa meninggalkan peristiwa sisa.
- `dir_watch_close` idempoten, peristiwa selepas ditutup dibuang, menunggu susulan mengembalikan `Closed`.
- `proc_wait_exit` dan `raw_fd_wait` menggunakan gelung penyelesaian rangkaian, masing-masing menyahkod status keluar dan tanda sedia; pemegang pendengaran untuk deskriptor mentah ialah `BareRawHandle`. Apabila subproses keluar, papan menghantar penyelesaian `PROC_WAIT` ke gelung rangkaian, tanpa cabang pertanyaan penyegerakan.

### Hook Domain

Cangkuk domain semuanya disimpan dalam pemacu dalam bentuk `&'static dyn`, dipasang menggunakan `set_*_hook`. Cangkuk yang belum dipasang menyebabkan panggilan berkenaan mengembalikan `Unsupported`, `IoDriver::cap()` akan mengosongkan bit berkenaan; pemalar `CAP` masih mencerminkan ciri masa kompilasi. `BareNullHook` ialah pelaksanaan kosong sepenuhnya untuk cangkuk platform, untuk digunakan oleh ujian dan permulaan peringkat papan yang belum disambungkan kepada perkakasan.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` dan `volume_info` menyokong `FsBulkDirDriver`; `mount_list` menyediakan gambar awal untuk pemantauan pendakapan. Rekod direktori dihasilkan terus oleh lapisan jilid baca sahaja aras papan, tidak melalui deskriptor blok.
- `MountWatchDriver`（`watch`）：`mount_watch_open` menabur snapshot menggunakan hook semasa pembukaan pertama; papan melaporkan hotplug melalui `inject_mount_event`, driver kemaskini snapshot dan membangunkan semua tugasan yang menunggu, watch yang sama menyokong beberapa penunggu serentak. Apabila penimbunan suatu watch melebihi 8 item, ia dilipat kepada satu `Overflow`, pihak pemanggil patut membaca semula `mount_list`. Handle membawa pengenal pasti pemilik; dihantar kepada driver lain akan mengembalikan `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` mengembalikan alamat asas pemetaan langsung dan pemegang fizikal daripada kolam halaman fizikal terpelihara; pemacu mengesahkan penjajaran dan panjang, `BareShmRegion` semasa pemusnahan memulangkan kuota melalui `shm_free`. Penjajaran lalai 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` menyokong sehingga 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` melalui `shm_adopt` mengambil alih kawasan yang telah dipindahkan, secara lalai mengembalikan `Unsupported`.
- `BareProcHook` (`proc`): `spawn` mengembalikan pid dan pemegang paip aliran standard, `signal` menghantar `ProcSignal`; apabila subproses keluar, papan menghantar penyelesaian `PROC_WAIT` ke gelung rangkaian, yang dinyahkod oleh `proc_wait_exit` sebagai `ProcExitStatus`.
- `BareConsoleHook`（`tty`）：`info` mengembalikan `TtyInfo`, `set_raw` mengembalikan keadaan asal sebelum pertukaran; `BareRawGuard` semasa pemusnahan memulihkan keadaan tersebut dengan tepat, boleh disarang secara selamat. Papan melaporkan pencapian kekunci, kekunci henti, atau perubahan saiz tetingkap melalui `inject_tty_event`, `tty_next_event` membangunkan semua tugasan yang menunggu, konsol yang sama menyokong beberapa penunggu serentak; had peristiwa sekali ialah `BARE_TTY_EVENT_MAX`, jenis peristiwa ialah `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): pengendali gangguan hanya menetapkan peta bit atomik, `take_pending` mengosongkannya pada teras gelung; pemacu mengunci setiap isyarat pada pendengar yang memintanya dan membangunkan tugas, isyarat berulang akan digabungkan. `inject_signal` disediakan untuk dihantar terus oleh bebenang gelung. Pemegang pendengaran juga menyemak pemilik; pemegang luaran mengembalikan `InvalidInput`.

## ABI Deskriptor

`BareSubmitItem` ialah deskriptor 12 medan `#[repr(C)]` (termasuk medan pengisian eksplisit `_pad`), `slot_key` sifar bermaksud hanya kawalan, tiada pemulihan siap. Modul `op` memberikan kod operasi stabil:

- Operasi fail 1 hingga 16, operasi rangkaian 32 dan 33, operasi pemantauan 48 dan 49.
- `flag` membawa pilihan buka, tahap serentak, cadangan akses atau arah siap; `handle` ialah pemegang fail, soket, pemantauan atau proses; `off` dan `arg0`, `arg1` membawa sesaran dan skalar tambahan; `addr` dan `len` menerangkan input, `out_addr` dan `out_len` menerangkan output panjang tetap.

`BareDoneItem` ialah rekod 16 bait `#[repr(C)]`: `slot_key` menunjuk balik ke slot, `res` ialah bilangan bait, pemegang atau status negatif, `flag` ialah tanda siap atau keluar. Status negatif dipetakan kepada `IoError`, kod asal dikekalkan.

# hio_bare

Backend bare-metal dan unikernel untuk hio. Ia mengganti panggilan sistem operasi dengan `BarePlatHook` yang disediakan oleh kode tingkat papan: clock monoton, tidur panjang `wfi`, dan interupsi antar-core, serta dua ring penyelesaian untuk perangkat blok dan NIC. Kemampuan domain seperti enumerasi volume, pendengaran pemasangan, memori bersama, isolasi tugas, konsol, dan sinyal dihubungkan melalui hook domain yang dapat dilepas-pasang, tanpa perlu memasukkan semua perangkat ke dalam satu antarmuka yang sama.

Driver hanya bergantung pada `core` dan `alloc`, dapat dikompilasi langsung di `target_os = "none"`. Penyerahan tetap dikuasai oleh thread loop: runtime mengambil deskriptor dari antrean penyerahan dan memprogram perangkat, setelah perangkat selesai mengisi kembali `BareDoneItem` ke ring penyelesaian hook, hook hanya melakukan operasi sisi interupsi tanpa alokasi dan tanpa lock yang memblokir. Hook domain dieksekusi secara sinkron di core pemilik, dapat menahan lock level-papan secara singkat, tetapi tidak boleh memblokir atau tidur.

## Fitur Inti

- Dua ring penyerahan dan dua ring penyelesaian: permintaan perangkat blok dan jaringan diantre secara terpisah, kode level-papan mengambil deskriptor sesuai antrean, sisi interupsi mengisi kembali penyelesaian sesuai kunci slot.
- Tabel slot yang tumbuh sesuai kebutuhan: saat driver dimulai, slot tidak dilokasikan sebelumnya, kapasitas tumbuh per halaman berdasarkan penulisan pertama hingga batas `sq_cap`, alamat slot tetap stabil sepanjang siklus hidup deskriptor.
- Pencegahan penggunaan ulang dengan nomor urut: saat slot dibebaskan, nomor urut diperbarui; penyelesaian terlambat setelah pembatalan tugas dihitung sebagai penyelesaian usang karena nomor urut tidak cocok, sehingga tidak akan mengenai slot yang digunakan ulang.
- Wake-up tanpa kehilangan: kode wake-up dan penghitung penyelesaian dimasukkan ke dalam satu `AtomicU64`, dengan satu kali CAS untuk mengklaim notifikasi dan memajukan generasi; sebelum tidur, validasi dilakukan dalam wilayah kritis yang sama, penantian panjang menggunakan `wfi` ditambah interupsi antar-core.
- Fitur ortogonal: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` masing-masing independen; secara default semuanya nonaktif, dapat dikombinasikan bebas untuk kompilasi ke `aarch64-unknown-none` dan `x86_64-unknown-none`.
- Hook domain yang dapat dicabut: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` dipasang melalui `BareDriver::set_*_hook`; jika hook tidak ada, kemampuan terkait akan mengembalikan `Unsupported`, dan `cap()` juga akan menonaktifkan kemampuan tersebut.
- Validasi kepemilikan handle: handle mount watch dan signal watch membawa identifikasi pemilik, jika diberikan ke driver lain akan mengembalikan `InvalidInput`, tidak akan mengoperasikan slot yang tidak relevan secara keliru.
- Tanpa dependensi pustaka standar: error internal driver mengimplementasikan `Display` secara manual dan dikonversi ke `hio_trait::IoError`, mempertahankan kode status asli perangkat; hook domain langsung mengembalikan `IoResult`, antarmuka publik tidak mengekspos enum error internal.

## Gerbang fitur

| Nama fitur   | Ikut mengaktifkan     | Kemampuan tambahan                                                       |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Default kosong   | Tidak ada           | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`, `BareFile`, `FsBulkDirDriver` dan `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm`    | Tidak ada           | `ShmDriver`, `BareShmRegion`, `BareShmHook` dan konstanta perataan                    |
| `proc`   | Tidak ada           | `ProcSpawnDriver`, `BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`, `BareRawGuard`, `BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`, `BareSignal`, `BareSignalHook`                            |

`hio_slab` hanya dimasukkan pada bagian yang membutuhkan tabel slot yang dapat didaur ulang; `shm` dan `proc` sepenuhnya ditangani oleh hook domain, tanpa menarik dependensi tersebut.

## Tata Letak File

| File                     | Konten                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Ekspor modul dan antarmuka publik.                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` dan `BareNullHook` yang portabel.           |
| `src/driver/`            | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, antrean deskriptor dan tabel slot yang tumbuh sesuai kebutuhan. |
| `src/future.rs`          | Tugas operasi tunggu penyelesaian: status, hasil panjang tetap, buffer baca dan buffer tulis.                 |
| `src/error.rs`           | Klasifikasi error internal dan decoding status penyelesaian.                                         |
| `src/event_queue.rs`     | Antrean event yang dibagikan untuk mount, direktori, dan konsol.                                   |
| `src/op.rs`              | Opcode deskriptor, bit opsi dan bit flag penyelesaian.                                   |
| `src/fs.rs`              | Implementasi `FsDriver` dan `BareFile`.                                       |
| `src/fs_bulk.rs`         | Implementasi `FsBulkDirDriver`: direktori bulk dan info volume.                           |
| `src/net.rs`             | Implementasi `NetDriver`, `BareSock`, `BareUnboundSock` dan `BareBufPool`.    |
| `src/watch.rs`           | Implementasi `WatchDriver`, `BareDirWatch` dan antrean event direktori.                  |
| `src/mount.rs`           | Implementasi `MountWatchDriver`, `BareMountWatch` dan antrean event hot-plug.         |
| `src/shm.rs`             | Implementasi `ShmDriver` dan `BareShmRegion`.                                 |
| `src/proc.rs`            | Implementasi `ProcSpawnDriver` dan kueri status exit.                               |
| `src/tty.rs`             | Implementasi `TtyDriver`, `BareRawGuard` dan antrean event konsol.                  |
| `src/signal.rs`          | Implementasi `SignalDriver`, `BareSignal` dan pengiriman bitmap interupsi.                   |
| `tests/bare_sim.rs`      | Simulasi deterministik: injeksi penyelesaian, inter-core interrupt, timeout dan pembatalan.                         |
| `tests/bare_ext_sim.rs`  | Simulasi hook domain: enumerasi volume, mount, halaman bersama, proses, konsol dan sinyal.             |

## Penggunaan dan Antarmuka

Kode level-papan terlebih dahulu mengimplementasikan hook, lalu menyerahkan driver ke thread loop:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Kerangka hook level-papan: setiap metode membaca atau menggerakkan perangkat keras yang sesuai.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Baca timer level-papan
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Validasi ulang nomor urut wake-up, lalu wfi atau hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Pemicu inter-core interrupt
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Pindahkan penyelesaian blok yang tertangani ke out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Pindahkan penyelesaian jaringan yang tertangani ke out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Thread loop terlebih dahulu mengeluarkan deskriptor sementara, menggunakannya untuk memprogram perangkat, lalu menunggu penyelesaian atau wake-up lintas-core.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Gunakan item_li[..n] untuk memprogram perangkat blok.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` menerima `Arc<dyn BarePlatHook>`, kode level-papan dapat menyimpan handle hook yang sama untuk injeksi interupsi, sementara thread loop tetap memegang `Rc<BareDriver>`.

### Driver

- `new` / `new_on`: membuat driver dan handle wake-up sesuai `DriverCfg`, logis prosesor default nol.
- `with_shared_hook`: membuat driver dengan hook bersama, memudahkan sisi level-papan menyimpan entri interupsi.
- `now_ns`: membaca jam monoton level-papan, sekaligus memenuhi `Clock`.
- `flush_submit`: memindahkan deskriptor sementara ke antrean penyerahan yang dapat diambil; saat `submit_all` false, maksimal 32 entri per kali.
- `drain_blk_submit_li` / `drain_net_submit_li`: mengambil deskriptor berdasarkan kategori perangkat, mengembalikan jumlah entri yang ditulis.
- `submit_wait`: pertama kirimkan, lalu kosongkan kedua ring penyelesaian; jika tidak ada penyelesaian, masuk ke `wfi` sesuai batas waktu, dan jika dibangunkan oleh interupsi antar-core, kembalikan nol.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: hitungan slot in-flight, completion basi, orphan yang dilepaskan oleh completion setelah pembatalan, deskriptor staging, dan deskriptor yang menunggu pengambilan.
- `local_wake`: mengembalikan `BareWake` yang mengarah ke loop ini.
- `BareQueue` membedakan antrean submit perangkat blok dan jaringan; `slot_leak_cnt` melaporkan slot yang belum dikembalikan saat destruksi driver, untuk pemeriksaan kebocoran oleh pengujian tingkat board.

### Platform dan Topologi

- `BarePlatform<H>` mengimplementasikan `Platform`: `probe_topo` mengembalikan `BareTopo` single-core, `new_driver` membuat hook menggunakan `H::default()`; papan yang membutuhkan parameter runtime secara langsung menggunakan `BareDriver::new_on`.
- `BareTopo::new` (dan `Default`) membangun topologi kinerja homogen satu inti, `with_cpu_li` menerima tabel prosesor bawaan board; `pin_current` mencatat core saat ini, `pin_verify` memverifikasi catatan.
- `BareWake` mengimplementasikan `RemoteWake`: `wake` meningkatkan kode wake-up dan memicu interupsi antar-core; `wake_from_core` hanya menyetel flag tertunda jika core sumber adalah core pemilik, tanpa memicu interupsi.

### Sistem Berkas

Setelah `fs` diaktifkan, mengimplementasikan `FsDriver`, tipe handle adalah `BareFile`, `Cap::direct_io` bernilai benar.

- Buka, baca, tulis, sinkron, ubah panjang, pre-alokasi, saran akses, dan tutup semuanya melalui antrean penyerahan blok, buffer dan path dipegang oleh tugas sebelum penyelesaian.
- `file_stat` dan `fs_stat` menyalin `FileStat` yang ditulis kembali perangkat dari buffer hasil slot; buffer hasil tetap 128 byte.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` dan `fs_sync_dir` hanya mengisi kembali status.
- `fs_read_dir` mengembalikan `Unsupported`: record direktori membawa nama file panjang variabel, ABI deskriptor panjang tetap tidak dapat merepresentasikannya, papan perlu format record sendiri.

### Jaringan

Setelah `net` diaktifkan, mengimplementasikan `NetDriver`.

- `sock_open` mengalokasikan nomor soket dan menyerahkan deskriptor kontrol ke antrean penyerahan jaringan, bit opsi lihat modul `op`; `sock_adopt` mengubah handle terikat menjadi `BareSock` yang dimiliki loop.
- `buf_pool_new` mengembalikan `BareBufPool`, mencatat jumlah chunk dan byte per chunk; menolak jika jumlah chunk atau byte per chunk bernilai nol. `ManagedBuf` adalah `Vec<u8>`.
- `sock_close` melalui ring penyelesaian jaringan, setelah selesai handle dikembalikan.

### Monitor

Setelah `watch` diaktifkan, mengimplementasikan `WatchDriver`.

- `dir_watch_open` menyimpan path dan bit filter, menolak filter kosong; papan di thread loop setelah mengambil perubahan direktori memanggil `inject_dir_event`, driver menyimpan event dan mengwake-up tugas yang sesuai.
- Saat handle watch dihancurkan, event dan waiter miliknya dihapus, tidak akan tersisa meskipun tidak ada `dir_watch_close` eksplisit.
- `dir_watch_next` mengambil seluruh event dari satu penantauan dalam satu panggilan; penantauan yang sama dapat ditunggu secara bersamaan oleh beberapa tugas, setiap penungguan terdaftar secara independen, dan pembatalan hanya menghapus dirinya sendiri tanpa meninggalkan event residu.
- `dir_watch_close` idempoten, event setelah ditutup dibuang, tunggu berikutnya mengembalikan `Closed`.
- `proc_wait_exit` dan `raw_fd_wait` menggunakan ring penyelesaian jaringan, masing-masing mendekode status keluar dan flag siap; handle pendengaran deskriptor mentah adalah `BareRawHandle`. Saat subproses keluar, papan mengirimkan penyelesaian `PROC_WAIT` ke ring jaringan, tanpa cabang kueri sinkron.

### Hook Domain

Hook domain semuanya disimpan di dalam driver dalam bentuk `&'static dyn`, dipasang dengan `set_*_hook`. Hook yang tidak dipasang membuat panggilan terkait mengembalikan `Unsupported`, `IoDriver::cap()` akan menghapus bit terkait; konstanta `CAP` tetap mencerminkan fitur waktu kompilasi. `BareNullHook` adalah implementasi kosong sepenuhnya untuk hook platform, digunakan untuk pengujian dan boot tingkat board yang belum terhubung ke perangkat keras.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` dan `volume_info` mendukung `FsBulkDirDriver`; `mount_list` menyediakan snapshot awal untuk mount watch. Record direktori dihasilkan langsung oleh lapisan volume read-only level-papan, tidak melalui deskriptor blok.
- `MountWatchDriver` (`watch`): `mount_watch_open` menabur snapshot menggunakan hook saat pertama kali dibuka; papan melaporkan hot-plug via `inject_mount_event`, driver memperbarui snapshot dan membangunkan semua tugas yang menunggu, penantauan yang sama mendukung beberapa penungguan bersamaan. Ketika backlog satu penantauan melebihi 8 item, dilipat menjadi satu `Overflow`, pemanggil seharusnya membaca ulang `mount_list`. Handle membawa identitas pemilik; memberikannya ke driver lain akan mengembalikan `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` mengembalikan basis pemetaan langsung dan handle fisik dari pool halaman fisik yang dicadangkan; driver memeriksa perataan dan panjang, `BareShmRegion` mengembalikan kuota melalui `shm_free` saat destruksi. Perataan default 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` mendukung hingga 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` mengambil alih area yang telah dipindahkan melalui `shm_adopt`, secara default mengembalikan `Unsupported`.
- `BareProcHook` (`proc`): `spawn` mengembalikan pid dan handle pipa aliran standar, `signal` mengirimkan `ProcSignal`; saat subproses keluar, papan mengirimkan penyelesaian `PROC_WAIT` ke ring jaringan, yang didekodekan oleh `proc_wait_exit` menjadi `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` mengembalikan `TtyInfo`, `set_raw` mengembalikan keadaan mentah sebelum perpindahan; `BareRawGuard` memulihkan keadaan tersebut secara presisi saat destruksi, dapat bersarang secara aman. Papan melaporkan ketukan tombol, tombol abort, atau perubahan ukuran jendela via `inject_tty_event`, `tty_next_event` membangunkan semua tugas yang menunggu, konsol yang sama mendukung beberapa penungguan bersamaan; batas event per panggilan adalah `BARE_TTY_EVENT_MAX`, tipe event adalah `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): handler interupsi hanya menyetel bitmap atomik, `take_pending` mengosongkannya di core loop; driver mengunci setiap sinyal ke pendengar yang memintanya dan membangunkan tugas, sinyal berulang akan digabungkan. `inject_signal` disediakan agar thread loop dapat mengirimkannya secara langsung. Handle pendengaran juga memvalidasi pemilik; handle eksternal mengembalikan `InvalidInput`.

## ABI Deskriptor

`BareSubmitItem` adalah deskriptor 12 field `#[repr(C)]` (termasuk field padding eksplisit `_pad`), `slot_key` nol berarti hanya kontrol, tidak mengumpulkan penyelesaian. Modul `op` memberikan opcode stabil:

- Operasi file 1 sampai 16, operasi jaringan 32 dan 33, operasi watch 48 dan 49.
- `flag` membawa opsi buka, level sinkron, saran akses, atau arah siap; `handle` adalah handle file, soket, watch, atau proses; `off` dan `arg0`, `arg1` membawa offset dan skalar tambahan; `addr` dan `len` mendeskripsikan input, `out_addr` dan `out_len` mendeskripsikan output panjang tetap.

`BareDoneItem` adalah record 16 byte `#[repr(C)]`: `slot_key` menunjuk kembali ke slot, `res` adalah jumlah byte, handle, atau status negatif, `flag` adalah flag siap atau exit. Status negatif dipetakan ke `IoError`, kode asli dipertahankan.

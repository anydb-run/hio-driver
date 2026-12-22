# hio_mac

Backend macOS untuk runtime hio, diimplementasikan langsung di atas antarmuka `kevent64` dari `kqueue`, menyediakan manajemen topologi dan kelas kualitas layanan, pengaktifan lintas thread, cache kesiapan socket, TCP, UDP, socket domain Unix, serta pool file yang dimulai sesuai kebutuhan untuk loop eksekusi single-core.

macOS tidak memiliki `eventfd`, dan tidak dapat melakukan submit asinkron ke socket. `hio_mac` menggunakan satu deskriptor `kqueue` untuk menampung loop; submit, reaping, dan wake semuanya dikonvergensikan ke jalur yang sama; file reguler tidak dapat dipicu oleh `kqueue`, sehingga diserahkan ke thread pool file yang dimulai sesuai kebutuhan.

## Fitur Inti

- Loop event deskriptor tunggal: pengiriman, panen, dan penbangunan berbagi satu `kqueue`; perubahan di-batch ke kernel sebanyak 128 item dan membaca balasan `EV_ERROR`, batas batch event juga 128.
- Kesiapan edge-triggered: saat adopsi pertama kali, simpan sementara `EVFILT_READ` dan `EVFILT_WRITE` (`EV_CLEAR`), lalu submit pendaftaran secara batch bersama `submit_wait` putaran berikutnya; transmisi dan penerima dalam kondisi steady-state tidak lagi mem-submit perubahan; pembungkus handle berbagi mesin `hio_reactor::Sock`, terhubung langsung ke cache single-core `Rc<SockReady>`, jalur panas tanpa lock. Setelah submit berhasil, tulis langsung `set_registered(true)` berdasarkan prefix yang sudah dikonsumsi, tidak lagi mendekode `udata` atau melakukan lookup tabel; overhead penandaan filter berpasangan tidak bergantung pada panjang perubahan; prefix yang sudah dikonsumsi didorong oleh kursor `change_head`, tidak lagi memindahkan ekor. Saat prefix terpotong di tengah pasangan, pasangan tersebut tetap tertunda dan hanya dikurangi jumlah yang sudah dikonsumsi; pelepasan socket hanya menandai perubahan-nya dengan tumben dan menghapus item tertunda yang sesuai, ekor dikompresikan sekaligus pada submit berikutnya, tidak lagi menyusun ulang indeks lainnya untuk setiap socket.
- Pelepasan tertunda per-partisi: saat deskriptor ditutup oleh loop yang sedang meminjam, item pelepasan diantar ke antrean yang dikelompokkan berdasarkan loop pemilik; setiap putaran hanya mengambil grup milik loop tersebut, item pelepasan dari loop lain tidak ikut dipindai, dan grup dari loop yang sudah lenyap dilepaskan secara terpusat oleh thread ini sebelum kernel selesai.
- Adaptasi halaman dasar dan perataan: penyangga batch `getattrlistbulk` dibulatkan ke atas berdasarkan `hio_buf::page_byte()`; rentang `F_PREALLOCATE` dibulatkan ke luar berdasarkan `hio_buf::io_align()` (halaman dasar tidak kurang dari 4 KiB), dan 4 KiB tidak lagi diperlakukan sebagai ukuran halaman Apple Silicon.
- Penbangunan lintas thread: `MacWake` memegang flag wake bersama dan `EVFILT_USER` yang sudah terdaftar; saat loop target berjalan hanya mengubah flag, baru masuk ke kernel dengan `NOTE_TRIGGER` ketika target tidur atau akan tidur.
- Penempatan kualitas layanan: `MacTopo` memparse core kinerja dan core efisiensi dari `hw.perflevel*`, saat penempatan mengatur kelas kualitas layanan `pthread` dan menambahkan hint afinitas cache Mach; loop event mengambil `QOS_CLASS_USER_INTERACTIVE`, thread kerja yang memblokir dapat mengambil `QOS_CLASS_UTILITY` melalui `background_worker_init`, saat ditolak oleh kernel hanya mempertahankan kelas yang diwarisi; kelas worker pool disk dideteksi sendiri oleh `hio_fsblock`.
- Pool disk opsional: `hio_fsblock::FsPool` dimulai saat operasi file pertama kali, thread kerja berdiam di core kinerja dengan `QOS_CLASS_USER_INITIATED`, menghindari pembayaran latensi wake lintas-cluster saat burst sinkron; core dan thread berkomunikasi melalui dua ring single-producer single-consumer yang sejajar 128 byte, slot ring dibatasi dalam satu cache line (`FsOp` ≤ 48 byte, `SubJob` dan `DoneJob` ≤ 64 byte), `OpenPath` dan `IovSet` yang idle dikembalikan ke pool untuk penggunaan ulang.
- Destruksi sinkron: `Drop` pada `MacFile` dan `MacSock` langsung melepaskan deskriptor dan pendaftaran kesiapan di thread pemanggil melalui `file_drop` / `sock_drop` bawaan, tanpa mengalokasikan tugas maupun bergantung pada berjalannya loop.
- Irisan fitur ortogonal: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty`, `signal` masing-masing digerbangkan, dan primitif yang sesuai dimasukkan sesuai kebutuhan.

## Pengendalian Fitur

- Fitur kosong bawaan: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (sekaligus mengaktifkan `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabel kesiapan bersama `hio_reactor`
- `tcp` (sekaligus mengaktifkan `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementasi `TcpDriver`, pembuatan koneksi `connectx`, I/O vektor, penerimaan terkelola berdasarkan petunjuk `kevent64_s::data`
- `idle` (sekaligus mengaktifkan `tcp`, `hio_posix/idle`, `hio_slab/idle`): `IdlePoll`, pemantau `kqueue` sekali pakai privat untuk pendengaran batch saat idle
- `udp` (mengaktifkan juga `net`, `hio_posix/udp`, `hio_reactor/udp`): implementasi `UdpDriver`, kiriman/terima massal, kiriman/terima ECN, validasi tujuan socket terkoneksi
- `uds` (mengaktifkan juga `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (pengiriman atom multi-handle `SCM_RIGHTS`)
- `fs` (mengaktifkan juga `hio_fsblock`, `hio_posix/fs`): `MacFile`, `FsOp`/`FsPool` dari `hio_fsblock`, file asinkron lengkap beserta `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (mengaktifkan juga `hio_posix/fs`, `hio_fsblock`, dan `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipe) dan `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); pindaian direktori dan tabel mount semuanya berjalan di pool disk
- `shm` (mengaktifkan juga `hio_posix/shm`): `ShmDriver` dan `MacShm` (`shm_open` + `mmap`)
- `proc` (mengaktifkan juga `hio_posix/proc`): `ProcSpawnDriver` (warisan whitelist `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (mengaktifkan juga `hio_posix/tty`): `TtyDriver` dan `MacRawGuard`
- `signal` (mengaktifkan juga `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` dan `MacSignal` (`EVFILT_SIGNAL`)

Saat `fs` dan `tcp` diaktifkan bersamaan, `MacDriver` mengimplementasikan `SendFileHost` dan `SendFileDriver` secara tambahan, mengirim rentang file ke socket melalui `sendfile` Darwin.

## Tata Letak File

- `src/lib.rs`: organisasi modul, pengendalian fitur, dan ekspor publik akar crate.
- `src/tune.rs`: turunan murni yang independen platform: pemetaan kelas kualitas layanan, pembulatan timeout tunggu ke tick, pembulatan interval `io_align` dan fallback deteksi, dapat diuji unit di host non-Darwin.
- `src/topo.rs`: parsing topologi dan penempatan kualitas layanan `MacTopo`, deteksi halaman dasar dan daya rendah, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: flag wake bersama dan implementasi penbangunan `EVFILT_USER` untuk `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver`, dan loop event `kevent64`, status siap bersama `ReactorInner`; daftar staging menggunakan kursor `change_head` dan penanda tombstone untuk menghilangkan perpindahan per-socket, `compact_dead_change` dikompres sekaligus pada commit berikutnya, pelepasan dan perubahan minat tulis masuk ke `hio_slab::DeferQueue`, registrasi pengurasan bantu mereuse `hio_posix::aux`.
- `src/watch.rs`: implementasi `WatchDriver` untuk monitoring direktori, keluar proses, dan descriptor mentah; tabel slot mereuse `hio_slab::GenSlab`, token monitoring mempertahankan bit tinggi sebagai penanda watch, penutupan handle masuk ke antrean tunda `DeferQueue`.
- `src/net.rs`: implementasi `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, serta forward `NetDriver` / `NetStdDriver` ke mesin bersama.
- `src/tcp.rs`: forwarding `TcpDriver`, koneksi `connectx`, implementasi `SendFileHost` (satu kali `sendfile`, batas atas `u64::MAX`), dan pengiriman scatter `writev` pada `StreamVecHost`.
- `src/udp.rs`: forward `UdpDriver` dan batch `recvmsg_x`/`sendmsg_x` dari `UdpBatchHost` beserta fallback per-paket.
- `src/uds.rs`: forward `UdsDriver`; alamat domain Unix, binding, dan reclamation jalur usang disediakan oleh mesin bersama dan `hio_posix::uds`.
- `src/fs.rs`: handle `MacFile` yang tidak transparan, binding `FsBlockHost`, forward `FsDriver` dan `SendFileDriver`; `file_alloc` membulatkan interval sesuai `io_align` sebelum diserahkan ke pool disk, pool disk dan operasi file umum berasal dari `hio_fsblock`, utilitas file POSIX berasal dari `hio_posix`.
- `src/fs_bulk.rs`: batch scan `getattrlistbulk` dan pembacaan informasi volume dari `FsBulkDirDriver`; buffer batch dibulatkan ke atas sesuai halaman dasar.
- `src/fs_ext.rs`: baca/tulis scatter, range lock, link, dan timestamp pada `FsExtDriver`.
- `src/net_ext.rs`: penyetelan socket, peek non-konsumtif, dan datagram scatter pada `NetExtDriver`.
- `src/uds_pass.rs`: pengiriman multi-handle `SCM_RIGHTS` dan `MAX_PASS_FD`.
- `src/mount.rs`: snapshot dan penggabungan diff tabel mount `EVFILT_FS` + `getfsstat` (mereuse `hio_trait::diff_mount_li`, perubahan kapasitas tersisa dan total tidak dihitung sebagai remount); slot handle mereuse `hio_slab::GenSlab`, ukuran blok, kapasitas total, dan kapasitas tersedia diambil langsung dari `statfs`; filter terdaftar sebelum snapshot pertama, snapshot dan `pathconf` berjalan di pool disk.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs`, dan `tcp.rs` mencakup analisis target untuk commit sementara, tabel siap, deteksi platform, penanda terima sinyal, pelepasan tertunda, dan penutupan handle; tes integrasi seperti `tests/net_ready.rs` berada di direktori root `tests/`.
- `examples/wake_cancel.rs`: demo penbangunan lintas thread, pembuangan bantuan, pengiriman sementara, dan pengumpulan kembali saat idle.

## Penggunaan dan Antarmuka

Contoh lengkap yang dapat dijalankan berikut ini sesuai dengan [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Wake lintas thread, pembilang aux, dan submit sementara pada satu loop event macOS.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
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

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Waktu maksimum yang diperbolehkan demo untuk pengirim.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Interval antara dua wake dari pengirim.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Batas atas waktu tunggu pendek untuk mengakhiri demo.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Jumlah entri yang didorong produsen pada setiap wake.
  const ITEM_CNT: usize = 3;

  /// Sumber aux yang dibersihkan loop sebelum dan sesudah setiap tunggu.
  struct DrainHook {
    /// Jumlah entri yang sudah didorong produsen tetapi belum dilepaskan oleh loop.
    pending: Arc<AtomicUsize>,
    /// Jumlah entri yang dilepaskan oleh hook ini selama siklus hidup loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Menjalankan demo.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS tidak dapat mengunci thread id, saat penempatan mengubahnya menjadi permintaan kelas kualitas layanan untuk core yang dipilih,
    // dan menambahkan hint afinitas cache Mach di sebelahnya.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Loop hanya memegang referensi lemah, sumber mengatur siklus hidupnya sendiri.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Thread OS biasa tidak memegang loop, sehingga hanya menaikkan penghitung wake,
    // dan mendorong pekerjaan untuk pembilang aux.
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

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // Wake yang tiba sebelum loop direset ke idle hanya akan membuat putaran berikutnya menjadi
    // scan non-blok tanpa event kernel, sehingga pengirim terus melakukan wake sampai benar-benar mendapatkan satu event wake.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // Build dasar tidak menyimpan sementara perubahan kernel apa pun, sehingga flush tidak menyerahkan apa pun.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Tunggu terbatas, bahkan jika belum selesai, akan kembali setelah timer kedaluwarsa.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Reklamasi idle melepaskan buffer yang tertinggal dari burst yang sudah dibersihkan.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Driver Dasar dan Penbangunan Lintas Thread

- `MacPlatform` mengimplementasikan `Platform`, `probe_topo` mengembalikan `MacTopo`, `new_driver` membuat `Rc<MacDriver>` yang terikat ke thread saat ini dan `MacWake` yang dapat dipindahkan lintas thread, serta berupaya menetapkan thread saat ini ke `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` setara dan dapat digunakan; `new_with_tick` langsung menerima tick tunggu.
- `MacDriver` mengimplementasikan `IoDriver`, menyediakan `flush_submit`, `submit_wait`, `reclaim_idle`, dan `local_wake`. `submit_wait(None)` menunggu sampai selesai, wake, atau sinyal; `Some(d)` membatasi durasi tunggu; setelah tick diinstal, tunggu non-nol dibulatkan ke atas ke tick tersebut, tanpa tick terinstal atau tunggu nol mempertahankan durasi asli, timeout melebihi `i32::MAX` detik akan dipangkas.
- `MacDriver` juga memiliki `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt`, dan `register_aux_drain`. Setelah `net` diaktifkan, menyediakan `ready_live_cnt` dan `ready_seg_cnt`; setelah `fs` diaktifkan, menyediakan `fs_pool_started` dan `fs_pool`.
- `AuxDrain::drain` mengembalikan jumlah entri yang diproses pada putaran ini. `submit_wait` menguras sumber terdaftar sekali sebelum tidur dan sekali setelah kembali, sehingga entri yang didorong thread inti tidak perlu menunggu timer, dan entri dari thread lain tiba bersama penbangunan.
- `MacWake` mengimplementasikan `RemoteWake`, `wake` dapat dipanggil dari thread apa pun. Setelah handle ditutup, panggilan menjadi no-op; saat loop target sedang berjalan hanya mengatur flag bersama, baru memicu `EVFILT_USER` saat target idle.

### Deteksi Topologi dan Jam

- `MacTopo` mengimplementasikan `Topology`, membaca `hw.nperflevels` serta `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, menandai level nol sebagai inti kinerja dan lainnya sebagai inti efisiensi; jika pohon tersebut tidak ada, kembali ke `hw.logicalcpu`, `hw.ncpu`, dan `hw.physicalcpu`.
- `pin_current` mengatur `QOS_CLASS_USER_INTERACTIVE` atau `QOS_CLASS_UTILITY` sesuai tipe inti, dan menulis label afinitas cache melalui `thread_affinity_policy`; `pin_verify` membaca kembali kebijakan afinitas, jika kernel tidak mendukung kueri, menggunakan hint kualitas layanan thread saat ini.
- `probe_page_byte` memprioritaskan membaca `hw.pagesize`, gagal fallback ke `hio_buf::page_byte()`, lalu fallback ke 4 KiB; `probe_low_power` hanya membaca `HIO_LOW_POWER`, hilang atau bernilai `0` berarti `false`, tidak akan mengaktifkan busy polling secara keliru akibat kegagalan deteksi.
- `profile_env` menggabungkan halaman dasar, daya rendah, dan preset menjadi `ProfileEnv`; macOS tidak memiliki NUMA dan cgroup, kedua fitur tersebut tetap nonaktif.
- `background_worker_init` dapat langsung diteruskan ke `hio_exec::BlockingCfg::with_worker_init`; saat pembuatan `MacDriver`, primitif yang sama digunakan untuk menetapkan thread saat ini ke kelas interaktif. Keduanya menggunakan `pthread_set_qos_class_np` untuk mengatur thread saat ini, kegagalan hanya mempertahankan kelas yang diwarisi.
- `MacClock` mengimplementasikan `Clock`, `now_ns` dan `mono_now_ns` sama-sama membaca `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Jam ini disediakan oleh commpage, sampling tidak masuk system call, dan tetap monoton selama siklus hidup proses.
- Modul `platform` hanya ada pada build macOS, `IS_NATIVE` selalu benar.

### Profil Adaptasi Hardware

- Ukuran halaman mengikuti `hw.pagesize`, `io_align` mengambil `max(4 KiB, page_byte)`; halaman 16 KiB pada Apple Silicon sehingga membatasi baik buffer I/O langsung maupun interval prealokasi.
- Loop event secara default mempertahankan durasi tunggu eksak dari pemanggil; saat `new_with_tick` menerima tick non-nol, timeout terbatas dibulatkan ke atas ke tick tersebut, timeout nol tetap hanya melakukan satu scan non-blok.
- Core P/E ditentukan oleh `hw.perflevel*`, jika tidak ada, semua fallback menjadi core kinerja; loop event mengambil kelas interaktif, thread yang memblokir dapat menginstal kelas utility, pengaturan dapat gagal dengan aman saat runtime, thread yang sudah terikat ke core mempertahankan kelas core-nya.
- Daya rendah dideklarasikan oleh pihak yang memulai melalui `HIO_LOW_POWER` (non-kosong dan bukan `0` berarti aktif); setelah diset, runtime memaksa `Interrupt` dan menonaktifkan NAPI, backend macOS tidak memperkirakan status baterai sendiri.

### Soket dan Buffer Umum

Memerlukan fitur `net` diaktifkan.

- `UnboundSock` membungkus deskriptor yang belum dimiliki loop tertentu, mengimplementasikan `AsRawFd` dan `AsFd`, dapat menggunakan `domain` dan `sock_type` untuk melihat keluarga protokol dan tipe, serta dipindahkan by-value antar inti.
- `MacSock` adalah soket yang telah diadopsi loop, menyediakan `raw_fd`, `domain`, `sock_type`, dan `AsRawFd`. Tipe ini tidak dapat lintas thread; slot kesiapan dikembalikan saat destruct.
- `MacBufPool` dan `MacManagedBuf` masing-masing adalah alias tipe dari `hio_buf::ManagedBufPool` dan `ManagedBuf`, serta berbagi implementasi yang sama dengan backend lainnya. Pool menyediakan `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt`, dan `mapped_byte_cnt`; buffer menyediakan `len`, `cap`, `is_empty`, `class`, `as_slice`, serta mengimplementasikan `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut`, dan `SetLen`.
- `MacDriver` mengimplementasikan `NetDriver`, menyediakan `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, dan `sock_drop` bawaan. Descriptor yang baru dibuat secara seragam diatur ke non-blocking, `FD_CLOEXEC`, dan `SO_NOSIGPIPE`, serta menerapkan penggunaan ulang alamat, `TCP_NODELAY`, buffer pengiriman-penerimaan, dan `IPV6_V6ONLY` sesuai `SockCfg`. Tersedia juga `suspend_sock` dan `resume_sock`: saat ditangguhkan dalam keadaan idle, hanya filter dari loop utama yang dilepas sementara handle dan slot siap tetap dipertahankan; saat dibangkitkan, handle langsung dipasang ulang di tempat tanpa perlu diadopsi ulang atau mengalokasikan status siap.
- Enkoding alamat menulis `sin_len` atau `sin6_len`; saat dekoding, terlebih dahulu memvalidasi bahwa panjang cukup untuk mencakup keluarga alamat dan varian yang sesuai, baru membaca field.

### Transmisi TCP dan Pengiriman File

- Setelah fitur `tcp` diaktifkan, `MacDriver` mengimplementasikan `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, dan `tcp_shutdown`.
- `tcp_connect_with` memanggil `connectx` untuk mengirimkan paket pertama bersama SYN; jika kernel menolaknya, kesalahan tersebut langsung dilempar ke atas tanpa melalui percobaan ulang `connect` biasa yang dapat menutupi penyebab aslinya. Setelah koneksi asinkron selesai, `SO_ERROR` digunakan untuk membedakan antara keberhasilan dan penolakan.
- Kirim-terima vektor menggunakan `readv` dan `writev`; hingga 16 `iovec` diletakkan di stack, jika melebihi dipindah ke heap dan dibatasi `IOV_MAX`. `tcp_send_zc` tidak memiliki jalur zero-copy di Darwin, sama dengan `tcp_send`.
- `tcp_recv_managed` membaca hint byte dari event kesiapan, jika perlu memverifikasi dengan `FIONREAD` dan satu `MSG_PEEK`, lalu meminjam blok pool berukuran minimum sesuai hint; jika hint tidak akurat, blok pool dikembalikan dan tidur ulang.
- Saat `fs` dan `tcp` diaktifkan secara bersamaan, `MacDriver::send_file_fd` mempertahankan entri descriptor mentah dan meneruskannya secara internal ke kerangka kerja bersama `send_file_range`; `SendFileDriver::send_file_raw` menguraikan handle file menjadi descriptor sebelum melewati entri yang sama. Validasi, backoff bit dapat tulis, dan klasifikasi kesalahan dilakukan di hio_reactor; crate ini hanya melakukan satu kali `sendfile`: mengirimkan sisa data dalam satu kali transfer (`SendFileHost::TRANSFER_MAX` adalah `u64::MAX`). Darwin juga mengembalikan jumlah byte yang telah berhasil dikirim saat terjadi `EAGAIN` atau interupsi sinyal; jumlah tersebut dijadikan kemajuan langkah ini dan diteruskan ke kerangka kerja.
- Panjang nol dikembalikan sebagai `Ok(0)` sebelum pengambilan: `sendfile` akan menafsirkannya sebagai pengiriman ke akhir file. Saat panjang lebih besar dari nol, offset yang melebihi batas atas `off_t` akan melaporkan `InvalidInput`, rentang tersebut dipotong di `off_t::MAX` dan tidak akan memutar balik menjadi offset negatif; setelah setiap penantian, deskriptor target diurai ulang, dan handle yang sudah ditutup akan mengembalikan `EBADF` sebelum panggilan ke kernel.

### Batch UDP dan ECN

Memerlukan fitur `udp` diaktifkan.

- `MacDriver` mengimplementasikan `UdpDriver`, mencakup konfigurasi sinkron (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), pengiriman dan penerimaan paket tunggal serta batch asinkron (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), dan jalur cepat nonblok (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Batas atas per batch ditentukan oleh kapasitas batch. `recvmsg_x` dan `sendmsg_x` diurai sekali melalui `dlsym(RTLD_DEFAULT, ...)` saat pertama kali digunakan oleh thread loop terkait, lalu disimpan dalam unit lokal thread; oleh karena itu, entri batch tidak membaca nilai atomik. Jika simbol tidak ditemukan atau mengembalikan `ENOSYS`, `ENOTSUP`, atau `EOPNOTSUPP`, sistem akan mundur ke `recvmsg` dan `sendmsg` per paket. Konfigurasi debug `HIO_MAC_UDP_NO_MSG_X` dapat memaksa penggunaan jalur mundur; variabel dan simbol tersebut dibaca sekali per thread loop.
- `udp_send_connected` dan `try_send_connected` menghilangkan alamat tujuan pada socket yang sudah terhubung, agar XNU tidak menolak alamat eksplisit dengan `EISCONN`; `udp_recv_connected` dan `try_recv_connected` menghilangkan alamat sumber dan hanya mengembalikan jumlah byte, sesuai dengan semantik terhubung di kernel.
- `MsghdrX` dideklarasikan sesuai `struct msghdr_x` XNU; assert waktu kompilasi memakukan offset setiap field `msghdr` publik beserta ukuran dan alignment keseluruhan ke struktur tersebut.
- Penerima membaca kelas trafik per paket melalui `IP_RECVTOS` atau `IPV6_RECVTCLASS`, mengambil dua bit rendah sebagai code point ECN; `set_tos_ecn` menulis `IP_TOS` dan `IPV6_TCLASS` secara terpisah.
- Pengiriman batch pada soket terhubung terlebih dahulu membaca lawan dengan `getpeername` dan membandingkan per paket; jika tidak cocok, melaporkan `EISCONN`, agar `sendmsg_x` tidak mengabaikan alamat tujuan secara diam-diam pada jalur cepat koneksi.
- `set_gro` menerima permintaan tetapi tidak melakukan penggabungan, `gso_max_seg` mengembalikan 1; `udp_send_gso` menyerahkan setiap segmen sebagai datagram independen ke panggilan batch.

### Soket Domain Unix

Memerlukan fitur `uds` diaktifkan.

- `MacDriver` mengimplementasikan `UdsDriver`, menyediakan `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, dan `uds_shutdown`.
- Path harus berupa path sistem file non-kosong: nama abstrak dengan byte pertama NUL ditolak, NUL internal dan path beserta NUL akhir yang tidak muat di panjang `sun_path` juga menghasilkan error; saat enkoding, `sun_len` ditulis dengan panjang yang mencakup keluarga alamat, path, dan NUL akhir.
- Saat `uds_bind` menemui `EADDRINUSE`, terlebih dahulu menggunakan probe datagram untuk terhubung ke path tersebut: hanya entri usang yang masih berupa file soket dan mengembalikan `ECONNREFUSED` yang dihapus lalu dicoba ulang; listener aktif, file biasa, direktori, dan symbolic link tetap seperti semula.

### Pelepasan handle yang ditunda

- Handle untuk pemantauan direktori dan pemantauan mount akan didestruksi saat status loop sedang dipinjam, lalu slot dan deskriptornya diserahkan ke antrean penundaan `hio_slab::DeferQueue` lokal thread untuk ditutup pada `submit_wait` berikutnya; deskriptor tetap terbuka hingga `EV_DELETE` selesai, guna menghindari penghapusan pemantauan baru yang menggunakan kembali simbol deskriptor yang sama.
- `MacSignal` akan didestruksi saat status loop sedang dipinjam, lalu slot dan penanda generasinya dimasukkan ke antrean penundaan lokal thread, yang kemudian diselesaikan oleh `submit_wait` berikutnya untuk melepaskan slot, `EV_DELETE`, serta mengurangi hitungan arm tingkat proses; saat loop ditutup, sisa item antrean dalam loop tersebut langsung dibuang karena pelepasan sudah dilakukan secara terpadu saat penutupan.
- Saat antrean pelepasan socket kosong, degradasi referensi lemah dan perbandingan pemilik dilewati, putaran idle tidak lagi memikul overhead ini.
- `MacDirWatch` hanya menghasilkan event kotor tingkat direktori (`name` kosong, nol alokasi heap), pemanggil bekerja sama dengan `FsBulkDirDriver` untuk memindai ulang; `EVFILT_VNODE` XNU tidak menyediakan nama file anak, sehingga handle tidak menyimpan path dan tidak membawa status snapshot. Saat hanya berlangganan `RENAME`, direktori juga dilanggan `NOTE_WRITE`; pengubahan nama entri di dalam direktori dengan demikian menghasilkan satu petunjuk pemindaian ulang `RenameTo` dengan nama kosong.
- `getfsstat` pada tabel mount dan `pathconf` di setiap titik mount semuanya diserahkan ke `MacDriver::fs_pool`; panggilan yang memblokir pada mount jaringan atau volume eksternal yang sedang tidur tidak akan menghambat thread event loop.
- Pemantauan mount mendaftarkan `EVFILT_FS` terlebih dahulu di `mount_watch_open`; `mount_watch_next` pertama kali hanya membangun baseline; setiap putaran berikutnya membersihkan `dirty` terlebih dahulu, lalu mengambil snapshot baru untuk digabungkan berdasarkan perbedaannya, dan baru suspend jika tidak ada perubahan. Notifikasi yang tiba selama periode snapshot akan segera membangunkan putaran berikutnya, bukan ditelan begitu saja. Penantian konkuren pada handle yang sama diberi nomor snapshot sesuai urutan pengiriman; snapshot lama yang dipulihkan setelah snapshot diperbarui akan dibuang, sehingga baseline tidak mundur.
- Penantian direktori mendaftarkan waker berdasarkan token penantian: penantian pertama dilakukan inline, dan hanya jika terjadi persaingan barulah `GenSlab<Waker>` digunakan secara inersia. Pembatalan hanya menghapus pendaftaran sendiri, sedangkan event membangunkan semua penantian yang masih aktif; `pending` tetap hanya diambil oleh satu penunggu. Slot penantian mount mendaftarkan `WaitSet` berdasarkan penunggu; penantian konkuren dan pembatalan hanya menghapus pendaftaran milik sendiri.
- `dir_watch_close` dan `mount_watch_close` memvalidasi pemilik handle; panggilan lintas `MacDriver` mengembalikan `InvalidInput`; handle yang telah dikonsumsi tetap dilepaskan oleh loop pemiliknya saat destruktor dipanggil.

### Operasi File dan Pool Disk

Fitur `fs` atau `watch` harus diaktifkan; pemindaian direktori dan tabel mount pada `watch` menggunakan pool disk yang sama.

- `MacFile` menyediakan `raw_fd`, `AsRawFd`, dan `Debug`. Deskriptor disimpan sebagai `Rc<OwnedFd>`, operasi yang sedang berjalan memegang klonnya sendiri, dan setelah future dibatalkan serta handle dibuang, tetap ditutup oleh pemegang terakhir.
- `hio_fsblock::FsPool` dimulai sesuai kebutuhan oleh `MacDriver::fs_pool`. `submit` mengembalikan `FsFuture`, `submit_batch` mengembalikan `Vec<FsFuture<R>>` yang diurutkan sesuai urutan input, output-nya berupa `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt`, dan `worker_qos` digunakan untuk observasi.
- `FsOp` menyediakan `nop`, `callback`, serta konstruktor tidak aman `read_at` dan `write_at` yang mengharuskan pemanggil menjamin deskriptor dan buffer tetap hidup. Jika future dibuang sebelum waktunya, flag pembatalan slot ring digunakan untuk short-circuit, payload yang ditinggalkan berlabur di samping slot, dan dilepaskan oleh thread inti saat menguras event selesai.
- Antara thread inti dan thread kerja ada dua ring single-producer single-consumer ber-256 slot, masing-masing index menempati satu cache line 128 byte; barrier `SeqCst` dieksekusi sebelum thread kerja masuk tidur dan sebelum thread inti mengetuk bel, mencegah reordering store dan load di ARM64 yang menyebabkan penbangunan terlewat. Thread kerja menangkap panic operasi dan mempublikasikan penyelesaian error, mencegah slot ring hilang permanen.
- `MacDriver` mengimplementasikan `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` default, serta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin tidak memiliki `O_DIRECT`, `Cap::direct_io` bernilai benar, saat open menggunakan `F_NOCACHE` untuk mematikan buffer cache terpadu pada deskriptor tersebut, menolak hint ini akan menyebabkan kegagalan open; `no_cache` hanya berupaya semaksimal mungkin mematikan cache. Baca dan tulis reguler masing-masing menggunakan `pread` dan `pwrite` yang diserahkan ke thread kerja, panjang tunggal tidak melebihi `i32::MAX`; handle dengan `O_APPEND` beralih ke `write` karena XNU akan membuang semantik append pada `pwrite`.
- `SyncMode::Data` dan `SyncMode::Barrier` pada `file_sync` menggunakan `F_BARRIERFSYNC`, `SyncMode::Full` menggunakan `F_FULLFSYNC`; jika volume tidak mendukung perintah tersebut, fallback ke `fsync`. `fs_sync_dir` membuka direktori dengan `O_DIRECTORY` lalu mengeksekusi `F_FULLFSYNC`.
- `file_alloc` pertama-tama membulatkan `[off, off + len)` ke luar sesuai `io_align`, lalu menggunakan `F_PREALLOCATE` dan `F_PEOFPOSMODE` untuk prealokasi hingga akhir target, awalnya meminta kontiguitas, jika gagal melepas kontiguitas dan mencoba lagi; saat pembulatan akan melewati `i64::MAX`, interval asli dipertahankan dan diserahkan ke pemeriksaan rentang untuk diputuskan, permintaan yang memang sudah out-of-bounds mengembalikan input tidak valid, tidak terjadi wrap-around.
- Deskriptor yang dibuka dengan `F_NOCACHE` tidak melewati buffer cache terpadu, buffer baca-tulis dan interval file harus berada di boundary `io_align`; sisi buffer dijamin oleh `hio_buf::AlignedBuf`, `file_advise` menggunakan `F_RDAHEAD` untuk mengaktifkan prapembacaan sekuensial, `Advise::DontNeed` langsung kembali.

### Build Silang Non-macOS

Pada target non-macOS, modul driver, jaringan, dan file tidak dikompilasi, modul `platform` juga tidak ada, crate hanya mempertahankan modul akar yang kosong. Workspace upper-level dengan demikian dapat menyelesaikan kompilasi dan pemeriksaan lintas platform di lingkungan seperti Linux, Windows, dll.

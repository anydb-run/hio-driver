# hio_linux

Backend Linux untuk runtime hio, menyediakan event loop berbasis penyelesaian `io_uring` dan event loop berbasis kesiapan `epoll`, serta menyediakan ke eksekusi loop single-core: deteksi topologi, wake antarmuka thread, slot file tetap, TCP, TLS kernel, pemrosesan batch dan agregasi segmen UDP, soket domain Unix, dan primitive asinkron file.

Satu artefak rilis secara otomatis memilih backend berdasarkan lingkungan runtime: kernel baru menggunakan `io_uring`, kernel lama atau container terbatas fallback ke `epoll`. Kedua loop berbagi satu set tipe publik yang sama, `LinuxDriver` dan setiap handle adalah enum backend saat kompilasi, lapisan protokol tidak perlu mengetahui implementasi aktual.

Permintaan kernel berbasis penyelesaian terus menahan buffer dan state deskripsi hingga kembali, sedangkan thread sistem biasa tidak berafiliasi dengan ring mana pun. `hio_linux` memfiksasi instance ring, slot in-flight, dan pool buffer pada satu kerja core, hanya berbagi handle wake antarmuka thread `LinuxWake`; wake diprioritaskan melalui flag atomik wake bersama, core kerja dalam proses yang sama dapat langsung mengirim event penyelesaian melalui message ring.

## Fitur Utama

- Adaptasi otomatis dual-backend: `LinuxBackend` membedakan otomatis, paksa `io_uring`, dan paksa `epoll`; mode otomatis menyimpan kesimpulan deteksi ke cache tiga-state tingkat proses (tidak diketahui, tersedia, tidak tersedia). Saat tidak diketahui, cek `io_uring_disabled` dulu lalu buat ring secara aktual, sukses catat tersedia, ditolak capability catat tidak tersedia; saat tersedia langsung buat ring, jika dinonaktifkan saat runtime maka ubah catat tidak tersedia; saat tidak tersedia langsung gunakan `epoll`. Kekurangan sumber daya sementara hanya fallback, tidak mengubah cache.
- Gagal berarti fallback: ketika `io_uring_setup` mengembalikan `ENOSYS`, `EPERM`, `EACCES`, atau `EINVAL`, catat sebagai tidak tersedia permanen dan beralih ke `epoll`; sistem dengan `io_uring_disabled=2` tidak dideteksi. Kesalahan lain di luar kekurangan sementara dilempar apa adanya dan tidak di-cache.
- Handle lintas-backend langsung error: menyerahkan soket atau file dari loop `epoll` ke driver `io_uring` akan menghasilkan `InvalidInput`, tidak akan menyentuh deskriptor yang tidak milik loop tersebut.
- Antarmuka kernel tanpa wrapper: submission queue entry, completion queue entry, dan shared ring header dipetakan byte-per-byte sesuai ABI kernel, diverifikasi oleh assert ukuran dan offset di waktu kompilasi, tanpa library wrapper pihak ketiga.
- Negosiasi fitur progresif: inisialisasi ring melakukan fallback flag `EINVAL` sesuai tingkat dukungan versi kernel; deteksi opcode dan registrasi deskriptor ring diaktifkan secara best-effort dan kembali ke jalur generik jika tidak tersedia.
- Hybrid cross-core wake: `LinuxWake` memegang awake flag, `eventfd`, dan deskriptor ring target; jika target core tidak sedang sleep, tidak ada sistem call yang dipicu — antar worker core diprioritaskan melalui `IORING_OP_MSG_RING` zero-handle delivery, thread biasa fallback ke `eventfd`.
- Pembatalan asinkron dan rekapitulasi orphan: `OpFuture` memindahkan ownership buffer ke slot context dan membaris pembatalan asinkron saat state in-flight dibuang; buffer, blok pinjaman buffer ring, atau deskriptor penerima baru dilepaskan setelah kernel melakukan delay return.
- Satu kali submit-and-wait: polling wake-up dan submit tersimpan masuk ke kernel melalui `submit_and_wait(1, ...)` yang sama, sehingga ronde tunggu tidak lagi membebani satu panggilan sistem ekstra untuk submit.
- Reuse buffer sementara: open jalur pendek dan scatter-gather kecil berbagi `ScratchPool` di dalam driver; buffer jalur dan tabel `iovec` dipakai ulang antar ronde, dan direclaim dengan throttle sesuai batas retensi saat idle.
- Pencarian slot tunggal: event penyelesaian menggunakan satu panggilan `get_checked_mut` untuk memvalidasi generasi sekaligus mengambil slot; penyelesaian yang sudah dilepas atau kedaluwarsa langsung dibuang tanpa pencarian tabel berulang.
- Destruct sinkron: `LinuxFile` dan `LinuxSock` berbagi `Rc<OwnedFd>` single-thread; operasi in-flight masing-masing memegang klon; `Drop` melepaskan secara cancellation-safe di thread pemanggil via `file_drop` / `sock_drop` bawaan tanpa mengantrikan tugas.
- Reclaim idle bersyarat: `has_dirty_reclaim` hanya diset true saat halaman yang dapat direclaim muncul di slab, hook reclaim terdaftar, atau buffer tersimpan melebihi batas retensi; loop spin dengan demikian dapat memblokir tanpa batas tanpa berputar.
- Slicing fitur orthogonal: `uring`, `poll` dan `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` masing-masing dikendalikan secara independen saat kompilasi; target non-Linux dikompilasi menjadi pustaka kosong, menjamin workspace tingkat atas dapat menyelesaikan pemeriksaan lintas platform.
- Deteksi perangkat keras dan lingkungan: deteksi topologi bersama membaca `cpu_capacity` setiap CPU yang diizinkan dalam satu kali penelusuran; snapshot langsung memberikan klasifikasi Perf/Eff akhir (daftar `/sys/devices/cpu_atom/cpus` dan nilai ekstrem `cpu_capacity`; jika keduanya tidak memiliki informasi, dianggap sebagai Perf). Modul `tune` menentukan kuota CPU dengan menelusuri rantai induk `cpu.max` cgroup v2 proses ini (atau `cpu.cfs_quota_us` di bawah mount `cpu,cpuacct` v1), serta menentukan mode daya rendah dari level platform ACPI atau status baterai; `ProfileEnv` dirakit oleh pembangun runtime `hio` dan hanya membawa ukuran halaman dasar serta prasetel, sedangkan kuota, mode daya rendah, dan snapshot topologi dikonversi saat menurunkan `HardwareProfile`. `probe_eff_cpu_li` memberikan daftar inti berkinerja efisien dalam deteksi yang sama; `confine_eff_cpu` membatasi worker yang memblokir pada himpunan tersebut; `bind_local_numa` mengatur `MPOL_PREFERRED` pada node NUMA dari inti pertama yang diizinkan, dan pemanggil yang sudah memiliki topologi beralih menggunakan `bind_local_numa_node` untuk menentukan node secara langsung; jika kernel tidak mendukung, izin tidak mencukupi, atau node berada di luar batas, mengembalikan `false` tanpa memicu kegagalan.
- Primitive Linux bersama: topologi, clock, signal engine, pemindaian direktori batch, derivasi proses, shared memory, file watching, dan kernel TLS diimplementasi secara terpusat oleh [hio_linux_sys](https://docs.rs/hio_linux_sys), crate ini hanya melakukan binding kontrak dan re-eksportasi.

## Fitur Gate

- Fitur default (`uring`, `poll`): kedua backend dapat dipilih
- `uring` (bersama mengaktifkan `hio_uring`): loop tipe completion `io_uring` dan konstanta opcode ring mentah `hio_uring`
- `poll` (bersama mengaktifkan `hio_epoll`): loop tipe ready `epoll`
- `net` (bersama mengaktifkan `hio_posix/net` dan kedua backend `net`): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` yang dipakai bersama oleh kedua backend; tabel slot file tetap `io_uring`
- `tcp` (bersama mengaktifkan `net`, `hio_posix/tcp`, dan kedua backend `tcp`): `TcpDriver`; pengelolaan paket masuk melalui ring buffer `io_uring` (termasuk pengisian ulang `ENOBUFS`) dan `SEND_ZC`, serta penggerak pengiriman dan penerimaan berbasis ready `epoll`
- `ktls` (bersama mengaktifkan `hio_linux_sys/ktls`): instalasi kunci `SOL_TLS` / `TCP_ULP`; saat `tcp` juga diaktifkan, `LinuxSock` mengimplementasikan `AsKtlsFd`, dan setelah fitur ini diaktifkan, `ktls_supported` melaporkan hasil deteksi, sedangkan `install_ktls` menginstal kunci pengiriman dan penerimaan melalui `install_ktls_stream`
- `udp` (bersama mengaktifkan `net`, `hio_posix/udp`, dan kedua backend `udp`): `UdpDriver`, pengiriman dan penerimaan massal, `set_ttl` / `dont_frag_ok`, serta jalur cepat nonblocking untuk lonjakan; `io_uring` juga menyediakan agregasi segmentasi GSO/GRO
- `uds` (bersama mengaktifkan `net`, `hio_posix/uds`, dan kedua backend `uds`): implementasi `UdsDriver`, koneksi, pengiriman, dan penerimaan asinkron untuk jalur `AF_UNIX` serta soket abstrak
- `fs` (bersama mengaktifkan `hio_posix/fs`, `hio_linux_sys/fs`, dan kedua backend `fs`): `LinuxFile`, pembacaan dan penulisan posisional `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, pre-alokasi, serta manajemen direktori
- `signal` (bersama mengaktifkan `hio_posix/signal`, `hio_linux_sys/signal`, dan kedua backend `signal`): `SignalDriver`, `LinuxSignal`; kedua backend berbagi prosesor `sigaction` serta slot deskriptor pembangun
- `shm` (bersama mengaktifkan `hio_linux_sys/shm` dan kedua backend `shm`): `ShmDriver` dan `LinuxShm`
- `proc` (bersama mengaktifkan `hio_linux_sys/proc` dan kedua backend `proc`): `ProcSpawnDriver`, `proc_spawn`, dan `proc_kill`
- `tty` (bersama mengaktifkan `hio_posix/tty` dan kedua backend `tty`): `TtyDriver` dan `PosixRawGuard`
- `watch` (bersama mengaktifkan `hio_linux_sys/watch` dan kedua backend `watch`): `WatchDriver`, pemantauan direktori, penantian keluar proses, penantian deskriptor mentah, serta `LinuxMountWatch` / `LinuxMountWatchHandle`

Minimal perlu `uring` atau `poll`, jika tidak target Linux gagal kompilasi. Saat `fs` dan `tcp` diaktifkan bersamaan, `LinuxDriver` mengimplementasi tambahan `SendFileDriver`: `io_uring` menggunakan pipe pool `splice`, `epoll` menggunakan `sendfile`.

## Struktur File

Crate ini hanya mempertahankan lapisan pemilihan backend dan handle portabel, implementasi kedua event loop berada di crate backend masing-masing.

- `src/lib.rs`: organisasi modul, fitur gate, dan ekspor publik di akar crate.
- `src/tune.rs`: tipe core P/E dan daftar core efisienergi, kuota CPU cgroup, status daya rendah, dan deteksi binding lokal NUMA.
- `src/select/mod.rs`: pemilihan `LinuxBackend`, deteksi sekali jalan, serta penerusan kontrak antara `LinuxDriver` / `LinuxWake` / `LinuxPlatform` dan berbagai enumerasi handle; makro deklaratif seperti `forward!`, `forward_pair!`, dan `forward_async_triple!` menghasilkan implementasi penerusan sesuai varian.
- `src/select/cache.rs`: cache tiga status ketersediaan `io_uring` tingkat proses (tidak diketahui, tersedia, tidak tersedia), dengan setiap inti kerja berbagi hasil deteksi yang sama.
- `src/select/fut.rs`: pengiriman langsung ke future berdasarkan backend, tanpa membungkus satu lapisan coroutine, sehingga menghindari satu kali polling tambahan dan mesin status yang berulang.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` yang dipakai bersama oleh kedua backend, serta instalasi kunci `AsKtlsFd` pada `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: meneruskan kontrak driver masing-masing ke `io_uring` atau `epoll` sesuai backend saat ini.
- Topologi, clock, mesin sinyal, pemindaian direktori massal, turunan proses, memori bersama, pemantauan file, dan TLS kernel diimplementasikan oleh hio_linux_sys; akar crate hanya mengekspor ulang `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle`, serta antarmuka kTLS.
- Implementasi berbasis penyelesaian `io_uring` (ABI kernel, ring, pembatalan, wake, soket, buffer ring, dan primitive file) terdapat di [hio_uring](https://docs.rs/hio_uring).
- Implementasi berbasis kesiapan `epoll` terdapat di [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demonstrasi cross-thread wake, async no-op, dan pengembalian buffer saat timeout.

## Penggunaan dan Antarmuka

Contoh lengkap yang dapat dieksekusi di bawah sesuai dengan `examples/wake_cancel.rs`:

```rust
//! Wake campuran, nop asinkron, dan pengembalian buffer timeout pada satu event loop Linux.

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

  /// Perulangan io_uring.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Jalankan demo.
  pub fn run() -> io::Result<()> {
    // Nop mentah dan slot timeout hanya ada di backend berbasis penyelesaian.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Thread sistem biasa tidak memegang ring, sehingga hanya bisa menaikkan penghitung event.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Nop asinkron diselesaikan melalui loop yang sama.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timeout mempertahankan buffer tetap hidup, setelah jatuh tempo dikembalikan apa adanya.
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

### Pemilihan backend

- `LinuxBackend::Auto` secara default melakukan deteksi otomatis: variabel lingkungan `HIO_LINUX_BACKEND` diprioritaskan, kemudian membaca `/proc/sys/kernel/io_uring_disabled`, terakhir memverifikasi dengan satu `io_uring_setup` nyata; ring yang berhasil dibuat langsung digunakan, tidak membuat ring deteksi tambahan.
- `HIO_LINUX_BACKEND` menerima `auto`, `uring`, `io_uring`, `epoll`, dan `poll`, nilai lain mengembalikan `InvalidInput`.
- `LinuxDriver::with_backend` dapat memaksa backend secara eksplisit; backend yang tidak dikompilasi mengembalikan `Unsupported`.
- `LinuxDriver::backend` mengembalikan `IoUring` atau `Epoll` yang sebenarnya digunakan.
- `LinuxPlatform::new_driver` ekuivalen dengan `LinuxDriver::new`, menggunakan mode otomatis.

### Driver Dasar dan Cross-Core Wake

- `LinuxPlatform` mengimplementasikan `Platform`, melalui `new_driver` membuat `Rc<LinuxDriver>` yang terikat ke thread saat ini dan `LinuxWake` yang dapat dikirim lintas thread.
- `LinuxDriver` mengimplementasikan `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), serta menyediakan `cfg`, `live_slot_cnt`, `as_uring`, dan `as_epoll`. Metode tipe completion dan metode pengamatan ring (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) merupakan milik perulangan konkret, dan dipanggil setelah `UringDriver` diperoleh lewat `as_uring()`.
- `LinuxWake` mengimplementasi `RemoteWake`, `wake` untuk thread biasa, `wake_from_core` secara prioritas menggunakan message ring langsung saat thread pemanggil memegang driver dan kedua ujung adalah `io_uring`, jika tidak fallback ke `eventfd`.

### Deteksi Topologi dan Jam

- `LinuxTopo` mengimplementasikan `Topology`, membaca CPU sistem, node NUMA, grup hyperthreading, dan batasan cpuset/cgroup serta menyediakan core affinity binding.
- `LinuxClock` mengimplementasikan `Clock`, `mono_now_ns` mengembalikan timestamp nanosecond monoton.
- `platform::IS_NATIVE` menunjukkan apakah build saat ini ditargetkan ke platform Linux.

### Socket Generik dan Tabel File Fixed

Perlu mengaktifkan fitur `net`.

- `UnboundSock` membungkus deskriptor soket underlying yang belum terikat ke event loop spesifik (mengimplementasi `AsRawFd` dan `AsFd`, `domain` / `sock_type` untuk melihat family protokol dan tipe), dapat dimigrasikan ke target core melalui `sock_adopt`.
- `LinuxSock` terdiri dari varian `io_uring` atau `epoll`, menyediakan `raw_fd`, `domain`, `sock_type`, dan `detach_fd`; varian `io_uring` juga memiliki indeks slot file tetap `fixed_idx`, saat dekonstruksi ownership secara otomatis mendaftarkan ulang slot dan menutup deskriptor.
- `LinuxBufPool`, `LinuxManagedBuf`, dan `LinuxManagedBufRaw` menyediakan buffer penerimaan yang dikelola berdasarkan arena halaman, mengamati `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, dan `mapped_byte_cnt`, serta dapat langsung `alloc` untuk menyewa satu buffer (mengembalikan `IoResult`); saat `tcp` juga diaktifkan, varian `io_uring` memiliki tambahan `pbuf_active`, `pbuf_inc`, dan `enobuf_cnt`. Ketiga pengamatan tersebut mengembalikan `None` pada pool `epoll` (backend tipe ready tidak memiliki provided buffer ring), sedangkan pool tipe completion selalu mengembalikan nilai konkret; varian `epoll` menyewa buffer sesuai kebutuhan berdasarkan petunjuk byte dari kernel.
- Kedua backend `LinuxDriver` mengimplementasi `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, default `sock_drop`); observasi tabel file tetap (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) mengembalikan nol di bawah `epoll`.

### Transfer TCP dan Enkripsi Kernel

- Setelah mengaktifkan fitur `tcp`, `LinuxDriver` mengimplementasikan `TcpDriver`, mencakup `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (mendukung TFO connection), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, dan `tcp_shutdown`.
- Saat `tcp` dan `ktls` diaktifkan bersamaan, diekspor konstanta `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*`, serta rangkaian struktur `TlsCryptoInfo`. Implementasi `AsKtlsFd` pada `LinuxSock` melaporkan hasil cache `probe_kernel_tls` lewat `ktls_supported`, sedangkan `install_ktls` menyuntikkan kunci pengiriman dan penerimaan setelah menolak handle non-streaming via `install_ktls_stream`.

### Batch UDP dan Agregasi Segmentasi

Perlu mengaktifkan fitur `udp`.

- `LinuxDriver` mengimplementasikan `UdpDriver`, mencakup konfigurasi sinkron (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), pengiriman dan penerimaan satu paket serta batch secara asinkron (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), dan jalur cepat nonblok (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Batas atas per batch ditentukan oleh kapasitas batch; batas muatan per paket GSO menyusut sesuai keluarga protokol menjadi 65507 byte untuk IPv4 / 65487 byte untuk IPv6 asli (setelah probe `gso_max_seg` gagal atau diturunkan, nilainya kembali ke 1). Jika kernel tidak mendukung `UDP_SEGMENT` atau melaporkan error karena melampaui batas, pengiriman otomatis dibagi atau beralih ke jalur `sendmmsg`.

### Unix Domain Socket

Perlu mengaktifkan fitur `uds`.

- `LinuxDriver` mengimplementasikan `UdsDriver`, menyediakan `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, dan `uds_shutdown`, mendukung socket path dan abstract namespace.

### Operasi File dan Zero-Copy Send

- Setelah fitur `fs` diaktifkan, `LinuxFile` (`raw_fd` dan `AsRawFd`) diekspor, `LinuxDriver` mengimplementasi `FsDriver`, `Cap::direct_io` bernilai true, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (di `io_uring` `SyncMode::Data` dan `SyncMode::Barrier` menggunakan `IORING_FSYNC_DATASYNC`, di `epoll` berkorespondensi dengan `fdatasync`, `SyncMode::Full` menggunakan `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, serta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Saat `fs` dan `tcp` diaktifkan bersamaan, `LinuxDriver` mengimplementasi `SendFileDriver::send_file_raw`: `io_uring` meng-cache pipe berpasangan dalam core dan menggunakan `splice` untuk transfer asinkron interval file ke soket streaming, `epoll` menggunakan `sendfile(2)` untuk pengiriman zero-copy yang sama.
- `io_uring` mendukung buffer tetap: `register_buf_li` mendaftarkan `IORING_REGISTER_BUFFERS` dengan daftar `IoSliceRaw`, `file_read_fixed_at` dan `file_write_fixed_at` menggunakan indeks slot untuk `READ_FIXED` / `WRITE_FIXED`, menghemat overhead page lock per transfer; `unregister_buf_li` mendaftarkan ulang, dan saat dekonstruksi driver secara otomatis mendaftarkan ulang sebelum menutup ring.
- `register_buf_li` adalah metode `unsafe`: selama periode registrasi, alamat dan panjang buffer harus tetap valid, tidak boleh dilepaskan atau dialokasikan ulang. Backend `epoll` tidak memiliki tabel buffer tetap, registrasi mengembalikan `Unsupported`, pembatalan registrasi adalah no-op.

### Cross-Build Non-Linux

Di target non-Linux, driver, tipe jaringan, dan file tidak diekspor, tubuh crate kosong, menjamin workspace tingkat atas dapat menyelesaikan kompilasi dan pemeriksaan lintas platform di lingkungan macOS, Windows, dll.

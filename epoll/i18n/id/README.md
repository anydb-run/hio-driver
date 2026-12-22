# hio_epoll

Backend siap-siaga Linux untuk runtime hio. Mengelola loop event single-core melalui satu deskriptor `epoll`, menyediakan wake-up lintas thread, topologi dan clock, manajemen ready socket, TCP, UDP, socket domain Unix, operasi file, penangkapan sinyal, dan pengiriman `sendfile`.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) dapat digunakan secara langsung, atau dalam mode otomatis dapat beralih kembali ke crate ini saat kernel tidak mendukung `io_uring` (misalnya versi di bawah 5.1) atau saat hak akses kontainer terbatas. Keduanya berbagi satu set tipe publik dan kontrak driver [hio_trait](https://docs.rs/hio_trait), sehingga protokol lapisan atas tidak perlu mengetahui backend aktual yang digunakan.

`epoll` tidak dapat mendorong file biasa; panggilan yang melibatkan disk diserahkan ke thread disk pool bersama yang di-start on-demand, dan event penyelesaian kembali ke loop event saat wake-up.

## Fitur Utama

- Loop event single-deskriptor: `epoll_create1` membuat loop, `epoll_pwait2` memanen ready dengan timeout nanosecond (kernel lama fallback ke `epoll_wait` dengan pembulatan ke atas milidetik), maksimum 128 event per putaran, dan setelah reiklaim idle mempertahankan 32 slot.
- Pemicu tepi: saat socket di-accept, minat baca `EPOLLIN | EPOLLET | EPOLLRDHUP` didaftarkan sekali, dan tepi sisi baca hanya melaporkan transisi status yang sesungguhnya. `EPOLLET` berlaku berdasarkan entri pendaftaran, bukan berdasarkan bit peristiwa, sehingga minat tulis `EPOLLOUT` juga merupakan pemicu tepi: saat penulis berhenti untuk pertama kalinya, minat ini digabungkan ke dalam entri pendaftaran yang sama dan tetap ada. Setelah itu, setiap kali penulisan menemui `EAGAIN`, kernel akan melaporkan tepi dapat-tulis yang baru; saat penulisan stabil dan berhenti, `EPOLL_CTL_MOD` tidak lagi dihasilkan. Setiap socket mencatat pola minat yang telah didaftarkan oleh kernel, dan hanya mengubah pendaftaran saat konfigurasi pertama kali; jika modifikasi gagal, bit siap dalam cache akan dihapus dan kesalahan diserahkan ke penantian berikutnya, tanpa pernah dianggap sebagai status siap.
- Gating cache ready sisi baca: jika satu baca lebih pendek dari kapasitas buffer, socket terbukti kosong, `RD_READY` / `RD_ASSUMED` segera dibersihkan, dan terima berikutnya berhenti di `epoll_pwait2`; jika baca memenuhi jendela penuh, bit cache dipertahankan, kernel dengan trigger edge tidak akan melaporkan ulang state readable yang sama, sehingga bit cache memungkinkan terima berikutnya masuk langsung ke kernel tanpa berhenti permanen. Hasil nol byte (half-close dari peer) juga mempertahankan bit cache, baca selanjutnya tetap mengembalikan 0 langsung. Dokumentasi modul menyatakan invariant "drain hingga `EAGAIN` atau pertahankan jendela penuh" ini.
- Cache siap dan verifikasi generasi: pembungkus handle berbagi `Sock` dari engine [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs), secara langsung memegang `Rc<SockReady>`. Jalur panas membaca bit cache tanpa meminjam driver atau memeriksa tabel; `SockReadyTable` memverifikasi generasi `ReadyKey` untuk setiap slot, sehingga peristiwa kernel yang terlambat tidak akan mengenai slot yang telah dilepaskan atau digunakan kembali.
- Isolasi half-close dan error kadaluarsa: `EPOLLRDHUP` dicatat sebagai `RD_EOF`, hanya menunjukkan peer menutup sisi tulis, tidak membangunkan wait tulis; saat `WouldBlock` dijumpai, bit cache dan `RD_ERR` yang kadaluarsa dibersihkan, error yang masih ada dilaporkan oleh `EPOLLERR` berikutnya.
- Pengiriman tanpa sinyal: path `send` secara seragam menggunakan `MSG_NOSIGNAL`, reset dari peer dikembalikan sebagai error, tidak menghasilkan `SIGPIPE`.
- Busy-polling socket: saat `DriverCfg.net_busy_poll_us` non-nol, socket yang diadopsi (termasuk `sock_from_std_tcp` / `sock_from_std_udp`) sekali kali mengatur `SO_BUSY_POLL`, dan `SO_INCOMING_CPU` di-set sesuai core tempat thread pemanggil saat ini berada, agar stack jaringan menjaga soft IRQ penerimaan paket socket tersebut di core yang sama. Jika kernel tidak mendukung atau menolak salah satu opsi, path interupsi default tetap dipertahankan dan adopsi tetap berhasil.
- Wake-up lintas thread: `EpollWake` terdiri dari `eventfd` dan `AwakeFlag` bersama. Saat loop target berjalan hanya flag yang di-set, counter baru ditulis saat target akan sleep; wake-up setelah loop ditutup adalah no-op.
- Putaran bersih tanpa borrow: status armed sinyal di-cache di `EpollDriver`, saat tidak ada listener seluruh putaran melewati borrow status sinyal; empat queue deferred-release thread-local diperiksa kekosongan terlebih dahulu, putaran kosong tidak melakukan downgrade referensi lemah dan tidak mengambil borrow queue.
- Reuse tabel slot ber-generasi: slot untuk listener direktori / proses / deskriptor mentah dan mount ditangani oleh `GenSlab` dari [hio_slab](https://docs.rs/hio_slab), penempatan O(1) berdasarkan indeks dan generasi, event kernel yang terlambat tidak akan mengenai slot yang sudah dibebaskan atau digunakan ulang.
- Pendaftaran permanen untuk pemantauan bersama: pemantauan direktori milik driver berbagi satu deskriptor `inotify`. Pada penggunaan pertama, pendaftaran dilakukan sekali; setelah itu, hanya minat sekali pakai yang dipasang ulang, dan tidak ada penambahan atau penghapusan pendaftaran kernel setelah penantian selesai. `LinuxDirWatch` eksternal mendaftarkan deskriptornya sendiri di slot terpisah setiap kali menunggu; saat ditutup, deskriptor tersebut dilepaskan bersama slotnya, dan setiap jalur konkuren memiliki waker sendiri. Antrean pelepasan tertunda membawa kepemilikan deskriptor, sehingga pembatalan yang terlambat tidak akan secara keliru menghapus pendaftaran baru yang menggunakan nomor yang sama.
- Reuse fondasi bersama: [hio_posix](https://docs.rs/hio_posix) menyediakan thread pool file dan helper socket, [hio_linux_sys](https://docs.rs/hio_linux_sys) menyediakan topologi, clock, mesin sinyal, scan direktori batch, spawn proses, memori bersama, file watching, dan polling deskriptor mentah; kedua backend Linux berbagi implementasi yang sama.
- Zero-copy di dalam kernel: saat `fs` dan `tcp` diaktifkan secara bersamaan, `SendFileHost` diimplementasikan untuk mengirimkan rentang file ke socket streaming melalui `libc::sendfile`, dengan batas per panggilan ditentukan oleh `TRANSFER_MAX` dari hook ini (1 MiB). Sebelum setiap blok dipanggil, bit dapat-tulis dalam cache diperiksa terlebih dahulu; jika belum siap, eksekusi akan berhenti. Setelah buffer pengiriman penuh, transmisi dilanjutkan pada putaran berikutnya saat penulisan kembali siap.
- Destructure sinkron: `Drop` `EpollSock` secara cancel-safe di thread pemanggil mendaftarkan ulang interest, mengembalikan slot, menutup deskriptor, dan membangunkan task yang tertahan; `EpollFile` berbagi deskriptor via `Rc<OwnedFd>`, operasi in-flight masing-masing memegang clone, pemilik terakhir yang menutup. Lapisan atas langsung membuang handle melalui `sock_drop` / `file_drop` default, pelepasan tidak mendistribusikan task.
- Slice fitur ortogonal: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` masing-masing digerbangkan, primitif terkait dimasukkan berdasarkan kebutuhan; target non-Linux tetap dapat dikompilasi.

## Pintu Fitur

- Fitur kosong default: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (mengaktifkan juga `hio_posix/net`, `hio_reactor/net`, `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, status siap soket, serta `NetDriver` / `NetStdDriver`
- `tcp` (mengaktifkan juga `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementasi `TcpDriver`, kirim-terima vektor, penerimaan paket terkelola berdasarkan blok sewa kelas ukuran adaptif
- `udp` (mengaktifkan juga `net`, `hio_posix/udp`, `hio_reactor/udp`): implementasi `UdpDriver`, kirim-terima massal, kirim-terima ECN, dan pengiriman terpecah
- `uds` (mengaktifkan juga `net`, `hio_posix/uds`, `hio_reactor/uds`): implementasi `UdsDriver`, soket jalur dan ruang nama abstrak
- `fs` (mengaktifkan juga `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, mesin bersama [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)
- `ktls` (mengaktifkan juga `hio_linux_sys/ktls`): saat `tcp` diaktifkan bersamaan, `EpollSock` mengimplementasikan `AsKtlsFd`, `ktls_supported` melaporkan hasil deteksi, `install_ktls` menginstal kunci kirim-terima melalui `install_ktls_stream`
- `signal` (mengaktifkan juga `hio_posix/signal`, `hio_linux_sys/signal`): `SignalDriver`, handle sinyal berupa `LinuxSignal` dari hio_linux_sys
- `shm` (mengaktifkan juga `hio_linux_sys/shm`): `ShmDriver` dan `EpollShm`
- `proc` (mengaktifkan juga `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn`, dan `proc_kill`
- `tty` (mengaktifkan juga `hio_posix/tty`): `TtyDriver` dan `EpollRawGuard`
- `watch` (mengaktifkan juga `hio_linux_sys/watch`): `WatchDriver`, pemantauan direktori, penantian proses berakhir, penantian deskriptor mentah, dan pemantauan tabel mount `EpollMountWatch`

Saat `fs` dan `tcp` diaktifkan bersamaan, `EpollDriver` juga mengimplementasikan `SendFileHost` dan `SendFileDriver`.

## Tata Letak File

- `src/lib.rs`: organisasi modul, gating fitur, dan ekspor publik root crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, loop event `epoll`, status kesiapan bersama `ReactorInner`, pembuangan bantu dan antrean tertunda `hio_slab::DeferQueue` (perubahan minat tulis, pelepasan socket/listener).
- `src/wake.rs`: `EpollWake` yang terdiri dari `eventfd` dan `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, implementasi `ReactorHost`, forwarding `NetDriver` / `NetStdDriver` ke mesin bersama, serta gating cache ready sisi baca (`note_stream_read`).
- `src/tcp.rs`: forwarding `TcpDriver` dan pengiriman scatter `MSG_NOSIGNAL` pada `StreamVecHost`.
- `src/udp.rs`: forwarding `UdpDriver` dan fallback per-paket `UdpBatchHost`.
- `src/uds.rs`: forwarding `UdsDriver`; path dan namespace abstrak di-encode oleh mesin bersama.
- `src/fs.rs`: handle `EpollFile` opaque, binding `FsBlockHost` dan forwarding `FsDriver`; operasi umum disediakan oleh `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, read/write scatter-gather, rentang lock, link dan timestamp.
- `src/fs_bulk.rs`: menyerahkan scan direktori batch dan kueri info volume dari hio_linux_sys untuk dieksekusi oleh disk pool.
- `src/signal.rs`: `SignalDriver`, terhubung ke registri sinyal level-proses hio_linux_sys.
- `src/watch.rs`: `WatchDriver` dan tabel slot token berbasis `GenSlab`; tunggu direktori, keluar proses, dan deskriptor mentah.
- `src/mount.rs`: tabel penempelan memantau `EpollMountWatch` dan tabel slot penempelan berbasis `GenSlab`; setiap penantian multiplex pada pemantauan yang sama memiliki satu entri `hio_slab::wait::WaitSet` yang terdaftar, pembatalan hanya menghapus dirinya sendiri, dan kedatangan peristiwa membangunkan semua penantian yang masih hidup.
- `src/proc.rs`: `ProcSpawnDriver`, mengikat implementasi spawn proses hio_linux_sys.
- `src/shm.rs`: `ShmDriver` dan `EpollShm`.
- `src/splice.rs`: implementasi `SendFileHost`, batas sekali 1 MiB dan satu kali `libc::sendfile`; `SendFileDriver` meneruskan ke kerangka bersama `send_file_range`, pengulangan dan backoff ditangani di hio_reactor.
- `src/net_ext.rs`: tuning socket dan ekspor handle native `NetExtDriver`.
- `src/uds_pass.rs`: passing multi-deskriptor, `MAX_PASS_FD` dan helper kirim-terima berasal dari mesin bersama.
- `src/tty.rs`: mode raw terminal dan baca-tulis dimensi.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs`, dan `epoll.rs` mencakup gerbang kesiapan, tabel slot, dan antrean tertunda; tes integrasi berada di direktori akar `tests/`.
- Topologi dan clock disediakan oleh hio_linux_sys, crate ini tidak mengekspor ulang.

## Penggunaan dan Antarmuka

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Thread lain dapat clone EpollWake lalu memanggil wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Driver Dasar dan Wake-up Lintas Thread

- `EpollPlatform` mengimplementasikan `Platform`: `probe_topo` mengembalikan `LinuxTopo` dari hio_linux_sys, `new_driver` membuat `Rc<EpollDriver>` yang terikat ke thread saat ini dan `EpollWake` yang dapat di-clone lintas thread. `EpollDriver::new` bersifat privat, konstruksi selalu melalui entri ini.
- `EpollDriver` mengimplementasikan `IoDriver`: `flush_submit` (model ready tidak memiliki queue submit, mengembalikan jumlah pengiriman sinyal yang sudah terkunci di putaran ini), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (mengembalikan deskriptor `epoll`), dan `local_wake`.
- `EpollDriver::cfg()` mengembalikan `DriverCfg` yang berlaku: sebelum konstruksi, parameter diverifikasi terlebih dahulu; `SqPoll`, `IoPoll`, dan `napi` dinormalisasi menjadi penantian interupsi, anggaran polling sibuk soket dan `setup_tier` dipertahankan apa adanya; `register_aux_drain` mendaftarkan hook pengosongan bantuan dengan referensi lemah; setelah `fs` diaktifkan, `fs_pool_started` dan `fs_pool` masing-masing melaporkan dan memulai pool disk untuk siklus ini.
- `EpollWake` mengimplementasikan `RemoteWake`, `wake` dapat dipanggil dari thread mana pun. Handle dihasilkan oleh `new_driver`, clone berbagi `eventfd` yang sama; setelah loop ditutup, panggilan menjadi no-op.
- `hio_posix::aux::AuxDrain::drain` mengembalikan jumlah entri yang diproses di putaran ini. `submit_wait` mengdrain sumber yang terdaftar sekali sebelum sleep dan sekali setelah return; entri yang didorong oleh thread inti tidak perlu menunggu timer.

### Topologi dan Clock

- `LinuxTopo` dari hio_linux_sys mengimplementasikan `Topology`, membaca logical CPU yang diizinkan dan menyediakan `pin_current`, `pin_verify` untuk core pinning.
- `LinuxClock` dari hio_linux_sys mengimplementasikan `Clock`, `now_ns` membaca monotonik clock; `mono_now_ns` mengembalikan timestamp nanosecond dari clock yang sama.
- `platform::IS_NATIVE` menunjukkan apakah build saat ini ditujukan untuk platform Linux.

### Socket dan Buffer

Memerlukan fitur `net` diaktifkan.

- `UnboundSock` membungkus deskriptor yang belum terikat ke loop mana pun, mengimplementasikan `AsRawFd` dan `AsFd`, dapat melihat keluarga protocol dan tipe via `domain`, `sock_type`, dan bermigrasi per-nilai ke target core.
- `EpollSock` adalah socket yang telah diadopsi oleh loop, menyediakan `raw_fd`, `domain`, `sock_type`, dan `AsRawFd`. Tipe ini tidak dapat lintas thread; setelah ditutup `raw_fd` mengembalikan `-1`.
- `EpollBufPool` dan `EpollManagedBuf` masing-masing adalah alias tipe dari `ManagedBufPool` dan `ManagedBuf` di [hio_buf](https://docs.rs/hio_buf), berbagi implementasi yang sama dengan backend lainnya.
- `EpollDriver` mengimplementasikan `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close`, dan `sock_drop` default; juga mengimplementasikan `NetStdDriver`, menyediakan `sock_from_std_tcp` dan `sock_from_std_udp`.
- Deskriptor baru secara seragam di-set non-blocking dan `FD_CLOEXEC`, dan opsi seperti reuse alamat, buffer kirim-terima, serta `IPV6_V6ONLY` diterapkan sesuai `SockCfg`.

### TCP dan Kirim File

Memerlukan fitur `tcp` diaktifkan.

- `EpollDriver` mengimplementasikan `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, dan `tcp_shutdown`.
- `tcp_connect_with` terlebih dahulu menyelesaikan koneksi biasa lalu mengirim paket pertama; koneksi asinkron menggunakan ready writable sebagai sinyal, dan `SO_ERROR` untuk membedakan berhasil dengan ditolak.
- `tcp_recv_managed` hanya menerima read-ready yang dikirimkan kernel, menyewa blok pool per kelas ukuran adaptif 3-bit per socket (K1/K2/K4/K16/K64, awal K4): jika baca memenuhi kapasitas blok naik satu tingkat, setelah baca pendek beruntun turun satu tingkat, `EAGAIN` mempertahankan tingkat. Path panas tidak lagi memanggil `FIONREAD`, dan tidak lagi memerlukan `MSG_PEEK` untuk memverifikasi edge usang; `FIONREAD` hanya dipertahankan sebagai antarmuka kueri kemampuan publik `NetExtDriver::sock_fionread`.
- Receive vektor menggunakan `readv`, kirim vektor menggunakan `sendmsg` dengan `MSG_NOSIGNAL`, `iovec` hingga 16 diletakkan di stack, di atas itu dipindahkan ke heap dan dibatasi `UIO_MAXIOV`. `tcp_send_zc` tidak memiliki path zero-copy di `epoll`, sama dengan `tcp_send`.
- Saat `fs` dan `tcp` diaktifkan secara bersamaan, `SendFileDriver::send_file_raw` menyerahkan rentang file ke kerangka bersama `send_file_range`; validasi, backoff bit dapat ditulis, dan klasifikasi kesalahan semuanya ditangani di `hio_reactor`, dan crate ini hanya melakukan satu kali `sendfile`. Panjang nol dikembalikan sebagai `Ok(0)` sebelum clamping, dan `sendfile` akan menafsirkannya sebagai pengiriman hingga akhir file; panjang dipangkas ke rentang yang dapat direpresentasikan oleh `i64`, dan offset di luar batas hanya dilaporkan sebagai kesalahan jika panjangnya lebih besar dari nol.
- Setelah `ktls` diaktifkan, implementasi `AsKtlsFd` pada `EpollSock` melaporkan hasil cache `probe_kernel_tls` melalui `ktls_supported`; `install_ktls` menolak handle non-streaming melalui `install_ktls_stream` sebelum menginstal kunci pengiriman dan penerimaan; bit kemampuan `ktls` pada `EpollDriver` sama dengan `all(tcp, ktls)`, dan bernilai false jika tidak diaktifkan.

### Transfer UDP

Memerlukan fitur `udp` diaktifkan.

- `EpollDriver` mengimplementasikan `UdpDriver`: konfigurasi sinkron `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; kirim-terima asinkron `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; jalur cepat non-blocking `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Batatas per batch ditentukan oleh kapasitas batch. Pengiriman dan penerimaan batch lebih dulu mencoba menyelesaikan seluruh batch dengan satu kali `recvmmsg` atau `sendmmsg`; jika kernel tidak mengimplementasikannya, sistem fallback ke `recvmsg` dan `sendmsg` per paket.
- `set_gro` mengatur `UDP_GRO`; `gso_max_seg` melakukan satu kali set probe untuk mendeteksi dukungan `UDP_SEGMENT`, dan mengembalikan batas atas payload berdasarkan keluarga alamat (65507 untuk IPv4, 65487 untuk IPv6); jika probe gagal atau reset gagal, mengembalikan 1; `udp_send_gso` menggabungkan segmen-segmen ke dalam satu kali `sendmsg` dengan `UDP_SEGMENT`, dan jumlah segmen dibatasi oleh kapasitas segmentasi.
- Alamat tujuan socket yang sudah terhubung divalidasi oleh peer yang di-cache saat adopsi dan `udp_connect`, batch send tidak memanggil `getpeername` per batch; jika alamat tujuan tidak cocok tetap ditolak dengan `EISCONN`.

### Socket Domain Unix

Memerlukan fitur `uds` diaktifkan.

- `EpollDriver` mengimplementasikan `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, dan `uds_shutdown`, mendukung path sistem file dan nama abstrak dengan byte pertama NUL.
- Saat `uds_bind` menemukan `EADDRINUSE`, path terlebih dahulu diperiksa; hanya entri usang yang masih berupa file socket dan menolak koneksi yang dihapus lalu di-retry, listener aktif dan file biasa tetap dipertahankan.

### Operasi File

Memerlukan fitur `fs` diaktifkan.

- `EpollFile` menyediakan `raw_fd`, `AsRawFd`, dan `Debug`. Setelah ditutup `raw_fd` mengembalikan `-1`.
- `EpollDriver` mengimplementasikan `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` default, serta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` mendukung `O_DIRECT` dan hint untuk mematikan cache; baca-tulis posisional menggunakan `pread` dan `pwrite`, tidak menggeser kursor file bersama; `SyncMode::Data` dan `Barrier` pada `file_sync` menggunakan `fdatasync`, `Full` menggunakan `fsync`.
- `EpollDriver` mengimplementasikan `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link`, dan `fs_set_time`.

### Sinyal

Memerlukan fitur `signal` diaktifkan.

- `EpollDriver` mengimplementasikan `SignalDriver`, `Cap::signal` bernilai `POSIX_SUPPORTED`, dan menyediakan `signal_open`, `signal_next`, serta `signal_close`; handle sinyal adalah `hio_linux_sys::signal::LinuxSignal`, berbagi registri dan handler sinyal level-proses yang sama dengan backend `io_uring`.
- Status armed di-cache di driver, `signal_open` set true, `signal_close` dan penutupan loop meng-refresh sesuai status aktual; putaran tanpa listener tidak melakukan borrow status sinyal.

### Build Lintas Platform

Di target non-Linux, isi crate kosong, tidak ada tipe driver, jaringan, file, maupun sinyal. Workspace lapisan atas dapat menyelesaikan kompilasi dan pemeriksaan lintas platform di lingkungan macOS, Windows, dll.

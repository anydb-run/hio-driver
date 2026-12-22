# hio_epoll

Backend jenis kesiapan Linux untuk runtime hio. Ia menampung kitaran peristiwa teras tunggal dengan pendaftar `epoll` tunggal, dan menyediakan rangsangan rentas thread, topologi dan jam, pengurusan kesiapan soket, TCP, UDP, soket domain Unix, operasi fail, pengawasan isyarat serta penghantaran `sendfile`.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) boleh digunakan secara terus, atau dalam mod automatik boleh beralih kepadanya apabila kernel tidak menyokong `io_uring` (contohnya, versi di bawah 5.1) atau apabila kebenaran kontena terhad. Kedua-duanya berkongsi set jenis awam dan kontrak pemacu [hio_trait](https://docs.rs/hio_trait) yang sama, jadi protokol lapisan atas tidak perlu mengetahui backend sebenar.

`epoll` tidak dapat memacu fail konvensional; panggilan yang melibatkan cakera diserahkan kepada thread kolam cakera kongsi yang dimulakan mengikut keperluan, dan peristiwa siap digunakan kembali kitaran peristiwa melalui rangsangan.

## Ciri utama teras

- Kitaran peristiwa pendaftar tunggal: `epoll_create1` mencipta kitaran, `epoll_pwait2` mengumpul peristiwa siap dengan masa tamat nanodetik (teras lama jatuh kembali kepada `epoll_wait` pembundar ke atas milidetik), maksimum 128 peristiwa dalam satu pusingan, 32 slot disisihkan selepas kutipan keadaan kosong.
- Pencetus pinggir: semasa penerimaan soket, minat baca `EPOLLIN | EPOLLET | EPOLLRDHUP` didaftarkan sekali sahaja; bahagian baca pada pinggir hanya melaporkan peralihan keadaan yang sebenar. `EPOLLET` berkuat kuasa mengikut entri pendaftaran, bukan mengikut bit peristiwa; oleh itu, minat tulis `EPOLLOUT` juga dicetuskan pada pinggir: ia digabungkan ke dalam pendaftaran yang sama semasa penulis berhenti buat kali pertama dan kekal di situ. Selepas itu, setiap kali penulisan menghadapi `EAGAIN`, kernel akan melaporkan pinggir boleh tulis yang baharu; penantian tulis dalam keadaan stabil tidak lagi menghasilkan `EPOLL_CTL_MOD`. Setiap soket merekodkan mod minat yang telah didaftarkan oleh kernel dan hanya mengubah pendaftaran semasa persediaan kali pertama; kegagalan pengubahsuaian akan membersihkan bit sedia dalam cache dan menyerahkan ralat kepada penantian seterusnya, tanpa sekali-kali menganggapnya sebagai sedia.
- Gerbang kekangan kesiapan sisi baca: apabila bacaan sekali lebih pendek daripada keupayaan penimbal, soket dibuktikan telah dikosongkan, segera hapuskan `RD_READY` / `RD_ASSUMED`, penerimaan seterusnya berhenti di `epoll_pwait2`; apabila baca penuh tingkap, kekangan bit disimpan, teras pemicu tepi tidak akan melaporkan status boleh baca yang sama secara berulang, bit kekangan membolehkan penerimaan seterusnya terus masuk ke teras tanpa berhenti selama-lamanya. Hasil sifar (penutup separa lawan) juga mengekalkan bit kekangan, bacaan seterusnya terus kembali 0. Dokumentasi mod menyatakan invariant "kosong sehingga `EAGAIN` atau kekangan tingkap penuh" ini.
- Cache sedia dan pengesahan generasi: pembungkus pemegang berkongsi `Sock` enjin [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs), memegang `Rc<SockReady>` secara terus. Laluan panas membaca bit cache tanpa meminjam pemacu atau menyemak jadual; `SockReadyTable` mengesahkan generasi `ReadyKey` bagi setiap slot, supaya peristiwa kernel yang lewat tidak akan mengenai slot yang telah dibebaskan atau digunakan semula.
- Pengasingan ralat penutup separa dan tamat tempoh: `EPOLLRDHUP` direkod sebagai `RD_EOF`, hanya menunjukkan lawan menutup sisi tulis, tidak merangsang penunggu tulis; apabila berhadapan `WouldBlock`, hapuskan bit kekangan dan `RD_ERR` tamat tempoh, ralat yang masih wujud akan dilaporkan oleh `EPOLLERR` seterusnya.
- Tanpa penghantaran isyarat: laluan `send` secara seragam membawa `MSG_NOSIGNAL`, reset lawan dikembalikan sebagai ralat, tidak menghasilkan `SIGPIPE`.
- Pengintipan sibuk soket: apabila `DriverCfg.net_busy_poll_us` bukan sifar, soket diangkat (termasuk `sock_from_std_tcp` / `sock_from_std_udp`) menetapkan `SO_BUSY_POLL` sekali, dan mengikut teras semasa thread panggilan menetapkan `SO_INCOMING_CPU`, supaya lapisan rangkaian mengekalkan interupsi lembut penerimaan soket ini di teras yang sama. Apabila teras tidak menyokong atau menolak mana-mana pilihan, hanya kekalkan laluan interupsi lalai, pengangkatan masih berjaya.
- Rangsangan rentas thread: `EpollWake` terdiri daripada `eventfd` dan `AwakeFlag` kongsi. Kitaran sasaran sedang berjalan hanya tetapkan bendera, tulis pengira hanya apabila kitaran sasaran hampir tidur; rangsangan selepas kitaran ditutup adalah operasi kosong.
- Pusingan bersih tanpa pinjaman: keadaan pengawasan isyarat dikekangan di `EpollDriver`, pusingan penuh skip pinjaman keadaan isyarat apabila tiada pengawasan; empat antrean pembebasan berlaten thread-tempatan semak kosong dahulu, pusingan kosong tidak melakukan penurunan rujukan lemah dan tidak mengambil pinjaman antrean.
- Pemulangan meja slot generasi: slot pengawasan direktori / proses / pendaftar mentah dan pengawasan pendakian diurus oleh `GenSlab` [hio_slab](https://docs.rs/hio_slab), penetapan indeks dan generasi O(1), peristiwa teras lewat tidak akan menjangkau slot yang telah dibebaskan atau digunakan semula.
- Pendaftaran kekal untuk pemantauan kongsi: pemantauan direktori milik pemacu berkongsi satu deskriptor `inotify`; ia didaftarkan sekali semasa penggunaan pertama, dan selepas itu hanya minat sekali sahaja yang dipasang semula; pendaftaran kernel tidak ditambah atau dibuang selepas penantian tamat. `LinuxDirWatch` luaran mendaftar deskriptornya sendiri dalam slot berasingan bagi setiap penantian; apabila ditutup, ia dibebaskan bersama deskriptor, dan setiap aliran serentak mempunyai waker tersendiri. Barisan pelepasan tertunda membawa pemilikan deskriptor, jadi pembatalan lewat tidak akan tersilap memadam pendaftaran baharu yang menggunakan nombor yang sama.
- Pemulangan tapak kongsi: [hio_posix](https://docs.rs/hio_posix) menyediakan kolam thread fail dan pembantu soket, [hio_linux_sys](https://docs.rs/hio_linux_sys) menyediakan topologi, jam, enjin isyarat, pengimbasan direktori beramai-ramai, terbitan proses, memori kongsi, pengawasan fail dan pengintipan pendaftar mentah, kedua-dua backend Linux berkongsi satu set pelaksanaan.
- Salinan sifar dalam kernel: apabila `fs` dan `tcp` diaktifkan serentak, `SendFileHost` dilaksanakan dengan menghantar julat fail ke soket penstriman melalui `libc::sendfile`; had maksimum setiap panggilan ditentukan oleh `TRANSFER_MAX` bagi cangkuk ini (1 MiB). Sebelum setiap blok dipanggil, bit boleh tulis dalam cache disemak dahulu; penantian hanya berlaku jika ia belum sedia. Apabila penimbal penghantaran penuh, penghantaran disambung semula dalam pusingan seterusnya apabila penulisan sedia semula.
- Penghancuran selaras: `Drop` `EpollSock` membatalkan secara selamat di thread pemanggil untuk membatalkan minat, memulangkan slot, menutup pendaftar dan merangsang tugas berhenti; `EpollFile` berkongsi pendaftar melalui `Rc<OwnedFd>`, operasi sedang berjalan masing-masing memegang salinan, pemegang terakhir menutup. Lapisan atas terus membuang pemegang melalui `sock_drop` / `file_drop` lalai, pelepasan tidak melancarkan tugas.
- Potongan ciri ortogonal: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` masing-masing dikawal, memperkalkan primitif yang sepadu mengikut keperluan; sasaran bukan Linux masih boleh dikompilasi.

## Gerbang ciri

- Ciri kosong lalai: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (berserta mengaktifkan `hio_posix/net`, `hio_reactor/net`, `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, keadaan sedia soket serta `NetDriver` / `NetStdDriver`
- `tcp` (berserta mengaktifkan `net`, `hio_posix/tcp`, `hio_reactor/tcp`): pelaksanaan `TcpDriver`, penghantaran dan penerimaan vektor, serta pengehosan paket yang menyewa blok mengikut kelas saiz adaptif
- `udp` (berserta mengaktifkan `net`, `hio_posix/udp`, `hio_reactor/udp`): pelaksanaan `UdpDriver`, penghantaran dan penerimaan pukal, penghantaran dan penerimaan ECN, serta penghantaran bersegmen
- `uds` (berserta mengaktifkan `net`, `hio_posix/uds`, `hio_reactor/uds`): pelaksanaan `UdsDriver`, soket laluan dan ruang nama abstrak
- `fs` (berserta mengaktifkan `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, serta berkongsi enjin [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)
- `ktls` (berserta mengaktifkan `hio_linux_sys/ktls`): apabila `tcp` diaktifkan serentak, `EpollSock` melaksanakan `AsKtlsFd`; `ktls_supported` melaporkan hasil pengesanan, manakala `install_ktls` memasang kunci penghantaran dan penerimaan melalui `install_ktls_stream`
- `signal` (berserta mengaktifkan `hio_posix/signal`, `hio_linux_sys/signal`): `SignalDriver`, dengan pemegang isyarat sebagai `LinuxSignal` daripada hio_linux_sys
- `shm` (berserta mengaktifkan `hio_linux_sys/shm`): `ShmDriver` dan `EpollShm`
- `proc` (berserta mengaktifkan `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` dan `proc_kill`
- `tty` (berserta mengaktifkan `hio_posix/tty`): `TtyDriver` dan `EpollRawGuard`
- `watch` (berserta mengaktifkan `hio_linux_sys/watch`): `WatchDriver`, pemantauan direktori, penantian penamatan proses, penantian deskriptor mentah, serta `EpollMountWatch` untuk pemantauan jadual pemasangan

Apabila `fs` dan `tcp` diaktifkan serentak, `EpollDriver` turut melaksanakan `SendFileHost` dan `SendFileDriver`.

## Susun atur fail

- `src/lib.rs`: susunan mod, gerbang ciri dan eksport awam akar crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, gelung peristiwa `epoll`, keadaan sedia yang dikongsi `ReactorInner`, pengosongan bantuan dan barisan tangguh `hio_slab::DeferQueue` (perubahan kepentingan tulisan, pelepasan soket/pemantauan).
- `src/wake.rs`: `EpollWake` yang terdiri daripada `eventfd` dan `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, pelaksanaan `ReactorHost`, teruskan `NetDriver` / `NetStdDriver` ke enjin kongsi, serta gerbang kekangan kesiapan baca (`note_stream_read`).
- `src/tcp.rs`: teruskan `TcpDriver` dan penghantaran sebaran `MSG_NOSIGNAL` `StreamVecHost`.
- `src/udp.rs`: teruskan `UdpDriver` dan jatuh kembali paket demi paket `UdpBatchHost`.
- `src/uds.rs`: teruskan `UdsDriver`; laluan dan ruang nama abstrak dikodkan oleh enjin kongsi.
- `src/fs.rs`: pemegang `EpollFile` tidak lutsinar, pengikatan `FsBlockHost` dan teruskan `FsDriver`; operasi umum disediakan oleh `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, baca tulis sebaran berkumpul, kunci selang, pautan dan tandapan masa.
- `src/fs_bulk.rs`: menyerahkan pengimbasan direktori beramai-ramai dan maklumat kisi hio_linux_sys kepada kolam cakera untuk dilaksanakan.
- `src/signal.rs`: `SignalDriver`, sambungan daftar isyarat peringkat proses hio_linux_sys.
- `src/watch.rs`: `WatchDriver` dan meja slot token berasaskan `GenSlab`; pengawasan direktori, tamat proses dan penungguan pendaftar mentah.
- `src/mount.rs`: Pemantauan jadual pemasangan menggunakan `EpollMountWatch` dan jadual slot pemasangan berasaskan `GenSlab`; setiap penantian berbilang laluan pada pemantauan yang sama mendaftarkan satu `hio_slab::wait::WaitSet`, pembatalan hanya membuang entri sendiri, dan apabila peristiwa tiba, semua penantian yang masih hidup akan dibangkitkan.
- `src/proc.rs`: `ProcSpawnDriver`, pengikatan pelaksanaan terbitan proses hio_linux_sys.
- `src/shm.rs`: `ShmDriver` dan `EpollShm`.
- `src/splice.rs`: pelaksanaan `SendFileHost` dengan had maksimum 1 MiB bagi setiap panggilan dan satu `libc::sendfile`; `SendFileDriver` memajukan panggilan kepada rangka kerja kongsi `send_file_range`, manakala percubaan semula dan penangguhan dikendalikan dalam hio_reactor.
- `src/net_ext.rs`: penalaan soket `NetExtDriver` dan eksport pemegang asli.
- `src/uds_pass.rs`: penghantaran pelbagai pendaftar, `MAX_PASS_FD` dan pembantu hantar terima daripada enjin kongsi.
- `src/tty.rs`: mod mentah terminal dan baca tulis saiz.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` dan `epoll.rs` menutupi kawalan sedia, jadual slot dan barisan tangguh; ujian integrasi berada di direktori akar `tests/`.
- Topologi dan jam disediakan oleh hio_linux_sys, crate ini tidak mengeksport semula.

## Penggunaan dan antara muka

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Thread lain boleh salin EpollWake kemudian panggil wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Pemacu teras dan rangsangan rentas thread

- `EpollPlatform` melaksanakan `Platform`: `probe_topo` mengembalikan `LinuxTopo` hio_linux_sys, `new_driver` mencipta `Rc<EpollDriver>` terikat thread semasa dan `EpollWake` yang boleh disalin rentas thread. `EpollDriver::new` adalah privat, pembinaan secara seragam melalui pintu masuk ini.
- `EpollDriver` melaksanakan `IoDriver`: `flush_submit` (model kesiapan tiada antrean hantar, kembalikan bilangan penghantaran isyarat terkunci pusingan ini), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (kembalikan pendaftar `epoll`) dan `local_wake`.
- `EpollDriver::cfg()` mengembalikan `DriverCfg` yang berkuat kuasa: sebelum pembinaan, parameter disahkan dahulu; `SqPoll`, `IoPoll` dan `napi` diseragamkan kepada penantian gangguan, bajet penepisan sibuk soket dan `setup_tier` dikekalkan seperti asal; `register_aux_drain` mendaftar cangkuk pengosongan bantuan rujukan lemah; selepas `fs` diaktifkan, `fs_pool_started` dan `fs_pool` masing-masing melaporkan dan memulakan kumpulan cakera bagi gelung semasa.
- `EpollWake` melaksanakan `RemoteWake`, `wake` boleh dipanggil di thread mana-mana. Pemegang dijana oleh `new_driver`, salinan berkongsi `eventfd` yang sama; panggilan selepas kitaran ditutup menjadi operasi kosong.
- `hio_posix::aux::AuxDrain::drain` mengembalikan bilangan item diproses pusingan ini. `submit_wait` membuang sumber berdaftar sekali sebelum tidur dan selepas kembali, item yang ditolak thread teras tidak perlu menunggu pemacu.

### Topologi dan jam

- `LinuxTopo` hio_linux_sys melaksanakan `Topology`, membaca CPU logik yang dibenarkan dan menyediakan `pin_current`, `pin_verify` untuk penguncian teras.
- `LinuxClock` hio_linux_sys melaksanakan `Clock`, `now_ns` membaca jam monotonik; `mono_now_ns` mengembalikan petak masa nanodetik jam yang sama.
- `platform::IS_NATIVE` menunjukkan sama ada pembinaan semasa bertujuan untuk platform Linux.

### Soket dan penimbal

Perlu membuka ciri `net`.

- `UnboundSock` membungkus pendaftar yang belum dipunyai kitaran tertentu, melaksanakan `AsRawFd` dan `AsFd`, boleh gunakan `domain`, `sock_type` untuk melihat keluarga protokol dan jenis, dan pindahkan mengikut nilai ke teras sasaran.
- `EpollSock` ialah soket yang telah diangkat oleh kitaran, menyediakan `raw_fd`, `domain`, `sock_type` dan `AsRawFd`. Jenis ini tidak boleh rentas thread; selepas ditutup `raw_fd` mengembalikan `-1`.
- `EpollBufPool` dan `EpollManagedBuf` masing-masing ialah alias jenis `ManagedBufPool` dan `ManagedBuf` dalam [hio_buf](https://docs.rs/hio_buf), berkongsi pelaksanaan yang sama dengan backend lain.
- `EpollDriver` melaksanakan `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` dan `sock_drop` lalai; juga melaksanakan `NetStdDriver`, menyediakan `sock_from_std_tcp` dan `sock_from_std_udp`.
- Pendaftar baharu secara seragam ditetapkan sebagai tidak serentak dan `FD_CLOEXEC`, dan gunakan `SockCfg` untuk terapkan pilihan seperti penggunaan semula alamat, penimbal hantar terima dan `IPV6_V6ONLY`.

### TCP dan penghantaran fail

Perlu membuka ciri `tcp`.

- `EpollDriver` melaksanakan `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` dan `tcp_shutdown`.
- `tcp_connect_with` pertama selesaikan sambungan biasa kemudian hantar paket pertama; sambungan asynchronous menggunakan kesiapan boleh tulis sebagai isyarat, dan gunakan `SO_ERROR` untuk membezakan berjaya dan ditolak.
- `tcp_recv_managed` hanya menerima kesiapan baca yang dihantar teras, sewa blok kolam mengikut kelas saiz adaptif 3-bit setiap soket (K1/K2/K4/K16/K64, awal K4): baca penuh keupayaan blok naik satu tahap, baca pendek berturut-turut turun satu tahap, `EAGAIN` kekalkan tahap. Laluan panas tidak lagi panggil `FIONREAD`, dan tidak lagi perlu `MSG_PEEK` untuk mengesahkan tepi usang; `FIONREAD` hanya kekal sebagai antara muka pertanyaan keupayaan awam `NetExtDriver::sock_fionread`.
- Penerimaan vektor menggunakan `readv`, penghantaran vektor menggunakan `sendmsg` dengan `MSG_NOSIGNAL`, sehingga 16 `iovec` diletakkan pada tumpukan, melebihi itu dipindahkan ke timbunan dan tertakluk `UIO_MAXIOV`. `tcp_send_zc` di `epoll` tiada laluan salinan sifar, sama dengan `tcp_send`.
- Apabila `fs` dan `tcp` diaktifkan serentak, `SendFileDriver::send_file_raw` menyerahkan julat fail kepada rangka kongsi `send_file_range`; pengesahan, pengelakan bit boleh tulis, dan pengelasan ralat semua dilakukan dalam `hio_reactor`, dan crate ini hanya melaksanakan satu `sendfile`. Panjang sifar akan mengembalikan `Ok(0)` sebelum dikepit; `sendfile` akan menafsirkannya sebagai penghantaran ke hujung fail; panjang dipotong mengikut julat yang boleh diwakili oleh `i64`, dan anjakan di luar sempadan hanya dilaporkan sebagai ralat apabila panjang lebih besar daripada sifar.
- Setelah `ktls` diaktifkan, pelaksanaan `AsKtlsFd` pada `EpollSock` melaporkan hasil cache `probe_kernel_tls` melalui `ktls_supported`; `install_ktls` menolak pemegang bukan penstriman melalui `install_ktls_stream` sebelum memasang kunci penghantaran dan penerimaan; bit keupayaan `ktls` bagi `EpollDriver` sama dengan `all(tcp, ktls)`, dan bernilai palsu jika tidak diaktifkan.

### Pemindahan UDP

Perlu membuka ciri `udp`.

- `EpollDriver` melaksanakan `UdpDriver`: konfigurasi serentak `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; penerimaan dan penghantaran tidak serentak `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; laluan pantas tidak blok `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Had maksimum bagi satu kelompok ditentukan oleh kapasiti kelompok. Penghantaran dan penerimaan kelompok mengutamakan penyelesaian keseluruhan kelompok dengan satu panggilan `recvmmsg` atau `sendmmsg`; jika kernel tidak menyokongnya, ia akan beralih kepada `recvmsg` dan `sendmsg` secara berasingan untuk setiap paket.
- `set_gro` menetapkan `UDP_GRO`; `gso_max_seg` menguji sokongan `UDP_SEGMENT` melalui satu percubaan penetapan, dan mengembalikan had muatan mengikut famili alamat (65507 untuk IPv4, 65487 untuk IPv6); jika ujian gagal atau penetapan semula gagal, ia mengembalikan 1; `udp_send_gso` menggabungkan segmen ke dalam satu panggilan `sendmsg` dengan `UDP_SEGMENT`, dan bilangan segmen dihadkan oleh kapasiti segmentasi.
- Alamat tujuan soket tersambung divalidkan melalui lawan yang dikekangan oleh pengangkatan dan `udp_connect`, penghantaran batch tidak panggil `getpeername` batch demi batch; apabila alamat tujuan tidak sepadan masih ditolak sebagai `EISCONN`.

### Soket domain Unix

Perlu membuka ciri `uds`.

- `EpollDriver` melaksanakan `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` dan `uds_shutdown`, menyokong laluan fail sistem dan nama abstrak yang bait pertama NUL.
- `uds_bind` apabila berhadapan `EADDRINUSE` akan mengesan laluan dahulu; hanya butiran usang yang masih fail soket dan menolak sambungan yang akan dipadam dan cuba semula, perasu aktif dan fail biasa kekal apa adanya.

### Operasi fail

Perlu membuka ciri `fs`.

- `EpollFile` menyediakan `raw_fd`, `AsRawFd` dan `Debug`. Selepas ditutup `raw_fd` mengembalikan `-1`.
- `EpollDriver` melaksanakan `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` lalai, serta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` menyokong `O_DIRECT` dan petua tutup simpanan; baca tulis kedudukan menggunakan `pread` dan `pwrite`, tidak bergerak kursor fail kongsi; `SyncMode::Data` dan `Barrier` `file_sync` melalui `fdatasync`, `Full` melalui `fsync`.
- `EpollDriver` melaksanakan `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` dan `fs_set_time`.

### Isyarat

Perlu membuka ciri `signal`.

- `EpollDriver` melaksanakan `SignalDriver`, `Cap::signal` ialah `POSIX_SUPPORTED`, dan menyediakan `signal_open`, `signal_next` dan `signal_close`; pemegang isyarat ialah `hio_linux_sys::signal::LinuxSignal`, berkongsi pendaftaran dan pemproses isyarat peringkat proses yang sama dengan backend `io_uring`.
- Keadaan pengawasan dikekangan pada pemacu, `signal_open` tetapkan benar, `signal_close` dan tutup kitaran kemaskan mengikut keadaan sebenar; pusingan tanpa pengawasan tidak mempinjam keadaan isyarat.

### Pembinaan rentas platform

Di sasaran bukan Linux, badan crate adalah kosong, pemacu, rangkaian, fail dan jenis isyarat tidak wujud. Ruang kerja lapisan atas boleh melengkapkan kompilasi dan semakan rentas platform di persekitaran macOS, Windows dan lain-lain.

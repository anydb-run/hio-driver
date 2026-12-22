# hio_posix

Dasar POSIX bersama runtime hio, mengakomodasi kemampuan Unix biasa yang dibagikan oleh backend Linux dan macOS: retry sistem panggilan, alamat dan opsi socket, socket domain Unix, panggilan sistem file, serta pemetaan sinyal. Deteksi topologi, mesin sinyal, pemindaian direktori massal, derivation proses, dan pemantauan file yang eksklusif Linux disediakan oleh [hio_linux_sys](https://docs.rs/hio_linux_sys), bagian portabel dari pemetaan memori bersama dan encoding lingkungan subproses tetap di sini; pool file memblokir dan kontrak file umum disediakan oleh [hio_fsblock](https://docs.rs/hio_fsblock).

Loop kesiapan dari kedua backend sistem berbeda, tetapi sistem panggilan tingkat dasarnya hampir identik. Memusatkan kode ini di satu tempat, backend hanya mempertahankan mekanisme penyelesaian masing-masing, dan perbedaan adaptasi kernel diekspresikan secara terpusat melalui cabang `cfg`.

## Ciri Utama

- Pengekodan alamat socket sekali: `SockAddrBuf` mendukung baik alamat berpanjang tetap Linux maupun prefiks `sin_len` Darwin, bersama digunakan untuk bind, connect, accept, dan kueri nama.
- Menghilangkan duplikat soket domain Unix: `SockAddrUn`, `bind_fd`, dan `reclaim_stale` secara terpadu menangani jalur file, ruang nama abstrak Linux, serta deteksi soket sisa.
- Pemetaan sinyal terpadu: konversi antara nomor sinyal POSIX dan `SignalKind` hanya dipertahankan satu salinan. Penanganan `sigaction` Linux, slot deskriptor wake-up, dan registri tingkat proses ditanggung oleh hio_linux_sys; `kqueue` macOS mempertahankan mekanisme instalasi dan transmisi miliknya sendiri.
- Memori bersama portabel: `PosixShm` secara terpadu menangani pemetaan `MAP_SHARED`, validasi panjang objek cadangan, penggabungan dan pelepasan deskriptor, sementara cara pembuatan tetap disediakan oleh masing-masing backend.
- Dasar subproses: `encode_env_pair` / `build_envp` menyelesaikan encoding lingkungan sebelum fork atau `posix_spawn`, `proc_kill` mengirimkan sinyal standar secara terpadu.
- Registri hook lemah: `AuxList` menggunakan `WeakHookList` dari [hio_slab](https://docs.rs/hio_slab) untuk menyimpan hook lemah; setiap putaran, hook yang masih aktif ditingkatkan menjadi `Rc` dan diserahkan ke pemanggil; callback dijalankan setelah peminjaman berakhir dan dapat dipanggil secara rekursif, sedangkan hook yang sudah mati dihapus sekaligus saat pengosongan.

## Gerbang Fitur

- Fitur kosong bawaan: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, opsi soket integer, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext` menyediakan keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, batas pengiriman massal, serta bantuan data tambahan.
- `tcp` (juga mengaktifkan `net`): `connect_in_progress` / `take_sock_error` (dibagi dengan `uds`)
- `udp` (juga mengaktifkan `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux juga menyediakan `UdpAux`, `set_gro`, serta status `GSO_OFF` / `GSO_STUCK`
- `uds` (juga mengaktifkan `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` dari `uds_pass` (batas `MAX_PASS_FD` didefinisikan dalam kontrak `hio_trait`), serta bantuan pengodean, pengekodan, dan verifikasi pesan kontrol `SCM_RIGHTS`; `extract_pass_fd_into` langsung menambahkan deskriptor ke daftar pemanggil tanpa memerlukan `Vec` sementara.
- `fs`: Bantuan POSIX untuk membuka, menyinkronkan, mengalokasikan sebelumnya, memberikan saran, mengunci rentang, dan membuat tautan.
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Target non-Unix tidak mengompilasi modul apa pun, crate tetap dapat dibangun secara normal, memudahkan pemeriksaan slice seluruh workspace.

## Tata Letak File

- `src/lib.rs`: Organisasi modul dan gerbang fitur.
- `src/err.rs`: Penangkapan error, retry interupsi sinyal, dan konstruksi argumen tidak valid.
- `src/aux.rs`: Registri hook penyelesaian bantu `AuxList` (berdasar `hio_slab::WeakHookList`) dan pemulihan daftar wake-up.
- `src/guard.rs`: Helper deskriptor mentah `check_raw_fd` dan `set_cloexec`.
- `src/net.rs`: Alamat soket, pencarian nama, opsi integer, penerapan konfigurasi, serta pembagian ukuran pengiriman dan penerimaan.
- `src/net_ext.rs`: Keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, batas pengiriman massal, serta pengekodan data tambahan.
- `src/udp.rs`: Status deteksi GSO/GRO pada datagram Linux, yaitu `UdpAux` dan `set_gro`.
- `src/uds.rs`: Alamat socket domain Unix, buka, bind, dan pemulihan file yang tertinggal.
- `src/uds_pass.rs`: Transfer deskriptor `SCM_RIGHTS`, buffer kontrol `CmsgPassBuf`, serta verifikasi dan bantuan pengodean/pengekodan pesan kontrol.
- `src/fs.rs`: Helper sistem panggilan file dan direktori POSIX.
- `src/signal.rs`: Pemetaan nomor sinyal POSIX dan jenis sinyal, bersama digunakan oleh semua backend dan hio_linux_sys.
- `src/shm.rs`: Pemetaan `MAP_SHARED` dan penggabungan deskriptor memori bersama.
- `src/proc.rs`: Encoding lingkungan subproses dan pengiriman sinyal.
- `src/tty.rs`: Informasi terminal dan penjaga mode mentah.

## Penggunaan dan Antarmuka

Contoh berikut memerlukan fitur `net` diaktifkan:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Enkoding alamat IPv4 dan IPv6 sekali, bind, connect, accept bersama menggunakan buffer yang sama.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Retry saat sistem panggilan terputus oleh sinyal, error lainnya dikembalikan apa adanya.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Menolak deskriptor yang sudah ditutup, menghindari menyerahkan -1 ke kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Alamat Socket

`SockAddrBuf` sekaligus menampung alamat berpanjang tetap Linux dan awalan `sin_len` Darwin; `from_addr`, `as_ptr`, `addr_len`, dan `to_addr` mencakup bind, connect, accept, serta pencarian nama. Penyimpanan alamat diinisialisasi sesuai kebutuhan: `from_addr` hanya menulis varian yang aktif, sedangkan `to_addr` hanya membaca awalan yang sudah ditulis sesuai panjangnya; jalur pengiriman tidak lagi mengosongkan bagian akhir penyimpanan.

### Penyesuaian soket

Modul `net` menyediakan fungsi dasar untuk pengodean alamat dan opsi integer; `net_ext` membangun di atasnya untuk mengimplementasikan keep-alive, linger, broadcast, TTL, multicast IPv4, `sock_fionread`, dan `sock_peer`. `apply_sock_cfg` menerapkan `SockCfg` ke deskriptor, sedangkan `connect_in_progress` dan `take_sock_error` menangani pembuatan koneksi asinkron; setelah `udp` diaktifkan, tersedia pula `set_sock_tos` / `set_sock_ttl` yang menulis ke bidang IPv4 atau IPv6 sesuai keluarga alamat.

### Pelepasan beban datagram

`UdpAux` menyimpan status deteksi `UDP_SEGMENT` untuk setiap soket datagram Linux: `GSO_OFF` menandakan kernel menolak atau fitur tersebut sudah dinonaktifkan, sedangkan `GSO_STUCK` menandakan kegagalan reset netral dan kernel selanjutnya membagi data sesuai panjang segmen hasil deteksi; kedua status tersebut dianggap nonaktif, dan `gso_max_seg` masing-masing mengembalikan 1 dan `GSO_PROBE_SEG`. `set_gro` mengaktifkan atau menonaktifkan penggabungan sisi penerimaan; jika kernel tidak mengimplementasikan opsi ini, perilaku semula tetap dipertahankan.

### Retry Sistem Panggilan

`retry_eintr` menjalankan ulang closure saat mengembalikan `EINTR`, `retry_eintr_size` menangani sistem panggilan yang mengembalikan `isize`; error lainnya langsung dikembalikan sebagai `IoError`, `interrupted` dan `would_block` digunakan untuk membedakan retry dengan siap.

### Helper Deskriptor

`check_raw_fd` menolak deskriptor yang sudah ditutup sebelum diserahkan ke kernel, `set_cloexec` menandai deskriptor agar dibuang saat ditutup.

### Transfer deskriptor

Modul `uds_pass` membungkus transfer deskriptor `SCM_RIGHTS`: `CmsgPassBuf` menyediakan buffer kontrol yang diselaraskan secara kata, dengan setiap pesan paling banyak membawa `MAX_PASS_FD` deskriptor sesuai kontrak. `validate_send_pass` dan `validate_recv_pass` memverifikasi panjang muatan, daftar handle, serta kapasitas penerimaan sebelum memanggil sistem; `fill_pass_cmsg` menulis pesan `SCM_RIGHTS` ke `CmsgPassBuf` tanpa melakukan pemeriksaan batas kedua; `extract_pass_fd_li` mengekstrak deskriptor dan menandai `FD_CLOEXEC` pada platform non-Linux. Jika terjadi pemotongan `MSG_CTRUNC` atau pembatalan asinkron (`close_pass_fd_li`), deskriptor yang sudah dipasang ditutup dengan ruang O(1) dan tanpa alokasi heap.

### Registri Hook Lemah

`AuxList` menggunakan `Weak<dyn AuxDrain>` untuk mendaftarkan hook pengosongan; `register` menambahkannya, `take_live` meningkatkan hook yang masih aktif, `give_back` mengembalikannya, `reclaim_idle` memangkas entitas yang sudah mati sesuai kapasitas, `has_idle_capacity` digunakan oleh event loop untuk menentukan apakah perlu melakukan pengosongan, dan `wake_li` menjalankan callback setelah peminjaman berakhir.

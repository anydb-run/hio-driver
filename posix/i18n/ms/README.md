# hio_posix

Asas bersama POSIX runtime hio, mengandungi keupayaan Unix biasa yang dikongsi antara backend Linux dan macOS: percubaan semula panggilan sistem, alamat dan pilihan soket, soket domain Unix, panggilan sistem fail dan pemetaan isyarat. Pengesanan topologi khusus Linux, enjin isyarat, imbasan direktori berbatch, terbitan proses dan penyegeraan fail disediakan oleh [hio_linux_sys](https://docs.rs/hio_linux_sys); bahagian boleh alih bagi pemetaan memori berkongsi dan penkodan persekitaran subproses dikekalkan di sini; kolam fail penyekat dan kontrak fail sejagat disediakan oleh [hio_fsblock](https://docs.rs/hio_fsblock).

Kitaran siap bagi kedua-dua backend sistem berbeza, tetapi panggilan sistem lapisan bawah hampir seragam. Meletakkan kod ini di satu tempat, backend hanya mengekalkan mekanisme siap masing-masing, perbezaan penyesuaian teras diekspresikan secara berpusat melalui cawangan `cfg`.

## Ciri-ciri teras

- Pengodekan alamat soket sekali: `SockAddrBuf` menyokong kedua-dua alamat panjang tetap Linux dan prefix `sin_len` Darwin, dikongsi oleh bind, connect, accept dan pertanyaan nama.
- Menghapus salinan soket domain Unix yang berulang: `SockAddrUn`, `bind_fd`, dan `reclaim_stale` menyatukan pengendalian laluan fail, ruang nama abstrak Linux, serta pengesanan soket terbiar.
- Pemetaan isyarat bersepadu: penukaran antara nombor isyarat POSIX dan `SignalKind` hanya dikekalkan satu salinan. Penyelesai `sigaction` Linux, slot penanda penerangan dan daftar tahap proses dikendalikan oleh hio_linux_sys; `kqueue` macOS mengekalkan mekanisme pemasangan dan penghantaran miliknya sendiri.
- Memori berkongsi boleh alih: `PosixShm` mengkoordinasi pemetaan `MAP_SHARED`, pengesahan panjang objek sandaran, penyerapan dan pelepasan penanda aras; cara cipta masih disediakan oleh setiap backend.
- Asas subproses: `encode_env_pair` / `build_envp` melengkapkan penkodan persekitaran sebelum fork atau `posix_spawn`, `proc_kill` menghantar isyarat standard secara bersepadu.
- Daftar pendaftaran cangkuk lemah: `AuxList` menggunakan `WeakHookList` daripada [hio_slab](https://docs.rs/hio_slab) untuk menyimpan cangkuk lemah; pada setiap pusingan, cangkuk yang masih aktif dinaik taraf kepada `Rc` dan diserahkan kepada pemanggil; fungsi balik dijalankan selepas pinjaman tamat dan boleh memasuki gelung boleh masuk semula, manakala cangkuk yang telah mati dipotong semasa pengosongan sekali gus.

## Gerbang ciri

- Ciri-ciri kosong lalai: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, pilihan soket integer, `configure_fd`, `apply_sock_cfg`, `iov_dst`; bagi `net_ext`, sokongan untuk isyarat hidup, linger, siaran, TTL, multicast, `sock_fionread`, had pukal, serta data bantuan tambahan
- `tcp` (berserta mengaktifkan `net`): `connect_in_progress` / `take_sock_error` (dikongsi dengan `uds`)
- `udp` (berserta mengaktifkan `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux juga menyediakan `UdpAux`, `set_gro`, serta status `GSO_OFF` / `GSO_STUCK`
- `uds` (berserta mengaktifkan `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` bagi `uds_pass` (had `MAX_PASS_FD` ditakrifkan dalam kontrak `hio_trait`), serta bantuan pengekodan, penyahkodan, dan pengesahan untuk mesej kawalan `SCM_RIGHTS`; `extract_pass_fd_into` terus menambah deskriptor ke dalam senarai pemanggil tanpa memerlukan `Vec` sementara
- `fs`: bantuan POSIX untuk membuka, menyegerakkan, memperuntukkan awal, memberi cadangan, mengunci julat, dan membuat pautan
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Sasaran bukan Unix tidak mengompil apa-apa modul, crate masih boleh dibina secara normal, memudahkan pemeriksaan potongan ruang kerja penuh.

## Susunan fail

- `src/lib.rs`: Susunan modul dan gerbang ciri.
- `src/err.rs`: Penangkapan ralat, percubaan semula gangguan isyarat dan pembinaan parameter tidak sah.
- `src/aux.rs`: Daftar hook siap bantuan `AuxList` (lapisan bawah ialah `hio_slab::WeakHookList`) dan pemungutan semula senarai penerangan.
- `src/guard.rs`: Pembantu penanda aras mentah `check_raw_fd` dan `set_cloexec`.
- `src/net.rs`: alamat soket, pertanyaan nama, pilihan integer, aplikasi konfigurasi, serta pembahagian saiz penghantaran dan penerimaan.
- `src/net_ext.rs`: isyarat hidup, linger, siaran, TTL, multicast, `sock_fionread`, had pukal, serta penyahkodan data bantuan.
- `src/udp.rs`: status pengesanan GSO/GRO bagi soket datagram Linux, iaitu `UdpAux` dan `set_gro`.
- `src/uds.rs`: Alamat soket domain Unix, buka, ikatan dan pemungutan semula fail sisa.
- `src/uds_pass.rs`: penghantaran deskriptor `SCM_RIGHTS`, penimbal kawalan `CmsgPassBuf`, serta bantuan pengesahan dan pengekodan/penyahkodan mesej kawalan.
- `src/fs.rs`: Pembantu panggilan sistem fail dan direktori POSIX.
- `src/signal.rs`: Pemetaan nombor isyarat POSIX dan jenis isyarat, dikongsi oleh setiap backend dan hio_linux_sys.
- `src/shm.rs`: Pemetaan `MAP_SHARED` dan penyerapan penanda aras memori berkongsi.
- `src/proc.rs`: Penkodan persekitaran subproses dan penghantaran isyarat.
- `src/tty.rs`: pertanyaan maklumat terminal dan pengawal mod mentah.

## Penggunaan dan antaramuka

Contoh di bawah memerlukan ciri `net` dibuka:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Kodkan alamat IPv4 dan IPv6 sekali, bind, connect, accept dikongsi menggunakan buffer yang sama.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Percubaan semula apabila panggilan sistem diganggu isyarat, ralat lain dikembalikan seperti sedia ada.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Tolak penanda aras yang sudah ditutup, elak menyerahkan -1 kepada teras.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Alamat soket

`SockAddrBuf` serentak menampung alamat panjang tetap Linux dan awalan `sin_len` Darwin; `from_addr`, `as_ptr`, `addr_len`, dan `to_addr` meliputi bind, connect, accept, serta pertanyaan nama. Penyimpanan alamat dimulakan mengikut keperluan: `from_addr` hanya menulis varian yang aktif, manakala `to_addr` hanya membaca awalan yang telah ditulis mengikut panjangnya; laluan penghantaran tidak lagi mengosongkan bahagian akhir storan.

### Penalaan soket

Modul `net` menyediakan fungsi asas untuk pengekodan alamat dan pilihan integer; `net_ext` membina di atasnya untuk melaksanakan isyarat hidup, linger, siaran, TTL, multicast IPv4, `sock_fionread`, dan `sock_peer`. `apply_sock_cfg` menerapkan `SockCfg` pada deskriptor, manakala `connect_in_progress` dan `take_sock_error` mengendalikan sambungan segerak; selepas `udp` diaktifkan, terdapat juga `set_sock_tos` / `set_sock_ttl` yang menulis medan IPv4 atau IPv6 mengikut famili alamat.

### Pemunggahan datagram

`UdpAux` menyimpan cache status pengesanan `UDP_SEGMENT` bagi setiap soket datagram Linux: `GSO_OFF` menandakan kernel menolak atau ciri tersebut telah dimatikan, manakala `GSO_STUCK` menandakan kegagalan set semula neutral dan kernel akan memotong data mengikut panjang segmen yang dikesan sejak itu; kedua-dua status dianggap dinyahaktifkan, dan `gso_max_seg` masing-masing mengembalikan 1 dan `GSO_PROBE_SEG`. `set_gro` menghidupkan atau mematikan penggabungan di sisi penerimaan; jika kernel tidak melaksanakan pilihan ini, kelakuan asal dikekalkan.

### Percubaan semula panggilan sistem

`retry_eintr` menjalankan semula penutup apabila `EINTR` dikembalikan, `retry_eintr_size` menangani panggilan sistem yang mengembalikan `isize`; ralat lain segera dikembalikan sebagai `IoError`, `interrupted` dan `would_block` digunakan untuk membezakan percubaan semula dan kesiapan.

### Pembantu penanda aras

`check_raw_fd` menolak penanda aras yang sudah ditutup sebelum diserahkan kepada teras, `set_cloexec` menanda penanda aras supaya dilepaskan apabila ditutup.

### Penghantaran deskriptor

Modul `uds_pass` membungkus penghantaran deskriptor `SCM_RIGHTS`: `CmsgPassBuf` menyediakan penimbal kawalan yang dijajarkan mengikut perkataan, dengan setiap mesej mampu membawa sehingga `MAX_PASS_FD` deskriptor seperti yang ditetapkan dalam kontrak. `validate_send_pass` dan `validate_recv_pass` mengesahkan panjang muatan, senarai pemegang, serta kapasiti penerimaan sebelum panggilan sistem dimulakan; `fill_pass_cmsg` menulis mesej `SCM_RIGHTS` ke dalam `CmsgPassBuf` tanpa melakukan pemeriksaan sempadan kali kedua, manakala `extract_pass_fd_li` mengekstrak deskriptor dan menandakan `FD_CLOEXEC` pada platform bukan Linux. Apabila berlaku pemotongan `MSG_CTRUNC` atau pembatalan segerak (`close_pass_fd_li`), deskriptor yang telah dipasang ditutup dengan penggunaan ruang O(1) dan tanpa peruntukan heap.

### Daftar hook lemah

`AuxList` menggunakan `Weak<dyn AuxDrain>` untuk mendaftar cangkuk pengosongan, `register` menambahnya, `take_live` menaik taraf cangkuk yang masih aktif, `give_back` memulangkannya, `reclaim_idle` memangkas item yang telah mati mengikut kapasiti, `has_idle_capacity` digunakan oleh gelung peristiwa untuk menentukan sama ada pengosongan diperlukan, dan `wake_li` menjalankan fungsi balik selepas pinjaman tamat.

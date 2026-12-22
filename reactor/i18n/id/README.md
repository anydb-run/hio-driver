# hio_reactor

Mesin soket bersama untuk backend berbasis readiness hio, di-reuse dari `epoll` Linux dan `kqueue` macOS: cache readiness single-core, tabel readiness generatif, seluruh operasi stream / datagram / Unix domain, serta hook pengembalian pool buffer terkelola.

Logika wait readiness, retry `EAGAIN`, dekoding metadata batch, dan peminjaman buffer pada kedua backend sama persis; perbedaannya hanya pada pemanggilan registrasi dan beberapa konstanta strategi. Setelah mesin terpusat di satu tempat, backend hanya mempertahankan event loop, tipe handle publik, dan sistem panggilan platform.

## Fitur Utama

- Cache readiness single-core: setiap soket memiliki bit readiness dan waker yang ter-cache, jalur panas membaca handle secara langsung tanpa meminjam driver maupun mencari tabel; loop hanya menyimpan slot lemah untuk memetakan kembali event kernel menjadi handle.
- Tabel readiness generatif bersegmen: slot dialokasikan per segmen `READY_PER_SEG`, generasi meningkat dan wrap-around, mencegah event lama mengenai slot yang di-reuse; segmen idle di ekor dipangkas pada siklus reclamation, segmen kosong di tengah di-reuse di tempat, loop aktif tidak akan dibangunkan oleh timer reclamation.
- Monomorfisasi statis: `ReactorHost` hanya mendeskripsikan registrasi, penataan write-ready, hook reclamation, dan strategi platform; tipe bersama seperti `Sock<H>`, `SockReadyTable` di-monomorphikan per backend pada saat kompilasi, tanpa dispatch dinamis.
- Implementasi protokol terpadu: stream, datagram, domain Unix, opsi ekstensi, dan pengiriman deskriptor `SCM_RIGHTS` semuanya cukup ditulis satu kali; backend hanya perlu mengacu pada makro `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`, dan delegasi kontrak dihasilkan pada saat kompilasi.
- Perbedaan platform terinkapsulasi: write-ready on-demand di Linux, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC`, serta dual filter resident di Darwin, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` semuanya dikonvergensi menjadi konstanta `ReactorHost` dan hook `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` hanya mendeklarasikan batas per-panggilan dan satu pemanggilan kernel.
- Buffer terkelola tetap di core pemiliknya: pool buffer hanya mendaftarkan hook weak reclamation (`hio_slab::WeakHookList`), blok sebenarnya tetap dimiliki pool dan direklamasi di core yang membuatnya; koneksi idle tidak memakan buffer baca.
- Datagram terkoneksi: `udp_send_connected` / `try_send_connected` mengabaikan alamat tujuan, langsung menggunakan `send`, sehingga menghindari `EISCONN` pada socket terkoneksi.
- Cache peer: adopsi dan `udp_connect` merekam peer dari socket datagram terkoneksi; saat kirim, alamat tujuan divalidasi dengan cache ini sehingga tidak perlu memanggil `getpeername` setiap kali; saat koneksi gagal, kernel dibaca ulang dan cache hanya mencerminkan keadaan sebenarnya.
- Tuning datagram terpusat: `SockReady` menyimpan status deteksi GSO dari `UdpAux` Linux; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, dan `dont_frag_ok` diteruskan ke `hio_posix::udp` dan `hio_posix::net`, kedua backend menghasilkan kesimpulan yang sama untuk socket yang sama.
- Fast path baca spekulatif: penerimaan paket terkelola mencoba membaca dulu sebelum park jika read-ready kernel yang di-cache masih valid; data yang tersisa setelah jendela penuh dibaca tidak perlu menunggu event kernel berikutnya; perubahan minat yang ditolak tetap dilaporkan error terlebih dahulu.

## Pengendalian fitur

- Default kosong: `ReactorInner` (berada dalam keadaan kosong saat tidak ada bagian jaringan)
- `net` (menggabungkan `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, tabel kesiapan, I/O stream dan opsi ekstensi
- `tcp` (menggabungkan `net`, `hio_posix/tcp`, `hio_posix/fs`): bind/listen/koneksi TCP, penerimaan terkelola, I/O scatter-gather, `StreamVecHost` dan kerangka kirim file `send_file_range`
- `udp` (menggabungkan `net`, `hio_posix/udp`): kirim/terima datagram, jendela batch, ECN, GSO (Linux; macOS sebagai no-op ekuivalen), `UdpBatchHost`
- `uds` (menggabungkan `net`, `hio_posix/uds`): bind/koneksi/listen domain Unix dan pengiriman deskriptor `SCM_RIGHTS`

Target non-Unix tidak mengompilasi modul apa pun, crate tetap bisa dibangun dengan normal, memudahkan pemeriksaan slice di seluruh workspace.

## Tata letak file

- `src/lib.rs`: organisasi
- `src/host.rs`: kontrak `ReactorHost` dan `ReactorInner` berbagi status.
- `src/ready.rs`: cache `SockReady` (termasuk status deteksi GSO Linux dan cache peer datagram), dekoding `ReadyEvent`, dan tabel generasi `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, buka/ambil/akhiri soket, penantian siap dan pool buffer terkelola, akses cache peer.
- `src/op.rs`: perulangan ulang siap yang dibagikan oleh semua operasi soket (bit siap → panggil sistem → ulang `EINTR` / tunggu `EAGAIN`).
- `src/send_file.rs`: hook `SendFileHost` dan `send_file_range`; validasi rentang file, backoff bit dapat ditulis, akumulasi transfer pendek, penentuan akhir file, dan klasifikasi kesalahan semuanya terkumpul di sini.
- `src/tcp.rs`: operasi stream dan hook kirim scatter `StreamVecHost`.
- `src/udp.rs`: tabel batch datagram, dekoding ECN, jendela GSO, kirim terhubung, dan hook `UdpBatchHost`.
- `src/uds.rs`: operasi stream domain Unix.
- `src/net_ext.rs`: opsi soket ekstensi, peek non-konsumtif, dan datagram scatter.
- `src/uds_pass.rs`: penyerahan deskriptor `SCM_RIGHTS`.
- `tests/unit/ready.rs`: pengujian unit untuk cache siap dan tabel slot generasi; `tests/ready.rs`, `tests/udp.rs`, dan `tests/tcp_vec.rs` mencakup jalur publik.

## Penggunaan dan antarmuka

Contoh berikut memerlukan fitur `net` diaktifkan:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Membuka socket yang belum dimiliki loop, dapat dipindah lintas thread ke target core lalu diadopsi.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Handle Socket

`UnboundSock` mewakili deskriptor yang belum terdaftar, dapat dipindah lintas thread; `sock_adopt` mengadopsi di target core, `sock_from_std_tcp` dan `sock_from_std_udp` mengambil alih handle pustaka standar. `Sock<H>` hanya milik satu core, `ready` mengembalikan cache ready bawaan, `belongs_to` memvalidasi kepemilikan.

### Tabel Ready

`SockReadyTable` menyimpan handle menggunakan slot segmen dan kode; `ReadyKey` meng-encode kunci event kernel; `SockReady` meng-cache status ready baca/tulis, EOF, dan bit error, jalur panas membaca handle langsung tanpa meminjam driver.

### Kirim File

Butuh mengaktifkan fitur `tcp`. `send_file_range` mengirim rentang file ke socket streaming, satu panggilan kernel per blok, payload tidak melewati ruang pengguna:

- Periksa kepemilikan dan penutupan handle dilakukan sebelum menunggu: handle tidak milik loop ini atau deskriptor sudah ditutup, langsung kembalikan error.
- Hanya menerima socket streaming, handle datagram mengembalikan `InvalidInput`.
- Panjang nol mengembalikan `Ok(0)` sebelum pengklipan: `sendfile` menafsirkan panjang nol sebagai kirim hingga akhir file, tidak bisa diserahkan ke kernel, sehingga offset di luar batas tetapi panjang nol tetap tidak menghasilkan error.
- Panjang diklaim berdasarkan rentang representatif sisa offset bertanda kernel, offset melampaui rentang tersebut menghasilkan error, hasil klip nol juga mengembalikan `Ok(0)`.
- Setiap putaran periksa dulu bit writable di cache, baru tunggu write-ready jika belum siap, fake wakeup tidak akan menukar satu panggilan kernel yang pasti gagal.
- Setiap blok dihitung dari `off + terkirim`, panjang tidak melebihi `SendFileHost::TRANSFER_MAX`; setiap putaran setelah menunggu, deskriptor target di-resolve ulang, handle yang ditutup tidak akan menyerahkan deskriptor lama ke kernel.
- Akumulasi dulu kemajuan langkah ini sebelum cek akhir file: jika panggilan berhasil tetapi tidak ada kemajuan, hentikan sesuai jumlah terkirim.
- `EINTR` langsung diulang, `WouldBlock` bersihkan bit writable lalu tunggu sampai putaran berikutnya, error lainnya dilempar.
- Backend hanya menyediakan `SendFileHost::TRANSFER_MAX` dan `send_file_step`: yang pertama adalah batas per blok, yang kedua mengembalikan hasil panggilan kernel dan jumlah byte yang terkirim, interupsi sinyal juga dilaporkan apa adanya, klasifikasi secara terpadu dilakukan oleh kerangka.

### Integrasi Backend

`ReactorHost` hanya mendeskripsikan registrasi, penyiapan write-ready, hook reclamation, dan strategi platform; `ReactorInner` menyimpan state bersama dan hook reclamation lemah. Setelah masing-masing backend mengimplementasikan `ReactorHost`, operasi streaming, datagram, dan Unix domain di-monomorfikkan oleh crate ini.

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` menghasilkan implementasi forward `*Driver`, backend hanya mempertahankan handle publik, syscall platform, dan beberapa hook; penyetelan deskriptor saat adopsi ditangani oleh `ReactorHost::tune_adopted`, secara default tidak ada perubahan. Kontrak Unix domain dan sistem file dihasilkan oleh `uds_driver_impl!` dan `hio_fsblock::fs_driver_impl!`.

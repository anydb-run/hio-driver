# hio_reactor

Enjin soket dikongsi antara backend siap hio, dimuat semula oleh `epoll` Linux dan `kqueue` macOS: kasi siap teras tunggal, jadual siap generasi, semua operasi aliran / data그램 / domain Unix, serta hook pemulangan kisi penimbal tumpangan.

Logik tunggu siap, percubaan semula `EAGAIN`, penguraian meta data beramai-ramai dan peminjaman penimbal bagi kedua-dua backend adalah sama seumpama; perbezaan hanya pada panggilan pendaftaran dan beberapa pemalar dasar。Setelah enjin dipusatkan di satu tempat, backend hanya mengekalkan gelung peristiwa, jenis pemegang awam dan panggilan sistem platform。

## Ciri-ciri teras

- Kasi siap teras tunggal: setiap soket membawa kasi bendera siap dan penghidu sendiri; laluan panas membaca pemegang secara langsung, tanpa meminjam pempudah dan tanpa carian jadual; gelung hanya menyimpan slot lemah untuk memulihkan peristiwa kernel menjadi pemegang.
- Jadual siap generasi bersegi: slot dibahagikan mengikut `READY_PER_SEG`, generasi ditambah dan dibaliki untuk mengelakkan peristiwa lama terkena slot kitaran semula; seggi bebas di hujung dipotong pada pusingan pemulihan, seggi kosong di tengah digunakan semula di tempat asal, gelung aktif tidak dihidu oleh penetua pemulihan.
- Penyatuan monomorfik statik: `ReactorHost` hanya menerangkan pendaftaran, perisakan sedia tulis, hook pemulihan dan dasar platform; jenis dikongsi seperti `Sock<H>`, `SockReadyTable` dimonomorfkan pada masa kompilasi untuk setiap backend, tiada pengagongan dinamik.
- Realisasi protokol diseragamkan: aliran, data그램, domain Unix, pilihan lanjutan dan pemindahan deskrip `SCM_RIGHTS` ditulis sekali sahaja; backend hanya perlu merujuk makro `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`, pemeteraian kontrak dijana pada masa kompilasi.
- Perbezaan platform dipadatkan: sedia tulis ikut permintaan, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC` pada Linux, serta penapis berkembar diduduki, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` pada Darwin semuanya dikonvergensikan kepada pemalar `ReactorHost` dan hook `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` hanya mengisytiharkan had satu kali dan satu panggilan kernel.
- Penimbal tumpangan kekal pada teras pemiliknya: kisi penimbal hanya mendaftarkan hook pemulihan lemah (`hio_slab::WeakHookList`), blok sebenar masih dimiliki oleh kisi dan dipulihkan pada teras yang membuatnya; sambungan kosong tidak menduduki penimbal baca.
- DataGram tersambung: `udp_send_connected` / `try_send_connected` melepaskan alamat tujuan, terus melalui `send`, mengelakkan `EISCONN` pada soket tersambung.
- Kasi rakan sebiji：pengadopsian dan `udp_connect` merekodkan rakan sebiji soket datagram tersambung, semasa penghantaran ia digunakan untuk memvalidasi alamat tujuan, tiada lagi panggilan `getpeername` setiap kali; jika sambungan gagal, kernel dibaca semula dan kasi hanya mencerminkan keadaan sebenar。
- Penalaan datagram disatukan：`SockReady` menyimpan keadaan pengesan GSO `UdpAux` Linux; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` dan `dont_frag_ok` diteruskan ke `hio_posix::udp` dan `hio_posix::net`, kedua-dua backend mencapai kesimpulan yang sama untuk soket yang sama。
- Laluan pantas baca spekulatif：penerima tumpangan, apabila kesiapan baca kernel yang dikasi masih sah, cuba baca sebelum parkir; data yang tinggal selepas baca penuh tetingkap tidak perlu menunggu peristiwa kernel seterusnya; perubahan miniat yang ditolak tetap melaporkan ralat terlebih dahulu。

## Kawalan ciri

- Lali kosong: `ReactorInner` (keadaan kosong apabila bahagian rangkaian tidak disertakan)
- `net` (turut memulakan `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, jadual siap, I/O aliran dan pilihan lanjutan
- `tcp` (turut memulakan `net`, `hio_posix/tcp`, `hio_posix/fs`): terikat/dengar/sambung TCP, penerimaan tumpangan, I/O sebar-kumpul, `StreamVecHost` dan rangka hantar fail `send_file_range`
- `udp` (turut memulakan `net`, `hio_posix/udp`): I/O dataGram, tetingkap beramai-ramai, ECN, GSO (Linux; macOS sebagai operasi kosong setara), `UdpBatchHost`
- `uds` (turut memulakan `net`, `hio_posix/uds`): terikat/sambung/dengar domain Unix dan pemindahan deskrip `SCM_RIGHTS`

Sasaran bukan Unix tidak mengompilasikan sebarang modul; crate masih dibina dengan normal, memudahkan pemeriksaan secebis seluruh ruang kerja。

## Susunan fail

- `src/lib.rs`：Penyusunan modul dan kawalan platform。
- `src/host.rs`：Perjanjian `ReactorHost` dan keadaan dikongsi `ReactorInner`。
- `src/ready.rs`：Kasi `SockReady`（termasuk keadaan pengesan GSO Linux dan kasi rakan sebiji datagram）、penguraian `ReadyEvent` dan jadual generasi `SockReadyTable`。
- `src/net.rs`：`Sock`、`UnboundSock`、buka/adopsi/tutup soket、tunggu siap dan kisi penimbal tumpangan、akses kasi rakan sebiji。
- `src/op.rs`：Gelung cuba semula siap yang dikongsi oleh semua operasi soket（bendera siap → panggilan sistem → cuba semula `EINTR` / parkir `EAGAIN`）。
- `src/send_file.rs`：Hook `SendFileHost` dan `send_file_range`，pengesahan julat fail、penarikan balik bendera boleh tulis、pengagregatan penghantaran pendek、penentuan hujung fail dan pengelasan ralat semuanya dipusatkan di sini。
- `src/tcp.rs`：Operasi aliran dan hook hantar sebar `StreamVecHost`。
- `src/udp.rs`：Jadual beramai-ramai datagram, penyahkodan ECN, tetingkap GSO, penghantaran tersambung dan hook `UdpBatchHost`。
- `src/uds.rs`：Operasi aliran domain Unix。
- `src/net_ext.rs`：Pilihan soket lanjutan、intai tanpa pengguna dan datagram sebar。
- `src/uds_pass.rs`：Pemindahan deskrip `SCM_RIGHTS`。
- `tests/unit/ready.rs`：Ujian unit kasi siap dan jadual slot generasi；`tests/ready.rs`、`tests/udp.rs` dan `tests/tcp_vec.rs` meliputi laluan awam。

## Penggunaan dan antara muka

Contoh berikut memerlukan ciri `net` dibuka:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Buka soket yang belum dimiliki oleh kitaran, boleh dipindahkan silang benang ke teras sasaran untuk dianggotakan semula.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Gagang Soket

`UnboundSock` mewakili penerang yang belum didaftarkan, boleh dipindahkan silang benang; `sock_adopt` menganggotakan di teras sasaran, `sock_from_std_tcp` dan `sock_from_std_udp` mengambil alih gagang pustaka piawai. `Sock<H>` hanya dimiliki oleh satu teras, `ready` mengembalikan cache kesiapan bawaan, `belongs_to` memvalidasi pemilikan.

### Jadual Kesiapan

`SockReadyTable` menyimpan gagang menggunakan slot bersegmen dan kod, `ReadyKey` mengenkod kunci acara kernel; `SockReady` mengimbas kesiapan baca/tulis, EOF dan bit ralat, laluan panas membaca gagang secara langsung, tidak meminjam pemacu.

### Hantar Fail

Ciri `tcp` perlu diaktifkan. `send_file_range` menghantar julat fail ke soket strim, satu panggilan kernel setiap blok, muatan tidak melalui ruang pengguna:

- Semakan pemilikan dan penutupan gagang didahulukan daripada sebarang menunggu: jika gagang tidak dimiliki oleh kitaran ini atau penerang telah ditutup, ralat dilaporkan terus.
- Hanya menerima soket strim, gagang datagram mengembalikan `InvalidInput`.
- Panjang sifar mengembalikan `Ok(0)` sebelum pemangkasan: `sendfile` mentafsir panjang sifar sebagai hantar hingga hujung fail, tidak boleh diserahkan ke kernel, oleh itu offset melangkaui had tetapi panjang sifar tidak menghasilkan ralat.
- Panjang dipangkas mengikut julat boleh representasi baki offset bertandak kernel, ralat dilaporkan jika offset melangkaui julat tersebut, dan hasil pemangkasan sifar juga mengembalikan `Ok(0)`.
- Setiap pusingan terlebih dahulu menyemak bit boleh-tulis cache, hanya menunggu kesiapan tulis jika belum sedia, kebangkitan palsu tidak akan menyebabkan satu panggilan kernel yang pasti gagal.
- Setiap blok dikira dari `off + dihantar`, panjang tidak melebihi `SendFileHost::TRANSFER_MAX`; setiap pusingan selepas menunggu, penerang sasaran diurai semula, gagang yang telah ditutup tidak akan menyerahkan penerang lama ke kernel.
- Jumlahkan dahulu kemajuan langkah ini sebelum menentukan hujung fail: jika panggilan berjaya tetapi tidak bermaju, tamat mengikut jumlah dihantar.
- `EINTR` dicuba semula terus, `WouldBlock` membersihkan bit boleh-tulis kemudian berehat hingga pusingan berikutnya, ralat lain dilemparkan ke atas.
- Backend hanya menyediakan `SendFileHost::TRANSFER_MAX` dan `send_file_step`: yang pertama adalah had blok tunggal, yang kedua mengembalikan hasil panggilan kernel dan bilangan bait yang dimaju, gangguan isyarat juga dilaporkan apa adanya, pengelasan disatukan oleh rangka.

### Sambungan Backend

`ReactorHost` hanya menerangkan pendaftaran, penyediaan kesiapan tulis, hook kumpul-balik dan dasar platform; `ReactorInner` menyimpan keadaan berkongsi dan hook kumpul-balik lemah. Setelah setiap backend melaksanakan `ReactorHost`, operasi strim, datagram dan domain Unix dijana secara monomorfik oleh crate ini.

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` menjana pelaksanaan pemajuan untuk `*Driver`, backend hanya mengekalkan gagang awam, panggilan sistem platform dan beberapa hook; penalaan penerang semasa pengangkatan ditanggung oleh `ReactorHost::tune_adopted`, secara lalai tiada sebarang pengubahan. Perjanjian domain Unix dan sistem fail dijana oleh `uds_driver_impl!` dan `hio_fsblock::fs_driver_impl!`.

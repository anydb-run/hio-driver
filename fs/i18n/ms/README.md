# hio_fs

Lapisan sistem fail asinkron hio.

Ia merangkumi semua keperluan enjin storan terhadap cakera melalui satu pembukaan, satu pasang pemindahan tetapan, dan satu set operasi bebas: baca/tulis mengikut anjakan, tiga tahap keabadian, pengekalan ruang, petuanan cache, penciptaan direktori, pertukaran nama, dan senarai.

Sepanjang antara muka ini tiada pengompilan bersyarat mengikut sistem pengendalian; panggil yang sama boleh memandu simulasi memori, serta backend kqueue, io_uring, dan IOCP.

Opsyen pembuka terikat kepada pemandu tertentu dan terus mengembalikan `File`. `File` melaksanakan ciri sewa tetapan, jadi pembantu am tidak perlu menamakan jenis pemandu yang khusus.

`DirectBufWriter` menggabungkan potongan kecil apa-apa panjang menjadi sektor penuh, menulis ke fail yang dibuka secara tidak ditampon. `FileBufReader` dan `FileBufWriter` hanya meminjam satu blok daripada kolam penampan pada satu masa, dan handle yang berhenti digunakan tidak lagi memegang penampan.

`send_file` hanya memulakan pemindahan kernel apabila fail dan soket berasal dari pemandu yang sama; `send_file_fallback` menyediakan pemindahan berkolam untuk backend yang tiada sendfile.

Semua parameter laluan mempunyai kitaran hayat masing-masing. Laluan setempat berkitaran hayat pendek boleh terus diserahkan kepada mana-mana operasi tanpa perlu memanjangkan peminjaman pemandu.

Ciri lalai ialah `std`, yang menyediakan antara muka senang guna `Path`/`OsString` dan pertukaran dua hala dengan `std::io::Error`; apabila dimatikan, binaan menggunakan `no_std + alloc` dan laluan disampaikan melalui `PathArg`. `ext` mengaktifkan metadata lanjutan, kuncian julat, I/O tersebar-kumpul dan operasi pautan, manakala `watch` mengaktifkan `FileWatch`; kedua-duanya memerlukan `std`.

## Penilaian Prestasi

${ ./bench.md }

## Ciri Teras

- Pemandu sebagai konteks: `OpenOpt::new(driver)` mengingati pemandu, `open` terus mengembalikan `File`; `File` serentak melaksanakan `AsyncReadAtRent`, `AsyncWriteAtRent`, dan `AsDriverFile`, baca mengikut anjakan tidak menggerakkan kursor, beberapa pembaca boleh berkongsi handle yang sama.
- Tiga tahap segerak: `sync_data` hanya membasuh data, `sync_barrier` menulis metadata bersama ke cakera, `sync_all` berjalan sehingga ke cache tulis peranti (iaitu `F_FULLFSYNC` pada macOS).
- Pemunggungan sektor automatik: `DirectBufWriter` memegang penampan selari-sektor secara dalaman, sektor penuh ditulis terus ke cakera, semasa `flush` blok terakhir dilengkapkan mengikut `FlushMode`—isi kosong, atau baca semula sektor asal untuk mengekalkan pita belakangnya. Tiada alokasi tumpukan dalam laluan panas.
- Baca/tulis strim berkolasi: `FileBufReader` dan `FileBufWriter` meminjam blok dari [BufPool](https://docs.rs/hio_buf) mengikut keperluan, dikembalikan sebaik dikosongkan, pemegang terbiar tidak mengambil memori.
- Salinan sifar tanpa ketergantungan silang: `send_file` hanya mengikat `SendFileDriver`, `AsDriverFile`, dan `AsDriverSock`, semak dulu bahawa fail dan soket berasal dari pemandu yang sama, kemudian menyerahkan kepada backend untuk mencetuskan `sendfile`, `SPLICE`, atau `TransmitFile`; oleh itu, pakej ini tidak bergantung kepada mana-mana pakej protokol rangkaian.
- Pemilikan linear pemegang: `close` menggunakan pemegang dan menunggu penutupan asinkron oleh pemacu; destruktor pula membebaskan pemegang secara segerak pada benang pemanggil melalui `file_drop`, tanpa sebarang peruntukan dan tanpa bergantung pada pelaksana.

## Susunan fail

- `src/error.rs`: cabang `Io`, `InvalidSectorSize`, `DriverMismatch` bagi `FsError`, alias `Result` dan penukaran kepada `std::io::Error`.
- `src/opt.rs`: pembina berantai `OpenOpt`, meliputi baca/tulis, cipta, cipta eksklusif, potong, tambah, tulis terus, bebas cache, dan bit keizinan.
- `src/file.rs`: pembukaan `File`, pemindahan tetapan, baca isi dan tulis kosong, segerak, potong, simpan, petua, metadata, dan penutupan.
- `src/op.rs`: fungsi bebas baca/tulis fail penuh dan pengurusan direktori, menerima pemandu dan laluan.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` dan `DEFAULT_MAX_INFLIGHT_COST`, mengehadkan byte dalam laluan mengikut kategori I/O.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` dan `FileBufWriter`, kitaran cuba semula gangguan dan pengecoran berkongsi.
- `src/ext.rs`: operasi lanjutan di bawah ciri `ext`, termasuk set masa, inode, kuncian julat dan pautan keras, pautan simbolik.
- `src/watch.rs`: `FileWatch` di bawah ciri `watch`, mengehadkan pemantauan direktori kepada satu nama fail sahaja.
- `src/send_file.rs`: `send_file` dan `send_file_fallback`.
- `examples/fs_direct.rs`: demontrasi lengkap menulis potongan ganjil secara tidak ditampon, kemudian baca semula melalui pembaca berkolam untuk pengesahan.

## Penggunaan dan antaramuka

Contoh lengkap boleh laksana di bawah sepadan dengan `examples/fs_direct.rs`:

```rust
//! Menukar blok pecahan berpanjang ganjil ke dalam fail tidak dibuf melalui penulis selaras sektor, kemudian dibaca semula melalui pembaca berkolasi.
//!
//! Backend simulasi menyimpan keseluruhan contoh dalam memori, jadi tidak perlu menyentuh penerangan sebenar untuk melaksanakan dalam apa jua persekitaran. Setiap future didorong oleh
//! gelung kecil di bawah, tanpa perlu crate pelakun.

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// Saiz blok pecahan yang diberi kepada penulis, semua tidak selaras sektor.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Direktori yang ditulis oleh contoh.
const DIR: &str = "/demo";

/// Poll `fut` antara langkah gelung, mendorongnya hingga selesai.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // Sebelum backend menyatakan sokongan, backend simulasi akan menolak pembukaan tidak dibuf.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Blok pecahan sepanjang apa jua, digabungkan secara strim menjadi sektor penuh.
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // Mempotong padding sifar sektor terakhir kembali ke panjang logik.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Dibaca semula sekali melalui satu blok kolam, tepat mendapatkan byte-byte tersebut.
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## Antara Muka

### Pembukaan

Setiap kaedah `OpenOpt` menggunakan dan mengembalikan pembina, `open` meminjam pembina untuk menyiapkan pembukaan. `direct(true)` meminta backend membuka pemindahan tidak ditampon secara asli; bila peranti tidak dapat memenuhi, pembukaan terus gagal, bukan senyap-senyap kembali ke cache halaman, cabang turun taraf pihak panggil sentiasa boleh dicapai.

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt` mengambil `hio_trait::OpenOpt` asas, `driver` mengambil pemacu yang diikat.

### Pemindahan Tetapan dan Pengurusan Stor

`File::read_at` dan `write_at` masing-masing memulakan satu pemindahan, mengembalikan bilangan byte sebenar dan penimbal. `read_exact_at` dan `write_all_at` berjalan berulang di bahagian dalam, setiap kali hanya menyerahkan segmen yang belum diproses kepada paparan penimbal yang sama, tanpa menyalin byte pada mana-mana peringkat. `readv_at` dan `writev_at` memerlukan pemandu yang melaksanakan `FsExtDriver`, menerima penimbal tersebar-kumpul dan dipanggil dengan `&self`; `read_to_end(off, prealloc_max)` membaca dari anjakan yang dinyatakan sehingga hujung fail.

`sync_data`, `sync_barrier` dan `sync_all` sepadan dengan tiga tahap persistensi; `set_len` memangkas atau melanjutkan fail, `allocate` menempah ruang tanpa memanjangkan fail, `advise` memberi petunjuk tentang corak capaian, `stat` membaca metadata, dan `close` menggunakan pemegang serta menunggu pembebasannya; destruktor pula mengembalikannya secara segerak melalui `file_drop`, dan kedua-dua laluan tidak membocorkan deskriptor.

`File::open` membuka secara baca sahaja, `File::create` tulis dan potong, `File::from_raw` mengambil alih handle yang telah dibuka oleh backend.

### Penjadualan I/O

`IoSched` mengehadkan byte dalam laluan mengikut `IoClass` dan `IoOpKind`; permintaan yang melebihi belanjawan ditangguhkan terlebih dahulu, dan dilepaskan apabila I/O yang siap memulangkan kuota.

- `new(max_inflight_cost)` dan `with_default` mencipta penjadual, `DEFAULT_MAX_INFLIGHT_COST` ialah 4 MiB.
- `acquire` mengembalikan `IoPermitFut`; selepas menunggu sehingga `IoPermit` diperoleh, operasi boleh dimulakan.
- `read_at`, `write_at`, `readv_at`, `writev_at` melaksanakan pemindahan titik tetap yang sepadan dalam lingkungan kebenaran; keempat-empatnya hanya menerima `&File<D>`, dan operasi baca/tulis dengan ofset berbeza pada pemegang yang sama boleh dijalankan secara serentak; `readv_at` dan `writev_at` juga memerlukan `FsExtDriver`.
- `set_share`, `share`, `set_class_cfg` melaraskan perkongsian dan parameter kos bagi setiap kategori I/O.

### Operasi Lanjutan

Selepas `ext` diaktifkan, `hio_fs::ext` menyediakan `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` dan `unsafe fn from_raw`. Kuncian julat dan operasi pautan memerlukan `FsExtDriver`.

Selepas `watch` diaktifkan, `FileWatch::open` menerima pemandu, laluan dan `WatchFilter`; `next` menulis kejadian direktori ke dalam `Vec<DirEvent>` yang dibekalkan oleh pemanggil, dan `close` membebaskan pemantauan.

### Penulisan Sektor

`DirectBufWriter::new` menggunakan sektor 4KB, `with_sector` menerima mana-mana kuasa 2 yang tidak kurang daripada 4KB, nilai tidak sah mengembalikan `FsError::InvalidSectorSize`.

`write` menerima potongan apa-apa panjang, sektor penuh ditulis terus ke cakera; `flush` lengkapkan blok terakhir, kemudian boleh terus menulis; `close` lengkapkan, potong mengikut keperluan kepada panjang tulisan dan tutup. Bila penulisan gagal, sektor tersebut masih disimpan secara sementara di dalaman, kali seterusnya `write` atau `flush` akan cuba semula dahulu, pihak panggil tidak perlu menghantar semula.

`flush_mode` pilih cara melengkapkan: `FlushMode::ZeroPad` hanya isi kosong, `FlushMode::ReadModifyWrite` baca semula sektor asal dahulu, simpan pita yang telah ada selepas hujung logik. `sync_on_flush` buat setiap tulisan ke cakera sampai ke cache tulis peranti. `exact_len` buat panjang fail sama dengan panjang tulisan logik, hanya berkuat kuasa dalam isi kosong—baca-tukar-tulis memang untuk mengekalkan pita belakang sektor.

### Baca/Tulis Aliran Berkolam

`FileBufReader::new` menggunakan blok 64KB, `with_class` tetapkan `SizeClass`. `fill_buf` pinjam tingkap semasa, `consume` kembalikan awalan, `read` dan `read_exact` salin terus ke potongan pihak panggil. Bila tingkap dikosongkan, penampan terus dikembalikan; `release_idle` kembalikan tingkap yang belum dikosongkan juga ke kolam penampan, dan mundurkan anjakan fail ke pita yang belum dibaca, baca akan datang akan mendapatkan semula pita tersebut.

`FileBufWriter::new` dan `with_class` digunakan sama. `write_all` simpan pita secara sementara dalam blok kolam, penuh terus submit; `flush` submit pita baki dan kembalikan penampan. Baca pendek sambung dari anjakan berhenti, `Interrupted` cuba semula secara dalaman, blok penampan tidak dipinjam semula karenanya.

Untuk fail tidak ditampon, gunakan `DirectBufWriter`: penulis berkolam semasa `flush` mungkin hanya submit panjang kurang dari satu sektor.

### Hantar Fail Tanpa Salinan

`send_file` menerima `AsDriverFile` dan `AsDriverSock`, selepas mengesahkan kedua-duanya dari pemandu yang sama, berkitaran memulakan pemindahan kernel sehingga panjang diminta dihantar atau hujung fail dicapai, mengembalikan bilangan pita yang dihantar.

`send_file_fallback` untuk pemindahan yang hanya mempunyai `AsyncWriteRent`: pinjam blok 64KB dari kolam penampan, baca terus tulis, blok dikembalikan selepas setiap submit. Julat boleh tulis setiap bacaan akan dipersempit ke selang permintaan, pemandu tidak akan membaca di luar selang tersebut.

### Operasi Bebas

`read` baca keseluruhan fail, `write` timpa keseluruhan fail, `metadata` baca metadata laluan, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir`, dan `read_dir` sepadan dengan operasi direktori sejadinya, `list_file_li` hanya mengembalikan nama fail biasa di bawah direktori.

## Penilaian Prestasi Terperinci

${ ./bench/detail.md }

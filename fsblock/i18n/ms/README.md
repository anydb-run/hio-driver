# hio_fsblock

Enjin fail penyekat yang dikongsi oleh backend berasaskan kesiapan hio, memanfaatkan semula Linux `epoll` dan macOS `kqueue`: kolam disk benang kerja tunggal yang dimulakan secara malas, pegangan fail yang selamat terhadap pembatalan merentas benang, serta pelaksanaan generik `FsDriver` dan `FsExtDriver`.

Gelung kesiapan tidak dapat memacu fail biasa secara langsung, jadi semua panggilan yang berpotensi penyekat diserahkan kepada benang kerja kolam disk. Apabila enjin dipusatkan di satu tempat, kedua-dua backend hanya mengekalkan gelung peristiwa dan jadual kesiapan, tidak lagi menyimpan satu salinan kod sistem fail masing-masing.

## Ciri-ciri teras

- Permulaan tangkas kumpulan cakera: `FsPool` hanya mencipta bebenang kerja tunggal semasa operasi fail pertama; gelung rangkaian semata-mata tidak menggunakan bebenang cakera mahupun memori gelung.
- Hook pelupusan: `FsPool` melaksanakan `hio_trait::AuxDrain` (dieksport semula oleh `hio_posix::aux`), gelung kesiapan melupuskan item yang siap sebelum masuk tidur.
- Slot cincin baris storan kuma tunggal: teras dan benang kerja menyerahkan tugas melalui dua cincin pengeluar tunggal/pengguna tunggal selaras 128 B; `FsOp`, `SubJob`, dan `DoneJob` semua disekat dalam satu baris storan kuma.
- Pegangan selamat pembatalan: `BlockFile` berkongsi pengantara melalui `Rc<OwnedFd>`; apabila dijatuhkan kemudian, operasi yang sedang berjalan tetap mengukir pengantara, dan hanya pemilik terakhir yang benar-benar menutupnya.
- Penyangkal kekal di teras yang memilikinya: penyangkal terpisah dibina semula dan dibebaskan oleh pengawal pembinaan semula [hio_slab](https://docs.rs/hio_slab) apabila selesai atau dibatalkan; muatan yang ditinggalkan berlabuh di sisi slot, dan sentiasa dihancurkan di teras yang menciptakannya.
- Kontrak fail bersatu: `FsBlockHost` memeterikan gelung backend dan kolam disk; modul `op` melaksanakan open/read/write/sync/alloc/advise/stat, operasi direktori, I/O serakan-himpunan, kunci julat bait, dan operasi pautan melalui generik.
- Semantik tulis tambah: tulis serakan pegangan tambah melalui `writev`; `O_APPEND` tidak akan dibuang oleh `pwritev` pada XNU, dan parameter offset tidak akan menimpa kandungan sedia ada.
- Perbezaan platform dikumpulkan: perbezaan Linux dengan Darwin seperti `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` disimpan dalam cabang `cfg` `hio_posix`; pakej ini hanya bertanggungjawab atas penjadualan dan kitaran hayat pegangan.

## Kawalan ciri

| Nama ciri | Aktif bersama | Keupayaan baharu |
| ---------- | -------- | -------------------------------------------------------------- |
| Ciri default kosong | Tiada       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Sasaran bukan Unix tidak mengompilasi mana-mana modul; crate masih boleh dibina dengan normal, memudahkan pemeriksaan sebaran seluruh ruang kerja.

## Susun atur fail

- `src/lib.rs`: susunan modul dan kawalan platform.
- `src/pool.rs`: kolam disk dimulakan secara malas, dua cincin SPSC, hantar, batal, kumpul semula dan benang kerja.
- `src/file.rs`: pegangan `BlockFile` yang berkongsi pengantara merentas pembatalan.
- `src/op/`: `FsBlockHost`, operasi generik `FsDriver`/`FsExtDriver` dalam `file.rs` / `dir.rs`, serta `impl_fsblock_file!`, `fs_driver_impl!` dan `fs_ext_driver_impl!` dalam `macros.rs`.

## Penggunaan dan antara muka

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Pegangan bangun minimum: selepas kolam disk selesai operasi, ia digunakan untuk membangunkan gelung peristiwa yang berkaitan.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konstruksi bermakna benang kerja dimulakan; operasi fail seterusnya dihantar secara seragam kepada dua cincin SPSC.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Kolom disk

`FsPool::start` memulakan bebenang kerja tunggal; `submit` dan `submit_batch` mengembalikan `FsFuture`, dan membuang future akan membatalkannya. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` dan `worker_qos` mendedahkan status operasi, manakala `reclaim_idle` mengitar semula slot terbiar.

### Pegangan fail

`BlockFile::from_owned_fd` membungkus pengantara; `cloned_fd` setiap operasi yang sedang berjalan memegang satu `Rc<OwnedFd>`; `detach_fd` melepaskan pengantara sebelum penutupan; `belongs_to` menentukan sama ada pegangan tersebut tergolong dalam pendorong semasa.

### Operasi pendorong

`FsBlockHost` mengabstrakkan gelung backend dan kolam cakera; fungsi-fungsi generik seperti `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` dalam `hio_fsblock::op` menghantar permintaan ke kolam dan mengembalikan pelaksanaan penuh `FsDriver`/`FsExtDriver`. `run_fd_blocking` membenarkan satu closure memasuki thread pekerja sambil memegang `Rc<OwnedFd>`, manakala `file_target` terlebih dahulu mengesahkan pemilikan pemangkil sebelum mengambil penerangan.

Operasi yang mengembalikan `()` atau `bool` melalui `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` ialah versi deskriptornya): hasil dikembalikan bersama item yang selesai, tanpa lagi memperuntukkan slot hasil secara berasingan.

Bacaan dan penulisan berhasi terus menguraikan penimbil ke dalam jadual segmen yang dipoolkan; susun atur jadual segmen adalah selaras dengan `iovec` kernel, dan vektor yang melebihi kapasiti kandungan baris tidak lagi membina jadual hirisan perantaraan.

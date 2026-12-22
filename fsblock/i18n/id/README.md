# hio_fsblock

Mesin file blocking yang dibagikan di antara backend berbasis event hio, dipakai bersama oleh `epoll` Linux dan `kqueue` macOS: pool disk ber-thread pekerja tunggal dengan inisialisasi lazy, handle file yang aman dibatalkan lintas-thread, serta implementasi generik `FsDriver` dan `FsExtDriver`.

Event loop tidak dapat mengoperasikan file biasa secara langsung, sehingga semua pemanggilan yang berpotensi blocking diserahkan ke thread pekerja pool disk. Setelah mesin terpusat di satu tempat, kedua backend hanya mempertahankan event loop dan tabel readiness; tidak lagi menyimpan salinan kode sistem file masing-masing.

## Fitur Utama

- Pool disk lazy-start: `FsPool` baru membuat thread kerja tunggal saat operasi file pertama kali dilakukan; loop jaringan murni tidak menggunakan thread disk maupun memori ring.
- Hook drain: `FsPool` mengimplementasikan `hio_trait::AuxDrain` (diekspor ulang oleh `hio_posix::aux`), loop ready menguras item selesai sebelum masuk tidur.
- Slot ring satu cache line: core dan thread pekerja menyerahkan tugas melalui dua ring single-producer/single-consumer yang di-align ke 128 B; `FsOp`, `SubJob`, dan `DoneJob` semuanya dibatasi dalam satu cache line.
- Handle tahan-cancel: `BlockFile` membagi deskriptor melalui `Rc<OwnedFd>`; saat handle dibuang, operasi yang masih dalam proses tetap mengunci deskriptor, dan hanya pemilik terakhir yang benar-benar menutupnya.
- Buffer tetap di core pemiliknya: buffer yang dipecah direkonstruksi dan dilepaskan oleh guard restorasi [hio_slab](https://docs.rs/hio_slab) saat selesai atau dibatalkan; beban yang ditinggalkan berlabuh di samping slot, dan selalu didestruksi di core yang membuatnya.
- Kontrak file terpadu: `FsBlockHost` mengabstraksikan loop backend dan pool disk; modul `op` mengimplementasikan secara generik open/read/write/sync/alloc/advise/stat, operasi direktori, baca/tulis vectored, kunci rentang byte, serta operasi link.
- Semantik append-write: tulisan vectored pada handle append menggunakan `writev`; `O_APPEND` tidak akan diabaikan oleh `pwritev` di XNU, dan parameter offset pun tidak akan menimpa konten yang sudah ada.
- Perbedaan platform ter-kohesi: diferensiasi Linux dan Darwin seperti `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` tetap berada di cabang `cfg` pada `hio_posix`; paket ini hanya menangani penjadwalan dan siklus hidup handle.

## Gerbang Fitur

| Nama fitur | Aktifkan berserta | Kemampuan baru                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Fitur default kosong | Tidak ada       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Target non-Unix tidak mengompilasi modul apa pun; crate tetap dapat dibangun dengan normal, memudahkan pemeriksaan slice di seluruh workspace.

## Tata Letak File

- `src/lib.rs`: organisasi modul dan gerbang platform.
- `src/pool.rs`: pool disk lazy-init, dua ring SPSC, submit, cancel, reklaim, dan thread pekerja.
- `src/file.rs`: handle `BlockFile` yang berbagi deskriptor tahan-cancel.
- `src/op/`: operasi generik `FsDriver`/`FsExtDriver` di `FsBlockHost`, `file.rs` / `dir.rs`, serta `impl_fsblock_file!`, `fs_driver_impl!` dan `fs_ext_driver_impl!` di `macros.rs`.

## Penggunaan dan Antarmuka

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Handle wake-up minimal: setelah pool disk menyelesaikan operasi, handle ini membangunkan event loop yang bersangkutan.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konstruksi langsung memulai thread pekerja; operasi file selanjutnya secara seragam disubmit ke dua ring SPSC.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Pool Disk

`FsPool::start` memulai thread kerja tunggal; `submit` dan `submit_batch` mengembalikan `FsFuture`, membuang future berarti membatalkan. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt`, dan `worker_qos` mengekspos status runtime, sedangkan `reclaim_idle` mereklamasi slot idle.

### Handle File

`BlockFile::from_owned_fd` membungkus deskriptor; setiap operasi dalam proses melalui `cloned_fd` memegang satu `Rc<OwnedFd>`; `detach_fd` melepas deskriptor sebelum penutupan; `belongs_to` menentukan apakah handle tersebut milik driver saat ini.

### Operasi Driver

`FsBlockHost` mengabstraksikan loop backend dan pool disk; fungsi generik seperti `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` di `hio_fsblock::op` mengirimkan permintaan ke pool dan mengembalikan implementasi `FsDriver`/`FsExtDriver` yang lengkap. `run_fd_blocking` memungkinkan satu closure masuk ke thread kerja selama masih memegang `Rc<OwnedFd>`; `file_target` memverifikasi kepemilikan handle terlebih dahulu sebelum mengambil deskriptor.

Operasi yang mengembalikan `()` atau `bool` berjalan melalui `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` adalah versi deskriptornya): hasil dikembalikan bersama item yang selesai, tanpa lagi mengalokasikan slot hasil secara terpisah.

Baca-tulis terurai memecah buffer langsung ke tabel segmen yang dipool; tata letak tabel segmen sesuai dengan `iovec` kernel, dan vektor yang melampaui kapasitas isi baris tidak lagi membuat tabel slice perantara.

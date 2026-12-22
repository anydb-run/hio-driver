# hio_linux_sys

Landasan primitif sistem khusus Linux untuk runtime hio, digunakan bersama oleh backend berbasis penyelesaian `io_uring` dan backend berbasis kesiapan `epoll`: deteksi topologi, jam monoton, kernel TLS, pemindaian massal direktori, turunan proses, memori bersama anonim, mesin sinyal, serta pemantauan file dan proses berbasis `inotify` dan `pidfd`.

Mekanisme penyelesaian kedua backend Linux berbeda, tetapi sistem panggilan di baliknya hampir identik. Primitif-primitif ini dikonsentrasikan di satu tempat; backend hanya mempertahankan loop event dan pengikatan kontrak, sedangkan perbedaan kernel diekspresikan melalui `cfg` dan gating fitur.

## Fitur Inti

- Topologi dibaca sekali: `probe_cpu_li` hanya membaca maska afinitas yang dilaporkan kernel dan atribut sysfs; pembatasan cpuset container dan `taskset` berlaku secara alami; inti besar/kecil, node NUMA, dan kelompok SMT di-parse bersama; `LinuxTopo` dan `LinuxClock` secara langsung mengimplementasikan `Topology` dan `Clock`.
- Pinning CPU dan jam dipisahkan: `pin_current` mengatur maska afinitas dan strategi memori, `confine_current` membatasi thread pada sekelompok CPU sambil mempertahankan kelenturan penjadwalan, `pin_verify` memverifikasi apakah thread saat ini hanya terikat pada CPU target, `mono_now_ns` membaca nanodetik `CLOCK_MONOTONIC`.
- Pemetaan TLS kernel secara langsung ke ABI kernel: `TlsCryptoInfo` dan tiga struktur kunci rekam disusun bait demi bait sesuai `linux/tls.h`. Ukuran, penyelarasan, dan offsetnya diverifikasi oleh asersi pada saat kompilasi. Bait kunci dibersihkan dengan penulisan `volatile` saat destruktor dipanggil. `probe_kernel_tls` menyimpan hasil deteksi sekali dalam cache proses; `install_ktls_stream` menolak handle non-streaming, lalu meneruskannya ke `install_ktls_key`. Jika berhasil, ia berupaya mengaktifkan `TLS_TX_ZEROCOPY` (kernel `TLS_TX_ZEROCOPY_RO`, 5.19+) dan `TLS_RX_EXPECT_NO_PAD` (6.0+). Penolakan pada kernel lama tidak memengaruhi instalasi.
- Mesin sinyal tingkat proses: handler `sigaction` hanya meng-increment penghitung generasi tanpa kunci dan menulis ke deskriptor wake yang telah didaftarkan; `LinuxSignalState` melatching pengiriman ke bit pending berdasarkan generasi; pemasangan `0 -> 1` dan pengembalian `1 -> 0` berbagi satu disposisi proses.
- Pemindaian direktori sekali jalan: `read_dir_bulk` melakukan iterasi `getdents64` pada satu deskriptor direktori. Setiap entri dilengkapi metadata menggunakan `statx` pada deskriptor yang sama; untuk kernel lama, fallback ke `fstatat`. Buffer batch digunakan kembali secara lokal thread dan hanya dialokasikan serta dibersihkan pada pemanggilan pertama. `volume_info` menentukan ruang dan pergeseran huruf besar-kecil melalui `statfs` dan `FS_IOC_GETFLAGS`.
- Turunan proses tanpa race: pencarian path, penggabungan lingkungan, encoding parameter, validasi deskriptor warisan, dan pengkabelan stream standar selesai sebelum `fork`; anak hanya menggunakan panggilan sistem aman-sinyal asinkron; kegagalan `execve` dikirim balik melalui pipe error close-on-exec dan anak dipanen.
- Memori bersama anonim tersegel: `shm_create` mengalokasikan dengan `memfd_create` dan menyegel dengan `F_SEAL_SHRINK`, menghindari konflik penamaan `/dev/shm` dan residu crash; `shm_from_raw` mendeteksi validitas deskriptor sebelum mengambil alih kepemilikan.
- Pemantauan deskriptor tunggal: `LinuxDirWatch` hanya memegang satu deskriptor `inotify` non-blokir dan satu penanda watch kernel; nama peristiwa diurai berdasarkan byte mentah; `open_pidfd` dan `reap_pidfd` menggunakan `pidfd` untuk menunggu proses anak selesai, kernel lama menggunakan fallback `waitpid`. Beberapa penantian pada handle yang sama didaftarkan secara terpisah; pembatalan hanya mencabut pendaftaran kali ini; saat serah terima kepemimpinan polling belum selesai, token yang terdaftar diteruskan ke penunggu aktif berikutnya.

## Gating Fitur

| Nama Fitur    | Mengaktifkan Bersama         | Kemampuan Baru                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Fitur kosong default | Tidak ada              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) dan modul `topo` (topologi, pengikatan core, `parse_cpu_list`, clock monoton) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Tidak ada               | Modul `ktls`: konstanta `SOL_TLS`, `TCP_ULP`, `TLS_*`, struktur kunci rekam, `probe_kernel_tls`, `install_ktls_stream`, dan `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState`, dan `POSIX_SUPPORTED` yang diekspor ulang                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Target non-Linux tidak mengompilasi modul apa pun; crate tetap dapat dibangun dengan normal, sehingga memudahkan pemeriksaan irisan di seluruh workspace.

## Tata Letak File

- `src/lib.rs`: organisasi modul dan gating fitur.
- `src/topo.rs`: mask afinitas, parsing core besar-kecil sysfs dan NUMA, pengikatan core, `parse_cpu_list` sekali jalan tanpa alokasi, CPU saat ini, `LinuxTopo`, `LinuxClock`, dan `mono_now_ns`.
- `src/eventfd.rs`: pembuatan dan drain penghitung wake yang digunakan bersama oleh kedua backend Linux.
- `src/volume.rs`: deteksi geometri blok volume dan case-folding, digunakan bersama oleh pemindaian direktori massal dan snapshot mount.
- `src/ktls.rs`: konstanta TLS kernel, struktur kunci rekam, `probe_kernel_tls`, `install_ktls_stream`, dan `install_ktls_key` (fitur `ktls`).
- `src/signal.rs`: handler `sigaction`, slot deskriptor wake, registrasi tingkat proses, dan pegangan sinyal (fitur `signal`).
- `src/fs_bulk.rs`: pemindaian massal `getdents64` dan metadata `statx` (fitur `fs`).
- `src/proc.rs`: turunan `fork`/`execve` tanpa race, whitelist deskriptor, dan pengiriman sinyal (fitur `proc`).
- `src/shm.rs`: alokasi, impor, dan pemetaan memori bersama tersegel `memfd` (fitur `shm`).
- `src/watch.rs`: pemantauan direktori `inotify`, penantian keluar proses `pidfd`, dan mask polling deskriptor mentah (fitur `watch`); `drive_dir_watch`, `wait_proc_exit`, dan `wait_raw_fd` menyatukan perbedaan alur penantian yang tersisa di antara dua backend Linux.
- `src/mount.rs`: snapshot `/proc/self/mountinfo`, perbandingan terurut, dan pendengaran mount `LinuxMountWatch` (fitur `watch`).

## Penggunaan dan Antarmuka

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Hanya mengembalikan core logis yang diizinkan oleh maska afinitas kernel; pembatasan cpuset container dan taskset berlaku secara alami.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Mengikat thread saat ini, lalu memverifikasi dengan baca balik.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Jam nanodetik monoton, asal waktu sembarang, hanya dapat dibandingkan dengan bacaan dari jam yang sama.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologi dan Jam

`probe_cpu_li` mengembalikan core logis yang diizinkan; `LinuxTopo` dan `LinuxClock` masing-masing mengimplementasikan `Topology` dan `Clock`. `pin_current` mengikat thread, `confine_current` membatasi thread pada sekelompok core sambil mempertahankan kelenturan penjadwalan, `pin_verify` memverifikasi dengan baca balik.

### Kernel TLS

`TlsCryptoInfo` dan kunci rekam pengiriman-penerimaan disusun sesuai `linux/tls.h`. `probe_kernel_tls` menyimpan hasil deteksi sekali dalam cache; `install_ktls_stream` terlebih dahulu memvalidasi handle streaming, lalu `install_ktls_key` menginstal kunci pada socket.

### Pemantauan Direktori dan Proses

`LinuxDirWatch::open` membuat pemantauan `inotify`, `drain_event_li` mengurai peristiwa berdasarkan byte mentah; `open_pidfd` dan `reap_pidfd` menunggu proses anak selesai, kernel lama menggunakan fallback `waitpid`. Handle yang sedang melakukan polling pada deskriptor bersama akan menerima wake-up dan mengembalikan status tertutup saat handle tersebut ditutup; pencabutan pemantauan kernel dilakukan sebelum callback wake-up apa pun, dan pembukaan kembali pemantauan pada path yang sama di dalam callback tetap dipertahankan.

### Memori Bersama

`shm_create` mengalokasikan dengan `memfd_create` dan menyegel dengan `F_SEAL_SHRINK`; `shm_from_raw` memvalidasi deskriptor sebelum mengambil alih.

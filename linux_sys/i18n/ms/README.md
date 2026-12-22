# hio_linux_sys

Asas primitif sistem khusus Linux bagi runtime hio, dikongsi bersama antara backend lengkap `io_uring` dan backend siap `epoll`: pengesanan topologi, jam monoton, TLS kernel, imbasan bersekala direktori, penjadian proses, memori berkongsi anonim, enjin isyarat, serta pemantauan fail dan proses berasaskan `inotify` dan `pidfd`.

Mekanisme penamatan kedua-dua backend Linux berbeza, tetapi panggilan sistem terasnya hampir serupa. Primitif ini dipusatkan di satu tempat; backend hanya mengekalkan gelung peristiwa dan pengikatan kontrak, perbezaan kernel diekspresikan melalui `cfg` dan pintu ciri.

## Ciri utama

- Topologi dibaca sekali sahaja: `probe_cpu_li` hanya membaca topeng afiniti dan atribut sysfs yang dilaporkan oleh kernel; had cpuset kontena dan `taskset` terpakai secara semula jadi; teras besar/kecil, nod NUMA dan kumpulan teras SMT dianalisis sekali, `LinuxTopo` dan `LinuxClock` melaksanakan `Topology` dan `Clock` secara langsung.
- Pengikatan teras dan jam dipisahkan: `pin_current` menetapkan topeng afiniti dan dasar memori, `confine_current` mengekalkan thread pada sekumpulan CPU dengan kelenturan penjadwalan, `pin_verify` mengesahkan semula sama ada thread semasa hanya terikat pada CPU sasaran, `mono_now_ns` membaca `CLOCK_MONOTONIC` dalam nanosaat.
- Pemetaan TLS kernel secara langsung kepada ABI kernel: `TlsCryptoInfo` dan tiga struktur kunci rekod disusun bait demi mengikut `linux/tls.h`; saiz, penjajaran dan ofset disemak melalui pengesahan masa kompilasi, manakala bait kunci dibersihkan dengan penulisan `volatile` semasa pemusnahan. `probe_kernel_tls` menyimpan hasil pengesanan sekali dalam proses; `install_ktls_stream` menolak pemegang bukan penstriman sebelum menyerahkan kepada `install_ktls_key`. Selepas berjaya, ia berusaha untuk mengaktifkan `TLS_TX_ZEROCOPY` (kernel `TLS_TX_ZEROCOPY_RO`, 5.19+) dan `TLS_RX_EXPECT_NO_PAD` (6.0+); penolakan pada kernel lama tidak menjejaskan pemasangan.
- Enjin isyarat aras proses: pemproses `sigaction` hanya meningkatkan pengiraan generasi tanpa kunci dan menulis ke penerangan penghidupan berdaftar; `LinuxSignalState` mengunci penghantaran ke bit belum diproses mengikut generasi, pemasangan `0 -> 1` dan pemuliharaan `1 -> 0` berkongsi satu pemprosesan proses.
- Imbasan direktori sekali lalu: `read_dir_bulk` mengulang `getdents64` pada satu deskriptor direktori, dan melengkapkan metadata setiap entri dengan `statx` pada deskriptor yang sama; kernel lama beralih kepada `fstatat`. Penimbal kelompok diguna semula secara tempatan bebenang, dan hanya diperuntukkan serta dibersihkan pada kali pertama. `volume_info` menentukan ruang dan perpadanan huruf besar/kecil melalui `statfs` dan `FS_IOC_GETFLAGS`.
- Penjadian proses tanpa persaingan: carian laluan, penggabungan persekitaran, pengkodan parameter, pengesahan penerangan diwarisi dan perwayaran aliran piawai disiapkan sebelum `fork`; proses anak hanya menggunakan panggilan sistem selamat isyarat asynchronous, kegagalan `execve` dihantar balik melalui paip ralat close-on-exec dan proses anak ditunaikan.
- Memori berkongsi anonim disegel: `shm_create` menggunakan `memfd_create` untuk peruntukan dan disegel dengan `F_SEAL_SHRINK`, mengelakkan pertembungan nama `/dev/shm` dan sisa kejatuhan; `shm_from_raw` mengesan keabsahan penerangan sebelum mengambil alih pemilikan.
- Pemantauan deskriptor tunggal: `LinuxDirWatch` hanya memegang satu deskriptor `inotify` tidak-sekang dan satu penanda watch kernel; nama peristiwa diurai mengikut bait asal; `open_pidfd` dan `reap_pidfd` menggunakan `pidfd` untuk menunggu proses anak tamat, dan kernel lama menggunakan `waitpid` sebagai sandaran. Pelbagai permintaan menunggu pada pemegang yang sama didaftarkan secara berasingan, dan pembatalan hanya menarik balik pendaftaran kali ini; apabila penyerahan hak kepimpinan rondaan belum selesai, token yang didaftarkan akan dipindahkan kepada penunggu aktif seterusnya.

## Pintu ciri

| Nama ciri    | Ciri disertakan         | Keupayaan tambahan                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Ciri kosong lalai | Tiada              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) dan modul `topo` (topologi, pengikatan teras, `parse_cpu_list`, jam monotonik) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Tiada               | Modul `ktls`: `SOL_TLS`, `TCP_ULP`, pemalar `TLS_*`, struktur kunci rekod, `probe_kernel_tls`, `install_ktls_stream` dan `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` dan `POSIX_SUPPORTED` yang dieksport semula                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Sasaran bukan Linux tidak akan mengkompil sebarang modul; crate masih boleh dibina seperti biasa, memudahkan pemeriksaan hirisan untuk seluruh ruang kerja.

## Susun atur fail

- `src/lib.rs`: Susunan modul dan pintu ciri.
- `src/topo.rs`: topeng afiniti, penguraian teras besar/kecil sysfs dan NUMA, pengikatan teras, `parse_cpu_list` sekali lalu tanpa peruntukan, CPU semasa, `LinuxTopo`, `LinuxClock` dan `mono_now_ns`.
- `src/eventfd.rs`: Ciptaan dan pengosongan pengira penghidupan yang dikongsi oleh kedua-dua backend Linux.
- `src/volume.rs`: Pengesanan geometri blok volume dan pelipatan huruf besar/kecil, dikongsi oleh imbasan direktori bersekala dan captor mount.
- `src/ktls.rs`：Pemalar TLS teras, struktur kunci rekod, `probe_kernel_tls`, `install_ktls_stream` dan `install_ktls_key`（ciri `ktls`）。
- `src/signal.rs`: Pemproses `sigaction`, slot penerangan penghidupan, daftar aras proses dan pemegang isyarat (ciri `signal`).
- `src/fs_bulk.rs`: Imbasan bersekala `getdents64` dan metadata `statx` (ciri `fs`).
- `src/proc.rs`: Penjadian `fork`/`execve` tanpa persaingan, senarai putih penerangan dan penghantaran isyarat (ciri `proc`).
- `src/shm.rs`: Peruntukan, import dan pemetaan memori berkongsi disegel `memfd` (ciri `shm`).
- `src/watch.rs`: pemantauan direktori `inotify`, menunggu proses keluar `pidfd` dan topeng tinjauan deskriptor mentah (ciri `watch`); `drive_dir_watch`, `wait_proc_exit` dan `wait_raw_fd` menghimpunkan satu-satunya perbezaan aliran menunggu yang masih tinggal antara dua backend Linux.
- `src/mount.rs`：Salinan `/proc/self/mountinfo`, beza tersusun dan pemantauan pemasangan `LinuxMountWatch`（ciri `watch`）。

## Penggunaan dan antaramuka

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Hanya mengembalikan teras logik yang dibenarkan oleh topeng afiniti kernel; had cpuset kontena dan taskset terpakai secara semula jadi.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Ikatkan thread semasa, dan semak semula dengan pembacaan balik.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Jam nanosaat monoton, asalnya mana-mana, hanya boleh dibandingkan dengan bacaan dari jam yang sama.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologi dan jam

`probe_cpu_li` mengembalikan teras logik yang dibenarkan; `LinuxTopo` dan `LinuxClock` masing-masing melaksanakan `Topology` dan `Clock`. `pin_current` mengikat thread, `confine_current` mengekalkan thread pada sekumpulan teras dengan kelenturan penjadwalan, `pin_verify` semak semula dengan pembacaan balik.

### TLS kernel

`TlsCryptoInfo` dan kunci rekod penghantaran serta penerimaan disusun mengikut susun atur `linux/tls.h`；`probe_kernel_tls` menyimpan hasil pengesanan sekali sahaja，`install_ktls_stream` terlebih dahulu mengesahkan pemegang penstriman，kemudian `install_ktls_key` memasang kunci pada soket。

### Pemantauan direktori dan proses

`LinuxDirWatch::open` mencipta pendengaran `inotify`, dan `drain_event_li` mengurai peristiwa mengikut bait asal; `open_pidfd` dan `reap_pidfd` menunggu proses anak tamat, dan kernel lama menggunakan `waitpid` sebagai sandaran. Apabila pemegang yang sedang melakukan rondaan pada deskriptor kongsi ditutup, ia akan menerima isyarat kebangkitan dan mengembalikan status ditutup; pembatalan pendaftaran pendengaran kernel dilakukan sebelum sebarang panggilan balik kebangkitan, dan pendengaran untuk laluan yang sama yang dibuka semula dalam panggilan balik tersebut kekal sah.

### Memori berkongsi

`shm_create` menggunakan `memfd_create` untuk peruntukan dan disegel dengan `F_SEAL_SHRINK`, `shm_from_raw` mengesahkan keabsahan penerangan sebelum mengambil alih.

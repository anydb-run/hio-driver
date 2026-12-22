[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Backend Windows untuk runtime hio, ditargetkan pada toolchain MSVC, diimplementasikan langsung di atas completion port dan `IoRing` Windows 11, menyediakan topologi grup prosesor, pembangungan lintas thread, TCP, UDP, Unix domain socket, dan primitive file ke loop eksekusi single-core.

Completion port Windows tidak membedakan tipe peristiwa; satu kali wait dapat memanen banyak catatan penyelesaian sekaligus. `hio_win` membuat port privat dengan derajat konkurensi 1 untuk setiap loop, mengumpulkan submit, panen, dan wake ke thread yang sama; ketika jumlah logis prosesor melebihi 64, afinitas dikodekan per grup prosesor. Layer file pada Windows 11 menyalurkan peristiwa penyelesaian `IoRing` melalui `NtAssociateWaitCompletionPacket` ke port yang sama, sedangkan kernel lama dan operasi yang tidak didukung kembali ke Overlapped.

## Fitur Utama

- Multi-grup prosesor: `WinTopo` membaca core prosesor, node NUMA, dan afinitas grup melalui `GetLogicalProcessorInformationEx`, serta memfilter prosesor yang tidak tersedia untuk proses menggunakan `GetProcessGroupAffinity`; identifikasi CPU dikodekan sebagai `nomor grup << 6 | bit dalam grup`, dan pemempatan memanggil `SetThreadGroupAffinity`.
- Slot penyelesaian tanpa alokasi: setiap operasi in-flight menempati satu slot selaras cache line sebesar 64 byte, di mana 32 byte pertama tepat mencakup `OVERLAPPED` 64 bit, dan alamat yang dikembalikan kernel adalah alamat slot itu sendiri; cache alamat basis halaman 4KB resolusi alamat kembali ke slot, alamat asing atau kedaluwarsa langsung dibuang tanpa dereferensi. Satu pemanggilan `GetQueuedCompletionStatusEx` mempanen maksimal 256 catatan.
- Wake tanpa system call: `WinWake` mengoordinasikan pengirim dan loop target menggunakan flag berbagi tiga state (berjalan, ternotifikasi, idle); ketika loop target sedang berjalan atau sudah ada notifikasi tertunda, hanya flag atomik yang diubah, dan hanya ketika target sudah idle barulah `PostQueuedCompletionStatus` digunakan untuk mengirim catatan wake.
- Resolusi lazy pointer ekstensi: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` semuanya di-query sekali per keluarga alamat di dalam setiap loop dan hasilnya di-cache, termasuk kegagalan. Pada inisialisasi, `XP1_IFS_HANDLES` digunakan untuk mendeteksi setiap keluarga alamat; jika didukung, `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` dan `FILE_SKIP_SET_EVENT_ON_HANDLE` diset, sehingga penyelesaian sinkron tidak lagi mengirim catatan.
- Penerimaan terkelola: `tcp_recv_managed` terlebih dahulu menunggu readability dengan `WSARecv` nol byte tanpa占用 buffer; kemudian membaca jumlah byte yang dapat dibaca via `FIONREAD`, meminjam kelas ukuran terdekat sesuai hint, lalu membaca sekaligus.
- Segmentasi dan koalesensi UDP: `UDP_SEND_MSG_SIZE` menyediakan segmentasi sisi kirim (USO), maksimal 512 segmen per pengiriman, batas payload IPv4 65507 byte, IPv6 65487 byte; `UDP_RECV_MAX_COALESCED_SIZE` mengaktifkan koalesensi sisi terima (URO), `UDP_COALESCED_INFO` dan kelas lalu lintas didekode dari control buffer `WSAMSG` dengan validasi batas. Saat adopsi socket, `SIO_UDP_CONNRESET` mematikan pelaporan error ICMP port unreachable.
- Unix domain socket: socket streaming `AF_UNIX` sejak Windows 10, path di-encode sebagai UTF-8 dan diakhiri NUL, menolak path kosong, nama abstrak, NUL internal, dan path yang terlalu panjang; klien mengikat alamat kosong tiga byte sebelum connect. Saat `WSAEADDRINUSE`, hanya file socket stale yang masih merupakan reparse point dan probe connect-nya mengembalikan `WSAECONNREFUSED` yang dihapus.
- Primitive file dan direktori: `IoRing` Windows 11 menangani baca-tulis terposisi dan flush, sementara append write, operasi metadata, dan kernel lama menggunakan Overlapped; panggilan blocking seperti buka path timeout, ubah panjang, dan enumerasi direktori didelegasikan ke `FsOffload` single-thread yang diaktifkan saat penggunaan pertama. `TransmitFile` memindahkan range file ke socket, batas per pengirimkan 0x7FFF_FFFE byte.

## Gating Fitur

| Nama fitur | Aktifkan sekaligus | Kemampuan baru                                                                                       |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Fitur default kosong | Tidak ada | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Tidak ada | Implementasi `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`                   |
| `tcp`      | `net`    | Implementasi `TcpDriver`, koneksi `AcceptEx`/`ConnectEx`, I/O vektor, penerimaan terkelola          |
| `udp`      | `net`    | Implementasi `UdpDriver`, batch I/O 64 paket, USO/URO, ECN                                          |
| `uds`      | `net`    | Implementasi `UdsDriver`, encoding path `AF_UNIX` dan reclamation path stale                         |
| `fs`       | Tidak ada | `WinFile`, `IoRingSummary`, implementasi `FsDriver`, deteksi `IoRing` dan `FsOffload`               |
| `signal`   | Tidak ada | `WinSignal`, implementasi `SignalDriver`, `simulate_ctrl_event`                                     |

Ketika `fs` dan `tcp` diaktifkan bersamaan, `WinDriver` mengimplementasikan `SendFileDriver` secara tambahan, menyediakan `send_file_handle` dan `send_file_raw`, menggunakan `TransmitFile` untuk mentransfer file ke socket.

## Tata Letak File

- `src/lib.rs`: organisasi modul, gating fitur, dan ekspor publik di root crate.
- `src/error.rs`: `WinError` dan konversi ke `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, tabel slot, cache alamat halaman, dan panen completion port.
- `src/topo.rs`: `WinTopo`, deteksi grup prosesor dan NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: flag tiga-state awake dan wake `PostQueuedCompletionStatus`, implementasi `WinWake`.
- `src/ioring.rs`: dynamic loading `IoRing`, `IoRingBridge`, `IoRingSummary`, dan asosiasi wait completion packet.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, cache ekstensi Winsock, dan encoding alamat.
- `src/tcp.rs`: implementasi `TcpDriver`, `AcceptEx`/`ConnectEx`, I/O vektor, penerimaan terkelola, dan `TransmitFile`.
- `src/udp.rs`: implementasi `UdpDriver`, I/O batch, pesan kontrol USO/URO, dan fallback per paket.
- `src/uds.rs`: implementasi `UdsDriver`, encoding alamat lokal, dan reclamation path stale.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload`, dan primitive file Overlapped.
- `src/signal.rs`: langganan peristiwa konsol dan `WinSignal`.
- `examples/wake_cancel.rs`: demonstrasi wake lintas thread, drain辅助设备, submit tertunda, dan reclamation idle.

## Penggunaan dan Antarmuka

Contoh lengkap yang dapat dieksekusi berikut sesuai dengan `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one Windows loop.

#[cfg(target_os = "windows")]
use std::io;

#[cfg(target_os = "windows")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};
  use hio_win::{AuxDrain, WinClock, WinPlatform, WinTopo, mono_now_ns};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = WinPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Windows addresses at most 64 CPUs per processor group, so placement uses
    // the group-aware affinity the topology encoded into the CPU identifier.
    WinTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = WinPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = WinClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel record, so the sender keeps
    // ringing until one wake record was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake record must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // No operation is staged for the kernel, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation returns every slot and abandoned payload.
    driver.reclaim_idle();
    assert_eq!(driver.live_slot_cnt(), 0, "every slot must be released");
    assert_eq!(driver.orphan_cnt(), 0, "no abandoned future may remain");
    Ok(())
  }
}

#[cfg(target_os = "windows")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "windows"))]
fn main() {}
```

### Driver Dasar dan Wake Lintas Thread

- `WinPlatform` mengimplementasikan `Platform`, `probe_topo` mengembalikan `WinTopo`, `new_driver` membuat `Rc<WinDriver>` terikat thread saat ini dan `WinWake` yang dapat diteruskan lintas thread; `WinDriver::new` setara dan dapat digunakan.
- `WinDriver` mengimplementasikan `IoDriver`: `flush_submit` terlebih dahulu mendrain sumber aux dan投递 sinyal, jika `fs` aktif lalu flush ring queue; `submit_wait(None)` menunggu penyelesaian, wake, atau sinyal, `Some(d)` membatasi durasi tunggu, durasi nol hanya melakukan satu panen non-blocking; `reclaim_idle` mereclaim slot page idle, payload yatim, dan weak hook kedaluwarsa; juga menyediakan `has_dirty_reclaim`, `raw_poll_handle`, dan `local_wake`.
- `WinDriver` menyediakan bawaan `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop`, dan `nop_with_buf`; setelah `net` diaktifkan, menyediakan `wsa_ext_query_cnt`.
- `AuxDrain::drain` mengembalikan jumlah entri yang diproses pada putaran ini. `submit_wait` mendrain sumber terdaftar sekali sebelum masuk ke kernel dan sekali setelah kembali, sehingga entri yang didorong thread core tidak perlu menunggu timer, sedangkan entri dari thread lain tiba bersama wake.
- `WinWake` mengimplementasikan `RemoteWake`, `wake` dapat dipanggil dari thread mana pun. Setelah handle ditutup, pemanggilan menjadi no-op; ketika loop target sedang berjalan atau sudah ada notifikasi tertunda, hanya flag bersama yang diubah, dan hanya ketika target idle barulah catatan wake dikirim. `post_cnt` menghitung jumlah pengiriman yang benar-benar masuk ke kernel.

### Deteksi Topologi dan Jam

- `WinTopo` mengimplementasikan `Topology`, membaca core prosesor, node NUMA, dan grup prosesor, memfilter berdasarkan grup yang tersedia untuk proses, dan mengurutkan `allowed_cpu_li` berdasarkan node, core fisik, dan nomor. `pin_current` mengikat thread saat ini menggunakan afinitas grup, `pin_verify` membaca kembali nomor grup dan mask untuk validasi.
- `WinClock` mengimplementasikan `Clock`, `now_ns` dan `mono_now_ns` sama-sama membaca performance counter; frekuensi hanya dibaca dan di-cache saat query pertama, konversi menggunakan nilai perantara 128 bit untuk menghindari overflow.
- Modul `platform` hanya ada pada build Windows, `IS_NATIVE` selalu bernilai true.

### Socket Umum dan Buffer

Fitur `net` harus diaktifkan.

- `UnboundSock` membungkus deskriptor yang belum diadopsi oleh loop tertentu, mengimplementasikan `AsRawSocket` dan `AsSocket`, keluarga protokol dan tipe dapat dilihat via `domain` dan `sock_type`, serta dapat dipindahkan lintas thread berdasarkan nilai.
- `WinSock` adalah socket yang sudah diadopsi oleh loop, menyediakan `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success`, dan `is_bound`, mengimplementasikan `AsRawSocket`; setelah `tcp` diaktifkan, juga mengimplementasikan `AsKtlsFd`. Saat destruksi, seluruh operasi in-flight pada handle tersebut dibatalkan terlebih dahulu, kemudian deskriptor ditutup.
- `WinBufPool` menyediakan `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt`, dan `mapped_byte_cnt`; `WinManagedBuf` menyediakan `len`, `cap`, `is_empty`, `class`, `as_slice`, dan mengimplementasikan `Deref<[u8]>` serta `AsRef<[u8]>`.
- `WinDriver` mengimplementasikan `NetDriver`, menyediakan `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, dan `sock_close`. Semua socket dibuka secara overlapped, non-inherit, dan diset non-blocking; saat adopsi, diikat ke port loop saat ini, dan `SockCfg` diterapkan untuk address reuse, `TCP_NODELAY`, buffer kirim/terima, dan `IPV6_V6ONLY`.

### Transmisi TCP

- Setelah fitur `tcp` diaktifkan, `WinDriver` mengimplementasikan `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, dan `tcp_shutdown`.
- `tcp_accept_unbound` menggunakan `AcceptEx` untuk menerima, deskriptor baru dibuka di luar port, dapat dipindahkan ke core lain terlebih dahulu sebelum diadopsi; `tcp_connect` dan `tcp_connect_with` menggunakan `ConnectEx` untuk membangun koneksi, yang terakhir mengirim paket pertama bersamaan dengan handshake.
- I/O vektor dibatasi 16 `WSABUF` inline, melebihi itu dipindah ke heap; `tcp_send_zc` sama dengan `tcp_send`, overlapped send tidak lagi menyalin buffer pemanggil.
- `tcp_recv_managed` menunggu readability dengan `WSARecv` nol byte, setelah membaca `FIONREAD` meminjam blok pool ukuran minimum sesuai hint; jika data sudah diambil pembaca lain, blok pool dikembalikan dan menunggu ulang.
- Ketika `fs` dan `tcp` diaktifkan bersamaan, `WinDriver::send_file_handle` dan `SendFileDriver::send_file_raw` menggunakan `TransmitFile` untuk memindahkan data secara blok, batas per blok 0x7FFF_FFFE byte; jika file berakhir lebih awal, jumlah byte yang sudah dikirim dikembalikan.

### Batch dan Segmentasi UDP

Fitur `udp` harus diaktifkan.

- `WinDriver` mengimplementasikan `UdpDriver`, mencakup konfigurasi sinkron (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), I/O paket tunggal dan batch asinkron (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), serta fast path non-blocking (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Batas per batch adalah 64 datagram, segmentasi kirim maksimal 512 segmen. `gso_max_seg` membaca `UDP_SEND_MSG_SIZE` untuk menentukan apakah provider mendukung USO; jika didukung, mengembalikan seluruh budget payload, jika tidak mengembalikan 1; error segmen tidak didukung atau melebihi batas otomatis fallback ke pengiriman per paket.
- `set_gro` mengaktifkan koalesensi penerimaan via `UDP_RECV_MAX_COALESCED_SIZE`; provider yang tidak mendukung mengabaikan setting tersebut. Control buffer pesan yang diterima divalidasi per entri berdasarkan panjang dan offset; jika terpotong atau rusak, decoding dihentikan.
- `set_tos_ecn` menuliskan `IP_TOS` untuk IPv4 dan `IPV6_TCLASS` untuk IPv6; sisi penerima mengambil dua bit terbawah dari kelas lalu lintas yang terlampir via `IP_RECVTOS` atau `IPV6_RECVTCLASS` sebagai kode ECN.
- Socket datagram saat adopsi diset `SIO_UDP_CONNRESET = FALSE` untuk mencegah ICMP port unreachable muncul sebagai `WSAECONNRESET` pada penerimaan berikutnya; `IP_RECVTOS` juga diaktifkan, untuk IPv6 ditambah `IPV6_RECVTCLASS` dan `IP_RECVTOS`.

### Unix Domain Socket

Fitur `uds` harus diaktifkan.

- `WinDriver` mengimplementasikan `UdsDriver`, menyediakan `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, dan `uds_shutdown`.
- Path harus berupa path file system yang dapat di-encode sebagai UTF-8; path kosong, nama abstrak dengan byte pertama NUL, NUL internal, dan panjang yang连同 NUL pengakhir tidak muat di `sun_path` akan ditolak.
- Windows mensyaratkan target socket `ConnectEx` harus memiliki alamat lokal terlebih dahulu, sehingga klien mengikat alamat kosong tiga byte sebelum connect; `AcceptEx` setiap kali menerima menyimpan ruang alamat lengkap kedua sisi plus margin yang disyaratkan dokumentasi.
- `uds_bind` saat menemukan `WSAEADDRINUSE` memeriksa entri tersebut: hanya file socket yang masih merupakan reparse point dan probe connect-nya mengembalikan `WSAECONNREFUSED` yang dihapus lalu retry; listener aktif, file biasa, direktori, dan simbolik link dibiarkan apa adanya.

### Operasi File dan Pengiriman Zero-Copy

Fitur `fs` harus diaktifkan.

- `WinFile` mengimplementasikan `AsRawHandle` dan `Debug`. Handle disimpan sebagai `Rc<OwnedHandle>`, setiap operasi in-flight memegang klonnya sendiri, setelah future dibatalkan dan nilai dibuang, penutup tetap dilakukan oleh pemilik terakhir.
- `WinDriver` mengimplementasikan `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, serta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` dan `file_write_at` disubmit ke `IoRing` jika tersedia, append write dan handle file yang tidak didukung menggunakan Overlapped; `file_sync` memprioritaskan flush ring, jika gagal didelegasikan ke `FsOffload`; `file_set_len` dan `file_alloc` diselesaikan via `SetFileInformationByHandle` dengan `FileEndOfFileInfo` dan `FileAllocationInfo`, yang terakhir hanya memperbesar reserved tanpa memperkecil; `file_advise` tidak mengubah data, langsung mengembalikan sukses.
- `overlapped_read_at` dan `overlapped_write_at` dipaksa melewati jalur completion port, memudahkan memvalidasi cabang fallback di kernel yang mendukung ring. `fs_offload_pending_cnt` dan `fs_offload_orphan_cnt` memantau tugas yang belum selesai dan yang sudah dibatalkan tetapi belum dipanen.
- `FsOffload` diaktifkan pada panggilan file blocking pertama, thread tunggal eksekusi untuk buka, sync, ubah panjang, pre-alokasi, metadata, dan operasi direktori; tugas dikirim via channel, hasil penyelesaian dan satu wake dikembalikan ke loop, saat loop keluar channel ditutup terlebih dahulu baru menunggu thread selesai.
- `ioring_info` mengembalikan `Option<IoRingSummary>`, di mana `version`, `sq_size`, `cq_size`, serta `can_read`, `can_write`, `can_flush`, `can_cancel` mendeskripsikan ring saat ini; `ioring_sentinel_cnt` dan `ioring_cqe_cnt` menghitung catatan wake dan item penyelesaian. Ketika ring tidak tersedia, seluruh operasi tetap menggunakan fallback Overlapped.

### Sinyal Konsol

Fitur `signal` harus diaktifkan.

- `WinSignal` adalah handle langganan peristiwa konsol, `WinDriver` mengimplementasikan `SignalDriver`: `signal_supported` mengembalikan `SignalSet::SHUTDOWN`, mencakup interrupt, exit, close, logoff, dan terminate (`CTRL_CLOSE_EVENT` dipetakan ke `SignalKind::Close`, `SignalKind::Hangup` hanya tersedia di Unix, di sini mengembalikan tidak didukung); `signal_open` memvalidasi set permintaan, `signal_next` menunggu投递 berikutnya. Handle hanya melem-referensi loop induk, setelah loop dihancurkan pemanggilan mengembalikan error; penggunaan handle melalui driver loop lain akan ditolak, `signal_close` mengosongkan langganan secara idempoten. Sebelum membuka handle baru,投递 historis dipanen terlebih dahulu, peristiwa tidak di-replay ke handle tersebut.

### Cross-Build Non-Windows

Pada target non-Windows, modul driver, jaringan, file, dan sinyal tidak dikompilasi; hanya `WinError` dan `From<WinError> for io::Error` yang diekspor, modul `platform` pun tidak ada. Workspace tingkat atas dengan demikian dapat menyelesaikan kompilasi dan pemeriksaan lintas platform di lingkungan Linux, macOS, dan lain-lain.

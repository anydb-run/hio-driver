[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Backend Windows bagi runtime hio, untuk rantai alat MSVC, dilaksanakan terus berdasarkan port penyelesaian dan `IoRing` Windows 11, menyediakan topologi kumpulan pemproses, penbangkitan rentas-hreading, TCP, UDP, soket domain Unix dan primitif fail kepada gelung eksekusi teras tunggal.

Port penyelesaian Windows tidak membezakan jenis peristiwa; satu tundaan boleh mengutip beberapa rekod penyelesaian serentak. `hio_win` cipta port persendirian dengan tahap kecekapan serentak 1 bagi setiap gelung, mengumpul pemihahan, pengutipan dan penbangkitan ke dalam hreading yang sama; apabila pemproses logik melebihi 64, keafinitian dikodkan mengikut kumpulan pemproses. Lapisan fail pada Windows 11 menghimpunkan peristiwa penyelesaian `IoRing` ke port yang sama melalui `NtAssociateWaitCompletionPacket`, manakala teras lama dan operasi yang tidak disokong jatuh ke Overlapped.

## Ciri utama

- Kumpulan pemproses berbilang: `WinTopo` membaca teras pemproses, nod NUMA dan keafinitian kumpulan melalui `GetLogicalProcessorInformationEx`, dan menggunakan `GetProcessGroupAffinity` untuk menapis pemproses yang tidak tersedia bagi proses; pengecam CPU dikodkan sebagai `nombor_kelompok << 6 | bit_dalam_kelompok`, dan `SetThreadGroupAffinity` dipanggil semasa penempatan.
- Slot penyelesaian sifar-alokasi: setiap operasi yang sedang berjalan menduduki satu slot 64 bait yang selari baris kitaran; 32 bait pertama tepat menjangkau `OVERLAPPED` 64 bit, dan alamat yang dikembalikan oleh teras ialah alamat slot itu; kitaran alamat asas halaman 4KB membina semula alamat kembali ke slot, alamat asing atau luput dibuang terus tanpa rujukan. Satu `GetQueuedCompletionStatusEx` mengutip sehingga 256 rekod.
- Penbangkitan tanpa panggilan sistem: `WinWake` menyelaraskan penghantar dengan gelung sasaran menggunakan penanda berkongsi tiga keadaan (berlari, dimaklumkan, lapang); apabila gelung sasaran sedang berlari atau sudah ada pemberitahuan yang belum diproses, hanya penanda atomik diubah, dan `PostQueuedCompletionStatus` hanya digunakan untuk menghantar rekod penbangkitan apabila sasaran telah masuk ke keadaan lapang.
- Penyelesaian malas penunjuk lanjutan: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` semua ditanya sekali dalam setiap gelung mengikut keluarga alamat dan hasilnya dikitar, termasuk kegagalan. Semasa penciptaan, `XP1_IFS_HANDLES` digunakan untuk menyiasat setiap keluarga alamat; apabila disokong, `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` dan `FILE_SKIP_SET_EVENT_ON_HANDLE` diset, dan penyelesaian serentak tidak lagi menghantar rekod.
- Penerimaan pengurusan: `tcp_recv_managed` dahulu menunggu boleh-baca dengan `WSARecv` sifar bait tanpa menduduki penampan; kemudian membaca bilangan bait boleh-baca dengan `FIONREAD`, meminjam kelas saiz terdekat mengikut petunjuk, lalu membaca masuk sekaligus.
- Segmen dan penggabungan UDP: `UDP_SEND_MSG_SIZE` menyediakan pemisahan sisi penghantaran (USO), sehingga 512 segmen sekali, had beban IPv4 65507 bait dan IPv6 65487 bait; `UDP_RECV_MAX_COALESCED_SIZE` mengaktifkan penggabungan sisi penerimaan (URO), `UDP_COALESCED_INFO` dan kategori trafik dikesan dari penampan kawalan `WSAMSG` dengan pengesahan sempadan. Semasa pengangkatan soket, `SIO_UDP_CONNRESET` digunakan untuk mematikan laporan ralat port tidak boleh dicapai ICMP.
- Soket domain Unix: soket aliran `AF_UNIX` sejak Windows 10, laluan dikodkan UTF-8 dan diakhiri NUL, menolak laluan kosong, nama abstrak, NUL dalaman dan laluan yang terlalu panjang; klien mengikat alamat kosong tiga bait sebelum menyambung. Apabila `WSAEADDRINUSE`, hanya fail soket usang yang masih merupakan titik re-anaalisis dan sambungan siasat kembali `WSAECONNREFUSED` akan dibuang.
- Primitif fail dan direktori: `IoRing` pada Windows 11 menanggung baca/tulis posisi dan nyahsimpan; penulisan tambahan, operasi meta-data dan teras lama melalui Overlapped; panggilan penyekat seperti buka laluan masa-luput, ubah panjang dan senarai direktori diserahkan kepada `FsOffload` hreading tunggal yang dimulakan semasa penggunaan pertama. `TransmitFile` menghantar julat fail ke soket, had sekali 0x7FFF_FFFE bait.

## Gerbang ciri

| Nama ciri     | Aktifkan juga | Keupayaan baharu                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Ciri kosong lalai | Tiada       | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Tiada       | Pelaksanaan `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`                           |
| `tcp`      | `net`    | Pelaksanaan `TcpDriver`, sambungan `AcceptEx`/`ConnectEx`, hantar/terima vektor, penerimaan pengurusan                                   |
| `udp`      | `net`    | Pelaksanaan `UdpDriver`, hantar/terima batch 64 paket, USO/URO, ECN                                                         |
| `uds`      | `net`    | Pelaksanaan `UdsDriver`, pengkodan laluan `AF_UNIX` dan pemulihan laluan usang                                                  |
| `fs`       | Tiada       | `WinFile`, `IoRingSummary`, pelaksanaan `FsDriver`, penyiasatan `IoRing` dan `FsOffload`                            |
| `signal`   | Tiada       | `WinSignal`, pelaksanaan `SignalDriver`, `simulate_ctrl_event`                                             |

Apabila `fs` dan `tcp` dibuka serentak, `WinDriver` melaksanakan `SendFileDriver` secara tambahan, dan menyediakan `send_file_handle` serta `send_file_raw`, menggunakan `TransmitFile` untuk menampung pemindahan fail ke soket.

## Susun atur fail

- `src/lib.rs`: penyusunan modul, gerbang ciri dan diekspor awam akar crate.
- `src/error.rs`: `WinError` dan penukaran kepada `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, jadual slot, kitaran alamat halaman dan pengutipan port penyelesaian.
- `src/topo.rs`: `WinTopo`, penyiasatan kumpulan pemproses dan NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: penanda sedar tiga keadaan dan penbangkitan `PostQueuedCompletionStatus`, melaksanakan `WinWake`.
- `src/ioring.rs`: muatan dinamik `IoRing`, `IoRingBridge`, `IoRingSummary` dan perkaitan paket tunggu penyelesaian.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, kitaran lanjutan Winsock dan pengkodan alamat.
- `src/tcp.rs`: pelaksanaan `TcpDriver`, `AcceptEx`/`ConnectEx`, hantar/terima vektor, penerimaan pengurusan dan `TransmitFile`.
- `src/udp.rs`: pelaksanaan `UdpDriver`, hantar/terima batch, mesej kawalan USO/URO dan penjatuhan per-paket.
- `src/uds.rs`: pelaksanaan `UdsDriver`, pengkodan alamat setempat dan pemulihan laluan usang.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` dan primitif fail Overlapped.
- `src/signal.rs`: langganan peristiwa konsol dan `WinSignal`.
- `examples/wake_cancel.rs`: demonstrasi penbangkitan rentas-hreading, pelupusan penolong, pemihahan sementara dan pemulihan lapang.

## Penggunaan dan antara muka

Contoh lengkap boleh-jalankan di bawah sepadan dengan `examples/wake_cancel.rs`:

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

### Pemacu teras dan penbangkitan rentas-hreading

- `WinPlatform` melaksanakan `Platform`, `probe_topo` mengembalikan `WinTopo`, `new_driver` mencipta `Rc<WinDriver>` yang diikat kepada hreading semasa dan `WinWake` yang boleh dilepaskan rentas-hreading; `WinDriver::new` setara dan boleh digunakan.
- `WinDriver` melaksanakan `IoDriver`: `flush_submit` dahulu melupaskan sumber penolong dan penghantaran isyarat, apabila `fs` dibuka kemudian menyalurkan barisan cincin; `submit_wait(None)` menunggu sehingga selesai, dibangkitkan atau isyarat, `Some(d)` mengehadkan tempoh tunggu, tempoh sifar hanya membuat satu pengutipan bukan-senyata; `reclaim_idle` memulihkan halaman slot lapang, beban anak yatim dan hook lemah yang luput; turut menyediakan `has_dirty_reclaim`, `raw_poll_handle` dan `local_wake`.
- `WinDriver` membawa `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` dan `nop_with_buf`; apabila `net` dibuka, menyediakan `wsa_ext_query_cnt`.
- `AuxDrain::drain` mengembalikan bilangan item yang diproses dalam pusingan ini. `submit_wait` melupaskan sumber berdaftar sekali sebelum masuk teras dan sekali selepas kembali, jadi item yang didorong oleh hreading teras tidak perlu menunggu pemasa, manakala item yang didorong oleh hreading lain tiba bersama penbangkitan.
- `WinWake` melaksanakan `RemoteWake`, `wake` boleh dipanggil dari hreading mana-mana. Selepas pemegang ditutup, panggilan menjadi operasi kosong; apabila gelung sasaran sedang berlari atau sudah ada pemberitahuan yang belum diproses, hanya penanda berkongsi diubah, dan rekod penbangkitan hanya dihantar apabila sasaran lapang. `post_cnt` mengira bilangan penghantaran yang benar-benar masuk teras.

### Penyiasatan topologi dan jam

- `WinTopo` melaksanakan `Topology`, membaca teras pemproses, nod NUMA dan kumpulan pemproses, menapis mengikut kumpulan yang tersedia bagi proses, dan mengisih `allowed_cpu_li` mengikut nod, teras fizikal dan nombor. `pin_current` mengikat hreading semasa menggunakan keafinitian kumpulan, `pin_verify` membaca balik nombor kumpulan dan topeng untuk pengesahan.
- `WinClock` melaksanakan `Clock`, `now_ns` dan `mono_now_ns` kedua-duanya membaca pengira prestasi; frekuensi hanya dibaca dan dikitar pada pertanyaan pertama, penukaran menggunakan nilai antara 128 bit untuk mengelak luapan.
- Modul `platform` hanya wujud dalam bina Windows, `IS_NATIVE` sentiasa benar.

### Soket dan penampan umum

Ciri `net` perlu dibuka.

- `UnboundSock` membungkus penerangan yang belum dimiliki oleh gelung tertentu, melaksanakan `AsRawSocket` dan `AsSocket`, keluarga protokol dan jenis boleh dilihat melalui `domain` dan `sock_type`, dan boleh dipindahkan ikut nilai rentas-hreading.
- `WinSock` ialah soket yang telah diangkat oleh gelung, menyediakan `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` dan `is_bound`, melaksanakan `AsRawSocket`; apabila `tcp` dibuka, turut melaksanakan `AsKtlsFd`. Semasa kemusnahan, semua operasi sedang berjalan pada pemegang ini dibatalkan dahulu, kemudian penerangan ditutup.
- `WinBufPool` menyediakan `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` dan `mapped_byte_cnt`; `WinManagedBuf` menyediakan `len`, `cap`, `is_empty`, `class`, `as_slice`, dan melaksanakan `Deref<[u8]>` serta `AsRef<[u8]>`.
- `WinDriver` melaksanakan `NetDriver`, menyediakan `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` dan `sock_close`. Semua soket dibuka secara tindih, tidak diwarisi dan ditetapkan bukan penyekat; semasa pengangkatan, diikat ke port gelung ini dan mengikut `SockCfg` menggunakan semula alamat, `TCP_NODELAY`, penampan hantar/terima dan `IPV6_V6ONLY`.

### Pemindahan TCP

- Apabila ciri `tcp` dibuka, `WinDriver` melaksanakan `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` dan `tcp_shutdown`.
- `tcp_accept_unbound` menggunakan `AcceptEx` untuk penerimaan, penerangan baharu dibuka di luar port, boleh dipindahkan ke teras lain dahulu sebelum diangkat; `tcp_connect` dan `tcp_connect_with` menggunakan `ConnectEx` untuk sambungan, yang terakhir menghantar paket pertama bersama genggaman.
- Hantar/terima vektor dihadkan 16 `WSABUF` sebaris, lebihan dipindahkan ke tumpukan; `tcp_send_zc` sama dengan `tcp_send`, penghantaran tindih sendiri tidak lagi menyalin penampan pemanggil.
- `tcp_recv_managed` menunggu boleh-baca dengan `WSARecv` sifar bait, membaca `FIONREAD` kemudian meminjam blok kolam saiz minimum mengikut petunjuk; apabila data diambil oleh pembaca lain, blok kolam dikembalikan dan menunggu semula.
- Apabila `fs` dan `tcp` dibuka serentak, `WinDriver::send_file_handle` dan `SendFileDriver::send_file_raw` menggunakan `TransmitFile` untuk memindahkan sebit-sebit, had sebit 0x7FFF_FFFE bait; apabila fail tamat sebelum selesai, bilangan bait yang dihantar dikembalikan.

### Pengendalian batch dan segmen UDP

Ciri `udp` perlu dibuka.

- `WinDriver` melaksanakan `UdpDriver`, termasuk konfigurasi serentak (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), hantar/terima paket tunggal dan batch bukan-serentak (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) serta laluan pantas bukan-senyata (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Had batch tunggal ialah 64 datagram, penghantaran segmen sehingga 512 segmen. `gso_max_seg` membaca `UDP_SEND_MSG_SIZE` untuk menentukan sama ada pembekal menyokong USO; apabila disokong, seluruh belanjawan beban dikembalikan, selain itu 1; ralat tidak disokong segmen atau had melebihi secara automatik kembali ke penghantaran per-paket.
- `set_gro` menggunakan `UDP_RECV_MAX_COALESCED_SIZE` untuk menogol penggabungan penerimaan; pembekal yang tidak tersedia mengabaikan tetapan ini. Penampan kawalan mesej terima diperiksa satu demi satu mengikut panjang dan anjakan, pengesanan dihentikan apabila terpotong atau rosak.
- `set_tos_ecn` menulis `IP_TOS` untuk IPv4 dan `IPV6_TCLASS` untuk IPv6; pihak penerima mengambil dua bit rendah daripada kategori trafik yang dilampirkan oleh `IP_RECVTOS` atau `IPV6_RECVTCLASS` sebagai kod ECN.
- Soket datagram semasa pengangkatan menggunakan `SIO_UDP_CONNRESET = FALSE` untuk menghalang ICMP port tidak boleh dicapai muncul sebagai `WSAECONNRESET` pada penerimaan seterusnya; `IP_RECVTOS` dibuka serentak, IPv6 turut membuka `IPV6_RECVTCLASS` dan `IP_RECVTOS`.

### Soket domain Unix

Ciri `uds` perlu dibuka.

- `WinDriver` melaksanakan `UdsDriver`, menyediakan `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` dan `uds_shutdown`.
- Laluan mestilah laluan sistem fail yang boleh dikodkan UTF-8; laluan kosong, nama abstrak dengan bait pertama NUL, NUL dalaman dan panjang yang tidak muat dalam `sun_path` termasuk NUL akhir akan ditolak.
- Windows mewajibkan soket sasaran `ConnectEx` mempunyai alamat setempat dahulu, jadi klien mengikat alamat kosong tiga bait sebelum itu; setiap penerimaan `AcceptEx` melambakkan stor alamat lengkap kedua-dua belah dan jumlahan yang diperlukan oleh dokumentasi.
- Apabila `uds_bind` menemui `WSAEADDRINUSE`, item tersebut diperiksa: hanya fail soket yang masih merupakan titik re-anaalisis dan sambungan siasat mengembalikan `WSAECONNREFUSED` akan dibuang kemudian cuba semula; pendengar aktif, fail biasa, direktori dan pautan simbolik dibiarkan seperti sedia.

### Operasi fail dan penghantaran salinan-nol

Ciri `fs` perlu dibuka.

- `WinFile` melaksanakan `AsRawHandle` dan `Debug`. Pemegang disimpan sebagai `Rc<OwnedHandle>`, setiap operasi sedang berjalan memegang klonnya sendiri, selepas membatalkan masa depan dan membuang nilai, pemegang terakhir masih menutupnya.
- `WinDriver` melaksanakan `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, serta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` dan `file_write_at` dihantar ke `IoRing` apabila tersedia; penulisan tambahan dan pemegang fail yang tidak disokong melalui Overlapped; `file_sync` mengutamakan nyahsimpan cincin, kegagalan diserahkan kepada `FsOffload`; `file_set_len` dan `file_alloc` disiapkan melalui `FileEndOfFileInfo` dan `FileAllocationInfo` daripada `SetFileInformationByHandle`, yang terakhir hanya meluaskan rizab tanpa mengecilkannya; `file_advise` tidak mengubah data, terus mengembalikan jayanya.
- `overlapped_read_at` dan `overlapped_write_at` dipaksa melalui laluan port penyelesaian, memudahkan cawangan penjatuhan dipasang pada teras yang menyokong cincin untuk pengesahan. `fs_offload_pending_cnt` dan `fs_offload_orphan_cnt` memerhati tugas yang belum selesai dan yang telah dibatalkan tetapi belum dikutip.
- `FsOffload` dimulakan semasa panggilan fail penyekat pertama, hreading tunggal melaksanakan buka, selari, ubah panjang, prarizab, meta-data dan operasi direktori; tugas dihantar melalui saluran, keputusan selesai dan satu penbangkitan kembali ke gelung, apabila gelung tamat, saluran ditutup dahulu sebelum menunggu hreading berakhir.
- `ioring_info` mengembalikan `Option<IoRingSummary>`, di mana `version`, `sq_size`, `cq_size` serta `can_read`, `can_write`, `can_flush`, `can_cancel` menerangkan cincin semasa; `ioring_sentinel_cnt` dan `ioring_cqe_cnt` mengira rekod penbangkitan dan item penyelesaian. Apabila cincin tidak tersedia, semua operasi kekal pada penjatuhan Overlapped.

### Isyarat konsol

Ciri `signal` perlu dibuka.

- `WinSignal` ialah pemegang langganan peristiwa konsol, `WinDriver` melaksanakan `SignalDriver`: `signal_supported` mengembalikan `SignalSet::SHUTDOWN`, merangkumi gangguan, keluar, tutup, nyahdaftar dan tamat (`CTRL_CLOSE_EVENT` dipetakan kepada `SignalKind::Close`, `SignalKind::Hangup` hanya disediakan oleh Unix, di sini mengembalikan tidak disokong); `signal_open` mengesahkan set permintaan, `signal_next` menunggu penghantaran seterusnya. Pemegang hanya merujuk lemah ke gelung pemiliknya, selepas gelung dimusnahkan, panggilan mengembalikan ralat; penggunaan pemegang ini melalui pemacu gelung lain akan ditolak, `signal_close` idempoten untuk membebaskan langganan. Sebelum membuka pemegang baharu, penghantaran sejarah dikutip dahulu, peristiwa tidak dimainkan semula ke atasnya.

### Bina silang bukan-Windows

Di bawah sasaran bukan-Windows, modul pemacu, rangkaian, fail dan isyarat tidak dikompilasi; hanya `WinError` dan `From<WinError> for io::Error` diekspor, modul `platform` juga tidak wujud. Ruang kerja peringkat atas dengan itu boleh melengkapkan pengkomilan dan pemeriksaan lintas platform di lingkungan Linux, macOS dan lain-lain.

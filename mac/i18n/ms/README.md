# hio_mac

Backend macOS bagi runtime hio, dilaksanakan terus atas antara muka `kevent64` `kqueue`, menyediakan pengurusan topologi dan perkhidmatan berkualiti, pengaktifan rentas benang, cache kesiapan soket, TCP, UDP, soket domain Unix dan kolam fail pada permintaan kepada gelung litar teras tunggal.

macOS tidak mempunyai `eventfd`, dan tidak dapat mengemukakan penghantaran tak sinkron untuk soket. `hio_mac` membawa gelung dengan satu deskriptor `kqueue`; penghantaran, penuaian dan pengaktifan semua bertumpu pada laluan yang sama; fail biasa tidak dapat dipacu oleh `kqueue` dan diserahkan kepada benang kolam fail pada permintaan.

## Ciri-ciri teras

- Gelung peristiwa penerang tunggal: hantaran, penuaian dan pengaktifan berkongsi satu `kqueue`; perubahan dihantar kepada kernel secara batch 128 item dan membaca balikan `EV_ERROR`, had batch peristiwa juga 128.
- Kesiapan picu tepi: semasa pungutan pertama, `EVFILT_READ` dan `EVFILT_WRITE` (`EV_CLEAR`) disimpan sementara, didaftarkan secara pukal bersama `submit_wait` pusingan seterusnya; I/O keadaan mantap tidak lagi menghantar perubahan; pembalut pegangan berkongsi `hio_reactor::Sock` enjin, menyambung terus ke cache teras tunggal `Rc<SockReady>`, tanpa kunci pada laluan panas. Selepas penghantaran berjaya, awalan yang telah digunakan ditulis terus ke `set_registered(true)`, tidak lagi menyahkod `udata` atau mencari jadual; overhead penandaan penapis berpasangan dan panjang perubahan adalah bebas; awalan yang telah digunakan didorong melalui kursor `change_head`, tidak lagi memindahkan hujung. Apabila awalan dipotong di tengah pasangan, pasangan itu kekal tertangguh dan hanya bilangan yang telah digunakan ditolak; pelepasan soket hanya meletakkan penanda tumbuk pada perubahan dan membuang item tertangguh yang sepadan; hujung dipadatkan sekali pada penghantaran berikutnya, tidak lagi menyusun semula indeks baki bagi setiap soket.
- Pelepasan tertangguh bersekat: apabila gelung yang meminjam deskriptor ditutup, item pelepasan dibariskan mengikut kumpulan gelung pemegang; setiap pusingan hanya mengambil kumpulan milik gelung ini, item tertangguh dari gelung lain tidak mengambil bahagian dalam pindaan, dan kumpulan dari gelung yang lenyap dilepaskan secara seragam oleh benang ini sebelum penamatan teras.
- Penyesuaian halaman asas dan penjajaran: penimbal kelompok `getattrlistbulk` dibundarkan ke atas mengikut `hio_buf::page_byte()`; julat `F_PREALLOCATE` dibundarkan ke luar mengikut `hio_buf::io_align()` (halaman asas tidak kurang daripada 4 KiB), dan 4 KiB tidak lagi dianggap sebagai saiz halaman Apple Silicon.
- Pengaktifan antara thread: `MacWake` memegang tanda amang kongsi dan `EVFILT_USER` yang telah didaftarkan; apabila gelung sasaran sedang berjalan, hanya tandanya diubah; apabila sasaran tidur atau akan tidur, `NOTE_TRIGGER` digunakan untuk memasuki kernel.
- Penempatan perkhidmatan berkualiti: `MacTopo` membongkar teras prestasi dan teras kecekapan dari `hw.perflevel*`, menetapkan kelas perkhidmatan berkualiti `pthread` semasa penempatan, dan melampirkan petanda afiniti cache Mach; gelung peristiwa mengambil `QOS_CLASS_USER_INTERACTIVE`, benang pekerja penyekat boleh mengambil `QOS_CLASS_UTILITY` melalui `background_worker_init`, apabila teras menolak hanya kelas diwarisi yang dikekalkan; kelas pekerja kolam cakera disiasat oleh `hio_fsblock` sendiri.
- Kolam cakera pilihan: `hio_fsblock::FsPool` bermula pada operasi fail pertama, benang pekerja bertinggal pada teras prestasi dengan `QOS_CLASS_USER_INITIATED`, mengelak kelewatan pengaktifan rentas kluster bagi letupan sinkron; teras dan benang pekerja berkomunikasi melalui dua cincin pengeluar tunggal pengguna tunggal yang dijinjapkan pada 128 bait, slot cincin dihadkan pada satu baris cache (`FsOp` ≤ 48 bait, `SubJob` dan `DoneJob` ≤ 64 bait), kotak `OpenPath` dan `IovSet` yang terbiar dikembalikan ke kolam untuk guna semula.
- Pemusnahan segerak: `Drop` bagi `MacFile` dan `MacSock` terus membebaskan deskriptor dan pendaftaran kesediaan pada benang pemanggil melalui `file_drop` / `sock_drop` lalai, tanpa memperuntukkan tugas mahupun bergantung pada gelung yang sedang berjalan.
- Hirisan ciri ortogonal: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty`, `signal` masing-masing mempunyai pintu gerbangnya sendiri, dan primitif yang sepadan disertakan mengikut keperluan.

## Kawalan ciri

- Ciri kosong lalai: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (berserta mengaktifkan `hio_posix/net`, `hio_reactor/net`, `ihash`, `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, serta jadual sedia kongsi `hio_reactor`
- `tcp` (berserta mengaktifkan `net`, `hio_posix/tcp`, `hio_reactor/tcp`): pelaksanaan `TcpDriver`, penubuhan sambungan `connectx`, penghantaran dan penerimaan bervektor, serta penerimaan paket terurus berdasarkan petunjuk `kevent64_s::data`
- `idle` (berserta mengaktifkan `tcp`, `hio_posix/idle`, `hio_slab/idle`): `IdlePoll`, iaitu peninjau `kqueue` sekali guna persendirian untuk penyiapan kelompok semasa tidak aktif
- `udp` (berserta mengaktifkan `net`, `hio_posix/udp`, `hio_reactor/udp`): pelaksanaan `UdpDriver`, penghantaran dan penerimaan kelompok, penghantaran dan penerimaan ECN, serta pengesahan destinasi soket bersambung
- `uds` (berserta mengaktifkan `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (penghantaran atomik berbilang pemegang `SCM_RIGHTS`)
- `fs` (berserta mengaktifkan `hio_fsblock`, `hio_posix/fs`): `MacFile`, `FsOp`/`FsPool` bagi `hio_fsblock`, set lengkap fail segerak dan `FsExtDriver`, serta `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (serentak mengaktifkan `hio_posix/fs`, `hio_fsblock` dan `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/paip) dan `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); imbasan direktori dan jadual pemasangan kedua-duanya dilaksanakan pada kumpulan cakera
- `shm` (serentak mengaktifkan `hio_posix/shm`): `ShmDriver` dan `MacShm` (`shm_open` + `mmap`)
- `proc` (serentak mengaktifkan `hio_posix/proc`): `ProcSpawnDriver` (warisan senarai putih `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (serentak mengaktifkan `hio_posix/tty`): `TtyDriver` dan `MacRawGuard`
- `signal` (serentak mengaktifkan `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` dan `MacSignal` (`EVFILT_SIGNAL`)

Apabila `fs` dan `tcp` diaktifkan serentak, `MacDriver` turut melaksanakan `SendFileHost` dan `SendFileDriver`, menghantar julat fail ke soket melalui `sendfile` Darwin.

## Susunan fail

- `src/lib.rs`: Susunan modul, kawalan ciri dan eksport awam punca crate.
- `src/tune.rs`: pengapungan tulen bebas platform: petua kelas perkhidmatan berkualiti, pembundaran masa tamat tunggu kepada tick, pembundaran selang `io_align` dan penggantian pengesanan, boleh diuji unit pada tuan non-Darwin.
- `src/topo.rs`: penguraian topologi `MacTopo` dan penempatan perkhidmatan berkualiti, pengesanan halaman asas dan daya rendah, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: Tanda amang kongsi dan pelaksanaan pengaktifan `EVFILT_USER` bagi `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` dan gelung peristiwa `kevent64`, keadaan sedia dikongsi `ReactorInner`; senarai sementara menggunakan penunjuk `change_head` dan penanda kubur untuk menghapuskan pemindahan berikit setiap soket, `compact_dead_change` memampatkan sekali pada penyerahan seterusnya, pelepasan dan perubahan minat tulis dimasukkan ke `hio_slab::DeferQueue`, pendaftaran pembuangan semula memanfaatkan `hio_posix::aux`.
- `src/watch.rs`: pelaksanaan `WatchDriver` untuk pemantauan direktori, penamatan proses dan penerangan deskriptor mentah; jadual slot menggunakan semula `hio_slab::GenSlab`, token pemantauan mengekalkan bit tinggi sebagai penanda watch, pemegang yang ditutup dimasukkan ke dalam `DeferQueue` sebagai barisan penangguhan.
- `src/net.rs`: pelaksanaan `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, serta pengenaliran `NetDriver` / `NetStdDriver` kepada enjin berkongsi.
- `src/tcp.rs`：penterusan `TcpDriver`、penubuhan sambungan `connectx`、pelaksanaan `SendFileHost`（satu `sendfile`，had maksimum `u64::MAX`）dan penghantaran taburan `writev` bagi `StreamVecHost`.
- `src/udp.rs`: pengenaliran `UdpDriver` dan pengendalian pukal `recvmsg_x`/`sendmsg_x` bagi `UdpBatchHost` serta penggantian per-paket.
- `src/uds.rs`: pengenaliran `UdsDriver`; alamat domain Unix, pengikatan dan pemulihan laluan usang disediakan oleh enjin berkongsi dan `hio_posix::uds`.
- `src/fs.rs`: pegangan `MacFile` opak, pengikatan `FsBlockHost`, pengenaliran `FsDriver` dan `SendFileDriver`; `file_alloc` membundarkan selang kepada `io_align` sebelum menyerahkan kepada kolam cakera, kolam cakera dan operasi fail am datang dari `hio_fsblock`, pembantu fail POSIX datang dari `hio_posix`.
- `src/fs_bulk.rs`: pemindaan pukal `getattrlistbulk` dan pembacaan maklumat isipadu bagi `FsBulkDirDriver`; penampan pukal dibundarkan ke atas ke halaman asas.
- `src/fs_ext.rs`：bacaan-tulisan taburan、kunci julat、pautan dan cap masa bagi `FsExtDriver`.
- `src/net_ext.rs`：penalaan soket、intipan bukan pengambilan dan datagram taburan bagi `NetExtDriver`.
- `src/uds_pass.rs`：penghantaran berbilang pemegang melalui `SCM_RIGHTS` dan `MAX_PASS_FD`.
- `src/mount.rs`：`EVFILT_FS` + `getfsstat` untuk petikan jadual pemasangan dan penggabungan perbezaan (gunakan semula `hio_trait::diff_mount_li`, perubahan baki dan jumlah kapasiti tidak dikira sebagai pemasangan semula); slot pemegang gunakan semula `hio_slab::GenSlab`, saiz blok, jumlah kapasiti dan kapasiti tersedia diambil terus daripada `statfs`; penapis didaftarkan sebelum petikan pertama, dan petikan serta `pathconf` dilaksanakan pada kolam cakera.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` dan `tcp.rs` meliputi analisis sasaran untuk penyerahan sementara, jadual sedia, pengesanan platform, pengakuan isyarat, pelepasan tertunda dan penutupan pemegang; ujian integrasi seperti `tests/net_ready.rs` terletak di direktori akar `tests/`.
- `examples/wake_cancel.rs`: Demonstrasi pengaktifan antara thread, pengurasan bantu, hantaran tertangguh dan pemulihan menganggur.

## Penggunaan dan paparan

Contoh lengkap yang boleh dijalankan berikut sepadan dengan [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Pengaktifan rentas benang, saliran bantuan dan penghantaran berperingkat pada satu gelung peristiwa macOS.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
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

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Tetingkap masa yang dibenarkan untuk pengirim berjalan.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Selang antara dua pengaktifan oleh pengirim.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Had atas tunggu pendek untuk mengakhiri demonstrasi.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Bilangan item yang didorong pengeluar setiap pengaktifan.
  const ITEM_CNT: usize = 3;

  /// Sumber bantuan yang disalir gelung sebelum dan selepas setiap tunggu.
  struct DrainHook {
    /// Bilangan item yang didorong pengeluar tetapi belum dilepaskan gelung.
    pending: Arc<AtomicUsize>,
    /// Bilangan item yang dilepaskan oleh kaitan ini dalam kitaran hayat gelung.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Jalankan demonstrasi.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS tidak dapat mencecah id benang; semasa penempatan, sebaliknya meminta kelas perkhidmatan berkualiti bagi teras yang dipilih,
    // dan melampirkan petanda afiniti cache Mach di sebelahnya.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Gelung hanya memegang rujukan lemah; sumber sendiri mengurus kitaran hayatnya.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Benang OS biasa tidak memegang gelung, maka hanya menaikkan kiraan pengaktifan,
    // dan mendorong kerja bagi saliran bantuan.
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

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // Pengaktifan yang tiba sebelum gelung ditetapkan semula ke rehat hanya menjadikan pusingan seterusnya
    // pindaan tak penyekat tanpa peristiwa teras, maka pengirim terus mengaktifkan sehingga benar-benar menuai satu peristiwa pengaktifan.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // Pembinaan asas tidak menyimpan sementara mana-mana perubahan teras, maka pelacunan tidak menghantar apa-apa.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Tunggu berhad memulihkan walaupun belum selesai, apabila pemasa tamat tempoh.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Pemulihan rehat melepaskan penampan yang ditinggalkan oleh letupan yang telah disalir.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Pemacu asas dan pengaktifan antara thread

- `MacPlatform` melaksanakan `Platform`, `probe_topo` mengembalikan `MacTopo`, `new_driver` mencipta `Rc<MacDriver>` terikat benang semasa dan `MacWake` yang boleh dilewatkan rentas benang, dan usaha terbaik menetapkan benang semasa kepada `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` boleh digunakan secara setara; `new_with_tick` terus menerima tick tunggu.
- `MacDriver` melaksanakan `IoDriver`, menyediakan `flush_submit`, `submit_wait`, `reclaim_idle` dan `local_wake`. `submit_wait(None)` menunggu hingga penamatan, pengaktifan atau isyarat; `Some(d)` menghadkan tempoh tunggu; dengan tick dipasang, tunggu bukan nol dibundarkan ke atas ke tick itu, tiada tick dipasang atau tunggu nol mengekalkan tempoh asal, masa tamat melebihi `i32::MAX` saat dipotong.
- `MacDriver` juga mempunyai `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` dan `register_aux_drain`. Dengan `net` dibuka, menyediakan `ready_live_cnt`, `ready_seg_cnt`; dengan `fs` dibuka, menyediakan `fs_pool_started` dan `fs_pool`.
- `AuxDrain::drain` mengembalikan bilangan item yang diproses dalam pusingan ini. `submit_wait` menguras sumber berdaftar sekali sebelum tidur dan sekali selepas kembali, jadi item yang didorong oleh thread teras tidak perlu menunggu pemasa; item yang didorong oleh thread lain sampai bersama pengaktifan.
- `MacWake` melaksanakan `RemoteWake`, `wake` boleh dipanggil dari mana-mana thread. Panggilan selepas pemegang ditutup menjadi operasi kosong; apabila gelung sasaran sedang berjalan, hanya tanda kongsi ditetapkan; apabila sasaran menganggur, `EVFILT_USER` dipicu.

### Pengesanan topologi dan jam

- `MacTopo` melaksanakan `Topology`, membaca `hw.nperflevels` serta `hw.perflevel{level}.logicalcpu` dan `hw.perflevel{level}.physicalcpu`, menanda tahap sifar sebagai teras prestasi dan yang lain sebagai teras kecekapan; jika pohon ini tiada, turun kepada `hw.logicalcpu`, `hw.ncpu` dan `hw.physicalcpu`.
- `pin_current` menetapkan `QOS_CLASS_USER_INTERACTIVE` atau `QOS_CLASS_UTILITY` mengikut jenis teras, dan menulis label afiniti cache menggunakan `thread_affinity_policy`; `pin_verify` membaca balik dasar afiniti, jika kernel tidak menyokong pertanyaan, gunakan petunjuk kelas perkhidmatan thread semasa.
- `probe_page_byte` mengutamakan bacaan `hw.pagesize`, gagal jatuh kembali ke `hio_buf::page_byte()`, kemudian ke 4 KiB; `probe_low_power` hanya membaca `HIO_LOW_POWER`, tiada atau `0` bermaksud `false`, kegagalan pengesanan tidak secara silap membuka polling sibuk.
- `profile_env` menggabungkan halaman asas, daya rendah dan praset menjadi `ProfileEnv`; macOS tiada NUMA dan cgroup, kedua-duanya kekal ditutup.
- `background_worker_init` boleh dilawahkan terus ke `hio_exec::BlockingCfg::with_worker_init`; `MacDriver` semasa penciptaan menggunakan primitive yang sama untuk menetapkan benang semasa kepada kelas interaktif. Kedua-duanya menggunakan `pthread_set_qos_class_np` untuk menetapkan benang semasa; kegagalan hanya mengekalkan kelas diwarisi.
- `MacClock` melaksanakan `Clock`, `now_ns` dan `mono_now_ns` keduanya membaca `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Jam ini disediakan oleh commpage; penggambaran tidak masuk ke panggilan sistem dan kekal monoton sepanjang kitaran hidup proses.
- Modul `platform` hanya wujud dalam pembinaan macOS; `IS_NATIVE` sentiasa benar.

### Prail adaptif perkakasan

- Saiz halaman ditentukan oleh `hw.pagesize`, `io_align` mengambil `max(4 KiB, page_byte)`; halaman 16 KiB Apple Silicon dengan itu serentak mengehadkan penampan I/O terus dan selang prakesan.
- Gelung peristiwa mengekalkan tunggu tepat pemanggil secara lalai; apabila tick bukan nol dilawahkan melalui `new_with_tick`, masa tamat berhad dibundarkan ke atas ke tick itu; masa tamat nol masih melakukan satu pindaan tak penyekat.
- Teras P/E ditentukan oleh `hw.perflevel*`; apabila tiada, semua jatuh kembali ke teras prestasi; gelung peristiwa mengambil kelas interaktif, benang penyekat boleh memasang kelas utiliti, tetapan boleh gagal dengan selamat semasa litar, benang yang terikat ke teras sudah mengekalkan kelas terasnya.
- Daya rendah diisytiharkan oleh pelancar melalui `HIO_LOW_POWER` (bukan kosong dan bukan `0` membukanya); apabila ditetapkan, runtime memaksa `Interrupt` dan menutup NAPI; backend macOS tidak menjangka keadaan bateri sendiri.

### Soket am dan tampung

Ciri `net` perlu diaktifkan.

- `UnboundSock` membungkus penerang yang belum ditugaskan kepada mana-mana gelung; melaksanakan `AsRawFd` dan `AsFd`; boleh gunakan `domain` dan `sock_type` untuk melihat keluarga protokol dan jenis; dipindah mengikut nilai antara teras.
- `MacSock` ialah soket yang telah diadopsi oleh gelung; menyediakan `raw_fd`, `domain`, `sock_type` dan `AsRawFd`. Jenis ini tidak boleh dipindahkan antara thread; slot kesiapan dikembalikan semasa pemusnahan.
- `MacBufPool` dan `MacManagedBuf` masing-masing ialah alias jenis bagi `hio_buf::ManagedBufPool` dan `ManagedBuf`, berkongsi pelaksanaan yang sama dengan bahagian belakang lain. Kolam menyediakan `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` dan `mapped_byte_cnt`; penimbal menyediakan `len`, `cap`, `is_empty`, `class`, `as_slice`, serta melaksanakan `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` dan `SetLen`.
- `MacDriver` melaksanakan `NetDriver`, menyediakan `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` dan `sock_drop` lalai. Pemegang yang baru dicipta semuanya ditetapkan kepada mod bukan segerak, `FD_CLOEXEC` dan `SO_NOSIGPIPE`, serta menggunakan semula alamat, `TCP_NODELAY`, penimbal penghantaran dan penerimaan, dan `IPV6_V6ONLY` mengikut `SockCfg`. Terdapat juga `suspend_sock` dan `resume_sock`: semasa terapung dalam keadaan lengang, hanya penapis gelung utama yang ditanggalkan manakala pemegang dan slot sedia dikekalkan; semasa dinyahapung, ia dipasang semula di tempat tanpa perlu diterima semula atau memperuntukkan status sedia.
- Pengekodan alamat menulis ke `sin_len` atau `sin6_len`; semasa penguraian, sahkan dahulu bahawa panjang mencukupi untuk merangkumi keluarga alamat dan variasi sepadan, kemudian baca medan.

### Penulisan TCP dan penghantaran fail

- Setelah ciri `tcp` diaktifkan, `MacDriver` melaksanakan `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` dan `tcp_shutdown`.
- `tcp_connect_with` memanggil `connectx` untuk menghantar paket pertama bersama SYN; apabila kernel menolaknya, ralat tersebut dilemparkan terus tanpa melalui percubaan semula `connect` biasa yang boleh menindih punca asal. Selepas sambungan asinkron selesai, `SO_ERROR` digunakan untuk membezakan antara kejayaan dan penolakan.
- Penghantaran dan penerimaan vektor menggunakan `readv` dan `writev`; `iovec` sehingga 16 diletak pada tumpuan, melebihi itu dipindah ke timbunan dan dihadkan oleh `IOV_MAX`. `tcp_send_zc` tiada laluan salinan sifar di Darwin, sama seperti `tcp_send`.
- `tcp_recv_managed` membaca petunjuk bait yang dibawa oleh peristiwa kesiapan; jika perlu, gunakan `FIONREAD` dan satu `MSG_PEEK` untuk mengesahkan semula, kemudian pinjam blok kolam saiz minimum mengikut petunjuk; jika petunjuk meleset, kembalikan blok kolam dan tidur semula.
- Apabila `fs` dan `tcp` diaktifkan serentak, `MacDriver::send_file_fd` mengekalkan titik masuk pemegang mentah dan di dalamnya memajukan kepada rangka kongsi `send_file_range`; `SendFileDriver::send_file_raw` pula menghuraikan pemegang fail kepada pemegang sebelum melalui titik masuk yang sama. Pengesahan, pengelakan bit boleh tulis dan pengelasan ralat dilakukan dalam hio_reactor; crate ini hanya melakukan satu `sendfile`: menyerahkan baki data dalam satu kali (`SendFileHost::TRANSFER_MAX` ialah `u64::MAX`). Darwin juga menulis semula bilangan bait yang telah dipajukan apabila berlaku `EAGAIN` atau gangguan isyarat; nilai ini dijadikan jumlah kemajuan langkah semasa dan diserahkan kepada rangka.
- Panjang sifar mengembalikan `Ok(0)` sebelum dipotong: `sendfile` akan menafsirkannya sebagai penghantaran ke hujung fail. Apabila panjang lebih besar daripada sifar, ofset yang melebihi had `off_t` melaporkan `InvalidInput`; julat dipotong pada `off_t::MAX` dan tidak akan melingkar menjadi ofset negatif. Selepas setiap penantian, pemegang sasaran dihuraikan semula; pemegang yang telah ditutup mengembalikan `EBADF` sebelum panggilan kernel dibuat.

### Pemprosesan batch UDP dan ECN

Ciri `udp` perlu diaktifkan.

- `MacDriver` melaksanakan `UdpDriver`, merangkumi konfigurasi segerak (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), penghantaran dan penerimaan paket tunggal serta berkelompok secara asinkron (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) serta laluan pantas bukan segerak (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Had maksimum bagi satu kelompok ditentukan oleh kapasiti kelompok. `recvmsg_x` dan `sendmsg_x` menggunakan `dlsym(RTLD_DEFAULT, ...)` untuk menghuraikan simbol sekali sahaja semasa penggunaan pertama dalam bebenang gelung masing-masing, kemudian menyimpannya dalam unit tempatan bebenang; oleh itu, titik masuk berkelompok tidak membaca nilai atomik. Jika simbol tiada atau mengembalikan `ENOSYS`, `ENOTSUP` atau `EOPNOTSUPP`, ia akan beralih kembali kepada `recvmsg` dan `sendmsg` untuk setiap paket. Binaan nyahpepijat boleh menetapkan `HIO_MAC_UDP_NO_MSG_X` untuk memaksa penggunaan laluan sandaran; pemboleh ubah dan simbol tersebut dibaca sekali mengikut bebenang gelung.
- `udp_send_connected` dan `try_send_connected` mengetepikan alamat destinasi pada soket yang telah bersambung untuk mengelakkan XNU menolaknya dengan `EISCONN` apabila alamat dinyatakan secara eksplisit; `udp_recv_connected` dan `try_recv_connected` mengetepikan alamat sumber dan hanya mengembalikan bilangan bait, selaras dengan semantik bersambung kernel.
- `MsghdrX` diisytihar mengikut `struct msghdr_x` XNU; penegasan masa penterjemah menetapkan setiap anjakan medan `msghdr` awam serta saiz dan selari keseluruhan terikat kepada struktur tersebut.
- Hujung penerima membaca kelas trafik setiap pakej melalui `IP_RECVTOS` atau `IPV6_RECVTCLASS`, mengambil dua bit bawah sebagai kod ECN; `set_tos_ecn` menulis ke `IP_TOS` dan `IPV6_TCLASS` masing-masing.
- Penghantaran batch soket tersambung dahulu baca pihak lawan dengan `getpeername` dan bandingkan pakej demi pakej; jika tidak sepadan, laporkan `EISCONN`, untuk mengelak `sendmsg_x` senyap-senyap mengabaikan alamat destinasi di laluan pantas sambungan.
- `set_gro` menerima permintaan tetapi tidak melaksanakan penggabungan; `gso_max_seg` mengembalikan 1; `udp_send_gso` menyerahkan setiap segmen sebagai datum bebas kepada panggilan batch.

### Soket domain Unix

Ciri `uds` perlu diaktifkan.

- `MacDriver` melaksanakan `UdsDriver`, menyediakan `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` dan `uds_shutdown`.
- Laluan mesti menjadi laluan sistem fail bukan kosong: nama abstrak dengan bait pertama NUL ditolak, NUL dalaman dan laluan termasuk NUL akhir yang tidak muat dalam panjang `sun_path` turut memberi ralat; semasa pengekodan, tulis `sun_len`, panjang merangkumi keluarga alamat, laluan dan NUL akhir.
- Apabila `uds_bind` bertemu `EADDRINUSE`, sambung laluan itu dengan sonda datum dahulu: hanya item usang yang masih fail soket dan mengembalikan `ECONNREFUSED` akan dipadamkan dan dicuba semula; pemerhati aktif, fail biasa, direktori dan pautan simbolik dikekalkan seperti sedia.

### Pelepasan tertunda pemegang

- Apabila pemegang untuk pemantauan direktori dan pemantauan pemasangan dipinjam dalam keadaan gelung, pemusnahnya akan menyerahkan slot dan pemegang kepada `hio_slab::DeferQueue` tempatan bebenang, dan ia akan ditutup pada pusingan `submit_wait` seterusnya; pemegang dikekalkan terbuka sehingga `EV_DELETE` selesai bagi mengelakkan pemantauan baharu yang menggunakan semula simbol pemegang yang sama daripada dipadamkan.
- Apabila `MacSignal` dipinjam dalam keadaan gelung, pemusnahnya akan menolak slot dan penanda generasi ke dalam barisan tertunda tempatan bebenang; pusingan `submit_wait` seterusnya akan melengkapkan pelepasan slot, `EV_DELETE` dan pengurangan kiraan arm peringkat proses. Apabila gelung ditutup, sebarang entri yang masih tertinggal dalam barisan bagi gelung semasa akan dibuang terus, kerana penutupan telah pun melepaskan semuanya secara seragam.
- Apabila barisan pelepasan soket kosong, penurunan rujukan lemah dan perbandingan pemilik dilangkau; pusingan rehat tidak lagi menanggung overhead ini.
- `MacDirWatch` hanya menjana peristiwa kotor peringkat direktori (`name` kosong, sifar peruntukan heap); pihak pemanggil bekerjasama dengan `FsBulkDirDriver` untuk mengimbas semula; `EVFILT_VNODE` XNU tidak menyediakan nama fail anak, oleh itu pemegang tidak menyimpan laluan, dan tidak membawa status petikan. Apabila hanya melanggan `RENAME`, langgan juga `NOTE_WRITE` pada direktori; penamaan semula entri dalam direktori dengan itu menghasilkan satu gesaan imbasan semula `RenameTo` dengan nama kosong.
- `getfsstat` bagi jadual pemasangan dan `pathconf` bagi setiap titik pemasangan semuanya diserahkan kepada `MacDriver::fs_pool`; panggilan penyekat pada pemasangan rangkaian atau volum luaran yang hibernasi tidak akan menyekat bebenang gelung peristiwa.
- Pemantauan pemasangan mendaftar `EVFILT_FS` terlebih dahulu dalam `mount_watch_open`; `mount_watch_next` kali pertama hanya membina garis dasar; selepas itu, setiap pusingan membersihkan `dirty` dahulu, kemudian mengambil petikan baharu untuk menggabungkan perbezaan, dan hanya menggantung jika tiada perubahan. Notifikasi yang tiba semasa tempoh petikan akan membangunkan pusingan seterusnya serta-merta dan tidak akan ditelan. Tunggu serentak pada pemegang yang sama diberi nombor petikan mengikut urutan penyerahan; petikan lama yang dipulihkan selepas petikan dikemas kini akan dibuang, dan garis dasar tidak akan dimundurkan.
- Tunggu direktori mendaftar waker mengikut token tunggu: tunggu pertama dilakukan secara dalam talian; hanya apabila berlaku persaingan barulah `GenSlab<Waker>` digunakan secara malas. Pembatalan hanya membuang pendaftaran sendiri; apabila peristiwa membangunkan, semua tunggu yang masih hidup dibangunkan, manakala `pending` tetap hanya diambil oleh satu penunggu; slot tunggu pemasangan mendaftar `WaitSet` mengikut penunggu; tunggu serentak dan pembatalan hanya membuang pendaftaran sendiri.
- `dir_watch_close` dan `mount_watch_close` mengesahkan pemilik pemegang; panggilan merentas `MacDriver` mengembalikan `InvalidInput`; pemegang yang telah digunakan masih dilepaskan oleh gelung pemiliknya semasa pemusnahan.

### Operasi fail dan kolam disk

Ciri `fs` atau `watch` perlu diaktifkan; pengimbasan direktori dan jadual pemasangan bagi `watch` menggunakan semula kumpulan cakera yang sama.

- `MacFile` menyediakan `raw_fd`, `AsRawFd` dan `Debug`. Penerang disimpan sebagai `Rc<OwnedFd>`; operasi yang sedang berjalan memegang salinan sendiri; selepas masa depan dibatalkan dan pemegang dibuang, masih ditutup oleh pemegang terakhir.
- `hio_fsblock::FsPool` dimulakan pada permintaan oleh `MacDriver::fs_pool`. `submit` mengembalikan `FsFuture`, `submit_batch` mengembalikan `Vec<FsFuture<R>>` mengikut urutan input, semua keluaran ialah `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` dan `worker_qos` untuk pemerhatian.
- `FsOp` menyediakan `nop`, `callback`, serta pembina tidak selamat `read_at` dan `write_at` yang memerlukan pemanggil memastikan penerang dan tampung masih hidup. Apabila masa depan dibuang awal, pintasan mengikut tanda pembatalan slot gelang; beban yang ditinggalkan berlabuh di sisi slot dan dibebaskan oleh thread teras semasa pengurasan peristiwa selesai.
- Antara teras dan thread pekerja terdapat dua gelang pengeluar tunggal pengguna tunggal 256 slot; setiap indeks menempati satu baris cache 128 bait; thread pekerja sebelum tidur dan thread teras sebelum menolok bel semuanya melaksanakan pagar `SeqCst`, untuk mengelak susun atur semula storan dan muat di ARM64 menyebabkan kehilangan pengaktifan. Thread pekerja menangkap panic operasi dan menerbitkan selesai ralat, untuk mengelak slot gelang hilang selama-lamanya.
- `MacDriver` melaksanakan `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` lalai, serta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin tiada `O_DIRECT`; `Cap::direct_io` benar, dan pada buka `F_NOCACHE` menutup cache penampan seragam bagi deskriptor itu; menolak petanda ini menyebabkan kegagalan buka; `no_cache` hanya usaha terbaik untuk menutup cache. Baca dan tulis biasa diserahkan kepada benang pekerja melalui `pread` dan `pwrite` masing-masing, panjang tunggal tidak melebihi `i32::MAX`; pegangan dengan `O_APPEND` bertukar kepada `write`, kerana XNU membuang semantik ganding pada `pwrite`.
- `SyncMode::Data` dan `SyncMode::Barrier` bagi `file_sync` menggunakan `F_BARRIERFSYNC`; `SyncMode::Full` menggunakan `F_FULLFSYNC`; jika volume tidak menyokong perintah sepadan, turun ke `fsync`. `fs_sync_dir` membuka direktori dengan `O_DIRECTORY` kemudian laksanakan `F_FULLFSYNC`.
- `file_alloc` dahulu membundarkan `[off, off + len)` ke luar kepada `io_align`, kemudian menggunakan `F_PREALLOCATE` dan `F_PEOFPOSMODE` untuk menyimpan hingga ke hujung sasaran; kesinambungan diperlukan dahulu, dan pada kegagalan kesinambungan dibuang dan dicuba semula; jika pembundaran akan melebihi `i64::MAX` selang asal dikekalkan untuk pemeriksaan selang menentukan, permintaan yang asal sudah di luar batasan mengembalikan input tidak sah, tiada gelung balik.
- Deskriptor yang dibuka melalui `F_NOCACHE` tidak melalui cache seragam; penampan baca/tulis dan selang fail harus jatuh pada sempadan `io_align`; sisi penampan dijamin oleh `hio_buf::AlignedBuf`, dan `file_advise` menggunakan `F_RDAHEAD` untuk togol prabaca berurutan, `Advise::DontNeed` memulihkan terus.

### Pembinaan silang bukan macOS

Pada sasaran non-macOS, modul pemandu, rangkaian dan fail tidak dikompilasi, dan modul `platform` tidak wujud; crate hanya mengekalkan modul akar kosong. Ruang kerja atas dengan itu dapat melengkapkan kompilasi dan pemeriksaan rentas platform pada Linux, Windows, dsb.

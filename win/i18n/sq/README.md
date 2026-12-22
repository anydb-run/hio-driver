[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Backend-i i Windows-it për runtime-in hio, i synuar për toolchain-in MSVC dhe i implementuar drejtpërdrejt mbi portet e përfundimit dhe `IoRing`-un e Windows 11, i ofron ciklit të ekzekutimit me një thread topologjinë e grupeve të procesorëve, zgjim ndërmjet thread-ëve dhe primitive për TCP, UDP, socket-e të domenit Unix dhe skedarë.

Portet e përfundimit të Windows-it nuk dallojnë llojet e ngjarjeve dhe një pritje e vetme mund të mbledhë njëkohësisht disa regjistrime përfundimi. `hio_win` krijon për çdo cikël një port privat me konkurrencë 1 dhe përqendron dorëzimin, mbledhjen dhe zgjimin në të njëjtin thread; kur ka më shumë se 64 procesorë logjikë, afiniteti kodifikohet sipas grupit të procesorëve. Në Windows 11, shtresa e skedarëve përfshin ngjarjet e përfundimit të `IoRing` në të njëjtin port përmes `NtAssociateWaitCompletionPacket`, ndërsa kernelët e vjetër dhe operacionet e pambështetura kthehen te Overlapped.

## Veçoritë kryesore

- Grupe të shumta procesorësh: `WinTopo` lexon bërthamat e procesorëve, nyjet NUMA dhe afinitetin e grupeve përmes `GetLogicalProcessorInformationEx` dhe filtron procesorët që nuk janë të disponueshëm për procesin me `GetProcessGroupAffinity`; identifikuesi i CPU-së kodifikohet si `numri i grupit << 6 | biti brenda grupit`, ndërsa gjatë vendosjes thirret `SetThreadGroupAffinity`.
- Slot-e përfundimi pa alokime: çdo operacion në ekzekutim zë një slot 64-bajtsh, të rreshtuar sipas linjës së cache-it, 32 bajtët e parë të të cilit mbulojnë saktësisht `OVERLAPPED`-in 64-bitësh, ndërsa adresa e kthyer nga kerneli është adresa e slot-it; një cache i adresave bazë të faqeve 4KB e zgjidh adresën përsëri në slot, ndërsa adresat e huaja ose të vjetruara hidhen drejtpërdrejt pa u dereferencuar. Një thirrje `GetQueuedCompletionStatusEx` mbledh më së shumti 256 regjistrime.
- Zgjim pa thirrje sistemi: `WinWake` koordinon dërguesin dhe ciklin e destinacionit me një flamur të përbashkët me tre gjendje: në ekzekutim, i njoftuar dhe joaktiv; kur cikli i destinacionit po ekzekutohet ose ka tashmë një njoftim në pritje, ndryshohet vetëm flamuri atomik, ndërsa `PostQueuedCompletionStatus` përdoret për të postuar një regjistrim zgjimi vetëm pasi destinacioni të ketë kaluar në gjendje joaktive.
- Zgjidhje e vonuar e pointerëve të zgjerimeve: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg` dhe `WSASendMsg` kërkohen sipas familjes së adresave vetëm një herë brenda secilit cikël dhe rezultati ruhet në cache, përfshirë edhe dështimet. Gjatë inicializimit, familjet e adresave provohen me `XP1_IFS_HANDLES` dhe, kur mbështeten, caktohen `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` dhe `FILE_SKIP_SET_EVENT_ON_HANDLE`, kështu që përfundimet sinkrone nuk postojnë më regjistrime.
- Marrje e menaxhuar: `tcp_recv_managed` fillimisht pret që të ketë të dhëna për lexim me një `WSARecv` zero bajtësh, pa zënë buffer; më pas lexon numrin e bajtëve të disponueshëm me `FIONREAD`, huazon klasën më të afërt të madhësisë sipas sugjerimit dhe i lexon të dhënat me një operacion të vetëm.
- Segmentimi dhe bashkimi i UDP-së: `UDP_SEND_MSG_SIZE` ofron segmentim në anën e dërgimit (USO), me më së shumti 512 segmente për operacion dhe një kufi ngarkese prej 65507 bajtësh për IPv4 e 65487 bajtësh për IPv6; `UDP_RECV_MAX_COALESCED_SIZE` aktivizon bashkimin në anën e marrjes (URO), ndërsa `UDP_COALESCED_INFO` dhe klasa e trafikut dekodohen nga buffer-i i kontrollit të `WSAMSG` me verifikim të kufijve. Gjatë adoptimit të socket-it, `SIO_UDP_CONNRESET` çaktivizon raportimin e gabimeve ICMP për portë të paarritshme.
- Socket-e të domenit Unix: socket-et e rrjedhës `AF_UNIX`, të disponueshme që nga Windows 10, përdorin shtigje të kodifikuara në UTF-8 dhe të përfunduara me NUL, ndërsa refuzojnë shtigjet bosh, emrat abstraktë, NUL-et e brendshme dhe shtigjet tepër të gjata; para lidhjes, klienti lidhet me një adresë boshe trebajtëshe. Në rast të `WSAEADDRINUSE`, fshihet vetëm një skedar i vjetër socket-i që është ende pikë riparse-i dhe lidhja provuese e të cilit kthen `WSAECONNREFUSED`.
- Primitive për skedarë dhe direktori: `IoRing`-u i Windows 11 kryen leximet dhe shkrimet e pozicionuara si dhe flush-in, ndërsa shkrimet në fund të skedarit, operacionet me metatëdhëna dhe kernelët e vjetër përdorin Overlapped; thirrjet bllokuese, si hapja e shtigjeve me timeout, ndryshimi i gjatësisë dhe numërimi i direktoriave, i kalojnë `FsOffload`-it me një thread, i cili nis me përdorimin e parë. `TransmitFile` dërgon një interval skedari në socket, me një kufi prej 0x7FFF_FFFE bajtësh për operacion.

## Kushtëzimi nga veçoritë

| Emri i veçorisë | Aktivizon gjithashtu | Aftësi të reja |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Veçori e parazgjedhur bosh | Asnjë | `WinPlatform`、`WinDriver`、`WinWake`、`WinTopo`、`WinClock`、`mono_now_ns`、`AuxDrain`、`WinError` |
| `net` | Asnjë | `UnboundSock`、`WinSock`、`WinBufPool`、`WinManagedBuf` dhe implementimi i `NetDriver` |
| `tcp` | `net` | Implementimi i `TcpDriver`, krijimi i lidhjeve me `AcceptEx`/`ConnectEx`, dërgimi dhe marrja vektoriale si dhe marrja e menaxhuar e paketave |
| `udp` | `net` | Implementimi i `UdpDriver`, dërgimi dhe marrja në grupe prej 64 paketash, USO/URO dhe ECN |
| `uds` | `net` | Implementimi i `UdsDriver`, kodifikimi i shtigjeve `AF_UNIX` dhe rikuperimi i shtigjeve të vjetruara |
| `fs` | Asnjë | `WinFile`、`IoRingSummary`, implementimi i `FsDriver`, zbulimi i `IoRing` dhe `FsOffload` |
| `signal` | Asnjë | `WinSignal`, implementimi i `SignalDriver` dhe `simulate_ctrl_event` |

Kur aktivizohen njëkohësisht `fs` dhe `tcp`, `WinDriver` implementon gjithashtu `SendFileDriver` dhe ofron `send_file_handle` e `send_file_raw`, të cilët përdorin `TransmitFile` për të kryer transferimin nga skedari te socket-i.

## Struktura e skedarëve

- `src/lib.rs`: organizimi i moduleve, kushtëzimi nga veçoritë dhe eksportimet publike të rrënjës së crate-it.
- `src/error.rs`: `WinError` dhe konvertimi i tij në `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, tabela e slot-eve, cache-u i adresave të faqeve dhe mbledhja e përfundimeve nga porta e përfundimit.
- `src/topo.rs`: `WinTopo`, zbulimi i grupeve të procesorëve dhe i NUMA-s, `WinClock` dhe `mono_now_ns`.
- `src/wake.rs`: flamuri i zgjimit me tre gjendje dhe zgjimi me `PostQueuedCompletionStatus`, me implementimin e `WinWake`.
- `src/ioring.rs`: ngarkimi dinamik i `IoRing`, `IoRingBridge`, `IoRingSummary` dhe shoqërimi i paketave të pritjes së përfundimit.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, cache-u i zgjerimeve të Winsock dhe kodifikimi i adresave.
- `src/tcp.rs`: implementimi i `TcpDriver`, `AcceptEx`/`ConnectEx`, dërgimi dhe marrja vektoriale, marrja e menaxhuar e paketave dhe `TransmitFile`.
- `src/udp.rs`: implementimi i `UdpDriver`, dërgimi dhe marrja në grupe, mesazhet e kontrollit USO/URO dhe kthimi te dërgimi për secilën paketë.
- `src/uds.rs`: implementimi i `UdsDriver`, kodifikimi i adresave lokale dhe rikuperimi i shtigjeve të vjetruara.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` dhe primitivat e skedarëve Overlapped.
- `src/signal.rs`: abonimi në ngjarjet e konsolës dhe `WinSignal`.
- `examples/wake_cancel.rs`: demonstrim i zgjimit ndërmjet thread-ëve, kullotjes ndihmëse, dorëzimit të përgatitur dhe rikuperimit të burimeve joaktive.

## Përdorimi dhe ndërfaqet

Shembulli i plotë dhe i ekzekutueshëm më poshtë korrespondon me `examples/wake_cancel.rs`:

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

### Drajveri bazë dhe zgjimi ndërmjet thread-ëve

- `WinPlatform` implementon `Platform`, `probe_topo` kthen `WinTopo`, ndërsa `new_driver` krijon një `Rc<WinDriver>` të lidhur me thread-un aktual dhe një `WinWake` që mund të transferohet ndërmjet thread-ëve; si alternativë ekuivalente mund të përdoret `WinDriver::new`.
- `WinDriver` implementon `IoDriver`: `flush_submit` kullot fillimisht burimet ndihmëse dhe dërgesat e sinjaleve e, kur `fs` është aktivizuar, pastron edhe radhën unazore; `submit_wait(None)` pret një përfundim, zgjim ose sinjal, `Some(d)` kufizon kohëzgjatjen e pritjes, ndërsa kohëzgjatja zero kryen vetëm një mbledhje jobllokuese; `reclaim_idle` rikuperon faqet e slot-eve joaktive, ngarkesat jetime dhe hook-et e dobëta të vjetruara. Ofron gjithashtu `has_dirty_reclaim`, `raw_poll_handle` dhe `local_wake`.
- `WinDriver` përfshin `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` dhe `nop_with_buf`; me `net` të aktivizuar ofron gjithashtu `wsa_ext_query_cnt`.
- `AuxDrain::drain` kthen numrin e elementeve të përpunuara në këtë raund. `submit_wait` kullot burimet e regjistruara një herë para hyrjes në kernel dhe një herë pas kthimit, kështu që elementet e shtyra nga thread-u kryesor nuk duhet të presin një timer, ndërsa ato të shtyra nga thread-e të tjerë mbërrijnë bashkë me zgjimin.
- `WinWake` implementon `RemoteWake` dhe `wake` mund të thirret nga çdo thread. Pasi të mbyllet handle-i, thirrja bëhet një operacion bosh; kur cikli i destinacionit po ekzekutohet ose ka tashmë një njoftim në pritje, ndryshohet vetëm flamuri i përbashkët, ndërsa regjistrimi i zgjimit postohet vetëm kur destinacioni është joaktiv. `post_cnt` numëron postimet që hyjnë vërtet në kernel.

### Zbulimi i topologjisë dhe ora

- `WinTopo` implementon `Topology`, lexon bërthamat e procesorëve, nyjet NUMA dhe grupet e procesorëve, filtron sipas grupeve të disponueshme për procesin dhe rendit `allowed_cpu_li` sipas nyjës, bërthamës fizike dhe numrit. `pin_current` e lidh thread-un aktual përmes afinitetit të grupit, ndërsa `pin_verify` lexon përsëri numrin e grupit dhe maskën për verifikim.
- `WinClock` implementon `Clock` dhe si `now_ns` ashtu edhe `mono_now_ns` lexojnë numëruesin e performancës; frekuenca lexohet dhe ruhet në cache vetëm gjatë kërkesës së parë, ndërsa konvertimi përdor një vlerë të ndërmjetme 128-bitëshe për të shmangur overflow-in.
- Moduli `platform` ekziston vetëm në build-et për Windows dhe `IS_NATIVE` është gjithmonë i vërtetë.

### Socket-et e përgjithshme dhe buffer-at

Kërkohet aktivizimi i veçorisë `net`.

- `UnboundSock` enkapsulon një përshkrues që nuk i përket ende ndonjë cikli, implementon `AsRawSocket` dhe `AsSocket`, lejon inspektimin e familjes së protokollit dhe të llojit përmes `domain` e `sock_type` dhe mund të migrohet sipas vlerës ndërmjet thread-ëve.
- `WinSock` është një socket i adoptuar nga cikli dhe ofron `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` dhe `is_bound`, duke implementuar `AsRawSocket`; me `tcp` të aktivizuar implementon gjithashtu `AsKtlsFd`. Gjatë shkatërrimit, fillimisht anulohen të gjitha operacionet në ekzekutim të këtij handle-i dhe më pas mbyllet përshkruesi.
- `WinBufPool` ofron `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` dhe `mapped_byte_cnt`; `WinManagedBuf` ofron `len`, `cap`, `is_empty`, `class` dhe `as_slice`, si dhe implementon `Deref<[u8]>` e `AsRef<[u8]>`.
- `WinDriver` implementon `NetDriver` dhe ofron `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` e `sock_close`. Të gjithë socket-et hapen në modalitet overlapped dhe jo të trashëgueshëm e caktohen si jobllokues; gjatë adoptimit lidhen me portin e këtij cikli dhe, sipas `SockCfg`, zbatohen ripërdorimi i adresës, `TCP_NODELAY`, buffer-at e dërgimit e marrjes dhe `IPV6_V6ONLY`.

### Transporti TCP

- Me veçorinë `tcp` të aktivizuar, `WinDriver` implementon `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` dhe `tcp_shutdown`.
- `tcp_accept_unbound` pranon lidhje me `AcceptEx` dhe përshkruesi i ri hapet jashtë portit, kështu që mund të migrohet fillimisht në një bërthamë tjetër e më pas të adoptohet; `tcp_connect` dhe `tcp_connect_with` krijojnë lidhjen me `ConnectEx`, ndërsa i dyti dërgon paketën e parë bashkë me handshake-un.
- Dërgimi dhe marrja vektoriale përdorin deri në 16 `WSABUF` inline dhe kalojnë në heap kur tejkalohet ky kufi; `tcp_send_zc` është i njëjtë me `tcp_send`, sepse dërgimi overlapped nuk kopjon më buffer-in e thirrësit.
- `tcp_recv_managed` pret që të ketë të dhëna për lexim me një `WSARecv` zero bajtësh dhe, pasi lexon `FIONREAD`, huazon bllokun më të vogël të pool-it sipas sugjerimit; nëse të dhënat merren nga një lexues tjetër, blloku i kthehet pool-it dhe pritja rifillohet.
- Kur `fs` dhe `tcp` aktivizohen njëkohësisht, `WinDriver::send_file_handle` dhe `SendFileDriver::send_file_raw` transferojnë të dhënat në copëza me `TransmitFile`, me një kufi prej 0x7FFF_FFFE bajtësh për copëz; nëse skedari mbaron para kohe, kthehet numri i bajtëve të dërguar.

### Përpunimi në grupe dhe segmentimi i UDP-së

Kërkohet aktivizimi i veçorisë `udp`.

- `WinDriver` implementon `UdpDriver`, duke përfshirë konfigurimin sinkron (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), dërgimin dhe marrjen asinkrone të paketave teke ose në grupe (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) si dhe shtigjet e shpejta jobllokuese (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Kufiri për një grup është 64 datagrame, ndërsa dërgimi i segmentuar mbështet më së shumti 512 segmente. `gso_max_seg` lexon `UDP_SEND_MSG_SIZE` për të përcaktuar nëse ofruesi mbështet USO dhe, nëse e mbështet, kthen të gjithë buxhetin e ngarkesës, përndryshe kthen 1; gabimet për segmentim të pambështetur ose tejkalim të kufijve shkaktojnë automatikisht kthimin te dërgimi për secilën paketë.
- `set_gro` aktivizon ose çaktivizon bashkimin e marrjes përmes `UDP_RECV_MAX_COALESCED_SIZE`; ofruesit që nuk e mbështesin e injorojnë këtë cilësim. Buffer-i i kontrollit të mesazheve të marra verifikohet element për element sipas gjatësisë dhe offset-it, ndërsa dekodimi ndalet në rast cungimi ose dëmtimi.
- `set_tos_ecn` shkruan në `IP_TOS` për IPv4 dhe në `IPV6_TCLASS` për IPv6; ana e marrjes përdor dy bitët më të ulët të klasës së trafikut të bashkëngjitur përmes `IP_RECVTOS` ose `IPV6_RECVTCLASS` si codepoint ECN.
- Gjatë adoptimit të socket-it të datagrameve, `SIO_UDP_CONNRESET = FALSE` pengon që një portë ICMP e paarritshme të shfaqet si `WSAECONNRESET` në marrjet pasuese; aktivizohet gjithashtu `IP_RECVTOS`, ndërsa për IPv6 aktivizohen edhe `IPV6_RECVTCLASS` dhe `IP_RECVTOS`.

### Socket-et e domenit Unix

Kërkohet aktivizimi i veçorisë `uds`.

- `WinDriver` implementon `UdsDriver` dhe ofron `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`.
- Shtegu duhet të jetë një shteg sistemi skedarësh që mund të kodifikohet në UTF-8; refuzohen shtigjet bosh, emrat abstraktë me bajt të parë NUL, NUL-et e brendshme dhe gjatësitë që, bashkë me NUL-in përfundimtar, nuk futen në `sun_path`.
- Windows kërkon që socket-i i destinacionit të `ConnectEx` të ketë më parë një adresë lokale, prandaj klienti lidhet fillimisht me një adresë boshe trebajtëshe; për çdo pranim, `AcceptEx` rezervon hapësirën e plotë të ruajtjes së adresave për të dyja anët plus margjinën e kërkuar nga dokumentacioni.
- Kur `uds_bind` has `WSAEADDRINUSE`, e kontrollon atë element: riprovohet pas fshirjes vetëm nëse skedari i socket-it është ende pikë riparse-i dhe lidhja provuese kthen `WSAECONNREFUSED`; dëgjuesit aktivë, skedarët e zakonshëm, direktoritë dhe lidhjet simbolike lihen të paprekura.

### Operacionet me skedarë dhe dërgimi zero-copy

Kërkohet aktivizimi i veçorisë `fs`.

- `WinFile` implementon `AsRawHandle` dhe `Debug`. Handle-i ruhet si `Rc<OwnedHandle>` dhe çdo operacion në ekzekutim mban klonin e vet; edhe pasi future-i të anulohet dhe vlera të hidhet, mbyllja kryhet nga mbajtësi i fundit.
- `WinDriver` implementon `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, si dhe `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` e `fs_read_dir`.
- `file_read_at` dhe `file_write_at` dorëzohen në `IoRing` kur është i disponueshëm, ndërsa shkrimet në fund të skedarit dhe handle-at e pambështetur të skedarëve përdorin Overlapped; `file_sync` preferon flush-in e unazës dhe, në rast dështimi, i kalon operacionin `FsOffload`-it; `file_set_len` dhe `file_alloc` kryhen përmes `FileEndOfFileInfo` e `FileAllocationInfo` të `SetFileInformationByHandle`, ku i dyti vetëm zmadhon rezervimin pa e ngushtuar; `file_advise` nuk ndryshon të dhënat dhe kthen drejtpërdrejt sukses.
- `overlapped_read_at` dhe `overlapped_write_at` detyrojnë përdorimin e shtegut të portit të përfundimit, për të lehtësuar verifikimin e degëve të fallback-it edhe në kernele që mbështesin unazën. `fs_offload_pending_cnt` dhe `fs_offload_orphan_cnt` lejojnë vëzhgimin e detyrave të papërfunduara dhe të atyre të anuluara, por ende të pambledhura.
- `FsOffload` nis me thirrjen e parë bllokuese të skedarit dhe ekzekuton në një thread të vetëm hapjen, sinkronizimin, ndryshimin e gjatësisë, para-alokimin dhe operacionet me metatëdhëna e direktori; detyrat dërgohen përmes një kanali, ndërsa rezultati i përfundimit dhe një zgjim kthehen në cikël. Gjatë daljes nga cikli, fillimisht mbyllet kanali dhe më pas pritet përfundimi i thread-ut.
- `ioring_info` kthen `Option<IoRingSummary>`, ku `version`, `sq_size`, `cq_size`, si dhe `can_read`, `can_write`, `can_flush` e `can_cancel` përshkruajnë unazën aktuale; `ioring_sentinel_cnt` dhe `ioring_cqe_cnt` numërojnë regjistrimet e zgjimit dhe elementet e përfundimit. Kur unaza nuk është e disponueshme, të gjitha operacionet vazhdojnë të përdorin fallback-in Overlapped.

### Sinjalet e konsolës

Kërkohet aktivizimi i veçorisë `signal`.

- `WinSignal` është një handle abonimi për ngjarjet e konsolës dhe `WinDriver` implementon `SignalDriver`: `signal_supported` kthen `SignalSet::SHUTDOWN`, që mbulon ndërprerjen, daljen, mbylljen, çregjistrimin dhe terminimin (`CTRL_CLOSE_EVENT` mapohet në `SignalKind::Close`, ndërsa `SignalKind::Hangup` ofrohet vetëm nga Unix dhe këtu raportohet si i pambështetur); `signal_open` validon bashkësinë e kërkuar dhe `signal_next` pret dërgesën tjetër. Handle-i mban vetëm një referencë të dobët ndaj ciklit të vet dhe, pasi cikli të shkatërrohet, thirrjet kthejnë gabim; përdorimi i tij përmes drajverit të një cikli tjetër refuzohet, ndërsa `signal_close` e liron abonimin në mënyrë idempotente. Para hapjes së një handle-i të ri mblidhen dërgesat historike, kështu që ngjarjet nuk riprodhohen në të.

### Kompilimi i kryqëzuar për sisteme jo-Windows

Për target-e jo-Windows nuk kompilohen modulet e drajverëve, rrjetit, skedarëve dhe sinjaleve; eksportohen vetëm `WinError` dhe `From<WinError> for io::Error`, ndërsa moduli `platform` nuk ekziston. Kështu, workspace-i i nivelit të sipërm mund të kryejë kompilim dhe kontrolle ndërplatformore në mjedise si Linux dhe macOS.

[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Ang Windows backend ng hio runtime, na nakatuon sa MSVC toolchain, direktang nakabatay sa completion ports at Windows 11 `IoRing`, na nagbibigay sa single-core execution loop ng processor group topology, cross-thread wakeup, TCP, UDP, Unix domain sockets, at file primitives.

Ang completion port ng Windows ay hindi nag-iiba-iba ng uri ng event; ang isang pag-await ay maaaring ma-harvest nang sabay-sabay ang maraming completion records. Ang `hio_win` ay gumagawa ng private port na may concurrency na 1 para sa bawat loop, na nagko-converge ng submit, harvest, at wakeup sa iisang thread; kapag ang bilang ng logical processor ay higit sa 64, ang affinity ay kino-code ayon sa processor group. Sa layer ng file sa Windows 11, ang completion events ng `IoRing` ay isinasama sa iisang port sa pamamagitan ng `NtAssociateWaitCompletionPacket`; ang mga lumang kernel at hindi suportadong operasyon ay bumabalik sa Overlapped.

## Mga Pangunahing Katangian

- Multi-processor group: Ang `WinTopo` ay nagbabasa ng processor core, NUMA node, at group affinity sa pamamagitan ng `GetLogicalProcessorInformationEx`, at gumagamit ng `GetProcessGroupAffinity` upang i-filter ang mga processor na hindi magagamit ng proseso; ang pagkakakilanlan ng CPU ay kino-code bilang `group number << 6 | in-group bit`, at kapag nagpo-place, tinatawag ang `SetThreadGroupAffinity`.
- Zero-allocation completion slot: Bawat in-flight operation ay sumasakop sa isang 64-byte, cache-line-aligned slot, ang unang 32 byte ay eksaktong sumasakop sa 64-bit `OVERLAPPED`, ang address na ipinapadala ng kernel ay ang address ng slot; ang 4KB page base address cache ay nagre-resolve ng address pabalik sa slot, ang mga dayuhan o expired na address ay direktang tinatapon nang hindi ini-reference. Ang isang `GetQueuedCompletionStatusEx` ay maaaring ma-harvest ng hanggang 256 records.
- Wakeup na walang system call: Ang `WinWake` ay gumagamit ng tatlong-estado (running, notified, idle) na shared flag upang i-coordinate ang sender at target loop; kapag ang target loop ay running o may pending na notification, binabago lang ang atomic flag, at kapag ang target ay pumasok sa idle, gumamit ng `PostQueuedCompletionStatus` upang mag-post ng wakeup record.
- Lazy resolution ng extended pointer: Ang `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` ay lahat ay iniimbestigahan nang isang beses sa loob ng bawat loop ayon sa address family at kinakabit ang resulta, at kahit na magka-error, kinakabit pa rin. Sa initialization, natitikman ang bawat address family gamit ang `XP1_IFS_HANDLES`; kapag suportado, itinakda ang `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` at `FILE_SKIP_SET_EVENT_ON_HANDLE`, ang synchronous completion ay hindi na nagpo-post ng record.
- Managed receive: Ang `tcp_recv_managed` ay unang naghihintay ng readable gamit ang zero-byte `WSARecv`, hindi sumasakop ng buffer; pagkatapos ay gumagamit ng `FIONREAD` upang basahin ang bilang ng readable bytes, kumukuha ng pinakamalapit na size class ayon sa hint, at pagkatapos ay isang beses na nagbabasa.
- UDP segmentation at coalescing: Ang `UDP_SEND_MSG_SIZE` ay nagbibigay ng transmit-side segmentation (USO), hanggang 512 segments sa isang pagkakataon, ang IPv4 payload limit ay 65507 bytes, ang IPv6 ay 65487 bytes; ang `UDP_RECV_MAX_COALESCED_SIZE` ay nagbubukas ng receive-side coalescing (URO), ang `UDP_COALESCED_INFO` at traffic class ay dinedecode mula sa `WSAMSG` control buffer na may boundary validation. Kapag ina-adopt ang socket, ang pag-report ng ICMP port unreachable error ay pinipigilan gamit ang `SIO_UDP_CONNRESET`.
- Unix domain socket: `AF_UNIX` streaming socket mula sa Windows 10, ang path ay kino-code bilang UTF-8 at may NUL terminator, tinatanggi ang empty path, abstract names, internal NUL, at sobrang haba ng path; ang client ay unang nagbe-bind ng three-byte empty address bago mag-connect. Kapag `WSAEADDRINUSE`, tinatanggal lamang ang stale socket file na nananatiling reparse point at ang probe connection ay returning `WSAECONNREFUSED`.
- File at directory primitives: Ang `IoRing` ng Windows 11 ay sumasakop sa positional read/write at flush, ang append write, metadata operations, at mga lumang kernel ay gumagamit ng Overlapped; ang blocking calls tulad ng open timeout path, write length, at directory enumeration ay ibinibigay sa single-threaded `FsOffload` na inilunsad sa unang paggamit. Ang `TransmitFile` ay nagpapadala ng file range sa socket, ang limitasyon sa isang pagkakataon ay 0x7FFF_FFFE bytes.

## Feature Gating

| Pangalan ng Feature     | Kasamang Pag-enable | Bagong Kakayahan                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Default na walang feature | Wala       | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Wala       | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver` implementation                       |
| `tcp`      | `net`    | `TcpDriver` implementation, `AcceptEx`/`ConnectEx` connection establishment, vector send/receive, managed receive                                   |
| `udp`      | `net`    | `UdpDriver` implementation, 64-packet batch send/receive, USO/URO, ECN                                                     |
| `uds`      | `net`    | `UdsDriver` implementation, `AF_UNIX` path encoding at stale path reclamation                                                  |
| `fs`       | Wala       | `WinFile`, `IoRingSummary`, `FsDriver` implementation, `IoRing` detection at `FsOffload`                            |
| `signal`   | Wala       | `WinSignal`, `SignalDriver` implementation, `simulate_ctrl_event`                                             |

Kapag sabay na binuksan ang `fs` at `tcp`, ang `WinDriver` ay karagdagang nag-implement ng `SendFileDriver`, at nagbibigay ng `send_file_handle` at `send_file_raw`, na gumagamit ng `TransmitFile` upang kumpletuhin ang paglilipat ng file sa socket.

## Layout ng File

- `src/lib.rs`: Organization ng module, feature gating, at crate root public exports.
- `src/error.rs`: `WinError` at conversion sa `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, slot table, page address cache, at completion port harvesting.
- `src/topo.rs`: `WinTopo`, processor group at NUMA detection, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: Three-state wakefulness flag at `PostQueuedCompletionStatus` wakeup, implementing `WinWake`.
- `src/ioring.rs`: `IoRing` dynamic loading, `IoRingBridge`, `IoRingSummary`, at association ng wait completion packet.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock extension cache, at address encoding.
- `src/tcp.rs`: `TcpDriver` implementation, `AcceptEx`/`ConnectEx`, vector send/receive, managed receive, at `TransmitFile`.
- `src/udp.rs`: `UdpDriver` implementation, batch send/receive, USO/URO control messages, at per-packet fallback.
- `src/uds.rs`: `UdsDriver` implementation, local address encoding, at stale path reclamation.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload`, at Overlapped file primitives.
- `src/signal.rs`: Console event subscription at `WinSignal`.
- `examples/wake_cancel.rs`: Cross-thread wakeup, auxiliary draining, staged submission, at idle reclamation demo.

## Paggamit at Interface

Ang sumusunod na kumpletong runnable example ay tumutugma sa `examples/wake_cancel.rs`:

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

### Basic Driver at Cross-thread Wakeup

- Ang `WinPlatform` ay nag-implement ng `Platform`, ang `probe_topo` ay nagbabalik ng `WinTopo`, ang `new_driver` ay gumagawa ng `Rc<WinDriver>` na naka-bind sa kasalukuyang thread at `WinWake` na maaaring ilipat sa pagitan ng mga thread; ang `WinDriver::new` ay katumbas na magagamit.
- Ang `WinDriver` ay nag-implement ng `IoDriver`: Ang `flush_submit` ay unang nag-drains ng auxiliary sources at signal posts, kapag binuksan ang `fs`, pagkatapos ay nag-flush ng ring queue; ang `submit_wait(None)` ay nag-await ng completion, wakeup, o signal, ang `Some(d)` ay naglilimita ng tagal ng pag-await, ang zero duration ay gumagawa lamang ng isang non-blocking harvest; ang `reclaim_idle` ay nagre-reclaim ng idle slot pages, orphan payloads, at expired weak hooks; nagbibigay din ng `has_dirty_reclaim`, `raw_poll_handle`, at `local_wake`.
- Ang `WinDriver` ay may `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop`, at `nop_with_buf`; kapag binuksan ang `net`, nagbibigay ng `wsa_ext_query_cnt`.
- Ang `AuxDrain::drain` ay nagbabalik ng bilang ng mga entry na naproseso sa round na ito. Ang `submit_wait` ay nag-drains ng isang beses ng mga rehistradong sources bago pumasok sa kernel at pagkatapos mag-return, kaya ang mga entry na itinurok ng core thread ay hindi na kailangang mag-wait sa timer, ang mga entry na itinurok ng ibang thread ay dumarating kasama ng wakeup.
- Ang `WinWake` ay nag-implement ng `RemoteWake`, ang `wake` ay maaaring tawagin sa anumang thread. Pagkatapos ma-close ang handle, ang tawag ay nagiging no-op; kapag ang target loop ay running o may pending na notification, binabago lang ang shared flag, at kapag ang target ay idle, nagpo-post lamang ng wakeup record. Ang `post_cnt` ay nagbibilang ng aktwal na bilang ng mga post na pumasok sa kernel.

### Topology Detection at Clock

- Ang `WinTopo` ay nag-implement ng `Topology`, nagbabasa ng processor core, NUMA node, at processor group, nagfi-filter ayon sa mga group na magagamit ng proseso, at nag-o-order ng `allowed_cpu_li` ayon sa node, physical core, at number. Ang `pin_current` ay nagbi-bind sa kasalukuyang thread gamit ang group affinity, ang `pin_verify` ay nagbabasa pabalik ng group number at nagva-validate ng mask.
- Ang `WinClock` ay nag-implement ng `Clock`, ang `now_ns` at `mono_now_ns` ay parehong nagbabasa ng performance counter; ang frequency ay binabasa at kinakabit lamang sa unang query, ang conversion ay gumagamit ng 128-bit intermediate value upang maiwasan ang overflow.
- Ang `platform` module ay umiiral lamang sa Windows build, ang `IS_NATIVE` ay palaging true.

### Generic Sockets at Buffers

Kailangang i-enable ang `net` feature.

- Ang `UnboundSock` ay nagbabalot sa descriptor na hindi pa natatalaga sa isang loop, nag-implement ng `AsRawSocket` at `AsSocket`, maaaring tingnan ang protocol family at type gamit ang `domain`, `sock_type`, at maaaring ilipat sa pagitan ng mga thread sa pamamagitan ng value.
- Ang `WinSock` ay isang socket na inamp ng loop, nagbibigay ng `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success`, at `is_bound`, nag-implement ng `AsRawSocket`; kapag binuksan ang `tcp`, karagdagang nag-implement ng `AsKtlsFd`. Sa destructor, unang binabawas ang lahat ng in-flight operations ng handle, pagkatapos ay isinasara ang descriptor.
- Ang `WinBufPool` ay nagbibigay ng `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt`, at `mapped_byte_cnt`; ang `WinManagedBuf` ay nagbibigay ng `len`, `cap`, `is_empty`, `class`, `as_slice`, at nag-implement ng `Deref<[u8]>` at `AsRef<[u8]>`.
- Ang `WinDriver` ay nag-implement ng `NetDriver`, nagbibigay ng `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, at `sock_close`. Ang lahat ng socket ay binubuksan sa overlapped, non-inheritable na paraan at itinakda bilang non-blocking; kapag ina-adopt, naka-bind sa port ng loop, at ayon sa `SockCfg` ay inilalapat ang address reuse, `TCP_NODELAY`, send/receive buffer, at `IPV6_V6ONLY`.

### TCP Transport

- Pagkatapos i-enable ang `tcp` feature, ang `WinDriver` ay nag-implement ng `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec`, at `tcp_shutdown`.
- Ang `tcp_accept_unbound` ay nagre-receive gamit ang `AcceptEx`, ang bagong descriptor ay binubuksan sa labas ng port, maaaring unang ilipat sa ibang core bago i-adopt; ang `tcp_connect` at `tcp_connect_with` ay gumagawa ng connection gamit ang `ConnectEx`, ang huli ay nagpapadala ng unang packet kasama ng handshake.
- Ang vector send/receive ay may hangganan na 16 inline `WSABUF`, pagkatapos lumampas, inilipat sa heap; ang `tcp_send_zc` ay kapareho ng `tcp_send`, ang overlapped send mismo ay hindi na kumukopya ng caller buffer.
- Ang `tcp_recv_managed` ay nag-await ng readable gamit ang zero-byte `WSARecv`, pagkatapos basahin ang `FIONREAD`, kumukuha ng pool block na may pinakamaliit na sukat ayon sa hint; kapag ang data ay kinuha ng ibang reader, ibinabalik ang pool block at nag-await muli.
- Kapag sabay na binuksan ang `fs` at `tcp`, ang `WinDriver::send_file_handle` at `SendFileDriver::send_file_raw` ay gumagamit ng `TransmitFile` para sa chunked transfer, ang upper limit ng isang chunk ay 0x7FFF_FFFE bytes; kapag ang file ay nagtapos nang maaga, nagbabalik ng bilang ng mga byte na naipadala.

### UDP Batch Processing at Segmentation

Kailangang i-enable ang `udp` feature.

- Ang `WinDriver` ay nag-implement ng `UdpDriver`, na naglalaman ng synchronous configuration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynchronous single-packet at batch send/receive (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), at non-blocking fast path (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Ang upper limit ng isang batch ay 64 datagram, ang segmented send ay hanggang 512 segments. Ang `gso_max_seg` ay nagbabasa ng `UDP_SEND_MSG_SIZE` upang matukoy kung sinusuportahan ng provider ang USO, kapag suportado, nagbabalik ng buong payload budget, kung hindi, nagbabalik ng 1; ang error na hindi sumusuporta sa segmentation o lumampas sa limitasyon ay awtomatikong bumabalik sa per-packet send.
- Ang `set_gro` ay nagbubukas/nagsasara ng receive coalescing gamit ang `UDP_RECV_MAX_COALESCED_SIZE`; ang mga provider na hindi magagamit ay ignore ang setting na ito. Ang control buffer ng receive message ay vina-validate bawat entry ayon sa length at offset, kapag na-truncate o nasira, pinahinto ang decoding.
- Ang `set_tos_ecn` ay nagsusulat ng `IP_TOS` para sa IPv4, `IPV6_TCLASS` para sa IPv6; ang receiving end ay kumukuha ng dalawang lowest bit mula sa traffic class na naka-attach sa `IP_RECVTOS` o `IPV6_RECVTCLASS` bilang ECN codepoint.
- Ang datagram socket ay, kapag ina-adopt, ay gumagamit ng `SIO_UDP_CONNRESET = FALSE` upang pigilan ang ICMP port unreachable na magpakita bilang `WSAECONNRESET` sa mga susunod na receive; sabay na binubuksan ang `IP_RECVTOS`, para sa IPv6, karagdagang binubuksan ang `IPV6_RECVTCLASS` at `IP_RECVTOS`.

### Unix Domain Sockets

Kailangang i-enable ang `uds` feature.

- Ang `WinDriver` ay nag-implement ng `UdsDriver`, nagbibigay ng `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send`, at `uds_shutdown`.
- Ang path ay dapat na filesystem path na maaaring i-encode bilang UTF-8; ang empty path, abstract name na ang unang byte ay NUL, internal NUL, at ang haba na kasama ang trailing NUL ay hindi makapasok sa `sun_path` ay lahat tinatanggi.
- Ang Windows ay nangangailangan na ang target socket ng `ConnectEx` ay may local address muna, kaya ang client ay unang nagbe-bind ng three-byte empty address; ang `AcceptEx` ay nagre-reserve ng kumpletong address storage para sa magkabilang panig at ang margin na kinakailangan ng documentation sa bawat receive.
- Kapag ang `uds_bind` ay nakatagpo ng `WSAEADDRINUSE`, sinuri nito ang entry: tanging ang socket file na nananatiling reparse point at ang probe connection ay nagbabalik ng `WSAECONNREFUSED` ang tatanggalin bago subukang muli; ang aktibong listener, ordinaryong file, directory, at symbolic link ay nananatiling hindi nababago.

### File Operations at Zero-copy Send

Kailangang i-enable ang `fs` feature.

- Ang `WinFile` ay nag-implement ng `AsRawHandle` at `Debug`. Ang handle ay itinatago bilang `Rc<OwnedHandle>`, bawat in-flight operation ay may sariling clone, pagkatapos ma-cancel ang future at ma-discard ang value, isinasara pa rin ng huling holder.
- Ang `WinDriver` ay nag-implement ng `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, at `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Ang `file_read_at` at `file_write_at` ay sinusumite sa `IoRing` kapag magagamit, ang append write at hindi suportadong file handle ay gumagamit ng Overlapped; ang `file_sync` ay mas pinipili ang ring flush, pagkatapos ng error, ibinibigay sa `FsOffload`; ang `file_set_len` at `file_alloc` ay kinukumpleto gamit ang `FileEndOfFileInfo` at `FileAllocationInfo` ng `SetFileInformationByHandle`, ang huli ay nagpapalawak lamang ng reservation nang hindi nagpapaliit; ang `file_advise` ay hindi nagbabago ng data, direktang nagbabalik ng success.
- Ang `overlapped_read_at` at `overlapped_write_at` ay pinipilit na gamitin ang completion port path, upang maging madali ang pag-pin ng fallback branch sa kernel na sumusuporta sa ring para sa validation. Ang `fs_offload_pending_cnt` at `fs_offload_orphan_cnt` ay nagbabantay sa mga hindi kumpletong at na-cancel ngunit hindi na-harvest na task.
- Ang `FsOffload` ay inilunsad sa unang blocking file call, single-threaded na gumagawa ng open, sync, change length, preallocate, metadata, at directory operations; ang mga task ay dumarating sa pamamagitan ng channel, ang completion result at isang wakeup ay nagbabalik sa loop, kapag ang loop ay humihinto, unang isinasara ang channel pagkatapos ay nag-await ng pagtatapos ng thread.
- Ang `ioring_info` ay nagbabalik ng `Option<IoRingSummary>`, kung saan ang `version`, `sq_size`, `cq_size`, at `can_read`, `can_write`, `can_flush`, `can_cancel` ay naglalarawan sa kasalukuyang ring; ang `ioring_sentinel_cnt` at `ioring_cqe_cnt` ay nagbibilang ng wakeup records at completion entries. Kapag ang ring ay hindi magagamit, ang lahat ng operasyon ay nananatiling Overlapped fallback.

### Console Signals

Kailangang i-enable ang `signal` feature.

- Ang `WinSignal` ay isang console event subscription handle, ang `WinDriver` ay nag-implement ng `SignalDriver`: ang `signal_supported` ay nagbabalik ng `SignalSet::SHUTDOWN`, sumasakop sa interrupt, exit, close, logoff, at terminate (ang `CTRL_CLOSE_EVENT` ay na-map sa `SignalKind::Close`, ang `SignalKind::Hangup` ay ibinibigay lamang ng Unix, dito ay nagbabalik ng hindi suportado); ang `signal_open` ay vina-validate ang hinihinging set, ang `signal_next` ay nag-await ng susunod na post. Ang handle ay mahinang nagre-reference lamang sa loop na pag-aari nito, pagkatapos mawasak ang loop, ang tawag ay nagbabalik ng error; ang paggamit ng handle sa pamamagitan ng driver ng ibang loop ay tinatanggi, ang `signal_close` ay idempotent na naglalabas ng subscription. Bago magbukas ng bagong handle, unang na-harvest ang mga history post, ang mga event ay hindi na ilalathala muli dito.

### Non-Windows Cross-build

Sa non-Windows targets, hindi kino-compile ang mga module ng driver, network, file, at signal, tanging ang `WinError` at `From<WinError> for io::Error` ang ine-export, ang `platform` module ay hindi rin umiiral. Dahil dito, ang upper-level workspace ay maaaring kumpletuhin ang cross-platform compilation at checking sa mga environment tulad ng Linux, macOS.

[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Windows-fono de la hio-runtimpordo, celita al la MSVC-ilaĉeno, rekte bazita sur kompletigaj pordoj kaj la Windows 11 `IoRing`-realigo, provanta al la unukerna ekzeca cirklo procesor-grupan topologion, interfadenan vekon, TCP, UDP, Unix-doman soketon kaj dosierajn primumojn.

La Windows-kompletiga pordo ne distingas eventotipojn; unu atendo samtempe rikolteblas plurajn kompletigajn registrojn. `hio_win` kreas privatan pordon kun konkureco 1 por ĉiu cirklo, koncentrigante submetadon, rikoltojn kaj vekojn en unu fadeno; kiam laŭaj procesoroj superas 64, la afineco kodigas laŭ procesor-grupoj. La dosiera nivelo en Windows 11 kunfluigis `IoRing`-kompletojn per `NtAssociateWaitCompletionPacket` en la saman pordon; malnovaj kernoj kaj neapogataj operacioj reiras al Overlapped.

## Nukleaj trajtoj

- Pluraj procesor-grupoj: `WinTopo` per `GetLogicalProcessorInformationEx` legas procesor-nukleojn, NUMA-nodojn kaj grupan afinecon, kaj per `GetProcessGroupAffinity` filtras al la procezo nehaveblajn处理器ojn; CPU-identigilo kodigas kiel `grupnumero << 6 | grupinta bito`, kaj ĉe lokigo vokalĵas `SetThreadGroupAffinity`.
- Nul-alokaj kompletigaj lokoj: ĉiu voja operacio okupas 64-bajtalan, kaŝ-liniane alineitan lokon; la unuaj 32 bajtoj egale kovras 64-bitan `OVERLAPPED`, kaj la de la kerno revenanta adreso estas la loka adreso mem; la 4KB-paĝbaza kaŝmemoro rezervas adreson al la loko, kaj fremdaj aŭ perpassintaj adresoj rekte ĵetas sen referenci. Unu `GetQueuedCompletionStatusEx` maksimume rikoltas 256 registrojn.
- Sen-sistemvoka veko: `WinWake` per triŝtata komuna flago (funkcia, sciigita, libera) koordigas sendanton kaj cel-cirklon; kiam la cel-cirklo funkcias aŭ jam havas traktindan sciigon, nur la atoma flago ŝanĝiĝas; nur kiam la celo jam estas libera, `PostQueuedCompletionStatus` alportas la vekan registrilon.
- Etendaj montriloj per malfrua rezervo: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` ĉiuj demandas unufoje en ĉiu cirklo laŭ adresa familio kaj kaŝas la rezultojn, malsukcesojn ankaŭ kaŝante. Ĉe inito, per `XP1_IFS_HANDLES` detektis ĉiujn adresajn familiojn; kiam apogata, fiksas `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` kaj `FILE_SKIP_SET_EVENT_ON_HANDLE`, do sinkrona kompleto plu ne alportos registrilon.
- Gestita ricevado: `tcp_recv_managed` unue per nul-bajta `WSARecv` atendas legeblecon, ne okupante bufedron; poste per `FIONREAD` legas la legeblan bajt-nombro, pruntas la plej proksiman dimensian klason laŭ sugestilo, kaj unufoje enlegas.
- UDP-segmentigo kaj kunmetado: `UDP_SEND_MSG_SIZE` provas sendan segmentigon (USO), unufoje maksimume 512 segmentoĵoj, IPv4-porsendolimo 65507 bajtoj, IPv6 65487 bajtoj; `UDP_RECV_MAX_COALESCED_SIZE` ŝaltas ricevilan kunmetadon (URO), `UDP_COALESCED_INFO` kaj fluoklaso dekodas el la `WSAMSG`-kontrola bufedro laŭ rando-kontrolo. Ĉe soketa adopto, per `SIO_UDP_CONNRESET` malpermesas ICMP-porton-natreĉebla erara raporto.
- Unix-doma soketo: de Windows 10 `AF_UNIX`-fluaj soketoj, vojoj kodigitaj en UTF-8 kaj finantaj per NUL, rifuzante malplenajn vojojn, abstraktajn nomojn, internajn NULOjn kaj tro-longajn vojojn; klientoj antaŭ konektado unue ligs tri-bajtan nulan adreson. Ĉe `WSAEADDRINUSE` nur forigitaj malnovaj soketdosieroj kiuj estas ankoraŭ reenrezervitaj punktoj kaj proba konekto revenas `WSAECONNREFUSED`.
- Dosieraj kaj katalogaj primumoj: Windows 11 `IoRing` prizorgas lokigitajn legadojn/skribadojn kaj refreŝigojn; aldona skribo, metadatumaj operacioj kaj malnovaj kernoj iras al Overlapped; bloka voko kiel malfermtempolimito de vojo, longoskribo, kataloga enumerado lasas al unu-fadena `FsOffload` lanĉita ĉe unua uzo. `TransmitFile` sendas dosieran intervaion al soketo, unufoje maksimume 0x7FFF_FFFE bajtoj.

## Trajta pordigo

| Trajta nomo | Kunŝaltata | Nova kapablo |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Defaŭta malplena trajto | Neniu | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | Neniu | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`-realigo |
| `tcp` | `net` | `TcpDriver`-realigo, `AcceptEx`/`ConnectEx`-konektado, vektora send/ricevo, gestita pak-ricevo |
| `udp` | `net` | `UdpDriver`-realigo, 64-paka batcha send/ricevo, USO/URO, ECN |
| `uds` | `net` | `UdsDriver`-realigo, `AF_UNIX`-voja kodigo kaj malnova-voja rekupero |
| `fs` | Neniu | `WinFile`, `IoRingSummary`, `FsDriver`-realigo, `IoRing`-detektado kaj `FsOffload` |
| `signal` | Neniu | `WinSignal`, `SignalDriver`-realigo, `simulate_ctrl_event` |

Kiam samtempe `fs` kaj `tcp` estas ŝaltitaj, `WinDriver` plie realizas `SendFileDriver` kaj provizas `send_file_handle` kaj `send_file_raw`, uzante `TransmitFile` por fini dosieron-al-soketon transiron.

## Dosiera arĝo

- `src/lib.rs`: modulorganizo, trajta pordigo kaj crate-radia publika eksporto.
- `src/error.rs`: `WinError` kaj konverso al `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, loka tablo, paĝadresa kaŝmemoro kaj kompletiga-porda rikolto.
- `src/topo.rs`: `WinTopo`, procesor-grupa kaj NUMA detektado, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: triŝtata vigla flago kaj `PostQueuedCompletionStatus`-veko, realizante `WinWake`.
- `src/ioring.rs`: `IoRing`-dinamika ŝuto, `IoRingBridge`, `IoRingSummary` kaj atendanta-kompleta-paketo asocio.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock-ekstenda kaŝmemoro kaj adresa kodigo.
- `src/tcp.rs`: `TcpDriver`-realigo, `AcceptEx`/`ConnectEx`, vektora send/ricevo, gestita pak-ricevo kaj `TransmitFile`.
- `src/udp.rs`: `UdpDriver`-realigo, batcha send/ricevo, USO/URO kontrolaj mesaĝoj kaj pak-poaka falo.
- `src/uds.rs`: `UdsDriver`-realigo, loke adresa kodigo kaj malnova-voja rekupero.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` kaj Overlapped dosieraj primumoj.
- `src/signal.rs`: konsola eventa abono kaj `WinSignal`.
- `examples/wake_cancel.rs`: interfadena veko, helpa malplenigo, provizora submeto kaj libera-rikolto demonstrilo.

## Uzado kaj interfacoj

La sekva plena ekzerciema ekzemplo korespondas al `examples/wake_cancel.rs`:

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

### Baza piloto kaj interfadena veko

- `WinPlatform` realizas `Platform`, `probe_topo` revenas `WinTopo`, `new_driver` kreas fadene-aldonitan `Rc<WinDriver>` kaj interfaden-pasigeblan `WinWake`; `WinDriver::new` ekvivalente disponeblas.
- `WinDriver` realizas `IoDriver`: `flush_submit` unue malplenas helpajn fontojn kaj signalajn alportojn, kaj kiam `fs` estas ŝaltita, plu lavas cirklan vicon; `submit_wait(None)` atendas kompletigon, vekon aŭ signalon, `Some(d)` limas atend-daŭron, nul-daŭoro faras nur unufojan neblokantan rikoldon; `reclaim_idle` rekovas liberajn lokajn paĝojn, orfanajn ŝarĝojn kaj perpassintajn malfortajn kancrojn; plie provizas `has_dirty_reclaim`, `raw_poll_handle` kaj `local_wake`.
- `WinDriver` mem portas `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` kaj `nop_with_buf`; kiam `net` estas ŝaltita, provizas `wsa_ext_query_cnt`.
- `AuxDrain::drain` revenas la nombron de ĉi-rondaj pritrataj eroj. `submit_wait` antaŭ eniri la keron kaj post reveno ĉi-foje malplenigas registritajn fontojn, do eroj enŝovitaj de la kernfadeno ne bezonas atendi tempilojn; eroj enŝovitaj de aliaj fadenoj alvenas kun la veko.
- `WinWake` realizas `RemoteWake`, `wake` povas esti vokita en ajna fadeno. Post kancra fermito, voko fariĝas nula operaco; kiam la cel-cirklo funkcias aŭ jam havas traktindan sciigon, nur la komuna flago ŝanĝiĝas; nur kiam la celo estas libera, alportos vekan registrilon. `post_cnt` kalkulas la vere enlaŭkerajn alportojn.

### Topologia detektado kaj horloĝo

- `WinTopo` realizas `Topology`, legas procesor-nukleojn, NUMA-nodojn kaj procesor-grupojn, filtras laŭ proceze haveblaj grupoj, kaj ordigas `allowed_cpu_li` laŭ nodo, fizika nukleo, numero. `pin_current` per grup-afineco ligas la nunan fadeno, `pin_verify` re-legas grupnumeron kaj maskon por kontroli.
- `WinClock` realizas `Clock`, `now_ns` kaj `mono_now_ns` ambaŭ legas la prestan kontilon; frekvenco legatas kaj kaŝatas nur ĉe la unua demando; konvertado uzas 128-bitan mezvaloron por eviti superraplon.
- La `platform`-modulo ekzistas nur en Windows-aj konstruoj; `IS_NATIVE` estas ĉiam vera.

### Generaj soketoj kaj bufedroj

Bezas ŝalti la `net`-trajton.

- `UnboundSock` envolvas priskribron ankoraŭ ne apartenanta al ia cirklo, realizante `AsRawSocket` kaj `AsSocket`; `domain` kaj `sock_type` por vidi protokol-familion kaj tipon; eblas interfaden transloki laŭ valoro.
- `WinSock` estas soketo jam adoptita de cirklo, provizante `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` kaj `is_bound`, kaj realizonta `AsRawSocket`; kiam `tcp` estas ŝaltita, plu realizontas `AsKtlsFd`. Ĉe detrakto, unue nuligas ĉiujn vojeajn operaciojn de tiu kancro, poste fermiti la priskribo.
- `WinBufPool` provizas `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` kaj `mapped_byte_cnt`; `WinManagedBuf` provizas `len`, `cap`, `is_empty`, `class`, `as_slice`, kaj realizas `Deref<[u8]>` kaj `AsRef<[u8]>`.
- `WinDriver` realizas `NetDriver`, provizante `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` kaj `sock_close`. Ĉiuj soketoj malfermitaj en superposta, neheredema maniero kaj metitaj neblokaj; ĉe adopto, ligitaj al la propra cirkla pordo, kaj laŭ `SockCfg` aplikas adresan reuzadon, `TCP_NODELAY`, send/ricev-bufedroj kaj `IPV6_V6ONLY`.

### TCP-transporto

- Kiam la `tcp`-trajto estas ŝaltita, `WinDriver` realizas `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` kaj `tcp_shutdown`.
- `tcp_accept_unbound` per `AcceptEx` ricevas; novaj priskriboj malfermitaj ekster la pordo, eblis transloki al aliaj nukleoj antaŭ ol adopti; `tcp_connect` kaj `tcp_connect_with` per `ConnectEx` establigas konekton, la dua sendas la unuan pakaĵon kun la manpremo.
- Vektora send/ricevo havas 16 enliniajn `WSABUF` kiel limon; super ĝi movas al amaso; `tcp_send_zc` kaj `tcp_send` samas – superposta sendado mem plu ne kopias la vokantan bufedron.
- `tcp_recv_managed` per nul-bajta `WSARecv` atendas legeblecon; post legi `FIONREAD`, pruntas la plej malgrandan dimensian pultblokon laŭ sugestilo; kiam datumojn prenis aliaj legantoj, redonas la pultblokon kaj reatendas.
- Kiam samtempe `fs` kaj `tcp` estas ŝaltitaj, `WinDriver::send_file_handle` kaj `SendFileDriver::send_file_raw` per `TransmitFile` transportas per blokoj, unu bloko maksimume 0x7FFF_FFFE bajtoj; kiam la dosiero finas antaŭe, revenas la jam senditajn bajtojn.

### UDP-batcha pritrato kaj segmentigo

Bezas ŝalti la `udp`-trajton.

- `WinDriver` realizas `UdpDriver`, enhavante sinkronajn agordojn (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinkronan unupakan kaj batchan send/ricevon (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) kaj neblokajn rapidvojojn (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Unu batcho maksimume 64 datogramoj, segmenta sendado maksimume 512 segmentoĵoj. `gso_max_seg` legas `UDP_SEND_MSG_SIZE` por determini ĉu la provizanto apogas USO; se jes, revenas la tutaŭta sendobudĝeto, alie revenas 1; eraroj pro neapogata segmentigo aŭ lim-supero aŭtomate reiras al pak-poaka sendado.
- `set_gro` per `UDP_RECV_MAX_COALESCED_SIZE` ŝaltas ricevian kunmetadon; nehaveblaj provizantoj ignoras tiun agordon. Kontrolaj bufedroj de ricev-mesaĝoj kontrolas laŭ longo kaj ŝovilo erojn per ero; ĉe trankcio aŭ difekto ĉesas dekodadon.
- `set_tos_ecn` skribas `IP_TOS` por IPv4 kaj `IPV6_TCLASS` por IPv6; la ricevanto prenas la du malsupajn bitojn de la fluoklaso aldonita per `IP_RECVTOS` aŭ `IPV6_RECVTCLASS` kiel ECN-kodon.
- Datagramaj soketoj ĉe adopto per `SIO_UDP_CONNRESET = FALSE` malpermesas ke ICMP-porton-natreĉebla montriĝu kiel `WSAECONNRESET` en posteaj ricevoj; samtempe ŝaltas `IP_RECVTOS`, IPv6 plu ŝaltas `IPV6_RECVTCLASS` kaj `IP_RECVTOS`.

### Unix-doma soketo

Bezas ŝalti la `uds`-trajton.

- `WinDriver` realizas `UdsDriver`, provizante `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` kaj `uds_shutdown`.
- Vojo devas esti dosiersistema vojo kiu povas esti kodita en UTF-8; malplena vojo, abstrakta nomo kun NUL kiel unua bajto, interna NUL, kaj longo kun fina NUL ne eniros en `sun_path` – ĉiuj tiuj estas rifuzitaj.
- Windows postulas ke la cel-soketo de `ConnectEx` havu lokan adreson antaŭe, do klientoj unue ligs tri-bajtan nulan adreson; `AcceptEx` ĉe ĉiu ricevo rezervas duflankajn kompletajn adresspacerojn kaj dokumentigitajn plus-spacojn.
- `uds_bind` ĉe `WSAEADDRINUSE` kontrolas la eron: nur la soketdosieroj kiuj estas ankoraŭ reenrezervitaj punktoj kaj proba konekto revenas `WSAECONNREFUSED` estas forigitaj kaj provataj denove; aktivaj aŭskultantoj, ordinara dosiero, katalogo kaj simbolaj ligiloj restas neŝanĝitaj.

### Dosieraj operacioj kaj nul-kopia sendado

Bezas ŝalti la `fs`-trajton.

- `WinFile` realizas `AsRawHandle` kaj `Debug`. Kancro konservas per `Rc<OwnedHandle>`; ĉiu voja operacio portas sian kopion; post nuligo de estonteco kaj ĵeto de valoro, la lasta tenanto fermitos la kancron.
- `WinDriver` realizas `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, kaj `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` kaj `file_write_at` kiam haveble submetas al `IoRing`; aldona skribo kaj neapogataj dosieraj kancroj ŝanĝas al Overlapped; `file_sync` unue uzas cirklan refreŝigon, post malsukceso lasas al `FsOffload`; `file_set_len` kaj `file_alloc` kompletas per `SetFileInformationByHandle`-aj `FileEndOfFileInfo` kaj `FileAllocationInfo`, la lasta nur pligrandigas rezervon sen malplimalgrandigo; `file_advise` ne ŝanĝas datumojn, rekte revenas sukceson.
- `overlapped_read_at` kaj `overlapped_write_at` fortaĝas al la kompletiga-porda vojo, por facili fiksi la falan branĉon sur apoganta-cirklaj kernoj por verifo. `fs_offload_pending_cnt` kaj `fs_offload_orphan_cnt` observas nefinitajn kaj nuligitajn sed nerikoltitajn taskojn.
- `FsOffload` lanĉas ĉe la unua bloka dosiera voko; unufadena ekzeco de malfermo, sinkronigo, longoskribo, antaŭ-reservo, metadatumoj kaj katalogaj operacioj; taskoj alvenas per kanalo, kompletigitaj rezultoj kaj unu veko revenas al la cirklo; ĉe cirkla eliro, unue fermu la kanalon, poste atendu la fadeno-finon.
- `ioring_info` revenas `Option<IoRingSummary>`, kie `version`, `sq_size`, `cq_size` kaj `can_read`, `can_write`, `can_flush`, `can_cancel` priskribas la nunan cirklon; `ioring_sentinel_cnt` kaj `ioring_cqe_cnt` kalkulas vekajn registrojn kaj kompletigajn erojn. Kiam la cirklo nehaveblas, ĉiuj operacioj konservas Overlapped-falon.

### Konsolaj signaloj

Bezas ŝalti la `signal`-trajton.

- `WinSignal` estas konsola eventa abonkancro; `WinDriver` realizas `SignalDriver`: `signal_supported` revenas `SignalSet::SHUTDOWN`, kovrante interrumpon, eliron, fermadon, anuladon kaj finadon (`CTRL_CLOSE_EVENT` mapecas al `SignalKind::Close`, `SignalKind::Hangup` nur de Unix, ĉi tie revenas neapogata); `signal_open` kontrolas la petitan aro, `signal_next` atendas la sekvan alporton. La kancro referencas la apartenan cirklo nur malforte; post cirkla detruo, voko revenas eraron; per alia cirkla piloto uzante tiun kancron estas rifuzita; `signal_close` idempotente eldonas la abonon. Antaŭ ol malfermi novan kancron, unue rikoltas historiajn alportojn; eventoj ne reludas sur ĝin.

### Ne-Windows kruc-konstruo

Sub ne-Windows-celoj ne kompiliĝas pilotoj, retoj, dosieraj kaj signalaj moduloj; nur eksportiĝas `WinError` kaj `From<WinError> for io::Error`, kaj la `platform`-modulo ne ekzistas. Supraj laborzonoj do povas kompletigi interplatforman kompilon kaj kontrolon en Linux, macOS kaj aliaj medioj.

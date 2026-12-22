[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio se Windows-agterkante, gerig op die MSVC-gereedskapskoppel, direk geïmplementeer op voltooiingport en Windows 11 `IoRing` gebaseer, wat prosessorgroep-topologie, kruisdraad-opwekking, TCP, UDP, Unix-domein-sokkels en lêerprimitiewe aan 'n enkelprosessor-uitvoeringssiklus verskaf.

Windows se voltooiingport onderskei nie geleentheidstipes nie; 'n enkele wag kan gelyktydig verskeie voltooiingsrekords ophaal. `hio_win` skep vir elke siklus 'n privaat port met 'n konkurrensiegraad van 1, en konsolideer indiening, ophaaling en opwekking na dieselfde draad; wanneer logiese prosessors 64 oortref, word affiniteit per prosessorgroep gekodeer. Die lêerlaag gebruik op Windows 11 `IoRing` se voltooiinggeleenthede wat via `NtAssociateWaitCompletionPacket` na dieselfde port vloeien; ouer kerne en nie-gesteunde operasies val terug na Overlapped.

## Kernkenmerke

- Multi-prosessorgroepe: `WinTopo` lees processorkerns, NUMA-nodes en groep-affiniteit via `GetLogicalProcessorInformationEx`, en gebruik `GetProcessGroupAffinity` om prosessors wat vir die proses nie beskikbaar is nie te filter; CPU-identifikasie word gekodeer as `groepnommer << 6 | binnesgroepposisie`, en by plaasing word `SetThreadGroupAffinity` aangeroep.
- Geen-toewysing-voltooiingslae: Elke aan-gange operasie beslaan 'n 64-byt, kaslyn-gealigneerde sla, waarvan die eerste 32 byte presies 'n 64-bits `OVERLAPPED` dek; die adres wat die kern terugstuur, is die sla-adres; 'n 4KB-pag-basisadreskas ontleed die adres terug na die sla, en buitelandse of verouderde adresse word direk verwerp sonder ont-referensie. 'n Enkele `GetQueuedCompletionStatusEx` ophaal hoogstens 256 rekords.
- Geen-sisteemaansoek-opwekking: `WinWake` koordineer die sender en teikensiklus met 'n drie-toestand-gedeelde vlag (aktief, genotifiseer, idle); wanneer die teikensiklus loop of reeds 'n afgehandelde notifikasie het, word slegs die atoomvlag gewysig; slegs wanneer die teiken idle is, word 'n opwekkingsrekord via `PostQueuedCompletionStatus` aangелеwer.
- Uitgebreide-wysiger-luie-ontleed: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` word elks per adresfamilie in elke siklus een keer nagevra en die resultaat gekas, insluitend mislukte resultate. Tydens inisialisering word elke adresfamilie via `XP1_IFS_HANDLES` opgeprobeer; indien ondersteun, word `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` en `FILE_SKIP_SET_EVENT_ON_HANDLE` ingestel, sodat sinchrone voltooiing nie meer rekords indien nie.
- Gekwalifiseerde ontvang: `tcp_recv_managed` wag eers met nul-byt `WSARecv` vir leesbaarheid sonder om 'n buffer te beslaan; daarna word `FIONREAD` gebruik om die leesbare bytegetal te lees, die naaste maatklas word geleen, en die data word in 'n enkele leestog opgeneem.
- UDP-fragmentasie en samevoeging: `UDP_SEND_MSG_SIZE` verskaf stuurkant-fragmentasie (USO), 'n maximum van 512 segmente per stuur, IPv4-voorbeeldgrens van 65507 byte, IPv6 van 65487 byte; `UDP_RECV_MAX_COALESCED_SIZE` slaa ontvangkant-samevoeging (URO) aan, en `UDP_COALESCED_INFO` saam met stroomkategorie word per grensgevalideer uit `WSAMSG`-beheerbuffers gedekodeer. Sokkel-adopsie slaa `SIO_UDP_CONNRESET` af om ICMP-port-onbereikbare foute aan te meld.
- Unix-domein-sokkels: `AF_UNIX`-stream-sokkels sedert Windows 10; paaie word as UTF-8 gekodeer en met NUL afgesluit; leë paaie, abstrak names, interner NUL en oormatige paaie word afgekeur; kliënte bind eers 'n drie-byt leë adres voordat hulle verbinding maak. By `WSAEADDRINUSE` word slegs die verstard sokkel-lêer verwyder wat steeds 'n herontleedpunt is en waarvan die proefverbinding `WSAECONNREFUSED` teruggee.
- Lêer- en gidsprimitiewe: Windows 11 se `IoRing` hanteer geposisioneerde lees/skryf en verversing; byvoegskryf, metadata-operasies en ouer kerne loop deur Overlapped; blokkerende oproepe soos oop-timings, skryflengte-verandering en gids-opmerking word aan 'n enkel-draad `FsOffload` opgedra wat by eerste gebruik gestart word. `TransmitFile` stuur lêergange na 'n sokkel, met 'n maksimum van 0x7FFF_FFFE byte per enkele oordrag.

## Kenmerkhekmoeke

| Kenmerknaam     | Gekoppel geaktiveer | Nuwe vermoë                                                                                        |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Verstek-kale kenmerk | Geen       | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Geen       | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`-implementasie                           |
| `tcp`      | `net`    | `TcpDriver`-implementasie, `AcceptEx`/`ConnectEx`-verbinding, vektor-oor en af, gekwalifiseerde pakkontrole                                   |
| `udp`      | `net`    | `UdpDriver`-implementasie, 64-pak-batch oor en af, USO/URO, ECN                                                         |
| `uds`      | `net`    | `UdsDriver`-implementasie, `AF_UNIX`-paadkodeer en verouderde-padherwinning                                                  |
| `fs`       | Geen       | `WinFile`, `IoRingSummary`, `FsDriver`-implementasie, `IoRing`-opsporing en `FsOffload`                            |
| `signal`   | Geen       | `WinSignal`, `SignalDriver`-implementasie, `simulate_ctrl_event`                                             |

Wanneer `fs` en `tcp` gelyktydig geaktiveer is, implementeer `WinDriver` addisioneel `SendFileDriver` en verskaf `send_file_handle` en `send_file_raw`, wat `TransmitFile` gebruik om lêer-na-sokkel-oordrag te voltooi.

## Leyer-uitleg

- `src/lib.rs`: modulorganisasie, kenmerkhekmoeke en publieke uitvoerreëls van die crate-wortel.
- `src/error.rs`: `WinError` en omsetting na `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, slatafel, pag-adreskas en voltooiingport-ophaaling.
- `src/topo.rs`: `WinTopo`, prosessorgroep- en NUMA-opsporing, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: Drie-toestand-wekker-vlag en `PostQueuedCompletionStatus`-opwekking, implementeer `WinWake`.
- `src/ioring.rs`: `IoRing`-dinamiese laai, `IoRingBridge`, `IoRingSummary` en wag-voltooiingspak-verbinding.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock-uitbreidingkas en adreskodeer.
- `src/tcp.rs`: `TcpDriver`-implementasie, `AcceptEx`/`ConnectEx`, vektor-oor en af, gekwalifiseerde ontvang en `TransmitFile`.
- `src/udp.rs`: `UdpDriver`-implementasie, batch oor en af, USO/URO-beheerboodskappe en per-pak teruggang.
- `src/uds.rs`: `UdsDriver`-implementasie, plaaslike adreskodeer en verouderde-padherwinning.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` en Overlapped lêerprimitiewe.
- `src/signal.rs`: Konsol-geleentheid-abonnering en `WinSignal`.
- `examples/wake_cancel.rs`: Kruis-draad-opwekking, hulp-dreineer, gestoorde indiening en idle-herwinning-demonstrasie.

## Gebruik en koppelvlak

Die volgende volledige uitvoerbare voorbeeld corresponds met `examples/wake_cancel.rs`:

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

### Basisdriver en kruis-draad-opwekking

- `WinPlatform` implementeer `Platform`; `probe_topo` gee `WinTopo` terug; `new_driver` skep 'n `Rc<WinDriver>` gekoppel aan die huidige draad en 'n `WinWake` wat tussen draade oordra kan word; `WinDriver::new` is ekwivalent.
- `WinDriver` implementeer `IoDriver`: `flush_submit` dreineer eers hulp-bronne en signaal-aanlewering, en as `fs` geaktiveer is, vee die ringvormige kwessie ook leeg; `submit_wait(None)` wag tot voltooiing, opwekking of signaal, `Some(d)` beperk wagduur, nul-duur doen slegs 'n enkele nie-blokkerende ophaal; `reclaim_idle` herwin idle-sla-paie, oop lae en verouderde swak haakies; verskaf ook `has_dirty_reclaim`, `raw_poll_handle` en `local_wake`.
- `WinDriver` verskaf self `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` en `nop_with_buf`; met `net` geaktiveer verskaf dit `wsa_ext_query_cnt`.
- `AuxDrain::drain` gee die aantal itemse af wat hierdie ronde verwerk is. `submit_wait` dreineer geregistreerde bronne een keer voor kerntoegang en een keer na terugkeer, sodat kern-draad-pus-items nie wag vir 'n timer nie; ander-draad-items kom saam met opwekking aan.
- `WinWake` implementeer `RemoteWake`; `wake` kan in enige draad aangeroep word. Ná hankel-sluiting word die aanroep 'n no-op; wanneer die teikensiklus loop of reeds 'n afgehandelde notifikasie het, word slegs die gedeelde vlag gewysig; slegs wanneer die teiken idle is, word 'n opwekkingsrekord gestuur. `post_cnt` tel eintlike kerntoegang-aanlewerings.

### Topologie-opsporing en klok

- `WinTopo` implementeer `Topology`; dit lees processorkerns, NUMA-nodes en prosessorgroepe, filter per proses-beskikbare groepe, en sorteer `allowed_cpu_li` per node, fisiese kern, nommer. `pin_current` bind die huidige draad met groep-affiniteit; `pin_verify` lees groepnommer en masker terug ter validasie.
- `WinClock` implementeer `Clock`; `now_ns` en `mono_now_ns` lees beide die prestasieteller; frekwensie word slegs by eersste navraag gelees en gekas; omrekening gebruik 'n 128-bits tussenwaarde om oortol te voorkom.
- Die `platform`-module bestaan slegs in Windows-bou; `IS_NATIVE` is altyd waar.

### Universele sokkels en buffers

Vereis dat die `net`-kenmerk geaktiveer word.

- `UnboundSock` omsluit 'n beskrywer wat nog nie aan 'n siklus toegewys is nie; implementeer `AsRawSocket` en `AsSocket`; kan per `domain` en `sock_type` die protokolfamilie en tipe ondersoek; en kan per-waarde tussen draade gemigreer word.
- `WinSock` is 'n sokkel wat reeds deur 'n siklus aangenom is; verskaf `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` en `is_bound`; implementeer `AsRawSocket`; met `tcp` geaktiveer implementeer dit ook `AsKtlsFd`. By ontmanteling word alle aan-gange operasies vir die hankel geannuleer, dan word die beskrywer gesluit.
- `WinBufPool` verskaf `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` en `mapped_byte_cnt`; `WinManagedBuf` verskaf `len`, `cap`, `is_empty`, `class`, `as_slice` en implementeer `Deref<[u8]>` en `AsRef<[u8]>`.
- `WinDriver` implementeer `NetDriver`; verskaf `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` en `sock_close`. Alle sokkels word oopgemaak met overlappende, nie-erfelike modus en ingestel as nie-blokkerend; by adopsie word aan hierdie siklus se port gekoppel, en per `SockCfg` word adresherbenutting, `TCP_NODELAY`, stuur/ontvang-buffers en `IPV6_V6ONLY` toegepas.

### TCP-oordrag

- Met `tcp` geaktiveer, implementeer `WinDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` en `tcp_shutdown`.
- `tcp_accept_unbound` gebruik `AcceptEx` vir aanvaarding; die nuwe beskrywer word buiten die port oopgemaak en kan eers na 'n ander kern gemigreer word voordat dit aangenom word; `tcp_connect` en `tcp_connect_with` gebruik `ConnectEx` vir verbinding; laasgenoemde stuur die eerste pak saam met die handshake.
- Vektor-oor en af word beperk tot 16 ingeboude `WSABUF`s; daarbo beweeg dit na die hoop; `tcp_send_zc` is dieselfde as `tcp_send`; overlappende stuur kopieer nie die aanroeper se buffer nie.
- `tcp_recv_managed` wag met nul-byt `WSARecv` vir leesbaarheid; na `FIONREAD`-lees word die kleinste-maat-poblk uit die kas geleen; wanneer data deur 'n ander leser opgeneem is, word die poblok teruggegee en dit wag weer.
- Met `fs` en `tcp` gelyktydig geaktiveer, gebruik `WinDriver::send_file_handle` en `SendFileDriver::send_file_raw` `TransmitFile` om in blokke oor te dra, maksimum 0x7FFF_FFFE byte per blok; wanneer die lêer tevore eindig, word die aantal gestuurde bytes teruggegee.

### UDP-batch en fragmentasie

Vereis dat die `udp`-kenmerk geaktiveer word.

- `WinDriver` implementeer `UdpDriver`, insluitend sinchrone opstel (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asinchrone enkel-pak en batch oor en af (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) en nie-blokkerende vinnige paaie (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Maksimum per batch is 64 datagramme; fragmentasie-stuur toelaat 512 segmente. `gso_max_seg` lees `UDP_SEND_MSG_SIZE` om te bepal of die verskaffer USO ondersteun; indien ja, word die volledige belasting-begroting teruggegee, anders 1; fragmentasie-ongeskik- of oormat-foute val outomaties terug na per-pak stuur.
- `set_gro` gebruik `UDP_RECV_MAX_COALESCED_SIZE` om ontvang-samevoeging aan te skakel; onskikbare verskappers ignoreer die instelling. Ontvangen-boodskap-beheerbuffers word per lengte en verskuiwing gevalideer; by afsny of skade word dekodering gestop.
- `set_tos_ecn` skryf `IP_TOS` vir IPv4 en `IPV6_TCLASS` vir IPv6; die ontvangkant haal die laaste twee bits uit die bygevoegde stroomkategorie van `IP_RECVTOS` of `IPV6_RECVTCLASS` as ECN-kodepunt.
- Datagram-sokkels word by adopsie met `SIO_UDP_CONNRESET = FALSE` ingestel om ICMP-port-onbereikbaar te keer in latere ontvang as `WSAECONNRESET` te manifeste; `IP_RECVTOS` word gelyktydig geaktiveer, en vir IPv6 word addisioneel `IPV6_RECVTCLASS` en `IP_RECVTOS` geaktiveer.

### Unix-domein-sokkels

Vereis dat die `uds`-kenmerk geaktiveer word.

- `WinDriver` implementeer `UdsDriver`; verskaf `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` en `uds_shutdown`.
- Paaie moet as UTF-8-encodeerbare lêersisteem-paaie wees; leë paaie, abstrak names wat met NUL begin, interner NUL en lengtes wat saam met die afsluitende NUL nie in `sun_path` pas nie, word afgekeur.
- Windows vereis dat `ConnectEx` se teikensokkel 'n plaaslike adres moet hê; die kliënt bind dus eers 'n drie-byt leë adres; `AcceptEx` reserveer per ontvanging volledige adres-opberg vir albei kante en die dokumentasie vereisde buffer.
- `uds_bind` by `WSAEADDRINUSE` ondersoek die item: slegs die verstard sokkel-lêer wat steeds 'n herontleedpunt is en waarvan die proefverbinding `WSAECONNREFUSED` teruggee, word verwyder en herprobeer; aktiewe luisters, gewone lêers, gidse en simboleskakele bly onaangetas.

### Leyeroperasies en nul-kopie stuur

Vereis dat die `fs`-kenmerk geaktiveer word.

- `WinFile` implementeer `AsRawHandle` en `Debug`. Hankels word as `Rc<OwnedHandle>` stoor; elke aan-gange operasie hou 'n eie kloon; future-annuleer en waarde-kwittinging sluit steeds deur die laaste houder.
- `WinDriver` implementeer `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, en `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` en `file_write_at` word indien moontlik na `IoRing` gestuur; byvoegskryf en nie-gesteunde lêershankels loop deur Overlapped; `file_sync` verkies ring-verversing en val op misluk na `FsOffload`; `file_set_len` en `file_alloc` gebruik `SetFileInformationByHandle` se `FileEndOfFileInfo` en `FileAllocationInfo`; laasgenoende vergroot slegs die reserveer maar verklein nie; `file_advise` verander nie data nie, gee direk sukses terug.
- `overlapped_read_at` en `overlapped_write_at` dwing die voltooiingport-pad, om teruggang-takke op ring-ondersteunende kerne te valideer. `fs_offload_pending_cnt` en `fs_offload_orphan_cnt` meet ongefinaliseerde en geannuleerde-maar-nie-opgeneem-take.
- `FsOffload` word by eers
- `ioring_info` gee `Option<IoRingSummary>` terug, waar `version`, `sq_size`, `cq_size` asook `can_read`, `can_write`, `can_flush`, `can_cancel` die huidige ring beskryf; `ioring_sentinel_cnt` en `ioring_cqe_cnt` tel opwekkingsrekords en voltooiingsitems. Wanneer die ring onskikbaar is, bly alle operasies by die Overlapped-teruggang.

### Konsol-signale

Vereis dat die `signal`-kenmerk geaktiveer word.

- `WinSignal` is 'n konsol-geleentheid-abonneringshankel; `WinDriver` implementeer `SignalDriver`: `signal_supported` gee `SignalSet::SHUTDOWN` terug, wat onderbreking, uitgang, sluiting, uitskrywing en beëindiging dek (`CTRL_CLOSE_EVENT` word gemap na `SignalKind::Close`, `SignalKind::Hangup` word slegs deur Unix verskaf en gee hier "nisondersteun" terug); `signal_open` valideer die versoeke set, `signal_next` wag vir die volgende aanlewering. Die hankel verwys slegs swak na die behorende siklus; na siklus-vernietiging gee aanroepe 'n fout terug; gebruik van die hankel deur 'n ander siklus se driver word afgekeur, `signal_close` los die abonnering idempotent af. Voor 'n nuwe hankel oopgemaak word, word historiese aanlewerings eers ophaal; geleenthede word nie daardeur herplay nie.

### Nie-Windows kruisbou

Op nie-Windows-doelworte word driver-, netwerk-, lêer- en signaalmodule nie gekompileer nie; slegs `WinError` en `From<WinError> for io::Error` word geëksporteer, en die `platform`-module bestaan nie. Borswerk-ruimtes kan dus in Linux, macOS- en ander omgewings kruisplatform-kompilering en kontroles voltooi.

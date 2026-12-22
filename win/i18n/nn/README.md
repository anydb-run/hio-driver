[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Windows-bakenden til hio-kjørertida, retta mot MSVC-verktøjkjeda, implementert direkte på fullføringsportar og Windows 11 `IoRing`, gjev prosessorguppe-topologi, vekking mellom trådar, TCP, UDP, Unix-domenesokklar og filprimitivar til enkjerna utføringssyklus.

Windows si fullføringsport skil ikkje på hendingstypar; eitt vent kan samstundes høsta fleire fullføringspostar. `hio_win` lager ein privat port med konkurensgrad 1 for kvar syklus og samlar sending, høgding og vekking i éin tråd; når talet logiske prosessorar overstigjer 64, kodast affinitet etter prosessorgruppe. Filhagnen samlar på Windows 11 `IoRing` si fullføringshendingar via `NtAssociateWaitCompletionPacket` inn i same port; gamle kjerne og operasjonar utan støtte fellar attende til Overlapped.

## Hovudtrekk

- Fleire prosessorgupper: `WinTopo` les prosessorar, NUMA-nodar og gruppeaffinitet via `GetLogicalProcessorInformationEx` og filtrerar vekk prosessorar som ikkje er tilgjengelege for prosessen med `GetProcessGroupAffinity`; CPU-identiteten kodast som `gruppenr. << 6 | gruppebit`, og ved plassering kallast `SetThreadGroupAffinity`.
- Null-allokering fullføringsplassar: kvar pågåande operasjon brakar ein 64-bitar, kassedekke-justert plass; dei første 32 bitane dekkjer nøyaktig ein 64-bitars `OVERLAPPED`, og adressa kjernen sende attende er plassadressa. 4 KB-sidebasert adressecaché kopiar adressa attende til plassen; utande eller utdaterte adressar kastast utan referering. Eitt `GetQueuedCompletionStatusEx` høgstad henta 256 postar.
- Vekking utan systemkall: `WinWake` koordinerer sender og målsyklus med eit tre-tilstandar felles flagg (kjører, varsla, idle). Når målsyklus kjører eller det allereie er eit ventande varsel, endrast berre atomarflagget; berre når mål går i idle vert vekking send via `PostQueuedCompletionStatus`.
- Utvida peikar med lagra analyse: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` vert alle query per adressefamille i kvar syklus, og resultatet cachast – òg ved feil. Ved initiering vert `XP1_IFS_HANDLES` brukt til å teste kvar adressefamille; ved støtte settest `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` og `FILE_SKIP_SET_EVENT_ON_HANDLE`, og synkront fullføring sender ikkje lenger postar.
- Styrt mottak: `tcp_recv_managed` ventar fyrst med nullbyte `WSARecv` til lesbar, utan å okkupere buffer; deretter les `FIONREAD` for talet på lesbare bytes, lån nærmaste storleiksklasse ved hint, og les alt i éin gong.
- UDP-segmentering og samling: `UDP_SEND_MSG_SIZE` gjev send-side segmentering (USO), maks 512 segment per gang; IPv4-lastgrens 65507 bytes, IPv6 65487 bytes. `UDP_RECV_MAX_COALESCED_SIZE` opnar mottaks-side samling (URO); `UDP_COALESCED_INFO` og trafikkklasse dekodes frå `WSAMSG`-kontrollbufferar med grenjeprøving. Ved sokkelsynoptak settest `SIO_UDP_CONNRESET` for å slå av ICMP-port-nåe-ikkje-feilrapportering.
- Unix-domenesokklar: `AF_UNIX`-stresokklar frå Windows 10. Stigar kodast som UTF-8 og sluttar med NUL; tomme stigar, abstrakte namn, indre NUL og for lange stigar vert avviste. Klienten binder fyrst til ein tre-byte tom adresse før tilkopling. Ved `WSAEADDRINUSE` vert berre gamale sokkelfil sletta som framleis er reparsepunkt og der probe-tilkopling gjev `WSAECONNREFUSED`.
- Fil- og katalogprimitivar: Windows 11 sin `IoRing` handterer posisjonslæs, skrive og frysing; append-skriver, metadataoperasjonar og gamle kjerne gonger Overlapped. Blokkerande kall som opne stigar, endre lengd og enumere katalog vert sendte til enkjarnas `FsOffload`, som startast ved fyrste bruk. `TransmitFile` sender filintervall til sokkel, maks 0x7FFF_FFFE bytes per gang.

## Eigengating

| Eigenskap     | Koplar òg på | Nye funksjonar                                                                                      |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Tom standard eigenskap | Ingen | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Ingen | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`-implementasjon                |
| `tcp`      | `net`   | `TcpDriver`-implementasjon, `AcceptEx`/`ConnectEx`-tilkopling, vektorsend/mottak, styrt mottak    |
| `udp`      | `net`   | `UdpDriver`-implementasjon, 64 pakke batch send/mottak, USO/URO, ECN                               |
| `uds`      | `net`   | `UdsDriver`-implementasjon, `AF_UNIX`-stige-encoding og gamal stige-gjenvinning                    |
| `fs`       | Ingen | `WinFile`, `IoRingSummary`, `FsDriver`-implementasjon, `IoRing`-detektering og `FsOffload`         |
| `signal`   | Ingen | `WinSignal`, `SignalDriver`-implementasjon, `simulate_ctrl_event`                                  |

Når både `fs` og `tcp` er slått på, implementerer `WinDriver` i tillegg `SendFileDriver` og gjev `send_file_handle` og `send_file_raw`, som bruker `TransmitFile` for fil-til-sokkel-overføring.

## Filastruktur

- `src/lib.rs`: modulorganisasjon, eigengating og crate-rot-eksport.
- `src/error.rs`: `WinError` og konvertering til `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, plassbord, sideadressecaché og fullføringsport-høgding.
- `src/topo.rs`: `WinTopo`, prosessorgruppe- og NUMA-detektering, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: tre-tilstandar vaknande-flagg og `PostQueuedCompletionStatus`-vekking, implementerer `WinWake`.
- `src/ioring.rs`: `IoRing` dynamisk last, `IoRingBridge`, `IoRingSummary` og vent-fullføringspakke-assosiasjon.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock-utvidings-caché og adresse-encoding.
- `src/tcp.rs`: `TcpDriver`-implementasjon, `AcceptEx`/`ConnectEx`, vektorsend/mottak, styrt mottak og `TransmitFile`.
- `src/udp.rs`: `UdpDriver`-implementasjon, batch send/mottak, USO/URO-kontrollmeldingar og per-pakke-tilbakefall.
- `src/uds.rs`: `UdsDriver`-implementasjon, lokaladresse-encoding og gamal stige-gjenvinning.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` og Overlapped filprimitivar.
- `src/signal.rs`: konsolle-hendingssuskrift og `WinSignal`.
- `examples/wake_cancel.rs`: demonstrasjon av cross-tråd vekking, auxiliær drain, stase sending og idle-gjenvinning.

## Bruk og interface

Følgjande komplette køyrande døme svarer til `examples/wake_cancel.rs`:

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

### Basisdrivar og cross-tråd vekking

- `WinPlatform` implementerer `Platform`, `probe_topo` returnerer `WinTopo`, `new_driver` lagar ein trådbunden `Rc<WinDriver>` og eit trådroleg `WinWake`; `WinDriver::new` er ekvivalent.
- `WinDriver` implementerer `IoDriver`: `flush_submit` drainer fyrst auxiliær kjelder og signal-leveranse, og når `fs` er aktiv vert ringqueue flus; `submit_wait(None)` ventar til fullføring, vekking eller signal, `Some(d)` avgrens ventetid, nulltid gjer berre éin ikkje-blokkerande høgding; `reclaim_idle` gjenvin idle-sides, forenlaste last og utdaterte svake hookar; i tillegg gjev `has_dirty_reclaim`, `raw_poll_handle` og `local_wake`.
- `WinDriver` har eigne `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` og `nop_with_buf`; med `net` aktiv gjev òg `wsa_ext_query_cnt`.
- `AuxDrain::drain` returnerer talet på elementar som vart prosesserte denne runden. `submit_wait` drainer registrerte kjelder éin gong før inngang til kjernen og éin gong etter retur, så element sendt av kjernetråden treng ikkje vente på timer; element frå andre trådar kjem med vekkinga.
- `WinWake` implementerer `RemoteWake`, og `wake` kan kallast frå kva som helst tråd. Etter at hankelen er stengd blir kalla til ei tomoperasjon; når målsyklus kjører eller det allereie er eit ventande varsel endrast berre fellesflagget, og berre når mål er idle vert vekking send. `post_cnt` tel faktiske sendinger til kjernen.

### Topologi-detektering og klokke

- `WinTopo` implementerer `Topology`, les prosessorar, NUMA-nodar og prosessorgupper, filtrerer etter prosess-tilgjengelege gupper og sorterer `allowed_cpu_li` etter node, fysisk kjerne, nummer. `pin_current` bender gjeldande tråd med gruppeaffinitet, `pin_verify` les attende gruppenr. og maske for verifikasjon.
- `WinClock` implementerer `Clock`; både `now_ns` og `mono_now_ns` les ytingskontor. Frekvens lesast og cachast berre ved fyrste query, og konvertering bruker 128-bitar midtverdi for å unngå overflow.
- `platform`-modulen finst berre i Windows-bygning, og `IS_NATIVE` er alltid sann.

### Generelle sokklar og buffert

Krever at `net`-eigenskap er slått på.

- `UnboundSock` kapslar inn skildar som ikkje allereie er tillagde ei syklus, implementerer `AsRawSocket` og `AsSocket`, kan sjå protokollfamille og type med `domain` og `sock_type`, og kan migrerast per verdi mellom trådar.
- `WinSock` er ein sokkel som er adoptert av syklusen, gjev `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` og `is_bound`, og implementerer `AsRawSocket`; med `tcp` aktiv implementerer den òg `AsKtlsFd`. Ved destruksjon kansellerst fyrst alle pågående operasjonar for hankelen, deretter lukkast skildaren.
- `WinBufPool` gjev `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` og `mapped_byte_cnt`; `WinManagedBuf` gjev `len`, `cap`, `is_empty`, `class`, `as_slice` og implementerer `Deref<[u8]>` og `AsRef<[u8]>`.
- `WinDriver` implementerer `NetDriver` og gjev `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` og `sock_close`. Alle sokklar opnast som overlap, ikkje-arvable, og settest i ikkje-blokkerande modus; ved adopsjon bindast dei til syklusport, og adressegjenbruk, `TCP_NODELAY`, send/mottaksbuffer og `IPV6_V6ONLY` blir applikerte etter `SockCfg`.

### TCP-transport

- Med `tcp`-eigenskap aktiv, implementerer `WinDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- `tcp_accept_unbound` mottar med `AcceptEx`; ny skildar opnast utanfor porten og kan migrerast til andre kjerner før adopsjon. `tcp_connect` og `tcp_connect_with` bruker `ConnectEx` for tilkopling; sistnevnte sender fyrstepakke med handaust.
- Vektorsend/mottak er avgrensa til 16 inline `WSABUF`; over dette flyttast det til haugen. `tcp_send_zc` er identisk med `tcp_send`; overlappende sending kopierer ikkje lenger kallar sin buffer.
- `tcp_recv_managed` ventar med nullbyte `WSARecv` til lesbar, les `FIONREAD` og lån minste storleiksklasse-poolblokk ved hint; når data er henta av andre lesarar, gjev poolblokk attende og ventar på nytt.
- Når både `fs` og `tcp` er slått på, bruker `WinDriver::send_file_handle` og `SendFileDriver::send_file_raw` `TransmitFile` for blokk-overføring, maks 0x7FFF_FFFE bytes per blokk; ved tidleg filslutt returnerer det sende byte-tal.

### UDP-batch og segmentering

Krever at `udp`-eigenskap er slått på.

- `WinDriver` implementerer `UdpDriver` og inneheld synkron konfigurasjon (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynkron enkels og batch send/mottak (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) og ikkje-blokkerande snøgge stigar (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Maks per batch er 64 datagram; segmentert sending maks 512 segment. `gso_max_seg` les `UDP_SEND_MSG_SIZE` for å sjå om leverandøren støtter USO; ved støtte returnerer den helle lastbudsjett, elles 1. Feil for ikkje-støtta segmentering eller over grenser fellar automatisk tilbake til per-pakke sending.
- `set_gro` brukar `UDP_RECV_MAX_COALESCED_SIZE` for å slå på mottaks-samlings; uaktive leverandørar ignorerer innstillinga. Kontrollbufferar i mottaks-meldingar vert validerast per lengd og offset; ved kutt eller korrupt stoppar dekodinga.
- `set_tos_ecn` skriv `IP_TOS` for IPv4 og `IPV6_TCLASS` for IPv6; mottakssida tar dei to lågaste bitene frå trafikkklassen i `IP_RECVTOS` eller `IPV6_RECVTCLASS` som ECN-kodepunkt.
- Datagram-sokklar set `SIO_UDP_CONNRESET = FALSE` ved adopsjon for å forhindre at ICMP-port-nåe-ikkje viser seg som `WSAECONNRESET` ved seinare mottak; samstundes slår dei på `IP_RECVTOS`, og IPv6 har i tillegg `IPV6_RECVTCLASS` og `IP_RECVTOS`.

### Unix-domenesokklar

Krever at `uds`-eigenskap er slått på.

- `WinDriver` implementerer `UdsDriver` og gjev `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`.
- Stigen må vera ein filsystemstige som kan koderast som UTF-8; tom stige, abstrakt namn med fyrste byte NUL, indre NUL og lengd inkludert slut-NUL som ikkje passar i `sun_path` vert alle avviste.
- Windows krev at målsokkelen for `ConnectEx` har lokal adresse først, dergrunnen binder klienten ein tre-byte tom adresse før tilkopling; `AcceptEx` reserverer full adressehøgd på begge sider per mottak pluss margen som dokumentasjonen krev.
- `uds_bind` ved `WSAEADDRINUSE` sjekkar oppføret: berre sokkelfil som framleis er reparsepunkt og der probe-tilkopling gjev `WSAECONNREFUSED` vert sletta og prøvd på nytt; aktive lyttarar, vanlege filer, katalogar og symboliske lankar vert latane.

### Filoperasjonar og null-kopier sending

Krever at `fs`-eigenskap er slått på.

- `WinFile` implementerer `AsRawHandle` og `Debug`. Hankelen lagrast som `Rc<OwnedHandle>`; kvar pågående operasjon held sin eigen klon, og etter at future er kansellert og verd er forkastad, vert hankelen stengd av siste innehavar.
- `WinDriver` implementerer `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` og `file_write_at` sendast til `IoRing` når tilgjengeleg; append-skriver og ikkje-støtta filhankelar gonger Overlapped. `file_sync` prefererer ring-flush, og ved feil sendast det til `FsOffload`. `file_set_len` og `file_alloc` fullførast med `SetFileInformationByHandle` si `FileEndOfFileInfo` og `FileAllocationInfo`; sistnevnte forstøyrer berre reservasjonen, ikkje krymper. `file_advise` endrar ikkje data og returnerer suksess direkte.
- `overlapped_read_at` og `overlapped_write_at` tvingar fullføringsport-stiga, noko som gjer det mogleg å teste fallback-greina på kjerne med ring-støtte. `fs_offload_pending_cnt` og `fs_offload_orphan_cnt` observerer ufullførte og kansellerte men ikkje-høstede oppgåver.
- `FsOffload` startast ved fyrste blokkerande filkall og køyrer i enkjarnas opne, sync, lengdeendring, forreservasjon, metadata og katalogoperasjonar; oppgåver sendast via kanal, og fullføringsresultat samt éin vekking returnerer til syklus. Når syklus sluttar, lukkast kanalen fyrst, deretter ventar tråden på avslutning.
- `ioring_info` returnerer `Option<IoRingSummary>`; `version`, `sq_size`, `cq_size` samt `can_read`, `can_write`, `can_flush`, `can_cancel` skildar gjeldande ring. `ioring_sentinel_cnt` og `ioring_cqe_cnt` tel vekking-postar og fullføringsitem. Når ring er utilgjengeleg, held alle operasjonar Overlapped-fallback.

### Konsollesignal

Krever at `signal`-eigenskap er slått på.

- `WinSignal` er ein konsolle-hendingssuskriftshankel; `WinDriver` implementerer `SignalDriver`: `signal_supported` returnerer `SignalSet::SHUTDOWN` og dekkjer interrupt, exit, steng, logg av og terminering (`CTRL_CLOSE_EVENT` mapper til `SignalKind::Close`; `SignalKind::Hangup` leverast berre av Unix og returnerer ikkje-støtta her). `signal_open` validerer forespurt sett, `signal_next` ventar på neste levering. Hankelen refererer berre svakt til tilhøyrande syklus; etter at syklus er øydelagd returnerer kalla feil. Bruk av hankelen via annan syklus sitt drivar vert avvist, og `signal_close` frigjer suskrifta idempotent. Før ny hankel opnast, høyst historiske leveringar fyrst – hendingar sprelsast ikkje på den.

### Cross-bygging utanfor Windows

På ikkje-Windows mål kompilarst ikkje drivar-, nettverk-, fil- og signal-modular; berre `WinError` og `From<WinError> for io::Error` vert eksporterte, og `platform`-modulen finst ikkje. Overordna workspace kan difor fullføre kryssplattform-kompiletering og kontroll på Linux, macOS og liknande miljø.

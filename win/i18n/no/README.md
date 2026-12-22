[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Windows-backend for hio-runtime, rettet mot MSVC-verktøykjeden, implementert direkte på completion ports og Windows 11 `IoRing`, som tilbyr prosessorysgruppetopologi, tværtråds-våkning, TCP, UDP, Unix-domainsokkeler og filprimitiver til enkelkjernutføringssykler.

Windows completion ports skiller ikke mellom hendelystyper; ett ventekall kan hente flere fullføringsposter samtidig. `hio_win` oppretter en privat port med konkurrensgrad 1 for hver syklus og konsentrerer innsending, henting og våkning i samme tråd. Når antallet logiske prosessorer overskrider 64, kodes affinitet etter prosessorysgrupper. Filsjiktet på Windows 11 samler `IoRing`-fullføringshendelser inn i samme port via `NtAssociateWaitCompletionPacket`; eldre kjerner og ikke-støtte operasjoner faller tilbake til Overlapped.

## Kjerneegenskaper

- Flere prosessorysgrupper: `WinTopo` leser prosessor kjerner, NUMA-noder og gruppeaffinitet via `GetLogicalProcessorInformationEx` og filtrerer vekk prosessorer som ikke er tilgjengelige for prosessen med `GetProcessGroupAffinity`. CPU-identifisering kodes som `gruppeid << 6 | posisjon innen gruppe`, og ved plassering kalles `SetThreadGroupAffinity`.
- Nullopslag fullføringsplasser: Hver pågående operasjon bruker en 64 byte stor, kasselinje-justert plass. De første 32 byte dekker nøyaktig et 64-biters `OVERLAPPED`, og adressen kjernen returnerer er selve plassen. En 4 KB-sides basadresse-cache kobler adresser tilbake til plasser; ukjente eller utgåtte adresser forkastes direkte uten referanse. Et enkelt `GetQueuedCompletionStatusEx`-kall henter inntil 256 poster.
- Våkning uten systemkall: `WinWake` bruker et delt flagg med tre tilstander – aktiv, varslet, inaktiv – for å koordinere sender og målsykkel. Når målsykken er aktiv eller allerede har et påvente varsel, endres kun det atomære flagget. Bare når målsykken er i hvile leveres en våkningspost via `PostQueuedCompletionStatus`.
- Eddert oppslag av utvidete pekere: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg` og `WSASendMsg` slås opp én gang per adressefamilie innenfor hver syklus, og resultatet caches – også ved feil. Ved initialisering sondres hver adressefamilie med `XP1_IFS_HANDLES`; ved støtte settes `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` og `FILE_SKIP_SET_EVENT_ON_HANDLE`, slik at synkron fullføring ikke lenger leverer poster.
- Forval mottak: `tcp_recv_managed` venter først på lesbarhet med en nullbytes-`WSARecv` uten å reservere buffer, leser deretter antall lesbare byte med `FIONREAD`, låner den nærmeste størrelsesklassen etter hint og leser inn alt på én gang.
- UDP-segmentering og samling: `UDP_SEND_MSG_SIZE` gir sender-side segmentering (USO) med inntil 512 segment per kall; IPv4-lastgren er 65507 byte, IPv6 65487 byte. `UDP_RECV_MAX_COALESCED_SIZE` slår på mottaker-side samling (URO); `UDP_COALESCED_INFO` og trafikktype dekodes fra `WSAMSG`-kontrollbufferen med grenjevalidering. Ved innregistrering av sokkel slås ICMP-portunåtlighetsfeil rapportering av med `SIO_UDP_CONNRESET`.
- Unix-domainsokkeler: `AF_UNIX`-strømsokkeler fra Windows 10. Stier kodes som UTF-8 og avsluttes med NUL; tomme stier, abstrakte navn, interne NUL-tegn og stier som overskrider lengdegrensen forkastes. Klienten binder et trebytes tomt adressefelt før tilkobling. Ved `WSAEADDRINUSE` slettes kun stam sokkelfiler som fortsatt er omløsningspunkter og der probe-tilkobling returnerer `WSAECONNREFUSED`.
- Fil- og katalogprimitiver: `IoRing` på Windows 11 hterer posisjonerte les/skriv og flush; append-skriving, metadataoperasjoner og eldre kjerner går via Overlapped. Blokkerende kall som åpnetimeout, endring av lengde og katalogoppføring delegeres til en trådstrekk `FsOffload` som startes ved første bruk. `TransmitFile` sender filintervall til sokkelen med en per-kallsgrense på 0x7FFF_FFFE byte.

## Funksjonssjalter

| Funksjonsnavn  | Aktiverer med | Ny kapasitet                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Standard tom feature | Ingen | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Ingen | Implementering av `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`                           |
| `tcp`      | `net`    | `TcpDriver`-implementering, `AcceptEx`/`ConnectEx`-tilkobling, vektorskjøtt, forval mottak                                   |
| `udp`      | `net`    | `UdpDriver`-implementering, partiske send/mottak med 64 pakker, USO/URO, ECN                                                         |
| `uds`      | `net`    | `UdsDriver`-implementering, `AF_UNIX`-stierkoding og opprydding av stamstier                                                  |
| `fs`       | Ingen | `WinFile`, `IoRingSummary`, `FsDriver`-implementering, `IoRing`-sonding og `FsOffload`                            |
| `signal`   | Ingen | `WinSignal`, `SignalDriver`-implementering, `simulate_ctrl_event`                                             |

Når både `fs` og `tcp` er aktivert, implementerer `WinDriver` i tillegg `SendFileDriver` og tilbyr `send_file_handle` og `send_file_raw` som bruker `TransmitFile` for fil-til-sokkel-overføring.

## Filoppbygning

- `src/lib.rs`: Modulorganisasjon, funksjonssjalter og offentlig eksport fra crate-roten.
- `src/error.rs`: `WinError` og konvertering til `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, plass-tabell, sideadresse-cache og completion port-henting.
- `src/topo.rs`: `WinTopo`, prosessorysgrupp- og NUMA-sonding, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: Tretts-aktivitetsflagg og `PostQueuedCompletionStatus`-våkning, implementerer `WinWake`.
- `src/ioring.rs`: Dynamisk lasting av `IoRing`, `IoRingBridge`, `IoRingSummary` og assosiasjon av ventefullføringspakker.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock-utvidelses-cache og adressekoding.
- `src/tcp.rs`: `TcpDriver`-implementering, `AcceptEx`/`ConnectEx`, vektorskjøtt, forval mottak og `TransmitFile`.
- `src/udp.rs`: `UdpDriver`-implementering, partiske send/mottak, USO/URO-kontrollsider og pakkevis fallback.
- `src/uds.rs`: `UdsDriver`-implementering, lokaladressekoding og opprydding av stamstier.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` og Overlapped-filprimitiver.
- `src/signal.rs`: Konsollhendelsessubskripsjon og `WinSignal`.
- `examples/wake_cancel.rs`: Demo av tværtråds-våkning, aux-drain, stagget innsending og opprydding av inaktive.

## Bruk og grensesnitt

Følgende fullt kjørbart eksempel tilsvarer `examples/wake_cancel.rs`:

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

### Basissyklus og tværtråds-våkning

- `WinPlatform` implementerer `Platform`. `probe_topo` returnerer `WinTopo`. `new_driver` lager en `Rc<WinDriver>` bundet til gjeldende tråd og en `WinWake` som kan overføres tværtråds. `WinDriver::new` er et ekvivalent alternativ.
- `WinDriver` implementerer `IoDriver`: `flush_submit` drenerer først aux-kilder og signal-leveringer og ved aktiv `fs` flushes ringlegen. `submit_wait(None)` venter på fullføring, våkning eller signal; `Some(d)` begrenser ventetid, null ventetid gjør ett ikke-blokkerende hent. `reclaim_idle` gjenvinne inaktive plasssides, foreldrelast og utgåtte svake haker. I tillegg tilbys `has_dirty_reclaim`, `raw_poll_handle` og `local_wake`.
- `WinDriver` har innebygd `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` og `nop_with_buf`. Ved aktiv `net` tilbys også `wsa_ext_query_cnt`.
- `AuxDrain::drain` returnerer antall prosessed poster i runden. `submit_wait` drenerer registrerte kilder én gang før kjernegang og én gang ved retur, slik at poster som hovedtråden legger inn ikke trenger å vente på en tidsavkjærrer, mens poster fra andre tråder ankommer sammen med våkningen.
- `WinWake` implementerer `RemoteWake`. `wake` kan kalles fra vilkårlig tråd. Etter at hankelen er lukket blir kallet en no-op. Når målsykken er aktiv eller allerede har et påvente varsel, endres kun det delte flagget; først når målsykken er i hvile leveres en våkningspost. `post_cnt` teller leveringer som faktisk når kjernen.

### Topologisonding og ur

- `WinTopo` implementerer `Topology`, leser prosessor kjerner, NUMA-noder og prosessorysgrupper, filtrerer etter grupper tilgjengelige for prosessen og sorterer `allowed_cpu_li` etter node, fysisk kjernenummer og identifikator. `pin_current` binder gjeldende tråd med gruppeaffinitet. `pin_verify` leser tilbake gruppeid og maske for verifisering.
- `WinClock` implementerer `Clock`. Både `now_ns` og `mono_now_ns` leser ytelseskjerner. Frekvensen leses og caches kun ved første spørring, og konvertering bruker en 128-biters mellomverdi for å unngå overflow.
- Modulen `platform` finnes kun i Windows-bygginger. `IS_NATIVE` er alltid sant.

### Generiske sokkeler og buffere

Krever at `net`-feature er aktivert.

- `UnboundSock` kapsler en deskriptor som ennå ikke er tildelt en syklus, implementerer `AsRawSocket` og `AsSocket`. `domain` og `sock_type` viser henholdsvis protokollfamilie og type. Kan overføres per verdi tværtråds.
- `WinSock` er en sokkel som allerede er vedtatt av en syklus. Tilbyr `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` og `is_bound`. Implementerer `AsRawSocket`. Ved aktiv `tcp` implementeres også `AsKtlsFd`. Ved destruksjon kanselleres først alle pågående operasjoner for hankelen, deretter lukkes deskriptoren.
- `WinBufPool` tilbyr `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` og `mapped_byte_cnt`. `WinManagedBuf` tilbyr `len`, `cap`, `is_empty`, `class` og `as_slice`, og implementerer `Deref<[u8]>` og `AsRef<[u8]>`.
- `WinDriver` implementerer `NetDriver` og tilbyr `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` og `sock_close`. Alle sokkeler åpnes som overlappede, ikke-arv, og settes til ikke-blokkerende. Ved innregistrering binds de til syklusegen port og `SockCfg` anvender adressegjenbruk, `TCP_NODELAY`, send/mottaksbufre og `IPV6_V6ONLY`.

### TCP-overføring

- Ved aktiv `tcp` implementerer `WinDriver` `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- `tcp_accept_unbound` mottar via `AcceptEx`. Den nye deskriptoren åpnes utenfor porten og kan først flyttes til en annen kjern før den vedtas. `tcp_connect` og `tcp_connect_with` bruker `ConnectEx` for tilkobling; sistnevnte sender den første pakken sammen med håndtrykket.
- Vektorskjøtt bruker inntil 16 inline `WSABUF`; over dette flyttes data til dynamisk minne. `tcp_send_zc` advir som `tcp_send` – overlappede send kopierer ikke lenger kallerens buffer.
- `tcp_recv_managed` venter på lesbarhet med en nullbytes-`WSARecv`, leser `FIONREAD` og låner deretter den minste tilgjengelige blokken fra poolen etter hint. Hvis dataene er hentet av en annen leser, returneres blokken og ventingen gjenopptas.
- Når både `fs` og `tcp` er aktivert, bruker `WinDriver::send_file_handle` og `SendFileDriver::send_file_raw` `TransmitFile` for blokkvis overføring med en blokksgrense på 0x7FFF_FFFE byte. Ved tidlig filslutt returneres antall sendte byte.

### UDP-partier og segmentering

Krever at `udp`-feature er aktivert.

- `WinDriver` implementerer `UdpDriver` med synkron konfigurasjon (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynkron enkel- og partisom send/mottak (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) og ikke-blokkerende hurtigstier (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Maks 64 datagram per parti, inntil 512 segment for segmentert sending. `gso_max_seg` leser `UDP_SEND_MSG_SIZE` for å sjekke om leverandøren støtter USO; ved støtte returneres hele lastbudsjettet, ellers 1. Feil ved manglende segmenteringstøtte eller overskridelse faller automatisk tilbake til pakkevis sending.
- `set_gro` slår på mottaksamling via `UDP_RECV_MAX_COALESCED_SIZE`; utilgjelige leverandører ignorerer innstillingen. Kontrollbufferen i mottaksmeddelser valideres poster for poster etter lengde og avvik; avkuttet eller skadet meddelelse stopper dekoding.
- `set_tos_ecn` skriver `IP_TOS` for IPv4 og `IPV6_TCLASS` for IPv6. Mottakeren henter de to laveste bitene fra trafikktypen levert via `IP_RECVTOS` eller `IPV6_RECVTCLASS` som ECN-kodepunkt.
- Datagram-sokkeler settes ved innregistrering til `SIO_UDP_CONNRESET = FALSE` for å forhindre at ICMP-portunåtlighet manifesteres som `WSAECONNRESET` ved senere mottak. `IP_RECVTOS` slås på samtidig; IPv6 slår i tillegg på `IPV6_RECVTCLASS` og `IP_RECVTOS`.

### Unix-domainsokkeler

Krever at `uds`-feature er aktivert.

- `WinDriver` implementerer `UdsDriver` og tilbyr `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`.
- Stier må være filstissystemstier som kan kodes som UTF-8. Tomme stier, abstrakte navn med NUL som første byte, interne NUL-tegn og stier som med avsluttende NUL ikke passer i `sun_path` forkastes.
- Windows krever at målsokkelen i `ConnectEx` har en lokal adresse først, derfor binder klienten et trebytes tomt adressefelt. `AcceptEx` reserverer fullstendige adresseopplysninger for begge sider pluss den dokumenterte marginen ved hver mottak.
- `uds_bind` sjekker oppføringen ved `WSAEADDRINUSE`: kun sokkelfiler som fortsatt er omløsningspunkter og der probe-tilkobling returnerer `WSAECONNREFUSED` slettes og forsøkes på nytt. Aktive lyttendere, vanlige filer, kataloger og symbolske lenker forblir uendret.

### Filoperasjoner og nullkopi-send

Krever at `fs`-feature er aktivert.

- `WinFile` implementerer `AsRawHandle` og `Debug`. Hankelen lagres som `Rc<OwnedHandle>`; hver pågående operasjon holder sin egen klone, og etter at future-en er kansellert og verdien kastet, lukkes hankelen av sist eier.
- `WinDriver` implementerer `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close` samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` og `file_write_at` sendes til `IoRing` ved tilgjengelighet; append-skriving og ikke-støtte filhanker går via Overlapped. `file_sync` foretrekker ring-flush og faller tilbake til `FsOffload` ved feil. `file_set_len` og `file_alloc` utføres med henholdsvis `FileEndOfFileInfo` og `FileAllocationInfo` via `SetFileInformationByHandle`; sistnevnte utvider kun reserveringen, den reduserer den ikke. `file_advise` endrer ikke data og returnerer suksess direkte.
- `overlapped_read_at` og `overlapped_write_at` tvinges gjennom completion-port-stien for å muliggjøre verifisering av fallback-grener på kjerner med ringsupport. `fs_offload_pending_cnt` og `fs_offload_orphan_cnt` overvaker henholdsvis ufullførte og kansellerte men ikke hentede oppgaver.
- `FsOffload` startes ved første blokkerende filkall og kjører i én tråd for åpning, synkronisering, lengdeendring, preallokering, metadata og katalogoperasjoner. Oppgaver leveres via en kanal; fullføringsresultat og én våkning returneres til syklusen. Ved syklusavslutning lukkes kanalen før tråden ventet på fullføring.
- `ioring_info` returnerer `Option<IoRingSummary>` der `version`, `sq_size`, `cq_size` samt `can_read`, `can_write`, `can_flush`, `can_cancel` beskriver gjeldende ring. `ioring_sentinel_cnt` og `ioring_cqe_cnt` teller henholdsvis våkningsposter og fullføringsposter. Når ringen er utilgjengelig holdes alle operasjoner med Overlapped-fallback.

### Konsollsignaler

Krever at `signal`-feature er aktivert.

- `WinSignal` er et konsollhendelsessubskripsjonshankel. `WinDriver` implementerer `SignalDriver`: `signal_supported` returnerer `SignalSet::SHUTDOWN`, som dekker avbrytelse, avslutning, stenging, avlogging og terminering (`CTRL_CLOSE_EVENT` kartlegges til `SignalKind::Close`, mens `SignalKind::Hangup` kun tilbys av Unix og returneres som ikke-støttet). `signal_open` validerer det ettertrakne settet, `signal_next` venter på neste levering. Hankelen holder kun en svak referanse til sin syklus; etter at syklusen er ødelagt returneres feil. Bruk av hankelen via en annen syklus' driver forkastes. `signal_close` slipper abonnementet idempotent. Før en ny hankel åpnes, hentes historiske leveringer først slik at hendelser ikke spilles på nytt på den.

### Ikke-Windows kryssbygging

På ikke-Windows-mål kompileres ikke driver-, nett-, fil- og signalmoduler; kun `WinError` og `From<WinError> for io::Error` eksporteres, og `platform`-modulen finnes ikke. Det overliggende arbeidsområdet kan derfor fullføre plattform-agnostisk kompilering og inspeksjon på miljøer som Linux, macOS og lignende.

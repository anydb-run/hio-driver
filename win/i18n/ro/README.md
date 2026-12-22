[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Backend-ul Windows pentru timpul de rulare hio, orientat către lanțul de instrumente MSVC, implementat direct pe baza porturilor de finalizare și a `IoRing` din Windows 11, oferă buclelor de execuție pe un singur nucleu topologia grupurilor de procesoare, trezirea între fire, primitive pentru TCP, UDP, socluri de domeniu Unix și fișiere.

Porturile de finalizare din Windows nu disting tipurile de evenimente; o singură așteptare poate colecta simultan mai multe înregistrări de finalizare. `hio_win` creează pentru fiecare buclă un port privat cu concurență de 1, concentrând trimiterea, recoltarea și trezirea în același fir; când există mai mult de 64 de procesoare logice, afinitatea se codifică pe grupuri de procesoare. Stratul de fișiere pe Windows 11 redirectionează evenimentele de finalizare `IoRing` prin `NtAssociateWaitCompletionPacket` către același port; nucleele vechi și operațiunile nesuportate revin la Overlapped.

## Caracteristici principale

- Mai multe grupuri de procesoare: `WinTopo` citește nucleele de procesor, nodurile NUMA și afinitatea de grup prin `GetLogicalProcessorInformationEx` și filtrează procesoarele indisponibile pentru proces cu `GetProcessGroupAffinity`; identificatorul CPU se codifică ca `număr_grup << 6 | poziție_în_grup`, iar la plasare se apelează `SetThreadGroupAffinity`.
- Sloturi de finalizare cu alocare zero: fiecare operație în curs ocupă un slot de 64 de octeți, aliniat la linia de cache; primii 32 de octeți acoperă exact structura de 64 de biți `OVERLAPPED`, iar adresa returnată de nucleu este chiar adresa slotului; un cache de adrese de bază pe pagini de 4 KB rezolvă adresele înapoi în sloturi, adresele străine sau expirate fiind eliminate direct, fără a fi dereferențiate. O singură apelare `GetQueuedCompletionStatusEx` colectează cel mult 256 de înregistrări.
- Trezire fără apel de sistem: `WinWake` coordonează expeditorul și bucla țintă printr-o flag comună cu trei stări: rulare, notificat, inactiv. Dacă bucla țintă rulează sau are deja o notificare în așteptare, se modifică doar flagul atomic; înregistrarea de trezire se postează prin `PostQueuedCompletionStatus` doar când ținta a intrat în stare inactivă.
- Rezolvare lăentoasă a pointerilor extinși: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` sunt interogate o singură dată per buclă, pe familie de adrese, iar rezultatele se pachează, inclusiv eșecurile. La inițializare, se probează fiecare familie de adrese cu `XP1_IFS_HANDLES`; la suport, se setează `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` și `FILE_SKIP_SET_EVENT_ON_HANDLE`, astfel încât finalizările sincrone nu mai posteză înregistrări.
- Recepție gestionată: `tcp_recv_managed` așteaptă mai întâi citibilitatea cu un `WSARecv` de zero octeți, fără a ocupa buffer; apoi citește numărul de octeți disponibili prin `FIONREAD`, împrumută clasa de dimensiune cea mai apropiată indicată de hint și citeste totul într-o singură operație.
- Fragmentare și coalescență UDP: `UDP_SEND_MSG_SIZE` oferă fragmentare pe partea de trimitere (USO), cel mult 512 de segmente per operație, plafon de sarcină de 65507 octeți pentru IPv4 și 65487 octeți pentru IPv6; `UDP_RECV_MAX_COALESCED_SIZE` activează coalescența pe partea de recepție (URO), iar `UDP_COALESCED_INFO` și clasa de trafic se decodează din bufferul de control `WSAMSG` cu verificare a limitelor. La adoptia soclului, `SIO_UDP_CONNRESET` dezactivează raportarea erorilor ICMP de port inaccesibil.
- Socle de domeniu Unix: socluri stream `AF_UNIX` de la Windows 10, cu cale codificată în UTF-8 și terminată prin NUL; se refuză calea goală, numele abstract, NUL intern și calea excesiv de lungă; clientul leagă mai întâi o adresă goală de trei octeți înainte de conectare. În caz de `WSAEADDRINUSE`, se șterge doar fișierul de soclu vechi care este încă un punct de reanaliză și pentru care conexiunea de probă returnează `WSAECONNREFUSED`.
- Primitive de fișiere și directoare: `IoRing` din Windows 11 gestionează citire/scriere cu poziționare și flush; scrierea în mod append, operațiile de metadate și nucleele vechi trec pe Overlapped; apelurile blocante precum deschiderea cu timeout, rescrierea lungimii, enumerarea directoarelor sunt delegate firului unic `FsOffload`, pornit la prima utilizare. `TransmitFile` transmite intervale de fișier în soclu, cu plafon de 0x7FFF_FFFE octeți per operație.

## Comutatoare de funcții

| Nume funcție     | Activatează odată | Capabilități noi                                                                                            |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Funcție implicită goală | Niciuna       | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Niciuna | Implementarea `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`                           |
| `tcp`      | `net`    | Implementarea `TcpDriver`, conectare cu `AcceptEx`/`ConnectEx`, trimitere/recepție vectorială, recepție gestionată                                   |
| `udp`      | `net`    | Implementarea `UdpDriver`, trimitere/recepție în loturi de 64 de pachete, USO/URO, ECN                                                         |
| `uds`      | `net`    | Implementarea `UdsDriver`, codificare cale `AF_UNIX` și reciclare căi vechi                                                  |
| `fs`       | Niciuna | `WinFile`, `IoRingSummary`, implementarea `FsDriver`, detectare `IoRing` și `FsOffload`                            |
| `signal`   | Niciuna | `WinSignal`, implementarea `SignalDriver`, `simulate_ctrl_event`                                             |

Când `fs` și `tcp` sunt activate simultan, `WinDriver` implementează suplimentar `SendFileDriver` și oferă `send_file_handle` și `send_file_raw`, folosind `TransmitFile` pentru transferul fișier-în-soclu.

## Structura fișierelor

- `src/lib.rs`: organizarea modulelor, comutatoarele de funcții și exporturile publice la rădăcina crate-ului.
- `src/error.rs`: `WinError` și conversia spre `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, tabela de sloturi, cache-ul de adrese de pagini și recoltarea portului de finalizare.
- `src/topo.rs`: `WinTopo`, detectarea grupurilor de procesoare și a topologiei NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: flag treaz cu trei stări și trezire prin `PostQueuedCompletionStatus`, implementarea `WinWake`.
- `src/ioring.rs`: încărcarea dinamică a `IoRing`, `IoRingBridge`, `IoRingSummary` și asocierea pachetelor de așteptare de finalizare.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, cache extinsii Winsock și codificarea adreselor.
- `src/tcp.rs`: implementarea `TcpDriver`, `AcceptEx`/`ConnectEx`, trimitere/recepție vectorială, recepție gestionată și `TransmitFile`.
- `src/udp.rs`: implementarea `UdpDriver`, trimitere/recepție în loturi, mesaje de control USO/URO și revenire la trimiterea pe pachet.
- `src/uds.rs`: implementarea `UdsDriver`, codificarea adreselor locale și reciclarea căilor vechi.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` și primitive de fișiere Overlapped.
- `src/signal.rs`: abonarea la evenimente de consolă și `WinSignal`.
- `examples/wake_cancel.rs`: demonstrația trezirii între fire, golirea auxiliară, trimiterea temporizată și reciclarea stării inactive.

## Utilizare și interfață

Următorul exemplu complet și executabil corespunde fișierului `examples/wake_cancel.rs`:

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

### Driver de bază și trezire între fire

- `WinPlatform` implementează `Platform`, `probe_topo` returnează `WinTopo`, `new_driver` creează un `Rc<WinDriver>` legat de firul curent și un `WinWake` transmișibil între fire; `WinDriver::new` este echivalent și utilizabil.
- `WinDriver` implementează `IoDriver`: `flush_submit` golește mai întâi sursele auxiliare și livrările de semnal, la activarea `fs` se mai flush-uiște coada circulară; `submit_wait(None)` așteaptă finalizare, trezire sau semnal, `Some(d)` limitează durata așteptării, durata zero efectuează doar o singură recoltare neblocantă; `reclaim_idle` recuperează paginile de sloturi inactive, sarcinile orfane și cârcele slabe expirate; se oferă și `has_dirty_reclaim`, `raw_poll_handle` și `local_wake`.
- `WinDriver` include `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` și `nop_with_buf`; la activarea `net` se oferă și `wsa_ext_query_cnt`.
- `AuxDrain::drain` returnează numărul de intrări procesate în acest tur. `submit_wait` golește sursele înregistrate o dată înainte de intrarea în nucleu și o dată după revenire, astfel încât intrările push-uite de firul principal nu trebuie să aștepte cronometrul, iar cele push-uite de alte fire ajung odată cu trezirea.
- `WinWake` implementează `RemoteWake`, iar `wake` poate fi apelat din orice fir. După închiderea descrișorului, apelul devine o operație nulă; dacă bucla țintă rulează sau are deja o notificare în așteptare, se modifică doar flagul comun; înregistrarea de trezire se postează doar când ținta este inactivă. `post_cnt` numără efectiv livrările intrate în nucleu.

### Detectarea topologiei și ceasul

- `WinTopo` implementează `Topology`, citește nucleele de procesor, nodurile NUMA și grupurile de procesoare, filtrează după grupurile disponibile pentru proces și sortează `allowed_cpu_li` după nod, nucleu fizic și număr. `pin_current` leagă firul curent prin afinitate de grup, iar `pin_verify` citește înapoi numărul de grup și verifică masca.
- `WinClock` implementează `Clock`, iar `now_ns` și `mono_now_ns` citesc ambele contorul de performanță; frecvența se citește și se pachează doar la prima interogare, conversia folosind o valoare intermediară de 128 de biți pentru a evita depășirea.
- Modulul `platform` există doar în compilările Windows, `IS_NATIVE` este mereu adevărat.

### Socluri și bufferuri generice

Necesită activarea funcției `net`.

- `UnboundSock` encapsulează un descrișor care nu a fost încă afiat unei bucle, implementează `AsRawSocket` și `AsSocket`, permitând vizualizarea familiei de protocoale și tipului prin `domain` și `sock_type`, și poate fi mutat pe valoare între fire.
- `WinSock` este un soclu deja adoptat de buclă, oferă `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` și `is_bound`, implementează `AsRawSocket`; la activarea `tcp` implementează și `AsKtlsFd`. La destructoare se anulează mai întâi toate operațiile în curs pentru acest descrișor, apoi se închide descrișorul.
- `WinBufPool` oferă `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` și `mapped_byte_cnt`; `WinManagedBuf` oferă `len`, `cap`, `is_empty`, `class`, `as_slice` și implementează `Deref<[u8]>` și `AsRef<[u8]>`.
- `WinDriver` implementează `NetDriver` și oferă `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` și `sock_close`. Toate soclurile se deschid în mod suprapus, non-eritabil și se setează neblocant; la adoptare sunt legate de portul buclei curente, iar conform `SockCfg` se aplică reciclarea adreselor, `TCP_NODELAY`, bufferuri de trimitere/recepție și `IPV6_V6ONLY`.

### Transfer TCP

- După activarea funcției `tcp`, `WinDriver` implementează `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` și `tcp_shutdown`.
- `tcp_accept_unbound` primește cu `AcceptEx`, noul descrișor se deschide în afara portului și poate fi mai întâi mutat pe alt nucleu înainte de adoptare; `tcp_connect` și `tcp_connect_with` stabilesc conexiunea cu `ConnectEx`, iar cel de-al doilea trimite primul pachet odată cu macheta.
- Trimiterea/recepția vectorială este limitată la 16 intrări `WSABUF` inline, dincolo de care se mută pe heap; `tcp_send_zc` este identic cu `tcp_send`, iar trimiterea suprapusă nu mai copiază bufferul apelantului.
- `tcp_recv_managed` așteaptă citibilitatea cu un `WSARecv` de zero octeți, citește `FIONREAD` și apoi împrumută cel mai mic bloc din pool indicat de hint; dacă datele au fost prelevate de alt cititor, blocul se returnează în pool și se reia așteptarea.
- Când `fs` și `tcp` sunt activate simultan, `WinDriver::send_file_handle` și `SendFileDriver::send_file_raw` transferă datele bloc cu bloc prin `TransmitFile`, cu plafon de 0x7FFF_FFFE octeți pe bloc; dacă fișierul se termină mai devreme, se returnează numărul de octeți trimiși.

### Procesare UDP în loturi și fragmentare

Necesită activarea funcției `udp`.

- `WinDriver` implementează `UdpDriver`, cuprinzând configurarea sincronă (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), trimitere/recepție asincronă pe pachet și în loturi (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) și căi rapide neblocante (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Plafonul per lot este de 64 de datagramă, iar fragmentarea de trimitere are cel mult 512 de segmente. `gso_max_seg` citește `UDP_SEND_MSG_SIZE` pentru a determina dacă furnizorul suportă USO; la suport returnează bugetul total de sarcină, altfel returnează 1; erorile de nesuportare a fragmentării sau depășire revin automat la trimiterea pe pachet.
- `set_gro` activează coalescența de recepție prin `UDP_RECV_MAX_COALESCED_SIZE`; furnizorii care nu o suportă ignorează setarea. Bufferurile de control ale mesajelor de recepție se verifică intrare cu intrare după lungime și deplasare; la trunchiere sau corupere, decodarea se oprește.
- `set_tos_ecn` scrie `IP_TOS` pentru IPv4 și `IPV6_TCLASS` pentru IPv6; partea de recepție extrage cei doi biți inferiori din clasa de trafic atașată prin `IP_RECVTOS` sau `IPV6_RECVTCLASS` ca punct de codificare ECN.
- Soclurile datagramă la adoptare seteză `SIO_UDP_CONNRESET = FALSE` pentru a preveni ca erorile ICMP de port inaccesibil să apară ca `WSAECONNRESET` la recepții ulterioare; se activează simultan `IP_RECVTOS`, iar pentru IPv6 și `IPV6_RECVTCLASS` cu `IP_RECVTOS`.

### Socluri de domeniu Unix

Necesită activarea funcției `uds`.

- `WinDriver` implementează `UdsDriver` și oferă `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` și `uds_shutdown`.
- Calea trebuie să fie o cale de sistem de fișiere codificabilă în UTF-8; calea goală, numele abstract cu primul octet NUL, NUL intern și lungimea care nu se încapă în `sun_path` inclusiv NUL final sunt refuzate.
- Windows impune ca soclul țintă al `ConnectEx` să aibă deja o adresă locală, de aceea clientul leagă mai întâi o adresă goală de trei octeți; `AcceptEx` rezervă la fiecare recepție stocarea completă a adreselor ambelor părți, plus marja cerută de documentație.
- La întâlnirea cu `WSAEADDRINUSE`, `uds_bind` inspectează intrarea: se șterge și se reia doar fișierul de soclu care este încă un punct de reanaliză și pentru care conexiunea de probă returnează `WSAECONNREFUSED`; ascultătorii activi, fișierele obișnuite, directoarele și simbolurile link rămân neschimbate.

### Operații cu fișiere și trimitere cu copiere zero

Necesită activarea funcției `fs`.

- `WinFile` implementează `AsRawHandle` și `Debug`. Descrișorul se păstrează ca `Rc<OwnedHandle>`, fiecare operație în curs deține propria clonă; după anularea future-ului și abandonarea valorii, închiderea revine ultimului deținător.
- `WinDriver` implementează `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, precum și `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` și `file_write_at` se trimit pe `IoRing` când este disponibil; scrierea în mod append și descrișoarele de fișier nesuportate trec pe Overlapped; `file_sync` preferă flush-ul circular, iar la eșec se delegă către `FsOffload`; `file_set_len` și `file_alloc` se realizează prin `FileEndOfFileInfo` și `FileAllocationInfo` din `SetFileInformationByHandle`, cel de-al doilea doar extinde rezerva, nu o micșorează; `file_advise` nu modifică datele, returnează direct succes.
- `overlapped_read_at` și `overlapped_write_at` forțează calea portului de finalizare, facilitând validarea ramurii de revenire pe un nucleu care suportă inelul. `fs_offload_pending_cnt` și `fs_offload_orphan_cnt` monitorizează sarcinile neterminate și cele anulate dar nerecoltate.
- `FsOffload` se pornește la prima apelare blocantă de fișier, un singur fir executând deschiderea, sincronizarea, redimensionarea, prealocarea, operațiile de metadate și de directoare; sarcinile sosesc prin canal, rezultatul completării și o trezire se întorc buclei; la ieșirea buclei, canalul se închide mai întâi, apoi se așteaptă terminarea firului.
- `ioring_info` returnează `Option<IoRingSummary>`, în care `version`, `sq_size`, `cq_size` precum și `can_read`, `can_write`, `can_flush`, `can_cancel` descriu inelul curent; `ioring_sentinel_cnt` și `ioring_cqe_cnt` numără înregistrările de trezire și elementele de finalizare. Când inelul nu este disponibil, toate operațiile rămân cu revenirea Overlapped.

### Semnale de consolă

Necesită activarea funcției `signal`.

- `WinSignal` este un descrișor de abonare la evenimente de consolă, iar `WinDriver` implementează `SignalDriver`: `signal_supported` returnează `SignalSet::SHUTDOWN`, acoperind întrerupere, ieșire, închidere, deconectare și terminare (`CTRL_CLOSE_EVENT` este mapat la `SignalKind::Close`, `SignalKind::Hangup` este oferit doar de Unix, aici se returnează nesuportat); `signal_open` validează mulțimea cerută, `signal_next` așteaptă următoarea livrare. Descrișorul deține doar o referință slabă la bucla sa; după distrugerea buclei, apelul returnează eroare; utilizarea descrișorului prin driverul unei alte bucle este refuzată, iar `signal_close` eliberează idempotent abonarea. Înainte de deschiderea unui descrișor nou se recoltează livrările anterioare, evenimentele nu se redau pe el.

### Compilare încrucișată non-Windows

Pe ținte non-Windows nu se compilează modulele de driver, rețea, fișiere și semnale; se exportă doar `WinError` și `From<WinError> for io::Error`, iar modulul `platform` nu există. Spațiul de lucru superior poate astfel finaliza compilarea și verificarea cross-platform pe medii Linux, macOS etc.

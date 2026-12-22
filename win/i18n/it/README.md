[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Backend Windows per il runtime hio, orientato alla toolchain MSVC, implementato direttamente sui completion port e su `IoRing` di Windows 11; fornisce al loop di esecuzione single-core topologia dei gruppi di processori, wake inter-thread e primitive TCP, UDP, socket di dominio Unix e file.

I completion port di Windows non distinguono il tipo di evento: una singola attesa può raccogliere simultaneamente più record di completamento. `hio_win` crea per ogni loop una porta privata con parallelismo 1, convergendo submit, harvest e wake sullo stesso thread; con più di 64 processori logici l'affinità viene codificata per gruppo di processori. Lo strato file, su Windows 11, instrada gli eventi di completamento di `IoRing` nella stessa porta tramite `NtAssociateWaitCompletionPacket`; su kernel precedenti e per operazioni non supportate si ricorre al fallback Overlapped.

## Caratteristiche principali

- Multi-gruppo di processori: `WinTopo` legge core, nodi NUMA e affinità di gruppo tramite `GetLogicalProcessorInformationEx` e usa `GetProcessGroupAffinity` per filtrare i processori non disponibili al processo; l'identificatore CPU è codificato come `numero gruppo << 6 | bit nel gruppo` e il placement richiama `SetThreadGroupAffinity`.
- Slot di completamento a zero allocazione: ogni operazione in corso occupa uno slot di 64 byte allineato a cache line, di cui i primi 32 byte coprono esattamente un `OVERLAPPED` a 64 bit; l'indirizzo restituito dal kernel è l'indirizzo dello slot. Una cache di base di pagina da 4 KB risolve l'indirizzo allo slot; indirizzi estranei o scaduti vengono scartati senza dereferenziamento. Una singola `GetQueuedCompletionStatusEx` raccoglie al massimo 256 record.
- Wake senza chiamate di sistema: `WinWake` coordina mittente e loop di destinazione tramite una flag condivisa a tre stati (running, notified, idle); se il loop di destinazione è attivo o ha già una notifica pendente, si modifica solo la flag atomica; il record di wake viene consegnato con `PostQueuedCompletionStatus` solo quando il destinatario è in idle.
- Risoluzione pigra dei puntatori estesi: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg`, `WSASendMsg` vengono interrogati una volta per famiglia di indirizzi all'interno di ogni loop e il risultato viene memorizzato in cache, inclusi i fallimenti. All'avvio si usa `XP1_IFS_HANDLES` per sondare ciascuna famiglia di indirizzi; in caso di supporto si impostano `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` e `FILE_SKIP_SET_EVENT_ON_HANDLE`, eliminando l'invio di record per i completamenti sincroni.
- Ricezione gestita: `tcp_recv_managed` attende la leggibilità con una `WSARecv` a zero byte, senza occupare buffer; quindi legge il numero di byte disponibili con `FIONREAD`, prende in prestito la classe di dimensione più vicina al suggerimento e legge tutto in un'unica operazione.
- Framing e coalescing UDP: `UDP_SEND_MSG_SIZE` abilita la frammentazione in uscita (USO), con al massimo 512 segmenti per singola invio; il limite di payload è 65507 byte per IPv4 e 65487 per IPv6. `UDP_RECV_MAX_COALESCED_SIZE` attiva il coalescing in ricezione (URO); `UDP_COALESCED_INFO` e la classe di traffico vengono decodificati dai buffer di controllo di `WSAMSG` con validazione dei limiti. All'adozione del socket, `SIO_UDP_CONNRESET` disattiva la segnalazione degli errori ICMP port-unreachable.
- Socket di dominio Unix: socket stream `AF_UNIX` da Windows 10 in poi; i percorsi sono codificati in UTF-8 e terminati con NUL; vengono rifiutati percorsi vuoti, nomi astratti, NUL interni e percorsi eccessivamente lunghi. Il client binding prima di connettersi un indirizzo vuoto di tre byte. In caso di `WSAEADDRINUSE` si rimuove solo il file socket obsoleto che è ancora un reparse point e per cui una connessione di sondaggio restituisce `WSAECONNREFUSED`.
- Primitivi file e directory: su Windows 11 `IoRing` gestisce letture/scritture posizionate e flush; scritture in append, operazioni su metadati e kernel precedenti passano tramite Overlapped. Le chiamate bloccanti (apertura con timeout, modifica della lunghezza, enumerazione directory) vengono delegate a `FsOffload` single-thread, avviato al primo utilizzo. `TransmitFile` sposta gli intervalli di file nel socket, con un limite di 0x7FFF_FFFE byte per singola operazione.

## Controllo delle feature

| Nome feature | Attiva anche | Capacità aggiuntive                                                                                |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Feature vuota predefinita | Nessuna | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Nessuna  | Implementazione di `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`             |
| `tcp`      | `net`    | Implementazione di `TcpDriver`, connessione `AcceptEx`/`ConnectEx`, I/O vettoriale, ricezione gestita |
| `udp`      | `net`    | Implementazione di `UdpDriver`, batch I/O di 64 pacchetti, USO/URO, ECN                             |
| `uds`      | `net`    | Implementazione di `UdsDriver`, codifica percorsi `AF_UNIX` e pulizia percorsi obsoleti              |
| `fs`       | Nessuna  | `WinFile`, `IoRingSummary`, implementazione di `FsDriver`, rilevamento `IoRing` e `FsOffload`        |
| `signal`   | Nessuna  | `WinSignal`, implementazione di `SignalDriver`, `simulate_ctrl_event`                               |

Con `fs` e `tcp` attivi simultaneamente, `WinDriver` implementa inoltre `SendFileDriver`, fornendo `send_file_handle` e `send_file_raw` per il trasferimento file-socket tramite `TransmitFile`.

## Layout dei file

- `src/lib.rs`: organizzazione modulare, controllo delle feature ed esportazioni pubbliche dalla radice del crate.
- `src/error.rs`: `WinError` e conversione in `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, tabella slot, cache di indirizzi pagina e raccolta dei completion port.
- `src/topo.rs`: `WinTopo`, rilevamento gruppi di processori e NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: flag a tre stati (running/notified/idle) e wake tramite `PostQueuedCompletionStatus`, implementazione di `WinWake`.
- `src/ioring.rs`: caricamento dinamico di `IoRing`, `IoRingBridge`, `IoRingSummary` e associazione dei wait completion packet.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, cache delle estensioni Winsock e codifica indirizzi.
- `src/tcp.rs`: implementazione di `TcpDriver`, `AcceptEx`/`ConnectEx`, I/O vettoriale, ricezione gestita e `TransmitFile`.
- `src/udp.rs`: implementazione di `UdpDriver`, I/O in batch, messaggi di controllo USO/URO e fallback pacchetto-per-pacchetto.
- `src/uds.rs`: implementazione di `UdsDriver`, codifica indirizzi locali e pulizia percorsi obsoleti.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` e primitive file Overlapped.
- `src/signal.rs`: sottoscrizione eventi console e `WinSignal`.
- `examples/wake_cancel.rs`: dimostrazione di wake inter-thread, drain ausiliario, submit in staging e reclamation idle.

## Utilizzo e interfacce

Il seguente esempio completo ed eseguibile corrisponde a `examples/wake_cancel.rs`:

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

### Driver base e wake inter-thread

- `WinPlatform` implementa `Platform`; `probe_topo` restituisce `WinTopo`; `new_driver` crea un `Rc<WinDriver>` legato al thread corrente e un `WinWake` trasferibile inter-thread; `WinDriver::new` è equivalente.
- `WinDriver` implementa `IoDriver`: `flush_submit` drena prima le fonti ausiliarie e le consegne segnale, poi (con `fs` attivo) svuota la coda ad anello; `submit_wait(None)` attende completamento, wake o segnale, `Some(d)` limita la durata dell'attesa, durata zero effettua una sola raccolta non bloccante; `reclaim_idle` recupera pagine di slot idle, carichi orfani e weak hook scaduti; sono inoltre disponibili `has_dirty_reclaim`, `raw_poll_handle` e `local_wake`.
- `WinDriver` espone di default `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` e `nop_with_buf`; con `net` attivo si aggiunge `wsa_ext_query_cnt`.
- `AuxDrain::drain` restituisce il numero di voci elaborate in quel ciclo. `submit_wait` drena le fonti registrate sia prima di entrare nel kernel sia al ritorno, quindi le voci spinte dal thread core non attendono timer; quelle spinte da altri thread arrivano insieme al wake.
- `WinWake` implementa `RemoteWake`; `wake` è chiamabile da qualsiasi thread. Dopo la chiusura dell'handle la chiamata diventa un no-op; se il loop di destinazione è attivo o ha già una notifica pendente, si modifica solo la flag condivisa; il record di wake viene consegnato solo quando il destinatario è in idle. `post_cnt` conta le consegne realmente entrate nel kernel.

### Rilevamento topologia e orologio

- `WinTopo` implementa `Topology`, legge core, nodi NUMA e gruppi di processori, filtra per i gruppi disponibili al processo e ordina `allowed_cpu_li` per nodo, core fisico e numero. `pin_current` associa il thread corrente tramite affinità di gruppo; `pin_verify` rilegge numero di gruppo e maschera per verifica.
- `WinClock` implementa `Clock`; `now_ns` e `mono_now_ns` leggono il performance counter; la frequenza viene letta e cacheata solo alla prima interrogazione e la conversione usa un valore intermedio a 128 bit per evitare overflow.
- Il modulo `platform` esiste solo nelle build Windows; `IS_NATIVE` è sempre vero.

### Socket e buffer generici

Richiede la feature `net`.

- `UnboundSock` incapsula un descriptor non ancora assegnato a un loop; implementa `AsRawSocket` e `AsSocket`, permette di ispezionare famiglia e tipo tramite `domain` e `sock_type`, ed è trasferibile per valore inter-thread.
- `WinSock` è un socket già adottato da un loop; espone `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` e `is_bound`, e implementa `AsRawSocket`; con `tcp` attivo implementa anche `AsKtlsFd`. All'annullamento si revocano prima tutte le operazioni in corso sull'handle, poi si chiude il descriptor.
- `WinBufPool` espone `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` e `mapped_byte_cnt`; `WinManagedBuf` espone `len`, `cap`, `is_empty`, `class`, `as_slice` e implementa `Deref<[u8]>` e `AsRef<[u8]>`.
- `WinDriver` implementa `NetDriver`, fornendo `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` e `sock_close`. Tutti i socket vengono aperti in modo overlapped, non ereditabile e non bloccante; all'adozione vengono legati alla porta del loop corrente e si applicano, secondo `SockCfg`, riuso degli indirizzi, `TCP_NODELAY`, buffer I/O e `IPV6_V6ONLY`.

### Trasferimento TCP

- Con `tcp` attivo, `WinDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- `tcp_accept_unbound` usa `AcceptEx` per l'accettazione: il nuovo descriptor viene aperto fuori dalla porta e può essere prima migrato su un altro core poi adottato; `tcp_connect` e `tcp_connect_with` usano `ConnectEx` per la connessione, quest'ultimo spedisce il primo pacchetto insieme al handshake.
- L'I/O vettoriale usa al massimo 16 `WSABUF` in linea; oltre vengono allocati in heap. `tcp_send_zc` è identico a `tcp_send`: l'invio overlapped non duplica i buffer del chiamante.
- `tcp_recv_managed` attende la leggibilità con `WSARecv` a zero byte, legge `FIONREAD` e prende in prestito il blocco pool di dimensione minima compatibile; se i dati sono stati consumati da altri lettori, restituisce il blocco e riattende.
- Con `fs` e `tcp` attivi, `WinDriver::send_file_handle` e `SendFileDriver::send_file_raw` usano `TransmitFile` per il trasferimento a blocchi, con un massimo di 0x7FFF_FFFE byte per blocco; se il file termina prima viene restituito il numero di byte effettivamente inviati.

### Batch e framing UDP

Richiede la feature `udp`.

- `WinDriver` implementa `UdpDriver` con configurazione sincrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), I/O asincrono single-packet e batch (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) e fast path non bloccanti (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Il limite per batch è 64 datagram; il framing in uscita supporta al massimo 512 segmenti. `gso_max_seg` interroga `UDP_SEND_MSG_SIZE` per verificare il supporto USO del provider: se supportato restituisce l'intero budget di payload, altrimenti 1; gli errori per framing non supportato o sovrappasso ripiegano automaticamente sull'invio pacchetto-per-pacchetto.
- `set_gro` attiva il coalescing in ricezione tramite `UDP_RECV_MAX_COALESCED_SIZE`; i provider non supportanti ignorano l'impostazione. I buffer di controllo dei messaggi in ricezione vengono validati per lunghezza e offset; in caso di troncamento o corruzione la decodifica si arresta.
- `set_tos_ecn` scrive `IP_TOS` per IPv4 e `IPV6_TCLASS` per IPv6; in ricezione i due bit meno significativi della classe di traffico allegata da `IP_RECVTOS` o `IPV6_RECVTCLASS` sono interpretati come codi point ECN.
- I socket datagram, all'adozione, impostano `SIO_UDP_CONNRESET = FALSE` per impedire che gli errori ICMP port-unreachable si manifestino come `WSAECONNRESET` nelle ricezioni successive; si abilita `IP_RECVTOS` e, per IPv6, anche `IPV6_RECVTCLASS` e `IP_RECVTOS`.

### Socket di dominio Unix

Richiede la feature `uds`.

- `WinDriver` implementa `UdsDriver`, fornendo `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`.
- Il percorso deve essere un path di file system codificabile in UTF-8; vengono rifiutati percorsi vuoti, nomi astratti (primo byte NUL), NUL interni e lunghezze che con il NUL finale non entrano in `sun_path`.
- Windows richiede che il socket di destinazione di `ConnectEx` abbia già un indirizzo locale; il client binding quindi prima un indirizzo vuoto di tre byte. `AcceptEx` riserva per ogni accettazione l'allocazione completa degli indirizzi su entrambi i lati più il margine documentato.
- In caso di `WSAEADDRINUSE`, `uds_bind` ispeziona la voce: si rimuove e si riprova solo se il file socket è ancora un reparse point e una connessione di sondaggio restituisce `WSAECONNREFUSED`; listener attivi, file comuni, directory e symbolic link restano invariati.

### Operazioni file e invio zero-copy

Richiede la feature `fs`.

- `WinFile` implementa `AsRawHandle` e `Debug`. L'handle è conservato come `Rc<OwnedHandle>`; ogni operazione in corso detiene il proprio clone e, anche dopo annullamento del future e drop del valore, la chiusura avviene per mano dell'ultimo holder.
- `WinDriver` implementa `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, nonché `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_read_at` e `file_write_at` vengono sottomessi a `IoRing` quando disponibile; le scritture in append e gli handle non supportati passano a Overlapped. `file_sync` usa preferibilmente il flush ad anello, in caso di fallimento si affida a `FsOffload`. `file_set_len` e `file_alloc` vengono completati tramite `SetFileInformationByHandle` con rispettivamente `FileEndOfFileInfo` e `FileAllocationInfo`; quest'ultimo amplia solo la riserva, non la riduce. `file_advise` non modifica i dati e restituisce direttamente successo.
- `overlapped_read_at` e `overlapped_write_at` impongono il percorso completion port, utile per ancorare i rami di fallback su kernel che supportano l'anello. `fs_offload_pending_cnt` e `fs_offload_orphan_cnt` monitorano rispettivamente i task incompleti e quelli annullati ma non ancora raccolti.
- `FsOffload` viene avviato alla prima chiamata file bloccante; un singolo thread esegue aperture, sync, modifica lunghezza, preallocazione, metadati e operazioni su directory; i task arrivano tramite canale, i risultati di completamento e un wake vengono restituiti al loop; all'uscita dal loop si chiude prima il canale poi si attende la terminazione del thread.
- `ioring_info` restituisce `Option<IoRingSummary>`: `version`, `sq_size`, `cq_size` e `can_read`, `can_write`, `can_flush`, `can_cancel` descrivono l'anello corrente; `ioring_sentinel_cnt` e `ioring_cqe_cnt` contano rispettivamente i record di wake e gli item di completamento. Se l'anello non è disponibile, tutte le operazioni mantengono il fallback Overlapped.

### Segnali di console

Richiede la feature `signal`.

- `WinSignal` è l'handle di sottoscrizione eventi console; `WinDriver` implementa `SignalDriver`: `signal_supported` restituisce `SignalSet::SHUTDOWN`, coprendo interruzione, exit, close, logoff e terminazione (`CTRL_CLOSE_EVENT` mappato su `SignalKind::Close`; `SignalKind::Hangup` è solo di Unix e qui restituisce non supportato). `signal_open` valida l'insieme richiesto; `signal_next` attende la consegna successiva. L'handle riferisce debolmente il loop di appartenenza; dopo la distruzione del loop le chiamate restituiscono errore e l'uso dell'handle tramite il driver di un altro loop viene rifiutato. `signal_close` rilascia in modo idempotente la sottoscrizione. Prima di aprire un nuovo handle si raccolgono le consegne storiche: gli eventi non vengono ridistribuiti su di esso.

### Cross-build non Windows

Su target non Windows non vengono compilati i moduli driver, networking, file e signal; si esportano solo `WinError` e `From<WinError> for io::Error`, e il modulo `platform` non esiste. Il workspace di livello superiore può quindi completare compilazioni e verifiche cross-platform su Linux, macOS e altri ambienti.

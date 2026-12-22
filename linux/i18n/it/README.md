# hio_linux

Il backend Linux per il runtime di hio, fornisce simultaneamente l'event loop a completamento `io_uring` e l'event loop a readiness `epoll`, offrendo al ciclo di esecuzione monocore: rilevamento topologia, risveglio inter-thread, slot file fissi, TCP, TLS di kernel, batch UDP e aggregazione segmenti, socket di dominio Unix e primitive asincrone per file.

Un rilascio seleziona automaticamente il backend in base all'ambiente di esecuzione: i kernel nuovi usano `io_uring`, i kernel vecchi o i container limitati ripiegano su `epoll`. I due cicli condividono lo stesso set di tipi pubblici, `LinuxDriver` e le handle sono enum a livello di compilazione per il backend, il layer di protocollo non deve percepire l'implementazione effettiva.

Le richieste a completamento di kernel trattengono buffer e stato descrittivo fino al ritorno, i thread di sistema normali non appartengono a nessun ring. `hio_linux` fissa istanze ring, slot in transito e pool buffer su un singolo core worker, condivide solo la handle di risveglio `LinuxWake` tra thread; il risveglio preferisce la flag atomica di wake condivisa, il core worker dello stesso processo può consegnare direttamente eventi di completamento tramite il ring di messaggi.

## Caratteristiche principali

- Adattamento automatico a doppio backend: `LinuxBackend` distingue tra modalità automatica, `io_uring` forzata ed `epoll` forzata; in modalità automatica i risultati del rilevamento vengono memorizzati in una cache processuale a tre stati (sconosciuto, disponibile, non disponibile). In stato sconosciuto si controlla prima `io_uring_disabled` e poi si crea effettivamente il ring; in caso di successo lo stato viene impostato su disponibile, in caso di rifiuto della funzionalità su non disponibile; in stato disponibile il ring viene creato direttamente, ma se viene disabilitato durante l'esecuzione lo stato viene aggiornato a non disponibile; in stato non disponibile si passa direttamente a `epoll`. Le carenze di risorse momentanee provocano solo un fallback, senza modificare la cache.
- Fallback immediato al fallimento: quando `io_uring_setup` restituisce `ENOSYS`, `EPERM`, `EACCES` o `EINVAL` si registra come permanentemente non disponibile e si passa a `epoll`; i sistemi con `io_uring_disabled=2` non vengono rilevati. Gli altri errori al di fuori della scarsità transitoria vengono ri-levati inalterati e non memorizzati in cache.
- Errore immediato per handle tra backend: passare una socket o un file del ciclo `epoll` al driver `io_uring` restituisce `InvalidInput`, senza toccare descrittori che non appartengono a quel ciclo.
- Interfacce di kernel senza incapsulamento: le entry della coda di submit, della coda di completion e le intestazioni del ring condiviso sono mappate byte-per-byte secondo l'ABI del kernel, verificate da assert di dimensione e offset a tempo di compilazione, senza librerie di incapsulamento di terze parti.
- Negoziazione progressiva delle funzionalità: l'inizializzazione del ring effettua il fallback dei flag `EINVAL` in base al livello di supporto della versione di kernel; la rilevazione dei codici operativi e la registrazione dei descrittori del ring sono attivate in modo best-effort, con ritorno al percorso generico in caso di mancata disponibilità.
- Risveglio ibrido cross-core: `LinuxWake` detiene il flag di stato attivo, `eventfd` e il descrittore del ring di destinazione; quando il core di destinazione non è in sospensione non viene generata una system call, tra core worker si preferisce la consegna senza handle tramite `IORING_OP_MSG_RING`, i thread normali utilizzano il fallback su `eventfd`.
- Cancellazione asincrona e recupero degli orfani: `OpFuture`, quando viene scartato nello stato in volo, trasferisce la proprietà del buffer al contesto dello slot e mette in coda una cancellazione asincrona; al ritorno differito del kernel si rilasciano buffer, blocchi presi in prestito dal buffer ring o nuovi descrittori in ricezione.
- Attesa di singolo commit: il wake-up del polling e il commit in staging entrano nel kernel tramite la stessa `submit_and_wait(1, ...)`; i round di attesa non pagano più un'ulteriore chiamata di sistema per il commit.
- Reutilizzo dei buffer temporanei: l'apertura in short-path e lo scatter-gather di piccole dimensioni condividono il `ScratchPool` interno al driver; il buffer del percorso e la tabella `iovec` vengono riutilizzati tra i round e, in stato idle, recuperati con throttling in base al limite di ritenzione.
- Ricerca di slot singola: un evento di completamento usa un'unica `get_checked_mut` per validare la generazione e ottenere lo slot; i completamenti già rilasciati o scaduti vengono scartati direttamente, senza ricerche ripetute della tabella.
- Distruttore sincrono: `LinuxFile` e `LinuxSock` condividono un unico `Rc<OwnedFd>`; ogni operazione in transito detiene un clone; `Drop` rilascia in modo sicuro sotto cancellazione tramite il predefinito `file_drop` / `sock_drop` nel thread chiamante, senza accodare task.
- Recupero idle condizionato: `has_dirty_reclaim` diventa true solo quando nello slab sono presenti pagine recuperabili, sono stati registrati hook di recupero o i buffer in staging superano il limite di ritenzione; il loop di idle può quindi bloccarsi all'infinito senza girare a vuoto.
- Fette di feature ortogonali: `uring`, `poll` e `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` sono gate di compilazione indipendenti; i target non Linux compilano in una lib vuota, garantendo che il workspace a livello superiore possa completare il check cross-platform.
- Rilevamento hardware e ambiente: il rilevamento della topologia condivisa legge, durante un'unica scansione, la `cpu_capacity` di ogni CPU consentita; lo snapshot fornisce direttamente la classificazione finale in Perf/Eff (elenco di `/sys/devices/cpu_atom/cpus` e valori estremi di `cpu_capacity`; in assenza di informazioni si assume Perf). Il modulo `tune` risale la catena antenata del cgroup v2 del processo corrente per determinare la quota CPU tramite `cpu.max` (o, per il v1, `cpu.cfs_quota_us` sotto i mount `cpu,cpuacct`), e rileva la modalità a basso consumo in base ai livelli di piattaforma ACPI o allo stato della batteria. `ProfileEnv` viene assemblato dal costruttore di runtime di `hio` e contiene solo la dimensione di pagina di base e le impostazioni predefinite; quota, basso consumo e snapshot della topologia vengono calcolati durante la derivazione di `HardwareProfile`. `probe_eff_cpu_li` restituisce, all'interno della stessa rilevazione, l'elenco dei core efficienti; `confine_eff_cpu` limita i worker bloccanti a tale insieme; `bind_local_numa` imposta `MPOL_PREFERRED` sul nodo NUMA del primo core consentito, mentre i chiamanti che possiedono già la topologia possono usare `bind_local_numa_node` per specificare direttamente il nodo. In caso di mancanza di supporto del kernel, permessi insufficienti o nodo fuori limite, restituisce `false` senza fallire.
- Primitive Linux condivise: topologia, clock, engine segnali, scan directory a batch, spawn processi, memoria condivisa, file watch e TLS di kernel sono implementati centralmente in [hio_linux_sys](https://docs.rs/hio_linux_sys), questo crate si limita a binding contrattuale e riesportazione.

## Gate di funzionalità

- Funzionalità predefinite (`uring`, `poll`): doppio backend selezionabile
- `uring` (con attivazione di `hio_uring`): loop di completamento di `io_uring` e costanti dei codici operativi del ring grezzo di `hio_uring`
- `poll` (con attivazione di `hio_epoll`): loop di prontezza di `epoll`
- `net` (con attivazione di `hio_posix/net` e `net` su entrambi i backend): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` condivisi tra i due backend; tabella fissa degli slot per i file in `io_uring`
- `tcp` (con attivazione di `net`, `hio_posix/tcp` e `tcp` su entrambi i backend): `TcpDriver`; ricezione dei pacchetti gestita dal ring di buffer di `io_uring` (incluso il reintegro in caso di `ENOBUFS`) e `SEND_ZC`; su `epoll` driver di ricezione e trasmissione basato sulla prontezza
- `ktls` (con attivazione di `hio_linux_sys/ktls`): installazione delle chiavi tramite `SOL_TLS` / `TCP_ULP`; se è abilitato anche `tcp`, `LinuxSock` implementa `AsKtlsFd`; dopo l'attivazione di questa funzionalità `ktls_supported` riporta il risultato del rilevamento e `install_ktls` installa le chiavi di ricezione e trasmissione tramite `install_ktls_stream`
- `udp` (con attivazione di `net`, `hio_posix/udp` e `udp` su entrambi i backend): `UdpDriver`, trasmissione e ricezione in batch, `set_ttl` / `dont_frag_ok` e percorso rapido non bloccante per i burst; `io_uring` supporta inoltre l'aggregazione tramite segmentazione GSO/GRO
- `uds` (con attivazione di `net`, `hio_posix/uds` e `uds` su entrambi i backend): implementazione di `UdsDriver` e creazione, connessione, ricezione e trasmissione asincrone per i socket `AF_UNIX` basati su path e socket astratti
- `fs` (con attivazione di `hio_posix/fs`, `hio_linux_sys/fs` e `fs` su entrambi i backend): `LinuxFile`, lettura e scrittura puntate tramite `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, preallocazione e gestione delle directory
- `signal` (con attivazione di `hio_posix/signal`, `hio_linux_sys/signal` e `signal` su entrambi i backend): `SignalDriver` e `LinuxSignal`; i due backend condividono i gestori `sigaction` e gli slot dei descrittori di risveglio
- `shm` (con attivazione di `hio_linux_sys/shm` e `shm` su entrambi i backend): `ShmDriver` e `LinuxShm`
- `proc` (con attivazione di `hio_linux_sys/proc` e `proc` su entrambi i backend): `ProcSpawnDriver`, `proc_spawn` e `proc_kill`
- `tty` (con attivazione di `hio_posix/tty` e `tty` su entrambi i backend): `TtyDriver` e `PosixRawGuard`
- `watch` (con attivazione di `hio_linux_sys/watch` e `watch` su entrambi i backend): `WatchDriver`, monitoraggio delle directory, attesa della terminazione dei processi, attesa di descrittori grezzi e `LinuxMountWatch` / `LinuxMountWatchHandle`

Serve almeno `uring` o `poll`, altrimenti la compilazione per target Linux fallisce. Con `fs` e `tcp` attivi contemporaneamente, `LinuxDriver` implementa inoltre `SendFileDriver`: `io_uring` usa pipe pool `splice`, `epoll` usa `sendfile`.

## Layout dei file

Questo crate mantiene solo selezione backend e layer di handle portatili, le implementazioni dei due event loop risiedono nei rispettivi crate di backend.

- `src/lib.rs`: organizzazione dei moduli, gate di funzionalità ed esportazioni pubbliche a livello crate.
- `src/tune.rs`: rilevamento dei tipi di core P/E e dell'elenco dei core efficienti, della quota CPU del cgroup, dello stato a basso consumo e del binding locale NUMA.
- `src/select/mod.rs`: selezione di `LinuxBackend`, rilevamento una tantum e inoltro contrattuale di `LinuxDriver` / `LinuxWake` / `LinuxPlatform` e delle relative enumerazioni di handle; macro dichiarative come `forward!`, `forward_pair!` e `forward_async_triple!` generano le implementazioni di inoltro in base alle varianti.
- `src/select/cache.rs`: cache processuale a tre stati per la disponibilità di `io_uring` (sconosciuto, disponibile, non disponibile); tutti i core di lavoro condividono i risultati della stessa rilevazione.
- `src/select/fut.rs`: inoltro diretto dei future in base al backend, senza un ulteriore livello di coroutine, eliminando così un ulteriore ciclo di polling e una macchina a stati ridondante.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` condivisi tra i due backend, oltre all'installazione delle chiavi `AsKtlsFd` per `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: inoltro dei contratti di driver al backend `io_uring` o `epoll` corrente.
- Topologia, clock, motore dei segnali, scansione di directory in batch, derivazione di processi, memoria condivisa, monitoraggio file e TLS di kernel sono implementati da hio_linux_sys; la radice del crate si limita a riesportare `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` e l'interfaccia kTLS.
- L'implementazione a completamento di `io_uring` (ABI di kernel, ring, cancellazione, risveglio, socket, buffer ring e primitive file) si trova in [hio_uring](https://docs.rs/hio_uring).
- L'implementazione a readiness di `epoll` si trova in [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: dimostrazione di risveglio cross-thread, operazione no-op asincrona e restituzione del buffer al timeout.

## Utilizzo e interfacce

Il seguente esempio completo ed eseguibile corrisponde a `examples/wake_cancel.rs`:

```rust
//! Wake-up misto, no-op asincrono e riconsegna buffer in timeout su un singolo event loop Linux.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// Ciclo io_uring.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Esecuzione demo.
  pub fn run() -> io::Result<()> {
    // No-op grezzi e slot in timeout esistono solo nel backend a completamento.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Thread di sistema normali non detengono ring, quindi possono solo incrementare il conteggio eventi.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // No-op asincrono completato tramite lo stesso loop.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timeout mantiene buffer vivo, alla scadenza riconsegna inalterato.
    let mut timeout = pin!(uring(&driver).timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Selezione del backend

- `LinuxBackend::Auto` esegue il rilevamento automatico per impostazione predefinita: ha priorità la variabile d'ambiente `HIO_LINUX_BACKEND`, seguita dalla lettura di `/proc/sys/kernel/io_uring_disabled` e, infine, da una verifica tramite una reale chiamata a `io_uring_setup`; il ring creato con successo viene utilizzato direttamente, senza creare un ring di rilevamento aggiuntivo.
- `HIO_LINUX_BACKEND` accetta `auto`, `uring`, `io_uring`, `epoll` e `poll`, altri valori restituiscono `InvalidInput`.
- `LinuxDriver::with_backend` forza esplicitamente il backend; backend non compilato restituisce `Unsupported`.
- `LinuxDriver::backend` restituisce il `IoUring` o `Epoll` effettivamente in uso.
- `LinuxPlatform::new_driver` equivale a `LinuxDriver::new`, usa modalità auto.

### Driver di base e risveglio cross-core

- `LinuxPlatform` implementa `Platform`; tramite `new_driver` crea un `Rc<LinuxDriver>` associato al thread corrente e un `LinuxWake` passabile tra thread.
- `LinuxDriver` implementa `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) e fornisce `cfg`, `live_slot_cnt`, `as_uring` e `as_epoll`. I metodi di completamento e di osservazione del ring (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) appartengono al ciclo specifico e vengono chiamati dopo aver ottenuto `UringDriver` tramite `as_uring()`.
- `LinuxWake` implementa `RemoteWake`, `wake` per thread normali, `wake_from_core` quando il thread chiamante detiene driver e entrambe le estremità sono `io_uring` preferisce invio diretto via ring di messaggi, altrimenti fallback `eventfd`.

### Rilevazione topologica e clock

- `LinuxTopo` implementa `Topology`; legge le CPU di sistema, i nodi NUMA, i gruppi di hyperthreading e i limiti cpuset/cgroup, e fornisce il binding di affinità al core.
- `LinuxClock` implementa `Clock`; `mono_now_ns` restituisce un timestamp monotono in nanosecondi.
- `platform::IS_NATIVE` indica se la build corrente è destinata alla piattaforma Linux.

### Socket generiche e tabella di file fissi

Richiede la funzionalità `net`.

- `UnboundSock` incapsula descrittore di socket sottostante non ancora legato a un event loop specifico (implementa `AsRawFd` e `AsFd`, `domain` / `sock_type` consulta famiglia e tipo protocollo), migrabile al core di destinazione via `sock_adopt`.
- `LinuxSock` composto da varianti `io_uring` o `epoll`, fornisce `raw_fd`, `domain`, `sock_type` e `detach_fd`; variante `io_uring` ha inoltre indice slot file fisso `fixed_idx`, al distruttore di ownership deregistra slot e chiude descrittore.
- `LinuxBufPool`, `LinuxManagedBuf` e `LinuxManagedBufRaw` forniscono buffer di ricezione gestiti tramite arene basate su pagine, consentendo di osservare `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` e `mapped_byte_cnt`, oltre ad allocare direttamente un buffer tramite `alloc` (restituendo `IoResult`); quando è abilitato anche `tcp`, la variante `io_uring` aggiunge `pbuf_active`, `pbuf_inc` e `enobuf_cnt`. Le tre osservazioni restituiscono `None` per il pool di `epoll` (i backend pronti non dispongono di un provided buffer ring), mentre il pool di completamento restituisce sempre valori concreti; la variante `epoll` noleggia buffer su richiesta in base agli indizi di byte forniti dal kernel.
- Entrambi i backend di `LinuxDriver` implementano `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` di default); osservazione tabella file fissi (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) restituisce zero sotto `epoll`.

### Trasferimento TCP e crittografia di kernel

- Con la funzionalità `tcp` abilitata, `LinuxDriver` implementa `TcpDriver`, coprendo `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (con supporto TFO per la connessione), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- Quando `tcp` e `ktls` sono abilitati contemporaneamente, vengono esportate le costanti `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` e le strutture della serie `TlsCryptoInfo`. L'implementazione `AsKtlsFd` di `LinuxSock` riporta il risultato della cache di `probe_kernel_tls` tramite `ktls_supported`, mentre `install_ktls` inietta le chiavi di trasmissione e ricezione dopo che `install_ktls_stream` ha rifiutato i descrittori non orientati al flusso.

### Batch UDP e aggregazione di segmenti

Richiede la funzionalità `udp`.

- `LinuxDriver` implementa `UdpDriver`, includendo la configurazione sincrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), l'invio e la ricezione asincroni di singoli pacchetti e in batch (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) e i percorsi rapidi non bloccanti (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Il limite massimo per singolo batch è determinato dalla capacità del batch; il limite massimo del carico utile per pacchetto GSO converge a 65507 byte per IPv4 e 65487 byte per IPv6 nativo (in caso di fallimento o declassamento della sonda `gso_max_seg`, il valore restituito è 1); se il kernel non supporta `UDP_SEGMENT` o restituisce un errore per superamento del limite, i pacchetti vengono automaticamente suddivisi o viene passato al percorso `sendmmsg` per l'invio.

### Socket di dominio Unix

Richiede la funzionalità `uds`.

- `LinuxDriver` implementa `UdsDriver`, fornendo `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`, con supporto per socket a percorso e a namespace astratto.

### Operazioni su file e invio zero-copy

- Con feature `fs` attiva esporta `LinuxFile` (`raw_fd` e `AsRawFd`), `LinuxDriver` implementa `FsDriver`, `Cap::direct_io` true, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (sotto `io_uring` `SyncMode::Data` e `SyncMode::Barrier` usano `IORING_FSYNC_DATASYNC`, sotto `epoll` corrispondono a `fdatasync`, `SyncMode::Full` usa `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` di default, e `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Con `fs` e `tcp` attivi contemporaneamente, `LinuxDriver` implementa `SendFileDriver::send_file_raw`: `io_uring` bufferizza pipe di coppie nel core e trasporta asincronamente intervalli di file via `splice` verso socket stream, `epoll` usa `sendfile(2)` per lo stesso invio zero-copy.
- `io_uring` supporta buffer fissi: `register_buf_li` registra `IORING_REGISTER_BUFFERS` con lista `IoSliceRaw`, `file_read_fixed_at` e `file_write_fixed_at` usano `READ_FIXED` / `WRITE_FIXED` via indice slot, risparmiando l'overhead di page-lock per ogni trasferimento; `unregister_buf_li` deregistra, al distruttore del driver deregistra automaticamente prima della chiusura del ring.
- `register_buf_li` è metodo `unsafe`: durante la registrazione indirizzo e lunghezza del buffer devono permanere validi, non liberabili né riallocabili. Backend `epoll` non ha tabella buffer fissi, registrazione restituisce `Unsupported`, deregistrazione è no-op.

### Cross-compilazione per target non Linux

Sui target non Linux non si esportano driver, tipi di rete e file, il corpo del crate è vuoto, garantisce che il workspace a livello superiore possa completare compilazione e check cross-platform su macOS, Windows ecc.

# hio_epoll

Backend a readiness Linux per il runtime hio. Gestisce un event loop a singolo core tramite un singolo descrittore `epoll`, offrendo risveglio inter-thread, topologia e orologio, gestione della readiness dei socket, TCP, UDP, socket Unix domain, operazioni su file, ascolto dei segnali e invio tramite `sendfile`.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) È possibile utilizzare direttamente questo crate oppure, in modalità automatica, passare a questo crate quando il kernel non supporta `io_uring` (ad esempio, versioni inferiori alla 5.1) o quando i permessi del contenitore sono limitati. Entrambi condividono lo stesso insieme di tipi pubblici e il contratto di driver di [hio_trait](https://docs.rs/hio_trait); i protocolli di livello superiore non devono conoscere il backend effettivo.

`epoll` non può guidare file regolari; le chiamate che coinvolgono il disco vengono delegate a un thread di pool condiviso avviato on-demand, e gli eventi di completamento ritornano nell'event loop tramite il risveglio.

## Caratteristiche principali

- Event loop a singolo descrittore: `epoll_create1` crea il loop, `epoll_pwait2` raccoglie gli eventi in ready con timeout in nanosecondi (su kernel vecchi si ricade su `epoll_wait` arrotondato al millisecondo superiore), massimo 128 eventi per giro; dopo il riutilizzo in idle si conservano 32 slot.
- Trigger a fronte: al momento dell'adozione di un socket, si registra una volta l'interesse in lettura `EPOLLIN | EPOLLET | EPOLLRDHUP`; il lato lettura segnala solo i veri passaggi di stato. `EPOLLET` si applica a livello di voce di registrazione, non di bit di evento; di conseguenza anche l'interesse in scrittura `EPOLLOUT` è a fronte: al primo stallo dello scrittore viene unito alla medesima registrazione e vi resta; da allora, ogni volta che una scrittura incontra `EAGAIN`, il kernel segnala un nuovo fronte di scrivibilità, e gli stalli in regime stazionario non generano più `EPOLL_CTL_MOD`. Per ogni socket si registra il modello di interessi già depositato dal kernel e si modifica la registrazione solo al primo equipaggiamento; in caso di fallimento della modifica si azzera il bit di prontezza in cache e si rimanda l'errore alla successiva attesa, senza mai trattarlo come pronto.
- Gating della cache di readiness lato lettura: quando una lettura è più corta della capacità del buffer si dimostra che il socket è esaurito, si cancellano immediatamente `RD_READY` / `RD_ASSUMED` e la ricezione successiva si ferma su `epoll_pwait2`; quando la lettura riempie l'intera finestra si mantengono i bit in cache, il kernel edge-triggered non riporterà ripetutamente lo stesso stato di leggibilità e i bit in cache consentono alla ricezione successiva di entrare direttamente nel kernel senza parcheggiare permanentemente. Il risultato di zero byte (chiusura parziale della controparte) mantiene i bit in cache e le letture successive continuano a restituire 0. La documentazione del modulo specifica questo invariante di "esaurire fino a `EAGAIN` o mantenere finestra piena".
- Cache di prontezza e verifica di generazione: il wrapper dell'handle condivide il `Sock` del motore [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs), detenendo direttamente un `Rc<SockReady>`; il percorso caldo legge i bit di cache senza prendere in prestito il driver né consultare tabelle. `SockReadyTable` valida per ogni slot la generazione del `ReadyKey`, in modo che eventi del kernel in ritardo non possano corrispondere a slot già rilasciati o riutilizzati.
- Isolamento di half-close ed errori scaduti: `EPOLLRDHUP` viene registrato come `RD_EOF`, indica solo che la controparte ha chiuso il lato di scrittura e non sveglia gli attesi in scrittura; in caso di `WouldBlock` si cancellano i bit in cache e il `RD_ERR` scaduto, gli errori ancora esistenti verranno riportati dal successivo `EPOLLERR`.
- Invio senza segnali: il percorso di `send` usa uniformemente `MSG_NOSIGNAL`; il reset della controparte viene restituito come errore, senza generare `SIGPIPE`.
- Busy polling dei socket: quando `DriverCfg.net_busy_poll_us` è diverso da zero, i socket adottati (inclusi `sock_from_std_tcp` / `sock_from_std_udp`) impostano `SO_BUSY_POLL` una sola volta e configurano `SO_INCOMING_CPU` in base alla CPU corrente del thread chiamante, lasciando lo soft IRQ di ricezione di quel socket sulla stessa CPU. Se il kernel non supporta o rifiuta una delle opzioni, si mantiene semplicemente il percorso di interruzione predefinito e l'adozione riesce comunque.
- Risveglio inter-thread: `EpollWake` è composto da `eventfd` e `AwakeFlag` condiviso. Se il loop di destinazione è in esecuzione si imposta solo la flag; si scrive sul contatore solo quando il loop sta per addormentarsi; il risveglio dopo la chiusura del loop è un'operazione nulla.
- Giri puliti senza borrowing: lo stato di armo dei segnali è in cache su `EpollDriver`; in assenza di ascolto l'intero giro salta il borrowing dello stato dei segnali; le quattro code thread-local a rilascio differito verificano prima se sono vuote e i giri vuoti non fanno downgrade di riferimento debole né prendono borrowing della coda.
- Riutilizzo della tabella a slot generazionali: gli slot per monitor di directory / processi / descrittori grezzi e monitor di mount sono gestiti da `GenSlab` di [hio_slab](https://docs.rs/hio_slab), individuati in O(1) per indice e generazione; gli eventi kernel in ritardo non colpiscono slot già rilasciati o riutilizzati.
- Registrazione persistente condivisa per il listening: il listening di directory proprio del driver condivide un descrittore `inotify`; al primo utilizzo viene registrato una sola volta, dopodiché si ricarica solo l'interesse una tantum, senza aggiungere o rimuovere registrazioni del kernel al termine dell'attesa. L'esterno `LinuxDirWatch` registra il proprio descrittore in uno slot indipendente ad ogni attesa; alla chiusura il descrittore viene rilasciato e ogni istanza concorrente ha il proprio waker. La coda di rilascio differito detiene la proprietà del descrittore, per cui una disregistrazione tardiva non eliminerà per errore una nuova registrazione che ha riutilizzato lo stesso numero.
- Riutilizzo della base condivisa: [hio_posix](https://docs.rs/hio_posix) fornisce il pool di thread per file e ausili per socket; [hio_linux_sys](https://docs.rs/hio_linux_sys) fornisce topologia, orologio, engine dei segnali, scansione batch di directory, derivation di processi, memoria condivisa, monitoraggio file e polling di descrittori grezzi; i due backend Linux condividono la stessa implementazione.
- Zero-copy nel kernel: quando `fs` e `tcp` sono abilitati contemporaneamente si implementa `SendFileHost`, che trasporta un intervallo di file a un socket a flusso tramite `libc::sendfile`; il limite per singola chiamata è dato da `TRANSFER_MAX` di tale hook (1 MiB). Prima di ogni blocco si consulta il bit di scrivibilità in cache e ci si blocca solo se non è pronto; una volta pieno il buffer di invio, la trasmissione riprende al successivo evento di scrivibilità.
- Distruzione sincrona: `Drop` di `EpollSock` deregistra gli interessi in modo sicuro alla cancellazione sul thread chiamante, restituisce lo slot, chiude il descrittore e sveglia i task parcheggiati; `EpollFile` condivide il descrittore tramite `Rc<OwnedFd>`, le operazioni in volo detengono ciascuna un clone e l'ultimo detentore chiude. Il livello superiore scarta il handle tramite `sock_drop` / `file_drop` predefiniti; il rilascio non dispatcha task.
- Fette di funzionalità ortogonali: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` sono ciascuna protetta da un feature gate, introducendo i relativi primitivi on demand; i target non Linux restano compilabili.

## Gate delle feature

- Caratteristiche vuote di default: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (abilitando di conseguenza `hio_posix/net`, `hio_reactor/net`, `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, stato di prontezza dei socket e `NetDriver` / `NetStdDriver`
- `tcp` (abilitando di conseguenza `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementazione di `TcpDriver`, invio e ricezione vettoriali, ricezione gestita con allocazione di blocchi per classi di dimensione adattiva
- `udp` (abilitando di conseguenza `net`, `hio_posix/udp`, `hio_reactor/udp`): implementazione di `UdpDriver`, invio e ricezione in batch, gestione ECN in entrambe le direzioni e invio segmentato
- `uds` (abilitando di conseguenza `net`, `hio_posix/uds`, `hio_reactor/uds`): implementazione di `UdsDriver`, socket per percorso e namespace astratti
- `fs` (abilitando di conseguenza `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, con motore condiviso [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)
- `ktls` (abilitando di conseguenza `hio_linux_sys/ktls`): quando `tcp` è abilitato contemporaneamente, `EpollSock` implementa `AsKtlsFd`; `ktls_supported` riporta l'esito del rilevamento, `install_ktls` installa le chiavi di invio e ricezione tramite `install_ktls_stream`
- `signal` (abilitando di conseguenza `hio_posix/signal`, `hio_linux_sys/signal`): `SignalDriver`, l'handle del segnale è `LinuxSignal` di hio_linux_sys
- `shm` (abilitando di conseguenza `hio_linux_sys/shm`): `ShmDriver` ed `EpollShm`
- `proc` (abilitando di conseguenza `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` e `proc_kill`
- `tty` (abilitando di conseguenza `hio_posix/tty`): `TtyDriver` ed `EpollRawGuard`
- `watch` (abilitando di conseguenza `hio_linux_sys/watch`): `WatchDriver`, listening di directory, attesa di terminazione dei processi, attesa su descrittori grezzi e listening della tabella di montaggio `EpollMountWatch`

Quando `fs` e `tcp` sono abilitati contemporaneamente, `EpollDriver` implementa inoltre `SendFileHost` e `SendFileDriver`.

## Layout dei file

- `src/lib.rs`: organizzazione dei moduli, gate delle feature ed esportazione pubblica alla radice del crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, ciclo di eventi `epoll`, stato di readiness condiviso `ReactorInner`, svuotamento ausiliario e coda differita `hio_slab::DeferQueue` (cambiamento di interesse in scrittura, rilascio di socket/listen).
- `src/wake.rs`: `EpollWake` composto da `eventfd` e `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, implementazioni di `ReactorHost`, forwarding di `NetDriver` / `NetStdDriver` verso l'engine condiviso, e gating della cache di readiness lato lettura (`note_stream_read`).
- `src/tcp.rs`: forwarding di `TcpDriver` e invio scatter `MSG_NOSIGNAL` di `StreamVecHost`.
- `src/udp.rs`: forwarding di `UdpDriver` e fallback pacchetto-per-pacchetto di `UdpBatchHost`.
- `src/uds.rs`: forwarding di `UdsDriver`; percorso e namespace astratto codificati dall'engine condiviso.
- `src/fs.rs`: handle opaco `EpollFile`, binding di `FsBlockHost` e forwarding di `FsDriver`; operazioni generali fornite da `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, I/O scatter-gather, lock a intervallo, link e timestamp.
- `src/fs_bulk.rs`: delega la scansione batch di directory e le query di informazioni su volume di hio_linux_sys al pool di disco.
- `src/signal.rs`: `SignalDriver`, collegato al registro di segnali a livello processo di hio_linux_sys.
- `src/watch.rs`: `WatchDriver` e tabella a slot di token basata su `GenSlab`; attesa su directory, terminazione di processi e descrittori grezzi.
- `src/mount.rs`: la tabella di montaggio ascolta `EpollMountWatch` e la tabella degli slot di montaggio basata su `GenSlab`; per le attese multiplex sulla stessa listener è registrata una `hio_slab::wait::WaitSet` ciascuna, la cancellazione rimuove solo se stessa e l'arrivo di un evento risveglia tutte le attese ancora vive.
- `src/proc.rs`: `ProcSpawnDriver`, binding dell'implementazione di derivation di processi di hio_linux_sys.
- `src/shm.rs`: `ShmDriver` e `EpollShm`.
- `src/splice.rs`: implementazione di `SendFileHost`, limite di 1 MiB per chiamata e una singola chiamata a `libc::sendfile`; `SendFileDriver` inoltra allo scheletro condiviso `send_file_range`, mentre ritenti e backoff sono gestiti da hio_reactor.
- `src/net_ext.rs`: tuning dei socket ed esportazione di handle nativi di `NetExtDriver`.
- `src/uds_pass.rs`: passaggio di più descrittori; `MAX_PASS_FD` e ausili di I/O provengono dall'engine condiviso.
- `src/tty.rs`: modalità raw del terminale e lettura/scrittura delle dimensioni.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` ed `epoll.rs` coprono gate di readiness, tabella dei slot e coda differita; i test di integrazione si trovano nella directory radice di `tests/`.
- Topologia e orologio sono forniti da hio_linux_sys; questo crate non li ri-esporta.

## Uso e interfaccia

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Altri thread possono clonare EpollWake e quindi chiamare wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Driver di base e risveglio inter-thread

- `EpollPlatform` implementa `Platform`: `probe_topo` restituisce `LinuxTopo` di hio_linux_sys, `new_driver` crea un `Rc<EpollDriver>` legato al thread corrente e un `EpollWake` clonabile inter-thread. `EpollDriver::new` è privato; la costruzione avviene uniformemente tramite questa entry point.
- `EpollDriver` implementa `IoDriver`: `flush_submit` (il modello a readiness non ha una coda di submit, restituisce il numero di consegne di segnali già bloccati nel giro corrente), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (restituisce il descrittore `epoll`) e `local_wake`.
- `EpollDriver::cfg()` restituisce il `DriverCfg` effettivo: prima della costruzione vengono validati i parametri; `SqPoll`, `IoPoll` e `napi` vengono normalizzati in attesa per interruzione, il budget per il busy polling dei socket e `setup_tier` restano invariati; `register_aux_drain` registra un hook di svuotamento ausiliario tramite weak reference; dopo l'attivazione di `fs`, `fs_pool_started` e `fs_pool` segnalano e avviano rispettivamente il pool di dischi del ciclo corrente.
- `EpollWake` implementa `RemoteWake`; `wake` può essere chiamato da qualsiasi thread. L'handle è generato da `new_driver`; i cloni condividono lo stesso `eventfd`; dopo la chiusura del loop le chiamate diventano operazioni nulle.
- `hio_posix::aux::AuxDrain::drain` restituisce il numero di elementi elaborati nel giro corrente. `submit_wait` esegue il drain delle fonti registrate una volta prima del sonno e una volta al ritorno; gli elementi inseriti dal thread core non richiedono l'attesa di un timer.

### Topologia e orologio

- `LinuxTopo` di hio_linux_sys implementa `Topology`, legge le CPU logiche utilizzabili e fornisce `pin_current` e `pin_verify` per il binding alla CPU.
- `LinuxClock` di hio_linux_sys implementa `Clock`; `now_ns` legge l'orologio monotono; `mono_now_ns` restituisce il timestamp in nanosecondi dello stesso orologio.
- `platform::IS_NATIVE` indica se la build corrente è destinata alla piattaforma Linux.

### Socket e buffer

Richiede l'abilitazione della feature `net`.

- `UnboundSock` incapsula un descrittore non ancora assegnato a un loop; implementa `AsRawFd` e `AsFd`; `domain` e `sock_type` consentono di ispezionare la famiglia di protocolli e il tipo; migrazione per valore alla CPU di destinazione.
- `EpollSock` è un socket già adottato dal loop; fornisce `raw_fd`, `domain`, `sock_type` e `AsRawFd`. Questo tipo non è Send; dopo la chiusura `raw_fd` restituisce `-1`.
- `EpollBufPool` e `EpollManagedBuf` sono rispettivamente alias di tipo di `ManagedBufPool` e `ManagedBuf` in [hio_buf](https://docs.rs/hio_buf); condividono la stessa implementazione degli altri backend.
- `EpollDriver` implementa `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` e il `sock_drop` predefinito; implementa inoltre `NetStdDriver`, fornendo `sock_from_std_tcp` e `sock_from_std_udp`.
- I nuovi descrittori sono impostati uniformemente come non-bloccanti con `FD_CLOEXEC` e, in base a `SockCfg`, vengono applicate opzioni come riutilizzo dell'indirizzo, buffer di I/O e `IPV6_V6ONLY`.

### TCP e sendfile

Richiede l'abilitazione della feature `tcp`.

- `EpollDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- `tcp_connect_with` completa prima la normale connessione e poi invia il primo pacchetto; la connessione asincrona usa la readiness scrivibile come segnale e impiega `SO_ERROR` per distinguere successo da rifiuto.
- `tcp_recv_managed` accetta solo la readiness in lettura consegnata dal kernel e noleggia blocchi dal pool secondo la classe di dimensione adattiva a 3 bit per socket (K1/K2/K4/K16/K64, iniziale K4): se la lettura riempie la capacità del blocco si sale di un livello, dopo letture corte consecutive si scende di un livello, `EAGAIN` mantiene il livello corrente. Il percorso caldo non chiama più `FIONREAD` né richiede `MSG_PEEK` per rivedere edge datati; `FIONREAD` è conservato solo come interfaccia pubblica di query capability in `NetExtDriver::sock_fionread`.
- La ricezione vettoriale usa `readv`, l'invio vettoriale usa `sendmsg` con `MSG_NOSIGNAL`; fino a 16 `iovec` sono allocati in stack, oltre vengono spostati in heap e sono soggetti a `UIO_MAXIOV`. `tcp_send_zc` su `epoll` non ha un percorso zero-copy ed è identico a `tcp_send`.
- Quando `fs` e `tcp` sono abilitati contemporaneamente, `SendFileDriver::send_file_raw` delega l'intervallo di file allo scheletro condiviso `send_file_range`; la validazione, l'evitamento dei bit di scrittura e la classificazione degli errori sono gestiti in hio_reactor, mentre questo crate esegue un solo `sendfile`. Una lunghezza nulla restituisce `Ok(0)` prima del clamping; `sendfile` la interpreta come invio fino alla fine del file. La lunghezza viene troncata sull'intervallo rappresentabile di `i64` e un offset fuori intervallo genera un errore solo se la lunghezza è maggiore di zero.
- Dopo l'attivazione di `ktls`, l'implementazione `AsKtlsFd` di `EpollSock` riporta tramite `ktls_supported` il risultato in cache di `probe_kernel_tls`; `install_ktls`, dopo aver rifiutato tramite `install_ktls_stream` i handle non orientati a flusso, installa le chiavi di ricezione e trasmissione; il bit di capacità `ktls` di `EpollDriver` è pari a `all(tcp, ktls)` ed è falso se non attivato.

### Trasferimento UDP

Richiede l'abilitazione della feature `udp`.

- `EpollDriver` implementa `UdpDriver`: configurazione sincrona `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; invio/ricezione asincrona `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; percorso rapido non bloccante `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Il limite per singolo batch è determinato dalla capacità del batch. L'I/O in batch dà priorità a un'unica chiamata `recvmmsg` o `sendmmsg` per completare l'intero batch; se il kernel non le implementa, si ricade su `recvmsg` e `sendmsg` pacchetto per pacchetto.
- `set_gro` imposta `UDP_GRO`; `gso_max_seg` rileva il supporto a `UDP_SEGMENT` tramite un unico set di prova e restituisce il limite massimo del payload in base alla famiglia di indirizzi (IPv4 65507, IPv6 65487), restituendo 1 in caso di fallimento della prova o del reset; `udp_send_gso` aggrega i segmenti in un unico `sendmsg` con `UDP_SEGMENT`, con il numero di segmenti vincolato dalla capacità di segmentazione.
- Per i socket connessi l'indirizzo di destinazione è validato dalla controparte in cache dall'adozione e da `udp_connect`; l'invio batch non chiama `getpeername` per ogni batch; in caso di non corrispondenza dell'indirizzo di destinazione si rifiuta comunque con `EISCONN`.

### Socket Unix domain

Richiede l'abilitazione della feature `uds`.

- `EpollDriver` implementa `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`; supporta percorsi di filesystem e nomi astratti con primo byte NUL.
- `uds_bind` in caso di `EADDRINUSE` esplora prima il percorso; solo le voci stantie ancora esistenti come file di socket e con connessione rifiutata vengono rimosse e ritentate; i listener attivi e i file comuni restano invariati.

### Operazioni su file

Richiede l'abilitazione della feature `fs`.

- `EpollFile` fornisce `raw_fd`, `AsRawFd` e `Debug`. Dopo la chiusura `raw_fd` restituisce `-1`.
- `EpollDriver` implementa `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, il `file_drop` predefinito, nonché `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` supporta `O_DIRECT` e l'indicazione per disattivare la cache; la lettura/scrittura posizionata usa `pread` e `pwrite` senza spostare il cursore del file condiviso; `SyncMode::Data` e `Barrier` di `file_sync` passano da `fdatasync`, `Full` passa da `fsync`.
- `EpollDriver` implementa `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` e `fs_set_time`.

### Segnali

Richiede l'abilitazione della feature `signal`.

- `EpollDriver` implementa `SignalDriver`; `Cap::signal` è `POSIX_SUPPORTED`; fornisce `signal_open`, `signal_next` e `signal_close`; l'handle del segnale è `hio_linux_sys::signal::LinuxSignal`, condiviso con il backend `io_uring` per la registrazione e il handler di segnali a livello di processo.
- Lo stato di armo è in cache sul driver: `signal_open` lo pone a true, `signal_close` e la chiusura del loop lo aggiornano in base allo stato reale; i giri senza ascolto non fanno borrowing dello stato dei segnali.

### Build multipiattaforma

Su target non Linux il corpo del crate è vuoto: i tipi per driver, rete, file e segnali non esistono. Il workspace a livello superiore può quindi completare la compilazione e i controlli multipiattaforma su ambienti come macOS, Windows e altro.

# hio_posix

Base POSIX comune del runtime hio, che raccoglie le funzionalità Unix generiche condivise dai backend Linux e macOS: retry delle chiamate di sistema, indirizzi e opzioni socket, socket di dominio Unix, chiamate al filesystem e mapping dei segnali. La rilevazione della topologia specifica di Linux, il motore dei segnali, la scansione batch dei directory, la derivazione dei processi e la sorveglianza dei file sono forniti da [hio_linux_sys](https://docs.rs/hio_linux_sys); le parti portabili del mapping della memoria condivisa e della codifica dell'ambiente dei subprocess restano qui; la pool di file bloccanti e il contratto di file generico sono forniti da [hio_fsblock](https://docs.rs/hio_fsblock).

I cicli di readiness dei due backend di sistema sono diversi, ma le syscalls sottostanti sono pressoché identiche. Raggruppare questo codice in un unico punto consente ai backend di mantenere solo i propri meccanismi di completamento, mentre le differenze di adattamento al kernel sono centralizzate nei rami `cfg`.

## Funzionalità principali

- Codifica univoca degli indirizzi socket: `SockAddrBuf` supporta contemporaneamente gli indirizzi a lunghezza fissa di Linux e il prefisso `sin_len` di Darwin; bind, connect, accept e query di nome la condividono.
- Eliminazione delle duplicazioni dei socket Unix domain: `SockAddrUn`, `bind_fd` e `reclaim_stale` gestiscono in modo unificato i percorsi file, lo spazio dei nomi astratto di Linux e il rilevamento dei socket residui.
- Mapping dei segnali unificato: la conversione tra numeri di segnale POSIX e `SignalKind` è mantenuta in un'unica copia. I gestori `sigaction` di Linux, le slot dei descrittori di sveglia e il registro a livello di processo sono gestiti da hio_linux_sys; `kqueue` di macOS mantiene i propri meccanismi di installazione e propagazione.
- Memoria condivisa portabile: `PosixShm` unifica il mapping `MAP_SHARED`, la validazione della lunghezza dell'oggetto di supporto, l'acquisizione e il rilascio dei descrittori; il metodo di creazione resta fornito dai singoli backend.
- Base per subprocess: `encode_env_pair` / `build_envp` completano la codifica dell'ambiente prima di fork o `posix_spawn`; `proc_kill` invia in modo unificato i segnali standard.
- Registro di hook deboli: `AuxList` utilizza `WeakHookList` di [hio_slab](https://docs.rs/hio_slab) per conservare gli hook deboli; a ogni ciclo, gli hook ancora vivi vengono promossi a `Rc` e restituiti al chiamante; le callback si eseguiscono al termine del prestito e ammettono cicli rientranti; gli hook obsoleti vengono potati nello stesso svuotamento.

## Gate delle feature

- Funzionalità predefinite vuote: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, opzioni intere per socket, `configure_fd`, `apply_sock_cfg`, `iov_dst`; in `net_ext`: keepalive, linger, broadcast, TTL, multicast, `sock_fionread`, limiti di batch e supporto ai dati ausiliari
- `tcp` (attiva anche `net`): `connect_in_progress` / `take_sock_error` (condivisi con `uds`)
- `udp` (attiva anche `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; su Linux sono presenti inoltre `UdpAux`, `set_gro` e gli stati `GSO_OFF` / `GSO_STUCK`
- `uds` (attiva anche `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` di `uds_pass` (il limite `MAX_PASS_FD` è definito nel contratto di `hio_trait`) e supporto alla codifica/decodifica e validazione dei messaggi di controllo `SCM_RIGHTS`; `extract_pass_fd_into` aggiunge direttamente alla lista di descrittori del chiamante, senza richiedere un `Vec` temporaneo
- `fs`: supporto POSIX per apertura/sincronizzazione/preallocazione/suggerimenti/lock di intervallo/link
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Sui target non-Unix nessun modulo viene compilato; il crate resta comunque buildabile senza errori, facilitando i controlli a slice su tutta la workspace.

## Layout dei file

- `src/lib.rs`: organizzazione dei moduli e gate delle feature.
- `src/err.rs`: cattura degli errori, retry per interruzione da segnale e costruzione di errori per argomenti invalidi.
- `src/aux.rs`: registro degli hook di completamento ausiliario `AuxList` (sopra `hio_slab::WeakHookList`) e recupero della lista di sveglia.
- `src/guard.rs`: utility sui descrittori grezzi `check_raw_fd` e `set_cloexec`.
- `src/net.rs`: indirizzi dei socket, risoluzione dei nomi, opzioni intere, applicazione delle configurazioni e suddivisione delle dimensioni di I/O.
- `src/net_ext.rs`: keepalive, linger, broadcast, TTL, multicast, `sock_fionread`, limiti di batch e decodifica dei dati ausiliari.
- `src/udp.rs`: stati di rilevamento GSO/GRO per i datagrammi Linux, `UdpAux` e `set_gro`.
- `src/uds.rs`: indirizzi socket di dominio Unix, open, bind e recupero di file residui.
- `src/uds_pass.rs`: trasferimento di descrittori tramite `SCM_RIGHTS`, buffer di controllo `CmsgPassBuf`, validazione e supporto alla codifica/decodifica dei messaggi di controllo.
- `src/fs.rs`: utility per le syscalls POSIX su file e directory.
- `src/signal.rs`: mapping tra numeri di segnale POSIX e tipi di segnale, condiviso da tutti i backend e da hio_linux_sys.
- `src/shm.rs`: mapping `MAP_SHARED` e acquisizione dei descrittori di memoria condivisa.
- `src/proc.rs`: codifica dell'ambiente dei subprocess e invio di segnali.
- `src/tty.rs`: interrogazione delle informazioni sul terminale e guardia per la modalità raw.

## Utilizzo e interfacce

Gli esempi seguenti richiedono la feature `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Codifica univoca di indirizzi IPv4 e IPv6; bind, connect, accept condividono lo stesso buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // In caso di interruzione da segnale durante la syscall si ritenta; gli altri errori vengono restituiti invariati.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Rifiuta i descrittori già chiusi per evitare di passare -1 al kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Indirizzi socket

`SockAddrBuf` ospita sia gli indirizzi a lunghezza fissa di Linux sia il prefisso `sin_len` di Darwin; `from_addr`, `as_ptr`, `addr_len` e `to_addr` coprono bind, connect, accept e risoluzione dei nomi. L'archiviazione degli indirizzi è inizializzata on-demand: `from_addr` scrive solo la variante attiva, `to_addr` legge in base alla lunghezza soltanto il prefisso già scritto; il percorso di invio non azzera più la coda del buffer.

### Ottimizzazione dei socket

Il modulo `net` fornisce le funzioni di base per la codifica degli indirizzi e le opzioni intere; `net_ext` vi aggiunge keepalive, linger, broadcast, TTL, multicast IPv4, `sock_fionread` e `sock_peer`. `apply_sock_cfg` applica le impostazioni di `SockCfg` al descrittore; `connect_in_progress` e `take_sock_error` gestiscono la connessione asincrona. Con `udp` attivato sono disponibili inoltre `set_sock_tos` / `set_sock_ttl`, che scrivono i campi IPv4 o IPv6 in base alla famiglia di indirizzi.

### Offload dei datagrammi

`UdpAux` memorizza lo stato di rilevamento `UDP_SEGMENT` per ogni socket datagramma Linux: `GSO_OFF` indica che il kernel ha rifiutato o disattivato la funzionalità, `GSO_STUCK` indica il fallimento del reset neutro e che da quel momento il kernel frammenta secondo la lunghezza del segmento di rilevamento; entrambi gli stati sono considerati disabilitati e `gso_max_seg` restituisce rispettivamente 1 e `GSO_PROBE_SEG`. `set_gro` attiva o disattiva la coalescenza in ricezione; se il kernel non implementa tale opzione, il comportamento originale viene mantenuto.

### Retry delle syscalls

`retry_eintr` riesegue la closure quando viene restituito `EINTR`; `retry_eintr_size` gestisce le syscall che restituiscono `isize`. Gli altri errori vengono restituiti immediatamente come `IoError`; `interrupted` e `would_block` servono a distinguere tra retry e readiness.

### Utility sui descrittori

`check_raw_fd` rifiuta i descrittori già chiusi prima di passarli al kernel; `set_cloexec` marca il descrittore come close-on-exec.

### Trasferimento di descrittori

Il modulo `uds_pass` incapsula il trasferimento di descrittori tramite `SCM_RIGHTS`: `CmsgPassBuf` fornisce un buffer di controllo allineato a parola, con un massimo di `MAX_PASS_FD` descrittori per messaggio secondo il contratto. `validate_send_pass` e `validate_recv_pass` verificano la lunghezza del payload, la lista di handle e la capacità di ricezione prima dell'invocazione della system call; `fill_pass_cmsg` scrive il messaggio `SCM_RIGHTS` in `CmsgPassBuf` senza un secondo controllo di confine; `extract_pass_fd_li` estrae i descrittori e, su piattaforme non Linux, imposta `FD_CLOEXEC`; in caso di truncamento `MSG_CTRUNC` o annullamento asincrono (`close_pass_fd_li`), i descrittori già installati vengono chiusi in spazio O(1) e senza allocazioni heap.

### Registro di hook deboli

`AuxList` registra i hook di svuotamento tramite `Weak<dyn AuxDrain>`; `register` li aggiunge, `take_live` aggiorna gli hook attivi, `give_back` li restituisce, `reclaim_idle` elimina le voci obsolete in base alla capacità, `has_idle_capacity` permette al ciclo di eventi di determinare se è necessario svuotare, e `wake_li` esegue il callback al termine del prestito.

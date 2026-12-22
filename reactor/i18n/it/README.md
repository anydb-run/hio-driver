# hio_reactor

Il motore di socket condiviso dai backend a readiness di hio, riutilizzato da Linux `epoll` e macOS `kqueue`: cache di readiness per singolo core, tabella generazionale di readiness, tutte le operazioni su stream / datagrammi / dominio Unix, nonché l'hook di restituzione della piscina di buffer gestiti.

La logica di attesa della readiness, il retry su `EAGAIN`, la decodifica batch dei metadati e il prestito dei buffer è identica nei due backend; le differenze risiedono solo nelle chiamate di registrazione e in poche costanti di policy. Una volta centralizzato il motore in un unico punto, i backend conservano soltanto il loop di eventi, i tipi di handle pubblici e le system call di piattaforma.

## Caratteristiche principali

- Cache di prontezza mononucleo: ogni socket dispone di bit di prontezza e risvegliatori memorizzati nella propria cache; il percorso caldo legge direttamente l'handle, senza ricorrere al driver né consultare tabelle; il ciclo conserva solo slot deboli per riconvertire gli eventi del kernel in handle.
- Tabella di prontezza generazionale a segmenti: gli slot sono allocati per segmenti secondo `READY_PER_SEG`, con generazione incrementata e riavvolta, per evitare che eventi obsoleti colpiscano slot riutilizzati; i segmenti liberi in coda vengono troncati nel ciclo di riciclo, quelli vuoti intermedi riutilizzati sul posto e il ciclo attivo non viene svegliato dal timer di riciclo.
- Integrazione monomorfizzata staticamente: `ReactorHost` descrive solo registrazione, attivazione della prontezza in scrittura, hook di riciclo e politiche di piattaforma; tipi condivisi come `Sock<H>` e `SockReadyTable` vengono monomorfizzati a tempo di compilazione per ogni backend, senza dispatch dinamico.
- Implementazione unificata del protocollo: stream, datagrammi, domini Unix, opzioni estese e passaggio di descrittori `SCM_RIGHTS` sono scritti una sola volta; i backend devono solo richiamare le macro `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`, mentre l'inoltro del contratto viene generato a tempo di compilazione.
- Coesione delle differenze di piattaforma: la prontezza in scrittura su richiesta di Linux, `MSG_NOSIGNAL` e `MSG_CMSG_CLOEXEC`, insieme ai doppi filtri permanenti di Darwin, `SO_NOSIGPIPE` e `recvmsg_x` / `sendmsg_x` / `writev`, convergono nelle costanti di `ReactorHost` e negli hook `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` dichiara solo il limite per singola operazione e una chiamata al kernel.
- I buffer gestiti restano sul core di appartenenza: il pool di buffer registra solo hook di riciclo deboli (`hio_slab::WeakHookList`); i blocchi effettivi restano di proprietà del pool e vengono riciclati sul core che li ha creati, mentre le connessioni inattive non occupano buffer di lettura.
- Datagrammi connessi: `udp_send_connected` / `try_send_connected` omettono l'indirizzo di destinazione e usano direttamente `send`, evitando `EISCONN` sui socket connessi.
- Cache del peer: l'adozione e `udp_connect` registrano il peer dei socket datagramma connessi; in invio viene usata per verificare l'indirizzo di destinazione, senza chiamare `getpeername` ogni volta; in caso di connessione fallita si rilegge dal kernel e la cache riflette solo lo stato reale.
- Regolazione centralizzata dei datagrammi: `SockReady` conserva lo stato di rilevamento GSO di `UdpAux` su Linux; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` e `dont_frag_ok` vengono inoltrati a `hio_posix::udp` e `hio_posix::net`, così i due backend traggono conclusioni coerenti per lo stesso socket.
- Percorso rapido di lettura speculativa: nella ricezione gestita, finché la prontezza di lettura del kernel memorizzata è ancora valida, si tenta prima la lettura e poi si sospende; i dati rimasti dopo aver riempito l'intera finestra non devono attendere il successivo evento del kernel; le modifiche di interesse rifiutate segnalano comunque prima l'errore.

## Gating delle funzionalità

- Vuoto per impostazione predefinita: `ReactorInner` (stato vuoto quando non include la parte di rete)
- `net` (abilita anche `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, tabella di prontezza, invio/ricezione su stream e opzioni estese
- `tcp` (abilita anche `net`, `hio_posix/tcp`, `hio_posix/fs`): bind/listen/connect TCP, ricezione gestita, invio/ricezione vettoriale, `StreamVecHost` e scheletro per l'invio di file `send_file_range`
- `udp` (abilita anche `net`, `hio_posix/udp`): invio/ricezione di datagrammi, finestre batch, ECN, GSO (Linux; su macOS operazione nulla equivalente), `UdpBatchHost`
- `uds` (abilita anche `net`, `hio_posix/uds`): bind/connect/listen di dominio Unix e passaggio di descrittori `SCM_RIGHTS`

Per le destinazioni non Unix non viene compilato alcun modulo; il crate può comunque essere compilato normalmente, facilitando la verifica a fette dell'intero workspace.

## Struttura dei file

- `src/lib.rs`: organizzazione dei moduli e gating per piattaforma.
- `src/host.rs`: contratto di `ReactorHost` e stato condiviso di `ReactorInner`.
- `src/ready.rs`: cache `SockReady` (con stato di rilevamento GSO su Linux e cache del peer per i datagrammi), decodifica di `ReadyEvent` e tabella generazionale `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, apertura/adozione/chiusura dei socket, attesa di prontezza e pool di buffer gestiti, accesso alla cache del peer.
- `src/op.rs`: ciclo di retry della prontezza condiviso da tutte le operazioni sui socket (bit di prontezza → chiamata di sistema → retry su `EINTR` / sospensione su `EAGAIN`).
- `src/send_file.rs`: hook `SendFileHost` e `send_file_range`; validazione degli intervalli di file, backoff del bit scrivibile, accumulo dei trasferimenti brevi, rilevamento della fine del file e classificazione degli errori sono tutti raccolti qui.
- `src/tcp.rs`: operazioni su stream e hook di invio vettoriale `StreamVecHost`.
- `src/udp.rs`: tabella batch dei datagrammi, decodifica ECN, finestre GSO, invio su socket connessi e hook `UdpBatchHost`.
- `src/uds.rs`: operazioni su stream di dominio Unix.
- `src/net_ext.rs`: opzioni estese dei socket, peek non distruttivo e datagrammi vettoriali.
- `src/uds_pass.rs`: passaggio di descrittori `SCM_RIGHTS`.
- `tests/unit/ready.rs`: test unitari per la cache di prontezza e la tabella di slot generazionale; `tests/ready.rs`, `tests/udp.rs` e `tests/tcp_vec.rs` coprono i percorsi pubblici.

## Utilizzo e interfacce

Gli esempi seguenti richiedono l'abilitazione della funzionalità `net`:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Apre un socket non ancora associato a un ciclo; può essere migrato tra thread verso un core di destinazione e poi adottato.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Handle del socket

`UnboundSock` indica un descrittore non ancora registrato, che può essere spostato tra thread; `sock_adopt` lo adotta sul core di destinazione, `sock_from_std_tcp` e `sock_from_std_udp` prendono in carico gli handle della libreria standard. `Sock<H>` appartiene a un solo core, `ready` restituisce la cache di prontezza integrata, `belongs_to` verifica l'appartenenza.

### Tabella di prontezza

`SockReadyTable` memorizza gli handle tramite slot segmentati e codici; `ReadyKey` codifica le chiavi degli eventi del kernel; `SockReady` mette in cache i bit di prontettura lettura/scrittura, EOF ed errori; il percorso hot legge direttamente dall'handle senza ricorrere al driver.

### Invio di file

È necessario abilitare la feature `tcp`. `send_file_range` invia un intervallo di file a un socket stream: una chiamata al kernel per blocco, il payload non attraversa lo spazio utente:

- Il controllo dell'appartenenza e della chiusura dell'handle precede qualsiasi attesa: se l'handle non appartiene al ciclo corrente o il descrittore è già chiuso, si restituisce un errore direttamente.
- Si accettano solo socket stream; per gli handle datagram si restituisce `InvalidInput`.
- Una lunghezza zero restituisce `Ok(0)` prima del clamping: `sendfile` interpreta una lunghezza zero come invio fino alla fine del file, non si può delegare al kernel, pertanto non si genera alcun errore nemmeno quando l'offset è fuori intervallo ma la lunghezza è zero.
- La lunghezza viene clamped all'intervallo rimanente rappresentabile dall'offset con segno del kernel; se l'offset supera tale intervallo si restituisce un errore, se dopo il clamping la lunghezza è zero si restituisce anch'essa `Ok(0)`.
- Ad ogni round si verifica prima il bit di scrivibilità in cache; si attende la prontezza in scrittura solo se non è già soddisfatta. Un risveglio spurio non provoca una chiamata al kernel destinata a fallire.
- Ogni blocco parte da `off + bytes_inviati`, con lunghezza non superiore a `SendFileHost::TRANSFER_MAX`; dopo ogni attesa si risolve nuovamente il descrittore di destinazione: un handle chiuso non passerà un descrittore obsoleto al kernel.
- Si accumula prima il progresso del passo corrente e solo dopo si verifica la fine del file: se la chiamata ha successo ma non ha avanzato, si termina con il conteggio dei byte già inviati.
- `EINTR` viene riprovato direttamente; `WouldBlock` azzera il bit di scrivibilità e si sospende fino al round successivo; gli altri errori vengono propagati.
- Il backend fornisce solo `SendFileHost::TRANSFER_MAX` e `send_file_step`: il primo è il limite per singolo blocco, il secondo restituisce il risultato della chiamata al kernel e i byte da essa avanzati; anche un'interruzione da segnale viene riportata invariata, la classificazione è gestita uniformemente dallo scheletro.

### Integrazione del backend

`ReactorHost` descrive solo la registrazione, l'armamento della prontezza in scrittura, gli hook di rilascio e le policy di piattaforma; `ReactorInner` conserva lo stato condiviso e gli hook di rilascio deboli. Una volta che ciascun backend implementa `ReactorHost`, le operazioni su stream, datagrammi e dominio Unix vengono generate in modo monomorfo da questo crate.

`tcp_driver_impl!`, `udp_driver_impl!` e `net_driver_impl!` generano le implementazioni di inoltro per `*Driver`; il backend conserva solo gli handle pubblici, le chiamate di sistema di piattaforma e pochi hook; la regolazione dei descrittori durante l'adozione è gestita da `ReactorHost::tune_adopted`, per impostazione predefinita senza alcuna modifica. I contratti per il dominio Unix e il file system sono generati da `uds_driver_impl!` e `hio_fsblock::fs_driver_impl!`.

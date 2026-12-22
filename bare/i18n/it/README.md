# hio_bare

Backend bare metal e unikernel di hio. Sostituisce le chiamate del sistema operativo con un `BarePlatHook` fornito dal codice a livello di scheda: clock monotono, sonno prolungato tramite `wfi` e interruzioni inter-core, oltre a due anelli di completamento per dispositivi a blocchi e schede di rete. Le capacità di dominio come l'enumerazione dei volumi, l'ascolto dei montaggi, la memoria condivisa, l'isolamento dei task, la console e i segnali vengono integrate tramite hook di dominio plug-in, senza dover inserire tutti i dispositivi nella stessa interfaccia.

Il driver dipende solo da `core` e `alloc` e compila direttamente su `target_os = "none"`. La sottomissione resta affidata al thread di loop: il runtime preleva i descrittori dalla coda di sottomissione e programma il dispositivo; al completamento, reinserisce `BareDoneItem` nell'anello di completamento dell'hook. L'hook esegue solo operazioni lato interruzione, senza allocazione e senza lock bloccanti. Gli hook di dominio si eseguono in modo sincrono sul core proprietario, possono detenere brevemente il lock di livello scheda, ma non devono bloccarsi né addormentarsi.

## Caratteristiche principali

- Due anelli di sottomissione e due anelli di completamento: le richieste a blocchi e di rete sono accodate separatamente; il codice a livello scheda preleva i descrittori per coda e il lato interruzione reinserisce i completamenti per chiave di slot.
- Crescita on-demand della tabella slot: all'avvio del driver non si riserva spazio; la capacità cresce a pagine alla prima scrittura fino al limite `sq_cap` e l'indirizzo dello slot resta stabile per l'intero ciclo di vita del descrittore.
- Protezione anti-riutilizzo: al rilascio dello slot si incrementa il codice epoca; un completamento tardivo dopo l'annullamento del task viene classificato come stantio per disaccordo dell'epoca e non colpisce lo slot riutilizzato.
- Risveglio senza perdite: il codice di risveglio e il conteggio dei completamenti vengono inseriti in un `AtomicU64`, per reclamare la notifica e incrementare la generazione con una singola operazione CAS; prima di entrare in sonno, viene effettuata una verifica nella stessa sezione critica, mentre le attese prolungate utilizzano `wfi` abbinato a interruzioni inter-core.
- Funzionalità ortogonali: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` sono indipendenti; tutte disattivate di default e componibili liberamente per la compilazione su `aarch64-unknown-none` e `x86_64-unknown-none`.
- Ganci di dominio plug-and-play: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` vengono montati tramite `BareDriver::set_*_hook`; in assenza di un gancio, la corrispondente capacità restituisce `Unsupported` e `cap()` disattiva di conseguenza tale capacità.
- Verifica di appartenenza handle: gli handle di monitoraggio mount e di monitoraggio segnali portano un identificativo del proprietario; passati a un altro driver restituiscono `InvalidInput`, evitando manipolazioni accidentali di slot non correlati.
- Nessuna dipendenza dalla libreria standard: le implementazioni di errore interne ai driver definiscono manualmente `Display` e convertono in `hio_trait::IoError`, preservando il codice di stato originale del dispositivo; gli hook di dominio restituiscono direttamente `IoResult` e l'interfaccia pubblica non espone le enum di errore interne.

## Gating delle funzionalità

| Nome funzionalità | Abilita anche | Nuove capacità |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Predefinito vuoto | Nessuna | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` e `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Nessuna | `ShmDriver`, `BareShmRegion`, `BareShmHook` e costanti di allineamento |
| `proc` | Nessuna | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` viene introdotto solo nelle slice che necessitano di una tabella di slot riciclabili; `shm` e `proc` sono interamente gestiti dagli hook di dominio e non trascinano questa dipendenza.

## Disposizione file

| File                     | Contenuto                                                            |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Esportazione moduli e interfaccia pubblica.                          |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` e il portabile `BareNullHook`.       |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, code di descrittori e tabella di slot a crescita su richiesta. |
| `src/future.rs`          | Task di attesa completamento: stato, risultato a lunghezza fissa, buffer di lettura e scrittura. |
| `src/error.rs`           | Classificazione errori interni e decodifica stato di completamento. |
| `src/event_queue.rs`     | Coda eventi condivisa da mount, directory e console.                |
| `src/op.rs`              | Codici operazione, bit opzione e bit flag di completamento.          |
| `src/fs.rs`              | Implementazione `FsDriver` e `BareFile`.                             |
| `src/fs_bulk.rs`         | Implementazione `FsBulkDirDriver`: directory in blocco e informazioni volume. |
| `src/net.rs`             | Implementazione `NetDriver`, `BareSock`, `BareUnboundSock` e `BareBufPool`. |
| `src/watch.rs`           | Implementazione `WatchDriver`, `BareDirWatch` e coda eventi directory.|
| `src/mount.rs`           | Implementazione `MountWatchDriver`, `BareMountWatch` e coda eventi hot-plug. |
| `src/shm.rs`             | Implementazione `ShmDriver` e `BareShmRegion`.                      |
| `src/proc.rs`            | Implementazione `ProcSpawnDriver` e interrogazione stato di uscita.  |
| `src/tty.rs`             | Implementazione `TtyDriver`, `BareRawGuard` e coda eventi console.   |
| `src/signal.rs`          | Implementazione `SignalDriver`, `BareSignal` e invio tramite bitmap interruzione. |
| `tests/bare_sim.rs`      | Simulazione deterministica: iniezione completamenti, interruzioni inter-core, timeout e annullamento. |
| `tests/bare_ext_sim.rs`  | Simulazione hook di dominio: enumerazione volumi, mount, pagine condivise, task, console e segnali. |

## Uso e interfaccia

Il codice a livello scheda implementa prima l'hook, poi passa il driver al thread di loop:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Scheletro hook a livello scheda: ogni metodo legge o guida l'hardware corrispondente.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Legge il timer a livello scheda
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Riverifica il codice epoca di risveglio, poi wfi o hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Attiva interruzione inter-core
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Sposta i completamenti a blocchi pendenti in out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Sposta i completamenti di rete pendenti in out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Il thread di loop prima svuota i descrittori in stacco, li usa per programmare il dispositivo, poi attende completamento o risveglio inter-core.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programma il dispositivo a blocchi con item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` accetta `Arc<dyn BarePlatHook>`; il codice a livello scheda può conservare un handle dello stesso hook per l'iniezione di interruzioni, mentre il thread di loop continua a detenere `Rc<BareDriver>`.

### Driver

- `new` / `new_on`: crea driver e handle di risveglio secondo `DriverCfg`; il processore logico predefinito è zero.
- `with_shared_hook`: crea il driver con hook condiviso, utile a livello scheda per conservare l'ingresso di interruzione.
- `now_ns`: legge l'orologio monotono a livello scheda, soddisfacendo anche `Clock`.
- `flush_submit`: sposta i descrittori in stacco nella coda di sottomissione prelevabile; se `submit_all` è falso, al massimo 32 alla volta.
- `drain_blk_submit_li` / `drain_net_submit_li`: preleva i descrittori per categoria di dispositivo e restituisce il numero di voci scritte.
- `submit_wait`: prima invia la richiesta, poi svuota i due anelli di completamento; in assenza di completamenti, entra in `wfi` in base al timeout e restituisce zero se viene risvegliato da un'interruzione inter-core.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: conteggio di slot in volo, completamenti obsoleti, orfani rilasciati dai completamenti dopo una cancellazione, descrittori in staging e descrittori in attesa di prelievo.
- `local_wake`: restituisce `BareWake` che punta a questo loop.
- `BareQueue` distingue le code di submission per dispositivi a blocchi e per la rete; `slot_leak_cnt` riporta gli slot non ancora restituiti al momento della distruzione del driver, per consentire ai test a livello di scheda di verificare eventuali perdite.

### Piattaforma e topologia

- `BarePlatform<H>` implementa `Platform`: `probe_topo` restituisce un `BareTopo` monoprocesso, `new_driver` costruisce l'hook con `H::default()`; le schede che richiedono parametri di runtime usano direttamente `BareDriver::new_on`.
- `BareTopo::new` (e `Default`) costruisce una topologia di prestazioni mononucleo omogenea, `with_cpu_li` accetta la tabella dei processori fornita dalla scheda; `pin_current` registra il core corrente, `pin_verify` verifica la registrazione.
- `BareWake` implementa `RemoteWake`: `wake` incrementa il codice di risveglio e attiva un'interruzione inter-core; `wake_from_core`, quando il core di origine coincide con il core proprietario, imposta solo il flag di elaborazione pendente senza attivare l'interruzione.

### Sistema di file

Con `fs` abilitato implementa `FsDriver`, tipo handle `BareFile`, `Cap::direct_io` è vero.

- Apri, leggi, scrivi, sincronizza, modifica lunghezza, prealloca, suggerisci accesso e chiudi passano tutti per la coda di sottomissione a blocchi; buffer e percorsi sono trattenuti dal task fino al completamento.
- `file_stat` e `fs_stat` copiano il `FileStat` restituito dal dispositivo dal buffer di risultato dello slot; il buffer di risultato è fisso a 128 byte.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` e `fs_sync_dir` reinseriscono solo lo stato.
- `fs_read_dir` restituisce `Unsupported`: i record directory portano nomi file a lunghezza variabile, l'ABI dei descrittori a lunghezza fissa non può espprimerli; la scheda deve avere il proprio formato di record.

### Rete

Con `net` abilitato implementa `NetDriver`.

- `sock_open` alloca un numero socket e invia un descrittore di controllo nella coda di sottomissione di rete; i bit opzione sono nel modulo `op`; `sock_adopt` converte un handle non associato in un `BareSock` posseduto dal loop.
- `buf_pool_new` restituisce `BareBufPool` e registra il numero di blocchi e i byte per blocco; rifiuta se il numero di blocchi o i byte per blocco sono zero. `ManagedBuf` è `Vec<u8>`.
- `sock_close` passa per l'anello di completamento di rete; al completamento restituisce l'handle.

### Monitoraggio

Con `watch` abilitato implementa `WatchDriver`.

- `dir_watch_open` salva il percorso e i bit di filtro e rifiuta un filtro vuoto; quando il thread di loop preleva modifiche directory, la scheda chiama `inject_dir_event`, il driver lancia l'evento e risveglia il task corrispondente.
- All'annullamento dell'handle di monitoraggio si cancellano i propri eventi e attesi; anche senza `dir_watch_close` esplicito non restano residui.
- `dir_watch_next` rimuove in un'unica chiamata tutti gli eventi di tale watcher; lo stesso watcher può essere atteso contemporaneamente da più task, ogni attesa è registrata in modo indipendente, l'annullamento rimuove solo sé stesso senza lasciare eventi residui.
- `dir_watch_close` è idempotente; gli eventi dopo la chiusura vengono scartati e le attese successive restituiscono `Closed`.
- `proc_wait_exit` e `raw_fd_wait` utilizzano l'anello di completamento di rete per decodificare rispettivamente lo stato di uscita e i flag di prontezza; il handle di ascolto per i descrittori grezzi è `BareRawHandle`. Quando un sottoprocesso termina, la scheda invia un completamento `PROC_WAIT` all'anello di rete, senza alcun polling sincrono.

### Hook di dominio

Gli hook di dominio sono memorizzati tutti nel driver come `&'static dyn` e montati tramite `set_*_hook`. Gli hook non montati fanno sì che la chiamata corrispondente restituisca `Unsupported` e `IoDriver::cap()` azzera il bit corrispondente; la costante `CAP` riflette comunque le funzionalità in fase di compilazione. `BareNullHook` è l'implementazione completamente vuota dell'hook di piattaforma, pensata per i test e per l'avvio a livello di scheda quando l'hardware non è ancora collegato.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` e `volume_info` supportano `FsBulkDirDriver`; `mount_list` fornisce lo snapshot iniziale al monitoraggio mount. I record directory sono prodotti direttamente dal layer di volume read-only a livello scheda, senza passare per i descrittori a blocchi.
- `MountWatchDriver` (`watch`): `mount_watch_open` alla prima apertura inizializza lo snapshot tramite hook; la board segnala eventi hot-plug tramite `inject_mount_event`, il driver aggiorna lo snapshot e sveglia tutti i task in attesa, lo stesso watcher supporta multiple attese concorrenti. Quando il backlog di un singolo watcher supera 8 elementi, viene collassato in un singolo `Overflow`; il chiamante deve rileggere `mount_list`. L'handle porta un identificatore di proprietà, passarlo a un altro driver restituisce `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` restituisce dal pool di pagine fisiche riservate l'indirizzo di base mappato direttamente e l'handle fisico; il driver verifica allineamento e lunghezza, e `BareShmRegion` restituisce la quota tramite `shm_free` al momento della distruzione. Allineamento predefinito 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` supporta fino a 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` assume il controllo di una regione già trasferita tramite `shm_adopt` e per impostazione predefinita restituisce `Unsupported`.
- `BareProcHook` (`proc`): `spawn` restituisce il pid e i handle dei canali per i flussi standard, mentre `signal` invia un `ProcSignal`; al termine del sottoprocesso, la scheda invia un completamento `PROC_WAIT` nell'anello di rete, che viene decodificato da `proc_wait_exit` come `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` restituisce `TtyInfo`, `set_raw` restituisce lo stato raw pre-commutazione; `BareRawGuard` alla distruzione ripristina esattamente tale stato e può essere nidificato in modo sicuro. La board segnala tasti, tasto di interruzione o variazioni della dimensione della finestra tramite `inject_tty_event`, `tty_next_event` sveglia tutti i task in attesa, la stessa console supporta multiple attese concorrenti; il limite di eventi per singola chiamata è `BARE_TTY_EVENT_MAX`, i tipi di evento sono `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): il gestore delle interruzioni si limita a impostare un bitmap atomico, mentre `take_pending` lo svuota sul core di ciclo; il driver associa ogni segnale al listener che lo ha richiesto e risveglia il task, unendo i segnali duplicati. `inject_signal` consente al thread di ciclo di inviare direttamente i segnali. Anche in questo caso, il handle di ascolto verifica la proprietà; gli handle esterni restituiscono `InvalidInput`.

## ABI dei descrittori

`BareSubmitItem` è un descrittore a 12 campi `#[repr(C)]` (con campo di padding esplicito `_pad`); `slot_key` a zero indica solo controllo senza reinserimento completamento. Il modulo `op` definisce i codici operativi stabili:

- Operazioni file 1 a 16, operazioni rete 32 e 33, operazioni monitoraggio 48 e 49.
- `flag` porta opzioni di apertura, livello di sincronizzazione, suggerimento di accesso o direzione di ready; `handle` è file, socket, monitoraggio o handle di processo; `off` con `arg0` e `arg1` portano offset e scalari aggiuntivi; `addr` e `len` descrivono l'input, `out_addr` e `out_len` descrivono l'output a lunghezza fissa.

`BareDoneItem` è un record a 16 byte `#[repr(C)]`: `slot_key` punta al slot, `res` è il numero di byte, un handle o uno stato negativo, `flag` è il flag di ready o di uscita. Gli stati negativi sono mappati su `IoError` e i codici originali sono preservati.

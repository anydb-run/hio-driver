# hio_fsblock

Motore di file bloccanti condiviso dai backend ready di hio, riutilizzato da Linux `epoll` e macOS `kqueue`: pool a disco a avvio pigro con singolo thread worker, handle di file sicuri al cancel tra thread, ed implementazione generica di `FsDriver` e `FsExtDriver`.

Il loop ready non può guidare direttamente file normali, quindi tutte le chiamate potenzialmente bloccanti vengono delegate ai thread worker del pool a disco. Una volta centralizzato il motore in un unico punto, i due backend conservano solo il loop di eventi e la tabella ready, senza più duplicare il codice di filesystem.

## Caratteristiche principali

- Pool di disco a avvio pigro: `FsPool` crea l'unico worker thread solo alla prima operazione su file; i cicli puramente di rete non occupano thread di disco né memoria degli anelli.
- Hook di drenaggio: `FsPool` implementa `hio_trait::AuxDrain` (ri-esportato da `hio_posix::aux`); il loop di readiness drena gli elementi completati prima di sospendersi.
- Slot anello di singola cache line: core e thread worker si passano i task tramite due anelli SPSC allineati a 128 B; `FsOp`, `SubJob` e `DoneJob` sono tutti confinati in una singola cache line.
- Handle sicuri al cancel: `BlockFile` condivide il descrittore tramite `Rc<OwnedFd>`; anche se l'handle viene scartato in futuro, le operazioni in corso mantengono il descrittore bloccato e solo l'ultimo proprietario effettua la chiusura.
- I buffer restano sul core proprietario: i buffer disassemblati vengono ricostruiti e liberati dalla guardia di restore di [hio_slab](https://docs.rs/hio_slab) al completamento o al cancel; i payload abbandonati si fermano accanto allo slot e vengono sempre distrutti sul core che li ha creati.
- Contratto di file unificato: `FsBlockHost` astrae il loop di backend e il pool a disco; il modulo `op` implementa in modo generico open/read/write/sync/alloc/advise/stat, operazioni su directory, I/O vettoriale, lock a intervalli di byte e operazioni di link.
- Semantica di scrittura in append: la scrittura vettoriale sugli handle in append passa per `writev`; `O_APPEND` non viene scartato su XNU a causa di `pwritev` e il parametro di offset non sovrascrive il contenuto esistente.
- Coerenza delle differenze tra piattaforme: le divergenze tra Linux e Darwin per `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` ecc. restano nei rami `cfg` di `hio_posix`; il presente package si occupa solo di schedulazione e ciclo di vita degli handle.

## Gate delle feature

| Nome feature | Attivazione correlata | Capacità aggiuntive                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Caratteristica vuota predefinita | Nessuna       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Sui target non Unix nessun modulo viene compilato; la crate resta comunque costruibile, facilitando i controlli per slicing dell'intero workspace.

## Layout dei file

- `src/lib.rs`: organizzazione dei moduli e gate delle piattaforme.
- `src/pool.rs`: pool a disco a avvio pigro, due anelli SPSC, submit, cancel, reclaim e thread worker.
- `src/file.rs`: handle `BlockFile` con descrittore condiviso al cancel.
- `src/op/`: operazioni generiche `FsDriver`/`FsExtDriver` di `FsBlockHost` e di `file.rs` / `dir.rs`, nonché `impl_fsblock_file!`, `fs_driver_impl!` e `fs_ext_driver_impl!` in `macros.rs`.

## Utilizzo e interfacce

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Handle di wakeup minimale: il pool a disco lo usa per svegliare il loop di eventi a cui appartiene dopo il completamento di un'operazione.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // La costruzione avvia il thread worker; le successive operazioni di file vengono tutte sottoposte ai due anelli SPSC.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Pool a disco

`FsPool::start` avvia l'unico worker thread; `submit` e `submit_batch` restituiscono `FsFuture`, la rimozione del future equivale ad annullamento. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` e `worker_qos` espongono lo stato di esecuzione; `reclaim_idle` recupera i slot inattivi.

### Handle di file

`BlockFile::from_owned_fd` incapsula il descrittore; `cloned_fd` fa sì che ogni operazione in corso detenga un `Rc<OwnedFd>`; `detach_fd` stacca il descrittore prima della chiusura. `belongs_to` stabilisce se l'handle appartiene al driver corrente.

### Operazioni del driver

`FsBlockHost` astrae il loop del backend e la pool a blocchi; le funzioni generiche in `hio_fsblock::op` quali `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` inviano le richieste alla pool e restituiscono l'implementazione completa di `FsDriver`/`FsExtDriver`. `run_fd_blocking` consente a una closure di entrare in un worker thread mantenendo un `Rc<OwnedFd>`; `file_target` verifica prima l'appartenenza del handle e poi recupera il descriptor.

Le operazioni che restituiscono `()` o `bool` vengono eseguite tramite `run_blocking_unit_with` / `run_blocking_bool_with` (le versioni `run_fd_blocking_unit` / `run_fd_blocking_bool` sono quelle a descriptor): il risultato viene restituito insieme all'elemento di completamento, senza più allocare uno slot di risultato separato.

Le letture/scritture sparse decompiono i buffer direttamente nelle tabelle di segmenti poolizzate; la disposizione delle tabelle è identica a `iovec` del kernel e i vettori che superano il contenuto della riga non costruiscono più una tabella di slice intermedia.

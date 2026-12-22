# hio_fsblock

De blockerende bestandsengine die door de ready-state back-ends van hio wordt gedeeld en hergebruikt via Linux `epoll` en macOS `kqueue`: een traag gestarte diskpool met één werkthread, draadoverschrijdend afbreekveilige bestandshandles, en een algemene implementatie van `FsDriver` en `FsExtDriver`.

Een ready-loop kan gewone bestanden niet rechtstreeks aansturen, dus alle potentieel blockerende aanroepen worden overgelaten aan de werkthread van de diskpool. Nadat de engine is gecentraliseerd, houden de twee back-ends alleen de eventloop en de ready-table over, zonder elk een eigen kopie van de bestandssysteemcode.

## Kernkenmerken

- Lazy-init schijfpool: `FsPool` creëert de enige werkgthread pas bij de eerste bestandsoperatie; een pure netwerkloop beslist geen schijfgthreads of ringgeheugen in.
- Drainhook: `FsPool` implementeert `hio_trait::AuxDrain` (heruitgevoerd door `hio_posix::aux`); de ready-loop trekt de afgeronde items leeg vóór het inslaapn.
- Enkele cacheline-ringslots: de core en de werkthread leveren taken over via twee 128 B uitgelijnde single-producer/single-consumer-ringen; `FsOp`, `SubJob` en `DoneJob` zijn allemaal beperkt tot één cacheline.
- Afbreekveilige handle: `BlockFile` deelt de descriptor via `Rc<OwnedFd>`; lopende operaties fixeren de descriptor nog bij latere afval, en pas de laatste eigenaar sluit werkelijk.
- Buffer blijft op zijn eigen core: gedemonteerde buffers worden door de [hio_slab](https://docs.rs/hio_slab)-herstelwacht bij voltooiing of afbrekwerk heropgebouwd en vrijgegeven; verwaarloosde belastingen parkeert naast het slot en wordt altijd op de core gedenatureerd die ze heeft gecreëerd.
- Gevestigd bestandscontract: `FsBlockHost` abstraheren de back-endloop en de diskpool; de `op`-module implementeert generiek open/read/write/sync/alloc/advise/stat, mapoperaties, scatter/gather-lees/schrijf, byte-bereiksloten en linkoperaties.
- Append-schrijfsemantiek: scatter-schrijven op een append-handle gaan via `writev`; `O_APPEND` wordt door `pwritev` niet op XNU verworpen, en de offsetparameter overschrijft geen bestaande inhoud.
- Platformverschillen coherente: Linux- en Darwin-verschillen zoals `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` blijven in de `cfg`-takken van `hio_posix`; dit pakket is uitsluitend verantwoordelijk voor scheduling en handle-levenscyclus.

## Feature-gates

| Featurenaam | Gekoppeld aan | Nieuwe capaciteit                                               |
| ---------- | -------- | -------------------------------------------------------------- |
| Standaard leeg trait | Geen       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Voor niet-Unix-doelen wordt geen enkele module gecompileerd; de crate bouwt nog steeds normaal, wat handig is voor workspace-slicecontrole.

## Bestandsindeling

- `src/lib.rs`: moduleorganisatie en platformgates.
- `src/pool.rs`: traag gestarte diskpool, twee SPSC-ringen, submit, cancel, reclaim en werkthread.
- `src/file.rs`: `BlockFile`-handle met cross-cancel gedeelde descriptor.
- `src/op/`: de generieke `FsDriver`/`FsExtDriver`-operaties van `FsBlockHost`, `file.rs` / `dir.rs`, en de macros `impl_fsblock_file!`, `fs_driver_impl!` en `fs_ext_driver_impl!` in `macros.rs`.

## Gebruik en interfaces

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimale wekkerhandle: nadat de diskpool een operatie heeft voltooid, wordt de bijbehorende eventloop ermewakker gemaakt.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Bouwen start direct de werkthread; latere bestandsoperaties worden uniform naar de twee SPSC-ringen gestuurd.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diskpool

`FsPool::start` start de enige werkgthread; `submit` en `submit_batch` retourneren een `FsFuture` — het opgeven van de future annuleert de operatie. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` en `worker_qos` tonen de runtime-status; `reclaim_idle` herstelt inactieve slots.

### Bestandshandles

`BlockFile::from_owned_fd` wrapt de descriptor; elke lopende operatie houdt via `cloned_fd` een eigen `Rc<OwnedFd>` vast; `detach_fd` lost de descriptor los vóór sluiten. `belongs_to` controleert of de handle bij de huidige driver hoort.

### Driveroperaties

`FsBlockHost` abstraheert de backend-loop en de schijfpool; de generieke functies `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` in `hio_fsblock::op` reiken aanvragen door naar de pool en leveren de volledige `FsDriver`/`FsExtDriver`-implementatie terug. `run_fd_blocking` laat een closure een werkthread binnenkomen terwijl `Rc<OwnedFd>` wordt vastgehouden; `file_target` controleert eerst de eigendomsverhouding van de handle en haalt daarna de descriptor op.

Operaties die `()` of `bool` retourneren, verlopen via `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` zijn de file-descriptorvarianten): het resultaat wordt samen met de voltooide operatie geretourneerd, zonder dat er een apart resultatslot wordt toegewezen.

Bij scatter/gather-lezen en -schrijven worden buffers direct ontbonden in de gepoolde segmenttabel. De opmaak van de segmenttabel komt overeen met de `iovec` van de kernel; voor vectoren die de regelinhoud overschrijden, wordt geen tussenslice-tabel meer opgebouwd.

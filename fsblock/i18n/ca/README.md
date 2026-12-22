# hio_fsblock

Motor de fitxers bloquejants compartit pels backends de tipus ready de hio, reutilitzat entre `epoll` de Linux i `kqueue` de macOS: piscina de discs de fil de treball únic amb inici diferit, mànecs de fitxers segurs per a cancel·lació entre fils, i implementacions genèriques de `FsDriver` i `FsExtDriver`.

El bucle ready no pot conduir fitxers normals directament, per la qual cosa totes les crides que poden bloquejar s'encaminen al fil de treball de la piscina de discs. Un cop el motor s'ha centralitzat, els dos backends només conserven el bucle d'esdeveniments i la taula ready, sense mantenir còpies pròpies del codi del sistema de fitxers.

## Característiques principals

- Inicialització diferida del grup de discos: `FsPool` només crea l'únic fil de treball en la primera operació de fitxer; els bucles exclusivament de xarxa no ocupen fils de disc ni memòria del bucle.
- Ganxet de drenatge: `FsPool` implementa `hio_trait::AuxDrain` (reexportat per `hio_posix::aux`), i el bucle de llestesa dreneja els elements completats abans de dormir.
- Llocs d'anell d'una línia de cau: el nucli i el fil de treball es transmeten tasques a través de dos anells single-producer/single-consumer alineats a 128 B; `FsOp`, `SubJob` i `DoneJob` es limiten a una línia de cau.
- Mànecs segurs per a cancel·lació: `BlockFile` comparteix el descriptor mitjançant `Rc<OwnedFd>`; si es descarta en el futur, les operacions en curs encara fixen el descriptor, i només l'últim propietari el tanca realment.
- Els bufers romanen al nucli propietari: els bufers desmuntats es reconstrueixen i alliberen mitjançant la guarda de restauració de [hio_slab](https://docs.rs/hio_slab) en completar o cancel·lar; les càrregues abandonades s'aturen al costat del lloc i sempre es desmunten al nucli que les va crear.
- Contracte de fitxers unificat: `FsBlockHost` abstraïa el bucle del backend i la piscina de discs; el mòdul `op` implementa de manera genèrica open/read/write/sync/alloc/advise/stat, operacions de directoris, lectura/escriptura per hash, bloquejos de rang de bytes i operacions d'enllaços.
- Semàntica d'escriptura d'appendat: l'escriptura per hash dels mànecs d'appendat utilitza `writev`; `O_APPEND` no es descarta a causa de `pwritev` en XNU, ni el paràmetre de desplaçament supera el contingut existent.
- Cohesió de diferències de plataforma: les diferències entre Linux i Darwin com `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` es mantenen a les branques `cfg` de `hio_posix`; aquest paquet només s'ocupa de l'agendament i del cicle de vida dels mànecs.

## Control de característiques

| Nom de la característica | Activa també | Capacitats afegeides                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Característiques predeterminades buides | Cap | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

En objectius no Unix no es compila cap mòdul; el crate encara es pot construir correctament, cosa que facilita la revisió per fragments de tot el workspace.

## Disposició de fitxers

- `src/lib.rs`: organització de mòduls i control de plataforma.
- `src/pool.rs`: piscina de discs amb inici diferit, dos anells SPSC, enviament, cancel·lació, recuperació i fil de treball.
- `src/file.rs`: mànec `BlockFile` amb descriptor compartit entre cancel·lacions.
- `src/op/`: operacions genèriques de `FsDriver`/`FsExtDriver` a `FsBlockHost` i a `file.rs` / `dir.rs`, així com `impl_fsblock_file!`, `fs_driver_impl!` i `fs_ext_driver_impl!` a `macros.rs`.

## Ús i interfície

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Mànec mínim de despertar: la piscina de discs l'utilitza per despertar el bucle d'esdeveniments propietari un cop completada l'operació.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // La construcció arrenca el fil de treball; les operacions de fitxers posteriors s'envien uniformement als dos anells SPSC.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Piscina de discs

`FsPool::start` inicia l'únic fil de treball; `submit` i `submit_batch` retornen un `FsFuture`, i descartar-lo cancel·la l'operació. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` i `worker_qos` exposen l'estat d'execució, i `reclaim_idle` recupera les ranures inactives.

### Mànec de fitxers

`BlockFile::from_owned_fd` envolta el descriptor; cada operació en curs amb `cloned_fd` manté un `Rc<OwnedFd>`; `detach_fd` desprèn el descriptor abans de tancar; `belongs_to` determina si el mànec pertany al driver actual.

### Operacions del driver

`FsBlockHost` abstracta el bucle de retrocés i el pool de discs; les funcions genèriques de `hio_fsblock::op` com `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir`, etc., envien la sol·licitud al pool i devolupen una implementació completa de `FsDriver`/`FsExtDriver`. `run_fd_blocking` permet que un closure entri al fil de treball en mantenir un `Rc<OwnedFd>`, i `file_target` valida primer la pertinença del mànec abans d'obtenir el descriptor.

Les operacions que retornen `()` o `bool` passen per `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` en són les versions amb descriptors): el resultat es retorna juntament amb l'element completat i ja no s'assigna cap ranura de resultats dedicada.

Les lectures i escriptures hashades descomponen directament els búfers a la taula de segments poolitzada; el format de la taula coincideix amb l'`iovec` del nucli, i els vectors que superen la capacitat de la línia ja no generen cap taula intermèdia de retalls.

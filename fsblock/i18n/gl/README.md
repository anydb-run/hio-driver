# hio_fsblock

O motor de ficheiros en bloque compartido polos backends de hio en modo listo, reutilizado por Linux `epoll` e macOS `kqueue`: un pool de discos cun único fluxo de traballo con arranche ocioso, mansos de ficheiro seguros ante cancelación entre fluxos de traballo, e a implementación xeral de `FsDriver` e `FsExtDriver`.

O bucle listo non pode conducir directamente ficheiros comúns, polo que todas as chamadas que poden bloquear se remiten ao fluxo de traballo do pool de discos. Centralizado o motor nun só lugar, os dous backends só manteñen o bucle de eventos e a táboa de listos, sen que cada un garde a súa copia de código de sistema de ficheiros.

## Características principais

- Inicio preguiceiro do conxunto de discos: `FsPool` só crea o único fío de traballo na primeira operación con ficheiros; un bucle puramente de rede non ocupa fíos de disco nin memoria do anel.
- Gancha de drenaxe: `FsPool` implementa `hio_trait::AuxDrain` (reexportado por `hio_posix::aux`), e o bucle de preparación drena os elementos completados antes de adormecer.
- Slots de aro dunha liña de caché: o núcleo e o fluxo de traballo transfírense tarefas mediante dous aros de produtor único/consumidor único aliñados a 128 B; `FsOp`, `SubJob` e `DoneJob` encádranse nunha única liña de caché.
- Mansos seguros ante cancelación: `BlockFile` comparte descritos mediante `Rc<OwnedFd>`; as operacións en voo fixan o descrito aínda que se descarte máis adiante; só o último propietario pecha de feito.
- Os búferes permanecen no seu núcleo: os búferes desmontados reconstrúense e llibéranse mediante gardás de [hio_slab](https://docs.rs/hio_slab) ao completarse ou cancelarse; as cargas abandonadas apárcanse xunto ao slot e sempre se descompoñen no núcleo que as creou.
- Contrato de ficheiros unificado: `FsBlockHost` abstraen o bucle do backend e o pool de discos; o módulo `op` implementa de xeito xérico open/read/write/sync/alloc/advise/stat, operacións de directorios, lectura/escritura dispersa, bloqueos de rango de bytes e operacións de enlaces.
- Semántica de escritura en modo anexo: as escrituras dispersas en mansos de anexo pasan por `writev`; `O_APPEND` non se descarta de forma silenciosa en XNU por `pwritev`, e o parámetro de offset non sobrescribe o contido existente.
- Coherencia das diferenzas de plataforma: as diferenzas entre Linux e Darwin como `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` mantéñense nas ramas `cfg` de `hio_posix`; este paquete só é responsable da programación e do ciclo de vida dos mansos.

## Portas de características

| Nome da característica     | Activa en cascada | Capacidade nova                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Trait baleira predeterminada | Ningún | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Os obxetivos non Unix non compilan ningún módulo; o crate aínda se constrúe correctamente, o que facilita as comprobacións por corte en todo o conxunto de traballos.

## Disposición de ficheiros

- `src/lib.rs`: organización de módulos e portas de plataforma.
- `src/pool.rs`: pool de discos con arranche ocioso, dous aros SPSC, envío, cancelación, reciclaxe e fluxo de traballo.
- `src/file.rs`: manxo `BlockFile` cun descrito compartido entre cancelacións.
- `src/op/`: operacións xenericas de `FsDriver`/`FsExtDriver` para `FsBlockHost` en `file.rs` / `dir.rs`, así como `impl_fsblock_file!`, `fs_driver_impl!` e `fs_ext_driver_impl!` en `macros.rs`.

## Uso e interface

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Manxo de despierto mínimo: despois de que o pool de discos complete unha operación, úsase para despertar o bucle de eventos correspondente.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // A construción arranca o fluxo de traballo; as seguintes operacións de ficheiros envíanse uniformemente aos dous aros SPSC.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Pool de discos

`FsPool::start` inicia o único fío de traballo; `submit` e `submit_batch` devolven `FsFuture`, e descartar o future cancela a operación. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` e `worker_qos` expoñen o estado de execución, mentres que `reclaim_idle` recupera as prazas ociosas.

### Mansos de ficheiros

`BlockFile::from_owned_fd` encapsula un descrito; `cloned_fd` fai que cada operación en voo manteña un `Rc<OwnedFd>`; `detach_fd` retira o descrito antes do peche; `belongs_to` determina se o manxo pertence ao conductor actual.

### Operacións do conductor

`FsBlockHost` abstrae o bucle do backend e o pool de discos; as funcións xenericas `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` etc. de `hio_fsblock::op` envían as peticións ao pool e devolven a implementación completa de `FsDriver`/`FsExtDriver`. `run_fd_blocking` permite que un peche entre nun fío de traballo mentres se mantén `Rc<OwnedFd>`, e `file_target` valida primeiro a propiedade do mango antes de obter o descriptor.

As operacións que devolven `()` ou `bool` pasan por `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` son as súas versións con descritor): o resultado devólvese xunto co elemento completado, sen asignar unha praza de resultados por separado.

A lectura e escritura dispersa descompón o búfer directamente na táboa de segmentos do conxunto; a disposición da táboa coincide co `iovec` do núcleo, e os vectores que exceden a capacidade do contido da liña xa non constrúen unha táboa intermedia de cortes.

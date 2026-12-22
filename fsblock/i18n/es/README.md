# hio_fsblock

Motor de archivos bloqueantes compartido por los backends de tipo ready de hio, reutilizado a través de `epoll` en Linux y `kqueue` en macOS: pool de disco de un solo hilo de trabajo con arranque perezoso, handles de archivo seguros ante cancelación entre hilos, e implementación genérica de `FsDriver` y `FsExtDriver`.

El bucle de ready no puede impulsar directamente archivos regulares, por lo que todas las llamadas potencialmente bloqueantes se delegan al hilo de trabajo del pool de disco. Una vez centralizado el motor, ambos backends solo conservan el bucle de eventos y la tabla de ready, sin duplicar el código de sistema de archivos.

## Características principales

- Inicio perezoso del grupo de discos: `FsPool` solo crea el único hilo de trabajo en la primera operación de archivo; los bucles puramente de red no consumen hilos de disco ni memoria del anillo.
- Gancho de drenado: `FsPool` implementa `hio_trait::AuxDrain` (reexportado por `hio_posix::aux`); el bucle de listos drena los elementos completados antes de dormirse.
- Ranuras de anillo de una línea de caché: el núcleo y el hilo de trabajo intercambian tareas a través de dos anillos SPSC alineados a 128 B; `FsOp`, `SubJob` y `DoneJob` se mantienen dentro de una sola línea de caché.
- Handles seguros ante cancelación: `BlockFile` comparte el descriptor mediante `Rc<OwnedFd>`; si el handle se descarta, las operaciones en curso mantienen el descriptor fijo y solo el último propietario lo cierra de verdad.
- Los buffers permanecen en su núcleo de origen: los buffers desmontados son reconstruidos y liberados por el guardián de [hio_slab](https://docs.rs/hio_slab) al completarse o cancelarse; las cargas abandonadas quedan estacionadas junto a su ranura y siempre se destruyen en el núcleo que las creó.
- Contrato de archivo unificado: `FsBlockHost` abstrahe el bucle del backend y el pool de disco; el módulo `op` implementa de forma genérica open/read/write/sync/alloc/advise/stat, operaciones de directorio, lecturas/escrituras dispersas, locks de rango de bytes y operaciones de enlaces.
- Semántica de escritura por append: la escritura dispersa de los handles de append usa `writev`; `O_APPEND` no se descarta en XNU a través de `pwritev`, ni el parámetro de desplazamiento sobreescribe contenido existente.
- Diferencias de plataforma cohesionadas: las diferencias entre Linux y Darwin en `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE`, entre otras, se mantienen en las ramas `cfg` de `hio_posix`; este paquete solo se encarga de la planificación y del ciclo de vida de los handles.

## Control por características

| Nombre de característica | Activación transitiva | Nuevas capacidades |
| ---------- | -------- | -------------------------------------------------------------- |
| Característica predeterminada vacía | Ninguno       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

En destinos no Unix no se compila ningún módulo; el crate sigue compilando correctamente, lo que facilita la verificación por rebanadas en todo el workspace.

## Estructura de archivos

- `src/lib.rs`: organización de módulos y control por plataforma.
- `src/pool.rs`: pool de disco de arranque perezoso, dos anillos SPSC, envío, cancelación, recuperación y hilo de trabajo.
- `src/file.rs`: handle `BlockFile` con descriptor compartido a prueba de cancelación.
- `src/op/`: `FsBlockHost`, operaciones genéricas de `FsDriver`/`FsExtDriver` en `file.rs` / `dir.rs`, así como `impl_fsblock_file!`, `fs_driver_impl!` y `fs_ext_driver_impl!` en `macros.rs`.

## Uso e interfaz

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Handle de despertado mínimo: el pool de disco lo usa para despertar su bucle de eventos al completar una operación.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // La construcción inicia el hilo de trabajo; las operaciones de archivo posteriores se envían uniformemente a los dos anillos SPSC.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Pool de disco

`FsPool::start` inicia el único hilo de trabajo; `submit` y `submit_batch` devuelven un `FsFuture`, y descartar el future lo cancela. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` y `worker_qos` exponen el estado de ejecución, mientras que `reclaim_idle` recupera las ranuras inactivas.

### Handles de archivo

`BlockFile::from_owned_fd` envuelve el descriptor; `cloned_fd` permite que cada operación en curso mantenga una copia de `Rc<OwnedFd>`; `detach_fd` desancla el descriptor antes de cerrarlo; `belongs_to` determina si el handle pertenece al driver actual.

### Operaciones del driver

`FsBlockHost` abstrae el bucle del backend y el pool de disco; las funciones genéricas de `hio_fsblock::op` como `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir`, entre otras, envían la solicitud al pool y devuelven la implementación completa de `FsDriver`/`FsExtDriver`. `run_fd_blocking` hace que un cierre entre en el hilo de trabajo mientras retiene `Rc<OwnedFd>`; `file_target` verifica primero la pertenencia del manejador antes de obtener el descriptor.

Las operaciones que devuelven `()` o `bool` se ejecutan a través de `run_blocking_unit_with` / `run_blocking_bool_with` (siendo `run_fd_blocking_unit` / `run_fd_blocking_bool` sus versiones con descriptores): el resultado se devuelve junto con la entrada completada, sin asignar una ranura de resultado por separado.

Las lecturas y escrituras hash descomponen directamente el búfer en la tabla de segmentos del grupo; el diseño de la tabla de segmentos es coherente con el `iovec` del kernel, y los vectores que exceden la capacidad de contenido de la fila ya no construyen una tabla intermedia de rebanadas.

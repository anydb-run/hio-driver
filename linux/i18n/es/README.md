# hio_linux

Backend de Linux para el runtime hio, que proporciona simultáneamente el bucle de eventos de tipo completación de `io_uring` y el bucle de eventos de tipo listo de `epoll`, ofreciendo al bucle de ejecución de un solo núcleo detección de topología, despertar entre hilos, slots de archivo fijos, TCP, TLS del kernel, procesamiento por lotes y agregación de segmentos UDP, sockets de dominio Unix y primitivas de archivo asíncronas.

Un artefacto de publicación selecciona automáticamente el backend según el entorno de ejecución: núcleos nuevos usan `io_uring`, mientras que núcleos antiguos o contenedores restringidos caen a `epoll`. Ambos bucles comparten el mismo conjunto de tipos públicos; `LinuxDriver` y cada handle son enumeraciones de backend en tiempo de compilación, por lo que la capa de protocolo no necesita conocer la implementación real.

Las solicitudes de completación del kernel retienen los buffers y el estado descriptivo hasta que se completan; los hilos de sistema comunes no pertenecen a ningún anillo. `hio_linux` fija la instancia del anillo, los slots en tránsito y el pool de buffers en un solo núcleo de trabajo, compartiendo entre hilos únicamente el handle de despertar `LinuxWake`; el despertar prioriza la bandera atómica compartida de estado despierto, y los núcleos de trabajo del mismo proceso pueden entregar eventos de completación directamente a través del anillo de mensajes.

## Características principales

- Adaptación automática de doble backend: `LinuxBackend` distingue entre automático, `io_uring` forzado y `epoll` forzado; el modo automático almacena la conclusión de la detección en una caché de tres estados a nivel de proceso (desconocido, disponible, no disponible). Si es desconocido, primero se consulta `io_uring_disabled` y luego se crea el anillo en la práctica: éxito marca como disponible, rechazo por capacidad marca como no disponible; si es disponible, se crea el anillo directamente, si se deshabilita en tiempo de ejecución se marca como no disponible; si no es disponible, se usa `epoll` directamente. La escasez temporal de recursos solo genera un fallo, sin modificar la caché.
- Fallo implica caída inmediata: cuando `io_uring_setup` devuelve `ENOSYS`, `EPERM`, `EACCES` o `EINVAL`, se registra como permanentemente no disponible y se conmuta a `epoll`; los sistemas con `io_uring_disabled=2` no se exploran. Errores distintos a la escasez temporal se propagan tal cual sin caché.
- Los handles reportan errores de inmediato al cruzar backends: entregar un socket o archivo del bucle `epoll` al driver `io_uring` produce `InvalidInput`, sin tocar descriptores que no pertenecen a ese bucle.
- Interfaz del kernel sin encapsulación: los elementos de la cola de envíos, los elementos de la cola de finalizaciones y las cabeceras compartidas del anillo se mapean byte a byte según la ABI del kernel, se validan mediante aserciones de tamaño y desplazamiento en tiempo de compilación y no utilizan bibliotecas de encapsulación de terceros.
- Negociación progresiva de características: la inicialización del anillo retira los indicadores que producen `EINVAL` según la compatibilidad de la versión del kernel; tanto el sondeo de códigos de operación como el registro de descriptores del anillo se habilitan en la medida de lo posible y, si no están disponibles, recurren a una ruta genérica.
- Activación híbrida entre núcleos: `LinuxWake` contiene el indicador de estado activo, `eventfd` y el descriptor del anillo de destino; no se invoca ninguna llamada al sistema si el núcleo de destino no está inactivo, los envíos entre núcleos de trabajo priorizan la entrega sin descriptores mediante `IORING_OP_MSG_RING`, y los hilos normales recurren a `eventfd`.
- Cancelación asíncrona y recuperación de recursos huérfanos: si `OpFuture` se descarta mientras está en curso, transfiere la propiedad del búfer al contexto de la ranura y encola una cancelación asíncrona; cuando el kernel finalmente regresa, se libera el búfer, el bloque prestado del anillo de búferes o el descriptor recién recibido.
- Espera de envío único: la sondea de despertado y el envío encolado entran al kernel a través del mismo `submit_and_wait(1, ...)`, por lo que la ronda de espera ya no paga una llamada al sistema extra por el envío.
- Reutilización de buffers temporales: las aperturas de ruta corta y las dispersiones/agrupaciones pequeñas comparten el `ScratchPool` del driver; los buffers de ruta y las tablas `iovec` se reutilizan entre rondas y la recuperación en reposo se amortigua según el límite de retención.
- Búsqueda de ranura única: los eventos de completación emplean una sola llamada a `get_checked_mut` para validar la generación y obtener la ranura a la vez; las completaciones ya liberadas o expiradas se descartan directamente, sin consulta duplicada de la tabla。
- Destrucción síncrona: `LinuxFile` y `LinuxSock` comparten un único `Rc<OwnedFd>` de núcleo; las operaciones en vuelo mantienen cada una un clon; `Drop` libera de forma segura ante cancelación en el hilo llamador vía el `file_drop` / `sock_drop` por defecto, sin encolar tareas.
- Recuperación en reposo condicional: `has_dirty_reclaim` solo se establece en verdadero cuando el slab tiene páginas recuperables, hay un gancho de recuperación registrado o el buffer encolado supera el límite de retención, de modo que el bucle de espera puede bloquearse indefinidamente sin girar en vacío。
- Cortes de características ortogonales: `uring`, `poll` y `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` se controlan de forma independiente en la compilación; los objetivos no Linux se compilan como librería vacía, garantizando que el espacio de trabajo de nivel superior pueda completar la verificación entre plataformas.
- Detección de hardware y entorno: la detección de topología compartida lee la `cpu_capacity` de cada CPU permitida durante un único recorrido; la instantánea proporciona directamente la clasificación final de Perf/Eff (la lista de `/sys/devices/cpu_atom/cpus` y los valores extremos de `cpu_capacity`; si no hay información de ninguno, se considera Perf). El módulo `tune` determina la cuota de CPU siguiendo la cadena ascendente de `cpu.max` del cgroup v2 del proceso actual (o, en v1, `cpu.cfs_quota_us` bajo los puntos de montaje `cpu,cpuacct`), y detecta el modo de bajo consumo a partir de los estados de la plataforma ACPI o del estado de la batería. `ProfileEnv` es ensamblado por el constructor de ejecución de `hio` y solo incluye el tamaño básico de página y la configuración preestablecida; la cuota, el modo de bajo consumo y la instantánea de topología se calculan al derivar `HardwareProfile`. `probe_eff_cpu_li` proporciona la lista de núcleos eficientes en energía dentro de la misma detección; `confine_eff_cpu` limita los workers bloqueantes a dicho conjunto; `bind_local_numa` establece `MPOL_PREFERRED` en el nodo NUMA del primer núcleo permitido, mientras que los llamadores que ya poseen la topología deben usar `bind_local_numa_node` para especificar directamente el nodo. Si el kernel no lo admite, faltan permisos o el nodo está fuera de rango, se devuelve `false` sin fallar.
- Primitivas de Linux compartidas: topología, reloj, motor de señales, escaneo de directorios por lotes, derivación de procesos, memoria compartida, vigilancia de archivos y TLS del kernel se implementan centralmente en [hio_linux_sys](https://docs.rs/hio_linux_sys); este crate solo realiza la fijación de contratos y reexportación.

## Control de características

- Características predeterminadas (`uring`, `poll`): se puede elegir entre dos backends.
- `uring` (activa además `hio_uring`): bucle de completado de `io_uring` y constantes de códigos de operación del bucle raw de `hio_uring`.
- `poll` (activa además `hio_epoll`): bucle de elementos listos de `epoll`.
- `net` (activa además `hio_posix/net` y los dos backends `net`): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` y `LinuxManagedBufRaw` compartidos por ambos backends; tabla de ranuras de archivos fijas de `io_uring`.
- `tcp` (activa además `net`, `hio_posix/tcp` y los dos backends `tcp`): `TcpDriver`; gestión en el bucle de búferes de `io_uring` para la recepción de paquetes (incluida la reanudación por `ENOBUFS`) y `SEND_ZC`; `epoll` gestiona la transmisión y recepción al estar listo.
- `ktls` (activa además `hio_linux_sys/ktls`): instalación de claves mediante `SOL_TLS` / `TCP_ULP`; si también se activa `tcp`, `LinuxSock` implementa `AsKtlsFd`. Tras activar esta característica, `ktls_supported` informa del resultado de la detección, e `install_ktls` instala las claves de transmisión y recepción a través de `install_ktls_stream`.
- `udp` (activa además `net`, `hio_posix/udp` y los dos backends `udp`): `UdpDriver`, transmisión y recepción por lotes, `set_ttl` / `dont_frag_ok` y ruta rápida no bloqueante para ráfagas; `io_uring` incluye además la agregación y segmentación GSO/GRO.
- `uds` (activa además `net`, `hio_posix/uds` y los dos backends `uds`): implementación de `UdsDriver` y establecimiento asíncrono de conexiones, transmisión y recepción para rutas `AF_UNIX` y sockets abstractos.
- `fs` (activa además `hio_posix/fs`, `hio_linux_sys/fs` y los dos backends `fs`): `LinuxFile`, lectura y escritura puntual mediante `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, preasignación y gestión de directorios.
- `signal` (activa además `hio_posix/signal`, `hio_linux_sys/signal` y los dos backends `signal`): `SignalDriver` y `LinuxSignal`; ambos backends comparten el manejador `sigaction` y las ranuras de descriptores de despertar.
- `shm` (activa además `hio_linux_sys/shm` y los dos backends `shm`): `ShmDriver` y `LinuxShm`.
- `proc` (activa además `hio_linux_sys/proc` y los dos backends `proc`): `ProcSpawnDriver`, `proc_spawn` y `proc_kill`.
- `tty` (activa además `hio_posix/tty` y los dos backends `tty`): `TtyDriver` y `PosixRawGuard`.
- `watch` (activa además `hio_linux_sys/watch` y los dos backends `watch`): `WatchDriver`, monitorización de directorios, espera de finalización de procesos, espera de descriptores raw y `LinuxMountWatch` / `LinuxMountWatchHandle`.

Se requiere al menos `uring` o `poll`, de lo contrario la compilación para objetivos Linux fallará. Si `fs` y `tcp` están activados simultáneamente, `LinuxDriver` implementa adicionalmente `SendFileDriver`: `io_uring` usa `splice` sobre un pool de tuberías, `epoll` usa `sendfile`.

## Estructura de archivos

Este crate solo conserva la selección de backend y la capa de handles portátiles; las implementaciones de ambos bucles de eventos residen en sus respectivos crates de backend.

- `src/lib.rs`: organización de módulos, control de características y exportaciones públicas desde la raíz del crate.
- `src/tune.rs`: tipos de núcleo P/E y lista de núcleos de alta eficiencia, cuota de CPU de cgroup, estado de bajo consumo y detección de enlazado NUMA local.
- `src/select/mod.rs`: selección de `LinuxBackend`, detección única y reenvío contractual de `LinuxDriver` / `LinuxWake` / `LinuxPlatform` y de los distintos enumerados de handles; macros declarativas como `forward!`, `forward_pair!` y `forward_async_triple!` generan implementaciones de reenvío según la variante.
- `src/select/cache.rs`: caché de tres estados a nivel de proceso sobre la disponibilidad de `io_uring` (desconocida, disponible, no disponible); todos los núcleos de trabajo comparten el resultado de la misma detección.
- `src/select/fut.rs`: entrega directa de futures según el backend, sin envolverlos en una capa de coroutine, lo que elimina una ronda adicional de sondeo y una máquina de estados redundante.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` compartidos por ambos backends, así como la instalación de teclas `AsKtlsFd` de `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: reenvían los contratos de cada driver al backend actual, ya sea `io_uring` o `epoll`.
- La topología, el reloj, el motor de señales, el escaneo por lotes de directorios, la derivación de procesos, la memoria compartida, la supervisión de archivos y el TLS del kernel se implementan en hio_linux_sys; la raíz del crate solo reexporta `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` y la interfaz kTLS.
- La implementación de completación de `io_uring` (ABI del kernel, anillo, cancelación, despertar, sockets, anillo de buffers y primitivas de archivo) reside en [hio_uring](https://docs.rs/hio_uring).
- La implementación de listo de `epoll` reside en [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demostración de activación entre hilos, operaciones nulas asíncronas y devolución de búferes tras tiempos de espera.

## Uso e interfaces

El siguiente ejemplo completo y ejecutable corresponde a `examples/wake_cancel.rs`:

```rust
//! Despertar mixto, operación nula asíncrona y devolución de buffer con caducidad sobre un único bucle de eventos de Linux.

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

  /// Bucle de io_uring.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Demostración de ejecución.
  pub fn run() -> io::Result<()> {
    // La operación nula cruda y los slots de caducidad solo existen en el backend de completación.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Los hilos de sistema comunes no poseen un anillo, por lo que solo pueden incrementar el contador de eventos.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // La operación nula asíncrona se completa a través del mismo bucle.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // La caducidad mantiene el buffer vivo y lo devuelve tal cual al vencer.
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

### Selección de backend

- `LinuxBackend::Auto` realiza una detección automática por defecto: primero la variable de entorno `HIO_LINUX_BACKEND`, luego la lectura de `/proc/sys/kernel/io_uring_disabled`, y finalmente una verificación con `io_uring_setup` real; el anillo creado con éxito se usa directamente sin crear un anillo de detección adicional.
- `HIO_LINUX_BACKEND` acepta `auto`, `uring`, `io_uring`, `epoll` y `poll`; cualquier otro valor devuelve `InvalidInput`.
- `LinuxDriver::with_backend` puede forzar explícitamente un backend; solicitar un backend que no se compiló devuelve `Unsupported`.
- `LinuxDriver::backend` devuelve `IoUring` o `Epoll` según el que se use realmente.
- `LinuxPlatform::new_driver` es equivalente a `LinuxDriver::new` y usa el modo automático.

### Controlador básico y activación entre núcleos

- `LinuxPlatform` implementa `Platform` y, mediante `new_driver`, crea un `Rc<LinuxDriver>` vinculado al hilo actual y un `LinuxWake` que puede transferirse entre hilos.
- `LinuxDriver` implementa `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) y proporciona `cfg`, `live_slot_cnt`, `as_uring` y `as_epoll`. Los métodos de completación y los de observación del anillo (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) pertenecen al bucle concreto y se invocan tras obtener `UringDriver` mediante `as_uring()`.
- `LinuxWake` implementa `RemoteWake`; `wake` está disponible para hilos comunes, y `wake_from_core` prioriza la entrega directa por el anillo de mensajes cuando el hilo llamador posee el driver y ambos extremos son `io_uring`, de lo contrario cae a `eventfd`.

### Detección de topología y reloj

- `LinuxTopo` implementa `Topology`, lee las CPU del sistema, los nodos NUMA, los grupos de hyperthreading y las restricciones de cpuset/cgroup, y proporciona vinculación de afinidad con núcleos.
- `LinuxClock` implementa `Clock`; `mono_now_ns` devuelve una marca de tiempo monótona en nanosegundos.
- `platform::IS_NATIVE` indica si la compilación actual tiene como destino la plataforma Linux.

### Sockets genéricos y tabla de archivos fijos

Requiere activar la característica `net`.

- `UnboundSock` encapsula el descriptor de socket subyacente que aún no está vinculado a un bucle de eventos concreto (implementa `AsRawFd` y `AsFd`; `domain` / `sock_type` muestran la familia de protocolo y el tipo), y puede migrarse al núcleo destino mediante `sock_adopt`.
- `LinuxSock` se compone de variantes de `io_uring` o `epoll`, y proporciona `raw_fd`, `domain`, `sock_type` y `detach_fd`; la variante de `io_uring` además tiene el índice de slot de archivo fijo `fixed_idx`, que al destruirse la propiedad desregistra automáticamente el slot y cierra el descriptor.
- `LinuxBufPool`, `LinuxManagedBuf` y `LinuxManagedBufRaw` proporcionan búferes de recepción gestionados por arenas de páginas, permiten observar `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` y `mapped_byte_cnt`, y admiten alquilar una unidad directamente mediante `alloc` (devolviendo un `IoResult`); al activar también `tcp`, la variante de `io_uring` incluye además `pbuf_active`, `pbuf_inc` y `enobuf_cnt`; los tres observadores devuelven `None` en el pool de `epoll` (los backends de listos no disponen de anillo de búferes proporcionado), mientras que el pool de completación siempre devuelve un valor concreto; la variante de `epoll` alquila unidades según sea necesario, a partir de las indicaciones de bytes del kernel.
- Ambos backends de `LinuxDriver` implementan `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` por defecto); la observación de la tabla de archivos fijos (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) devuelve cero bajo `epoll`.

### Transporte TCP y cifrado en el kernel

- Tras activar la característica `tcp`, `LinuxDriver` implementa `TcpDriver`, que abarca `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (admite el establecimiento de conexiones con TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` y `tcp_shutdown`.
- Al activar simultáneamente `tcp` y `ktls`, se exportan `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, las constantes `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` y las estructuras de la serie `TlsCryptoInfo`. La implementación `AsKtlsFd` de `LinuxSock` informa mediante `ktls_supported` del resultado en caché de `probe_kernel_tls`, y `install_ktls` inyecta las claves de envío y recepción tras rechazar, mediante `install_ktls_stream`, cualquier descriptor que no sea de flujo.

### Procesamiento por lotes de UDP y agregación de segmentos

Requiere activar la característica `udp`.

- `LinuxDriver` implementa `UdpDriver`, e incluye la configuración síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), el envío y la recepción asíncronos de paquetes individuales y por lotes (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), así como las vías rápidas no bloqueantes (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- El límite por lote viene determinado por su capacidad; el límite de carga útil de un paquete GSO converge, según la familia de protocolos, a 65507 bytes en IPv4 o 65487 bytes en IPv6 nativo (si el sondeo de `gso_max_seg` falla o se degrada, se devuelve 1); si el kernel no admite `UDP_SEGMENT` o se produce un error por exceder el límite, se divide automáticamente o se cambia a la vía `sendmmsg` para el envío.

### Sockets de dominio Unix

Requiere activar la característica `uds`.

- `LinuxDriver` implementa `UdsDriver` y proporciona `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` y `uds_shutdown`, con compatibilidad para sockets con ruta y sockets del espacio de nombres abstracto.

### Operaciones de archivos y envío de copia cero

- Al activar la característica `fs` se exporta `LinuxFile` (`raw_fd` e `AsRawFd`), y `LinuxDriver` implementa `FsDriver`: `Cap::direct_io` es verdadero, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (bajo `io_uring`, `SyncMode::Data` y `SyncMode::Barrier` usan `IORING_FSYNC_DATASYNC`; bajo `epoll`, los equivalentes a `fdatasync`; `SyncMode::Full` usa `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` por defecto, así como `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` y `fs_read_dir`.
- Si `fs` y `tcp` están activados simultáneamente, `LinuxDriver` implementa `SendFileDriver::send_file_raw`: `io_uring` cachea tuberías en pares dentro del núcleo y transfiere de forma asíncrona intervalos de archivo a sockets de flujo mediante `splice`; `epoll` usa en su lugar `sendfile(2)` para completar el mismo envío sin copias.
- `io_uring` soporta buffers fijos: `register_buf_li` registra `IORING_REGISTER_BUFFERS` con una lista de `IoSliceRaw`; `file_read_fixed_at` y `file_write_fixed_at` usan `READ_FIXED` / `WRITE_FIXED` por índice de slot, ahorrando el sobrecoste de fijación de páginas en cada transferencia; `unregister_buf_li` desregistra, y al destruir el driver también se desregistra automáticamente antes de cerrar el anillo.
- `register_buf_li` es un método `unsafe`: durante el registro, la dirección y longitud del buffer deben mantenerse válidas; no pueden liberarse ni reasignarse. El backend `epoll` no tiene tabla de buffers fijos; el registro devuelve `Unsupported` y la desregización es una operación nula.

### Compilación cruzada para plataformas que no son Linux

En objetivos no Linux no se exportan drivers, tipos de red ni tipos de archivo; el cuerpo del crate es vacío, lo que garantiza que el espacio de trabajo de nivel superior pueda completar la compilación y verificación entre plataformas en entornos como macOS, Windows, etc.

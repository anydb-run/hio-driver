# hio_epoll

Backend de listez por eventos para Linux en el runtime de hio. Soporta el bucle de eventos monocore sobre un único descriptor de `epoll` y ofrece activación entre hilos, topología y reloj, gestión de listez de sockets, TCP, UDP, sockets de dominio Unix, operaciones de archivo, escucha de señales y envío con `sendfile`.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) puede usarse directamente, o bien, en modo automático, recurrir a este crate cuando el kernel no admita `io_uring` (por ejemplo, en versiones anteriores a la 5.1) o cuando los permisos del contenedor sean limitados. Ambos comparten el mismo conjunto de tipos públicos y el contrato de controlador de [hio_trait](https://docs.rs/hio_trait); los protocolos de nivel superior no necesitan conocer el backend real.

`epoll` no puede gestionar archivos regulares; las invocaciones que implican disco se delegan en un hilo compartido del pool de disco que se arranca bajo demanda, y los eventos de finalización regresan al bucle de eventos mediante la activación.

## Características principales

- Bucle de eventos de descriptor único: `epoll_create1` crea el bucle; `epoll_pwait2` recoge eventos listos con un tiempo de espera en nanosegundos (en kernels antiguos se degrada a `epoll_wait` con el valor en milisegundos redondeado hacia arriba). Cada ronda procesa como máximo 128 eventos y, tras la recolección en estado ocioso, se conservan 32 ranuras.
- Disparo por flanco: al adoptar un socket se registra una única vez el interés de lectura `EPOLLIN | EPOLLET | EPOLLRDHUP`; el flanco de solo notifica verdaderos cambios de estado. `EPOLLET` rige por entrada de registro, no por bit de evento; por tanto, el interés de escritura `EPOLLOUT` también es de disparo por flanco: se incorpora a la misma entrada de registro y permanece activo cuando el emisor se detiene por primera vez. A partir de entonces, cada escritura que encuentre `EAGAIN` provoca que el kernel notifique un nuevo flanco de escritura, y el bloqueo de escritura en estado estable ya no genera `EPOLL_CTL_MOD`. Por cada socket se registra el patrón de interés ya inscrito en el kernel y solo se modifica el registro al configurarlo por primera vez; si la modificación falla, se limpia el bit de listo en caché y el error se transmite a la siguiente espera, sin considerarlo nunca listo.
- Puerta de listez de lectura en caché: si una lectura es menor que la capacidad del búfer, se demuestra que el socket está vaciado y se limpian de inmediato `RD_READY` / `RD_ASSUMED`; la siguiente recepción queda detenida en `epoll_pwait2`. Si la lectura llena toda la ventana, se conservan los bits en caché: el kernel en modo flanco no volverá a notificar el mismo estado de «lecturable» y el bit en caché permite que la siguiente recepción entre directamente al kernel sin estancarse de forma permanente. Un resultado de cero bytes (medio cierre por el extremo remoto) también conserva el bit en caché, y las lecturas posteriores siguen devolviendo 0 directamente. La documentación del módulo establece la invariante de «vaciar hasta `EAGAIN` o conservar ventana llena».
- Caché de listos y validación por generaciones: el envoltorio del manejador comparte el `Sock` del motor [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) y posee directamente un `Rc<SockReady>`; en la ruta crítica se leen los bits de la caché, sin tomar prestado el controlador ni consultar tablas. `SockReadyTable` valida la generación de `ReadyKey` de cada ranura, de modo que los eventos tardíos del kernel no coincidan con ranuras ya liberadas o reutilizadas.
- Aislamiento de medio cierre y errores obsoletos: `EPOLLRDHUP` se registra como `RD_EOF`, indica únicamente que el extremo remoto cerró el lado de escritura y no despierta la espera de escritura. Ante `WouldBlock` se limpian los bits en caché y el `RD_ERR` obsoleto; cualquier error que persista será notificado por la siguiente `EPOLLERR`.
- Envío sin señal: todas las rutas de `send` incluyen `MSG_NOSIGNAL`; si el extremo remoto hace reset se devuelve como error y no se emite `SIGPIPE`.
- Busy-polling de sockets: cuando `DriverCfg.net_busy_poll_us` no es cero, los sockets adoptados (incluidos `sock_from_std_tcp` / `sock_from_std_udp`) configuran `SO_BUSY_POLL` de una sola vez y fijan `SO_INCOMING_CPU` según el core en el que está el hilo invocante, de modo que la pila de red mantenga el IRQ de recepción de ese socket en el mismo core. Si el kernel no soporta o rechaza alguna de las opciones, se conserva la ruta de interrupción por defecto y la adopción sigue siendo exitosa.
- Activación entre hilos: `EpollWake` está formado por un `eventfd` y una bandera compartida `AwakeFlag`. Mientras el bucle objetivo está en ejecución solo se marca la bandera; el contador solo se escribe cuando el bucle está a punto de entrar en espera. Tras el cierre del bucle, la activación es una operación vacía.
- Ronda limpia con cero préstamos: el estado de despliegue de señales se cachea en `EpollDriver`; si no hay escuchas, la ronda entera omite el préstamo del estado de señales. Las cuatro colas de liberación diferida por hilo se evalúan primero para vacío; en una ronda vacía no se realiza degradación a referencia débil ni se toma préstamo de la cola.
- Reutilización de tabla de ranuras por generación: las ranuras de escuchas de directorio / proceso / descriptor crudo y de escuchas de montaje las mantiene `GenSlab` de [hio_slab](https://docs.rs/hio_slab), con localización O(1) por índice y generación; los eventos tardíos del kernel no impactan ranuras ya liberadas o reutilizadas.
- Registro persistente compartido para la escucha: la escucha de directorios propia del controlador comparte un único descriptor `inotify`; se registra una sola vez en el primer uso y, a partir de entonces, solo se reconfigura el interés puntual. Al finalizar la espera no se añaden ni se eliminan registros en el kernel. Cada `LinuxDirWatch` externo registra su propio descriptor en una ranura independiente en cada espera; al cerrarse, se libera junto con el descriptor, y cada vía concurrente dispone de su propio waker. La cola de liberación diferida porta la propiedad del descriptor, de modo que una cancelación tardía no elimine por error un nuevo registro que reutilice el mismo número.
- Reutilización de la base compartida: [hio_posix](https://docs.rs/hio_posix) proporciona el pool de hilos de archivo y utilidades de socket; [hio_linux_sys](https://docs.rs/hio_linux_sys) proporciona topología, reloj, motor de señales, escaneo de directorios por lotes, derivación de procesos, memoria compartida, escucha de archivos y sondeo de descriptors crudos. Ambos backends de Linux comparten la misma implementación.
- Copia cero en el kernel: cuando se activan simultáneamente `fs` y `tcp`, se implementa `SendFileHost`, que envía un intervalo de archivo a un socket de flujo mediante `libc::sendfile`. El límite máximo por llamada lo establece el `TRANSFER_MAX` de este gancho (1 MiB). Antes de cada llamada se comprueba el bit de escribible en caché y solo se detiene si no está listo; cuando el búfer de envío se llena, la transmisión se reanuda en el siguiente ciclo de escritura lista.
- Destrucción síncrona: el `Drop` de `EpollSock` desregistra intereses de forma segura ante cancelación en el hilo llamante, devuelve la ranura, cierra el descriptor y despierta las tareas detenidas. `EpollFile` comparte el descriptor mediante `Rc<OwnedFd>`; cada operación en curso mantiene un clon y el último portador lo cierra. La capa superior descarta los manejadores directamente a través de `sock_drop` / `file_drop` por defecto; la liberación no despacha tareas.
- Slice de características ortogonales: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` están individualmente compuertadas, importando los primitivos correspondientes bajo demanda; los objetivos no Linux siguen siendo compilables.

## Control por feature flags

- Características vacías por defecto: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (activa además `hio_posix/net`, `hio_reactor/net` y `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, estado de listo de sockets y `NetDriver` / `NetStdDriver`
- `tcp` (activa además `net`, `hio_posix/tcp` y `hio_reactor/tcp`): implementación de `TcpDriver`, envío y recepción por vectores, y recepción gestionada mediante alquiler de bloques por clases de tamaño adaptativo
- `udp` (activa además `net`, `hio_posix/udp` y `hio_reactor/udp`): implementación de `UdpDriver`, envío y recepción por lotes, y envío y recepción con ECN, además de envío segmentado
- `uds` (activa además `net`, `hio_posix/uds` y `hio_reactor/uds`): implementación de `UdsDriver`, sockets de ruta y de espacio de nombres abstracto
- `fs` (activa además `hio_posix/fs`, `hio_linux_sys/fs` y `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, motor compartido de [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)
- `ktls` (activa además `hio_linux_sys/ktls`): cuando `tcp` está también activado, `EpollSock` implementa `AsKtlsFd`; `ktls_supported` informa del resultado de la detección, e `install_ktls` instala las claves de envío y recepción a través de `install_ktls_stream`
- `signal` (activa además `hio_posix/signal` y `hio_linux_sys/signal`): `SignalDriver`, cuyos manejadores de señales son `LinuxSignal` de hio_linux_sys
- `shm` (activa además `hio_linux_sys/shm`): `ShmDriver` y `EpollShm`
- `proc` (activa además `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` y `proc_kill`
- `tty` (activa además `hio_posix/tty`): `TtyDriver` y `EpollRawGuard`
- `watch` (activa además `hio_linux_sys/watch`): `WatchDriver`, escucha de directorios, espera de finalización de procesos, espera de descriptores brutos y `EpollMountWatch` para la escucha de la tabla de montajes

Cuando se activan simultáneamente `fs` y `tcp`, `EpollDriver` implementa además `SendFileHost` y `SendFileDriver`.

## Distribución de archivos

- `src/lib.rs`: organización de módulos, control por feature flags y exportaciones públicas en la raíz del crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, bucle de eventos `epoll`, estado de preparación compartido `ReactorInner`, drenado auxiliar y cola diferida `hio_slab::DeferQueue` (cambios de interés de escritura, liberación de sockets/escuchadores).
- `src/wake.rs`: `EpollWake` compuesto por `eventfd` y `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, implementación de `ReactorHost`, reenvío de `NetDriver` / `NetStdDriver` al motor compartido y control por caché de listez de lectura (`note_stream_read`).
- `src/tcp.rs`: reenvío de `TcpDriver` y envío difuso con `MSG_NOSIGNAL` en `StreamVecHost`.
- `src/udp.rs`: reenvío de `UdpDriver` y degradación paquete a paquete en `UdpBatchHost`.
- `src/uds.rs`: reenvío de `UdsDriver`; la codificación de rutas y del espacio de nombres abstracto la realiza el motor compartido.
- `src/fs.rs`: manejador opaco `EpollFile`, enlace con `FsBlockHost` y reenvío de `FsDriver`; las operaciones genéricas las proporciona `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, lectura/escritura dispersa/agrupada, bloqueo por intervalos, enlaces y marcas de tiempo.
- `src/fs_bulk.rs`: delega en el pool de disco el escaneo de directorios por lotes y la consulta de información de volumen de hio_linux_sys.
- `src/signal.rs`: `SignalDriver`, conectado al registro de señales a nivel de proceso de hio_linux_sys.
- `src/watch.rs`: `WatchDriver` y tabla de ranuras de tokens basada en `GenSlab`; esperas de directorio, terminación de procesos y descriptors crudos.
- `src/mount.rs`: la tabla de escucha de montajes `EpollMountWatch` y la tabla de ranuras de montaje basada en `GenSlab`; cada espera multiplexada en la misma escucha registra una instancia de `hio_slab::wait::WaitSet`, y al cancelar solo se elimina la propia; al llegar un evento, se despiertan todas las esperas activas.
- `src/proc.rs`: `ProcSpawnDriver`, enlazado a la implementación de derivación de procesos de hio_linux_sys.
- `src/shm.rs`: `ShmDriver` y `EpollShm`.
- `src/splice.rs`: implementación de `SendFileHost`, con límite máximo de 1 MiB por llamada y un único `libc::sendfile`; `SendFileDriver` reenvía a la función esqueleto compartida `send_file_range`, mientras que los reintentos y el retroceso se gestionan en hio_reactor.
- `src/net_ext.rs`: ajuste de sockets y exportación de manejadores nativos en `NetExtDriver`.
- `src/uds_pass.rs`: paso de múltiples descriptors; `MAX_PASS_FD` y las utilidades de envío/recepción provienen del motor compartido.
- `src/tty.rs`: modo crudo de terminal y lectura/escritura de dimensiones.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` y `epoll.rs` cubren el control de preparación, las tablas de ranuras y las colas diferidas; las pruebas de integración están en el directorio raíz de `tests/`.
- La topología y el reloj los proporciona hio_linux_sys; este crate no los exporta duplicados.

## Uso e interfaz

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Desde otros hilos se puede clonar EpollWake y luego llamar a wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Driver base y activación entre hilos

- `EpollPlatform` implementa `Platform`: `probe_topo` devuelve `LinuxTopo` de hio_linux_sys; `new_driver` crea un `Rc<EpollDriver>` vinculado al hilo actual y un `EpollWake` clonable entre hilos. `EpollDriver::new` es privado; la construcción siempre pasa por esta entrada.
- `EpollDriver` implementa `IoDriver`: `flush_submit` (el modelo de listez no tiene cola de envío; devuelve el número de entregas de señales almacenadas en esta ronda), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (devuelve el descriptor de `epoll`) y `local_wake`.
- `EpollDriver::cfg()` devuelve el `DriverCfg` efectivo: antes de la construcción se validan los parámetros; `SqPoll`, `IoPoll` y `napi` se normalizan a espera por interrupción, mientras que el presupuesto de sondeo ocupado de los sockets y `setup_tier` se conservan tal cual; `register_aux_drain` registra un gancho auxiliar de vaciado mediante referencias débiles; tras activar `fs`, `fs_pool_started` y `fs_pool` informan e inician, respectivamente, el grupo de discos de este bucle.
- `EpollWake` implementa `RemoteWake`; `wake` puede llamarse desde cualquier hilo. El manejador lo genera `new_driver` y sus clones comparten el mismo `eventfd`; tras el cierre del bucle, la llamada se convierte en una operación vacía.
- `hio_posix::aux::AuxDrain::drain` devuelve el número de entradas procesadas en esta ronda. `submit_wait` drena las fuentes registradas una vez antes de dormir y otra al regresar; las entradas inyectadas por el hilo central no necesitan esperar al temporizador.

### Topología y reloj

- `LinuxTopo` de hio_linux_sys implementa `Topology`: lee los CPUs lógicos disponibles y ofrece `pin_current` y `pin_verify` para fijar el hilo a un core.
- `LinuxClock` de hio_linux_sys implementa `Clock`: `now_ns` lee el reloj monótono; `mono_now_ns` devuelve la marca de tiempo en nanosegundos del mismo reloj.
- `platform::IS_NATIVE` indica si la compilación actual está dirigida a una plataforma Linux.

### Sockets y búferes

Requiere la feature `net`.

- `UnboundSock` encapsula un descriptor que aún no pertenece a ningún bucle; implementa `AsRawFd` y `AsFd`, permite consultar `domain` y `sock_type` para ver la familia de protocolos y el tipo, y puede migrar por valor al core destino.
- `EpollSock` es un socket ya adoptado por el bucle; ofrece `raw_fd`, `domain`, `sock_type` y `AsRawFd`. Este tipo no es `Send`; tras el cierre `raw_fd` devuelve `-1`.
- `EpollBufPool` y `EpollManagedBuf` son alias de `ManagedBufPool` y `ManagedBuf` de [hio_buf](https://docs.rs/hio_buf) respectivamente, y comparten la misma implementación con los demás backends.
- `EpollDriver` implementa `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` y `sock_drop` por defecto; además implementa `NetStdDriver`, que ofrece `sock_from_std_tcp` y `sock_from_std_udp`.
- Los descriptors nuevos se configuran siempre en modo no bloqueante con `FD_CLOEXEC` y se aplican según `SockCfg` opciones como reutilización de dirección, búferes de envío/recepción e `IPV6_V6ONLY`.

### TCP y envío de archivos

Requiere la feature `tcp`.

- `EpollDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` y `tcp_shutdown`.
- `tcp_connect_with` completa primero la conexión estándar y luego envía el primer paquete; la conexión asíncrona usa la listez de escritura como señal y distingue éxito de rechazo mediante `SO_ERROR`.
- `tcp_recv_managed` solo acepta la listez de lectura entregada por el kernel y reserva bloques del pool según una clase de tamaño adaptativo de 3 bits por socket (K1/K2/K4/K16/K64, inicial K4): si la lectura llena la capacidad del bloque, sube un nivel; tras lecturas cortas consecutivas, baja un nivel; `EAGAIN` mantiene el nivel actual. La ruta caliente ya no llama a `FIONREAD` ni necesita `MSG_PEEK` para verificar flancos obsoletos; `FIONREAD` queda únicamente como consulta de capacidad pública vía `NetExtDriver::sock_fionread`.
- La recepción vectorial usa `readv` y el envío vectorial usa `sendmsg` con `MSG_NOSIGNAL`; hasta 16 `iovec` se colocan en la pila y, si se excede, se mueven al heap sujetos a `UIO_MAXIOV`. `tcp_send_zc` no tiene ruta de cero copias en `epoll`, se comporta igual que `tcp_send`.
- Cuando se activan simultáneamente `fs` y `tcp`, `SendFileDriver::send_file_raw` delega el rango de archivo al esqueleto compartido `send_file_range`; la validación, la evitación de bits de escritura no habilitados y la clasificación de errores se realizan en hio_reactor, y este crate solo ejecuta un único `sendfile`. Si la longitud es cero, se devuelve `Ok(0)` antes del recorte, y `sendfile` lo interpreta como una escritura hasta el final del archivo; la longitud se trunca al rango representable por `i64`, y el desbordamiento del desplazamiento solo genera un error cuando la longitud es mayor que cero.
- Tras activar `ktls`, la implementación `AsKtlsFd` de `EpollSock` utiliza `ktls_supported` para informar el resultado en caché de `probe_kernel_tls`; `install_ktls`, tras que `install_ktls_stream` rechace los manejadores no de flujo, instala las claves de envío y recepción; el bit de capacidad `ktls` de `EpollDriver` equivale a `all(tcp, ktls)` y, si no está activado, su valor es falso.

### Transporte UDP

Requiere la feature `udp`.

- `EpollDriver` implementa `UdpDriver`: configuración síncrona `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; E/S asíncrona `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; ruta rápida no bloqueante `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- El límite máximo por lote está determinado por la capacidad del lote. Para el envío y la recepción por lotes, se intenta primero completar el lote completo con una única llamada a `recvmmsg` o `sendmmsg`; si el kernel no lo implementa, se recurre a `recvmsg` y `sendmsg` paquete por paquete.
- `set_gro` establece `UDP_GRO`; `gso_max_seg` realiza una única llamada de prueba para detectar la compatibilidad con `UDP_SEGMENT` y devuelve el límite máximo de carga útil según la familia de direcciones (65507 para IPv4 y 65487 para IPv6); si la detección o el restablecimiento fallan, devuelve 1. `udp_send_gso` agrupa los segmentos en una única llamada a `sendmsg` con `UDP_SEGMENT`, y el número de segmentos está limitado por la capacidad de segmentación.
- En sockets conectados, la dirección destino se valida contra la contra-parte cacheada durante la adopción y `udp_connect`; el envío por lotes no llama a `getpeername` por lote. Si la dirección destino no coincide, se rechaza con `EISCONN`.

### Sockets de dominio Unix

Requiere la feature `uds`.

- `EpollDriver` implementa `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` y `uds_shutdown`; admite rutas del sistema de archivos y nombres abstractos cuyo primer byte es NUL.
- `uds_bind` ante `EADDRINUSE` inspecciona primero la ruta; solo se elimina y reintenta si sigue siendo un archivo de socket obsoleto que rechaza la conexión; los escuchantes activos y los archivos normales se dejan intactos.

### Operaciones de archivo

Requiere la feature `fs`.

- `EpollFile` ofrece `raw_fd`, `AsRawFd` y `Debug`. Tras el cierre, `raw_fd` devuelve `-1`.
- `EpollDriver` implementa `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` por defecto, así como `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` admite `O_DIRECT` y la pista de desactivar caché; la lectura/escritura posicionada usa `pread` y `pwrite` sin mover el cursor de archivo compartido; en `file_sync`, `SyncMode::Data` y `Barrier` pasan por `fdatasync`, y `Full` por `fsync`.
- `EpollDriver` implementa `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` y `fs_set_time`.

### Señales

Requiere la feature `signal`.

- `EpollDriver` implementa `SignalDriver`; `Cap::signal` es `POSIX_SUPPORTED` y ofrece `signal_open`, `signal_next` y `signal_close`. El manejador de señales es `hio_linux_sys::signal::LinuxSignal`, que comparte el mismo registro de señales y el procesador a nivel de proceso con el backend de `io_uring`.
- El estado de despliegue se cachea en el driver; `signal_open` lo marca como verdadero y `signal_close` al cerrar el bucle lo actualiza según el estado real. En rondas sin escuchas no se toma préstamo del estado de señales.

### Compilación multiplataforma

En objetivos no Linux el cuerpo del crate está vacío: no existen los tipos de driver, red, archivo ni señales. Así, el workspace de nivel superior puede completar compilaciones y chequeos multiplataforma en entornos como macOS o Windows.

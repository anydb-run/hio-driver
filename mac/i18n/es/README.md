# hio_mac

Backend de hio para macOS, implementado directamente sobre la interfaz `kevent64` de `kqueue`, que proporciona al bucle de ejecución de un solo núcleo gestión de topología y calidad de servicio, despertados interhilos, caché de listos de sockets, TCP, UDP, sockets de dominio Unix y un pool de archivos con inicio bajo demanda.

macOS no tiene `eventfd` ni permite enviar solicitudes asíncronas a sockets. `hio_mac` lleva el bucle a través de un descriptor de `kqueue`; presentación, cosecha y despertado convergen en una misma ruta; los archivos regulares no pueden ser gestionados por `kqueue` y se delegan a los hilos del pool de archivos con inicio bajo demanda.

## Características principales

- Bucle de eventos de descriptor único: el envío, la cosecha y el despertar comparten un único `kqueue`; los cambios se envían al kernel en lotes de 128 y se lee el acuse `EV_ERROR`, y el tamaño máximo de lote de eventos es también 128.
- Listo por flanco: en la primera adopción se estacan temporalmente `EVFILT_READ` y `EVFILT_WRITE` (`EV_CLEAR`), se registran por lotes en la siguiente presentación de `submit_wait`; en estado estacionario la recepción y transmisión no presentan más cambios. El envoltorio del descriptor comparte el `hio_reactor::Sock` del motor común, conectado directamente a la caché de un solo núcleo `Rc<SockReady>`; la ruta caliente es sin bloqueo. Tras el éxito de la presentación se escribe `set_registered(true)` directamente según el prefijo consumido, sin decodificar `udata` ni buscar en tablas; el sobrecosto de marcado del filtro de pares es independiente de la longitud del cambio. El prefijo consumido avanza mediante el cursor `change_head`, sin reubicar la cola. Si el prefijo se trunca en medio de un par, dicho par se mantiene pendiente y solo se resta el número consumido; la liberación de un socket solo tumba sus cambios y elimina la entrada pendiente correspondiente; la cola se comprime de una sola vez en la siguiente presentación, sin reordenar los demás índices por cada socket.
- Liberación diferida particionada: cuando el bucle que tiene un descriptor en préstamo se cierra, los elementos a liberar se encolan agrupados por el bucle propietario; cada turno solo retira el grupo del bucle propio, los elementos pendientes de otros bucles no participan en el barrido, y los grupos de bucles ya desaparecidos se liberan de forma unificada por el hilo actual antes de que el kernel complete.
- Adaptación de la página base y el alineamiento: el búfer por lotes de `getattrlistbulk` se redondea hacia arriba según `hio_buf::page_byte()`; el intervalo de `F_PREALLOCATE` se redondea hacia afuera según `hio_buf::io_align()` (con una página base no inferior a 4 KiB), y ya no se toma 4 KiB como el tamaño de página de Apple Silicon.
- Despertar entre hilos: `MacWake` mantiene una bandera compartida de vigilia y un `EVFILT_USER` registrado; mientras el bucle objetivo está en ejecución solo se modifica la bandera, y solo cuando el objetivo está dormido o a punto de dormir se entra en el kernel con `NOTE_TRIGGER`.
- Colocación de calidad de servicio: `MacTopo` resuelve los núcleos de rendimiento y los de eficiencia desde `hw.perflevel*`; al colocar se establece la clase de calidad de servicio de `pthread` y se adjunta una pista de afinidad de caché Mach; el bucle de eventos toma `QOS_CLASS_USER_INTERACTIVE`, los hilos de trabajo bloqueados pueden obtener `QOS_CLASS_UTILITY` a través de `background_worker_init`, y si el kernel lo rechaza solo se conserva la clase heredada; la clase del worker del pool de disco la detecta `hio_fsblock` por sí misma.
- Pool de disco opcional: `hio_fsblock::FsPool` se inicia en la primera operación de archivo; los hilos de trabajo residen en núcleos de rendimiento con `QOS_CLASS_USER_INITIATED`, evitando el pago de la latencia de despertado interclúster en ráfagas síncronas; el núcleo y los hilos de trabajo se comunican a través de dos anillos de un productor y un consumidor de 128 bytes alineados, los slots del anillo están limitados a una línea de caché (`FsOp` ≤ 48 bytes, `SubJob` y `DoneJob` ≤ 64 bytes), y las cajas de `OpenPath` e `IovSet` libres se reciclan al pool.
- Destrucción síncrona: `Drop` en `MacFile` y `MacSock` libera directamente los descriptors y los registros de listo mediante `file_drop` / `sock_drop` por defecto en el hilo que invoca, sin asignar tareas ni depender de que el bucle esté en ejecución.
- Segmentación ortogonal de características: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty` y `signal` se habilitan mediante puertas lógicas independientes, introduciendo las primitivas correspondientes según sea necesario.

## Control de características

- Características vacías por defecto: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (habilitando también `hio_posix/net`, `hio_reactor/net`, `ihash` y `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, tabla de listos compartida de `hio_reactor`
- `tcp`（habilita además `net`, `hio_posix/tcp`, `hio_reactor/tcp`）: implementación de `TcpDriver`, establecimiento de conexiones mediante `connectx`, envío/recepción vectoriales y recepción gestionada según las indicaciones de `kevent64_s::data`
- `idle`（habilita además `tcp`, `hio_posix/idle`, `hio_slab/idle`）: `IdlePoll`, un sondeador `kqueue` privado de un solo uso para la escucha por lotes de inactividad
- `udp`（habilita además `net`, `hio_posix/udp`, `hio_reactor/udp`）: implementación de `UdpDriver`, envío/recepción por lotes, envío/recepción con ECN y validación del destino de sockets conectados
- `uds`（habilita además `net`, `hio_posix/uds`, `hio_reactor/uds`）: `UdsDriver`, `UdsHandlePassDriver`（transferencia atómica de múltiples descriptores mediante `SCM_RIGHTS`）
- `fs`（habilita además `hio_fsblock`, `hio_posix/fs`）: `MacFile`, `FsOp`/`FsPool` de `hio_fsblock`, el conjunto completo de archivos asíncronos y `FsExtDriver`, `FsBulkDirDriver`（`getattrlistbulk`）
- `watch`（habilita además `hio_posix/fs`, `hio_fsblock` y `hio_slab`）: `WatchDriver`（`EVFILT_VNODE`/`EVFILT_PROC`/tuberías）y `MountWatchDriver`（`EVFILT_FS` + `getfsstat`）; el escaneo de directorios y de la tabla de montajes se ejecuta en el pool de disco
- `shm`（habilita además `hio_posix/shm`）: `ShmDriver` y `MacShm`（`shm_open` + `mmap`）
- `proc`（habilita además `hio_posix/proc`）: `ProcSpawnDriver`（herencia por lista blanca con `posix_spawnp`, `Suspend`/`Resume`/`Kill`）
- `tty`（habilita además `hio_posix/tty`）: `TtyDriver` y `MacRawGuard`
- `signal`（habilita además `hio_posix/signal`, `parking_lot`, `hio_slab`）: `SignalDriver` y `MacSignal`（`EVFILT_SIGNAL`）

cuando se habilitan simultáneamente `fs` y `tcp`, `MacDriver` implementa además `SendFileHost` y `SendFileDriver`, que envían intervalos de archivo a un socket mediante `sendfile` de Darwin.

## Distribución de archivos

- `src/lib.rs`: organización de módulos, control de características y exportaciones públicas en la raíz del crate.
- `src/tune.rs`: derivación pura e independiente de plataforma: mapeo de clases de calidad de servicio, redondeo de tiempos de espera a marcas, redondeo de intervalos de `io_align` y retroceso de detección; se puede probar unitariamente en un host no Darwin.
- `src/topo.rs`: análisis de topología y colocación de calidad de servicio de `MacTopo`, detección de página base y bajo consumo, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: bandera compartida de vigilia e implementación del despertar vía `EVFILT_USER` en `MacWake`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` y el bucle de eventos `kevent64`, el estado de disponibilidad compartido `ReactorInner`; la lista de cambios pendientes usa el cursor `change_head` y marcas de lápida para eliminar el desplazamiento socket por socket, `compact_dead_change` compacta de una vez en el siguiente envío, las liberaciones y los cambios de interés de escritura entran en `hio_slab::DeferQueue`, y el vaciado auxiliar de registros reutiliza `hio_posix::aux`.
- `src/watch.rs`: implementación de `WatchDriver` para la escucha de directorios, salidas de procesos y descriptores sin envolver; la tabla de ranuras reutiliza `hio_slab::GenSlab`, los tokens de escucha conservan la marca de watch en los bits altos, y los descriptores cerrados entran en la cola diferida `DeferQueue`.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, implementación de `ReactorHost`, y reenvío de `NetDriver` / `NetStdDriver` al motor compartido.
- `src/tcp.rs`: reenvío de `TcpDriver`, establecimiento de conexiones mediante `connectx`, implementación de `SendFileHost`（un único `sendfile`, con límite `u64::MAX`）y envío disperso con `writev` de `StreamVecHost`.
- `src/udp.rs`: reenvío de `UdpDriver` y procesamiento por lotes de `recvmsg_x`/`sendmsg_x` de `UdpBatchHost` con retroceso por paquete.
- `src/uds.rs`: reenvío de `UdsDriver`; las direcciones de dominio Unix, el enlazado y la recuperación de rutas obsoletas se proporcionan por el motor compartido y `hio_posix::uds`.
- `src/fs.rs`: descriptor opaco `MacFile`, enlace de `FsBlockHost`, reenvío de `FsDriver` y `SendFileDriver`; `file_alloc` redondea el intervalo a `io_align` antes de pasarlo al pool de disco; el pool de disco y las operaciones de archivo genéricas provienen de `hio_fsblock`, y las utilidades de archivo POSIX provienen de `hio_posix`.
- `src/fs_bulk.rs`: escaneo por lotes de `getattrlistbulk` y lectura de información de volumen de `FsBulkDirDriver`; el búfer por lotes se redondea hacia arriba a página base.
- `src/fs_ext.rs`: lectura/escritura dispersas, bloqueos de rango, enlaces y marcas de tiempo de `FsExtDriver`.
- `src/net_ext.rs`: ajuste de sockets, inspección sin consumo y datagramas dispersos de `NetExtDriver`.
- `src/uds_pass.rs`: transferencia de múltiples descriptores mediante `SCM_RIGHTS` y `MAX_PASS_FD`.
- `src/mount.rs`: instantánea de la tabla de montajes y fusión de diferencias mediante `EVFILT_FS` + `getfsstat`（reutiliza `hio_trait::diff_mount_li`; ni los cambios en la capacidad restante ni en la capacidad total se consideran remontajes）; las ranuras de descriptores reutilizan `hio_slab::GenSlab`, el tamaño de bloque, la capacidad total y la capacidad disponible se toman directamente de `statfs`; el filtro se registra antes de la primera instantánea, y tanto la instantánea como `pathconf` se ejecutan en el pool de disco.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` y `tcp.rs` cubren el análisis de objetivos para envíos en búfer temporal, tabla de listos, detección de plataforma, acuse de recibo de señales y liberación diferida y cierre de descriptores; las pruebas de integración como `tests/net_ready.rs` se encuentran en el directorio raíz de `tests/`.
- `examples/wake_cancel.rs`: demostración de despertar entre hilos, vaciado auxiliar, envío en espera y recuperación de ociosos.

## Uso e interfaces

El siguiente ejemplo completo y ejecutable corresponde a [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Despertado interhilos, drenaje auxiliar y presentación en espera en un solo bucle de eventos de macOS.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Tiempo permitido para que el emisor ejecute.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Intervalo entre dos despertados del emisor.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Límite de espera corta para terminar la demostración.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Número de elementos que el productor introduce en cada despertado.
  const ITEM_CNT: usize = 3;

  /// Fuentes auxiliares que el bucle drena antes y después de cada espera.
  struct DrainHook {
    /// Número de elementos introducidos por el productor pero aún no liberados por el bucle.
    pending: Arc<AtomicUsize>,
    /// Número de elementos liberados por este gancho dentro del ciclo de vida del bucle.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Ejecuta la demostración.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS no puede fijar el id de hilo; al colocar, se solicita la clase de calidad de servicio del núcleo elegido,
    // y se adjunta una pista de afinidad de caché Mach a su lado.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // El bucle solo mantiene una referencia débil; la fuente gestiona su propio ciclo de vida.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Un hilo operativo del sistema normal no mantiene el bucle, por lo que solo incrementa el contador de despertados,
    // e introduce trabajo para el drenaje auxiliar.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // Los despertados que llegan antes de que el bucle se restablezca a inactivo solo harán que el próximo turno sea un
    // barrido no bloqueante sin eventos del kernel, por lo que el emisor sigue despertando hasta cosechar un evento de despertado real.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // La construcción base no estanca ningún cambio del kernel, por lo que la descarga no presenta nada.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // La espera acotada, incluso sin completar, regresa cuando el temporizador caduca.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // La recuperación en inactivo libera los búferes dejados por ráfagas ya drenadas.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Driver base y despertar entre hilos

- `MacPlatform` implementa `Platform`; `probe_topo` devuelve `MacTopo`; `new_driver` crea un `Rc<MacDriver>` ligado al hilo actual y un `MacWake` pasable entre hilos, e intenta establecer el hilo actual en `QOS_CLASS_USER_INTERACTIVE`. `MacDriver::new` es equivalente y disponible; `new_with_tick` recibe directamente la marca de espera.
- `MacDriver` implementa `IoDriver` y proporciona `flush_submit`, `submit_wait`, `reclaim_idle` y `local_wake`. `submit_wait(None)` espera hasta completar, despertado o señal; `Some(d)` limita la duración de la espera; tras instalar una marca, una espera no nula se redondea hacia arriba a dicha marca; sin marca instalada o con espera cero se mantiene la duración original; un tiempo de espera superior a `i32::MAX` segundos se trunca.
- `MacDriver` además ofrece `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` y `register_aux_drain`. Con `net` activado se ofrece `ready_live_cnt` y `ready_seg_cnt`; con `fs` activado se ofrece `fs_pool_started` y `fs_pool`.
- `AuxDrain::drain` devuelve el número de elementos procesados en el ciclo actual. `submit_wait` vacía una vez las fuentes registradas antes de dormir y otra al regresar, de modo que los elementos que introduce el hilo del núcleo no necesitan esperar al temporizador y los que introducen otros hilos llegan junto con el despertar.
- `MacWake` implementa `RemoteWake`; `wake` puede llamarse desde cualquier hilo. Tras el cierre del manejador, la llamada se convierte en una operación nula; mientras el bucle objetivo está en ejecución solo se fija la bandera compartida, y solo cuando el objetivo está ocioso se activa `EVFILT_USER`.

### Detección de topología y reloj

- `MacTopo` implementa `Topology` y lee `hw.nperflevels` junto con `hw.perflevel{level}.logicalcpu` y `hw.perflevel{level}.physicalcpu`, etiquetando el nivel cero como núcleo de rendimiento y el resto como núcleos de eficiencia; si falta dicho árbol, se recurre a `hw.logicalcpu`, `hw.ncpu` y `hw.physicalcpu`.
- `pin_current` establece `QOS_CLASS_USER_INTERACTIVE` o `QOS_CLASS_UTILITY` según el tipo de núcleo y escribe una etiqueta de afinidad de caché mediante `thread_affinity_policy`; `pin_verify` recupera la política de afinidad y, si el kernel no soporta la consulta, recurre a la pista de calidad de servicio del propio hilo.
- `probe_page_byte` lee `hw.pagesize` con prioridad; si falla, cae a `hio_buf::page_byte()`, y luego a 4 KiB; `probe_low_power` solo lee `HIO_LOW_POWER`, si falta o es `0` es `false`; no se activa el sondeo en bucle por un fallo de detección.
- `profile_env` combina página base, bajo consumo y preajustes en `ProfileEnv`; macOS no tiene NUMA ni cgroup, por lo que ambos permanecen desactivados.
- `background_worker_init` puede pasarse directamente a `hio_exec::BlockingCfg::with_worker_init`; al crear `MacDriver` se establece el hilo actual en la clase interactiva con el mismo primitivo. Ambos usan `pthread_set_qos_class_np` para establecer el hilo actual; un fallo solo conserva la clase heredada.
- `MacClock` implementa `Clock`; tanto `now_ns` como `mono_now_ns` leen `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Este reloj lo proporciona commpage, la muestra no genera una llamada al sistema y es monótono a lo largo del ciclo de vida del proceso.
- El módulo `platform` solo existe en compilaciones para macOS; `IS_NATIVE` es siempre verdadero.

### Nivel adaptativo por hardware

- El tamaño de página se rige por `hw.pagesize`; `io_align` toma `max(4 KiB, page_byte)`; las páginas de 16 KiB de Apple Silicon limitan simultáneamente los búferes de E/D directa y los intervalos de preasignación.
- El bucle de eventos conserva por defecto la espera exacta del llamador; si `new_with_tick` introduce una marca no nula, el tiempo de espera acotado se redondea hacia arriba a dicha marca; una espera de cero sigue haciendo un solo barrido no bloqueante.
- Los núcleos P/E se determinan por `hw.perflevel*`; si faltan, todos se redireccionan a núcleos de rendimiento; el bucle de eventos toma la clase interactiva, los hilos bloqueados pueden instalar la clase de utilidad, la configuración puede fallar con seguridad en ejecución, y los hilos ya ligados a un núcleo conservan su clase de núcleo.
- El bajo consumo lo declara la parte que inicia mediante `HIO_LOW_POWER` (no vacío y no `0` lo activa); al activarse, el tiempo de ejecución fuerza `Interrupt` y desactiva NAPI; el backend de macOS no adivina el estado de la batería por sí solo.

### Sockets y búferes genéricos

Requiere la característica `net`.

- `UnboundSock` encapsula un descriptor aún no asignado a ningún bucle; implementa `AsRawFd` y `AsFd`, permite consultar el grupo de protocolos y el tipo mediante `domain` y `sock_type`, y se transfiere por valor entre núcleos.
- `MacSock` es un socket ya adoptado por el bucle; ofrece `raw_fd`, `domain`, `sock_type` y `AsRawFd`. Este tipo no es transmisible entre hilos; al desestructurar se libera la ranura de disponibilidad.
- `MacBufPool` y `MacManagedBuf` son alias de tipo de `hio_buf::ManagedBufPool` y `ManagedBuf`, respectivamente, y comparten la misma implementación con otros backends. El grupo proporciona `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` y `mapped_byte_cnt`; los búferes proporcionan `len`, `cap`, `is_empty`, `class` y `as_slice`, e implementan `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` y `SetLen`.
- `MacDriver` implementa `NetDriver` y proporciona `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` y el `sock_drop` predeterminado. Los descriptores recién creados se configuran de forma uniforme como no bloqueantes, con `FD_CLOEXEC` y `SO_NOSIGPIPE`, y se aplica la reutilización de direcciones, `TCP_NODELAY`, los búferes de envío y recepción y `IPV6_V6ONLY` según `SockCfg`. También hay `suspend_sock` y `resume_sock`: al suspenderse en estado inactivo, solo se elimina el filtro del bucle principal conservando el descriptor y la ranura de listos; al reanudarse, se vuelve a conectar en el mismo lugar, sin volver a adoptar ni asignar el estado de listo.
- La codificación de direcciones escribe `sin_len` o `sin6_len`; al decodificar se verifica primero que la longitud cubre el grupo de protocolos y el correspondiente variante, y luego se leen los campos.

### Transmisión TCP y envío de archivos

- Con la característica `tcp` activada, `MacDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` y `tcp_shutdown`.
- `tcp_connect_with` llama a `connectx` para enviar el primer paquete junto con el SYN; si el kernel lo rechaza, el error se propaga directamente, sin volver a intentarlo mediante el `connect` habitual ni sobrescribir la causa original. Una vez completada la conexión asíncrona, se utiliza `SO_ERROR` para distinguir entre éxito y rechazo.
- El envío y recepción vectoriales usan `readv` y `writev`; hasta 16 `iovec` se colocan en la pila y, al excederlo, se mueven al montón sujetados por `IOV_MAX`. `tcp_send_zc` no tiene ruta de copia cero en Darwin y es equivalente a `tcp_send`.
- `tcp_recv_managed` lee la pista de bytes que transporta el evento de disponibilidad; si es necesario, se verifica con `FIONREAD` y una `MSG_PEEK`, y se presta el bloque de piscina de tamaño mínimo según la pista; si la pista es inexacta, se devuelve el bloque y se vuelve a dormir.
- Al activar simultáneamente `fs` y `tcp`, `MacDriver::send_file_fd` conserva la entrada de descriptor sin procesar y, internamente, reenvía al esqueleto compartido `send_file_range`; `SendFileDriver::send_file_raw` resuelve el manejador de archivo como descriptor y utiliza la misma entrada. La validación, la evitación del bit de escritura y la clasificación de errores se realizan en `hio_reactor`; este crate solo ejecuta una única llamada a `sendfile`: transfiere de una vez el volumen restante (`SendFileHost::TRANSFER_MAX` es `u64::MAX`). En Darwin, también al recibir `EAGAIN` o una interrupción por señal, se devuelve el número de bytes ya avanzados, que se entrega al esqueleto como el avance de este paso.
- Un tamaño de cero devuelve `Ok(0)` antes de la captura: `sendfile` lo interpreta como una escritura hasta el final del archivo. Cuando el tamaño es mayor que cero, un desplazamiento que supere el límite de `off_t` produce `InvalidInput`; el rango se trunca en `off_t::MAX` sin desbordarse a un desplazamiento negativo. Tras cada espera se vuelve a resolver el descriptor de destino; un manejador ya cerrado devuelve `EBADF` antes de la llamada al kernel.

### Procesamiento por lotes UDP y ECN

Requiere la característica `udp`.

- `MacDriver` implementa `UdpDriver`, que incluye la configuración síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), el envío y la recepción asíncronos de paquetes individuales y por lotes (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) y las rutas rápidas no bloqueantes (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- El límite por lote viene determinado por la capacidad del lote. `recvmsg_x` y `sendmsg_x` se resuelven una única vez mediante `dlsym(RTLD_DEFAULT, ...)` la primera vez que se usan en el hilo de su bucle propietario y se almacenan en caché en la unidad local del hilo; las entradas por lotes, por tanto, no leen el valor atómico. Si el símbolo falta o devuelve `ENOSYS`, `ENOTSUP` o `EOPNOTSUPP`, se retrocede paquete a paquete a `recvmsg` y `sendmsg`. En las compilaciones de depuración, la configuración `HIO_MAC_UDP_NO_MSG_X` fuerza el uso de la ruta de retroceso; la variable y el símbolo se leen una vez por hilo de bucle.
- `udp_send_connected` y `try_send_connected` omiten la dirección de destino en sockets ya conectados para evitar que XNU rechace la dirección explícita con `EISCONN`; `udp_recv_connected` y `try_recv_connected` omiten la dirección de origen y solo devuelven el número de bytes, de acuerdo con la semántica de conexión del kernel.
- `MsghdrX` se declara según `struct msghdr_x` de XNU; aserciones en tiempo de compilación fijan cada desplazamiento de campo del `msghdr` público y la dimensión y alineación totales sobre dicha estructura.
- El receptor lee la clase de tráfico de cada paquete mediante `IP_RECVTOS` o `IPV6_RECVTCLASS` y toma los dos bits bajos como código ECN; `set_tos_ecn` escribe en `IP_TOS` e `IPV6_TCLASS` respectivamente.
- El envío por lotes en sockets conectados primero obtiene el par medio de `getpeername` y compara paquete a paquete; si no coincide se informa `EISCONN`, evitando que `sendmsg_x` ignore silenciosamente la dirección de destino en la ruta rápida de conexión.
- `set_gro` acepta la solicitud pero no ejecuta fusión; `gso_max_seg` devuelve 1. `udp_send_gso` entrega cada segmento como datagrama independiente a la llamada por lotes.

### Sockets de dominio Unix

Requiere la característica `uds`.

- `MacDriver` implementa `UdsDriver` y ofrece `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` y `uds_shutdown`.
- La ruta debe ser una ruta de sistema de archivos no vacía: los nombres abstractos con primer byte NUL se rechazan, y un NUL interno o una ruta que junto con el NUL final no cabe en `sun_path` también produce error; al codificar se escribe `sun_len`, cuya longitud cubre el grupo de protocolos, la ruta y el NUL final.
- Ante `EADDRINUSE` en `uds_bind`, se intenta primero una conexión sonda por datagrama a esa ruta: solo las entradas obsoletas que sigan siendo archivos de socket y devuelvan `ECONNREFUSED` se eliminan y se reintenta; los monitores activos, archivos regulares, directorios y enlaces simbólicos se dejan intactos.

### Liberación diferida de manejadores

- Cuando los manejadores de escucha de directorios y de montajes se destruyen mientras el estado del bucle está prestado, su ranura y descriptor se entregan a la cola diferida local del hilo `hio_slab::DeferQueue` y se cierran en la siguiente llamada a `submit_wait`; el descriptor permanece abierto hasta que se completa `EV_DELETE`, para evitar que la eliminación reutilice el mismo símbolo de descriptor en una nueva escucha.
- Cuando `MacSignal` se destruye mientras el estado del bucle está prestado, su ranura y marca de generación se añaden a la cola diferida local del hilo; en la siguiente llamada a `submit_wait` se completan la liberación de la ranura, `EV_DELETE` y el decremento del recuento de `arm` a nivel de proceso. Al cerrar el bucle, se descartan directamente los elementos residuales de la cola de ese bucle, ya que el apagado los ha liberado de forma unificada.
- Cuando la cola de liberación de sockets está vacía, se omite el descenso de referencia débil y la comparación de propietario; los turnos en inactivo no pagan este sobrecosto.
- `MacDirWatch` solo genera eventos de suciedad a nivel de directorio (`name` vacío, cero asignaciones en heap); el llamador colabora con `FsBulkDirDriver` para reescanear. `EVFILT_VNODE` de XNU no proporciona nombres de archivos secundarios, por lo que el manejador no guarda rutas ni porta estado de instantánea. Al suscribirse solo a `RENAME`, también se suscribe a `NOTE_WRITE` del directorio; el renombrado de una entrada dentro del directorio produce así un aviso de reescaneo `RenameTo` con nombre vacío.
- `getfsstat` de la tabla de montajes y `pathconf` de cada punto de montaje se delegan por completo a `MacDriver::fs_pool`; las llamadas bloqueantes en montajes de red o en volúmenes externos en suspensión no bloquean el hilo del bucle de eventos.
- El monitoreo de montaje registra primero `EVFILT_FS` en `mount_watch_open`; la primera llamada a `mount_watch_next` solo establece la línea de base. En cada ronda posterior se limpia `dirty`, luego se toma una nueva instantánea para fusionar diferencias y solo si no hay cambios se suspende. Las notificaciones recibidas durante la instantánea despiertan la siguiente ronda de inmediato en lugar de ser ignoradas. Las esperas concurrentes sobre el mismo manejador asignan números de versión a las instantáneas según el orden de envío; las instantáneas antiguas recuperadas después de una más reciente se descartan y la línea de base no retrocede.
- Las esperas de directorio registran el waker mediante un token de espera: la primera espera es implícita y solo ante contienda se usa perezosamente `GenSlab<Waker>`; la cancelación solo elimina su propio registro, el evento despierta todas las esperas activas y `pending` sigue siendo tomado por un único esperante. Las ranuras de espera de montaje registran `WaitSet` por esperante; las esperas concurrentes y la cancelación solo eliminan su propio registro.
- `dir_watch_close` y `mount_watch_close` verifican que el manejador pertenezca al propietario; las llamadas cruzadas entre `MacDriver` devuelven `InvalidInput`. Los manejadores ya consumidos siguen siendo liberados por el bucle de su propietario durante la destrucción.

### Operaciones de archivos y piscina de disco

Es necesario activar las características `fs` o `watch`; el escaneo de directorios y tablas de montajes de `watch` reutiliza el mismo grupo de discos.

- `MacFile` ofrece `raw_fd`, `AsRawFd` y `Debug`. El descriptor se almacena como `Rc<OwnedFd>`; las operaciones en curso mantienen su propio clon y, tras cancelar el future y descartar el manejador, lo cierra el último propietario.
- `hio_fsblock::FsPool` se inicia bajo demanda por `MacDriver::fs_pool`. `submit` devuelve `FsFuture`; `submit_batch` devuelve `Vec<FsFuture<R>>` en el orden de entrada; sus salidas son `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` y `worker_qos` se usan para observación.
- `FsOp` ofrece `nop`, `callback` y los constructores no seguros `read_at` y `write_at`, que exigen que el llamador garantice la vida del descriptor y del búfer. Si el future se descarta anticipadamente, se corta según la bandera de cancelación de la ranura del anillo; la carga abandonada permanece junto a la ranura y es liberada por el hilo del núcleo al vaciar los eventos de finalización.
- Entre el núcleo y los hilos de trabajo hay dos anillos de un solo productor y un solo consumidor de 256 ranuras; cada uno de los dos índices ocupa una línea de caché de 128 bytes. Tanto el hilo de trabajo antes de dormir como el hilo del núcleo antes de golpear el timbre ejecutan una barrera `SeqCst`, evitando que en ARM64 el reordenamiento de almacenes y cargas pierda el despertar. El hilo de trabajo captura el pánico de la operación y publica una finalización de error, evitando que una ranura del anillo se pierda permanentemente.
- `MacDriver` implementa `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` por defecto, y `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwin no tiene `O_DIRECT`; `Cap::direct_io` es verdadero; al abrir, `F_NOCACHE` desactiva la caché de búfer unificado del descriptor; rechazar esa pista haría fallar la apertura; `no_cache` solo intenta desactivar la caché. La lectura y escritura normales se delegan a hilos de trabajo mediante `pread` y `pwrite` respectivamente, con una longitud individual no superior a `i32::MAX`; los descriptors con `O_APPEND` usan `write` en su lugar, porque XNU descarta la semántica de append en `pwrite`.
- En `file_sync`, `SyncMode::Data` y `SyncMode::Barrier` usan `F_BARRIERFSYNC`, y `SyncMode::Full` usa `F_FULLFSYNC`; si el volumen no soporta el comando correspondiente, se recurre a `fsync`. `fs_sync_dir` abre el directorio con `O_DIRECTORY` y ejecuta `F_FULLFSYNC`.
- `file_alloc` primero redondea `[off, off + len)` hacia fuera a `io_align`, luego reserva hasta el final objetivo con `F_PREALLOCATE` y `F_PEOFPOSMODE`, exigiendo primero continuidad y, si falla, reintentando sin continuidad; si el redondeo excede `i64::MAX`, se conserva el intervalo original para que la comprobación de rango decida; las solicitudes que ya estaban fuera de rango devuelven entrada no válida, sin rebosamiento.
- Los descriptores abiertos con `F_NOCACHE` no pasan por la caché unificada; los búferes de lectura y escritura y los intervalos de archivo deben caer en límites de `io_align`; el lado del búfer lo garantiza `hio_buf::AlignedBuf`, y `file_advise` activa el pre-lectura secuencial con `F_RDAHEAD`, mientras `Advise::DontNeed` regresa directamente.

### Compilación cruzada no macOS

En objetivos no macOS no se compilan los módulos de driver, red y archivo; el módulo `platform` tampoco existe; el crate solo conserva un módulo raíz vacío. El espacio de trabajo superior puede así completar compilación y verificación multiplataforma en entornos como Linux y Windows.

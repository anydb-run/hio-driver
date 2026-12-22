[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Backend de Windows para el runtime de hio, orientado a la cadena de herramientas MSVC, implementado directamente sobre puertos de completación y `IoRing` de Windows 11; proporciona al bucle de ejecución de un solo núcleo la topología de grupos de procesadores, la reactivación entre hilos y primitivas de TCP, UDP, sockets de dominio Unix y archivos.

Los puertos de completación de Windows no distinguen tipos de evento; una sola espera puede cosechar múltiples registros de completación a la vez. `hio_win` crea un puerto privado con concurrencia 1 para cada bucle, centralizando el envío, la cosecha y la reactivación en el mismo hilo; cuando hay más de 64 procesadores lógicos, la afinidad se codifica por grupo de procesadores. La capa de archivos en Windows 11 canaliza los eventos de completación de `IoRing` a través de `NtAssociateWaitCompletionPacket` hacia el mismo puerto; en kernels antiguos y operaciones no soportadas se hace respaldo a Overlapped.

## Características principales

- Grupos de procesadores múltiples: `WinTopo` lee núcleos, nodos NUMA y afinidad de grupo mediante `GetLogicalProcessorInformationEx`, y filtra los procesadores no disponibles para el proceso con `GetProcessGroupAffinity`; el identificador de CPU se codifica como `group_id << 6 | bit_in_group`, y al colocar se llama a `SetThreadGroupAffinity`.
- Ranuras de completación sin asignación: cada operación en curso ocupa una ranura de 64 bytes alineada a línea de caché; los primeros 32 bytes cubren exactamente una estructura `OVERLAPPED` de 64 bits y la dirección devuelta por el kernel es la de la ranura. Una caché de dirección base de página de 4 KB resuelve la dirección de vuelta a la ranura; las direcciones ajenas o expiradas se descartan sin desreferenciar. Una llamada a `GetQueuedCompletionStatusEx` cosecha como máximo 256 registros.
- Reactivación sin llamada al sistema: `WinWake` coordina al remitente y al bucle objetivo mediante un flag compartido de tres estados (en ejecución, notificado, inactivo). Cuando el bucle objetivo está en ejecución o ya tiene una notificación pendiente, solo se modifica el flag atómico; únicamente cuando el objetivo ha entrado en inactividad se envía un registro de reactivación con `PostQueuedCompletionStatus`.
- Resolución perezosa de punteros extendidos: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg` y `WSASendMsg` se consultan una vez por familia de direcciones dentro de cada bucle y se cachea el resultado, incluso en caso de fallo. En la inicialización se sondean las familias de direcciones con `XP1_IFS_HANDLES`; si se soportan, se establecen `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` y `FILE_SKIP_SET_EVENT_ON_HANDLE` para que las completaciones síncronas no envíen registros.
- Recepción gestionada: `tcp_recv_managed` primero espera a que haya datos con `WSARecv` de cero bytes, sin consumir búfer; luego lee el número de bytes disponibles con `FIONREAD`, toma prestada la clase de tamaño más cercana según la pista y lee todo de una sola vez.
- Segmentación y coalescencia UDP: `UDP_SEND_MSG_SIZE` habilita la segmentación en el lado del envío (USO), con un máximo de 512 segmentos por operación, límite de carga de 65507 bytes en IPv4 y 65487 en IPv6; `UDP_RECV_MAX_COALESCED_SIZE` activa la coalescencia en el lado de recepción (URO). `UDP_COALESCED_INFO` y la clase de tráfico se decodifican de los búferes de control de `WSAMSG` con validación de límites. Al adoptar un socket se desactiva el reporte de errores ICMP de puerto inaccesible mediante `SIO_UDP_CONNRESET`.
- Sockets de dominio Unix: sockets de flujo `AF_UNIX` desde Windows 10; las rutas se codifican en UTF-8 y terminan en NUL. Se rechazan rutas vacías, nombres abstractos, NUL internos y rutas excesivamente largas; el cliente vincula primero una dirección vacía de tres bytes antes de conectar. Ante `WSAEADDRINUSE`, solo se elimina un archivo de socket caduco si sigue siendo un punto de re-resolución y la conexión de sondeo devuelve `WSAECONNREFUSED`.
- Primitivas de archivos y directorios: `IoRing` de Windows 11 se encarga de lectura/escritura posicionada y volcado; la escritura por_APPEND, las operaciones de metadatos y los kernels antiguos usan Overlapped. Las llamadas bloqueantes como apertura con timeout, cambio de longitud y enumeración de directorios se delegan en `FsOffload`, un hilo único que se inicia en el primer uso. `TransmitFile` transfiere tramos de archivo al socket, con un límite de 0x7FFF_FFFE bytes por operación.

## Control por características

| Nombre de característica | Activa también | Nuevas capacidades |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Característica por defecto (vacía) | Ninguna | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | Ninguna | Implementación de `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf` y `NetDriver` |
| `tcp` | `net` | Implementación de `TcpDriver`, conexión con `AcceptEx`/`ConnectEx`, envío/recepción vectorial, recepción gestionada |
| `udp` | `net` | Implementación de `UdpDriver`, envío/recepción por lotes de 64 paquetes, USO/URO, ECN |
| `uds` | `net` | Implementación de `UdsDriver`, codificación de rutas `AF_UNIX` y recuperación de rutas obsoletas |
| `fs` | Ninguna | `WinFile`, `IoRingSummary`, implementación de `FsDriver`, detección de `IoRing` y `FsOffload` |
| `signal` | Ninguna | `WinSignal`, implementación de `SignalDriver`, `simulate_ctrl_event` |

Cuando `fs` y `tcp` están activas simultáneamente, `WinDriver` implementa además `SendFileDriver` y ofrece `send_file_handle` y `send_file_raw`, que completan la transferencia de archivo a socket mediante `TransmitFile`.

## Estructura de archivos

- `src/lib.rs`: organización de módulos, control por características y exportaciones públicas en la raíz del crate.
- `src/error.rs`: `WinError` y su conversión a `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, tabla de ranuras, caché de dirección de página y cosecha de puertos de completación.
- `src/topo.rs`: `WinTopo`, detección de grupos de procesadores y NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: flag de reactivación de tres estados y despertar mediante `PostQueuedCompletionStatus`; implementa `WinWake`.
- `src/ioring.rs`: carga dinámica de `IoRing`, `IoRingBridge`, `IoRingSummary` y asociación de paquetes de espera de completación.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, caché de extensiones Winsock y codificación de direcciones.
- `src/tcp.rs`: implementación de `TcpDriver`, `AcceptEx`/`ConnectEx`, envío/recepción vectorial, recepción gestionada y `TransmitFile`.
- `src/udp.rs`: implementación de `UdpDriver`, envío/recepción por lotes, mensajes de control USO/URO y respaldo paquete a paquete.
- `src/uds.rs`: implementación de `UdsDriver`, codificación de direcciones locales y recuperación de rutas obsoletas.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` y primitivas de archivo Overlapped.
- `src/signal.rs`: suscripción a eventos de consola y `WinSignal`.
- `examples/wake_cancel.rs`: demostración de reactivación entre hilos, drenado auxiliar, envío diferido y recuperación de inactividad.

## Uso e interfaz

El siguiente ejemplo completo y ejecutable corresponde a `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one Windows loop.

#[cfg(target_os = "windows")]
use std::io;

#[cfg(target_os = "windows")]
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

  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};
  use hio_win::{AuxDrain, WinClock, WinPlatform, WinTopo, mono_now_ns};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = WinPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Windows addresses at most 64 CPUs per processor group, so placement uses
    // the group-aware affinity the topology encoded into the CPU identifier.
    WinTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = WinPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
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

    let clock = WinClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel record, so the sender keeps
    // ringing until one wake record was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake record must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // No operation is staged for the kernel, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation returns every slot and abandoned payload.
    driver.reclaim_idle();
    assert_eq!(driver.live_slot_cnt(), 0, "every slot must be released");
    assert_eq!(driver.orphan_cnt(), 0, "no abandoned future may remain");
    Ok(())
  }
}

#[cfg(target_os = "windows")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "windows"))]
fn main() {}
```

### Controlador base y reactivación entre hilos

- `WinPlatform` implementa `Platform`; `probe_topo` devuelve `WinTopo` y `new_driver` crea un `Rc<WinDriver>` vinculado al hilo actual y un `WinWake` transmisible entre hilos. `WinDriver::new` es equivalente.
- `WinDriver` implementa `IoDriver`: `flush_submit` primero drena las fuentes auxiliares y la entrega de señales; cuando `fs` está activa, también vacía la cola circular. `submit_wait(None)` espera hasta completar, reactivarse o recibir una señal; `Some(d)` limita la duración de la espera y un tiempo cero realiza solo una cosecha no bloqueante. `reclaim_idle` recupera páginas de ranuras inactivas, cargas huérfanas y ganchos débiles expirados. También ofrece `has_dirty_reclaim`, `raw_poll_handle` y `local_wake`.
- `WinDriver` expone `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` y `nop_with_buf`; al activar `net` se añade `wsa_ext_query_cnt`.
- `AuxDrain::drain` devuelve el número de entradas procesadas en esta ronda. `submit_wait` drena las fuentes registradas una vez antes de entrar al kernel y otra al volver, de modo que las entradas encoladas por el hilo principal no necesitan esperar un temporizador y las encoladas por otros hilos llegan junto con la reactivación.
- `WinWake` implementa `RemoteWake`; `wake` puede llamarse desde cualquier hilo. Tras cerrar el manejador, la llamada se convierte en una operación sin efecto. Si el bucle objetivo está en ejecución o ya tiene una notificación pendiente, solo se modifica el flag compartido; únicamente cuando el objetivo está inactivo se envía el registro de reactivación. `post_cnt` contabiliza las entregas que realmente entran al kernel.

### Detección de topología y reloj

- `WinTopo` implementa `Topology`: lee núcleos, nodos NUMA y grupos de procesadores, filtra por los grupos disponibles para el proceso y ordena `allowed_cpu_li` por nodo, núcleo físico e identificador. `pin_current` vincula el hilo actual mediante afinidad de grupo; `pin_verify` lee de vuelta el grupo y la máscara para verificar.
- `WinClock` implementa `Clock`; `now_ns` y `mono_now_ns` leen el contador de rendimiento. La frecuencia se lee y cachea solo en la primera consulta, y la conversión usa un valor intermedio de 128 bits para evitar desbordes.
- El módulo `platform` solo existe en compilaciones de Windows; `IS_NATIVE` es siempre verdadero.

### Sockets y búferes genéricos

Requiere la característica `net`.

- `UnboundSock` encapsula un descriptor aún no asignado a ningún bucle; implementa `AsRawSocket` y `AsSocket`, permite consultar `domain` y `sock_type` para ver la familia de protocolos y el tipo, y puede migrarse por valor entre hilos.
- `WinSock` es un socket ya adoptado por un bucle; ofrece `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` e `is_bound`, e implementa `AsRawSocket`. Con `tcp` activa también implementa `AsKtlsFd`. En la destrucción primero se cancelan todas las operaciones en curso del manejador y luego se cierra el descriptor.
- `WinBufPool` expone `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` y `mapped_byte_cnt`; `WinManagedBuf` expone `len`, `cap`, `is_empty`, `class` y `as_slice`, e implementa `Deref<[u8]>` y `AsRef<[u8]>`.
- `WinDriver` implementa `NetDriver` y ofrece `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` y `sock_close`. Todos los sockets se abren en modo solapado y no heredable, y se configuran como no bloqueantes; al adoptar se vinculan al puerto del bucle actual y se aplican reutilización de dirección, `TCP_NODELAY`, búferes de envío/recepción e `IPV6_V6ONLY` según `SockCfg`.

### Transferencia TCP

- Con la característica `tcp` activa, `WinDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` y `tcp_shutdown`.
- `tcp_accept_unbound` acepta con `AcceptEx`; el nuevo descriptor se abre fuera del puerto y puede migrarse a otro núcleo antes de adoptar. `tcp_connect` y `tcp_connect_with` establecen la conexión con `ConnectEx`; el segundo envía el primer paquete junto con el handshake.
- El envío/recepción vectorial usa hasta 16 `WSABUF` en línea; lo que exceda se traslada al montón. `tcp_send_zc` es equivalente a `tcp_send`: el envío solapado ya no copia el búfer del llamador.
- `tcp_recv_managed` espera a que haya datos con `WSARecv` de cero bytes; tras leer `FIONREAD`, toma prestada del pool el bloque de menor tamaño según la pista. Si otros lectores han consumado los datos, devuelve el bloque al pool y vuelve a esperar.
- Cuando `fs` y `tcp` están activas simultáneamente, `WinDriver::send_file_handle` y `SendFileDriver::send_file_raw` transportan por bloques con `TransmitFile`, con un límite de 0x7FFF_FFFE bytes por bloque; si el archivo termina antes, se devuelven los bytes ya enviados.

### Procesamiento por lotes y segmentación UDP

Requiere la característica `udp`.

- `WinDriver` implementa `UdpDriver`, que incluye configuración síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), envío/recepción asíncrona de paquetes individuales y por lotes (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) y rutas rápidas no bloqueantes (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- El límite por lote es de 64 datagramas; el envío segmentado admite hasta 512 segmentos. `gso_max_seg` consulta `UDP_SEND_MSG_SIZE` para determinar si el proveedor soporta USO: si lo soporta, devuelve el presupuesto de carga completo; en caso contrario, devuelve 1. Los errores por segmentación no soportada o límite excedido se devuelven automáticamente a envío paquete a paquete.
- `set_gro` activa la coalescencia de recepción mediante `UDP_RECV_MAX_COALESCED_SIZE`; los proveedores no disponibles ignoran esta configuración. Los búferes de control de los mensajes de recepción se validan uno a uno por longitud y desplazamiento; ante recortes o datos corruptos, se interrumpe la decodificación.
- `set_tos_ecn` escribe `IP_TOS` en IPv4 e `IPV6_TCLASS` en IPv6; en el extremo de recepción se extraen los dos bits menos significativos de la clase de tráfico adjunta mediante `IP_RECVTOS` o `IPV6_RECVTCLASS` como punto de código ECN.
- Los sockets de datagrama, al adoptarse, establecen `SIO_UDP_CONNRESET = FALSE` para evitar que los errores ICMP de puerto inaccesible se manifiesten como `WSAECONNRESET` en recepciones posteriores; simultáneamente se activa `IP_RECVTOS`, y en IPv6 también `IPV6_RECVTCLASS` e `IP_RECVTOS`.

### Sockets de dominio Unix

Requiere la característica `uds`.

- `WinDriver` implementa `UdsDriver` y ofrece `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` y `uds_shutdown`.
- La ruta debe ser una ruta de sistema de archivos codificable en UTF-8; se rechazan rutas vacías, nombres abstractos que comienzan con NUL, NUL internos y longitudes que, incluyendo el NUL final, no caben en `sun_path`.
- Windows requiere que el socket destino de `ConnectEx` tenga primero una dirección local, por lo que el cliente vincula una dirección vacía de tres bytes antes de conectar; `AcceptEx` reserva en cada recepción el almacenamiento de direcciones completo para ambos lados más el margen exigido por la documentación.
- Al encontrar `WSAEADDRINUSE`, `uds_bind` examina la entrada: solo se elimina y reintenta si el archivo de socket sigue siendo un punto de re-resolución y la conexión de sondeo devuelve `WSAECONNREFUSED`. Los listeners activos, archivos comunes, directorios y enlaces simbólicos se dejan intactos.

### Operaciones de archivos y envío sin copia

Requiere la característica `fs`.

- `WinFile` implementa `AsRawHandle` y `Debug`. El manejador se guarda como `Rc<OwnedHandle>`; cada operación en curso mantiene su propio clon, y al cancelar el future y descartar el valor, el último portador lo cierra.
- `WinDriver` implementa `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, así como `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` y `fs_read_dir`.
- `file_read_at` y `file_write_at` se envían a `IoRing` cuando está disponible; la escritura por_APPEND y los manejadores de archivo no soportados usan Overlapped. `file_sync` prefiere el volcado circular y, si falla, lo delega en `FsOffload`. `file_set_len` y `file_alloc` se completan con `FileEndOfFileInfo` y `FileAllocationInfo` de `SetFileInformationByHandle`; el segundo solo expande la reserva, nunca la reduce. `file_advise` no modifica datos y devuelve éxito directamente.
- `overlapped_read_at` y `overlapped_write_at` fuerzan la ruta de puertos de completación, lo que facilita anclar la rama de respaldo en un kernel que soporte el anillo para verificarla. `fs_offload_pending_cnt` y `fs_offload_orphan_cnt` observan tareas pendientes y canceladas pero aún no cosechadas.
- `FsOffload` se inicia en la primera llamada de archivo bloqueante; un solo hilo ejecuta apertura, volcado, cambio de longitud, preasignación, metadatos y operaciones de directorio. Las tareas llegan por un canal; el resultado y una reactivación devuelven al bucle, y al salir este se cierra primero el canal y luego se espera a que el hilo termine.
- `ioring_info` devuelve `Option<IoRingSummary>`, donde `version`, `sq_size`, `cq_size` y `can_read`, `can_write`, `can_flush`, `can_cancel` describen el anillo actual; `ioring_sentinel_cnt` e `ioring_cqe_cnt` cuentan registros de reactivación y elementos de completación. Si el anillo no está disponible, todas las operaciones mantienen el respaldo a Overlapped.

### Señales de consola

Requiere la característica `signal`.

- `WinSignal` es un manejador de suscripción a eventos de consola; `WinDriver` implementa `SignalDriver`: `signal_supported` devuelve `SignalSet::SHUTDOWN`, que cubre interrupción, salida, cierre, cierre de sesión y terminación (`CTRL_CLOSE_EVENT` se mapea a `SignalKind::Close`; `SignalKind::Hangup` solo lo provee Unix y aquí se indica como no soportado). `signal_open` valida el conjunto solicitado y `signal_next` espera la siguiente entrega. El manejador solo mantiene una referencia débil al bucle que lo posee; tras destruir el bucle, las llamadas devuelven error. Usar este manejador a través del driver de otro bucle se rechaza; `signal_close` libera la suscripción de forma idempotente. Antes de abrir un manejador nuevo se cosechan las entregas históricas para que los eventos no se reproduzcan sobre él.

### Compilación cruzada no Windows

En objetivos no Windows no se compilan los módulos de driver, red, archivos ni señales; solo se exportan `WinError` y `From<WinError> for io::Error`, y el módulo `platform` no existe. Así, el workspace superior puede completar la compilación y verificación multiplataforma en entornos como Linux y macOS.

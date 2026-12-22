# hio_posix

Base POSIX común del runtime hio, que alberga las capacidades Unix genéricas compartidas entre los backends de Linux y macOS: reintento de llamadas al sistema, direcciones y opciones de socket, sockets de dominio Unix, llamadas al sistema de archivos y mapeo de señales. La detección de topología, el motor de señales, el escaneo de directorios por lotes, la derivación de procesos y la supervisión de archivos exclusivos de Linux los proporciona [hio_linux_sys](https://docs.rs/hio_linux_sys); las partes portables del mapeo de memoria compartida y la codificación del entorno de subprocesos se mantienen aquí; el pool de archivos bloqueantes y el contrato de archivos genérico lo proporciona [hio_fsblock](https://docs.rs/hio_fsblock).

Los bucles de preparación de los dos backends de sistema son distintos, pero las llamadas al sistema subyacentes son prácticamente idénticas. Al concentrar este código en un único lugar, cada backend solo mantiene su mecanismo de finalización y las diferencias de adaptación al kernel se expresan de forma centralizada mediante ramas `cfg`.

## Características principales

- Codificación única de direcciones de socket: `SockAddrBuf` soporta simultáneamente las direcciones de longitud fija de Linux y el prefijo `sin_len` de Darwin; es compartido por bind, connect, accept y consultas de nombre.
- Eliminación de duplicados de sockets de dominio Unix: `SockAddrUn`, `bind_fd` y `reclaim_stale` gestionan de forma unificada las rutas de archivos, el espacio de nombres abstracto de Linux y la detección de sockets residuales.
- Mapeo de señales unificado: la conversión entre números de señal POSIX y `SignalKind` se mantiene en una sola copia. El procesador `sigaction` de Linux, los slots de descriptor de despierto y el registro a nivel de proceso los soporta hio_linux_sys; `kqueue` de macOS conserva su propio mecanismo de instalación y propagación.
- Memoria compartida portable: `PosixShm` unifica el mapeo `MAP_SHARED`, la validación de longitud del objeto subyacente, la adopción y liberación de descriptores; el método de creación sigue siendo proporcionado por cada backend.
- Base de subprocesos: `encode_env_pair` / `build_envp` completan la codificación del entorno antes de fork o `posix_spawn`; `proc_kill` envía de forma unificada señales estándar.
- Registro de hooks débiles: `AuxList` almacena hooks débiles mediante `WeakHookList` de [hio_slab](https://docs.rs/hio_slab); en cada ciclo, los hooks activos se promueven a `Rc` y se entregan al llamador; los callbacks se ejecutan tras finalizar el préstamo y permiten bucles reentrantes, mientras que los hooks extintos se recortan en el mismo vaciado.

## Control por características

- Características vacías por defecto: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` y `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, opciones de socket enteras, `configure_fd`, `apply_sock_cfg` e `iov_dst`; en `net_ext`, keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, límites de lote y datos auxiliares
- `tcp` (activando también `net`): `connect_in_progress` / `take_sock_error` (compartido con `uds`)
- `udp` (activando también `net`): `enable_dgram_ecn`, `is_dont_frag` y `set_sock_tos` / `set_sock_ttl`; Linux incluye además `UdpAux`, `set_gro` y los estados `GSO_OFF` / `GSO_STUCK`
- `uds` (activando también `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` de `uds_pass` (el límite `MAX_PASS_FD` se define en el contrato de `hio_trait`) y codificación/decodificación y validación de mensajes de control `SCM_RIGHTS`; `extract_pass_fd_into` añade directamente los descriptores a la lista del llamador, sin necesidad de un `Vec` temporal
- `fs`: soporte para apertura/sincronización/preasignación/sugerencias/bloqueos por rango/enlaces en POSIX
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig` y `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd` y `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp` y `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info` y `tty_set_raw`

Los destinos no Unix no compilan ningún módulo; el crate sigue compilando correctamente, lo que facilita las verificaciones por fragmentos en todo el workspace.

## Distribución de archivos

- `src/lib.rs`: Organización de módulos y control por características.
- `src/err.rs`: Captura de errores, reintento tras interrupción por señal y construcción de parámetros inválidos.
- `src/aux.rs`: Registro de ganchos de finalización auxiliar `AuxList` (basado en `hio_slab::WeakHookList`) y recuperación de la lista de despiertos.
- `src/guard.rs`: Auxiliares de descriptores en bruto `check_raw_fd` y `set_cloexec`.
- `src/net.rs`: direcciones de socket, consultas de nombre, opciones enteras, aplicación de configuraciones y niveles de tamaño para envío y recepción.
- `src/net_ext.rs`: keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, límites de lote y decodificación de datos auxiliares.
- `src/udp.rs`: estado de detección de GSO/GRO en datagramas de Linux, `UdpAux` y `set_gro`.
- `src/uds.rs`: Direcciones de sockets de dominio Unix, apertura, bind y recuperación de archivos residuales.
- `src/uds_pass.rs`: paso de descriptores mediante `SCM_RIGHTS`, búfer de control `CmsgPassBuf` y soporte para validación y codificación/decodificación de mensajes de control.
- `src/fs.rs`: Auxiliares de llamadas al sistema POSIX para archivos y directorios.
- `src/signal.rs`: Mapeo entre números de señal POSIX y tipos de señal, compartido por todos los backends y hio_linux_sys.
- `src/shm.rs`: Mapeo `MAP_SHARED` y adopción de descriptores de memoria compartida.
- `src/proc.rs`: Codificación del entorno de subprocesos y envío de señales.
- `src/tty.rs`: consulta de información del terminal y protección del modo raw.

## Uso e interfaces

El siguiente ejemplo requiere activar la característica `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Codificación única de direcciones IPv4 e IPv6; bind, connect y accept comparten el mismo búfer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Reintento cuando una llamada al sistema se interrumpe por señal; otros errores se devuelven como están.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Rechaza descriptores ya cerrados para evitar pasar -1 al kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Direcciones de socket

`SockAddrBuf` alberga tanto las direcciones de longitud fija de Linux como el prefijo `sin_len` de Darwin; `from_addr`, `as_ptr`, `addr_len` y `to_addr` cubren bind, connect, accept y consultas de nombre. El almacenamiento de la dirección se inicializa según sea necesario: `from_addr` solo escribe la variante activa, mientras que `to_addr` solo lee el prefijo ya escrito según la longitud; la ruta de envío ya no vacía el final del almacenamiento.

### Ajuste de sockets

El módulo `net` proporciona funciones básicas para codificar direcciones y manejar opciones enteras; `net_ext` implementa sobre ellas keep-alive, linger, broadcast, TTL, multicast IPv4, `sock_fionread` y `sock_peer`. `apply_sock_cfg` aplica `SockCfg` al descriptor, mientras que `connect_in_progress` y `take_sock_error` gestionan la conexión asíncrona; al activar `udp`, se añaden `set_sock_tos` / `set_sock_ttl`, que escriben los campos correspondientes a IPv4 o IPv6 según la familia de direcciones.

### Descarga de datagramas

`UdpAux` almacena en caché el estado de detección de `UDP_SEGMENT` de cada socket de datagramas de Linux: `GSO_OFF` indica que el kernel lo rechaza o lo ha desactivado, mientras que `GSO_STUCK` indica un fallo en el reinicio neutral y que el kernel dividirá los datos según la longitud de segmento detectada; ambos estados se consideran desactivados, y `gso_max_seg` devuelve 1 y `GSO_PROBE_SEG` respectivamente. `set_gro` activa o desactiva la fusión en la recepción; si el kernel no implementa esta opción, se conserva el comportamiento original.

### Reintento de llamadas al sistema

`retry_eintr` vuelve a ejecutar el closure cuando se devuelve `EINTR`; `retry_eintr_size` gestiona llamadas al sistema que devuelven `isize`; los demás errores se devuelven inmediatamente como `IoError`; `interrupted` y `would_block` se utilizan para distinguir entre reintento y preparación.

### Auxiliares de descriptores

`check_raw_fd` rechaza descriptores ya cerrados antes de pasarlos al kernel; `set_cloexec` marca el descriptor como cierre automático al ejecutar.

### Paso de descriptores

El módulo `uds_pass` encapsula el paso de descriptores mediante `SCM_RIGHTS`: `CmsgPassBuf` proporciona un búfer de control alineado por palabra, con capacidad para un máximo de `MAX_PASS_FD` descriptores por mensaje según lo definido en el contrato. `validate_send_pass` y `validate_recv_pass` comprueban la longitud de la carga útil, la lista de manejadores y la capacidad de recepción antes de entrar en la llamada al sistema; `fill_pass_cmsg` escribe el mensaje `SCM_RIGHTS` en `CmsgPassBuf` sin realizar una segunda comprobación de límites, mientras que `extract_pass_fd_li` extrae los descriptores y, en plataformas que no sean Linux, les aplica `FD_CLOEXEC`. En caso de truncamiento por `MSG_CTRUNC` o cancelación asíncrona (`close_pass_fd_li`), cierra los descriptores ya instalados utilizando espacio O(1) y sin asignaciones en el heap.

### Registro de ganchos débiles

`AuxList` registra ganchos de vaciado mediante `Weak<dyn AuxDrain>`; `register` los añade, `take_live` actualiza los ganchos activos, `give_back` los devuelve, `reclaim_idle` elimina los elementos obsoletos según la capacidad, `has_idle_capacity` permite al bucle de eventos determinar si es necesario vaciar, y `wake_li` ejecuta el callback tras finalizar el préstamo.

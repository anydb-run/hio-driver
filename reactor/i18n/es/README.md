# hio_reactor

Motor de sockets compartido por los backends de tipo listo de hio, reutilizado por `epoll` de Linux y `kqueue` de macOS: caché de listos por núcleo, tabla generacional de listos, todas las operaciones de flujos / datagramas / dominios Unix, y ganchos de devolución del grupo de búferes alojado.

La espera de listos, la reanudación por `EAGAIN`, la decodificación por lotes de metadatos y la lógica de alquiler de búferes son idénticas en ambos backends; las diferencias se limitan a las llamadas de registro y a unas pocas constantes de política. Al centralizar el motor en un solo lugar, los backends solo conservan el bucle de eventos, los tipos de manejadores expuestos y las llamadas al sistema de la plataforma.

## Características principales

- Caché de listos por núcleo: cada socket lleva su propia caché de bits de listo y despertadores; la ruta crítica lee directamente el manejador, sin tomar prestado del controlador ni consultar tablas. El bucle solo conserva ranuras débiles que restauran los eventos del kernel a manejadores.
- Tabla generacional de listos por segmentos: las ranuras se asignan por segmentos de `READY_PER_SEG`, con incrementos generacionales que se reinician al desbordarse, evitando que eventos antiguos coincidan con ranuras reutilizadas. Los segmentos vacíos del final se recortan en la ronda de reciclaje, los del medio se reutilizan in situ y el bucle activo no es despertado por el temporizador de reciclaje.
- Acceso monomórfico estático: `ReactorHost` solo describe el registro, la activación de la protección de listos para escritura, los ganchos de reciclaje y las políticas de plataforma. Tipos compartidos como `Sock<H>` y `SockReadyTable` se monomorfizan en tiempo de compilación para cada backend, sin despacho dinámico.
- Implementación unificada del protocolo: flujos, datagramas, dominios Unix, opciones extendidas y paso de descriptores mediante `SCM_RIGHTS` se escriben una sola vez. Los backends solo necesitan referenciar las macros `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!` y `net_driver_impl!`; el reenvío de contratos se genera en tiempo de compilación.
- Convergencia de las diferencias de plataforma: la activación de listos de escritura bajo demanda de Linux, `MSG_NOSIGNAL` y `MSG_CMSG_CLOEXEC`, junto con los filtros duales permanentes de Darwin, `SO_NOSIGPIPE` y `recvmsg_x` / `sendmsg_x` / `writev`, convergen en constantes de `ReactorHost` y ganchos de `UdpBatchHost` / `StreamVecHost` / `SendFileHost`. `SendFileHost` solo declara un límite por llamada y una única llamada al kernel.
- Los búferes alojados permanecen en su núcleo: el grupo de búferes solo registra ganchos débiles de reciclaje (`hio_slab::WeakHookList`); los bloques reales siguen siendo propiedad del grupo y se reciclan en el núcleo que los creó. Las conexiones inactivas no consumen búferes de lectura.
- Datagramas conectados: `udp_send_connected` y `try_send_connected` omiten la dirección de destino y llaman directamente a `send`, evitando `EISCONN` en sockets ya conectados.
- Caché del extremo remoto: la adopción y `udp_connect` registran el extremo remoto de los sockets de datagramas conectados. Durante el envío, se usa para validar la dirección de destino, sin volver a llamar a `getpeername` en cada operación. En caso de fallo de conexión, se vuelve a consultar el kernel; la caché refleja únicamente el estado real.
- Centralización del ajuste de datagramas: `SockReady` guarda el estado de detección de GSO de `UdpAux` de Linux. `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` y `dont_frag_ok` se reenvían a `hio_posix::udp` y `hio_posix::net`, de modo que ambos backends obtienen la misma conclusión para un mismo socket.
- Ruta rápida de lectura especulativa: cuando la lectura del kernel en la caché de paquetes alojados sigue siendo válida, se intenta leer antes de detenerse. Los datos que quedan al llenar la ventana completa no necesitan esperar al siguiente evento del kernel; los cambios de interés rechazados también informan primero el error.

## Control de características

- Vacío por defecto: `ReactorInner` (estado vacío cuando no incluye la parte de red)
- `net` (activa además `hio_posix/net`, `hio_buf`, `hio_slab` y `libc`): `ReactorHost`, `Sock`, `UnboundSock`, tabla de listos, envío y recepción de flujos y opciones extendidas
- `tcp` (activa además `net`, `hio_posix/tcp` y `hio_posix/fs`): vinculación, escucha y conexión TCP, recepción alojada, envío y recepción dispersos, `StreamVecHost` y el esqueleto de envío de archivos `send_file_range`
- `udp` (activa además `net` y `hio_posix/udp`): envío y recepción de datagramas, ventanas por lotes, ECN, GSO (en Linux; en macOS es una operación vacía equivalente) y `UdpBatchHost`
- `uds` (activa además `net` y `hio_posix/uds`): vinculación, conexión y escucha de dominios Unix, además del paso de descriptores mediante `SCM_RIGHTS`

Ningún módulo se compila para objetivos que no sean Unix; la crate sigue construyéndose con normalidad, lo que facilita la inspección por secciones en todo el espacio de trabajo.

## Estructura de archivos

- `src/lib.rs`: organización de módulos y control de plataforma.
- `src/host.rs`: contrato de `ReactorHost` y estado compartido de `ReactorInner`.
- `src/ready.rs`: caché `SockReady` (incluye el estado de detección de GSO de Linux y la caché del extremo remoto de datagramas), decodificación de `ReadyEvent` y tabla generacional `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, apertura, adopción y cierre de sockets, espera de listos, grupo de búferes alojado y acceso a la caché del extremo remoto.
- `src/op.rs`: bucle compartido de reanudación por listo para todas las operaciones de socket (bit de listo → llamada al sistema → reanudación por `EINTR` / detención por `EAGAIN`).
- `src/send_file.rs`: gancho `SendFileHost` y `send_file_range`. La validación de intervalos de archivo, el retroceso del bit de escribible, la acumulación de transferencias cortas, la detección del final de archivo y la clasificación de errores se centralizan aquí.
- `src/tcp.rs`: operaciones de flujo y gancho de envío disperso `StreamVecHost`.
- `src/udp.rs`: tabla por lotes de datagramas, decodificación de ECN, ventana GSO, envío de datagramas conectados y gancho `UdpBatchHost`.
- `src/uds.rs`: operaciones de flujo de dominios Unix.
- `src/net_ext.rs`: opciones extendidas de socket, inspección sin consumo y datagramas dispersos.
- `src/uds_pass.rs`: paso de descriptores mediante `SCM_RIGHTS`.
- `tests/unit/ready.rs`: pruebas unitarias de la caché de listos y la tabla de ranuras generacionales; `tests/ready.rs`, `tests/udp.rs` y `tests/tcp_vec.rs` cubren las rutas expuestas.

## Uso e interfaz

Los siguientes ejemplos requieren activar la característica `net`:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Abre un socket aún no asociado a un bucle, que puede migrarse entre hilos al núcleo de destino antes de ser adoptado.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Descriptores de socket

`UnboundSock` representa un descriptor aún no registrado que puede moverse entre hilos; `sock_adopt` lo adopta en el núcleo de destino, mientras que `sock_from_std_tcp` y `sock_from_std_udp` toman el control de los descriptores de la biblioteca estándar. `Sock<H>` pertenece a un único núcleo; `ready` devuelve su propio búfer de listas de espera, y `belongs_to` comprueba su pertenencia.

### Tabla de listas de espera

`SockReadyTable` almacena los descriptores mediante ranuras segmentadas y claves; `ReadyKey` codifica las claves de eventos del kernel. `SockReady` almacena en caché los bits de preparación para lectura y escritura, EOF y errores; la ruta crítica lee directamente los descriptores sin recurrir al controlador.

### Envío de archivos

Es necesario activar la característica `tcp`. `send_file_range` envía un intervalo de un archivo a un socket de flujo, con una llamada al kernel por bloque y sin que la carga útil pase por el espacio de usuario:

- La pertenencia del descriptor y la comprobación de cierre se realizan antes de cualquier espera: si el descriptor no pertenece a este bucle o ya se ha cerrado, se devuelve un error directamente.
- Solo se aceptan sockets de flujo; los descriptores de datagramas devuelven `InvalidInput`.
- Una longitud nula devuelve `Ok(0)` antes de ser recortada: `sendfile` interpreta una longitud nula como un envío hasta el final del archivo, por lo que no puede delegarse al kernel; por tanto, tampoco se devuelve un error cuando el desplazamiento excede el límite pero la longitud es cero.
- La longitud se recorta según el intervalo restante representable por el desplazamiento con signo del kernel; si el desplazamiento queda fuera de ese intervalo, se devuelve un error. Si, tras el recorte, la longitud es cero, también se devuelve `Ok(0)`.
- En cada iteración se comprueba primero el bit de escribible en caché y solo se espera a que el descriptor esté listo para escribir si no lo está; así, las despertadas espurias no acaban provocando una llamada al kernel destinada a fallar.
- Cada bloque se calcula a partir de `off + bytes_enviados` y su longitud no supera `SendFileHost::TRANSFER_MAX`. Tras cada espera, se vuelve a resolver el descriptor de destino; un descriptor cerrado no entrega al kernel un descriptor obsoleto.
- Primero se acumula el avance de este paso y luego se comprueba el final del archivo: si la llamada tiene éxito pero no hay avance, se finaliza según la cantidad ya enviada.
- `EINTR` se reintenta directamente; `WouldBlock` limpia el bit de escribible y detiene la operación hasta la siguiente iteración; los demás errores se propagan.
- El backend solo proporciona `SendFileHost::TRANSFER_MAX` y `send_file_step`: el primero indica el límite máximo por bloque, y el segundo devuelve el resultado de la llamada al kernel y los bytes que esta avanzó; las interrupciones por señal también se reportan tal cual, y la clasificación la realiza de forma unificada el esqueleto.

### Integración del backend

`ReactorHost` solo describe el registro, la configuración de las listas de espera de escritura, los ganchos de liberación y las políticas de la plataforma; `ReactorInner` almacena el estado compartido y los ganchos de liberación débiles. Una vez que cada backend implementa `ReactorHost`, las operaciones de flujo, datagramas y dominios Unix se generan de forma monomórfica en este crate.

`tcp_driver_impl!`, `udp_driver_impl!` y `net_driver_impl!` generan las implementaciones de reenvío de `*Driver`; el backend solo conserva los descriptores públicos, las llamadas al sistema de la plataforma y unos pocos ganchos. El ajuste de los descriptores durante la adopción corre a cargo de `ReactorHost::tune_adopted`, que por defecto no realiza ningún cambio. Los contratos de los dominios Unix y del sistema de archivos los generan `uds_driver_impl!` y `hio_fsblock::fs_driver_impl!`.

# hio_reactor

hio motor de sockets compartido para backends de tipo listo, reutilizado por `epoll` de Linux e `kqueue` de macOS: caché de listos por núcleo, táboa de listos xeracional, operacións completas para fluxos / datagramas / dominios Unix, e ganchos de devolución para o xestor de pools de búferes.

A espera de listos, a reintento con `EAGAIN`, a descodificación por lotes de metadatos e a lóxica de alugueiro de búferes son exactamente iguais nos dous backends; as diferenzas limítanse ás chamadas de rexistro e a uns poucos constantes de política. Tras centralizar o motor, os backends só conservan o bucle de eventos, os tipos de manillares expostos e as chamadas do sistema da plataforma.

## Características principais

- Caché de listos por núcleo: cada socket dispón dos seus propios bits de listo e activadores en caché; a ruta quente le directamente o manillar, sen tomar prestado o controlador nin consultar táboas. O bucle só conserva ranuras débiles que restauran os eventos do núcleo en manillares.
- Táboa de listos xeracional por segmentos: as ranuras asignanse por segmentos de tamaño `READY_PER_SEG`, cunha xeración que aumenta e reborda para evitar que eventos antigos coincidan con ranuras reutilizadas. Os segmentos baleiros do final tróncanse na pasada de recollida, os baleiros intermedios reutilízanse no sitio e o bucle activo non é despertado polo temporizador de recollida.
- Acceso monomórfico estático: `ReactorHost` só describe o rexistro, a activación de avisos de escritura de listos, os ganchos de recollida e as políticas da plataforma. Tipos compartidos como `Sock<H>` e `SockReadyTable` monomórfizanse en tempo de compilación para cada backend, sen distribución dinámica.
- Implementación unificada do protocolo: escríbese unha única versión para fluxos, datagramas, dominios Unix, opcións estendidas e a transmisión de descritores mediante `SCM_RIGHTS`; os backends só deben referirse ás macros `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!` e `net_driver_impl!`, e a retransmisión do contrato xérase en tempo de compilación.
- Concentración das diferenzas de plataforma: a activación de listos baixo demanda, `MSG_NOSIGNAL` e `MSG_CMSG_CLOEXEC` de Linux, xunto cos dous filtros permanentes, `SO_NOSIGPIPE` e `recvmsg_x` / `sendmsg_x` / `writev` de Darwin, redúcense a constantes de `ReactorHost` e ganchos de `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` só declara un límite por chamada e unha única chamada ao núcleo.
- Os búferes xestionados permanecen no seu núcleo: o pool de búferes só rexistra ganchos débiles de recollida (`hio_slab::WeakHookList`); os bloques reais seguen pertencendo ao pool e recóllese no núcleo que os creou, e as conexións ociosas non ocupan búferes de lectura.
- Datagramas conectados: `udp_send_connected` / `try_send_connected` omite a dirección de destino e chama directamente a `send`, evitando `EISCONN` en sockets conectados.
- Caché do extremo remoto: tras aceptar ou chamar a `udp_connect`, rexístrase o extremo remoto do socket de datagramas conectado; ao enviar, úsase para validar a dirección de destino, sen volver chamar a `getpeername` en cada operación. En caso de fallo da conexión, vólvese consultar o núcleo, de modo que a caché reflicte unicamente o estado real.
- Centralización do axuste de datagramas: `SockReady` garda o estado de detección de GSO de `UdpAux` de Linux; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` e `dont_frag_ok` retransmítense a `hio_posix::udp` e `hio_posix::net`, de modo que ambos os backends obteñan a mesma conclusión para o mesmo socket.
- Ruta rápida de lectura especulativa: cando a lectura do núcleo aínda está marcada como lista na caché, os paquetes xestionados inténtanse ler antes de suspenderse; os datos que quedan tras encher a fiestra non precisan agardar polo seguinte evento do núcleo. As solicitudes de cambio de interese rexeitadas seguen informando primeiro do erro.

## Control de características

- Baleiro por defecto: `ReactorInner` (é un estado baleiro cando non inclúe a parte de rede).
- `net` (activa tamén `hio_posix/net`, `hio_buf`, `hio_slab` e `libc`): `ReactorHost`, `Sock`, `UnboundSock`, táboa de listos, envío e recepción de fluxos e opcións estendidas.
- `tcp` (activa tamén `net`, `hio_posix/tcp` e `hio_posix/fs`): vinculación, escucha e conexión TCP, recepción xestionada, envío e recepción dispersos, `StreamVecHost` e a estrutura básica de envío de ficheiros `send_file_range`.
- `udp` (activa tamén `net` e `hio_posix/udp`): envío e recepción de datagramas, fiestras por lotes, ECN, GSO (en Linux; en macOS é unha operación baleira equivalente), `UdpBatchHost`.
- `uds` (activa tamén `net` e `hio_posix/uds`): vinculación, conexión e escucha de dominios Unix, así como transmisión de descritores mediante `SCM_RIGHTS`.

Nun obxectivo que non sexa Unix non se compila ningún módulo; a crate aínda se pode construír con normalidade, o que facilita a inspección por fatias en todo o espazo de traballo.

## Estrutura dos ficheiros

- `src/lib.rs`: organización dos módulos e control de plataforma.
- `src/host.rs`: contrato de `ReactorHost` e estado compartido de `ReactorInner`.
- `src/ready.rs`: caché de `SockReady` (inclúe o estado de detección de GSO de Linux e a caché do extremo remoto dos datagramas), descodificación de `ReadyEvent` e táboa xeracional `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, apertura, incorporación e peche de sockets, espera de listos, pools de búferes xestionados e acceso á caché do extremo remoto.
- `src/op.rs`: bucle común de reintento de listo para todas as operacións de socket (bit de listo → chamada do sistema → reintento por `EINTR` / suspensión por `EAGAIN`).
- `src/send_file.rs`: ganchos de `SendFileHost` e `send_file_range`; a validación de intervalos de ficheiro, o retroceso do bit de escribible, o acumulo de transmisións curtas, a determinación do final do ficheiro e a clasificación de erros concéntranse todos aquí.
- `src/tcp.rs`: operacións de fluxo e ganchos de envío disperso de `StreamVecHost`.
- `src/udp.rs`: táboa por lotes de datagramas, descodificación de ECN, fiestras GSO, envío con conexión e ganchos de `UdpBatchHost`.
- `src/uds.rs`: operacións de fluxo de dominios Unix.
- `src/net_ext.rs`: opcións estendidas de socket, inspección sen consumir e datagramas dispersos.
- `src/uds_pass.rs`: transmisión de descritores mediante `SCM_RIGHTS`.
- `tests/unit/ready.rs`: probas unitarias da caché de listos e da táboa de ranuras xeracional; `tests/ready.rs`, `tests/udp.rs` e `tests/tcp_vec.rs` cubren as rutas expostas.

## Uso e interfaces

Os seguintes exemplos requiren activar a característica `net`:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Abre un socket aínda non asignado a ningún bucle, pódese migrar entre fíos ao núcleo obxectivo e despois adoptar.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Manexos de socket

`UnboundSock` representa un descriptor aínda non rexistrado, pode moverse entre fíos; `sock_adopt` adopta no núcleo obxectivo, `sock_from_std_tcp` e `sock_from_std_udp` toman os manexos da biblioteca estándar. `Sock<H>` só pertence a un núcleo, `ready` devolve a caché de listo integrada, `belongs_to` valida a pertenencia.

### Táboa de listo

`SockReadyTable` garda manexos en slot segmentados con identificadores, `ReadyKey` codifica a chave de eventos do núcleo; `SockReady` emcachea o listo de lectura/escritura, EOF e bits de erro, o camiño quente le directamente os manexos sen solicitar préstamo ao controlador.

### Envío de ficheiro

Hai que activar a característica `tcp`. `send_file_range` envía un intervalo de ficheiro a un socket de fluxo, unha chamada ao núcleo por bloco, a carga non pasa polo espazo de usuario:

- O checo de pertenencia e de peche do manexo antecede a calquera espera: cando o manexo non pertence a este bucle ou o descriptor xa está pechado, devólvese un erro directamente.
- Só acepta sockets de fluxo; os manexos de datagramas devolven `InvalidInput`.
- Unha lonxitude cero devolve `Ok(0)` antes do recorte: `sendfile` interpreta unha lonxitude cero como envío ata o final do ficheiro, non pode delegarse no núcleo, polo que un desplazamento fóra de rango cunha lonxitude cero tamén non xera erro.
- A lonxitude recórtase segundo o intervalo restante representable do desplazamento con signo do núcleo; se o desplazamento supera ese rango, xérase un erro; se o recorte resulta en cero, tamén se devolve `Ok(0)`.
- Cada volta consulta primeiro o bit de escribible emcacheado; só cando non está listo se espera o listo de escritura, un espertar falso non se converte nunha chamada ao núcleo condenada a fallar.
- Cada bloco comeza desde `off + enviado`, cunha lonxitude que non supera `SendFileHost::TRANSFER_MAX`; despois de cada espera, reinterpreta o descriptor de destino, un manexo pechado non entrega o descriptor obsoleto ao núcleo.
- Acumúlase primeiro o avanzamento deste paso e despois comúpñase co final do ficheiro: se a chamada ten éxito pero non avanzou, finalícase coa cantidade xa enviada.
- `EINTR` reintenta directamente, `WouldBlock` limpa o bit de escribible e queda a espera da seguinte volta, os demais erros lánzanse cara arriba.
- O backend só fornece `SendFileHost::TRANSFER_MAX` e `send_file_step`: o primeiro é o tope por bloco, o segundo devolve o resultado da chamada ao núcleo e os bytes que avanzou, as interrupcións por sinais tamén se informan tal cal, e a clasificación fainea o esqueleto.

### Conexión do backend

`ReactorHost` só describe rexistro, defensa de listo de escritura, ganchos de reciclaxe e política de plataforma; `ReactorInner` garda o estado compartido e ganchos débiles de reciclaxe. Cando cada backend implementa `ReactorHost`, as operacións de fluxo, datagramas e dominio Unix xéranse monomórficas por este crate.

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` xeran a implementación de reenvío de `*Driver`, o backend só conserva manexos públicos, chamadas de sistema da plataforma e poucos ganchos; o axuste do descriptor na adopción encárgao `ReactorHost::tune_adopted`, por defecto non fai ningún cambio. Os contractos do dominio Unix e do sistema de ficheiros xéranos `uds_driver_impl!` e `hio_fsblock::fs_driver_impl!`.

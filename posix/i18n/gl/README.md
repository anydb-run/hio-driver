# hio_posix

A base POSIX común do tempo de execución de hio, que recolle as capacidades Unix xerais compartidas polos backends de Linux e macOS: reintento de chamadas ao sistema, enderezos e opcións de socket, sockets de dominio Unix, chamadas de sistema de ficheiros e mapeo de sinais. A detección de topoloxía exclusiva de Linux, o motor de sinais, a exploración por lotes de directorios, a derivación de procesos e a supervisión de ficheiros son proporcionados por [hio_linux_sys](https://docs.rs/hio_linux_sys); a parte portable do mapeo de memoria compartida e da codificación do entorno dos subprocesos quédase aquí; a piscina de ficheiros bloqueantes e o contrato xeral de ficheiros son proporcionados por [hio_fsblock](https://docs.rs/hio_fsblock).

Os ciclos de preparación dos dous backends de sistema son distintos, pero as chamadas ao sistema subxacentes son case idénticas. Ao concentrar este código nun só lugar, cada backend só manteñ a súa propia mecánica de finalización, e as diferenzas de adaptación ao kernel expresanse de forma centralizada mediante ramas `cfg`.

## Características principais

- Codificación dunha vez dos enderezos de socket: `SockAddrBuf` soporta tanto os enderezos de lonxitude fixa de Linux como o prefío `sin_len` de Darwin; bind, connect, accept e consulta de nomes compártense.
- Eliminar copias duplicadas de sockets de dominio Unix: `SockAddrUn`, `bind_fd` e `reclaim_stale` unifican o tratamento de camiños de ficheiro, o espazo de nomes abstracto de Linux e a detección de sockets residuais.
- Mapeo de sinais unificado: a conversión entre números de sinais POSIX e `SignalKind` mantense só nunha copia. Os manexadores `sigaction` de Linux, os slots de descritores de activación e o rexistro a nivel de proceso son sustentados por hio_linux_sys; `kqueue` de macOS conserva o seu propio mecanismo de instalación e transmisión.
- Memoria compartida portable: `PosixShm` unifica o mapeo `MAP_SHARED`, a validación da lonxitude do obxecto subxacente, a recoillida e liberación de descritores; o método de creación segue a ser proporcionado por cada backend.
- Base de subprocesos: `encode_env_pair` / `build_envp` completan a codificación do entorno antes de `fork` ou `posix_spawn`; `proc_kill` envía de forma unificada sinais estándar.
- Rexistro de ganchos débiles: `AuxList` emprega `WeakHookList` de [hio_slab](https://docs.rs/hio_slab) para almacenar ganchos débiles; en cada pasada, os ganchos activos ascéndense a `Rc` e entréganse ao chamador; as devolucións de chamada execútanse tras rematar o préstamo e permiten bucles reentrantes, mentres que os ganchos extintos elimínanse xunto co baleiro da mesma pasada.

## Control por características

- Funcionalidades baleiras por defecto: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, opcións enteiras de socket, `configure_fd`, `apply_sock_cfg`, `iov_dst`; en `net_ext`, soporte para keep-alive, linger, difusión, TTL, multicast, `sock_fionread`, límite de lotes e datos auxiliares
- `tcp` (activando tamén `net`): `connect_in_progress` / `take_sock_error` (compartido con `uds`)
- `udp` (activando tamén `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux engade ademais `UdpAux`, `set_gro` e os estados `GSO_OFF` / `GSO_STUCK`
- `uds` (activando tamén `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` de `uds_pass` (o límite `MAX_PASS_FD` defínese no contrato de `hio_trait`) e soporte para codificación, descodificación e validación de mensaxes de control `SCM_RIGHTS`; `extract_pass_fd_into` engade directamente os descritores á lista do chamador, sen necesidade dun `Vec` temporal
- `fs`: soporte POSIX para abrir, sincronizar, preasignar, aconsellar, bloquear por rango e enlazar ficheiros
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig` e `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd` e `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp` e `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info` e `tty_set_raw`

Nos obxetivos non Unix non se compila ningún módulo; a crate segue a construírse correctamente, o que facilita a comprobación por fatiamento de todo o espazo de traballo.

## Disposición de ficheiros

- `src/lib.rs`: organización de módulos e control por características.
- `src/err.rs`: captura de erros, reintento por interrupción de sinais e construción de parámetros non válidos.
- `src/aux.rs`: rexistro de ganchos auxiliares de finalización `AuxList` (subxacente é `hio_slab::WeakHookList`) e recoillida da lista de activación.
- `src/guard.rs`: auxiliares de descritores crús `check_raw_fd` e `set_cloexec`.
- `src/net.rs`: enderezos de socket, consulta de nomes, opcións enteiras, aplicación de configuracións e clasificación por tamaño de envío e recepción.
- `src/net_ext.rs`: keep-alive, linger, difusión, TTL, multicast, `sock_fionread`, límite de lotes e descodificación de datos auxiliares.
- `src/udp.rs`: estado de detección de GSO/GRO para datagramas de Linux, `UdpAux` e `set_gro`.
- `src/uds.rs`: enderezos de sockets de dominio Unix, apertura, vinculación e recoillida de ficheiros residuais.
- `src/uds_pass.rs`: transferencia de descritores mediante `SCM_RIGHTS`, búfer de control `CmsgPassBuf` e soporte para validación e codificación/descodificación de mensaxes de control.
- `src/fs.rs`: auxiliares de chamadas ao sistema de ficheiros e directorios POSIX.
- `src/signal.rs`: mapeo entre números de sinais POSIX e tipos de sinais, compartido por todos os backends e hio_linux_sys.
- `src/shm.rs`: mapeo `MAP_SHARED` e recoillida de descritores de memoria compartida.
- `src/proc.rs`: codificación do entorno dos subprocesos e envío de sinais.
- `src/tty.rs`: consulta de información sobre terminais e protección do modo bruto.

## Uso e interface

Os seguintes exemplos requiren activar a característica `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Codificación dunha vez dos enderezos IPv4 e IPv6; bind, connect e accept comparten o mesmo búfer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // As chamadas ao sistema interrompidas por sinais repítense; outros erros devólvesen tal cal.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Rechéitanse os descritores pechados para evitar pasar -1 ao kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Enderezo de socket

`SockAddrBuf` admite tanto os enderezos de lonxitude fixa de Linux como o prefixo `sin_len` de Darwin; `from_addr`, `as_ptr`, `addr_len` e `to_addr` cubren bind, connect, accept e a consulta de nomes. O almacenamento do enderezo inicialízase segundo sexa necesario: `from_addr` escribe unicamente a variante activa, mentres que `to_addr` só le o prefixo xa escrito segundo a lonxitude; a ruta de envío xa non baleira a parte final do almacenamento.

### Axuste de sockets

O módulo `net` ofrece as funcións básicas para codificar enderezos e xestionar opcións enteiras; `net_ext` constrúe sobre elas o soporte para keep-alive, linger, difusión, TTL, multicast IPv4, `sock_fionread` e `sock_peer`. `apply_sock_cfg` aplica `SockCfg` ao descritor, mentres que `connect_in_progress` e `take_sock_error` xestionan a conexión asíncrona; ao activar `udp`, engádense `set_sock_tos` / `set_sock_ttl`, que escriben nos campos IPv4 ou IPv6 segundo a familia de enderezos.

### Descarga de datagramas

`UdpAux` almacena en caché o estado de detección de `UDP_SEGMENT` de cada socket de datagrama de Linux: `GSO_OFF` indica que o núcleo o rexeitou ou desactivou, mentres que `GSO_STUCK` indica que a reanudación neutra fallou e que o núcleo dividirá os datos segundo a lonxitude detectada; ambos os estados considéranse desactivados, e `gso_max_seg` devolve 1 e `GSO_PROBE_SEG`, respectivamente. `set_gro` activa ou desactiva a combinación no lado da recepción; se o núcleo non implementa esta opción, mantense o comportamento orixinal.

### Reintento de chamadas ao sistema

`retry_eintr` reprime o closure cando se devolve `EINTR`; `retry_eintr_size` manexa as chamadas ao sistema que devolven `isize`; outros erros devólvense de inmediato como `IoError`; `interrupted` e `would_block` serven para distinguir entre reintento e estado de preparación.

### Auxiliares de descritores

`check_raw_fd` recha os descritores pechados antes de pasaolos ao kernel; `set_cloexec` marca o descriptor para que se libere ao pecharse.

### Transferencia de descritores

O módulo `uds_pass` encapsula a transferencia de descritores mediante `SCM_RIGHTS`: `CmsgPassBuf` proporciona un búfer de control aliñado por palabras, con un máximo de `MAX_PASS_FD` descritores por mensaxe segundo o contrato. `validate_send_pass` e `validate_recv_pass` comprueban, antes de entrar na chamada ao sistema, a lonxitude da carga útil, a lista de manillares e a capacidade de recepción; `fill_pass_cmsg` escribe a mensaxe `SCM_RIGHTS` en `CmsgPassBuf` sen realizar unha segunda comprobación de límites, mentres que `extract_pass_fd_li` extrae os descritores e marca `FD_CLOEXEC` en plataformas que non sexan Linux. Ante un truncamento `MSG_CTRUNC` ou unha cancelación asíncrona (`close_pass_fd_li`), pecha os descritores xa instalados con O(1) de espazo e sen asignacións no montón.

### Rexistro de ganchos débiles

`AuxList` rexistra ganchos de baleo mediante `Weak<dyn AuxDrain>`; `register` engádea, `take_live` actualiza os ganchos activos, `give_back` devólveos, `reclaim_idle` elimina as entradas extintas segundo a capacidade, `has_idle_capacity` permite ao bucle de eventos determinar se é necesario balear, e `wake_li` executa a función de retorno tras rematar o préstamo.

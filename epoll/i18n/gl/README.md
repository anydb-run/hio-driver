# hio_epoll

Backend de listo para Linux do tempo de execución hio. Sustenta un bucle de eventos dun só núcleo mediante un único descriptor `epoll`, e ofrece desperte entre fíos, topoloxía e reloxo, xestión do estado listo dos soquetes, TCP, UDP, soquetes de dominio Unix, operacións de ficheiros, escucha de sinais e envío mediante `sendfile`.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) pode usar este crate directamente ou, no modo automático, recorrer a el cando o kernel non admita `io_uring` (por exemplo, en versións anteriores á 5.1) ou cando as permisións do contedor sexan restritivas. Ambos comparten o mesmo conxunto de tipos públicos e o contrato de controlador de [hio_trait](https://docs.rs/hio_trait), polo que os protocolos de nivel superior non necesitan coñecer o backend real.

`epoll` non pode manexar ficheiros regulares; as chamadas que implican disco entréganse a fíos dun conxunto de disco compartido que se inician baixo demanda, e os eventos de completude volven ao bucle de eventos xunto co desperte.

## Características principais

- Bucle de eventos dun único descriptor: `epoll_create1` crea o bucle; `epoll_pwait2` recolle os eventos listos cun tempo de espera en nanosegundos (nos kernels antigos rétese a `epoll_wait` arredondando cara arriba en milisegundos); un máximo de 128 eventos por volta; após a recollida de ociosidade, mantéñense 32 slots.
- Activación por flanco: ao aceptar un socket, rexístrase unha vez o interese de lectura con `EPOLLIN | EPOLLET | EPOLLRDHUP`; o flanco de lectura só notifica as transicións reais de estado. `EPOLLET` actívase segundo o elemento rexistrado, non segundo os bits do evento, polo que o interese de escritura `EPOLLOUT` tamén se activa por flanco: incorpórase ao mesmo rexistro cando o emisor se detén por primeira vez e permanece alí; despois, cada vez que unha escritura atope `EAGAIN`, o kernel notifica un novo flanco de escribibilidade, mentres que a estabilización da escritura ou a espera non xeran `EPOLL_CTL_MOD`. Por cada socket rexístrase o modo de interese xa inscrito no kernel e só se modifica o rexistro na primeira configuración; se a modificación falla, límpase o bit de listo da caché e o erro transmítese á seguinte espera, sen consideralo nunca como listo.
- Comportamento da caché de listo no lado de lectura: cando unha lectura é menor que a capacidade do búfer, pródase que o soquete está baleiro e líquídanse inmediatamente `RD_READY` / `RD_ASSUMED`; a seguinte recepción detense en `epoll_pwait2`. Cando se le unha fiestra completa, mantense o bit en caché; o kernel con activación por fronte non volerá informar do mesmo estado de lectura repetidamente, e o bit en caché fai que a seguinte recepción entre directamente no kernel sen deterse permanentemente. Un resultado de cero bytes (feche parcial do extremo oposto) tamén mantén o bit en caché, e as lecturas seguintes seguen a devolver 0 directamente. A documentación do módulo establece esta invariante de «baleeiro ata `EAGAIN` ou manter a fiestra completa».
- Caché de listos e verificación por xeración: a envoltura do manexo comparte o `Sock` do motor [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) e posúe directamente un `Rc<SockReady>`; na ruta crítica léese o bit da caché sen tomar prestado o controlador nin consultar táboas. `SockReadyTable` verifica a xeración de `ReadyKey` para cada praza, de modo que os eventos atrasados do kernel non coincidan con prazas xa liberadas ou reutilizadas.
- Aislamento do feche parcial e de erros caducados: `EPOLLRDHUP` rexístrase como `RD_EOF`, o que só indica que o extremo oposto pechou o lado de escritura, sen despertar as esperas de escritura; ao atopar `WouldBlock` líquídanse os bits en caché e `RD_ERR` caducado; calquera erro que persista informase na seguinte `EPOLLERR`.
- Envío sen sinais: as rutas de `send` traen sempre `MSG_NOSIGNAL`; un reinicio do extremo oposto devólvese como erro, sen xerar `SIGPIPE`.
- Sondeo activo de soquetes: cando `DriverCfg.net_busy_poll_us` é distinto de cero, os soquetes adoptados (incluídos `sock_from_std_tcp` / `sock_from_std_udp`) configúranse unha soa vez con `SO_BUSY_POLL`, e `SO_INCOMING_CPU` establécese no núcleo onde se atopa actualmente o fío chamador, para que a pila de rede manteña a interrupción de software de recepción dese soquete no mesmo núcleo. Se o kernel non soporta ou rexeita calquera opción, só se mantén a ruta de interrupción predeterminada, e a adopción continúa a ter éxito.
- Desperte entre fíos: `EpollWake` componse dun `eventfd` e dunha `AwakeFlag` compartida. Cando o bucle obxectivo está en execución só se pon a bandeiña; só se escribe no contador cando o bucle obxectivo está a piques de durmir; un desperte tras pechar o bucle é unha operación nula.
- Volta limpa sen préstamos: o estado de disposición de sinais está en caché en `EpollDriver`; cando non hai escucha, a volta enteira omite o préstamo do estado de sinais; as catro colas de liberación retardada locais de fío compróbanse antes por baleiro; nunha volta baleira non se fai degradación a referencia débil nin se toma préstamo da cola.
- Reutilización de táboas de slots xeracionais: os slots de escucha de directorios / procesos / descritores e de montaxes mantéñense mediante `GenSlab` de [hio_slab](https://docs.rs/hio_slab), localizables en O(1) por índice e xeración; os eventos tardíos do kernel non acertan en slots liberados ou reutilizados.
- Rexistro permanente compartido para a escucha: a escucha de directorios propia do controlador comparte un único descritor `inotify`; úsase por primeira vez para rexistralo unha vez e, despois, só se reconfigura o interese unidireccional, sen engadir nin suprimir rexistros no kernel tras rematar a espera. Cada `LinuxDirWatch` externo rexistra o seu propio descritor nunha praza independente en cada espera; ao pecharse, libérase xunto co descritor, e cada fluxo de concorrencia ten o seu propio waker. A cola de liberación diferida leva a propiedade do descritor, polo que unha cancelación atrasada non elimina por erro un novo rexistro que reutilice o mesmo número.
- Reutilización dunha base compartida: [hio_posix](https://docs.rs/hio_posix) fornece un conxunto de fíos para ficheiros e utilidades de soquetes; [hio_linux_sys](https://docs.rs/hio_linux_sys) fornece topoloxía, reloxo, motor de sinais, escaneo masivo de directorios, derivación de procesos, memoria compartida, escucha de ficheiros e sondeo de descritores; os dous backends de Linux comparten a mesma implementación.
- Copia cero no kernel: cando se activan simultaneamente `fs` e `tcp`, implémentase `SendFileHost`, que envía un intervalo de ficheiro a un socket de fluxo mediante `libc::sendfile`, cun límite por chamada dado polo `TRANSFER_MAX` deste gancho (1 MiB). Antes de cada chamada, compróbase o bit de escribibilidade da caché e só se detén o fluxo se non está listo; cando o búfer de envío se enche, a seguinte activación de escritura continúa a transmisión.
- Destrución síncrona: o `Drop` de `EpollSock` execútase con seguranza de cancelamento no fío chamador: desrexistra os intereses, devolve o slot, pecha o descriptor e desperta as tarefas detidas; `EpollFile` comparte o descriptor mediante `Rc<OwnedFd>`, cada operación pendente detén un clon, e o último propietario pecha. O nivel superior simplemente descarta o manexo mediante o `sock_drop` / `file_drop` predeterminado; a liberación non despacha tarefas.
- Seccións de características ortogonais: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch`; cada unha con o seu control de portón, inxectan as primitivas correspondentes segundo a necesidade; os obxectivos non Linux seguen compilándose.

## Control de funcións

- Características baleiras por defecto: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (activando tamén `hio_posix/net`, `hio_reactor/net` e `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, estado de listo dos sockets e `NetDriver` / `NetStdDriver`
- `tcp` (activando tamén `net`, `hio_posix/tcp` e `hio_reactor/tcp`): implementación de `TcpDriver`, envío e recepción por vectores, e paquetes recibidos xestionados mediante alugueiro de bloques por clase de tamaño adaptativa
- `udp` (activando tamén `net`, `hio_posix/udp` e `hio_reactor/udp`): implementación de `UdpDriver`, envío e recepción por lotes, envío e recepción ECN, e envío fragmentado
- `uds` (activando tamén `net`, `hio_posix/uds` e `hio_reactor/uds`): implementación de `UdsDriver`, sockets de ruta e de espazo de nomes abstracto
- `fs` (activando tamén `hio_posix/fs`, `hio_linux_sys/fs` e `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver` e motor compartido de [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)
- `ktls` (activando tamén `hio_linux_sys/ktls`): cando tamén se activa `tcp`, `EpollSock` implementa `AsKtlsFd`; `ktls_supported` informa do resultado da comprobación, e `install_ktls` instala as claves de envío e recepción mediante `install_ktls_stream`
- `signal` (activando tamén `hio_posix/signal` e `hio_linux_sys/signal`): `SignalDriver`, cuxos manexadores de sinais son `LinuxSignal` de hio_linux_sys
- `shm` (activando tamén `hio_linux_sys/shm`): `ShmDriver` e `EpollShm`
- `proc` (activando tamén `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` e `proc_kill`
- `tty` (activando tamén `hio_posix/tty`): `TtyDriver` e `EpollRawGuard`
- `watch` (activando tamén `hio_linux_sys/watch`): `WatchDriver`, escucha de directorios, espera á saída de procesos, espera de descritores brutos e `EpollMountWatch` para a escucha da táboa de montaxes

Cando se activan simultaneamente `fs` e `tcp`, `EpollDriver` implementa adicionalmente `SendFileHost` e `SendFileDriver`.

## Disposición de ficheiros

- `src/lib.rs`: organización de módulos, control de funcións e exportacións públicas na raíz do crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, bucle de eventos `epoll`, estado de preparación compartido `ReactorInner`, drenado auxiliar e cola diferida `hio_slab::DeferQueue` (cambios no interese de escritura, liberación de sockets/escuta).
- `src/wake.rs`: `EpollWake` composto por `eventfd` e `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, implementación de `ReactorHost`, reenvío de `NetDriver` / `NetStdDriver` ao motor compartido e control da caché de listo no lado de lectura (`note_stream_read`).
- `src/tcp.rs`: reenvío de `TcpDriver` e envío disperso con `MSG_NOSIGNAL` en `StreamVecHost`.
- `src/udp.rs`: reenvío de `UdpDriver` e retroceso paquete a paquete en `UdpBatchHost`.
- `src/uds.rs`: reenvío de `UdsDriver`; as rutas e o espazo de nomes abstracto codifícanse no motor compartido.
- `src/fs.rs`: manexo opaco `EpollFile`, ligazón de `FsBlockHost` e reenvío de `FsDriver`; as operacións xerais Fórnanse en `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, lectura/escritura dispersa-axustada, bloqueos de intervalo, ligazóns e marcas temporais.
- `src/fs_bulk.rs`: entrégase ao conxunto de disco a execución do escaneo masivo de directorios e a consulta de volumes de hio_linux_sys.
- `src/signal.rs`: `SignalDriver`, conexión co rexistro de sinais a nivel de proceso de hio_linux_sys.
- `src/watch.rs`: `WatchDriver` e táboa de slots de tokens baseada en `GenSlab`; esperas de directorios, final de procesos e descritores.
- `src/mount.rs`: a táboa de montaxes escoita mediante `EpollMountWatch` e unha táboa de ranuras de montaxe baseada en `GenSlab`; cada agarda multiplexada no mesmo escoitador rexistra unha `hio_slab::wait::WaitSet`, e ao cancelar só se elimina a propia entrada; cando chega un evento, espertan todas as agardas activas.
- `src/proc.rs`: `ProcSpawnDriver`, ligazón á implementación de derivación de procesos de hio_linux_sys.
- `src/shm.rs`: `ShmDriver` e `EpollShm`.
- `src/splice.rs`: implementación de `SendFileHost`, cun límite por chamada de 1 MiB e unha única chamada a `libc::sendfile`; `SendFileDriver` reenvía a `send_file_range`, o esqueleto compartido; as reintentos e a retirada concéntranse en hio_reactor.
- `src/net_ext.rs`: axuste de soquetes e exportación de manexos nativos en `NetExtDriver`.
- `src/uds_pass.rs`: paso de múltiples descritores; `MAX_PASS_FD` e as utilidades de envío/recepción Fórnanse no motor compartido.
- `src/tty.rs`: modo bruto da terminal e lectura/escritura da dimensión.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` e `epoll.rs` cubren o control de portón de preparación, a táboa de ranuras e a cola diferida; as probas de integración están no directorio raíz de `tests/`.
- A topoloxía e o reloxo Fórnanse en hio_linux_sys; este crate non os volven exportar.

## Uso e interface

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Desde outros fíos pode clonarse EpollWake e chamar a wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Driver básico e desperte entre fíos

- `EpollPlatform` implementa `Platform`: `probe_topo` devolve `LinuxTopo` de hio_linux_sys; `new_driver` crea un `Rc<EpollDriver>` ligado ao fío actual e un `EpollWake` que se pode clonar entre fíos. `EpollDriver::new` é privado; a construción fai-se sempre a través desa entrada.
- `EpollDriver` implementa `IoDriver`: `flush_submit` (o modelo de listo non ten cola de envío; devolve o número de entregas de sinais recollidas nesta volta), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (devolve o descriptor `epoll`) e `local_wake`.
- `EpollDriver::cfg()` devolve o `DriverCfg` efectivo: antes de construílo, compróbanse os parámetros; `SqPoll`, `IoPoll` e `napi` normalízanse a agarda por interrupción, mentres que o orzamento de sondeo ocupado dos sockets e `setup_tier` consérvanse sen cambios; `register_aux_drain` rexistra un gancho auxiliar de baleirado con referencia feble; ao activar `fs`, `fs_pool_started` e `fs_pool` informan e inician, respectivamente, o conxunto de discos deste bucle.
- `EpollWake` implementa `RemoteWake`; `wake` pode chamarse desde calquera fío. O manexo xérase en `new_driver`; os clones comparten o mesmo `eventfd`; tras pechar o bucle, a chamada convértese nunha operación nula.
- `hio_posix::aux::AuxDrain::drain` devolve o número de entradas procesadas nesta volta. `submit_wait` balea cada fonte rexistrada unha vez antes de durmir e outra ao volver; as entradas empuñadas polo fío central non precisan agardar a un temporizador.

### Topoloxía e reloxo

- `LinuxTopo` de hio_linux_sys implementa `Topology`; le os CPUs lóxicos permitidos e proporciona `pin_current` e `pin_verify` para fixar o fío a un núcleo.
- `LinuxClock` de hio_linux_sys implementa `Clock`; `now_ns` le o reloxo monotono; `mono_now_ns` devolve o selo temporal en nanosegundos dese mesmo reloxo.
- `platform::IS_NATIVE` indica se a compilación actual está dirixida a unha plataforma Linux.

### Soquetes e búferes

Requírese activar a función `net`.

- `UnboundSock` encapsula un descriptor que aínda non está asignado a ningún bucle; implementa `AsRawFd` e `AsFd`; `domain` e `sock_type` permiten ver a familia de protocolos e o tipo; pódese migrar por valor ao núcleo obxectivo.
- `EpollSock` é un soquete adoptado polo bucle; proporciona `raw_fd`, `domain`, `sock_type` e `AsRawFd`. Este tipo non se pode usar entre fíos; despois de pechar, `raw_fd` devolve `-1`.
- `EpollBufPool` e `EpollManagedBuf` son, respectivamente, sinónimos de tipo de `ManagedBufPool` e `ManagedBuf` en [hio_buf](https://docs.rs/hio_buf); comparten a mesma implementación que os demais backends.
- `EpollDriver` implementa `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` e o `sock_drop` predeterminado; tamén implementa `NetStdDriver`, que fornece `sock_from_std_tcp` e `sock_from_std_udp`.
- Os novos descritores establécense sempre en modo non bloqueante cunha bandeiña de `FD_CLOEXEC`; segúndo `SockCfg` aplícanse opcións como reutilización de enderezos, búferes de envío/recepción e `IPV6_V6ONLY`.

### TCP e envío de ficheiros

Requírese activar a función `tcp`.

- `EpollDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- `tcp_connect_with` finaliza primeiro a conexión ordinaria e despois envía o primeiro paquete; a conexión asíncrona sinaliza co estado listo para escritura e emprega `SO_ERROR` para distinguir o éxito da rexeita.
- `tcp_recv_managed` só acepta listos de lectura entregados polo kernel; aluga bloques do conxunto segundo unha clase de tamaño adaptativa de 3 bits por soquete (K1/K2/K4/K16/K64, inicial K4): cando se le a capacidade completa do bloque, súbease un nivel; tras lecturas curtas consecutivas, báixase un nivel; `EAGAIN` mantén o nivel actual. A ruta quente xa non chama a `FIONREAD` nin precisa `MSG_PEEK` para revisar frentes obsoletas; `FIONREAD` só se conserva como interface pública de consulta de capacidades en `NetExtDriver::sock_fionread`.
- A recepción vectorial emprega `readv`; o envío vectorial emprega `sendmsg` con `MSG_NOSIGNAL`; ata 16 `iovec` colócanse na pila, e cando exceden eses, módense á pila e suxeitanse ao límite de `UIO_MAXIOV`. `tcp_send_zc` non ten un camiño de cero copias en `epoll`; é idéntico a `tcp_send`.
- Cando se activan simultaneamente `fs` e `tcp`, `SendFileDriver::send_file_raw` transfire o intervalo de ficheiro ao esqueleto compartido `send_file_range`; a validación, o receso do bit de escritura e a clasificación de erros fánse en hio_reactor, e este crate só executa unha vez `sendfile`. Unha lonxitude nula devolve `Ok(0)` antes do recorte, e `sendfile` interprétatoo como escritura ata o final do ficheiro; a lonxitude trócase ao intervalo representable por `i64`, e un desprazamento fóra de rango só se sinala como erro cando a lonxitude é maior ca cero.
- ao activar `ktls`, a implementación `AsKtlsFd` de `EpollSock` informa mediante `ktls_supported` do resultado almacenado en caché de `probe_kernel_tls`; `install_ktls`, tras rexeitar con `install_ktls_stream` os identificadores que non sexan de fluxo, instala as claves de envío e recepción; o bit de capacidade `ktls` de `EpollDriver` é igual a `all(tcp, ktls)` e é falso se `ktls` non está activado.

### Transmisión UDP

Requírese activar a función `udp`.

- `EpollDriver` implementa `UdpDriver`: configuración síncrona `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; remisión e recepción asíncronas `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; camiño rápido sen bloqueo `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- O límite dun lote determínase pola capacidade do lote. Para a recepción e transmisión por lotes, primereiramente complétase o lote completo cunha única chamada a `recvmmsg` ou `sendmmsg`; se o núcleo non o implementa, recórrese a `recvmsg` e `sendmsg` paquete a paquete.
- `set_gro` establece `UDP_GRO`; `gso_max_seg` realiza unha única tentativa de establecementos para detectar o soporte de `UDP_SEGMENT` e devolve o límite superior da carga útil segundo a familia de enderezos (65507 para IPv4 e 65487 para IPv6); se a detección ou a reinicialización fallan, devolve 1; `udp_send_gso` combina os segmentos nunha única chamada a `sendmsg` con `UDP_SEGMENT`, e o número de segmentos está limitado pola capacidade de segmentación.
- O enderezo de destino dos soquetes conectados veríficase co extremo oposto en caché da adopción e de `udp_connect`; o envío por lotes non chama a `getpeername` lote a lote; cando o enderezo de destino non coincide, rexeitase con `EISCONN`.

### Soquetes de dominio Unix

Requírese activar a función `uds`.

- `EpollDriver` implementa `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`; admiten rutas de sistema de ficheiros e nomes abstractos cun primeiro byte NUL.
- Cando `uds_bind` se encontra con `EADDRINUSE`, explora primeiro a ruta; só os elementos obsoletos que sexan ficheiros de soquete e que rexeiten a conexión bórranse e repítese; os listeners activos e os ficheiros ordinarios permanecen intactos.

### Operacións de ficheiros

Requírese activar a función `fs`.

- `EpollFile` fornece `raw_fd`, `AsRawFd` e `Debug`. Despois de pechar, `raw_fd` devolve `-1`.
- `EpollDriver` implementa `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, o `file_drop` predeterminado, así como `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` e `fs_read_dir`.
- `file_open` admite `O_DIRECT` e hints para pechar a caché; a lectura/escritura localizada usa `pread` e `pwrite`, sen mover o cursor compartido do ficheiro; `SyncMode::Data` e `Barrier` de `file_sync` usan `fdatasync`, e `Full` usa `fsync`.
- `EpollDriver` implementa `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` e `fs_set_time`.

### Sinais

Requírese activar a función `signal`.

- `EpollDriver` implementa `SignalDriver`; `Cap::signal` é `POSIX_SUPPORTED`; ofrece `signal_open`, `signal_next` e `signal_close`; o manexo de sinais é `hio_linux_sys::signal::LinuxSignal`, compartido co backend `io_uring` como rexistro e manexo de sinais a nivel de proceso.
- O estado de disposición cáese no driver; `signal_open` pon o valor a verdadeiro; `signal_close` e o peche do bucle actualízanse segundo o estado real; as voltas sen escucha non prestan o estado de sinais.

### Compilación multiplataforma

En obxectivos non Linux, o corpo do crate está baleiro; os tipos de driver, rede, ficheiros e sinais non existen. Aínda así, o espazo de traballo superior pode completar a compilación e a verificación multiplataforma en entornos como macOS e Windows.

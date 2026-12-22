# hio_linux

O backend de Linux do tempo de execución de hio, que ofrece ao mesmo tempo un bucle de eventos de tipo completamento con `io_uring` e un bucle de eventos de tipo listaxe con `epoll`, e proporciona ao bucle de execución mononúcleo detección de topoloxía, despertamento entre fíos, franxos de ficheiro fixo, TCP, TLS de kernel, procesamento por lotes e agregación de segmentación de UDP, sockets de dominio Unix e primitivas asíncronas de ficheiro.

Unha publicación selecciona automaticamente o backend segundo o entorno de execución: kernels novos usan `io_uring`, kernels antigos ou contedores restringidos caen a `epoll`. Dous bucles comparten o mesmo conxunto de tipos públicos; `LinuxDriver` e cada mango son enum de backend en tempo de compilación, sen que a capa de protocolo necesite coñecer a implementación real.

As peticións de kernel de tipo completamento manteñen o buffer e o estado do descritor ata que rematan; os fíos de sistema xerais non pertencen a ningún anel. `hio_linux` fixa as instancias de anel, os franxos en voo e as pools de buffer nun único núcleo de traballo, e só comparte entre fíos o mango de despertamento `LinuxWake`; o despertamento usa prioritariamente unha bandexa atómica compartida de estado desperto, e os núcleos de traballo do mesmo proceso poden entregar eventos de completamento directamente a través do anel de mensaxes.

## Características principais

- Adaptación automática de dual backend: `LinuxBackend` distingue entre automático, `io_uring` forzado e `epoll` forzado; o modo automático garda a conclusión da detección nunha caché de tres estados a nivel de proceso (descoñecido, dispoñible, non dispoñible). Cando é descoñecido, consulta primeiro `io_uring_disabled` antes de crear o anel de facto; se ten éxito, regístrase como dispoñible, se se rexeita por capacidade, regístrase como non dispoñible; cando é dispoñible, créase o anel directamente, se se desactiva en tempo de execución, cámbiase a non dispoñible; cando é non dispoñible, úsase `epoll` directamente. Unha escasez de recursos transitoria só fai caer o backend, non altera a caché.
- Fallo implica retroceso: cando `io_uring_setup` devolve `ENOSYS`, `EPERM`, `EACCES` ou `EINVAL`, regístrase como permanentemente non dispoñible e móse a `epoll`; os sistemas con `io_uring_disabled=2` non se detectan. Os erros restantes, excepto a escasez transitoria, lánzanse tal cal e non se cachéan.
- Os mangos dan erro inmediato entre backends: entregar un socket ou ficheiro do bucle `epoll` ao conductor `io_uring` produce `InvalidInput`, sen tocar descritores que non pertencen a ese bucle.
- Interface de kernel sen envoltorio: os elementos da cola de submisión, os elementos da cola de finalización e as cabeceiras de anel compartidas mapéanse byte a byte segundo a ABI do kernel, validados por asercións de tamaño e desprazamento en tempo de compilación, sen pasar por bibliotecas de envoltorio de terceiros.
- Negociación progresiva de características: a inicialización do anel retrocede os indicadores `EINVAL` segundo o grao de soporte da versión do kernel; tanto a sondaxe de códigos de operación como o rexistro de descritores de anel actívanse con esforzo e, cando faltan, volven á ruta xenérica.
- Espertar híbrido entre núcleos: `LinuxWake` mantén a bandeira de espertar, `eventfd` e o descritor do anel destino; se o núcleo destino non está durmido non se dispara ningunha chamada ao sistema, e entre núcleos de traballo dáse prioridade á entrega de cero handles `IORING_OP_MSG_RING`, mentres que os fíos normais retroceden a `eventfd`.
- Cancelacións asíncronas e recollida de orfos: cando se descarta o estado en voo de `OpFuture`, este transfire a propiedade do buffer ao contexto do slot e encola unha cancelación asíncrona; despois de que o kernel retorne con atraso, libéranse o buffer, o bloque prestado do anel de buffers ou o novo descritor recibido.
- Espera cun único envío: a sondaxe de espertar e os envíos aparcados entran no kernel coa mesma `submit_and_wait(1, ...)`; as roldas de espera xa non requiren unha chamada ao sistema adicional para o envío。
- Reutilización de búferes temporais: a apertura de rutas curtas e as operacións pequenas de dispersión e recollida comparten o `ScratchPool` do controlador; os búferes de rutas e as táboas `iovec` reutilízanse entre roldas e, en repouso, a recuperación limítase segundo o límite de retención。
- Busca única de posicións: os eventos de finalización usan unha única chamada a `get_checked_mut` para validar a xeración e obter a posición á vez; as finalizacións correspondentes a posicións xa liberadas ou obsoletas descártanse directamente, sen repetir a busca na táboa。
- Destrución sincrónica: `LinuxFile` e `LinuxSock` comparten un `Rc<OwnedFd>` de fío único e cada operación en curso conserva un clon; `Drop` cancela e libera de forma segura no fío chamante mediante os `file_drop` / `sock_drop` predeterminados, sen poñer tarefas na cola。
- Recuperación condicional en repouso: `has_dirty_reclaim` só se establece en verdadeiro cando o slab contén páxinas recuperables, hai un hook de recuperación rexistrado ou os búferes aparcados superan o límite de retención; así, o bucle inactivo pode bloquearse indefinidamente sen espera activa。
- Cortes de funcións ortogonais: `uring`, `poll` e `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` compílanse cada un con control de porta independente; os obxectivos non-Linux compílense como biblioteca baleira, garantindo que o espazo de traballo superior poida completar a comprobación transplataforma.
- Detección de hardware e entorno: a detección de topoloxía compartida le durante a mesma pasada a `cpu_capacity` de cada CPU permitida; a instantánea fornece directamente a clasificación final Perf/Eff (a lista de `/sys/devices/cpu_atom/cpus` e os valores extremos de `cpu_capacity`; se non hai información de ningunha das dúas, considérase Perf); o módulo `tune` percorre a cadea de ascendentes de `cpu.max` do cgroup v2 deste proceso (ou, en v1, `cpu.cfs_quota_us` baixo as montaxes `cpu,cpuacct`) para determinar a cota de CPU, e detecta o modo de baixo consumo a partir dos niveis da plataforma ACPI ou do estado da batería; `ProfileEnv` é montado polo construtor de execución de `hio` e só transporta o tamaño básico de páxina e a configuración preestablecida, mentres que a cota, o modo de baixo consumo e a instantánea de topoloxía incorpóranse ao derivar `HardwareProfile`. `probe_eff_cpu_li` fornece dentro da mesma detección a lista de núcleos efficientes enerxeticamente; `confine_eff_cpu` limita os workers bloqueantes a ese conxunto; `bind_local_numa` establece `MPOL_PREFERRED` no nodo NUMA do primeiro núcleo permitido, mentres que os chamadores que xa posúen a topoloxía pasan a usar `bind_local_numa_node` para especificar directamente o nodo; se o kernel non o admite, faltan permisos ou o nodo está fóra de rango, devólvese `false` sen fallar.
- Primitivas Linux compartidas: a topoloxía, o reloxo, o motor de sinais, o escaneo de directorios por lotes, a xeración de procesos, a memoria compartida, a monitorización de ficheiros e o TLS de kernel están implementados centralmente en [hio_linux_sys](https://docs.rs/hio_linux_sys); este crate só fai a ligadura do contrato e a reexportación.

## Portas de características

- Funcionalidades predeterminadas (`uring`, `poll`): poden escollerse dous backends
- `uring` (activando tamén `hio_uring`): bucle de completado de `io_uring` e constantes de códigos de operación do bucle bruto de `hio_uring`
- `poll` (activando tamén `hio_epoll`): bucle de elementos listos de `epoll`
- `net` (activando tamén `hio_posix/net` e `net` nos dous backends): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` e `LinuxManagedBufRaw` compartidos polos dous backends; táboa de ranuras de ficheiros fixas de `io_uring`
- `tcp` (activando tamén `net`, `hio_posix/tcp` e `tcp` nos dous backends): `TcpDriver`; recepción de paquetes xestionada polo bucle de búferes de `io_uring` (incluída a reposición por `ENOBUFS`) e `SEND_ZC`; envío e recepción activados polos elementos listos de `epoll`
- `ktls` (activando tamén `hio_linux_sys/ktls`): instalación de claves mediante `SOL_TLS` / `TCP_ULP`; cando tamén se activa `tcp`, `LinuxSock` implementa `AsKtlsFd`; unha vez activada esta funcionalidade, `ktls_supported` informa do resultado da detección e `install_ktls` instala as claves de envío e recepción a través de `install_ktls_stream`
- `udp` (activando tamén `net`, `hio_posix/udp` e `udp` nos dous backends): `UdpDriver`, envío e recepción por lotes, `set_ttl` / `dont_frag_ok` e ruta rápida non bloqueante para ráfagas; `io_uring` inclúe ademais agregación mediante segmentación GSO/GRO
- `uds` (activando tamén `net`, `hio_posix/uds` e `uds` nos dous backends): implementación de `UdsDriver`, creación asíncrona de conexións e envío/recepción mediante rutas `AF_UNIX` e sockets abstractos
- `fs` (activando tamén `hio_posix/fs`, `hio_linux_sys/fs` e `fs` nos dous backends): `LinuxFile`, lectura e escritura en puntos fixos mediante `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, preasignación e xestión de directorios
- `signal` (activando tamén `hio_posix/signal`, `hio_linux_sys/signal` e `signal` nos dous backends): `SignalDriver` e `LinuxSignal`; os dous backends comparten o manexador `sigaction` e as ranuras dos descritores de activación
- `shm` (activando tamén `hio_linux_sys/shm` e `shm` nos dous backends): `ShmDriver` e `LinuxShm`
- `proc` (activando tamén `hio_linux_sys/proc` e `proc` nos dous backends): `ProcSpawnDriver`, `proc_spawn` e `proc_kill`
- `tty` (activando tamén `hio_posix/tty` e `tty` nos dous backends): `TtyDriver` e `PosixRawGuard`
- `watch` (activando tamén `hio_linux_sys/watch` e `watch` nos dous backends): `WatchDriver`, monitorización de directorios, espera á saída de procesos, espera por descritores brutos e `LinuxMountWatch` / `LinuxMountWatchHandle`

Necesítase polo menos `uring` ou `poll`, doutro xeito a compilación do obxectivo Linux fallará. Cando `fs` e `tcp` están activos xuntos, `LinuxDriver` implementa ademais `SendFileDriver`: `io_uring` usa `splice` do pool de tubos, `epoll` usa `sendfile`.

## Estrutura de ficheiros

Este crate só mantén a selección de backend e a capa de mangos portátiles; as implementaciones dos dous bucles de eventos están nos seus respectivos crates de backend.

- `src/lib.rs`: organización de módulos, portas de características e exportacións públicas da raíz do crate.
- `src/tune.rs`: tipo de núcleo P/E e lista de núcleos de eficiencia, cota de CPU de cgroup, estado de baixo consumo e detección de ligadura local de NUMA.
- `src/select/mod.rs`: selección de `LinuxBackend`, detección única, reenvío contractual de `LinuxDriver` / `LinuxWake` / `LinuxPlatform` e dos distintos enumerados de manexas; macros declarativas como `forward!`, `forward_pair!` e `forward_async_triple!` xeran as implementacións de reenvío segundo a variante.
- `src/select/cache.rs`: caché de tres estados a nivel de proceso sobre a dispoñibilidade de `io_uring` (descoñecido, dispoñible, non dispoñible); todos os núcleos de traballo comparten o resultado da mesma detección.
- `src/select/fut.rs`: envía directamente os futures segundo o backend, sen envolver unha capa adicional de corutinas, o que evita unha pasada de sondeo extra e unha máquina de estados duplicada.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` compartidos polos dous backends, así como a instalación de `AsKtlsFd` por chave en `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: reenvían os contratos de cada conductor ao `io_uring` ou `epoll` segundo o backend actual.
- A topoloxía, o reloxo, o motor de sinais, o escaneo por lotes de directorios, a derivación de procesos, a memoria compartida, a vixilancia de ficheiros e o TLS do kernel son implementados por hio_linux_sys; a raíz do crate só reexporta `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` e a interface kTLS.
- A implementación de tipo completamento de `io_uring` (ABI de kernel, anel, cancelamento, despertamento, sockets, anel de buffer e primitivas de ficheiro) está en [hio_uring](https://docs.rs/hio_uring).
- A implementación de tipo listaxe de `epoll` está en [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demostración de espertar entre fíos, operacións baleiras asíncronas e devolución de buffers por tempo de espera.

## Uso e interface

O seguinte exemplo completo e executable corresponde a `examples/wake_cancel.rs`:

```rust
//! Despertamento mixto, operación nula asíncrona e devolución de buffer con tempo de espera nun único bucle de eventos Linux.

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

  /// Bucle io_uring.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Demostración de execución.
  pub fn run() -> io::Result<()> {
    // As operacións nulas crús e os franxos de tempo de espera só existen no backend de tipo completamento.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Os fíos de sistema xerais non teñen un anel, polo que só poden incrementar o contador de eventos.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // A operación nula asíncrona complétaase no mesmo bucle.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // O tempo de espera mantén o buffer activo; ao expirar, devólvese tal cal.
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

- `LinuxBackend::Auto` fai detección automática por defecto: a variable de entorno `HIO_LINUX_BACKEND` ten prioridade, a continuación léese `/proc/sys/kernel/io_uring_disabled`, e por último vérficase cunha chamada real a `io_uring_setup`; o anel establecido con éxito úsase directamente, sen crear un anel de detección adicional.
- `HIO_LINUX_BACKEND` acepta `auto`, `uring`, `io_uring`, `epoll` e `poll`; outros valores devolven `InvalidInput`.
- `LinuxDriver::with_backend` permite forzar explicitamente o backend; se se pide un backend non compilado, devólvese `Unsupported`.
- `LinuxDriver::backend` devolve o `IoUring` ou `Epoll` realmente en uso.
- `LinuxPlatform::new_driver` equivale a `LinuxDriver::new`, usando o modo automático.

### Controlador básico e espertar entre núcleos

- `LinuxPlatform` implementa `Platform`; mediante `new_driver` crea un `Rc<LinuxDriver>` ligado ao fío actual e un `LinuxWake` que se pode transmitir entre fíos.
- `LinuxDriver` implementa `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) e ofrece `cfg`, `live_slot_cnt`, `as_uring` e `as_epoll`. Os métodos de completamento e de observación do bucle (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) pertencen ao bucle concreto e invócanse tras obter `UringDriver` mediante `as_uring()`.
- `LinuxWake` implementa `RemoteWake`; `wake` está dispoñible para fíos xerais, e `wake_from_core` usa prioritariamente a entrega directa a través do anel de mensaxes cando o fío que chama ten o conductor e ambos os extremos son `io_uring`, en caso contrario retrocede a `eventfd`.

### Sondaxe de topoloxía e reloxo

- `LinuxTopo` implementa `Topology`, le as CPU do sistema, os nodos NUMA, os grupos de hyperthreading e as restricións de cpuset/cgroup, e fornece vinculación de afinidade de núcleos.
- `LinuxClock` implementa `Clock`; `mono_now_ns` devolve unha marca temporal monotónica en nanosegundos.
- `platform::IS_NATIVE` indica se a compilación actual está dirixida á plataforma Linux.

### Sockets xenéricos e táboa de ficheiros fixos

Cómpre activar a característica `net`.

- `UnboundSock` encapsula o descritor de socket subxacente aínda non ligado a un bucle de eventos concreto (implementa `AsRawFd` e `AsFd`; `domain` / `sock_type` amosan a familia e o tipo de protocolo), e pódese migrar ao núcleo obxectivo mediante `sock_adopt`.
- `LinuxSock` consta de variantes de `io_uring` ou `epoll` e fornece `raw_fd`, `domain`, `sock_type` e `detach_fd`; a variante `io_uring` ten ademais o índice de frango de ficheiro fixo `fixed_idx`, que se desregistra automaticamente ao despoñarse da propiedade e pecha o descritor.
- `LinuxBufPool`, `LinuxManagedBuf` e `LinuxManagedBufRaw` proporcionan búferes de recepción xestionados por arenaxes de páxinas, permiten observar `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` e `mapped_byte_cnt`, e poden reservar directamente un búfer mediante `alloc` (devolvendo un `IoResult`). Cando tamén se activa `tcp`, a variante de `io_uring` dispón adicionalmente de `pbuf_active`, `pbuf_inc` e `enobuf_cnt`; as tres observacións devolven `None` no conxunto de búferes de `epoll` (os backends de tipo listo non dispoñen dun anel de búferes proporcionado), mentres que o conxunto de búferes de completamento sempre devolve un valor concreto. A variante de `epoll` reserva búferes segundo sexa necesario, a partir das indicacións de bytes do kernel.
- Os dous backends de `LinuxDriver` implementan `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` por defecto); a observación da taula de ficheiros fixos (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) devolve cero baixo `epoll`.

### Transporte TCP e cifrado do kernel

- Despois de activar a característica `tcp`, `LinuxDriver` implementa `TcpDriver`, que abrangue `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (con soporte de conexión TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- Cando se activan simultaneamente `tcp` e `ktls`, estráense `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, as constantes `TLS_TX`/`TLS_RX` e `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, así como `TLS_CIPHER_*` e a serie de estruturas `TlsCryptoInfo`. A implementación `AsKtlsFd` de `LinuxSock` informa mediante `ktls_supported` do resultado almacenado en caché de `probe_kernel_tls`, e `install_ktls` inxecta as claves de envío e recepción despois de que `install_ktls_stream` rexeite os descritores que non sexan de fluxo.

### Procesamento por lotes e agregación de segmentos UDP

Cómpre activar a característica `udp`.

- `LinuxDriver` implementa `UdpDriver`, que inclúe configuración síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), recepción e envío asíncronos de paquetes individuais e por lotes (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), así como rutas rápidas non bloqueantes (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- O límite superior dun lote vén determinado pola súa capacidade; o límite superior da carga útil dun paquete GSO converge segundo a familia de protocolos ata os 65507 bytes de IPv4 ou os 65487 bytes de IPv6 nativo (se a comprobación de `gso_max_seg` falla ou se realiza unha degradación, devólvese 1). Cando o kernel non admite `UDP_SEGMENT` ou se produce un erro por exceder o límite, os paquetes divídense automaticamente ou cámbiase á ruta de envío mediante `sendmmsg`.

### Sockets de dominio Unix

Cómpre activar a característica `uds`.

- `LinuxDriver` implementa `UdsDriver`, que fornece `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`, con soporte para sockets de camiño e do espazo de nomes abstracto.

### Operacións de ficheiro e envío cero-copia

- Coa función `fs` activa, expórtase `LinuxFile` (`raw_fd` e `AsRawFd`); `LinuxDriver` implementa `FsDriver`, `Cap::direct_io` é verdadeiro, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (baixo `io_uring`, `SyncMode::Data` e `SyncMode::Barrier` usan `IORING_FSYNC_DATASYNC`; baixo `epoll`, corresponde a `fdatasync`; `SyncMode::Full` usa `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` por defecto, así como `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Cando `fs` e `tcp` están activos xuntos, `LinuxDriver` implementa `SendFileDriver::send_file_raw`: `io_uring` garde tubos emparellados no interior do núcleo e traslada asíncronamente intervalos de ficheiro ao socket de fluxo mediante `splice`; `epoll` usa `sendfile(2)` para completar o mesmo envío sen copia.
- `io_uring` soporta buffers fixos: `register_buf_li` rexistra `IORING_REGISTER_BUFFERS` cunha lista de `IoSliceRaw`; `file_read_fixed_at` e `file_write_fixed_at` operan por índice de frango mediante `READ_FIXED` / `WRITE_FIXED`, evitando o custo de peche de páxinas en cada transferencia; `unregister_buf_li` desregistra, e tamén se desregistra automaticamente ao destruír o conductor antes de pechar o anel.
- `register_buf_li` é un método `unsafe`: durante a rexistro, o enderezo e a lonxitude do buffer deben manterse válidos, sen poder ser liberados nin reasignados. O backend `epoll` non ten taula de buffers fixos; a rexistro devolve `Unsupported` e a desrexistro é unha operación nula.

### Compilación cruzada non Linux

Nos obxectivos non-Linux non se exportan tipos de conductor, rede nin ficheiro; o corpo do crate está baleiro, garantindo que o espazo de traballo superior poida completar a compilación e a comprobación transplataforma en entornos como macOS, Windows, etc.

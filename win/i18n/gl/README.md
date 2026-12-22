[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

O backend de Windows do tempo de execución de hio, dirixido á ferramenta MSVC, implementado directamente sobre ports de completamento e `IoRing` de Windows 11; ofrece ao bucle de execución de un único núcleo a topoloxía de grupos de procesadores, o despertado entre fíos, TCP, UDP, sockets de dominio Unix e operacións básicas de ficheiros.

Os ports de completamento de Windows non distinguen tipos de eventos; unha soa espera pode recoller varios rexistros de completamento á vez. `hio_win` crea un port privado con paralelismo 1 para cada bucle, converxendo o envío, a recollida e o despertado no mesmo fío; cando hai máis de 64 procesadores lóxicos, a afinidade codifícase por grupo de procesadores. A capa de ficheiros en Windows 11 inxerta os eventos de completamento de `IoRing` no mesmo port mediante `NtAssociateWaitCompletionPacket`; nos núcleos antigos ou en operacións non soportadas re cútrese a Overlapped.

## Características principais

- Grupos de procesadores múltiples: `WinTopo` le os núcleos, os nodos NUMA e a afinidade de grupo mediante `GetLogicalProcessorInformationEx`, e filtra os procesadores non dispoñibles para o proceso con `GetProcessGroupAffinity`; a identificación da CPU codifícase como `número de grupo << 6 | posición no grupo`, e ao asignar un fío invócase `SetThreadGroupAffinity`.
- Slots de completamento sen asignacións: cada operación en curso ocupa un slot de 64 bytes aliñado a liña de caché, cuxos primeiros 32 bytes cubren exactamente un `OVERLAPPED` de 64 bits; o enderezo que devolve o núcleo é o enderezo do slot; un caché de enderezos base de páxinas de 4 KB resolve os enderezos de volta ao slot, e os enderezos estranxeiros ou obsoletos descártanse directamente sen dereferenciar. Unha soa chamada a `GetQueuedCompletionStatusEx` pode recoller un máximo de 256 rexistros.
- Despertado sen chamadas ao sistema: `WinWake` coordina o remitente e o bucle obxectivo mediante unha bandeira compartida de tres estados (en execución, notificado, ocioso); cando o bucle obxectivo está a funcionar ou xa ten un aviso pendente, só se modifica a bandeira atómica; só cando o obxectivo xa está ocioso se emite un rexistro de despertado con `PostQueuedCompletionStatus`.
- Resolución perezosa de ponteiros estendidos: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg` e `WSASendMsg` consultanse unha vez por familia de enderezos en cada bucle e cachéanse os resultados; as fallas tamén se cachéan. Na inicialización, sondéanse as familias de enderezos con `XP1_IFS_HANDLES`; cando están soportadas, establécense `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` e `FILE_SKIP_SET_EVENT_ON_HANDLE`, e os completamentos síncronos non emiten rexistros.
- Receptación xestionada: `tcp_recv_managed` espera primeiro a que haxa datos dispoñibles cun `WSARecv` de cero bytes, sen ocupar buffer; despois le a cantidade de bytes dispoñibles con `FIONREAD`, empréstase a clase de tamaño máis próxima segundo a pista e le o conxunto nunha soa operación.
- Segmentación e agrupación UDP: `UDP_SEND_MSG_SIZE` ofrece segmentación no lado do envío (USO), con un máximo de 512 segmentos por operación; o límite de carga é 65507 bytes para IPv4 e 65487 bytes para IPv6; `UDP_RECV_MAX_COALESCED_SIZE` activa a agrupación no lado da recepción (URO); `UDP_COALESCED_INFO` e a clase de tráfico decódfanse desde os buffers de control de `WSAMSG` con validación de límites. Ao adoptar un socket, pégase a notificación de erros de porta non alcanzable ICMP mediante `SIO_UDP_CONNRESET`.
- Sockets de dominio Unix: sockets en fluxo `AF_UNIX` desde Windows 10; a ruta codifícase en UTF-8 e remátase con NUL; réchanse rutas baleiras, nomes abstractos, NUL internos e rutas en exceso. O cliente agrupa un enderezo baleiro de tres bytes antes de conectar. Con `WSAEADDRINUSE`, só se elimina o ficheiro de socket obsoleto cando segue a ser un punto de reanálise e a conexión de proba devolve `WSAECONNREFUSED`.
- Operacións básicas de ficheiros e directorios: `IoRing` en Windows 11 asume lecturas e escrituras posicionadas e refrescos; as escrituras en modo de engadido, as operacións de metadatos e os núcleos antigos van por Overlapped; as chamadas bloqueantes como apertura con tempo de espera, cambio de lonxitude e enumeración de directorios délanse a `FsOffload`, un fío único que se inicia no primeiro uso. `TransmitFile` envía intervalos de ficheiro ao socket, cun máximo de 0x7FFF_FFFE bytes por operación.

## Gate de características

| Nome da característica | Actívase xunto | Nova capacidade                                                                                     |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Característica baleira por defecto | Ningunha | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net`      | Ningunha | Implementacións de `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf` e `NetDriver`            |
| `tcp`      | `net`    | Implementación de `TcpDriver`, conexión con `AcceptEx`/`ConnectEx`, I/O vectorial, receptación xestionada |
| `udp`      | `net`    | Implementación de `UdpDriver`, I/O por lotes de 64 paquetes, USO/URO, ECN                           |
| `uds`      | `net`    | Implementación de `UdsDriver`, codificación de rutas `AF_UNIX` e recuperación de rutas obsoletas    |
| `fs`       | Ningunha | `WinFile`, `IoRingSummary`, implementación de `FsDriver`, detección de `IoRing` e `FsOffload`      |
| `signal`   | Ningunha | `WinSignal`, implementación de `SignalDriver`, `simulate_ctrl_event`                               |

Cando se activan `fs` e `tcp` á vez, `WinDriver` implementa tamén `SendFileDriver` e ofrece `send_file_handle` e `send_file_raw`, usando `TransmitFile` para a transferencia de ficheiros ao socket.

## Estructura de ficheiros

- `src/lib.rs`: organización de módulos, control de características e exportación pública na raíz do crate.
- `src/error.rs`: `WinError` e a conversión a `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, táboa de slots, caché de enderezos de páxina e recollida do port de completamento.
- `src/topo.rs`: `WinTopo`, detección de grupos de procesadores e NUMA, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: bandeira compartida de tres estados e despertado mediante `PostQueuedCompletionStatus`, implementación de `WinWake`.
- `src/ioring.rs`: carga dinámica de `IoRing`, `IoRingBridge`, `IoRingSummary` e asociación de paquetes de espera de completamento.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, caché de extensións Winsock e codificación de enderezos.
- `src/tcp.rs`: implementación de `TcpDriver`, `AcceptEx`/`ConnectEx`, I/O vectorial, receptación xestionada e `TransmitFile`.
- `src/udp.rs`: implementación de `UdpDriver`, I/O por lotes, mensaxes de control USO/URO e retroceso por paquete.
- `src/uds.rs`: implementación de `UdsDriver`, codificación de enderezos locais e recuperación de rutas obsoletas.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` e operacións básicas de ficheiros Overlapped.
- `src/signal.rs`: suscripción a eventos de consola e `WinSignal`.
- `examples/wake_cancel.rs`: demostración de despertado entre fíos, esvaramento auxiliar, envío provisional e recuperación de elementos ociosos.

## Uso e interface

O seguinte exemplo completo e executable corresponde a `examples/wake_cancel.rs`:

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

### Driver básico e despertado entre fíos

- `WinPlatform` implementa `Platform`; `probe_topo` devolve `WinTopo`; `new_driver` crea un `Rc<WinDriver>` vinculado ao fío actual e un `WinWake` que pode pasarse entre fíos; `WinDriver::new` é unha alternativa equivalente.
- `WinDriver` implementa `IoDriver`: `flush_submit` esvira primeiro as fontes auxiliares e as entregas de sinais; cando está activo `fs`, tamén esvira a cola anular; `submit_wait(None)` agarda até un completamento, un despertado ou un sinal; `Some(d)` limita a duración da espera; unha duración de cero fai unha única recollida non bloqueante; `reclaim_idle` recupera páxinas de slots ociosos, cargas órfans e ganchos obsoletos; tamén ofrece `has_dirty_reclaim`, `raw_poll_handle` e `local_wake`.
- `WinDriver` inclúe `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` e `nop_with_buf`; ao activar `net` ofrece `wsa_ext_query_cnt`.
- `AuxDrain::drain` devolve o número de entradas procesadas nesta pasada. `submit_wait` esvira as fontes rexistradas unha vez antes de entrar no núcleo e outra ao volver, de xeito que as entradas empuradas polo fío principal non precisan esperar un temporizador, mentres que as empuradas por outros fíos chegan coa onda de despertado.
- `WinWake` implementa `RemoteWake`; `wake` pódese chamar desde calquera fío. Cando o mango está pechado, a chamada convértese nunha operación baleira; cando o bucle obxectivo está a funcionar ou xa ten un aviso pendente, só se modifica a bandeira compartida; só cando está ocioso se emite un rexistro de despertado. `post_cnt` conta as entregas que realmente chegan ao núcleo.

### Detección de topoloxía e reloxo

- `WinTopo` implementa `Topology`; le os núcleos, os nodos NUMA e os grupos de procesadores, filtra segundo os grupos dispoñibles para o proceso e ordena `allowed_cpu_li` por nodo, núcleo físico e número. `pin_current` vincula o fío actual mediante afinidade de grupo; `pin_verify` le de novo o número de grupo e a máscara para validar.
- `WinClock` implementa `Clock`; `now_ns` e `mono_now_ns` leen o contador de rendemento; a frecuencia lésese e cachéase só na primeira consulta; a conversión usa un valor intermedio de 128 bits para evitar desbordamentos.
- O módulo `platform` só existe en compilacións de Windows; `IS_NATIVE` é sempre verdadeiro.

### Sockets xerais e buffers

Requiere a característica `net` activada.

- `UnboundSock` encapsula un descriptor que aínda non está asignado a ningún bucle; implementa `AsRawSocket` e `AsSocket`; pode consultarse a familia de protocolos e o tipo con `domain` e `sock_type`, e pódese transferir por valor entre fíos.
- `WinSock` é un socket xa adoptado por un bucle; ofrece `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` e `is_bound`; implementa `AsRawSocket`; ao activar `tcp` tamén implementa `AsKtlsFd`. Na destrución, primeiro cancélase todas as operacións en curso do mango e despois péchase o descriptor.
- `WinBufPool` ofrece `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` e `mapped_byte_cnt`; `WinManagedBuf` ofrece `len`, `cap`, `is_empty`, `class` e `as_slice`, e implementa `Deref<[u8]>` e `AsRef<[u8]>`.
- `WinDriver` implementa `NetDriver` e ofrece `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` e `sock_close`. Todos os sockets ábrense en modo solapado e non heredable e establécense en non bloqueante; ao adoptar, vínculanse ao port do bucle actual e aplícanse a reutilización de enderezos, `TCP_NODELAY`, os buffers de envío e recepción e `IPV6_V6ONLY` segundo `SockCfg`.

### Transmisión TCP

- Ao activar `tcp`, `WinDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- `tcp_accept_unbound` acepta con `AcceptEx`; o novo descriptor ábrese fóra do port, polo que pode transferirse a outro núcleo antes de adoptar; `tcp_connect` e `tcp_connect_with` establecen a conexión con `ConnectEx`, sendo o último capaz de enviar o primeiro paquete co aperto de mans.
- O I/O vectorial usa ata 16 `WSABUF` enliñado; ao superalos, móvense ao montón; `tcp_send_zc` equivale a `tcp_send`, xa que o envío solapado non replica máis os buffers do chamador.
- `tcp_recv_managed` espera a lecturas dispoñibles cun `WSARecv` de cero bytes; despois de ler `FIONREAD`, empréstase o bloque do pool de menor tamaño segundo a pista; se outros lectores se levan os datos, devólvese o bloque ao pool e repítese a espera.
- Cando están activas `fs` e `tcp` á vez, `WinDriver::send_file_handle` e `SendFileDriver::send_file_raw` usan `TransmitFile` para a transferencia por bloques, cun máximo de 0x7FFF_FFFE bytes por bloque; cando o ficheiro remata antes, devólvese o número de bytes enviados.

### Lotes e segmentación UDP

Requiere a característica `udp` activada.

- `WinDriver` implementa `UdpDriver` e inclúe configuración síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), I/O asíncrono por paquete individual e por lotes (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) e camiños rápidos non bloqueantes (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Un lote ten un máximo de 64 datagramas; o envío segmentado acepta ata 512 segmentos. `gso_max_seg` le `UDP_SEND_MSG_SIZE` para determinar se o provedor soporta USO; cando está soportado devolve todo o orzamento de carga, senón devolve 1; os erros por falta de soporte de segmentación ou por exceder o límite rétroceden automaticamente ao envío por paquete.
- `set_gro` activa/desactiva a agrupación de recepción con `UDP_RECV_MAX_COALESCED_SIZE`; os provedores nos que non está dispoñible ignoran esta axuste. Os buffers de control das mensaxes de recepción validanse entrada a entrada por lonxitude e desprazamento; se están truncados ou danados, detense a decodificación.
- `set_tos_ecn` escribe `IP_TOS` para IPv4 e `IPV6_TCLASS` para IPv6; no lado da recepción, os dous bits menos significativos da clase de tráfico anexada por `IP_RECVTOS` ou `IPV6_RECVTCLASS` constitúen o punto de código ECN.
- Os sockets de datagramas adoptan `SIO_UDP_CONNRESET = FALSE` para impedir que os erros de porta non alcanzable ICMP se manifesten como `WSAECONNRESET` en recepcións seguintes; actívase `IP_RECVTOS` á vez, e para IPv6 adicionalmente `IPV6_RECVTCLASS` e `IP_RECVTOS`.

### Sockets de dominio Unix

Requiere a característica `uds` activada.

- `WinDriver` implementa `UdsDriver` e ofrece `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`.
- A ruta debe ser unha ruta de sistema de ficheiros codificable en UTF-8; réchanse rutas baleiras, nomes abstractos cuxo primeiro byte sexa NUL, NUL internos e lonxitudes que, xunto co NUL final, non caiban en `sun_path`.
- Windows requere que o socket obxectivo de `ConnectEx` teña un enderezo local previo, polo que o cliente agrupa primeiro un enderezo baleiro de tres bytes; `AcceptEx` reserva nunha aceptación un espazo completo para os enderezos de ambos os lados máis o excedente que documenta a especificación.
- Se `uds_bind` se encontra con `WSAEADDRINUSE`, compróbase a entrada: só se elimina o ficheiro de socket obsoleto cando segue a ser un punto de reanálise e a conexión de proba devolve `WSAECONNREFUSED`, e repítese; os supervisores activos, ficheiros normais, directorios e ligazóns simbólicas non se tocan.

### Operacións de ficheiros e envío sen copia

Requiere a característica `fs` activada.

- `WinFile` implementa `AsRawHandle` e `Debug`. O mango gárdaoase como `Rc<OwnedHandle>`; cada operación en curso ten o seu propio clon, e mesmo ao cancelarse o futuro e perderse o valor, pecha o último portador.
- `WinDriver` implementa `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, así como `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` e `fs_read_dir`.
- `file_read_at` e `file_write_at` envíanse a `IoRing` cando está dispoñible; as escrituras en modo de engadido e os mangos de ficheiro non soportados van por Overlapped; `file_sync` usa primeiro un refresco anular e, se falla, déxao a `FsOffload`; `file_set_len` e `file_alloc` fañese mediante `FileEndOfFileInfo` e `FileAllocationInfo` de `SetFileInformationByHandle`, sendo o segundo capaz de ampliar a reserva pero non reduci-la; `file_advise` non modifica datos e devolve éxito directamente.
- `overlapped_read_at` e `overlapped_write_at` forzan o camiño do port de completamento, para poder fixar as ramas de retroceso en núcleos que soportan o anel e verificalas. `fs_offload_pending_cnt` e `fs_offload_orphan_cnt` permiten observar as tarefas incompletas e as canceladas pero non recollidas.
- `FsOffload` iníciase na primeira chamada de ficheiro bloqueante; executa nun único fío as operacións de apertura, síncronización, cambio de lonxitude, preasignación, metadatos e directorios; as tarefas chegan por un canal, o resultado de completamento e un despertado devolvense ao bucle; ao saír do bucle, primeiro pégase o canal e agardase a que o fío remate.
- `ioring_info` devolve `Option<IoRingSummary>`, no cal `version`, `sq_size`, `cq_size` e `can_read`, `can_write`, `can_flush`, `can_cancel` describen o anel actual; `ioring_sentinel_cnt` e `ioring_cqe_cnt` contan os rexistros de despertado e os elementos de completamento. Se o anel non está dispoñible, todas as operacións manteñen o retroceso a Overlapped.

### Sinais de consola

Requiere a característica `signal` activada.

- `WinSignal` é un mango de suscripción a eventos de consola; `WinDriver` implementa `SignalDriver`: `signal_supported` devolve `SignalSet::SHUTDOWN`, cubrindo interrupción, saída, peche, desautorización e terminación (`CTRL_CLOSE_EVENT` mapease a `SignalKind::Close`; `SignalKind::Hangup` só o ofrece Unix, e aquí devólvese non soportado); `signal_open` valida o conxunto solicitado; `signal_next` agarda a seguinte entrega. O mango referencia débilmente o bucle ao que pertence; ao destruírse o bucle, a chamada devolve erro; usar este mango a través do driver doutro bucle réxase; `signal_close` libera a suscripción de forma idempotente. Antes de abrir un mango novo recóllese a historia de entregas; os eventos non se reemiten sobre el.

### Compilación cruzada non Windows

En obxetivos non Windows non se compilan os módulos de driver, rede, ficheiros nin sinais; só se exporta `WinError` e `From<WinError> for io::Error`, e o módulo `platform` tamén non existe. Así, o espazo de traballo de nivel superior pode completar compilacións e comprobacións multiplataforma en entornos como Linux, macOS, etc.

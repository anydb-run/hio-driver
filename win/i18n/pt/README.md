[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

Back-end Windows para o runtime hio, voltado ao conjunto de ferramentas MSVC e implementado diretamente sobre portas de conclusão e o `IoRing` do Windows 11, fornecendo topologia de grupos de processadores, despertar entre threads, TCP, UDP, sockets de domínio Unix e primitivas de arquivo a loops de execução de núcleo único.

As portas de conclusão do Windows não distinguem tipos de evento, e uma única espera pode recolher vários registros de conclusão ao mesmo tempo. O `hio_win` cria uma porta privada com simultaneidade 1 para cada loop, concentrando submissão, recolha e despertar na mesma thread; quando há mais de 64 processadores lógicos, a afinidade é codificada por grupo de processadores. No Windows 11, a camada de arquivos direciona os eventos de conclusão do `IoRing` para a mesma porta por meio de `NtAssociateWaitCompletionPacket`; kernels antigos e operações sem suporte recorrem a Overlapped.

## Principais características

- Vários grupos de processadores: o `WinTopo` lê núcleos de processador, nós NUMA e afinidade de grupo por meio de `GetLogicalProcessorInformationEx` e usa `GetProcessGroupAffinity` para filtrar processadores indisponíveis ao processo; o identificador da CPU é codificado como `组号 << 6 | 组内位`, e `SetThreadGroupAffinity` é chamado ao fixar a thread.
- Slots de conclusão sem alocação: cada operação em andamento ocupa um slot de 64 bytes alinhado à linha de cache, cujos primeiros 32 bytes cobrem exatamente um `OVERLAPPED` de 64 bits; o endereço devolvido pelo kernel é o endereço do slot. Um cache de endereços-base de páginas de 4 KB resolve o endereço de volta ao slot, e endereços externos ou expirados são descartados diretamente, sem desreferenciação. Uma chamada a `GetQueuedCompletionStatusEx` recolhe no máximo 256 registros.
- Despertar sem chamadas de sistema: o `WinWake` coordena o remetente e o loop de destino por meio de um sinalizador compartilhado de três estados — em execução, notificado e inativo; se o loop de destino estiver em execução ou já houver uma notificação pendente, apenas o sinalizador atômico é alterado. Somente quando o destino entra em inatividade, `PostQueuedCompletionStatus` é usado para postar um registro de despertar.
- Resolução preguiçosa de ponteiros de extensão: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg` e `WSASendMsg` são consultados uma vez por família de endereços em cada loop, e o resultado é armazenado em cache, inclusive em caso de falha. Durante a inicialização, `XP1_IFS_HANDLES` é usado para sondar cada família de endereços; quando há suporte, `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` e `FILE_SKIP_SET_EVENT_ON_HANDLE` são definidos, e as conclusões síncronas deixam de postar registros.
- Recepção gerenciada: `tcp_recv_managed` primeiro usa `WSARecv` com zero byte para aguardar a disponibilidade de leitura, sem ocupar buffer; em seguida, usa `FIONREAD` para obter o número de bytes legíveis, toma emprestado um bloco da classe de tamanho mais próxima com base nessa indicação e realiza uma única leitura.
- Segmentação e coalescência de UDP: `UDP_SEND_MSG_SIZE` fornece segmentação no envio (USO), com no máximo 512 segmentos por operação e carga útil limitada a 65507 bytes em IPv4 e 65487 bytes em IPv6; `UDP_RECV_MAX_COALESCED_SIZE` ativa a coalescência na recepção (URO), e `UDP_COALESCED_INFO` e a classe de tráfego são decodificados do buffer de controle de `WSAMSG` com validação de limites. Ao adotar o socket, `SIO_UDP_CONNRESET` desativa o reporte de erros ICMP de porta inacessível.
- Sockets de domínio Unix: sockets de fluxo `AF_UNIX`, disponíveis desde o Windows 10, com caminhos codificados em UTF-8 e terminados em NUL; caminhos vazios, nomes abstratos, NUL interno e caminhos excessivamente longos são rejeitados. Antes de se conectar, o cliente se vincula a um endereço vazio de três bytes. Em caso de `WSAEADDRINUSE`, somente arquivos de socket obsoletos que ainda sejam pontos de reanálise e cuja conexão de sondagem retorne `WSAECONNREFUSED` são excluídos.
- Primitivas de arquivos e diretórios: o `IoRing` do Windows 11 executa leituras e gravações posicionadas e flush; gravações de acréscimo, operações de metadados e kernels antigos usam Overlapped. Chamadas bloqueantes, como abertura de caminhos com tempo limite, alteração de tamanho e enumeração de diretórios, são delegadas ao `FsOffload` de thread única, iniciado no primeiro uso. `TransmitFile` envia um intervalo do arquivo para o socket, com limite de 0x7FFF_FFFE bytes por operação.

## Controle por recursos

| Nome do recurso | Também ativa | Novas capacidades |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Padrão (sem recursos) | Nenhum | `WinPlatform`、`WinDriver`、`WinWake`、`WinTopo`、`WinClock`、`mono_now_ns`、`AuxDrain`、`WinError` |
| `net`      | Nenhum       | Implementações de `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf` e `NetDriver`                           |
| `tcp`      | `net`    | Implementação de `TcpDriver`, estabelecimento de conexões com `AcceptEx`/`ConnectEx`, envio e recebimento vetoriais e recepção gerenciada de pacotes                                   |
| `udp`      | `net`    | Implementação de `UdpDriver`, envio e recebimento em lotes de 64 pacotes, USO/URO e ECN                                                         |
| `uds`      | `net`    | Implementação de `UdsDriver`, codificação de caminhos `AF_UNIX` e recuperação de caminhos obsoletos                                                  |
| `fs`       | Nenhum       | `WinFile`, `IoRingSummary`, implementação de `FsDriver`, detecção de `IoRing` e `FsOffload`                            |
| `signal`   | Nenhum       | `WinSignal`, implementação de `SignalDriver` e `simulate_ctrl_event`                                             |

Com `fs` e `tcp` ativados simultaneamente, o `WinDriver` também implementa `SendFileDriver` e fornece `send_file_handle` e `send_file_raw`, usando `TransmitFile` para transferir arquivos para sockets.

## Estrutura de arquivos

- `src/lib.rs`: organização dos módulos, controle por recursos e exportações públicas na raiz do crate.
- `src/error.rs`: `WinError` e conversão para `io::Error`.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, tabela de slots, cache de endereços de páginas e recolha da porta de conclusão.
- `src/topo.rs`: `WinTopo`, detecção de grupos de processadores e NUMA, `WinClock` e `mono_now_ns`.
- `src/wake.rs`: sinalizador de despertar de três estados e despertar com `PostQueuedCompletionStatus`, implementando `WinWake`.
- `src/ioring.rs`: carregamento dinâmico do `IoRing`, `IoRingBridge`, `IoRingSummary` e associação de pacotes de conclusão de espera.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, cache de extensões do Winsock e codificação de endereços.
- `src/tcp.rs`: implementação de `TcpDriver`, `AcceptEx`/`ConnectEx`, envio e recebimento vetoriais, recepção gerenciada de pacotes e `TransmitFile`.
- `src/udp.rs`: implementação de `UdpDriver`, envio e recebimento em lote, mensagens de controle USO/URO e fallback pacote a pacote.
- `src/uds.rs`: implementação de `UdsDriver`, codificação de endereços locais e recuperação de caminhos obsoletos.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` e primitivas de arquivo Overlapped.
- `src/signal.rs`: assinatura de eventos do console e `WinSignal`.
- `examples/wake_cancel.rs`: demonstração de despertar entre threads, drenagem auxiliar, submissões em espera e recuperação de recursos inativos.

## Uso e interfaces

O exemplo completo e executável a seguir corresponde a `examples/wake_cancel.rs`:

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

### Driver básico e despertar entre threads

- `WinPlatform` implementa `Platform`; `probe_topo` retorna `WinTopo`, e `new_driver` cria um `Rc<WinDriver>` vinculado à thread atual e um `WinWake` que pode ser transferido entre threads. `WinDriver::new` também pode ser usado como equivalente.
- `WinDriver` implementa `IoDriver`: `flush_submit` primeiro drena as fontes auxiliares e as entregas de sinais e, com `fs` ativado, também drena a fila do anel; `submit_wait(None)` aguarda uma conclusão, um despertar ou um sinal, `Some(d)` limita a duração da espera, e uma duração zero realiza apenas uma recolha não bloqueante; `reclaim_idle` recupera páginas de slots inativos, cargas úteis órfãs e ganchos fracos expirados. Também são fornecidos `has_dirty_reclaim`, `raw_poll_handle` e `local_wake`.
- `WinDriver` inclui `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` e `nop_with_buf`; com `net` ativado, também fornece `wsa_ext_query_cnt`.
- `AuxDrain::drain` retorna o número de entradas processadas nesta rodada. `submit_wait` drena as fontes registradas uma vez antes de entrar no kernel e outra após retornar; assim, as entradas inseridas pela thread do núcleo não precisam aguardar um temporizador, e as inseridas por outras threads chegam junto com o despertar.
- `WinWake` implementa `RemoteWake`, e `wake` pode ser chamado em qualquer thread. Depois que o handle é fechado, a chamada se torna uma operação nula; se o loop de destino estiver em execução ou já houver uma notificação pendente, apenas o sinalizador compartilhado é alterado, e um registro de despertar só é postado quando o destino está inativo. `post_cnt` conta as postagens que realmente entram no kernel.

### Detecção de topologia e relógio

- `WinTopo` implementa `Topology`, lê núcleos de processador, nós NUMA e grupos de processadores, filtra pelos grupos disponíveis ao processo e ordena `allowed_cpu_li` por nó, núcleo físico e número. `pin_current` vincula a thread atual usando afinidade de grupo, e `pin_verify` lê novamente o número do grupo e a máscara para validação.
- `WinClock` implementa `Clock`; tanto `now_ns` quanto `mono_now_ns` leem o contador de desempenho. A frequência é lida e armazenada em cache apenas na primeira consulta, e a conversão usa um valor intermediário de 128 bits para evitar estouro.
- O módulo `platform` existe apenas em compilações para Windows, e `IS_NATIVE` é sempre verdadeiro.

### Sockets e buffers genéricos

Requer o recurso `net`.

- `UnboundSock` encapsula um descritor que ainda não pertence a nenhum loop, implementa `AsRawSocket` e `AsSocket`, permite inspecionar a família de protocolos e o tipo com `domain` e `sock_type` e pode ser transferido por valor entre threads.
- `WinSock` é um socket adotado por um loop e fornece `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` e `is_bound`, além de implementar `AsRawSocket`; com `tcp` ativado, também implementa `AsKtlsFd`. Na destruição, todas as operações em andamento desse handle são canceladas antes de o descritor ser fechado.
- `WinBufPool` fornece `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` e `mapped_byte_cnt`; `WinManagedBuf` fornece `len`, `cap`, `is_empty`, `class` e `as_slice`, e implementa `Deref<[u8]>` e `AsRef<[u8]>`.
- `WinDriver` implementa `NetDriver` e fornece `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` e `sock_close`. Todos os sockets são abertos em modo sobreposto e não herdável e configurados como não bloqueantes; na adoção, são vinculados à porta deste loop, e `SockCfg` aplica reutilização de endereço, `TCP_NODELAY`, buffers de envio e recebimento e `IPV6_V6ONLY`.

### Transporte TCP

- Com o recurso `tcp` ativado, `WinDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- `tcp_accept_unbound` aceita conexões com `AcceptEx`; o novo descritor é aberto fora da porta e pode ser migrado para outro núcleo antes da adoção. `tcp_connect` e `tcp_connect_with` estabelecem conexões com `ConnectEx`, e o último envia o primeiro pacote junto com o handshake.
- O envio e o recebimento vetoriais usam até 16 `WSABUF` embutidos; acima disso, passam a usar o heap. `tcp_send_zc` é igual a `tcp_send`, pois o envio sobreposto já não copia o buffer do chamador.
- `tcp_recv_managed` usa `WSARecv` com zero byte para aguardar a disponibilidade de leitura e, após ler `FIONREAD`, toma emprestado o menor bloco de pool adequado à indicação; se os dados forem retirados por outro leitor, o bloco é devolvido ao pool e a espera recomeça.
- Com `fs` e `tcp` ativados simultaneamente, `WinDriver::send_file_handle` e `SendFileDriver::send_file_raw` transferem dados em blocos com `TransmitFile`, limitados a 0x7FFF_FFFE bytes por bloco; se o arquivo terminar antes do previsto, retornam o número de bytes enviados.

### Processamento em lote e segmentação UDP

Requer o recurso `udp`.

- `WinDriver` implementa `UdpDriver`, incluindo configuração síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), envio e recebimento assíncronos de pacotes individuais e em lote (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) e caminhos rápidos não bloqueantes (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Cada lote comporta no máximo 64 datagramas, e o envio segmentado comporta até 512 segmentos. `gso_max_seg` lê `UDP_SEND_MSG_SIZE` para determinar se o provedor oferece suporte a USO; se houver suporte, retorna todo o orçamento de carga útil, caso contrário, retorna 1. Erros por falta de suporte à segmentação ou por excesso de limite acionam automaticamente o envio pacote a pacote.
- `set_gro` usa `UDP_RECV_MAX_COALESCED_SIZE` para ativar ou desativar a coalescência na recepção; provedores sem suporte ignoram essa configuração. O buffer de controle das mensagens recebidas é validado entrada por entrada quanto a comprimento e deslocamento, e a decodificação é interrompida em caso de truncamento ou corrupção.
- `set_tos_ecn` grava em `IP_TOS` para IPv4 e em `IPV6_TCLASS` para IPv6; no receptor, os dois bits menos significativos da classe de tráfego anexada por `IP_RECVTOS` ou `IPV6_RECVTCLASS` são usados como codepoint ECN.
- Na adoção, os sockets de datagrama usam `SIO_UDP_CONNRESET = FALSE` para impedir que uma porta ICMP inacessível apareça como `WSAECONNRESET` em recepções subsequentes; `IP_RECVTOS` também é ativado e, para IPv6, `IPV6_RECVTCLASS` e `IP_RECVTOS` são ativados adicionalmente.

### Sockets de domínio Unix

Requer o recurso `uds`.

- `WinDriver` implementa `UdsDriver` e fornece `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`.
- O caminho deve ser um caminho de sistema de arquivos que possa ser codificado em UTF-8; são rejeitados caminhos vazios, nomes abstratos cujo primeiro byte seja NUL, NUL interno e comprimentos que não caibam em `sun_path`, incluindo o NUL final.
- O Windows exige que o socket de destino de `ConnectEx` já tenha um endereço local; por isso, o cliente primeiro se vincula a um endereço vazio de três bytes. A cada aceitação, `AcceptEx` reserva armazenamento completo para os endereços de ambas as extremidades, além da margem exigida pela documentação.
- Ao encontrar `WSAEADDRINUSE`, `uds_bind` verifica a entrada: somente arquivos de socket que ainda sejam pontos de reanálise e cuja conexão de sondagem retorne `WSAECONNREFUSED` são excluídos antes de uma nova tentativa; listeners ativos, arquivos comuns, diretórios e links simbólicos permanecem inalterados.

### Operações de arquivo e envio sem cópia

Requer o recurso `fs`.

- `WinFile` implementa `AsRawHandle` e `Debug`. O handle é armazenado em `Rc<OwnedHandle>`, e cada operação em andamento mantém seu próprio clone; mesmo depois de cancelar a future e descartar o valor, o último detentor ainda será responsável por fechá-lo.
- `WinDriver` implementa `FsDriver`: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat` e `file_close`, além de `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` e `fs_read_dir`.
- `file_read_at` e `file_write_at` são submetidos ao `IoRing` quando disponível; gravações de acréscimo e handles de arquivo sem suporte usam Overlapped. `file_sync` prefere o flush pelo anel e, em caso de falha, delega a operação ao `FsOffload`; `file_set_len` e `file_alloc` são realizados com `FileEndOfFileInfo` e `FileAllocationInfo` de `SetFileInformationByHandle`, e o último apenas amplia a reserva, sem reduzi-la. `file_advise` não altera os dados e retorna sucesso diretamente.
- `overlapped_read_at` e `overlapped_write_at` forçam o caminho da porta de conclusão, facilitando fixar os ramos de fallback em kernels com suporte a anéis para validação. `fs_offload_pending_cnt` e `fs_offload_orphan_cnt` permitem observar tarefas pendentes e tarefas canceladas, mas ainda não recolhidas.
- `FsOffload` é iniciado na primeira chamada bloqueante de arquivo e executa, em uma única thread, abertura, sincronização, alteração de tamanho, pré-alocação e operações de metadados e diretórios; as tarefas são entregues por um canal, e o resultado da conclusão e um despertar retornam ao loop. Ao sair, o loop primeiro fecha o canal e depois aguarda o término da thread.
- `ioring_info` retorna `Option<IoRingSummary>`, em que `version`, `sq_size`, `cq_size`, `can_read`, `can_write`, `can_flush` e `can_cancel` descrevem o anel atual; `ioring_sentinel_cnt` e `ioring_cqe_cnt` contam registros de despertar e entradas de conclusão. Quando o anel não está disponível, todas as operações mantêm o fallback para Overlapped.

### Sinais do console

Requer o recurso `signal`.

- `WinSignal` é um handle de assinatura de eventos do console, e `WinDriver` implementa `SignalDriver`: `signal_supported` retorna `SignalSet::SHUTDOWN`, abrangendo interrupção, saída, fechamento, logoff e encerramento (`CTRL_CLOSE_EVENT` é mapeado para `SignalKind::Close`; `SignalKind::Hangup` é fornecido apenas pelo Unix e aqui retorna como não suportado); `signal_open` valida o conjunto solicitado, e `signal_next` aguarda a próxima entrega. O handle mantém apenas uma referência fraca ao loop proprietário, e chamadas feitas após a destruição do loop retornam erro; usar esse handle por meio do driver de outro loop é rejeitado, e `signal_close` libera a assinatura de forma idempotente. Antes de abrir um novo handle, as entregas históricas são recolhidas, e os eventos não são reproduzidos nele.

### Compilação cruzada para plataformas não Windows

Em destinos não Windows, os módulos de driver, rede, arquivos e sinais não são compilados; apenas `WinError` e `From<WinError> for io::Error` são exportados, e o módulo `platform` também não existe. Assim, o workspace de nível superior pode realizar compilação e verificação multiplataforma em ambientes como Linux e macOS.

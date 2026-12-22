# hio_mac

Backend do macOS para o runtime hio, implementado diretamente sobre a interface `kevent64` do `kqueue`, fornecendo ao ciclo de execução em núcleo único gestão de topologia e qualidade de serviço, despertar entre threads, cache de prontidão de sockets, TCP, UDP, sockets de domínio Unix e um pool de arquivos iniciado sob demanda.

O macOS não possui `eventfd` nem permite submissão assíncrona em sockets. O `hio_mac` usa um descritor `kqueue` para sustentar o loop; submissão, colheita e despertar convergem para o mesmo caminho; arquivos regulares não podem ser impulsionados pelo `kqueue` e são delegados a threads do pool de arquivos iniciado sob demanda.

## Características principais

- Loop de eventos de único descritor: submissão, colheita e despertamento compartilham um único `kqueue`; alterações são enviadas ao kernel em lotes de 128 com leitura do recibo `EV_ERROR`, e o limite de lote de eventos é igualmente 128.
- Prontidão por disparo de borda: na primeira adoção, `EVFILT_READ` e `EVFILT_WRITE` (`EV_CLEAR`) ficam em espera, sendo registrados em lote na próxima rodada de `submit_wait`; em regime estacionário de I/O, nenhuma alteração é mais submetida; a encapsulação do handle reutiliza o `hio_reactor::Sock` do motor compartilhado, conectando-se diretamente ao cache monocore `Rc<SockReady>`, sem locks no caminho quente. Após o sucesso da submissão, o prefixo consumido escreve `set_registered(true)` diretamente, sem mais decodificar `udata` ou consultar tabelas; o overhead de marcação dos filtros de par é independente do comprimento da alteração; o prefixo consumido avança pelo cursor `change_head`, sem mais mover a cauda. Quando o prefixo é truncado no meio de um par, esse par permanece pendente e apenas o número consumido é subtraído; a liberação de um socket marca apenas a sua alteração com um túmulo e remove a entrada pendente correspondente; a cauda é compactada de uma vez na próxima submissão, sem reordenar os demais índices para cada socket.
- Liberação tardia por partição: quando um descritor é fechado com o loop ainda em empréstimo, os itens de liberação são enfileirados em grupos por loop de pertencência; cada rodada remove apenas o grupo do loop atual; itens de liberação de outros loops não participam da varredura; grupos de loops desaparecidos são liberados de forma unificada por esta thread antes da conclusão do kernel.
- Adaptação de página base e alinhamento: o buffer em lote de `getattrlistbulk` é arredondado para cima por `hio_buf::page_byte()`; o intervalo de `F_PREALLOCATE` é arredondado para fora por `hio_buf::io_align()` (página base de no mínimo 4 KiB), deixando de tratar 4 KiB como o tamanho da página do Apple Silicon.
- Despertamento entre threads: `MacWake` mantém um flag de vigília compartilhado e o `EVFILT_USER` já registrado; quando o loop de destino está ativo, apenas o flag é alterado; somente quando o alvo está inativo ou prestes a hibernar é que se entra no kernel via `NOTE_TRIGGER`.
- Posicionamento de qualidade de serviço: o `MacTopo` analisa os núcleos de desempenho e de eficiência a partir de `hw.perflevel*`; ao posicionar, define a classe de qualidade de serviço do `pthread` e anexa uma dica de afinidade de cache Mach; o loop de eventos usa `QOS_CLASS_USER_INTERACTIVE`; threads de trabalho bloqueantes podem obter `QOS_CLASS_UTILITY` via `background_worker_init`; em recusa pelo kernel, apenas a classe herdada é mantida; a classe do worker do pool de disco é auto-detectada pelo `hio_fsblock`.
- Pool de disco opcional: o `hio_fsblock::FsPool` é iniciado na primeira operação de arquivo; as threads de trabalho residem em núcleos de desempenho com `QOS_CLASS_USER_INITIATED`, evitando pagar o atraso de despertar entre clusters em picos síncronos; o núcleo e as threads de trabalho se comunicam por dois anéis de um produtor e um consumidor alinhados a 128 bytes, com slots restritos a uma linha de cache (`FsOp` ≤ 48 bytes, `SubJob` e `DoneJob` ≤ 64 bytes); caixas `OpenPath` e `IovSet` ociosas voltam ao pool para reuso.
- Destruição síncrona: o `Drop` de `MacFile` e `MacSock` libera descritores e registros de prontidão diretamente via `file_drop` / `sock_drop` padrão na thread de chamada, sem alocar tarefas e sem depender do loop em execução.
- Fatiamento ortogonal de funcionalidades: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty` e `signal` são habilitados individualmente, introduzindo as primitivas correspondentes conforme necessário.

## Controle por funcionalidade

- Funcionalidades vazias padrão: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns`, `AuxDrain`
- `net` (ativando também `hio_posix/net`, `hio_reactor/net`, `ihash` e `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf` e tabela de prontidão compartilhada de `hio_reactor`
- `tcp` (ativando também `net`, `hio_posix/tcp` e `hio_reactor/tcp`): implementação de `TcpDriver`, estabelecimento de conexão com `connectx`, envio e recebimento vetoriais e pacotes recebidos gerenciados com base nas dicas de `kevent64_s::data`
- `idle` (ativando também `tcp`, `hio_posix/idle` e `hio_slab/idle`): `IdlePoll`, um seletor `kqueue` privado e descartável para monitoramento em lote durante períodos de inatividade
- `udp` (ativando também `net`, `hio_posix/udp` e `hio_reactor/udp`): implementação de `UdpDriver`, envio e recebimento em lote, ECN de envio e recebimento e verificação do destino de sockets conectados
- `uds` (ativando também `net`, `hio_posix/uds` e `hio_reactor/uds`): `UdsDriver` e `UdsHandlePassDriver` (transferência atômica de múltiplos descritores com `SCM_RIGHTS`)
- `fs` (ativando também `hio_fsblock` e `hio_posix/fs`): `MacFile`, `FsOp`/`FsPool` de `hio_fsblock`, conjunto completo de operações assíncronas com arquivos e `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (também ativando `hio_posix/fs`, `hio_fsblock` e `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/pipes) e `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); a varredura de diretórios e da tabela de montagens é executada no pool de disco
- `shm` (também ativando `hio_posix/shm`): `ShmDriver` e `MacShm` (`shm_open` + `mmap`)
- `proc` (também ativando `hio_posix/proc`): `ProcSpawnDriver` (herança de whitelist via `posix_spawnp`, `Suspend`/`Resume`/`Kill`)
- `tty` (também ativando `hio_posix/tty`): `TtyDriver` e `MacRawGuard`
- `signal` (também ativando `hio_posix/signal`, `parking_lot` e `hio_slab`): `SignalDriver` e `MacSignal` (`EVFILT_SIGNAL`)

Quando `fs` e `tcp` são ativados simultaneamente, o `MacDriver` implementa adicionalmente `SendFileHost` e `SendFileDriver`, enviando intervalos de arquivo para sockets via `sendfile` do Darwin.

## Layout dos arquivos

- `src/lib.rs`: organização de módulos, controle por funcionalidade e exportações públicas na raiz do crate.
- `src/tune.rs`: derivação pura agnóstica de plataforma: mapeamento de classes de qualidade de serviço, arredondamento de tempo limite de espera por tick, arredondamento de intervalos de `io_align` e fallback de sondagem; testável em unidade em hosts não-Darwin.
- `src/topo.rs`: análise de topologia do `MacTopo` e posicionamento de qualidade de serviço, sondagem de página base e baixo consumo, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: implementação de despertamento `MacWake` com flag de vigília compartilhado e `EVFILT_USER`.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` e o loop de eventos `kevent64`, estado de prontidão compartilhado `ReactorInner`; a lista de estágio usa o cursor `change_head` e marcadores de tombstone para eliminar a movimentação de sockets um a um; `compact_dead_change` comprime em lote na próxima submissão; liberações e alterações de interesse de escrita entram em `hio_slab::DeferQueue`, e o registro de esvaziamento auxiliar reutiliza `hio_posix::aux`.
- `src/watch.rs`: implementação do `WatchDriver` para monitoramento de diretórios, saída de processos e descritores brutos; a tabela de slots reutiliza `hio_slab::GenSlab`, o token de monitoramento reserva o bit alto como marca de watch e handles fechados entram na fila de atraso `DeferQueue`.
- `src/net.rs`: implementação de `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`, e encaminhamento de `NetDriver` / `NetStdDriver` ao motor compartilhado.
- `src/tcp.rs`: encaminhamento do `TcpDriver`, conexão via `connectx`, implementação de `SendFileHost` (um único `sendfile`, limite `u64::MAX`) e envio scatter por `writev` em `StreamVecHost`.
- `src/udp.rs`: encaminhamento do `UdpDriver` e processamento em lote via `recvmsg_x`/`sendmsg_x` do `UdpBatchHost` com fallback pacote a pacote.
- `src/uds.rs`: encaminhamento do `UdsDriver`; endereços de domínio Unix, vínculo e recolha de caminhos obsoletos são fornecidos pelo motor compartilhado e `hio_posix::uds`.
- `src/fs.rs`: handle opaco `MacFile`, vínculo `FsBlockHost`, encaminhamento de `FsDriver` e `SendFileDriver`; `file_alloc` arredonda o intervalo a `io_align` antes de delegar ao pool de disco; pool de disco e operações de arquivo genéricas vêm de `hio_fsblock`, e utilitários de arquivo POSIX vêm de `hio_posix`.
- `src/fs_bulk.rs`: varredura em lote e leitura de informações de volume via `getattrlistbulk` no `FsBulkDirDriver`; o buffer em lote é arredondado para cima à página base.
- `src/fs_ext.rs`: leitura/escrita scatter, lock de intervalo, links e timestamps do `FsExtDriver`.
- `src/net_ext.rs`: Ajuste de sockets, *peek* não consumidor e datagramas scatter do `NetExtDriver`.
- `src/uds_pass.rs`: Passagem de múltiplos descritores via `SCM_RIGHTS` e `MAX_PASS_FD`.
- `src/mount.rs`: Instantâneo da tabela de montagens e mesclagem de diferenças com `EVFILT_FS` + `getfsstat` (reutilizando `hio_trait::diff_mount_li`; variações de capacidade restante e total não são contabilizadas como remontagem); slots de descritores reutilizam `hio_slab::GenSlab`; tamanho de bloco, capacidade total e capacidade disponível obtidos diretamente de `statfs`; o filtro é registrado antes do primeiro instantâneo; tanto o instantâneo quanto o `pathconf` são executados no pool de disco.
- `tests/unit/`: `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` e `tcp.rs` cobrem a resolução de alvos para submissão em cache, tabela de prontidão, detecção de plataforma, confirmação de sinais, liberação adiada e fechamento de descritores; testes de integração como `tests/net_ready.rs` estão no diretório raiz `tests/`.
- `examples/wake_cancel.rs`: demonstração de despertamento entre threads, drenagem auxiliar, submissão em espera e recolhimento ocioso.

## Uso e interfaces

O exemplo completo e executável a seguir corresponde a [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Despertar entre threads, esgotamento auxiliar e submissão em espera em um único loop de eventos macOS.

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

  /// Tempo permitido para o remetente operar na demonstração.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Intervalo entre dois despertos do remetente.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Limite superior de espera curta para encerrar a demonstração.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Número de itens que o produtor empurra em cada despertar.
  const ITEM_CNT: usize = 3;

  /// Fontes auxiliares esgotadas pelo loop antes e depois de cada espera.
  struct DrainHook {
    /// Número de itens empurrados pelo produtor mas ainda não liberados pelo loop.
    pending: Arc<AtomicUsize>,
    /// Número de itens liberados por este gancho durante o ciclo de vida do loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Executa a demonstração.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // O macOS não permite fixar o id da thread; ao posicionar, solicita-se a classe de qualidade de serviço do núcleo escolhido,
    // e anexa-se uma dica de afinidade de cache Mach a ele.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // O loop detém apenas referências fracas; a fonte gerencia seu próprio ciclo de vida.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Threads do sistema operacional comuns não detêm o loop; portanto, apenas incrementam a contagem de despertar,
    // e empurram trabalho para o esgotamento auxiliar.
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
    // Um despertar que chega antes do loop retornar ao estado ocioso torna a próxima rodada uma
    // varredura não bloqueante sem eventos do kernel; assim, o remetente continua despertando até colhear de fato um evento de despertar.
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

    // O build básico não mantém em espera nenhuma alteração de kernel; portanto, a descarga não submete nada.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A espera limitada retorna após o prazo do temporizador, mesmo sem conclusão.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // A recolha ociosa libera os buffers remanescentes de picos já esgotados.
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

### Driver básico e despertamento entre threads

- `MacPlatform` implementa `Platform`; `probe_topo` retorna `MacTopo`; `new_driver` cria um `Rc<MacDriver>` vinculado à thread atual e um `MacWake` passável entre threads, e aplica com máxima diligência `QOS_CLASS_USER_INTERACTIVE` à thread atual. `MacDriver::new` é um equivalente disponível; `new_with_tick` recebe diretamente a granularidade de espera.
- `MacDriver` implementa `IoDriver`, fornecendo `flush_submit`, `submit_wait`, `reclaim_idle` e `local_wake`. `submit_wait(None)` espera por conclusão, despertar ou sinal; `Some(d)` limita a duração da espera; com granularidade instalada, esperas não nulas são arredondadas para cima a essa granularidade; sem granularidade instalada ou espera nula, a duração original é mantida; timeouts superiores a `i32::MAX` segundos são truncados.
- `MacDriver` oferece ainda `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` e `register_aux_drain`. Com `net` ativo, fornece `ready_live_cnt` e `ready_seg_cnt`; com `fs` ativo, fornece `fs_pool_started` e `fs_pool`.
- `AuxDrain::drain` retorna o número de itens processados nesta rodada. `submit_wait` drena as fontes registradas uma vez antes de hibernar e uma vez após retornar, de modo que itens empurrados pela thread principal não precisam aguardar um temporizador, enquanto itens de outras threads chegam junto com o despertamento.
- `MacWake` implementa `RemoteWake`; `wake` pode ser chamado em qualquer thread. Após o encerramento do handle, a chamada se torna uma operação nula; quando o loop de destino está ativo, apenas o flag compartilhado é definido; o `EVFILT_USER` só é disparado quando o alvo está ocioso.

### Detecção de topologia e relógio

- `MacTopo` implementa `Topology`, lendo `hw.nperflevels` e `hw.perflevel{level}.logicalcpu`, `hw.perflevel{level}.physicalcpu`, designando o nível zero como núcleo de desempenho e os demais como núcleos de eficiência; na ausência dessa árvore, recorre a `hw.logicalcpu`, `hw.ncpu` e `hw.physicalcpu`.
- `pin_current` define `QOS_CLASS_USER_INTERACTIVE` ou `QOS_CLASS_UTILITY` conforme o tipo de núcleo e grava o rótulo de afinidade de cache via `thread_affinity_policy`; `pin_verify` lê de volta a política de afinidade, usando a dica de qualidade de serviço da thread atual quando o kernel não suporta consulta.
- `probe_page_byte` lê `hw.pagesize` com prioridade; em falha, faz fallback para `hio_buf::page_byte()`, e em falha adicional, 4 KiB; `probe_low_power` lê apenas `HIO_LOW_POWER` — ausência ou valor `0` resulta em `false`, evitando ativar erroneamente polling agressivo por falha de sondagem.
- `profile_env` combina página base, baixo consumo e presets em `ProfileEnv`; o macOS não possui NUMA nem cgroup, ambos mantidos desativados.
- `background_worker_init` pode ser passado diretamente a `hio_exec::BlockingCfg::with_worker_init`; na criação, o `MacDriver` usa a mesma primitiva para definir a thread atual na classe interativa. Ambos utilizam `pthread_set_qos_class_np` para definir a thread atual; em falha, apenas a classe herdada é mantida.
- `MacClock` implementa `Clock`; `now_ns` e `mono_now_ns` leem `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. O relógio é fornecido pela commpage; a amostragem não entra em chamada de sistema e permanece monótono ao longo do ciclo de vida do processo.
- O módulo `platform` existe apenas em compilações para macOS; `IS_NATIVE` é sempre verdadeiro.

### Níveis de adaptação por hardware

- O tamanho de página é determinado por `hw.pagesize`; `io_align` assume `max(4 KiB, page_byte)`; as páginas de 16 KiB da Apple Silicon, portanto, impõem simultaneamente restrições a buffers de I/O direto e intervalos de pré-alocação.
- O loop de eventos preserva por padrão a espera exata do chamador; com `new_with_tick` passando uma granularidade não nula, timeouts limitados são arredondados para cima a essa granularidade; timeout nulo ainda executa apenas uma varredura não bloqueante.
- Núcleos P/E são determinados por `hw.perflevel*`; em ausência, todos recaem para núcleos de desempenho; o loop de eventos usa a classe interativa; threads bloqueantes podem instalar a classe utilitária; a configuração pode falhar com segurança em tempo de execução; threads já vinculadas a núcleo mantêm sua classe do núcleo.
- O modo de baixo consumo é declarado pelo iniciador via `HIO_LOW_POWER` (não vazio e diferente de `0` ativa); uma vez definido, o runtime força `Interrupt` e desativa NAPI; o backend macOS não especula autonomamente o estado da bateria.

### Soquetes e buffers genéricos

Exige a funcionalidade `net` habilitada.

- `UnboundSock` encapsula um descritor ainda não alocado a um loop; implementa `AsRawFd` e `AsFd`, permite consultar a família de protocolo e o tipo via `domain` e `sock_type`, e é transferido por valor entre núcleos.
- `MacSock` é um soquete já adotado pelo loop; oferece `raw_fd`, `domain`, `sock_type` e `AsRawFd`. O tipo não pode ser propagado entre threads; na destruição, devolve o slot de prontidão.
- `MacBufPool` e `MacManagedBuf` são, respectivamente, aliases de tipo para `hio_buf::ManagedBufPool` e `ManagedBuf`, compartilhando a mesma implementação com outros backends. O pool fornece `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` e `mapped_byte_cnt`; o buffer fornece `len`, `cap`, `is_empty`, `class`, `as_slice` e implementa `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` e `SetLen`.
- `MacDriver` implementa `NetDriver` e oferece `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` e o `sock_drop` padrão. Novos descritores são uniformemente configurados como não bloqueantes, com `FD_CLOEXEC` e `SO_NOSIGPIPE`, e recebem reutilização de endereço, `TCP_NODELAY`, buffers de envio/recepção e `IPV6_V6ONLY` conforme `SockCfg`. Há também `suspend_sock` e `resume_sock`: durante a suspensão ociosa, apenas o filtro do loop principal é removido, mantendo o descritor e a entrada de prontidão; na retomada, o descritor é reanexado no local, sem nova adoção nem alocação de estado de prontidão.
- Na codificação do endereço, `sin_len` ou `sin6_len` é escrito; na decodificação, verifica-se primeiro se o comprimento cobre a família de endereço e a variante correspondente, antes de ler os campos.

### Transferência TCP e envio de arquivo

- Com `tcp` habilitado, `MacDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- `tcp_connect_with` chama `connectx` para enviar o primeiro pacote junto com o SYN; se o kernel recusar, o erro é propagado diretamente, sem nova tentativa via `connect` comum que possa sobrescrever a causa original. Após a conclusão assíncrona da conexão, `SO_ERROR` é usado para distinguir sucesso de recusa.
- O I/O vetorial usa `readv` e `writev`; até 16 `iovec` são alocados na pilha, acima disso são movidos para a heap e limitados por `IOV_MAX`. `tcp_send_zc` não possui caminho de zero-cópia no Darwin e é equivalente a `tcp_send`.
- `tcp_recv_managed` lê a dica de bytes do evento de prontidão; quando necessário, confirma com `FIONREAD` e um `MSG_PEEK`, e então empresta o bloco de pool de menor tamanho conforme a dica; se a dica for inválida, devolve o bloco do pool e volta a hibernar.
- Com `fs` e `tcp` ativados simultaneamente, `MacDriver::send_file_fd` mantém uma entrada para descritor bruto, encaminhando internamente para o esqueleto compartilhado `send_file_range`; `SendFileDriver::send_file_raw` converte o descritor de arquivo em um descriptor e utiliza a mesma entrada. A validação, a evitação de posições graváveis e a classificação de erros ocorrem em hio_reactor; este crate executa apenas um `sendfile`: envia a quantidade restante em uma única chamada (`SendFileHost::TRANSFER_MAX` é `u64::MAX`). No Darwin, mesmo em caso de `EAGAIN` ou interrupção por sinal, os bytes já avançados são retornados e usados como progresso da etapa pelo esqueleto.
- Comprimento zero retorna `Ok(0)` antes da captura: `sendfile` interpreta isso como envio até o final do arquivo. Para comprimentos maiores que zero, um deslocamento que exceda o limite de `off_t` gera `InvalidInput`; o intervalo é truncado em `off_t::MAX`, sem transbordar para um deslocamento negativo. Após cada espera, o descritor de destino é reanalisado; um descritor já fechado retorna `EBADF` antes da chamada ao kernel.

### Lote UDP e ECN

Exige a funcionalidade `udp` habilitada.

- `MacDriver` implementa `UdpDriver`, incluindo configuração síncrona (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), envio e recepção assíncronos de pacotes únicos e em lote (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) e caminhos rápidos não bloqueantes (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- O limite máximo por lote é determinado pela capacidade do lote. `recvmsg_x` e `sendmsg_x` são resolvidos uma única vez por meio de `dlsym(RTLD_DEFAULT, ...)` no primeiro uso na thread do loop correspondente, sendo armazenados em cache em unidades locais à thread; por isso, as entradas em lote não leem contadores atômicos. Se o símbolo estiver ausente ou retornar `ENOSYS`, `ENOTSUP` ou `EOPNOTSUPP`, ocorre um fallback pacote a pacote para `recvmsg` e `sendmsg`. Configurações de depuração que definem `HIO_MAC_UDP_NO_MSG_X` forçam o uso do caminho de fallback; a variável e o símbolo são lidos uma vez por thread de loop.
- `udp_send_connected` e `try_send_connected` omitem o endereço de destino em sockets já conectados, evitando que o XNU recuse com `EISCONN` um endereço explícito; `udp_recv_connected` e `try_recv_connected` omitem o endereço de origem e retornam apenas a contagem de bytes, em conformidade com a semântica de conexão do kernel.
- `MsghdrX` é declarado conforme `struct msghdr_x` do XNU; asserções em tempo de compilação fixam a cada campo do `msghdr` público, bem como o tamanho e o alinhamento gerais, na estrutura correspondente.
- No lado receptor, `IP_RECVTOS` ou `IPV6_RECVTCLASS` lê a classe de tráfego de cada pacote; os dois bits inferiores formam o código de ECN; `set_tos_ecn` escreve em `IP_TOS` e `IPV6_TCLASS` respectivamente.
- Para envio em lote em soquetes conectados, `getpeername` primeiro lê o par e compara pacote a pacote; em caso de divergência, reporta `EISCONN`, evitando que `sendmsg_x` ignore silenciosamente o endereço de destino no caminho rápido de conexão.
- `set_gro` aceita a solicitação mas não executa a agregação; `gso_max_seg` retorna 1; `udp_send_gso` trata cada segmento como datagrama independente, entregue à chamada de lote.

### Soquetes de domínio Unix

Exige a funcionalidade `uds` habilitada.

- `MacDriver` implementa `UdsDriver`, oferecendo `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`.
- O caminho deve ser um caminho de sistema de arquivos não vazio: nomes abstratos com NUL no primeiro byte são rejeitados; NUL interno ou comprimento do caminho (incluindo o NUL final) que exceda `sun_path` também geram erro; na codificação, `sun_len` é escrito com comprimento cobrindo a família de endereço, o caminho e o NUL final.
- Ao encontrar `EADDRINUSE` em `uds_bind`, um probe por datagrama conecta-se ao caminho: apenas entradas obsoletas que ainda sejam arquivos de soquete e retornem `ECONNREFUSED` são removidas e a operação retomada; listeners ativos, arquivos comuns, diretórios e links simbólicos permanecem intactos.

### Liberação adiada de descritores

- Quando os descritores de monitoramento de diretório e de montagem são destruídos enquanto ainda estão emprestados no loop, suas entradas e descritores são enviados para a fila adiada local à thread `hio_slab::DeferQueue` e fechados na próxima chamada a `submit_wait`; os descritores permanecem abertos até a conclusão do `EV_DELETE`, evitando que novos monitoramentos que reutilizem o mesmo símbolo de descritor sejam excluídos prematuramente.
- Quando `MacSignal` é destruído enquanto ainda está emprestado no loop, sua entrada e o marcador de geração são inseridos na fila adiada local à thread, sendo a liberação da entrada, o `EV_DELETE` e a decrementação da contagem global de arm completados na próxima chamada a `submit_wait`; durante o fechamento do loop, as entradas remanescentes da fila daquele loop são descartadas diretamente, pois o desligamento já realizou a liberação unificada.
- Quando a fila de liberação de sockets está vazia, a rebaixação de referência fraca e a comparação de proprietário são puladas; rodadas ociosas não incorrem mais nesse overhead.
- O `MacDirWatch` gera apenas eventos de alteração em nível de diretório (`name` vazio, zero alocações no heap); o chamador coopera com o `FsBulkDirDriver` para reescanear. O `EVFILT_VNODE` do XNU não fornece nomes de arquivos filhos; por isso, o handle não armazena o caminho nem carrega estado de snapshot. Ao assinar apenas `RENAME`, assina-se simultaneamente o `NOTE_WRITE` do diretório, de modo que a renomeação de um item dentro do diretório produz uma notificação de reescaneamento `RenameTo` com nome vazio.
- O `getfsstat` da tabela de montagens e o `pathconf` de cada ponto de montagem são totalmente delegados ao `MacDriver::fs_pool`; chamadas bloqueantes em montagens de rede ou em volumes externos suspensos não travam a thread do loop de eventos.
- A escuta de montagem registra primeiro `EVFILT_FS` em `mount_watch_open`; a primeira chamada a `mount_watch_next` apenas estabelece a linha de base. Nas rodadas seguintes, limpa-se primeiro `dirty`, depois obtém-se um novo snapshot para mesclar as diferenças, e somente se não houver alterações é que se suspende; notificações que chegam durante a criação do snapshot despertam a próxima rodada imediatamente, em vez de serem descartadas. Esperas simultâneas no mesmo handle atribuem números de snapshot na ordem de envio; snapshots antigos recuperados após um snapshot mais recente são descartados, sem retroceder a linha de base.
- As esperas de diretório registram o waker por token de espera: a primeira espera é inline; somente em caso de contenção utiliza-se preguiçosamente o `GenSlab<Waker>`. O cancelamento remove apenas o próprio registro; o evento desperta todas as esperas ativas, e `pending` continua sendo consumido por um único esperador. As slots de espera de montagem registram o `WaitSet` por esperador; esperas simultâneas e cancelamentos removem apenas o próprio registro.
- `dir_watch_close` e `mount_watch_close` verificam a posse do handle; chamadas cruzadas entre `MacDriver` retornam `InvalidInput`; handles já consumidos continuam sendo liberados pelo loop do seu dono durante a destruição.

### Operações de arquivo e pool de disco

É necessário ativar as funcionalidades `fs` ou `watch`; o escaneamento de diretórios e da tabela de montagens do `watch` reutiliza o mesmo pool de disco.

- `MacFile` oferece `raw_fd`, `AsRawFd` e `Debug`. O descritor é mantido em `Rc<OwnedFd>`; operações em andamento possuem seu próprio clone; mesmo após cancelamento do future e descarte do handle, o último detentor fecha o descritor.
- `hio_fsblock::FsPool` é iniciado sob demanda por `MacDriver::fs_pool`. `submit` retorna `FsFuture`; `submit_batch` retorna `Vec<FsFuture<R>>` ordenado pela sequência de entrada, com saída em `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` e `worker_qos` são usados para observação.
- `FsOp` oferece `nop`, `callback`, além de construtores inseguros `read_at` e `write_at` que exigem do chamador a garantia de sobrevivência do descritor e do buffer. Se o future for descartado prematuramente, o flag de cancelamento do slot do anel faz o atalho; a carga abandonada fica ancorada ao slot e é liberada pela thread principal ao drenar eventos de conclusão.
- Entre a thread principal e a thread de trabalho há dois anéis de um produtor/um consumidor com 256 slots; cada índice ocupa uma linha de cache de 128 bytes; a thread de trabalho executa uma barreira `SeqCst` antes de hibernar e a thread principal executa antes de tocar o sino, evitando que reordenação de armazenamento/carregamento em ARM64 perca o despertamento. A thread de trabalho captura pânico em operações e publica uma conclusão com erro, evitando perda permanente de slots do anel.
- `MacDriver` implementa `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` por padrão, além de `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` e `fs_read_dir`.
- Darwin não possui `O_DIRECT`; quando `Cap::direct_io` é verdadeiro, a abertura usa `F_NOCACHE` para desativar o cache de buffer unificado do descritor — recusa desse hint faz a abertura falhar; `no_cache` apenas tenta desativar o cache. Leitura e escrita comuns são delegadas a threads de trabalho via `pread` e `pwrite` respectivamente, com comprimento unitário não superior a `i32::MAX`; handles com `O_APPEND` usam `write` em vez disso, pois o XNU descarta a semântica de append em `pwrite`.
- Em `file_sync`, `SyncMode::Data` e `SyncMode::Barrier` usam `F_BARRIERFSYNC`; `SyncMode::Full` usa `F_FULLFSYNC`; quando o volume não suporta o comando correspondente, recorre a `fsync`. `fs_sync_dir` abre o diretório com `O_DIRECTORY` e executa `F_FULLFSYNC`.
- `file_alloc` primeiro arredonda `[off, off + len)` para fora a `io_align`, então reserva até o final do alvo com `F_PREALLOCATE` e `F_PEOFPOSMODE`, exigindo primeiro continuidade; em falha, remove a restrição de continuidade e tenta novamente; quando o arredondamento ultrapassaria `i64::MAX`, o intervalo original é mantido para decisão pela verificação de faixa; pedidos que já estavam fora dos limites retornam entrada inválida, sem wrap-around.
- Descritores abertos com `F_NOCACHE` não passam pelo cache unificado; buffers de leitura/escrita e intervalos de arquivo devem estar alinhados a fronteiras de `io_align`; o lado do buffer é garantido por `hio_buf::AlignedBuf`, e `file_advise` usa `F_RDAHEAD` para alternar a pré-leitura sequencial; `Advise::DontNeed` retorna imediatamente.

### Compilação cruzada não-macOS

Em alvos não-macOS, os módulos de driver, rede e arquivo não são compilados; o módulo `platform` também não existe; o crate mantém apenas o módulo raiz vazio. O workspace de nível superior pode, assim, concluir compilação e verificação multiplataforma em ambientes como Linux e Windows.

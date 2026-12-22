# hio_epoll

Backend de pronto-aguar do Linux para o runtime hio. Carrega o loop de eventos de núcleo único num único descritor `epoll`, fornecendo despertar entre threads, topologia e relógio, gestão de pronto-aguar de sockets, TCP, UDP, sockets de domínio Unix, operações de ficheiro, escuta de sinais e envio via `sendfile`.

O [hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) pode ser usado diretamente ou, no modo automático, serve como fallback quando o kernel não suporta `io_uring` (por exemplo, versões anteriores a 5.1) ou quando as permissões do contêiner estão restritas. Ambos compartilham o mesmo conjunto de tipos públicos e o contrato de driver [hio_trait](https://docs.rs/hio_trait), de modo que os protocolos de camada superior não precisam conhecer o backend real.

`epoll` não pode conduzir ficheiros regulares; chamadas que envolvem disco são delegadas a uma thread partilhada do pool de disco, iniciada sob demanda; os eventos de conclusão regressam ao loop de eventos através do despertar.

## Características principais

- Loop de eventos de descritor único: `epoll_create1` cria o loop, `epoll_pwait2` colhe pronto-aguar com timeout em nanossegundos (em kernels antigos, cai para `epoll_wait` com arredondamento para cima em milissegundos), até 128 eventos por ciclo, 32 slots retidos após reutilização de ociosos.
- Gatilho de borda: na adoção do socket, registra-se uma única vez o interesse em leitura `EPOLLIN | EPOLLET | EPOLLRDHUP`; a borda do lado da leitura reporta apenas transições reais de estado. `EPOLLET` aplica-se com base no item registrado, e não no bit do evento, portanto o interesse em escrita `EPOLLOUT` também é de gatilho de borda: ele é incorporado ao mesmo registro quando o escritor pausa pela primeira vez e permanece ativo; a partir daí, cada escrita que encontra `EAGAIN` gera uma nova borda de escrita reportada pelo kernel, e a pausa em estado estável não produz mais `EPOLL_CTL_MOD`. Para cada socket, registra-se o padrão de interesse já cadastrado pelo kernel, alterando o registro apenas na primeira configuração; em caso de falha na modificação, o bit de prontidão em cache é limpo e o erro é encaminhado para a próxima espera, nunca sendo tratado como prontidão.
- Portões de cache de pronto-aguar na leitura: uma leitura mais curta que a capacidade do buffer prova que o socket foi esvaziado, limpando imediatamente `RD_READY` / `RD_ASSUMED`; a próxima recepção fica parada em `epoll_pwait2`. Quando a leitura enche a janela completa, os bits em cache são mantidos; o kernel com flanco não re-reporta o mesmo estado de legível, e o bit em cache permite que a próxima recepção vá diretamente ao kernel sem ficar permanentemente parada. Resultado de zero bytes (meio-encerramento pelo par) também mantém os bits em cache; leituras subsequentes continuam a retornar 0 diretamente. A documentação do módulo especifica esta invariante de "esvaziar até `EAGAIN` ou manter janela cheia".
- Cache de prontidão e verificação de geração: o wrapper do handle compartilha o `Sock` do motor [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs), mantendo diretamente um `Rc<SockReady>`; no caminho crítico, lê-se o bit em cache sem tomar emprestado o driver nem consultar tabelas. A `SockReadyTable` verifica a geração do `ReadyKey` para cada slot, de modo que eventos atrasados do kernel não alcancem slots já liberados ou reutilizados.
- Meio-encerramento e isolamento de erros expirados: `EPOLLRDHUP` é registado como `RD_EOF`, indicando apenas o fecho do lado de escrita pelo par, sem despertar esperas de escrita; ao encontrar `WouldBlock`, bits em cache e `RD_ERR` expirados são limpos; erros ainda presentes são reportados pelo próximo `EPOLLERR`.
- Sem envio de sinais: o caminho `send` usa uniformemente `MSG_NOSIGNAL`; resets do par retornam como erro, sem gerar `SIGPIPE`.
- Polling de busy de sockets: quando `DriverCfg.net_busy_poll_us` é não nulo, sockets acolhidos (incluindo `sock_from_std_tcp` / `sock_from_std_udp`) recebem `SO_BUSY_POLL` de uma vez, e `SO_INCOMING_CPU` é definido para o núcleo atual da thread de chamada, mantendo a interrupção de software de recepção desse socket no mesmo núcleo. Se o kernel não suportar ou rejeitar qualquer opção, apenas o caminho de interrupção por omissão é mantido; o acolhimento continua a ter sucesso.
- Despertar entre threads: `EpollWake` é composto por `eventfd` e `AwakeFlag` partilhado. Quando o loop alvo está em execução, apenas o sinalizador é definido; a contagem só é escrita quando o alvo está prestes a adormecer; despertar após o loop ser encerrado é uma operação nula.
- Ciclo limpo sem empréstimos: o estado de configuração de sinais fica em cache em `EpollDriver`; sem escutas, o ciclo inteiro salta o empréstimo do estado de sinais; as quatro filas de liberação diferida thread-local verificam primeiro se estão vazias; ciclos vazios não degradam referências fracas nem tomam empréstimo da fila.
- Reutilização de tabela de slots por geração: slots de escuta de diretórios / processos / descritores crus e de montagens são mantidos por `GenSlab` do [hio_slab](https://docs.rs/hio_slab), com posicionamento O(1) por índice e geração; eventos de kernel atrasados não alcançam slots libertados ou reutilizados.
- Registro persistente compartilhado para escuta: a escuta de diretório própria do driver compartilha um único descritor `inotify`; na primeira utilização, registra-se uma vez e, posteriormente, apenas se reconfigura o interesse pontual, sem adicionar ou remover registros no kernel ao final da espera. O `LinuxDirWatch` externo registra o próprio descritor em um slot independente a cada espera; o fechamento o libera junto com o descritor, e cada via de concorrência possui seu próprio waker. A fila de liberação adiada carrega a propriedade do descritor, evitando que cancelamentos atrasados apaguem por engano novos registros que reutilizem o mesmo número.
- Reutilização de base partilhada: [hio_posix](https://docs.rs/hio_posix) fornece pool de threads de ficheiro e auxiliares de sockets; [hio_linux_sys](https://docs.rs/hio_linux_sys) fornece topologia, relógio, motor de sinais, varrimento de diretórios em lote, derivação de processos, memória partilhada, escuta de ficheiros e polling de descritores crus; ambos os backends Linux partilham a mesma implementação.
- Cópia zero no kernel: quando `fs` e `tcp` são ativados simultaneamente, implementa-se `SendFileHost`, que envia intervalos de arquivo para sockets de fluxo via `libc::sendfile`, com limite por chamada definido por `TRANSFER_MAX` deste hook (1 MiB). Antes de cada bloco, verifica-se o bit de escrita no cache; apenas se não estiver pronto o fluxo pausa. Quando o buffer de envio se enche, a transmissão retoma na próxima rodada de prontidão para escrita.
- Destruição síncrona: o `Drop` de `EpollSock` cancela de forma segura na thread de chamada, desregistra interesses, devolve slots, fecha o descritor e desperta tarefas paradas; `EpollFile` partilha o descritor via `Rc<OwnedFd>`, com operações em curso cada uma segurando um clone; o último detentor fecha. As camadas superiores descartam o manipulador diretamente via `sock_drop` / `file_drop` por omissão, sem despachar tarefas para libertação.
- Fatias de características ortogonais: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` — cada uma com gate próprio, importando os primitivos correspondentes sob demanda; alvos não Linux ainda compilam.

## Gate de características

- Recursos padrão vazios: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (ativa também `hio_posix/net`, `hio_reactor/net`, `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, estado de prontidão de sockets e `NetDriver` / `NetStdDriver`
- `tcp` (ativa também `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementação do `TcpDriver`, envio e recebimento vetoriais, pacotes recebidos gerenciados com aluguel de blocos por classe de tamanho adaptativo
- `udp` (ativa também `net`, `hio_posix/udp`, `hio_reactor/udp`): implementação do `UdpDriver`, envio e recebimento em lote, envio/recebimento ECN e envio segmentado
- `uds` (ativa também `net`, `hio_posix/uds`, `hio_reactor/uds`): implementação do `UdsDriver`, sockets de caminho e de namespace abstrato
- `fs` (ativa também `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, compartilhando o motor [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)
- `ktls` (ativa também `hio_linux_sys/ktls`): quando `tcp` também está ativado, `EpollSock` implementa `AsKtlsFd`; `ktls_supported` informa o resultado da detecção, e `install_ktls` instala as chaves de envio e recepção por meio de `install_ktls_stream`
- `signal` (ativa também `hio_posix/signal`, `hio_linux_sys/signal`): `SignalDriver`, com handles de sinal sendo `LinuxSignal` do hio_linux_sys
- `shm` (ativa também `hio_linux_sys/shm`): `ShmDriver` e `EpollShm`
- `proc` (ativa também `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` e `proc_kill`
- `tty` (ativa também `hio_posix/tty`): `TtyDriver` e `EpollRawGuard`
- `watch` (ativa também `hio_linux_sys/watch`): `WatchDriver`, escuta de diretórios, espera por encerramento de processos, espera por descritores brutos e escuta da tabela de montagens `EpollMountWatch`

Quando `fs` e `tcp` são ativados simultaneamente, `EpollDriver` implementa adicionalmente `SendFileHost` e `SendFileDriver`.

## Layout de ficheiros

- `src/lib.rs`: organização de módulos, gate de características e exportações públicas da raiz do crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, loop de eventos `epoll`, estado de prontidão compartilhado `ReactorInner`, esvaziamento auxiliar e fila de adiamento `hio_slab::DeferQueue` (mudanças de interesse de escrita, liberação de soquetes/listeners).
- `src/wake.rs`: `EpollWake` composto por `eventfd` e `AwakeFlag`.
- `src/net.rs`: implementação de `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost`, encaminhamento de `NetDriver` / `NetStdDriver` para o motor partilhado, e portões de cache de pronto-aguar na leitura (`note_stream_read`).
- `src/tcp.rs`: encaminhamento de `TcpDriver` e envio disperso com `MSG_NOSIGNAL` para `StreamVecHost`.
- `src/udp.rs`: encaminhamento de `UdpDriver` e fallback por pacote individual para `UdpBatchHost`.
- `src/uds.rs`: encaminhamento de `UdsDriver`; caminhos e espaço de nomes abstrato são codificados pelo motor partilhado.
- `src/fs.rs`: manipulador opaco `EpollFile`, ligação `FsBlockHost` e encaminhamento de `FsDriver`; operações genéricas fornecidas por `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, leitura/escrita dispersa-agrupada, bloqueio de intervalos, ligações e timestamps.
- `src/fs_bulk.rs`: delega o varrimento de diretórios em lote e consulta de informações de volumes do hio_linux_sys ao pool de disco.
- `src/signal.rs`: `SignalDriver`, ligando ao registo de sinais a nível de processo do hio_linux_sys.
- `src/watch.rs`: `WatchDriver` e tabela de slots por token baseada em `GenSlab`; escuta de diretórios, espera de saída de processos e espera de descritores crus.
- `src/mount.rs`: a tabela de escuta de montagem `EpollMountWatch` e a tabela de slots de montagem baseada em `GenSlab`; cada espera multiplexada na mesma escuta registra uma instância de `hio_slab::wait::WaitSet`, o cancelamento remove apenas a própria entrada, e a chegada de eventos desperta todas as esperas ativas.
- `src/proc.rs`: `ProcSpawnDriver`, ligando à implementação de derivação de processos do hio_linux_sys.
- `src/shm.rs`: `ShmDriver` e `EpollShm`.
- `src/splice.rs`: implementação de `SendFileHost`, com limite de 1 MiB por chamada e uma única `libc::sendfile`; `SendFileDriver` encaminha para o esqueleto compartilhado `send_file_range`, com tentativas e backoff gerenciados pelo hio_reactor.
- `src/net_ext.rs`: ajuste de sockets e exportação de manipulador nativo de `NetExtDriver`.
- `src/uds_pass.rs`: passagem de múltiplos descritores; `MAX_PASS_FD` e auxiliares de I/O vêm do motor partilhado.
- `src/tty.rs`: modo bruto de terminal e leitura/escrita de dimensões.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` e `epoll.rs` cobrem o gate de prontidão, a tabela de slots e a fila de adiamento; testes de integração estão no diretório raiz de `tests/`.
- Topologia e relógio são fornecidos pelo hio_linux_sys; este crate não os exporta novamente.

## Uso e interfaces

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Outra thread pode clonar EpollWake e chamar wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Driver base e despertar entre threads

- `EpollPlatform` implementa `Platform`: `probe_topo` retorna `LinuxTopo` do hio_linux_sys; `new_driver` cria `Rc<EpollDriver>` ligada à thread atual e `EpollWake` que pode ser clonado entre threads. `EpollDriver::new` é privado; a construção passa sempre por esta entrada.
- `EpollDriver` implementa `IoDriver`: `flush_submit` (o modelo de pronto-aguar não tem fila de submissão, retorna o número de entregas de sinais travados neste ciclo), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (retorna o descritor `epoll`) e `local_wake`.
- `EpollDriver::cfg()` retorna o `DriverCfg` efetivo: antes da construção, os parâmetros são validados; `SqPoll`, `IoPoll` e `napi` são normalizados para espera por interrupção, enquanto o orçamento de busy-polling de sockets e `setup_tier` são mantidos inalterados; `register_aux_drain` registra um hook de esvaziamento auxiliar com referência fraca; após a ativação de `fs`, `fs_pool_started` e `fs_pool` informam e iniciam, respectivamente, o pool de discos deste loop.
- `EpollWake` implementa `RemoteWake`; `wake` pode ser chamado em qualquer thread. O manipulador é gerado por `new_driver`; clones partilham o mesmo `eventfd`; chamadas após o loop ser encerrado tornam-se operações nulas.
- `hio_posix::aux::AuxDrain::drain` retorna o número de itens processados neste ciclo. `submit_wait` esvazia uma vez antes de adormecer e após regressar, das origens registadas; itens empurrados por threads de núcleo não precisam de esperar por temporizadores.

### Topologia e relógio

- `LinuxTopo` do hio_linux_sys implementa `Topology`, lê as CPUs lógicas permitidas e fornece `pin_current` e `pin_verify` para fixação a núcleo.
- `LinuxClock` do hio_linux_sys implementa `Clock`; `now_ns` lê o relógio monótono; `mono_now_ns` retorna um timestamp em nanossegundos do mesmo relógio.
- `platform::IS_NATIVE` indica se a compilação atual é para a plataforma Linux.

### Sockets e buffers

Requer a característica `net`.

- `UnboundSock` encapsula um descritor ainda não associado a um loop; implementa `AsRawFd` e `AsFd`; pode-se consultar família de protocolo e tipo via `domain` e `sock_type`; migra por valor para o núcleo alvo.
- `EpollSock` é um socket já acolhido por um loop; fornece `raw_fd`, `domain`, `sock_type` e `AsRawFd`. Este tipo não pode ser usado entre threads; após fecho, `raw_fd` retorna `-1`.
- `EpollBufPool` e `EpollManagedBuf` são aliases de tipo para `ManagedBufPool` e `ManagedBuf` em [hio_buf](https://docs.rs/hio_buf), partilhando a mesma implementação com outros backends.
- `EpollDriver` implementa `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` e `sock_drop` por omissão; implementa também `NetStdDriver`, fornecendo `sock_from_std_tcp` e `sock_from_std_udp`.
- Descritores novos são uniformemente definidos como não bloqueantes e com `FD_CLOEXEC`, aplicando-se opções de reutilização de endereço, buffers de I/O e `IPV6_V6ONLY` conforme `SockCfg`.

### TCP e envio de ficheiro

Requer a característica `tcp`.

- `EpollDriver` implementa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` e `tcp_shutdown`.
- `tcp_connect_with` completa primeiro a ligação normal e depois envia o primeiro pacote; ligação assíncrona usa pronto-aguar de escrevível como sinal e `SO_ERROR` para distinguir sucesso de rejeição.
- `tcp_recv_managed` apenas aceita pronto-aguar de leitura entregue pelo kernel, alugando blocos do pool por classe de tamanho adaptativo de 3 bits por socket (K1/K2/K4/K16/K64, inicial K4): leitura que enche a capacidade do bloco sobe um nível; leituras curtas consecutivas descem um nível; `EAGAIN` mantém o nível. O caminho quente não chama mais `FIONREAD` nem precisa de `MSG_PEEK` para revalidar flancos obsoletos; `FIONREAD` mantém-se apenas como interface de consulta pública de capacidade `NetExtDriver::sock_fionread`.
- Recepção vetorial usa `readv`; envio vetorial usa `sendmsg` com `MSG_NOSIGNAL`; até 16 `iovec` ficam na pilha; acima disso movem-se para o heap sujeitos a `UIO_MAXIOV`. `tcp_send_zc` não tem caminho de cópia nula em `epoll`, idêntico a `tcp_send`.
- Ao ativar `fs` e `tcp` simultaneamente, `SendFileDriver::send_file_raw` delega o intervalo do arquivo ao esqueleto compartilhado `send_file_range`; a validação, a evitação de bits de escrita e a classificação de erros são todas realizadas em hio_reactor, e este crate executa apenas uma chamada a `sendfile`. Comprimento zero retorna `Ok(0)` antes do clamp; `sendfile` o interpreta como envio até o final do arquivo. O comprimento é truncado ao intervalo representável por `i64`, e o estouro de deslocamento gera erro apenas quando o comprimento é maior que zero.
- com `ktls` ativado, a implementação `AsKtlsFd` de `EpollSock` usa `ktls_supported` para reportar o resultado em cache de `probe_kernel_tls`; `install_ktls`, por meio de `install_ktls_stream`, recusa handles não baseados em fluxo e, em seguida, instala as chaves de envio e recebimento; o bit de capacidade `ktls` de `EpollDriver` é igual a `all(tcp, ktls)` e é falso quando não está ativado.

### Transmissão UDP

Requer a característica `udp`.

- `EpollDriver` implementa `UdpDriver`: configuração síncrona `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; transmissão/recepção assíncrona `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; caminhos rápidos não bloqueantes `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- O limite máximo por lote é determinado pela capacidade do lote. O envio e recebimento em lote tentam primeiro completar todo o lote com uma única chamada a `recvmmsg` ou `sendmmsg`; caso o kernel não implemente, recorre-se a `recvmsg` e `sendmsg` pacote a pacote.
- `set_gro` define `UDP_GRO`; `gso_max_seg` realiza uma única tentativa para sondar o suporte a `UDP_SEGMENT` e retorna o limite máximo de carga útil conforme a família de endereços (65507 para IPv4, 65487 para IPv6); em caso de falha na sondagem ou na redefinição, retorna 1; `udp_send_gso` agrupa os segmentos em uma única chamada a `sendmsg` com `UDP_SEGMENT`, e o número de segmentos é limitado pela capacidade de segmentação.
- Em sockets ligados, o endereço de destino é validado contra o par em cache do acolhimento e `udp_connect`; envio em lote não chama `getpeername` por lote; em caso de desajuste do endereço de destino, é rejeitado com `EISCONN`.

### Sockets de domínio Unix

Requer a característica `uds`.

- `EpollDriver` implementa `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` e `uds_shutdown`, suportando caminhos de sistema de ficheiros e nomes abstratos com primeiro byte NUL.
- `uds_bind` ao encontrar `EADDRINUSE` primeiro deteta o caminho; apenas itens obsoletos que ainda são ficheiros de socket e rejeitam ligação são removidos antes de nova tentativa; escutadores ativos e ficheiros regulares permanecem intactos.

### Operações de ficheiro

Requer a característica `fs`.

- `EpollFile` fornece `raw_fd`, `AsRawFd` e `Debug`. Após fecho, `raw_fd` retorna `-1`.
- `EpollDriver` implementa `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` por omissão, além de `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` suporta `O_DIRECT` e hints de desativação de cache; leitura/escrita posicionada usa `pread` e `pwrite` sem mover o cursor de ficheiro partilhado; `SyncMode::Data` e `Barrier` de `file_sync` usam `fdatasync`; `Full` usa `fsync`.
- `EpollDriver` implementa `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` e `fs_set_time`.

### Sinais

Requer a característica `signal`.

- `EpollDriver` implementa `SignalDriver`; `Cap::signal` é `POSIX_SUPPORTED`; fornece `signal_open`, `signal_next` e `signal_close`; o manipulador de sinais é `hio_linux_sys::signal::LinuxSignal`, partilhando o mesmo registo e processador de sinais a nível de processo com o backend `io_uring`.
- O estado de configuração fica em cache no driver; `signal_open` define verdadeiro, `signal_close` e o fecho do loop atualizam conforme o estado real; ciclos sem escutas não tomam empréstimo do estado de sinais.

### Compilação entre plataformas

Em alvos não Linux, o corpo do crate é vazio; tipos de driver, rede, ficheiro e sinais não existem. O workspace superior pode assim completar compilação e verificação entre plataformas em macOS, Windows, etc.

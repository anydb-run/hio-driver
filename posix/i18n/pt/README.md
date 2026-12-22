# hio_posix

Fundação POSIX comum do runtime hio, que reúne as capacidades Unix genéricas compartilhadas pelos backends Linux e macOS: retry de chamadas de sistema, endereços e opções de socket, sockets de domínio Unix, chamadas de sistema de filesystem e mapeamento de sinais. A descoberta de topologia exclusiva do Linux, o motor de sinais, a varredura em lote de diretórios, o spawn de processos e o monitoramento de arquivos são fornecidos por [hio_linux_sys](https://docs.rs/hio_linux_sys); a parte portável do mapeamento de memória compartilhada e da codificação de ambiente de subprocesso permanece aqui; o pool de arquivos bloqueantes e o contrato genérico de arquivos são fornecidos por [hio_fsblock](https://docs.rs/hio_fsblock).

Os loops de readiness dos dois backends de sistema diferem, mas as chamadas de sistema subjacentes são praticamente idênticas. Centralizar esse código em um único ponto permite que cada backend mantenha apenas seu mecanismo de conclusão, com as diferenças de adaptação ao kernel expressas de forma concentrada nos ramos `cfg`.

## Características principais

- Codificação única de endereços de socket: `SockAddrBuf` suporta simultaneamente endereços de tamanho fixo do Linux e o prefixo `sin_len` do Darwin, sendo compartilhado por bind, connect, accept e consulta de nome.
- Eliminar duplicatas de sockets de domínio Unix: `SockAddrUn`, `bind_fd` e `reclaim_stale` unificam o tratamento de caminhos de arquivo, namespaces abstratos do Linux e detecção de sockets residuais.
- Mapeamento unificado de sinais: a conversão entre números de sinal POSIX e `SignalKind` é mantida em uma única versão. Os processadores `sigaction` do Linux, os slots de descritor de wake-up e o registro em nível de processo são suportados pelo hio_linux_sys; o `kqueue` do macOS mantém seu próprio mecanismo de instalação e propagação.
- Memória compartilhada portável: `PosixShm` unifica o mapeamento `MAP_SHARED`, a validação de comprimento do objeto subjacente, a apropriação e liberação de descritores; o método de criação continua sendo fornecido por cada backend.
- Fundação de subprocesso: `encode_env_pair` / `build_envp` concluem a codificação do ambiente antes do fork ou `posix_spawn`; `proc_kill` entrega sinais padrão de forma unificada.
- Registro de hooks fracos: `AuxList` usa o `WeakHookList` do [hio_slab](https://docs.rs/hio_slab) para armazenar hooks fracos; a cada ciclo, os hooks vivos são promovidos a `Rc` e entregues ao chamador; os callbacks são executados após o término do empréstimo, em loops reentrantes, e os hooks extintos são removidos na mesma limpeza.

## Portas de feature

- Recursos padrão vazios: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, opções de socket inteiras, `configure_fd`, `apply_sock_cfg`, `iov_dst`; em `net_ext`, keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, limite de lote e suporte a dados auxiliares
- `tcp` (ativando `net` em conjunto): `connect_in_progress` / `take_sock_error` (compartilhado com `uds`)
- `udp` (ativando `net` em conjunto): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; no Linux, há ainda `UdpAux`, `set_gro` e os estados `GSO_OFF` / `GSO_STUCK`
- `uds` (ativando `net` em conjunto): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` de `uds_pass` (o limite `MAX_PASS_FD` é definido no contrato `hio_trait`) e suporte à codificação/decodificação e validação de mensagens de controle `SCM_RIGHTS`; `extract_pass_fd_into` adiciona diretamente os descritores à lista do chamador, sem necessidade de `Vec` temporário
- `fs`: suporte a abertura, sincronização, pré-alocação, sugestões, bloqueios de intervalo e links POSIX
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Nenhum módulo é compilado para alvos não-Unix; o crate ainda se compila normalmente, facilitando a verificação de slices em todo o workspace.

## Layout de arquivos

- `src/lib.rs`: organização de módulos e portas de feature.
- `src/err.rs`: captura de erros, retry por interrupção de sinal e construção de argumento inválido.
- `src/aux.rs`: registro de hooks de conclusão auxiliar `AuxList` (baseado em `hio_slab::WeakHookList`) e reuso da lista de wake-up.
- `src/guard.rs`: auxiliares de descritor bruto `check_raw_fd` e `set_cloexec`.
- `src/net.rs`: endereços de socket, consulta de nomes, opções inteiras, aplicação de configurações e níveis de tamanho para envio e recepção.
- `src/net_ext.rs`: keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, limite de lote e decodificação de dados auxiliares.
- `src/udp.rs`: estado de detecção GSO/GRO de datagramas Linux, `UdpAux` e `set_gro`.
- `src/uds.rs`: endereços de socket de domínio Unix, open, bind e reuso de arquivos residuais.
- `src/uds_pass.rs`: passagem de descritores `SCM_RIGHTS`, buffer de controle `CmsgPassBuf` e suporte à validação e codificação/decodificação de mensagens de controle.
- `src/fs.rs`: auxiliares de chamadas de sistema POSIX para arquivos e diretórios.
- `src/signal.rs`: mapeamento entre números de sinal POSIX e tipos de sinal, compartilhado por todos os backends e pelo hio_linux_sys.
- `src/shm.rs`: mapeamento `MAP_SHARED` e apropriação de descritores de memória compartilhada.
- `src/proc.rs`: codificação de ambiente de subprocesso e entrega de sinais.
- `src/tty.rs`: consulta de informações do terminal e guarda de modo raw.

## Uso e interface

O exemplo abaixo requer a feature `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Codifica um endereço IPv4 e IPv6 de uma só vez; bind, connect e accept compartilham o mesmo buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Quando uma chamada de sistema é interrompida por sinal, faz-se retry; outros erros são retornados como estão.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Rejeita descritores já fechados, evitando passar -1 ao kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Endereço de socket

`SockAddrBuf` acomoda tanto os endereços de comprimento fixo do Linux quanto o prefixo `sin_len` do Darwin; `from_addr`, `as_ptr`, `addr_len` e `to_addr` cobrem bind, connect, accept e consulta de nomes. O armazenamento do endereço é inicializado conforme necessário: `from_addr` grava apenas a variante ativa, `to_addr` lê apenas o prefixo já gravado conforme o comprimento, e o caminho de envio não limpa mais a parte final do armazenamento.

### Ajuste de sockets

O módulo `net` fornece funções básicas para codificação de endereços e opções inteiras; `net_ext` implementa sobre elas keep-alive, linger, broadcast, TTL, multicast IPv4, `sock_fionread` e `sock_peer`. `apply_sock_cfg` aplica o `SockCfg` ao descritor, enquanto `connect_in_progress` e `take_sock_error` lidam com a conexão assíncrona; ao ativar `udp`, há ainda `set_sock_tos` / `set_sock_ttl`, que escrevem campos IPv4 ou IPv6 conforme a família de endereços.

### Offload de datagramas

`UdpAux` armazena em cache o estado de detecção `UDP_SEGMENT` de cada socket de datagrama Linux: `GSO_OFF` indica que o kernel recusou ou desativou a funcionalidade, `GSO_STUCK` indica que a reinicialização neutra falhou e o kernel passará a dividir pelos tamanhos do segmento de detecção; ambos os estados são considerados desativados, e `gso_max_seg` retorna 1 e `GSO_PROBE_SEG` respectivamente. `set_gro` ativa ou desativa a fusão no lado da recepção; quando o kernel não implementa essa opção, o comportamento original é mantido.

### Retry de chamadas de sistema

`retry_eintr` reexecuta o closure quando `EINTR` é retornado; `retry_eintr_size` lida com chamadas de sistema que retornam `isize`; outros erros são retornados imediatamente como `IoError`; `interrupted` e `would_block` distinguem retry de readiness.

### Auxiliares de descritor

`check_raw_fd` rejeita descritores já fechados antes de passá-los ao kernel; `set_cloexec` define a flag close-on-exec no descritor.

### Passagem de descritores

O módulo `uds_pass` encapsula a passagem de descritores `SCM_RIGHTS`: `CmsgPassBuf` fornece um buffer de controle alinhado por palavra, com capacidade para no máximo `MAX_PASS_FD` descritores por mensagem, conforme definido no contrato. `validate_send_pass` e `validate_recv_pass` verificam o comprimento da carga útil, a lista de handles e a capacidade de recepção antes da chamada ao sistema; `fill_pass_cmsg` escreve a mensagem `SCM_RIGHTS` em `CmsgPassBuf` sem realizar uma segunda verificação de limite; `extract_pass_fd_li` extrai os descritores e, em plataformas que não são Linux, marca-os com `FD_CLOEXEC`. Em caso de truncamento `MSG_CTRUNC` ou cancelamento assíncrono (`close_pass_fd_li`), os descritores já instalados são fechados em espaço O(1) e sem alocação de heap.

### Registro de hooks fracos

`AuxList` registra ganchos de esvaziamento usando `Weak<dyn AuxDrain>`; `register` os adiciona, `take_live` atualiza os ganchos ativos, `give_back` os devolve, `reclaim_idle` remove itens obsoletos de acordo com a capacidade, `has_idle_capacity` informa ao loop de eventos se é necessário esvaziar, e `wake_li` executa o callback após o término do empréstimo.

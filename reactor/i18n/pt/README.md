# hio_reactor

Motor de sockets compartilhado pelos backends de prontidão da hio, reutilizado por `epoll` no Linux e `kqueue` no macOS: cache de prontidão por núcleo único, tabela de prontidão geracional, todas as operações de fluxo / datagrama / domínio Unix e ganchos de devolução do pool de buffers gerenciados.

A lógica de espera de prontidão, repetição de `EAGAIN`, decodificação em lote de metadados e arrendamento de buffers é idêntica nos dois backends; as diferenças residem apenas nas chamadas de registro e em poucas constantes de política. Com o motor centralizado em um único ponto, os backends retem apenas o loop de eventos, os tipos de alça pública e as chamadas de sistema da plataforma.

## Principais características

- Cache de prontidão por núcleo único: cada socket carrega seus próprios bits de prontidão em cache e um despertador; o caminho quente lê a alça diretamente, sem recorrer ao driver nem consultar tabela; o loop retém apenas slots fracos para restaurar eventos do kernel em alças.
- Tabela de prontidão geracional segmentada: os slots são alocados em segmentos de `READY_PER_SEG`, as gerações incrementam e fazem volta, evitando que eventos obsoletos atinjam slots reutilizados; segmentos livres no final são truncados no ciclo de recolha, segmentos vazios no meio são reutilizados in place, e loops ativos não são despertados pelo cronômetro de recolha.
- Mono-morfização estática: `ReactorHost` descreve apenas registro, acionamento de prontidão de escrita, ganchos de recolha e políticas de plataforma; tipos compartilhados como `Sock<H>`, `SockReadyTable` são mono-morfizados por backend em tempo de compilação, sem despacho dinâmico.
- Implementação unificada de protocolos: fluxo, datagrama, domínio Unix, opções estendidas e passagem de descritores via `SCM_RIGHTS` são escritos apenas uma vez; os backends só precisam referenciar as macros `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`, e a encaminhagem de contratos é gerada em tempo de compilação.
- Coesão das diferenças de plataforma: a prontidão de escrita sob demanda no Linux, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC`, e o duplo filtro residente no Darwin, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` são todos convergidos em constantes de `ReactorHost` e ganchos de `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` declara apenas o limite por chamada e uma chamada ao kernel.
- Buffers gerenciados permanecem no núcleo de origem: o pool de buffers registra apenas ganchos fracos de recolha (`hio_slab::WeakHookList`); os blocos reais continuam sob posse do pool e são re-colhidos no núcleo que os criou; conexões ociosas não ocupam buffers de leitura.
- Datagramas conectados: `udp_send_connected` / `try_send_connected` omitem o endereço de destino e usam `send` diretamente, evitando `EISCONN` em sockets conectados.
- Cache de par: a adoção e `udp_connect` registram o par de sockets de datagrama conectados; no envio, esse cache é usado para validar o endereço de destino, eliminando a chamada a `getpeername` a cada vez; em caso de falha na conexão, o kernel é relido e o cache reflete apenas o estado real.
- Ponto único de ajuste de datagramas: `SockReady` armazena o estado de sondagem GSO do `UdpAux` no Linux; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` e `dont_frag_ok` são encaminhados a `hio_posix::udp` e `hio_posix::net`, de modo que os dois backends chegam a conclusões consistentes para o mesmo socket.
- Caminho rápido de leitura especulativa: a recepção gerenciada, enquanto a prontidão de leitura em cache do kernel ainda for válida, tenta ler antes de suspender; dados remanescentes de uma leitura que encheu a janela inteira não precisam aguardar o próximo evento do kernel; alterações de interesse rejeitadas ainda relatam o erro primeiro.

## Gating por recurso

- Vazio por padrão: `ReactorInner` (estado vazio quando a parte de rede não está incluída)
- `net` (ativa também `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, tabela de prontidão, envio/recepção em fluxo e opções estendidas
- `tcp` (ativa também `net`, `hio_posix/tcp`, `hio_posix/fs`): bind/escuta/conexão TCP, recepção gerenciada, envio/recepção vetorial, `StreamVecHost` e estrutura de envio de arquivo `send_file_range`
- `udp` (ativa também `net`, `hio_posix/udp`): envio/recepção de datagramas, janela em lote, ECN, GSO (Linux; no macOS é uma operação vazia equivalente), `UdpBatchHost`
- `uds` (ativa também `net`, `hio_posix/uds`): bind/conexão/escuta no domínio Unix e passagem de descritores via `SCM_RIGHTS`

Alvos não Unix não compilam nenhum módulo; o crate ainda se constrói normalmente, facilitando verificações de fatia em todo o workspace.

## Layout de arquivos

- `src/lib.rs`: organização de módulos e gating por plataforma.
- `src/host.rs`: contrato de `ReactorHost` e estado compartilhado de `ReactorInner`.
- `src/ready.rs`: cache de `SockReady` (incluindo estado de sondagem GSO no Linux e cache de par para datagramas), decodificação de `ReadyEvent` e tabela geracional `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, abrir/assumir/fechar socket, espera de prontidão e pool de buffers gerenciados, acesso ao cache de par.
- `src/op.rs`: loop de reinício por prontidão compartilhado por todas as operações de socket (bit de prontidão → chamada de sistema → reinício em `EINTR` / suspensão em `EAGAIN`).
- `src/send_file.rs`: ganchos de `SendFileHost` e `send_file_range`; validação de intervalos de arquivo, recuo do bit de gravação, acumulação de transferências curtas, detecção de fim de arquivo e classificação de erros estão todos centralizados aqui.
- `src/tcp.rs`: operações de fluxo e ganchos de envio vetorial de `StreamVecHost`.
- `src/udp.rs`: tabela em lote para datagramas, decodificação de ECN, janela GSO, envio conectado e ganchos de `UdpBatchHost`.
- `src/uds.rs`: operações de fluxo no domínio Unix.
- `src/net_ext.rs`: opções estendidas de socket, peek não consumitivo e datagramas vetoriais.
- `src/uds_pass.rs`: passagem de descritores via `SCM_RIGHTS`.
- `tests/unit/ready.rs`: testes unitários do cache de prontidão e da tabela de slots geracional; `tests/ready.rs`, `tests/udp.rs` e `tests/tcp_vec.rs` cobrem os caminhos públicos.

## Uso e interface

Os exemplos a seguir exigem o recurso `net`:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Abre um socket ainda não vinculado a um loop, podendo ser migrado entre threads para o núcleo de destino e depois adotado.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Handles de socket

`UnboundSock` representa um descritor ainda não registrado, podendo ser movido entre threads; `sock_adopt` adota no núcleo de destino, `sock_from_std_tcp` e `sock_from_std_udp` assumem handles da biblioteca padrão. `Sock<H>` pertence a um único núcleo, `ready` retorna o cache de prontidão embutido, `belongs_to` valida a propriedade.

### Tabela de prontidão

`SockReadyTable` usa slots segmentados e códigos para armazenar handles; `ReadyKey` codifica a chave de eventos do kernel. `SockReady` cacheia os bits de prontidão de leitura/escrita, EOF e erro; no caminho quente lê o handle diretamente, sem recorrer ao driver.

### Envio de arquivo

Exige a feature `tcp` habilitada. `send_file_range` envia um intervalo de arquivo para um socket de streaming, uma chamada de kernel por bloco, a carga não passa pelo espaço de usuário:

- A verificação de propriedade e fechamento do handle precede qualquer espera: se o handle não pertence a este loop ou o descritor já foi fechado, retorna erro diretamente.
- Aceita apenas sockets de streaming; handles de datagrama retornam `InvalidInput`.
- Comprimento zero retorna `Ok(0)` antes da limitação: `sendfile` interpreta comprimento zero como enviar até o fim do arquivo, o que não pode ser delegado ao kernel; portanto, mesmo com deslocamento fora dos limites e comprimento zero, não se retorna erro.
- O comprimento é limitado pelo intervalo restante representável pelo deslocamento com sinal do kernel; se o deslocamento exceder esse intervalo, retorna erro; se a limitação resultar em zero, também retorna `Ok(0)`.
- Cada iteração primeiro consulta o bit de escrevível em cache; só aguarda a prontidão de escrita se não estiver pronta; um falso wakeup não resulta em uma chamada de kernel fadada a falhar.
- Cada bloco inicia em `off + enviado`, com comprimento não excedendo `SendFileHost::TRANSFER_MAX`; após cada espera, re-resolve o descritor de destino — um handle já fechado não passa um descritor obsoleto ao kernel.
- Primeiro soma o avanço desta etapa antes de verificar o fim do arquivo: se a chamada tiver sucesso mas não avançar, encerra com a quantidade já enviada.
- `EINTR` retenta diretamente; `WouldBlock` limpa o bit de escrevível e aguarda até a próxima iteração; demais erros são propagados.
- O backend fornece apenas `SendFileHost::TRANSFER_MAX` e `send_file_step`: o primeiro é o limite por bloco, o segundo retorna o resultado da chamada de kernel e os bytes avançados; interrupções por sinal também são reportadas como estão; a classificação é feita uniformemente pelo esqueleto.

### Integração do backend

`ReactorHost` descreve apenas registro, armamento de prontidão de escrita, ganchos de reciclagem e estratégia de plataforma; `ReactorInner` guarda o estado compartilhado e ganchos fracos de reciclagem. Cada backend implementa `ReactorHost` e, em seguida, as operações de streaming, datagrama e domínio Unix são geradas monomorficamente por este crate.

`tcp_driver_impl!`, `udp_driver_impl!` e `net_driver_impl!` geram as implementações de encaminhamento dos `*Driver`; o backend mantém apenas handles públicos, chamadas de sistema da plataforma e poucos ganchos; o ajuste de descritor na adoção é feito por `ReactorHost::tune_adopted`, sem qualquer alteração por padrão. O contrato do domínio Unix e do sistema de arquivos é gerado por `uds_driver_impl!` e `hio_fsblock::fs_driver_impl!`.

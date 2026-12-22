# hio_fsblock

Engine de arquivos bloqueantes compartilhado pelos backends de prontidão do hio, reutilizado por Linux `epoll` e macOS `kqueue`: pool de disco com thread de trabalho única e inicialização preguiçosa, handles de arquivo com segurança de cancelamento entre threads, e implementação genérica de `FsDriver` e `FsExtDriver`.

O loop de prontidão não consegue acionar diretamente arquivos comuns, portanto todas as chamadas que podem bloquear são delegadas à thread de trabalho do pool de disco. Com o engine centralizado em um único local, os dois backends mantêm apenas o loop de eventos e a tabela de prontidão, sem cada um armazenar mais uma cópia do código do sistema de arquivos.

## Características principais

- Pool de disco com inicialização preguiçosa: o `FsPool` só cria o único thread de trabalho na primeira operação de arquivo; loops puramente de rede não ocupam threads de disco nem memória do anel.
- Gancho de drenagem: `FsPool` implementa `hio_trait::AuxDrain` (reexportado por `hio_posix::aux`); o loop de prontidão drena os itens concluídos antes de adormecer.
- Slots de anel em linha de cache única: o núcleo e a thread de trabalho trocam tarefas por meio de dois anéis SPSC alinhados em 128 B; `FsOp`, `SubJob` e `DoneJob` são todos limitados a uma única linha de cache.
- Handles com segurança de cancelamento: `BlockFile` compartilha o descritor via `Rc<OwnedFd>`; quando descartado no futuro, operações em andamento ainda ancoram o descritor, e apenas o último detentor o fecha de fato.
- Buffers permanecem no núcleo proprietário: buffers desmontados são reconstruídos e liberados pelo guard de restauração do [hio_slab](https://docs.rs/hio_slab) ao concluir ou cancelar; cargas abandonadas estacionam ao lado do slot e são sempre destruídas no núcleo que as criou.
- Contrato de arquivo unificado: `FsBlockHost` abstrai o loop do backend e o pool de disco; o módulo `op` implementa genericamente open/read/write/sync/alloc/advise/stat, operações de diretório, leitura/escrita vetorial, bloqueio de intervalo de bytes e operações de link.
- Semanítica de escrita append: escrita vetorial em handles append usa `writev`; `O_APPEND` não é descartado por `pwritev` no XNU, e o parâmetro de deslocamento não sobrescreve conteúdo existente.
- Diferenças de plataforma coesas: divergências entre Linux e Darwin como `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` são mantidas nos branches `cfg` de `hio_posix`; este pacote é responsável apenas por agendamento e ciclo de vida dos handles.

## Portas de recurso

| Nome do recurso | Ativado junto | Capacidade adicionada |
| ---------- | -------- | -------------------------------------------------------------- |
| Features padrão vazias | Nenhuma       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Alvos não-Unix não compilam nenhum módulo; o crate ainda constrói normalmente, facilitando a verificação por fatia em todo o workspace.

## Layout de arquivos

- `src/lib.rs`: organização de módulos e portas de plataforma.
- `src/pool.rs`: pool de disco com inicialização preguiçosa, dois anéis SPSC, submissão, cancelamento, reciclagem e thread de trabalho.
- `src/file.rs`: handle `BlockFile` com descritor compartilhado entre cancelamentos.
- `src/op/`: `FsBlockHost`, operações genéricas de `FsDriver`/`FsExtDriver` em `file.rs` / `dir.rs`, e `impl_fsblock_file!`, `fs_driver_impl!` e `fs_ext_driver_impl!` em `macros.rs`.

## Uso e interface

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Handle de wake mínimo: após o pool de disco concluir operações, ele acorda o loop de eventos correspondente.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Construção inicia a thread de trabalho; operações de arquivo subsequentes são submetidas uniformemente aos dois anéis SPSC.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Pool de disco

`FsPool::start` inicia o único thread de trabalho; `submit` e `submit_batch` retornam `FsFuture`, descartar o future cancela a operação. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` e `worker_qos` expõem o estado de execução, `reclaim_idle` recupera slots ociosos.

### Handles de arquivo

`BlockFile::from_owned_fd` encapsula o descritor; `cloned_fd` mantém uma instância `Rc<OwnedFd>` por operação em andamento; `detach_fd` remove o descritor antes do fechamento; `belongs_to` verifica se o handle pertence ao driver atual.

### Operações do driver

`FsBlockHost` abstrai o loop de backend e a pool de disco; as funções genéricas `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` em `hio_fsblock::op` submetem requisições à pool e retornam as implementações completas de `FsDriver`/`FsExtDriver`. `run_fd_blocking` permite que um closure entre em uma thread de trabalho enquanto mantém `Rc<OwnedFd>`, e `file_target` primeiro valida a propriedade do handle antes de obter o descritor.

Operações que retornam `()` ou `bool` utilizam `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` são as respectivas versões com descritor): o resultado é retornado junto com o item concluído, sem alocar um slot de resultado separado.

Leitura e escrita espalhadas decompõem o buffer diretamente na tabela de segmentos do pool; o layout da tabela é idêntico ao `iovec` do kernel, e vetores que excedem a capacidade do conteúdo não geram mais uma tabela intermediária de fatias.

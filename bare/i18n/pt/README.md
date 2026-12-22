# hio_bare

Backend de bare-metal e unikernel do hio. Ele substitui as chamadas do sistema operacional por um `BarePlatHook` fornecido pelo código de nível de placa: relógio monotônico, sono longo com `wfi` e interrupções inter-núcleo, além de dois anéis de conclusão para dispositivos de bloco e placas de rede. Capacidades de domínio como enumeração de volumes, escuta de montagem, memória compartilhada, isolamento de tarefas, console e sinais são conectadas por meio de hooks de domínio plugáveis, sem a necessidade de enfiar todos os dispositivos na mesma interface.

O driver depende apenas de `core` e `alloc` e compila diretamente com `target_os = "none"`. A submissão permanece sob controle da thread de loop: em tempo de execução, o runtime retira descritores da fila de submissão e programa o dispositivo; quando o dispositivo conclui, um `BareDoneItem` é devolvido ao anel de conclusão do gancho, que executa apenas operações do lado da interrupção sem alocar memória nem adquirir locks bloqueantes. Os ganchos de domínio executam de forma síncrona no núcleo proprietário, podem segurar brevemente locks de nível de placa, mas não podem bloquear nem hibernar.

## Características principais

- Dois anéis de submissão e dois anéis de conclusão: solicitações de dispositivos de bloco e de rede são enfileiradas separadamente; o código de nível de placa retira descritores por fila, e o lado da interrupção devolve a conclusão pela chave do slot.
- Crescimento sob demanda da tabela de slots: o driver não reserva slots na inicialização; a capacidade cresce por páginas a partir da primeira escrita até o limite `sq_cap`, e o endereço do slot permanece estável durante todo o ciclo de vida do descritor.
- Prevenção de reuso por geração: ao liberar um slot, a geração é incrementada; conclusões tardias após cancelamento da tarefa são classificadas como obsoletas devido à geração incompatível e não atingem slots reutilizados.
- Despertar sem perdas: o código de despertar e a contagem de conclusão são compactados em um `AtomicU64`, permitindo reivindicar a notificação e avançar a geração com uma única operação CAS; antes de adormecer, a verificação é feita na mesma seção crítica, e esperas longas usam `wfi` combinado com interrupções inter-núcleo.
- Recursos ortogonais: `fs`, `net`, `watch`, `shm`, `proc`, `tty` e `signal` são independentes entre si; por padrão todos estão desativados e podem ser combinados livremente para compilação em `aarch64-unknown-none` e `x86_64-unknown-none`.
- Ganchos de domínio plugáveis: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` são acoplados via `BareDriver::set_*_hook`; na ausência de um gancho, a capacidade correspondente retorna `Unsupported`, e `cap()` também desativa essa capacidade.
- Validação de posse de handle: handles de monitoração de montagem e de sinais carregam um identificador de proprietário; ao serem passados a outro driver, retornam `InvalidInput`, evitando operações indevidas em slots não relacionados.
- Sem dependência da biblioteca padrão: os erros internos do driver implementam uma `Display` escrita à mão e são convertidos para `hio_trait::IoError`, preservando o código de status original do dispositivo; hooks de domínio retornam diretamente `IoResult` e as interfaces públicas não expõem o enum de erro interno.

## Gating de funcionalidades

| Nome da funcionalidade | Ativa também | Capacidades adicionadas                                                  |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Vazio por omissão | Nenhum | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`, `BareFile`, `FsBulkDirDriver` e `BareBlkVolumeHook`           |
| `watch`  | `hio_slab`   | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm`    | Nenhum       | `ShmDriver`, `BareShmRegion`, `BareShmHook` e constantes de alinhamento    |
| `proc`   | Nenhum       | `ProcSpawnDriver`, `BareProcHook`                                          |
| `tty`    | `hio_slab`   | `TtyDriver`, `BareRawGuard`, `BareTtyEvent`                                |
| `signal` | `hio_slab`   | `SignalDriver`, `BareSignal`, `BareSignalHook`                             |

`hio_slab` só é introduzido nas fatias que necessitam de uma tabela de slots reciclável; `shm` e `proc` são suportados inteiramente por hooks de domínio, sem arrastar essa dependência.

## Layout de arquivos

| Arquivo                  | Conteúdo                                                            |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Exportação de módulos e interface pública.                          |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` e o portável `BareNullHook`.        |
| `src/driver/`            | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, fila de descritores e tabela de slots de crescimento sob pedido. |
| `src/future.rs`          | Tarefas de operação aguardando conclusão: estado, resultado de tamanho fixo, buffer de leitura e buffer de escrita. |
| `src/error.rs`           | Classificação de erros internos e decodificação de estado de conclusão. |
| `src/event_queue.rs`     | Fila de eventos compartilhada por montagem, diretórios e console.   |
| `src/op.rs`              | Códigos de operação do descritor, bits de opções e bits de flag de conclusão. |
| `src/fs.rs`              | Implementação de `FsDriver` e `BareFile`.                           |
| `src/fs_bulk.rs`         | Implementação de `FsBulkDirDriver`: diretórios em lote e informações de volume. |
| `src/net.rs`             | Implementação de `NetDriver`, `BareSock`, `BareUnboundSock` e `BareBufPool`. |
| `src/watch.rs`           | Implementação de `WatchDriver`, `BareDirWatch` e fila de eventos de diretório. |
| `src/mount.rs`           | Implementação de `MountWatchDriver`, `BareMountWatch` e fila de eventos de hotplug. |
| `src/shm.rs`             | Implementação de `ShmDriver` e `BareShmRegion`.                     |
| `src/proc.rs`            | Implementação de `ProcSpawnDriver` e consulta de estado de saída.   |
| `src/tty.rs`             | Implementação de `TtyDriver`, `BareRawGuard` e fila de eventos de console. |
| `src/signal.rs`          | Implementação de `SignalDriver`, `BareSignal` e entrega por bitmap de interrupção. |
| `tests/bare_sim.rs`      | Simulação determinística: injeção de conclusões, interrupções inter-núcleo, timeouts e cancelamentos. |
| `tests/bare_ext_sim.rs`  | Simulação de ganchos de domínio: enumeração de volumes, montagem, páginas compartilhadas, tarefas, console e sinais. |

## Uso e interface

O código de nível de placa implementa primeiro o gancho e depois entrega o driver à thread de loop:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Esqueleto do gancho de nível de placa: cada método lê ou aciona o hardware correspondente.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Lê o timer de nível de placa
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Revalida a geração de wake-up, depois wfi ou hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Dispara interrupção inter-núcleo
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Move conclusões pendentes de bloco para out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Move conclusões pendentes de rede para out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // A thread de loop primeiro expulsa os descritores temporizados, programa o dispositivo com eles e então aguarda conclusão ou wake-up inter-núcleo.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programa o dispositivo de bloco com item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` aceita `Arc<dyn BarePlatHook>`; o código de nível de placa pode reter um handle do mesmo gancho para injeção de interrupções, enquanto a thread de loop continua mantendo `Rc<BareDriver>`.

### Driver

- `new` / `new_on`: cria o driver e o handle de wake-up conforme `DriverCfg`; o processador lógico padrão é zero.
- `with_shared_hook`: cria o driver com um gancho compartilhado, facilitando a retenção da entrada de interrupção no lado de nível de placa.
- `now_ns`: lê o relógio monótono de nível de placa, satisfazendo simultaneamente `Clock`.
- `flush_submit`: move descritores temporizados para a fila de submissão acessível; com `submit_all` falso, move no máximo 32 por vez.
- `drain_blk_submit_li` / `drain_net_submit_li`: retira descritores por categoria de dispositivo e retorna a quantidade escrita.
- `submit_wait`: primeiro envia a requisição e depois esvazia os dois anéis de conclusão; na ausência de conclusão, entra em `wfi` conforme o tempo limite, retornando zero ao ser despertado por uma interrupção inter-núcleo.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: contagens de slots em trânsito, conclusões obsoletas, órfãos libertados pela conclusão após cancelamento, descritores em estágio e descritores pendentes de recolha.
- `local_wake`: retorna o `BareWake` apontando para este loop.
- `BareQueue` distingue filas de submissão de dispositivos de bloco e de rede; `slot_leak_cnt` reporta os slots ainda não devolvidos aquando da destruição do driver, para os testes de placa verificarem fugas.

### Plataforma e topologia

- `BarePlatform<H>` implementa `Platform`: `probe_topo` retorna um `BareTopo` de núcleo único, e `new_driver` constrói o gancho com `H::default()`; placas que exigem parâmetros em tempo de execução usam diretamente `BareDriver::new_on`.
- `BareTopo::new` (e `Default`) constrói uma topologia de desempenho homogénea de um só núcleo, `with_cpu_li` aceita a tabela de processadores própria da placa; `pin_current` regista o núcleo atual e `pin_verify` verifica o registo.
- `BareWake` implementa `RemoteWake`: `wake` incrementa o código de despertar e dispara uma interrupção inter-núcleo; `wake_from_core`, quando o núcleo de origem é o mesmo núcleo proprietário, apenas define a flag de pendente, sem disparar a interrupção.

### Sistema de arquivos

Com `fs` habilitado, implementa `FsDriver`; o tipo de handle é `BareFile` e `Cap::direct_io` é verdadeiro.

- Abrir, ler, escrever, sincronizar, ajustar tamanho, pré-alocar, sugerir acesso e fechar passam todos pela fila de submissão de bloco; buffers e caminhos são mantidos pela tarefa até a conclusão.
- `file_stat` e `fs_stat` copiam o `FileStat` devolvido pelo dispositivo do buffer de resultado do slot; o buffer de resultado tem 128 bytes fixos.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` e `fs_sync_dir` apenas devolvem o estado.
- `fs_read_dir` retorna `Unsupported`: registros de diretório carregam nomes de arquivo de tamanho variável, que a ABI de descritores de tamanho fixo não consegue representar; a placa precisa de seu próprio formato de registro.

### Rede

Com `net` habilitado, implementa `NetDriver`.

- `sock_open` aloca um número de soquete e envia um descritor de controle para a fila de submissão de rede; os bits de opções estão no módulo `op`; `sock_adopt` converte um handle não vinculado em um `BareSock` pertencente ao loop.
- `buf_pool_new` retorna `BareBufPool`, registrando o número de blocos e os bytes por bloco; é rejeitado se o número de blocos ou os bytes por bloco forem zero. `ManagedBuf` é `Vec<u8>`.
- `sock_close` passa pelo anel de conclusão de rede; ao concluir, o handle é devolvido.

### Monitoração

Com `watch` habilitado, implementa `WatchDriver`.

- `dir_watch_open` armazena o caminho e os bits de filtro, rejeitando filtro vazio; quando a placa detecta uma mudança de diretório na thread de loop, chama `inject_dir_event`, e o driver armazena o evento e desperta a tarefa correspondente.
- A destruição do handle de monitoração limpa seus eventos e waiters; mesmo sem `dir_watch_close` explícito, nada permanece.
- `dir_watch_next` remove todos os eventos daquele listener em uma única chamada; o mesmo listener pode ser aguardado simultaneamente por múltiplas tarefas, cada espera é registrada de forma independente, e o cancelamento remove apenas a si mesmo sem deixar eventos residuais.
- `dir_watch_close` é idempotente; eventos após o fechamento são descartados e esperas subsequentes retornam `Closed`.
- `proc_wait_exit` e `raw_fd_wait` utilizam o anel de conclusão de rede, decodificando respectivamente o estado de saída e a flag de prontidão; o manipulador de escuta de descritores brutos é `BareRawHandle`. Quando um subprocesso termina, a placa envia uma conclusão `PROC_WAIT` para o anel de rede, sem ramificações de consulta síncrona.

### Ganchos de domínio

Os hooks de domínio são todos guardados dentro do driver como `&'static dyn` e montados com `set_*_hook`. Um hook não montado faz com que a chamada correspondente devolva `Unsupported`, e `IoDriver::cap()` limpa o bit correspondente; a constante `CAP` continua a refletir as funcionalidades de tempo de compilação. `BareNullHook` é a implementação totalmente vazia do hook de plataforma, para testes e para o arranque de placas que ainda não têm hardware ligado.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` e `volume_info` sustentam `FsBulkDirDriver`; `mount_list` fornece o snapshot inicial para a monitoração de montagem. Registros de diretório são produzidos diretamente pela camada de volume somente leitura de nível de placa, sem passar por descritores de bloco.
- `MountWatchDriver` (`watch`): `mount_watch_open` sementeia o snapshot com um hook na primeira abertura; a placa reporta hot-plug via `inject_mount_event`, o driver atualiza o snapshot e desperta todas as tarefas em espera, e o mesmo listener suporta múltiplas esperas concorrentes. Quando a fila de um único listener ultrapassa 8 itens, é agregada em um único `Overflow`; o chamador deve reler `mount_list`. O handle carrega um identificador de proprietário; passá-lo a outro driver retorna `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` devolve a base de mapeamento direto e o handle físico a partir da pool de páginas físicas reservadas; o driver valida o alinhamento e o comprimento, e `BareShmRegion` devolve a quota via `shm_free` ao ser destruído. O alinhamento predefinido é 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` suporta até 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` assume, via `shm_adopt`, uma região já transferida, devolvendo `Unsupported` por omissão.
- `BareProcHook` (`proc`): `spawn` retorna o PID e os manipuladores dos pipelines de fluxos padrão, e `signal` envia um `ProcSignal`; quando um subprocesso termina, a placa envia uma conclusão `PROC_WAIT` no anel de rede, que é decodificada por `proc_wait_exit` como `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` retorna `TtyInfo`, `set_raw` retorna o estado raw anterior à transição; `BareRawGuard` restaura precisamente esse estado na destruição, podendo ser usado de forma segura em aninhamento. A placa reporta teclas, a tecla de aborto ou mudanças no tamanho da janela via `inject_tty_event`; `tty_next_event` desperta todas as tarefas em espera, e o mesmo console suporta múltiplas esperas concorrentes; o limite de eventos por chamada é `BARE_TTY_EVENT_MAX`, e os tipos de evento são `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): o manipulador de interrupções apenas define bits em um bitmap atômico, e `take_pending` esvazia a fila nos núcleos de ciclo; o driver armazena cada sinal no manipulador de escuta que o solicitou e desperta a tarefa, mesclando sinais duplicados. `inject_signal` permite que threads de ciclo enviem sinais diretamente. Os manipuladores de escuta também verificam a propriedade; manipuladores externos retornam `InvalidInput`.

## ABI do descritor

`BareSubmitItem` é um descritor `#[repr(C)]` com 12 campos (incluindo campos de padding explícito `_pad`); `slot_key` igual a zero indica apenas controle, sem coleta de conclusão. O módulo `op` fornece códigos de operação estáveis:

- Operações de arquivo de 1 a 16, operações de rede 32 e 33, operações de monitoração 48 e 49.
- `flag` carrega opções de abertura, nível de sincronização, sugestão de acesso ou direção de prontidão; `handle` é um handle de arquivo, soquete, monitoração ou processo; `off` com `arg0` e `arg1` carregam deslocamento e escalares adicionais; `addr` e `len` descrevem a entrada, `out_addr` e `out_len` descrevem a saída de tamanho fixo.

`BareDoneItem` é um registro `#[repr(C)]` de 16 bytes: `slot_key` aponta de volta ao slot, `res` é contagem de bytes, handle ou estado negativo, e `flag` é a flag de prontidão ou de saída. Estados negativos mapeiam para `IoError`, preservando o código original.

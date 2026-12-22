# hio_linux_sys

Base de primitivas de sistema exclusivas ao Linux da runtime do hio, partilhada entre o backend de conclusão `io_uring` e o backend de prontidão `epoll`: deteção de topologia, relógio monótono, TLS de kernel, varredura em lote de diretórios, derivação de processos, memória partilhada anónima, motor de sinais e monitorização de ficheiros e processos baseada em `inotify` e `pidfd`.

Os dois backends Linux possuem mecanismos de conclusão diferentes, mas as chamadas de sistema subjacentes são praticamente idênticas. Ao centralizar estas primitivas num único local, os backends mantêm apenas o laço de eventos e a ligação de contrato; as diferenças de kernel são expressas por `cfg` e por portas de características.

## Características principais

- Topologia lida de uma só vez: `probe_cpu_li` apenas lê a máscara de afinidade reportada pelo kernel e os atributos sysfs; as restrições de cpuset de contentores e de `taskset` aplicam-se naturalmente. Núcleos grandes/pequenos, nós NUMA e grupos de núcleos SMT são analisados em conjunto; `LinuxTopo` e `LinuxClock` implementam diretamente `Topology` e `Clock`.
- Separação entre fixação de núcleo e relógio: `pin_current` define a máscara de afinidade e a política de memória, `confine_current` confina a thread a um conjunto de CPUs preservando flexibilidade de agendamento, `pin_verify` revalida se a thread atual está apenas vinculada ao CPU de destino, `mono_now_ns` lê `CLOCK_MONOTONIC` em nanossegundos.
- O TLS do kernel mapeia a ABI do kernel de forma direta: `TlsCryptoInfo` e as três estruturas de chaves de registro seguem o layout byte a byte de `linux/tls.h`; tamanho, alinhamento e deslocamento são verificados por asserções em tempo de compilação, e os bytes das chaves são zerados com escrita `volatile` na destruição. `probe_kernel_tls` faz cache do resultado da detecção uma vez por processo; `install_ktls_stream` rejeita handles não-stream e delega para `install_ktls_key`; após sucesso, tenta ativar `TLS_TX_ZEROCOPY` (no kernel, `TLS_TX_ZEROCOPY_RO`, 5.19+) e `TLS_RX_EXPECT_NO_PAD` (6.0+); rejeição em kernels antigos não afeta a instalação.
- Motor de sinais a nível de processo: o manipulador `sigaction` apenas incrementa um contador de geração sem bloqueio e escreve no descritor de despertar registado; `LinuxSignalState` retém por latch a entrega nos bits pendentes por geração; a instalação `0 -> 1` e a restauração `1 -> 0` partilham uma única disposição por processo.
- Varredura de diretório em uma única passagem: `read_dir_bulk` itera `getdents64` em um único descritor de diretório, complementando metadados de cada entrada com `statx` no mesmo descritor; em kernels antigos, recorre a `fstatat`. O buffer de lote é reutilizado via armazenamento local da thread, alocado e zerado apenas na primeira vez. `volume_info` determina espaço e dobramento de maiúsculas/minúsculas com `statfs` e `FS_IOC_GETFLAGS`.
- Derivação de processos sem corrida: pesquisa de caminho, mesclagem de ambiente, codificação de argumentos, validação de descritores herdados e ligação de fluxos padrão são todas concluídas antes do `fork`; o processo filho apenas executa chamadas de sistema seguras para sinais assíncronos; falha de `execve` é propagada via pipe de erro close-on-exec e o processo filho é recolhido.
- Memória partilhada anónima selada: `shm_create` aloca via `memfd_create` e sela com `F_SEAL_SHRINK`, evitando conflitos de nomenclatura em `/dev/shm` e resíduos de desfalque; `shm_from_raw` verifica a validade do descritor antes de assumir a posse.
- Escuta de descritor único: o `LinuxDirWatch` mantém apenas um descritor `inotify` não bloqueante e um identificador de watch do kernel; os nomes dos eventos são analisados conforme os bytes brutos; `open_pidfd` e `reap_pidfd` aguardam a saída de subprocessos por meio de `pidfd`, com fallback para `waitpid` em kernels antigos. Múltiplas esperas no mesmo handle são registradas individualmente; o cancelamento remove apenas o registro atual; quando a transferência de liderança da sondagem não for concluída, o próximo aguardante ativo assume conforme o token registrado.

## Portas de características

| Nome da característica    | Ativa simultaneamente         | Nova capacidade                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Recursos padrão vazios | Nenhum | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) e módulo `topo` (topologia, vinculação a núcleos, `parse_cpu_list`, relógio monotônico) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls` | Nenhum | Módulo `ktls`: constantes `SOL_TLS`, `TCP_ULP` e `TLS_*`, estruturas de chaves de registro, `probe_kernel_tls`, `install_ktls_stream` e `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm` | `hio_posix/shm` | `LinuxShm`, `shm_create` e `unsafe shm_from_raw` |
| `signal` | `hio_posix/signal`, `hio_slab` e `parking_lot` | `LinuxSignal`, `LinuxSignalState` e `POSIX_SUPPORTED` reexportado |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Em alvos não-Linux, nenhum módulo é compilado; o crate ainda é construído normalmente, facilitando a verificação por fatiamento em todo o workspace.

## Disposição de ficheiros

- `src/lib.rs`: organização de módulos e portas de características.
- `src/topo.rs`: máscaras de afinidade, análise de núcleos grandes e pequenos e NUMA via sysfs, vinculação a núcleos, `parse_cpu_list` sem alocações em uma única passagem, CPU atual, `LinuxTopo`, `LinuxClock` e `mono_now_ns`.
- `src/eventfd.rs`: criação e drenagem do contador de despertar partilhado pelos dois backends Linux.
- `src/volume.rs`: geometria de blocos de volume e deteção de dobramento de maiúsculas/minúsculas, partilhada entre varredura de diretório em lote e instantâneo de montagem.
- `src/ktls.rs`: constantes do TLS do kernel, estruturas de chaves de registro, `probe_kernel_tls`, `install_ktls_stream` e `install_ktls_key` (recurso `ktls`).
- `src/signal.rs`: manipulador `sigaction`, slots de descritor de despertar, registo por processo e alças de sinal (característica `signal`).
- `src/fs_bulk.rs`: varredura em lote `getdents64` e metadados `statx` (característica `fs`).
- `src/proc.rs`: derivação `fork`/`execve` sem corrida, lista de descritores e entrega de sinais (característica `proc`).
- `src/shm.rs`: alocação, importação e mapeamento de memória partilhada `memfd` selada (característica `shm`).
- `src/watch.rs`: monitoramento de diretórios com `inotify`, espera pelo encerramento de processos com `pidfd` e máscaras de polling de descritores brutos (recurso `watch`); `drive_dir_watch`, `wait_proc_exit` e `wait_raw_fd` consolidam as únicas diferenças remanescentes nos fluxos de espera entre os dois back-ends do Linux.
- `src/mount.rs`: snapshot de `/proc/self/mountinfo`, diferenciação ordenada e escuta de montagens com `LinuxMountWatch` (recurso `watch`).

## Utilização e interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Retorna apenas os núcleos lógicos permitidos pela máscara de afinidade do kernel; cpuset de contentores e taskset aplicam-se naturalmente.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Vincula a thread atual e lê de volta para validação.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Relógio monótono em nanossegundos, origem arbitrária; apenas comparável com leituras do mesmo relógio.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologia e relógio

`probe_cpu_li` retorna os núcleos lógicos permitidos; `LinuxTopo` e `LinuxClock` implementam `Topology` e `Clock` respetivamente. `pin_current` vincula a thread, `confine_current` confina a thread a um conjunto de núcleos preservando flexibilidade de agendamento, `pin_verify` lê de volta para validação.

### TLS de kernel

`TlsCryptoInfo` e as chaves de registro de envio/recebimento seguem o layout de `linux/tls.h`; `probe_kernel_tls` faz cache do resultado da detecção uma vez; `install_ktls_stream` primeiro valida o handle de fluxo, e `install_ktls_key` instala a chave no socket.

### Monitorização de diretórios e processos

`LinuxDirWatch::open` cria a escuta `inotify`, e `drain_event_li` analisa os eventos conforme os bytes brutos; `open_pidfd` e `reap_pidfd` aguardam a saída de subprocessos, com fallback para `waitpid` em kernels antigos. Quando um handle que está sondando um descritor compartilhado é fechado, ele recebe um despertar e retorna o estado de fechamento; a remoção da escuta do kernel ocorre antes de qualquer callback de despertar, e a recriação da escuta no mesmo caminho dentro do callback mantém sua validade.

### Memória partilhada

`shm_create` aloca via `memfd_create` e sela com `F_SEAL_SHRINK`; `shm_from_raw` verifica a validade antes de assumir o descritor.

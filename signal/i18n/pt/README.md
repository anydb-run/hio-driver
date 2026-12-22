# hio_signal

Biblioteca da hio para monitoramento de sinais de processo multiplataforma, recarga a quente e desligamento elegante.

Em sistemas operacionais diferentes, a camada inferior expõe um contrato unificado de sinais por meio de `hio_trait::SignalDriver`. Com base nisso, a `hio_signal` mascara as diferenças de plataforma, oferecendo fluxos persistentes de múltiplos sinais, espera assíncrona única, fluxo unificado de controle de serviço `Control`, sinalizadores de recarga e desligamento sem bloqueio entre threads, além de monitoramento por callback com preparação síncrona.

No nível do contrato, recarga e encerramento são dois conjuntos de sinais mutuamente exclusivos: Unix usa `SIGHUP` para recarga, Windows usa o evento de fechamento do console para encerramento。Daemons, portanto, não confundem o fechamento de janela com recarga a quente, nem um sinal de hangup com encerramento。

Chamar `watch_with`, `ShutdownFlag::watch` ou `ReloadFlag::watch` completa a registration do handler de sinais do SO de forma síncrona antes do retorno. Um sinal que chegar imediatamente após o retorno é enfileirado pelo backend na fila do handle, evitando perda na janela antes da primeira agendamento da tarefa assíncrona.

## Avaliação de desempenho

${ ./bench.md }

## Recursos principais

- Sem compilação condicional por plataforma: o código é escrito de forma unificada para `SignalDriver` e `SignalSet`; apenas a feature `chan` (desativada por padrão) controla a ponte de canal `hio_chan`.
- Espera contínua sem perda de sinais: `Signal` mantém latching dos sinais assinados ao longo de sua vida útil; eventos que chegam entre duas chamadas `recv` são retornados imediatamente na próxima espera.
- Fluxo de controle unificado: `Control` recebe sinais de recarga e de encerramento em uma única `recv`, resolvendo-os em `ControlEvent` por categoria de sinal; quando o mesmo sinal pertence aos dois conjuntos, é tratado como recarga.
- Polling sem bloqueio entre threads: `ShutdownFlag` usa estado atômico de um byte para registrar se houve encerramento e qual `SignalKind` específico, enquanto `ReloadFlag` usa uma epoch monotonamente crescente para que múltiplas threads mantenham cursores independentes para checar recargas.
- Preparação síncrona contra condições de corrida: a abertura do monitoramento do backend antecede a criação das tarefas. Se a thread atual não estiver executando o executor `hio_exec`, o handle é liberado imediatamente e retorna `SignalError::NoRuntime`.

## Estrutura de arquivos

| Arquivo             | Conteúdo                                                                             |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Visão geral a nível de crate e exportação de símbolos públicos.                      |
| `src/error.rs`      | Definição de erros de `SignalError` e conversão para `io::Error`.                    |
| `src/signal.rs`     | Fluxo de sinais persistente `Signal`, esperas assíncronas de uso único e fluxo de controle unificado `Control`. |
| `src/flag.rs`       | Bandeira de encerramento `ShutdownFlag`, epoch de recarga `ReloadFlag`, guard de tarefa `SignalWatch` e monitores de callback. |
| `src/chan.rs`       | Ponte de canal sob a feature `chan`, que encaminha sinais como fluxos `hio_chan`.                              |
| `examples/watch.rs` | Demonstração de fluxo de controle unificado, polling de epoch de recarga e bandeira de encerramento em um backend simulado. |

## Uso e API

```rust
//! Executa um fluxo de controle de serviço unificado em um backend simulado determinístico:
//! distribui eventos de recarga e encerramento por meio de uma única alça [`Control`],

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// Prazo máximo de espera da thread de polling para um sinal de recarga.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Ambas as bandeiras são estado atômico compartilhado; threads de trabalho podem fazer polling
  // da epoch de recarga com cursores independentes, enquanto o executor mantém a alça de
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // monitoramento. Leia a epoch inicial antes de spawnar threads para não perder a primeira
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // recarga. Uma única alça de controle lida com os dois tipos de sinal: recarga continua
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // o processo, encerramento sai. O registro de sinais é completado de forma síncrona antes
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

A demonstração roda em um backend simulado determinístico, com saída no formato `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` é a epoch observada pela thread de polling; a segunda recarga leva mais tempo para aparecer, podendo ser `Some(1)` ou `Some(2)`.

## API

### Fluxos persistentes de sinais

`Signal<D>` fornece `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` e `close`.

- `open` valida estritamente que o conjunto é não vazio e que todos os sinais são suportados pelo backend atual, retornando `SignalError::EmptySet` ou `SignalError::Unsupported` conforme o caso.
- `open_supported` calcula a interseção entre o conjunto solicitado e as capacidades do backend; se a interseção é vazia, retorna `SignalError::Unsupported`. `shutdown` corresponde a `SignalSet::TERM`, `shutdown_all` a `SignalSet::SHUTDOWN`, e `reload` a `SignalSet::RELOAD`.

### Esperas assíncronas de uso único

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` e `reload` armam a alça durante uma única `await` e a liberam no retorno ou cancelamento. `wait_any` valida estritamente o conjunto de entrada; as demais funções de conveniência filtram automaticamente para o subconjunto suportado pela plataforma atual.

### Fluxo de controle de serviço unificado

`Control<D>` combina um conjunto de recarga e um conjunto de encerramento na mesma alça de monitoramento.

- `open` usa a combinação padrão: `SignalSet::SHUTDOWN` para encerramento, `SignalSet::RELOAD` para recarga.
- `with_set` aceita dois conjuntos personalizados; união vazia retorna `SignalError::EmptySet`, e se o backend não suporta nenhum, retorna `SignalError::Unsupported`.
- `set` retorna o conjunto de sinais efetivamente armado.
- `recv` aguarda o próximo evento, retornando `ControlEvent::Reload` ou `ControlEvent::Shutdown(SignalKind)`. Quando os conjuntos têm interseção, o sinal é tratado como `Reload`; por isso, conjuntos personalizados devem permanecer disjuntos, caso contrário sinais de encerramento serão rebaixados a recarga.
- `recv` recebe `&mut self`; o mesmo handle não pode iniciar dois `await` simultaneamente, e o contrato de que o driver registre apenas um despertador é garantido pelo sistema de tipos.
- `close` libera a alça de monitoramento.

### Bandeiras de encerramento e recarga entre threads

`ShutdownFlag` oferece `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, além de `watch`, `watch_shutdown` e `watch_shutdown_all`, que se vinculam ao executor atual.

`ReloadFlag` é um contador de epoch monotonamente crescente, fornecendo `new`, `epoch`, `trigger`, `changed`, `watch` e `watch_set`. `changed(&mut seen)` atualiza o cursor e retorna `true` quando a epoch avança; múltiplas threads mantendo cursores próprios podem observar a mesma recarga de forma independente, e várias recargas entre dois polls são agregadas em uma única observação, sem perda do valor de epoch.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` e `watch_control_with` retornam `SignalWatch`. `watch_control_with` aciona callbacks conforme `ControlEvent`, o que equivale a abrir `Control` de forma síncrona e encaminhar cada evento. Na destruição, `SignalWatch` desvincula a tarefa e mantém o monitoramento ativo; também é possível chamar `cancel`, `abort` ou `is_finished` para cancelar ativamente e consultar o estado.

### Ponte de canal

Após habilitar a feature `chan`, os sinais podem ser encaminhados como fluxos assíncronos `hio_chan`.

- `watch_to_chan` abre um conjunto de sinais e escreve cada `SignalKind` no `MAsyncTx` fornecido pelo chamador.
- `watch_chan` retorna `SignalKindChan`, ou seja, `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` retorna `ControlChan`, ou seja, `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` e `watch_shutdown_all_close` retornam simultaneamente o handle de monitoramento e o handle de fechamento do canal, para notificar os componentes downstream durante o desligamento; o primeiro envio, um erro no backend ou o cancelamento/aborto do monitoramento acionam o fechamento por broadcast.

Após todos os receptores serem liberados ou chamarem `SignalWatch::cancel`/`abort`, a tarefa de encaminhamento termina no próximo envio.

### Erros

`SignalError` distingue quatro categorias de estado: `Io` encaminha transparentemente erros do sistema subjacente, `EmptySet` indica um conjunto de sinais vazio, `Unsupported` indica que o backend não suporta o sinal solicitado, e `NoRuntime` indica que a thread atual não está no contexto de execução do `hio_exec`. Além disso, implementa `From<SignalError> for io::Error`.

## Detalhes da avaliação de desempenho

${ ./bench/detail.md }

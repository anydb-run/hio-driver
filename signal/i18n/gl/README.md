# hio_signal

Biblioteca de hio para supervisión multiplataforma de sinais de procesos, recarga en quente e apagado elegante.

Os diferentes sistemas operativos subxacentes ofrecen mediante `hio_trait::SignalDriver` un contrato unificado de sinais. Sobre esta capa, `hio_signal` oculta as diferenzas entre plataformas e proporciona fluxos persistentes de múltiples sinais, espera asíncrona dunha soa vez, un fluxo unificado de control de servizos `Control`, indicadores de recarga e apagado sen bloqueos entre fíos, así como supervisión de callbacks protexida contra condicións de carreira.

A recarga e a detención, a nivel de contrato, son dous conxuntos de sinais mutuamente excluíntes: Unix usa `SIGHUP` para recarga e Windows usa o evento de peche da consola para detención. Así, un proceso daemon non confundirá o peche da ventá coa recarga en quente, nin un descolgamento coa detención.

Chamar a `watch_with`, `ShutdownFlag::watch` ou `ReloadFlag::watch` completa de forma síncrona o rexistro do manexo de sinais do sistema operativo antes do retorno. Se un sinal chega inmediatamente despois do retorno, o motor colócao na fila do manexo, evitando que se perca durante a ventá anterior á primeira programación da tarefa asíncrona.

## Avaliación de rendemento

${ ./bench.md }

## Características principais

- Sen compilación condicional por plataforma: o código escríbese de forma unificada sobre `SignalDriver` e `SignalSet`; unicamente a funcionalidade `chan` (desactivada por defecto) controla a ponte de canles `hio_chan`.
- Agarda continua sen perda de sinais: `Signal` mantén de forma continuada os sinais suscritos ao longo da súa vida útil, e os eventos que cheguen entre dúas `recv` devolveranse de inmediato na seguinte agarda.
- Fluxo de control unificado: `Control` recibe simultaneamente sinais de recarga e detención cunha soa `recv` e resólveos por categoría de sinal como `ControlEvent`; cando o mesmo sinal pertenza aos dous conxuntos á vez, trátase como recarga.
- Rendemento sen bloqueo entre fíos: `ShutdownFlag` usa un estado atómico dun solo byte para registrar se hai detención e que `SignalKind` concreto, e `ReloadFlag` usa xeracións monotonamente crecentes para que múltiples fíos manteñan cada un o seu cursor para comprobar a recarga.
- Protexión contra condicións de carreira mediante activación síncrona: a supervisión do backend actívase antes de crear as tarefas; se o fío actual non está executando o executor `hio_exec`, libérase inmediatamente o descriptor e devólvese `SignalError::NoRuntime`.

## Disposición dos ficheiros

| Ficheiro                | Conteúdo                                                                                |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Resumo a nivel de paquete e exportación de símbolos públicos.                                                            |
| `src/error.rs`      | Definición do erro `SignalError` e conversión a `io::Error`.                                         |
| `src/signal.rs`     | Fluxo de sinais persistente `Signal`, agarda asíncrona dunha soa vez e fluxo de control unificado `Control`.                         |
| `src/flag.rs`       | Bandeira de detención `ShutdownFlag`, xeración de recarga `ReloadFlag`, garda de tarefa `SignalWatch` e monitorización con retrochamadas. |
| `src/chan.rs`       | Ponte de canles coa funcionalidade `chan`, que entrega os sinais como fluxos `hio_chan`.                              |
| `examples/watch.rs` | Demonstración do fluxo de control unificado, rendemento por xeración de recarga e bandeira de detención sobre un motor simulado.                          |

## Uso e interface

```rust
//! Nun motor de simulación determinista, executa o fluxo de control de servizo unificado: usa un único manexo [`Control`] para distribuír eventos de recarga e detención,
//! usa [`ReloadFlag`] para rastrexar a xeración de recarga entre fíos, e usa [`ShutdownFlag`] para registrar o sinal de detención.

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

/// Tempo máximo de agarda do fío de rendemento para un sinal de recarga.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // As dúas bandeiras son estados atómicos compartidos; o fío de traballo pode usar un cursor independente para render a xeración de recarga, mentres o executor segue a manter
  // o manexo de monitorización; ler a xeración inicial antes de arrancar o fío para evitar perder a primeira recarga se o fío se inicia tarde.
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

  // Un único manexo de control trata dous tipos de sinais: ao recibir recarga, continúa a executar; ao recibir detención, sae.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // O rexistro de sinais complétase de forma síncrona antes da primeira `await`; os sinais que cheguen inmediatamente despois do retorno colócanse na fila do motor e non se perden.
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

  // Inxéctanse sinais un a un e impélase o executor entre dúas inxeccións, asegurando que cada entrega se observe individualmente.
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

A demostración execútase sobre un motor de simulación determinista, e a saída ten a forma `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` é a xeración observada polo fío de rendemento; canto máis espere, verase a segunda recarga, polo que pode ser `Some(1)` ou `Some(2)`.

## Interface

### Fluxo de sinais persistente

`Signal<D>` ofrece `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` e `close`.

- `open` valida estritamente que o conxunto non estea baleiro e que todos os sinais estean soportados polo motor actual; en caso contrario, devólvese `SignalError::EmptySet` ou `SignalError::Unsupported`, respectivamente.
- `open_supported` fai a intersección entre o conxunto solicitado e a capacidade do motor; se a intersección está baleira, devólvese `SignalError::Unsupported`; `shutdown` corresponde a `SignalSet::TERM`, `shutdown_all` corresponde a `SignalSet::SHUTDOWN` e `reload` corresponde a `SignalSet::RELOAD`.

### Agarda asíncrona dunha soa vez

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` e `reload` arman o manexo durante a `await` única e libéranse ao devolver ou cancelar. `wait_any` valida estritamente o conxunto de entrada; as demais funcións de comodidade filtran automaticamente ao subconxunto soportado pola plataforma actual.

### Fluxo de control de servizo unificado

`Control<D>` combina un conxunto de recarga e un conxunto de detención nun mesmo manexo de monitorización.

- `open` usa a combinación por defecto: `SignalSet::SHUTDOWN` para detención e `SignalSet::RELOAD` para recarga.
- `with_set` acepta dous conxuntos personalizados; se a unión está baleira devólvese `SignalError::EmptySet`, e se o motor non soporta ningún dos dous devólvese `SignalError::Unsupported`.
- `set` devolve o conxunto de sinais realmente armado.
- `recv` agarda polo seguinte evento e devolve `ControlEvent::Reload` ou `ControlEvent::Shutdown(SignalKind)`. Cando os conxuntos teñan intersección, eses sinais trátanse como `Reload`; polo tanto, os conxuntos personalizados deben manterse disxuntos, ou os sinais de detención degradaríanse a recarga.
- `recv` recibe `&mut self`, polo que o mesmo descriptor non pode lanzar simultaneamente dúas esperas `await`; o sistema de tipos garante que o controlador rexistre unicamente un despertador.
- `close` libera o manexo de monitorización.

### Bandeiras de detención e recarga entre fíos

`ShutdownFlag` ofrece `new`, `hit`, `kind`, `set`, `set_kind` e `reset`, así como `watch`, `watch_shutdown` e `watch_shutdown_all`, vinculados ao executor actual.

`ReloadFlag` é un contador de xeración monotonamente crecente, que ofrece `new`, `epoch`, `trigger`, `changed`, `watch` e `watch_set`. `changed(&mut seen)` actualiza o cursor e devolve `true` cando a xeración avanza; múltiples fíos que manteñan cada un o seu cursor poden observar independentemente a mesma recarga, e varias recargas que cheguen entre dúas rendas agrúpanse nunha soa observación, pero o valor da xeración non se perde.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` e `watch_control_with` devolven `SignalWatch`. `watch_control_with` invoca callbacks segundo `ControlEvent`, o que equivale a activar síncronamente `Control` e reenviar cada evento. Ao destruírse, `SignalWatch` separa a tarefa e mantén activa a supervisión; tamén se poden chamar `cancel`, `abort` ou `is_finished` para desactivala activamente e consultar o seu estado.

### Ponte de canles

Ao activar a funcionalidade `chan`, os sinais poden reenviarse como fluxos asíncronos `hio_chan`.

- `watch_to_chan` activa o conxunto de sinais e escribe cada `SignalKind` no `MAsyncTx` proporcionado polo chamador.
- `watch_chan` devolve `SignalKindChan`, é dicir, `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` devolve `ControlChan`, é dicir, `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` e `watch_shutdown_all_close` devolven simultaneamente o descriptor de supervisión e o descriptor de peche da canle, para notificar as etapas posteriores durante o apagado; a primeira entrega, un erro no backend ou a cancelación/aborto da supervisión provocan a difusión dunha notificación de peche.

Cando todos os receptores se liberan ou se chama a `SignalWatch::cancel`/`abort`, a tarefa de reenvío remata na seguinte entrega.

### Erros

`SignalError` distingue catro tipos de estados: `Io` reenvía transparentemente os erros do sistema subxacente, `EmptySet` indica un conxunto de sinais baleiro, `Unsupported` indica que o backend non admite o sinal solicitado e `NoRuntime` indica que o fío actual non entrou no contexto de execución de `hio_exec`; ademais, implementa `From<SignalError> for io::Error`.

## Detalles da avaliación de rendemento

${ ./bench/detail.md }

# hio_signal

hio: biblioteca multiplataforma per a la supervisió de senyals de processos, la recàrrega en calent i l'apagada elegant.

Els diferents sistemes operatius subjacents ofereixen un contracte de senyals unificat mitjançant `hio_trait::SignalDriver`. Sobre aquesta base, `hio_signal` oculta les diferències entre plataformes i proporciona fluxos persistents de múltiples senyals, espera asincrònica d'un sol ús, un flux unificat de control de serveis `Control`, banderes de recàrrega i apagada sense bloqueig entre fils, així com una supervisió de retrocrida sincronitzada.

La recàrrega i l'aturada, al nivell de contracte, són dos conjunts de senyals mútuament excloents: Unix utilitza `SIGHUP` per a la recàrrega i Windows utilitza l'esdeveniment de tancament de la consola per a l'aturada. Per tant, els dimonis no interpretaran erròniament el tancament de la finestra com a recàrrega en calent ni el tall de connexió com a aturada.

La crida a `watch_with`, `ShutdownFlag::watch` o `ReloadFlag::watch` completa el registre del gestor de senyals del sistema operatiu de manera síncrona abans de tornar. Un cop un senyal arriba immediatament després del retorn, el backend el col·loca a la cua del mànec i no es perdrà durant la finestra abans de la primera programació de la tasca asíncrona.

## Avaluació de rendiment

${ ./bench.md }

## Característiques principals

- Compilació condicional sense dependències de plataforma: el codi s'escriu de manera unificada sobre `SignalDriver` i `SignalSet`; només la funcionalitat `chan` (desactivada per defecte) controla el pont de canals `hio_chan`.
- Espera contínua sense perdre senyals: `Signal` manté el reting dels senyals subscrits durant el seu cicle de vida; els esdeveniments que arribin entre dues crides a `recv` es retornaran immediatament a la propera espera.
- Flux de control unificat: `Control` rep senyals de recàrrega i aturada simultàniament amb un sol `recv` i els resol com a `ControlEvent` segons la categoria del senyal; quan el mateix senyal cau simultàniament en els dos conjunts, es tracta com a recàrrega.
- Polling lliure de pètols entre fils: `ShutdownFlag` utilitza un estat atòmic d'un byte per registrar si s'ha aturat i la `SignalKind` concreta; `ReloadFlag` utilitza una època monòtonament creixent perquè múltiples fils mantinguin cadascú un cursor per comprovar la recàrrega.
- Protecció sincronitzada contra condicions de carrera: la supervisió del backend s'activa abans que es creïn les tasques; si el fil actual no executa l'executador `hio_exec`, el descriptor es allibera immediatament i es retorna `SignalError::NoRuntime`.

## Distribució de fitxers

| Fitxer                | Contingut                                                                        |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Visió general del paquet i exportació de símbols públics.                        |
| `src/error.rs`      | Definició de l'error `SignalError` i conversió a `io::Error`.                   |
| `src/signal.rs`     | Flux de senyals persistent `Signal`, espera asíncrona d'un sol cop i flux de control unificat `Control`. |
| `src/flag.rs`       | Indicador d'aturada `ShutdownFlag`, època de recàrrega `ReloadFlag`, guardian de tasca `SignalWatch` i escolta de crides de retorn. |
| `src/chan.rs`       | Pont de canals amb la funcionalitat `chan`, que converteix l'enviament de senyals en un flux `hio_chan`.                              |
| `examples/watch.rs` | Demostració del flux de control unificat, polling d'èpoques de recàrrega i indicador d'aturada en un backend simulat. |

## Ús i interfície

```rust
//! Executa el flux de control de servei unificat en un backend simulat determinista: utilitza un únic mànec [`Control`] per distribuir esdeveniments de recàrrega i aturada,
//! utilitza [`ReloadFlag`] per fer el seguiment d'èpoques de recàrrega entre fils i [`ShutdownFlag`] per registrar senyals d'aturada.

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

/// Límit de temps d'espera del fil de polling en esperar el senyal de recàrrega.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Els dos indicadors són estat atòmic compartit; els fils de treball poden fer polling de l'època de recàrrega amb un cursor independent, mentre que l'executor continua mantenint
  // el mànec d'escolta; l'època inicial es llegeix abans d'iniciar el fil per evitar perdre la primera recàrrega si el fil s'arranca tard.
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

  // Un únic mànec de control gestiona simultàniament els dos tipus de senyals: en rebre una recàrrega continua executant-se, en rebre una aturada surt.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // El registre de senyals es completa de manera síncrona abans del primer await; els senyals que arribin immediatament després del retorn seran encoats pel backend i no es perdran.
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

  // S'injecten senyals un per un i s'impulsa l'executor entre dues injeccions, garantint que cada lliurament s'observi individualment.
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

La demostració s'executa en un backend simulat determinista i genera una sortida com `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` és l'època observada pel fil de polling; esperant més es veurà la segona recàrrega, per la qual cosa pot ser `Some(1)` o `Some(2)`.

## Interfície

### Flux de senyals persistent

`Signal<D>` ofereix `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` i `close`.

- `open` valida estricte que el conjunt no sigui buit i que tots els senyals siguin suportats pel backend actual; altrament, retorna `SignalError::EmptySet` o `SignalError::Unsupported` respectivament.
- `open_supported` calcula la intersecció entre el conjunt sol·licitat i les capacitats del backend; si la intersecció és buida, retorna `SignalError::Unsupported`; `shutdown` correspon a `SignalSet::TERM`, `shutdown_all` correspon a `SignalSet::SHUTDOWN` i `reload` correspon a `SignalSet::RELOAD`.

### Espera asíncrona d'un sol cop

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` i `reload` armen el mànec durant un sol `await` i el alliberen al retorn o a la cancel·lació. `wait_any` valida estricte el conjunt d'entrada; les altres funcions de comoditat filtran automàticament cap al subconjunt suportat a la plataforma actual.

### Flux de control de servei unificat

`Control<D>` integra un conjunt de recàrrega i un conjunt d'aturada en el mateix mànec d'escolta.

- `open` utilitza la combinació per defecte: `SignalSet::SHUTDOWN` per a l'aturada i `SignalSet::RELOAD` per a la recàrrega.
- `with_set` accepta dos conjunts personalitzats; si la unió és buida, retorna `SignalError::EmptySet`; si el backend no n'admets cap, retorna `SignalError::Unsupported`.
- `set` retorna el conjunt de senyals armat realment.
- `recv` espera el proper esdeveniment i retorna `ControlEvent::Reload` o `ControlEvent::Shutdown(SignalKind)`. Quan els conjunts tenen intersecció, aquell senyal es tracta com a `Reload`, per la qual cosa els conjunts personalitzats han de romandre disjunts; altrament, els senyals d'aturada es degradaran a recàrrega.
- `recv` pren `&mut self`; el mateix descriptor no pot iniciar simultàniament dues esperes `await`, i el contracte que el controlador només registri un únic despertador queda garantit pel sistema de tipus.
- `close` allibera el mànec d'escolta.

### Indicadors d'aturada i recàrrega entre fils

`ShutdownFlag` ofereix `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, així com `watch`, `watch_shutdown` i `watch_shutdown_all`, vinculats a l'executador actual.

`ReloadFlag` és un comptador d'èpoques monòtonament creixent que ofereix `new`, `epoch`, `trigger`, `changed`, `watch` i `watch_set`. `changed(&mut seen)` actualitza el cursor i retorna `true` quan l'època avança; múltiples fils que mantinguin cadascú un cursor poden observar independentment la mateixa recàrrega, les recàrregues múltiples que arribin entre dos pollings s'agruparan en una sola observació, però el valor de l'època no es perd.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` i `watch_control_with` retornen `SignalWatch`. `watch_control_with` invoca una retrocrida segons `ControlEvent` i equival a activar síncronament `Control` i reenviar cada esdeveniment. En destruir-se, `SignalWatch` desvincula la tasca i manté la supervisió activa; també es poden cridar `cancel`, `abort` o `is_finished` per desactivar-la activament o consultar-ne l'estat.

### Pont de canals

En activar la funcionalitat `chan`, els senyals es poden reenviar com a fluxos asincrònics `hio_chan`.

- `watch_to_chan` activa un conjunt de senyals i escriu cada `SignalKind` en el `MAsyncTx` proporcionat pel cridant.
- `watch_chan` retorna `SignalKindChan`, és a dir, `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` retorna `ControlChan`, és a dir, `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` i `watch_shutdown_all_close` retornen simultàniament el descriptor de supervisió i el descriptor de tancament del canal, per notificar els components descendents durant l'apagada; el primer enviament, un error del backend o la cancel·lació/interrompuda de la supervisió fan que es difongui el tancament.

Quan tots els receptors s'alliberen o criden `SignalWatch::cancel`/`abort`, la tasca de reenviament finalitza en el següent enviament.

### Errors

`SignalError` distingeix quatre tipus d'estats: `Io` reenvia transparentment els errors del sistema subjacent, `EmptySet` indica un conjunt de senyals buit, `Unsupported` indica que el backend no admet el senyal sol·licitat i `NoRuntime` indica que el fil actual no s'ha incorporat al context d'execució de `hio_exec`; a més, implementa `From<SignalError> for io::Error`.

## Detalls de l'avaluació de rendiment

${ ./bench/detail.md }

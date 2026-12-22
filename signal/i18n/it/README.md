# hio_signal

Libreria per il monitoraggio dei segnali di processo, il hot-reload e lo shutdown elegante su più piattaforme in hio.

I diversi sistemi operativi sottostanti espongono un contratto unificato per i segnali tramite `hio_trait::SignalDriver`. Su questa base, `hio_signal` nasconde le differenze tra piattaforme e offre flussi multipli e persistenti di segnali, attesa asincrona una tantum, un flusso unificato di controllo del servizio `Control`, flag di reload e shutdown senza lock cross-thread, oltre a listener a callback con attivazione sincrona.

Reload e shutdown sono, a livello di contratto, due insiemi di segnali mutualmente esclusivi: Unix usa `SIGHUP` per il reload, Windows usa l'evento di chiusura della console per lo shutdown. I daemon di conseguenza non confonderanno la chiusura di una finestra con un reload a caldo, né un hangup con uno shutdown.

Chiamare `watch_with`, `ShutdownFlag::watch` o `ReloadFlag::watch` completa in modo sincrono la registrazione del gestore di segnali del sistema operativo prima del ritorno. Anche se un segnale arriva immediatamente dopo il ritorno, viene inserito in coda dal backend nella coda del handle e non va perso nella finestra prima della prima schedulazione del task asincrono.

## Valutazione delle prestazioni

${ ./bench.md }

## Caratteristiche principali

- Nessuna compilazione condizionale per piattaforma: il codice è scritto in modo unificato verso `SignalDriver` e `SignalSet`; solo la feature `chan` (disattivata di default) controlla il bridge a canali `hio_chan`.
- Attese consecutive senza perdita di segnali: `Signal` continua a latchare i segnali sottoscritti per l'intera durata del ciclo di vita; gli eventi arrivati tra due chiamate a `recv` vengono restituiti immediatamente alla successiva attesa.
- Flusso di controllo unificato: `Control` riceve in un'unica chiamata a `recv` sia i segnali di reload che di shutdown, interpretandoli come `ControlEvent` in base alla categoria; quando lo stesso segnale appartiene a entrambi gli insiemi, viene trattato come reload.
- Polling senza lock tra thread: `ShutdownFlag` usa uno stato atomico di un byte per registrare se si è in shutdown e il corrispondente `SignalKind`; `ReloadFlag` usa una generazione monotonicamente crescente che consente a più thread di mantenere cursori indipendenti per il controllo del reload.
- Attivazione sincrona anti-race: l'apertura del listener del backend avviene prima della creazione dei task; se il thread corrente non sta eseguendo l'esecutore `hio_exec`, il handle viene rilasciato immediatamente e viene restituito `SignalError::NoRuntime`.

## Disposizione dei file

| File                | Contenuto                                                                           |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Panoramica a livello di pacchetto ed esportazione dei simboli pubblici.            |
| `src/error.rs`      | Definizione dell'errore `SignalError` e conversione in `io::Error`.               |
| `src/signal.rs`     | Flusso di segnali persistente `Signal`, attese asincrone una tantum e flusso di controllo unificato `Control`. |
| `src/flag.rs`       | Flag di shutdown `ShutdownFlag`, generazioni di reload `ReloadFlag`, guardia del task `SignalWatch` e ascolto di callback. |
| `src/chan.rs`       | Bridge a canali abilitato dalla feature `chan`, che inoltra i segnali come flussi `hio_chan`.                              |
| `examples/watch.rs` | Demo che esegue il flusso di controllo unificato, il polling delle generazioni di reload e i flag di shutdown su un backend simulato. |

## Utilizzo e interfaccia

```rust
//! Esegue il flusso di controllo del servizio unificato su un backend simulato deterministico: usa un singolo handle [`Control`] per distribuire eventi di reload e shutdown,
//! usa [`ReloadFlag`] per tracciare le generazioni di reload tra thread e [`ShutdownFlag`] per registrare i segnali di shutdown.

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

/// Limite di timeout per il thread di polling in attesa del segnale di reload.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Entrambi i flag sono stati atomici condivisi; i thread di lavoro possono usare cursori indipendenti per il polling delle generazioni di reload, mentre l'esecutore detiene
  // il handle di ascolto; leggere la generazione iniziale prima di avviare il thread per evitare di perdere il primo reload se il thread viene avviato in ritardo.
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

  // Un singolo handle di controllo gestisce contemporaneamente entrambe le categorie di segnali: al ricezione di un reload si continua a funzionare, al ricezione di uno shutdown si esce.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // La registrazione dei segnali è completata in modo sincrono prima del primo await; i segnali arrivati immediatamente dopo il ritorno vengono messi in coda dal backend e non vanno persi.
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

  // Iniettare i segnali uno alla volta e far avanzare l'esecutore tra due iniezioni, garantendo che ogni consegna venga osservata individualmente.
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

La demo si esegue su un backend simulato deterministico; l'output ha la forma `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` è la generazione osservata dal thread di polling: occorrerà attendere più a lungo per vedere il secondo reload, quindi potrebbe essere `Some(1)` o `Some(2)`.

## Interfaccia

### Flusso di segnali persistente

`Signal<D>` mette a disposizione `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` e `close`.

- `open` valida rigorosamente che l'insieme non sia vuoto e che tutti i segnali siano supportati dal backend corrente, restituendo rispettivamente `SignalError::EmptySet` o `SignalError::Unsupported`.
- `open_supported` calcola l'intersezione tra l'insieme richiesto e le capacità del backend; se l'intersezione è vuota restituisce `SignalError::Unsupported`. `shutdown` corrisponde a `SignalSet::TERM`, `shutdown_all` a `SignalSet::SHUTDOWN`, `reload` a `SignalSet::RELOAD`.

### Attesa asincrona una tantum

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` e `reload` armano il handle durante un singolo `await` e lo rilasciano al ritorno o all'annullamento. `wait_any` valida rigorosamente l'insieme in ingresso; le altre funzioni di convenienza filtrano automaticamente il sottoinsieme supportato dalla piattaforma corrente.

### Flusso di controllo del servizio unificato

`Control<D>` unisce un insieme di reload e un insieme di shutdown nello stesso handle di ascolto.

- `open` usa la combinazione predefinita: `SignalSet::SHUTDOWN` per lo shutdown, `SignalSet::RELOAD` per il reload.
- `with_set` accetta due insiemi personalizzati; se l'unione è vuota restituisce `SignalError::EmptySet`, se il backend non ne supporta nessuno restituisce `SignalError::Unsupported`.
- `set` restituisce l'insieme di segnali effettivamente armato.
- `recv` attende il prossimo evento e restituisce `ControlEvent::Reload` o `ControlEvent::Shutdown(SignalKind)`. Se gli insiemi hanno un'intersezione, il segnale corrispondente viene trattato come `Reload`; è quindi consigliabile mantenere gli insiemi personalizzati disgiunti, altrimenti i segnali di shutdown verrebbero degradati a reload.
- `recv` riceve `&mut self`: lo stesso handle non può avviare contemporaneamente due `await`; il contratto per cui il driver registra un solo risvegliatore è garantito dal sistema dei tipi.
- `close` rilascia il handle di ascolto.

### Flag di shutdown e reload tra thread

`ShutdownFlag` fornisce `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, oltre a `watch`, `watch_shutdown` e `watch_shutdown_all`, che si legano all'esecutore corrente.

`ReloadFlag` è un contatore di generazioni monotonicamente crescente che offre `new`, `epoch`, `trigger`, `changed`, `watch` e `watch_set`. `changed(&mut seen)` aggiorna il cursore e restituisce `true` quando la generazione avanza; più thread possono ciascuno mantenere un cursore per osservare indipendentemente lo stesso evento di reload. I più reload arrivati tra due polling vengono aggregati in un'unica osservazione, ma il valore di generazione non viene perso.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` e `watch_control_with` restituiscono `SignalWatch`. `watch_control_with` richiama le callback in base a `ControlEvent`, in modo equivalente ad aprire in modo sincrono `Control` e inoltrare ogni evento. Al momento della distruzione, `SignalWatch` separa il task mantenendo attivo l'ascolto; è inoltre possibile chiamare `cancel`, `abort` o `is_finished` per disattivare attivamente la protezione e interrogarne lo stato.

### Bridge a canali

Abilitando la feature `chan`, i segnali possono essere inoltrati come flussi asincroni `hio_chan`.

- `watch_to_chan` apre un insieme di segnali e scrive ogni `SignalKind` nell'`MAsyncTx` fornito dal chiamante.
- `watch_chan` restituisce `SignalKindChan`, ovvero `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` restituisce `ControlChan`, ovvero `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` e `watch_shutdown_all_close` restituiscono contemporaneamente il handle di ascolto e quello di chiusura del canale, per notificare i downstream durante lo shutdown; la prima consegna, un errore del backend o la cancellazione/interruzione dell'ascolto fanno tutti broadcast della chiusura.

Una volta che tutti i destinatari vengono rilasciati o chiamano `SignalWatch::cancel`/`abort`, il task di inoltro termina alla consegna successiva.

### Errori

`SignalError` distingue quattro categorie di stato: `Io` inoltra in modo trasparente gli errori di sistema sottostanti, `EmptySet` indica un insieme di segnali vuoto, `Unsupported` indica che il backend non supporta il segnale richiesto, e `NoRuntime` indica che il thread corrente non si trova nel contesto di esecuzione di `hio_exec`; inoltre, è implementata la conversione `From<SignalError> for io::Error`.

## Dettagli della valutazione delle prestazioni

${ ./bench/detail.md }

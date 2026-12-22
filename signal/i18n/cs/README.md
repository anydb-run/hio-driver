# hio_signal

Knihovna hio pro napříčplatformní naslouchání procesním signálům, horké obnovování a elegantní ukončení.

Různé operační systémy na nižší úrovni poskytují jednotné signálové rozhraní prostřednictvím `hio_trait::SignalDriver`. Nad tímto rozhraním `hio_signal` maskuje platformní rozdíly a nabízí trvalé vícesignálové proudy, jednorázové asynchronní čekání, jednotný tok řízení služby `Control`, bezuzamkovací příznaky reload a ukončení napříč vlákny a synchronizované callbackové naslouchání.

Hot reload a shutdown jsou na úrovni smlouvy dvě vzájemně exkluzivní množiny signálů: Unix používá `SIGHUP` pro hot reload, Windows používá událost zavření konzole pro shutdown. Daemon proto neomylí zavření okna s hot reloadem ani SIGHUP se shutdownem.

Volání `watch_with`, `ShutdownFlag::watch` nebo `ReloadFlag::watch` synchronně dokončí registraci signálového handleru operačního systému ještě před návratem. Signál dorazící ihned po návratu zařadí backend do fronty handle, takže se neztratí v okně před prvním naplánováním asynchronní úlohy.

## Vyhodnocení výkonu

${ ./bench.md }

## Klíčové vlastnosti

- Žádné podmíněné kompilování podle platformy: kód se jednotně píše vůči `SignalDriver` a `SignalSet`; pouze feature `chan` (ve výchozím nastavení vypnutá) ovládá kanálový most `hio_chan`.
- Nepřerušené čekání bez ztráty signálů: `Signal` v průběhu životního cyklu neustále uchovává (latch) podané signály; událost dorazivší mezi dvěma `recv` se při následujícím čekání vrátí okamžitě.
- Unifikovaný ovládací tok: `Control` přijímá signály hot reload i shutdown jedním `recv` a rozkládá je dle kategorie signálu do `ControlEvent`; pokud se signál nachází současně v obou množinách, zpracuje se jako hot reload.
- Bezzámkové vykrádání mezi vlákny: `ShutdownFlag` používá jednobytový atomový stav k zaznamenání, zda došlo k shutdownu a konkrétní `SignalKind`; `ReloadFlag` používá monotónně rostoucí epochu, aby každé vlákno samostatně sledovalo kurzor a ověřovalo hot reload.
- Synchronizované nasazení proti závodům: otevření backendového naslouchání předchází odvození úloh; pokud aktuální vlákno nespouští exekutor `hio_exec`, handle se okamžitě uvolní a vrátí se `SignalError::NoRuntime`.

## Uspořádání souborů

| Soubor              | Obsah                                                                               |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Přehled balíku a export veřejných symbolů.                                          |
| `src/error.rs`      | Definice chyby `SignalError` a konverze do `io::Error`.                             |
| `src/signal.rs`     | Trvalý signálový proud `Signal`, jednorázové asynchronní čekání a unifikovaný ovládací tok `Control`. |
| `src/flag.rs`       | Ukonesovací vlajka `ShutdownFlag`, epocha hot reloadu `ReloadFlag`, strážce úlohy `SignalWatch` a kallbackové naslouchání. |
| `src/chan.rs`       | Kanálový most při zapnutém feature `chan`, který doručuje signály jako proud `hio_chan`.                              |
| `examples/watch.rs` | Demonstrace unifikovaného ovládacího toku, vykrádání epochy hot reloadu a ukončovací vlajky na simulačním backendu. |

## Použití a rozhraní

```rust
//! Běh unifikovaného ovládacího toku služby na deterministickém simulačním backendu: jeden [`Control`] handle rozděluje události hot reload i shutdown,
//! [`ReloadFlag`] sleduje epochu hot reloadu mezi vlákny a [`ShutdownFlag`] zaznamenává signál shutdownu.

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

/// Horní hranice časového limitu pro čekání vykrádajícího vlákna na signál hot reloadu.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Obě vlajky jsou sdílený atomový stav; pracovní vlákna mohou nezávislým kurzorem vykrádat epochu hot reloadu, executor drží
  // naslouchací handle; před spuštěním vlákna se přečte počáteční epocha, aby pozdní start vlákna nezmeškal první hot reload.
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

  // Jeden ovládací handle zpracovává obě kategorie signálů: po hot reloadu pokračuje, po shutdownu končí.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Registrace signálů se synchronně dokončí před prvním await; signály dorazující ihned po návratu zařadí backend do fronty, takže se neztratí.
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

  // Signály se vstřikovávají jednotlivě a mezi dvěma vstříknutími se spouští executor, aby se každé předání samostatně pozorovalo.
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

Demonstrace běží na deterministickém simulačním backendu, výstup má tvar `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` je epocha pozorovaná vykrádajícím vláknem; druhý hot reload je vidět až při delším čekání, takže může být `Some(1)` i `Some(2)`.

## Rozhraní

### Trvalý signálový proud

`Signal<D>` poskytuje `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` a `close`.

- `open` přísně ověří, že množina není prázdná a všechny signály jsou podporovány aktuálním backendem, jinak vrátí `SignalError::EmptySet` nebo `SignalError::Unsupported`.
- `open_supported` bere průsek požadované množiny s možnostmi backendu; pokud je průsek prázdný, vrátí `SignalError::Unsupported`. `shutdown` odpovídá `SignalSet::TERM`, `shutdown_all` odpovídá `SignalSet::SHUTDOWN`, `reload` odpovídá `SignalSet::RELOAD`.

### Jednorázové asynchronní čekání

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` a `reload` aktivují handle po dobu jednoho `await` a uvolní ho při návratu nebo zrušení. `wait_any` přísně ověří vstupní množinu, zbývající helper funkce automaticky filtrují na množinu podporovanou aktuální platformou.

### Unifikovaný ovládací tok služby

`Control<D>` sloučí množinu signálů pro hot reload a množinu pro shutdown do jednoho naslouchacího handle.

- `open` používá výchozí kombinaci: `SignalSet::SHUTDOWN` pro shutdown, `SignalSet::RELOAD` pro hot reload.
- `with_set` přijímá vlastní množiny; pokud je sjednocení prázdné, vrátí `SignalError::EmptySet`, pokud backend nepodporuje žádný ze signálů, vrátí `SignalError::Unsupported`.
- `set` vrátí skutečně aktivovanou množinu signálů.
- `recv` čeká na další událost a vrátí `ControlEvent::Reload` nebo `ControlEvent::Shutdown(SignalKind)`. Pokud se množiny překrývají, příslušný signál se zpracuje jako `Reload`; vlastní množiny by tedy měly být disjunktní, jinak se shutdown signál sníží na hot reload.
- `recv` bere `&mut self`, takže se se stejným handlem nelze současně spustit dva await; smlouva, že driver zaregistruje pouze jednoho buditele, zajišťuje typový systém.
- `close` uvolní naslouchací handle.

### Ukonesovací a přetahovací vlajky mezi vlákny

`ShutdownFlag` nabízí `new`, `hit`, `kind`, `set`, `set_kind`, `reset` a také `watch`, `watch_shutdown` a `watch_shutdown_all` svázané s aktuálním exekutorem.

`ReloadFlag` je monotónně rostoucí epochový počítadlo, poskytuje `new`, `epoch`, `trigger`, `changed`, `watch` a `watch_set`. `changed(&mut seen)` při posunu epochy aktualizuje kurzor a vrátí `true`; každé vlákno drží vlastní kurzor a samostatně pozoruje tentýž hot reload, více hot reloadů mezi dvěma vykrádáními se sloučí do jednoho pozorování, ale hodnota epochy se neztratí.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` a `watch_control_with` vracejí `SignalWatch`. `watch_control_with` volá callback podle `ControlEvent`, což odpovídá synchronnímu otevření `Control` a následnému přeposílání jednotlivých událostí. Při destrukci `SignalWatch` se úloha oddělí, ale naslouchání zůstane aktivní; aktivní ukončení a ověření stavu lze provést také pomocí `cancel`, `abort` nebo `is_finished`.

### Kanálový most

Po zapnutí feature `chan` lze signály přeposílat jako asynchronní proud `hio_chan`.

- `watch_to_chan` otevře sadu signálů a zapíše každý `SignalKind` do `MAsyncTx` poskytnutého volajícím.
- `watch_chan` vrací `SignalKindChan`, tedy `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` vrací `ControlChan`, tedy `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` a `watch_shutdown_all_close` současně vracejí handle naslouchání a handle uzavření kanálu, které slouží k upozornění dolních vrstev při ukončení; první doručení, chyba backendu nebo zrušení/přerušení naslouchání vysílají uzavření.

Jakmile jsou všechny příjemci uvolněni nebo se zavolá `SignalWatch::cancel`/`abort`, úloha přeposílání skončí při příštím doručení.

### Chyby

`SignalError` rozlišuje čtyři kategorie stavů: `Io` transparentně přeposílá chyby nižšího systému, `EmptySet` označuje prázdnou sadu signálů, `Unsupported` označuje, že backend požadovaný signál nepodporuje, a `NoRuntime` označuje, že aktuální vlákno není v kontextu exekutoru `hio_exec`; navíc implementuje `From<SignalError> for io::Error`.

## Podrobnosti vyhodnocení výkonu

${ ./bench/detail.md }

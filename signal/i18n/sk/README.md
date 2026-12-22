# hio_signal

knižnica hio pre platformovo nezávislé monitorovanie procesných signálov, hot reload a elegantné ukončenie.

Rôzne operačné systémy na nižšej úrovni poskytujú cez `hio_trait::SignalDriver` jednotné signálové rozhranie. Na tomto základe `hio_signal` maskuje platformové rozdiely a ponúka trvalé viacsignálové toky, jednorazové asynchrónne čakanie, jednotný tok riadenia služby `Control`, bezlockové príznaky reloadu a ukončenia naprieč vláknami a synchronizované spätné volania na monitorovanie.

Prehiavanie a ukončenie na vrste zmluvy sú dve navzájom výhradné množiny signálov: Unix používa `SIGHUP` na prehiavanie, Windows používa udalosť zatvorenia konzoly na ukončenie. Démon tak nenechá zavretie okna vyhodnotiť ako prehiavanie, ani odpojenie ako ukončenie.

Volanie `watch_with`, `ShutdownFlag::watch` alebo `ReloadFlag::watch` synchronne dokončí registráciu signálových procesorov operačného systému pred návratom. Ak signál príde okamžite po návrate, backend ho zaradí do fronty handle, takže sa nestratí v medzere pred prvim plánovaním asynchrónnej úlohy.

## Hodnotenie výkonu

${ ./bench.md }

## Kľúčové vlastnosti

- Bez platformovo podmieneného kompilovania: kód sa jednotne píše voči `SignalDriver` a `SignalSet`; iba feature `chan` (predvolene vypnutá) ovláda kanálový mostík `hio_chan`.
- Neprerušované čakanie bez straty signálov: `Signal` počas životného cyklu neustále latching odberané signály; udalosti, ktoré prídu v medzere medzi dvomi `recv`, sa okamžite vrátia pri ďalšom čakaní.
- Jednotný tok riadenia: `Control` jedným `recv` prijíma zároveň signály prehiavania aj ukončenia a dekoduje ich podľa kategórie signálu do `ControlEvent`; ak ten istý signál patrí do oboch množín, spracuje sa ako prehiavanie.
- Bezuzamkovanie medzi-vlákenny polling: `ShutdownFlag` jednobajtovým atomickým stavom zaznamenáva, či došlo k ukončeniu a konkrétne `SignalKind`; `ReloadFlag` monotónne rastúcimi generáciami umožňuje viacerým vláknám udržiavať vlastné kurzory na kontrolu prehiavania.
- Synchronizovaná ochrana proti pretekom: backendové monitorovanie sa spustí pred vytvorením úloh; ak aktuálne vlákno nespúšťa exekútor `hio_exec`, okamžite sa uvoľní handle a vráti sa `SignalError::NoRuntime`.

## Rozloženie súborov

| Súbor | Obsah |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs` | Prehľad balíčka a export verejných symbolov. |
| `src/error.rs` | Definícia chyby `SignalError` a konverzia do `io::Error`. |
| `src/signal.rs` | Perzistentný signálový prúd `Signal`, jednorazové asynchrónne čakanie a jednotný tok riadenia `Control`. |
| `src/flag.rs` | Vlajka ukončenia `ShutdownFlag`, generácia prehiavania `ReloadFlag`, strážca úlohy `SignalWatch` a kallbackové sledovanie. |
| `src/chan.rs`       | Kanálový mostík pri zapnutom feature `chan`, ktorý doručuje signály ako tok `hio_chan`.                              |
| `examples/watch.rs` | Demo jednotného toku riadenia, pollingu generácie prehiavania a vlajky ukončenia na simulovanom backendi. |

## Použitie a rozhranie

```rust
//! Spúšťa jednotný tok riadenia služby na deterministickom simulovanom backendi: jedným handle [`Control`] distribuuje udalosti prehiavania a ukončenia,
//! [`ReloadFlag`] sleduje generácie prehiavania medzi vláknami, [`ShutdownFlag`] zaznamenáva signály ukončenia.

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

/// Časový limit na čakanie pollujúceho vlákna na signál prehiavania.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Obe vlajky sú zdieľaný atomický stav; pracovné vlákno môže pollovať generáciu prehiavania nezávislým kurzorom, výkonník pokračuje v držaní
  // počúvacieho handle; pred spustením vlákna sa prečíta počiatočná generácia, aby sa pri oneskorenom spustení vlákna nezmeškalo prvé prehiavanie.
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

  // Jeden riadiaci handle spracuje oboj typ signálov: po prejme prehiavania pokračuje, po prejme ukončenia ukončí.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Registrácia signálov sa synchronne dokončí pred prvim await; signál, ktorý príde okamžite po návrate, zaradí backend do fronty a nestratí sa.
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

  // Signály sa injektujú po jednom a medzi dvomi injekciami sa poháňa výkonník, čo zabezpečí, že každý odovzdanie sa pozoruje samostatne.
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

Demo beží na deterministickom simulovanom backendi, výstup má tvar `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` je generácia pozorovaná pollujúcim vlákom; dlhšie čakanie zobrazí druhé prehiavanie, takže môže byť `Some(1)` alebo `Some(2)`.

## Rozhranie

### Perzistentný signálový prúd

`Signal<D>` ponúka `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` a `close`.

- `open` prísne overuje, že množina nie je prázdna a všetky signály podporuje aktuálny backend; inak vráti `SignalError::EmptySet` alebo `SignalError::Unsupported`.
- `open_supported` vypočíta prienik požadovanej množiny a schopností backendu; ak je prienik prázdny, vráti `SignalError::Unsupported`; `shutdown` zodpovedá `SignalSet::TERM`, `shutdown_all` zodpovedá `SignalSet::SHUTDOWN`, `reload` zodpovedá `SignalSet::RELOAD`.

### Jednorazové asynchrónne čakanie

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` a `reload` počas jedného `await` zbrojú handle a pri návrate alebo zrušení ho uvoľnia. `wait_any` prísne overuje vstupnú množinu, ostatné užitočné funkcie automaticky filtroujú na podmnožinu podporovanú aktuálnou platformou.

### Jednotný tok riadenia služby

`Control<D>` zlúči množinu prehiavania a množinu ukončenia do jedného počúvacieho handle.

- `open` používa predvolenú kombináciu: `SignalSet::SHUTDOWN` pre ukončenie, `SignalSet::RELOAD` pre prehiavanie.
- `with_set` prijíma dve vlastné množiny; ak je zjednotenie prázdne, vráti `SignalError::EmptySet`; ak backend nepodporuje ani jeden, vráti `SignalError::Unsupported`.
- `set` vráti skutočne zbrojenú množinu signálov.
- `recv` čaká na ďalšiu udalosť a vráti `ControlEvent::Reload` alebo `ControlEvent::Shutdown(SignalKind)`. Ak sa množiny prekrývajú, daný signál sa spracuje ako `Reload`, preto vlastné množiny by mali byť disjunkčné, inak sa signál ukončenia zníži na prehiavanie.
- `recv` berie `&mut self`, takže z rovnakého handle nemožno súčasne spustiť dva await; typový systém zaručuje, že driver zaregistruje iba jeden budič.
- `close` uvoľní počúvaci handle.

### Medzivilkenné vlajky ukončenia a prehiavania

`ShutdownFlag` poskytuje `new`, `hit`, `kind`, `set`, `set_kind`, `reset` a `watch`, `watch_shutdown`, `watch_shutdown_all` viazané na aktuálny exekútor.

`ReloadFlag` je monotónny generičný počítadlo, ponúka `new`, `epoch`, `trigger`, `changed`, `watch` a `watch_set`. `changed(&mut seen)` pri posune generácie aktualizuje kurzor a vráti `true`; viaceré vlákna si držia vlastné kurzory a nezávisle pozorujú rovnaké prehiavanie, viaceré prehiavania prichádzajúce medzi dvomi pollujúcimi sa zlúčia do jedného pozorovania, ale hodnota generácie sa nestratí.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` a `watch_control_with` vracajú `SignalWatch`. `watch_control_with` volá spätné volanie podľa `ControlEvent` a je ekvivalentné synchronickému otvoreniu `Control` s následným preposielaním jednotlivých udalostí. Počas deštrukcie `SignalWatch` sa úloha oddelí a monitorovanie zostane aktívne; možno zavolať `cancel`, `abort` alebo `is_finished` na zrušenie a prieskum stavu.

### Kanálový mostík

Pri zapnutí feature `chan` možno signály preposielať ako asynchrónne toky `hio_chan`.

- `watch_to_chan` otvorí množinu signálov a zapisuje každý `SignalKind` do `MAsyncTx` poskytnutého volajúcim.
- `watch_chan` vracia `SignalKindChan`, teda `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` vracia `ControlChan`, teda `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` a `watch_shutdown_all_close` zároveň vracajú handle monitorovania a handle uzavretia kanála, ktoré slúžia na upozornenie dolných vrstiev pri ukončení; prvé doručenie, chyba backendu alebo zrušenie či prerušenie monitorovania spustia vysielanie oznámenia o uzavretí.

Keď všetky prijímače uvoľnia svoje referencie alebo zavolajú `SignalWatch::cancel`/`abort`, úloha preposielania sa pri nasledujúcom doručení ukončí.

### Chyby

`SignalError` rozlišuje štyri kategórie stavov: `Io` transparentne preposiela chyby nižšieho systému, `EmptySet` označuje prázdnu množinu signálov, `Unsupported` označuje, že backend daný signál nepodporuje, a `NoRuntime` označuje, že aktuálne vlákno nevstúpilo do kontextu exekútora `hio_exec`; zároveň implementuje `From<SignalError> for io::Error`.

## Podrobnosti hodnotenia výkonu

${ ./bench/detail.md }

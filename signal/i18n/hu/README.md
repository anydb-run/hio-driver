# hio_signal

Az hio platformfüggetlen folyamatjel-figyelő, forró újratöltési és elegáns leállítási könyvtára.

Az alacsonyabb rétegben a különböző operációs rendszerek `hio_trait::SignalDriver` révén nyújtják az egységes jel-szerződést. E felett az `hio_signal` elrejteti a platformkülönbségeket, és biztosít tartós többjeles áramokat, egyszeri aszinkron várakozást, egységes szolgáltatásvezérlési áramot (`Control`), szálközösi zárolásmentes újratöltési és leállítási jeleket, valamint szinkron felfegyverzett visszahívó figyelőket.

Az újratöltés és a leállás szerződésrétegen két egymást kizáró jelhalmaz: az Unix a `SIGHUP`-ot használja újratöltésre, a Windows a konzollezárás-eseményt leállásra. Ezért a démon nem keveri össze az ablak bezárását melegen újratöltéssel, és nem kezeli a függőt leállásként.

A `watch_with`, `ShutdownFlag::watch` vagy `ReloadFlag::watch` meghívása a visszatérés előtt szinkronban leköti a működőrendszer jelkezelő regisztrálását. Ha egy jel a visszatérés után azonnal beérkezik, a backend a fogantyú-sorban sorbaállítja, így nem esik el az aszinkron feladat első ütemezése előtti ablakban.

## Teljesítmény-elemzés

${ ./bench.md }

## Fő funkciók

- Platformfüggetlen kondicionális fordítás: egységesen a `SignalDriver` és `SignalSet` felé írva; kizárólag a `chan` funkció (alapból kikapcsolva) vezérli az `hio_chan` csatorna-hidalást.
- Folyamatos várakozás jelvesztés nélkül: a `Signal` élettartama alatt folyamatosan reteszeltezi az előfizetett jeleket; a két `recv` között beérkező esemény a következő várakozásnál azonnal visszatér.
- Egységes vezérlőfolyam: a `Control` egyetlen `recv`-vel egyszerre fogad újratöltési és leállító jeleket, jelkategóriánként `ControlEvent`-ként oldja fel; ha egy jel egyszerre mindkét halmazba tartozik, újratöltésként kezeli.
- Fonalközi zárolás nélküli lekérdezés: a `ShutdownFlag` egybytes atomi állapottal rögzíti, hogy leállás történt-e és milyen konkrét `SignalKind`, a `ReloadFlag` monoton növekvő generációval teszi lehetővé, hogy több fonal külön-külön kurzorral ellenőrizze az újratöltést.
- Szinkron felfegyverzett versenyfeltétel-megelőzés: a backend figyelő megnyitása a feladat-születés előtt történik; ha a jelenlegi szál nem futtatta az `hio_exec` futtatót, a kezet azonnal felszabadítja és `SignalError::NoRuntime`-t ad vissza.

## Fájl elrendezése

| Fájl                | Tartalom                                                                            |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Csomagszintű áttekintés és nyilvános szimbólumok exportálása.                       |
| `src/error.rs`      | A `SignalError` hibatípus definiálása és az `io::Error`-ba alakítása.               |
| `src/signal.rs`     | Tartós jeláram (`Signal`), egyszeri aszinkron várakozás és egységes vezérlőfolyam (`Control`). |
| `src/flag.rs`       | Leállító jelző (`ShutdownFlag`), újratöltési generáció (`ReloadFlag`), feladat-őr (`SignalWatch`) és visszahívó-figyelés. |
| `src/chan.rs`       | A `chan` funkció alatti csatorna-hidalás, amely a jeleket `hio_chan` áramként továbbítja.                              |
| `examples/watch.rs` | Egységes vezérlőfolyam, újratöltési generációs lekérdezés és leállító jelző demója szimulációs backenden. |

## Használat és interfész

```rust
//! Determinisztikus szimulációs backenden egységes szolgáltatás-vezérlőfolyam futtatása: egy [`Control`] fogantyúval terjeszti szét az újratöltési és leállító eseményeket,
//! [`ReloadFlag`]-gal fonalak között követi nyomon az újratöltési generációkat, [`ShutdownFlag`]-gal rögzíti a leállító jelet.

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

/// A lekérdező fonal újratöltési jelre várakozásának időlimitje.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Mindkét jelző megosztott atomi állapot; a munkafonalk külön kurzorral tudja lekérdezni az újratöltési generációt, a futtató továbbra is fenntartja a
  // figyelő fogantyút; a fonal indítása előtt olvassa ki az induló generációt, hogy a fonal késői indulásakor ne csússzon el az első újratöltés.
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

  // Egyetlen vezérlő fogantyú kezel mindkét jel típust: újratöltésnél továbbfut, leállításkor kilép.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // A jelregisztráció az első `await` előtt szinkronban megtörténik; a visszatérés után azonnal beérkező jeleket a backend sorbaállítja, így nem esnek el.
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

  // Jeleket egyenként ad be, és a beállítások között hajtja a futtatót, hogy minden kiszállítást külön megfigyeljen.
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

A demó determinisztikus szimulációs backenden fut; a kimenet olyan, mint: `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. A `polled` a lekérdező fonal által észlelt generáció – ha tovább vár, láthatja a második újratöltést, így `Some(1)` vagy `Some(2)` lehet.

## Interfész

### Tartós jeláram

A `Signal<D>` biztosítja a `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` és `close` metódusokat.

- Az `open` szigorúan ellenőrzi, hogy a halmaz ne üres legyen és minden jelt az aktuális backend támogasson, ellenkező esetben `SignalError::EmptySet` vagy `SignalError::Unsupported` hibát ad vissza.
- Az `open_supported` a kért halmaz és a backend képességek metszését veszi; ha a metszet üres, `SignalError::Unsupported`-ot ad vissza; a `shutdown` a `SignalSet::TERM`-nek, a `shutdown_all` a `SignalSet::SHUTDOWN`-nak, a `reload` a `SignalSet::RELOAD`-nak felel meg.

### Egyszeri aszinkron várakozás

A `ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` és `reload` egyetlen `await` alatt aktíválják a fogantyút, és a visszatérés vagy megszakítás esetén felszabadítják. A `wait_any` szigorúan ellenőrzi a bemeneti halmazt, a többi kényelmi függvény automatikusan szűri az aktuális platform által támogatott részhalmazra.

### Egységes szolgáltatás-vezérlőfolyam

A `Control<D>` egy újratöltési halmazt és egy leállító halmazt egyesít ugyanabba a figyelő fogantyúba.

- Az `open` az alapértelmezett kombinációt használja: `SignalSet::SHUTDOWN` leállásra, `SignalSet::RELOAD` újratöltésre.
- A `with_set` egyedi halmazpárt fogad el; ha az unió üres, `SignalError::EmptySet`-t, ha a backend egyiket sem támogatja, `SignalError::Unsupported`-t ad vissza.
- A `set` a ténylegesen aktíválható jelhalmazt adja vissza.
- A `recv` a következő eseményre vár, és `ControlEvent::Reload`-t vagy `ControlEvent::Shutdown(SignalKind)`-ot ad vissza. Ha a halmazok metszete nem üres, az ilyen jel `Reload`-ként kezelődik; ezért egyedi halmazok esetén érdemes üres metszetet fenntartani, különben a leállító jeleket újratöltésként lefokozzák.
- A `recv` `&mut self`-t vár; ugyanazon a kezen nem indítható egyszerre két `await`, a vezérlő egyetlen ébresztőt regisztrál szerződését a tipesystem garantálja.
- A `close` felszabadítja a figyelő fogantyút.

### Fonalközi leállító és újratöltési jelzők

A `ShutdownFlag` biztosítja a `new`, `hit`, `kind`, `set`, `set_kind`, `reset` metódusokat, valamint a jelenlegi futtatóhoz kötött `watch`, `watch_shutdown`, `watch_shutdown_all` funkciókat.

A `ReloadFlag` monoton generációszámláló; biztosítja a `new`, `epoch`, `trigger`, `changed`, `watch` és `watch_set` metódusokat. A `changed(&mut seen)` generációhaladásakor frissíti a kurzort és `true`-t ad vissza; több fonal külön-külön tartja a saját kurzorát, így egymástól függetlenül figyelhetsz egy ugyanazon újratöltésre. Két lekérdezés között beérkező több újratöltés egy megfigyelésbe olvad, de a generációérték nem veszik el.

A `watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` és `watch_control_with` `SignalWatch`-t ad vissza. A `watch_control_with` a `ControlEvent` szerint hívja a visszahívókat, ekvivalens azzal, ha szinkron nyitjuk a `Control`-t és eseményről eseményre továbbítjuk. A `SignalWatch` elpusztításakor leválasztja a feladatot, de a figyelő érvényes marad; a `cancel`, `abort` vagy `is_finished` hívásával aktívan lemondhatunk és leírhatjuk az állapotot.

### Csatorna-hidalás

A `chan` funkció engedélyezésével a jeleket `hio_chan` aszinkron áramként továbbíthatjuk.

- A `watch_to_chan` megnyitja a jelhalmazt és minden `SignalKind`-ot ír a hívó által biztosított `MAsyncTx`-be.
- A `watch_chan` `SignalKindChan`-t ad vissza, azaz `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`-t.
- A `watch_control_chan` `ControlChan`-t ad vissza, azaz `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`-t.
- A `watch_shutdown_close` és `watch_shutdown_all_close` egyszerre adja vissza a figyelő kezét és a csatorna bezáró kezét, hogy leállás esetén értesítse a downstream-ot; az első továbbítás, a backend hiba vagy a figyelő lemondása/megszüntetése mind bezárást sugároz.

Ha az összes fogadó felszabadul vagy `SignalWatch::cancel`/`abort`-ot hív, a továbbító feladat a következő továbbításnál befejeződik.

### Hibák

A `SignalError` négy állapotot különböztet meg: `Io` átlátszóan továbbítja az alacsonyabb réteg rendszerhibáit, `EmptySet` üres jelhalmazt jelöl, `Unsupported` azt jelzi, hogy a backend nem támogatja a kért jelet, `NoRuntime` azt jelzi, hogy a jelenlegi szál nem lépett be az `hio_exec` futtatókontextusba; valamint implementálja a `From<SignalError> for io::Error`-t.

## Teljesítmény-elemzés részletei

${ ./bench/detail.md }

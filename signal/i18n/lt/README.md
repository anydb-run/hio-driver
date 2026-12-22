# hio_signal

hio – platformoms nepriekštinga procesų signalų stebėjimo, karštojo atnaujinimo ir elegantiško išjungimo biblioteka.

Skirtingos žemutinės operacinės sistemos per `hio_trait::SignalDriver` teikia vienodą signalų sutartį. Remiantis ja, `hio_signal` užmaskuoja platformų skirtumus ir suteikia nuolatinę daugiasignalų srautą, vienkartinę asinchroninę laukimą, vienodą paslaugos valdymo srautą `Control`, tarp gijų be užraktų veikiančius atnaujinimo ir išjungimo žymenis bei sinchroniškai paruoštus grįžtamojo paskelbimo stebėjimus.

Perkrova ir sustabdymas kontraktų lygmenyje yra dvi tarpusavyi nesikertančios signalų aibės: Unix naudoja `SIGHUP` perkrovai, o Windows – konsolės uždarymo įvykį sustabdymui. Dėl to fono procesas nesusimaišins uždarymo langelio su karštu perkrovimu ir nesusimaišins atjungimo su sustabdymu.

Šaukiant `watch_with`, `ShutdownFlag::watch` ar `ReloadFlag::watch`, operacinės sistemos signalų valdytojo registracija sinchroniške būdu atliekama prieš grąžinant. Jei signalas atkeliauja iškart po grąžinimo, jis bus įdėtas į galinio stebėjimo rankos eilę ir nebus prarastas laikotarpiu iki asinchroninės užduoties pirmojo plano.

## Našumo vertinimas

${ ./bench.md }

## Pagrindinės savybės

- Be platformoms sąlyginio kompiliavimo: kodas vieningai rašomas remiantis `SignalDriver` ir `SignalSet`, o tik `chan` funkcija (numatytai išjungta) valdo `hio_chan` kanalo tilto.
- Nuolatinis laukimas be signalų praradimo: `Signal` visą gyvavimo laiką fiksuoja prenumeruotus signalus; įvykiai, pasiekti tarp dviejų `recv` paskambinimų, grąžinami iškart sekančiame laukime.
- Vientisas valdymo srautas: `Control` vienu `recv` vienu metu priima perkrovos ir sustabdymo signalus, išskaičiuoja juos pagal signalo kategoriją į `ControlEvent`; kai tas pats signalas patenka į abias aibes, jis apdorojamas kaip perkrova.
- Tarpgrotelių be užraktų žymeklinė prieiga: `ShutdownFlag` naudoja vieno baito atominę būsena, kad įrašytų, ar sustabdyta, ir konkretų `SignalKind`, o `ReloadFlag` – monotoniškai didėjančias kartas, kad kelios grotelės savarankiškai laikytų žymeklius perkrovos patikrai.
- Sinchroninis paruošimas nuo lenktynių: galinio stebėjimo paleidimas vyksta anksčiau nei užduočių kūrimas; jei dabartinėje gijoje nevykdomas `hio_exec` vykdytojas, rankena nedelsiant atleidžiama ir grąžinamas `SignalError::NoRuntime`.

## Failų išdėstymas

| Failas                | Turinys                                                                               |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Paketo apžvalga ir viešų simbolių eksportas.                                          |
| `src/error.rs`      | `SignalError` klaidų apibrėžimas ir `io::Error` konversija.                           |
| `src/signal.rs`     | Nuolatinis signalų srautas `Signal`, vienkartinis asinchroninis laukimas ir vieningas paslaugos valdymo srautas `Control`. |
| `src/flag.rs`       | Sustabdymo žymuo `ShutdownFlag`, perkrovos karta `ReloadFlag`, užduoties sargyba `SignalWatch` ir grįžtalinių funkcijų stebėjimas. |
| `src/chan.rs`       | `chan` funkcijos kanalo tiltas – signalus perduoda kaip `hio_chan` srautą.                              |
| `examples/watch.rs` | Vientaso paslaugos valdymo srauto, perkrovos kartos žymeklinės prieigos ir sustabdymo žymo demonstracija simuliacijos gale. |

## Naudojimas ir sąsaja

```rust
//! Vientaso paslaugos valdymo srauto demonstracija deterministiniame simuliacijos gale: vienu [`Control`] rankseliu skiriami perkrovos ir sustabdymo įvykiai,
//! [`ReloadFlag`] naudojamas tarpgrotelių perkrovos kartų stebėjimui, o [`ShutdownFlag`] – sustabdymo signalo įrašymui.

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

/// Žymeklinės prieigos grotelės perkrovos signalo laukimo laiko viršutinė riba.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Abi žymenys naudoja bendrą atominę būsena, darbinės grotelės gali naudoti nepriklausomus žymeklius
  // perkrovos kartų žymekliniui skaičiavimui, o vykdytojas toliau laiko stebėjimo ranką; prieš sukurdami grotelę perskaitykite pradinę kartą, kad vėliau nesulauktumėte pirmos perkrovos.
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

  // Viena valdymo ranka vienu metu apdoruoja abu signalų tipus: gavus perkrovą – toliau veikiamas, gavus sustabdymą – baigiamas.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Signalų registracija atliekama sinchroniške būdu prieš pirmąjį `await`; iškart po grąžinimo atkeliaujantys signalai bus įdėti į galinio stebėjimo eilę ir nebus prarasti.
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

  // Signalai įleidžiami po vieną, tarp dviejų įvedimų varomas vykdytojas, kad kiekvienas pristatymas būtų atskirai stebimas.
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

Demonstracija vykdoma deterministiniame simuliacijos gale, išvestis panaši į `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` – žymeklinės prieigos grotelės pastebėta karta; ilgesnis laukimas parodo antrą perkrovą, todėl reikšmė gali būti `Some(1)` arba `Some(2)`.

## Sąsaja

### Nuolatinis signalų srautas

`Signal<D>` teikia `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` ir `close`.

- `open` griežtai patikrina, kad aibė neli tuščia ir visi signalai palaikomi dabartinio galinio stebėjimo, kitu atveju atskirai grąžinamas `SignalError::EmptySet` arba `SignalError::Unsupported`.
- `open_supported` sukuria prašomos aibės ir galinio stebėjimo gebėjimų sankirtą; jei sankirta tuščia, grąžinamas `SignalError::Unsupported`; `shutdown` atitinka `SignalSet::TERM`, `shutdown_all` – `SignalSet::SHUTDOWN`, o `reload` – `SignalSet::RELOAD`.

### Vienkartinis asinchroninis laukimas

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` ir `reload` vienkartinio `await` metu paruošia ranką ir ją atleidžia grąžinus arba atšaukus. `wait_any` griežtai patikrina įvesties aibę, o kiti patogių funkcijos automatiškai filtruoja į dabartinės platformos palaikomą pakraštį.

### Vientisas paslaugos valdymo srautas

`Control<D>` sujungia vieną perkrovos aibę ir vieną sustabdymo aibę į tą pačią stebėjimo ranką.

- `open` naudoja numatytą kombinaciją: `SignalSet::SHUTDOWN` sustabdymui, `SignalSet::RELOAD` perkrovai.
- `with_set` priima dvi sukuriamas aibes; jei junginys tuščias, grąžinamas `SignalError::EmptySet`, o jei galinis stebėjimas nė vieno nepalaiko, grąžinamas `SignalError::Unsupported`.
- `set` grąžina iš tikrųjų paruoštą signalų aibę.
- `recv` laukia kito įvykio, grąžindamas `ControlEvent::Reload` arba `ControlEvent::Shutdown(SignalKind)`. Kai aibės turi sankirtą, tas signalas apdorojamas kaip `Reload`, todėl sukuriamos aibės turėtų likti nesikertančios, kitaip sustabdymo signalas bus sumažintas iki perkrovos.
- `recv` priima `&mut self`, todėl ta pati rankena negali vienu metu pradėti dviejų `await` operacijų; tipo sistema užtikrina, kad tvarkyklė registruotų tik vieną pažadinimo priemonę.
- `close` atleidžia stebėjimo ranką.

### Tarpgrotelių sustabdymo ir perkrovos žymenys

`ShutdownFlag` suteikia `new`, `hit`, `kind`, `set`, `set_kind`, `reset` bei su dabartiniu vykdytoju susietus `watch`, `watch_shutdown` ir `watch_shutdown_all`.

`ReloadFlag` yra monotoniškai didėjantis kartų skaitiklis, teikiantis `new`, `epoch`, `trigger`, `changed`, `watch` ir `watch_set`. `changed(&mut seen)` kartai perkėlus atnaujina žymeklį ir grąžina `true`; kelios grotelės, savarankiškai turinčios žymeklius, gali nepriklausomai stebėti tą pačią perkrovą, o kelios perkrovos tarp dviejų žymeklinių paskambinimų sujungiamos į vieną stebėjimą, bet kartos reikšmė neprarandama.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` ir `watch_control_with` grąžina `SignalWatch`. `watch_control_with` veikia pagal `ControlEvent` grįžtamąjį skambutį – tai prilygsta sinchroniniam `Control` įjungimui ir kiekvieno įvykio perdavimui. `SignalWatch` destrukcijos metu užduotis atskiriama, o stebėjimas išlieka veikiantis; galima taip pat aktyviai atšaukti apsaugą ir sužinoti būseną, iškviečiant `cancel`, `abort` arba `is_finished`.

### Kanalo tilto

Įjungus `chan` funkciją, signalus galima perduoti kaip `hio_chan` asinchroninį srautą.

- `watch_to_chan` įjungia signalų rinkinį ir kiekvieną `SignalKind` įrašo į kviečiamojo suteiktą `MAsyncTx`.
- `watch_chan` grąžina `SignalKindChan`, t. y. `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` grąžina `ControlChan`, t. y. `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` ir `watch_shutdown_all_close` kartu grąžina stebėjimo rankeną bei kanalo uždarymo rankeną, kad išjungimo metu būtų pranešta tolesniems vartotojams; uždarymas transliuojamas atlikus pirmąjį perdavimą, kilus galinio komponento klaidai arba atšaukus bei nutraukus stebėjimą.

Kai visi gavėjai atleidžia išteklius arba iškviečia `SignalWatch::cancel`/`abort`, perdavimo užduotis baigiasi perkitą kartą perduodant.

### Klaidos

`SignalError` skiria keturias būsenas: `Io` skaidriai perduoda žemiau esančios sistemos klaidas, `EmptySet` reiškia tuščią signalų rinkinį, `Unsupported` – kad galinis komponentas nepalaiko prašomo signalo, o `NoRuntime` – kad dabartinė gija nepateko į `hio_exec` vykdymo kontekstą; taip pat įgyvendintas `From<SignalError> for io::Error`.

## Išsamus našumo vertinimas

${ ./bench/detail.md }

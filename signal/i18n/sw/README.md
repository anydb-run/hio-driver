# hio_signal

Maktaba ya usikilizaji wa ishara za michakato, upakiaji upya wa joto, na kuzimika kwa ustadi katika majukwaa mbalimbali.

Mifumo tofauti ya uendeshaji katika tabaka la chini hutoa mkataba uliowekewa kawaida wa ishara kwa njia ya `hio_trait::SignalDriver`. Juu ya hilo, `hio_signal` huficha tofauti za jukwaa na kutoa mikondo ya ishara nyingi zinazodumu, kusubiri kwa njia ya asinkroni mara moja, mtiririko uliowekewa kawaida wa udhibiti wa huduma `Control`, alama za upakiaji upya na kuzimika zisizohitaji kufuli kati ya nyuzi, pamoja na usikilizaji wa kurejea unaotegemewa kwa usawazishaji.

Kupakia upya na kuzima ni seti mbili za ishara zinazokinzana tayari katika safu ya mkataba: Unix hutumia `SIGHUP` kwa kupakia upya, huku Windows ikitumia tukio la kufunga console ili kuzima. Kwa hiyo, daemon haitachukua kufunga dirisha kama kupakia upya papo hapo kwa makosa, wala kuchukua kukatika kwa mawasiliano kama kuzima.

Kuita `watch_with`, `ShutdownFlag::watch` au `ReloadFlag::watch` hukamilisha usajili wa kishughulikia ishara cha mfumo wa uendeshaji kwa usawazaji kabla ya kurejeshwa. Hata ishara ikifika mara tu baada ya kurejeshwa, backend huiweka kwenye foleni ya kishikilio, hivyo haipotezi katika kipindi kabla ya kazi ya asynchronous kupangwa kwa mara ya kwanza.

## Tathmini ya utendaji

${ ./bench.md }

## Sifa kuu

- Usanifishaji usiotegemea jukwaa: mnyororo unalenga `SignalDriver` na `SignalSet` kwa usawa; kipengele cha `chan` (kimezimwa chaguo-msingi) pekee kinadhibiti kiungio cha njia ya `hio_chan`.
- Kungojea mfululizo bila kupoteza ishara: `Signal` huhifadhi ishara zilizosajiliwa katika maisha yake yote, na matukio yanayofika kati ya miito miwili ya `recv` hurejeshwa mara moja kwenye kungojea kunachofuata.
- Mtiririko moja wa udhibiti: `Control` hutumia `recv` moja kupokea ishara za kupakia upya na kuzima kwa pamoja, na kuzichanganua kuwa `ControlEvent` kulingana na aina ya ishara; ishara inayokuwa katika seti zote mbili kwa wakati mmoja hushughulikiwa kama kupakia upya.
- Uchunguzi kati ya nyuzi bila kufuli: `ShutdownFlag` hutumia hali ya atomiki ya baiti moja kurekodi kama kuzima kumetokea na `SignalKind` husika, huku `ReloadFlag` ikitumia kizazi kinachoongezeka bila kupungua ili nyuzi nyingi zihifadhi kila moja kielezi chake cha kukagua kupakia upya.
- Ulinzi dhidi ya mashindano kwa usawazishaji: usikilizaji wa nyuma huanzishwa kabla ya kuzalishwa kwa kazi; ikiwa nyuzi ya sasa haijatekeleza utekelezaji wa `hio_exec`, kifaa kitatolewa mara moja na `SignalError::NoRuntime` itarudishwa.

## Mpangilio wa faili

| Faili               | Yaliyomo                                                                            |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Muhtasari wa kifurushi na usafirishaji wa alama za umma.                            |
| `src/error.rs`      | Ufafanuzi wa hitilafu `SignalError` na ubadilishaji wa `io::Error`.                  |
| `src/signal.rs`     | Mtiririko endelevu wa ishara `Signal`, kungojea mara moja kwa njia ya asynchronous na mtiririko moja wa udhibiti `Control`. |
| `src/flag.rs`       | Bendera ya kuzima `ShutdownFlag`, kizazi cha kupakia upya `ReloadFlag`, mlinzi wa kazi `SignalWatch` na kusikiliza callback. |
| `src/chan.rs`       | Kiungio cha njia chini ya kipengele cha `chan`, kinachotuma ishara kama mtiririko wa `hio_chan`.                              |
| `examples/watch.rs` | Onyesho la kuendesha mtiririko moja wa udhibiti, uchunguzi wa kizazi cha kupakia upya na bendera ya kuzima kwenye backend ya uigaji. |

## Matumizi na API

```rust
//! Endesha mtiririko moja wa udhibiti wa huduma kwenye backend ya uigaji yenye uhakika: tumia kishikilio kimoja cha [`Control`] kusambaza matukio ya kupakia upya na kuzima,
//! Tumia [`ReloadFlag`] kufuatilia vizazi vya kupakia upya kati ya nyuzi, na [`ShutdownFlag`] kurekodi ishara ya kuzima.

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

/// Kikomo cha juu cha muda wa kusubiri kwa thread inayochunguza ishara ya kupakia upya.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Bendera zote mbili ni hali za atomiki zinazoshirikiwa; nyuzi za kazi zinaweza kutumia vielezi huru kuchunguza kizazi cha kupakia upya, huku executor ikiendelea kushikilia
  // kishikilio cha kusikiliza; soma kizazi cha awali kabla ya kuzindua thread ili kuepuka kukosa kupakia upya kwa mara ya kwanza ikiwa thread itaanza kuchelewa.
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

  // Kishikilio kimoja cha udhibiti hushughulikia aina zote mbili za ishara: endelea kuendesha inapopokea kupakia upya, na toka inapopokea kuzima.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Usajili wa ishara hukamilika kwa usawazaji kabla ya await ya kwanza; ishara zinazofika mara tu baada ya kurejeshwa huwekwa foleni na backend badala ya kupotea.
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

  // Ingiza ishara moja baada ya nyingine na endesha executor kati ya kila uingizaji, ili kuhakikisha kuwa kila ishara inayowasilishwa inaonekana kivyake.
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

Onyesho hili huendeshwa kwenye backend ya uigaji yenye uhakika, na matokeo yake huwa ya umbo kama `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` ni kizazi kilichoonwa na thread inayochunguza; inahitaji kusubiri muda mrefu zaidi ili kuona kupakia upya kwa mara ya pili, hivyo inaweza kuwa `Some(1)` au `Some(2)`.

## API

### Mtiririko endelevu wa ishara

`Signal<D>` hutoa `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` na `close`.

- `open` huthibitisha kwa ukali kuwa seti si tupu na kwamba ishara zote zinaungwa mkono na backend ya sasa; vinginevyo hurejesha `SignalError::EmptySet` au `SignalError::Unsupported` mtawalia.
- `open_supported` huchukua makutano ya seti iliyoombwa na uwezo wa backend; makutano yakiwa matupu, hurejesha `SignalError::Unsupported`; `shutdown` hulingana na `SignalSet::TERM`, `shutdown_all` hulingana na `SignalSet::SHUTDOWN`, na `reload` hulingana na `SignalSet::RELOAD`.

### Kungojea mara moja kwa njia ya asynchronous

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` na `reload` huweka kishikilio tayari wakati wa `await` moja na kukitoa inaporejeshwa au kufutwa. `wait_any` huthibitisha seti ya ingizo kwa ukali; function nyingine za urahisi huchuja kiotomatiki ili kubaki na subset inayoungwa mkono na jukwaa la sasa.

### Mtiririko moja wa udhibiti wa huduma

`Control<D>` huunganisha seti moja ya kupakia upya na seti moja ya kuzima kwenye kishikilio kimoja cha kusikiliza.

- `open` hutumia mchanganyiko chaguomsingi: `SignalSet::SHUTDOWN` kwa kuzima na `SignalSet::RELOAD` kwa kupakia upya.
- `with_set` hupokea seti mbili maalum; muungano ukiwa mtupu hurejesha `SignalError::EmptySet`, na backend isipounga mkono hata ishara moja hurejesha `SignalError::Unsupported`.
- `set` hurejesha seti halisi ya ishara zilizowekwa tayari.
- `recv` hungojea tukio linalofuata na kurejesha `ControlEvent::Reload` au `ControlEvent::Shutdown(SignalKind)`. Seti zikiwa na makutano, ishara hiyo hushughulikiwa kama `Reload`; kwa hiyo, seti maalum zinapaswa kutokutana, vinginevyo ishara za kuzima zitapunguzwa hadi kuwa kupakia upya.
- `recv` huchukua `&mut self`; kifaa kimoja hakiwezi kuanzisha `await` mbili kwa wakati mmoja, na mkataba wa kwamba dhaufu inasajili mwamuzi mmoja tu huhakikishwa na mfumo wa aina.
- `close` hutoa kishikilio cha kusikiliza.

### Bendera za kuzima na kupakia upya kati ya nyuzi

`ShutdownFlag` hutoa `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, pamoja na `watch`, `watch_shutdown`, na `watch_shutdown_all` zinazohusishwa na utekelezaji wa sasa.

`ReloadFlag` ni kihesabi cha kizazi kinachoongezeka bila kupungua, na hutoa `new`, `epoch`, `trigger`, `changed`, `watch` na `watch_set`. `changed(&mut seen)` husasisha kielezi kizazi kinapokwenda mbele na kurejesha `true`; nyuzi nyingi zikinawa na vielezi vyao zinaweza kuona kupakia upya kumoja kwa uhuru. Marudio kadhaa ya kupakia upya yanayofika kati ya uchunguzi mara mbili huchanganywa kuwa uangalizi mmoja, lakini thamani ya kizazi haipotezi.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` na `watch_control_with` hurejesha `SignalWatch`. `watch_control_with` hurejea kulingana na `ControlEvent`, sawa na kufungua `Control` kwa usawazishaji kisha kuwasilisha kila tukio. Wakati `SignalWatch` inapopotea, hutenganisha kazi lakini hudumisha usikilizaji kuwa halali; pia inaweza kuita `cancel`, `abort` au `is_finished` ili kufuta usikilizaji na kuangalia hali.

### Kiungio cha njia

Baada ya kuwezesha kipengele cha `chan`, ishara zinaweza kuwasilishwa kama mtiririko wa asinkroni wa `hio_chan`.

- `watch_to_chan` hufungua mkusanyiko wa ishara na kuandika kila `SignalKind` katika `MAsyncTx` iliyotolewa na mwezi.
- `watch_chan` hurejesha `SignalKindChan`, yaani `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` hurejesha `ControlChan`, yaani `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` na `watch_shutdown_all_close` hurejesha kwa wakati mmoja kifaa cha usikilizaji na kifaa cha kufunga njia, ili kuuarifu sehemu ya chini wakati wa kuzimika; usafirishaji wa kwanza, hitilafu ya nyuma, au kufuta/kukomesha usikilizaji, yote hutuma ujumbe wa kufunga.

Baada ya wapokeaji wote kuachana na vifaa au kuita `SignalWatch::cancel`/`abort`, kazi ya usafirishaji hamaisha wakati wa usafirishaji unaofuata.

### Hitilafu

`SignalError` hutoa aina nne za hali: `Io` inasafirisha hitilafu za mfumo wa chini bila kubadilisha chochote, `EmptySet` inamaanisha mkusanyiko tupu wa ishara, `Unsupported` inamaanisha kwamba nyuma haiungii ishara iliyoombwa, na `NoRuntime` inamaanisha kwamba nyuzi ya sasa haijaingia katika muktadha wa utekelezaji wa `hio_exec`; pia inatekeleza `From<SignalError> for io::Error`.

## Maelezo ya tathmini ya utendaji

${ ./bench/detail.md }

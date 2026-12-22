# hio_signal

hio-ren plataformarteko prozesu-seinaleen zaintza, birkargatze beroa eta itxitura dotorea liburutegia.

Beheko sistema eragile desberdinek `hio_trait::SignalDriver` bidez kanpora seinaleen kontratu bateratua eskaintzen dute. Horren gainean, `hio_signal`-ek plataforma-desberdintasunak ezkutatzen ditu, eta hauek eskaintzen ditu: seinale-fluxu iraunkor eta anitzekoak, behin bakarrik egiten den itxaropen asinkronoa, zerbitzuaren kontrol-fluxu bateratua `Control`, hariz kanpoko birkargatze- eta itxitura-seinaleak, baita sinkronizazioz babestutako itzulketa-zaintza ere.

Berrabiaraztea eta ixtea hitzarmen-mailan bi seinale-multzo elkarbazkiak dira: Unixek `SIGHUP` erabiltzen du berrabiaraztearekin, eta Windowsek kontsola-ixte gertaera erabiltzen du ixteko. Daemon prozesuak, beraz, leihoa ixtea bero berrabiaraztatzat ez baieztatuko, eta konexioa moztea ixtetzat ez baieztatuko.

`watch_with`, `ShutdownFlag::watch` edo `ReloadFlag::watch` deialdiek sistema eragilearen seinale-prozesatzailea erregistratzea sinkronoki lortzen dute itzulera aurretik. Seinalea itzultzearen ondoren berehala heldu bada ere, atzeko aldean manean ildoan jarriko da, eta ez da galduko asinkrono zeregina lehen aldiz planifikatzeko aldian.

## Errendimendu-ebaluazioa

${ ./bench.md }

## Ezaugarri nagusiak

- Plataformaren baldintzarik gabeko konpilazioa: dena `SignalDriver` eta `SignalSet`-en aurka idazten da; `chan` ezaugarriak (lehenetsita desgaituta) bakarrik kontrolatzen du `hio_chan` kanal-bridaren erabilera.
- Itxarondiz jarraituak ez du seinalerik galtzen: `Signal` bizitza-cikluan iraunkorki blokeatzen ditu iragarritako seinaleak, eta bi `recv` artean heldu diren gertakizunak hurrengo itxarondiz berehala itzuliko dira.
- Kontrol-fluxu bateratua: `Control` berrabiarazte eta ixte seinaleak aldi baterako `recv` batez jasotzen ditu, eta seinale motaren arabera `ControlEvent` bezala deskonposatzen ditu; seinale bera bi multzoekitan agertzen bada, berrabiaraztatzat hartzen da.
- Lanka-arteko galdeketa giltza gabe: `ShutdownFlag` byte bateko egoera atomikoa erabiltzen du ixtea eta zehazki `SignalKind` erregistratzeko, eta `ReloadFlag` monotonoki handitzen den generazioa erabiltzen du lanka anitzek beren cursor propioa mantentzeko eta berrabiaraztea egiaztatzeko.
- Sinkronizazioz babestutako lehia-egoeren aurkako babesa: atzeko zaintza zereginak sortu aurretik aktibatzen da; uneko harian `hio_exec` exekutzailea ez bada exekutatzen, atxikitzailea berehala askatu eta `SignalError::NoRuntime` itzultzen da.

## Fitxategi-egitura

| Fitxategia          | Edukia                                                                              |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Pakete-mailako orokorra eta ikono simboloak irteera.                                |
| `src/error.rs`      | `SignalError`-aren errore definizioa eta `io::Error` aldaketa.                       |
| `src/signal.rs`     | Iraunkorrak diren seinale-fluxua `Signal`, aldi baterako itxarondiz asinkronoa eta kontrol-fluxu bateratua `Control`.                         |
| `src/flag.rs`       | Ixte flag `ShutdownFlag`, berrabiarazte generazioa `ReloadFlag`, zeregin zaintzailea `SignalWatch` eta deialdi itzultzaile entzutegia. |
| `src/chan.rs`       | `chan` ezaugarriaren pean kanal-brida; seinaleak `hio_chan` fluxu gisa entregatzen ditu.                              |
| `examples/watch.rs` | Kontrol-fluxu bateratua, berrabiarazte generazioa galdetuz eta ixte flaga simulaten atzeko aldean exekutatzen dituen erakusketa. |

## Erabilgarritasuna eta interfazea

```rust
//! Backend simulatu deterministikoan zerbitzu kontrol-fluxu bateratua exekutatzen du: berrabiarazte eta ixte gertakizunak [`Control`] manea bakarraz banatzen ditu,
//! [`ReloadFlag`] erabiltzen du berrabiarazte generazioa lanka-artean jarraitzen, eta [`ShutdownFlag`] ixte seinalea erregistratzeko.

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

/// Galdeketa lankak berrabiarazte seinalea itxaron deneko tempu-muga.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Bi flagak egoera atomiko partekatuak dira, lankak erabiltzaileak cursor bereizgarria erabil dezake berrabiarazte generazioa galdetzeko, eta exekutatzaileak manea
  // entzutegi manea; lankak abiaraztearen aurretik generazio hasiera irakurri behar da, lankak berandu abiarazten denean lehenengo berrabiaraztea ez galtzeko.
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

  // Kontrol manea bakarrak bi motatako seinaleak aldi baterako tratatzen ditu: berrabiaraztea jasotzen badu, jarraitzen du ibiltzen, eta ixtea jasotzen badu, irteten da.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Seinalearen erregistroa lehen `await`-aren aurretik sinkronoki lortzen da, itzulera ondoren berehala heldu den seinalea atzeko aldean ildoan jartzen da eta ez da galduko.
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

  // Seinaleak bat batean injektatuz eta bi injekzio artean exekutatzailea bultzatuz, bermatzen da entrega bakoitza bereziki behatu daitekeen.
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

Erakusketa backend simulatu deterministikoan exekutatzen da, eta `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` moduko irteera ematen du. `polled` galdeketa lankak behatu duen generazioa da, berrabiarazte bigarrena ikusteko denbora gehiago itxaron behar da, beraz `Some(1)` edo `Some(2)` izan liteke.

## Interfazea

### Iraunkorrak diren seinale-fluxua

`Signal<D>` `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` eta `close` eskaintzen ditu.

- `open` multzoa ez-hutsa eta seinale guztiak gaur egungo atzeko aldeak baimendutak direla zehatz-mehatz egiaztatzen du, bestela `SignalError::EmptySet` edo `SignalError::Unsupported` itzultzen ditu.
- `open_supported` eskatutako multzoa eta atzeko aldearen gaitasunaren arteko elkarrekintza egiten du, elkarrekintza hutz bada `SignalError::Unsupported` itzultzen du; `shutdown`-ek `SignalSet::TERM`-arekin bat dator, `shutdown_all`-ek `SignalSet::SHUTDOWN`-arekin eta `reload`-ek `SignalSet::RELOAD`-arekin.

### Aldi baterako itxarondiz asinkronoa

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` eta `reload` aldi baterako `await`-an manea armetan jartzen dute eta itzultzean edo kenketan askatu egiten dute. `wait_any` sarrera-multzoa zehatz-mehatz egiaztatzen du, eta gainontzeko funtzio errazek gaur egungo plataforman baimendutak diren azpimultzoa berehala iragazten dute.

### Zerbitzu kontrol-fluxu bateratua

`Control<D>` berrabiarazte multzo bat eta ixte multzo bat entzutegi manea berean batzen ditu.

- `open` konposizio estandarra erabiltzen du: `SignalSet::SHUTDOWN` ixtea eta `SignalSet::RELOAD` berrabiaraztea.
- `with_set` bi multzo pertsonalizatuak jasotzen ditu; batura hutz bada `SignalError::EmptySet` itzultzen du, eta atzeko aldea bat ere baimentzen ez badu `SignalError::Unsupported` itzultzen du.
- `set` armetan jarritako seinale-multzoa itzultzen du.
- `recv` hurrengo gertakizuna itxarondiz du, eta `ControlEvent::Reload` edo `ControlEvent::Shutdown(SignalKind)` itzultzen du. Multzoek elkarrekintza badute, seinalea `Reload` bezala tratatzen da, beraz multzo pertsonalizatuak elkarbazkiak izan behar dira, bestela ixte seinalea berrabiaraztatzat jaitsiko da.
- `recv`-ek `&mut self` hartzen du; atxikitzaile berean bi `await` aldi berean ezin dira abiarazi, eta eragileak esnatze-baliabide bakarra erregistratzeko kontratua mota-sistemak bermatzen du.
- `close` entzutegi manea askatu egiten du.

### Lanka-arteko ixtea eta berrabiarazte flagak

`ShutdownFlag`-ek `new`, `hit`, `kind`, `set`, `set_kind`, `reset` eta uneko exekutzailearekin lotutako `watch`, `watch_shutdown`, `watch_shutdown_all` eskaintzen ditu.

`ReloadFlag` monotonoki handitzen den generazio zenbatzaile bat da, `new`, `epoch`, `trigger`, `changed`, `watch` eta `watch_set` eskaintzen ditu. `changed(&mut seen)` generazioa aurreratzen denean cursor eguneratzen du eta `true` itzultzen du; lanka anitzek cursor propioa mantenduz, berrabiarazte bera modu independentean behatu dezakete; bi galdeketa artean heldu zaizkion berrabiarazte anitz behatze-agrupatu bakarrean bilduko dira, baina generazio-zenbakia ez da galduko.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` eta `watch_control_with` funtzioek `SignalWatch` itzultzen dute. `watch_control_with`-ek `ControlEvent` bakoitzaren arabera deitzen du; hau da, `Control` sinkronikoki aktibatu eta gero gertaera bakoitza aurrera bidaltzearen parekoa da. `SignalWatch` desegiten denean, zereginetik bereizten da eta zaintza balioz mantentzen da; halaber, `cancel`, `abort` edo `is_finished` deituta aktiboki desaktiba daiteke eta haren egoera kontsultatu.

### Kanal-brida

`chan` ezaugarria aktibatutakoan, seinaleak `hio_chan` fluxu asinkrono gisa aurrera bidal daitezke.

- `watch_to_chan`-ek seinale-multzoa aktibatzen du, eta `SignalKind` bakoitza deitzaileak emandako `MAsyncTx`-era idazten du.
- `watch_chan`-ek `SignalKindChan` itzultzen du, hau da, `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan`-ek `ControlChan` itzultzen du, hau da, `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` eta `watch_shutdown_all_close` funtzioek zaintza-atxikitzailea eta kanalaren itxiera-atxikitzailea aldi berean itzultzen dituzte, itxieran beheko mailari jakinarazteko; lehen entrega, atzeko errorea edo zaintzaren ezeztapena edo etena gertatzean, itxiera mehatz guztiei bidaltzen zaie.

Hartzaile guztiek atxikitzaileak askatu edo `SignalWatch::cancel`/`abort` deitu ondoren, aurrerapen-zereginak hurrengo entregan amaitzen da.

### Erroreak

`SignalError`-ek lau egoera bereizten ditu: `Io`-k beheko sistemaren erroreak gardentasunez aurrera bidaltzen ditu; `EmptySet`-ek seinale-multzo hutsa adierazten du; `Unsupported`-ek atzealdeak eskatutako seinalea ezin dela babestu adierazten du; eta `NoRuntime`-ek uneko haria `hio_exec`-en exekuzio-testuinguruan ez dagoela adierazten du. Gainera, `From<SignalError> for io::Error` inplementatzen du.

## Errendimendu-ebaluazioaren xehetasunak

${ ./bench/detail.md }

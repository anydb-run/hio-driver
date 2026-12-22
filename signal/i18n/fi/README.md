# hio_signal

hio:n alustariippumaton prosessien signaaliseuranta-, kuumalataus- ja siistiytymissammutuskirjasto.

Alustatasolla eri käyttöjärjestelmät tarjoavat ulospäin yhtenäisen signaalikonvention `hio_trait::SignalDriver`-rajapinnan kautta. Sen varaan rakentuva `hio_signal` peittää alustaerot ja tarjoaa kestävät monisignaalivirrat, kertaluonteisen asynkronisen odotuksen, yhtenäisen palvelunohjausvirran `Control`, säikeiden välisen lukituksettoman uudelleenlataus- ja sammutusmerkin sekä synkronisesti varustellut takaisinkutsuseurannat.

Uudelleenlataus ja sammutus ovat sopimuskerroksella kaksi toisiaan poissulkevaa signaalijoukkoa: Unix:ssä `SIGHUP` uudelleenlataukseen ja Windowsissa konsolin sulkentapahtuma sammutukseen. Vartijaprosessit eivät siten tulkki konsolin sulkemista kuuman uudelleenlatauksen merkiksi eikä linjan irtaumista sammutuskomennoksi.

`watch_with`-, `ShutdownFlag::watch`- tai `ReloadFlag::watch`-kutsu rekisteröi käyttöjärjestelmän signaalinkäsittelijän synkronisesti ennen paluuta. Jos signaali saapuu välittömästi paluun jälkeen, backend laittaa sen kuuntelimen jonoon, eikä se kadota asynkronisen tehtävän ennen ensimmäistä ajosuoritusta.

## Suorituskykyarvio

${ ./bench.md }

## Keskeiset ominaisuudet

- Ei alustasidonnaista ehdollista käännöstä: koodi kirjoitetaan yhtenäisesti `SignalDriver`- ja `SignalSet`-rajapintoja vastaan; ainoastaan `chan`-ominaisuus (oletuksena poissa käytöstä) hallitsee `hio_chan`-kanavansiltoja.
- Jatkuvan odottamisen aikana signaaleja ei häviä: `Signal` sitoo tilatut signaalit jatkeesti koko elinkaarensa ajan, ja kahden `recv`-kutsun väliin osuva tapahtuma palauttaa heti seuraavalla odotuskierroksella.
- Yhdenmukainen hallintavirta: `Control` vastaanottaa uudelleenlataus- ja sammutus­signaalit yhdellä `recv`-kutsulla ja tulkitsee ne `ControlEvent`-tapahtumiksi signaaliluokan mukaan; jos sama signaali osuu molempiin joukkoihin, se käsitellään uudelleenlatauksena.
- Säieiden välinen lukitusvapaan pollauksen toteutus: `ShutdownFlag` käyttää yhtä tavua sisältävää atomistilamerkintää sammutustilan ja tarkkaan `SignalKind`-arvon tallentamiseen, ja `ReloadFlag` käyttää monotonisesti kasvavaa sukupolvea, jolloin useat säikeet voivat ylläpitää omia osoittimiaan uudelleenlataustarkistusta varten.
- Synkroninen varustelu kilpailutilanteita vastaan: taustaseuranta käynnistetään ennen tehtävien luomista; jos nykyisessä säikeessä ei ole käynnissä `hio_exec`-suoritin, kahva vapautetaan välittömästi ja palautetaan `SignalError::NoRuntime`.

## Tiedostojen rakenne

| Tiedosto            | Sisältö                                                                             |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Pakkauksen yleistiedot ja julkisten symbolien vienti.                                |
| `src/error.rs`      | `SignalError`-virheiden määrittely ja `io::Error`-muunto.                           |
| `src/signal.rs`     | Jatkuvien signaalivirtojen `Signal`, kertakäyttöinen asynkroninen odotus ja yhdenmukainen hallintavirta `Control`. |
| `src/flag.rs`       | Sammutusliput `ShutdownFlag`, uudelleenlatauksen sukupolvet `ReloadFlag`, tehtävään sidotut vartioliitokset `SignalWatch` ja takaisinkytkentäkuuntelut. |
| `src/chan.rs`       | `chan`-ominaisuuden mukainen kanavansilta, joka välittää signaalit `hio_chan`-virraksi.                              |
| `examples/watch.rs` | Esimerkki yhdenmukaisesta hallintavirrasta, uudelleenlatauksen sukupolvipollauksesta ja sammutuslipuista deterministisellä simulaatiobackendillä. |

## Käyttö ja rajapinnat

```rust
//! Ajetaan yhdenmukainen palvelun hallintavirta deterministisellä simulaatiobackendillä:
//! yksittäinen [`Control`]-käsittely ohjeistaa uudelleenlataus- ja sammutustapahtumat,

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

/// [`ReloadFlag`]-sukupolvi seuraa säieiden välillä uudelleenlatauksia, ja
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // [`ShutdownFlag`]-lipuilla kirjataan sammutus­signaali.
  // Pollaussäikeen uudelleenlataussignaalin odotuksen aikakatkaisu.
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

  // Molemmat liput ovat jaettuja atomistilamerkintöjä; työsäikeet voivat pollata
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // uudelleenlatauksen sukupolvea omilla osoittimillaan, suorittaja pitää kuuntelimen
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

  // käynnissä; lue aloittava säikeellä ensin alkusukupolvi, jotta myöhässä käynnistytyn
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

Esimerkki ajetaan deterministisellä simulointitaustalla, ja tuloste näyttää esimerkiksi: `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` tarkoittaa pyörteissä olevan säikkeen havaitsemaa sukupolvea; pidempään odotettaessa nähtäisiin toinen uudelleenlataus, joten arvo voi olla `Some(1)` tai `Some(2)`.

## // Signaalirekisteröinti suoritetaan synkronisesti ennen ensimmäistä awaitia,

### // ja heti paluun jälkeen saapuvat signaalit asetetaan backendin jonoon.

`Signal<D>` tarjoaa metodit `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` ja `close`.

- `open` tarkistaa tiukasti, että joukko ei ole tyhjä ja että kaikki signaalit ovat nykyisen taustan tukemia; muussa tapauksessa palautetaan vastaavasti `SignalError::EmptySet` tai `SignalError::Unsupported`.
- `open_supported` otetaan pyydetyn joukon ja backendin tukemien signaalien leikkaus; tyhjällä leikkauksella palautuu `SignalError::Unsupported`. `shutdown` vastaa `SignalSet::TERM`iä, `shutdown_all` vastaa `SignalSet::SHUTDOWN`ia ja `reload` vastaa `SignalSet::RELOAD`ia.

### Esimerkki ajetaan deterministisellä simulaatiobackendillä, ja tuloste muistuttaa muotoa `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled`-arvo on pollaussäikkeen havaittu sukupolve; mitä pidempään odotetaan, sitä todennäköisemmin toinen uudelleenlataus näkyy, joten arvo voi olla `Some(1)` tai `Some(2)`.

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` ja `reload` varustavat kahvan yhden `await`-kutsun ajaksi ja vapauttavat sen palautuksen tai peruutuksen yhteydessä. `wait_any` tarkistaa syötteen tiukasti, kun taas muut apufunktiot suodattavat automaattisesti vain nykyisellä alustalla tuetut signaalit.

### Jatkuvat signaalivirrat

`Signal<D>` tarjoaa metodit `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` ja `close`.

- `open` käyttää oletusyhdistelmää: `SignalSet::SHUTDOWN` sammuttaa ja `SignalSet::RELOAD` lataa uudelleen.
- `with_set` ottaa vastaan kaksi käyttäjämääritettyä joukkoa; jos niiden yhdiste on tyhjä, palautetaan `SignalError::EmptySet`, ja jos mikään taustajärjestelmä ei tue yhtäkään signaalia, palautetaan `SignalError::Unsupported`.
- # Kertakäyttöinen asynkroninen odotus
- `recv` odottaa seuraavaa tapahtumaa ja palauttaa joko `ControlEvent::Reload` tai `ControlEvent::Shutdown(SignalKind)`. Jos joukoilla on yhteisiä alkioita, kyseinen signaali käsitellään `Reload`-tapahtumana. Siksi käyttäjämääritettyjen joukkojen tulisi pysyä erillään toisistaan, sillä muuten sammutussignaali alennetaan uudelleenlataukseksi.
- `recv` ottaa vastaan `&mut self`, joten samalla kahvalla ei voi käynnistää kahta `await`-operaatiota yhtä aikaa; ajurin sopimus, jonka mukaan vain yksi herätin rekisteröidään, varmistetaan tyypijärjestelmällä.
- `close` vapauttaa kuuntelimen.

### `open` käyttää oletuskombinaatiota: `SignalSet::SHUTDOWN` sammutukseen ja `SignalSet::RELOAD` uudelleenlataukseen.

`ShutdownFlag` tarjoaa funktiot `new`, `hit`, `kind`, `set`, `set_kind`, `reset` sekä nykyiseen suorittimeen sidotut `watch`, `watch_shutdown` ja `watch_shutdown_all`.

`ReloadFlag` on monotoninen sukupolvelaskuri, joka tarjoaa funktiot `new`, `epoch`, `trigger`, `changed`, `watch` ja `watch_set`. `changed(&mut seen)` päivittää osoittimen sukupolven edetessä ja palauttaa `true`; useat säikeet voivat pitää kukin omaa osoitintaansa ja havaita saman uudelleenlatauksen riippumatta toisistaan. Kahden pyynnön väliin saapuvat useat uudelleenlataukset yhdistyvät yhdeksi havainnoksi, mutta sukupolviarvo ei katoa.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` ja `watch_control_with` palauttavat `SignalWatch`-olion. `watch_control_with` kutsuu takaisinkutsua `ControlEvent`-tapahtumien mukaan ja vastaa synkronisen `Control`-kahvan avaamista sekä tapahtumien eteenpäin välittämistä. `SignalWatch` irrottaa tehtävän destruktorissaan mutta pitää seurannan voimassa; tilaa voi peruuttaa aktiivisesti `cancel`- tai `abort`-kutsuilla sekä tarkistaa `is_finished`-kutsulla.

### Kanavansilta

Kun `chan`-ominaisuus otetaan käyttöön, signaalit voidaan välittää `hio_chan`-asynkronisiksi virroiksi.

- `watch_to_chan` avaa signaalijoukon ja kirjoittaa jokaisen `SignalKind`-arvon kutsujan tarjoamaan `MAsyncTx`-kanavaan.
- `watch_chan` palauttaa `SignalKindChan`-olion, eli `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` palauttaa `ControlChan`-olion, eli `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` ja `watch_shutdown_all_close` palauttavat sekä seurantakahvan että kanavan sulkemiskahvan, jotta alavirtaan voidaan ilmoittaa sammutuksesta; ensimmäinen välitys, taustavirhe tai seurannan peruutus tai keskeytys lähettävät sulkemisilmoituksen.

Kun kaikki vastaanottajat vapautetaan tai kutsutaan `SignalWatch::cancel`/`abort`, välitystehtävä päättyy seuraavalla välityskerralla.

### Samassa kuuntelimeessa tulisi olla kerrallaan vain yksi käynnissä oleva `recv`; suorittajasopimus rekisteröi kuuntelimeen vain yhden herättimen.

`SignalError` erottaa neljä tilaluokkaa: `Io` välittää läpinäkyvästi alustavan järjestelmän virheet, `EmptySet` tarkoittaa tyhjää signaalijoukkoa, `Unsupported` tarkoittaa, ettei tausta tue pyydettyjä signaaleja, ja `NoRuntime` tarkoittaa, ettei nykyinen säie ole `hio_exec`-suoritusympäristössä; lisäksi toteutetaan `From<SignalError> for io::Error`.

## Suorituskykyarvion yksityiskohdat

${ ./bench/detail.md }

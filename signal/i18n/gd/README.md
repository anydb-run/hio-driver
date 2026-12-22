# hio_signal

Leabharlann ioma-àrd-ùrlair airson sùil a chumail air comharran pròiseis, làn-ùrachadh teirmeach agus dùnadh grinn.

Tha na diofar shiostaman-obrachaidh aig an ìre ìosal a' solarachadh cùmhnant comharran aonaichte tro `hio_trait::SignalDriver`. Air a' bhunait seo, tha `hio_signal` a' falach diofaran àrd-ùrlair agus a' solarachadh sruthan comharran ioma leantainneach, feitheamh asioncronach aon-ùine, srath smachd seirbheis aonaichte `Control`, comharran làn-ùrachaidh is dùnaidh gun ghlas eadar-snàithleanan, agus cluasachdan cùl-taic le dìon co-òrdanaichte.

Tha ath-luchdachadh agus dùnadh nan dà sheata chomharran a tha a’ toirt a-mach a chèile aig ìre a’ chunntraidh: cleachdaidh Unix `SIGHUP` airson ath-luchdachadh, agus cleachdaidh Windows tachartas dùnaidh a’ chonsail airson dùnadh. Mar sin, cha dèan pròiseas daemon meas ceàrr air dùnadh uinneige mar ath-luchdachadh teth, no air crochadh suas mar dhùnadh.

Coileanaidh gairmean air `watch_with`, `ShutdownFlag::watch` no `ReloadFlag::watch` clàradh làimhseachair chomharran an t-siostaim-obrachaidh gu sioncronaichte mus till iad. Fiù ma thig comharra sa bhad an dèidh tilleadh, cuiridh an ceann-cùl e ann an ciù an làimhseachain, agus cha tèid a chall san uinneig-ama mus tèid an gnìomh neo-shioncronaichte a chur air bhog a’ chiad turas.

## Deuchainn coileanaidh

${ ./bench.md }

## Prìomh fheartan

- Gun chumhachan cùmhnantach àrd-ùrlair: sgrìobhtar còd aonaichte an aghaidh `SignalDriver` agus `SignalSet`; chan eil ach am feart `chan` (mùchadh mar roghainn bhunaiteach) a' dearbhadh drochaid nan t-sianal `hio_chan`.
- Gun chall comharran le feitheamh leantainneach: cumaidh `Signal` na comharran air an deach fo-sgrìobhadh glaiste fad a bheatha, agus tillidh tachartasan a thig eadar dà `recv` sa bhad nuair a thèid feitheamh a-rithist.
- Sruth smachd aonaichte: gabhaidh `Control` ri comharran ath-luchdachaidh is dùnaidh còmhla le aon `recv`, gan sgrùdadh mar `ControlEvent` a rèir seòrsa a’ chomharra; ma tha an aon chomharra anns an dà sheata, thèid a làimhseachadh mar ath-luchdachadh.
- Poileadh gun ghlasan thar snàithlean: cleachdaidh `ShutdownFlag` staid atamach aon-bhaidht gus clàradh a bheil dùnadh air tachairt agus an `SignalKind` sònraichte, agus bheir `ReloadFlag`, le ginealach a’ meudachadh gu monotonach, comas do iomadh snàithlean an cùrsaichean fhèin a chumail airson ath-luchdachadh a sgrùdadh.
- Dìon co-òrdanachaidh tro chur air bhog co-òrdanaichte: thèid an cluasachd cùil a chur air bhog mus tèid an gnothach a chruthachadh; mura bi an snàithlean làithreach a' ruith eagrachadair `hio_exec`, thèid an làmhachas a leigeil ma sgaoil sa bhad agus `SignalError::NoRuntime` a thilleadh.

## Eagrachadh nam faidhlean

| Faidhle | Susbaint |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs` | Sealladh coitcheann air ìre a’ phacaid agus às-mhalairt shamhlaidhean poblach. |
| `src/error.rs` | Mìneachaidhean mearachd `SignalError` agus tionndadh gu `io::Error`. |
| `src/signal.rs` | Sruth comharran maireannach `Signal`, feitheamh neo-shioncronaichte aon-turas agus sruth smachd aonaichte `Control`. |
| `src/flag.rs` | Bratach dùnaidh `ShutdownFlag`, ginealach ath-luchdachaidh `ReloadFlag`, neach-dìon gnìomh `SignalWatch` agus èisteachd gharmean-air-ais. |
| `src/chan.rs`       | Drochaid shianail fo fheart `chan`, a' cur comharran mar shruth `hio_chan`.                              |
| `examples/watch.rs` | Taisbeanadh a’ ruith sruth smachd aonaichte, poileadh ghinealaichean ath-luchdachaidh agus bratach dùnaidh air ceann-cùl samhlachail. |

## Cleachdadh agus eadar-aghaidhean

```rust
//! Ruith sruth smachd seirbheis aonaichte air ceann-cùl samhlachail cinnteach: cleachd aon làimhseachan [`Control`] gus tachartasan ath-luchdachaidh is dùnaidh a sgaoileadh,
//! Cleachd [`ReloadFlag`] gus ginealaichean ath-luchdachaidh a leantainn thar snàithlean, agus [`ShutdownFlag`] gus comharran dùnaidh a chlàradh.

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

/// Crìoch àirde an ùine-mu-thràth nuair a bhios an snàithlean poileadh a’ feitheamh ri comharra ath-luchdachaidh.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Is staid atamach co-roinnte a th’ anns an dà bhrataich, agus faodaidh snàithlean-obrach cùrsaichean neo-eisimeileach a chleachdadh gus ginealaichean ath-luchdachaidh a phoileadh, fhad ’s a chumas an ruithiche
  // an làimhseachan èisteachd; leugh a’ chiad ghinealach mus tòisich thu an snàithlean, air eagal gun caill thu a’ chiad ath-luchdachadh ma thòisicheas an snàithlean anmoch.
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

  // Làimhsichidh aon làimhseachan smachd an dà sheòrsa comharra aig an aon àm: leanaidh e air ruith nuair a gheibh e ath-luchdachadh, agus fàgaidh e nuair a gheibh e dùnadh.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Thèid clàradh nan comharran a choileanadh gu sioncronaichte mus tèid a’ chiad await, agus cuiridh an ceann-cùl comharran a thig sa bhad an dèidh tilleadh ann an ciù, gun chall.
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

  // Cuir a-steach na comharran fear aig an àm agus ruith an t-ruithiche eadar gach dà chur-a-steach, gus dèanamh cinnteach gun tèid gach lìbhrigeadh a mhothachadh leth fa leth.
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

Tha an taisbeanadh a’ ruith air ceann-cùl samhlachail cinnteach, le toradh coltach ri `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. Is e `polled` an ginealach a mhothaich an snàithlean poileadh; feumar feitheamh nas fhaide gus an dàrna ath-luchdachadh fhaicinn, agus mar sin faodaidh e a bhith `Some(1)` no `Some(2)`.

## Eadar-aghaidhean

### Sruth comharran maireannach

Tha `Signal<D>` a’ solar `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` agus `close`.

- Dèanaidh `open` dearbhadh teann gu bheil an seata neo-fhalamh agus gu bheil taic aig a’ cheann-chùl làithreach do gach comharra; air neo tillidh e `SignalError::EmptySet` no `SignalError::Unsupported`, mar a fhreagras.
- Gheibh `open_supported` co-roinn eadar an seata air iarrtas agus comasan a’ cheann-chùil; ma tha a’ cho-roinn falamh, tillidh e `SignalError::Unsupported`; freagraidh `shutdown` do `SignalSet::TERM`, `shutdown_all` do `SignalSet::SHUTDOWN`, agus `reload` do `SignalSet::RELOAD`.

### Feitheamh neo-shioncronaichte aon-turas

Armichidh `ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` agus `reload` làimhseachan fad aon `await` agus saoraidh iad e nuair a thilleas iad no nuair a thèid an cur dheth. Nì `wait_any` dearbhadh teann air seata an in-chuir, agus criathraidh na gnìomhan goireis eile gu fèin-ghluasadach chun an fho-sheata air a bheil taic air an àrd-ùrlar làithreach.

### Sruth smachd seirbheis aonaichte

Cuiridh `Control<D>` seata ath-luchdachaidh agus seata dùnaidh còmhla ann an aon làimhseachan èisteachd.

- Cleachdaidh `open` an co-mheasgachadh bunaiteach: `SignalSet::SHUTDOWN` airson dùnadh, agus `SignalSet::RELOAD` airson ath-luchdachadh.
- Gabhaidh `with_set` ri dà sheata gnàthaichte; ma tha an aonadh falamh, tillidh e `SignalError::EmptySet`, agus mura bheil taic aig a’ cheann-chùl do gin dhiubh, tillidh e `SignalError::Unsupported`.
- Tillidh `set` an seata chomharran a chaidh armachadh gu fìrinneach.
- Fuirichidh `recv` ris an ath tachartas, agus tillidh e `ControlEvent::Reload` no `ControlEvent::Shutdown(SignalKind)`. Ma tha co-roinn aig na seataichean, thèid an comharra sin a làimhseachadh mar `Reload`, agus mar sin bu chòir do sheataichean gnàthaichte a bhith gun cho-roinn; air neo thèid comharra dùnaidh a lùghdachadh gu ath-luchdachadh.
- Tha `recv` a' gabhail `&mut self`; chan urrainnear dà `await` a thòiseachadh aig an aon àm air an aon làmhachas, agus tha an siostam seòrsa a' dèanamh cinnteach nach clàraich an dràibhear ach aon gairmiche.
- Saoraidh `close` an làimhseachan èisteachd.

### Brataichean dùnaidh is ath-luchdachaidh thar snàithlean

`ShutdownFlag` a' solarachadh `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, agus `watch`, `watch_shutdown`, `watch_shutdown_all` a tha ceangailte ris an eagrachadair làithreach.

Is àireamhaiche ginealach monotonach a th’ ann an `ReloadFlag`, a’ solar `new`, `epoch`, `trigger`, `changed`, `watch` agus `watch_set`. Nuair a dh’fhalbhas an ginealach air adhart, ùraichidh `changed(&mut seen)` an cùrsair agus tillidh e `true`; le cùrsair aig gach snàithlean, faodaidh iomadh snàithlean an aon ath-luchdachadh a mhothachadh gu neo-eisimeileach. Thèid iomadh ath-luchdachadh a thig eadar dà phoileadh a cho-aonachadh gu aon mhothachadh, ach cha tèid luachan nan ginealach a chall.

`watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` agus `watch_control_with` a' tilleadh `SignalWatch`. Tha `watch_control_with` a' cur cùl-taic a rèir `ControlEvent`, co-ionann ri `Control` a chur air bhog gu co-òrdanaichte agus an uair sin gach tachartas a chur air adhart. Nuair a thèid `SignalWatch` a sgrios, thèid an gnothach a sgaradh agus cumaidh e air a' chluasachd; faodar cuideachd `cancel`, `abort` no `is_finished` a ghairm gus an dìon a thoirt air ais agus an staid a cheasnachadh.

### Drochaid shianail

An dèidh am feart `chan` a chur air, faodar comharran a chur air adhart mar shruth asioncronach `hio_chan`.

- `watch_to_chan` a' fosgladh seata comharran agus a' sgrìobhadh gach `SignalKind` dhan `MAsyncTx` a thug an neach-gairm seachad.
- `watch_chan` a' tilleadh `SignalKindChan`, is e sin `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- `watch_control_chan` a' tilleadh `ControlChan`, is e sin `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- `watch_shutdown_close` agus `watch_shutdown_all_close` a' tilleadh làmhachas cluasachaidh agus làmhachas dùnaidh an t-sianail aig an aon àm, airson fios a thoirt don taobh ìosal nuair a thèid an siostam a dhùnadh; thèid dùnadh a chraoladh leis a' chiad chur a-steach, le mearachd cùil, no le dùnadh no cur às don chluasachd.

An dèidh don taobh ghlacadair a h-uile rud a leigeil ma sgaoil no `SignalWatch::cancel`/`abort` a ghairm, crìochnaichidh an gnothach cur air adhart aig an ath chur a-steach.

### Mearachdan

`SignalError` a' dèanamh eadar-dhealachadh eadar ceithir seòrsaichean staid: `Io` a' cur mearachdan siostam ìosal air adhart gu soilleir, `EmptySet` a' ciallachadh seata comharran falamh, `Unsupported` a' ciallachadh nach eil an t-siostam cùil a' toirt taic don chomharra iarrta, agus `NoRuntime` a' ciallachadh nach eil an snàithlean làithreach ann an co-theacsa eagrachaidh `hio_exec`; tha e cuideachd a' cur an gnìomh `From<SignalError> for io::Error`.

## Mion-fhiosrachadh deuchainn coileanaidh

${ ./bench/detail.md }

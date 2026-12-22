# hio_signal

Leabharlann ilphlátfórmach ó hio le haghaidh monatóireacht comharthaí próisis, athluchtú te agus múchadh galánta.

Ar an leibhéal íochtarach, soláthraíonn córais oibriúcháin éagsúla conradh comharthaí aontaithe amach trí `hio_trait::SignalDriver`. Ar an mbunús sin, cuirtear difríochtaí an phlátfóir as feidhm le `hio_signal`, a chuireann sruthanna ilghomhartha iománaigh, fanacht asionrach aonuaire, sreabhadh rialaithe aontaithe seirbhíse `Control`, comharthaí athluchtaithe agus múchaidh gan ghlas tras-snáithín, agus monatóireacht aisghairm atá armáilte go comhthráthaithe ar fáil.

Ar leibhéal an chóimheas, is dhá sheachrán comharthaí frithpháirteacha iad athláimh agus stopáil: úsáidtear `SIGHUP` chun athláimh ar Unix, agus úsáidtear teagmhas díbhliantacháin na consolá chun stopála ar Windows. Mar sin, ní dhéanfadh próiseas creacháin díbhliantú a mheasc le hathláimh teasa, ná glaochán a mheasc le stopáil.

Nuair a ghlaochtaítear `watch_with`, `ShutdownFlag::watch` nó `ReloadFlag::watch`, déanfar clárú láithreantóirí comharthaí an chórais oibriúcháin go sionchróneach sula sroichtear an aisghairp. Má shroicheann comhartha díreach i ndiaidh an aisghairp, cuimseoidh an tairiseach é sa chúla lámhshocáin, agus ní chaillfear sa fuinneog roimh chéad seideal na seirbhísí neamhsiontracha.

## Meastóireacht ar fheidhmíocht

${ ./bench.md }

## Príomhthréithe

- Comhchlódú gan choinníollacha plátfóir: scríobhtar go comhghaolmhar i dtreo `SignalDriver` agus `SignalSet`; rialaíonn an gné `chan` (as mar réamhshocruithe) droichead an tsreafa `hio_chan` amháin.
- Fanacht leanúnach gan comhartha a chailleadh: coinníonn `Signal` na comharthaí sruthaithe go leanúnach ar feadh a mbeatha; tagann imeachtaí a shroicheann idir dhá `recv` ar ais láithreach san athrú eile.
- Sruth rialaithe aonchumais: glacann `Control` comharthaí athláimh agus stopála le chéile le haon `recv`, agus déantar iad a pharasálú mar `ControlEvent` de réir an chineál; nuair a bhíonn an comhartha céanna sa dhá sheachrán ag an am céanna, déantar athláimh leis.
- Ciontú traslíne gan srianta: úsáideann `ShutdownFlag` staid adamhach aonbhite chun stopáil agus an `SignalKind` a chur in aithne, agus úsáideann `ReloadFlag` gine ardaithe mhuiníneach chun ligean do mhúnlaí iolracha cuidiú ar leith a choinneáil chun athláimh a sheiceáil.
- Armáil comhthráthaithe chun rásaíochta a chosc: osclaítear an monatóireacht chúlfhoirgneamh sula gcruthófar an tasc; mura bhfuil an feidhmí `hio_exec` ar siúl sa snáithín reatha, scaoiltear an láimhseáil láithreach agus filleadh `SignalError::NoRuntime`.

## Leagan Amach Comhaid

| Comhad              | Ábhar                                                                               |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Achoimre ar leibhéal an phacáiste agus eascair shím poiblí.                                                                 |
| `src/error.rs`      | Sainmhíniú earráide `SignalError` agus trasfhoirmiú `io::Error`.                                                         |
| `src/signal.rs`     | Sruth comharthaí buan `Signal`, fanacht neamhsiontrach aonair agus sruth rialaithe aonchumais `Control`.                |
| `src/flag.rs`       | Comhartha stopála `ShutdownFlag`, gine athláimh `ReloadFlag`, cosantóir seirbhís `SignalWatch` agus éisteoir aisghairp. |
| `src/chan.rs`       | Droichead sreafa faoin ngné `chan`, a sheolann comharthaí mar shruth `hio_chan`.                              |
| `examples/watch.rs` | Taispeántas ar an sruth rialaithe aonchumais, ar chiontú gine athláimh agus ar chomharthaí stopála, rince ar chúlra samhaltaithe. |

## Úsáid agus Eanair

```rust
//! Ríonfar an sruth rialaithe seirbhísí aonchumais ar chúlra samhaltaithe cinéiteach: cuimsíonn an t-[`Control`] amháin imeachtaí athláimh agus stopála,
//! rianóidh [`ReloadFlag`] gine athláimh traslíne, agus claonfaidh [`ShutdownFlag`] comharthaí stopála.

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

/// Uarach ama don mhúnla chiontú a fhanacht le comhartha athláimh.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Is staid adamhach roinnte iad an dá chomhartha; is féidir leis na múnlaí oibre gine athláimh a chiontú le cuidiú ar leith, agus coinneoidh an rithitheoir
  // an lámhshocáin éisteachta; léigh an gine tosaigh sula tosaítear an mhúnla, chun an chéad athláimh a sheachaint nuair a thosaíonn múnla go mall.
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

  // Dealaíonn an lámhshocáin rialaithe amháin an dá chineál comhartha ag an am céanna: ar athláimh, lean ar a thur; ar stopáil, scoir.
  let mut ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Déanfar clárú comharthaí go sionchróneach sula mbíonn an chéad `await`; má shroicheann comhartha díreach i ndiaidh an aisghairp, cuimseoidh an tairiseach é agus ní chaillfear.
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

  // Cuirtear comharthaí isteach ceann ar cheann agus rithítear an rithitheoir idir dhá chur, chun a chinntiú go mbraitear gach seoladh ar a leithéid.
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

Ríonfar an taispeántas ar chúlra samhaltaithe cinéiteach, agus bíonn an t-ascriviú mar `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. Is é `polled` an gine a fheiceann an mhúnla chiontú; caithfidh sí fánacht níos faide sula bhfeictear an dara hathláimh, mar sin d'fhéadfadh sé a bheith ina `Some(1)` nó ina `Some(2)`.

## Eanair

### Sruth comharthaí buan

Cuirtear `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` agus `close` ar fáil ag `Signal<D>`.

- Déanann `open` seiceáil dhocht nach bhfuil an seachrán folamh agus go dtacaíonn an tairiseach reatha le gach comhartha; seachas sin, aisghairpeálfar `SignalError::EmptySet` nó `SignalError::Unsupported` de réir a chéile.
- Déanann `open_supported` comhpháirt a lorg idir an seachrán iartha agus cumas an tairisigh; nuair atá an comhpháirt folamh, aisghairpeálfar `SignalError::Unsupported`; freagróidh `shutdown` le `SignalSet::TERM`, `shutdown_all` le `SignalSet::SHUTDOWN`, agus `reload` le `SignalSet::RELOAD`.

### Fanacht neamhsiontrach aonair

Gníomhóidh `ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` agus `reload` an lámhshocáin le linn aon `await` amháin, agus scaolfaidh sí ar aisghairp nó ar chéadú. Déanann `wait_any` seiceáil dhocht ar an seachrán ionchúisimh, agus scaghadhfaidh na feidhmeanna aonchúsa eile go huathoibríoch chuig fo-éifeacht a thacaíonn an pleáin reatha le.

### Sruth rialaithe seirbhísí aonchumais

Cuireann `Control<D>` seachrán athláimh agus seachrán stopála le chéile sa lámhshocáin éisteachta céanna.

- Úsáideann `open` an chomhcheangal réamhshocraithe: `SignalSet::SHUTDOWN` chun stopála, `SignalSet::RELOAD` chun athláimh.
- Glacann `with_set` dhá sheachrán custaim; má tá an t-éifeacht folamh, aisghairpeálfar `SignalError::EmptySet`; má níl aon cheann de na comharthaí in áirit ag an tairiseach, aisghairpeálfar `SignalError::Unsupported`.
- Aisghairpeann `set` an seachrán comharthaí a ghníomhófar i ndáirí.
- Fanann `recv` don chéad imeacht eile, agus aisghairpeann sé `ControlEvent::Reload` nó `ControlEvent::Shutdown(SignalKind)`. Nuair a bhíonn comhpháirt ag na seachránna, déantar an comhartha sin mar `Reload`; mar sin, ba cheart do sheachránna custaim a bheith frithpháirteach, seachain sin caithfear comharthaí stopála a dhíghrádú go hathláimh.
- Glacann `recv` le `&mut self`; ní féidir leis an láimhseáil chéanna dhá await a thionscnamh ag an am céanna, agus cinntíonn an córas cineálacha conradh an tiománaí a chláraíonn aon fheiceálaí amháin.
- Scaoileann `close` an lámhshocáin éisteachta.

### Comharthaí stopála agus athláimh traslíne

Cuireann `ShutdownFlag` ar fáil `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, chomh maith le `watch`, `watch_shutdown` agus `watch_shutdown_all` atá nasctha leis an bhfeidhmí reatha.

Is comhaireamh gine ardaithe mhuiníneach é `ReloadFlag`, a chuireann `new`, `epoch`, `trigger`, `changed`, `watch` agus `watch_set` ar fáil. Nuair a dhíreann an gine ar aghaidh, nuashocraíonn `changed(&mut seen)` an cuidiú agus aisghairpeann sé `true`; is féidir le múnlaí iolracha cuidiú ar leith a choinneáil chun an chéad athláimh chéanna a sheiceáil go neamhspleách, agus nuair a shroicheann il-athláimh idir dhá chiontú, cuimsítear iad mar aon bhreathnú, ach ní chaillfear luach na gine.

Filleadh `SignalWatch` ó `watch_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` agus `watch_control_with`. Déanann `watch_control_with` aisghairm de réir `ControlEvent`; is ionann é agus `Control` a oscailt go comhthráthaithe ansin gach eachtra a fhorghabháil. Nuair a scriostar `SignalWatch`, scarann sé an tasc agus coinníonn sé an monatóireacht ag feidhmiú; féadfar `cancel`, `abort` nó `is_finished` a ghairm chun an monatóireacht a nochtadh agus a stádas a sheiceáil.

### Droichead sreafa

Nuair a chuirtear an gné `chan` i bhfeidhm, féadfar comharthaí a fhorghabháil mar shruth asionrach `hio_chan`.

- Osclaíonn `watch_to_chan` an tacar comharthaí agus scríobhann sé gach `SignalKind` isteach sa `MAsyncTx` a sholáthraíonn an gairmí.
- Filleadh `watch_chan` `SignalKindChan`, is é sin `(SignalWatch, AsyncRx<mpsc::Seg<SignalKind>>)`.
- Filleadh `watch_control_chan` `ControlChan`, is é sin `(SignalWatch, AsyncRx<mpsc::Seg<ControlEvent>>)`.
- Filleann `watch_shutdown_close` agus `watch_shutdown_all_close` an láimhseáil éisteachta agus láimhseáil dhúnadh an chainéil ar an am céanna, chun fógra a thabhairt doníosán íochtarach le linn múchta; cuireann an chéad seachadadh, earráid cúlbhearta, nó cealaíocht/stop an éisteachta an dúnadh ar bholadh.

Tar éis don ghlacadóir gach láimhseáil a scaoileadh nó `SignalWatch::cancel`/`abort` a ghairm, críochnóidh an tasc aiseachtrála ag an chéad seachadadh eile.

### Earráidí

Déanann `SignalError` idirdhealú idir ceithre chineál stádais: aiseagraíonn `Io` earráidí córais íochtaracha go heintreach, léiríonn `EmptySet` tacar comharthaí folamh, léiríonn `Unsupported` nach dtacaíonn an cúlbheart leis an gcomhartha iartha, léiríonn `NoRuntime` nach bhfuil an snáithín reatha istigh i gcomhthéacs rithiúil `hio_exec`, agus déantar `From<SignalError> for io::Error` chun feidhme.

## Mionsonraí meastóireachta feidhmíochta

${ ./bench/detail.md }

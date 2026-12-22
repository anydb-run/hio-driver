# hio_bare

Cúlra neamhchothromaithe agus unikernel hio. Úsáideann sé `BarePlatHook` a sholáthraíonn an córas leibhéal-boird in ionad glaocháin chórais oibriúcháin: clog monatóineach, codladh fada `wfi` agus briseadh idirchroítheach, chomh maith le dhá fháinne chríochnaithe do ghléasanna bloic agus do chárta líonra. Ceanglaítear cumas réimse amhail liostú toirtí, éisteacht le naisc, cuimhne chomhroinnte, scaradh tascanna, comhadlann agus comharthaí trí ghnáthphointí réimse inaisiompaithe, gan gá le gach gléas a phasáil isteach san aon chomhéadan céanna。

Ní bhraitheann na dtiocair ach ar `core` agus `alloc`, agus is féidir iad a chompíláil go díreach ar `target_os = "none"`. Fannann seolta faoi smacht an tsnáithe imlithe: ghlacann an rithiú léirmhínitheoirí as an gcíuine seachadta agus prógálann sé an gléas; tar éis críochnú an ghléis, áirítear fáinne críochnaithe an iascaíona le `BareDoneItem`, agus ní dhéanann an t-iascaíon ach oibríochtaí ar thaobh an strainn gan aonrú ná gan sreang bhlochálach. Rítheann iascaíonna an réimse go sioncronach ar an núicléas ósta, is féidir sreang leibhéil an phlaigh a choinneáil go gearg, ach ní cheadaítear blocáil ná cadhadh.

## Príomhthréithe

- Dhá fháinne seachadta agus dhá fháinne críochnaithe: cuirtear iarratais ghléas bloc agus líonra i gciúine ar leith; glacann cód leibhéil an phlaigh léirmhínitheoirí de réir chiuine, agus áirítear críochnuithe ar thaobh an strainn de réir eochra an tslata.
- Táscair an tslata de réir iarratas: ní ghlacann an t-iascaíon slata ag tosú; méadaíonn an cumas de réir leathana ag an chéad scríobh suas go dtí uasteorainn `sq_cap`, agus fanann seoltaí na mslataí seasta tríd an ngnáthshreabhadh saolré an léirmhínitheora.
- Cosaint in aghaidh athúsáide: méadaítear an gheinealach nuair a scaoiltear slat; déanann críochnú máthar tar éis cealaigh an tascáin cailliúnt mar chríochnú sean de bharr mí-chomhoibre sa gheinealach, agus ní bhuaileann sé slat athúsáidte.
- Dúiseacht gan chailliúint: brúitear an cód dúiseachta agus an comhaireamh críochnaithe isteach in aon `AtomicU64` amháin, agus glactar leis an fógra trí CAS aonair amháin agus fághtar an ginealach ar aghaidh; déantar an tseiceáil sa chrios coibhneasta céanna sula dtéitear i gcodladh, agus úsáidtear `wfi` in aghaidh bhriseadh idirchroítheach le haghaidh fanachta fhada。
- Tréithe ingearacha: tá `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` ar leith acu féin; tá siad uile dúnta de bhun, agus is féidir iad a chomhdhathú go saor i gcompíláil ar `aarch64-unknown-none` agus `x86_64-unknown-none`。
- Deighlúin earnála in sábháil: a nascann `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` tríd `BareDriver::set_*_hook`; nuair a bhíonn deighliún in easnamh, fhilleann an gcumas comhréireach `Unsupported`, agus dhíchumasóidh `cap()` an gcumas sin freisin.
- Seiceáil óstánna na gcuí: iompraíonn cuí fiach greamhais agus fiach comharthaí aithintí ósta; nuair a chuirtear iad le tiocaire eile, filleann `InvalidInput`, gan oibríochtaí mí-chuí ar shlatanna gan baint.
- Gan spleochoireacht ar an leabharlann chaighdeánach: comhlíonadh lámhdhéanta `Display` do earráidí istigh sa tiomóir agus a aistrítear go `hio_trait::IoError`, a gcoinnítear cód stáid bhunaidh an ghléisi; gléasanna réimse a fheiceann `IoResult` go díreach, agus ní nochtar an eangáil earráid inteach ar an n-ábhair oscailte.

## Geataí Gné

| Ainm Gné   | Cumasaithe leo   | Cumais Nua                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Folamh réamhshocraithe   | Aon cheann   | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`, `BareFile`, `FsBulkDirDriver` agus `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm`    | Aon cheann   | `ShmDriver`, `BareShmRegion`, `BareShmHook` agus tairisigh ailínithe                    |
| `proc`   | Aon cheann   | `ProcSpawnDriver`, `BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`, `BareRawGuard`, `BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`, `BareSignal`, `BareSignalHook`                            |

Ní thugtar isteach `hio_slab` ach amháin i slisní a bhfuil tábla sliotán in-athshlánaithe de dhíth orthu; is trí chrúcaí fearainn amháin a dhéantar `shm` agus `proc` a láimhseáil go hiomlán, agus ní tharraingítear an spleáchas sin isteach.

## Eagrú comhaid

| Comhad                   | Ábhar                                                                |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Eangair mheidhe agus eangair oscailte.                               |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` agus `BareNullHook` in-aistriúil.     |
| `src/driver/`            | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, scuaineanna tuairisceoirí agus tábla sliotán a fhásann de réir mar is gá. |
| `src/future.rs`          | Tascanna oibríochta atá ag feitheamh ar chríochnú: stád, toradh fada shéanta, buafán luidhe agus buafán scríobh. |
| `src/error.rs`           | Ceannt earráide inmheánacha agus dhíchódú stád críochnaithe.        |
| `src/event_queue.rs`     | Cíuine imeachtaí atá in úsáid choiteann ag greamháis, eangair agus consol. |
| `src/op.rs`              | Cóid oibríochtaí an léirmhínitheora, suíomh roghanna agus suíomh brataí críochnaithe. |
| `src/fs.rs`              | Tuarmscaoil `FsDriver` agus `BareFile`.                              |
| `src/fs_bulk.rs`         | Tuarmscaoil `FsBulkDirDriver`: eangair i mbaisc agus eolas toirte.  |
| `src/net.rs`             | Tuarmscaoil `NetDriver`, `BareSock`, `BareUnboundSock` agus `BareBufPool`. |
| `src/watch.rs`           | Tuarmscaoil `WatchDriver`, `BareDirWatch` agus cíuine imeachtaí eangair. |
| `src/mount.rs`           | Tuarmscaoil `MountWatchDriver`, `BareMountWatch` agus cíuine imeachtaí taisce teo. |
| `src/shm.rs`             | Tuarmscaoil `ShmDriver` agus `BareShmRegion`.                        |
| `src/proc.rs`            | Tuarmscaoil `ProcSpawnDriver` agus ag fiosrú stád scarthaithe.       |
| `src/tty.rs`             | Tuarmscaoil `TtyDriver`, `BareRawGuard` agus cíuine imeachtaí consol. |
| `src/signal.rs`          | Tuarmscaoil `SignalDriver`, `BareSignal` agus seoladh léarscáil bhita strainn. |
| `tests/bare_sim.rs`      | Simiúchán déanach: iontráil críochnaithe, straining idir-núicléis, am-imeartha agus cealaigh. |
| `tests/bare_ext_sim.rs`  | Simiúchán iascaíonna réimse: eangáil toirte, greamháis, leathanaí comhroinnte, tascanna, consol agus comharthaí. |

## Úsáid agus eangair

Déanann cód leibhéil an phlaigh an t-iascaíon ar dtúis, ansin seoltar an t-iascaíon chuig an tsnáithe imlithe:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Spine iascaíona an phlaigh: léann nó tiocraigh gach modh an crua-ábhar cuí.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Léigh an uaireadóir leibhéil an phlaigh
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Seiceáil ginealach tógála arís, ansin wfi nó hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Spreag straining idir-núicléis
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Iolraigh críochnuithe bloc atá in éileamh chuig out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Iolraigh críochnuithe líonra atá in éileamh chuig out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Ar dtúis, déanann an tsnáithe imlithe na léirmhínitheoirí staidseacha a shcríobh amach, prógálann an gléas leo, ansin fanann ar chríochnú nó ar thógáil thar-núicléis.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Prógáil an gléas bloc le item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

Glacann `BareDriver::with_shared_hook` le `Arc<dyn BarePlatHook>`; is féidir le cód leibhéil an phlaigh cuí an iascaíon chéanna a choimhead don iontráil strainn, agus leanann an tsnáithe imlithe `Rc<BareDriver>` ina leas.

### Tiocair

- `new` / `new_on`: cruthaíonn an t-iascaíon agus cuí tógála de réir `DriverCfg`; is nialas an próiseáil lóighiciúil ar bhonn.
- `with_shared_hook`: cruthaíonn an t-iascaíon le hiascaíon chomhroinnte, chun iontráil strainn a choimhead ar an taobh phlaigh.
- `now_ns`: léann clóig monatónach leibhéil an phlaigh, sásaíonn `Clock` ar an am céanna.
- `flush_submit`: iolraíonn léirmhínitheoirí staidseacha go dtí an gcíuine seachadta atá in-ionnasc; nuair atá `submit_all` bróga, iolraítear 32 ag an bhfilleadh ar a mhéad.
- `drain_blk_submit_li` / `drain_net_submit_li`: glacann léirmhínitheoirí de réir aicme an ghléis, filleann líon na n-einrithe.
- `submit_wait`: cuirtear isteach ar dtús, ansin fáiltear leis an dá fháinne chríochnaithe; mura bhfuil aon chríoch ann, téitear isteach in `wfi` de réir ama sáraigh, agus má dhúisítear trí bhriseadh idirchroítheach, aisíoctar nialas。
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: comhaireamh na sliotán ar siúl, na gcríochnuithe sean, na ndílleachtaí a scaoiltear le críochnú tar éis cealaithe, na dtuairisceoirí stáitse agus na dtuairisceoirí atá le tógáil.
- `local_wake`: filleann `BareWake` a léann an tsnáithe imlithe láimh.
- Déanann `BareQueue` idirdhealú idir scuaineanna aighneachta gléas bloc agus líonra; tuairiscíonn `slot_leak_cnt` na sliotáin nár tugadh ar ais fós nuair a scriostar an tiománaí, le haghaidh tástála bordleibhéil chun sceitheadh a fhíorú.

### Platóf agus toipeolaí

- Tuarmscaoil `BarePlatform<H>` `Platform`: filleann `probe_topo` `BareTopo` aon-núicléise, cruthaíonn `new_driver` an t-iascaíon le `H::default()`; úsáideann plaigh a dteastaíonn paraiméadtaí rithamaith `BareDriver::new_on` go díreach.
- Cruthaíonn `BareTopo::new` (agus `Default`) toipeolaíocht feidhmíochta aonlárnach homaigineach; glacann `with_cpu_li` le tábla próiseálaithe an bhoird féin; taifeadann `pin_current` an lárnach reatha, agus fíoraíonn `pin_verify` an taifead.
- Cuireann `BareWake` `RemoteWake` chun feidhme: méadaíonn `wake` an cód dúiseachta agus spreagann sé briseadh idirchroítheach; nuair is é an croí as a dtagann an fógra an croí úinéir féin, ní chuireann `wake_from_core` ach an comhartha ar feitheamh, gan briseadh a spreagadh。

### Córas comhaid

Nuair a chnithe `fs`, tuarmscaoiltear `FsDriver`, cinneadh aonair `BareFile`, agus `Cap::direct_io` fíor.

- Téann oscailt, lú, scríobh, comhchruinniú, cur fad, torthánú, comhairle rochtana agus dúnadh faoi gcíuine seachadta bloc; coimhdeann an t-iascaíon na buafáin agus na slábháin go dtí an críochnú.
- Cóipeálann `file_stat` agus `fs_stat` `FileStat` a scríobh an gléas ar ais as buafán toir an tslata; is 128 bhiyte fad shéanta é an buafán toraidh.
- Fillonn `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` agus `fs_sync_dir` stád amháin ar ais.
- Fillonn `fs_read_dir` `Unsupported`: iompraíonn taifid eangair ainmfhíle athfhada, ní féidir le comhráth chomhpháirte an ABI seasta é a shloinneadh, teastaíonn formáid taifid féin ón mplaigh.

### Eangáin

Nuair a chnithe `net`, tuarmscaoiltear `NetDriver`.

- Roinníonn `sock_open` uimhir soicéid agus seolann léirmhínitheoir rialaithe chuig an gcíuine seachadta líonra; feic suíomhanna an mheidhe `op`; aistríonn `sock_adopt` cuí gáin nasc go `BareSock` atá áirithe ag an imle.
- Fillonn `buf_pool_new` `BareBufPool`, taifeachann líon na mroinn agus líon na mbyte in aghaidh gach roinn; má tá líon na mroinn nó líon na mbyte in aghaidh gach roinn nialas, déanann sé dínit. Is `Vec<u8>` é `ManagedBuf`.
- Téann `sock_close` faoi fháinne críochnaithe líonra, agus deirtear an cuí arís tar éis críochnú.

### Fíoch

Nuair a chnithe `watch`, tuarmscaoiltear `WatchDriver`.

- Coimhdeann `dir_watch_open` an slábhá agus suíomhanna scagaithe, díníonn scagadh folamh; tar éh don mplaigh athrú eangair a ghlacadh ar an tsnáithe imlithe, gairtear `inject_dir_event`, lúibíonn an t-iascaíon an t-imeacht agus tógann an t-iascaíon aonair.
- Nuair a scriostar cuí an fhíocha, glustar a himeachtaí féin agus a dtaisceoirí; fiú mura ndúnann `dir_watch_close` go soiléir, ní fhanann imeacht ar bith.
- `dir_watch_next` toghann gach imeacht as an mbreac sin i n-aon ghlaoch amháin; is féidir le haon bhreac amháin a bheith á nochtú ag ilthasc ag an am céanna, cláraitear gach nochtainn go neamhspleách, agus níl ach an nochtainn féin á bhaint amach le cealaíocht gan imeacht fágtha.
- Is idimh-eangáil í `dir_watch_close`; dítear imeachtaí tar éis dúnadh, agus filleann `Closed` ar fheitheamh ina dhiaidh.
- Baineann `proc_wait_exit` agus `raw_fd_wait` úsáid as fáinne chríochnaithe an líonra, agus dhíchódú stádas éalaithe agus comhartha réidhthe faoi seach; is é `BareRawHandle` an lámhseáil éisteachta don fhaisnéiseán bunaidh。Nuair a théann próiseas ogh aas feidhm, seolann an bord críochnú `PROC_WAIT` chuig fáinne an líonra, gan aon bhrainse fiosrúcháin shioncronacha ann。

### Iascaíonna réimse

Stóráiltear crúcaí fearainn go léir i bhfoirm `&'static dyn` laistigh den tiománaí, agus suiteáiltear iad le `set_*_hook`. I gcás crúca nár suiteáladh, filleann an glao comhfhreagrach `Unsupported`, agus glanann `IoDriver::cap()` an ghiotán chomhfhreagrach; léiríonn an tairiseach `CAP` na gnéithe comhdhearcadh-am go fóill. Is cur i bhfeidhm iomlán folamh de chrúcaí an ardáin é `BareNullHook`, le húsáid le tástáil agus le húsáid ag tosú bordleibhéil nach bhfuil crua-earraí ceangailte acu go fóill.

- `BareBlkVolumeHook` (`fs`/`watch`): tacaíonn `read_dir_bulk` agus `volume_info` le `FsBulkDirDriver`; soláthraíonn `mount_list` snáip thosaigh don fhíoch greamhais. Cruthaíonn scath toirte in-léamh amháin leibhéil an phlaigh taifid eangair go díreach, gan dul trí léirmhínitheoir bloc.
- `MountWatchDriver`（`watch`）: nuair a osclaítear `mount_watch_open` ar dtús, síolann sé snapshot leis na húca; úsáideann an clár `inject_mount_event` chun teitheadh teo a chur in iúl; nuasclaíonn an tiomán an snapshot agus cuireann sé i gcinn gach tasc á nochtann, agus glacann an bhreac céanna le go leor nochtainn comhthreomhair. Nuair a sháraíonn acal ar bhreac amháin 8 imeacht, iomprófar é go dtí imeacht `Overflow` amháin; ba chóir don ghlaochóir `mount_list` a athléamh. Iolraíonn an lámhán aitheantas iomaitheora; má chuirtear faoi thiomán eile, filleann sé `InvalidInput`.
- `BareShmHook` (`shm`): filleann `shm_alloc` bunseol mapála dírí agus láimhseáil fhisiceach ó chomhthiomsú leathanach fisiceach in áirithe; fíoraíonn an tiománaí an t-ailíniú agus an fad, agus tugtar an chuóta ar ais trí `shm_free` nuair a scriostar `BareShmRegion`. Is é 4 KiB an t-ailíniú réamhshocraithe (`BARE_SHM_ALIGN`), tacaíonn `shm_create_aligned` suas le 16 KiB (`BARE_SHM_ALIGN_MAX`); glacann `shm_from_raw` seilbh ar réigiún atá aistrithe cheana trí `shm_adopt`, agus filleann sé `Unsupported` de réir réamhshocraithe.
- `BareProcHook`（`proc`）: aisíonn `spawn` pid agus lámhseálacha píblíne na sruthanna caighdeánacha, agus seolann `signal` `ProcSignal`; nuair a théann próiseas ogh aas feidhm, seolann an bord críochnú `PROC_WAIT` chuig fáinne an líonra, agus dhíchódú `proc_wait_exit` `ProcExitStatus`。
- `BareConsoleHook`（`tty`）: filleann `info` ar `TtyInfo`, filleann `set_raw` ar an stát amh roimh an n-athrú; nuair a dhíchealaítear `BareRawGuard`, athchuireann sé an stát sin go beacht, agus is féidir é a ionsuithe go sábháilte. Úsáideann an clár `inject_tty_event` chun bhrú eochrach, eochair scriúcháin nó athrú méid na finscá a chur in iúl; cuireann `tty_next_event` i gcinn gach tasc á nochtann, agus glacann an cunsól céanna le go leor nochtainn comhthreomhair; is é `BARE_TTY_EVENT_MAX` an srianta do gach imeacht amháin, agus is iad `BareTtyEvent` / `BareTtyEventKind` na cineálacha imeachta.
- `BareSignalHook`（`signal`）: ní chuireann an próiseálaí briseadh ach bit atómaiseach a bhliú; fáilteann `take_pending` leis ar an gcroí ciorclaithe; socraíonn an tiománaí gach cineál comhartha chuig an éisteacht a d'fhiair é agus dúisíonn sé an tasc, agus meascann comharthaí atá á n-aisghearrt。Úsáidtear `inject_signal` chun comhartha a sheoladh go díreach ón snáithe ciorclaithe。Seiceáiltear úinéireacht ar lámhseálacha éisteachta freisin, agus má thagann lámhseáil ón taobh amuigh, aisíoctar `InvalidInput`。

## An ABI an léirmhínitheora

Is léirmhínitheoir `#[repr(C)]` le 12 réimse é `BareSubmitItem` (le réims líonadh soiléir `_pad`); léann `slot_key` nialas gur oibríocht rialaithe amháin atá i gceist, gan críochnú a aisghabháil. Soláthraíonn an meidh `op` cóid oibríochta seasta:

- Oibríochtaí comhaid 1 go 16, oibríochtaí líonra 32 agus 33, oibríochtaí fiach 48 agus 49.
- Iolraíonn `flag` roghanna oscailte, leibhéal comhchruinnithe, comhairle rochtana nó treo réidhtheartha; is cuí chomhaid, soicéid, fiach nó próisis é `handle`; iolraíonn `off` agus `arg0`, `arg1` idirim agus scálaraí breise; soláthraíonn `addr` agus `len` ionchur, agus `out_addr` agus `out_len` aschur fada shéanta.

Is taifid `#[repr(C)]` 16 bhiyte é `BareDoneItem`: léann `slot_key` an slat, is líon byte, cuí nó stád diúltach é `res`, is brat réidhtheartha nó stád scarthaithe é `flag`. Mapáiltear stád diúltach go `IoError`, coimeádtar an cód bunaidh.

# hio_bare

Cùl-raon bhùird fhalamh is unikernel do hio. Cleachdaidh e `BarePlatHook` a thèid a sholabh le còd aig ìre a' bhùird gus gairmean an t-siostaim-obrachaidh a chur an àite: cloc mheudhaichte, cadal fada le `wfi` is eadar-bhualaidhean eadar-chridheach, a bharrachd air dà shreath-chrìochnachaidh airson innealan-bhloca is cairt-lìn. Thèid comasan raoin mar liostadh slighean, èisteachd ri ceanglaichean, cuimhne cho-roinnte, sgaradh ghnìomhan, còmhlan-stiùiridh is comharran a cheangal tro chrochaidhean raoin in-phlugaidh, gun a bhith a' putadh a h-uile inneal a-steach don aon eadar-aghaidh.

Tha an draibhear a' cunntadh air `core` is `alloc` a-mhàin, 's e gu bheil e a' togail gu tur air `target_os = "none"`. Tha an tasgadh fhathast fo smachd an snàithne cearclach: aig àm ruith, gheibhear deasbadan bho chuid tasgaidh is prògramas uidheaman, nuair a bhios an t-uidheam deiseil, cuirtear `BareDoneItem` air ais ann am raon crìochnaidh an shlaid, bidh an slat a' dèanamh obair air an taobh earrain gun roinn, gun bhloigean gèilleadh. Bidh slatan roinnean a' ruith gu sioncronach air an dual a' ghabhail, 's urrainn dhaibh geàrr-dhùbhal a ghlèidheadh gu gairid air an ùra, ach chan urrainn dhaibh stad no cadal.

## Prìomh shònraidean

- Dà raon tasgaidh is dà raon crìochnaidh: bidh iarrtasan blàr is lìonra air an cuideamachadh fa leth, bidh an còd-ùra a' gabhail deasbadan a rèir an cuideim, bidh an taobh earrain a' lìonadh a-rìribh a rèir iuchair a' chlaid.
- Leudachadh tabaidh slotan a rèir feum: chan eil slotan air an sgaradh nuair a thòisicheas an draibhear, bidh comas a' leudachadh le duilleag aig a' chiad sgrìobhadh gus `sq_cap` sa mhòd, bidh seòladh a' chlaid seasmhach airson fad-beatha an deasbaid.
- Dìon an aghaidh ath-cheangail: nuair a bhios clat air a leigeil ma sgaoil, bidh a' charabaid a' meudachadh; bidh crìochnaidh an-ùine às deidh tasgadh a chur dheth air a chunntadh mar chrìochnaidh seann-mhòr air sgàth nach eil a' charabaid a' freagairt, chan eil i a' bualadh clat ath-cheangailte.
- Dùsgadh gun chall: thèid an t-àireamh dùsgaidh is an cunntas crìochnachaidh a phasgadh a-steach do `AtomicU64` aon, agus ghabhail ris an aisig is togail a' ginealach le aon CAS; mus tèid a chur gu cadal, thèid dearbhadh san aon raon-critigeach, agus airson feitheamh fada cleachdar `wfi` còmhla ri eadar-bhualadh eadar-chridheach.
- Featan ortagonal: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` fa leth; air falbh gu dearbhaidh, faodar iad a chur an taca ri chèile is an togail gu `aarch64-unknown-none` is `x86_64-unknown-none`.
- Hookaichean raoin a ghabhas a phlugadh a-steach: tha `BareBlkVolumeHook`、`BareShmHook`、`BareProcHook`、`BareConsoleHook`、`BareSignalHook` air an ceangal tro `BareDriver::set_*_hook`; nuair a tha hook a dhìth, tillidh an comas freagarrach `Unsupported`, agus cuiridh `cap()` an comas sin dheth cuideachd.
- Dearbhadh seilbh cheàrn: bidh ceàrn leasach cuir-rèidh is leasach comharra a' giùlan comharradh an duala, nuair a chuirear ri draibhear eile, till `InvalidInput`, chan eil e a' dèanamh mearachd air slotan neo-chòrr.
- Gun tuairm leabhar-lìn stannardach: tha mearachdan inntearnata dràibhearan a' cur an gnìomh `Display` le làimh is a' tionndadh gu `hio_trait::IoError`, a' cumail còd staid thùsail an uidheim; bidh crocan raointe a' tilleadh `IoResult` dìreach, chan eil eadar-aghaidhean phoblach a' nochdadh enum mearachdan inntearnata.

## Geata na feartan

| Ainm a' fheart | Geata co-cheangailte | Comas ùr |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Falamh le làimh | Gun ghaol | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` is `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Gun ghaol | `ShmDriver`, `BareShmRegion`, `BareShmHook` is seastasan co-thaobhadh |
| `proc` | Gun ghaol | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

Thèid `hio_slab` a chur a-steach a-mhàin anns na gearrain a dh'fheumas clàran slatan ath-chuairteach; tha `shm` is `proc` air an làimhseachadh gu tur le griogan a' raoin, gun an eisimeil sin a phutadh a-steach.

## Craobhadh faidhealan

| Faidhle                    | Susbaint                                                             |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Easportadh mòdeilean is earrann phoblach.                           |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` is `BareNullHook` a ghabhas a ghluasad. |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, còighean tasgadair is clàran slatan a' fàs a rèir iarrtas. |
| `src/future.rs`          | Tasgadh feumail: staidh, toradh fad-cheangal, buhail leugh is buhail sgrìobh. |
| `src/error.rs`           | Seòrsaich mearachd a-staigh is codeadh staidh crìochnaidh.          |
| `src/event_queue.rs`     | Cuideam tachartasan air a chleachdadh le cuir-rèidh, roinn is consal. |
| `src/op.rs`              | Còdan-obrach deasbaidh, bitted roghainn is bitted comharra crìochnaidh. |
| `src/fs.rs`              | Cur an gnìomh `FsDriver` is `BareFile`.                              |
| `src/fs_bulk.rs`         | Cur an gnìomh `FsBulkDirDriver`: roinnean is fiosrachadh cèile ann an batcha. |
| `src/net.rs`             | Cur an gnìomh `NetDriver`, `BareSock`, `BareUnboundSock` is `BareBufPool`. |
| `src/watch.rs`           | Cur an gnìomh `WatchDriver`, `BareDirWatch` is cuideam tachartasan roinne. |
| `src/mount.rs`           | Cur an gnìomh `MountWatchDriver`, `BareMountWatch` is cuideam tachartasan teothachd-plugable. |
| `src/shm.rs`             | Cur an gnìomh `ShmDriver` is `BareShmRegion`.                        |
| `src/proc.rs`            | Cur an gnìomh `ProcSpawnDriver` is rannsachadh staidh falbh.         |
| `src/tty.rs`             | Cur an gnìomh `TtyDriver`, `BareRawGuard` is cuideam tachartasan consal. |
| `src/signal.rs`          | Cur an gnìomh `SignalDriver`, `BareSignal` is lìbhrigeadh bitmap earrain. |
| `tests/bare_sim.rs`      | Simulation dearbhach: seachdadh crìochnaidh, earrann eadar-dhualain, cinn-là is cur dheth. |
| `tests/bare_ext_sim.rs`  | Simulation slatan roinnean: liostaich cèile, cuir-rèidh, duilleagan cho-roinnte, tasgaidean, consal is comharra. |

## Cleachdadh is earrann

Bidh an còd-ùra a' cur an gnìomh a' chlaid an toiseach, an uair sin ga chur ris an snàithne cearclach:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Frèama-slàta-ùra: bidh gach dòcas a' leughadh no a' stiùrachadh an t-uisgearachd co-fhreagarrach.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Leugh an t-amadaire-ùra
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Dearbhaich carabaid a' dhùsgaidh a-righe, an uair sin wfi no hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Gluasad earrann eadar-dhualain
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Gluasad crìochnaidhean blàr ri fhaighinn gu out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Gluasad crìochnaidhean lìonra ri fhaighinn gu out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Bidh an snàithne cearclach a' fuasgladh deasbadan còmhdaichte an toiseach, a' prògramadh nan uisgearachd, an uair sin a' feitheamh air crìochnaidh no dhùsgadh eadar-dhualain.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Prògram uidheam blàr le item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` a ghabh `Arc<dyn BarePlatHook>`, faodaidh an còd-ùra ceàrn a' chlaid a ghlèidheadh airson seachdadh earrain, fhad 's a bheir an snàithne cearclach `Rc<BareDriver>` leanaidh.

### Draibhearan

- `new` / `new_on`: cruthaich draibhear is ceàrn dùsgaidh a rèir `DriverCfg`, proiseasar lojsachal gu dearbhaidh nua.
- `with_shared_hook`: cruthaich draibhear le slat cho-roinnte, gus am faighear earrann earrain a ghlèidheadh air taobh an ùra.
- `now_ns`: leugh cloc mho-narach an ùra, a' sàsachd `Clock` cuideachd.
- `flush_submit`: gluasad deasbadan còmhdaichte gu cuideam tasgaidh ri fhaighinn; nuair a tha `submit_all` false, gluasad 32 aig a' mheadhainn gach uair.
- `drain_blk_submit_li` / `drain_net_submit_li`: toir deasbadan a-mach a rèir seòrsa uidheim, till an àireamh a chaidh a sgrìobhadh.
- `submit_wait`: cuir a-steach an toiseach, an uair sin falamh an dà shreath-chrìochnachaidh; ma tha gun chrìochnachadh ann, tèid a-steach do `wfi` a rèir ùine-earrann, agus ma thèid a dhùsgadh le eadar-bhualadh eadar-chridheach, tilleadh le neoni.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: cunntasan slatan san astar, crìochnachaidhean sean, leanaich air an leigeil saor le crìochnachadh às deidh ceàrrachadh, tasgadairean stàigheadh is tasgadairean ri thogail.
- `local_wake`: till `BareWake` a shuidicheas air an cearcall seo.
- Tha `BareQueue` a' sgaradh còighean seachnadh uidheim bloc bho chòighean seachnadh lìonra; tha `slot_leak_cnt` a' deasbad slatan nach eil air an tilleadh fhathast nuair a thèid an draibhear a chur às, airson deuchainnean ìre-bhòrd smuain a dhèanamh air leacan.

### Fianais is topas

- `BarePlatform<H>` a' cur an gnìomh `Platform`: `probe_topo` a' tilleadh `BareTopo` dual singilte, `new_driver` a' togail a' chlaid le `H::default()`; ma tha praramaidean ruith a dhìth, cleachd `BareDriver::new_on` gu dìreach.
- `BareTopo::new` (is `Default`) a' togail topological aon-niùclach co-ionann airson comas, tha `with_cpu_li` a' gabhail a-steach clàr pròiseasan a' bhòird fhèin; tha `pin_current` a' clàradh a' niùclais làithreach, tha `pin_verify` a' dearbhadh an t-clàra.
- `BareWake` a' cur `RemoteWake` an gnìomh: meudaichidh `wake` an t-àireamh dùsgaidh is brosnachaidh eadar-bhualadh eadar-chridheach; nuair a tha an cridhe tùsail cuideachd na chridhe-sealbhaidh, chan eil `wake_from_core` ach a' cur comharra air a chur air dòigh an sàs, gun eadar-bhualadh a bhrosnachadh.

### Siostam faidhle

Nuair a chuirear `fs` an gnìomh, bidh `FsDriver` air a chur an gnìomh, seòrsa cheàirn `BareFile`, `Cap::direct_io` fìor.

- Fosgail, leugh, sgrìobh, sioncronaich, atharraich fad, ro-shuidhich, moladh co-chruinne is dùin a' dol tro chuideam tasgaidh blàr, bidh buhail is slighe fo chumhadh an tasgaidh gus an crìochnaich.
- `file_stat` is `fs_stat` a' copadh `FileStat` a sgrìobh an t-uidheam air ais bho bhuhail toraidh a' chlaid; tha buhail a' thoraidh stèidhichte 128 byte.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` is `fs_sync_dir` a' lìonadh staidh a-mhàin.
- `fs_read_dir` a' tilleadh `Unsupported`: bidh aistean roinne a' cumail ainmean faidhle fad-atharrach, chan urrainn do ABI deasbad fad-cheangal an cur an abairt, feumaidh an t-ùra foirm aistean aige fhèin.

### Lìonra

Nuair a chuirear `net` an gnìomh, bidh `NetDriver` air a chur an gnìomh.

- `sock_open` a' roinn àireamh ceangail is a' lìbhrigeadh deasbad riaghlaid gu cuideam tasgaidh lìonra, faic `op` airson bitted roghainn; `sock_adopt` a' tionndadh ceàrn gun cheangal gu `BareSock` fo chumhachd an cearcall.
- `buf_pool_new` a' tilleadh `BareBufPool`, a' clàradh àireamh blocaichean is àireamh bytes gach bloca; ma tha àireamh blocaichean no bytes gach bloca nua, cuir dheth. `ManagedBuf` 's e `Vec<u8>`.
- `sock_close` a' dol tro raon crìochnaidh lìonra, nuair a bhios e deiseil, till an ceàrn.

### Leasach

Nuair a chuirear `watch` an gnìomh, bidh `WatchDriver` air a chur an gnìomh.

- `dir_watch_open` a' glèidheadh slighe is bitted sgana, a' cur dheth sgana falamh; ma gheibh an t-ùra atharrachadh roinne air an snàithne cearclach, gairm `inject_dir_event`, bidh an draibhear a' lannsaich an tachartais is a' dùsgadh an tasgaidh co-fhreagarrach.
- Nuair a dh'athraichear ceàrn leasach, glan na tachartasan is fèithichean, chan eil e a' fàgail air ais eadhon gun `dir_watch_close` soilleir.
- `dir_watch_next` a thogaidh na h-uile tachartasan a tha aig an deigh-sgrùdadh sin aig aon àm; faodaidh ioma-dhùblachadh feitheamh air an aon deigh-sgrùdadh aig an aon àm, tha gach feitheamh air a chlàradh gu neo-eisimeach, agus bidh ceàrrachadh a' toirt air falbh fhèin fhèin a-mhàin gun tachartasan air a chur an sàs.
- `dir_watch_close` idempotent, bidh tachartasan às deidh a dhùnadh air an toirt air falbh, bidh feitheamh às deidh sin a' tilleadh `Closed`.
- `proc_wait_exit` is `raw_fd_wait` a' dol tro shreath-chrìochnachaidh an lìonraidh, a' de-chòdachadh staid a' chur às is comharra deiseil fa leth; is e `BareRawHandle` làimhseachan èisteachd an dearbh-thomhais. Nuair a thèid fo-phròiseas a chur às, cuiridh am bùird crìochnachadh `PROC_WAIT` a-steach do shreath an lìonraidh, gun sgaoileadh sgrùdaidh cho-òrdanaichte.

### Slatan roinnean

Tha gach griog raon air a stòradh sa draibhear ann an cruth `&'static dyn`, ceangailte le `set_*_hook`. Tha griogan gun cheangal a' cur an crìoch gairm co-fhreaghach a tille `Unsupported`; ghèillidh `IoDriver::cap()` an bit co-fhreaghal; tha seastasan `CAP` a' nochdadh feartan ùine-chompilaidh fhathast. 'S e cur-seata falamh iomlan de `BareNullHook` a th' ann an cur an gnìomh na griog phlatafóim, airson deuchainnean is tòiseachadh ìre-bhòrd gun torrachd fhathast.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` is `volume_info` a' taic `FsBulkDirDriver`; `mount_list` a' toirt snapshot tòiseachaidh do leasach cuir-rèidh. Bidh aistean roinne air an dèanamh gu dìreach le sreath cèile a' leughadh a-mhàin an ùra, gan seachnadh deasbad blàr.
- `MountWatchDriver` (`watch`): `mount_watch_open` a' searbhagachadh an t-snapaig aig a' chiad fhosgailadh le crìoch; bidh a' bhùird ag aithris plugadh te le `inject_mount_event`, nuasgaidh an dràibear an snapaig agus bidh e a' brosnachadh gach obair a tha a' feitheamh, tha an aon deigh-sgrùdadh a' gabhail ris ioma-fheitheimh cho-fhillteach. Nuair a bhios còrd nas àirde na 8 aig aon dheigh-sgrùdadh, thèid a lùbadh gu aon `Overflow`, bu chòir an neach-gairm `mount_list` a leughadh a-rithist. Tha an làmh-siùbhal a' toirt aith-ghin uid, ma chaidh a dhìol do dràibear eile, thigair e air ais le `InvalidInput`.
- `BareShmHook` (`shm`): tha `shm_alloc` a' tille bun-àiteachd mhapachd dhíreach is làmh-ghnìomhaichean fiosaigeach bhon lùgh duilleagan fiosaigeach glèidhte; tha an draibhear a' dearbhadh co-thaobhadh is fad, nuair a thèid `BareShmRegion` a chur às thèid cuota a thille tro `shm_free`. Co-thaobhadh le làimh 4 KiB (`BARE_SHM_ALIGN`), tha `shm_create_aligned` a' taic ri 16 KiB (`BARE_SHM_ALIGN_MAX`); tha `shm_from_raw` a' gabhail thairid an roinn air a ghluasad tro `shm_adopt`, a' tille `Unsupported` le làimh.
- `BareProcHook` (`proc`): thilleas `spawn` pid is làimhseachan pìob an t-srutha àbhaisteach, agus cuiridh `signal` `ProcSignal` a-steach; nuair a thèid fo-phròiseas a chur às, cuiridh am bùird crìochnachadh `PROC_WAIT` a-steach do shreath an lìonraidh, agus de-chòdaichidh `proc_wait_exit` `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` a' tilleadh `TtyInfo`, `set_raw` a' tilleadh an staid thùsail ro an t-siubhail; `BareRawGuard` a' cur air ais gu mionaideach an staid sin nuair a thèid an destructor, faodaidh e a bhith air a steachadh gu tèarainte. Bidh a' bhùird ag aithris bhruthadh putain, putan stad no atharrachadh meud uinneig le `inject_tty_event`, `tty_next_event` a' brosnachadh gach obair a tha a' feitheamh, tha an aon chonsal a' gabhail ris ioma-fheitheimh cho-fhillteach; tha `BARE_TTY_EVENT_MAX` mar uachd-sìos airson aon thachartas, seòrsaichean tachartais `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): cha nì an làimhseachair eadar-bhualaidh ach bit ann am bitmap atamach a shuidheachadh, agus falamhaichidh `take_pending` e air na cridheachan cearcallach; glèidhidh an dràibhear gach seòrsa comharran aig an èisteachd a dh'fheuch e, is dùisgidh e an gnìomh, agus thèid comharran aithriseach a chur còmhla. Faodar `inject_signal` a chleachdadh leis an t-sreath chearcallach gus comharra a chur a-steach gu dìreach. Thèid sealbhadaireachd an làimhseachain èisteachd a dhearbhadh cuideachd; ma thig làimhseachan bhon taobh a-muigh, tilleadh le `InvalidInput`.

## ABI deasbaidh

`BareSubmitItem` 's e deasbad 12-réid `#[repr(C)]` (a' gabhail a-steach `_pad` field lìonaidh soilleir), `slot_key` nua a' ciallachadh riaghladh a-mhàin, gun chùram crìochnaidh. Bidh `op` a' toirt còdan-obrach seasmhach:

- Oibrean faidhle 1 gu 16, oibrean lìonra 32 is 33, oibrean leasach 48 is 49.
- `flag` a' giùlan roghainn fosglaidh, ìre sioncron, moladh co-chruinne no stiùir deiseil; `handle` 's e ceàrn faidhle, ceangail, leasach no proiseas; `off` is `arg0`, `arg1` a' giùlan sgaoileadh is sgealaidean a bharrachd; `addr` is `len` a' mìneachadh cur a-steach, `out_addr` is `out_len` a' mìneachadh farsaing fad-cheangal.

`BareDoneItem` 's e aiste 16 byte `#[repr(C)]`: `slot_key` ag iaradh air slot, `res` 's e àireamh bytes, ceàrn no staidh dhiùbhalach, `flag` 's e comharra deiseil no falbh. Bidh staidh dhiùbhalach air a mhàpachadh gu `IoError`, bidh an còd tùsail air a ghleidheadh.

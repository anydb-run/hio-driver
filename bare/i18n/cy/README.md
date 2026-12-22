# hio_bare

Cefndir noeth a unigerniel hio. Mae'n disodli galwadau'r system weithredu â `BarePlatHook` a ddarperir gan god lefel-fwrdd: cloc monotonig, cysgu hir trwy `wfi`, ymyriadau rhyng-gronfa, a dau gylch cwblhau ar gyfer dyfeisiau bloc a cardiau rhwydwaith. Mae galluoedd maes fel rhestru cyfaint, gwrando ar fowntio, cofrannu rhannol, ynysu tasgau, consol a signalau yn cael eu cysylltu drwy hwgiau maes pluggadwy, heb orfod pigo pob dyfais i mewn i un rhyngwyneb.

Mae'r gyrrwr yn dibynnu ar `core` a `alloc` yn unig, ac mae'n cyfieithu'n uniongyrchol ar `target_os = "none"`. Mae cyflwyniad yn parhau i fod dan reolaeth y ffrwd gylch: mae'r rhedegyn yn tynnu disgrifwyr o'r ciw gyflwyniad ac yn rhaglennu'r offer; pan fo'r offer wedi gorffen mae'n llenwi `BareDoneItem` yn ôl i gylch gorffeniad y hwc, ac mae'r hwc yn gwneud gweithrediadau ochr torri heb ddefnyddio allforio na rhwyg clo. Mae hwcïau domwinaidd yn gweithredu'n ungyrch ar y craidd perchen, ac maent yn gallu dal rhwyg lefel y bwrdd am amser byr, ond nid oes ganddynt ganiatâd i gloci neu gysgu.

## Nodweddau craidd

- Dau gylch gyflwyniad a dau gylch gorffeniad: mae caisiau bloc a rhwydwaith yn cael eu rhoi mewn ciw wedi'u gwahanu, mae cod lefel y bwrdd yn tynnu disgrifwyr yn ôl y ciw, ac mae'r ochr torri yn llenwi gorffeniadau yn ôl allwedd slot.
- Tyfu slotau ar dyletswydd: nid yw'r gyrrwr yn cadw slotau ar gwyn pan yn dechrau, mae gallu yn tyfu fesul tudalen gyda'r crynodeb cyntaf hyd at uchaf `sq_cap`, ac mae cyfeiriadau slot yn parhau'n sefydlog dros gyfnau bywyd y disgrifwr cyfan.
- Codau rhag aildefnydd: pan ryddir slot mae'r cod yn cynyddu; gorffeniadau diweddariol ar ôl canslo tasg yn cael eu cyfrif fel gorffeniadau hen oherwydd cod anghyffredinol, ac ni allant eu daro slot aildefnydd.
- Deffro heb golli dim: mae'r cod deffro a'r cyfrif cwblhau wedi'u pigo i mewn i `AtomicU64` unigol, gan ddefnyddio CAS unigol i gymeradetho'r hysbysiad a chynnal y genhedlaeth; cyn cysgu, gwiririr yn yr un parth critigol, ac mae aros hir yn defnyddio `wfi` ynghyd ag ymyriadau rhyng-gronfa.
- Nodweddau orthogonol: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` pob un annibynnol; caeedig bob un ar ddechrau, gellir eu cyfuno'n rhydd ar gyfer `aarch64-unknown-none` a `x86_64-unknown-none`.
- Bachynnau parth plwgadwy: mae `BareBlkVolumeHook`、`BareShmHook`、`BareProcHook`、`BareConsoleHook`、`BareSignalHook` yn cael eu gosod drwy `BareDriver::set_*_hook`; pan fydd bachyn ar goll, bydd y gallu cyfatebol yn dychwelyd `Unsupported`, a bydd `cap()` hefyd yn analluogi'r gallu hwnnw yn sgil hynny.
- Dilysu perchnaeth amlen: mae amlennau gwylio mowntio a gwylio signal yn cario nodyn perchen; pan gaiff eu rhoi i ddefnydd gan gyrrwr arall maent yn dychwelyd `InvalidInput`, heb wneud gweithrediadau drwy ddrwyll ar slotau anghysylltiedig.
- Dim dibyniaeth ar y llyfrgell safonol: mae gwallau mewnol y gyrrwr yn rhoi gweithrediad `Display` â llaw a'u troi'n `hio_trait::IoError`, gan gadw codau statws gwreiddiol y ddyfais; mae crocynnau maes yn dychwelyd `IoResult` yn uniongyrchol, ac nid yw'r rhyngwyneb cyhoeddus yn datgelu enumau gwall mewnol.

## Cyfyngu nodweddion

| Enw nodwedd | Yn agor gyda | Galluoedd newydd |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Gwag diofyn | Dim | `BareDriver`、`BarePlatform`、`BareQueue`、`BareSubmitItem`、`BareDoneItem`、`BarePlatHook`、`BareNullHook`、`BareTopo`、`BareWake`、`slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`、`BareSock`、`BareUnboundSock`、`BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`、`BareFile`、`FsBulkDirDriver` a `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`、`MountWatchDriver`、`BareDirWatch`、`BareMountWatch`、`BareRawHandle` |
| `shm` | Dim | `ShmDriver`、`BareShmRegion`、`BareShmHook` a chysonyn alinio |
| `proc` | Dim | `ProcSpawnDriver`、`BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`、`BareRawGuard`、`BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`、`BareSignal`、`BareSignalHook` |

Dim ond mewn sliciau sy'n gallu ailgylchu tabl slotiau y cyflwynir `hio_slab`; mae `shm` a `proc` yn cael eu cynnal yn gyfan gwbl gan fachau parth, ac nid ydynt yn tynnu'r dibyniaeth honno i mewn.

## Trefad ffeiliau

| Ffeil                    | Cynnwys                                                              |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Allforio moduleau a rhyngwyebydd cyhoeddus.                          |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` a `BareNullHook` cludoedol.           |
| `src/driver/` | `BareDriver`、`BarePlatform`、`BareTopo`、`BareWake`、ciw ddisgrifyddion a thabl slotiau sy'n tyfu yn ôl y galw. |
| `src/future.rs`          | Tasgau gweithrediad yn aros am orffeniad: sefyllbwyd, canlyniad hyd fficiedig, buffr darllen a buffr ysgrifennu. |
| `src/error.rs`           | Dosbarthiad gwall mewnol a dadcodio sefyllbwyd gorffeniad.          |
| `src/event_queue.rs`     | Ciw digwyddiadau cyffredin i fowntio, ffolderau a chonswl.          |
| `src/op.rs`              | Codau gweithrediad disgrifwyr, bitiau dewis a bitiau baner gorffeniad.|
| `src/fs.rs`              | Gweithredu `FsDriver` a `BareFile`.                                  |
| `src/fs_bulk.rs`         | Gweithredu `FsBulkDirDriver`: ffolderau prynhodd a gwybodaeth cyfaint.|
| `src/net.rs`             | Gweithredu `NetDriver`, `BareSock`, `BareUnboundSock` a `BareBufPool`.|
| `src/watch.rs`           | Gweithredu `WatchDriver`, `BareDirWatch` a chiw digwyddiadau ffolder.|
| `src/mount.rs`           | Gweithredu `MountWatchDriver`, `BareMountWatch` a chiw digwyddiadau hot-plug. |
| `src/shm.rs`             | Gweithredu `ShmDriver` a `BareShmRegion`.                            |
| `src/proc.rs`            | Gweithredu `ProcSpawnDriver` a holi sefyllbwyd gorffeno.            |
| `src/tty.rs`             | Gweithredu `TtyDriver`, `BareRawGuard` a chiw digwyddiadau conswl.  |
| `src/signal.rs`          | Gweithredu `SignalDriver`, `BareSignal` a gyfradda map bitiau torri.|
| `tests/bare_sim.rs`      | Simwleiddio penderfynol: mewnosodi gorffeniad, toriadau rhwng craiddau, amser terfyn a chanslo. |
| `tests/bare_ext_sim.rs`  | Simwleiddio hwcïau domwinaidd: rhestru cyfaint, mowntio, tudalennau rhannol, tasgau, conswl a signal. |

## Defnydd a rhyngwyeb

Mae cod lefel y bwrdd yn rhadw'r hwc yn gyntaf, yna'n rhoi'r gyrrwr i'r ffrwd gylch:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Ysgyth trawiad hwc lefel y bwrdd: mae pob dull yn darllen neu'n gyrru'r offer cyfatebol.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Darllen amserlen y bwrdd
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Ailddilysu cod deffro, yna wfi neu hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Cwmpasu torri rhwng craiddau
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Symud gorffeniadau bloc ar aros i out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Symud gorffeniadau rhwydwaith ar aros i out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Mae'r ffrwd gylch yn gwthlu disgrifwyr drosodol yn gyntaf, yn eu defnyddio i raglennu'r offer, yna'n aros am orffeniad neu ddeffro groes-graidd.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Rhaglennu offer bloc gyda item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` yn derbyn `Arc<dyn BarePlatHook>`; gall cod lefel y bwrdd gadw amlen yr un hwc ar gyfer mewnosodi torri, tra bod y ffrwd gylch yn parhau i dal `Rc<BareDriver>`.

### Gyrrwr

- `new` / `new_on`: creu gyrrwr a amlen deffro yn ôl `DriverCfg`, gyda phroseswr rhyngweithiol rhagosodol yn sero.
- `with_shared_hook`: creu gyrrwr gyda hwc rhannol, gan wneud hi'n hawdd i ochr lefel y bwrdd gadw fynedfa torri.
- `now_ns`: darllen cloc monotoneg lefel y bwrdd, gan fodloni `Clock` ar yr un pryd.
- `flush_submit`: symud disgrifwyr drosodol i'r ciw gyflwyniad a all cael ei ddarparu; pan fydd `submit_all` yn caeth mae mwy na 32 yn cael eu symud bob tro.
- `drain_blk_submit_li` / `drain_net_submit_li`: tynnu disgrifwyr yn ôl math yr offer, dychwelyd nifer y cofnodion a ysgrifennwyd.
- `submit_wait`: yn gyntaf, cyflwynir y gwaith, yna gwareir y ddau gylch cwblhau; os nad oes cwblhad, mae'n mynd i `wfi` yn ôl yr amseror, ac os caiff ei ddeffro gan ymyriad rhyng-gronfa, mae'n dychwelyd sero.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: cyfrifon ar gyfer slotiau ar y gweill, cwblhaniadau hen, amddifaid a ryddheir gan gwblhau ar ôl canslo, disgrifyddion wedi'u storio dros dro, a disgrifyddion sy'n aros i gael eu cymryd.
- `local_wake`: dychwelyd `BareWake` sy'n pwyntio at y cilch hwn.
- Mae `BareQueue` yn gwahaniaethu rhwng ciwiau cyflwyno dyfeisiau bloc a rhwydwaith; mae `slot_leak_cnt` yn adrodd slotiau nad ydynt wedi'u dychwelyd pan ddinistrir y gyrrwr, er mwyn i brofion lefel bwrdd wirio am ollyngiadau.

### Platfform a thopoleg

- `BarePlatform<H>` yn gweithredu `Platform`: mae `probe_topo` yn dychwelyd `BareTopo` un-craidd, mae `new_driver` yn adeiladu hwc gyda `H::default()`; mae bwrdd sydd angen parametryau rhedegyn yn defnyddio `BareDriver::new_on` yn uniongyrchol.
- Mae `BareTopo::new` (a `Default`) yn adeiladu topoleg perfformiad homogynaidd un craidd; mae `with_cpu_li` yn derbyn tabl proseswyr y bwrdd ei hun; mae `pin_current` yn cofnodi'r craidd presennol, ac mae `pin_verify` yn gwirio'r cofnod.
- `BareWake` yn gweithredu `RemoteWake`: mae `wake` yn cynyddu'r cod deffro ac yn sbarduno ymyriad rhyng-gronfa; mae `wake_from_core`, pan fo'r gronfa tarddiadol yn gronfa berchennog, yn gosod y nod crwydrolog yn unig heb sbarduno ymyriad.

### System ffeiliau

Ar ôl galluogi `fs` mae `FsDriver` yn cael ei weithredu; math amlen yw `BareFile`, mae `Cap::direct_io` yn wir.

- Mae agor, darllen, ysgrifennu, cydlynu, addasu hyd, ar gael yn gynhwysol, argymelliad mynediad a chau'n mynd trwy'r ciw gyflwyniad bloc; mae buffr a llwybr yn cael eu cadw gan y tasg nes gorffeniad.
- `file_stat` a `fs_stat` yn copïo `FileStat` a ysgrifennwyd gan yr offer o fuffr canlyniad y slot; mae'r buffr canlyniad wedi'i bennu at 128 beit.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` a `fs_sync_dir` yn llenwi sefyllbwyd yn unig.
- `fs_read_dir` yn dychwelyd `Unsupported`: mae cofnodion ffolder yn cario enwau ffeil hyd newidiol; nid yw ABI disgrifwr hyd fficiedig yn gallu eu mynegi, mae angen fformat cofnod ei hun ar y bwrdd.

### Rhwydwaith

Ar ôl galluogi `net` mae `NetDriver` yn cael ei weithredu.

- `sock_open` yn rhannu rhif sòcét ac yn gyfraddo disgrifwr rheoli i'r ciw gyflwyniad rhwydwaith; gweler modwl `op` ar gyfer bitiau dewis. Mae `sock_adopt` yn troi amlen heb ei chysylltu i `BareSock` a feddir gan y cilch.
- `buf_pool_new` yn dychwelyd `BareBufPool`, yn cofnodi nifer y darnau a nifer y beitau fesul darn; gwrthod pan fo nifer y darnau neu beitau fesul darn yn sero. Mae `ManagedBuf` yn `Vec<u8>`.
- `sock_close` yn mynd trwy'r cylch gorffeniad rhwydwaith; pan fydd gorffenedig mae'n dychwelyd yr amlen.

### Gwylio

Ar ôl galluogi `watch` mae `WatchDriver` yn cael ei weithredu.

- `dir_watch_open` yn cadw llwybr a bitiau hidlo, gwrthod hidlo gwag; pan fo'r bwrdd yn cymryd newid ffolder ar y ffrwd gylch mae'n galw `inject_dir_event`, mae'r gyrrwr yn lachinio'r digwyddiad ac yn deffro'r tasg gyfatebol.
- Pan fo amlen gwylio yn cael ei dinistrio mae'n clirio ei ddigwyddiadau ei hun a'i arosion; heb `dir_watch_close` esplicit nid oes arosion gwrthod.
- `dir_watch_next` tynnu holl ddigwyddiadau'r gwyliad hwnnw mewn un cam; gellir aros am y gwyliad un gan nifer o waith ar yr un pryd, cofrestrir pob arosyn yn annibynol, ac nid yw canslo ond yn tynnu ei hun ef heb adael digwyddiadau yn ôl.
- `dir_watch_close` yn idempotentaidd; digwyddiadau ar ôl cau yn cael eu calediga, arosiadau dilynol yn dychwelyd `Closed`.
- Mae `proc_wait_exit` a `raw_fd_wait` yn defnyddio cylch cwblhau rhwydwaith, gan ddehongli statws allan a nod parod yn y drefn honno; trws gwrando disgrifiwr crai yw `BareRawHandle`. Pan fydd is-gynllun yn gorffen, mae'r fwrdd yn anfon cwblhad `PROC_WAIT` i'r cylch rhwydwaith, heb gangen ymholiad cydamserol.

### Hwcïau domwinaidd

Mae bachau parth i gyd yn cael eu cadw o fewn y gyrrwr ar ffurf `&'static dyn`, ac yn cael eu gosod gyda `set_*_hook`. Mae bach heb ei osod yn gwneud i'r alwad gyfatebol ddychwelyd `Unsupported`, ac mae `IoDriver::cap()` yn clirio'r did gyfatebol; mae'r cysonyn `CAP` yn dal i adlewyrchu nodweddion amser cyfieithu. Mae `BareNullHook` yn weithrediad hollol wag o fachau platfform, ar gyfer profion a chychwyn lefel bwrdd nad yw eto wedi'i gysylltu â chaledwedd.

- `BareBlkVolumeHook` (`fs`/`watch`): mae `read_dir_bulk` a `volume_info` yn gefnogaeth i `FsBulkDirDriver`; mae `mount_list` yn darparu sgrin dechreuol i wylio mowntio. Mae cofnodion ffolder yn cael eu cynhyrchu'n uniongyrchol gan haen cyfaint darllen-unig lefel y bwrdd, heb fynd trwy disgrifwyr bloc.
- `MountWatchDriver` (`watch`): `mount_watch_open` ar agor am y tro cyntaf yn haddo'r snapshot gyda chrochell; mae'r bwrdd yn defnyddio `inject_mount_event` i adrodd ar gasglu poeth, mae'r gyrrwr yn diweddaru'r snapshot ac yn deffro pob arosyn, ac mae'r gwyliad un yn cefnogi nifer o arosion cydamserol. Pan fo nifer y digwyddiadau ar gwyliad un yn mynd dros 8, mae'n plygu i un `Overflow`, dylai'r alwyr ail-lennu `mount_list`. Mae'r llawndi yn cario nodiant perchen, pasio at gyrrwr arall yn dychwelyd `InvalidInput`.
- `BareShmHook` (`shm`): mae `shm_alloc` yn dychwelyd cyfeiriad sylfaen wedi'i fapio'n uniongyrchol a handlen ffisegol o'r pwll tudalennau ffisegol wedi'u neilltuo; mae'r gyrrwr yn gwirio aliniad a hyd, ac mae `BareShmRegion` yn dychwelyd y cwota drwy `shm_free` pan gaiff ei ddinistrio. Yr aliniad diofyn yw 4 KiB (`BARE_SHM_ALIGN`), mae `shm_create_aligned` yn cynnal hyd at 16 KiB (`BARE_SHM_ALIGN_MAX`); mae `shm_from_raw` yn cymryd drosodd ranbarth sydd eisoes wedi'i drosglwyddo drwy `shm_adopt`, ac yn dychwelyd `Unsupported` yn ddiofyn.
- `BareProcHook` (`proc`): mae `spawn` yn dychwelyd pid a thrysau piblinell ar gyfer llifau safonol, ac mae `signal` yn anfon `ProcSignal`; pan fydd is-gynllun yn gorffen, mae'r fwrdd yn anfon cwblhad `PROC_WAIT` i'r cylch rhwydwaith, a ddehonglir gan `proc_wait_exit` fel `ProcExitStatus`.
- `BareConsoleHook` (`tty`): mae `info` yn dychwelyd `TtyInfo`, mae `set_raw` yn dychwelyd y sefyllfa wreiddiol cyn newid; mae `BareRawGuard` yn adfer y sefyllfa honno'n manwl ar ddadcyfrif, a gellir ei nestio'n ddiogel. Mae'r bwrdd yn defnyddio `inject_tty_event` i adrodd ar bwyso allwedd, allwedd atal, neu newid maint y ffenestr; mae `tty_next_event` yn deffro pob arosyn, ac mae'r consool un yn cefnogi nifer o arosion cydamserol; mae terfyn y digwyddiad unigol yn `BARE_TTY_EVENT_MAX`, math y digwyddiadau yw `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): dim ond gosod y map bit atomig y mae'r rhaglen trin ymyriadau yn ei wneud, ac mae `take_pending` yn gwareu ar y gronfa y dolen; mae'r gyriant yn cloi pob math o signal i'r gwrando a ofynnodd amdano ac yn deffro'r dasg, gan uno signalau sy'n ailadrodd. Mae `inject_signal` ar gael i'r thread gylch ei anfon yn uniongyrchol. Mae trysau gwrando hefyd yn gwirio'r perchennog, ac mae trws allanol yn dychwelyd `InvalidInput`.

## ABI disgrifwyr

Mae `BareSubmitItem` yn disgrifwr `#[repr(C)]` 12 meudr (gan gynnwys maes lledyniad ` _pad`); mae `slot_key` sero yn golygu rheoli yn unig, heb adfer gorffeniad. Mae modwl `op` yn darparu codau gweithrediad sefydlog:

- Gweithrediadau ffeil 1 i 16, gweithrediadau rhwydwaith 32 a 33, gweithrediadau gwylio 48 a 49.
- Mae `flag` yn cario dewisiadau agor, lefel cydlyniad, argymelliad mynediad neu gyfeiriad barod; mae `handle` yn amlen ffeil, sòcét, gwyliwr neu broses; mae `off` a `arg0`, `arg1` yn cario cymesur a sgalariadau ychwanegol; mae `addr` a `len` yn disgrifio mewnbwn, mae `out_addr` a `out_len` yn disgrifio allbwn hyd fficiedig.

Mae `BareDoneItem` yn gofnod `#[repr(C)]` 16 beit: mae `slot_key` yn pwyntio'n ôl at y slot, mae `res` yn nifer o eithiau, amlen neu statws negatif, mae `flag` yn baner barod neu gorffeno. Mae statws negatif yn cael ei fapio i `IoError`; mae'r cod gwreiddiol yn cael ei gadw.

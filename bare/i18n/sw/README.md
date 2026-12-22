# hio_bare

Backend ya mashine tupu na unikernel ya hio. Inatumia `BarePlatHook` inayotolewa na msimbo wa kiwango cha ubao badala ya maitijo ya mfumo wa uendeshaji: saa ya monotoni, usingizi mrefu wa `wfi` na vikwazo vya kati ya viini, pamoja na pete mbili za ukamilishaji za vifaa vya vizuizi na kadi za mtandao. Uwezo wa maeneo kama vile uorodheshaji wa vifaa, usikilizaji wa uunganishaji, kumbukumbu inayoshirikiwa, upatikanaji wa kazi, konsoli na ishara hupatikana kupitia mizinga ya maeneo inayoweza kuwekwa na kuondolewa, bila kulazimisha vifaa vyote kuingizwa kwenye kiolesura kimoja.

Driva hutegemea `core` na `alloc` tu, inaweza kukusanywa moja kwa moja kwenye `target_os = "none"`. Uwasilishaji bado unafuata na kifito cha mzunguko: wakati wa kufanya, kufuta desriptori kutoka kwenye urati wa uwasilishaji na kuprograma kifaa, baada ya kifaa kukamilika inandika `BareDoneItem` kwenye mzunguko wa kukamilika wa kifunga, kifunga kinafanya mambo ya upande wa kushushisho bila kukusanya na bila kufunga la kuzuia. Vifunga vya maeneo hufanywa kazi kwa usawa kwenye kiungo chenye haki, vinaweza kushika lock ya kianga cha borodi kwa muda mfupi, lakini havitoshi kuzuia au kulala.

## Sifa za msingi

- Mizunguko miwili ya uwasilishaji na mizunguko miwili ya kukamilika: maombi ya kifaa cha sehemu na ya mtandao yanaorodheshwa tofauti, kodi ya kianga cha borodi inatambaa desriptori kulingana na urati, upande wa kushushisho anandika kukamilika kulingana na kiurano cha slot.
- Kupanuka kwa ujazo wa slot kama inavyohitajika: driva inapoanza haijabaki slot, uwezo huongezeka ukurasa kwa ukurasa tangu kuandika kwanza hadi juu ya `sq_cap`, mawezio ya slot hubaki thabiti wakati wote wa maisha ya desriptori.
- Namba ya kuzuia marejeesho: slot inapopachikwa, namba huongezeka, baada ya jukumu kulimwa, kukamilika lililotekelwa linahesabiwa kama la kale kwa sababu namba haijafiki, halijali slot iliyorejeshwa tena.
- Kuamsha bila kupoteza chochote: nambari ya kuamsha na hesabu ya ukamilishaji huingizwa kwenye `AtomicU64` moja, huku CAS moja ikichukua taarifa na kuendeleza kizazi; kabla ya kulala, ukaguzi hufanywa katika eneo lilelile la muhimu, huku kusubiri kwa muda mrefu kikutumia `wfi` pamoja na kikwazo cha kati ya viini.
- Sifa huru: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` zote ni huru; kwa chaguo-msingi zote zimezimwa, zinaweza kuchanganywa kwa njia yoyote na kukusanywa kwenye `aarch64-unknown-none` na `x86_64-unknown-none`.
- Vifunguo vya eneo vinavyoweza kupandwa na kutolewa: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` huunganishwa kupitia `BareDriver::set_*_hook`; kama kifunguo kipo kutokwepo, uwezo mwingiliano urudisha `Unsupported`, na `cap()` pia itazima uwezo huo.
- Uthibitisho wa haki ya handle: handles za usikilizi wa kuunganisha na usikilizi wa ishara zina kiambulishi cha haki, zinapowekwa kwa driva nyingine hujibu `InvalidInput`, hazijali slot isiyohusishwa.
- Bila kutegemea kitovu cha kawaida: makosa ya ndani ya driver yana `Display` iliyoandikwa kwa mkono na kuitabisha kuwa `hio_trait::IoError`, ikibaki namba asili ya hali ya kifaa; kofu za eneo hurejesha `IoResult` moja kwa moja, kiolesura cha umma hakishiri orodha ya makosa ya ndani.

## Lango la vipengele

| Jina la kipengele   | Huwashwa pamoja     | Uwezo mpya                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Tupu kwa chaguo-msingi   | Hakuna           | `BareDriver`、`BarePlatform`、`BareQueue`、`BareSubmitItem`、`BareDoneItem`、`BarePlatHook`、`BareNullHook`、`BareTopo`、`BareWake`、`slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`、`BareSock`、`BareUnboundSock`、`BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`、`BareFile`、`FsBulkDirDriver` na `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`、`MountWatchDriver`、`BareDirWatch`、`BareMountWatch`、`BareRawHandle` |
| `shm`    | Hakuna           | `ShmDriver`、`BareShmRegion`、`BareShmHook` na thabiti za uoanishaji                    |
| `proc`   | Hakuna           | `ProcSpawnDriver`、`BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`、`BareRawGuard`、`BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`、`BareSignal`、`BareSignalHook`                            |

`hio_slab` huletwa tu katika vipande vinavyohitaji jedwali la sloti linaloweza kurejeshwa; `shm` na `proc` hubebwa kabisa na ndoano za kikoa, na haziingizi utegemezi huo.

## Mpangilio wa faili

| Faili                     | Maudhi                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Utoaji wa moduli na kimu cha kiungo cha nje.                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` na `BareNullHook` inayoweza kusafirishwa.           |
| `src/driver/`            | `BareDriver`、`BarePlatform`、`BareTopo`、`BareWake`、foleni za vifafanuzi na jedwali la sloti linalokua kwa mahitaji. |
| `src/future.rs`          | Majukumu ya operesheni ya kushikilia kukamilika: hali, matokeo ya ukubwa uliosawazishwa, bufaa ya kusoma na bufaa ya kuandika.                 |
| `src/error.rs`           | Ufanyikishaji wa makosa ya ndani na ufunguo wa hali ya kukamilika.                                         |
| `src/event_queue.rs`     | Urati wa matukio shirikishi wa kuunganisha, directory na konsole.                                   |
| `src/op.rs`              | Vitambulisho vya operesheni za desriptori, alama za chaguo na alama za kukamilika.                                   |
| `src/fs.rs`              | Mfanyiko wa `FsDriver` na `BareFile`.                                       |
| `src/fs_bulk.rs`         | Mfanyiko wa `FsBulkDirDriver`: directory na maelezo ya volume kwa mzunguko.                           |
| `src/net.rs`             | Mfanyiko wa `NetDriver`, `BareSock`, `BareUnboundSock` na `BareBufPool`.    |
| `src/watch.rs`           | Mfanyiko wa `WatchDriver`, `BareDirWatch` na urati wa matukio ya directory.                  |
| `src/mount.rs`           | Mfanyiko wa `MountWatchDriver`, `BareMountWatch` na urati wa matukio ya hot-plug.         |
| `src/shm.rs`             | Mfanyiko wa `ShmDriver` na `BareShmRegion`.                                 |
| `src/proc.rs`            | Mfanyiko wa `ProcSpawnDriver` na uhandishi wa hali ya mwisho.                               |
| `src/tty.rs`             | Mfanyiko wa `TtyDriver`, `BareRawGuard` na urati wa matukio ya konsole.                  |
| `src/signal.rs`          | Mfanyiko wa `SignalDriver`, `BareSignal` na usafirishaji wa bit-map ya kushushisho.                   |
| `tests/bare_sim.rs`      | Mfano wa uamri: kuweka kukamilika, kushushisho kati ya viungo, muda umeisha na uilimwaji.                         |
| `tests/bare_ext_sim.rs`  | Mfano wa vifunga vya maeneo: kuorodhesha volume, kuunganisha, ukurasa wa pamoja, majukumu, konsole na ishara.             |

## Matumizi na kimu

Kodi ya kianga cha borodi kwanza hufanya kifunga, kisha humpa drifa kifito cha mzunguko:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Mzunguko wa kifunga cha borodi: kila usali unasoma au kuchora hardware husika.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Soma taima ya kianga cha borodi
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Thibitisha tena namba ya kuseka, kisha wfi au hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Wezesha kushushisho kati ya viungo
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Hamisha kukamilika cha sehemu kinachosubiri kwenye out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Hamisha kukamilika cha mtandao kinachosubiri kwenye out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Kifito cha mzunguko kwanza huondoa desriptori zilizobaki, zinatumike kuprograma kifaa, kisha hushikilia kukamilika au kuseka kati ya viungo.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programa kifaa cha sehemu kwa item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` hushikilia `Arc<dyn BarePlatHook>`, kodi ya kianga cha borodi inaweza kubaki na handle ya kifunga kimoja kwa ajili ya kuingiza kushushisho, wakati kifito cha mzunguko hakiendelea kuwa na `Rc<BareDriver>`.

### Driva

- `new` / `new_on`: kutengeneza driva na handle ya kuseka kulingana na `DriverCfg`, kiungo cha kijeraha kwa chaguo-msingi ni sifuri.
- `with_shared_hook`: kutengeneza driva kwa kifunga cha pamoja, kwa ajili ya kianga cha borodi kubaki na mlango wa kushushisho.
- `now_ns`: kusoma saa ya monotoniki ya kianga cha borodi, ikishavunia `Clock`.
- `flush_submit`: kuhamisha desriptori zilizobaki kwenye urati wa uwasilishaji usiokamilika; chuki `submit_all` ni ya uongo, kila mara hushambaa 32 hadi.
- `drain_blk_submit_li` / `drain_net_submit_li`: kulingana na aina ya kifaa, kufuta desriptori, kurudi idadi ya kurasa zilizowekwa.
- `submit_wait`: kwanza hutuma ombi, kisha hutosha pete hizo mbili za ukamilishaji; ikiwa hakuna ukamilishaji, huingia katika `wfi` kwa muda uliopangwa, na ikiwa inaamshwa na kikwazo cha kati ya viini, hurudisha sifuri.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: hesabu za sloti zinazoshughulikiwa, ukamilishaji wa kizamani, yatima walioachiliwa na ukamilishaji baada ya kughairiwa, vifafanuzi vilivyohifadhiwa kwa muda na vifafanuzi vinavyosubiri kuchukuliwa.
- `local_wake`: kurudi `BareWake` inayoelekea mzunguko huu.
- `BareQueue` hutofautisha foleni za uwasilishaji za vifaa vya block na za mtandao; `slot_leak_cnt` huripoti sloti ambazo hazijarejeshwa wakati kiendeshi kinaharibiwa, kwa ajili ya majaribio ya ngazi ya bodi kuthibitisha uvujaji.

### Jukwaa na topolojia

- `BarePlatform<H>` hufanya `Platform`: `probe_topo` hurudi kiungo kimoja cha `BareTopo`, `new_driver` hutumia `H::default()` kufunga kifunga; borodi inayohitaji vigezo vya wakati wa kufanya kazi inatumia `BareDriver::new_on` moja kwa moja.
- `BareTopo::new` (na `Default`) huunda topolojia ya utendaji ya kiini kimoja cha aina moja, `with_cpu_li` hupokea jedwali la wasindikaji lililojengwa ndani ya bodi; `pin_current` hurekodi kiini cha sasa, `pin_verify` huthibitisha rekodi.
- `BareWake` hutekeleza `RemoteWake`: `wake` huongeza nambari ya kuamsha na kuzindua kikwazo cha kati ya viini; `wake_from_core` inapokuwa kwamba kiini kilichotuma ni kiini mwenye dhamana, huweka alama ya kazi isiyokamilika tu bila kuzindua kikwazo.

### Mfumo wa faili

Kwa `fs` kuwa imeanzishwa, hufanya `FsDriver`, aina ya handle ni `BareFile`, `Cap::direct_io` ni kweli.

- Kufungua, kusoma, kuandika, usawazisho, marekebisho urefu, ukusanyaji wa awali, mapendekezo ya mzunguko na kufunga hufanya kazi kwa urati wa uwasilishaji wa sehemu, bufaa na njia zinaendeshwa na jukumu hadi kukamilika.
- `file_stat` na `fs_stat` huchukua `FileStat` iliyokurudishwa na kifaa kutoka kwenye bufaa ya matokeo ya slot; bufaa ya matokeo ni 128 bayti.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` na `fs_sync_dir` huzirudi tu hali.
- `fs_read_dir` hurudi `Unsupported`: rekodi za directory zina majina ya faili yenye urefu usiosawazishwa, ABI ya desriptori yenye ukubwa uliosawazishwa haina jinsi ya kuifafanua, borodi inahitaji muundo wake mwenye wa rekodi.

### Mtandao

Kwa `net` kuwa imeanzishwa, hufanya `NetDriver`.

- `sock_open` hugawanya nambari za socket na kutoa desriptori za udhibiti kwenye urati wa uwasilishaji wa mtandao, vichaguo vya alama vipo katika moduli ya `op`; `sock_adopt` hubadilisha handle isiyoshikiliwa kuwa `BareSock` inayodhibiwa na mzunguko.
- `buf_pool_new` hurudi `BareBufPool`, inarekodi idadi ya vipunguza na bayti kila pungu; idadi ya vipunguza au bayti kwa pungu ikiwa sifuri hushiliniwa. `ManagedBuf` ni `Vec<u8>`.
- `sock_close` hufanya kazi kwa mzunguko wa kukamilika wa mtandao, baada ya kukamilika inarudi handle.

### Usikilizi

Kwa `watch` kuwa imeanzishwa, hufanya `WatchDriver`.

- `dir_watch_open` huhifadhi njia na alama za kuchuja, hushiliniwa kuchuja tupu; borodi inapoona mabadiliko ya directory kwenye kifito cha mzunguko huita `inject_dir_event`, driva husimamisha tukio na kuseka jukumu husika.
- Kamata wa handle ya usikilizi hutoa tukio lake na waonjeshi wake, bila `dir_watch_close` ya kawaida hakuna kiyoyozi.
- `dir_watch_next` huchukua matukio yote ya ufuatiliaji huo kwa mara moja; ufuatiliaji huo huo unaweza kusubiriwa na majukumu mengi kwa wakati mmoja, kila usubiri unasajiliwa kivyake, na kughairi huondoa tu usubiri husika bila kuacha matukio yoyote。
- `dir_watch_close` ni idempotent, matukio baada ya kufunga hupotezwa, kutegemea baadaye hurudi `Closed`.
- `proc_wait_exit` na `raw_fd_wait` hutumia pete ya ukamilishaji wa mtandao, huku zikifasili mtindo wa kutoka na alama ya uko tayari mtawalia; kichakataji cha usikilizaji cha kifasili halisi ni `BareRawHandle`. Mchakato mdogo unapotoka, ubao huweka ukamilishaji wa `PROC_WAIT` kwenye pete ya mtandao, bila matawi ya uhandani kwa ulinganishaji.

### Vifunga vya maeneo

Ndoano za kikoa zote huhifadhiwa ndani ya kiendeshi kwa umbo la `&'static dyn`, na hupachikwa kwa `set_*_hook`. Ndoano ambazo hazijapachikwa hufanya mwito unaohusika urejeshe `Unsupported`, na `IoDriver::cap()` hufuta biti inayohusika; thabiti ya `CAP` bado huakisi vipengele vya wakati wa uandishi. `BareNullHook` ni utekelezaji mtupu kabisa wa ndoano ya jukwaa, kwa ajili ya majaribio na uanzishaji wa ngazi ya bodi ambao bado haujaunganishwa na maunzi.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` na `volume_info` hushikilia `FsBulkDirDriver`; `mount_list` hutoa picha ya awali kwa usikilizi wa kuunganisha. Rekodi za directory huandaliwa moja kwa moja na tabaka la borodi la kupumzika la volume, haitumii desriptori za sehemu.
- `MountWatchDriver` (`watch`): `mount_watch_open` mara ya kwanza inapofunguliwa hutumia hook kupandisha snapshot; boardi hutumia `inject_mount_event` kuripoti hot-plug, driveri husasisha snapshot na kuamsha majukumu yote yanayosubiri, na mfuatiliaji mmoja huauni masubiri sambamba mengi. Mfuatiliaji mmoja anapokuwa na msongamano wa zaidi ya matukio 8 yanayosubiri, hukunjwa kuwa `Overflow` moja, na mwita anapaswa kusoma `mount_list` upya. Kishikilio hubeba kitambulisho cha mmiliki, na kukabidhiwa kwa driveri nyingine hurejesha `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` hurudisha anwani ya msingi ya ramani ya moja kwa moja na kishikio cha kimwili kutoka kwenye dimbwi la kurasa za kimwili lililohifadhiwa; kiendeshi huthibitisha uoanishaji na urefu, na wakati `BareShmRegion` inaharibiwa, hurejesha mgao kupitia `shm_free`. Uoanishaji chaguo-msingi ni 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` inaunga mkono hadi 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` huchukua eneo lililohamishwa kupitia `shm_adopt`, na kwa chaguo-msingi hurudisha `Unsupported`.
- `BareProcHook` (`proc`): `spawn` hurudisha pid na kichakataji cha mabomba ya mtiririko sanifu, huku `signal` ikituma `ProcSignal`; mchakato mdogo unapotoka, ubao huweka ukamilishaji wa `PROC_WAIT` kwenye pete ya mtandao, ambao `proc_wait_exit` hufasili `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` hurejesha `TtyInfo`, na `set_raw` hurejesha hali ya awali kabla ya kubadilisha; `BareRawGuard` inapofutwa hurejesha hali hiyo kwa usahihi, na inaweza kuingizwa kwa usalama. Boardi hutumia `inject_tty_event` kuripoti bonyezi, bonyezi la kusitisha, au mabadiliko ya ukubwa wa dirisha; `tty_next_event` huamsha majukumu yote yanayosubiri, na konsoli moja huauni masubiri sambamba mengi; kikomo cha tukio kwa mara moja ni `BARE_TTY_EVENT_MAX`, na aina za matukio ni `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): mpangilio wa kukabiliana na vikwazo huweka tu alama kwenye ramani atomiki, huku `take_pending` ikitosha kwenye viini vya mzunguko; programu-inuisha huhifadhi ishara kila aina kwenye usikilizaji uliouomba na kuamsha kazi, huku ishara zinazorudiwa zikichanganywa. `inject_signal` hutumiwa na utekelezaji wa mzunguko kutuma ishara moja kwa moja. Kichakataji cha usikilizaji pia hihakikisha dhamana; kichakataji cha nje hurudisha `InvalidInput`.

## ABI ya desriptori

`BareSubmitItem` ni desriptori yenye vitambuo 12 vya `#[repr(C)]` (ikiwa `_pad` ndoto ya kuongeza), `slot_key` ikiwa sifuri inamaanisha udhibiti tu, hakuna kukamua kukamilika. Moduli ya `op` hutoa vitambulisho vya utulivu:

- Operesheni za faili 1 hadi 16, operesheni za mtandao 32 na 33, operesheni za usikilizi 48 na 49.
- `flag` huleta vichaguo vya kufungua, kiwango cha usawazisho, mapendekezo ya mzunguko au mwelekeo wa kuthibisha; `handle` ni faili, socket, usikilizi au handle ya mchakato; `off` na `arg0`, `arg1` huleta mabadiliko na vipimo vya ziada; `addr` na `len` hufafanua tawamu, `out_addr` na `out_len` hufafanua matokeo yenye ukubwa uliosawazishwa.

`BareDoneItem` ni rekodi ya `#[repr(C)]` ya 16 bayti: `slot_key` inaelekea slot, `res` ni idadi ya bayti, handle au hali hasi, `flag` ni alama ya kuthibisha au alama ya mwisho. Hali hasi inatumishiwa kwenye `IoError`, alama ya awali inabaki.

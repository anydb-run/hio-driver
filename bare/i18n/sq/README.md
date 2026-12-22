# hio_bare

Backend-i bare-metal dhe unikernel i hio. Ai zëvendëson thirrjet e sistemit operativ me një `BarePlatHook` të ofruar nga kodi i pllakës: ora monotone, gjumi i gjatë me `wfi` dhe ndërprerjet ndërbërthamore, si dhe dy unaza përfundimi për pajisjet bllok dhe kartën e rrjetit. Aftësitë e fushës si numërimi i volumeve, dëgjimi i montimit, memoria e përbashkët, izolimi i detyrave, konsola dhe sinjalet lidhen përmes kllapave të fushës të pluggueshme, pa pasur nevojë të futen të gjitha pajisjet në të njëjtën ndërfaqe.

Driver-i varët vetëm nga `core` dhe `alloc` dhe mund të kompilohet drejtpërdrejt në `target_os = "none"`. Dërgimi vazhdon të zbatohet nga fija e ciklit: në kohë ekzekutimi merr descriptorët nga radha e dërgimit dhe i programon pajisjet, pasi pajisja përfundon shkruan `BareDoneItem` te unaza e përfundimit e kancellerit; kancelleri bën vetëm operacione anësore të ndërprerjes pa alokim dhe pa bllokim ngadalës. Kancellet e fushave ekzekutohen sinkronisht në thellin pronar, mund të mbajnë shkurtësisht shfrytëzimin e nivelit të pllakës, por nuk duhet të bllokohen ose të flejnë.

## Karakteristika kryesore

- Dy unaza dërgimi dhe dy unaza përfundimi: kërkesat e bllokut dhe të rrjetit rreshtohen veçmas, kodi i nivelit të pllakës merr descriptorët sipas radhës, ana e ndërprerjes plotëson përfundimet sipas çelësit të gropës.
- Tabela e gropëve rritet sipas kërkesës: në nisjen e driver-it nuk rezervohen groda, kapaciteti rritet sipas faqes me shkrimin e parë deri te kufiri `sq_cap`, adresa e gropës mbetet e qëndrueshme gjatë gjithë ciklit të jetës së descriptorit.
- Kodi i kufizimit të ripërdorimit: te lëshimi i gropës rritet kodi, përfundimet e vonuara pas anulimit të detyrës me kod që nuk përputhet llogariten si të paraskaduar dhe nuk godasin gropën e ripërdorur.
- Zgjim pa humbje: kodi i zgjimit dhe numëruesi i përfundimeve shtyhen në një `AtomicU64`, me një CAS të vetëm për të kërkuar njoftimin dhe për të avancuar brezësinë; para gjumit, verifikimi bëhet në të njëjtin rajon kritik, ndërsa pritjet e gjata përdorin `wfi` me ndërprerje ndërbërthamore.
- Karakteristika të ortogonale: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` secila e pavarur; të gjitha të çaktivuara në mënyrë të parazgjedhur, mund të kombinohen në ndërtim për `aarch64-unknown-none` dhe `x86_64-unknown-none`.
- Grepa të plugueshëm të domenit: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` montohen përmes `BareDriver::set_*_hook`; kur mungon grepi, aftësia përkatëse kthehet `Unsupported`, dhe `cap()` gjithashtu e fik atë aftësi.
- Verifikimi i pronësisë së dorëpruajësve: dorëpruajësit e vëzhgimit të montimeve dhe sinjaleve mbajnë identifikuesin e pronësisë; kur përdoren nga një driver tjetër kthehet `InvalidInput`, nuk operohet gabimisht në groda të padërsyuara.
- Pa varësi nga libreria standarde: gabimet e brendshme të driver-it implementojnë `Display` të shkruar dorë dhe konvertohen në `hio_trait::IoError`, duke ruajtur kodet origjinale të gjendjes së pajisjes; hook-et e domain-it kthejnë drejtpërdrejt `IoResult`, ndërsa interface-i publik nuk ekspozon enum-et e brendshme të gabimeve.

## Kontrolli i veçorive

| Emri i veçorisë | Aktivizohet bashkë | Aftësi të reja |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Parazgjedhur bosh | Asnjë | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` dhe `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Asnjë | `ShmDriver`, `BareShmRegion`, `BareShmHook` dhe konstantet e rreshtimit |
| `proc` | Asnjë | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` futet vetëm në pjesët që kanë nevojë për një tabelë vendesh të riciklueshme; `shm` dhe `proc` mbështeten plotësisht nga grepat e domenit dhe nuk e tërheqin këtë varësi.

## Struktura e skedave

| Skedë                    | Përmbajtje                                                         |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Eksportimi i moduleve dhe ndërfaqja e hapur.                       |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` dhe `BareNullHook` portues.        |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, radhët e përshkruesve dhe tabela e vendeve që rritet sipas nevojës. |
| `src/future.rs`          | Detyrat e operacioneve që presin përfundim: gjendja, rezultat me gjatësi fiks, bufer leximi dhe bufer shkrimi. |
| `src/error.rs`           | Klasifikimi i gabimeve të brendshme dhe dekodimi i gjendjes së përfundimit. |
| `src/event_queue.rs`     | Radha e ngjarjeve e përbashkët për montimet, direktorit dhe konzolën. |
| `src/op.rs`              | Kodet e operacioneve të descriptorëve, bitet e opsioneve dhe bitet e shenjit të përfundimit. |
| `src/fs.rs`              | Implementimi i `FsDriver` dhe `BareFile`.                           |
| `src/fs_bulk.rs`         | Implementimi i `FsBulkDirDriver`: direktori masiv dhe informatat e vëllimeve. |
| `src/net.rs`             | Implementimi i `NetDriver`, `BareSock`, `BareUnboundSock` dhe `BareBufPool`. |
| `src/watch.rs`           | Implementimi i `WatchDriver`, `BareDirWatch` dhe radha e ngjarjeve të direktorisë. |
| `src/mount.rs`           | Implementimi i `MountWatchDriver`, `BareMountWatch` dhe radha e ngjarjeve të ngarkimit të nxeftë. |
| `src/shm.rs`             | Implementimi i `ShmDriver` dhe `BareShmRegion`.                     |
| `src/proc.rs`            | Implementimi i `ProcSpawnDriver` dhe pyetjet për gjendjen e daljeve. |
| `src/tty.rs`             | Implementimi i `TtyDriver`, `BareRawGuard` dhe radha e ngjarjeve të konzolës. |
| `src/signal.rs`          | Implementimi i `SignalDriver`, `BareSignal` dhe dërgimi i bitatave të ndërprerjes. |
| `tests/bare_sim.rs`      | Simulim deterministik: injektimi i përfundimeve, ndërprerje mes thellojve, kohëzgjatje dhe anulim. |
| `tests/bare_ext_sim.rs`  | Simulim i kancelleve të fushave: listimi i vëllimeve, montimi, faqet e përbashkëta, detyrat, konzola dhe sinjalet. |

## Përdorimi dhe ndërfaqja

Kodi i nivelit të pllakës fillimisht e implementon kancellerin, pastaj i dorëzon driver-in fijasë së ciklit:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Kufi i kancellerit të pllakës: çdo metodë lexon ose shtyn hardware-in përkatës.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // lexon orën e pllakës
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // rivlerëson kodin e zgjimimit, pastaj wfi ose hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // nisë ndërprerje mes thellojve
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // kalon përfundimet e prana të bllokut te out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // kalon përfundimet e prana të rrjetit te out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Fija e ciklit fillimisht zbrazdhë descriptorët e ndërmendur, i programon pajisjet me ta, pastaj pret përfundim ose zgjim mes thellojve.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programon pajisjen e bllokut me item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` pranon `Arc<dyn BarePlatHook>`, kodi i pllakës mund të ruajë dorëpruajës të të njëjtës kancelleri për injektimin e ndërprerjeve, ndërsa fija e ciklit vazhdon të mbajë `Rc<BareDriver>`.

### Driver-i

- `new` / `new_on`: krijon driver-in dhe dorëpruajësin e zgjimimit sipas `DriverCfg`, thelloja logjike parazgjedhur është zero.
- `with_shared_hook`: krijon driver-in me kanceller të përbashkët, i lehtëson anën e pllakës të ruajë hyrjen e ndërprerjes.
- `now_ns`: lexon orën monotone të pllakës, nëkohësisht e plotëson `Clock`.
- `flush_submit`: kalon descriptorët e ndërmendur në radhën e dërgimit të merrshme; kur `submit_all` është false, çdo herë kalon deri në 32.
- `drain_blk_submit_li` / `drain_net_submit_li`: merr descriptorët sipas kategorisë së pajisjes, kthen numrin e shkrimeve.
- `submit_wait`: fillimisht dërgon, pastaj zbraz dy unazat e përfundimeve; kur nuk ka përfundime, hyn në `wfi` sipas kufirit të kohës, ndërsa kur zgjohet nga një ndërprerje ndërbërthamore, kthen zero.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: numërimi i vendeve në fluturim, përfundimeve të vjetruara, jetimëve të lëshuar nga përfundimi pas anulimit, përshkruesve të përkohshëm dhe përshkruesve në pritje për t'u marrë.
- `local_wake`: kthen `BareWake` që tregon ciklin e rruajtshëm.
- `BareQueue` dallon radhët e dërgimit për pajisje bllok dhe rrjet; `slot_leak_cnt` raporton vendet që nuk janë kthyer ende kur shkatërrohet drejtuesi, për testet e nivelit të bordit të verifikojnë rrjedhjet.

### Platforma dhe topoloxhia

- `BarePlatform<H>` implementon `Platform`: `probe_topo` kthen `BareTopo` me thell të vetëm, `new_driver` ndërkon kancellerin me `H::default()`; pllakat që kërkojnë parametra në kohë ekzekutimi përdorin drejtpërdrejt `BareDriver::new_on`.
- `BareTopo::new` (dhe `Default`) ndërton një topologji homogjene performance me një bërthamë; `with_cpu_li` pranon tabelën e procesorëve që vjen me bordin; `pin_current` regjistron bërthamën aktuale, `pin_verify` verifikon regjistrimin.
- `BareWake` implementon `RemoteWake`: `wake` rrit kodin e zgjimit dhe shkakton një ndërprerje ndërbërthamore; `wake_from_core`, kur bërthama burim është edhe bërthama pronare, vetëm vendos shenjën e prisshme, pa shkaktuar ndërprerje.

### Sistemi i skedave

Me `fs` aktivizuar, implementon `FsDriver`, lloji i dorëpruajësit është `BareFile`, `Cap::direct_io` është i vërtetë.

- Hapja, leximi, shkrimi, sinkronizimi, rregullimi i gjatësisë, paraalokimi, sugjerimi i aksesit dhe mbyllja kalojnë të gjitha përmes radhës së dërgimit të bllokut, buferët dhe shtigjet mbahen nga detyra para përfundimit.
- `file_stat` dhe `fs_stat` kopjojnë `FileStat` të shkruar nga pajisja nga buferi i rezultatit të gropës; buferi i rezultatit është i fiksuar 128 bajte.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` dhe `fs_sync_dir` vetëm plotësojnë gjendjen.
- `fs_read_dir` kthen `Unsupported`: regjistrat e direktorisë mbajnë emra skedash me gjatësi të ndryshueshme, ABI e descriptorëve me gjatësi fiks nuk mund t'i shprehë, pllaka duhet të ketë formatin e vetë të regjistrave.

### Rrjeti

Me `net` aktivizuar, implementon `NetDriver`.

- `sock_open` ndan numrin e socket-ve dhe dërgon descriptor kontrolit në radhën e dërgimit të rrjetit, bitet e opsioneve i sheh në modulën `op`; `sock_adopt` kthen dorëpruajësin e palidhur në `BareSock` të poseduar nga cikli.
- `buf_pool_new` kthen `BareBufPool`, regjistron numrin e blloqeve dhe numrin e bajeve për blloku; kur numri i blloqeve ose numri i bajeve për blloku është zero, refuzohet. `ManagedBuf` është `Vec<u8>`.
- `sock_close` kalon përmes unazës së përfundimit të rrjetit, pas përfundimit i dorëzon dorëpruajësin.

### Vëzhgimi

Me `watch` aktivizuar, implementon `WatchDriver`.

- `dir_watch_open` ruaj shtigjin dhe bitet e filtrimit, refuzon filtrin bosh; pllaka kur merr ndryshime të direktorisë në fijasë të ciklit thërret `inject_dir_event`, driver-i lëshon ngjarjen dhe zgjon detyrën përkatëse.
- Kur dorëpruajësi i vëzhgimit demokstruohet, pastron ngjarjet dhe pritarët e vetë, edhe pa `dir_watch_close` të eksplikuara nuk mbetet.
- `dir_watch_next` merr njëherësh të gjitha ngjarjet e atij monitorimi; i njëjtë monitorim mund të pritet nga shumë detyra njëkohësisht, çdo pritje regjistrohet pavarësisht, ndërsa anulimi heq vetëm vetën dhe nuk lë ngjarje të mbetura.
- `dir_watch_close` është idempotent, ngjarjet pas mbylljes heshten, pritjet pas kthojnë `Closed`.
- `proc_wait_exit` dhe `raw_fd_wait` përdorin unazën e përfundimeve të rrjetit, duke dekoduar përkatësisht gjendjen e daljes dhe shenjën e gatishmërisë; doreza e dëgjimit për deskriptorët e pjepur është `BareRawHandle`. Kur procesi i nënshëm dal, pllaka dërgon përfundimin `PROC_WAIT` në unazën e rrjetit, pa degë sinkronizimi.

### Kancellet e fushave

Grepat e domenit ruhen të gjithë brenda drejtuesit si `&'static dyn` dhe montohen me `set_*_hook`. Një grep i pamontuar bën që thirrja përkatëse të kthejë `Unsupported`, dhe `IoDriver::cap()` pastron bitin përkatës; konstantja `CAP` pasqyron ende veçoritë e kohës së përpilimit. `BareNullHook` është implementimi plotësisht bosh i grepit të platformës, për teste dhe për nisjen e bordeve që nuk janë lidhur ende me harduer.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` dhe `volume_info` mbështesin `FsBulkDirDriver`; `mount_list` ofron snapshot-in fillestar për vëzhgimin e montimeve. Regjistrat e direktorisë prodhohen drejtpërdrejt nga shtresa e vetëm-leksimore e vëllimeve të pllakës, nuk kalojnë përmes descriptorëve të bllokut.
- `MountWatchDriver` (`watch`): `mount_watch_open` në hapjen e parë përdor hook-u për të mbjellë snapshot-in; plaka përdor `inject_mount_event` për të raportuar zgjeshjen në rrugë (hot-plug), driveri përditëson snapshot-in dhe zgjon të gjitha detyrat në pritje, i njëjtë monitorim mbështet shumë pritje paralele. Kur grumbulli i një monitorimi përkalon 8 ngjarje, ato shprehen në një `Overflow`, thërrasësi duhet të rilejojë `mount_list`. Dhëmbja mban identifikuesin e pronarit, kur dorëzohet tek një driver tjetër kthen `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` kthen nga grupi i rezervuar i faqeve fizike bazën e mapimit të drejtpërdrejtë dhe dorezën fizike; drejtuesi verifikon rreshtimin dhe gjatësinë, dhe `BareShmRegion` kthen kuotën përmes `shm_free` gjatë shkatërrimit. Rreshtimi i parazgjedhur është 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` mbështet deri në 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` merr përsipër rajonin e transferuar përmes `shm_adopt`, dhe si parazgjedhje kthen `Unsupported`.
- `BareProcHook` (`proc`): `spawn` kthen pid-in dhe dorezat e tubacioneve të rrjedhave standarde, ndërsa `signal` dërgon `ProcSignal`; kur procesi i nënshëm dal, pllaka dërgon përfundimin `PROC_WAIT` në unazën e rrjetit, i cili dekodohet nga `proc_wait_exit` si `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` kthen `TtyInfo`, `set_raw` kthen gjendjen e parë para ndryshimit; `BareRawGuard` kur shkatëllohet rikthen saktësisht atë gjendje, mund të mbizemër me siguri. Plaka përdor `inject_tty_event` për të raportuar shtypje të tastave, tastin e ndërprerjes ose ndryshime dimensionesh dritare, `tty_next_event` zgjon të gjitha detyrat në pritje, i njëjtë kontrollë mbështet shumë pritje paralele; kufiri i ngjarjeve për thirrje është `BARE_TTY_EVENT_MAX`, llojet e ngjarjeve janë `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): procedura e trajtimit të ndërprerjeve vetëm vendos bitet në një hartë bitesh atomike; `take_pending` zbraz atë në bërthamën e ciklit; driveri e ruajnë çdo sinjal te monitoruesi që e ka kërkuar atë dhe e zgjon detyrën, ndërsa sinjalet e përsëritura bashkohen. `inject_signal` përdoret nga fijeja e ciklit për dërgim të drejtpërdrejtë. Dorezat e dëgjimit po ashtu kontrollojnë pronësinë; dorezat e jashtme kthejnë `InvalidInput`.

## ABI e descriptorëve

`BareSubmitItem` është descriptor 12-fushësh `#[repr(C)]` (përmban fushën e plotësimi të eksplikueme `_pad`), `slot_key` zero do të thotë vetëm kontrol, pa thirrje përfundimi. Modulën `op` jep kode të qëndrueshme operacionesh:

- Operacione skedash 1 deri në 16, operacione rrjeti 32 dhe 33, operacione vëzhgimi 48 dhe 49.
- `flag` mban opsionet e hapjes, nivelin e sinkronizimit, sugjerimin e aksesit ose drejtimin e gatishmërisë; `handle` është dorëpruajësi i skedës, socket-it, vëzhgimit ose procesit; `off` dhe `arg0`, `arg1` mbajnë ofshimin dhe skalarët shtesë; `addr` dhe `len` përshkruajnë hyrjen, `out_addr` dhe `out_len` përshkruajnë daljen me gjatësi fiks.

`BareDoneItem` është regjistër 16-bajt `#[repr(C)]`: `slot_key` kthehet te groda, `res` është numri i bajeve, dorëpruajësi ose gjendje negative, `flag` është shenja e gatishmërisë ose daljeje. Gjendja negative mapohet te `IoError`, kodi origjinal ruhet.

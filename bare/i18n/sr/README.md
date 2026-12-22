# hio_bare

hio бекенд за голу машину и unikernel. Користи `BarePlatHook` које обезбеђује код на нивоу плоче уместо позива оперативног система: монотоно сатно време, дugo спавање помоћу `wfi` и прекиде између језгара, те два прстена завршетака за блок уређаје и мрежне картице. Доменске способности — еnumerација томова, праћење монтирања, дељена меморија, изолација задатака, конзола и сигнали — повезују се преко убадаљивих доменских хукова, без потребе да се сви уређаји натерају у исти интерфејс.

Дривер зависи само од `core` и `alloc` и може се директно компилирати за `target_os = "none"`. Пошаљба и даље припада циклусној нити: рантајм узима дескрипторе из реда пошаљбе и програмира уређај; после завршетка уређаја у прстен завршетка хука враћа `BareDoneItem`, а хук обавља само операције на страни прекида без алоекције и без блокирајућих кравки. Доменски хук се синхротно извршава на власничкој јади, може кратко држати кравку нивоа плоче, али не сме ни да блокира ни да спава.

## Кључне карактеристике

- Два прстена пошаљбе и два прстена завршетка: захтеви блок уређаја и мреже ређују се одвојено, код нивоа плоче узима дескрипторе по редовима, а страна прекида враћа завршетке по кључу слота.
- Раст табеле слотова по потреби: при покретању дривера се не резервишу слотови, капацитет расте по страници уз прво писање до горње границе `sq_cap`, а адреса слота остаје стабилна током целог животног циклуса дескриптора.
- Генерацијска ознака против повторног коришћења: при ослобађању слота се повећава ознака; касни завршетак после отказивања задатка, јер ознака не одговара, рачуна се као застарели завршетак и не погађа поново коришћени слот.
- Буђење без губитка: ознака генерације буђења и бројач завршетака спакују се у један `AtomicU64`; један CAS преузима обавештење и помера генерацију. Пре спавања проверава се у истој критичној области; дуго чекање користи `wfi` уз прекид између језгара.
- Ортогоналне карактеристике: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` су међусобно независне; подразумевано су све искључене и могу се изабирани комбиновати за компилацију на `aarch64-unknown-none` и `x86_64-unknown-none`.
- Ubacivi domenski hakovi: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` priključuju se putem `BareDriver::set_*_hook`; u slučaju da hak nedostaje, odgovarajuća sposobnost vraća `Unsupported`, a `cap()` zatvara tu sposobnost.
- Верификација припадности ручке: ручке за праћење качења и сигнале носе ознаку власника; када се предају другом дриверу, враћа се `InvalidInput` и не долази до погрешне операције на несродним слотовима.
- Bez zavisnosti od standardne biblioteke: interne greške drajvera ručno implementiraju `Display` i konvertuju se u `hio_trait::IoError`, čuvajući originalni kod statusa uređaja; domenski hakovi direktno vraćaju `IoResult`, a javni interfejs ne izlaže interne greške.

## Kapije funkcionalnosti

| Naziv funkcionalnosti   | Takođe uključuje     | Dodatne mogućnosti                                                       |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Podrazumevano prazno   | nema           | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`, `BareFile`, `FsBulkDirDriver` i `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm`    | nema           | `ShmDriver`, `BareShmRegion`, `BareShmHook` i konstante poravnanja                    |
| `proc`   | nema           | `ProcSpawnDriver`, `BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`, `BareRawGuard`, `BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`, `BareSignal`, `BareSignalHook`                            |

`hio_slab` se uvodi samo u delovima kojima je potrebna tabela slotova sa recikliranjem; `shm` i `proc` u potpunosti nose domenske kuke i ne uvlače tu zavisnost.

## Распоред фајлова

| Фaјл                     | Садржај                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Извоз модулa и јавни интерфејс.                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` и портативни `BareNullHook`.           |
| `src/driver/`            | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, redovi deskriptora i tabela slotova koja raste na zahtev. |
| `src/future.rs`          | Оперативни задатак за чекање завршетка: стање, резултат фиксне дужине, читаони и пишући буфер.                 |
| `src/error.rs`           | Класификација интерних грешака и декодовање стања завршетка.                                         |
| `src/event_queue.rs`     | Заједнички ред догађаја за качење, директоријум и конзолу.                                   |
| `src/op.rs`              | Оперативни кодови дескриптора, опциони битови и знакови завршетка.                                   |
| `src/fs.rs`              | Имплементација `FsDriver` и `BareFile`.                                       |
| `src/fs_bulk.rs`         | Имплементација `FsBulkDirDriver`: пакетни директоријум и информације о волумену.                           |
| `src/net.rs`             | Имплементација `NetDriver`, `BareSock`, `BareUnboundSock` и `BareBufPool`.    |
| `src/watch.rs`           | Имплементација `WatchDriver`, `BareDirWatch` и ред догађаја директоријума.                  |
| `src/mount.rs`           | Имплементација `MountWatchDriver`, `BareMountWatch` и ред догађаја топлотног убацивања/вађења.         |
| `src/shm.rs`             | Имплементација `ShmDriver` и `BareShmRegion`.                                 |
| `src/proc.rs`            | Имплементација `ProcSpawnDriver` и упит стања изласка.                               |
| `src/tty.rs`             | Имплементација `TtyDriver`, `BareRawGuard` и ред догађаја конзоле.                  |
| `src/signal.rs`          | Имплементација `SignalDriver`, `BareSignal` и испорука преко бит-мапе прекида.                   |
| `tests/bare_sim.rs`      | Детерминистичка симулација: убацивање завршетака, међужарни прекиди, истек времена и отказивање.                         |
| `tests/bare_ext_sim.rs`  | Симулација доменских хук-ова: енумерација волумена, качење, заједничке стране, задаци, конзола и сигнали.             |

## Коришћење и интерфејс

Код нивоа плоче прво имплементира хук, па дривер предаје циклусној нити:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Скелет хука нивоа плоче: свака метода чита или покреће одговарајући хардвер.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // чита тајмер нивоа плоче
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // поново провери ознаку буђења, па wfi или hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // изазви међужарни прекид
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // пресели чекајуће блокове завршетке у out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // пресели чекајуће мрежне завршетке у out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Циклусна нит прво испрати заједничке дескрипоре, користи их за програмирање уређаја, па чека завршетак или међужарно буђење.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Програмирај блок уређај са item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` прихвата `Arc<dyn BarePlatHook>`; код нивоа плоче може задржати ручку истог хука за убацивање прекида, док циклусна нит наставља да држи `Rc<BareDriver>`.

### Дривер

- `new` / `new_on`: креира дривер и ручку буђења по `DriverCfg`; логички процесор подразумевано је нула.
- `with_shared_hook`: креира дривер са заједничким хуком, што олакшава држање улаза за прекиде на страни плоче.
- `now_ns`: чита монотони сат нивоа плоче, истовремено задовољава `Clock`.
- `flush_submit`: преноси заједничке дескрипоре у доступан ред пошаљбе; када `submit_all` је нет, сваког пута се преноси највише 32.
- `drain_blk_submit_li` / `drain_net_submit_li`: узима дескрипторе по категорији уређаја, враћа број уписаних.
- `submit_wait`: прво се пошаље захтев, затим се испразне оба прстена завршетака; ако нема завршетака, улази у `wfi` по истечењу времена, а ако га пробуди прекид између језгара, враћа нулу.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: brojanje slotova u toku, zastarelih završetaka, siročića koje posle otkazivanja oslobodi završetak, pripremljenih deskriptora i deskriptora koji čekaju preuzimanje.
- `local_wake`: враћа `BareWake` који указује на ову циклусну нит.
- `BareQueue` pravi razliku između redova za predaju blokovnog uređaja i mreže; `slot_leak_cnt` prijavljuje slotove koji nisu vraćeni pri uništenju drajvera, za proveru curenja u testovima na nivou ploče.

### Платформа и топологија

- `BarePlatform<H>` имплементира `Platform`: `probe_topo` враћа једнојарни `BareTopo`, `new_driver` конструје хук помоћу `H::default()`; плоче које требају параметре у рантајму директно користе `BareDriver::new_on`.
- `BareTopo::new` (i `Default`) konstruiše jednojezgrenu homogenu topologiju performansi, `with_cpu_li` prihvata tabelu procesora sa same ploče; `pin_current` beleži trenutno jezgro, `pin_verify` proverava zapis.
- `BareWake` реализује `RemoteWake`: `wake` повећава ознаку генерације буђења и покреће прекид између језгара; `wake_from_core` када је изворно језгро исто као власничко, само поставља ознаку чекања и не покреће прекид.

### Файл систем

Када се омогући `fs`, имплементира се `FsDriver`; тип ручке је `BareFile`, `Cap::direct_io` је истинито.

- Отварање, читање, писање, синхронизација, промена дужине, преалокација, препорука приступа и затварање одлазе кроз блок ред пошаљбе; буфер и путање до завршетка држи задатак.
- `file_stat` и `fs_stat` копирају `FileStat` које уређај вратио из резултатног буфера слота; резултатни буфер је фиксно 128 бајтова.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` и `fs_sync_dir` врате само стање.
- `fs_read_dir` враћа `Unsupported`: записнице директоријума имају варијабилне називе фајлова, ABI фиксне дужине дескриптора не може да то изрази; плоче треба сопствен формат записница.

### Мрежа

Када се омогући `net`, имплементира се `NetDriver`.

- `sock_open` додејцује број сокова и доставља контролни дескриптор у мрежни ред пошаљбе; опциони битови види `op` моду; `sock_adopt` претвара необезбеђену ручку у `BareSock` који поседује циклус.
- `buf_pool_new` враћа `BareBufPool`, бележи број блокова и бајта по блоку; када је број блокова или бајта по блоку нула, одбија. `ManagedBuf` је `Vec<u8>`.
- `sock_close` иде кроз мрежни прстен завршетка; после завршетка враћа ручку.

### Праћење

Када се омогући `watch`, имплементира се `WatchDriver`.

- `dir_watch_open` чува путању и филтер битове, одбија празан филтер; плоче на циклусној нити после што допре до промене директоријума позивају `inject_dir_event`, дривер закључава догађај и буди одговарајући задатак.
- Када се деструктује ручка праћења, бришу се сопствени догађаји и чекаоци; чак и без експлицитног `dir_watch_close` ништа не остаје.
- `dir_watch_next` jednim pozivom preuzima sve događaje tog posmatrača; isti posmatrač može istovremeno čekati više zadataka, svako čekanje se nezavisno evidentira, a otkazivanje uklanja samo sebe bez ostataka događaja.
- `dir_watch_close` је идемпотентан; догађаји после затварања се одбацују, наредна чекања враћају `Closed`.
- `proc_wait_exit` и `raw_fd_wait` идеју кроз мрежни прстен завршетака и дешифрују редом статус изласка и ознаку спремности; дескриптор за слушање изворних описника јесте `BareRawHandle`. Када подпроцес изађе, плоча у мрежни прстен убацује завршетак `PROC_WAIT`, без гране за синхронизовано испитивање.

### Доменски хук-ови

Domenske kuke se čuvaju u drajveru kao `&'static dyn` i montiraju pomoću `set_*_hook`. Nepostavljene kuke čine da odgovarajući poziv vrati `Unsupported`, a `IoDriver::cap()` briše odgovarajući bit; konstanta `CAP` i dalje odražava karakteristike u vreme kompajliranja. `BareNullHook` je potpuno prazna implementacija platformskih kuka, za testove i pokretanje na nivou ploče pre povezivanja na hardver.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` и `volume_info` подржавају `FsBulkDirDriver`; `mount_list` даје почетни снимак за праћење качења. Записнице директоријума директно производи ниво плоче са заједничким волуменом, не иде кроз блок дескриптор.
- `MountWatchDriver` (`watch`): `mount_watch_open` pri prvom otvaranju koristi hook za inicijalno popunjavanje snapšota; ploća prijavljuje toplo ubacivanje putem `inject_mount_event`, draiver ažurira snapšot i budi sva zadataka u čekanju, isti posmatrač podržava više paralelnih čekanja. Kada se kod jednog posmatrača nagomilase više od 8 događaja, sabiru se u jedan `Overflow`, pozivnik treba ponovo da pročit `mount_list`. Upotrebljavani upravljač nosi identifikaciju vlasnika, predaja drugom draiveru vraća `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` iz rezervisanog pula fizičkih stranica vraća osnovnu adresu direktnog mapiranja i fizičku ručku; drajver proverava poravnanje i dužinu, a `BareShmRegion` pri uništenju vraća kvotu preko `shm_free`. Podrazumevano poravnanje je 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` podržava do 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` preko `shm_adopt` preuzima već prenetu oblast, a podrazumevano vraća `Unsupported`.
- `BareProcHook` (`proc`): `spawn` враћа pid и дескрипторе цеви стандардних токова, `signal` доставља `ProcSignal`; када подпроцес изађе, плоча у мрежни прстен убацује завршетак `PROC_WAIT`, који `proc_wait_exit` дешифрује као `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` vraća `TtyInfo`, `set_raw` vraća prethodno sirovo stanje; `BareRawGuard` pri destrukciji tačno vraća to stanje, bezbedno se može ugnezđivati. Ploća prijavljuje pritiske tastera, prekidni taster ili promenu veličine prozora putem `inject_tty_event`, `tty_next_event` budi sva zadataka u čekanju, isti konzol podržava više paralelnih čekanja; maksimalan broj događaja po pozivu je `BARE_TTY_EVENT_MAX`, vrste događaja su `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): програм за обраду прекида само поставља битове у атомском битовом пољу, а `take_pending` их испразни на циклусном језгру; драјвер сваки сигнал закључава на слушалици која га је затражила и буди задатак, док се поновљени сигнали спајају. `inject_signal` омогућава циклусном таску директно да достави сигнал. Дескриптор слушалице такође проверава власништво; спољни дескриптори враћају `InvalidInput`.

## ABI дескриптора

`BareSubmitItem` је `#[repr(C)]` дескриптор са 12 поља (са `_pad` експлицитним пољима пуњења); `slot_key` је нула за само контролу, без повлачења завршетка. `op` моду даје стабилне оперативне кодове:

- Файл операције 1 до 16, мрежне операције 32 и 33, праћење операције 48 и 49.
- `flag` носи опције отварања, ниво синхронизације, препоруку приступа или правца спремноста; `handle` је ручка фајла, сокова, праћеног објекта или процеса; `off` и `arg0`, `arg1` носе помераје и додатне скалари; `addr` и `len` описују улаз, `out_addr` и `out_len` описују излаз фиксне дужине.

`BareDoneItem` је `#[repr(C)]` запис од 16 бајтова: `slot_key` указује назад на слот, `res` је број бајтова, ручка или негативно стање, `flag` је ознака спремноста или изласка. Негативно стање се мапира на `IoError`, оригинални код се чува.

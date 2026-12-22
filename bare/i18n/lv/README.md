# hio_bare

hio bare-metal un unikernel aizmugure. Tas ar plates koda nodrošinātu `BarePlatHook` aizvieto operētājsistēmas izsaukumus: monotons pulkstenis, `wfi` ilgstošs miegs un starpkodu pārtraukumi, kā divu pabeigšanas loku komplekts bloku ierīcēm un tīkla kartei. Tādas jomas kā tomu uzskaitīšana, montēšanas notikumu klausīšanās, koplietotā atmiņa, uzdevumu izolācija, konsole un signāli tiek pievienotas, izmantojot spraudījamus domēna āķus, tāpēc visas ierīces nav jāiespiež vienā saskarnē.

Vadītāji ir atkarīgi tikai no `core` un `alloc`, un tos var tieši kompilēt ar `target_os = "none"`. Iesniegšanu joprojām vada cirkļa šķībs: izpildes laikā no iesniegšanas rindkopas tiek ņemti deskriptori un ierīce tiek programmēta; pabeigti ierīce atpakaļpilda tausta pabeigšanas riņķi ar `BareDoneItem`; tausts veic tikai bez atmiņas piesaistes un bez bloķējošām aizslēgumiem pārtraukuma puses darbības. Jomu tausti tiek sinhroni izpildīti uz īpašnieka kodolu, var īsi turēt dēļa līmeņa aizslēgumu, bet nedrīkst bloķēt vai migt.

## Galvenās iezīmes

- Divi iesniegšanas riņķi un divi pabeigšanas riņķi: bloku iekārtas un tīkla pieprasījumi tiek rindkopti atsevišķi; dēļa līmeņa kods no rindkopas ņem deskriptorus, un pārtraukuma pusē pabeigšanas tiek atpakaļpildītas pēc slots atslēgas.
- Slots tabulas augšana pēc vajadzības: vadītāja startā nav rezervētas slots; talpība pie pirmās rakstīšanas pieaug lapa pa lapai līdz `sq_cap` ierobežojumam; slots adrese visā deskriptora dzīves cikla laikā paliek stabila.
- Paaudzes kods pret atkalizlietošanu: slots atbrīvošanas laikā paaudzes kods tiek palielināts; pēc uzdevuma atcelšanas vēlu ieradusies pabeigšanas, jo paaudzes kods neatbild, tiek uzskatīta par novecojušu pabeigšanu un nesatikš atkalizlietoto slots.
- Modināšana bez zudumiem: modināšanas kods un pabeigšanas skaitītājs tiek ievietoti vienā `AtomicU64`, lai ar vienu CAS operāciju pieņemtu paziņojumu un paaugstinātu paaudzes skaitu; pirms miega pārbaude notiek tajā pašā kritiskajā sektorā, bet ilgām gaidīšanām tiek izmantots `wfi` kopā ar starpkodu pārtraukumiem.
- Ortogonālas iezīmes: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` katrs atsevišķs; pēc noklusējuma visas ir izslēgtas, un tās var brīvi kombinēt kompilācijai uz `aarch64-unknown-none` un `x86_64-unknown-none`.
- Iespiejamie jomas kārķi: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` tiek piemontēti ar `BareDriver::set_*_hook`; ja kārķis trūkst, atbilstošā funkcija atgriež `Unsupported`, un `cap()` atbilstoši atspējo šo funkciju.
- Roku piederības pārbaude: montāžas novērošanas un signālu novērošanas rokas nes īpašnieka identifikatoru; nododot tās citam vadītājam lietošanai, atgriež `InvalidInput`, neveidojot kļūdas nesavienotos slots.
- Bez standarta bibliotēkas atkarības: vadītāju iekšējās kļūdu realizācijā `Display` tiek rakstīts manuāli un pārveidots par `hio_trait::IoError`, saglabājot ierīces sākotnējo stāvokļa kodu; jomas taustiņi tieši atgriež `IoResult`, publiskais interfeiss neatklāj iekšējos kļūdu uzskaitītājus.

## Funkciju vārti

| Funkcijas nosaukums   | Kopā ieslēdz     | Jaunās iespējas                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Pēc noklusējuma tukšs   | Nav           | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`, `BareFile`, `FsBulkDirDriver` un `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm`    | Nav           | `ShmDriver`, `BareShmRegion`, `BareShmHook` un izlīdzinājuma konstantes                    |
| `proc`   | Nav           | `ProcSpawnDriver`, `BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`, `BareRawGuard`, `BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`, `BareSignal`, `BareSignalHook`                            |

`hio_slab` tiek ieviests tikai tajos griezumos, kuros nepieciešama atkārtoti izmantojamu slotu tabula; `shm` un `proc` pilnībā sedz domēna āķi, neievelkot šo atkarību.

## Failu izkārtojums

| Fails                    | Saturs                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Moduļu eksports un publiskā saskarne.                                  |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` un pārnēsājams `BareNullHook`.         |
| `src/driver/`            | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, deskriptoru rinda un pēc pieprasījuma augoša slotu tabula. |
| `src/future.rs`          | Darbības uzdevums, gaidot pabeigšanu: stāvoklis, fiksēta garuma rezultāti, lasīšanas buferis un rakstīšanas buferis. |
| `src/error.rs`           | Iekšējās kļūdu kategorijas un pabeigšanas stāvokļa dekodēšana.       |
| `src/event_queue.rs`     | Notikumu rindkopa montāžai, katalogiem un konsolei.                   |
| `src/op.rs`              | Deskriptora darbības kodi, opciju biti un pabeigšanas karognīši.      |
| `src/fs.rs`              | `FsDriver` reālizācija un `BareFile`.                                  |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` reāalizācija: kopīgas katalogi un toša informācija.  |
| `src/net.rs`             | `NetDriver` reālizācija, `BareSock`, `BareUnboundSock` un `BareBufPool`. |
| `src/watch.rs`           | `WatchDriver` reāalizācija, `BareDirWatch` un kataloga notikumu rindkopa. |
| `src/mount.rs`           | `MountWatchDriver` reāalizācija, `BareMountWatch` un karstās izslēgšanas notikumu rindkopa. |
| `src/shm.rs`             | `ShmDriver` reālizācija un `BareShmRegion`.                            |
| `src/proc.rs`            | `ProcSpawnDriver` reāalizācija un iziešanas stāvokļa vaicājumi.       |
| `src/tty.rs`             | `TtyDriver` reāalizācija, `BareRawGuard` un konsoles notikumu rindkopa. |
| `src/signal.rs`          | `SignalDriver` reāalizācija, `BareSignal` un pārtraukuma bitu kartes piegāde. |
| `tests/bare_sim.rs`      | Deterministiska simulācija: pabeigšanas ievietošana, starpkodolu pārtraukumi, laika beigu un atcelšana. |
| `tests/bare_ext_sim.rs`  | Jomu taustu simulācija: tomšu apskaitīšana, montāža, kopīgie lapas, uzdevumi, konsole un signāli. |

## Lietošana un saskarnes

Dēļa līmeņa kods vispirms reālizē tausti, tad nodod vadītāju cirkļa šķībam:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Dēļa līmeņa tausta pamatne: katra metode lasa vai vada atbilstošo aparatūru.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Izlasīt dēļa līmeņa taimeru
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Pārbaudīt modinājuma paaudzes kodu vēlreiz, tad wfi vai hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Aktivizēt starpkodolu pārtraukumu
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Pārvietot gaidīto bloku pabeigšanu uz out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Pārvietot gaidīto tīkla pabeigšanu uz out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Cirkļa šķībs vispirms izgrūž starptuklājo deskriptorus, ar tiem programmē ierīci, tad gaida pabeigšanu vai starpkodolu modinājumu.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Izlietoj item_li[..n], lai programmētu bloku iekārtu.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` akceptē `Arc<dyn BarePlatHook>`; dēļa līmeņa kods var turēt tā paša tausta roku, lai ievietotu pārtraukumus, kamēr cirkļa šķībs turpina turēt `Rc<BareDriver>`.

### Vadītāji

- `new` / `new_on`: veido vadītāju un modinājuma roku saskaņā ar `DriverCfg`; loģiskais processors pēc noklusējuma ir nulle.
- `with_shared_hook`: veido vadītāju, izmantojot kopīgo taustu, lai dēļa līmeņa pusē varētu turēt pārtraukuma ieeju.
- `now_ns`: lasa dēļa līmeņa monotoņu pulksteni, vienlaikus apmierinot `Clock`.
- `flush_submit`: pārvieto starptuklājo deskriptorus pieejamajā iesniegšanas rindkopā; ja `submit_all` ir nē, katru reizi tiek pārvietots ne vairāk kā 32.
- `drain_blk_submit_li` / `drain_net_submit_li`: pēc ierīces kategorijas ņem deskriptorus, atgriež ierakstīto skaitu.
- `submit_wait`: vispirms nosūta darbību, pēc tam iztukšo abus pabeigšanas lokus; ja pabeigumu nav, pēc laika pārtraukuma pāriet uz `wfi`, bet, ja to modina starpkodu pārtraukums, atgriež nulli.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: ceļā esošo slotu, novecojušo pabeigšanu, pēc atcelšanas ar pabeigšanu atbrīvoto bāreņu, pagaidu deskriptoru un paņemšanai gaidošo deskriptoru skaits.
- `local_wake`: atgriež `BareWake`, kas norāda uz šo cirkli.
- `BareQueue` atšķir blokierīču un tīkla iesniegšanas rindas; `slot_leak_cnt` ziņo par slotiem, kas draivera iznīcināšanas laikā vēl nav atgriezti, lai plāksnes līmeņa testi varētu pārbaudīt noplūdes.

### Platforma un topoloģija

- `BarePlatform<H>` reāalizē `Platform`: `probe_topo` atgriež vienkodolu `BareTopo`; `new_driver` veido taustu ar `H::default()`; dēļiem, kam vajag izpildes laikā parametru, tieši izmanto `BareDriver::new_on`.
- `BareTopo::new` (un `Default`) konstruē vienkodola viendabīgu veiktspējas topoloģiju, `with_cpu_li` pieņem plāksnes piegādāto procesoru tabulu; `pin_current` reģistrē pašreizējo kodolu, `pin_verify` pārbauda ierakstu.
- `BareWake` implementē `RemoteWake`: `wake` palielina modināšanas kodu un izraisa starpkodu pārtraukumu; `wake_from_core` gadījumā, ja avota kods ir īpašnieka kods, tikai iestata apstrādes gaidīšanas karogu, neizraisot pārtraukumu.

### Failu sistēma

Ieslēdzot `fs`, reāalizē `FsDriver`; rokas tips ir `BareFile`, `Cap::direct_io` ir patiesi.

- Atvēršana, lasīšana, rakstīšana, sinhronizācija, garuma korekcija, iepriekšrezervēšana, piekļuves ieteikums un aizvēšana visa iet caur bloku iesniegšanas rindkopu; buferi un ceļus pabeigšanai pieder uzdevums.
- `file_stat` un `fs_stat` no slots rezultātu bufera kopē ierīces atpakaļrakstīto `FileStat`; rezultātu buferis ir fiksēts 128 baiti.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` un `fs_sync_dir` atpakaļpilda tikai stāvokli.
- `fs_read_dir` atgriež `Unsupported`: kataloga ierakstiem ir mainīga garuma failu nosaukumi, fiksēta garuma deskriptora ABI to nevar izteikt – dēlim ir nepieciešams pats ierakstu formāts.

### Tīkls

Ieslēdzot `net`, reāalizē `NetDriver`.

- `sock_open` piešķir savienojuma numuru un iesniedz kontroles deskriptoru tīkla iesniegšanas rindkopā; opciju biti skatīt `op` modulī; `sock_adopt` pārvērš nesasaistošu roku par cirkļa īpašu `BareSock`.
- `buf_pool_new` atgriež `BareBufPool`, reģistrējot bloku skaitu un baitus uz bloku; ja bloku skaits vai baiti uz bloku ir nulle, noraida. `ManagedBuf` ir `Vec<u8>`.
- `sock_close` iet caur tīkla pabeigšanas riņķi; pabeigti roku tiek atgriezta.

### Novērošana

Ieslēdzot `watch`, reāalizē `WatchDriver`.

- `dir_watch_open` saglabā ceļu un filtrēšanas biti, noraida tukšu filtru; dēlis, kad cirkļa šķībs saņem kataloga izmaiņas, sauc `inject_dir_event`; vadītājs lāsta notikumu un modina atbilstošo uzdevumu.
- Novērošanas rokas iznīcināšanas laikā tiek notīrts pats notikums un gaidītājs; pat ja nav explicīti izsaukts `dir_watch_close`, nekādas paliekas nav.
- `dir_watch_next` vienas reizes paņem visu šīs uzraudzības notikumus; to pašu uzraudzību var vienlaikus gaidīt vairāki uzdevumi, katrs gaidītājs tiek neatkarīgi reģistrēts, un atcelšana noņem tikai sevi, neatstājot atlikušus notikumus.
- `dir_watch_close` ir idempotents; aizvēšanas laikā notikumi tiek izmesti, tālākie gaidījumi atgriež `Closed`.
- `proc_wait_exit` un `raw_fd_wait` izmanto tīkla pabeigšanas lokus, attiecīgi dekodējot iziešanas stāvokli un gatavības karogu; oriģinālā descriptora klausīšanās rokturis ir `BareRawHandle`. Kad apakšprocess iziet, plate tīkla lokā ievieto `PROC_WAIT` pabeigumu, un sinhronas apsekošanas atzare nav.

### Jomu tausti

Domēna āķi tiek glabāti draiverī kā `&'static dyn`, un tos uzstāda ar `set_*_hook`. Neuzstādīts āķis liek attiecīgajam izsaukumam atgriezt `Unsupported`, un `IoDriver::cap()` notīra attiecīgo bitu; `CAP` konstante joprojām atspoguļo kompilēšanas laika funkcijas. `BareNullHook` ir pilnībā tukša platformas āķa implementācija testiem un plāksnes palaišanai, kur aparatūra vēl nav pieslēgta.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` un `volume_info` atbalsta `FsBulkDirDriver`; `mount_list` montāžas novērošanai sniedz sākotnēju nokrāsu. Kataloga ieraksti tiek tieši ražoti dēļa līmeņa lasāmo tomšu slāņa, neiet caur bloku deskriptoriem.
- `MountWatchDriver` (`watch`): `mount_watch_open` pirmreizējā atvēršanā ar kāpiņu izveido sākumpunkta kadru; plāksne ar `inject_mount_event` ziņo par karsto pieslēgšanu/atlaišanu, dzinējs atjaunina kadru un modina visus gaidošos uzdevumus, viena uzraudzība atbalsta vairākus konkurentos gaidītājus. Kad vienas uzraudzības aizkavējums pārsniedz 8 ierakstus, tas tiek samīts par vienu `Overflow`, un izsaucesītei ir jāatkārtoti izlasa `mount_list`. Rokturā ir īpašnieka identifikators; pārietot to citam dzinējam, tiek atgriezts `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` no rezervētu fizisko lappušu pūla atgriež tiešās kartēšanas bāzes adresi un fizisko rokturi; draiveris pārbauda izlīdzinājumu un garumu, un `BareShmRegion` iznīcināšanas laikā caur `shm_free` atgriež kvotu. Noklusējuma izlīdzinājums ir 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` atbalsta līdz 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` caur `shm_adopt` pārņem jau nodoto apgabalu, pēc noklusējuma atgriežot `Unsupported`.
- `BareProcHook` (`proc`): `spawn` atgriež pid un standarta plūsmu cauruļvadu rokturi, bet `signal` nosūta `ProcSignal`; kad apakšprocess iziet, plate tīkla lokā ievieto `PROC_WAIT` pabeigumu, ko `proc_wait_exit` dekodē kā `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` atgriež `TtyInfo`, `set_raw` atgriež sākotnējo stāvokli pirms pārslēgšanas; `BareRawGuard` destrukcijā precīzi atjauno šo stāvokli, to var droši iekļaut. Plāksne ar `inject_tty_event` ziņo par pogu nospiešanu, aborta nospiešanu vai loga izmēra izmaiņām, `tty_next_event` modina visus gaidošos uzdevumus, viena konsole atbalsta vairākus konkurentos gaidītājus; vienas notikuma robeža ir `BARE_TTY_EVENT_MAX`, notikumu tipi ir `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): pārtraukumu apstrādātājs tikai iestata atomāro bitu karti, bet `take_pending` to iztukšo cikla kodā; draiveris katru signālu piesaista klausītājam, kas to ir pieprasījis, un modina uzdevumu, bet atkārtotus signālus apvieno. `inject_signal` ļauj cikla pavedienam signālu nosūtīt tieši. Klausīšanās rokturis arī pārbauda īpašnieku; ārējais rokturis atgriež `InvalidInput`.

## Deskriptora ABI

`BareSubmitItem` ir `#[repr(C)]` 12 lauku deskriptors (ar `_pad` skaidru aizpildīšanas lauku); `slot_key` nulle nozīmē tikai kontrole, bez pabeigšanas saņemšanas. `op` modulī tiek doti stabilie darbības kodi:

- Failu darbības no 1 līdz 16; tīkla darbības 32 un 33; novērošanas darbības 48 un 49.
- `flag` nēsā atvēršanas opcijas, sinhronizācijas līmenis, piekļuves ieteikums vai gatavības virziens; `handle` ir faila, savienojuma, novērošanas vai procesa roka; `off` kopā ar `arg0`, `arg1` nēsā nobīdes un papildu skalāri; `addr` kopā ar `len` raksturo ievadi; `out_addr` kopā ar `out_len` raksturo fiksēta garuma izvadi.

`BareDoneItem` ir `#[repr(C)]` 16 baitu ieraksts: `slot_key` norāda uz slots; `res` ir baitu skaits, roka vai negatīvs stāvoklis; `flag` ir gatavības vai iziešanas karognīši. Negatīvie stāvokļi tiek kartēti uz `IoError`; sākotnējie kodi tiek saglabāti.

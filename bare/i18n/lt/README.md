# hio_bare

„hio" bare metal ir unikernelio galinė dalis. Ji vienu plokštės kodo pateiktu `BarePlatHook` pakeičia operacinės sistemos kvietimus: monotonišką laikrodį, `wfi` ilgojo miego ir tarpbranduolinius pranešimus bei du bloko įrenginių ir tinklo adaptatorių užbaigimo žiedus. Tokios sritys kaip skaitmenų išvardijimas, prisijungimų stebėjimas, bendra atmintis, užduočių izoliacija, konsolė ir signalai prijungiami per kišamus srityse kabliukus, nereikia visų įrenginių sutalpinti į tą pačią sąsają.

Driveris priklauso tik nuo `core` ir `alloc`, tiesiogiai kompiliuojamas su `target_os = "none"`. Pateikimą vis tiek valdo ciklo gaitukas: veikimo metu iš pateikimo eilutės imami deskriptoriai ir programuojamas įrenginys; įrenginiui baigus, į hook'o baigčių žiedą grąžinamas `BareDoneItem`; hook'as atlieka tik neallokuojančias, neblokuojančių raktų pertraukimo pusės operacijas. Srities hook'ai sinkroniai vykdomi valdytojo branduolyje, gali trumpam laikui laisinti plokštės lygio raktą, bet negali blokuoti ar miegoti.

## Pagrindinės savybės

- Du pateikimo žiedai ir du baigčių žiedai: blokinio įrenginio ir tinklo užklausos eilutės formuojamos atskirai; plokštės lygio kodas deskriptorių ima pagal eilutę, pertraukimo pusė baigtį grąžina pagal lizdo raktą.
- Lizdų lentelė auginama pagal poreikį: paleidus driverį lizdų neatskiriama, talpa didinama puslapiais su pirmuoju rašymu iki `sq_cap` ribos, lizdo adresas visą deskriptoriaus gyvavimo laikotarpį lieka stabilus.
- Generacijos kodas neleidžia pakartotinai naudoti: lizdą išlaisvinant generacijos kodas didinamas; vėluojanti baigtis po uždavinio atšaukimo, nes generacijos kodas nesutampa, skaitoma pasenusia baigtimi ir nepataiko į pakartotinai naudojamą lizdą.
- Žadinimas be praradimų: žadinimo numeris ir užbaigimų skaitiklis įrašomi į vieną `AtomicU64`, o pranešimas perimamas vienu CAS veiksmu ir padidinamas generacija; prieš miegą tame pačiame kritiniame regione atliekamas patikrinimas, o ilgai laukiant naudojamas `wfi` su tarpbranduoliniais pranešimais.
- Ortonalios savybės: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` – kiekviena nepriklausoma; pagal numatymą visos išjungtos, galima laisvai derinti ir kompiliuoti į `aarch64-unknown-none` bei `x86_64-unknown-none`.
- Įjungiami srities kabliai: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` prikabinami per `BareDriver::set_*_hook`; kai kablio nėra, atitinkama galimybė grąžina `Unsupported`, o `cap()` taip pat atitinkamai išjungia tą galimybę.
- Rankenėlės valdymo validacija: montavimo stebėjimo ir signalo stebėjimo rankenėlės neša valdytojo identifikatorių; jas perduodant kitam driveriui grąžinamas `InvalidInput`, todėl netyčiamai nepataikoma į nesusijusius lizdus.
- Be standartinės bibliotekos priklausomybės: vidinės driverio klaidos rankraštu įgyvendina `Display` ir konvertuojamos į `hio_trait::IoError`, išsaugant įrenginio pirminį būsenos kodą; srities hook'ai tiesiogiai grąžina `IoResult`, vieša sąsaja neatskleidžia vidinių klaidų enum'ų.

## Funkcijų vartai

| Savybės pavadinimas   | Įjungia kartu     | Pridedamos galimybės                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Pagal nutylėjimą tuščia   | Nėra           | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`, `BareFile`, `FsBulkDirDriver` ir `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm`    | Nėra           | `ShmDriver`, `BareShmRegion`, `BareShmHook` ir lygiavimo konstantos                    |
| `proc`   | Nėra           | `ProcSpawnDriver`, `BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`, `BareRawGuard`, `BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`, `BareSignal`, `BareSignalHook`                            |

`hio_slab` įtraukiamas tik į tuos pjūvius, kuriems reikia perdirbamos slotų lentelės; `shm` ir `proc` visiškai palaikomi srities kabliukų ir neįtraukia šios priklausomybės.

## Failų išdėstymas

| Failas                     | Turinys                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Modulio eksportas ir vieša sąsaja.                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` ir portabilus `BareNullHook`.           |
| `src/driver/`            | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, deskriptorių eilės ir pagal poreikį augančios slotų lentelės. |
| `src/future.rs`          | Baigčiai laukiantys ateities uždaviniai: būsena, fikso ilgio rezultatas, skaitymo ir rašymo buferiai.                 |
| `src/error.rs`           | Vidinių klaidų klasifikacija ir baigties būsenos dekodavimas.                                         |
| `src/event_queue.rs`     | Įvykių eilutė, bendra montavimui, katalogams ir konsolei.                                   |
| `src/op.rs`              | Deskriptoriaus operacijų kodai, pasirinkimo bitai ir baigčių vėliavų bitai.                                   |
| `src/fs.rs`              | `FsDriver` įgyvendinimas ir `BareFile`.                                       |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` įgyvendinimas: grupiniai katalogai ir tomo informacija.                           |
| `src/net.rs`             | `NetDriver` įgyvendinimas, `BareSock`, `BareUnboundSock` ir `BareBufPool`.    |
| `src/watch.rs`           | `WatchDriver` įgyvendinimas, `BareDirWatch` ir katalogo įvykių eilutė.                  |
| `src/mount.rs`           | `MountWatchDriver` įgyvendinimas, `BareMountWatch` ir karštojo įterpimo įvykių eilutė.         |
| `src/shm.rs`             | `ShmDriver` įgyvendinimas ir `BareShmRegion`.                                 |
| `src/proc.rs`            | `ProcSpawnDriver` įgyvendinimas ir baigimo būsenos užklausos.                               |
| `src/tty.rs`             | `TtyDriver` įgyvendinimas, `BareRawGuard` ir konsolės įvykių eilutė.                  |
| `src/signal.rs`          | `SignalDriver` įgyvendinimas, `BareSignal` ir pertraukimų bitmapo perdavimas.                   |
| `tests/bare_sim.rs`      | Deterministinis modeliavimas: baigčių injekcija, tarpbranduoliai pertraukimai, laiko limitas ir atšaukimas.                         |
| `tests/bare_ext_sim.rs`  | Srities hook'ų modeliavimas: tomo apimtis, montavimas, bendri puslapiai, uždaviniai, konsolė ir signalai.             |

## Naudojimas ir sąsaja

Plokštės lygio kodas pirmiausia įgyvendina hook'ą, tada driverį perduoda ciklo gaitukui:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Plokštės lygio hook'o karkasas: kiekvienas metodas skaito arba valdo atitinkamą hardware'ą.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Skaityti plokštės lygio laiko matuoklį
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Pakartotinai validinti pabudimo generacijos kodą, tada wfi arba hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Suaktyvinti tarpbranduolį pertraukimą
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Perkelti laukiančias blokų baigtes į out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Perkelti laukiančias tinklo baigtes į out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Ciklo gaitukas pirmiausia išplauna buferiuotus deskriptorius, juos naudoja įrenginiui programuoti, tada laukia baigties arba tarpbranduolio pabudimo.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Naudojant item_li[..n] programuojamas blokinis įrenginys.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` priima `Arc<dyn BarePlatHook>`, plokštės lygio kodas gali išlaikyti to paties hook'o rankenėlę pertraukimų injekcijai, o ciklo gaitukas toliau laiko `Rc<BareDriver>`.

### Driveris

- `new` / `new_on`: sukuria driverį ir pabudimo rankenėlę pagal `DriverCfg`, loginis procesorius pagal numatymą lygus nuliui.
- `with_shared_hook`: sukuria driverį su bendru hook'u, patogu plokštės pusėje išlaikyti pertraukimo įėjimo tašką.
- `now_ns`: perskaityti plokštės lygio monotoninį laikrodį, taip pat tenkinant `Clock`.
- `flush_submit`: perkelti buferiuotus deskriptorius į imamos pateikimo eilutės; kai `submit_all` yra `false`, viename kviete perkeliami daugiausia 32.
- `drain_blk_submit_li` / `drain_net_submit_li`: ištraukti deskriptorius pagal įrenginio kategoriją, grąžinti užrašytų įrašų skaičių.
- `submit_wait`: pirmiausia pateikiamas, tada ištuštinami abu užbaigimo žiedai; neturint užbaigimų pagal laukimo laiką pereinama į `wfi`, o pabudus tarpbranduoliniam pranešimui grąžinamas nulis.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: vykdomų slotų, pasenusių užbaigimų, po atšaukimo užbaigimo atlaisvinamų našlaičių, laikinai paruoštų deskriptorių ir laukiančių paėmimo deskriptorių skaičiai.
- `local_wake`: grąžina `BareWake`, rodantį į šį ciklą.
- `BareQueue` atskiria blokinių įrenginių ir tinklo pateikimo eiles; `slot_leak_cnt` praneša apie slotus, kurie sunaikinant tvarkyklę dar negrąžinti, kad plokštės lygmens testai galėtų patikrinti nuotėkius.

### Platforma ir topologija

- `BarePlatform<H>` įgyvendina `Platform`: `probe_topo` grąžina vieno branduolio `BareTopo`, `new_driver` sukuria hook'ą per `H::default()`; plokštėms, reikalinčioms veikimo parametrų, tiesiogiai naudojama `BareDriver::new_on`.
- `BareTopo::new` (ir `Default`) sukuria vieno branduolio homogeninę našumo topologiją, `with_cpu_li` priima plokštės turimą procesorių lentelę; `pin_current` įrašo dabartinį branduolį, `pin_verify` patikrina įrašą.
- `BareWake` realizuoja `RemoteWake`: `wake` didina žadinimo numerį ir sukelia tarpbranduolinį pranešimą; `wake_from_core`, kai šaltinio branduolys sutampa su savininko branduoliu, tik nustato apdorojimo vėlavimo ženkliuką ir nesukelia pranešimo.

### Failų sistema

Įjungus `fs` įgyvendinamas `FsDriver`, rankenėlės tipas – `BareFile`, `Cap::direct_io` yra `true`.

- Atidarymas, skaitymas, rašymas, sinchronizavimas, ilgio koregavimas, priorozavimas, prieigos patarimas ir uždarymas – visa tai eina per blokų pateikimo eilutę; buferius ir kelią uždavinys laiko iki baigties.
- `file_stat` ir `fs_stat` kopijuoja įrenginio grąžintą `FileStat` iš lizdo rezultatų buferio; rezultatų buferis fiksuotas 128 baitų.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` ir `fs_sync_dir` tik grąžina būseną.
- `fs_read_dir` grąžina `Unsupported`: katalogo įrašai turi kintamo ilgio failų pavadinimus, fikso ilgio deskriptoriaus ABI to negali išreikšti; plokštė turi savo įrašų formatą.

### Tinklas

Įjungus `net` įgyvendinamas `NetDriver`.

- `sock_open` skiria socket'o numerius ir pateikia kontrolės deskriptorius tinklo pateikimo eilutei; pasirinkimo bitai – `op` module; `sock_adopt` paverčia nepriskirtą rankenėlę ciklo valdoma `BareSock`.
- `buf_pool_new` grąžina `BareBufPool`, užrašo dalių skaičių ir baitų kiekį per dalį; atmeta, kai dalių skaičius arba baitų kiekis per dalį lygus nuliui. `ManagedBuf` yra `Vec<u8>`.
- `sock_close` eina per tinklo baigčių žiedą; baigus, rankenėlė grąžinama.

### Stebėjimas

Įjungus `watch` įgyvendinamas `WatchDriver`.

- `dir_watch_open` išsaugo kelią ir filtravimo bitus, atmeta tuščią filtrą; plokštė ciklo gaituke, gavusi katalogo pokyčius, skambina `inject_dir_event`, driveris fiksuoja įvykį ir pabudina atitinkamą uždavinį.
- Rankenėlei sunaikinus, jos įvykiai ir laukiantys pašalinami; net be eksplisito `dir_watch_close` liekanų nelieka.
- `dir_watch_next` vienu iškvietimu imsi visus šio stebėjimo įvykius; tą patį stebėjimą vienu metu gali laukti kelios užduotys, kiekvienas lūkesis registruojamas nepriklausomai, atšaukimas pašalina tik save ir nepalieka įvykių.
- `dir_watch_close` yra idempentinga; įvykiai po uždarymo metami, tolesni laukimai grąžina `Closed`.
- `proc_wait_exit` ir `raw_fd_wait` eina per tinklo užbaigimo žiedą, atitinkamai dekoduoja pasibaigimo būseną ir paruoštumo ženkliuką; pradinio deskriptoriaus stebėjimo rankena yra `BareRawHandle`. Vaiko procesui pasibaigus plokštė į tinklo žiedą įdeda `PROC_WAIT` užbaigimą, be sinchroninio užklausos šakos.

### Srities hook'ai

Srities kabliukai saugomi tvarkyklėje kaip `&'static dyn` ir prijungiami su `set_*_hook`. Neprijungti kabliukai leidžia atitinkamam iškvietimui grąžinti `Unsupported`, o `IoDriver::cap()` išvalo atitinkamą bitą; konstanta `CAP` vis dar atspindi kompiliavimo laiko savybes. `BareNullHook` yra visiškai tuščia platformos kabliuko implementacija, skirta testams ir plokštės paleidimui, kai aparatinė įranga dar neprijungta.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` ir `volume_info` palaiko `FsBulkDirDriver`; `mount_list` suteikia pirminę kopiją montavimo stebėjimui. Katalogo įrašus tiesiogiai generuoja plokštės lygio tik skaitomojo tomo sluoksnis, ne per blokų deskriptorius.
- `MountWatchDriver` (`watch`): `mount_watch_open` pirmą kartą atidarant per hook'ą sėja snapšotą; plokštė per `inject_mount_event` praneša apie karštąjį prijungimą, variklis atnaujina snapšotą ir pažadina visas laukiančias užduotis, tas pats stebėjimas palaiko kelis konkurencinius lūkesčius. Kai vieno stebėjimo atkriau perkelia 8, jis suskleipiamas į vieną `Overflow`, kviečiantysis turi perskaityti `mount_list`. Rankena neša savininko identifikatorių, perduodama kitam varikliui grąžina `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` iš rezervuotų fizinių puslapių telkinio grąžina tiesioginio atvaizdavimo bazę ir fizinę rankeną; tvarkyklė patikrina lygiavimą ir ilgį, o `BareShmRegion` sunaikinimo metu per `shm_free` grąžina kvotą. Numatytasis lygiavimas – 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` palaiko iki 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` per `shm_adopt` perima jau perduotą sritį, pagal nutylėjimą grąžina `Unsupported`.
- `BareProcHook` (`proc`): `spawn` grąžina pid ir standartinių srautų vamzdžių rankenas, `signal` perduoda `ProcSignal`; vaikui pasibaigus plokštė tinklo žiede įdeda `PROC_WAIT` užbaigimą, kurį `proc_wait_exit` dekoduoja kaip `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` grąžina `TtyInfo`, `set_raw` grąžina būseną prieš perjungimą; `BareRawGuard` destrukcijos metu tiksliai atkuria tą būseną, saugu sudėti vienas į kitą. Plokštė per `inject_tty_event` praneša apie klavišų paspaudimus, nutraukimo klavišą arba lango dydžio pokyčius, `tty_next_event` pažadina visas laukiančias užduotis, tas pats konsole palaiko kelis konkurencinius lūkesčius; vieno įvykio limitas – `BARE_TTY_EVENT_MAX`, įvykių tipai – `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): pertraukimų tvarkyklė tik nustato atominius bitus, o `take_pending` cikliniame branduolyje juos ištuština; tvarkyklė kiekvieną signalą užfiksuoja jį užsakiusiame stebėtoje ir žadina užduotį, pasikartojantys signalai sujungiami. `inject_signal` leidžia cikliniam gijui signalą perduoti tiesiogiai. Stebėjojo rankena taip pat tikrina savininką, o išorinė rankena grąžina `InvalidInput`.

## Deskriptoriaus ABI

`BareSubmitItem` yra `#[repr(C)]` 12 laukų deskriptorius (su `_pad` eksplizitiniu papildymo lauku); `slot_key` lygus nuliui reiškia tik kontrolinį, be baigties grąžinimo. `op` modulis teikia stabilius operacijų kodus:

- Failų operacijos nuo 1 iki 16, tinklo operacijos 32 ir 33, stebėjimo operacijos 48 ir 49.
- `flag` neša atidarymo parametrus, sinchronizavimo lygį, prieigos patarimą arba paruoštumo kryptį; `handle` – failo, socket'o, stebėtojo ar proceso rankenėlė; `off` ir `arg0`, `arg1` neša poslinkius ir papildomas skalės; `addr` ir `len` aprašo įvestį, `out_addr` ir `out_len` aprašo fikso ilgio išvestį.

`BareDoneItem` yra `#[repr(C)]` 16 baitų įrašas: `slot_key` rodo į lizdą, `res` – baitų skaičius, rankenėlė ar neigiama būsena, `flag` – paruoštumo ar baigimo vėliava. Neigiama būsena atitinkama `IoError`, pirminis kodas išlaikomas.

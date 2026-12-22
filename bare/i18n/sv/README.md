# hio_bare

Hios bare-metal- och unikernelbackend. Den ersätter operativsystemsanrop med en av koden på kretskortsnivå tillhandahållen `BarePlatHook`: monoton klocka, `wfi`-långsömn och inter-kärn-interrupt, samt två kompletteringsringar för blockenheter och nätverkskort. Förmågor inom områden som volymenumerering, monteringslyssning, delat minne, uppgiftsisolering, konsol och signaler ansluts via pluggbara domänhookar, utan att alla enheter behöver tvingas in i samma gränssnitt。

Driveren är endast beroende av `core` och `alloc` och kan kompileras direkt på `target_os = "none"`. Inskick kontrolleras fortfarande av looptråden: körläget plockar beskrivare från inskickskön och programmerar enheten, enheten skriver tillbaka en `BareDoneItem` till hookens slutföringsring när den är klar, och hooken utför endast avbrottsidessarbete utan allokering och utan blockerande lås. Områdeshooks exekveras synkront på ägarkärnan och kan kortfattat hålla brädsnivålåset, men får inte blockera eller somna.

## Centrala egenskaper

- Två insickringar och två slutföringsringar: begäranden för blokkenheter och nätverk köas separat, brädsnivåkoden plockar beskrivare per kö, och avbrottssidan skriver tillbaka slutföranden per slottskod.
- Slotttabell som växer vid behov: driveren reserverar inga slott vid start, kapaciteten växer sida för sida vid första skrivningen upp till gränsen `sq_cap`, och slottsaddressen är stabil under hela beskrivarens livscykel.
- Generationskod mot återanvändning: slottets generationskod ökas vid frigivning, och sena slutföranden efter uppgiftsanslutning räknas som förlegade slutföranden pga. generationsmismatch och träffar inte återanvända slott.
- Nollförlustväckning: väcknings-ID och kompletteringsräknare packas i en `AtomicU64`, så att en enda CAS tar emot meddelandet och för generationen framåt; före sömn verifieras detta i samma kritiska sektion, och långa väntor hanteras med `wfi` plus inter-kärn-interrupt。
- Ortogonal egenskaper: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` är var för sig oberoende; alla är avstängda som standard och kan kombineras godtyckligt för kompilering på `aarch64-unknown-none` och `x86_64-unknown-none`.
- Utbytbara domänhookar: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` monteras via `BareDriver::set_*_hook`; när en hook saknas returnerar den motsvarande funktionen `Unsupported`, och `cap()` inaktiverar också den funktionen.
- Egendomsverifiering av handtag: monteringstillverk- och signalhandtag bär en ägarekennare; om de överlämnas till en annan driver returneras `InvalidInput`, vilket förhindrar felaktiga åtgärder mot orelaterade slott.
- Inget beroende av standardbiblioteket: drivrutinernas interna fel implementerar `Display` för hand och konverteras till `hio_trait::IoError`, med enhetens ursprungliga statuskoder bevarade. Domänhookar returnerar direkt `IoResult`, och de publika gränssnitten exponerar inte den interna fel-enumen.

## Funktionsgrindar

| Funktionsnamn | Aktiverar även | Nya förmågor |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Standardtom | Ingen | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` och `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Ingen | `ShmDriver`, `BareShmRegion`, `BareShmHook` och justeringskonstanter |
| `proc` | Ingen | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` introduceras endast i sektioner som behöver en återvinningsbar slot-tabell; `shm` och `proc` hanteras helt av domänkrokar och drar inte in detta beroende.

## Filstruktur

| Fil                     | Innehåll                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Modulexporter och publikt gränssnitt.                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` och den portabla `BareNullHook`.           |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, deskriptörsköer och slot-tabeller som växer vid behov. |
| `src/future.rs`          | Uppgiften som väntar på slutförande: tillstånd, fast längd resultat, läsbuffer och skrivbuffer.                 |
| `src/error.rs`           | Intern felklassificering och avkodning av slutförandestatus.                                         |
| `src/event_queue.rs`     | Händelsekö som delas av montering, katalog och konsol.                                   |
| `src/op.rs`              | Beskrivarens operationskoder, flaggbitar och slutförande-flaggbitar.                                   |
| `src/fs.rs`              | Implementationen av `FsDriver` och `BareFile`.                                       |
| `src/fs_bulk.rs`         | Implementationen av `FsBulkDirDriver`: bulk-kataloger och volyminformation.                           |
| `src/net.rs`             | Implementationen av `NetDriver`, `BareSock`, `BareUnboundSock` och `BareBufPool`.    |
| `src/watch.rs`           | Implementationen av `WatchDriver`, `BareDirWatch` och katalog-händelsekö.                  |
| `src/mount.rs`           | Implementationen av `MountWatchDriver`, `BareMountWatch` och hot-swapp-händelsekö.         |
| `src/shm.rs`             | Implementationen av `ShmDriver` och `BareShmRegion`.                                 |
| `src/proc.rs`            | Implementationen av `ProcSpawnDriver` och utgångsstatusfrågeställning.                               |
| `src/tty.rs`             | Implementationen av `TtyDriver`, `BareRawGuard` och konsol-händelsekö.                  |
| `src/signal.rs`          | Implementationen av `SignalDriver`, `BareSignal` och avbrottsbitmappning.                   |
| `tests/bare_sim.rs`      | Deterministisk simulering: slutförandeinjektion, interkärn-avbrott, tidsgränser och avbrott.                         |
| `tests/bare_ext_sim.rs`  | Simulering av områdeshooks: volymuppräkning, montering, delade sidor, uppgifter, konsol och signaler.             |

## Användning och gränssnitt

Brädsnivåkoden implementerar först hooken och lämnar sedan över driveren till looptråden:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Brädsnivå-hook-skelett: varje metod läser eller styr motsvarande hårdvara.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Läs brädsnivåtimmern
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Verifiera vakningskoden igen, sedan wfi eller hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Utlösa interkärn-avbrott
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Flytta väntande blockslutföranden till out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Flytta väntande nätverksslutföranden till out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Looptråden flushar först inlagda beskrivare, programmerar enheten med dem, väntar sedan på slutförande eller interkärnvakning.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programmera blokkenheten med item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` accepterar `Arc<dyn BarePlatHook>`; brädsnivåkoden kan behålla ett handtag till samma hook för avbrottsinjektion medan looptråden fortsätter att hålla `Rc<BareDriver>`.

### Driver

- `new` / `new_on`: skapar driver och vakningshandtag enligt `DriverCfg`; logiska processorer är noll som standard.
- `with_shared_hook`: skapar driver med en delad hook, vilket underlättar att brädsnivåsiden behåller avbrottsingång.
- `now_ns`: läser brädsnivåns monotona klocka och uppfyller samtidigt `Clock`.
- `flush_submit`: flyttar inlagda beskrivare till det inskickskön som kan plockas; när `submit_all` är falskt flyttas maximalt 32 per gång.
- `drain_blk_submit_li` / `drain_net_submit_li`: plockar ut beskrivare per enhetskategori och returnerar antalet skrivna.
- `submit_wait`: skickar först in operationen och tömmer sedan de två kompletteringsringarna; vid avsaknad av komplettering går den in i `wfi` efter timeout, och vid väckning av inter-kärn-interrupt returneras noll。
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: räknare för slotar i flykt, inaktuella slutföranden, föräldralösa poster som frigörs av slutförandet efter avbokning, tillfälliga deskriptorer och deskriptorer som väntar på att hämtas.
- `local_wake`: returnerar `BareWake` som pekar på denna loop.
- `BareQueue` skiljer mellan submit-köer för blockenheter och nätverk; `slot_leak_cnt` rapporterar slotar som fortfarande inte har återlämnats när drivrutinen destrueras, för att brädtest ska kunna verifiera läckor.

### Plattform och topologi

- `BarePlatform<H>` implementerar `Platform`: `probe_topo` returnerar en enkelkärnig `BareTopo`, `new_driver` skapar hook via `H::default()`; bräden som behöver körstidsparametrar använder `BareDriver::new_on` direkt.
- `BareTopo::new` (och `Default`) konstruerar en enkelkärnig homogen prestandatopologi, `with_cpu_li` tar emot brädans medföljande processortabell; `pin_current` registrerar aktuell kärna, `pin_verify` verifierar registreringen.
- `BareWake` implementerar `RemoteWake`: `wake` inkrementerar väcknings-ID:t och utlöser ett inter-kärn-interrupt; `wake_from_core` sätter endast en flagga för väntande åtgärd när källkärnan är samma som ägarkärnan, utan att utlösa ett interrupt。

### Filsystem

När `fs` är aktiverat implementeras `FsDriver`, handagstypen är `BareFile` och `Cap::direct_io` är sann.

- Öppna, läs, skriv, synkronisera, justera längd, förreservation, åtkomstföreslago och stänga går alla via blockinsickskön; buffrar och sökvägar hålls av uppgiften fram till slutförande.
- `file_stat` och `fs_stat` kopierar enheten återgivet `FileStat` ur slottets resultatbuffert; resultatbufferten är fix 128 byte.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` och `fs_sync_dir` skriver tillbaka endast status.
- `fs_read_dir` returnerar `Unsupported`: katalogposter innehåller variabela filnamn som den fasta-längds beskrivare-ABI:n inte kan uttrycka; bräden behöver ett eget postformat.

### Nätverk

När `net` är aktiverat implementeras `NetDriver`.

- `sock_open` tilldelar ett sockethandtagsnummer och skickar en styrbeskrivare till nätverksinsickskön; flaggbitar, se modul `op`; `sock_adopt` konverterar ett obundet handtag till en loop-ägd `BareSock`.
- `buf_pool_new` returnerar en `BareBufPool`, registrerar antal block och byte per block; nej när antal block eller byte per block är noll. `ManagedBuf` är `Vec<u8>`.
- `sock_close` går via nätverksslutföringsringen; handtaget returneras efter slutförande.

### Bevakning

När `watch` är aktiverat implementeras `WatchDriver`.

- `dir_watch_open` sparar sökväg och filtreringsbitar, nejar tomt filter; bräden kallar `inject_dir_event` på looptråden efter katalogändringar, driveren låser in händelsen och väcker motsvarande uppgift.
- När ett bevakningshandtag destrueras raderas dess egna händelser och väntare; inget kvarstår även utan explicit `dir_watch_close`.
- `dir_watch_next` hämtar alla händelser för den aktuella övervakningen i ett enda anrop; samma övervakning kan väntas på av flera uppgifter samtidigt, varje väntanregistrering är oberoende, avbrott tar bort endast sig själv och lämnar inga kvarvarande händelser.
- `dir_watch_close` är idempotent; händelser efter stängning kastas, senare väntan returnerar `Closed`.
- `proc_wait_exit` och `raw_fd_wait` går via nätverkets kompletteringsring och avkodar respektive exitstatus och beredskapsflagga; handtaget för att lyssna på råa deskriptorer är `BareRawHandle`. När en underprocess avslutas skickar kretskortet en `PROC_WAIT`-komplettering till nätverksringen, utan någon synkron frågegren。

### Områdeshooks

Domänkrokar lagras alla i drivrutinen som `&'static dyn` och monteras med `set_*_hook`. En krok som inte är monterad gör att motsvarande anrop returnerar `Unsupported`, och `IoDriver::cap()` rensar motsvarande bit; konstanten `CAP` återspeglar fortfarande kompileringstidsfunktionerna. `BareNullHook` är en helt tom implementering av plattformskroken, avsedd för tester och brädstart som ännu inte är kopplad till hårdvara.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` och `volume_info` stöder `FsBulkDirDriver`; `mount_list` ger en initial snapshot för monteringstillverk. Katalogposter produceras direkt av brädsnivåns skrivskyddade volymskikt, utan att gå via blockbeskrivare.
- `MountWatchDriver` (`watch`): `mount_watch_open` initialiserar en ögonblicksbild via en hook vid första öppningen; boarden rapporterar varmhämtning via `inject_mount_event`, drivrutinen uppdaterar ögonblicksbilden och väcker alla väntande uppgifter, samma övervakning stödjer flera parallella väntar. När en enskild övervakning har mer än 8 händelser i kö sammanfälls de till en enda `Overflow`, anroparen bör läsa om `mount_list`. Handtaget bär en ägareidentifierare; överlämning till en annan drivrutin ger `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` returnerar en direktmappad basadress och ett fysiskt handtag från poolen med reserverade fysiska sidor; drivrutinen verifierar justering och längd, och `BareShmRegion` återlämnar sin kvot via `shm_free` när den destrueras. Standardjusteringen är 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` stöder upp till 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` tar över en redan överförd region via `shm_adopt` och returnerar `Unsupported` som standard.
- `BareProcHook`（`proc`）: `spawn` returnerar ett pid och handtag till standardströmskanaler, `signal` skickar en `ProcSignal`; när en underprocess avslutas skickar kretskortet en `PROC_WAIT`-komplettering till nätverksringen, som avkodas av `proc_wait_exit` till en `ProcExitStatus`。
- `BareConsoleHook` (`tty`): `info` returnerar `TtyInfo`, `set_raw` returnerar det ursprungliga raw-läget före växlingen; `BareRawGuard` återställer exakt det tillståndet vid destruktion och kan säkert nästas. Boarden rapporterar tangenttryck, avbrotttangenten eller fönsterstorleksändring via `inject_tty_event`, `tty_next_event` väcker alla väntande uppgifter, samma konsol stödjer flera parallella väntar; taket för enskilda händelser är `BARE_TTY_EVENT_MAX`, händelsetyperna är `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook`（`signal`）: avbrottsbehandlaren sätter endast bitar i en atomär bitmap, och `take_pending` tömmer den på den kärna som kör loop; drivrutinen låser varje signal till det lyssningshandtag som begärt den och väcker uppgiften, medan upprepade signaler slås samman. `inject_signal` används av loopen-tråden för att skicka signaler direkt. Lyssningshandtag verifieras också mot ägaren; externa handtag returnerar `InvalidInput`。

## Beskrivare-ABI

`BareSubmitItem` är en `#[repr(C)]` 12-fältsbeskrivare (inkl. explicit fyllnadsfält `_pad`); `slot_key` noll betyder styrning endast utan slutförandeinsamling. Modul `op` ger stabila operationskoder:

- Filoperationer 1–16, nätverksoperationer 32 och 33, bevakningsoperationer 48 och 49.
- `flag` bär öppningsalternativ, synkroniseringsnivå, åtkomstföreslago eller redo-riktning; `handle` är fil-, socket-, bevaknings- eller processhandtag; `off` med `arg0`, `arg1` bär offset och tilläggsskalärer; `addr` och `len` beskriver inmatning, `out_addr` och `out_len` beskriver fasta utmatning.

`BareDoneItem` är en `#[repr(C)]` 16-bytespost: `slot_key` pekar tillbaka till slottet, `res` är byteantal, handtag eller negativ status, `flag` är redo- eller utgångsflagga. Negativa status karteras till `IoError`, ursprungskod bevaras.

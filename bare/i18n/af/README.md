# hio_bare

Die bare-metal- en unikernel-agterkant van hio. Dit vervang bedryfstelseloproepe met 'n `BarePlatHook` wat deur bordvlakkode verskaf word: 'n monotone klok, `wfi`-langslaap en interkernonderbrekings, asook twee voltooiingsringe vir blokktoestelle en netwerkkaarte. Domeinkapasiteite soos volume-opsomming, monteringsluisteraars, gedeelde geheue, taakisolering, konsole en seine word deur insteekbare domeinhoeks aangesluit, sonder om al die toestelle in dieselfde koppelvlak te druk.

Die togter berus slegs op `core` en `alloc` en kan direk op `target_os = "none"` gekompileer word. Insending bly in die hande van die lusdraad: die loopneem haal deskriptors uit die insendingskoeer en programmeer die toestel; na voltooiing vul die toestel `BareDoneItem` terug in die hake se voltooiingsring; die hake doen slegs onderbrekingskant-operasies sonder geheue-toewysing en sonder blokkerende sleutels. Domeinhakes word sinchronies op die eienaarskern uitgevoer, kan kortliks 'n boordsleutel hou, maar mag nie blokkeer of slaap nie.

## Kernkenmerke

- Twee insendingsringe en twee voltooiingsringe: blokkie- en netwerkversoeke word in aparte koeërs ingery; boordvlak-kode haal deskriptors per koeer, en die onderbrekingskant vul voltooiings per slotsleutel terug.
- Slot-tabel wat op aanvraag groei: by togter-opstart word geen slotte vooraf gereserveer nie; kapasiteit groei per blad tot by die `sq_cap`-plafond by die eerste skryf, en slots-adresse bly stabiel oor die hele deskriptor-lewensiklus.
- Kode-hergebruikverhulling: by slot-vrystelling word die kode verhoog; vertraagde voltooiings na taak-kansellering word as verouderde voltooiings getel omdat die kode nie ooreenkom nie, en tref nie 'n hergebruikte slot nie.
- Wek sonder verlies: die wekkingskode en voltooistelling word in 'n `AtomicU64` geplaas, waarna 'n enkele CAS die kennisgewing oorneem en die generasie vorder; voor slaap word binne dieselfde kritieke gebied gevalideer, en vir lang wagtings word `wfi` saam met interkernonderbrekings gebruik.
- Ortogonale kenmerke: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` is elk onafhanklik; standaard almal uit, en kan willekeurig gekombineer word om op `aarch64-unknown-none` en `x86_64-unknown-none` te kompileer.
- Inpropbare domeinhake: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` word deur `BareDriver::set_*_hook` gemonteer; wanneer 'n haak ontbreek, gee die ooreenstemmende vermoë `Unsupported` terug, en `cap()` sal daardie vermoë ook daarmee saam sluit.
- Handvatsel-eienaarskapsverifikasie: montage-waarneming en signaal-waarneming handvatsels dra 'n eienaarsidentifikasie; wanneer vir 'n ander togter gebruik word, word `InvalidInput` teruggegee, wat onbedoelde operasie op ongerelateerde slots voorkom.
- Geen standaardbibliotek-afhanklikheid nie: stuurprogram-intern foutimplementasies skryf handmatig `Display` en omskakel na `hio_trait::IoError`, bewaar toestelle se ruwe statuskode; domeingehookte retour direk `IoResult`, en die openbare koppelvlak bloot nie binnese foutenumerasies nie.

## Kenmerkhekking

| Kenmerknaam | Saam geaktiveer | Bygevoegde vermoë |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Standaard leeg | Geen | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` en `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Geen | `ShmDriver`, `BareShmRegion`, `BareShmHook` en belyningskonstantes |
| `proc` | Geen | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` word slegs in snitte ingevoer wat 'n herwinbare slottafel nodig het; `shm` en `proc` word heeltemal deur domein-hake gedra en trek nie hierdie afhanklikheid in nie.

## Lel-uitleg

| Lel                     | Inhoud                                                               |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Module-eksporte en openbare koppelvlak.                              |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` en die oordraagbare `BareNullHook`.   |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, beskrywerrye en 'n slottafel wat op aanvraag groei. |
| `src/future.rs`          | Operasie-take wat voltooiing wag: toestand, vas-lengte resultaat, leesbuffer en skryfbuffer. |
| `src/error.rs`           | Interne foutklassifikasie en voltooiingsstatus-ontsleutel.           |
| `src/event_queue.rs`     | Gedeelde gebeurteniskoeer vir montage, gids en konsol.               |
| `src/op.rs`              | Deskriptor-operasiekodes, opsiebite en voltooiingsvlagbites.         |
| `src/fs.rs`              | `FsDriver`-implementasie en `BareFile`.                               |
| `src/fs_bulk.rs`         | `FsBulkDirDriver`-implementasie: bulk-gids en volume-inligting.       |
| `src/net.rs`             | `NetDriver`-implementasie, `BareSock`, `BareUnboundSock` en `BareBufPool`. |
| `src/watch.rs`           | `WatchDriver`-implementasie, `BareDirWatch` en gids-gebeurteniskoeer. |
| `src/mount.rs`           | `MountWatchDriver`-implementasie, `BareMountWatch` en warm-stek-gebeurteniskoeer. |
| `src/shm.rs`             | `ShmDriver`-implementasie en `BareShmRegion`.                         |
| `src/proc.rs`            | `ProcSpawnDriver`-implementasie en uitstaptogstatus-navraag.          |
| `src/tty.rs`             | `TtyDriver`-implementasie, `BareRawGuard` en konsol-gebeurteniskoeer. |
| `src/signal.rs`          | `SignalDriver`-implementasie, `BareSignal` en onderbrekingsbitkaart-lewering. |
| `tests/bare_sim.rs`      | Deterministiese simulasie: voltooiing-injeksie, inter-kern onderbrekings, tydsverloop en kansellering. |
| `tests/bare_ext_sim.rs`  | Domein-hakesimulasie: volume-opsomming, montage, gedeelde bladsies, take, konsol en signaale. |

## Gebruik en koppelvlak

Boordvlak-kode implementeer eers die hake en gee dan die togter aan die lusdraad:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Boordvlak-hake-skelet: elke metode lees of bestuur die ooreenstemmende hardeware.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Lees die boordvlak-tydhouer
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Herbevestig die wekkode, dan wfi of hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Tref inter-kern onderbreking
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Verhuis die wagende blok-voltooiings na out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Verhuis die wagende netwerk-voltooiings na out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Die lusdraad verwerk eers die opgestapelde deskriptors, programmeer die toestel daarmee, en wag dan vir voltooiing of inter-kern wekking.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programmeer die blokkietoestel met item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` aanvaar `Arc<dyn BarePlatHook>`; boordvlak-kode kan 'n handvatsel na dieselfde hake vir onderbreking-injeksie hou, terwyl die lusdraad `Rc<BareDriver>` behou.

### Togter

- `new` / `new_on`: skep togter en wek-handvatsel volgens `DriverCfg`; logiese prosesors is standaard nul.
- `with_shared_hook`: skep togter met 'n gedeelde hake, wat dit vir die boordvlak-kant maklik maak om die onderbrekingsingang te behou.
- `now_ns`: lees die boordvlak se monotoon horlosie en voldoen gelyktyds aan `Clock`.
- `flush_submit`: verhuis opgestapelde deskriptors na die insendingskoeer; as `submit_all` vals is, word hoogstens 32 per keer verhuis.
- `drain_blk_submit_li` / `drain_net_submit_li`: trek deskriptors per toestellekategorie en gee die aantal geskrywe terug.
- `submit_wait`: dien eers in en maak dan die twee voltooiingsringe leeg; as daar geen voltooiing is nie, gaan dit volgens die tydperk na `wfi` oor, en as dit deur 'n interkernonderbreking gewek word, gee dit nul terug.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: tellings van in-vlug slots, verouderde voltooiings, weesitems wat ná kansellasie deur voltooiing vrygelaat word, gestoorde beskrywers en beskrywers wat nog opgeneem moet word.
- `local_wake`: gee die `BareWake` terug wat na hierdie lus wys.
- `BareQueue` onderskei bloktoestel- en netwerkindieningsrye; `slot_leak_cnt` rapporteer slots wat tydens die drywer se vernietiging steeds nie terugbesorg is nie, vir bordvlaktoetse om lekkasies na te gaan.

### Platform en topologie

- `BarePlatform<H>` implementeer `Platform`: `probe_topo` gee 'n enkelkern `BareTopo` terug, `new_driver` gebruik `H::default()` om die hake te konstrueer; boorde wat loopneemt-parameters benodig gebruik direk `BareDriver::new_on`.
- `BareTopo::new` (en `Default`) bou 'n enkelkern-homogene werkverrigtingtopologie; `with_cpu_li` aanvaar die bord se eie verwerkerstabel; `pin_current` teken die huidige kern aan, `pin_verify` verifieer die aantekening.
- `BareWake` implementeer `RemoteWake`: `wake` verhoog die wekkingskode en aktiveer 'n interkernonderbreking; wanneer die bronkern reeds die eienaarkern is, stel `wake_from_core` slegs die te-verwerk-vlag sonder om 'n onderbreking te aktiveer.

### Foutelstelsel

Wanneer `fs` geaktiveer is, word `FsDriver` geïmplementeer; handvatseltipe is `BareFile`, en `Cap::direct_io` is waar.

- Oop, lees, skryf, sinkroniseer, lengte-aanpas, voor-toewys, toegangsvoorstel en sluit gaan almal deur die blok-insendingskoeer; buffers en pade word tot voltooiing deur die taak gehou.
- `file_stat` en `fs_stat` kopieer die `FileStat` wat die toestel terugskryf, uit die slot-resultaatbuffer; die resultaatbuffer is vas 128 bates.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` en `fs_sync_dir` vul slegs status terug.
- `fs_read_dir` gee `Unsupported` terug: gidsrekords het verslengte lêername; die vas-lengte deskriptor-ABI kan dit nie uitdruk nie; die boord benodig sy eie rekordformaat.

### Netwerk

Wanneer `net` geaktiveer is, word `NetDriver` geïmplementeer.

- `sock_open` verdeel gekoppelde sokkelnummers en dien beheer-deskriptors na die netwerk-insendingskoeer; opsiebite is in die `op`-module; `sock_adopt` verander 'n ongebonde handvatsel na 'n lus-eie `BareSock`.
- `buf_pool_new` gee `BareBufPool` terug en registreer blok-aantal en bates-per-blok; as blok-aantal of bates-per-blok nul is, word dit afgelaai. `ManagedBuf` is `Vec<u8>`.
- `sock_close` gaan deur die netwerk-voltooiingsring; na voltooiing word die handvatsel teruggegee.

### Waarneming

Wanneer `watch` geaktiveer is, word `WatchDriver` geïmplementeer.

- `dir_watch_open` stoor die pad en filterbites en laai 'n leë filter af; die boord roep `inject_dir_event` op die lusdraad na 'n gidsverandering aan, en die togter registreer die gebeurtenis en wek die ooreenstemkende taak.
- By waarneming-handvatsel-dissasiasie word sy eie gebeurtenisse en wagters verwyder; sonder uitdruklike `dir_watch_close` bly geen oorblyfsels nie.
- `dir_watch_next` haal in een keer al die gebeurtenisse van dié waak op; dieselfde waak kan gelyktydig deur verskeie taake gewag word, elke wag word onafhanklik geregistreer, en kansellasie verwyder slegs die eie inskrywing sonder dat gebeurtenisse oorbly.
- `dir_watch_close` is idempotent; gebeurtenisse na sluiting word weggegooi; latere wagte gee `Closed` terug.
- `proc_wait_exit` en `raw_fd_wait` gebruik die netwerkvoltooiingsring om onderskeidelik die afsluitingstoestand en die gereedheidsvlag te ontsluit; die luisterhanteringspunt vir die oorspronklike beskrywer is `BareRawHandle`. Wanneer 'n subproses afsluit, stuur die bord 'n `PROC_WAIT`-voltooiing na die netwerkring, sonder 'n sinchroniese navra-tak.

### Domeinhakes

Domein-hake word almal as `&'static dyn` in die drywer gestoor en met `set_*_hook` gemonteer. 'n Haak wat nie gemonteer is nie, laat die ooreenstemmende oproep `Unsupported` teruggee; `IoDriver::cap()` skakel die ooreenstemmende bis uit; die `CAP`-konstante weerspieël steeds die kompileertyd-kenmerke. `BareNullHook` is die volledig leë implementering van die platformhaak, vir toetse en bordvlak-opstart wat nog nie aan hardeware gekoppel is nie.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` en `volume_info` ondersteun `FsBulkDirDriver`; `mount_list` verskaf die initiale foto vir montage-waarneming. Gidsrekords word direk deur die boordvlak se leë-alleen-volumelaag gegenereer, gaan nie deur blok-deskriptors nie.
- `MountWatchDriver`（`watch`）: `mount_watch_open` saai by eerste opening 'n snapshot in met 'n hook; die bord meld warm-insteek via `inject_mount_event`, die drywer werk die snapshot op en wek alle wagtaake wakker; dieselfde waak ondersteun verskeie parallelle wagte. As die oopgestapelde inskrywings van 'n enkele waak 8 oorskry, word hulle saamgevou tot een `Overflow`; die aanroeper moet `mount_list` herlees. Die handvat bevat 'n eienaarskap-identifikasie; indien dit aan 'n ander drywer oorgedra word, word `InvalidInput` teruggegee.
- `BareShmHook` (`shm`): `shm_alloc` gee die direkte-kaart-basisadres en fisiese handvatsel uit 'n gereserveerde fisiese bladsypoel terug; die drywer valideer belyning en lengte; `BareShmRegion` gee by vernietiging die kwota via `shm_free` terug. Die standaardbelyning is 4 KiB (`BARE_SHM_ALIGN`); `shm_create_aligned` ondersteun tot 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` neem 'n oorgedraagde streek via `shm_adopt` oor, en gee by verstek `Unsupported` terug.
- `BareProcHook`（`proc`）: `spawn` gee die pid en die hanteringspunte van die standaardstroompyp terug, en `signal` stuur `ProcSignal`; wanneer 'n subproses afsluit, stuur die bord 'n `PROC_WAIT`-voltooiing na die netwerkring, wat deur `proc_wait_exit` as `ProcExitStatus` ontsluit word.
- `BareConsoleHook`（`tty`）: `info` gee `TtyInfo` terug, `set_raw` gee die ruwe toestand voor skakeling terug; `BareRawGuard` herstel hierdie toestand presies by ontbinding en kan veilig geneste gebruik word. Die bord meld sleuteldruk, afbreek-sleutel of vensterstowysverandering via `inject_tty_event`; `tty_next_event` wek alle wagtaake wakker, dieselfde konsol ondersteun verskeie parallelle wagte; die gebeurtenisplafond per enkele aanroep is `BARE_TTY_EVENT_MAX`, en die gebeurtenistipe is `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook`（`signal`）: die onderbrekingshanteringsprogram stel slegs 'n atomiese bitmap; `take_pending` maak dit op die luskern leeg. Die drywer sluit elke sein by die luisteraars vas wat dit aangevra het en wek die take; herhaalde seine word saamgevoeg. `inject_signal` word deur die lusdraad gebruik om seine direk te stuur. Die luisterhanteringspunt verifieer ook die eienaar; eksterne hanteringspunte gee `InvalidInput` terug.

## Deskriptor-ABI

`BareSubmitItem` is 'n `#[repr(C)]` 12-veld deskriptor (sluit `_pad` uitdruklike vulveld in); `slot_key` van nul beteken slegs beheer-operasie, geen voltooiing-haling nie. Die `op`-module gee stabiele operasiekodes:

- Lêer-operasies 1 tot 16, netwerk-operasies 32 en 33, waarneming-operasies 48 en 49.
- `flag` dra oopopsies, sinkronisasievlak, toegangsvoorstel of gereedheidsgesigting; `handle` is 'n lêer-, sokkel-, waarneming- of proses-handvatsel; `off` en `arg0`, `arg1` dra afstand en bykomende skalaar; `addr` en `len` beskryf invoer, `out_addr` en `out_len` beskryf vas-lengte uitset.

`BareDoneItem` is 'n `#[repr(C)]` 16-bate rekord: `slot_key` wys terug na die slot, `res` is bataantal, handvatsel of negatiewe status, `flag` is gereedheid- of uitstaptogvlag. Negatiewe status word na `IoError` gemap; die oorspronklike kode word bewaar.

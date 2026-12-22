# hio_bare

hio-ren makina biluziko eta unikernel-eko atzealdeak. Plaka-mailako kodeak emandako `BarePlatHook` baten bidez, sistema eragilearen deialdiak ordezten ditu: ordu monotonoa, `wfi` bidezko lo luzea eta nukleoarteko etenaldiak, baita biltegiratze-blokeetarako eta sare-kartetarako bi osatze-eraztun ere. Bolumenen aurkikuntza, muntaketen entzunketa, memoria partekatua, zereginen isolamendua, kontsola eta seinaleak bezalako domeni-ahalmenak, plug-in moduko domeni-koikoien bidez integratzen dira, gailu guztiak interfaze berean sartu beharrik gabe.

Driver-ak `core` eta `alloc` baino ez ditu menpe, eta `target_os = "none"`-en zuzenean konpilatu daiteke. Bidalketak oraindik ziklo-sariak kontrolatzen ditu: ekintza-sistemak bidalketa-kostatik deskritoreak hartu eta gailua programatzen du, gailua amaitzean hook-en egitasmo-zirikuluan `BareDoneItem` bete egiten du; hook-ak ez du bereizketarik, ez eta blokeo-zerrik, interruptu aldeko eragiketak egiten dituela. Arlo-hookak jabe nukloan sinkronizatuta exekutatzen dira, plaka-mailako zerria labur dezakete, baina ezin dute blokeatu edo lo egin.

## Ezaugarri nagusiak

- Bi bidalketa-zirkulu eta bi egitasmo-zirkulu: bloke-gailu eta sare-eskaerak bereizita ilaratzen dira; plaka-mailako kodeak kostatik deskritoreak hartzen ditu, eta interruptu aldean slot-begiztan egitasmoak betetzen ditu.
- Eskaeraren arabera handitzen den slot-taula: driver-ak abioan ez du slotik aurrez gordetzen; gaitasuna lehen idazketarekin orrialdeka handitzen da `sq_cap` mugara, eta slot-en helbidea deskritorearen bizitza-osokoan egonkorra mantentzen du.
- Kodigoa berriro erabiltzea saihesteko: slota askatzean kodigoa handitzen da; zereginak utzita beranduago iristen den egitasmoa kodigoa ez bat datorrela zeharkatze gisa hartzen da, eta berriro erabilitako slotari ez dio kolpatuko.
- Despertatze-galerarik gabea: despertatze-zenbakia eta osatze-kontagailua `AtomicU64` bakar batean pilatzen dira, eta CAS bakarrekin jakinarazpena beregana da belaunaldia aurrera eramateko; lo egin aurretik, kritiko-eremu berean egiaztatzen da, eta itxaropen luzeetarako `wfi` eta nukleoarteko etenaldia erabiltzen dira.
- Ezaugarri ortogonalak: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` guztiak independenteak; lehenetsita guztiak itzita, eta `aarch64-unknown-none` eta `x86_64-unknown-none`-n libre konbinatu eta konpilatu daitezke.
- Domainuko hook pluggagarriak: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` `BareDriver::set_*_hook` bidez muntatzen dira; hookik ez dagoenean, dagokion gaitasunak `Unsupported` itzultzen du, eta `cap()`-ek gaitasun hori ere itzaliko du.
- Etsai-borobila egiaztapena: muntzio-ikuskapen eta seinale-ikuskapen etsaiak jabe-identifikatzailea daramate; beste driver bati ematen badira `InvalidInput`-a itzultzen dute, slot erabatekin jokatu gabe.
- Liburutegi estandarraren ezarpenik gabe: gidatzailearen barruko errorea eskuiz `Display` implementatzen du eta `hio_trait::IoError` bihurtzen da, gailuaren jatorrizko egoera-kodeak gordetzen direlarik; hiru gaitasunak zuzenean `IoResult` itzultzen dute, interfaze publikoak ez du barruko errota-zenbakizuna erakusten.

## Ezaugarrien atea

| Ezaugarriaren izena | Elkarrekin gaitzen du | Gaitasun berriak |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Lehenetsia hutsa | Bat ere ez | `BareDriver`、`BarePlatform`、`BareQueue`、`BareSubmitItem`、`BareDoneItem`、`BarePlatHook`、`BareNullHook`、`BareTopo`、`BareWake`、`slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`、`BareSock`、`BareUnboundSock`、`BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`、`BareFile`、`FsBulkDirDriver` eta `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`、`MountWatchDriver`、`BareDirWatch`、`BareMountWatch`、`BareRawHandle` |
| `shm` | Bat ere ez | `ShmDriver`、`BareShmRegion`、`BareShmHook` eta lerrokatze-konstanteak |
| `proc` | Bat ere ez | `ProcSpawnDriver`、`BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`、`BareRawGuard`、`BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`、`BareSignal`、`BareSignalHook` |

`hio_slab` berreskura daitekeen slot-taula behar duten xafletan soilik sartzen da; `shm` eta `proc` erabat domeinu-kakoek hartzen dituzte, eta ez dute mendekotasun hori barnean hartzen.

## Fitxategi-antolaketa

| Fitxategia             | Edukia                                                              |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Moduluen esportazioak eta interfaze publikoak.                      |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` eta `BareNullHook` portablea.        |
| `src/driver/` | `BareDriver`、`BarePlatform`、`BareTopo`、`BareWake`、deskriptoreen ilara eta beharren arabera hazten den slot-taula. |
| `src/future.rs`          | Egitasmoa itxarotzen duen zeregin-eragiketa: egoera, luzera finkoko emaitza, irakurketa- eta idazketa-buffer. |
| `src/error.rs`           | Barne-erroi sailkapena eta egitasmo-egoera deskriptatzea.          |
| `src/event_queue.rs`     | Muntzio, direktorio eta kontsola partekatutako ekintza-kosta.       |
| `src/op.rs`              | Deskritoreen eragiketa-kodeak, aukera-bituak eta egitasmo-zenbaki-bituak. |
| `src/fs.rs`              | `FsDriver` inplementazioa eta `BareFile`.                            |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` inplementazioa: bulk direktorioak eta bolumen-informazioa. |
| `src/net.rs`             | `NetDriver` inplementazioa, `BareSock`, `BareUnboundSock` eta `BareBufPool`. |
| `src/watch.rs`           | `WatchDriver` inplementazioa, `BareDirWatch` eta direktorio-ekintza-kosta. |
| `src/mount.rs`           | `MountWatchDriver` inplementazioa, `BareMountWatch` eta beroa/berriroa ekintza-kosta. |
| `src/shm.rs`             | `ShmDriver` inplementazioa eta `BareShmRegion`.                      |
| `src/proc.rs`            | `ProcSpawnDriver` inplementazioa eta irten-egoera-erketazioa.        |
| `src/tty.rs`             | `TtyDriver` inplementazioa, `BareRawGuard` eta kontsola-ekintza-kosta. |
| `src/signal.rs`          | `SignalDriver` inplementazioa, `BareSignal` eta interruptu bit-maparen injekzioa. |
| `tests/bare_sim.rs`      | Simulazio zehatza: egitasmo-injekzioa, nukleo-arte interruptuak, denbora-muga eta utzketa. |
| `tests/bare_ext_sim.rs`  | Arlo-hooken simulazioa: bolumen-enumerazioa, muntzioa, partekatutako orriak, zereginak, kontsola eta seinaleak. |

## Erabilera eta interfazeak

Plaka-mailako kodeak lehen hook-a inplementatzen du, eta gero driver-a ziklo-sari ematen dio:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Plaka-mailako hook txertada: metodo bakoitzak hardware dagokina irakurten edo gidatzen du.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Plaka-mailako tenporizadorea irakurri
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Esnarpen-kodigoa berriro egiaztatu, eta gero wfi edo hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Nukleo-arte interruptua piztu
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Itxaron-daitekeen bloke-egitasmoak out_li-rara eraman
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Itxaron-daitekeen sare-egitasmoak out_li-rara eraman
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Ziklo-sariak lehenbizi deskritore untsiak isurtu, haien bidez gailua programatu, eta gero egitasmoa edo nukleo-arte esnartzea itxaron.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // item_li[..n] bidez bloke-gailua programatu.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook`-k `Arc<dyn BarePlatHook>` onartzen du; plaka-mailako kodeak hook berearen etsaia interruptuak injektatzeko gordetzeko; ziklo-sariak `Rc<BareDriver>`-a jarraian mantentzen du.

### Driver-a

- `new` / `new_on`: `DriverCfg`-ren arabera driver-a eta esnarpen-etsaia sortzen dira; prozesamendu logikoa zerotzat lehenesten da.
- `with_shared_hook`: hook partekatuarekin driver-a sortzen da, plaka-aldetik interruptu-sarrera gordetzeko errazteko.
- `now_ns`: plaka-mailako erloju monotonikoa irakurten du, eta `Clock` betetzen du aldi berean.
- `flush_submit`: deskritore untsiak hartzeko-estarara bidaltzen ditu; `submit_all` faltsua bada, gehienez 32 eraman dira aldikoan.
- `drain_blk_submit_li` / `drain_net_submit_li`: gailu-erreskutan deskritoreak ateratzen dituzte, idaztutako kopurua itzultzen dute.
- `submit_wait`: lehenik bidaltzen du, eta gero bi osatze-eraztunak husten; osatzerik ez dagoenean, denbora-muga igarotzean `wfi`-ra sartzen da, eta nukleoarteko etenaldi batek esnatuz gero, zero itzultzen du.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: bidean dauden sloten, osatze zaharkituen, ezeztatzearen ondoren osatzeak askatutako umezurtzen, prestaturiko deskriptoreen eta jasotzeko dauden deskriptoreen kontagailuak.
- `local_wake`: ziklo honetarako `BareWake`-a itzultzen du.
- `BareQueue`-k bloke-gailuen eta sareko bidalketa-ilarak bereizten ditu; `slot_leak_cnt`-ek driverra suntsitzean oraindik itzuli ez diren slotak jakinarazten ditu, plaka-mailako probek ihesak egiaztatzeko.

### Plataforma eta topologia

- `BarePlatform<H>`-k `Platform` inplementatzen du: `probe_topo` nukleo bakarreko `BareTopo`-a itzultzen du, `new_driver`-k `H::default()`-ekin hooka sortzen du; ekintza-parametroak behar dituzten plakak `BareDriver::new_on` erabiltzen dute zuzenean.
- `BareTopo::new`-ek (eta `Default`-ek) nukleo bakarreko errendimendu-topologia homogeneoa eraikitzen dute; `with_cpu_li`-k plakaren beraren prozesadore-taula onartzen du; `pin_current`-ek uneko nukleoa erregistratzen du, eta `pin_verify`-ek erregistroa egiaztatzen du.
- `BareWake`-k `RemoteWake` inplementatzen du: `wake`-k despertatze-zenbakia handitu eta nukleoarteko etenaldi bat pizten du; `wake_from_core`-k, iturburu-nukleoa jabe-nukleoa bera denean, prozesatzeko bandera bakarrik ezartzen du, etenaldirik piztu gabe.

### Fitxategi-sistema

`fs` gaituta `FsDriver` inplementatzen da; etsai-motak `BareFile` dira, `Cap::direct_io` egia.

- Irekitzea, irakurketa, idazketa, sinkronizazioa, luzera-erdizipena, aurrez-errezibea, sarbide-oharpena eta itxi bloke-bidalketa-kostatik pasatzen dira; bufferrak eta bideak amaitu arte zereginak gordetzen ditu.
- `file_stat` eta `fs_stat` gailuak bidalitako `FileStat`-a slot-emaitza-bufferretik kopiatzen dute; emaitza-buffer finkoa 128 bytekoa da.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` eta `fs_sync_dir` egoera soilik betetzen dute.
- `fs_read_dir`-k `Unsupported`-a itzultzen du: direktorio-erregistroak fitxategi-izen aldakorrak dituzte, deskritore finko ABIak ezin du hori adierazi; plakak bere erregistro-forma behar du.

### Sarea

`net` gaituta `NetDriver` inplementatzen da.

- `sock_open`-k solexa zenbakia parekatzen eta sare-bidalketa-kostatik kontrol-deskriorea bidaltzen du, aukera-bituak `op` moduluan; `sock_adopt`-k ez-berotutako etsaia zikloan duen `BareSock`-a bihurtzen du.
- `buf_pool_new`-k `BareBufPool` itzultzen du, zatiketa-kopurua eta zatika byte-zenbakia erregistratzen ditu; zatiketa-kopurua edo zatika byte-zenbakia zero bada, ukitzen du. `ManagedBuf` `Vec<u8>` da.
- `sock_close` sare-egitasmo-zirikulutik pasatzen da, amaitzean etsaia itzultzen du.

### Ikuskapena

`watch` gaituta `WatchDriver` inplementatzen da.

- `dir_watch_open`-k bidea eta iragazki-bituak gordetzen ditu, huts iragazkia ukitzen du; plakak ziklo-sarian direktorio-aldaketa hartzean `inject_dir_event` deitzen du, driver-ak ekintza lokatzen eta zeregin dagokina esnatzen du.
- Ikuskapen-etsaiaren suntsitzean bere ekintza eta itxarailuak garbitzen ditu; `dir_watch_close` eskuarki egin ez bada ere ez da ezer ezkerretan geratzen.
- `dir_watch_next` deitu batean entzunbide horren gertaera guztiak hartzen ditu; entzunbide berean zeregin anitzek aldi berean zain egon daitezke, zainbide bakoidea modu independentean erregistratzen da, eta utzketa berarekin soilik ezabatzen da, gertaarik ez utziz.
- `dir_watch_close` idempotentea da; itxita ekintzak baztertzen dira, geroago itxaroten bada `Closed`-a itzultzen du.
- `proc_wait_exit` eta `raw_fd_wait` sareko osatze-eraztunaren bidez jarduten dute, eta, hurrenez hurren, irteera-egoera eta prestutasun-banderak deskodetzen dituzte; deskriptore biluzien entzunketa-eskubidea `BareRawHandle` da. Azpiprozesu bat amaitzean, plakak `PROC_WAIT` osatzea bidaltzen du sareko eraztunera, eta ez dago sinkronizazio-ikuskaririk.

### Arlo-hookak

Domeinu-kakoak `&'static dyn` gisa gordetzen dira driverrean, eta `set_*_hook` erabiliz muntatzen dira. Muntatu gabeko kakoek dagokion deia `Unsupported` itzultzea eragiten dute; `IoDriver::cap()`-ek dagokion bita garbitzen du; `CAP` konstanteak oraindik konpilazio-garaiko ezaugarriak islatzen ditu. `BareNullHook` plataformako kakoen inplementazio erabat hutsa da, probetarako eta oraindik hardwarearekin konektatu gabeko plaka-abioan erabiltzeko.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` eta `volume_info` `FsBulkDirDriver`-ri eusten diete; `mount_list` muntzio-ikuskapenerako lehen-birak ematen du. Direktorio-erregistroak plaka-mailako bolumen irakurri-betean zuzenean sortzen dira, bloke-deskrioreetatik pasatzen ez dira.
- `MountWatchDriver` (`watch`): `mount_watch_open` lehenbizinoko irekieran hook-a erabiliz txostun bat seminatzen du; plakak `inject_mount_event` erabiltzen du hotplug-ak jakinarazteko, gidariak txostuna eguneratzen du eta zain zeuden zeregin guztiak erasarri egiten ditu, entzunbide berean zainbide paralelo anitz onartzen dira. Entzunbide batek gertaera 8 baino gehiago bildu baditu, `Overflow` bakarrean bilduzten da, eta deitzaileak `mount_list` berriro irakurri behar du. Eskruburuak jabearen identifikadorea darama, eta gidari beste bati ematean `InvalidInput` itzultzen du.
- `BareShmHook` (`shm`): `shm_alloc`-ek erreserbatutako orrialde fisikoen multzotik mapa zuzeneko oinarria eta helduleku fisikoa itzultzen ditu; driverrak lerrokatzea eta luzera egiaztatzen ditu, eta `BareShmRegion`-ek suntsitzean `shm_free` bidez ematen du kuota. Lerrokatze lehenetsia 4 KiB da (`BARE_SHM_ALIGN`), `shm_create_aligned`-ek 16 KiB arte onartzen du (`BARE_SHM_ALIGN_MAX`); `shm_from_raw`-ek `shm_adopt` bidez transferitutako eskualdea hartzen du, eta lehenespenez `Unsupported` itzultzen du.
- `BareProcHook` (`proc`): `spawn`-ek pid-a eta fluxu estandarren kanalaren eskubidea itzultzen ditu, eta `signal`-ek `ProcSignal` bat bidaltzen du; azpiprozesua amaitzean, plakak `PROC_WAIT` osatzea bidaltzen du sareko eraztunera, eta `proc_wait_exit`-k `ProcExitStatus` deskodetzen du.
- `BareConsoleHook` (`tty`): `info-k` `TtyInfo` itzultzen du, `set_raw-k` aldaketaren aurreko egoera zorrotza itzultzen du; `BareRawGuard`-k suntsitzean egoera hori zehaztasunez berreskuratzen du, eta seguru mantsatuz erabil daiteke. Plakak `inject_tty_event` erabiltzen du tekla-sakaketaak, eten-teklaak edo leihoaren tamainako aldaketak jakinarazteko, `tty_next_event`-k zain zeuden zeregin guztiak erasarri egiten ditu, konsola berean zainbide paralelo anitz onartzen dira; deitu bakoitzeko gertaera-muga `BARE_TTY_EVENT_MAX` da, eta gertaera-motak `BareTtyEvent` / `BareTtyEventKind` dira.
- `BareSignalHook` (`signal`): etenaldiaren tratatzaileak bit-mapa atomikoa aktibatzen du soilik, eta `take_pending`-ek nukleo ziklikoan husten du; gidariak seinale bakoitza hura eskatu zuen entzunketan gordetzen du zeregina esnatzeko, eta behin eta berriz jasotako seinaleak bateratzen dira. `inject_signal` zikloko hariak zuzenean bidaltzeko erabiltzen da. Entzunketa-eskubideek ere jabea egiaztatzen dute; kanpoko eskubideek `InvalidInput` itzultzen dute.

## Deskritore ABIa

`BareSubmitItem` `#[repr(C)]` 12 eremuko deskritorea da (`_pad` betetzeko eremu eskratuak barne); `slot_key` zerotzak kontrol baimenak egiten du, egitasmoak berreskuratzen ez ditu. `op` moduluk epe egonkorrak ematen ditu:

- Fitxategi-eragiketak 1tik 16ra, sare-eragiketak 32 eta 33, ikuskapen-eragiketak 48 eta 49.
- `flag`-ek irekita-eragiketak, sinkronizazio-mailak, sarbide-oharpenak edo prest-eremua daramat; `handle` fitxategi-, solex-, ikuskapen- edo prozesu-etsaia da; `off` eta `arg0`, `arg1` desplazamendua eta eskalar osagarriak; `addr` eta `len` sarrera deskribatzen dute, `out_addr` eta `out_len` irteera finkoa.

`BareDoneItem` `#[repr(C)]` 16 byte-eko erregistroa da: `slot_key`-k slot-era itzultzen du, `res` bytes-zenbakia, etsaia edo negatibo-egoera, `flag` prest edo irten-zenbakia. Egoera negatiboak `IoError`-ra mapatzen dira, jatorrizko kodoak gordetzen dira.

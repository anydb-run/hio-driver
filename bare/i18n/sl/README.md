# hio_bare

Zaledje za gol stroj in unikernel v hio. Z `BarePlatHook`, ki ga zagotovi strojna koda na ravni plošče, nadomesti klice operacijskega sistema: monotono uro, dolgi spanec z `wfi` in prekinitve med jedri ter dva končna kroga za blokne naprave in omrežne kartice. Zmogljivosti na ravni domen – naštevanje glasov, poslušanje nameščanja, skupni pomnilnik, izolacija nalog, konzola in signali – se priklopijo prek vtičljivih kavljev za domene, brez potrebe, da bi vse naprave spravili v isti vmesnik.

Gonilniki so odvisni le od `core` in `alloc` in se lahko neposredno preprevodejo za `target_os = "none"`. Oddaje še vedno upravlja ciklična nit: delovni tok iz oddajne vrste vzame deskriptorje in programira napravo, naprava pa po zaključku vpiše `BareDoneItem` v obroč dokončanja kljuke; kljuka izvaja le operacije na strani prekinitve brez dodeljevanja pomnilnika in brez blokirajočih kljuk. Področne kljuge se sinhrono izvajajo na lastniškem jedru, lahko za kratek čas držijo ploščno zaklepal, a se ne smejo blokirati ali spati.

## Ključne lastnosti

- Dva oddajna obroča in dva obroča dokončanja: zahtevke za blokovske naprave in omrežje se odlagata ločeno, koda na ravni plošče po vrstah vzame deskriptorje, na strani prekinitve pa se dokončanja vpišejo po ključu vrstice.
- Samorastoča tabela vrst: ob zagonu gonilnika vrstice niso praznane vnaprej, kapaciteta pa raste po straneh ob prvem zapisu do zgornje meje `sq_cap`, naslovi vrst pa ostanejo stabilni v celotnem življenjskem ciklu deskriptorja.
- Generacijska zaščita pred ponovno uporabo: ob sprostitvi vrstice se poveča generacija, zamudno dokončanje po preklicu naloge se zaradi neujemanja generacije obravnava kot zastalo dokončanje in ne zadene ponovno uporabljene vrstice.
- Prebujanje brez izgube: kodo prebujanja in števec dokončanj stisnemo v en sam `AtomicU64`, z enim samim CAS-jem prevzamemo obvestilo in naprej generacijo; pred spanjem preverjanje poteka v istem kritičnem območju, dolga čakanja pa uporabljajo `wfi` skupaj s prekinitvami med jedri.
- Pravokotne lastnosti: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` so vse neodvisne; privzeto so vse izklopljene, poljubne kombinacije pa se lahko preprevodejo za `aarch64-unknown-none` in `x86_64-unknown-none`.
- Vtični kavlji domene: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` se pripnejo prek `BareDriver::set_*_hook`; ob manjkajočem kavlju ustrezna zmožnost vrne `Unsupported`, `cap()` pa s tem izklopi tudi to zmožnost.
- Preverjanje pripadnosti roča: roči za spremljanje namestitve in signalov nosijo identifikator lastnika, ob predaji drugemu gonilniku vrnejo `InvalidInput`, zato ne morejo zmotno delovati na tuji vrstici.
- Brez odvisnosti od standardne knjižnice: notranje napake gonilnika so ročno implementirane prek `Display` in pretvorjene v `hio_trait::IoError`, ohranijo pa izvorne statusne kode naprave; domenske kljuke neposredno vrnejo `IoResult`, javni vmesniki pa ne razkrijejo notranjih naštevnih tipov napak.

## Vrata lastnosti

| Ime lastnosti   | Soomogoči     | Dodane zmogljivosti                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Privzeto prazno   | Brez           | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`, `BareFile`, `FsBulkDirDriver` in `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm`    | Brez           | `ShmDriver`, `BareShmRegion`, `BareShmHook` in konstante poravnave                    |
| `proc`   | Brez           | `ProcSpawnDriver`, `BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`, `BareRawGuard`, `BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`, `BareSignal`, `BareSignalHook`                            |

`hio_slab` se uvaja le v rezinah, ki zahtevajo recikabilno tabelo slotov; `shm` in `proc` sta v celoti obremenjena s področnimi koplci, zato se ta odvisnost ne uvaja.

## Razporeditev datotek

| Datoteka                 | Vsebina                                                             |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Izvoz modull in javni vmesik.                                       |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` in prenosljiva `BareNullHook`.       |
| `src/driver/`            | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, vrste deskriptorjev in tabela slotov, ki raste po potrebi. |
| `src/future.rs`          | Operativna naloga za čakanje dokončanja: stanje, rezultat določene dolžine, berljivo in pisno polnilo. |
| `src/error.rs`           | Razvrščanje notranjih napak in dekodiranje stanj dokončanja.        |
| `src/event_queue.rs`     | Skupna vrsta dogodkov za namestitev, imenike in konzolo.            |
| `src/op.rs`              | Opcijski koderji deskriptorja, biti možnosti in biti zastavice dokončanja. |
| `src/fs.rs`              | Implementacija `FsDriver` in `BareFile`.                            |
| `src/fs_bulk.rs`         | Implementacija `FsBulkDirDriver`: skupinski imeniki in podatki o volumnih. |
| `src/net.rs`             | Implementacija `NetDriver`, `BareSock`, `BareUnboundSock` in `BareBufPool`. |
| `src/watch.rs`           | Implementacija `WatchDriver`, `BareDirWatch` in vrsta dogodkov imenika. |
| `src/mount.rs`           | Implementacija `MountWatchDriver`, `BareMountWatch` in vrsta dogodkov toplega vtačanja/odstranjevanja. |
| `src/shm.rs`             | Implementacija `ShmDriver` in `BareShmRegion`.                      |
| `src/proc.rs`            | Implementacija `ProcSpawnDriver` in vprašanje o stanju zaključka.    |
| `src/tty.rs`             | Implementacija `TtyDriver`, `BareRawGuard` in vrsta dogodkov konzole.|
| `src/signal.rs`          | Implementacija `SignalDriver`, `BareSignal` in dostava prek bitmapi prekinitve. |
| `tests/bare_sim.rs`      | Deterministična simulacija: vstreljevanje dokončanj, medjedrske prekinitve, zamude in preklici. |
| `tests/bare_ext_sim.rs`  | Simulacija področnih kljuk: ouravnavanje volumnov, namestitev, skupne strani, naloge, konzola in signali. |

## Uporaba in vmesik

Koda na ravni plošče najprej implementira kljuko, nato pa gonilnik prepusti ciklični niti:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Osnova področne kljuke: vsaka metoda prebere ali poganja ustrezen strojni del.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Preberi ploščni časomer
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Ponovno preveri generacijo budjenja, nato wfi ali hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Izpusti medjedrsko prekinitev
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Prestavi čakane blokovske dokončanje v out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Prestavi čakana omrežna dokončanja v out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Ciklična nit najprej izprazni začasne deskriptorje, z njimi programira napravo, nato čaka na dokončanje ali medjedrsko budjenje.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programiraj blokovsko napravo s item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` sprejme `Arc<dyn BarePlatHook>`, koda na ravni plošče lahko obdrži ročaj iste kljuke za vstreljevanje prekinitve, ciklična nit pa nadalje drži `Rc<BareDriver>`.

### Gonilnik

- `new` / `new_on`: ustvari gonilnik in ročaj budjenja po `DriverCfg`, logični predelovalec je privzeto ničla.
- `with_shared_hook`: ustvari gonilnik s skupno kljuko, kar ploščni strani olajša ohranjanje vstopne točke prekinitve.
- `now_ns`: prebere ploščno monotono uro, hkrati izpolni `Clock`.
- `flush_submit`: prenese začasne deskriptorje v dostopno oddajno vrsto; ko `submit_all` je napačno, se naenkrat prenese največ 32 postavk.
- `drain_blk_submit_li` / `drain_net_submit_li`: po kategoriji naprave vzame deskriptorje, vrne število zapisanih postavk.
- `submit_wait`: najprej oddamo zahtevo, nato izpraznimo oba končna kroga; če ni dokončanj, zaradi izteka časa preidemo v `wfi`, prebujenje prek prekinitve med jedri pa vrne nič.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: števec aktivnih slotov, zastarelih zaključkov, sirot, ki se po preklicu sproščajo prek zaključka, začasno shranjenih deskriptorjev in deskriptorjev na prevzem.
- `local_wake`: vrne `BareWake`, ki kaže na to ciklično zanko.
- `BareQueue` ločuje vrsto za oddajo blokovih naprav in mrežno vrsto za oddajo; `slot_leak_cnt` poroča o slotih, ki ob razgradnji gonilnika še niso vračeni, za preverjanje uhajanja na plošči.

### Platforma in topologija

- `BarePlatform<H>` implementira `Platform`: `probe_topo` vrne enojedro `BareTopo`, `new_driver` s pomočjo `H::default()` sestavi kljuko; plošče, ki potrebujejo parametre ob delovanju, uporabijo neposredno `BareDriver::new_on`.
- `BareTopo::new` (in `Default`) zgradi enojedrno homogeno zmogljivostno topologijo, `with_cpu_li` sprejme tabelo predelovalnikov, ki jo prinaša plošča; `pin_current` posname trenutno jedro, `pin_verify` preveri zapis.
- `BareWake` implementira `RemoteWake`: `wake` poveča kodo prebujanja in sproži prekinitve med jedri; `wake_from_core` v primeru, da virno jedro so isto kot lastniško jedro, samo nastavi oznako čakajoče obdelave, ne sproži pa prekinitve.

### Datotečni sistem

Ob vklopu `fs` se implementira `FsDriver`, tip ročaja je `BareFile`, `Cap::direct_io` pa je res.

- Odpiranje, branje, pisanje, sinhronizacija, spreminjanje dolžine, predhodna dodelitev, predlog dostopa in zapiranje potujejo skozi blokovsko oddajno vrsto, polnila in poti pa do dokončanja drži naloga.
- `file_stat` in `fs_stat` skopirata `FileStat`, ki ga naprava vrne, iz polnila rezultata vrstice; polnilo rezultata je fiksno 128 bajtov.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` in `fs_sync_dir` samo zapišejo stanje.
- `fs_read_dir` vrne `Unsupported`: vnosi imenika nosijo imena spremenljive dolžine, ABI deskriptorja določene dolžine tega ne more izraziti, plošča potrebuje svoj format vnosov.

### Omrežje

Ob vklopu `net` se implementira `NetDriver`.

- `sock_open` dodeli številko omrežne vrvice in v omrežno oddajno vrsto odda krmilni deskriptor, biti možnosti so opisani v modulu `op`; `sock_adopt` pretvori nepovezan ročaj v `BareSock`, ki ga ima ciklična zanka.
- `buf_pool_new` vrne `BareBufPool`, zabeleži število kosov in število bajtov na kos; če je število kosov ali bajtov na kos enako nič, se zahteva zavrže. `ManagedBuf` je `Vec<u8>`.
- `sock_close` potuje skozi omrežni obroč dokončanja, po zaključku pa vrne ročaj.

### Spremljanje

Ob vklopu `watch` se implementira `WatchDriver`.

- `dir_watch_open` shrani pot in bite filtra, praznega filtra ne sprejme; ko plošča na ciklični niti zazna spremembo imenika, pokliče `inject_dir_event`, gonilnik pa zabeleži dogodek in zbudi ustrezno nalogo.
- Ob uničenju ročaja za spremljanje se počistijo lastni dogodki in čakači, tudi brez izrecnega `dir_watch_close` ni ostankov.
- `dir_watch_next` v enem koraku prevzame vse dogodke za ta opazovalec; isti opazovalec lahko hkrati čakajo več nalog, vsako čakanje se samostojno zabeleži, preklic pa odstrani samo sebe in ne pušča preostalih dogodkov.
- `dir_watch_close` je idempotenten, dogodki po zaprtju se zavržejo, nadaljnja čakanja pa vrnejo `Closed`.
- `proc_wait_exit` in `raw_fd_wait` potujeta po omrežnem končnem krogu ter razčlenjujeta oziroma izhodno stanje in oznako pripravljenosti; ročaj za poslušanje izvirnih deskriptorjev je `BareRawHandle`. Ko podproces konča, plošča v omrežni krog vloži dokončanje `PROC_WAIT`, brez vej za sinhrono preverjanje.

### Področne kljuge

Vsi področni koplci so v gonilniku shranjeni v obliki `&'static dyn` in pritrjeni s `set_*_hook`. Netriti koplči povzročijo, da ustreznih klicev vrne `Unsupported`; `IoDriver::cap()` izklopi ustrezen bit; konstanta `CAP` še vedno odraža zgradbeno funkcijo. `BareNullHook` je popolnoma prazna izvedba koplca plošče, namenjena testiranju in zagonom plošče, ki še niso priklopljeni na strojno opremo.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` in `volume_info` podpirata `FsBulkDirDriver`; `mount_list` zagotovi začetno kopijo za spremljanje namestitve. Vnosi imenika nastanejo neposredno v ploščni samo za branje plasti volumnov, ne skozi blokovske deskriptorje.
- `MountWatchDriver` (`watch`): `mount_watch_open` ob prvem odpiranju z kljukami pripravi začetni posnetek; plošča z `inject_mount_event` poroča o vročem vstavljanju ali odstranitvi, gonilni program posodobi posnetek in zbudi vsa čakajoča nalog; isti opazovalec podpira več hkratnih čakanj. Ko se pri enem opazovalcu kopiči več kot 8 dogodkov, se združijo v en `Overflow`; klicatelj mora ponovno prebrati `mount_list`. Ročaj nosi identifikator lastnika; prenos drugim gonilnim programom vrne `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` iz pridržanega skladišča fizikalnih strani vrne neposredno preslikano osnovo in fizikalno ročico; gonilnik preveri poravnavo in dolžino, `BareShmRegion` ob razgradnji prek `shm_free` vrne kvoto. Privzeta poravnavo znaša 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` podpira do 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` prek `shm_adopt` prevzame že preneseno območje, privzeto vrne `Unsupported`.
- `BareProcHook` (`proc`): `spawn` vrne pid in ročaje cevi standardnih tokov, `signal` pa vloži `ProcSignal`; ko podproces konča, plošča v omrežni krog vloži dokončanje `PROC_WAIT`, ki ga razčleni `proc_wait_exit` v `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` vrne `TtyInfo`, `set_raw` vrne prejšnje surovo stanje pred preklopm; `BareRawGuard` ob uničenju natančno obnovi to stanje, varno je tudi gnezditi. Plošča z `inject_tty_event` poroča o tipku, prekinitvenem tipku ali spremembi velikosti okna; `tty_next_event` zbudi vsa čakajoča nalog, ista konzola podpira več hkratnih čakanj; zaloga dogodkov naenkrat je omejena z `BARE_TTY_EVENT_MAX`, tipi dogodkov so `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): obravnavalec prekinitve samo nastavi atomsko bitno polje, `take_pending` pa ga na cikličnem jedru izprazni; gonilnik vsak signal zabeleži pri poslušalcu, ki ga je zahteval, in prebudi nalogo, ponavljajoči se signali pa se združijo. `inject_signal` omogoča cikličnemu vlaknu neposredno vložitev signala. Tudi ročaj poslušalca preveri lastništvo; zunanji ročaj vrne `InvalidInput`.

## ABI deskriptorja

`BareSubmitItem` je deskriptor s 12 polji `#[repr(C)]` (vključno z izrecnim poljem za polnjenje `_pad`), vrednost `slot_key` enaka nič pomeni, da gre samo za krmiljenje brez prevzema dokončanja. Modulo `op` ponuja stabilne opcijske koderje:

- Opcijski koderji za datoteke 1 do 16, za omrežje 32 in 33, za spremljanje 48 in 49.
- `flag` nosi možnosti odpiranja, raven sinhronizacije, predlog dostopa ali smer pripravljenosti; `handle` je ročaj datoteke, omrežne vrvice, spremljanja ali procesa; `off` ter `arg0`, `arg1` nosita odmik in dodatna skalarna; `addr` in `len` opisata vnos, `out_addr` in `out_len` pa izhod določene dolžine.

`BareDoneItem` je zapis 16 bajtov `#[repr(C)]`: `slot_key` kaže nazaj na vrstico, `res` je število bajtov, ročaj ali negativno stanje, `flag` pa je zastavica pripravljenosti ali zaključka. Negativno stanje se preslika v `IoError`, izvirna koda pa se ohrani.

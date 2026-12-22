# hio_bare

hio-ovi backendi za golem stroj i unikernel. Zamjenjuje pozive operacijskog sustava `BarePlatHook` koji pruža kôd na razini ploče: monotoni sat, dugotrajno spavanje putem `wfi` i prekide između jezgri, te dva prstena dovršetka za blokne uređaje i mrežnu karticu. Sposobnosti na razini domene, poput nabrajanja volumena, praćenja montiranja, dijeljene memorije, izolacije zadataka, konzole i signala, povezuju se putem umetljivih domenskih kuka, bez potrebe da se svi uređaji uguraju u isto sučelje.

Upravitelj ovisi samo o `core` i `alloc`, a na `target_os = "none"` može se izravno prevesti. Slanje i dalje vodi niti petlje: runtime preuzima opisnike iz reda slanja i programira uređaj; nakon završetka uređaja vraća `BareDoneItem` u prsten završetka hooka, a hook izvodi samo operacije na strani prekida bez dodjele i bez blokirajućih zaključavanja. Domaenski hookovi sinkrono se izvršavaju na vlasničkoj jezgri, mogu kratko držati pločni zaključaj, ali ne smiju blokirati ili spavati.

## Osnovne značajke

- Dva prstena slanja i dva prstena završetka: zahtjevi za blokovske uređaje i mrežu redaju se odvojeno, pločna koda preuzima opisnike po redovima, a na strani prekida završetak se vraća prema ključu slot-a.
- Rast tablice slot-ova po potrebi: pri pokretanju upravitelja nema rezerviranih slot-ova, kapacitet raste po stranicama s prvim zapisom do gornje granice `sq_cap`, adresa slot-a ostaje stabilna tijekom cijelog životnog ciklusa opisnika.
- Generacija sprječava ponovno korištenje: pri oslobađanju slot-a generacija se uvećava, kasni završetak nakon poništavanja zadatka računa se kao zastarjeli završetak jer generacija ne odgovara, pa ne pogoduje ponovno korištenom slot-u.
- Buđenje bez gubitka: oznaka buđenja i broj dovršetaka stiskaju se u jedan `AtomicU64`, pa se jednim CAS-om preuzima obavijest i povećava generacija; prije spavanja provjera se obavlja u istoj kritičnoj regiji, a za dugotrajno čekanje koriste se `wfi` i prekidi između jezgri.
- Orogonalne značajke: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` – svaka neovisna; zadano su sve isključene, a mogu se proizvoljno kombinirati za prevodnju na `aarch64-unknown-none` i `x86_64-unknown-none`.
- Plugabilni domenski hookovi: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` priključuju se putem `BareDriver::set_*_hook`; ako hook nedostaje, odgovarajuća sposobnost vraća `Unsupported`, a `cap()` također isključuje tu sposobnost.
- Provjera vlasništva ručki: ručke za nadzor montiranja i nadzor signala nose oznaku vlasnika; kad se predoče drugom upravitelju, vraća se `InvalidInput`, pa se ne događa pogrešno djelovanje na nepovezane slot-ove.
- Bez ovisnosti o standardnoj biblioteci: interne pogreške upravitelja implementiraju ručno napisanu `Display` implementaciju i pretvaraju se u `hio_trait::IoError`, čuvajući izvorne statusne kodove uređaja; domenske kuke izravno vraćaju `IoResult`, a javno sučelje ne izlaže interne enumeracije pogreške.

## Kontrola značajki

| Naziv značajke | Povlači i | Dodatne mogućnosti |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Zadano prazno | Ništa | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` i `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | Ništa | `ShmDriver`, `BareShmRegion`, `BareShmHook` i konstante poravnanja |
| `proc` | Ništa | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` uvodi se samo u dijelovima kojima je potrebna tablica utora koja se može reciklirati; `shm` i `proc` u cijelosti pokrivaju domenski hookovi i ne uvlače tu ovisnost.

## Raspored datoteka

| Datoteka                | Sadržaj                                                              |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Izvoz modula i javni sučelje.                                        |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` i prenosiv `BareNullHook`.            |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, red čekanja deskriptora i tablica utora koja raste prema potrebi. |
| `src/future.rs`          | Operativni zadaci za čekanje završetka: stanje, rezultati fiksne duljine, čitana i pisana spremišta. |
| `src/error.rs`           | Klasifikacija unutarnjih pogreški i dekodiranje stanja završetka.     |
| `src/event_queue.rs`     | Zajednički red događaja za montiranje, direktorije i konzolu.        |
| `src/op.rs`              | Operativni kodovi opisnika, bitovi opcija i bitovi oznaka završetka. |
| `src/fs.rs`              | Implementacija `FsDriver` i `BareFile`.                               |
| `src/fs_bulk.rs`         | Implementacija `FsBulkDirDriver`: grupno nabrajanje direktorija i informacije o zapisima. |
| `src/net.rs`             | Implementacija `NetDriver`, `BareSock`, `BareUnboundSock` i `BareBufPool`. |
| `src/watch.rs`           | Implementacija `WatchDriver`, `BareDirWatch` i red događaja direktorija. |
| `src/mount.rs`           | Implementacija `MountWatchDriver`, `BareMountWatch` i red događaja toplog ubacivanja/izvlačenja. |
| `src/shm.rs`             | Implementacija `ShmDriver` i `BareShmRegion`.                          |
| `src/proc.rs`            | Implementacija `ProcSpawnDriver` i upit o stanju završetka.           |
| `src/tty.rs`             | Implementacija `TtyDriver`, `BareRawGuard` i red događaja konzole.    |
| `src/signal.rs`          | Implementacija `SignalDriver`, `BareSignal` i isporuka prekida putem bitnih mapa. |
| `tests/bare_sim.rs`      | Deterministička simulacija: ubacivanje završetaka, međujezgrinski prekidi, istek vremena i poništavanje. |
| `tests/bare_ext_sim.rs`  | Simulacija domenskih hookova: nabrajanje zapisa, montiranje, zajedničke stranice, zadaci, konzola i signali. |

## Upotreba i sučelje

Pločna koda prvo implementira hook, zatim predaje upravitelj niti petlje:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Skelet pločnog hooka: svaka metoda čita ili pokreće odgovarajući hardver.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // čitanje pločnog tajmera
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // ponovna provjera generacije probuđenja, zatim wfi ili hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // potičanje međujezgrinskog prekida
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // premještaj zaleglog završetka bloka u out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // premještaj zaleglog završetka mreže u out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Niti petlje prvo isprazni privremene opisnike, njima programira uređaje, zatim čeka završetak ili probuđenje s druge jezgre.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programiranje blokovskog uređaja pomoću item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` prihvaća `Arc<dyn BarePlatHook>`, pločna koda može zadržati ručku istog hooka za ubacivanje prekida, dok niti petlje i dalje drži `Rc<BareDriver>`.

### Upravitelj

- `new` / `new_on`: stvara upravitelj i ručku za probuđenje prema `DriverCfg`, logička jezgra zadano je nula.
- `with_shared_hook`: stvara upravitelj s podijeljenim hookom, olakšavajući pločnoj strani zadržavanje ulaza za prekid.
- `now_ns`: čita pločni monoton sat, istovremeno zadovoljava `Clock`.
- `flush_submit`: premješta privremene opisnike u dopremivi red slanja; kad je `submit_all` lažno, premješta najviše 32 po putu.
- `drain_blk_submit_li` / `drain_net_submit_li`: izvlači opisnike po kategoriji uređaja, vraća broj upisanih stavki.
- `submit_wait`: najprije se izvrši prijava, a zatim se isprazne oba prstena dovršetka; ako nema dovršetka, prema isteku vremena ulazi se u `wfi`, a buđenje prekidom između jezgri vraća nulu.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: brojevi utora u obradi, zastarjelih dovršetaka, siročadi koju dovršenje oslobodi nakon otkazivanja, privremeno pohranjenih deskriptora i deskriptora koji čekaju preuzimanje.
- `local_wake`: vraća `BareWake` koji pokazuje na ovu petlju.
- `BareQueue` razlikuje blokovske i mrežne redove za predaju; `slot_leak_cnt` izvješćuje o utorima koji nisu vraćeni pri uništenju drivera, za provjeru curenja u testovima na razini ploče.

### Platforma i topologija

- `BarePlatform<H>` implementira `Platform`: `probe_topo` vraća `BareTopo` s jednim jezgrom, `new_driver` gradi hook s `H::default()`; ploče koje trebaju parametre u vrijeme rada koriste izravno `BareDriver::new_on`.
- `BareTopo::new` (i `Default`) konstruira jednojezgrenu homogenu topologiju performansi, `with_cpu_li` prihvaća tablicu procesora koju donosi ploča; `pin_current` bilježi trenutnu jezgru, `pin_verify` provjerava zapis.
- `BareWake` implementira `RemoteWake`: `wake` povećava oznaku buđenja i pokreće prekid između jezgri; `wake_from_core` samo postavlja oznaku čekanja na obradu ako je izvorno jezgro ujedno i vlasničko jezgro, bez pokretanja prekida.

### Datotečni sustav

Kad je `fs` aktiviran, implementira se `FsDriver`, vrsta ručke je `BareFile`, `Cap::direct_io` je istinito.

- Otvorivanje, čitanje, pisanje, sinhronizacija, prilagodba duljine, predodjela, preporuka pristupa i zatvaranje idu kroz red slanja bloka; spremišta i putanje zadržava zadatak do završetka.
- `file_stat` i `fs_stat` kopiraju `FileStat` koji uređaj upiše iz spremišta rezultata slot-a; spremište rezultata je fiksno 128 bajtova.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` i `fs_sync_dir` vraćaju samo stanje.
- `fs_read_dir` vraća `Unsupported`: zapisi direktorija nose varijabilne duljine imena datoteka, ABI s fiksnom duljinom opisnika to ne može izraziti, ploča treba svoj format zapisa.

### Mreža

Kad je `net` aktiviran, implementira se `NetDriver`.

- `sock_open` dodjeljuje broj utičnice i dostavlja upravljački opisnik u mrežni red slanja, bitovi opcija vidi u modulu `op`; `sock_adopt` pretvara nevezanu ručku u `BareSock` u vlasništvu petlje.
- `buf_pool_new` vraća `BareBufPool`, bilježi broj blokova i broj bajtova po bloku; odbija kad je broj blokova ili bajtova po bloku nula. `ManagedBuf` je `Vec<u8>`.
- `sock_close` ide kroz mrežni prsten završetka, nakon završetka vraća ručku.

### Nadzor

Kad je `watch` aktiviran, implementira se `WatchDriver`.

- `dir_watch_open` čuva putanju i bitove filtriranja, odbija prazan filter; ploča na niti petlje dobi promjenu direktorija pozove `inject_dir_event`, upravitelj zabilježi događaj i probudi odgovarajući zadatak.
- Ručka nadzora pri uništenju briše svoje događaje i čekače; čak i bez eksplicitnog `dir_watch_close` ništa se ne zadržava.
- Svaki poziv `dir_watch_next` jednokratno preuzme sve događaje za taj nadzor; isti nadzor mogu istovremeno čekati više zadataka, svaki se čekanje neovisno registrira, a poništavanje uklanja samo sebe bez ostataka događaja.
- `dir_watch_close` je idempotentno, događaji nakon zatvaranja se odbacuju, kasnija čekanja vraćaju `Closed`.
- `proc_wait_exit` i `raw_fd_wait` koriste mrežni prsten dovršetka te dekodiraju, redom, status izlaska i oznaku spremnosti; rukohvat za praćenje izvornih deskriptora jest `BareRawHandle`. Kada se podproces završi, ploča šalje dovršetak `PROC_WAIT` u mrežni prsten, bez grane koja bi sinkronizirano provjeravala.

### Domaenski hookovi

Domenski hookovi svi se čuvaju u driveru u obliku `&'static dyn` i postavljaju se pomoću `set_*_hook`. Nepostavljeni hookovi uzrokuju da odgovarajući poziv vrati `Unsupported`, `IoDriver::cap()` će očistiti odgovarajući bit; konstanta `CAP` i dalje odražava značajke u vrijeme kompilacije. `BareNullHook` je potpuno prazna implementacija platformskih hookova, za testove i podizanje ploče koja još nije povezana sa sklopovljem.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` i `volume_info` podržavaju `FsBulkDirDriver`; `mount_list` osigurava početnu snimku za nadzor montiranja. Zapisi direktorija izravno proizvodi sloj samo za čitanje zapisa na ploči, ne prolaze kroz blokovske opisnike.
- `MountWatchDriver`（`watch`）：`mount_watch_open` pri prvom otvaranju koristi kuke za zasijavanje početne snimke; ploče koriste `inject_mount_event` za prijavu vrućeg ubacivanja, pokretač ažurira snimku i budi sva čeka zadataka, isti nadzor podržava više istovremenih čekanja. Kada nakupina kod jednog nadzora prijeđe 8 stavki, sklapa se u jedan `Overflow`, pozivač bi trebao ponovno pročitati `mount_list`. Ručka nosi oznaku vlasnika, proslijeđenje drugom pokretaču vraća `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` iz skupa rezerviranih fizičkih stranica vraća osnovu izravnog preslikavanja i fizičku ručku; driver provjerava poravnanje i duljinu, a `BareShmRegion` pri uništenju preko `shm_free` vraća kvotu. Zadano poravnanje je 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` podržava do 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` preko `shm_adopt` preuzima već prenesenu regiju, a zadano vraća `Unsupported`.
- `BareProcHook` (`proc`): `spawn` vraća pid i rukohvate cijevi standardnih tokova, a `signal` šalje `ProcSignal`; kada se podproces završi, ploča šalje dovršetak `PROC_WAIT` u mrežni prsten, koji `proc_wait_exit` dekodira kao `ProcExitStatus`.
- `BareConsoleHook`（`tty`）：`info` vraća `TtyInfo`, `set_raw` vraća prethodno sirovo stanje; `BareRawGuard` pri razgradnji precizno vraća to stanje, sigurno za ugnježđivanje. Ploče koriste `inject_tty_event` za prijavu pritiska tipke, tipke za prekid ili promjene veličine prozora, `tty_next_event` budi sva čeka zadataka, isti konzola podržava više istovremenih čekanja; gornja granica po događaju iznosi `BARE_TTY_EVENT_MAX`, vrste događaja su `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): program za obradu prekida samo postavlja atomski bitmap, a `take_pending` ga ispražnjuje na cikličnom jezgru; upravljački program svaki signal zaključava na rukohvatu koji ga je zatražio i budi zadatak, pri čemu se ponavljanja signala spajaju. `inject_signal` služi cikličkom vlaknu za izravno slanje signala. Rukohvat za praćenje također provjerava vlasništvo, a vanjski rukohvati vraćaju `InvalidInput`.

## ABI opisnika

`BareSubmitItem` je opisnik s 12 polja `#[repr(C)]` (uključujući eksplicitno polje za punjenje `_pad`), `slot_key` nula znači samo upravljanje bez opoziva završetka. Modul `op` daje stabilne operativne kodove:

- Operacije datotečnih sustava od 1 do 16, mrežne operacije 32 i 33, operacije nadzora 48 i 49.
- `flag` nosi opcije otvaranja, razinu sinhronizacije, preporuku pristupa ili smjer spremnosti; `handle` je ručka datoteke, utičnice, nadzora ili procesa; `off` uz `arg0` i `arg1` nose odsjeki i dodatne skalare; `addr` i `len` opisuju ulaz, `out_addr` i `out_len` opisuju izlaz fiksne duljine.

`BareDoneItem` je zapisa od 16 bajtova `#[repr(C)]`: `slot_key` ukazuje natrag na slot, `res` je broj bajtova, ručka ili negativno stanje, `flag` je oznaka spremnosti ili završetka. Negativno stanje preslikava se na `IoError`, izvorni kôd se čuva.

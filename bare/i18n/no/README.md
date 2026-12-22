# hio_bare

Bare-metal- og unikernel-backend for hio. Den erstatter operativsystemanrop med en `BarePlatHook` levert av brikkekoden: monotont klokke, `wfi`-langsøvn og interkjerneavbrudd, samt to ferdighetsringer for blokkenheter og nettverkskort. Kapasiteter innen volum-oppnumrerer, monteringsovervåking, delt minne, oppgaveisolering, konsoll og signaler kobles inn via pluggbare domenehaker, uten at alle enhetene skal stappes inn i samme grensesnitt.

Driveren avhenger kun av `core` og `alloc`, og kan kompileres direkte på `target_os = "none"`. Innsending styres fortsatt av løkkjøretråden: kjernen henter deskriptorer fra innsendingskøen og programmerer enheten; når enheten er ferdig, fylles en `BareDoneItem` tilbake i hookens fullføringsring. Hooken utfører kun interrupt-sidige operasjoner uten allokering eller blokkerende lås. Områdehooker kjøres synkront på eierkjernen, kan kort tid holde en platenivålås, men må ikke blokkere eller gå i dvale.

## Kjernetrakk

- To innsendingsringer og to fullføringsringer: blokkinnretning og nettverksforespørsler køes hver for seg, platenivåkoden henter deskriptorer per kø, og interrupt-siden fyller tilbake fullføringer per slotnøkkel.
- Slottabell som vokser etter behov: driveren forbeholder ingen slotter ved oppstart; kapasiteten vokser side for side med første skrift opptil `sq_cap`-grensen, og slotadressen holder seg stabil gjennom hele deskriptorens levetid.
- Epokebeskyttelse mot gjenbruk: når en slot frigjøres, inkrementeres epooken; en for sen fullføring etter oppsigelse av en oppgave blir regnet som foreldet pga. epokefeilmatch og rammer ikke en gjenvunnet slot.
- Vekking uten tap: vekkekoden og fullføringsantallet presses inn i en `AtomicU64`, slik at varslingen tas i besittelse og generasjonen økes med én CAS-operasjon; før søvn kontrolleres dette i samme kritiske sektor, og lange ventetider bruker `wfi` kombinert med interkjerneavbrudd.
- Orthogonale trekk: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` er hver for seg uavhengig; alle er deaktivert som standard og kan kombineres fritt for kompileringsmål `aarch64-unknown-none` og `x86_64-unknown-none`.
- Pluggbare domènehaker: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` monteres via `BareDriver::set_*_hook`; når en hake mangler, returnerer den tilsvarende evnen `Unsupported`, og `cap()` deaktiverer også evnen.
- Håndtakstidssjekk: monteringsovervåknings- og signalovervåkningshåndtak bærer en eieridentifikator; overleveres de til en annen driver returneres `InvalidInput`, og uirrelevante slotter opereres ikke feilaktig på.
- Uten avhengighet av standardbiblioteket: driverinterne feil implementerer `Display` manuelt og konverteres til `hio_trait::IoError`, der enhetens opprinnelige statuskode beholdes; domenhengsler returnerer direkte `IoResult`, og det offentlige grensesnittet avslører ikke interne feilenumerasjoner.

## Funksjonsporter

| Funksjonsnavn   | Aktiverer også     | Nye funksjoner                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Standard tom   | Ingen           | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`, `BareFile`, `FsBulkDirDriver` og `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm`    | Ingen           | `ShmDriver`, `BareShmRegion`, `BareShmHook` og justeringskonstanter                    |
| `proc`   | Ingen           | `ProcSpawnDriver`, `BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`, `BareRawGuard`, `BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`, `BareSignal`, `BareSignalHook`                            |

`hio_slab` introduseres bare i slices som trenger en gjenbrukbar slot-tabell; `shm` og `proc` dekkes helt av domenekroker og trekker ikke inn denne avhengigheten.

## Filstruktur

| Fil                     | Innhold                                                              |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Moduleksport og offentlig grensesnitt.                               |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` og den portabla `BareNullHook`.      |
| `src/driver/`            | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, beskrivelseskøer og slot-tabell som vokser etter behov. |
| `src/future.rs`          | Operasjonsoppgaver som venter på fullføring: tilstand, fastlangde resultat, lesebuff og skrивebuff. |
| `src/error.rs`           | Intern feilklassifisering og dekodning av fullføringsstatus.        |
| `src/event_queue.rs`     | Felles hendelsesrø for montering, kataloger og konsoll.             |
| `src/op.rs`              | Deskriptor operasjonskoder, alternativbiter og fullføringsflagg.    |
| `src/fs.rs`              | Implementasjon av `FsDriver` og `BareFile`.                          |
| `src/fs_bulk.rs`         | Implementasjon av `FsBulkDirDriver`: partiest kataloger og voluminfo.|
| `src/net.rs`             | Implementasjon av `NetDriver`, `BareSock`, `BareUnboundSock` og `BareBufPool`. |
| `src/watch.rs`           | Implementasjon av `WatchDriver`, `BareDirWatch` og kataloghendelsesrø. |
| `src/mount.rs`           | Implementasjon av `MountWatchDriver`, `BareMountWatch` og hot-swap-hendelsesrø. |
| `src/shm.rs`             | Implementasjon av `ShmDriver` og `BareShmRegion`.                    |
| `src/proc.rs`            | Implementasjon av `ProcSpawnDriver` og avslutningsstatusforespørsel. |
| `src/tty.rs`             | Implementasjon av `TtyDriver`, `BareRawGuard` og konsollhendelsesrø. |
| `src/signal.rs`          | Implementasjon av `SignalDriver`, `BareSignal` og interrupte-bitmasklevering. |
| `tests/bare_sim.rs`      | Deterministisk simulering: fullføringsinjeksjon, intercore-interrupsjoner, tidsutløp og oppsigelse. |
| `tests/bare_ext_sim.rs`  | Områdehooksimulering: volumopptelling, montering, delt side, prosess, konsoll og signaler. |

## Bruk og grensesnitt

Platenivåkoden implementerer først hooken, og overleverer deretter driveren til løkkjøretråden:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Platenivåhook-skelett: hver metode leser eller driver tilsvarende maskinvare.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Les platenivåtimer
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Valider våknepoke på nytt, deretter wfi eller hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Utløse intercore-interrupsjon
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Flytt ventende blokkfullføringer til out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Flytt ventende nettverksfullføringer til out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Løkkjøretråden svisker først midlertidige deskriptorer, programmerer enheten med dem, og venter deretter på fullføring eller intercore-våkning.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programmer blokkinnretningen med item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` aksepterer `Arc<dyn BarePlatHook>`; platenivåkoden kan beholde et håndtak til den samme hooken for interrupte-injeksjon, mens løkkjøretråden fortsetter å eie en `Rc<BareDriver>`.

### Driver

- `new` / `new_on`: oppretter driver og våkningshåndtak iht. `DriverCfg`; logisk prosessor er null som standard.
- `with_shared_hook`: oppretter driveren med en delt hook, slik at platenivåsiden kan beholde en interrupteinngang.
- `now_ns`: leser platenivåens monotone klokketimer, tilfredsstiller samtidig `Clock`.
- `flush_submit`: flytter midlertidige deskriptorer til den tilgjengelige innsendingskøen; når `submit_all` er falsk flyttes maksimalt 32 per gang.
- `drain_blk_submit_li` / `drain_net_submit_li`: henter ut deskriptorer per enhetklasse, returnerer antall skrevne poster.
- `submit_wait`: sender først inn, deretter tømmer de to ferdighetsringene; ved ingen fullføring innen utløpet går den inn i `wfi`, og vekkes den av et interkjerneavbrudd returneres null.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: antall slots underveis, utdaterte fullføringer, foreldreløse frigitt av fullføring etter kansellering, mellomlagrede beskrivelser og beskrivelser som venter på henting.
- `local_wake`: returnerer en `BareWake` som peker på denne løkkjøringen.
- `BareQueue` skiller mellom innsendingskøer for blokkenheter og nettverk; `slot_leak_cnt` rapporterer slots som ennå ikke er returnert når driveren destrueres, for at brettnivåtester kan kontrollere lekkasjer.

### Plattform og topologi

- `BarePlatform<H>` implementerer `Platform`: `probe_topo` returnerer en enkjernet `BareTopo`, `new_driver` konstruerer hooken med `H::default()`; plater som trenger kjørstidsparametere bruker `BareDriver::new_on` direkte.
- `BareTopo::new` (og `Default`) konstruerer en enkjerners homogen ytelsestopologi, `with_cpu_li` godtar prosessortabellen som følger med brettet; `pin_current` registrerer gjeldende kjerne, `pin_verify` verifiserer registreringen.
- `BareWake` implementerer `RemoteWake`: `wake` øker vekkekoden og utløser et interkjerneavbrudd; `wake_from_core` setter bare et ventende-behandlingsmerke når kildekjernen er den samme som eierkjernen, og utløser ikke avbrudd.

### Filsystem

Med `fs` aktivert implementeres `FsDriver`; håndtakstypen er `BareFile`, og `Cap::direct_io` er sann.

- Åpne, lese, skrive, synkronisere, endre lengde, forallokere, tilgangsråd og lukke går alle gjennom blokkinnsendingskøen; buffere og stier beholdes av oppgaven til fullføring.
- `file_stat` og `fs_stat` kopierer den skrevne `FileStat` fra enheten ut av slotresultatbufferen; resultatbufferen er fast 128 byte.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` og `fs_sync_dir` fyller kun tilbake status.
- `fs_read_dir` returnerer `Unsupported`: katalogposter har variabelt lange filnavn som fastlangde deskriptor-ABI ikke kan uttrykke; platen må ha eget postformat.

### Nettverk

Med `net` aktivert implementeres `NetDriver`.

- `sock_open` fordeler sokkelnumre og leverer kontrollerende deskriptorer til nettverksinnsendingskøen; alternativbiter finnes i `op`-modulen. `sock_adopt` konverterer et ubundet håndtak til en løkkeeiet `BareSock`.
- `buf_pool_new` returnerer en `BareBufPool`, registrerer antall blokker og antall byte per blokk; null antall blokker eller null byte per blokk avvises. `ManagedBuf` er `Vec<u8>`.
- `sock_close` går gjennom nettverksfullføringsringen; håndtaket leveres tilbake etter fullføring.

### Overvåking

Med `watch` aktivert implementeres `WatchDriver`.

- `dir_watch_open` lagrer sti og filterbiter, avviser tomt filter; når platen henter katalogendringer i løkkjøretråden kalles `inject_dir_event`, driveren lårer hendelsen og vekker den tilsvarende oppgaven.
- Ved destruksjon av overvåkingshåndtaket ryddes egne hendelser og ventere; selv uten eksplisitt `dir_watch_close` blir ingenting stående.
- `dir_watch_next` henter alle hendelser for et enkelt overvåkingsobjekt i én kall; samme overvåkingsobjekt kan ventes av flere oppgaver samtidig, hver venteregistrering er uavhengig, og kansellering fjerner kun seg selv uten å etterlate gjenværende hendelser.
- `dir_watch_close` er idempotent; hendelser etter stenging forkastes, og påfølgende venting returnerer `Closed`.
- `proc_wait_exit` og `raw_fd_wait` bruker nettverksferdighetsringen og dekodder henholdsvis avslutningsstatus og klarhetsmerke; håndtaket for rå-deskriptor-overvåking er `BareRawHandle`. Når en underprosess avsluttes, sender brikken en `PROC_WAIT`-fullføring til nettverksringen, uten noen synkroniseringskontroll-gren.

### Områdehooker

Domenekroker lagres alle som `&'static dyn` i driveren og monteres med `set_*_hook`. Kroker som ikke er montert, gjør at tilsvarende kall returnerer `Unsupported`, og `IoDriver::cap()` fjerner den tilsvarende biten; `CAP`-konstanten gjenspeiler fortsatt kompileringstidsfunksjonene. `BareNullHook` er en helt tom implementasjon av plattformkrokene, beregnet for tester og brettnivåoppstart som ennå ikke er koblet til maskinvare.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` og `volume_info` underbygger `FsBulkDirDriver`; `mount_list` leverer en startsnapshot for monteringsovervåking. Katalogposter produseres direkte av platenivåets skrivebeskyttede volumlag, ikke via blokkdeskriptorer.
- `MountWatchDriver` (`watch`): `mount_watch_open` sår inn et snapshot via hooker ved første åpning; brettdelen rapporterer hotplug via `inject_mount_event`, driveren oppdaterer snapshotet og vekker alle ventende oppgaver, samme overvåkingsobjekt støtter flere samtidige ventere. Når antall påventende hendelser for et enkelt overvåkingsobjekt overstiger 8, foldes de til én `Overflow`, kalleren bør på nytt lese `mount_list`. Håndteret bærer en eieridentifikator, og overlevering til en annen driver returnerer `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` returnerer direkteavbildet baseadresse og fysisk håndtak fra et reservert fysisk sidepool; driveren verifiserer justering og lengde, og `BareShmRegion` returnerer kvoten via `shm_free` ved destruksjon. Standardjustering er 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` støtter opptil 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` overtar en allerede overført region via `shm_adopt`, og returnerer som standard `Unsupported`.
- `BareProcHook`（`proc`）: `spawn` returnerer pid og håndtak til rørene for standardstrømmene, `signal` sender en `ProcSignal`; når en underprosess avsluttes sender brikken en `PROC_WAIT`-fullføring til nettverksringen, som `proc_wait_exit` dekodder som `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` returnerer `TtyInfo`, `set_raw` returnerer den opprinnelige tilstanden før skifte; `BareRawGuard` gjenoppretter nøyaktig denne tilstanden ved destruksjon, og kan trygt nesles. Brettdelen rapporterer tastetrykk, avbruttast eller endring av vindusstørrelse via `inject_tty_event`, `tty_next_event` vekker alle ventende oppgaver, samme konsoll støtter flere samtidige ventere; maksimum antall hendelser per runde er `BARE_TTY_EVENT_MAX`, hendelsetyper er `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook`（`signal`）: avbruddshåndtereren setter bare biter i et atomært bitkart, `take_pending` tømmer på loop-kjernen; driveren låser hvert signal til overvåkningen som ba om det og vekker oppgaven, gjentatte signaler slås sammen. `inject_signal` brukes av loop-tråden til å sende signaler direkte. Overvåkningshåndtaket kontrollerer også eierskap; eksterne håndtak returnerer `InvalidInput`.

## Deskriptor-ABI

`BareSubmitItem` er en `#[repr(C)]`-deskriptor med 12 felter (inkludert eksplisitt `_pad`-utfyllingsfelt); `slot_key` null betyr kun kontroll, ingen fullføringsinnsamling. `op`-modulen gir stabile operasjonskoder:

- Filoperasjoner 1 til 16, nettverksoperasjoner 32 og 33, overvåkingsoperasjoner 48 og 49.
- `flag` bærer åpningsalternativer, synkroniseringsnivå, tilgangsråd eller klarretning; `handle` er fil-, sokkel-, overvåkings- eller prosesshåndtak; `off` og `arg0`, `arg1` bærer forskyvning og tilleggs-skalare; `addr` og `len` beskriver inndata, `out_addr` og `out_len` beskriver fastlangde utdata.

`BareDoneItem` er en `#[repr(C)]` 16-byte post: `slot_key` peker tilbake til sloten, `res` er antall byte, håndtak eller negativ status, og `flag` er klar- eller avslutningsflagg. Negativ status kartlegges til `IoError` med bevart råkode.

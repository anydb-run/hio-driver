# hio_bare

Baremetal- og unikernel-backendar for hio. Han erstattar operativsystemkall med ein `BarePlatHook` som leverast av brikkekoden: monoton klokke, langvarig `wfi`-søvn og interkjerneavbrot, i tillegg til to fullføringsringar for blokkeiningar og nettverkskort. Evner innan oppramsing av volum, overvaking av montering, delt minne, oppgåveisolasjon, konsoll og signal blir kopla inn via utskiftbare domenekrokar, utan at alle einingane treng stappast inn i same grensesnitt.

Drivverket avheng berre av `core` og `alloc`, og kan kompilerast direkte på `target_os = "none"`. Innsending er framleis styrt av lupp-tråden: ved kjøring henta utforskrivarar frå innsendingskoen og programmera drivverket, og etter at drivverket er ferdig vert `BareDoneItem` skrive tilbake i fullføringsringen til hokken. Hoken gjer berre interrupt-sides operasjonar utan allokering og utan blokkerande lås. Domenehokkar køyrer synkront på eigarkjernen, kan halde ei plate-lås i kort tid, men må ikkje blokkere eller sove.

## Kjerneeigenskapar

- To innsendingsrings og to fullføringsrings: blokkdrivverk- og nettforespurnader køyr i eigne køar, platekoden hentar utforskrivarar frå køen, og interrupt-sida fyller tilbake fullføring etter sluttanacøkkel.
- Vekslingsbasert slot-tabell: drivverket reserverer ingen slot ved oppstart, kapasiteten aukar side for side med fyrste skriving inntil `sq_cap`-tak, og slottetadresa er stabil heile utforskrivarar sine levetid.
- Serietalet mot gjenbruk: ved frisetaking av slot aukar serietalet, seint komne fullføringar etter oppgåve-avbrot blir telde som utdaterte fordi serietalet ikkje stemmer, og treffar ikkje gjenbrukte slot.
- Vekking utan tap: vekkingstala og fullføringsteljarane blir lagde i ein `AtomicU64`, slik at ei enkelt CAS-operasjon kan ta imot varselet og føre generasjonen vidare. Før søvn blir det utført ei kontroll i same kritiske område, medan langvarig venting blir handsama med `wfi` og interkjerneavbrot.
- Ortogonal eigenskapar: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` er kvar for seg; alle er av som standard, og kan kombinerast fritt ved kompilering til `aarch64-unknown-none` og `x86_64-unknown-none`.
- Pluggbare fagkrok: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` monterast via `BareDriver::set_*_hook`; når ein krok manglar, gjev tilsvarande evne `Unsupported`, og `cap()` slår også av evna.
- Handtak-tilhøyring: monterings- og signal-lyttarhandtak bær ein eigaridentifisering, overgjeve til anna drivverk gir `InvalidInput`, og unngår feiloperasjonar på uavhengige slot.
- Ingen avheng av standardbiblioteket: indre drivarfeil handskriver ein `Display`-implementasjon og konverterer til `hio_trait::IoError`, og bevarer den opphavlege statuskoden frå eininga; fagfeltshakar returnerer `IoResult` direkte, og det offentlege grensesnittet openber ikkje indre feilenum.

## Funksjonsportar

| Funksjonsnamn   | Blir slått på saman med | Nye evner                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Standard tom   | Ingen           | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`, `BareFile`, `FsBulkDirDriver` og `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm`    | Ingen           | `ShmDriver`, `BareShmRegion`, `BareShmHook` og justeringskonstantar                    |
| `proc`   | Ingen           | `ProcSpawnDriver`, `BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`, `BareRawGuard`, `BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`, `BareSignal`, `BareSignalHook`                            |

`hio_slab` blir berre teke inn i dei slice-ane som treng ein gjenbrukbar slot-tabell; `shm` og `proc` blir heilt handterte av domenekrokar og dreg ikkje inn denne avhengigheita.

## Fyllaging

| Fil                      | Innhald                                                            |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Moduleksport og opne grensesnitt.                                  |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` og portabel `BareNullHook`.         |
| `src/driver/`            | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, deskriptorkø og ein slottabell som veks etter behov. |
| `src/future.rs`          | Oppgåve som ventar på fullføring: status, fastlengd resultat, les- og skrivebuffar. |
| `src/error.rs`           | Interne feilklassifiseringar og fullføringsstatus-dekoding.       |
| `src/event_queue.rs`     | Hendingako som delast mellom montering, katalogar og konsoll.     |
| `src/op.rs`              | Utforskrivar-operasjonskodar, valbitar og fullføringsflagg.       |
| `src/fs.rs`              | `FsDriver`-implementasjon og `BareFile`.                          |
| `src/fs_bulk.rs`         | `FsBulkDirDriver`-implementasjon: bulk-katalogar og volümdata.     |
| `src/net.rs`             | `NetDriver`-implementasjon, `BareSock`, `BareUnboundSock` og `BareBufPool`. |
| `src/watch.rs`           | `WatchDriver`-implementasjon, `BareDirWatch` og katalog-hendingoko.|
| `src/mount.rs`           | `MountWatchDriver`-implementasjon, `BareMountWatch` og hotplug-hendingako. |
| `src/shm.rs`             | `ShmDriver`-implementasjon og `BareShmRegion`.                     |
| `src/proc.rs`            | `ProcSpawnDriver`-implementasjon og avslutningsstatus-spuring.     |
| `src/tty.rs`             | `TtyDriver`-implementasjon, `BareRawGuard` og konsoll-hendingako. |
| `src/signal.rs`          | `SignalDriver`-implementasjon, `BareSignal` og interrupt-bitmap-levering. |
| `tests/bare_sim.rs`      | Deterministisk simulering: fullføringsinnspjæting, inter-kjerne-interrupt, tidsutgong og avbrot. |
| `tests/bare_ext_sim.rs`  | Domenehokk-simulering: volümopptal, montering, delte sider, oppgåver, konsoll og signal. |

## Bruk og grensesnitt

Platekoden implementerer fyrst hokken, og overgjev deretter drivverket til lupp-tråden:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Platehokk-skjlett: kvar metode les eller driv tilhørande hardware.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Les plate-tidaramaren
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Gjenkontrollér vakkingsserietalet, deretter wfi eller hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Utløys inter-kjerne-interrupt
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Flyt ventande blokk-fullføringar til out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Flyt ventande nett-fullføringar til out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Lupp-tråden først spolar ut midlaga utforskrivarar, programmerar drivverket med dei, så ventar på fullføring eller kryss-kjerne-vakking.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programmer blokkdrivverket med item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` tek imot `Arc<dyn BarePlatHook>`, platekoden kan halde på handtalet til same hokk for interrupt-innsprøytjing, medan lupp-tråden framleis held `Rc<BareDriver>`.

### Drivverk

- `new` / `new_on`: skaper drivverk og vakkingshandtak etter `DriverCfg`, logiske prosessarar standarder på null.
- `with_shared_hook`: skaper drivverk med delt hokk, slik at platesida kan halde ein interrupt-ingang.
- `now_ns`: les plate monotone klokka, og oppfyller samstundes `Clock`.
- `flush_submit`: flyt midlagde utforskrivarar til tilgjengeleg innsendingsko; når `submit_all` er fals flytast i det maks 32 per gong.
- `drain_blk_submit_li` / `drain_net_submit_li`: tek ut utforskrivarar etter drivverkstype, returnerer talet på skrivne poster.
- `submit_wait`: Først blir oppgåva send inn, deretter blir dei to fullføringsringane tømde. Dersom ingenting er fullført, går funksjonen inn i `wfi` ved utløp; blir han vekt av eit interkjerneavbrot, returnerer han null.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: teljingar for slotar under arbeid, utdaterte fullføringar, foreldrelause som blir frigjorde av fullføringa etter avbryting, mellomlagra deskriptorar og deskriptorar som ventar på å bli henta.
- `local_wake`: returnerer ein `BareWake` som peikar til denne luppen.
- `BareQueue` skil mellom innsendingskøar for blokkeiningar og nett; `slot_leak_cnt` rapporterer slotar som framleis ikkje er leverte attende når drivaren blir destruert, slik at kortnivåtestar kan kontrollere lekkasjar.

### Plattform og topologi

- `BarePlatform<H>` implementerer `Platform`: `probe_topo` returnerer enkjerna `BareTopo`, `new_driver` bygger hokk med `H::default()`; plater som treng kjørtidsparametrar bruker `BareDriver::new_on` direkte.
- `BareTopo::new` (og `Default`) konstruerer ein einkjerna homogen ytingstopologi, `with_cpu_li` tek imot prosessortabellen som kortet har med seg; `pin_current` registrerer den gjeldande kjerna, `pin_verify` kontrollerer registreringa.
- `BareWake` implementerer `RemoteWake`: `wake` aukar vekkingstalet og utløyser eit interkjerneavbrot; `wake_from_core` set berre eit ventande-teikn når kjernen som sender vekkinga, òg er eigarkjernen, og utløyser ikkje noko avbrot.

### Filsystem

Med `fs` aktivert implementerast `FsDriver`, handtaktypen er `BareFile`, og `Cap::direct_io` er sann.

- Opne, les, skriv, synk, lengdjustering, forhandsallokering, tilgangsforeslaging og stenging går alle gjennom blokk-innsendingskoen; buffar og stiar held oppgåven inntil fullføring.
- `file_stat` og `fs_stat` kopierer drivverks `FileStat`-respons ut frå slot-resultatbuffa; resultatbuffa er fastsett til 128 byte.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` og `fs_sync_dir` fyller berre tilbake status.
- `fs_read_dir` returnerer `Unsupported`: katalogposter har variabelengd filnamn, fastlengd UTFORSKRIVAR-ABI kan ikkje uttrykkje dette, plater treng eigen postformat.

### Net

Med `net` aktivert implementerast `NetDriver`.

- `sock_open` tildelegjer sokkel-númer og sender kontroll-utforskrivarar til nett-innsendingskoen, valbitar finn ein i `op`-modulen; `sock_adopt` gjer eit ubunde handtak om til luppen eigd `BareSock`.
- `buf_pool_new` returnerer `BareBufPool`, noterar blokketall og byte per blokk; null blokker eller null byte per blokk blir avvist. `ManagedBuf` er `Vec<u8>`.
- `sock_close` går gjennom nett-fullføringsringen, handtak vert overgjeve tilbake etter fullføring.

### Lyttar

Med `watch` aktivert implementerast `WatchDriver`.

- `dir_watch_open` lagrar sti og filtreringsbitar, avviker tom filtrering; når plata hentar katalogendringar på lupp-tråden kallar ein `inject_dir_event`, drivverket ligger hendinga og vekkar tilhørande oppgåve.
- Når lyttarhandtak dekonstruerast, reingjer ein eigne hendingar og ventande, og inga rest blir igjen utan eksplisitt `dir_watch_close`.
- `dir_watch_next` hentar alle hendingar for denne overvakinga på eitt slag; same overvaking kan ventast på av fleire oppgåver samstundes, kvar vent er uavhengig registrert, avbrot fjernar berre seg sjølv utan å la att hendingar.
- `dir_watch_close` er idempotent, hendingar etter stenging kastast vekk, seinare vent gjev `Closed`.
- `proc_wait_exit` og `raw_fd_wait` nyttar nettverksfullføringsringen og avkodar høvesvis avslutningsstatus og klarheitsmerke. Handtaket for overvaking av rådeskrivaren er `BareRawHandle`. Når ein underprosess avsluttast, sender brikka ei `PROC_WAIT`-fullføring til nettverksringen, utan greiner som utfører synkron spurning.

### Domenehokkar

Domenekrokar blir alle lagra i drivaren som `&'static dyn` og monterte med `set_*_hook`. Krokar som ikkje er monterte, gjer at det tilsvarande kallet returnerer `Unsupported`, og `IoDriver::cap()` nullar den tilsvarande biten; `CAP`-konstanten speglar framleis kompileringstidseigenskapane. `BareNullHook` er ein heilt tom implementasjon av plattformkrokane, til bruk for testar og kortnivåoppstart som enno ikkje er kopla til maskinvare.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` og `volume_info` understøtter `FsBulkDirDriver`; `mount_list` gjer initialt snapskot for monteringslyttaren. Katalogposter produserast direkte av plates ber-aleen volüm-lag, ikkje via blokk-UTFORSKRIVAR.
- `MountWatchDriver` (`watch`): `mount_watch_open` sår inn eit snapshot med hook ved fyrste opning; plata rapporterer hot-plugging med `inject_mount_event`, driveren oppdaterar snapshot og vekjar opp alle ventande oppgåver, same overvaking støtter fleire samtidige vent. Når eit einskilt overvakingsobjekt har fleire enn 8 stautte hendingar, foldast det til eitt `Overflow`, kallarparten bør gjenta lese `mount_list`. Håndtaket bærer eigaridentifikator, overlevering til andre drivarar gjev `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` returnerer direkte mappa basisadresse og fysisk handtak frå ein reservert fysisk sidepool; drivaren kontrollerer justering og lengd, og `BareShmRegion` leverer attende kvoten via `shm_free` når han blir destruert. Standardjustering er 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` støttar opptil 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` tek over eit allereie overført område via `shm_adopt`, og returnerer `Unsupported` som standard.
- `BareProcHook` (`proc`): `spawn` returnerer pid og handtak til røyr for standardstraumane, medan `signal` sender `ProcSignal`. Når ein underprosess avsluttast, sender brikka ei `PROC_WAIT`-fullføring til nettverksringen, som `proc_wait_exit` avkodar som `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` gjev `TtyInfo`, `set_raw` gjev den opphavlege råtilstanden før skifte; `BareRawGuard` gjenoppretter nøyaktig denne tilstanden ved destruksjon, kan trygt nestes. Plata rapporterer tastetrykk, avbrotstaste eller endring av vindusstorleik med `inject_tty_event`, `tty_next_event` vekjar opp alle ventande oppgåver, same konsol støtter fleire samtidige vent; hendingstak per gang er `BARE_TTY_EVENT_MAX`, hendingstypar er `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): Avbrotshandsamarane set berre bitar i eit atomært bitkart, medan `take_pending` tømmer dei på kjerne som køyrer løkka. Drivaren lagrar kvar signaltype hos den overvakinga som har bede om han, og vekkjer oppgåva; gjentekne signal blir slått saman. `inject_signal` kan nyttast av løkketråden til å sende signal direkte. Handtaket for overvakinga kontrollerer òg eigarskapen, og eksterne handtak returnerer `InvalidInput`.

## Utforskrivar ABI

`BareSubmitItem` er ein `#[repr(C)]`-utforskrivar med 12 felt (inkludert eksplisitt `_pad`-felt), `slot_key` på null tyder berre kontroll utan fullføringsinnsamling. `op`-modulen gjev stabile operasjonskodar:

- Filsystemoperasjonar 1 til 16, nettoperasjonar 32 og 33, lyttaroperasjonar 48 og 49.
- `flag` bærer opne-opsjonar, synkroniseringsnivå, tilgangsforeslaging eller klar-retning; `handle` er fil-, sokkel-, lyttar- eller prosesshandtak; `off` og `arg0`, `arg1` bærer offset og ekstra skalarar; `addr` og `len` skildrar inndata, `out_addr` og `out_len` skildrar fastlengd utdata.

`BareDoneItem` er ein `#[repr(C)]`-post på 16 byte: `slot_key` peikar tilbake til slot, `res` er bytetall, handtak eller negativ status, `flag` er klar- eller avslutningsflagg. Negativ status mappast til `IoError`, originalkoden vert bevart.

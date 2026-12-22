# hio_bare

La baremetal-aj kaj unikernel-aj malantaŭaĵoj de hio. Ĝi anstataŭigas operaciumajn alvokojn per `BarePlatHook` provizita de la planka kodo: monotonan horloĝon, longan dormon per `wfi` kaj interkernajn interrompojn, kaj du kompletigajn ringojn por blokaj aparatoj kaj retkartaĵoj. La domajnaj kapabloj de voluma enumerado, montada aŭskultado, kunhava memoro, taska izoliĝo, konzolo kaj signaloj konektatas per enplugileblaj domajnaj hokoj, sen la neceso ŝovigi ĉiujn aparatojn en unu saman interfacon.

La duktero dependas nur de `core` kaj `alloc`, kaj kompilaĵeblas rekte sur `target_os = "none"`. Submetado restas sub la regado de la cikladukto: la ekzekuttempo prenas deskriptorojn el la submet-voĉo kaj programas la ĉejelon; post ĉejela fino, ĝi plenigas `BareDoneItem` en la kompletad-ringon de la haketo; la haketo faras nur senalokiajn, neblokeca-ŝlosilajn operaciojn de la interrupta flanko. Domena haketoj ekzekutas sinkronie sur la posedanta nukleo, povas breve teni placan ŝlosilon, sed ne povas bloki aŭ dormi.

## Ĉefaj trajtoj

- Du submet-ringoj kaj du kompletad-ringoj: blokaj ĉejeloj kaj retaj petoj viciĝas aparte; placa kodaro prenas deskriptorojn laŭ la voĉo; la interrupta flanko plenigas kompletadon laŭ slot-ŝlosiloj.
- Slot-tablo kreskas laŭ bezono: la duktero ne rezervas slotojn ĉe la ekstarto; la kapablo kreskas paĝe post la unua skribo ĝis la `sq_cap`-limo; la slot-adreso restas stabila tra la tuta vivodaŭro de la deskriptoro.
- Generacia kodo kontraŭ reuzo: ĉe slot-liberigo la kodo pliiĝas; malfrua kompletado post taska nuligo, pro nekonformeco de la kodo, kalkuliĝas kiel malnova kompletado kaj ne atingas reuzitan sloton.
- Vekiĝo sen perdo: la vekiĝa kodo kaj la kompletiga nombro estas premataj en unu `AtomicU64`, por per unuopa CAS transpreni la sciigon kaj antaŭenigi la generacion; antaŭ dormo oni verifikas en la sama kritika regiono, kaj por longaj atendoj oni uzas `wfi` kun interkerna interrompo.
- Orthogaj trajtoj: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` estas ĉiuj sendependaj; defaŭte ĉiuj estas malŝaltitaj, kaj ajna kombinaĵo povas esti kompilita por `aarch64-unknown-none` kaj `x86_64-unknown-none`.
- Interŝoveblaj domajnaj kanceroj: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` alĝigitaj per `BareDriver::set_*_hook`; kiam kancero mankas, la koresponda kapableco revenu `Unsupported`, kaj `cap()` laŭe fermon tiun kapablecon.
- Manĝila posed-ekzamenado: mont-observaj kaj signal-observaj manĝiloj portas posedan identigilon; se donitaj al alia duktero, revenas `InvalidInput`, ne miskoraktante nerelatan sloton.
- Sen standarda biblioteka dependeco: enaj eraroj de laŭritro havas mane skribitan `Display`-realigon kaj konvertiĝas al `hio_trait::IoError`, konservante la originajn stat-kodojn de la aparato; domajnaj hokoĵoj rekte revenas `IoResult`, kaj la publikaj interfaĝoj ne malkaŝas enajn erarajn enumojn.

## Trajtpordado

| Trajtonomo   | Kunŝaltas     | Aldonataj kapabloj                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Defaŭlta malplena   | Neniu           | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`, `BareFile`, `FsBulkDirDriver` kaj `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm`    | Neniu           | `ShmDriver`, `BareShmRegion`, `BareShmHook` kaj ĝisrandigaj konstantoj                    |
| `proc`   | Neniu           | `ProcSpawnDriver`, `BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`, `BareRawGuard`, `BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`, `BareSignal`, `BareSignalHook`                            |

`hio_slab` estas enkondukata nur en tranĉaĵoj bezonantaj reuzeblan slototabelon; `shm` kaj `proc` estas plene realigataj per domajnaj hokoj kaj ne entiras ĉi tiun dependaĵon.

## Dosiera disponeco

| Dosiero | enhavo |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs` | Modula eksporto kaj publikaj interfacoj. |
| `src/hook.rs` | `BarePlatHook`, `BareDoneItem` kaj portabla `BareNullHook`. |
| `src/driver/`            | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, priskribilaj vicoj kaj laŭbezone kreskanta slototabelo. |
| `src/future.rs` | Atenda operacia tasko: stato, fiks-longa rezulto, leg-bufro kaj skribo-bufro. |
| `src/error.rs` | Interna erara klasigo kaj kompletad-stata kodigo. |
| `src/event_queue.rs` | Komuna eventa voĉo por montado, dosierujo kaj konsolo. |
| `src/op.rs` | Deskriptoraj oper-kodoj, opcibitoj kaj kompletad-flagbitoj. |
| `src/fs.rs` | `FsDriver`-realigo kaj `BareFile`. |
| `src/fs_bulk.rs` | `FsBulkDirDriver`-realigo: bulkdosierujoj kaj volumaj informoj. |
| `src/net.rs` | `NetDriver`-realigo, `BareSock`, `BareUnboundSock` kaj `BareBufPool`. |
| `src/watch.rs` | `WatchDriver`-realigo, `BareDirWatch` kaj dosieruja eventa voĉo. |
| `src/mount.rs` | `MountWatchDriver`-realigo, `BareMountWatch` kaj varmet-ŝalt-eventa voĉo. |
| `src/shm.rs` | `ShmDriver`-realigo kaj `BareShmRegion`. |
| `src/proc.rs` | `ProcSpawnDriver`-realigo kaj elira stat-konsulto. |
| `src/tty.rs` | `TtyDriver`-realigo, `BareRawGuard` kaj konsola eventa voĉo. |
| `src/signal.rs` | `SignalDriver`-realigo, `BareSignal` kaj interrupt-bitmapa livero. |
| `tests/bare_sim.rs` | Determinisma simulado: kompletad-inmeto, interkernaj interruptadoj, tempolimoj kaj nuligoj. |
| `tests/bare_ext_sim.rs` | Domena haketa simulado: voluma enumerado, montado, komuna paĝo, taskoj, konsolo kaj signaloj. |

## Uzado kaj interfacoj

Placa kodaro unue realas la haketon, poste transdonas la dukteron al la cikladukto:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Placa haketa skeletro: ĉiu metodo legas aŭ pilotas la korespondan ĉejelon.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Legu placan tempomarkilon
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Rekontroli la veki-kodon, poste wfi aŭ hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Provoke interkernan interrupton
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Movu atendantajn blok-komplotojn al out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Movu atendantajn ret-komplotojn al out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // La cikladukto unue elŝvelas provizorajn deskriptorojn, uzas ilin por programi la ĉejelon, poste atendas kompletadon aŭ interkernan vekiĝon.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programu la blok-ĉejelon per item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` akceptas `Arc<dyn BarePlatHook>`; placa kodaro povas konservi saman haketal-manĝilon por interruptad-inmeto, dum la cikladukto daŭre tenas `Rc<BareDriver>`.

### Duktero

- `new` / `new_on`: kreas la dukteron kaj vek-manĝilon laŭ `DriverCfg`; la logika procesoro defaŭte estas nulo.
- `with_shared_hook`: kreas la dukteron per komuna haketo, por ke la placa flanko povu konservi interruptan enirejon.
- `now_ns`: legas la placan monotontan horloĝon, kaj plenumas `Clock`.
- `flush_submit`: transloĝas provizorajn deskriptorojn al alirebla submet-voĉo; se `submit_all` estas malpra, maksimume 32 transloĝas po fojo.
- `drain_blk_submit_li` / `drain_net_submit_li`: forprenas deskriptorojn laŭ ĉejela kategorio, revenas la skribitan nombron.
- `submit_wait`: unue submeti, poste malplenigi la du kompletigajn ringojn; se neniu kompleto okazas, eniri `wfi` laŭ la tempolimo, kaj se vekita per interkerna interrompo, revenigi nulon.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: nombroj de prilaborataj slotoj, malfreŝaj kompletigoj, orfoj liberigitaj de kompletigo post nuligo, provizoraj priskribiloj kaj prenotaj priskribiloj.
- `local_wake`: revenas `BareWake` indikantan al ĉi-ciklo.
- `BareQueue` distingas la submisvicojn de blokaparatoj kaj reto; `slot_leak_cnt` raportas la slotpoziciojn ankoraŭ ne redonitajn ĉe la detruo de la pelilo, por ke tabulnivelaj testoj kontrolu likojn.

### Platformo kaj topologio

- `BarePlatform<H>` realas `Platform`: `probe_topo` revenas ununuklean `BareTopo`; `new_driver` konstruas haketon per `H::default()`; tabloj bezantaj ekzekuttempajn parametrojn rekte uzu `BareDriver::new_on`.
- `BareTopo::new` (kaj `Default`) konstruas unukernan homogenan agadtopologion, `with_cpu_li` akceptas la procesortabelon kunportitan de la tabulo; `pin_current` registras la nunan kernon, `pin_verify` kontrolas la registraĵon.
- `BareWake` efektivigas `RemoteWake`: `wake` pliigas la vekiĝan kodon kaj ekigas interkernan interrompon; `wake_from_core` metas nur la atendeblan indikilon kiam la fontkerno estas la posedkerno, sen ekigi interrompon.

### Dosiersistemo

Kiam `fs` estas ŝaltita, realas `FsDriver`; la manĝila tipo estas `BareFile`; `Cap::direct_io` estas vera.

- Malfermo, lego, skribo, sinkronigo, long-korekto, antaŭaloko, aliro-sugesto kaj fermo ĉiuj iras per la blok-submet-voĉo; la bufroj kaj vojoj estas tenataj de la tasko ĝis la kompletado.
- `file_stat` kaj `fs_stat` kopias la `FileStat`-on skribitan de la ĉejelo el la slot-rezultat-bufro; la rezult-bufro estas fikse 128 bajtoj.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` kaj `fs_sync_dir` nur plenigas staton.
- `fs_read_dir` revenas `Unsupported`: dosierujaj registriloj portas variablan nomlongon; la fiks-longa deskriptora ABI ne povas priskribi ĉi-in; la tablo bezonas sian propran registrilan formaton.

### Reto

Kiam `net` estas ŝaltita, realas `NetDriver`.

- `sock_open` allokis soketa numeron kaj sendas kontrolan deskriptoron al la ret-submet-voĉo; opcibitaj vartoj vidas en la `op`-modulo; `sock_adopt` transformas ne-ligitan manĝilon en cikladukta `BareSock`.
- `buf_pool_new` revenas `BareBufPool`, registrante la fragmentan nombron kaj bajtojn po fragmento; se la fragmenta nombro aŭ bajtoj po fragmento estas nulo, ĝi rifuzas. `ManagedBuf` estas `Vec<u8>`.
- `sock_close` iras per la ret-kompletad-ringo; post kompletado la manĝilo estas restarigita.

### Observado

Kiam `watch` estas ŝaltita, realas `WatchDriver`.

- `dir_watch_open` konservas la vojon kaj filtr-bitojn, rifuzante malplenan filtron; la tablo, post aki dosierujan ŝanĝon sur la cikladukto, vokas `inject_dir_event`; la duktero tenas la eventon kaj vekas la korespondan taskon.
- Ĉe la dekonstruo de observ-manĝilo, la propraj eventoj kaj atendantoj estas forigitaj; eĉ sen eksplicita `dir_watch_close` nenio restas.
- `dir_watch_next` unufoje elprenas ĉiujn eventojn de tiu vokilo; la sama vokilo povas samtempe esti atendata de pluraj taskoj, ĉiu atendo estas sendepende registrita, kaj nuligo forigas nur sin mem kaj ne lasas restaĵeventojn.
- `dir_watch_close` estas idempotenta; eventoj post fermado forĵetas, poste atendo revenas `Closed`.
- `proc_wait_exit` kaj `raw_fd_wait` sekvas la retan kompletigan ringon, respektive malkodante la elirisstaton kaj la pretecon indikilon; la aŭskultmaniero por krudaj priskribiloj estas `BareRawHandle`. Kiam subprocezo eliras, la planko enmetas `PROC_WAIT`-kompletigon en la retan ringon, sen sinkrona demando-branĉo.

### Domena haketoj

La domajnaj hokoj ĉiuj estas konservataj ene de la pelilo kiel `&'static dyn` kaj alligataj per `set_*_hook`. Nealligita hoko igas la respondan alvokon redoni `Unsupported`, kaj `IoDriver::cap()` forigos la respondan biton; la konstanto `CAP` ankoraŭ spegulas la traduktempajn trajtojn. `BareNullHook` estas tute malplena efektivigo de la platforma hoko, por testoj kaj por tabulnivela starto ankoraŭ ne konektita al aparataro.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` kaj `volume_info` subtenas `FsBulkDirDriver`; `mount_list` provizas komencajn bildojn por mont-observo. Dosierujaj registriloj produktas de la placa nur-lega voluma tavolo, ne irante per blokaj deskriptoroj.
- `MountWatchDriver` (`watch`): `mount_watch_open` per hoko semas momentbildon ĉe la unua malfermo; la plato raportas varman enŝtopadon per `inject_mount_event`, la piloto ĝisdatigas la momentbildon kaj vekas ĉiujn atendajn taskojn, la sama vokilo subtenas plurajn konkurencajn atendojn. Kiam la akumuliĝo de unu vokilo superas 8, tiu faldiiĝas en unu `Overflow`, kaj la vokanto devus denove legi `mount_list`. La pozo portas posedan identilon; transdono al alia piloto rezultas en `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` redonas la bazan adreson de rekta mapado kaj fizikan tenilon el provizo de rezervitaj fizikaj paĝoj; la pelilo kontrolas ĝisrandigon kaj longon, kaj `BareShmRegion` redonas la kvoton per `shm_free` ĉe detruo. La defaŭlta ĝisrandigo estas 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` subtenas ĝis 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` transprenas jam transdonitan regionon per `shm_adopt`, kaj defaŭlte redonas `Unsupported`.
- `BareProcHook` (`proc`): `spawn` revenigas pid kaj pipomanierojn por la standardaj fluoj, `signal` enmetas `ProcSignal`; kiam subprocezo eliras, la planko enmetas `PROC_WAIT`-kompletigon en la retan ringon, kiun `proc_wait_exit` malkodas kiel `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` returnas `TtyInfo`, `set_raw` returnas la krudan staton antaŭ la ŝaltado; `BareRawGuard` precize restauras tiun staton dum malkonstruo kaj povas esti sekure nestita. La plato raportas klavpremon, abortan klavon aŭ ŝanĝon de fenestra grandeco per `inject_tty_event`, `tty_next_event` vekas ĉiujn atendajn taskojn, la sama konsolo subtenas plurajn konkurencajn atendojn; la supero de unuopa evento estas `BARE_TTY_EVENT_MAX`, kaj la eventaj tipoj estas `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): la interrompa pritratisto metas nur biton en atomaran bitomapon, kaj `take_pending` malplenigas ĝin sur la cikla kerno; la pelilo fiksas ĉiun signalon al la aŭskultanto, kiu ĝin petis, kaj vekas la taskon; ripetaj signaloj estas kunigitaj. `inject_signal` servas por ke la cikla fadeno rekte enmetu. La aŭskultmaniero ankaŭ kontrolas la posedanton; eksteraj manieroj revenigas `InvalidInput`.

## Deskriptora ABI

`BareSubmitItem` estas `#[repr(C)]` 12-kampana deskriptoro (inkluzive eksplican `_pad`-plenkampon); `slot_key` nula signifas nur kontrolon, sen kompletad-respondado. La `op`-modulo donas stabilajn oper-kodojn:

- Dosieraj operoj de 1 ĝis 16, retaj operoj 32 kaj 33, observaj operoj 48 kaj 49.
- `flag` portas malfermajn opciojn, sinkronan nivelon, aliro-sugestion aŭ pret-direkton; `handle` estas dosiera, soketa, observo aŭ procesa manĝilo; `off` kaj `arg0`, `arg1` portas ofsaton kaj aldonajn skalorojn; `addr` kaj `len` priskribas enigojn, `out_addr` kaj `out_len` priskribas fiks-longajn eligojn.

`BareDoneItem` estas `#[repr(C)]` 16-bajta registrilo: `slot_key` reindikas al la slot; `res` estas bajtnombro, manĝilo aŭ negativa stato; `flag` estas pret- aŭ elira flago. Negativa stato mapas al `IoError`; la originala kodo konserviĝas.

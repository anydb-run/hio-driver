# hio_fsblock

hio:s delade blockerande filmotor för ready-state-backendar, återanvända från Linux `epoll` och macOS `kqueue`: en lat startad enarbetastråd diskpool, trädssäkra filehandles med avbokningssäkerhet samt generiska implementationer av `FsDriver` och `FsExtDriver`.

Eftersom ready-loopen inte kan direkt driva vanliga filer skickas alla potentiellt blockerande anrop till diskpoolens arbetskörningstråd. När motorn samlats till en enda plats behåller de två backendarna endast händelseloopen och ready-tabellen och lagrar inte längre varsin kopia av filsystemskoden.

## Centrala egenskaper

- Trög start av diskpool: `FsPool` skapar den unika arbetstråden först vid den första filoperationen; rena nätverksloopar upptar varken disktrådar eller ringminne.
- Dräneringskrok: `FsPool` implementerar `hio_trait::AuxDrain` (återexporterad av `hio_posix::aux`); ready-loopen dränerar slutförda poster innan den somnar.
- En enda cachrad per ringslott: kärnan och arbetskörningsträden utbyter uppgifter via två 128 B-justerade enhetsproducent/enhetskonsument-ringar; `FsOp`, `SubJob` och `DoneJob` är alla begränsade till en enda cachrad.
- Avbokningssäkra handtag: `BlockFile` delar deskriptorn via `Rc<OwnedFd>`; när handtaget framtida skräpsamlas kvarhåller in-flygande operationer fortfarande deskriptorn, och först det sista ägendet stänger faktiskt den.
- Buffertar stannar på sin kärna: upplösta buffertar återskapas och frigörs av [hio_slab](https://docs.rs/hio_slab):s återställningsvakt vid slutförande eller avbokning; övergivna laster parkeras vid sloten och dekonstrueras alltid på den kärna som skapade dem.
- Enhetligt filavtal: `FsBlockHost` abstraherar bort backend-loopen och diskpoolen; `op`-modulen ger generiska implementationer av open/read/write/sync/alloc/advise/stat, katalogoperationer, scatter-gather-läs/skriv, byteintervallslagrar och länksoperationer.
- Append-skrivsemantik: scatter-gather-skriv för append-handtag går via `writev`, så `O_APPEND` tappas inte på XNU till följd av `pwritev`, och offset-parametern skriver inte över befintligt innehåll.
- Plattformsskillnader kapslade: Linux- och Darwin-skillnader som `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` etc. kvarstår i `hio_posix`:s `cfg`-grener; detta paket ansvarar enbart för schemaläggning och handagslivscykel.

## Feature-portar

| Featurenamn | Medaktiveras | Ny förmåga                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Standardtomma features | Inga       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Icke-Unix-mål kompilerar inga moduler; krate bygger fortfarande normalt, vilket underlättar slice-kontroller över hela arbetsområdet.

## Filstruktur

- `src/lib.rs`: modulorganisation och plattformsportar.
- `src/pool.rs`: lat startad diskpool, två SPSC-ringar, inlämning, avbokning, återvinning och arbetskörningstråd.
- `src/file.rs`: `BlockFile`-handtag med avbokningssäker deskriptordelning.
- `src/op/`: `FsBlockHost`, generiska `FsDriver`/`FsExtDriver`-operationer i `file.rs` / `dir.rs`, samt `impl_fsblock_file!`, `fs_driver_impl!` och `fs_ext_driver_impl!` i `macros.rs`.

## Användning och gränssnitt

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimiväckhandtag: diskpoolen använder det för att väcka sin händelseloop efter slutförda operationer.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konstruering startar arbetskörningsträden; senare filoperationer inlämnas enhetligt till de två SPSC-ringarna.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diskpool

`FsPool::start` startar den unika arbetstråden; `submit` och `submit_batch` returnerar `FsFuture`, och att släppa futuren avbryter. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` och `worker_qos` exponerar körlägesstatus, medan `reclaim_idle` återvinner lediga platser.

### Filhandtag

`BlockFile::from_owned_fd` kapslar in deskriptorn; `cloned_fd` ger varje in-flygande operation en egen `Rc<OwnedFd>`; `detach_fd` löser loss deskriptorn innan stängning. `belongs_to` testar om handtaget tillhör aktuell drivrutin.

### Drivrutinsoperationer

`FsBlockHost` abstraherar ut backend-loopen och diskpoolen; generiska funktioner i `hio_fsblock::op` som `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` skickar förfrågningar till poolen och lämnar tillbaka fullständiga `FsDriver`/`FsExtDriver`-implementationer. `run_fd_blocking` låter en closure köras i en arbetstråd medan den håller `Rc<OwnedFd>`, och `file_target` verifierar först handtagets ägandeskap och hämtar sedan deskriptorn.

Operationer som returnerar `()` eller `bool` använder `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` är dess filbeskrivningsversioner): resultatet returneras tillsammans med den slutförda posten, och en separat resultslot allokeras inte längre.

Spridd läsning/skrivning delar upp bufferten direkt i poolade segmenttabeller; segmenttabellens layout överensstämmer med kärnans `iovec`, och vektorer som överskrider radens kapacitet skapar inte längre en mellanliggande skivtabell.

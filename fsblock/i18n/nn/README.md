# hio_fsblock

hio sin blokkerande filmotor for readiness-backendar, gjenbrukt frå Linux `epoll` og macOS `kqueue`: ein late-starta diskpool med éin arbeidstråd, tråd- og avbrotssikre filhendar, og den generiske implementasjonen av `FsDriver` og `FsExtDriver`.

Readiness-syklusen kan ikkje drivast direkte med vanlege filar, så alle potensielt blokkerande kall vert overlate til arbeidstråden i diskpoolen. Når motoren er samla på éin stad, beheld dei to backendar berre hendingssyklusen og readiness-tabellen, og lagar ikkje lenger kvar sin eigen filsystemkode.

## Sentrale eigenskapar

- Latsstart av diskpool: `FsPool` opprettar den einaste arbeidstråden først ved den fyrste filoperasjonen; reine nettverksløyper okkuperer ikkje disktrådar eller ringminne.
- Tømmingskrok: `FsPool` implementerer `hio_trait::AuxDrain` (re-eksportert av `hio_posix::aux`), og klarheitsløkka tømar ferdige element før den går i søvn.
- Éin cache-lined ringplass: kjernen og arbeidstråden overlever oppgåver via to 128 B-justerte einprodusent/einforbrukar-ringar; `FsOp`, `SubJob` og `DoneJob` er alle avgrensa til éin cache-line.
- Avbrotssikker hende: `BlockFile` deler deskriptoren via `Rc<OwnedFd>`; inngåande operasjonar som vert kasta seinare held likevel deskriptoren, og det siste eieret stengjer han faktisk.
- Puffar heldt på eigen kjern: oppnemnde puffar vert gjenbygde og frigjorde av [hio_slab](https://docs.rs/hio_slab) sine vaktar ved fullføring eller avbrot; forletne lastar parkerer ved plassane sine og vert alltid dekonstruerte på den kjernen som skapte dei.
- Samla filavtale: `FsBlockHost` abstraherer backend-syklus og diskpool; `op`-modulen implementerer generisk open/read/write/sync/alloc/advise/stat, katalogoperasjonar, scatter-gather-lesing/skriving, byteområdelåser og lenkeoperasjonar.
- Semantik for tilleggskriving: scatter-gather-skriving på append-hendar går via `writev`; `O_APPEND` vert ikkje forkasta av `pwritev` på XNU, og offset-parameteren skriv ikkje over eksisterande innehald.
- Platformvariasjonar samla: Linux- og Darwin-variasjonar som `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` heldst i `cfg`-greinene i `hio_posix`; dette pakkaget er berre ansvarleg for skedulering og hendelivssyklus.

## Featureportar

| Featurenamn     | Medaktiverer | Ny kapasitet                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Standard tomt trekk | Ingen       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Ikkje-Unix-mål kompilerer ingen moduler; crate kan likevel byggast normalt, noko som gjer det enklare med hel arbeidsrom-slice-sjekk.

## Filstruktur

- `src/lib.rs`: modulorganisasjon og platformportar.
- `src/pool.rs`: late-starta diskpool, to SPSC-ringar, sending, avbrot, gjenvinning og arbeidstråd.
- `src/file.rs`: `BlockFile`-hende med deling av deskriptor gjennom avbrot.
- `src/op/`: Generiske `FsDriver`/`FsExtDriver`-operasjonar for `FsBlockHost`, `file.rs` / `dir.rs`, og `impl_fsblock_file!`, `fs_driver_impl!` og `fs_ext_driver_impl!` i `macros.rs`.

## Bruk og grensesnitt

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minste vekkar-hende: diskpoolen brukar han til å vekje opp tilhøyrande hendingssyklus etter at operasjonar er fullførde.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konstruksjon startar arbeidstråden; seinare filoperasjonar vert samlade sende til dei to SPSC-ringane.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diskpool

`FsPool::start` startar den einaste arbeidstråden; `submit` og `submit_batch` returnerer `FsFuture`, og å forkaste future avbryt operasjonen. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` og `worker_qos` gjev innsyn i køyrestatusen, medan `reclaim_idle` gjenopptek ledige slotte.

### Filhendar

`BlockFile::from_owned_fd` pakkar inn deskriptoren; `cloned_fd` gir kvar inngåande operasjon eigne `Rc<OwnedFd>`; `detach_fd` frarar deskriptoren før stenging; `belongs_to` avgjer om henda tilhøyrer den gjeldande drivaren.

### Driveroperasjonar

`FsBlockHost` abstraherer backendløkka og diskpoolen; generiske funksjonar som `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` m.m. i `hio_fsblock::op` sender forespurningar til poolen og leverer tilbake heile `FsDriver`/`FsExtDriver`-implementasjonar. `run_fd_blocking` gjer at ein lukk går inn i arbeidstråden medan den held på ein `Rc<OwnedFd>`, og `file_target` verifiserer først eigedomen til handteiket før den hentar deskriptoren.

Operasjonar som returnerer `()` eller `bool` handterer med `run_blocking_unit_with` / `run_blocking_bool_with` (deskriverversjonane er `run_fd_blocking_unit` / `run_fd_blocking_bool`): resultatet blir returnert saman med den fullførte posten, utan eigen resultslott.

Sprangbasert lesing og skriving deler bufferten direkte opp i den poola segmenttabellen; segmenttabellen har same oppbygging som `iovec` i kjernen, og vektorar som overstig radinnhaldet treng ikkje lenger ein mellomliggande skive-tabell.

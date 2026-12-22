# hio_fsblock

Den blokkerende filmotoren som deles av hio sine ready-orienterte backends, gjenbrukt av Linux `epoll` og macOS `kqueue`: latslått enkeltarbeidstråds skivepool, avbrytningssikre filhåndtak tverrgående tråder, samt generell implementasjon av `FsDriver` og `FsExtDriver`.

Ready-sykkler kan ikke direkte drive vanlige filer, så alle potensielt blokkerende kall sendes til skivepoolens arbeidstråd. Når motoren er samlet på ett sted, beholder de to backendene bare hendelsessykkel og ready-set, og lagrer ikke lenger hver sin filsystemkode.

## Kjernesegtegn

- Lats init av diskpool: `FsPool` oppretter sin eneste arbeidstråd først ved den første filoperasjonen; rene nettverksløkker bruker verken disktråder eller ringbufferminne.
- Tømme-tilkall: `FsPool` implementerer `hio_trait::AuxDrain` (gjennomexportert av `hio_posix::aux`). Kjøre-sykkeløkken tømrer fullførte elementer før den går i søvn.
- Enkel cache-linjeringsringslot: kjerne og arbeidstråd overleverer oppgaver via to 128 B justerte enkeltprodusent/enkelforbruker-ringer; `FsOp`, `SubJob` og `DoneJob` er alle begrenset til én cache-linje.
- Avbrytningssikre håndtak: `BlockFile` deler deskriptor via `Rc<OwnedFd>`; når den forlates, fikserer vedvarende operasjoner fortsatt deskriptoren, og bare den siste eieren lukker faktisk.
- Buffere forblir på eierkjernen: dekonstruerte buffere gjenopprettes og frigjøres av [hio_slab](https://docs.rs/hio_slab) sin guard ved fullføring eller avbrytelse; avlatte last parkeres ved siden av sloten og destrueres alltid på kjernen som opprettet dem.
- Samlet filkontrakt: `FsBlockHost` abstraherer bort backend-sykkel og skivepool; `op`-modulen implementerer generisk open/read/write/sync/alloc/advise/stat, mappeoperasjoner, spred-samle-I/O, byte-intervall-lås og lenkeoperasjoner.
- Append-skrivesemantikk: spredskriv for append-håndtak går gjennom `writev`; `O_APPEND` kastes ikke av `pwritev` på XNU, og offset-parameteren overskriver ikke eksisterende innhold.
- Plattformforskjeller konsentrert: Linux- og Darwin-forskjeller som `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` holdes i `hio_posix` sine `cfg`-grener; denne pakken behandler bare planlegging og håndakslivssyklus.

## Feature-porter

| Egnapsnavn | Sammenkoblet aktivert | Nye evner                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Standard tomt trekk | Ingen       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Ikke-Unix-mål kompilerer ingen moduler, men crate kan fortsatt bygges normalt, noe som letter ved workspace-wide slicesjekk.

## Filordning

- `src/lib.rs`: modulorganisering og platformport.
- `src/pool.rs`: latslått skivepool, to SPSC-ringer, innsending, avbrytelse, gjenopptak og arbeidstråd.
- `src/file.rs`: `BlockFile`-håndtak med delte deskriptorer tverrgående avbrytelse.
- `src/op/`: `FsBlockHost`, generiske `FsDriver`/`FsExtDriver`-operasjoner i `file.rs` / `dir.rs`, samt `impl_fsblock_file!`, `fs_driver_impl!` og `fs_ext_driver_impl!` i `macros.rs`.

## Bruk og grensesnitt

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimalt vekkehåndtak: skivepoolen bruker det for å vekke sin tilhørende hendelsessykkel når operasjoner er fullført.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konstruksjon starter arbeidstråden; påfølgende filoperasjoner sendes samlet til de to SPSC-ringene.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Skivepool

`FsPool::start` starter den eneste arbeidstråden; `submit` og `submit_batch` returnerer `FsFuture` – å kassere futuren avbryter operasjonen. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` og `worker_qos` eksponerer kjørestatus, og `reclaim_idle` gjenvinner ledige spor.

### Filhåndtak

`BlockFile::from_owned_fd` pakker inn deskriptor; `cloned_fd` gir hver vedvarende operasjon sin egen `Rc<OwnedFd>`; `detach_fd` fjerner deskriptoren før lukking; `belongs_to` avgjør om håndtaket tilhører gjeldende driver.

### Driveroperasjoner

`FsBlockHost` abstraherer baksyssel-løkken og diskpølen. De generiske funksjonene `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` osv. i `hio_fsblock::op` sender forespørsler til pølen og leverer tilbake fullstendige `FsDriver`/`FsExtDriver`-implementasjoner. `run_fd_blocking` lar en lukket funksjon gå inn i en arbeids-tråd mens den holder en `Rc<OwnedFd>`. `file_target` validerer først at håndteringen er korrekt tilordnet før den henter deskriptoren.

Operasjoner som returnerer `()` eller `bool` kjøres via `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` er filbeskriverversjonene): resultatet leveres sammen med den ferdige oppgaven, og det reserveres ikke lenger et eget resultatspor.

Hashbasert lesing og skriving deler bufferten direkte opp i den poolerte segmenttabellen. Segmenttabellens oppsett samsvarer med kjernens `iovec`, og vektorer som overstiger linjens innholdskapasitet krever ikke lenger en mellomliggende skive-tabell.

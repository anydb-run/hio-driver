# hio_fsblock

Den blokerende filmotor, som hios ready-baserede backends deler, genbruger Linux' `epoll` og macOS' `kqueue`: en dovnt startet diskpulje med én arbejdstråd, tværtråds-annulleringssikre filhåndtag samt generiske implementationer af `FsDriver` og `FsExtDriver`.

Ready-kredsløbet kan ikke direkte drive almindelige filer, så alle potentieltd blokérerende kald afleveres til diskpuljens arbejdstråd. Når motoren er centraliseret ét sted, beholder de to backends kun event-loop og ready-tabel og lagrer ikke længere hver sin filsystemkode.

## Kerneverdener

- Udskudt start af diskpuljen: `FsPool` opretter den eneste arbejdstråd først ved den første filoperation; rene netværksløb optager hverken disktråde eller ringhukommelse.
- Drain-hook: `FsPool` implementerer `hio_trait::AuxDrain` (genudgivet af `hio_posix::aux`); ready-løkken dræner færdige elementer, før den falder i søvn.
- Enkelt-cache-linjers ringslots: kernen og arbejdstråden udveksler opgaver gennem to 128 B justerede enkelt-producent/enkelt-forbruger-ringe; `FsOp`, `SubJob` og `DoneJob` er alle begrænset til én cache-linje.
- Annulleringssikre håndtag: `BlockFile` deler deskriptorer via `Rc<OwnedFd>`; når det senere smides, fastholder in-flight-operationer stadig deskriptoren, og kun den sidste ejer lukker den faktisk.
- Buffere bliver på deres kerne: nedtegnede buffere genopbygges og frigives af [hio_slab](https://docs.rs/hio_slab) genvindningsskrubber ved færdiggørelse eller annullering; forladte laster parkeres ved siden af deres slot og destrueres altid på den kerne, der skabte dem.
- Enet filkontrakt: `FsBlockHost` abstraherer backend-event-loop og diskpulje; `op`-modulet giver generiske implementationer af open/read/write/sync/alloc/advise/stat, katalogoperationer, hashede læs/skriv, byte-intervallåse og linkoperationer.
- Appenderingsskriv-semantik: appenderingshåndtags hashede skrifter går gennem `writev`; `O_APPEND` droppes ikke af `pwritev` på XNU, og offset-parameteren overskriver ikke eksisterende indhold.
- Platformsforskel holdt sammen: Linux- og Darwin-forskel for `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` osv. bevarer i `hio_posix`'s `cfg`-grene; denne pakke håndterer kun planlægning og håndtaglivscyklus.

## Feature-port

| Feature-navn     | Sammen slår til | Nye funktioner                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Standard tom feature | Ingen       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Ikke-Unix-mål kompillerer ingen module; kisten bygger stadig normalt, hvilket letter hele arbejdsområdets skæringskontrol.

## Filoplæg

- `src/lib.rs`: modulorganisation og platformport.
- `src/pool.rs`: dovnt startede diskpulje, to SPSC-ringe, indsendelse, annullering, genvinding og arbejdstråd.
- `src/file.rs`: `BlockFile`-håndtag med tværannulleringsdelt deskriptor.
- `src/op/`: generiske `FsDriver`/`FsExtDriver`-operationer i `FsBlockHost`, `file.rs` / `dir.rs` samt `impl_fsblock_file!`, `fs_driver_impl!` og `fs_ext_driver_impl!` i `macros.rs`.

## Anvendelse og grænseflade

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimalt vågenhåndtag: diskpuljen bruger det til at vække den tilhørende event-loop, når operationer er færdige.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konstruktion starter arbejdstråden; efterfølgende filoperationer indsendes samlet til de to SPSC-ringe.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diskpulje

`FsPool::start` starter den eneste arbejdstråd; `submit` og `submit_batch` returnerer `FsFuture`, og kassering af future annullerer operationen. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` og `worker_qos` eksponerer kørestatus, mens `reclaim_idle` geninddrager ledige slots.

### Filhåndtag

`BlockFile::from_owned_fd` pakker deskriptoren; `cloned_fd` giver hver in-flight-operation sin `Rc<OwnedFd>`; `detach_fd` fjerner deskriptoren før lukning; `belongs_to` afgør, om håndtaget tilhører den aktuelle driver.

### Driveroperationer

`FsBlockHost` abstraherer backend-løkken og diskpuljen; de generiske funktioner `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` m.fl. i `hio_fsblock::op` sender anmodninger til puljen og tilbagegiver komplette `FsDriver`/`FsExtDriver`-implementationer. `run_fd_blocking` lader en closure gå ind i en arbejdstråd, mens den holder `Rc<OwnedFd>`, og `file_target` validerer først hankets ejerskab, før den henter deskriptoren.

Operationer, der returnerer `()` eller `bool`, kører via `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` er deres filbeskrivelsesversioner): Resultatet returneres sammen med den færdige post, og der allokeres ikke længere et separat resultatslot.

Ved scatter-gather-læsning og -skrivning deles bufferten direkte op i den puljede segmenttabel; segmenttabelens layout svarer til kernalens `iovec`, og vektorer, der overstiger linjens indholdskapacitet, medfører heller ikke oprettelse af en mellemliggende skivetabel.

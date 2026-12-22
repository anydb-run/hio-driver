# hio_fsblock

Die geblokkeerde lêtermien wat deur hio se gereedstapsagtige agterkante gedeel word, hergebruik deur Linux `epoll` en macOS `kqueue`: 'n traag-gestarte enkel-werkdraad-diskpool, kruis-draad kansellering-veilige lêterhandvatsels, en 'n algemene implementasie van `FsDriver` en `FsExtDriver`.

Die gereedstapluslus kan nie gewone lêters direk bestuur nie, dus word alle moontlik geblokkeerde aanrope aan die werkdraad van die diskpool toegeken. Een die eenie in een plek gesentreer is, behou die twee agterkante slegs die gebeurtenislus en gereedstap-tabelle, en stoor nie langer elkeen 'n eie kopie van die lêtersisteemkode nie.

## Kernkenmerke

- Luie begin van die skyfpoel: `FsPool` skep slegs by die eerste lêeroperasie die enigste werksdraad; 'n suiwer netwerklus gebruik geen skyfdrade of ringgeheue nie.
- Ontleeg-anker: `FsPool` implementeer `hio_trait::AuxDrain` (her-geëksporteer deur `hio_posix::aux`), die gereedheidslus ontleeg voltooide items vorens dit in slaap gaan.
- Enkele-kasreël-ring-slotte: die kern en die werkdraad oorgee take via twee 128 B-gelykte enkele-produkent/enkeel-verbruiker-ringe; `FsOp`, `SubJob` en `DoneJob` word almal binne 'n enkele kasreël beperk.
- Kansellering-veilige handvatsels: `BlockFile` deel die deskriptor via `Rc<OwnedFd>`; in-verblyf-operasies vanga die deskriptor selfs as die handvat later verwerp word, en slegs die laaste eienaar sluit hom werklik toe.
- Gevuite bly op hul eie kern: afgebreekte geviite word deur die [hio_slab](https://docs.rs/hio_slab) herstelwagter op voltooiing of kansellering herbou en vrygestel; verlate belasting word langs die slot geparkeer en word altyd op die kern waar dit geskep is, verwerf.
- Gevinifieerde lêterkontrak: `FsBlockHost` abstraher die agterkant-lus en diskpool, en die `op`-modul implementeer met generiese open/read/write/sync/alloc/advise/stat, gidsoperasies, verspreide lees/skryf, bajt-reikingslotte en skakeloperasies.
- Aanvoeg-skrif-semantika: die verspreide skryf van aanvoeg-handvatsels gaan deur `writev`; `O_APPEND` word nie op XNU deur `pwritev` verwerp nie, en die afstand-parameter oorskryf nie bestaande inhou nie.
- Platform-verskille ingesluit: Linux- en Darwin-verskille soos `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` word in die `cfg`-takke van `hio_posix` behou; hierdie pakket is slegs verantwoordelik vir skedulering en handvat-lewensiklus.

## Kenmerkbeheer

| Kenmerknaam     | Saam-aan | Nuwe vermoëens                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Standaard-leë trek | Geen       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Nie-Unix-doelwitte vertaal geen modul nie; die crate kan steeds korrek opgebou word, wat gemakslik sny-opsnyting van die volle werkruimte moontlik maak.

## Lêer-uitleg

- `src/lib.rs`: modul-organisasie en platformbeheer.
- `src/pool.rs`: traag-gestarte diskpool, twee SPSC-ringe, oorsending, kansellering, hergebruik en werkdraad.
- `src/file.rs`: `BlockFile`-handvat wat die deskriptor oor kansellering deel.
- `src/op/`: generiese `FsDriver`/`FsExtDriver`-operasies vir `FsBlockHost`, `file.rs` / `dir.rs`, en `impl_fsblock_file!`, `fs_driver_impl!` en `fs_ext_driver_impl!` in `macros.rs`.

## Gebruik en koppelvlak

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minste wakker-handvat: die diskpool gebruik dit om die behorende gebeurtenislus wakker te maak nadat operasies voltooi is.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konstruksie begin die werkdraad; alle gevolgse lêteroperasies word na die twee SPSC-ringe gestuur.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diskpool

`FsPool::start` begin die enigste werksdraad; `submit` en `submit_batch` gee `FsFuture` terug, en as die future verwerp word, word dit kanselleer. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` en `worker_qos` stel die werkingstoestand bloot; `reclaim_idle` herwin idle gleuwe.

### Leterhandvatsels

`BlockFile::from_owned_fd` verpak 'n descriptor; `cloned_fd` se operasies wat onderweg is, hou elkeen 'n `Rc<OwnedFd>`; `detach_fd` ontkoppel die descriptor voor sluiting; `belongs_to` bepaal of die handvatsel aan die huidige drywer behoort.

### Bestuurderoperasies

`FsBlockHost` abstraheer die backend-lus en die skyfpoel; generiese funksies in `hio_fsblock::op` soos `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` dien versoeke by die poel in en gee volledige `FsDriver`/`FsExtDriver`-implementerings terug. `run_fd_blocking` laat 'n closure die werkdraad binnegaan terwyl dit `Rc<OwnedFd>` hou, en `file_target` valideer eers die handvatsel se eienaarskap en kry dan die descriptor.

Operasies wat `()` of `bool` teruggee, gebruik `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` is die beskrywerweergawes): die resultaat word saam met die voltooide item teruggegee, en daar word nie meer 'n afsonderlike resultaatgleuf toegewys nie.

Gestrooide lees- en skryfoperasies verdeel die buffer direk in die gepoelde segmenttabel; die segmenttabel se uitleg stem ooreen met die kernel se `iovec`, en vektore wat die inhoudskapasiteit van 'n lyn oorskry, bou nie meer 'n tussentafel van skywe nie.

# hio_fsblock

Zajednički blokajući datotečni motor za hio event-loop backendove, ponovno korišten preko Linux `epoll` i macOS `kqueue`: lenjo pokrenuti disk pool s jednim radnim nitom, datotečne ručke sigurne na otkaživanje između niti, te opće implementacije `FsDriver` i `FsExtDriver`.

Event loop ne može izravno pokretati obične datoteke, zato se svi pozivi koji mogu blokirati delegiraju radnoj niti disk poola. Nakon centralizacije motora na jednom mjestu, dva backenda zadržavaju samo event loop i tablu spremnosti, umjesto da svaki čuva vlastitu kopiju koda datotečnog sustava.

## Ključne značajke

- Odlaženo pokretanje diskovnog poola: `FsPool` kreira jedini radni niz tek pri prvoj operaciji s datotekom; čisti mrežni ciklusi ne zauzimaju niti diskovne radne nizove niti prstenastu memoriju.
- Kukica za pražnjenje: `FsPool` implementira `hio_trait::AuxDrain` (ponovno izvezeno putem `hio_posix::aux`), petlja spremnosti isprazni dovršene stavke prije spavanja.
- Jedno prstenasto utor po cache liniji: jezgra i radna nit preuzimaju zadatke kroz dva 128 B poravnana jednoproducentni/jednopotrošački prstena; `FsOp`, `SubJob` i `DoneJob` ograničeni su na jednu cache liniju.
- Ručka sigurna na otkaživanje: `BlockFile` dijeli deskriptore putem `Rc<OwnedFd>`; in-flight operacije i dalje fiksiraju deskriptor čak i kada se ručka odbaci, a tek zadnji vlasnik ga stvarno zatvara.
- Bufferi ostaju na svojoj jezgri: dekonstruirani bufferi se rekonstruiraju i oslobađaju čuvarom iz [hio_slab](https://docs.rs/hio_slab) pri završetku ili otkaživanju; napuščena opterećenja parkiraju se pored utora i uvijek se dekonstruiraju na jezgri koja ih je stvorila.
- Ujednačeni datotečni ugovor: `FsBlockHost` apstrahira backend loop i disk pool; modul `op` pruža generičke implementacije open/read/write/sync/alloc/advise/stat, direktorijskih operacija, raspršenog I/O-a, byte-range zaključavanja i operacija s linkovima.
- Semantika pisanja u dodavanje: raspršena pisanja na append ručkama idu kroz `writev`; `O_APPEND` ne biva odbacivan zbog `pwritev` na XNU-u, niti parametar pomaka prekriva postojeću sadržaj.
- Sprežene platformske razlike: razlike između Linuxa i Darwina poput `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` ostaju u `cfg` granama `hio_posix`; ovaj paket se bavi isključivo rasporedom i životnim ciklusom ručaka.

## Zatvaranje značajki

| Ime značajke | Povezano uključeno | Nova mogućnost |
| ---------- | -------- | -------------------------------------------------------------- |
| Zadani prazan feature | Nijedan       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Ciljevi koji nisu Unix ne kompiliraju nijedan modul; crate se i dalje pravilno izgrađuje, što olakšava provjere sliceova po cijelom radnom prostoru.

## Raspored datoteka

- `src/lib.rs`: organizacija modula i zatvaranje platformi.
- `src/pool.rs`: lenjo pokretanje disk poola, dva SPSC prstena, predaja, otkaživanje, oporavak i radna nit.
- `src/file.rs`: ručka `BlockFile` koja dijeli deskriptore kroz otkaživanje.
- `src/op/`: `FsBlockHost`, generičke `FsDriver`/`FsExtDriver` operacije u `file.rs` / `dir.rs`, te `impl_fsblock_file!`, `fs_driver_impl!` i `fs_ext_driver_impl!` u `macros.rs`.

## Korištenje i sučelje

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimalna buđena ručka: nakon što disk pool završi operaciju, koristi se za buđenje pripadajućeg event loopa.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konstrukcija pokreće radnu nit; naknadne datotečne operacije se uniformno predaju na dva SPSC prstena.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Disk pool

`FsPool::start` pokreće jedini radni niz; `submit` i `submit_batch` vraćaju `FsFuture`, a odbacivanje objekta future automatski otkazuje operaciju. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` i `worker_qos` izlažu radno stanje, a `reclaim_idle` oslobađa neaktivne utora.

### Datotečna ručka

`BlockFile::from_owned_fd` omota deskriptor; in-flight operacije putem `cloned_fd` svaka drže jedan `Rc<OwnedFd>`; `detach_fd` skinuti deskriptor prije zatvaranja; `belongs_to` provjerava pripada li ručka trenutnom driveru.

### Operacije drivera

`FsBlockHost` apstrahira pozadinsku petlju i diskovni bazen; generičke funkcije poput `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` u `hio_fsblock::op` šalju zahtjeve u bazen i vraćaju potpune `FsDriver`/`FsExtDriver` implementacije. `run_fd_blocking` omogućuje zatvaraču da uđe u radnu nit držeći `Rc<OwnedFd>`, a `file_target` prvo provjerava vlasništvo ručke prije uzimanja deskriptora.

Operacije koje vraćaju `()` ili `bool` koriste `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` su njihove verzije za deskriptor): rezultat se vraća uz dovršenu stavku, pa se više ne dodjeljuje zaseban utor za rezultat.

Raspršeno čitanje i pisanje razlažu bufer izravno u pooliranu tablicu segmenata; raspored tablice segmenata podudara se s `iovec` strukturom jezgre, a za vektore čija veličina premašuje kapacitet retka više se ne izrađuje privremena tablica isječaka.

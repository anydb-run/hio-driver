# hio_fsblock

Blokirajući fajlski motor zajednički za hio pozadine spremnosti, ponovno iskorišćen preko Linux `epoll` i macOS `kqueue`: lenjivo pokretanje diska-poola sa jednim radnim nitom, otkazno-sigurne ručice za fajlove kroz niti, te opšta implementacija `FsDriver` i `FsExtDriver`.

Petlja spremnosti ne može direktno da pokreće obične fajlove, zato se svi pozivi koji mogu da blokaju upućuju radnoj niti diska-poola. Kada je motor centralizovan na jednom mestu, obe pozadine zadržavaju samo petlju događaja i tabelu spremnosti, a ne čuvaju vlastiti fajlski kod.

## Osnovne karakteristike

- Лењи старт пула диска: `FsPool` креира јединствену радну нит тек при првој датотечкој операцији; чиста мрежна петља не заузима ни радну нит за диск ни меморију прстена.
- Hook za pražnjenje: `FsPool` implementira `hio_trait::AuxDrain` (ponovo izvezeno iz `hio_posix::aux`), petlja spremnosti pražnjava završene stavke pre spavanja.
- Jedan prsten u jednoj keš-liniji: jezgro i radna nit prekidaju zadatke kroz dva 128 B poravnana SPSC prstena, `FsOp`, `SubJob` i `DoneJob` su ograničeni na jednu keš-liniju.
- Otkazno-sigurne ručice: `BlockFile` deli deskriptor kroz `Rc<OwnedFd>`, budući da su operacije u toku i dalje fiksiraju deskriptor kada se otkazu, poslednji vlasnik ga zapravo zatvara.
- Buferi ostaju na svom jezgru: dekonstruisani buferi se [hio_slab](https://docs.rs/hio_slab) obezbedjenjem ponovo grade i oslobađaju pri završetku ili otkazivanju; napuštene opterećenja čekaju pored slota, a uvek se dekonstruišu na jezgru koje ih je stvorilo.
- Jedinstven fajl ugovor: `FsBlockHost` apstrahuje pozadinske petlje i diska-pool, modul `op` generički implementira open/read/write/sync/alloc/advise/stat, direktorijumske operacije, hash čitanje/pisanje, bajt-sedmične blokade i link operacije.
- Semantika dodatnog pisanja: dodatne ručice šalju hash pisanje kroz `writev`, `O_APPEND` se ne odbacuje na XNU zbog `pwritev`, offset parametar ne prekriva postojeći sadržaj.
- Platformne razlike su inkapsulirane: Linux i Darwin razlike poput `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` ostaju u `cfg` granama `hio_posix`, ovaj pak odgovara samo za raspoređivanje i životni cikluz ručica.

## Vrata za karakteristike

| Naziv karakteristike | Pokreće uz | Novi kapaciteti                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Podrazumevana prazna osobina | nema       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Ne-Unix ciljevi ne kompilišu nijedan modul, crate se i dalje pravi normalno, olakšavajući prosek celeta ceog radnog prostora.

## Raspored fajlova

- `src/lib.rs`: organizacija modula i platformna vrata.
- `src/pool.rs`: lenji diska-pool, dva SPSC prstena, slanje, otkazivanje, oporavak i radna nit.
- `src/file.rs`: `BlockFile` ručice sa deljenim deskriptorima kroz otkazivanje.
- `src/op/`: `FsBlockHost`, generičke operacije `FsDriver`/`FsExtDriver` u `file.rs` / `dir.rs`, kao i `impl_fsblock_file!`, `fs_driver_impl!` i `fs_ext_driver_impl!` iz `macros.rs`.

## Upotreba i interfejs

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimalna probuđujuća ručica: diska-pool je koristi da probudi pripadajuću petlju događaja nakon završene operacije.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konstrukcija pokreće radnu nit; kasnije fajl operacije se šalju na dva SPSC prstena.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diska-pool

`FsPool::start` покреће јединствену радну нит; `submit` и `submit_batch` враћају `FsFuture`, одбацивање `future`-а одмах отказује. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` и `worker_qos` излажу стање током рада, док `reclaim_idle` враћа слободне слотове.

### Fajlske ručice

`BlockFile::from_owned_fd` omota deskriptor, `cloned_fd` daje svim operacijama u toku po jedan `Rc<OwnedFd>`, `detach_fd` skida deskriptor pre zatvaranja; `belongs_to` proverava da li ručica pripada trenutnom drajveru.

### Drajver operacije

`FsBlockHost` apstrahuje zadnju petlju i diskovni bazen; generičke funkcije `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` iz `hio_fsblock::op` pošalju zahteve u bazen i vrate kompletne implementacije `FsDriver`/`FsExtDriver`. `run_fd_blocking` dozvoli jednom zatvoru da uđe u radnu nit uz držanje `Rc<OwnedFd>`, a `file_target` prvo proveri pripadnost ručke, pa preuzme deskriptor.

Операције које враћају `()` или `bool` користе `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` су њихове верзије са дескриптором): резултат се враћа уз завршену ставку, више се не додељује засебан слот за резултат.

Расејано читање и писање директно декомпонује буфер у пуловану табелу сегмената; распоред табеле сегмената у складу је са језгарним `iovec`-ом, а вектори који превазилазе капацитет линије више не конструишу посредну табелу сечкова.

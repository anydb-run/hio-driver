# hio_fsblock

Skupni blokirajoči datotečni pogon za hio backende pripravljenosti, ki ga ponovno uporabljata Linux `epoll` in macOS `kqueue`: zamudno zagnan enonitni delavski diskovski pogon, mednitno odporen na odpoved datotečni ročaj ter splošna izvedba `FsDriver` in `FsExtDriver`.

Krog pripravljenosti ne more neposredno poganjati navadnih datotek, zato se vsi klici, ki lahko blokirajo, usmerijo na delavsko nit diskovskega pogona. Ko se pogon združi na enem mestu, obadva backend zadržujeta le krog dogodkov in mizo pripravljenosti, ne da bi vsak hranil lastno kopijo kode datotečnega sistema.

## Ključne lastnosti

- Leni zagon disknega skladišča: `FsPool` ustvari edinstveno delovno vlakno šele ob prvi datotečni operaciji; zgolj omrežni cikel ne zaseda disknih vlačkov in pomnilnika kroga.
- Izpraznjevalna sponka: `FsPool` implementira `hio_trait::AuxDrain` (znova izvoženo prek `hio_posix::aux`), zanka pripravljenosti pred spanjem izprazni dokončane postavke.
- Ena predpomnilniška vrstica v krogovnem slotu: jedro in delavska nit prek dveh 128 B poravnanih krogov en proizvajalec/en potrošilec prenašajo naloge; `FsOp`, `SubJob` in `DoneJob` so omejeni na eno predpomnilniško vrstico.
- Odporen na odpoved ročaj: `BlockFile` deli deskriptor prek `Rc<OwnedFd>`; kadar je v prihodnje zavrnjen, so tekoče operacije še vedno pritrjene na deskriptor, pravi zapiranje pa opravi šele zadnji lastnik.
- Vsebniki ostanejo v lastnem jedru: razstavljeni buferi so s [hio_slab](https://docs.rs/hio_slab) ob dokončanju ali odpovedi ponovno zgrajeni in sproščeni prek varovalnega mehanizma; zapuščeni nalogi so umaknjeni ob slotu in vedno uničeni v jedru, kjer so bili ustvarjeni.
- Združena datotečna pogodba: `FsBlockHost` apstrahira backend krog in diskovski pogon; modul `op` z generalizacijo izvede open/read/write/sync/alloc/advise/stat, operacije na mapi, posipano branje in pisanje, zaklenite bajtnih območij in operacije s povezavami.
- Semantika dodatnega pisanja: posipano pisanje na ročaj za dodajanje poteka prek `writev`; `O_APPEND` se na XNU ne zavrne zaradi `pwritev`, parameter zamika pa ne prevzede obstoječe vsebine.
- Kohezijske platformske razlike: razlike med Linux in Darwin, kot so `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` ipd., so ohranjene v `cfg` vejah paketa `hio_posix`; ta paket skrbi le za razporejanje in življenjski krog ročajev.

## Vrzniki lastnosti

| Ime lastnosti | Vklop hkrati z | Nova zmogljivost |
| ---------- | -------- | -------------------------------------------------------------- |
| Privzeto prazna lastnost | Brez       | `FsPool`、`FsOp`、`FsFuture`、`FsOutcome`、`BlockFile`、`FsBlockHost`、`run_fd_blocking`、`detached_worker_cnt` |

Za ne-Unix cilje se ne preveste nobenega modula; crate se lahko še vedno normalno sestavi, kar omogoča preverjanje odsekov celotnega dela.

## Razporeditev datotek

- `src/lib.rs`: organizacija modulov in platformski vrzniki.
- `src/pool.rs`: zamudni diskovski pogon, dva SPSC kroga, oddaja, odpoved, povrnitev in delavska nit.
- `src/file.rs`: ročaj `BlockFile` z deskriptorjem, skupnim prek odpovedi.
- `src/op/`: `FsBlockHost`, generične operacije `FsDriver`/`FsExtDriver` v `file.rs` / `dir.rs`, ter makroji `impl_fsblock_file!`, `fs_driver_impl!` in `fs_ext_driver_impl!` v `macros.rs`.

## Uporaba in vmesnik

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimalen klicni ročaj: diskovski pogon ga po dokončanju operacije uporabi za zbuditev pripadajočega kroga dogodkov.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Ustvarjanje takoj zažene delavsko nit; nadaljnje datotečne operacije se usklajeno oddajo v dva SPSC kroga.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diskovski pogon

`FsPool::start` zažene edinstveno delovno vlakno; `submit` in `submit_batch` vrneta `FsFuture`, odpis prihodnosti pa pomeni preklic. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` in `worker_qos` izpostavljajo delovalno stanje, `reclaim_idle` pa prevzame proste reže.

### Datotečni ročaj

`BlockFile::from_owned_fd` ovije deskriptor; `cloned_fd` zagotovi, da vsaka tekoča operacija drži po en `Rc<OwnedFd>`; `detach_fd` pred zapiranjem odstrani deskriptor; `belongs_to` preveri, ali ročaj pripada trenutnemu pogonu.

### Operacije pogona

`FsBlockHost` abstrahira ozadno zanko in diskovni bazen; generične funkcije `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` itd. v `hio_fsblock::op` oddajo zahteve v bazen in vrnejo popolne implementacije `FsDriver`/`FsExtDriver`. `run_fd_blocking` omogoči enkratni zaprta funkcija, da vstopi v delavski thread, medtem ko drži `Rc<OwnedFd>`; `file_target` pred pridobitijo deskriptorja preveri lastništvo ročaja.

Operacije, ki vrnejo `()` ali `bool`, potujejo prek `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` sta njuni različici za opisovalnika): rezultat se vrne skupaj z dokončano postavko, ločene reze za rezultat pa se ne dodeljujejo več.

Razpršeno branje in pisanje neposredno razčleni predpomnilnik v poolirano tabelo razdelkov; postavitev tabele ustreza jedrskemu `iovec`, vektorji, ki presegajo kapaciteto vrstice, pa ne gradijo več vmesne tabele rezov.

# hio_fsblock

Motor de fișiere blocant partajat de backendurile reactive hio, reutilizat pe Linux prin `epoll` și pe macOS prin `kqueue`: o piscină de disc cu un singur fir de lucru pornit la cerere, manere de fișiere sigure pe anulare între fire, și implementări generice pentru `FsDriver` și `FsExtDriver`.

Ciclurile reactive nu pot conduce direct fișiere obișnuite, prin urmare toate apelurile care pot bloca sunt delegate firului de lucru al piscinei de disc. După ce motorul a fost centralizat într-un singur loc, cele două backenduri păstrează doar ciclu-l de evenimente și tabelul de gata, fără a mai stoca propriile implementări de sistem de fișiere.

## Caracteristici esențiale

- Pornire leneșă a pool-ului de disc: `FsPool` creează unicul fir de lucru abia la prima operație asupra fișierelor; buclele pur de rețea nu ocupă niciun fir de disc și nici memorie de inel.
- Hook de golire: `FsPool` implementează `hio_trait::AuxDrain` (reexportat de `hio_posix::aux`); bucla de gata golește elementele finalizate înainte de a adormi.
- Sloturi de inel pe o linie de memorie caché: nucleul și firul de lucru transferă sarcini prin două inele uniproducător/uniconsumator aliniate la 128 B; `FsOp`, `SubJob` și `DoneJob` sunt restricționate la o singură linie de memorie caché.
- Manere sigure pe anulare: `BlockFile` partajează descriptorul prin `Rc<OwnedFd>`; operațiunile în curs fixează descriptorul chiar și când viitorul este abandonat, iar doar ultimul deținător îl închide efectiv.
- Bufferul rămâne pe nucleul de origine: guard-ul restabilizat de [hio_slab](https://docs.rs/hio_slab) reconstruiește și eliberează bufferul la finalizare sau anulare; sarcinile abandonate se parcază lângă slot și sunt întotdeauna distruse pe nucleul care le-a creat.
- Contract de fișiere unificat: `FsBlockHost` abstragează ciclu-l backendului și piscina de disc; modulul `op` implementează generic open/read/write/sync/alloc/advise/stat, operații pe directoare, citire-scriere pe fișiere dispersate, blocare pe intervale de octeți și operații de legătură.
- Semantica scrierii în coadă: scrierea dispersată pe manerele de coadă folosește `writev`; `O_APPEND` nu este pierdut pe XNU din cauza lui `pwritev`, iar parametrul de deplasare nu suprascrie conținutul existent.
- Diferențele de platformă încapsulate: diferențele Linux vs. Darwin pentru `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` etc. rămân în ramurile `cfg` din `hio_posix`; acest pachet răspunde doar de programare și de ciclul de viață al manerelor.

## Poarte de trăsături

| Nume trăsătură | Activează concomitent | Capacități noi |
| ---------- | -------- | -------------------------------------------------------------- |
| Trăsătură implicită vidă | niciunul | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Pentru țintele non-Unix nu se compilează niciun modul, iar crate-ul se poate construi normal, ușorând verificarea prin felii pe tot spațiul de lucru.

## Structura fișierelor

- `src/lib.rs`: organizarea modulelor și comutarea pe platformă.
- `src/pool.rs`: piscină de disc pornită la cerere, două inele SPSC, trimitere, anulare, recuperare și fir de lucru.
- `src/file.rs`: manerul `BlockFile` cu descriptor partajat, persistent la anulare.
- `src/op/`: `FsBlockHost`, operații generice `FsDriver`/`FsExtDriver` din `file.rs` / `dir.rs`, precum și `impl_fsblock_file!`, `fs_driver_impl!` și `fs_ext_driver_impl!` din `macros.rs`.

## Utilizare și interfață

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Maner de trezire minim: piscina de disc îl folosește pentru a trezi ciclu-l de evenimente aferent după finalizarea operațiunii.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Construcția pornește firul de lucru; operațiunile ulterioare pe fișiere sunt trimise uniform în cele două inele SPSC.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Piscină de disc

`FsPool::start` pornește unicul fir de lucru; `submit` și `submit_batch` returnează `FsFuture`, iar abandonarea `future`-ului anulează operația. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` și `worker_qos` expun starea de rulare, iar `reclaim_idle` recuperează sloturile inactive.

### Manere de fișiere

`BlockFile::from_owned_fd` împachetează descriptorul, `cloned_fd` – fiecare operațiune în curs deține un `Rc<OwnedFd>`, `detach_fd` detasează descriptorul înainte de închidere; `belongs_to` verifică dacă manerul aparține driverului curent.

### Operații de driver

`FsBlockHost` abstracționează bucla backend și pool-ul de disc; funcțiile generice `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` etc. din `hio_fsblock::op` trimit cererile în pool și întorc implementări complete de `FsDriver`/`FsExtDriver`. `run_fd_blocking` permite unui closure să intre în firul de lucru deținând un `Rc<OwnedFd>`; `file_target` verifică mai întâi apartenența handle-ului, apoi obține descriptorul.

Operațiile care returnează `()` sau `bool` trec prin `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` sunt versiunile lor pe descriptori): rezultatul revine odată cu elementul finalizat, fără a mai aloca separat un slot pentru rezultat.

Lectura/scrierea scatter-gather descompun bufferul direct în tabelul de segmente din pool; aranjamentul tabelului de segmente este identic cu `iovec` din nucleu, iar vectorii care depășesc capacitatea de conținut a unui rând nu mai construiesc un tabel intermediar de felii.

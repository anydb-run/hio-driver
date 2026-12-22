# hio_fsblock

Motori i bllokuar i skedarëve, i ndarë nga backendet reaktive të hio, me ripërdorim të `epoll` në Linux dhe `kqueue` në macOS: baza e diskut me një punësi që ngarkohet nën vullnet, dorëzime skedarësh të sigurta ndaj anulimit ndër-përfaqësues, dhe implementim i përgjithshëm i `FsDriver` dhe `FsExtDriver`.

Cikli i ngjarjeve nuk mund të drejtojë direkt skedarët e zakonshëm, prandaj të gjithë thirrjet që mund të blokojnë dorëzohen te punësit e bazës së diskut. Pas qendrimit të motorit në një vend, dy backendet mbajnë vetëm ciklin e ngjarjeve dhe tabelën e gatishmërisë, duke hequr detyrimin e kodit të dyfishtë të sistemit të skedarëve.

## Karakteristika kryesore

- Nisja e vonuar e grupit të disqeve: `FsPool` krijon telashen e vetme të punës vetëm gjatë operacionit të parë me skedarë; cikli i vetëm rrjetor nuk zë telashen e disqeve as memorinë e unazës.
- Hooku i drenimit: `FsPool` implementon `hio_trait::AuxDrain` (rieksportohet nga `hio_posix::aux`), cikli i gatishmërisë i drenon elementet e përfunduara para gjumit.
- Vend i unazës me një rresht kësingu: qendra dhe punësit shkrirën detyrat përmes dy unazave të një-prodhues/i-nej konsumues me 128 B të ndjeshur, `FsOp`, `SubJob` dhe `DoneJob` kufizohen brenda një rreshti të vetëm kësingu.
- Dorëzime të sigurta ndaj anulimit: `BlockFile` ndan përshkruesin me `Rc<OwnedFd>`, kur të ardhme të hedhet, operacionet në rrugë ende e fiksë përshkruesin, vetë zotari i fundit e mbyll në të vërtetë.
- Buferset mbeten në bërësin e tyre: buferet e shndërruara rindërtohen dhe lihen nga rregulluesi i [hio_slab](https://docs.rs/hio_slab) kur përfundon ose anulolet; ngarkesa e braktisur parkon pranë vendit dhe gjithmonë shkatërron në bërësin që e krijoi.
- Kontratë e unifikuar e skedarëve: `FsBlockHost` abstragon ciklin e backendit dhe bazën e diskut, moduli `op` implementon me xhenere open/read/write/sync/alloc/advise/stat, operacionet e direktorive, lexim/shkrim hash, kufizimet e intervalit të bajteve dhe operacionet e lidhjeve.
- Semantika e shtesës: shkrimet hash të dorëzimit të shtesës kalojnë përmes `writev`, `O_APPEND` nuk e humbet me `pwritev` në XNU, as argumenti i zhvendosjes nuk e mbulon përmbajtjen ekzistuese.
- Dallimet e platformave të bashkueshme: dallimet Linux dhe Darwin si `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` mbahen në degët `cfg` të `hio_posix`, ky paket merr përgjegjësi vetëm për orkestër dhe ciklin jetësor të dorëzimeve.

## Kontrolli i veçorive

| Emri i veçorisë | Aktivizon bashkë | Aftësi të reja |
| ---------- | -------- | -------------------------------------------------------------- |
| Veçori parazgjedhje zbrazët | Asnjë       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Synet jo-Unix nuk kompilojnë asnjë modul, crate mund ende të ndërtohet normalisht, e lehtësuar për kontrollimin e fshirave në tërë hapësirën e punës.

## Struktura e skedarëve

- `src/lib.rs`: organizimi i moduleve dhe kontrolli i platformave.
- `src/pool.rs`: baza e diskut me ngarkim nën vullnet, dy unaza SPSC, dërgimi, anulimi, rikthejta dhe punësit.
- `src/file.rs`: dorëzimi `BlockFile` me përshkrues të ndarë përmes anulimit.
- `src/op/`: operacione gjenerike `FsDriver`/`FsExtDriver` të `FsBlockHost`, `file.rs` / `dir.rs`, si dhe `impl_fsblock_file!`, `fs_driver_impl!` dhe `fs_ext_driver_impl!` në `macros.rs`.

## Përdorimi dhe interfaci

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Dorëzimi minimal i zgjimave: pas përfundimit të operacionit nga baza e diskut, e zgjon ciklin e ngjarjeve që i përket.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Ndërtimi fillon punësin; operacionet e mëvonshme të skedarëve dërgohen uniformisht në dy unaza SPSC.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Baza e diskut

`FsPool::start` nis telashen e vetme të punës; `submit` dhe `submit_batch` kthejnë `FsFuture`, ndërsa hedhja e `future`-ut e anullon. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` dhe `worker_qos` shfaqin gjendjen e veprimit, ndërsa `reclaim_idle` rikthen slotet e papërdorura.

### Dorëzimet e skedarëve

`BlockFile::from_owned_fd` mbështjet përshkruesin, `cloned_fd` operacionet në rrugë çdo i mban një `Rc<OwnedFd>`, `detach_fd` e zëpërdor përshkruesin para mbylljes; `belongs_to` vlerëson nëse dorëzimi i përket driverit aktual.

### Operacionet e driverit

`FsBlockHost` nxerr abstrakcin e cilit i mbrapme dhe puçin e dysku; funksionet gjenerike si `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` në `hio_fsblock::op` i dorëzojnë kërkesat në puçin dhe kthejnë implementime të plota `FsDriver`/`FsExtDriver`. `run_fd_blocking` lejon që një mbyllje të hyjë në thread-in e punës duke mbajtur `Rc<OwnedFd>`, `file_target` verifikon fillimisht përkatësin e dorezës dhe pastaj merr përshkruesin.

Operacionet që kthejnë `()` ose `bool` kalojnë përmes `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` janë variantet e tyre me deskriptor): rezultati kthehet së bashku me elementin e përfunduar, pa ndarë më një slot të veçantë për rezultatin.

Leximi dhe shkrimi me shpërndarje-grupim zbërthejnë tamponin drejtpërdrejt në tabelën e segmenteve të grumbulluar; struktura e tabelës së segmenteve përputhet me `iovec`-un e bërthamës, ndërsa vektorët që tejkalojnë kapacitetin e shtresës nuk ndërtojnë më një tabelë të ndërmjetme të fetaëve.

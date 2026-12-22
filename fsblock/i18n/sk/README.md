# hio_fsblock

Blokujúci súborevý engine zdieľaný backendmi s pripravenosťovou slučkou v hio, opakovane použiteľný Linuxom `epoll` aj macOS `kqueue`: lenivo spúšťaný diskový pool s jedným pracovním vláknom, medzilákno zrušiteľno bezpečné súborevé úchytky a generická implementácia `FsDriver` a `FsExtDriver`.

Pripravenosťová slučka nemôže priamo ovládať bežné súbory, preto všetky potenciálne blokujúce volania sa odovzdávajú pracovnému vláknu diskového poolu. Po centralizácii engine na jednom mieste oba backends udržiavajú iba slučku udalostí a tabuľku pripravenosti, už neobsahujú vlastnú kópiu súborového systému.

## Kľúčové vlastnosti

- Diskové pole s línym spustením: `FsPool` vytvorí jediné pracovné vlákno až pri prvej súborovej operácii; čisto sieťové cykly nezaberajú diskové vlákno ani kruhovú pamäť.
- Odvodový hák: `FsPool` implementuje `hio_trait::AuxDrain` (preexportované z `hio_posix::aux`), slučka pripravenosti vyprázdni dokončené položky pred usnutím.
- Slot prstencového radu cache: jadro a pracovné vlákno odovzdávajú úlohy cez dva 128 B zarovnané prstence typu SPSC, `FsOp`, `SubJob` a `DoneJob` sú obmedzené na jeden rad cache.
- Zrušiteľno bezpečná úchytka: `BlockFile` zdieľa deskriptor cez `Rc<OwnedFd>`, keď sa neskôr uvoľní, bežné operácie stále držia deskriptor, až posledný vlastník ho skutočne zavrie.
- Buffery zostávajú v príslušnom jadre: rozložené buffery obnoví a uvoľní ochranný mechanizmus [hio_slab](https://docs.rs/hio_slab) pri dokončení alebo zrušení; zanechané záťaže čakajú pri slote a vždy sa zrušia v jadre, kde boli vytvorené.
- Zjednotené súborevé kontrakty: `FsBlockHost` abstrahuje backend slučku a diskový pool, modul `op` genericky implementuje open/read/write/sync/alloc/advise/stat, operácie s adresármi, rozptýlený/zbieraný čítanie a zápis, zámkovanie bajtových rozsahov a operácie s odkazmi.
- Semantika zápisu na koniec: rozptýlený zápis cez úchytku s pridaním prechádza cez `writev`, `O_APPEND` sa na XNU nestratí kvôli `pwritev`, parameter ofsady neprepiše existujúci obsah.
- Internalizácia platformných rozdielov: rozdiely medzi Linuxom a Darwinom, ako `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE`, zostávajú v `cfg` vetvách v `hio_posix`, tento balík zodpovedá iba za plánovanie a životný cyklus úchytiek.

## Bránenie vlastností

| Názov vlastnosti | Súčinne zapnuté | Nové schopnosti |
| ---------- | -------- | -------------------------------------------------------------- |
| Predvolaný prázdny trait | žiadny | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Ne-Unixové ciele nekompilujú žiadne moduly, crate sa rovnako buduje, čo uľahčuje kontrolu rezov celého workspace.

## Usporiadanie súborov

- `src/lib.rs`: organizácia modulov a platformné bránenie.
- `src/pool.rs`: lenivo spúšťaný diskový pool, dva SPSC prstence, odovzdávanie, zrušovanie, reklamacia a pracovné vlákno.
- `src/file.rs`: úchytka `BlockFile` s medzilákno zrušiteľno zdieľaným deskriptorom.
- `src/op/`: `FsBlockHost`, generické operácie `FsDriver`/`FsExtDriver` v `file.rs` / `dir.rs` a `impl_fsblock_file!`, `fs_driver_impl!` a `fs_ext_driver_impl!` v `macros.rs`.

## Použitie a rozhranie

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimálna budícka úchytka: diskový pool po dokončení operácie s ňou prebudí príslušnú slučku udalostí.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konštrukcia okamžite spustí pracovné vlákno; ďalšie súborevé operácie sa jednotne odovzdávajú do dvoch SPSC prstencov.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diskový pool

`FsPool::start` spustí jediné pracovné vlákno; `submit` a `submit_batch` vracajú `FsFuture`, zahodenie future znamená zrušenie. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` a `worker_qos` odhaľujú prevádzkový stav, `reclaim_idle` obnovuje voľné sloty.

### Súborevé úchytka

`BlockFile::from_owned_fd` zabali deskriptor, `cloned_fd` – bežné operácie každý držia jeden `Rc<OwnedFd>`, `detach_fd` odtrhne deskriptor pred zavretím; `belongs_to` zistí, či úchytka patrí aktuálnemu ovládaču.

### Operácie ovládača

`FsBlockHost` abstrahuje backend slučku a diskový pool; generické funkcie v `hio_fsblock::op`, napr. `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir`, odovzdávajú požiadavky do poolu a vracajú kompletné implementácie `FsDriver`/`FsExtDriver`. `run_fd_blocking` umožní uzáveru vstúpiť do pracovného vlákna pri držaní `Rc<OwnedFd>`, `file_target` najprv overí prislúchosť handlesu a až potom získa deskriptor.

Operácie, ktoré vracajú `()` alebo `bool`, bežia cez `run_blocking_unit_with` / `run_blocking_bool_with` (verzie pre popisovače: `run_fd_blocking_unit` / `run_fd_blocking_bool`): výsledok sa vracia spolu s dokončenou položkou, samostatný výsledkový slot sa už neprideluje.

Rozptýlené čítanie a zápis priamo rozkladá vyrovnávacie pamäte do poolovanej segmentovej tabuľky; usporiadanie segmentovej tabuľky zodpovedá jadrovému `iovec` a vektory presahujúce kapacitu riadku už nevytvárajú medzistavu plôch.

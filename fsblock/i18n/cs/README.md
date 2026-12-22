# hio_fsblock

Blokující souborový engine sdílený backeny typu ready v hio, opoužitelný přes Linux `epoll` a macOS `kqueue`: lenivě spouštěný diskový pool s jedním pracovním vláknem, souborové handle odolné vůči zrušení napříč vlákny a univerzální implementace `FsDriver` a `FsExtDriver`.

Ready smyčka nemůže přímo ovládat běžné soubory, proto se všechny potenciálně blokující volání předávají pracovnímu vláknu diskového poolu. Po sjednocení engine na jednom místě backeny drží jen smyčku událostí a ready tabulku a nemusí již každý držet vlastní kopii souborového kódu.

## Základní vlastnosti

- Líné spuštění diskového poolu: `FsPool` vytváří jediné pracovní vlákno až při první souborové operaci; čistě síťové smyčky nezabírají diskové vlákno ani paměť prstence.
- Drainovací hák: `FsPool` implementuje `hio_trait::AuxDrain` (přesydlovaný z `hio_posix::aux`), připravenostní smyčka vyprázdní dokončené položky před usnutím.
- Jednotlivý cache‑line kroužkový slot: jádro a pracovní vlákno vyměňují úkoly přes dva 128 B zarovnané jedno­producent/jedno­spotřebitel kroužky; `FsOp`, `SubJob` a `DoneJob` jsou omezeny na jediný cache line.
- Zrušení­bezpečné handle: `BlockFile` sdílí deskriptor přes `Rc<OwnedFd>`; při budoucím zahození zůstanou in‑flight operace s deskriptorem pevně svázané a teprve poslední vlastnitel jej skutečně zavře.
- Bufery zůstávají na svém jádře: rozložené bufery jsou střežovými objekty [hio_slab](https://docs.rs/hio_slab) při dokončení nebo zrušení znovu sestaveny a uvolněny; opuštěné nákladiny se parkují vedle slotu a vždy se destrukují na jádře, které je vytvořilo.
- Univerzální souborová smlouva: `FsBlockHost` abstrahuje backendovou smyčku a diskový pool; modul `op` genericky implementuje open/read/write/sync/alloc/advise/stat, adresářové operace, scatter‑gather čtení a zápis, zamykání bajtových rozsahů a odkazové operace.
- Sémantika připojení: scatter zápis na handle s příponou jde přes `writev`; `O_APPEND` se na XNU neztratí kvůli `pwritev` a parametr posuvu nepřepíše existující obsah.
- Zahrnutí platformních rozdílů: rozdíly mezi Linuxem a Darwin pro `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` zůstávají ve `cfg` větveh `hio_posix`; tento balíček se stará pouze o plánování a životní cyklus handle.

## Vlastnostní přepínače

| Název vlastnosti | Souvisle aktivuje | Nové schopnosti                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Výchozí prázdný feature | Žádný       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Ne‑Unixové cíle nekompilují žádný modul; crate se stále staví bez problémů, což usnadňuje kontrolu celého workspace pro jednotlivé úseky vlastností.

## Rozvržení souborů

- `src/lib.rs`: Struktura modulů a platformní přepínače.
- `src/pool.rs`: Lenivě spouštěný diskový pool, dva SPSC kroužky, odesílání, rušení, sběr a pracovní vlákno.
- `src/file.rs`: Handle `BlockFile` sdílející deskriptor napříč rušením.
- `src/op/`: `FsBlockHost`, generické operace `FsDriver`/`FsExtDriver` v `file.rs` / `dir.rs`, a také makra `impl_fsblock_file!`, `fs_driver_impl!` a `fs_ext_driver_impl!` v `macros.rs`.

## Použití a rozhraní

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimální wake handle: diskový pool jím probudí svou event smyčku po dokončení operace.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konstrukt okamžitě spustí pracovní vlákno; další souborové operace se odesílají do dvou SPSC kroužků.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diskový pool

`FsPool::start` spustí jediné pracovní vlákno; `submit` a `submit_batch` vracejí `FsFuture` – zaházením future se operace zruší. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` a `worker_qos` odhalují stav běhu, `reclaim_idle` uvolňuje nevyužité sloty.

### Souborové handle

`BlockFile::from_owned_fd` zabalí deskriptor; `cloned_fd` drží pro každou in‑flight operaci vlastní `Rc<OwnedFd>`; `detach_fd` odpojí deskriptor před uzavřením; `belongs_to` zkontroluje, zda handle patří aktuálnímu řidiči.

### Operace řidiče

`FsBlockHost` abstrahuje backendovou smyčku a diskový pool; generické funkce `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` atd. v `hio_fsblock::op` odesílají požadavky do poolu a vracejí plné implementace `FsDriver`/`FsExtDriver`. `run_fd_blocking` umožní zavírácovému výrazu vstoupit do pracovního vlákna při držení `Rc<OwnedFd>`; `file_target` nejdřív ověří vlastnictví handle a teprve poté získá deskriptor.

Operace vracející `()` nebo `bool` používají `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` jsou jejich popisovačové ekvivalenty): výsledek se vrací spolu s dokončenou položkou, samostatný slot pro výsledek se již nealokuje.

Hashované čtení a zápis bufery přímo dekompozuje do poolované tabulky segmentů, jejíž uspořádání odpovídá vnitřní struktuře `iovec` v jádru; vektory překračující kapacitu řádku už netvoří meziproduktovou tabulku řezů.

# hio_fsblock

Заеднички блокирачки фајл-движок за ready-типовите backend на hio, споделен преку Linux `epoll` и macOS `kqueue`: лени пул за диск со една работна нишка, фајл-handles безбедни при меѓунишко откажување, и генеричка имплементација на `FsDriver` и `FsExtDriver`.

Ready-циклусот не може директно да поведе обични фајлови, па сите повици што можат да блокираат се предаваат на работната нишка на диск-пулот. Кога движокот ќе се собере на едно место, двете backend-ови задржуваат само event циклус и ready-табела и не чуваат по примерок filesystem код.

## Клучни карактеристики

- Лењо стартување на пулот за дискови: `FsPool` ја создава единствената работна нишка дури при првата операција со датотека; чистиот мрежен циклус не користи ниту дисковни нишки, ниту ring меморија.
- Хук за празнеење: `FsPool` имплементира `hio_trait::AuxDrain` (повторно извезен од `hio_posix::aux`), циклот за готовост ги празнева завршените ставки пред да заспие.
- Ring-slot од еден cache line: јадрото и работната нишка разменуват задачи преку две 128 B поравнати SPSC ring-ови; `FsOp`, `SubJob` и `DoneJob` се држат во еден cache line.
- Handle безбеден при откажување: `BlockFile` го споделува descriptor-от преку `Rc<OwnedFd>`; дури и откако ќе се отфрли, втек операциите го фиксираат descriptor-от и само последниот сопственик го затвора навистина.
- Буферите остануваат на нивното ядро: распаканите буфери преку [hio_slab](https://docs.rs/hio_slab) guard-ови се реконструираат и ослободуваат при завршување или откажување; напуштениот товар се паркира до слотот и секогаш се деструктуира на јадрото што го создало.
- Унифициран фајл-договор: `FsBlockHost` го апстрахува backend-циклусот и диск-пулот; `op` модулот генерички ги имплементира open/read/write/sync/alloc/advise/stat, директориум-операции, scatter/gather read/write, byte-range locks и link-операции.
- Апенд-сметака: scatter write на append handle-ови оди преку `writev`; `O_APPEND` не се отфрла поради `pwritev` на XNU, ниту offset-аргументот ги преписува постојните содржини.
- Платформени разлики концентрирани: разликите меѓу Linux и Darwin како `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` остануваат во `cfg` гранките на `hio_posix`; овој пакет одговара само за распоредување и животен циклус на handle-ови.

## Feature-контрола

| Карактеристика | Активира и | Нова функционалност |
| ---------- | -------- | -------------------------------------------------------------- |
| Подразбирана празна функција | Нема       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

На не-Unix цели не се компајлира ниту еден модул; crate-от сепак се гради нормално, за полесен целост workspace slice-чек.

## Организација на фајлови

- `src/lib.rs`: организација на модули и platform-контрола.
- `src/pool.rs`: лени пул за диск, две SPSC ring-ови, submit, cancel, reclaim и работна нишка.
- `src/file.rs`: `BlockFile` handle со descriptor споделен безбедно при откажување.
- `src/op/`: `FsBlockHost`, генерички операции на `FsDriver`/`FsExtDriver` во `file.rs` / `dir.rs`, како и `impl_fsblock_file!`, `fs_driver_impl!` и `fs_ext_driver_impl!` во `macros.rs`.

## Употреба и интерфејс

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Минимален wake handle: кога диск-пулот ја заврши операцијата, со него се буди event циклусот на кој припаѓа.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Конструкцијата го стартува работната нишка; понатамошни фајл-операции се submit-аат на двете SPSC ring-ови.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Диск-пул

`FsPool::start` ја стартува единствената работна нишка; `submit` и `submit_batch` враќаат `FsFuture`, а отфрлањето на future значи откажување. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` и `worker_qos` ги изложуваат работните состојби, а `reclaim_idle` ги враќа слободните слотови.

### Фајл handle

`BlockFile::from_owned_fd` го обвезува descriptor-от; `cloned_fd` – секоја втек операција држи по еден `Rc<OwnedFd>`; `detach_fd` го скинува descriptor-от пред затворање; `belongs_to` проверува дали handle-от му припаѓа на тековниот driver.

### Driver-операции

`FsBlockHost` абстрактира циклусот на задниот крај и дисковот базен; генеричките функции како `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` во `hio_fsblock::op` ги поднесуваат барањата во базенот и враќаат целосна имплементација на `FsDriver`/`FsExtDriver`. `run_fd_blocking` овозможува затворање да влезе во работен текст додека држи `Rc<OwnedFd>`, а `file_target` прво го проверува сопството на рачката, а потоа го земи дескрипотот.

Операциите што враќаат `()` или `bool` минуваат преку `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` се дескрипторските верзии): резултатот се враќа заедно со завршената ставка, без посебно доделување на слот за резултат.

Распрсаното читање и запишување директно ги расчленува баферите во пулската табела на сегменти; распоредот на табелата е во согласност со јадрениот `iovec`, а за векторите што го надминуваат волумот на содржината, исто така не се гради посредна табела на исечоци.

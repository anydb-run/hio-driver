# hio_fsblock

ម៉ាស៊ីនបញ្ជាឯកសារ blocking ដែល backend ប្រភេទ readiness របស់ hio ចែករំលែក ដោយវិញ្ញាបនប្រើ Linux `epoll` និង macOS `kqueue` រួមបញ្ចូល៖ disk pool worker thread តែមួយដែល lazy start ប្រអប់ឯកសារ cancellation-safe cross-thread ព្រមទាំងការអនុវត្តទូទៅរបស់ `FsDriver` និង `FsExtDriver`។

readiness loop មិនអាចបញ្ជាឯកសារធម្មតាបានដោយផ្ទាល់ ដូច្នេះការហៅដែលអាច blocking បានទាំងអស់ ត្រូវបានផ្តល់ឱ្យ worker thread របស់ disk pool។ បន្ទាប់ពីម៉ាស៊ីនបញ្ជាត្រូវបានផ្តុំទុកនៅកន្លែងតែមួយ backend ពីរមកទិចរក្សា event loop និង readiness table មិនរក្សា filesystem code មួយចម្លងទៀត។

## លក្ខណៈសំខាន់

- ប៉ូលថាសចាប់ផ្តើមយឺត៖ `FsPool` បង្កើតថ្នាំងកម្មការតែមួយនៅពេលប្រតិបត្តិការឯកសារលើកដំបូងប៉ុណ្ណោះ វដ្តបណ្តាញសុទ្ធមិនស៊ីថ្នាំងថាស និងអង្គចងចាំវដ្តទេ។
- ចាន់ស្ពោង៖ `FsPool` អនុវត្ត `hio_trait::AuxDrain`（ដោយ `hio_posix::aux` រុករកឡើងវិញ）វដល់ក្រុមហ្វឺរន៍ត្រៀមរួច ស្ពោងចេញរឿងដែលបានបញ្ចប់ មុនពេលសូម្បី។
- អាង ring cache line តែមួយ៖ core និង worker thread ប្តូរកិច្ចការតាម ring SPSC align 128 B ពីរ `FsOp` `SubJob` និង `DoneJob` ទាំងអស់កំណត់នៅក្នុង cache line តែមួយ។
- ប្រអប់ cancellation-safe៖ `BlockFile` ចែករំលែក descriptor ដោយ `Rc<OwnedFd>` ពេលត្រូវបាន drop ប្រតិបត្តិកម្ម in-flight នៅតែ pin descriptor ម្ចាស់ចុងក្រោយទើប close ពិត។
- Buffer នៅក្នុង core ម្ចាស់៖ buffer ដែលបាន deconstruct ដោយ [hio_slab](https://docs.rs/hio_slab) ត្រូវបាន reconstruct ដោយ guard នៅពេល complete ឬ cancel ហើយ release; ធាតុដែលបាន abandon stop នៅជិត slot ហើយជានិច្ច destruct នៅក្នុង core ដែលបាន construct វា។
- ពិស្យតកម្មឯកសារសរីរាង្គ៖ `FsBlockHost` រក្សា backend loop និង disk pool ម៉ូឌុល `op` អនុវត្ត open/read/write/sync/alloc/advise/stat directory operations vectored I/O byte-range locking និង link operations ដោយ generics។
- អត្ថន័យ append write៖ vectored write របស់ append handle ប្រើ `writev` `O_APPEND` មិនត្រូវបាន drop ដោយ `pwritev` នៅលើ XNU ទេ ហើយ offset parameter ក៏មិន overwrite មាតិកាដែលមានស្រាប់ទេ។
- ភាពខុសគ្នារវាង platform ត្រូវបានរក្សាត្រឹម៖ ភាពខុសគ្នារវាង Linux និង Darwin របស់ `sync` `alloc` `advise` `O_DIRECT`/`F_NOCACHE` ត្រូវបានរក្សានៅក្នុង `cfg` branch របស់ `hio_posix` កញ្ចប់នេះគ្រាន់តែខ្ចក់ dispatch និង handle lifecycle។

## Feature gate

| ឈ្មោះ feature | បើកជាមួយ | សមត្ថភាពថ្មី                                                    |
| ---------- | -------- | -------------------------------------------------------------- |
| លក្ខណៈទទេដោយលំនាំដើម | គ្មាន       | `FsPool`、`FsOp`、`FsFuture`、`FsOutcome`、`BlockFile`、`FsBlockHost`、`run_fd_blocking`、`detached_worker_cnt` |

គោលដៅមិនមែន Unix មិន compile ម៉ូឌុលណាមួយទេ crate នៅតែ build បានត្រឹមត្រូវ ងាយស្រួលសាកល្បង workspace ទាំងមូល។

## រចនាសម្ព័ន្ធឯកសារ

- `src/lib.rs` រចនាសម្ព័ន្ធម៉ូឌុល និង platform gate។
- `src/pool.rs` disk pool lazy start ring SPSC ពីរ submit cancel reclaim និង worker thread។
- `src/file.rs` ប្រអប់ `BlockFile` ដែលចែករំលែក descriptor ពេល cancel។
- `src/op/`៖ `FsBlockHost`、ការប្រើប្រាស់ទូទៅ `FsDriver`/`FsExtDriver` នៅក្នុង `file.rs` / `dir.rs` រួមទាំង `impl_fsblock_file!`、`fs_driver_impl!` និង `fs_ext_driver_impl!` នៅក្នុង `macros.rs`។

## ការប្រើប្រាស់ និង interface

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// ប្រអប់ wake តូចបំផុត៖ ប្រើវាដើម្បី wake event loop ម្ចាស់ បន្ទាប់ពី disk pool បញ្ចប់ ប្រតិបត្តិកម្ម។
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // construct ក្នុងពេលវា start worker thread; សកម្មភាពឯកសារបន្ទាប់ submit ទៅ ring SPSC ពីរ។
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### អាងថ្មី

`FsPool::start` ចាប់ផ្តើមថ្នាំងកម្មការតែមួយ; `submit` និង `submit_batch` បង្ហាញត្រឡប់ `FsFuture` ការបោះបង់ future គឺជាបញ្ឈប់។ `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` និង `worker_qos` បង្ហាញស្ថានភាពដំណើរការ ចំណែក `reclaim_idle` យកត្រឡប់ស្លត់ទទេ។

### ប្រអប់ឯកសារ

`BlockFile::from_owned_fd` ក្របសរសេរ descriptor `cloned_fd` in-flight operations នីមួយៗមាន `Rc<OwnedFd>` មួយ `detach_fd` ដក descriptor មុនពេល close; `belongs_to` វិភាគថា ប្រអប់ ប្រាស្រ័យ ប្រាប់ driver បច្ចុប្បន្ន។

### ប្រតិបត្តិកម្ម អប្បបរមា

`FsBlockHost` រៀបចំជាសិទ្ធិសាស្ត្រវដល់ក្រុមហ្វឺរន៍ backend និងអាវាល disk；អនុគមន៍ទូទៅដូចជា `file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_stat`、`fs_read_dir` នៅក្នុង `hio_fsblock::op` ដាក់សំណើទៅអាវាល រួចប្រគុនត្រឡូវិធីអនុវត្ត `FsDriver`/`FsExtDriver` ពេញលេញ។ `run_fd_blocking` ឱ្យ closure មួយចូលទៅក្នុង worker thread ខណៈដែលកាន់ `Rc<OwnedFd>` រួច `file_target` ផ្ទៀងផ្ទាត់សិទ្ធិម្ចាស់ handle រួចយក descriptor។

ប្រតិបត្តិការដែលបង្ហាញត្រឡប់ `()` ឬ `bool` ប្រើ `run_blocking_unit_with` / `run_blocking_bool_with` (`run_fd_blocking_unit` / `run_fd_blocking_bool` ជាកំណែ descriptor)៖ លទ្ធផលត្រូវបានបង្ហាញត្រឡប់ជាមួយធាតុដែលបានបញ្ចប់ មិនបែងចែកស្លត់លទ្ធផលដាច់ដោយឡែកទៀតទេ។

ការអាន/សរសេរសាយរាល់បំបែកប៊ូហ្វឺរដោយផ្ទាល់ចូលតារាងសេកស្ម៉ែនប៉ូល រចនាសម្ព័ន្ធតារាងសេកស្ម៉ែនដូចគ្នានឹង `iovec` របស់ kernel ហើយវ៉ិចទ័រដែលលើសមាត្រភពមាតិកាមិនបង្កើតតារាងស្លាយកណ្តាលទៀតឡើយ។

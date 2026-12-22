# hio_fsblock

hio የዝግጁነት-ላይ የተመሠረቱ ድረ-ገጽታዎች የጋር ያደረጉት የሳጮ የፋይል ሞተር፣ በ Linux `epoll` እና macOS `kqueue` የሚጠቀሙ፦ የዘፈቀደ-ጀማር የአንድ ሰራተኛ-ጥቅል የድርብ ፖል፣ ክራስ-ገጽታ ማፈረስ-ጣዕሳዊ የፋይል ሠንክፎች፣ እንዲሁም `FsDriver` እና `FsExtDriver` የአጠቃላይ አቀራረቦች።

የዝግጁ ዑጣቢያ ቀጥተኛ ፋይልን ማነቃት አይችልም፣ ስለዚሁ ሁሉም ሳጮ ሊሆን የሚችሉ ንደፋትዎች ወደ ሰራተኛ-ጥቅል ሰራተኛ-ገጽታ ይላከላሉ። ሞተሩ በአንድ ቦታ ተጠቋጭቶ ከዛሬ ገዲ፣ ሁለቱ ድረ-ገጽታዎች የክፍተቶች ዑጣቢያን እና የዝግጁነት ሠንጥቅን ብቻ ይይዛሉ፣ የፋይል-ስርዓት ኮድን በድግሞሽ አይቀበሉም።

## ዋና ድንቀቶች

- የዲስክ ፖልን በዘጠኝ ማስጀመር፦ `FsPool` የመጀመሪያውን የፋይል ኦፕሬሽን ሲያከናወን ብቻ የሥራ ቴራድን ይፈጥራል፤ በኔትወርክ ላይ ብቻ የሚከናወን ዑደት የዲስክ ቴራድንና የሪንግ ሜሞሪን አይጠቀምም።
- የማጽራት ማህበር፡ `FsPool` የ `hio_trait::AuxDrain`ን ያሳካል (በ `hio_posix::aux` ተመልሶ የተሰጠ)፣ የዝግጁ ዙር ወደ እብሮ መግባት ከወሰደ በፊት ሙሉ የተጠናቀቁን ውጤቶች ይጣፋል።
- አንድ ፋይን-ላይን የሮቅ-ቦታ፦ ገጽታ እና ሰራተኛ-ጥቅል በሁለት 128 B ተመሳሳይ-አቀማመጥ አንድ-ፍጠራ/አንድ-ጠቋሽ የሮቅ-ቦታዎች በመካከል ሥራዎችን ይያዛሉ፣ `FsOp`፣ `SubJob` እና `DoneJob` ሁሉም በአንድ ፋይን-ላይን ውስጥ ይገደባሉ።
- ለማፈረስ-ጣዕሳዊ ሠንክፎች፦ `BlockFile` በ `Rc<OwnedFd>` መግለጫዎችን ይጋራል፣ ትግባሬ-ጊዜ ላይ የታርፈው ተግባር ሌሎ እንደሆነ እና ላይ የመግለጫውን ይጠብቃል፣ የመጨረሻው ባለቤት ብቻ ሲጠብቅ ይጣፋል።
- ቀለማት በየተገኘቻቸው ገጽታ ላይ ይቆያሉ፦ የታፋ ያገጠሙ ቀለማት [hio_slab](https://docs.rs/hio_slab) የመመለስ መጠበቂያዎች በማጠናቀቅ ወይም በማፈረስ ሲደርስ ይገንባሉ እና ይጸዳሉ፤ ተተዋው በቦታው ዘንድ ይቆያል፣ እና ሁልጊዜ በምጣፀሩን ገጽታ ይፈጸማል።
- አንድ-ስርዓት የፋይል ንጽሕና፦ `FsBlockHost` የድረ-ገጽታ ዑጣቢያን እና የድርብ ፖልን ያጠቃል፣ `op` ዙፕሬስ በጀነሪክ open/read/write/sync/alloc/advise/stat፣ የዴሪክቶሪ ተግባራት፣ የጣራ-ፍጥር ሥነ-ጽሑፍ፣ የባይት-ወሰን ለቀይነት እና የገጽታ ተግባራትን ያቀርባል።
- የተጨማሪ-ጽሕፈት ሥነ-ጽሑፍ፦ የተጨማሪ ሠንክፎች የጣራ-ፍጥር ጽሕፈት በ `writev` ይሄዳል፣ `O_APPEND` በ XNU ላይ ከ `pwritev` ምክንያት አይጠፋም፣ የፍርሻ መለኪያም ቀድሞ ያለውን ይዘት አይጽፋም።
- የገጽታ ልዩነቶች በአንድነት፦ `sync`፣ `alloc`፣ `advise`፣ `O_DIRECT`/`F_NOCACHE` ወዘተ፣ Linux ከ Darwin ልዩነቶች በ `hio_posix` `cfg` ቅጽል ውስጥ ይቆያሉ፣ ይህ ክፍል የሚያደርገው ድርጅት እና ሠንክፍ ዕጣዕሽ ብቻ ነው።

## የባሪያ ገጽታዎች

| የባሪያ ስም     | የተገገፈ መግገፍ | አዲስ ችሎታ                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| የመጀመሪያ ጥግ ባህሪ | የለም       | `FsPool`፣ `FsOp`፣ `FsFuture`፣ `FsOutcome`፣ `BlockFile`፣ `FsBlockHost`፣ `run_fd_blocking`፣ `detached_worker_cnt` |

በ-Unix ያልሆኑ ዕድሎች ምንም ዙፕሬስ አይጠቀሙም፣ ክሬቱ ቆጣ ይገነባል፣ ሁሉንም የሥራ-ስፋት ቅርጫቶች ለመርፋት ተፈጻጭ ነው።

## የፋይል አቀማመጥ

- `src/lib.rs`፦ ዙፕሬስ ድርጅት እና የገጽታ ክፍት/ስስገጽታ።
- `src/pool.rs`፦ የዘፈቀደ-ጀማር የድርብ ፖል፣ ሁለት SPSC ሮቆች፣ ማስገባት፣ ማፈረስ፣ መመለስ እና ሰራተኛ-ጥቅል።
- `src/file.rs`፦ ክራስ-ማፈረስ መጋራት ምስክራት ካሉት `BlockFile` ሠንክፎች።
- `src/op/`፡ `FsBlockHost`፣ በ `file.rs` / `dir.rs` ያሉ ጀነሪክ `FsDriver`/`FsExtDriver` ተግባራት፣ እንዲሁም በ `macros.rs` ውስጥ `impl_fsblock_file!`፣ `fs_driver_impl!` ን `fs_ext_driver_impl!`።

## መጠቀም እና መደረሻ

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// ዝነኛ ጊዝ-ሠንክፍ፦ የድርብ ፖል ተግባር ሲጠናቅቅ በእርግጥ የከበጠውን ዑጣቢያ-ራዲያሊያን ይገብጭ።
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // መገንባት ሲጀምር ሰራተኛ-ጥቅል ይገነባል፤ ሁሉም የፋይል ተግባራት በሁለት SPSC ሮቆች ይላከላሉ።
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### የድርብ ፖል

`FsPool::start` ብቸኛውን የሥራ ቴራድ ይጀምራል፤ `submit` እና `submit_batch` `FsFuture`ን ይመልሳሉ፣ futureን ለመተው ማሰራራትን ያሰረዛል። `in_flight_cnt`፣ `live_slot_cnt`፣ `skipped_cancel_cnt` እና `worker_qos` የሥራ ሁኔታን ያጋልጣሉ፤ `reclaim_idle` ባለመጠቀም የቀሩትን ስሎቶች ይመልሳል።

### የፋይል ሠንክፎች

`BlockFile::from_owned_fd` ምስክራትን ይጠቃል፣ `cloned_fd` ገና-በሥራ ያሉ ተግባራት እያንዳንዱ `Rc<OwnedFd>` ይይዛል፣ `detach_fd` ከመጣፈት በፊት ምስክራቱን ይከፍላል፤ `belongs_to` ሠንክፉ በአሁኑ ገጽታ ከተገነባ ነገግ ያለው ይመሰክራል።

### የገጽታ ተግባራት

`FsBlockHost` የኋላ ገጽ ዙርን እና የዲስክ ጊጣጥን ያጭበላል፤ በ `hio_fsblock::op` ያሉ `file_open`፣ `file_read_at`፣ `file_write_at`፣ `file_sync`፣ `file_stat`፣ `fs_read_dir` ወዘተ ጀነሪክ ፈንክሽኖች ጥያቄዎችን ወደ ጊጣጥ ያስገባሉ፣ ሙሉ የ `FsDriver`/`FsExtDriver` ትተማሪ የሚመልሱት። `run_fd_blocking` አንድ ኮፊክል `Rc<OwnedFd>`ን ጠብቆ ወደ አላማኝ ጥቅስ መግባት ያስችለዋል፤ `file_target` መጀመሪያ የህንፃ ክብ ቅንብት በማረጋገጥ ከዚያ መግለጫዋን ይወስዳል።

`()` ወይም `bool`ን የሚመልሱ ኦፕሬሽኖች `run_blocking_unit_with` / `run_blocking_bool_with`ን ይጠቀማሉ (`run_fd_blocking_unit` / `run_fd_blocking_bool` የእነሱ የዲስክፕተር ስሪቶች ናቸው)፤ ውጤቱ ከተጠናቀቀው ነጥብ ጋር በመመለስ ይመለሳል፣ የውጤት ስሎትም በተናጠል አይመደብም።

የተበተነ ማንበብና ምዕራፍ ቡፈሩን በቀጥታ ወደ ፑል የተደረገውን የክፍል ዝርዝር ይከፋፍላል፤ የክፍል ዝርዝር አወቃቀር ከከርነል `iovec` ጋር ይስማማል፣ ከዳቦ የይዘት መጠን በሚበልጡ ቬክተሮችም መካከለኛ የሰሌዳ ዝርዝር አይገነባም።

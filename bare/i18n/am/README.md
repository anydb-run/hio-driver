# hio_bare

የhio ቀጥተኛ ማሽን እና unikernel ጀርባ። በቦርድ-ደረጃ ኮድ የሚቀርብ `BarePlatHook` በመጠቀም የኦፕሬቲንግ ሲስተም ጥሪዎችን ይተካል፦ ሞኖቶኒክ ሰዓት፣ `wfi` ረጅም እንቅልፍ እና በኮሮች መካከል ያሉ መታወሻዎች፣ እንዲሁም ለብሎክ መሣሪያዎችና ለኔትወርክ ካርዶች ሁለት የማጠናቀቂያ ቀለበቶች። የቮሉም መዘርዘር፣ የማስገጠም ትከሻ፣ የጋራ ማህደረ ትውስታ፣ የተግባር ምደባ፣ ኮንሶል እና ምልክቶች ወዘተ የዞን ችሎታዎች በመጨመር ሊሰሩ የሚችሉ የዞን ማጣጣሚያዎች አማካኝነት ይገናኛሉ፤ ሁሉንም መሣሪያዎች በአንድ መገናኛ ላይ መጫን አያስፈልግም።

መሣሪያው (driver) `core` እና `alloc` ብቻ ይጠቀማል፣ በ `target_os = "none"` ላይ በቀጥታ መጻመር ይችላል። ማስገባት ግን ጠባብ ጫማ (loop thread) ይቆጣጠራል፡ በሥሪያ-ጊዜ ከማስገባት ማስጀመሪያ ዘፈርቶችን ይወስዳል እና መሣሪያውን ያስገንዝባል፣ መሣሪያው ሲጨርስ ወደ ጥብቅ ሙረት ወራያ `BareDoneItem` ይመልሳል፤ ጥብቁ ደግሞ ያለ-ማዕድገያ፣ ያለ-ጠብቆ-ምስጠር ኢንተረፕት-ጎን ሥራዎችን ብቻ ያካሂዳል። ዘርፋዊ ጥብቆች በባቸው ነጠል ላይ በአንድ-ጊዜ (synchronous) ይሰራሉ፣ በቅጽል ጊዜ ቦርድ-ደረጃ ጠብቆችን መያዝ ይችላሉ፣ ነገር ግን ለማጠበቅ ወይም ለማረገግ አይችሉም።

## ዋና ባህሪያዎች

- ሁለት ማስገባት ወራያዎች እና ሁለት ሙረት ወራያዎች፡ ላብ-ሞዴል እና ኔት ወሰኖች በተገለጸ ማስጀመሪያ ይቀመጣሉ፣ ቦርድ-ደረጃ ኮድ በቅደም-ተከተል ዘፈርቶችን ይወስዳል፣ ኢንተረፕት-ጎን በኦ-ነጠል ቁልፍ (slot key) ሙረቶችን ይመልሳል።
- በፍላጎት ይሻሻላል ኦ-ነጠል ጡባ፡ መሣሪያው ሲጀምር ኦ-ነጠሎችን አይያዝም፤ ችሎታው ከመጀመሪያ ግራት ጀምሮ በገጽ-ገጽ (per page) እስከ `sq_cap` ወሰን ይሻሻላል፣ ኦ-ነጠል አድራሻ በሙሉ ዘፈርቶት ህይወት-ጊዜ ደረጃዊ ይቆያል።
- ኮድ ቁልፍ ዳግም-ጠቀም መከላከያ፡ ኦ-ነጠል ሲለቀቅ ኮድ ቁልፉ ይጨምራል፣ ሥራ በተቀረጸ በኋላ የዘጠበቀ ሙረት ምክንያቱም ኮድ ቁልፍ ስማይዛመድ ዘጠግ ሙረት ይቆጠራል፣ ዳግመ-ጠቀም ኦ-ነጠሉን አይተኛም።
- ዜሮ መጥፎ የማንቃት ሂደት፦ የማንቃት ኮድ እና የማጠናቀቂያ ቆጣጠራ በአንድ `AtomicU64` ውስጥ ይጫናሉ፤ በአንድ CAS ማሳወቂያውን ይወስዳሉ እና ዘመኑን ያሳድጋሉ፤ ከመተኛት በፊት በተመሳሳይ ቀለል ያለ ክልል ውስጥ ይፈተናል፤ ረጅም ጥብቃት `wfi` እና በኮሮች መካከል ያሉ መታወሻዎችን ይጠቀማል።
- ተገለጸ-ተገለጸ (orthogonal) ባህሪያት፡ `fs`፣ `net`፣ `watch`፣ `shm`፣ `proc`፣ `tty`፣ `signal` — እያንዳንዳቸው የራሳቸው ናቸው፤ በሥርዓታዊ ነገር ሁሉ ይዘጋሉ፣ ማንኛውንም ስብስብ ወደ `aarch64-unknown-none` እና `x86_64-unknown-none` መጻመር ይቻላል።
- የሚሰኩ የዘርፍ ሁኮች፦ `BareBlkVolumeHook`፣ `BareShmHook`፣ `BareProcHook`፣ `BareConsoleHook`፣ `BareSignalHook` በ`BareDriver::set_*_hook` ይሰካሉ፤ ሁክ ሲጎድል ተዛማጁ ችሎታ `Unsupported` ይመልሳል፣ `cap()`ም በዚህ ምክንያት ያንን ችሎታ ያሰናክለዋል።
- ህላት (handle) ባለታይ ምርጫ፡ መትከል ጠባብ እና ሳይግናል ጠባብ ህላቶች ባለታይ መለያ ይዘው ይቆያሉ፣ ለሌላ መሣሪያ ሲሰጡ `InvalidInput` ይመልሳሉ፣ ግልባጠ ኦ-ነጠሎችን በተሳሳብ አይንካሉ።
- ከስታንዳርድ ላይብረሪ ጥገኝነት የለም፦ የአሽከርካሪው የውስጥ ስህተት አይነቶች በእጅ የተጻፈ `Display` ትግበራ ይኖራቸዋል እና ወደ `hio_trait::IoError` ይቀየራሉ፤ የመሳሪያው የመጀመሪያ ሁኔታ ኮድ ይጠበቃል፤ የዶሜይን ወንጭፎች በቀጥታ `IoResult` ይመለሳሉ፥ የህዝብ በይነገጹ የውስጥ የስህተት enum አያጋልጥም።

## የባህሪ ቁጥጥር

| የባህሪ ስም   | አብሮ የሚከፈት     | የተጨመሩ ችሎታዎች                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| ነባሪ ባዶ   | የለም           | `BareDriver`、`BarePlatform`、`BareQueue`、`BareSubmitItem`、`BareDoneItem`、`BarePlatHook`、`BareNullHook`、`BareTopo`、`BareWake`、`slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`、`BareSock`、`BareUnboundSock`、`BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`、`BareFile`、`FsBulkDirDriver` እና `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`、`MountWatchDriver`、`BareDirWatch`、`BareMountWatch`、`BareRawHandle` |
| `shm`    | የለም           | `ShmDriver`、`BareShmRegion`、`BareShmHook` እና የማስተካከያ ቋሚዎች                    |
| `proc`   | የለም           | `ProcSpawnDriver`、`BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`、`BareRawGuard`、`BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`、`BareSignal`、`BareSignalHook`                            |

`hio_slab` የሚጨመረው እንደገና ጥቅም ላይ ሊውል የሚችል የስሎት ሰንጠረዥ በሚያስፈልግባቸው ቁርጥራጮች ውስጥ ብቻ ነው፤ `shm` እና `proc` ሙሉ በሙሉ በዶሜይን መንጠቆዎች ይሸፈናሉ፣ ይህን ጥገኝነት አያስገቡም።

## ፋይል አደራደረ

| ፋይል                     | ይዘት                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | ሞዱል ማስፈጸሚያ (exports) እና የሁክ መተግበሪያ።                                                 |
| `src/hook.rs`            | `BarePlatHook`፣ `BareDoneItem` እና ገጣፊ-ነጠላ `BareNullHook`።           |
| `src/driver/`            | `BareDriver`、`BarePlatform`、`BareTopo`、`BareWake`、የገላጭ ወረፋ እና በፍላጎት ላይ የሚያድግ የስሎት ሰንጠረዥ። |
| `src/future.rs`          | ሙረትን ጠብቆ የሚጠበቅ ሥራ፡ ሁኔታ፣ ቋሚ-ርዝማይ ውጤት፣ መነቃቂ-ማስታወቂያ እና ግራት-ማስታወቂያ።                 |
| `src/error.rs`           | ውስጣዊ ስህተት ምደባ እና ሙረት ሁኔታ ማስፈጸሚያ (decoding)።                                         |
| `src/event_queue.rs`     | መትከል፣ ገበታ እና ኮንሶል የሚጋሩ የስዕል ማስጀመሪያ።                                   |
| `src/op.rs`              | ዘፈርቶ አሰራር ኮድ፣ ምርጫ ውሽማ እና ሙረት ምልክት-ውሽማ።                                   |
| `src/fs.rs`              | `FsDriver` አሰራር እና `BareFile`።                                       |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` አሰራር፡ ትርፍ-ገበታ እና ቮልዩም መረጃ።                           |
| `src/net.rs`             | `NetDriver` አሰራር፣ `BareSock`፣ `BareUnboundSock` እና `BareBufPool`።    |
| `src/watch.rs`           | `WatchDriver` አሰራር፣ `BareDirWatch` እና የገበታ ስዕል ማስጀመሪያ።                  |
| `src/mount.rs`           | `MountWatchDriver` አሰራር፣ `BareMountWatch` እና ቁል-ሞታታ (hotplug) ስዕል ማስጀመሪያ።         |
| `src/shm.rs`             | `ShmDriver` አሰራር እና `BareShmRegion`።                                 |
| `src/proc.rs`            | `ProcSpawnDriver` አሰራር እና መጨረሻ-ሁኔታ ጥያቄ።                               |
| `src/tty.rs`             | `TtyDriver` አሰራር፣ `BareRawGuard` እና የኮንሶል ስዕል ማስጀመሪያ።                  |
| `src/signal.rs`          | `SignalDriver` አሰራር፣ `BareSignal` እና ኢንተረፕት ብዘ-ማስገባት።                   |
| `tests/bare_sim.rs`      | ውሱጥ ምሳሌ-አሰራር፡ ሙረት ማስገባት፣ ነጠላ-ነጠላ መክፈቻ፣ ጊዜ-መፍጸማ እና ማቋረጥ።                         |
| `tests/bare_ext_sim.rs`  | ዘርፋዊ ጥብቅ ምሳሌ-አሰራር፡ ቮልዩም መጠባበቅ፣ መትከል፣ የተጋራ ገጽ፣ ሥራ፣ ኮንሶል እና ሳይግናል።             |

## ጥቀም እና መተግበሪያ

ቦርድ-ደረጃ ኮድ ጀምሮ ጥብቅ ያሰራል፣ ከዚያ መሣሪያውን ለጠባብ ጫማ ያስገድማል፡

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// ቦርድ-ደረጃ ጥብቅ ቁርጥ፡ እያንዳንዱ ዘዴ ተመጣጣኝ መሣሪያን ያነቃ ወይም ያቀርባል።
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // ቦርድ-ደረጃ ቶምሪን ያነቃ
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // ማስተነባከያ ኮድ ቁልፍን ዳግም ይረግጥ፣ ከዚያ `wfi` ወይም `hlt`
  }

  fn ipi_wake(&self, _core: CoreId) {
    // ነጠላ-ነጠላ መክፈቻ ያነቃ
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // ተጠቃሽ ላብ ሙረቶችን ወደ `out_li` ያዛውራል
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // ተጠቃሽ ኔት ሙረቶችን ወደ `out_li` ያዛውራል
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // ጠባብ ጫማ ጀምሮ ማጓጓዝ ዘፈርቶችን ያፋራል፣ በእነዚህ መሣሪያውን ያስገንዝባል፣ ከዚያ ሙረት ወይም ነጠላ-ነጠላ ማስተነባከያ እስኪመጣ ይጠብቃል።
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // በ `item_li[..n]` ላብ-ሞዴል ያስገንዝባል።
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` `Arc<dyn BarePlatHook>` ይቀበላል፤ ቦርድ-ደረጃ ኮድ ተመሳሳይ ጥብቅ ህላትን ለኢንተረፕት ማስገባት ለማቆየት ይችላል፣ ጠባብ ጫማው ግን `Rc<BareDriver>` ይቆጣጠራል።

### መሣሪያ

- `new` / `new_on`፡ በ `DriverCfg` መሣሪያ እና ማስተነባከያ ህላት ይፈጥራል፣ ሎጂካል ነጠላ በሥርዓታዊ ዜሮ ነው።
- `with_shared_hook`፡ የተጋራ ጥብቅ በመጠቀም መሣሪያ ይፈጥራል፣ በቦርድ-ጎን ኢንተረፕት መእተዊን ለማቆየት ማረጋገጫ።
- `now_ns`፡ ቦርድ-ደረጃ ጥብቅ ሰዓትን ያነቃ፣ በአግዛዊነት `Clock` ይፈጽማል።
- `flush_submit`፡ ማጓጓዝ ዘፈርቶችን ወደ ግሁላ-ሚያዝ ማስገባት ማስጀመሪያ ያዛውራል፤ `submit_all` ሀሳት ሲሆን በእያንዳንዱ ውስጥ ከ 32 በታች ያዛውራል።
- `drain_blk_submit_li` / `drain_net_submit_li`፡ በመሣሪያ ምደባ ዘፈርቶችን ይወስዳል፣ የተጻጠረ ቁጥር ይመልሳል።
- `submit_wait`፦ መጀመሪያ ያቀርባል፣ ከዚያም ሁለቱን የማጠናቀቂያ ቀለበቶች ያጸዳል፤ ምንም ማጠናቀቂያ ከሌለ በጊዜ ገደብ መሠረት ወደ `wfi` ይገባል፤ በኮሮች መካከል የሚመጣ መታወሻ ከነቃ ደግሞ ዜሮ ይመልሳል።
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`፡ በመንገድ ላይ ያሉ ስሎቶች፣ ያረጁ ማጠናቀቂያዎች፣ ከስረዛ በኋላ በማጠናቀቂያ የሚለቀቁ ወላጅ አልባዎች፣ ጊዜያዊ የተከማቹ ገላጮች እና ለመውሰድ የሚጠበቁ ገላጮች ቆጣሪዎች።
- `local_wake`፡ ወደ ይህ ጠባብ የሚያመልክት `BareWake` ይመልሳል።
- `BareQueue` የብሎክ መሳሪያዎችን እና የኔትወርክ ማስገቢያ ወረፋዎችን ይለያል፤ `slot_leak_cnt` ድራይቨር ሲፈርስ ገና ያልተመለሱ ስሎቶችን ያሳያል፣ ለቦርድ ደረጃ ምርመራ የመፍሰስ ሁኔታን ለማረጋገጥ።

### መዋቅር እና ቶፖሎጂ

- `BarePlatform<H>` `Platform` ያሰራል፡ `probe_topo` ነጠላ-ነጠላ `BareTopo` ይመልሳል፣ `new_driver` `H::default()` በመጠቀም ጥብቅ ይገነባል፤ በሥሪያ-ጊዜ ፓራሜትሮች የሚፈልጉ ቦርዶች ቀጥታ `BareDriver::new_on` ይጠቀማሉ።
- `BareTopo::new` (እና `Default`) ነጠላ ኮር ተመሳሳይ አወቃቀር የአፈጻጸም ቶፖሎጂ ይገነባል፣ `with_cpu_li` በቦርዱ የቀረበውን የፕሮሰሰሮች ሰንጠረዥ ይቀበላል፤ `pin_current` የአሁኑን ኮር ይመዘግባል፣ `pin_verify` መዝገቡን ያረጋግጣል።
- `BareWake` የ`RemoteWake`ን ይተገብራል፦ `wake` የማንቃት ኮዱን ያሳድጋል እና በኮሮች መካከል የሚላከ መታወሻ ያነሳሳል፤ `wake_from_core` የመነሻው ኮር የባለቤት ኮር ከሆነ የሚቀርብ ምልክትን ብቻ ያስቀምጣል፣ መታወሻን ግን አያነሳሳም።

### ፋይል ሲስተም

`fs` ሲነቃ `FsDriver` ያሰራል፣ ህላት ዘይቤ `BareFile` ነው፣ `Cap::direct_io` ሀሳት ነው።

- ማጭበጀት፣ መነቃብት፣ ግራት፣ ማመጣጠን (sync)፣ ርዝመት ማስተዋወቅ፣ ቅድመ-ዝግመት (prealloc)፣ መጠቀሚያ-ምክረክስ እና ማዝገብ — ሁሉም በላብ-ማስገባት ማስጀመሪያ ይሄዳሉ፣ ማስታወቂያዎች እና መንገዶች በሙረት እስኪመጣ ይስራው ይቆያሉ።
- `file_stat` እና `fs_stat` መሣሪያው ወዲያው ሊከፍት `FileStat` ከኦ-ነጠል ውጤት ማስታወቂያ ይቅዳል፤ ውጤት ማስታወቂያ ቋሚ 128 ባይት ነው።
- `fs_mkdir`፣ `fs_mkdir_all`፣ `fs_unlink`፣ `fs_rmdir`፣ `fs_rename` እና `fs_sync_dir` — ሁኔታ ቁልፍን ብቻ ይመልሳሉ።
- `fs_read_dir` `Unsupported` ይመልሳል፡ የገበታ መዝገቦች ተለዋጭ-ርዝማይ ፋይል ስያሜ ያላቸው ናቸው፣ ቋሚ-ርዝማይ ዘፈርቶ ABI ማገልጽ አይችልም፣ ቦርዱ የራሱ መዝገብ ዴሌ-ፎርማት ያስፈልገዋል።

### ኔት

`net` ሲነቃ `NetDriver` ያሰራል።

- `sock_open` ሶክ-ሴት ቁጥሮችን ይመድባል እና ከኔት-ማስገባት ማስጀመሪያ ቁጥፊያ ዘፈርቶ ያስገባል፣ ምርጫ ውሽማዎች በ `op` ሞዱል ውስጥ፤ `sock_adopt` ያልተዋሃደ ህላትን ወደ ጠባብ-ባለታይ `BareSock` ይቀይራል።
- `buf_pool_new` `BareBufPool` ይመልሳል፣ የጥቅል ቁጥርን እና በእያንዳንዱ ጥቅል ባይቶችን ይመዘግባል፤ የጥቅል ቁጥር ወይም በእያንዳንዱ ጥቅል ባይቶች ዜሮ ሲሆን ይገልጣል። `ManagedBuf` `Vec<u8>` ነው።
- `sock_close` በኔት-ሙረት ወራያ ይሄዳል፣ ከጨረሰ ህላቱ ይመለሳል።

### ጠባብ (Watch)

`watch` ሲነቃ `WatchDriver` ያሰራል።

- `dir_watch_open` መንገድ እና ማጣሪያ ውሽማዎችን ይቆጥራል፣ ባዶ ማጣሪያ ይገልጣል፤ ቦርዱ በጠባብ ጫማ ገበታ ቅይጣት ሲያገኝ `inject_dir_event` ይደውላል፣ መሣሪያው ስዕልን ይቆጥራል እና ተመጣጣኝ ሥራ ያነቃል።
- ጠባብ ህላት ሲጠፋ የራሱን ስዕሎችን እና ጠባቂዎችን ያጽዳል፣ በግልጽ `dir_watch_close` ሳይጠራም ቆሻሽ አይቀርም።
- `dir_watch_next` በአንድ ኪውዝ ውስጥ ለዚያ መልካች ሁሉንም ክስተቶች ያወጋል። ማንኞቹም ብዙ ጥገቶች በአንድ ጊዜ ለተመሳሳይ መልካች ሊጠብቁ ይችላሉ፣ እያንዳንዱ ጠብቆ ነጻ ይዘገባል፣ ማጥፊት የራሱን ማጥባት ብቻ ያስወግዳል እና ቀሪ ክስተቶች አይተውም።
- `dir_watch_close` ኢድ-ፖቴንት (idempotent) ነው፣ ከተዘጋ በኋላ ስዕሎች ይቆራጻሉ፣ ያለፈው ጠባብ `Closed` ይመልሳል።
- `proc_wait_exit` እና `raw_fd_wait` የኔትወርክ ማጠናቀቂያ ቀለበትን ይከተላሉ፤ በቅደም ተከተል የመውጣት ሁኔታን እና የዝግጁነት ምልክቶችን ይተረጉማሉ። የጥንታዊ መግለጫ ትከሻ `BareRawHandle` ነው። ሕፃን ሂደት ሲወጣ ቦርዱ በኔትወርክ ቀለበት ውስጥ `PROC_WAIT` ማጠናቀቂያን ያስገባል፤ የማመሳሰያ ጥያቄ የሚከተል ክር የለም

### ዘርፋዊ ጥብቆች

የዶሜይን መንጠቆዎች ሁሉም በድራይቨሩ ውስጥ በ `&'static dyn` መልክ ይቀመጣሉ፣ በ `set_*_hook` ይገጠማሉ። ያልተገጠመ መንጠቆ ተጓዳኝ ጥሪው `Unsupported` እንዲመልስ ያደርጋል፣ `IoDriver::cap()` ተጓዳኙን ቢት ያጸዳል፤ `CAP` ቋሚው አሁንም የማጠናቀሪያ ጊዜ ባህሪያትን ያንጸባርቃል። `BareNullHook` የፕላትፎርም መንጠቆዎች ሙሉ ባዶ አተገባበር ነው፣ ለሙከራ እና እስካሁን ሃርድዌር ላልተገናኘ የቦርድ ደረጃ ጅምር ያገለግላል።

- `BareBlkVolumeHook` (`fs`/`watch`)፡ `read_dir_bulk` እና `volume_info` `FsBulkDirDriver` ያድሉ። `mount_list` ለመትከል ጠባብ መጀመሪያ-ምስል (initial snapshot) ይሰጣል። የገበታ መዝገቦች በቦርድ-ደረጃ ማንኛው-መነቃቂ ቮልዩም ደረጃ ቀጥታ ይፈጠራሉ፣ በላብ ዘፈርቶ አይሄዱም።
- `MountWatchDriver` (`watch`): `mount_watch_open` በመጀመሪያ ጊዜ ሲከፈት በሁክ ቅጹን ያሸነፋል፤ ቦርዱ ሞቅ ውጥለሽ ሲከሰት በ `inject_mount_event` ሪፖርት ያደርጋል፣ መንካሪው ቅጹን ያዘመናል ሁሉንም ጠብቃ ያለው ጥገቶችን ያስተዋውቃል፣ ማንኞቹም ብዙ ተመሳሳይ ጠብቆች ሊኖሩ ይችላሉ። የአንድ መልካች ቅጥብት ከ8 ያልፈ ቢሆን ወደ አንድ `Overflow` ይጥላል፣ ጠያቂው `mount_list` በደገሞፍ ማንብባ ይገባዋል። የመሣሪያው ልጥቅ ባለቤት መገለጫ ይያዛል፤ ሌላ መንካሪ ቢተሰደ `InvalidInput` ይመልሳል።
- `BareShmHook` (`shm`)፡ `shm_alloc` ከተያዘው የአካላዊ ገጽ ገንዳ ቀጥተኛ የካርታ መሠረት አድራሻ እና አካላዊ እጀታ ይመልሳል፤ ድራይቨሩ አሰላለፍን እና ርዝመትን ያረጋግጣል፣ `BareShmRegion` ሲፈርስ በ `shm_free` ኮታውን ይመልሳል። ነባሪ አሰላለፍ 4 KiB (`BARE_SHM_ALIGN`)፣ `shm_create_aligned` እስከ 16 KiB (`BARE_SHM_ALIGN_MAX`) ይደግፋል፤ `shm_from_raw` በ `shm_adopt` የተዛወረውን ክልል ይረከባል፣ ነባሪው `Unsupported` ይመልሳል።
- `BareProcHook`（`proc`）፦ `spawn` pid እና የመደበኛ ፍሰት ቧንቧ አያያዥን ይመልሳል፣ `signal` `ProcSignal`ን ያስተላልፋል፤ ልጅ ፕሮሰስ ሲወጣ ቦርዱ በኔትወርክ ቀለበት ላይ `PROC_WAIT` ማጠናቀቂያን ያስተላልፋል፣ በ`proc_wait_exit` ደግሞ `ProcExitStatus` ይገለበጣል።
- `BareConsoleHook` (`tty`): `info` `TtyInfo` ይመልሳል፣ `set_raw` ከፈጸፈ በፊት ያለውን መጀመሪያዊ ሁኔታ ይመልሳል፤ `BareRawGuard` ሲፈጠር ጠቆጣፊ በጣም ጠቆጣፊ በሆነ መልኩ ሁኔታውን ይመልሳል፣ በደህንነቱ ገባ ተኩሳት ለይቶ ሊገባ ይችላል። ቦርዱ የቁልፍ ጭንቀት፣ የማቋረጥ ቁልፍ ወይም የመስኮት መጠን ለውጥ በ `inject_tty_event` ሪፖርት ያደርጋል፣ `tty_next_event` ሁሉንም ጠብቃ ያለው ጥገቶችን ያስተዋውቃል፣ አንድ ጠብቆ ብዙ ተመሳሳይ ጠብቆችን ሊያገለግል ይችላል፤ የአንድ ክስተት ወሰን `BARE_TTY_EVENT_MAX` ነው፣ የክስተት ዓይነቶች `BareTtyEvent` / `BareTtyEventKind` ናቸው።
- `BareSignalHook`（`signal`）፦ የመቋረጥ አስተናጋጅ አቶሚክ ቢትማፕን ብቻ ያስቀምጣል፣ `take_pending` በሉፕ ኮር ላይ ያስወጣል፤ ድራይቨሩ እያንዳንዱን ምልክት ወደ ጠየቀው አድማጭ ይቆልፋል እና ተግባሩን ያነቃል፣ ተደጋጋሚ ምልክቶች ይዋሃዳሉ። `inject_signal` ለሉፕ ክር በቀጥታ ለማስተላለፍ ያገለግላል። የአድማጭ አያያዥም ባለቤትነትን ያረጋግጣል፣ የውጭ አያያዥ `InvalidInput`ን ይመልሳል።

## ዘፈርቶ ABI

`BareSubmitItem` `#[repr(C)]` 12-መስኮች ዘፈርቶ ነው (ከ `_pad` አጭር-ማላት መስክ ጋር)፣ `slot_key` ዜሮ መሆኑ ቁጥፊያ ብቻ ሆነ ሙረት አይመለስም ማለት ነው። `op` ሞዱል ደረጃዊ አሰራር ኮዶችን ይሰጣል፡

- ፋይል አሰራር 1 እስከ 16፣ ኔት አሰራር 32 እና 33፣ ጠባብ አሰራር 48 እና 49።
- `flag` መክፈቻ ምርጫዎችን፣ ማመጣጠን ደረጃ፣ መጠቀሚያ-ምክረክስ ወይም ዝግጁ አቅጣጫ ይቆጥራል፤ `handle` ፋይል፣ ሶክ፣ ጠባብ ወይም ሥራ ህላት ነው፤ `off` እና `arg0`፣ `arg1` ኦፍ-ሴት እና ተጨማሪ ስኬላርን ይቆጥራሉ፤ `addr` እና `len` መግቢያን ይገልጻሉ፣ `out_addr` እና `out_len` ቋሚ-ርዝማይ ውጤታትን ይገልጻሉ።

`BareDoneItem` `#[repr(C)]` 16-ባይት መዝገብ ነው፡ `slot_key` ኦ-ነጠሉን ይመለሳል፣ `res` ባይቶች፣ ህላት ወይም አሉታዊ ሁኔታ ነው፣ `flag` ዝግጁ ወይም መጨረሻ ምልክት ነው። አሉታዊ ሁኔታ ወደ `IoError` ይገልጣል፣ ጥንታዊ ኮድ ይጠበቃል።

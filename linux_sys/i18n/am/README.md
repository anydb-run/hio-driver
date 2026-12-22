# hio_linux_sys

የhio ራንታይም ለሊኑክስ ብቻ የሆኑ የስር ሥርዓት ቁጥብ ፊስ፣ በ`io_uring` ፋክሽናል ባክ-ኤንድ እና በ`epoll` ሪዲነስ ባክ-ኤንድ ሁለቱም የሚጠቀሙበት፦ ቶፖሎጂ ማግኘት፣ ሞኖቶኒክ ሰዓት፣ ኬርነል TLS፣ የዶቲሪ ትኩስ ክፍያ፣ ፕሮሰስ ፊላ፣ አናሞንየስ ጋራ መሸጫ፣ ሲግናል ኢንጂን፣ እና በ`inotify` እና `pidfd` መሠረት የፋይል እና የፕሮሰስ ማቆይያ።

ሁለቱ የሊኑክስ ባክ-ኤንዶች ፋክሽን ሜካኒዝም በተለየ መልኩ ነው፣ ግን በታችኛው የስር ሥርዓት ጥሪዎች በጣም ይመሳሰላሉ። እነዚህን ቁጥቦች በአንድ ቦታ ለማጠቃለል፣ ባክ-ኤንዶች የተቀሩት የኢቨንት ሉፕ እና የኮንትራክት መያያዚ ናቸው፤ ኬርነል ልዩነቶች በ`cfg` እና በፊቸር ጌቲንግ ይገለጹ።

## ጠቃሽ ሥርጭቶች

- ቶፖሎጂ በአንድ ጊዜ ሙሉ በሙሉ ይነባል፡ `probe_cpu_li` ኬርነል የሚገልጸውን የአፍቲኒቲ ማስክ እና sysfs ባህሪያት ብቻ ይነባል፤ የኮንቴይነር cpuset እና `taskset` ገደቦች በተፈጥሮ ሥራ ያደርጋሉ፤ ትልቅ/አትክልት ኩርጅ፣ NUMA ኖድ እና SMT ተመሳሳይ ኩርጅ ጥዮ በአንድ ጊዜ ይተርጎማሉ፣ `LinuxTopo` እና `LinuxClock` በቀጥታ `Topology` እና `Clock` ያገናዝባሉ።
- ኩርጅ ማገናኛ እና ሰዓት በተለይ፡ `pin_current` የአፍቲኒቲ ማስክ እና የሜሞሪ ፖሊሲ ያዋጣል፣ `confine_current` ትረድን በአንድ የCPU ጥቅል ላይ ይገድባል እና የሲኩዌሪንግ ተፈጥሯዊነት ያዞራል፣ `pin_verify` ያለው ትረድ በሌላ ነጠላ CPU ላይ ብቻ ተገናኝ ቢሆን ይረጋግጣል፣ `mono_now_ns` `CLOCK_MONOTONIC` ናኖሰከንዶችን ያነባል።
- የከርነል TLS የከርነል ABIን እንዳለ ያሳያል፦ `TlsCryptoInfo` እና ሦስቱ የመዝገብ ቁልፍ አወቃቀሮች በ `linux/tls.h` መሠረት በባይት በባይት ይደረደራሉ፤ መጠን፣ አሰላለፍ እና መፈናቀል በማጠናቀሪያ ጊዜ በማረጋገጫ ይረጋገጣሉ፤ የቁልፍ ባይቶች በመፍረስ ጊዜ በ volatile ጽሑፍ ወደ ዜሮ ይመለሳሉ። `probe_kernel_tls` በሂደት ውስጥ የአንድ ጊዜ ፍለጋ ውጤትን ያስቀምጣል፤ `install_ktls_stream` የፍሰት ያልሆነ አያያዥን ከተከለከለ በኋላ ወደ `install_ktls_key` ያስተላልፋል፤ ከተሳካ በኋላ በተቻለ መጠን `TLS_TX_ZEROCOPY` (የከርነል `TLS_TX_ZEROCOPY_RO`፣ 5.19+) እና `TLS_RX_EXPECT_NO_PAD` (6.0+) ይከፍታል፤ የቀድሞ ከርነል እምቢታ በመጫን ላይ ተጽዕኖ አያሳድርም።
- በፕሮሰስ ደረጃ የሲግናል ኢንጂን፡ `sigaction` ፕሮሰሰር ያልተታለመ የዘገይቶ ቁጥር ያገባል እና ተመዝግቧል በባለውን የመገጣጠሚያ ዲስክሪፕቶር ይጻፋል፤ `LinuxSignalState` በዘገይቶ መሠረት ኤሌቭሬሽን ወደ በመጠባቀቅ አዝርዝ ባት ያድሳል፣ `0 -> 1` መጫንት እና `1 -> 0` መመለስ አንድን የፕሮሰስ ሥራ ይጋራሉ።
- በአንድ ጉዞ የዳይሬክቶሪ ቅኝት፦ `read_dir_bulk` በአንድ የዳይሬክቶሪ ገላጭ ላይ `getdents64`ን በዑደት ያካሂዳል፤ እያንዳንዱ መዝገብ በተመሳሳይ ገላጭ ላይ በ `statx` ሜታዳታውን ይሞላል፤ የቀድሞ ከርነል ወደ `fstatat` ይመለሳል፤ የቡድን ማጠራቀሚያ በክር አካባቢ እንደገና ጥቅም ላይ ይውላል፤ ለመጀመሪያ ጊዜ ብቻ ይመድባል እና ወደ ዜሮ ይመለሳል። `volume_info` በ `statfs` እና `FS_IOC_GETFLAGS` ቦታን እና የፊደል መጠን ማጠፍን ይወስናል።
- ያልተፋለመ የፕሮሰስ ፊላ፡ የመንገድ ፍለጋ፣ የአካባቢ ማጣመር፣ የፓራሜተር ኮዲንግ፣ የተረከበ ዲስክሪፕቶር ማረጋገጠ እና የመደባባዒ ፍሰት ማገናኘት በ`fork` ከመጀመሪያው ሁሉ ያጠናቀቃሉ፤ ቤተሙታ ፕሮሰስ ዓፋዝ ሲግናል ትስፋፃ ሥር ሥርዓት ጥሪዎች ብቻ ይጓዛል፣ `execve` ሲከራከር በclose-on-exec ጌጣ-ሐጣ ወደ ቤተሙታ ይመለሳል እና ቤተሙታ ፕሮሰስ ይቆጣጠራል።
- የተከፋ ኢም-ጀት ጋራ መሸጫ፡ `shm_create` በ`memfd_create` ያዘጋጅሻል እና በ`F_SEAL_SHRINK` ይዘጋ፣ የ`/dev/shm` ስም ውድፊት እና ከመጥፋት ቅሪት ይከላከላል፤ `shm_from_raw` ባለቤትነት ሲሸጋ ዲስክሪፕቶር ትስፋፃ ማለት ከመጀመሪያው ይፈትሻል።
- የአንድ ዲስክሪፕተር ተከታይ፦ `LinuxDirWatch` አንድ ቢብሎኪንግ `inotify` ዲስክሪፕተር እና አንድ የከርነል watch መለያ ብቻ ይይዛል፤ የክስተት ስሞች በዋናቸው ባይቶች ይተረጎማሉ፤ `open_pidfd` እና `reap_pidfd` በ`pidfd` ሕፃን ፕሮሰሶች እስኪወጡ ድረስ ይጠብቃሉ፣ አሮጌ ከርነሎች ደግሞ ወደ `waitpid` ይመለሳሉ። በአንድ ሃንድል ላይ ያሉ ብዙ ጥበቃዎች በየራሳቸው ይመዘገባሉ፤ ማሰረዝ የዚህን የመዝገብ ጊዜ ብቻ ያስወግዳል፤ የፖሊንግ መሪነት ሽግግር ገና ሳይጠናቀቅ፣ በመዝገብ ቶከን መሠረት ወደ ቀጣዩ በሕይወት ላለ ጠባቂ ይተላለፋል።

## ፊቸር ጌቲንግ

| የፊቸር ስም    | በጋራ መገጣጠም         | አዲስ አቅም                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| ነባሪ ባዶ ባህሪ | የለም              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) እና የ `topo` ሞጁል (ቶፖሎጂ፣ የኮር ማሰር፣ `parse_cpu_list`፣ ሞኖቶኒክ ሰዓት) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`፣ `volume_info`                                                                  |
| `ktls`    | የለም               | የ `ktls` ሞጁል፦ `SOL_TLS`፣ `TCP_ULP`፣ `TLS_*` ቋሚዎች፣ የመዝገብ ቁልፍ አወቃቀር፣ `probe_kernel_tls`፣ `install_ktls_stream` እና `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`፣ `shm_create`፣ `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`、`hio_slab`、`parking_lot` | `LinuxSignal`、`LinuxSignalState` እና እንደገና የተገለጠ `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Linux ያልሆኑ ዒላማዎች ምንም ሞጁል አያጠናቅሩም፣ crate ግን በተለምዶ መገንባት ይችላል፣ ይህም መላውን የሥራ ቦታ በቁርጥ ለመመርመር ያመቻል።

## የፋይል አደረጃጀት

- `src/lib.rs`፡ የሞዱል አደረጃጀት እና ፊቸር ጌቲንግ።
- `src/topo.rs`፦ የቅርበት ጭምብል፣ የsysfs ትልቅ/ትንሽ ኮሮች እና NUMA ትንተና፣ ኮር ማሰር፣ አንድ ጊዜ ብቻ የሚሄድ ዜሮ ምደባ `parse_cpu_list`፣ የአሁኑ CPU፣ `LinuxTopo`፣ `LinuxClock` እና `mono_now_ns`።
- `src/eventfd.rs`፡ ሁለቱ የሊኑክስ ባክ-ኤንዶች የሚጋሯት የመገጣጠሚያ ሐስብ ተፈጥሮ እና መቅረፍ።
- `src/volume.rs`፡ የቮልዩም ብሎክ ጂኦሜትሪ እና ኬፕ-ፌደንግ ማግኘት፣ የትኩስ ዶቲሪ ምርመራ እና የማጠብሳት ስነት ለጋራ ጥቅም።
- `src/ktls.rs`፦ የከርነል TLS ቋሚዎች፣ የመዝገብ ቁልፍ አሰራር፣ `probe_kernel_tls`፣ `install_ktls_stream` እና `install_ktls_key` (የ`ktls` ባህሪ)።
- `src/signal.rs`፡ `sigaction` ፕሮሰሰር፣ የመገጣጠሚያ ዲስክሪፕቶር ጫጉ፣ በፕሮሰስ ደረጃ ሪጀስትሪ እና የሲግናል ጊክ (የ`signal` ፊቸር)።
- `src/fs_bulk.rs`፡ `getdents64` ትኩስ ምርመራ እና `statx` ሜታዳታ (የ`fs` ፊቸር)።
- `src/proc.rs`፡ ያልተፋለመ `fork`/`execve` ፊላ፣ የዲስክሪፕቶር ገርማ-ዝርዝር እና የሲግናል ማስገብያ (የ`proc` ፊቸር)።
- `src/shm.rs`፡ የ`memfd` የተከፋ ጋራ መሸጫ ንግግር፣ ግባ እና ማስተካከል (የ`shm` ፊቸር)።
- `src/watch.rs`፡ `inotify` ማውጫ ክትትል፣ `pidfd` የሂደት መውጣት ጥበቃ እና የጥሬ መግለጫ ፖሊንግ ማስክ (`watch` ባህሪ)፤ `drive_dir_watch`፣ `wait_proc_exit` እና `wait_raw_fd` በሁለቱ የሊኑክስ ጀርባዎች መካከል የቀሩትን የመጠበቅ ሂደት ልዩነቶች ብቻ ያሰባስባሉ።
- `src/mount.rs`፦ የ`/proc/self/mountinfo` ቅጽበታዊ ምስል፣ የተደረደረ ልዩነት እና `LinuxMountWatch` የመግጠም ክትትል (የ`watch` ባህሪ)።

## ጥቅም እና መረጃ

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // ኬርነል የአፍቲኒቲ ማስክ የሚቻላቸው ሎጂካል ኩርጅዎች ብቻ ያመልሳል፤ የኮንቴይነር cpuset እና taskset በተፈጥሮ ሥራ ያደርጋሉ።
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // ያለውን ትረድ ያገናኛል፣ እና በመለሱ ማረጋገጠ ያደርጋል።
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // ሞኖቶኒክ ናኖሰከንድ ሰዓት፣ ጅረት ያለው፣ ከተመሳሳይ ሰዓት አንበባዎች ብቻ ይነጻጸራል።
  let _now = mono_now_ns();
  Ok(())
}
```

### ቶፖሎጂ እና ሰዓት

`probe_cpu_li` የቻሉትን ሎጂካል ኩርጅዎች ያመልሳል፤ `LinuxTopo` እና `LinuxClock` በቀጥታ `Topology` እና `Clock` ያገናዝባሉ። `pin_current` ትረድ ያገናኛል፣ `confine_current` ትረድን በአንድ ጥቅል ኩርጅዎች ላይ ይገድባል እና የሲኩዌሪንግ ተፈጥሯዊነት ያዞራል፣ `pin_verify` በመለሱ ማረጋገጠ ያደርጋል።

### ኬርነል TLS

`TlsCryptoInfo` እና የመላኪያ/መቀበያ መዝገብ ቁልፎች በ`linux/tls.h` አቀማመጥ መሰረት ናቸው፣ `probe_kernel_tls` የአንድ ጊዜ ፍተሻ ውጤትን በመሸጎጫ ያስቀምጣል፣ `install_ktls_stream` መጀመሪያ የዥረት አያያዥውን ያረጋግጣል፣ ከዚያም `install_ktls_key` በሶኬቱ ላይ ቁልፉን ይጭናል።

### ዶቲሪ እና ፕሮሰስ ማቆይያ

`LinuxDirWatch::open` የ`inotify` ተከታይን ይፈጥራል፣ `drain_event_li` ክስተቶችን በዋናቸው ባይቶች ይተረጎማል፤ `open_pidfd` እና `reap_pidfd` ሕፃን ፕሮሰሶች እስኪወጡ ድረስ ይጠብቃሉ፣ አሮጌ ከርነሎች ደግሞ ወደ `waitpid` ይመለሳሉ። የጋራ ዲስክሪፕተርን በፖሊንግ ላይ የነበረ ሃንድል ሲዘጋ፣ የማንቃት ማሳወቂያ ይቀበላል እና የዝግ ሁኔታን ይመልሳል፤ የከርነል ተከታይን መስረዝ ከማንኛውም የማንቃት ኮልባክ በፊት ይከናወናል፤ በኮልባኩ ውስጥ ተመሳሳይ መንገድን እንደገና መከታተል ውጤታማነቱን ይጠብቃል።

### ጋራ መሸጫ

`shm_create` በ`memfd_create` ያዘጋጅሻል እና በ`F_SEAL_SHRINK` ይዘጋ፣ `shm_from_raw` ዲስክሪፕቶር ሲሸጋ ከመጀመሪያው ትስፋፃ ማለት ያረጋግጣል።

# hio_linux

hio ሪታይም ኦፕሬቲንግ ሲስተም ፋሴ፣ `io_uring` ሙሉ-ክነሚታ ኪደንስ-ሎፕ ከምኡም `epoll` ዝግጁ-ክነሚታ ኪደንስ-ሎፕ ይህብ። ትካፍል ጆፕሎጂ ትንቢት፣ ክሮስ-ፌድ ምንጋዝ፣ ቀዝሞ ፋይል-ስላት፣ TCP፣ ኮሪ TLS፣ UDP ባች-ፕሮሰሲንግ ከምኡም ስጥንት-ስብሰባ፣ Unix ዶሜን-ሶኬት ከምኡም ፋይል ኤሲንክ-ረሊ ተግባራት ንቅሉ ጆሬን ይህብ።

ሓደ ሪለዝ በዚ ውህደት ግዚያዊ ክምጣት ውሳነ ኦፐሬቲንግ ሲስተም ፋሴ ይህብ፦ ሓድስ ኮሪ `io_uring` ይጓዛ፣ ቅድመ ኮሪ ወይ ተጠገዝ ኮንቴይነር ተመላሽ `epoll` ይጓዝ። ክልቲኖም ሎፖች ሓደ ነጻ ግሌስ ዓይነታት ይጋራሉ፤ `LinuxDriver` ከምኡም ኩሎም ሔንድላት ኮምፒል-ግዚያዊ ፋሴ ኢንዉም ይኮኑ፣ ፕሮቶኮል ኬላ ውሁዳት ውዕሎ ምፍላጥ ኣየድገ።

ሙሉ-ክነሚታ ኮሪ ጥዋዕታታት ክምለሳ ክሳብ ማዕበል ከምኡም መግለጺ ኩነታት ይሕዙ፣ ቀላል ሲስተም ፌድ ድሕሪ ሓደ ሳጹን ኣይተኣተመን። `hio_linux` ሳጹን ኢንሳንስ፣ዝሓዘ ስላታት ከምኡም ማዕበል ፖል ብቀዝሞ ሓደ ስራሕ ጆሬን ይጠቕም፣ ክሮስ-ፌድ ክፋል ምንጋዝ ሔንድል `LinuxWake`; ምንጋዝ ቀዳሞት ሓባራዊ ኣቶሚክ ግሉጽ መጠን ይኸውን፣ ተመሳሳሊ ፕሮሰስ ስራሕ ጆሬን ብቐጥታ ብመስክ ሳጹን ሙሉ ክነሚታ ኪደንስ ክልኣክ ይኽእል።

## ዋና መኖያ ክፍሎች

- ክልተ-ፋሴ ኦቶማቲክ መጥቀም፦ `LinuxBackend` ኦቶ፣ ትጽቢት `io_uring` ከምኡም ትጽቢት `epoll`; ኦቶማቲክ ሞድ ትንቢት ውግባት ናብ ፕሮሰስ-ኣንፈት ሳድ-ሲክ ካሽ (ዘይፍለጥ፣ ዝተፈቕደ፣ ዘይተፈቕደ) ይኣትዉ። ዘይፍለጥ ግዜ ቀዳሞት `io_uring_disabled` ይኸትት፣ ካልኣይ ግዜ ሳጹን ይፈጥር፣ ተሳኢሉ ዝተፈቕደ፣ ተቐቢሉ ዘይተፈቕደ ይምዝግ; ዝተፈቕደ ግዜ ቀጥታ ሳጹን ይፈጥር፣ ኣብ ሪታይም ዝተወገደ ግዜ ዘይተፈቕደ ናብ ዝሓለፈ ይቕይር; ዘይተፈቕደ ግዜ ቀጥታ `epoll` ይጓዝ። ቅጠ ዝኾነ ሪሶርስ ክፍሊ ተመላሽ ጥራይ፣ ካሽ ኣይቕይርን።
- ጌፋ ማህፀን፦ `io_uring_setup` `ENOSYS`፣ `EPERM`፣ `EACCES` ወይ `EINVAL` ምስ ይመልስ ቅዳሓይድ ዘይተፈቕደ ተጠቒሱ ናብ `epoll` ይቕየር፤ `io_uring_disabled=2` ዘለዎ ሲስተም ትንቢት ኣየካይድን። ቅጠ ክፍሊ ወጻኢ ካልኣይ ጌፋታት ብዘይ ቀሊልታት ንላዕሊ ይኸዱ፣ ካሽ ኣየደልን።
- ሔንድል ክሮስ-ፋሴ ማህፀን፦ `epoll` ሎፕ ሶኬት ወይ ፋይል ናብ `io_uring` ገይደር ምምሓድ `InvalidInput` ይህብ፣ ናብቲ ሎፕ ዘይተኣለ መግለጺ ኣይገፍትን።
- ያለ መጨቀለያ ከርኔል መዋቅር፡ የቅረጽ ዝርዝር ክፍሎች፣ የተጠናቀቁ ዝርዝር ክፍሎችና የተጋራ ሉጅ ጫፎች በከርኔል አቢ-አይ-አይ በቫይት-ቫይት የተስማሙ፣ በኮምፒል-ታይም መጠንና አግድ ውጥረት የሚፈተሹ፣ በማናፈሻ መጨቀለያ ልብ አይደሉም።
- ተደጋጋም ስልጠና ውይይት፡ የሉጅ መነሻ በከርኔል ውግዛት ደረጃ መሠረት `EINVAL` ቅጣት ይመለሳል፤ ኦፐሬሽን ኮድ ፍለጋና የሉጅ መግለጫ መገልገል ሁሉም ይሞከራሉ እና ሲጠፉ ወደ ሁሉም-ሰው መንገድ ይመለሳሉ።
- ሙላቅ ኮር-ማሻገሪ አውጪ፡ `LinuxWake` የግንባታ ቅጣት፣ `eventfd` እና የግብይት ሉጅ መግለጫ ይይዛል፤ ግብይት ኮር ጫፍ ላይ ሲሆን የሲስተም ጠቋሚ አይነካም፣ ኮር-ማሻገሪ የሥራ ኮሮች በ`IORING_OP_MSG_RING` ያለ ሚሽን ማስገባት ይፈላጊ ይሸማላሉ፣ የመደበኛ ንጽሆች ወደ `eventfd` ይመለሳሉ።
- አሲንክሮነስ ማቋረጥና አትኩር መመለስ፡ `OpFuture` በእንቅብ ውጥረት ሲተባበስ የማከማቻ ባህሪን ወደ ክፍል አገልጋይ ያስገራ እና አሲንክሮነስ ማቋረጥ ይቀርጻል፣ ከርኔል ግድፍ መመልሱ ከተፈጸመ በኋላ የማከማቻ፣ የማከማቻ ሉጅ ማስተዋወቅ ወይም አዲስ የመቀበያ መግለጫ ይፈታግባል።
- የአንድ ጊዜ ማስገባት መጠበቅ፡ የማስታወቂያ ማጭማጭ እና የተዘጋጀ ማስገባት በአንድ `submit_and_wait(1, ...)` ውስጥ ወደ ኩርነል ይገባሉ፣ የመጠበቅ ዙር ለማስገባት ተጨማሪ የስርዓት ጥያቄ አይከፍልም።
- የጊዜያዊ መጋጠሚያ እንደገና ጠቀም፡ የታራራ መንገድ ክፍት እና ንክኪ የተሳሰረ-ተጠቃለለ በአኪተሩ ውስጥ `ScratchPool` ይካፈላሉ፣ የመንገድ መጋጠሚያ እና `iovec` ሰንጠባ ለአብዛኛዎቹ ዙሮች እንደገና ይጠቀማሉ፣ ሲቆዩም በመጠቀም ገደብ መከፋፋሊያ መመልሰ ይከናወናል።
- አንድ ሴት ፍለጋ፡ የተጠናቀቀ ውጤት በአንድ `get_checked_mut` ጊዜ በአንድ ጊዜ ትውድርን ይረዳል እና ሴቱን ይገኛል፣ ቀድሞ ተቆጥሮ ወይም ያልፈ ውጤቶች በቀጥታ ይገድላሉ፣ እንደገና ፍለጋ አይደለም።
- ተዛማጅ ፈራሽ፡ `LinuxFile` እና `LinuxSock` አንድ-አምሳሊ `Rc<OwnedFd>` ይካፈላሉ፣ በጊዜ ውስጥ ያሉ ተግባራት እያንዳንዳቸው ክሊኦን ይይዛሉ፤ `Drop` በጠቀሜታ ጊዜ በማሳሰቢያ ንጥረ ነገር ላይ የማሰቀሚያ ደህንነት ያለው ክፈት በ `file_drop` / `sock_drop` ይከናወናል፣ ማስጀመሪያ ሥርዓት አይጨምርም።
- ሁኔታ-ዝምድና የፈራሽ መመልሰ፡ `has_dirty_reclaim` `slab` ውስጥ መመለስ ይቻላሉ ገጻት ሲኖሩ፣ የመመለሻ መስጠት ክፍት ሲሆን ወይም የተዘጋጀ መጋጠሚያ በመጠቀም ገደብ ሲገፋ እንጂ ብቻ እውነት ይሆናል፣ ባዶ ዙር ስለዚህ ያለመዞር ገድ ሊጠብቅ ይችላል።
- ቅኑዕ ባህሪ ክፋላት፦ `uring`፣ `poll` ከምኡም `net`፣ `tcp`፣ `udp`፣ `uds`፣ `fs`፣ `ktls`፣ `signal`፣ `shm`፣ `proc`፣ `tty`፣ `watch` ብኣጋጣሚ ገዛእ-ራ ክፉት ኮምፒል ይኸውን፤ ዘይ-Linux ተቓራኒ ኮምፒል ንኹሉ ሲክ ጂክ ይገብር፣ ኣብ ላዕሊ ዳርጋ ስራሕ-ሓዘ ማህፀን ክሊ-ፕላቶም ትንቢት ከምዝግብር ይኽእል።
- የሃርድዌርና የአካባቢ ምርመራ፦ የጋራ ቶፖሎጂ ምርመራ በአንድ ማለፊያ ውስጥ ለሚፈቀዱ ሁሉም CPUዎች `cpu_capacity`ን ያንብባል፤ ስኔሽኑም የመጨረሻውን የPerf/Eff ምደባ በቀጥታ ይሰጣል (`/sys/devices/cpu_atom/cpus` ዝርዝርና የ`cpu_capacity` ከፍተኛና ዝቅተኛ እሴቶች፤ ሁለቱም መረጃ ከሌሉ Perf ተደርጎ ይቆጠራል)፤ የ`tune` ሞዱል በዚህ ፕሮሰስ cgroup v2 `cpu.max` (ወይም v1 `cpu,cpuacct` ሞንት ሥር ያለውን `cpu.cfs_quota_us`) የአባት ሰንሰለት በመከተል የCPU ኮታውን ይወስናል፤ የዝቅተኛ ኃይል ሁነታንም ከACPI የፕላትፎርም ደረጃዎች ወይም ከባትሪ ሁኔታ ይወስናል፤ `ProfileEnv` በ`hio` የመስራት ቤታት ተገንብቦ ሲሆን መሠረታዊ የገጽ መጠንና ቅድመ-ቅንብሮችን ብቻ ይይዛል፤ ኮታ፣ የዝቅተኛ ኃይል ሁነታና የቶፖሎጂ ስኔሽኖች ደግሞ `HardwareProfile`ን ሲገመት ይቀናበራሉ። `probe_eff_cpu_li` በአንድ ምርመራ ውስጥ የኃይል ውጤታማ ኮርዎችን ዝርዝር ይሰጣል፤ `confine_eff_cpu` የሚያጸጋግሙትን ወርከሮች በዚያው ስብስብ ውስጥ ይገድባል፤ `bind_local_numa` ለመጀመሪያው የሚፈቀድ ኮር NUMA ኖድ `MPOL_PREFERRED`ን ያስገባል፤ ቶፖሎጂውን አስቀድሞ ያዘው ጠሪ ደግሞ ኖዱን በቀጥታ ለመወሰን `bind_local_numa_node`ን ይጠቀማል፤ ከርነል ያልተደገፈ፣ ፈቃዱ ያልበቃ ወይም ኖዱ ከወሰን ውጭ ከሆነ `false` ተመልሶ ሳይሳክ ይቀራል።
- ሓባራዊ Linux ፕሪሚቲቭ፦ ጆፕሎጂ፣ ሰዓት፣ ሲግናል ኢንጂን፣ ባች ዲረክቶሪ ስካን፣ ፕሮሰስ ምፍጣር፣ ሓባራዊ ማዕበል፣ ፋይል ምክትታል ከምኡም ኮሪ TLS ብ [hio_linux_sys](https://docs.rs/hio_linux_sys) ብሓደ ገጾ ተግባራት ይግበር፣ እዚ ክሬት ቀዋሚት ምትእስሳር ከምኡም ምሕዋስ ጥራይ ይገብር።

## የክፍል መቆጣጠሪያ

- መነሻ ባህሪያት (`uring`፣ `poll`)፦ ሁለቱ ኋላ-ወገኖችን መምረጥ ይቻላል
- `uring` (ጋራኛ ክፈታው `hio_uring`)፦ የ`io_uring` የማጠናቀቅ ዙርና የ`hio_uring` የመነሻ ሬንግ ኦፕኮድ ቋሚዎች
- `poll` (ጋራኛ ክፈታው `hio_epoll`)፦ የ`epoll` የተዘጋጀ ዙር
- `net` (ጋራኛ ክፈታዎች `hio_posix/net`፣ ሁለቱ ኋላ-ወገኖች `net`)፦ ሁለቱ ኋላ-ወገኖች የሚጋሯቸው `UnboundSock`፣ `LinuxSock`፣ `LinuxBufPool`፣ `LinuxManagedBuf`፣ `LinuxManagedBufRaw`፤ የ`io_uring` ቋሚ የፋይል ስሎት ሰንጠረዥ
- `tcp` (ጋራኛ ክፈታዎች `net`፣ `hio_posix/tcp`፣ ሁለቱ ኋላ-ወገኖች `tcp`)፦ `TcpDriver`፤ በ`io_uring` የሚያስተዳደረው የባፈር ሬንግ የመቀበያ ፓኬጅ (ENOBUFSን እንደገና ማሟላትን ጨምሮ) እና `SEND_ZC`፤ በ`epoll` የተዘጋጀ የመላክና የመቀበያ ማንቀሳቀሻ
- `ktls` (ጋራኛ ክፈታው `hio_linux_sys/ktls`)፦ የ`SOL_TLS` / `TCP_ULP` ቁልፍ ማስገባት፤ `tcp`ም በተከታይ ከተከፈተ `LinuxSock` `AsKtlsFd`ን ያፈጻጸማል፤ ይህ ባህሪ ከተከፈተ `ktls_supported` የምርመራውን ውጤት ይገልጻል፤ `install_ktls` ደግሞ በ`install_ktls_stream` አማካይነት የመላክና የመቀበያ ቁልፎችን ያስገባል
- `udp` (ጋራኛ ክፈታዎች `net`፣ `hio_posix/udp`፣ ሁለቱ ኋላ-ወገኖች `udp`)፦ `UdpDriver`፣ የቡድን መላክና መቀበያ፣ `set_ttl` / `dont_frag_ok` እና ያለማጸጋግ ፈጣን የድንገተኛ መንገድ፤ `io_uring`ም GSO/GRO ስንጥቅና ማጠናቀቅን ይዟል
- `uds` (ጋራኛ ክፈታዎች `net`፣ `hio_posix/uds`፣ ሁለቱ ኋላ-ወገኖች `uds`)፦ የ`UdsDriver` አፈጻጸም፣ የ`AF_UNIX` መንገዶችና የአብስትራክት ሶኬት ያልተገጠሙ የማገናኘት፣ የመላክና የመቀበያ ሂደቶች
- `fs` (ጋራኛ ክፈታዎች `hio_posix/fs`፣ `hio_linux_sys/fs`፣ ሁለቱ ኋላ-ወገኖች `fs`)፦ `LinuxFile`፣ በተወሰነ ነጥብ የሚሠራ የ`FsDriver` ማንበብና ማጻፍ፣ `O_DIRECT`፣ `fsync`/`fdatasync`፣ ቅድመ-ማስገባትና የዳይሬክቶሪ አስተዳደር
- `signal` (ጋራኛ ክፈታዎች `hio_posix/signal`፣ `hio_linux_sys/signal`፣ ሁለቱ ኋላ-ወገኖች `signal`)፦ `SignalDriver`፣ `LinuxSignal`፤ ሁለቱ ኋላ-ወገኖች የ`sigaction` ማስኬጃና የማንቃት ዲስክሪፕተር ስሎቶችን ይጋራሉ
- `shm` (ጋራኛ ክፈታዎች `hio_linux_sys/shm`፣ ሁለቱ ኋላ-ወገኖች `shm`)፦ `ShmDriver` እና `LinuxShm`
- `proc` (ጋራኛ ክፈታዎች `hio_linux_sys/proc`፣ ሁለቱ ኋላ-ወገኖች `proc`)፦ `ProcSpawnDriver`፣ `proc_spawn` እና `proc_kill`
- `tty` (ጋራኛ ክፈታዎች `hio_posix/tty`፣ ሁለቱ ኋላ-ወገኖች `tty`)፦ `TtyDriver` እና `PosixRawGuard`
- `watch` (ጋራኛ ክፈታዎች `hio_linux_sys/watch`፣ ሁለቱ ኋላ-ወገኖች `watch`)፦ `WatchDriver`፣ የዳይሬክቶሪ ምልከታ፣ የፕሮሰስ መውጣት ማጠበቅ፣ የመነሻ ዲስክሪፕተር ማጠበቅ እና `LinuxMountWatch` / `LinuxMountWatchHandle`

ባህሪ ኣይኮንን `uring` ወይ `poll` ካብኡ ሓደ ኣድሊ፣ እንተዘይኮይኑ Linux ተቓራኒ ኮምፒል ክትን ይገብር። `fs` ከምኡም `tcp` ብሓደ ብሎ ግዜ፣ `LinuxDriver` ተወሳኺ `SendFileDriver` ይገብር፦ `io_uring` ፒፕ ፖል `splice` ይጓዛ፣ `epoll` `sendfile` ይጓዝ።

## የፋይል ስርጭት

እዚ ክሬት ኣይኮንን ፋሴ ምምረጽ ከምኡም ትሕዋስ ሔንድል ኬላ ይዓብይ፣ ክልቲኖም ኪደንስ-ሎፕ ተግባራት ኣብ ዝሓባሩ ፋሴ ክሬት ኣለዉ።

- `src/lib.rs`፡ የሞዱል ድርጅት፣ የክፍል መቆጣጠሪያና ክሬት ጫፍ መጋረጃ ኃሪጋ።
- `src/tune.rs`፦ P/E ኮሪ ዓይነት ከምኡም ዓፊን-ፋይ-ሂት ኮሪ ስርዓት፣ cgroup CPU ኳቶታ፣ ዝተሓተ-ፓወር ኩነታት ከምኡም NUMA ህንጡዕ ባንዲንግ ትንቢት።
- `src/select/mod.rs`፦ የ`LinuxBackend` ምርጫ፣ አንድ ጊዜ የሚከናወን ምርመራ፣ የ`LinuxDriver` / `LinuxWake` / `LinuxPlatform` እና የተለያዩ ሃንድል ኢንሱሌሽኖች መካከል የሚደረግ የግብዡ-ግባቡ ማስተላለፍ፤ `forward!`፣ `forward_pair!`፣ `forward_async_triple!` እና ሌሎች መግለጫዊ ማክሮች በቫሪያንት መሠረት የማስተላለፍ አፈጻጸሞችን ይፈጥራሉ።
- `src/select/cache.rs`፦ በፕሮሰስ ደረጃ የ`io_uring` ተገኝነትን የሚያስቀምጥ ሦስት-ሁነታ ካሽ (አልታወቀ፣ ይገኛል፣ አይገኝም)፤ ሁሉም የሥራ ኮርዎች የአንድን ምርመራ ውጤት ይጋራሉ።
- `src/select/fut.rs`፦ ወደ ኋላ-ወገኑ በቀጥታ የሚልክ future፤ አንድ የኮሪን ደረጃ አያካትትም፣ በዚህም ተጨማሪ ምርመራና የተደጋጋሚ የሁነታ ማሽንን ያስወግዳል።
- `src/select/net.rs`፦ ሁለቱ ኋላ-ወገኖች የሚጋሯቸው `UnboundSock`፣ `LinuxSock`፣ `LinuxBufPool`፣ `LinuxManagedBuf` / `LinuxManagedBufRaw`፣ እንዲሁም የ`LinuxSock` ቁልፍ-መሠረት የ`AsKtlsFd` ማስገባት።
- `src/select/tcp.rs`፣ `udp.rs`፣ `uds.rs`፣ `fs.rs`፣ `ext.rs`፣ `mount.rs`፦ ኩሎም ገይደር ቀዋሚታት ብሕጂ ፋሴ ናብ `io_uring` ወይ `epoll` ይገልግሉ።
- ቶፖሎጂ፣ ሰዓት፣ የምልክት ኢንጂን፣ የባች ዳይሬክቶሪ ስካን፣ የፕሮሰስ ማውለድ፣ የጋራ ሜሞሪ፣ የፋይል ክትትል እና የከርነል TLS በhio_linux_sys ውስጥ ተግባራዊ ሲሆኑ፣ የክሬት ሥር `LinuxTopo`፣ `LinuxClock`፣ `mono_now_ns`፣ `LinuxSignal`፣ `LinuxShm`፣ `LinuxDirWatch`፣ `LinuxMountWatch`፣ `LinuxMountWatchHandle` እና የkTLS መገናኛዎችን ብቻ እንደገና ያወጣል።
- `io_uring` ሙሉ-ክነሚታ ተግባር (ኮሪ ABI፣ ሳጹን፣ ምሕላፍ፣ ምንጋዝ፣ ሶኬት፣ ማዕበል-ሳጹን ከምኡም ፋይል ፕሪሚቲቭ) ኣብ [hio_uring](https://docs.rs/hio_uring) ኣሎ።
- `epoll` ዝግጁ-ክነሚታ ተግባር ኣብ [hio_epoll](https://docs.rs/hio_epoll) ኣሎ።
- `examples/wake_cancel.rs`፡ ኮር-ማሻገሪ አውጪ፣ አሲንክሮነስ ነፍስተ-ጥበቃ እና የጊዜ ማቆየት የማከማቻ መመለሻ መርሐፍጻ።

## መጠቀምና መዋቅር

ከታች ባለው ሙሉ ተግባራዊ ምሳሌ `examples/wake_cancel.rs` ይመሳሰላል፦

```rust
//! ኣብ ሓደ Linux ኪደንስ-ሎፕ ማህፀን ምንጋዝ፣ ኤሲንክ ኖፕ ከምኡም ግዜ-ትኹር ማዕበል ምምላስ።

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// የio_uring ዑደት።
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// ሪታይም ኣርእስቲ።
  pub fn run() -> io::Result<()> {
    // ግዙእ ኖፕ ከምኡም ግዜ-ትኹር ስላት ኣብ ሙሉ-ክነሚታ ፋሴ ጥራይ ይርከብ።
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // ቀላል ሲስተም ፌድ ሳጹን ኣይህብን፣ ስለዚ ኪደንስ ሕብሪ ክሃብ ጥራይ ይኽእል።
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // ኤሲንክ ኖፕ ብቲ ሓደ ሎፕ ይምላእ።
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // ግዜ-ትኹር ማዕበል ቅሳቐይ ይጠቕም፣ ግዜ ይኹን ምስ ዝበጽሕ ብቀሊል ይመላስ።
    let mut timeout = pin!(uring(&driver).timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### ፋሴ ምምረጽ

- `LinuxBackend::Auto` ቅርፅ ማህፀን ትንቢት፦ ኤንቫይሮንመንት ቍጽፊ `HIO_LINUX_BACKEND` ቀዳሞት፣ ቀጺሉ `/proc/sys/kernel/io_uring_disabled` ይንቀስ፣ ኣብ መወዳእታ ብሓደ ቅኑዕ `io_uring_setup` ይረጋግጽ፤ ተሳኢሉ ዝተፈጥረ ሳጹን ቀጥታ ኣብ ስራሕ ይእተው፣ ተወሳኺ ትንቢት-ሳጹን ኣይፈጥርን።
- `HIO_LINUX_BACKEND` `auto`፣ `uring`፣ `io_uring`፣ `epoll` ከምኡም `poll` ይቕበል፣ ካልኣይ ዋጋታት `InvalidInput` ይመልሱ።
- `LinuxDriver::with_backend` ግልጺ ትጽቢት ፋሴ ክገብር ይኽእል፤ ዘይተኮምፒልዋ ፋሴ ምስ ይጠልብ `Unsupported` ይመልስ።
- `LinuxDriver::backend` ዝተጠቐመ ሓቂ `IoUring` ወይ `Epoll` ይመልስ።
- `LinuxPlatform::new_driver` ማዕረ `LinuxDriver::new`፣ ኦቶማቲክ ሞድ ይጠቀም።

### መሠረታዊ ጌጋ እና ኮር-ማሻገሪ አውጪ

- `LinuxPlatform` `Platform` ያረጋግጣል፣ በ`new_driver` ምስጢርን በአሁኑ ንጽህ ጋር የተያያዘ `Rc<LinuxDriver>` እና ኮር-ማሻገሪ `LinuxWake` ይፈጥራል።
- `LinuxDriver` የ`IoDriver`ን (`submit_wait`፣ `flush_submit`፣ `reclaim_idle`፣ `has_dirty_reclaim`፣ `local_wake`) ያገናዝባል፣ እንዲሁም `cfg`፣ `live_slot_cnt`፣ `as_uring` እና `as_epoll`ን ያቀርባል። የተጠናቀቁ ዘዴዎች እና የዑደት ምልከታ ዘዴዎች (`nop`፣ `timeout_with_buf`፣ `submit_nop`፣ `submit_poll_in`፣ `take_slot_res`፣ `setup_flag`፣ `feat_flag`፣ `supports_op`፣ `ring_registered`፣ `no_iowait`፣ `live_page_cnt`፣ `msg_wake_cnt`፣ `event_wake_cnt`) በተወሰነው ዑደት ላይ የተመሠረቱ ሲሆኑ፣ `as_uring()` በመጠቀም `UringDriver`ን ከተገኘ በኋላ �
- `LinuxWake` `RemoteWake` ይገብር፣ `wake` ንቀላል ፌድ ይጠቕም፣ `wake_from_core` ጥዋዕታ ፌድ ገይደር ምስ ይሕዝ ከምኡም ክልቲኡ ጫፍ `io_uring` ምስ ይኸውን ቀዳሞት መስክ-ሳጹን ቀጥታ ምሓላፍ ይገብር፣ እንተዘይኮይኑ ተመላሽ `eventfd` ይገብር።

### ቶፖሎጂ ፍለጋና ሰዓት

- `LinuxTopo` `Topology` ያረጋግጣል፣ የሲስተም CPU፣ NUMA ኖድፁ፣ ሐጃ-ትሬድ ጥቅሎችንና cpuset/cgroup ገደቦችን ያነባው እና ኮር-ጣልቅ ማያያዝ ይሰጣል።
- `LinuxClock` `Clock` ያረጋግጣል፣ `mono_now_ns` ተከታታይ ናኖ-ሰከንድ ጊዜ ትዕዛዝ ይመልሳል።
- `platform::IS_NATIVE` አሁን ግንባታ ወደ Linux ፕላትፎርም እንደሆነ ያሳያል።

### ሁሉም-ሰው ሶክትፕ እና ቋሚ የፋይል ገበገባ

`net` ክፍል መክፈት ያስፈልጋል።

- `UnboundSock` ሓደ ኪደንስ-ሎፕ ናብ ዘይተኣለ ኣቐንፋዊ ሶኬት መግለጺ ይጽዋር ( `AsRawFd` ከምኡም `AsFd` ይገብር፣ `domain` / `sock_type` ፕሮቶኮል-ክብርትን ዓይነትን ይርኢ)፣ ብ `sock_adopt` ናብ ናይ-ዕላማ ኮሪ ክተንቀሳቐስ ይኽእል።
- `LinuxSock` ብ `io_uring` ወይ `epoll` ቫያንት ይገደስ፣ `raw_fd`፣ `domain`፣ `sock_type` ከምኡም `detach_fd` ይህብ፤ `io_uring` ቫያንት ተወሳኺ ቀዝሞ ፋይል-ስላት ኢንዴክስ `fixed_idx` ኣለዎ፣ ምስ ወለዳ ደረዝ ኦቶማቲካዊ ስላት ምውሳኽ ከምኡም መግለጺ ምውዳእ ይገብር።
- `LinuxBufPool`፣ `LinuxManagedBuf` እና `LinuxManagedBufRaw` በገጽ-ጀማሪ ስርጭት ላይ የሚተዳደሩ የመቀበያ ቡፈሮችን ይሰጣሉ፣ `buf_cap`፣ `buf_len`፣ `live_buf_cnt`፣ `live_arena_cnt`፣ `mapped_byte_cnt`ን ይከታተላሉ፣ እንዲሁም በቀጥታ `alloc` በመጠቀም አንዱን ሊያስከፍሉ ይችላሉ (`IoResult`ን ይመልሳሉ)፤ `tcp` ከተነቃ ጊዜ `io_uring` ቅጥያቶች ተጨማሪ `pbuf_active`፣ `pbuf_inc` እና `enobuf_cnt` አሏቸው፤ እነዚህ ሦስት መከታተያዎች በ`epoll` ፑሎች ላይ `None`ን ይመልሳሉ (የዝግጽ-ዓይነት ባክኤንዶች የተሰጠ ቡፈር ቀለበት የላሉም)፣ የተጠናቀቀ-ጊዜ ፑሎች ሁልጊዜ ውጤታማ እሴቶችን ይመልሳሉ፤ `epoll` ቅጥያቶች በከርነል የባይት ምክሩ መሠረት በፍላጎት ይጠቀማሉ።
- ክልቲኡ ፋሴታት `LinuxDriver` `NetDriver` ይገብሩ (`sock_open`፣ `sock_adopt`፣ `sock_from_std_tcp`፣ `sock_from_std_udp`፣ `buf_pool_new`፣ `sock_close`፣ ቅርፅታዊ `sock_drop`)፤ ቀዝሞ ፋይል-ሰንጠረፍ ምርኣይ (`fixed_fd_cap`፣ `fixed_fd_live_cnt`፣ `fixed_fd_active`) ኣብ `epoll` ንኡስ ይመልስ።

### TCP ግብነትና የከርኔል ማጥበብ

- `tcp` ክፍል ሲከፈት፣ `LinuxDriver` `TcpDriver` ያረጋግጣል፣ `tcp_bind`፣ `tcp_listen`፣ `tcp_local_addr`፣ `tcp_peer_addr`፣ `tcp_set_nodelay`፣ `tcp_accept_unbound`፣ `tcp_connect`፣ `tcp_connect_with` (TFO ግንኝት ይደግፋል)፣ `tcp_recv`፣ `tcp_recv_managed`፣ `tcp_recv_vec`፣ `tcp_send`፣ `tcp_send_zc`፣ `tcp_send_vec` እና `tcp_shutdown` ያካትታል።
- `tcp` እና `ktls` በአንድ ጊዜ ከተነቁ፣ `install_ktls_key`፣ `SOL_TLS`፣ `TCP_ULP`፣ `TLS_TX`/`TLS_RX`፣ `TLS_1_2_VERSION`/`TLS_1_3_VERSION`፣ `TLS_CIPHER_*` ቋሚዎችን እና የ`TlsCryptoInfo` ተከታታይ መዋቅሮችን ያውጣሉ። `LinuxSock` ን `AsKtlsFd` ዕግልግል `probe_kernel_tls`ን የተከማቸ ውጤት በ`ktls_supported` ይገልጻል፤ `install_ktls` ደግሞ በ`install_ktls_stream` አማካይነት ፍሰት-አልባ ሃንድልዎችን ከመነገሩ በኋላ የመላክና የመቀበል ቁልፎችን ያስገባል።

### UDP ጥቅልት ክፍፍልና ክፍፍል ማጥላት

`udp` ክፍል መክፈት ያስፈልጋል።

- `LinuxDriver` `UdpDriver`ን ይገለጣል፤ ይህም የተመሳሳይ-ጊዜ ቅንብሮች (`udp_bind`፣ `udp_connect`፣ `udp_local_addr`፣ `set_gro`፣ `gso_max_seg`፣ `set_tos_ecn`፣ `set_ttl`፣ `dont_frag_ok`)፣ አሲንክሮኒስ ነጠላ-ፓኬት እና የቡድን መቀበያ/መላክ (`udp_recv_from`፣ `udp_send_to`፣ `udp_recv_batch`፣ `udp_send_batch`፣ `udp_send_gso`) እና ያልተገታ-ፈጣን መንገዶች (`try_recv_from`፣ `try_send_to`፣ `try_recv_batch`፣ `try_send_batch`፣ `try_send_gso`)ን ያካትታል።
- የአንድ ቡድን ከፍተኛ ወሰን በቡድን አቅም ይወሰናል፤ የGSO ነጠላ-ፓኬት የጭነት ከፍተኛ ወሰን በፕሮቶኮል ቤተሰብ መሠረት ወደ IPv4 65507 ባይቶች / የቀደም-ቅጽ IPv6 65487 ባይቶች ይቀስቀሳል (`gso_max_seg` ምርመራ ካልተሳካ ወይም ከተቀነሰ 1ን ይመልሳል)፤ ከርነል `UDP_SEGMENT`ን ካልደገፈ ወይም ከወሰን በላይ ስህተት ሲፈጠር በራሱ ይከፋፈላል ወይም ወደ `sendmmsg` መንገድ ለመላክ ይቀይራል።

### Unix ጋብታ ሶክትፕ

`uds` ክፍል መክፈት ያስፈልጋል።

- `LinuxDriver` `UdsDriver` ያረጋግጣል፣ `uds_bind`፣ `uds_listen`፣ `uds_accept_unbound`፣ `uds_connect`፣ `uds_recv`፣ `uds_send` እና `uds_shutdown` ይሰጣል፣ የመንገድና አብስትራክት ንጥረ-ግዕዝ ሶክትፕ ይደግፋል።

### የፋይል ግብርና ዜሮ-ኮፒ ማስገባት

- `fs` ባህሪ ምስ ይጸዓድ `LinuxFile` (`raw_fd` ከምኡም `AsRawFd`) ይሕልፍ፣ `LinuxDriver` `FsDriver` ይገብር፣ `Cap::direct_io` ቅኑዕ፣`file_open`፣`file_read_at`፣`file_write_at`፣`file_sync` (`io_uring` ጸወት `SyncMode::Data` ከምኡም `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` ይጓዙ፣ `epoll` ጸወት ተመሳሳሊ `fdatasync`፣ `SyncMode::Full` `fsync` ይጓዝ)፣`file_set_len`፣`file_alloc`፣`file_advise`፣`file_stat`፣`file_close`፣ ቅርፅታዊ `file_drop`፣ ከምኡም `fs_stat`፣`fs_mkdir`፣`fs_mkdir_all`፣`fs_unlink`፣`fs_rmdir`፣`fs_rename`፣`fs_sync_dir`፣`fs_read_dir`።
- `fs` ከምኡም `tcp` ብሓደ ምስ ይጸዓዱ፣ `LinuxDriver` `SendFileDriver::send_file_raw` ይገብር፦ `io_uring` ኣብ ኮሪ-ጐዊ ፒፕ ፖል ብካሽ ዘተኻኣኻይ ፒፕ ምስ ይገብር ብ `splice` ኤሲንክ ፋይል-ኣቀማምጣ ናብ ስትሪሚንግ ሶኬት ይጓዝ፣ `epoll` ተመላሽ `sendfile(2)` ተጠቒሙ ተመሳሳሊ ዜሮ-ኮፒ ምልኣኽ ይገብር።
- `io_uring` ቀዝሞ ማዕበል ይፍቅድ፦ `register_buf_li` ብ `IoSliceRaw` ስርዓት `IORING_REGISTER_BUFFERS` ይገልጽ፣ `file_read_fixed_at` ከምኡም `file_write_fixed_at` ብስላት ኢንዴክስ `READ_FIXED` / `WRITE_FIXED` ይጓዙ፣ ንነፍሲ-ወኻፍ ኣቀማምጣ ሎክ-ፔጂ ወጊኽ፣ `unregister_buf_li` ይሓድስ፣ ገይደር ደረዝ ምስ ይኸውን ቅድሚ ሳጹን ምውዳእ ኦቶማቲካዊ ምሕላፍ ይገብር።
- `register_buf_li` `unsafe` ሜቶድ እዩ፦ ብምግላጽ ግዜ ማዕበል ኣድረስ ከምኡም ርሕቀት ቅኑዕ ክኸውን ኣድሊ፣ ክዓርፍ ወይ ሓደሻ ተመላሽ ኣይከኣላን። `epoll` ፋሴ ቀዝሞ ማዕበል-ሰንጠረፍ የብሉን፣ ምግላጽ `Unsupported` ይመልስ፣ ምሕላፍ ነጻ-ተግባር እዩ።

### ከ-Linux ውጭ ቀል-ግኒት ግንባታ

ዘይ-Linux ተቓራኒ ጸወት ገይደር፣ ኔትወርክ ከምኡም ፋይል ዓይነታት ኣይሓልፉን፣ ክሬት ርእስ ጽርጋም እዩ፣ ኣብ ላዕሊ ዳርጋ ስራሕ-ሓዘ ኣብ macOS፣ Windows ወደተፍኣል ዋጋታት ክሊ-ፕላቶም ኮምፒል ከምኡም ትንቢት ክገብር ይኽእል።

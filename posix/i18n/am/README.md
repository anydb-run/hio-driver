# hio_posix

hio runtime የPOSIX አጠቃላይ መሠረት፣ Linux ከ macOS backends ተጋራ ቀላል Unix ክፍልፋቶችን ይሰብስባል፡ system call retry፣ socket address ከ options፣ Unix domain socket፣ filesystem call ከ signal mapping። Linux-ብቻ የሆኑ topology detection፣ signal engine፣ batch directory scanning፣ process spawning ከ file watching በ [hio_linux_sys](https://docs.rs/hio_linux_sys) ይሰጣሉ፤ portable shared memory mapping ከ subprocess environment encoding ተጋራ ክፍሎች እዚህ ይቆያሉ፤ blocking file pool ከ general file contract በ [hio_fsblock](https://docs.rs/hio_fsblock) ይሰጣሉ።

የሁለቱ system backends readiness loop ልዩ ሆኖም፣ መሠረታዊ system calls ወሳኝ ነው እኩል። እነዚህን ኮድ በአንድ ቦታ ማስቀመጥ፣ backends ጫላ ራሱን completion mechanism ይጠብቃሉ፣ kernel adaptation ልዩነቶች በ `cfg` branch በአንድ ቦታ ይገልጻሉ።

## ዋና ክፍልፋቶች

- አንድ ጊዜ socket address ኮድ-ሽፈጥር፡ `SockAddrBuf` Linux fixed-length address ከ Darwin `sin_len` prefix ሁለቱን ይቀበላል፣ bind፣ connect፣ accept ከ name lookup ተጋራ።
- የተደገሙ የ Unix ገጽታ ሶኬት ቅጦችን ማጥፋት፡ `SockAddrUn`፣ `bind_fd`፣ `reclaim_stale` የፋይል መንገድ፣ የ Linux የተጠበቀ ስም-ክፍል እና የቀሪ ሶኬት ፍለጋን በአንድ ዘርፍ ይጥቀሙ።
- አንድ ሲግናል mapping፡ POSIX signal number ከ `SignalKind` ምገናኛ አንድ ትክክለኛ ቅጽ ብቻ ይጠብቃል። Linux `sigaction` handler፣ wakeup descriptor slot ከ process-level registry በ hio_linux_sys ይተባላሉ፤ macOS `kqueue` ራሱን installation ከ delivery mechanism ይጠብቃል።
- Portable shared memory፡ `PosixShm` `MAP_SHARED` mapping፣ backing object length validation፣ descriptor collection ከ releaseን አጠቃላይ ያደርጋል፤ creation method ግን በእያንዳንዱ backend ይሰጣል።
- Subprocess መሠረት፡ `encode_env_pair` / `build_envp` fork ወይም `posix_spawn` ከፊት environment encodingን ያጠናክራል፣ `proc_kill` standard signalን አጠቃላይ ይላካል።
- ደካማ ሁክ መመዝገቢያ፡ `AuxList` [hio_slab](https://docs.rs/hio_slab) የ `WeakHookList` ጣማጅ ደካማ ሁኮችን ይይዛል፤ በያንዳንዱ ዙር የተረፉ ሁኮችን ወደ `Rc` አድርጎ ለሰገባቸው ይሰጣል፤ ተመለስታዊ ተጠያቂዎች ክፍተት ከተደመሰ በኋላ ይሥሩ፣ ወደ ተደጋጋሚ ዙር ሊገቡ ይችላሉ፤ ያገሉ ሁኮች በተመሳሳይ ማጽፋት ይሰለቃሉ።

## Feature gates

- በራስ-ቻል ነጻ ባህሪያት፡ `retry_eintr`፣ `retry_eintr_size`፣ `AuxDrain`፣ `AuxList`፣ `check_raw_fd`፣ `set_cloexec`፣ `MAX_IOV_CNT`
- `net`፡ `SockAddrBuf`፣ `sock_name`፣ የዕጣን ኢንተጀር ሶኬት አማራጭ፣ `configure_fd`፣ `apply_sock_cfg`፣ `iov_dst`፤ የ `net_ext` መጠበቅ፣ linger፣ ማሳደግ፣ TTL፣ ጉባኤ፣ `sock_fionread`፣ የጥቅል ከፍተኛ ገደብ እና የተጋባች መረጃ እገዛ
- `tcp` (ከ `net` ጋር ይቀላቀላል)፡ `connect_in_progress` / `take_sock_error` (ከ `uds` ጋር በጋራ)
- `udp` (ከ `net` ጋር ይቀላቀላል)፡ `enable_dgram_ecn`፣ `is_dont_frag`፣ `set_sock_tos` / `set_sock_ttl`፤ በ Linux ላይ ተጨማሪ `UdpAux`፣ `set_gro` እና `GSO_OFF` / `GSO_STUCK` ሁኔታዎች
- `uds` (ከ `net` ጋር ይቀላቀላል)፡ `SockAddrUn`፣ `open_unix`፣ `bind_fd`፣ `reclaim_stale`፣ `connect_in_progress` / `take_sock_error`፣ የ `uds_pass` `CmsgPassBuf` (የ `MAX_PASS_FD` ገደብ በ `hio_trait` ስምምነት ውስጥ ይገለጻል) እና `SCM_RIGHTS` መቆጣጠሪያ መልእክት ቡድክ/ፍጣት እና ፍተሻ እገዛ፤ `extract_pass_fd_into` የሰገባቹን የመግለጫ ዝርዝር በቀጥታ ይጨምራል፣ ቅጣት `Vec` አያስፈልግም
- `fs`፡ የ POSIX ክፈት/አስመስፍር/ቅድመ-ምደባ/ግንዛታ/የክልል ቆንጆ/ሜላ እገዛ
- `signal`፡ `POSIX_SUPPORTED`፣ `kind_to_sig`፣ `sig_to_kind`
- `shm`፡ `PosixShm`፣ `check_shm_len`፣ `map_shared_fd`፣ `shm_from_raw_fd`
- `proc`፡ `encode_env_pair`፣ `build_envp`፣ `proc_kill`
- `tty`፡ `PosixRawGuard`፣ `tty_info`፣ `tty_set_raw`

Non-Unix target ምንም module አያቀምጥም፣ crate በተለቀቀ ሁኔታ ሊገነባ ይችላል፣ ሙሉ workspace slice check ለመስራት ተገቢ።

## ፋይል አደረጃጀት

- `src/lib.rs`፡ module organization ከ feature gates።
- `src/err.rs`፡ error capture፣ signal interruption retry ከ invalid parameter construction።
- `src/aux.rs`፡ auxiliary completion hook registry `AuxList` (መሠረት `hio_slab::WeakHookList`) ከ wakeup list reclamation።
- `src/guard.rs`፡ raw descriptor helpers `check_raw_fd` ከ `set_cloexec`።
- `src/net.rs`፡ ሶኬት አድራሻ፣ የስም ፍለጋ፣ የዕጣን አማራጭ፣ የሥርዓት አተገባበት እና የመላኪያ/መቀባይ መጠን ደረጃ።
- `src/net_ext.rs`፡ መጠበቅ፣ linger፣ ማሳደግ፣ TTL፣ ጉባኤ፣ `sock_fionread`፣ የጥቅል ከፍተኛ ገደብ እና የተጋባች መረጃ ፍጣት።
- `src/udp.rs`፡ የ Linux ዳታግራም GSO/GRO ፍለጋ ሁኔታ `UdpAux` እና `set_gro`።
- `src/uds.rs`፡ Unix domain socket address፣ open፣ bind ከ stale file reclamation።
- `src/uds_pass.rs`፡ `SCM_RIGHTS` የመግለጫ ማስተላለፊያ፣ `CmsgPassBuf` ቁጥጥር ቅጠር፣ ፍተሻ እና የመቆጣጠሪያ መልእክት ቡድክ/ፍጣት እገዛ።
- `src/fs.rs`፡ POSIX file ከ directory system call helpers።
- `src/signal.rs`፡ POSIX signal number ከ signal kind mapping፣ ለbackends ከ hio_linux_sys ተጋራ።
- `src/shm.rs`፡ `MAP_SHARED` mapping ከ shared memory descriptor collection።
- `src/proc.rs`፡ subprocess environment encoding ከ signal delivery።
- `src/tty.rs`፡ የጠገንኛ መረጃ ፍለጋ እና የመጀመሪያ ሁነታ ጠብቃ።

## ተጠቃሚነት ከ interface

ከዚህ በታች ምሳሌ `net` feature ተካሂድ መሆን አለበት፡

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // አንድ ጊዜ IPv4 ከ IPv6 address ኮድ-ሽፈጥር፣ bind፣ connect፣ accept ተጋራ አንድ buffer።
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // System call ከ signal interruption ቢሆን retry፣ ሌላ error በቀላሉ ይመለሳል።
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Closed descriptorን ይገዳ፣ -1 ለkernel ለመስጠት ለመከላከል።
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### የሶኬት አድራሻ

`SockAddrBuf` የ Linux ቋሚ ርዝመት አድራሻዎችን እና የ Darwin `sin_len` ፕሬፊክስ በአንድ ጊዜ ይይዛል፤ `from_addr`፣ `as_ptr`፣ `addr_len` እና `to_addr` bind፣ connect፣ accept እና የስም ፍለጋን ይሸፍታሉ። አድራሻ ማከከሻ በአስፈላጊነት ይጀመራል፡ `from_addr` ጥቀምቶቹን ብቻ ይጽፋል፣ `to_addr` በረጅሙ ያለውን ክፍል ብቻ ያነባል፣ የማስተላለፊያ መንገዱ የማከከሻውን ጨላ አላጥፋም።

### የሶኬት ጣዕስ

የ `net` ሞጁል አድራሻ ቡድክ እና የዕጣን አማራጭ መሰረታዊ ፈንክሽኖችን ይሰጣል፤ `net_ext` በላዩ መጠበቅ፣ linger፣ ማሳደግ፣ TTL፣ IPv4 ጉባኤ፣ `sock_fionread` እና `sock_peer` ያሳተፋል። `apply_sock_cfg` `SockCfg` ወደ መግለጫ ያውርዳል፣ `connect_in_progress` እና `take_sock_error` ያልተወሰነ ጊዜ የሚሆኑ የማገናኘት ሂደቶችን ይፈቱል፤ `udp` ሲከፈት ተጨማሪ `set_sock_tos` / `set_sock_ttl` አሉ፣ በአድራሻ ጥላፎች IPv4 ወይም IPv6 መስኮችን ይጽፋሉ።

### የዳታግራም offload

`UdpAux` የእያንዳንዱ Linux ዳታግራም ሶኬት `UDP_SEGMENT` ፍለጋ ሁኔታ ይቀማሻል፡ `GSO_OFF` የማይነገፍ ወይም የዝጋ ማለት ነው፣ `GSO_STUCK` ነጻ መጠኘት አልተፈጸመም፣ ኪነሉ ከዚያ ጊዜ ጀምሮ በፍለጋ ክፍል ርዝመት ይከፍታል፤ ሁለቱም ሁኔታዎች እንደ ገደብ ይቆጠራሉ፣ `gso_max_seg` በቀጥራ 1 እና `GSO_PROBE_SEG` ይመልሳል። `set_gro` የመቀባያ በኩል ማደመርን ይክፈታል/ዝጋል፤ ኪነሉ እነዚህን አማራጭ ካልተሣልፈ ጊዜ ቀድሞ ያለውን ባህሪ ይጠብቃል።

### የሥርዓት ጥላ ማደገፊያ

`retry_eintr` `EINTR` ሲመለስ closureን ዳግም ይሄዳል፣ `retry_eintr_size` `isize` መመለስ system callsን ይያዛል፤ ሌላ error በአፋ። `IoError` ይመለሳል፣ `interrupted` ከ `would_block` retry ከ readinessን ለመለየት ይጠቀማሉ።

### የመግለጫ እገዛ

`check_raw_fd` kernel ከፊት closed descriptorን ይገዳል፣ `set_cloexec` descriptorን close-on-exec ይምዘኛል።

### የመግለጫ ማስተላለፊያ

የ `uds_pass` ሞጁል `SCM_RIGHTS` የመግለጫ ማስተላለፊያ ይጠቀማል፡ `CmsgPassBuf` የመጠን ጣጣ ማስተኛ ቁጥጥር ቅጠር ይሰጣል፣ አንድ መልእክት ከስምምነቱ `MAX_PASS_FD` መግለጫዎችን ማስተላለፍ ይችላል። `validate_send_pass` እና `validate_recv_pass` ወደ ሥርዓት ጥላ ከመግባትዎ በፊት የክብደት ርዝመት፣ የማስያ ዝርዝር እና የመቀባይ ችሎታን ይፈትሹ፤ `fill_pass_cmsg` `SCM_RIGHTS` መልእክትን ወደ `CmsgPassBuf` ይጽፋል፣ ሁለተኛ የዶብ ፍተሻ አይሰራም፣ `extract_pass_fd_li` መግለጫዎችን ይወስዳል እና በል-ሊኑክስ ፕላትፎም `FD_CLOEXEC` ይለካል፣ `MSG_CTRUNC` ጭብጊ ወይም ያልተወሰነ ጊዜ ማቋቋሚያ (`close_pass_fd_li`) ሲጋጭ በ O(1) ቦታ፣ ዜሮ ጥቅል አቅርቦ የተጭኩ መግለጫዎችን ይዝጋል።

### ደካማ ሁክ መመዝገቢያ

`AuxList` በ `Weak<dyn AuxDrain>` የባዶ ማድረጊያ ሆክዎችን ይመዘግባል፤ `register` ይጨምራል፣ `take_live` የሕይወት ሆክዎችን ያሻሽላል፣ `give_back` ይመልሳል፣ `reclaim_idle` በአቅም መሠረት የሞቱ አባላትን ይቁረጣል፣ `has_idle_capacity` ለኢቨንት ሉፑ ባዶ ማድረግ አለበት ወይስ የለበትም ለመወሰን ያገለግላል፣ `wake_li` ደግሞ ተዋስኖው ከተጠናቀቀ በኋላ ካልባኩን ያስፈጽማል።

# hio_posix

មូលដ្ឋាន POSIX រួមនៃ hio រន្ធនិរ្មាណ រៀបរាប់សមត្ថភាព Unix ទូទៅដែល backend Linux និង macOS ចែករំលែកគ្នា៖ ការ retry system call, អាសក្រម និង option socket, socket ក្នុង domain Unix, ការហៅ filesystem និង mapping ធាតុសញ្ញា។ ការស្វែង topology ផ្តាច់មុខរបស់ Linux, signal engine, ការ scan directory ជាបណ្ណុំ, ការ spawn process និង file monitoring ត្រូវបានផ្គត់ផ្គង់ដោយ [hio_linux_sys](https://docs.rs/hio_linux_sys) ខណៈដែល shared memory mapping និង portable encoding បរិយាកាស child process ដាក់នៅទីនេះ ខណៈដែល blocking file pool និង file contract ទូទៅត្រូវបានផ្គត់ផ្គង់ដោយ [hio_fsblock](https://docs.rs/hio_fsblock)។

Ready loop របស់ backend ទាំងពីរខុសគ្នា ប៉ុន្តែ system call ក្នុង kernel ស្ទើរតែដូចគ្នា។ ដាក់កូដទាំងនេះក្នុងកន្លែងតែមួយ backend រក្សាត្រឹមតែ completion mechanism របស់ខ្លួន ខណៈដែលភាពខុសគ្នានៃ kernel adaptation ត្រូវបានប្រើ `cfg` branch ក្នុងទីតែមួយ។

## លក្ខណៈសំខាន់ៗ

- Encode អាសក្រម socket ម្ដងគត់៖ `SockAddrBuf` គាំទ្រទាំង fixed-length address របស់ Linux និង `sin_len` prefix របស់ Darwin ដែល bind, connect, accept និង name query ប្រើរួមគ្នា។
- លុបបំបាត់កំណត់ Unix domain socket ដែលដដែលគ្នា៖ `SockAddrUn`、`bind_fd` និង `reclaim_stale` ដោះស្រាយតាមរបៀបឯកភាពចំពោះផ្លូវឯកសារ ប្រព័ន្ធនាមអរូបី Linux និងស្វែងរក socket ដែលនៅសល់។
- Mapping ធាតុសញ្ញារួមគ្នា៖ ការ convert រវាង POSIX signal number និង `SignalKind` រក្សាត្រឹមមួយកំណត់។ `sigaction` handler, wakeup descriptor slot និង process-level registry របស់ Linux ដាក់នៅ hio_linux_sys ខណៈដែល macOS `kqueue` រក្សា installation និង delivery mechanism របស់ខ្លួនឯង។
- Shared memory ដែល portable៖ `PosixShm` រួមបញ្ចូល `MAP_SHARED` mapping, ការត្រួតពិនិត្យ backing object length, ការទិញមក និងការ release descriptor ខណៈដែល creation method នៅតែត្រូវបានផ្តល់ដោយ backend ម្ដងមួយ។
- មូលដ្ឋាន child process៖ `encode_env_pair` / `build_envp` បញ្ចប់ការ encode បរិយាកាសមុន fork ឬ `posix_spawn` ខណៈដែល `proc_kill` ដាក់ standard signal រួមគ្នា។
- បញ្ជីចុះឈ្មោះ hook ខ្សោយ៖ `AuxList` ប្រើ `WeakHookList` របស់ [hio_slab](https://docs.rs/hio_slab) ដើម្បីផ្ទុក hook ខ្សោយ រាល់វគ្គនឹងអាប់ក្រេដ hook ដែលនៅរស់ជា `Rc` ប្រគល់ឱ្យភាគីហៅប្រើ។ ការហៅត្រឡប់ដំណើរការក្រោយពេលការខ្ចីបញ្ចប់ អាចមានវដ្តបញ្ចូលគ្នា រីឯ hook ដែលបានបិទទៅហើយនឹងត្រូវកាត់ចេញក្នុងការលុបបញ្ចូលគ្នាតែមួយដង។

## ការគ្រប់គ្រង Feature Gate

- លក្ខណៈសម្បត្តិទទេស្តង់ដារ៖ `retry_eintr`、`retry_eintr_size`、`AuxDrain`、`AuxList`、`check_raw_fd`、`set_cloexec`、`MAX_IOV_CNT`
- `net`៖ `SockAddrBuf`、`sock_name`、ជម្រើស socket ប្រភេទពេញលេញ、`configure_fd`、`apply_sock_cfg`、`iov_dst`；`net_ext` មានជំនួយសម្រាប់ keep-alive、linger、broadcast、TTL、multicast、`sock_fionread`、ដែនកំណត់ប្រតិបត្តិការប្រចាំក្រុម និងទិន្នន័យជំនួយ
- `tcp`（ព្រមទាំងបើក `net`）៖ `connect_in_progress` / `take_sock_error`（ចែករំលែកជាមួយ `uds`）
- `udp`（ព្រមទាំងបើក `net`）៖ `enable_dgram_ecn`、`is_dont_frag`、`set_sock_tos` / `set_sock_ttl`；Linux មាន `UdpAux`、`set_gro` និងស្ថានភាព `GSO_OFF` / `GSO_STUCK` ផងដែរ
- `uds`（ព្រមទាំងបើក `net`）៖ `SockAddrUn`、`open_unix`、`bind_fd`、`reclaim_stale`、`connect_in_progress` / `take_sock_error`、`CmsgPassBuf` របស់ `uds_pass`（ដែនកំណត់ `MAX_PASS_FD` កំណត់នៅក្នុងកិច្ចសន្យា `hio_trait`） ព្រមទាំងជំនួយសម្រាប់កូដកម្ម ដេកូដ និងផ្ទៀងផ្ទាត់សារគ្រប់គ្រង `SCM_RIGHTS`；`extract_pass_fd_into` បន្ថែម descriptor ដោយផ្ទាល់ទៅក្នុងបញ្ជីរបស់ភាគីហៅប្រើ ដោយមិនចាំបាច់ប្រើ `Vec` បណ្តោះអាសន្ន
- `fs`៖ ជំនួយសម្រាប់ការបើក/ស៊ីនក្រូនីស៍/កំណត់ទំហំជាមុន/ស្នើ/ចង្កៀងដែន និង link របស់ POSIX
- `signal`៖ `POSIX_SUPPORTED`、`kind_to_sig`、`sig_to_kind`
- `shm`៖ `PosixShm`、`check_shm_len`、`map_shared_fd`、`shm_from_raw_fd`
- `proc`៖ `encode_env_pair`、`build_envp`、`proc_kill`
- `tty`៖ `PosixRawGuard`、`tty_info`、`tty_set_raw`

គោលដៅ non-Unix មិន compile មើល module ណាមួយ ប៉ុន្តែ crate នៅតែ build បានធម្មតា ងាយស្រួលសម្រាប់ workspace slice check។

## ការរៀបរាប់ File

- `src/lib.rs`៖ ការរៀបរាប់ module និង feature gate។
- `src/err.rs`៖ ការ capture error, ការ retry signal interruption និងការ build invalid argument។
- `src/aux.rs`៖ Auxiliary completion hook registry `AuxList` (ផ្ទាំងក្រោមជា `hio_slab::WeakHookList`) និងការ reclaim wake list។
- `src/guard.rs`៖ Raw descriptor helper `check_raw_fd` និង `set_cloexec`។
- `src/net.rs`៖ អាសយដ្ឋាន socket、ការស្វែងរកឈ្មោះ、ជម្រើសប្រភេទពេញលេញ、ការអនុវត្តការកំណត់ និងការបែងចែកទំហំទទួល-ផ្ញើតាមកម្រិត។
- `src/net_ext.rs`៖ keep-alive、linger、broadcast、TTL、multicast、`sock_fionread`、ដែនកំណត់ប្រតិបត្តិការប្រចាំក្រុម និងការដេកូដទិន្នន័យជំនួយ។
- `src/udp.rs`៖ ស្ថានភាពស្វែងរក GSO/GRO សម្រាប់ datagram Linux គឺ `UdpAux` និង `set_gro`។
- `src/uds.rs`៖ អាសក្រម socket ក្នុង domain Unix, ការ open, binding និងការ reclaim stale file។
- `src/uds_pass.rs`៖ ការផ្ទេរ descriptor `SCM_RIGHTS`、ប៊ូហ្វ័រគ្រប់គ្រង `CmsgPassBuf` ព្រមទាំងជំនួយសម្រាប់ផ្ទៀងផ្ទាត់ និងកូដកម្ម/ដេកូដសារគ្រប់គ្រង។
- `src/fs.rs`៖ POSIX file និង directory system call helper។
- `src/signal.rs`៖ Mapping រវាង POSIX signal number និង signal kind ដែល backend គ្រប់ និង hio_linux_sys ប្រើរួមគ្នា។
- `src/shm.rs`៖ `MAP_SHARED` mapping និងការទិញមក shared memory descriptor។
- `src/proc.rs`៖ ការ encode បរិយាកាស child process និងការដាក់ signal។
- `src/tty.rs`៖ ការស្វែងរកព័ត៌មាន terminal និងការការពាររបៀប raw។

## ការប្រើ និង Interface

ឧទាហ្នាខាងក្រោមត្រូវការបើក `net` feature៖

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Encode IPv4 និង IPv6 address ម្ដងគត់ bind, connect, accept ប្រើ common buffer ដដែល។
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // ពេល system call ត្រូវបាន signal ព្រួត ការ retry សាកល្បង លើកលែងតែ error ផ្សេងទៀតត្រូវបាន return ដូចដើម។
  assert_eq!(retry_eintr(|| 0)?, 0);

  // បដិសេdh closed descriptor ដើម្បីជៀសវាងការដាក់ -1 ទៅ kernel។
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### អាសក្រម Socket

`SockAddrBuf` អាចផ្ទុកទាំងអាសយដ្ឋានទំហំថេររបស់ Linux និងប្រាវ `sin_len` របស់ Darwin ក្នុងពេលតែមួយ។ `from_addr`、`as_ptr`、`addr_len` និង `to_addr` គ្របដណ្ដប់លើ bind、connect、accept និងការស្វែងរកឈ្មោះ។ ការចាប់ផ្ដើមផ្ទុកអាសយដ្ឋានត្រូវបានធ្វើតាមតម្រូវការ៖ `from_addr` សរសេរតែលើប្រភេទដែលកំពុងប្រើប្រាស់ រីឯ `to_addr` អានតែប្រាវដែលបានសរសេររួចតាមទំហំ ហើយផ្លូវផ្ញើលែងលុបផ្នែកចុងក្រោយនៃទីផ្ទុកទៀត។

### ការកែលម្អ socket

ម៉ូឌុល `net` ផ្ដល់នូវអនុគមន៍មូលដ្ឋានសម្រាប់កូដកម្មអាសយដ្ឋាន និងជម្រើសប្រភេទពេញលេញ；`net_ext` អនុវត្ត keep-alive、linger、broadcast、TTL、multicast IPv4、`sock_fionread` និង `sock_peer` លើមូលដ្ឋាននេះ។ `apply_sock_cfg` អនុវត្ត `SockCfg` ទៅលើ descriptor រីឯ `connect_in_progress` និង `take_sock_error` ដោះស្រាយការបង្កើតការតភ្ជាប់ដោយមិនស៊ីនក្រូនីស៍។ ក្រោយបើក `udp` នឹងមាន `set_sock_tos` / `set_sock_ttl` ផងដែរ ដែលសរសេរទៅកាន់វាល IPv4 ឬ IPv6 តាម address family។

### ការ offload datagram

`UdpAux` រក្សាទុកស្ថានភាពស្វែងរក `UDP_SEGMENT` សម្រាប់ socket datagram Linux រៀងៗខ្លួន៖ `GSO_OFF` មានន័យថា kernel បដិសេធឬបានបិទហើយ រីឯ `GSO_STUCK` មានន័យថាការ reset ដោយអព្យាក្រឹតបានបរាជ័យ ហើយតាំងពីនេះ kernel នឹងបំបែកតាមទំហំ segment ដែលបានស្វែងរក។ ស្ថានភាពទាំងពីរត្រូវបានចាត់ទុកថាបានបិទ ហើយ `gso_max_seg` នឹងប្រគល់តម្លៃ 1 និង `GSO_PROBE_SEG` រៀងៗខ្លួន។ `set_gro` បើក/បិទការរួមបញ្ចូលនៅខាងទទួល ហើយនៅពេល kernel មិនអនុវត្តជម្រើសនេះ វានៅតែរក្សាឥរិយាបថដើម។

### ការ Retry System Call

`retry_eintr` ក្រឡុក closure វិញនៅពេល return `EINTR` ខណៈដែល `retry_eintr_size` ដំណើរការ system call ដែល return `isize` លើកលែងតែ error ផ្សេងទៀត return ជា `IoError` រហូតទៅ `interrupted` និង `would_block` ប្រើសម្រាប់បែងចែករវាង retry និង ready។

### ជំនួយសម្រាប់ descriptor

`check_raw_fd` បដិសេdh closed descriptor មុនដាក់ទៅ kernel ខណៈដែល `set_cloexec` ដាក់ marker close-on-exec លើ descriptor។

### ការផ្ទេរ descriptor

ម៉ូឌុល `uds_pass` ផ្ចង់ប្រមូលការផ្ទេរ descriptor `SCM_RIGHTS`៖ `CmsgPassBuf` ផ្ដល់ប៊ូហ្វ័រគ្រប់គ្រងដែលត្រូវបានរៀបចំឱ្យស្របតាមពាក្យ ដោយសារមួយអាចផ្ទុក descriptor បានច្រើនបំផុត `MAX_PASS_FD` តាមកិច្ចសន្យា។ `validate_send_pass` និង `validate_recv_pass` ផ្ទៀងផ្ទាត់ទំហំ payload、បញ្ជី handle និងសមត្ថភាពទទួលមុនពេលចូលក្នុង system call；`fill_pass_cmsg` សរសេរសារ `SCM_RIGHTS` ទៅក្នុង `CmsgPassBuf` ដោយមិនចាំបាច់ពិនិត្យដែនកំណត់ជាលើកទីពីរ រីឯ `extract_pass_fd_li` ដក descriptor ចេញ និងដាក់សម្គាល់ `FD_CLOEXEC` នៅលើវាសម្រាប់វេទិកាដែលមិនមែន Linux។ នៅពេលមានការកាត់កំណត់ `MSG_CTRUNC` ឬការលុបបំបាត់ដោយមិនស៊ីនក្រូនីស៍（`close_pass_fd_li`）វានឹងបិទ descriptor ដែលបានដំឡើងរួចដោយប្រើលំហ O(1) និងគ្មានការ allocate heap។

### បញ្ជីចុះឈ្មោះ hook ខ្សោយ

`AuxList` ប្រើ `Weak<dyn AuxDrain>` ដើម្បីចុះបញ្ជីខ្សែបណ្ដាញទទេ, `register` បន្ថែមវា, `take_live` អាប់ក្រេដខ្សែបណ្ដាញដែលនៅរស់, `give_back` ប្រគល់វាត្រឡប់មកវិញ, `reclaim_idle` កាត់ចោលធាតុដែលបានស្លាប់តាមទំហំ, `has_idle_capacity` ឱ្យវដ្តព្រឹត្តិការណ៍ពិនិត្យថាតើចាំបាច់ទទេឬអត់, `wake_li` ដំណើរការកូលអាខ្ទាស់ក្រោយពេលប្រើប្រាស់បញ្ចប់។

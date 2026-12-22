# hio_reactor

ម៉ូទ័រសុក្រែតរួមបញ្ចូលសម្រាប់បែកក្រោយប្រភេទ ready នៃ hio ដែលកែប្រើ Linux `epoll` និង macOS `kqueue`: កង់ស្ទរ ready តែមួយណុយ, តារាង ready ជំនាន់, ប្រតិបត្តិការទាំងអស់សម្រាប់ stream / dgram / Unix domain, និង hooks ត្រឡប់អាង buffer ដែលគ្រប់គ្រង។

ការរង់ចាំ ready, ធ្វើឡើងវិញ `EAGAIN`, ការដកស្រង់ metadata batch និង logic ជួល buffer របស់បែកក្រោយទាំងពីរដូចគ្នាទាំងស្រុង, ភាពខុសគ្នាមានត្រឹមតែការហៅ registration និង constants គោលការណ៍មួយចំនួន។ បន្ទាប់ពីម៉ូទ័រត្រូវបានកណ្តាលនៅកន្លែងតែមួយ, បែកក្រោយរក្សាតែ event loop, ប្រភេទ handle សាធារណៈ និង system call ប្លាតហ្វកម។

## ពិសេសសំខាន់

- កង់ស្ទរ ready តែមួយណុយ: រាល់សុក្រែតមាន bit ready និង waker កង់ស្ទររក្សាទុក, ផ្លូវក្តៅអាន handle ដោយផ្ទាល់, មិនកម្សាន់ driver ក៏មិនស្វែងរកតារាងទេ; វដ្តរក្សាតែ slot ខ្សោយដើម្បីបម្លែង event kernel ថាជា handle។
- តារាង ready ជំនាន់ប្រកបដោយកន្សែង: slot ត្រូវបានចែកចាយតាម `READY_PER_SEG` ជាជំហាន, ជំនាន់បង្កើន និង wrap, ជៀសវាង event ចាស់ប៉ះ slot ដែលកែប្រើវិញ; ជំហានទទេនៅខ្នែងត្រូវបានកាត់នៅវដ្តចម្រាញ់, ជំហានទទេនៅកណ្តាលកែប្រើនៅកន្លែងដើម, វដ្តសកម្មមិនត្រូវបាន timer ចម្រាញ់ប្រកាស។
- ការរួមបញ្ចូល monomorphization ស្តាទិក: `ReactorHost` ពិពណ៌នាតែ registration, ការរក្សាទុក write-ready, hooks ចម្រាញ់ និងគោលការណ៍ប្លាតហ្វកម, ប្រភេទរួមបញ្ចូលដូចជា `Sock<H>`, `SockReadyTable` ត្រូវបាន monomorphize នៅពេល compile សម្រាប់បែកក្រោយនីមួយៗ, មិនមាន dynamic dispatch ទេ។
- ការអនុវត្ត protocol រួមបញ្ចូល: stream, dgram, Unix domain, ជម្រើសពង្រីក និងការបញ្ជូន descriptor `SCM_RIGHTS` សរសេរតែមួយដង; បែកក្រោយត្រូវ reference macro `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` ប៉ុណ្ណោះ, ការផ្ទេរ contract ត្រូវបាន generate នៅពេល compile។
- ភាពខុសគ្នារបស់ប្លាតហ្វកមត្រូវបានកើប៊ី: write-ready តាមតម្រូវការរបស់ Linux, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC`, និង filter ទៀនភាពចំណាស់របស់ Darwin, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` ទាំងអស់ស្ថិតក្នុង `ReactorHost` constants និង hooks `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` ពណ៌នាតែដែនកំណត់ម្តង និង kernel call មួយដង។
- buffer ដែលគ្រប់គ្រងនៅតែក្នុងណុយដែលមានទីប្រើ: អាង buffer រក្សាតែ hooks ចម្រាញ់ខ្សោយ (`hio_slab::WeakHookList`), ប្លុកពិតនៅតែជំនួញដោយអាង និងត្រូវបានចម្រាញ់ក្នុងណុយដែលបង្កើតវា, ការភ្ជាប់ទទេមិនប្រើ buffer អានទេ។
- dgram បានភ្ជាប់: `udp_send_connected` / `try_send_connected` មិនបញ្ចូលអាសយដ្ឋានទីដៅ, ទៅ `send` ដោយផ្ទាល់, ជៀសវាង `EISCONN` នៅសុក្រែតដែលបានភ្ជាប់។
- កង់ស្ទរ peer: ការ adopt និង `udp_connect` កត់ត្រា peer នៃសុក្រែត dgram ដែលបានភ្ជាប់, ពេលផ្ញើប្រើវាដើម្បីផ្ទៀងផ្ទាត់អាសយដ្ឋានទីដៅ, មិនហៅ `getpeername` ម្តងៗទៀត; នៅពេលភ្ជាប់បរាជ័យអាន kernel ម្តងទៀត, កង់ស្ទរបង្ហាញតែស្ថានភាពពិត។
- ការកែលម្អ dgram កើប៊ី: `SockReady` រក្សាទុកស្ថានភាព GSO probe នៃ Linux `UdpAux`; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` និង `dont_frag_ok` ផ្ទេរទៅ `hio_posix::udp` និង `hio_posix::net`, បែកក្រោយទាំងពីរទទួលបានសេចក្តីសន្និដ្ឋានដូចគ្នាសម្រាប់សុក្រែតតែមួយ។
- ផ្លូវរហ័ស speculative read: ការទទួលដែលគ្រប់គ្រងពេល kernel read-ready កង់ស្ទរនៅតែមានប្រសិទ្ធភាព អានសាកមុន រួចផ្អាក, ទិន្នន័យដែលលើកពីពេលអានពេញ window មិនចាំបាច់រង់ចាំ event kernel បន្ទាប់ទេ; ការផ្លាស់ប្តែង interest ដែលត្រូវបានបដិសេធត្រូវបង្ហាញកំហុសមុន។

## ការគ្រប់គ្រងលក្ខណៈសម្បត្តិ

- លំនាំដើមទទេ: `ReactorInner` (ស្ថានភាពទទេពេលមិនមានផ្នែក network)
- `net` (បើក `hio_posix/net`, `hio_buf`, `hio_slab`, `libc` ផង): `ReactorHost`, `Sock`, `UnboundSock`, តារាង ready, ផ្ញើ/ទទួល stream និងជម្រើសពង្រីក
- `tcp` (បើក `net`, `hio_posix/tcp`, `hio_posix/fs` ផង): TCP bind/listen/connect, ការទទួលដែលគ្រប់គ្រង, scatter I/O, `StreamVecHost` និង skeleton ផ្ញើឈុត `send_file_range`
- `udp` (បើក `net`, `hio_posix/udp` ផង): ផ្ញើ/ទទួល dgram, batch window, ECN, GSO (Linux; macOS ជា no-op សមមូល), `UdpBatchHost`
- `uds` (បើក `net`, `hio_posix/uds` ផង): Unix domain bind/connect/listen និងការបញ្ជូន descriptor `SCM_RIGHTS`

គោលដៅមិនមែន Unix មិន compile module ណាឡើយ, crate នៅបង្កើតបានដូចធម្មតា, សម្រាប់ការពិនិត្យ slice ទាំងមូល workspace។

## រចនាសម្ព័ន្ធជើវា

- `src/lib.rs`: ការរៀបចំ module និងការគ្រប់គ្រងលក្ខណៈសម្បត្តិប្លាតហ្វកម។
- `src/host.rs`: contract នៃ `ReactorHost` និងស្ថានភាពរួមបញ្ចូល `ReactorInner`។
- `src/ready.rs`: កង់ស្ទរ `SockReady` (រួមមានស្ថានភាព GSO probe Linux និងកង់ស្ទរ peer dgram), ការដកស្រង់ `ReadyEvent` និងតារាងជំនាន់ `SockReadyTable`។
- `src/net.rs`: `Sock`, `UnboundSock`, បើក/adopt/បិទសុក្រែត, ការរង់ចាំ ready និងអាង buffer ដែលគ្រប់គ្រង, ការចូលប្រើកង់ស្ទរ peer។
- `src/op.rs`: វដ្ត retry ready រួមបញ្ចូលសម្រាប់ប្រតិបត្តិការសុក្រែតទាំងអស់ (bit ready → system call → ធ្វើឡើងវិញ `EINTR` / ផ្អាក `EAGAIN`)។
- `src/send_file.rs`: hooks `SendFileHost` និង `send_file_range`, ការផ្ទៀងផ្ទាត់ចន្លោះឈុត, ការរង់ចាំ write bit, ការបូកបញ្ចូល transfer ខ្លី, ការកំណត់ចុងឈុត និងការចែកប្រភេទកំហុសទាំងអស់ស្ថិតនៅកន្លែងនេះ។
- `src/tcp.rs`: ប្រតិបត្តិការ stream និង hooks ផ្ញើ scatter `StreamVecHost`។
- `src/udp.rs`: តារាង batch dgram, ការដកស្រង់ ECN, GSO window, ផ្ញើបានភ្ជាប់ និង hooks `UdpBatchHost`។
- `src/uds.rs`: ប្រតិបត្តិការ stream Unix domain។
- `src/net_ext.rs`: ជម្រើសសុក្រែតពង្រីក, ការ peek មិន consumer និង scatter dgram។
- `src/uds_pass.rs`: ការបញ្ជូន descriptor `SCM_RIGHTS`។
- `tests/unit/ready.rs`: unit test កង់ស្ទរ ready និងតារាង slot ជំនាន់; `tests/ready.rs`, `tests/udp.rs` និង `tests/tcp_vec.rs` គ្របដណ្តប់ផ្លូវសាធារណៈ។

## ការប្រើប្រាស់ និង interface

ឧទាហរណ៍ខាងក្រោមត្រូវបើកលក្ខណៈសម្បត្តិ `net`:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // បើកសូកែតដែលមិនទាន់ត្រូវបានផ្គូផ្គងទៅនឹងឡូប អាចផ្លាស់ទៅកូរគោលដៅឆ្លងថ្នេរ រួចយកមកគ្រប់គ្រង។
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### ដៃចាប់សូកែត

`UnboundSock` តំណាងឱ្យដិសគ្រីបទ័រដែលមិនទាន់បានចុះបញ្ជី អាចផ្លាស់ទៅឆ្លងថ្នេរ; `sock_adopt` យកមកគ្រប់គ្រងនៅកូរគោលដៅ `sock_from_std_tcp` និង `sock_from_std_udp` ទទួលបន្តដៃចាប់ពីបណ្តាញស្តង់ដារ។ `Sock<H>` ស្ថិតក្រោមកូរតែមួយប៉ុណ្ណោះ `ready` ត្រឡប់កាស្សេតត្រៀមរួចរបស់វា `belongs_to` ផ្ទៀងផ្ទាត់ការផ្គូផ្គង។

### តារាងត្រៀមរួច

`SockReadyTable` ប្រើស្លត់បែងផ្នែក និងកូដ ដើម្បីរក្សាទុកដៃចាប់ `ReadyKey` កូដកូនសោព្រឹត្តិការណ៍ខឺណែល; `SockReady` កាស្សេតប៊ីតអាន-សរសេរត្រៀមរួច EOF និងកំហុស ផ្លូវដំណើរការក្តៅអានដៃចាប់ដោយផ្ទាល់ មិនខ្ចីប្រើឌ្រាយវើ។

### ផ្ញើឯកសារ

ចាំបាច់បើកលក្ខណៈ `tcp`។ `send_file_range` ផ្ញើដែនឯកសារទៅសូកែតបែបហូរ មួយប្លុកហៅខឺណែលមួយដង ទិន្នន័យបន្ទុកមិនឆ្លងកាត់លំហអ្នកប្រើ៖

- ការផ្ទៀងផ្ទាត់ការផ្គូផ្គងដៃចាប់ និងការបិទ ត្រូវធ្វើមុនការរង់ចាំណាមួយ៖ បើដៃចាប់មិនស្ថិតក្រោមឡូបនេះ ឬដិសគ្រីបទ័របានបិទរួច ត្រូវរាយការណ៍កំហុសភ្លាម។
- ទទួលតែសូកែតបែបហូរប៉ុណ្ណោះ ដៃចាប់បែបដាតាគរ៉ាម ត្រឡប់ `InvalidInput`។
- ប្រវែងសូន្យត្រឡប់ `Ok(0)` មុនពេលដកយកទិន្នន័យ៖ `sendfile` បកស្រាយប្រវែងសូន្យថាជាការផ្ញើទៅចុងឯកសារ មិនអាចប្រគល់ឱ្យខឺណែលបាន ដូច្នេះ ទោះអរិធវិហួសដែន តែប្រវែងសូន្យ ក៏មិនរាយការណ៍កំហុសដែរ។
- ប្រវែងត្រូវកំណត់តាមដែនដែលអាចតំណាងបានសល់នៃអរិធវិមានសញ្ញារបស់ខឺណែល បើអរិធវិហួសដែននោះ ត្រូវរាយការណ៍កំហុស បន្ទាប់ពីកំណត់ហើយ បើសូន្យ ក៏ត្រឡប់ `Ok(0)` ដូចគ្នា។
- រាល់វគ្គ ពិនិត្យប៊ីតអាចសរសេរបានក្នុងកាស្សេតសិន រង់ចាំសរសេរត្រៀមរួចតែនៅពេលមិនទាន់ត្រៀមប៉ុណ្ណោះ ការភ្ញាក់ខ្លួនក្លែងក្លាយមិននាំឱ្យមានការហៅខឺណែលដែលត្រូវបរាជ័យជាមុនឡើយ។
- រាល់ប្លុកគណនាចាប់ពី `off + បានផ្ញើរួច` ប្រវែងមិនឱ្យលើស `SendFileHost::TRANSFER_MAX`; បន្ទាប់ពីរង់ចាំក្នុងរាល់វគ្គ វិភាគដិសគ្រីបទ័រគោលឡើងវិញ ដៃចាប់ដែលបានបិទរួចមិនប្រគល់ដិសគ្រីបទ័រចាស់ឱ្យខឺណែល។
- បូកបរិមាណដែលបានរុញទៅមុខក្នុងជំហាននេះសិន ទើបពិនិត្យថាដល់ចុងឯកសារហើយឬនៅ៖ បើការហៅជោគជ័យ តែមិនបានរុញទៅមុខទេ បញ្ចប់តាមបរិមាណដែលបានផ្ញើរួច។
- `EINTR` សាកឡើងវិញភ្លាម `WouldBlock` លុបប៊ីតអាចសរសេរបាន រួចឈប់រង់ចាំរហូតដល់វគ្គបន្ទាប់ កំហុសផ្សេងទៀតបញ្ជូនឡើងខាងលើ។
- ខាងក្រោយផ្តល់តែ `SendFileHost::TRANSFER_MAX` និង `send_file_step` ប៉ុណ្ណោះ៖ ទីមួយជាកម្រិតអតិបរមាសម្រាប់មួយប្លុក ទីពីរត្រឡប់លទ្ធផលនៃការហៅខឺណែល និងចំនួនបៃដែលវាបានរុញទៅមុខ ការផ្តាច់ដោយសញ្ញាក៏រាយការណ៍ដូចដើម ការចាត់ថ្នាក់ទាំងអស់ប្រព្រឹត្តដោយស្គេលេតុង។

### ការតភ្ជាប់ខាងក្រោយ

`ReactorHost` ពិពណ៌នាតែពីការចុះបញ្ជី ការរៀបចំការពារសរសេរត្រៀមរួច ហុកស្តារឡើងវិញ និងយុទ្ធសាស្ត្រវេទិកាប៉ុណ្ណោះ; `ReactorInner` រក្សាទុកស្ថានភាពរួម និងហុកស្តារឡើងវិញប្រភេទខ្សោយ។ បន្ទាប់ពីខាងក្រោយនីមួយៗអនុវត្ត `ReactorHost` រួច ប្រតិបត្តិការហូរ ដាតាគរ៉ាម និងដែន Unix ត្រូវបានបង្កើតជាស្ថានភាពតែមួយដោយ crate នេះ។

`tcp_driver_impl!` `udp_driver_impl!` `net_driver_impl!` បង្កើតការអនុវត្តបញ្ជូនសម្រាប់ `*Driver` ខាងក្រោយរក្សាទុកតែដៃចាប់សាធារណៈ ការហៅប្រព័ន្ធវេទិកា និងហុកមួយចំនួនតូចប៉ុណ្ណោះ; ការកែសម្រួលដិសគ្រីបទ័រនៅពេលយកមកគ្រប់គ្រង ត្រូវប្រគល់ឱ្យ `ReactorHost::tune_adopted` ជាធម្មតាមិនធ្វើការកែប្រែអ្វីទេ។ កិច្ចព្រមព្រៀងសម្រាប់ដែន Unix និងប្រព័ន្ធផ្ទុកទិន្នន័យ ត្រូវបានបង្កើតដោយ `uds_driver_impl!` និង `hio_fsblock::fs_driver_impl!`។

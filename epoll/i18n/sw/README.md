# hio_epoll

Mzunguko wa nyuma wa Linux wenye uhakika wa mzunguko wa hio. Unabeba mzunguko wa matukio ya kiungo mmoja kwa kutumia maelezo ya `epoll` mmoja, na kutoa kutawisha krossi-kanda, muundo na saa, usimamizi wa uhakika wa soketi, TCP, UDP, soketi za ukungu wa Unix, operesheni za faili, ufuati wa ishara na usafirishaji wa `sendfile`.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) inaweza kutumia crate hii moja kwa moja, au katika hali ya kiotomatiki, kurudi kwenye crate hii pale kernel haiiungi mkono `io_uring` (kama vile toleo chini ya 5.1) au mipaka ya idhini ya kontena inapokuwepo. Zote mbili zinaushiriki mfumo uleule wa aina za umma na mkataba wa dera wa [hio_trait](https://docs.rs/hio_trait), hivyo protokoli za tabaka la juu hazihitaji kujua backend halisi inayotumiwa.

`epoll` haiwezi kushinazisha faili za kawaida; simulizi zinazohusiana na diski zinatolewa kwa kanda ya mazingira ya diski ya pamoja inayowezeshwa kama inahitajika, na matukio ya kukamilishwa yanarudi kwenye mzunguko wa matukio kwa kutawisha.

## Sifa za Msingi

- Mzunguko wa matukio ya maelezo mmoja: `epoll_create1` huelea mzunguko, `epoll_pwait2` inakusanya uhakika kwa muda wa nanosekondi (kiinsha cha kale kinakataa kwenye `epoll_wait` inayofuata kwa milisekondi), tukio la juu la 128 kwa mzunguko mmoja, na nafasi 32 zinabaki baada ya kufungua nafasi tupu.
- Uzinduzi wa ukingo: wakati socket inapopokelewa, unahitaji kusajili mara moja shauku ya usomaji ya `EPOLLIN | EPOLLET | EPOLLRDHUP`; ukingo wa upande wa usomaji hutoa taarifa tu ya mabadiliko halisi ya hali. `EPOLLET` hufanya kazi kulingana na kipengele kilichosajiliwa, si kulingana na biti la tukio; hivyo shauku ya uandishi ya `EPOLLOUT` pia ni ya uzinduzi wa ukingo: inapachanwa katika usajili uleule mara ya kwanza mwandishi anapokwama, na hubaki huko. Baadaye, kila uandishi unapokutana na `EAGAIN`, kernel hutoa taarifa ya ukingo mpya wa uandishi; hali thabiti ya kusimama kwa uandishi na mengine hayasababishi tena `EPOLL_CTL_MOD`. Kila socket huhifadhiwa hali ya shauku iliyosajiliwa na kernel, na usajili hubadilishwa mara ya kwanza tu; kushindwa kubadilisha kunafuta biti ya ukaribu iliyohifadhiwa na kuhamisha hitilafu kwa subiri ijayo, bila kamwe kuichukulia kuwa alama ya ukaribu.
- Kudhibiti kashio la uhakika upande wa kusoma: ukaguzi ambao ni mfupi kuliko uwezo wa hifadhi huthibitisha soketi imeshikishiwa, hivyo kufuta `RD_READY` / `RD_ASSUMED` mara moja, na ukaguzi ufuaje ukiwa katika `epoll_pwait2`; kufungua kipande kamili kinahifadhi kashio, na kiinsha kilichoashwa kwa ukingo hakikatakiwi kuwasilisha tena hali ileile ya kufunua, kashio hupatia ukaguzi ufuaje kuingia moja kwa moja kiinshani bila kusimama milele. Matokeo ya bati sifuri (upande mwingine umefungwa nusu) pia yanahifadhi kashio, na kukosa fupiokwisha huendelea kurudi 0. Nukuu ya sehemu inasema hali hii isiyoingiliana ya "kushikisha hadi `EAGAIN` au kufungua kamili".
- Hifadhi ya ukaribu na uthibitishaji wa vizazi: kifungashio cha handle kushiriki `Sock` ya [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) ya injini, na kushikilia moja kwa moja `Rc<SockReady>`; njia ya haraka inasoma biti za hifadhi bila kukopa dera wala kutafuta kwenye jedwali; `SockReadyTable` huhakikisha `ReadyKey` ya kila nafasi kulingana na vizazi, hivyo matukio ya kernel yaliyokelewa hayawezi kugusa nafasi iliyotolewa tayari au kutumiwa tena.
- Kufungwa nusu na kutengwa kwa kosa ya zamani: `EPOLLRDHUP` inarekodiwa kama `RD_EOF`, inamaanisha tu upande mwingine umefunga upande wa kuandika, haidai kosa za kuandika; kumkaribia `WouldBlock` hufuta vibepa vya kashio na `RD_ERR` ya zamani, na kosa inayobaki inatuwea na `EPOLLERR` ifuatayo.
- Hakuna kutuma ishara: njia ya `send` huwa na `MSG_NOSIGNAL` kwa uwaongo, upande mwingine anarudisha kosa, haitokezi `SIGPIPE`.
- Kukagua kwa kasi soketi: `DriverCfg.net_busy_poll_us` ikiwa sifuri siyo sifuri, soketi zilizochukuliwa (ikiwa na `sock_from_std_tcp` / `sock_from_std_udp`) zinaweka `SO_BUSY_POLL` mara moja, na kulingana na kiungo ambacho kanda ya simulizi iko, zinaandaa `SO_INCOMING_CPU`, kupungua mtandao wa mtandao kufanya kutolea kwa ukanda wa kutolea soketi hii kiungo hicho. Kiinsha haina tija au kukianga opsheni yoyote huwa na mfululizo wa awali, na kuchukua bado kunafaulu.
- Kutawisha krossi-kanda: `EpollWake` inoundwa na `eventfd` na `AwakeFlag` ya pamoja. Mzunguko lengo unakua unaweka tu alama, unaweka kwa kizige tu wakati mzunguko unaanza kulala; kutawisha baada ya mzunguko kufungwa ni tupu.
- Mzunguko safi bila kukopa: hali ya usimamizi wa ishara inahifadhiwa kwenye `EpollDriver`; hapana ufuati, mzunguko mzima hupita kufungua hali ya ishara; majira 4 ya kanda-mwili ya kutolea kwa uongo wa baadaye huuangalisha tupu kwanza, mzunguko tupu hufuta kwa nguvu ya dhaifu au kujenga kanda kwa kufungua.
- Marejeo ya nafasi za jeni: nafasi za kufuati faili / mchakato / maelezo ya asili na kufuati kwa kuingiza huwekwa na `GenSlab` ya [hio_slab](https://docs.rs/hio_slab), kufikisha kwa kiashiria na jeni kwa O(1), matukio ya kiinsha yaliyostahili hayafiki nafasi zilizotengwa au zilizorejea.
- Usajili thabiti wa pamoja wa kusikiliza: kusikiliza direktori kunaoendeshwa na dera kushiriki descriptor moja ya `inotify`; mara ya kwanza hutumika, husajiliwa mara moja, na baadaye hukusanywa tena shauku ya mara moja tu. Baada ya subiri kumalizika, hakuna usajili mpya wa kernel unaongezwa au kufutwa; `LinuxDirWatch` ya nje husajili descriptor yake katika nafasi tofauti kila inaposubiri, na inapofungwa hutolewa pamoja na descriptor hiyo, huku kila mchakato wa pamoja ukiwa na waker wake; safu ya utoaji uliochelewa hubeba umiliki wa descriptor, hivyo kufuta usajili uliochelewa hakufuti kwa makosa usajili mpya unaotumia namba hiyo hiyo.
- Kupanua injini ya pamoja: [hio_posix](https://docs.rs/hio_posix) hutoa kanda ya faili na msaada wa soketi, [hio_linux_sys](https://docs.rs/hio_linux_sys) hutoa muundo, saa, injini ya ishara, ufuati wa faili kwa kundi, kutengeneza mchakato, hifadhi ya pamoja, na ufuati wa maelezo ya asili; mizunguko miwili ya nyuma ya Linux hushiriki mwenendo mmoja.
- Uhamisho bila nakala ndani ya kernel: wakati `fs` na `tcp` zimefunguliwa kwa pamoja, `SendFileHost` hutekelezwa kwa kutumia `libc::sendfile` kupeleka sehemu ya faili kwenye socket ya mtiririko; kikomo cha mara moja hutolewa na `TRANSFER_MAX` ya hook hii (1 MiB). Kila sehemu inapohitaji kuitwa, hali ya uandishi ya hifadhi huchunguzwa kwanza; isipokuwa iwe tayari, mchakato hukwama. Baada ya buffer ya utumaji kujaa, uendeshaji unaendelea katika mzunguko ujao wa uandishi uliokamilika.
- Kusimamisha kwa utendaji: `Drop` ya `EpollSock` inafuta kwa usalama kwenye kanda ya simulizi kufuta kila, kurejesha nafasi, kufunga maelezo, na kutawisha kanda zilizoshikiliwa; `EpollFile` hushiriki maelezo kwa `Rc<OwnedFd>`, operesheni zilizoelekezwa zina shati zake, mshika wa mwisho anafunga. Vipande vya juu vinafuta shati kwa `sock_drop` / `file_drop` chache, mchakato haufanywi operesheni.
- Sehemu za sifa ortogonali: `net`、`tcp`、`udp`、`uds`、`fs`、`ktls`、`signal`、`shm`、`proc`、`tty`、`watch` kila moja inasimamiziwa kwa kipekee, kuingiza viungo vya msingi kulingana na mahitaji; lengo la si Linux bado linaweza kukusanywa。

## Kudhibiti Sifa

- Sifa zisizo na chochote kwa chaguo-msingi: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (pamoja na kufungua `hio_posix/net`, `hio_reactor/net`, `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, hali ya ukaribu wa socket na `NetDriver` / `NetStdDriver`
- `tcp` (pamoja na kufungua `net`, `hio_posix/tcp`, `hio_reactor/tcp`): utekelezaji wa `TcpDriver`, utumaji na upokeaji kwa vekta, na upokeaji wa pakiti unaosimamiwa kwa kukodisha vizuizi kulingana na ukubwa unaobadilika
- `udp` (pamoja na kufungua `net`, `hio_posix/udp`, `hio_reactor/udp`): utekelezaji wa `UdpDriver`, utumaji na upokeaji kwa wingi, ECN katika utumaji na upokeaji, na utumaji uliogawanywa
- `uds` (pamoja na kufungua `net`, `hio_posix/uds`, `hio_reactor/uds`): utekelezaji wa `UdsDriver`, socket za njia na za nafasi ya majina ya kimajarida
- `fs` (pamoja na kufungua `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, pamoja na kushiriki injini ya [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)
- `ktls` (pamoja na kufungua `hio_linux_sys/ktls`): wakati `tcp` pia imefunguliwa, `EpollSock` hutekeleza `AsKtlsFd`; `ktls_supported` hutoa taarifa ya matokeo ya uchunguzi, na `install_ktls` husakinisha funguo za utumaji na upokeaji kupitia `install_ktls_stream`
- `signal` (pamoja na kufungua `hio_posix/signal`, `hio_linux_sys/signal`): `SignalDriver`, ambapo handle ya ishara ni `LinuxSignal` ya hio_linux_sys
- `shm` (pamoja na kufungua `hio_linux_sys/shm`): `ShmDriver` na `EpollShm`
- `proc` (pamoja na kufungua `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` na `proc_kill`
- `tty` (pamoja na kufungua `hio_posix/tty`): `TtyDriver` na `EpollRawGuard`
- `watch` (pamoja na kufungua `hio_linux_sys/watch`): `WatchDriver`, kusikiliza direktori, kusubiri mchakato utoe, kusubiri descriptor za awali na kusikiliza orodha ya mounting kwa `EpollMountWatch`

Wakati `fs` na `tcp` zimefunguliwa kwa pamoja, `EpollDriver` pia hutekeleza `SendFileHost` na `SendFileDriver`.

## Muundo wa faili

- `src/lib.rs`: mpangilio wa sehemu, kudhibiti sifa na vuto vya crate mizizi.
- `src/epoll/`：`EpollPlatform`、`EpollDriver`、hurito ya matukio ya `epoll`、hali ya tayari ya pamoja `ReactorInner`、kutoa msaada wa kuondoa na msafiri uliochelewa wa `hio_slab::DeferQueue`（mabadiliko ya msimamo wa kuandika、ukandamizaji wa socket/usikivu）。
- `src/wake.rs`: `EpollWake` inoundwa na `eventfd` na `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` imeundwa, mchanganyiko wa `NetDriver` / `NetStdDriver` kwa injini ya pamoja, pamoja na kudhibiti kashio la uhakika upande wa kusoma (`note_stream_read`).
- `src/tcp.rs`: mchanganyiko wa `TcpDriver` na kutosha kwa `StreamVecHost` yenye `MSG_NOSIGNAL`.
- `src/udp.rs`: mchanganyiko wa `UdpDriver` na kurudi kwa kila fungo kwa `UdpBatchHost`.
- `src/uds.rs`: mchanganyiko wa `UdsDriver`; njia na ukungu wa kumbukumbu huundwa na injini ya pamoja.
- `src/fs.rs`: shati isiyo wazi ya `EpollFile`, kuingiza `FsBlockHost` na mchanganyiko wa `FsDriver`; operesheni za kawaida huundwa na `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, kukosa kwa kugawanya, lock ya kipande, na kufunga na kumbukumbu ya muda.
- `src/fs_bulk.rs`: kutolea kwa kundi la faili ya hio_linux_sys na utafutaji wa habari ya volu kwa kanda ya diski.
- `src/signal.rs`: `SignalDriver`, inayoingiza rejista ya ishara za kiinsha ya hio_linux_sys.
- `src/watch.rs`: `WatchDriver` na jedwali la nafasi la jeni la `GenSlab`; faili, kuzidi mchakato na kukosa kwa maelezo ya asili.
- `src/mount.rs`: jedwali la uunganishaji linasikiliza `EpollMountWatch` na jedwali la nafasi za uunganishaji linalotegemea `GenSlab`; kila msubiri mwingine kati ya wasubiri wengi kwenye usikilizaji mmoja ana `hio_slab::wait::WaitSet` moja iliyosajiliwa, ughairi huondoa yake mwenyewe tu, na tukio lilitokea linawaamsha wasubiri wote waliohai.
- `src/proc.rs`: `ProcSpawnDriver`, inayoingiza operesheni za kutengeneza mchakato za hio_linux_sys.
- `src/shm.rs`: `ShmDriver` na `EpollShm`.
- `src/splice.rs`: Utekelezaji wa `SendFileHost`, wenye kikomo cha 1 MiB kwa mara moja na `libc::sendfile` moja; `SendFileDriver` huendesha ombi kwenye mfumo wa pamoja wa `send_file_range`, huku kujaribu tena na kupunguza kasi vikishughulikiwa na hio_reactor.
- `src/net_ext.rs`: usawazishwaji wa soketi na kutolea kwa shati ya asili ya `NetExtDriver`.
- `src/uds_pass.rs`: kutoa kwa maelezo vingi, `MAX_PASS_FD` na msaada wa kufungua kwa injini ya pamoja.
- `src/tty.rs`: hali ya kawaida ya terminali na kusoma na kuandika kwa ukubwa.
- `tests/unit/`：`net.rs`、`mount.rs`、`watch.rs` na `epoll.rs` kufunika kufunga hali ya tayari、orodha ya nafasi na msafiri uliochelewa；mahojiano ya mwingiliano yupo katika sanudu ya mizizi ya `tests/`.
- Muundo na saa hutoa na hio_linux_sys, crate hii hairejeshi tena.

## Matumizi na Kichwa

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Kanda nyingine zinaweza kufupya EpollWake kisha kutumia wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Mwshinazishi wa chache na Kutawisha Krossi-kanda

- `EpollPlatform` imeunda `Platform`: `probe_topo` inarudi `LinuxTopo` ya hio_linux_sys, `new_driver` huelea `Rc<EpollDriver>` inayoingiza kanda ya sasa na `EpollWake` inayoweza kufupya krossi-kanda. `EpollDriver::new` ni ya siri, kuanzisha hufuata mwelekeo mmoja.
- `EpollDriver` imeunda `IoDriver`: `flush_submit` (mazingira ya uhakika haina jira la kutuma, inarudi idadi ya ishara zilizohifadhiwa kwa mzunguko huu), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (inarudi maelezo ya `epoll`) na `local_wake`.
- `EpollDriver::cfg()` hurudisha `DriverCfg` inayotumika: kabla ya uundaji, vigezo havitathminiwa; `SqPoll`, `IoPoll`, na `napi` hujengelezwa kuwa kusubiri kwa kukatizwa, huku bajeti ya kuzunguka shughuli ya soketi na `setup_tier` zikihifadhiwa kama zilivyo; `register_aux_drain` husajili vifundo vya msaada wa kupata matone kwa rejea dhaifu; baada ya kuwasha `fs`, `fs_pool_started` na `fs_pool` kwa mtiririko hutabia na kuanzisha hifadhidata ya diski ya mzunguko huu.
- `EpollWake` imeunda `RemoteWake`, `wake` inaweza kutumika kanda yoyote. Shati inatolewa na `new_driver`, kufupya hushiriki `eventfd` ileile; simulizi baada ya mzunguko kufungwa inakuwa tupu.
- `hio_posix::aux::AuxDrain::drain` inarudi idadi ya vitu vilivyofanyika kwa mzunguko huu. `submit_wait` hufuta mara mbili zilizorejisitwa kabla ya kulala na baada ya kurudi, vitu vilivyotumwa na kanda ya msingi havihitaji kusubiri saa.

### Muundo na Saa

- `LinuxTopo` ya hio_linux_sys imeunda `Topology`, inasoma CPU za kisasa zinazoruhusiwa na kutoa `pin_current`, `pin_verify` kufunga kiungo.
- `LinuxClock` ya hio_linux_sys imeunda `Clock`, `now_ns` inasoma saa isiyoingiliana; `mono_now_ns` inarudi tambari ya nanosekondi ya saa ileile.
- `platform::IS_NATIVE` inaonyesha kusema mzunguko wa sasa unalenga Linux.

### Soketi na Hifadhi

Hitaji la kuwasha sifa ya `net`.

- `UnboundSock` inaganda maelezo bado hayajapewa mzunguko fulani, imeunda `AsRawFd` na `AsFd`, inaweza kutazamwa na `domain`, `sock_type` kugundua ukungu na aina, na kugeuzwa kwa kiungo lengo.
- `EpollSock` ni soketi iliyochukuliwa na mzunguko, inatoa `raw_fd`, `domain`, `sock_type` na `AsRawFd`. Aina hii haiwezi krossi-kanda; baada ya kufungwa `raw_fd` inarudi `-1`.
- `EpollBufPool` na `EpollManagedBuf` ni viwili vya aina ya `ManagedBufPool` na `ManagedBuf` kwenye [hio_buf](https://docs.rs/hio_buf), hushiriki mwenendo ileile na mizunguko mingine.
- `EpollDriver` imeunda `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` na `sock_drop` chache; pia imeunda `NetStdDriver`, inayotoa `sock_from_std_tcp` na `sock_from_std_udp`.
- Maelezo mapya yote hufungwa kama isiyo-blokina na `FD_CLOEXEC`, na kufuata `SockCfg` kufanya upitishwaji wa anwani, hifadhi ya kufungua/kuandika na opsheni kama `IPV6_V6ONLY`.

### TCP na Kusafirisha Faili

Hitaji la kuwasha sifa ya `tcp`.

- `EpollDriver` imeunda `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` na `tcp_shutdown`.
- `tcp_connect_with` hufungua kwanza uunganisho wa kawaida kisha kufungua fungo la kwanza; kufungua kwa hali ya kupumua hutumia uhakika wa kuandika kwa ishara, na `SO_ERROR` inatofautisha kufaulu na kukata.
- `tcp_recv_managed` inakubali tu uhakika wa kusoma ulioundwa na kiinsha, inafungua vipande vya hifadhi kwa kundi la ukubwa linalobadilika kwa soketi kila (K1/K2/K4/K16/K64, mwanzoni K4): kufungua kinachozalisha uwezo kamili wa kipande kinaweka ngazi moja, kukosa kwa mfululizo hushusha ngazi moja, `EAGAIN` hahifadhi ngazi. Njia ya joto tena haitumii `FIONREAD`, na `MSG_PEEK` haishikili tena ukingo wa zamani; `FIONREAD` inabaki tu kwa `NetExtDriver::sock_fionread` kwa kichwa cha kuangalia uwezo.
- Kukosa kwa kundi hutumia `readv`, kufungua kwa kundi hutumia `sendmsg` yenye `MSG_NOSIGNAL`, `iovec` hadi 16 zinabaki kwenye stack, zikiita kushikwa kwenye heap na kuwazuwa na `UIO_MAXIOV`. `tcp_send_zc` kwenye `epoll` haina njia ya bila-kunakili, ni sawa na `tcp_send`.
- Wakati `fs` na `tcp` zinapoangaziwa pamoja, `SendFileDriver::send_file_raw` hupitisha kipindi cha faili kwa mfumo wa pamoja `send_file_range`; uthibitishaji, ukururaji wa biti ya uandikivu na uainishaji wa makosa zote zimefanyika katika hio_reactor, crate hii hufanya `sendfile` mara moja tu. Urefu sifuri hurejesha `Ok(0)` kabla ya kuchepeshwa; `sendfile` huuona hiyo kama kutuma hadi mwisho wa faili. Urefu hupunguzwa kulingana na mipaka inayoweza kuwakilishwa na `i64`, na ukiukaji wa ofseti huripotiwa kama hitilafu tu ikiwa urefu ni zaidi ya sifuri.
- Baada ya kuwasha `ktls`, uteuzi wa `AsKtlsFd` wa `EpollSock` hutoa taarifa ya matokeo ya kumbukumbu ya `probe_kernel_tls` kupitia `ktls_supported`; `install_ktls`, baada ya `install_ktls_stream` kukataa vinywele visivyo vya mtiririko, husakinisha funguo za kutuma na kupokea; biti ya uwezo `ktls` ya `EpollDriver` ni sawa na `all(tcp, ktls)`, ikidhibitishwa kuwa uongo pale haijawashwi.

### Usafirishaji wa UDP

Hitaji la kuwasha sifa ya `udp`.

- `EpollDriver` kuteuza `UdpDriver`：usambazaji wa sync `udp_bind`、`udp_connect`、`udp_local_addr`、`set_gro`、`gso_max_seg`、`set_tos_ecn`、`set_ttl`、`dont_frag_ok`；kumtoa na kukandiza wa async `udp_recv_from`、`udp_send_to`、`udp_recv_batch`、`udp_send_batch`、`udp_send_gso`；njia ya haraka ya si blocking `try_recv_from`、`try_send_to`、`try_recv_batch`、`try_send_batch`、`try_send_gso`。
- Kikomo cha mfululizo mmoja huamuliwa na uwezo wa mfululizo. Kutuma na kupokea kwa mfululizo hujaribu kwanza kukamilisha mfululizo mzima kwa `recvmmsg` na `sendmmsg` mara moja; ikiwa kernel haijaisasa, hudumisha kwa `recvmsg` na `sendmsg` kwa pakiti kwa pakiti.
- `set_gro` hweka `UDP_GRO`; `gso_max_seg` hutumia jaribio moja la mwendelezo kuangalia uwezo wa `UDP_SEGMENT`, kurejesha kikomo cha payload kulingana na familia ya anwani (IPv4 65507, IPv6 65487), ikiwa uchunguzi au urejeshaji umeshindwa hurejesha 1; `udp_send_gso` hujumuisha vipande katika `sendmsg` moja yenye `UDP_SEGMENT`, huku idadi ya vipande ikikabiliwa na uwezo wa ugawaji.
- Anwani ya upande lengo ya soketi iliyounganishwa huangaliwa na ukumbukumbu wa upande mwingine uliowekwa na kufungua na `udp_connect`; kufungua kwa kundi haitumii `getpeername` kwa kila fungo; anwani iliyokosa hata bado inakataliwa kwa `EISCONN`.

### Soketi za Ukungu wa Unix

Hitaji la kuwasha sifa ya `uds`.

- `EpollDriver` imeunda `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` na `uds_shutdown`, hujitolea njia za faili na jina la ukungu linaloanza kwa NUL.
- `uds_bind` inapokutana na `EADDRINUSE` hujaribu njia kwanza; ni vitu vya zamani tu vilivyobaki vya faili ya soketi na vilivyokata uunganisho vinafutwa kisha kurudi, wasimamizi walio na maisha na faili za kawaida vinabaki vilevile.

### Operesheni za Faili

Hitaji la kuwasha sifa ya `fs`.

- `EpollFile` inatoa `raw_fd`, `AsRawFd` na `Debug`. Baada ya kufungwa `raw_fd` inarudi `-1`.
- `EpollDriver` imeunda `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` chache, na `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` inajitolea `O_DIRECT` na ishara ya kufunga hifadhi; kusoma na kuandika kwa nafasi hutumia `pread` na `pwrite`, haitumii mkonyo wa faili ya pamoja; `SyncMode::Data` na `Barrier` ya `file_sync` hutumia `fdatasync`, `Full` hutumia `fsync`.
- `EpollDriver` imeunda `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` na `fs_set_time`.

### Ishara

Hitaji la kuwasha sifa ya `signal`.

- `EpollDriver` imeunda `SignalDriver`, `Cap::signal` ni `POSIX_SUPPORTED`, na kutoa `signal_open`, `signal_next` na `signal_close`; shati ya ishara ni `hio_linux_sys::signal::LinuxSignal`, hushiriki rejista ileile ya ishara za kiinsha na mwimbiaji na mzunguko wa nyuma wa `io_uring`.
- Hali ya usimamizi inahifadhiwa kwenye mwshinazishi, `signal_open` inaweka kweli, `signal_close` na kuf

### Ujenzi wa Kikundi-Platform

Lengo lisilo la Linux, mstari mkuu wa crate ni tupu; aina za mwshinazishi, mtandao, faili na ishara hazipo. Mzunguko wa juu hivyo unaweza kukamilisha kusanywa na ukaguzi wa kikundi-platform katika mazingira kama macOS, Windows.

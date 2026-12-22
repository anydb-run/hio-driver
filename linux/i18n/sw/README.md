# hio_linux

Kipengele cha Linux cha hio runtime, kinachotoa mzunguko wa matukio wa `io_uring` wa kukamilishwa na mzunguko wa matukio wa `epoll` wa ukojwa tayari, kikupelekeza kwa mzunguko wa utelezi wa kiini moja utambuzi wa toposhia, uthubutu wa mstari mwingi, nafasi zisizobadilika za faili, TCP, TLS ya kernel, mizunguko ya UDP na uunganaji wa sehemu, soketi za udhima ya Unix na kanuni za faili zisizokamilika.

Kipapatuo kimoja kinachaguliwa kiotomatiki kulingana na mazingira ya utendaji: kernel mpya inapita `io_uring`, kernel ya zamani au kontena zenye kikomo inarudisha `epoll`. Mzunguko wote mbili wanagawanya aina za umma zilizowekwa pamoja, `LinuxDriver` na viunganishi vyote ni muumati wa kipengele cha wakati wa kushirikisha, tabaka la protokoli halihitaji kugundua utendaji halisi.

Ombi la kernel la kukamilisha linaendelea kubeba bufamu na hali ya maenelezo hadi kurudi; mstari wa mfumo wa kawaida haumiwi na mzunguko yoyote. `hio_linux` inasimamisha mfano wa mzunguko, nafasi zilizomo na pwani ya bufamu kwenye kiini moja cha kazi, ikiwa uthubutu mwingi unagawanywa na kiunganishi cha uthubutu `LinuxWake`; uthubutu hutia kipaumbele alama ya kawaida ya atomiki ya uthubutu, kiini cha kazi cha prosesa ileile kinaweza kutoa tukio la kukamilisha moja kwa moja kupitia mzunguko wa ujumbe.

## Sifa kuu

- Ulinganaji wa otomatiki wa vipengele viwili: `LinuxBackend` inatofautisha utendaji wa otomatiki, kutia kipaumbele `io_uring` na kutia kipaumbele `epoll`; hali ya otomatiki inaandika matokeo ya utambuzi kwenye kumbukumbu ya hali tatu ya kiwango cha prosesa (isijulikani, inapatikana, haipatikani). Isijulikani, angalia kwanza `io_uring_disabled` kisha kuunda mzunguko halisi, kufanikiwa rekodi kama inapatikana, kutokuwa na uwezo rekodi kama haipatikani; inapatikani unda mzunguko moja kwa moja, kukiwepushwa wakati wa utendaji badilisha kurekodi haipatikani; haipatikani ndogo `epoll`. Uhabaishaji wa wakati wa rasilimali inarudisha tu, haibadili kumbukumbu.
- Kushindikana inarudisha: `io_uring_setup` inarudi `ENOSYS`, `EPERM`, `EACCES` au `EINVAL` rekodi kama haipatikani daima na kubadilisha kwenda `epoll`; mfumo wa `io_uring_disabled=2` hautamshughulikia. Makosa mengine yasiyo uhabaishaji wa wakati ya kufuata wazi na si kumbukumbu.
- Viunganishi vya kufikisha makosa kufikia kipengele kingine: Kupeleka soketi au faili ya mzunguko wa `epoll` kwa driver ya `io_uring` itakuwa na `InvalidInput`, haitikisii maenelezo yasiyokuwa ya mzunguko huo.
- Kiti cha kernel kisicho na uvumbuzi: vipengele vya kundi la mzaa, vipengele vya kundi la kumaliza na kichwa cha pete kilichoshirikiwa vinaandikishwa kwa bajeti ya ABI ya kernel, vilivyothibitishwa na maamukani ya ukubwa na mwingiliano wa wakati wa kutumwa, bila kutumia maktaba za uvumbuzi za wingu.
- Ushauriano wa sifa kwa hatua: kuanzishwa kwa pete linaondoka kwa alama ya `EINVAL` kulingana na kipimo cha msaada wa toleo la kernel; utambuzi wa maelezo na usajili wa vigezo vya pete vinajaribiwa kuwazi na kutoroka kwenye njia ya jumla kama vikiwepo.
- Utawazishaji mchanganyiko kati ya nyuklia: `LinuxWake` inabeba alama ya kutulia, `eventfd` na kigezo cha pete ya dhumu; kiini cha dhumu chikichakaa hakitoi system call, nyuklia za kazi zinazofanana zinapendelea kutumia `IORING_OP_MSG_RING` bila kiti cha kutuma, na nyuklia za kawaida zinarudi kwenye `eventfd`.
- Ukaguzi wa asinkroni na uokeshaji wa vitu visivyo na mwenyelezi: `OpFuture` inahamishia haki ya buffer kwenye muktadha wa nafasi na kuingiza ukaguzi wa asinkroni kwenye kundi, na baada ya kernel kutorudia polepole, buffer, sehemu za pete ya buffer au kigezo kipya cha kupokea hutolewa.
- Kusubiri kwa uwasilishaji mmoja: kuamsha uchunguzi wa mara kwa mara na uwasilishaji uliowekwa kando huingia kerneli pamoja kupitia `submit_and_wait(1, ...)`; duru za kusubiri hazihitaji tena simu ya mfumo ya ziada kwa ajili ya uwasilishaji.
- Kutumia tena vitaliazi vya muda: kufungua kwa njia fupi na operesheni ndogo za scatter-gather hushiriki `ScratchPool` ndani ya kidereva; vitaliazi vya njia na majedwali ya `iovec` hutumika tena kati ya duru, na wakati havitumiki hurejeshwa kwa kiwango kilichodhibitiwa kulingana na kikomo cha uhifadhi.
- Utafutaji wa sloti mara moja: tukio la ukamilishaji hutumia `get_checked_mut` mara moja ili kuthibitisha kizazi na kupata sloti kwa wakati mmoja; ukamilishaji uliotolewa au ulio pitwa na wakati hutupwa moja kwa moja, bila kutafuta tena kwenye jedwali.
- Uvunjaji wa usawaziri: `LinuxFile` na `LinuxSock` hushiriki `Rc<OwnedFd>` ya thread moja; kila operesheni inayoendelea inashikilia clone; `Drop` kupitia `file_drop` / `sock_drop` chaguo-msingi hughairi na kuachilia kwa usalama kwenye thread inayotoa wito, bila kuweka kazi kwenye foleni.
- Urejeshaji wa masharti wakati bila shughuli: `has_dirty_reclaim` huwekwa kuwa kweli tu ikiwa slab ina kurasa zinazoweza kurejeshwa, ndoano ya urejeshaji imesajiliwa, au kitaliazi cha kuweka muda kimezidi kikomo cha uhifadhi; kwa hiyo, kitanzi cha kutofanya kazi kinaweza kuzuia kwa muda usio na kikomo badala ya kuzunguka bure.
- Vipande vya sifa visivyohusiana: `uring`, `poll` na `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` vyote vinakusanywa kwa kikao cha kushirikisha vya kipekee; lengo lisilo Linux linakusanywa kama halmashauri tupu, kuhakikisha eneo la kazi la juu linaweza kumaliza uchunguzi wa platform nyingi.
- Uchunguzi wa vifaa na mazingira: uchunguzi wa topolojia ya pamoja unasoma `cpu_capacity` ya kila CPU inayoruhusiwa katika safari moja; picha ya haraka hutoa moja kwa moja uainisho wa mwisho wa Perf/Eff (orodha ya `/sys/devices/cpu_atom/cpus` na thamani za ukingo za `cpu_capacity`; ikiwa taarifa zote hazipo, huhesabiwa kuwa Perf); moduli ya `tune` hutathmini kioti ya CPU kwa kufuata mnyororo wa mababu wa `cpu.max` ya cgroup v2 ya mchakato huu (au `cpu.cfs_quota_us` chini ya uunganishaji wa v1 `cpu,cpuacct`), na hutathmini hali ya matumizi madogo ya nishati kutokana na kiwango cha jukwaa vya ACPI au hali ya betri; `ProfileEnv` huundwa na jenga la uendeshaji la `hio`, huku ikibeba tu ukubwa wa msingi wa ukurasa na mipangilio ya awali, huku kioti, hali ya matumizi madogo ya nishati na picha ya haraka ya topolojia zikihesabiwa wakati wa kutolea `HardwareProfile`. `probe_eff_cpu_li` hutoa orodha ya viini vya ufanisi wa nishati katika uchunguzi uleule, `confine_eff_cpu` huweka kizuizi kwa worker kwenye mkusanyiko huo, na `bind_local_numa` huweka `MPOL_PREFERRED` kwenye nodi ya NUMA ya kwanza inayoruhusiwa; watoa wanaoshikilia tayari topolojia hutumia `bind_local_numa_node` kubainisha nodi moja kwa moja; ikiwa kernel haiiungi mkono, ruhusa hazitoshi au nodi inazidi mipaka, hurejesha `false` badala ya kushindwa.
- Kanuni za Linux zilizogawanywa: toposhia, saa, injini ya ishara, uchunguzi wa batch ya katalogi, kuzaliana prosesa, hali ya kugawanya, kufuatilia faili na TLS ya kernel zinazotumwa kwenye kituo kimoja na [hio_linux_sys](https://docs.rs/hio_linux_sys), crate hii inafanya tu kuketi na kurejesha.

## Mida ya sifa

- Sifa za chaguo-msingi (`uring`, `poll`): ncha mbili zinaweza kuchaguliwa
- `uring` (pamoja na kuwasha `hio_uring`): mizunguko ya aina ya kukamilisha ya `io_uring` na kon
- `poll` (hufungua pia `hio_epoll`): mzunguko wa hali ya tayari wa `epoll`
- `net` (hufungua pia `hio_posix/net`, backend mbili za `net`): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` zinazoshirikiwa na backend hizo mbili; jedwali la nafasi zilizobikwa za faili za `io_uring`
- `tcp` (hufungua pia `net`, `hio_posix/tcp`, backend mbili za `tcp`): `TcpDriver`; `io_uring` inasimamia upokeaji wa pakiti kwa pete ya mabuffer (ikiwa na ukamilisho tena wa `ENOBUFS`) na `SEND_ZC`, `epoll` inasimamia upokeaji na usafirishaji kwa kushawishi hali ya tayari
- `ktls` (hufungua pia `hio_linux_sys/ktls`): uwekaji wa vifunguo vya `SOL_TLS` / `TCP_ULP`; ikifunguliwa na `tcp` pamoja, `LinuxSock` hutekeleza `AsKtlsFd`, baada ya sifa hii kufunguliwa `ktls_supported` huarithe matokeo ya uchunguzi, `install_ktls` huiweka vifunguo vya kupokea na kutuma kupitia `install_ktls_stream`
- `udp` (hufungua pia `net`, `hio_posix/udp`, backend mbili za `udp`): `UdpDriver`, kupokea na kutuma kwa kundi, `set_ttl` / `dont_frag_ok` na njia ya haraka ya mabadiliko isiyo na kuzuia; `io_uring` pia hufanya uunganishaji wa vipande GSO/GRO
- `uds` (hufungua pia `net`, `hio_posix/uds`, backend mbili za `uds`): utekelezaji wa `UdsDriver`, njia za `AF_UNIX` na uunganisho kisawia wa kupokea na kutuma kwa soketi za kimfano
- `fs` (hufungua pia `hio_posix/fs`, `hio_linux_sys/fs`, backend mbili za `fs`): `LinuxFile`, kusoma na kuandika mahali maalumu kwa `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, ugawaji wa awali na usimamizi wa sarufisho
- `signal` (hufungua pia `hio_posix/signal`, `hio_linux_sys/signal`, backend mbili za `signal`): `SignalDriver`, `LinuxSignal`; backend hizo mbili hushiriki mchakichi wa `sigaction` na nafasi za kielelezo cha kuamsha
- `shm` (hufungua pia `hio_linux_sys/shm`, backend mbili za `shm`): `ShmDriver` na `LinuxShm`
- `proc` (hufungua pia `hio_linux_sys/proc`, backend mbili za `proc`): `ProcSpawnDriver`, `proc_spawn` na `proc_kill`
- `tty` (hufungua pia `hio_posix/tty`, backend mbili za `tty`): `TtyDriver` na `PosixRawGuard`
- `watch` (hufungua pia `hio_linux_sys/watch`, backend mbili za `watch`): `WatchDriver`, usikilizaji wa sarufisho, kusubiri kumalizika kwa mchakato, kusubiri kielelezo cha faili cha asili na `LinuxMountWatch` / `LinuxMountWatchHandle`

Chini ya `uring` au `poll` moja nje, kushirikisha lengo la Linux litakushindwa. Ikiwa `fs` na `tcp` vinawashwa pamoja, `LinuxDriver` inakamilisha `SendFileDriver` zaidi: `io_uring` inakabiliwa na pwani ya mzunguko `splice`, `epoll` inakabiliwa na `sendfile`.

## Mpangilio wa faili

Crate hii inabakisha tu uchaguzi wa kipengele na tabaka la viunganishi vinavyoweza kuhamishwa, utendaji wa mzunguko mbili wa matukio umeletwa kwenye crate zao za kipengele zao.

- `src/lib.rs`: mpangilio wa moduli, mida ya sifa na kutoa awali la msingi wa crate.
- `src/tune.rs`: Aina ya kiini P/E na orodha ya viini vya ufanisi nishati, kiasi cha CPU ya cgroup, hali ya nishati ya chini na utambuzi wa kuunganisha NUMA wa ndani.
- `src/select/mod.rs`: uchaguzi wa `LinuxBackend`, uchunguzi wa mara moja, uhamilishaji wa mikataba ya `LinuxDriver` / `LinuxWake` / `LinuxPlatform` na enum za mikono; makro ya utangulizi kama `forward!`, `forward_pair!`, `forward_async_triple!` huzalisha utekelezaji wa uhamilishaji kulingana na tokeo.
- `src/select/cache.rs`: kashita ya hali tatu za uwezekanaji wa `io_uring` kwa kiwango cha mchakato (haijulikani, inapatikana, haipatikani), kila kiini cha kazi kinasiri matokeo ya uchunguzi uliofanywa mara moja.
- `src/select/fut.rs`: kutuma future moja kwa moja kwa backend, bila kuzungusha katika hali moja ya coroutine, hivyo kuondoa uchunguzi mwingine na mashine ya hali inayojirudia.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` zinazoshirikiwa na backend hizo mbili, pamoja na uwekaji wa vifunguo vya `AsKtlsFd` katika `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Kupeleka kuketi za driver kila ipo kulingana na kipengele cha sasa kwenda `io_uring` au `epoll`.
- Topolojia, saa, injini ya ishara, ukaguzi wa folio kwa wingi, utengenezaji wa michakato, kumbukumbu inayoshirikiwa, ufuatiliaji wa faili na TLS ya kernel vinautekelezwa na hio_linux_sys; mizizi ya crate inarejesha tu `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` na kiolesura cha kTLS.
- Utendaji wa kukamilisha wa `io_uring` (ABI ya kernel, mzunguko, kufuta, uthubutu, soketi, mzunguko wa bufamu na kanuni za faili) upo kwenye [hio_uring](https://docs.rs/hio_uring).
- Utendaji wa ukojwa tayari wa `epoll` upo kwenye [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: mfano wa utawazishaji kati ya nyuklia, vitendo tupu vya asinkroni na uokeshaji wa buffer baada ya muda kupita.

## Matumizi na kiti cha kurudi

Mfano kamili unaoweza kutumwa hapa chini unalingana na `examples/wake_cancel.rs`:

```rust
//! Uthubutu wa mchanganyiko mmoja kwa mzunguko mmoja wa matukio ya Linux, kutumwa tupu na kurudi bufamu kwa muda.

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

  /// Mzunguko wa io_uring.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Tuma onyeshelezo.
  pub fn run() -> io::Result<()> {
    // Kutumwa tupu na nafasi ya muda vinatoka kwa kipengele cha kukamilisha pekee.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Mstari wa mfumo wa kawaida hana mzunguko, kwa hiyo anaweza tu kuongeza idadi ya matukio.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Kutumwa tupu kwa asili kinaendeshwa kupitia mzunguko mmoja.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Muda unakiasha bufamu iweze kubaki, ikishia wakati wake inarudi kama ilivyokuwa.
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

### Uchaguzi wa Kipengele

- `LinuxBackend::Auto` kwa chaguo-maswali inakusanya kiotomatiki: tokeo la mazingira `HIO_LINUX_BACKEND` linakuja kwanza, kisha kusoma `/proc/sys/kernel/io_uring_disabled`, na mwisho kutumia `io_uring_setup` halisi mara moja kuthibitisha; mzunguko ulioundwa kwanza unatumiwa moja kwa moja, hakuna mzunguko mwingine wa utambuzi.
- `HIO_LINUX_BACKEND` inakubali `auto`, `uring`, `io_uring`, `epoll` na `poll`, thamani nyingine inarudi `InvalidInput`.
- `LinuxDriver::with_backend` inaweza kutia kipaumbele kipengele; kupanga kipengele isiyokusanywa inarudi `Unsupported`.
- `LinuxDriver::backend` inarudi `IoUring` au `Epoll` inayotumwa halisi.
- `LinuxPlatform::new_driver` ni sawa na `LinuxDriver::new`, inatumia hali ya otomatiki.

### Dira ya msingi na utawazishaji kati ya nyuklia

- `LinuxPlatform` inatelemka `Platform`, ikitengeneza kwa `new_driver` `Rc<LinuxDriver>` iliyoimba kwa nyuklia ya sasa na `LinuxWake` inayoweza kupitishwa kati ya nyuklia.
- `LinuxDriver` inatekeleza `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), na inatoa `cfg`, `live_slot_cnt`, `as_uring` na `as_epoll`. Njia za kukamilisha na za kuangalia mzunguko (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) zinahusiana na mzunguko mahususi; baada ya kupata `UringDriver` kwa `as_uring()`, zinaitwa kutoka humo.
- `LinuxWake` inakamilisha `RemoteWake`, `wake` kwa matumizi ya mistari ya kawaida, `wake_from_core` pale mstari wa kuwahi una driver na mamoja mawili ni `io_uring` inapita kwanza mzunguko wa ujumbe kupinda moja kwa moja, badala ya kurudisha `eventfd`.

### Utambuzi wa topolojia na saa

- `LinuxTopo` inatelemka `Topology`; inasoma CPU za mfumo, nodi za NUMA, vikundi vya hyperthreading na mipaka ya cpuset/cgroup, na kutoa kuimba kiini kwa ushirikiano.
- `LinuxClock` inatelemka `Clock`; `mono_now_ns` inarudisha alama ya muda ya nanosekundi isiyo na mwingiliano.
- `platform::IS_NATIVE` inaonyesha ikiwa ujenzi wa sasa unalenga mstari wa Linux.

### Soketi za jumla na jedwali la faili lisilo badilika

Inahitaji sifa ya `net` iwe wezeshe.

- `UnboundSock` inaushika maenelezo ya soketi ya chini isiyobadilishwa kwenye mzunguko maalum wa matukio (inakamilisha `AsRawFd` na `AsFd`, `domain` / `sock_type` kutangaza mawasiliano na aina), inaweza kuhamishwa kwa kiini la lengo kupitia `sock_adopt`.
- `LinuxSock` inajengwa kwa mabadiliko ya `io_uring` au `epoll`, inatoa `raw_fd`, `domain`, `sock_type` na `detach_fd`; mabadiliko ya `io_uring` pia yana shamba la nafasi isizobadilika ya faili `fixed_idx`, ikifunga nafasi na kufunga maenelezo kwenye kuharibiwa.
- `LinuxBufPool`, `LinuxManagedBuf` na `LinuxManagedBufRaw` hutoa mbuffa za kupokea zinazotendewa kwa uwanja wa kurukiana kulingana na ukurasa, na hutoa uchunguzi wa `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` na `mapped_byte_cnt`; pia zinaweza `alloc` moja kwa moja ili kukodisha sehemu moja (hikurudisha `IoResult`). Wakati `tcp` pia imefunguliwa, toleo la `io_uring` lina `pbuf_active`, `pbuf_inc` na `enobuf_cnt`; uchunguzi huu watatu hukurudisha `None` kwenye hifadhi ya `epoll` (nyuma ya ajeza haina provided buffer ring), huku hifadhi ya kukamilisha daima ikikurudisha thamani mahususi. Toleo la `epoll` hukodisha kulingana na hitaji baada ya vidokezo vya byte kutoka kernel.
- Vipengele vyote viwili vya `LinuxDriver` vinakamilisha `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, kufanya `sock_drop` kwa chaguo-maswali); kulinganisha nafasi zisizobadilika za faili (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) chini ya `epoll` inarudi sifuri.

### Usafirishaji wa TCP na usimbishaji wa kernel

- Baada ya kuziwa sifa ya `tcp`, `LinuxDriver` inatelemka `TcpDriver`, ikiwa na `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (ikiwa na TFO ya kujenga), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` na `tcp_shutdown`.
- Wakati `tcp` na `ktls` zimefunguliwa kwa pamoja, zinazotolewa ni `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, vigezo vya `TLS_CIPHER_*` na mfululizo wa miundo ya `TlsCryptoInfo`. Utekelezaji wa `AsKtlsFd` wa `LinuxSock` hutumia `ktls_supported` kuripoti matokeo yaliyohifadhiwa ya `probe_kernel_tls`; `install_ktls` hujaza funguo za kutuma na kupokea baada ya `install_ktls_stream` kukataa vinywani visivyo vya mtiririko.

### Usambazaji wa UDP na uunganishaji wa sehemu

Inahitaji sifa ya `udp` iwe wezeshe.

- `LinuxDriver` inatekeleza `UdpDriver`, ikiwa na usanidi uliosawazishwa (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), upokeaji na utumaji wa pakiti moja na kwa wingi kwa njia isiyo ya moja kwa moja (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), pamoja na njia za haraka zisizozuia (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Kiwango cha juu cha mfululizo mmoja huamuliwa na uwezo wa mfululizo; kiwango cha juu cha mzigo wa pakiti moja ya GSO hupunguzwa kulingana na familia ya itifaki hadi byte 65507 za IPv4 / byte 65487 za IPv6 asilia (ikiwa kupima `gso_max_seg` kushindwa au kushushwa kiwango, hukurudisha 1). Ikiwa kernel haiungi mkono `UDP_SEGMENT` au inaripoti hitilafu kwa kuvuka kikomo, data hugawanywa kiotomatiki au njia ya `sendmmsg` hutumiwa kutuma.

### Soketi za eneo la Unix

Inahitaji sifa ya `uds` iwe wezeshe.

- `LinuxDriver` inatelemka `UdsDriver`, ikiwa na `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` na `uds_shutdown`, ikikita soketi za njia na abstract namespace.

### Vitendo vya faili na kutuma bila nukuu

- Ikiwa sifa ya `fs` imewashwa inatoa `LinuxFile` (`raw_fd` na `AsRawFd`), `LinuxDriver` inakamilisha `FsDriver`, `Cap::direct_io` ikuwa kweli, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (chini ya `io_uring` `SyncMode::Data` na `SyncMode::Barrier` vinakabiliwa na `IORING_FSYNC_DATASYNC`, chini ya `epoll` vinakabiliwa na `fdatasync`, `SyncMode::Full` inakabiliwa na `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, kufanya `file_drop` kwa chaguo-maswali, na `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Ikiwa `fs` na `tcp` vinawashwa pamoja, `LinuxDriver` inakamilisha `SendFileDriver::send_file_raw`: `io_uring` inakabiliwa na pwani ya mzunguko wa ndani na `splice` kwa kutuma sehemu za faili kwa soketi ya mto, `epoll` inakabiliwa na `sendfile(2)` kukamilisha kutuma kwa kutumia miguu sifuri.
- `io_uring` inakubali bufamu zisizobadilika: `register_buf_li` huandikishia `IORING_REGISTER_BUFFERS` kwa orodha ya `IoSliceRaw`, `file_read_fixed_at` na `file_write_fixed_at` vinakabiliwa na `READ_FIXED` / `WRITE_FIXED` kwa shamba la nafasi, kikato gharama ya kuandaa kuruka kila mguu; `unregister_buf_li` inafuta, na driver ikiharibiwa pia inafuta kabla ya kufunga mzunguko.
- `register_buf_li` ni mifumo ya `unsafe`: wakati wa kuandikishia, nafasi na urefu wa bufamu lazima ziweze kubaki; zisifungwe au kugawanywa tena. Kipengele cha `epoll` hakina nafasi za bufamu zisizobadilika, kuandikishia inarudi `Unsupported`, kufuta ni kitendo tupu.

### Ujenzi wa cross-build ambao sio Linux

Chini ya lengo lisilo Linux, driver, mtandao na aina za faili hazitoi, crate kuu ni tupu, kuhakikisha eneo la kazi la juu linaweza kumaliza kushirikisha na uchunguzi wa platform nyingi kwenye macOS, Windows na mazingira mengine.

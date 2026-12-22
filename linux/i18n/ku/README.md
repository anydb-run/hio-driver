# hio_linux

بەشەکی پشتى Linux بۆ ڕوونکردنەوەی hio، کە ڕوودانى ڕووداوەکانى تەواوکارى `io_uring` و ڕوودانى ڕووداوەکانى ئامادەکارى `epoll` پێشکەش دەکات، و بۆ لوپاوى جێبەجێکردنى تک-نوک دۆزینەوەى تۆپۆلۆجى، ڕاوەستاندنى نێوان هێلکەکان، شوێنە فیکسکراوەی فایل، TCP، TLSى کەرنێل، پلاتى UDP و کۆکردنەوەى پارچەکان، سیستەمى ئاسۆسى یەکگرتووى Unix و پرۆسەیی نەئاسۆسى فایل دەدات.

هەر بڵاوکراوێک بەپێی ژوورى ڕوونکردنەوە بەشەکی پشتى بە شێوەی خۆکار هەڵدەگرێت: کەرنێلى نوێ `io_uring`، کەرنێلى کۆن یان کۆنتینەرى سنووردار گەڕانەوە بۆ `epoll`. هەردوو لوپا هەمان قەندەرى ڕووقارى کۆمەڵەیی پێشکەش دەکەن، `LinuxDriver` و هەموو کەرەسەکان هەڵبژاردنى کاتى کۆمپایلن، قەندەرى پرۆتۆکۆل پێویستى هەستکردن بە جۆرى ڕاستەقینە نییە.

داواکارییە ناوی کەرنێلنى تەواوکارى تا گەڕانەوە هەمیشە بۆر و دۆخى ناسنامە دەگرێت، هێلکەى سیستەمى ئاسایی سەربوختى هیچ لوپایەک نییە. `hio_linux` لوپاى نموونەیی، شوێنە چالاکەکان و گردى بۆرەکان سەربوخت دەکاتە تاک نوکى کار، تەنیا کەرەسى ڕاوەستاندنى هاوبەشى `LinuxWake` نێوان هێلکەکان دەبەخشێت؛ ڕاوەستاندن سەرەتا ڕێڕەوى نیشانەى خەوى ئاتۆمى هاوبەشى دەگرێت، نوکى کارى هەمان پرۆسەس دەتوانێت ڕاستەوخۆ بە لوپاى پەیام ڕووداوى تەواوکارى بگەیێنێت.

## Taybetmendiyên Sereke

- گونجاندنى خۆکارى دوو بەشەکی پشتى: `LinuxBackend` جیاوازى جۆرى خۆکار، زۆرکردنى `io_uring` و زۆرکردنى `epoll`؛ جۆرى خۆکار ئەنجامى دۆزینەوەیەکە لە کاشى سێ-دۆخى ئاستى پرۆسى (نەناسراو، بەکارهێنان، نابەکار) دەپارێزێت. کاتى نەناسراو سەرەتا `io_uring_disabled` پشکێنێت و دواتر لوپاى ڕاستەقینە دروست بکات، سەرکەوتوو بەکارهێنان تۆمار دەکات، نەهێشتنى توانا نابەکار تۆمار دەکات؛ کاتى بەکارهێنان ڕاستەوخۆ لوپا دروست دەکات، ئەگەر لە کاتى کارکردندا خۆپەرەزین بکاتەوە دەبێتە نابەکار؛ کاتى نابەکار ڕاستەوخۆ `epoll` دەگرێت. قەرەبووى لێوانى سەرچاوە تەنیا گەڕانەوەیە، کاش نەگۆڕێت.
- شکست گەڕانەوەیە: ئەگەر `io_uring_setup` `ENOSYS`، `EPERM`، `EACCES` یان `EINVAL` گەڕێنێت، هەتاهەتا نابەکار تۆمار دەکرێت و گەڕانەوە بۆ `epoll`؛ سیستەمى `io_uring_disabled=2` پشکینین ناکات. هەڵەکانى ترى جگە لە قەرەبووى لێوانى بەدوایەوە دەنێردرێن و لە کاشدا پارێزراو نەبن.
- کەرەسەکان نێوان دوو بەشەکی پشتى خێرا هەڵە ڕاپۆرت دەکەن: ئەگەر سیستەمى ئاسۆسى یان فایل لە لوپاى `epoll` بۆ دراڤەرى `io_uring` بدەیت `InvalidInput` وەردەگریت، ناسنامەى نەسەربوختى ئەو لوپایە ناگەڕێتەوە.
- Rêza navîn a bêgirêdan: xalanên rêza pêşkêşkirinê, xalanên rêza qedandinê û sernavê zivirra hevpar li gorî ABI-ya navîn bi awayekî byte-bi-byte tê xêzkirin, û bi nasyarên pîvan û cîhguherîna dema komîlê tên ekrankirin, bêyî bikaranîna libkirina aliyê sêyem.
- Peymanên pêşketî yên taybetmendiyan: destpêkirina zivir li gorî pîvana piştgiriya versiyonê navîn bi ala `EINVAL` paşve dikişe, teşxîsa kodên kar û qeydkirina dîskrîptorên zivir hemî hewl didin ku werin vekirin û dema nebûnê vedigerin rêya giştî.
- Xîmkirina tevlihev a navbera qövman: `LinuxWake` ala hişyarbûnê, `eventfd` û dîskrîptorê zivirra armancgirtî digire; dema qövma armancgirtî xewîn nine, banga sîstemê nayê kirin, xîmkirina navbera qövmên karkirinê pêşî bi rêya radestkirina destûrabûna sifir a `IORING_OP_MSG_RING` tê kirin, zivirên adî vedigerin `eventfd`.
- Betalkirin û wergirtina sêwî ya asincron: dema rewşa rêwît ya `OpFuture` tê terkkirin, xwediyê barêjerê bo konteksta qutiyê tê veguheztin û betalkirina asincron tê dirêjkirin, piştî vegera paşxîn a navîn, barêjer, qutiyên havîna barêjerê yên dewletkirî an dîskrîptorên nûwergirtî tê berdan.
- Radestkirin-çavê yekser: Polîngkirina vekirinê û radestkirina demî bi heman `submit_and_wait(1, ...)` ve navbera kernelê de diçe; xala çavê ji bo radestkirinê careke din serkeftîna sîstêmê nade.
- Bufirên demkî yên dubare: Vekirina rêyê kurt û scatter-gatherê biçûk li nav driverê bi hev re tevlî `ScratchPool` dibin; bufira rêyê û tabloya `iovec` li gorî xalên dubare tên bikaranîn, dema valahiyê bi sînorê mayînê ve bi rêkûpêk tên berdan.
- Jihevqirtîna yekser a cihê: Bûyerê temamkirinê bi yek `get_checked_mut` ve hem temenê kontrol dike û hem cihê distîne; bûyerê temamkirinê ku berdaye an derbasî temenê bûye rast tê defokirin, tablo careke din nayê lêgerîn.
- Vexwarina heman-dem: `LinuxFile` û `LinuxSock` li ser yek `Rc<OwnedFd>` tevlî hev dikin; operasyonên li rêyê her yek klonê hildigire. `Drop` bi `file_drop` / `sock_drop` yên ji hêlê ve li ser xeta bixwestinê bi ewlehiya bêvekirinê tên berdan, karê di nav rêzê de danîn nake.
- Berdana valahiyê bi şertê: `has_dirty_reclaim` tenê dema ku slab de pelgeyên berdanbar derdikevin, hooka berdanê qeydkirî ye, an bufira demî derbasî sînorê mayînê bibe, rast dibe; girtoya valakirinê ji ber vê yekê dikare bêdawî gihewê bêyî valakirinê.
- پارچەى تایبەتمەندیى ڕاستەوخۆ: `uring`، `poll` و `net`، `tcp`، `udp`، `uds`، `fs`، `ktls`، `signal`، `shm`، `proc`، `tty`، `watch` هەر یەک بە شێوەی سەربوخت کۆمپاڵ دەکرێن؛ ئامانجى نە-Linux وەک کراتى بەتاڵ کۆمپاڵ دەکرێت، دڵنیابوون لە کارگەى سەرەوەی بۆ پشکینینى بەر-بە-پلاتفۆرم.
- şopandina hardwar û derfê: şopandina topolojiya hevbeş di heman geşta de qîmeta `cpu_capacity` ya her CPU-yê destûrdar xwendin, nûqeş rasterast dabeşa Perf/Eff ya dawî dide (lîsteya `/sys/devices/cpu_atom/cpus` û qîmeta herî zêde û herî kêm a `cpu_capacity`, heya tu agahî tune wek Perf tê hesibandin); modûla `tune` zencîra pîran a `cpu.max` (an jî v1 `cpu.cfs_quota_us` li binê veqetandina `cpu,cpuacct`) ya cgroup v2 ya vê pêvajoyê bişopîne da ku sînorê CPU-ê diyar bike, ji pênaseya platforma ACPI an jî rewşa pîlê moda hêza kêm diyar dike; `ProfileEnv` ji aliyê çêkerê mezinbûna `hio` ve tê avakirin, tenê qûma bingehîn û pêşbexşkan dixe xwe, sînor, hêza kêm û nûqeşa topolojiyê di dema veguherandina `HardwareProfile` de têne hesibandin. `probe_eff_cpu_li` di heman şopandinê de lîsteya çekên hêzê dide, `confine_eff_cpu` karûbarên astengbûyî sînor dike li ser vê komê, `bind_local_numa` ji bo nodya NUMA ya yekemînê çek destûrdar `MPOL_PREFERRED` diyar dike, bikeya ku topolojiyê digire bi `bind_local_numa_node` rasterast nody diyar dike; dema ku kernek piştgirî nade, destûr têr nabe an jî nody derketina sînorê de `false` vedigerîne bêyî serkeftinê.
- پرۆسەیی هاوبەشى Linux: تۆپۆلۆجى، کاتژمێر، ئامرازى سیگنال، وەسڵانى پلاتى دایرەکتۆرى، دروستکردنى پرۆسەس، بیرگەى هاوبەش، چاودێرى فایل و TLSى کەرنێل لە [hio_linux_sys](https://docs.rs/hio_linux_sys) دا جێبەجێ کراون، ئەم کرایە تەنیا پەیوەستکردنى ڕێککەوتن و ڕەوتکردنەوەیە.

## Girtina Taybetmendiyan

- texsûsên bingehîn (`uring`, `poll`): paşînên du tê hilbijartin
- `uring` (bi rêz `hio_uring` jî digire): qonaxeya dawî ya `io_uring` û sabîtên opkodên raweyî yên `hio_uring`
- `poll` (bi rêz `hio_epoll` jî digire): qonaxeya amadebûyî ya `epoll`
- `net` (bi rêz `hio_posix/net`, du paşîn `net` jî digire): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` ên paşînên du hevbeşin; tabloya xalekî ya berhemên sabît ên `io_uring`
- `tcp` (bi rêz `net`, `hio_posix/tcp`, du paşîn `tcp` jî digire): `TcpDriver`; wergirê pîvayî ya `io_uring` bi destê (bi `ENOBUFS` nûvekirin) û `SEND_ZC`, paşê `epoll` amadebûyî şandin û wergirin
- `ktls` (bi rêz `hio_linux_sys/ktls` jî digire): damezrandina kilîdanên `SOL_TLS` / `TCP_ULP`; dema `tcp` jî digire, `LinuxSock` `AsKtlsFd` temam dike, piştî ku vê texsûsê digire `ktls_supported` encama şopandinê ragihand, `install_ktls` bi rêya `install_ktls_stream` kilîdanên şandin û wergirînê dibe
- `udp` (bi rêz `net`, `hio_posix/udp`, du paşîn `udp` jî digire): `UdpDriver`, şandin û wergirê komî, `set_ttl` / `dont_frag_ok` û rêça lezgîna derbasbûyî ya bê dest; `io_uring` wekî din dabeş û komkirina GSO/GRO heye
- `uds` (bi rêz `net`, `hio_posix/uds`, du paşîn `uds` jî digire): temamkirina `UdsDriver`, rêça `AF_UNIX` û dîskên abstrakt ên demî ji bo avakirin, şandin û wergirî
- `fs` (bi rêz `hio_posix/fs`, `hio_linux_sys/fs`, du paşîn `fs` jî digire): `LinuxFile`, `FsDriver` xwendin û nivîsina xalekî, `O_DIRECT`, `fsync`/`fdatasync`, pêşvekirin û rêveberiya pargîlan
- `signal` (bi rêz `hio_posix/signal`, `hio_linux_sys/signal`, du paşîn `signal` jî digire): `SignalDriver`, `LinuxSignal`; paşînên du hevpar `sigaction` destnîşanker û xalekî ji bo destpêkbûnê
- `shm` (bi rêz `hio_linux_sys/shm`, du paşîn `shm` jî digire): `ShmDriver` û `LinuxShm`
- `proc` (bi rêz `hio_linux_sys/proc`, du paşîn `proc` jî digire): `ProcSpawnDriver`, `proc_spawn` û `proc_kill`
- `tty` (bi rêz `hio_posix/tty`, du paşîn `tty` jî digire): `TtyDriver` û `PosixRawGuard`
- `watch` (bi rêz `hio_linux_sys/watch`, du paşîn `watch` jî digire): `WatchDriver`, şopandina pargîlan, çavdêriya dawîbûna pêvajoyê, çavdêriya destnîşankirinê ya raweyî û `LinuxMountWatch` / `LinuxMountWatchHandle`

کەمترین پێویست `uring` یان `poll` هەیە، ئەگینا ئامانجى Linux کۆمپاڵ تەنیا دەکات. کاتى هەردووی `fs` و `tcp` خستن بەکار، `LinuxDriver` هەروەها `SendFileDriver` جێبەجێ دەکات: `io_uring` ڕێڕەوى گردى ڕەچەڵ `splice` دەگرێت، `epoll` ڕێڕەوى `sendfile` بۆ ناردنى هەمان بێ-کۆپى.

## Rêxistinbûna Pelê

ئەم کرایە تەنیا هەڵبژاردنى بەشەکی پشتى و قەندەرى کەرەسەى گواستنەوەی دەپارێزێت، جێبەجێکردنى هەردوو لوپاى ڕووداوەکان لە کراتى بەشەکی پشتى هەر یەکدایە.

- `src/lib.rs`: Rêxistinbûna modulan, girtina taybetmendiyan û derxistina giştî ya root-a crate.
- `src/tune.rs`: جۆرى نوکی P/E و لیستى نوکە کاراییەکان، بۆنى CPU ی cgroup، دۆخى توانای کەم و دۆزینەوەى پەیوەستکردنى NUMA ی ناوخۆیی.
- `src/select/mod.rs`: hilbijartina `LinuxBackend`, şopandina yekcar, temamkirina `LinuxDriver` / `LinuxWake` / `LinuxPlatform` û paktên vegerandina hejmarên destnîşankirinê; makroyên daxuzandî wek `forward!`, `forward_pair!`, `forward_async_triple!` li gorî guherbaran temamkirina vegerandinê çêdikin.
- `src/select/cache.rs`: nûqeşa sê-rewşê ya erkarîbûna `io_uring` li asteya pêvajoyê (natehîn, erkar, ne erkar), her çekê karê heman encama şopandinê parve dike.
- `src/select/fut.rs`: future rasterast li paşînê dike, qata wê ya hevpar naxwe, carek din a zêde ya guhertin û makîna rewşê ya dubare kêm dike.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` ên paşînên du hevbeş, û `AsKtlsFd` ya `LinuxSock` ji bo damezrandina kilîdanê.
- `src/select/tcp.rs`، `udp.rs`، `uds.rs`، `fs.rs`، `ext.rs`، `mount.rs`: ڕێککەوتنەکانى کارسازان بەپێی بەشەکی پشتى ئێستا بۆ `io_uring` یان `epoll` ڕەوت دەکرێن.
- Topolojî, saet, motorê sînyalan, skanekirina peldankên bi komî, derxistina pêvajoyan, bîra hevpar, çavdêriya pelan û TLS-ya navokê ji aliyê hio_linux_sys ve tên pêkanîn; kokê crate tenê `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` û navgîniya kTLS ji nû ve derdixe.
- جێبەجێکردنى تەواوکارى `io_uring` (ڕووبەرى کەرنێل، لوپا، هەڵوەشاندنەوە، ڕاوەستاندن، سیستەمى ئاسۆسى، لوپاى بۆر و پرۆسەیی فایل) لە [hio_uring](https://docs.rs/hio_uring) دایە.
- جێبەجێکردنى ئامادەکارى `epoll` لە [hio_epoll](https://docs.rs/hio_epoll) دایە.
- `examples/wake_cancel.rs`: Nîşandayîna xîmkirina navbera zivir, çalakiyên asincron ên vala û vegerê barêjera derbasbûna demê.

## Bikaranîn û Destûr

Nimûneya bêkêmasî û pêkan ya jêr li gel `examples/wake_cancel.rs` ye:

```rust
//! ڕاوەستاندنى تێکەڵاو، کارکردنى بەتاڵى نەئاسۆسى و گەڕاندنەوەى بۆرى کاتى-ڕابردوو لەسەر لوپاى ڕووداوەکانى Linux ی تاک.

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

  /// Dauriya io_uring.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// ڕوونکردنەوەى کارکردن.
  pub fn run() -> io::Result<()> {
    // کارکردنى بەتاڵى ڕەسەن و شوێنى کاتى-ڕابردوو تەنیا لە بەشەکی پشتى تەواوکارى دایە.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // هێلکەى سیستەمى ئاسایی لوپا نییە، بۆیە تەنیا ژمارەى ڕووداوەکان زیاد دەکات.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // کارکردنى بەتاڵى نەئاسۆسى بە هەمان لوپا تەواو دەکرێت.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // کاتى-ڕابردوو بۆرى ڕاکێش دەبەخشێت، لە گەیشتن بە کات وەک خۆی گەڕاندنەوە دەکات.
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

### هەڵبژاردنى بەشەکی پشتى

- `LinuxBackend::Auto` بە بنەڕەت خۆکار دۆزینەوە: متغیرى ژوورى `HIO_LINUX_BACKEND` سەرەتا، دواتر خوێندنەوەى `/proc/sys/kernel/io_uring_disabled`، کۆتایى پشتڕاستکردنەوەى `io_uring_setup` ی ڕاستەقینە؛ لوپاى سەرکەوتوو ڕاستەوخۆ بەکار دەهێنرێت، لوپاى دۆزینەوەى زیادە دروست ناکات.
- `HIO_LINUX_BACKEND` `auto`، `uring`، `io_uring`، `epoll` و `poll` وەردەگرێت، قیماى تر `InvalidInput` گەڕاندنەوە دەکات.
- `LinuxDriver::with_backend` دەتوانێت بە شێوەی ڕوون زۆربکات؛ داواکردنى بەشەکی پشتى نەکۆمپایلکراو `Unsupported` گەڕاندنەوە دەکات.
- `LinuxDriver::backend` `IoUring` یان `Epoll` ی ڕاستەقینە بەکارهێنراو گەڕاندنەوە دەکات.
- `LinuxPlatform::new_driver` هەمانى `LinuxDriver::new`، جۆرى خۆکار بەکاردەهێنێت.

### Kerên Sereke û Xîmkirina navbera Qövman

- `LinuxPlatform` pêkanîna `Platform` vedigire, bi rêya `new_driver` `Rc<LinuxDriver>` ya girêdayî zivirra niha û `LinuxWake` ya gengaz ji bo veguheztinê navbera zivirên çêdike.
- `LinuxDriver` pêkanîna `IoDriver` pêk tîne (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) û `cfg`, `live_slot_cnt`, `as_uring` û `as_epoll` peyda dike. Rêbazên cureyê temamkirinê û çavdêriya dûrînê (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) bi dûrîna taybet ve girêdayî ne; piştî ku bi `as_uring()` `UringDriver` tê standin, ew tên bangkirin.
- `LinuxWake` `RemoteWake` جێبەجێ دەکات، `wake` بۆ هێلکەى ئاسایی بەکاردەهێنرێت، `wake_from_core` ئەگەر هێلکەى داواکەر دراڤەر هەبێت و هەردوو لایەن `io_uring` بێت، سەرەتا ڕێڕەوى گەیاندنى ڕاستەوخۆی لوپاى پەیام دەگرێت، ئەگینا گەڕانەوە بۆ `eventfd`.

### Teşxîsa Topolîjî û Saet

- `LinuxTopo` pêkanîna `Topology` vedigire, CPU-ya sîstemê, nodên NUMA, komên super-thread û sînorkirina cpuset/cgroup dixwîne û girêdana xwezayî ya qövmê pêşkêş dike.
- `LinuxClock` pêkanîna `Clock` vedigire, `mono_now_ns` nîşaneya demê ya nanosantiyê ya monoton vedigere.
- `platform::IS_NATIVE` nîşan dide ka komîla niha li ser platforma Linuxê ye an na.

### Qutikên Giştî û Tabloya Pelê Dewletkirî

Pêdivî ye taybetmendiya `net` vekirî bibe.

- `UnboundSock` ناسنامەى سیستەمى ئاسۆسى خۆڵى هێشتا سەربوخت نەکراو لە لوپاى ڕووداوەکانى دیاریکراو پیوچاندووە (جێبەجێکردنى `AsRawFd` و `AsFd`، `domain` / `sock_type` جۆر و شێوازى پرۆتۆکۆل دەنگێنێن)، دەتوانێت بە `sock_adopt` بۆ نوکى ئامانج بگوازردرێتەوە.
- `LinuxSock` لە جۆرى `io_uring` یان `epoll` پێکهاتووە، `raw_fd`، `domain`، `sock_type` و `detach_fd` دەدات؛ جۆرى `io_uring` هەروەها ناسنامەى شوێنى فیکسکراوى فایل `fixed_idx` هەیە، لەگەڵ تێکشوونى مۆلکییەت شوێن ڕەت دەکرێتەوە و ناسنامە دابخترێت.
- `LinuxBufPool`, `LinuxManagedBuf` û `LinuxManagedBufRaw` bîra wergirtinê ya li gorî arenayên rûpelan bi rê ve dibin; `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` û `mapped_byte_cnt` çavdêrî dikin û dikarin rasterast bi `alloc` parçeyekê bi kirê bigirin (encam `IoResult` vedigerîne). Dema `tcp` jî tê vekirin, guhertoya `io_uring` herwiha `pbuf_active`, `pbuf_inc` û `enobuf_cnt` peyda dike; her sê çavdêrî li ser pîlê `epoll` `None` vedigerînin (backenda amade-bûyî ringa bîra peşkêşkirî nîne), lê pîla cureyê temamkirinê her tim nirxên taybet vedigerîne. Guhertoya `epoll` li gorî nîşanên byteyan ên navokê li gorî pêdiviyê bi kirê digire.
- هەردوو بەشەکی پشتى `LinuxDriver` `NetDriver` جێبەجێ دەکەن (`sock_open`، `sock_adopt`، `sock_from_std_tcp`، `sock_from_std_udp`، `buf_pool_new`، `sock_close`، بنەڕەتى `sock_drop`)؛ چاودێرى خشتەى فایلە فیکسکراوە (`fixed_fd_cap`، `fixed_fd_live_cnt`، `fixed_fd_active`) لە ژێر `epoll` سifr گەڕاندنەوە دەکات.

### Guheztina TCP û Vegozhdana Navîn

- Piştî vekirina taybetmendiya `tcp`, `LinuxDriver` pêkanîna `TcpDriver` vedigire, û bi awayekî zêde `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (bi piştgiriya girêdana TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` û `tcp_shutdown` tê de tê kirin.
- Dema `tcp` û `ktls` bi hev re tên vekirin, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, sabîtên `TLS_CIPHER_*` û rêzeya strukturên `TlsCryptoInfo` tên derxistin. `AsKtlsFd`-a `LinuxSock` bi `ktls_supported` encama pêşbîrîkirî ya `probe_kernel_tls` ragihîne; `install_ktls` piştî ku bi `install_ktls_stream` destûrê nade destikên ne-herikbar, mifteyên şandin û wergirtinê têxwe nav wan.

### Birêvebirina Komî û Komkirina Beşî ya UDP

Pêdivî ye taybetmendiya `udp` vekirî bibe.

- `LinuxDriver` pêkanîna `UdpDriver` pêk tîne, ku mîhengkirina hevdem (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), wergirtin û şandina asînkron a pakêtên takekesî û komî (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) û rêyên bilez ên ne-blockkirî (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) dihewîne.
- Sînorê her komê bi kapasîteya komê tê diyarkirin; sînorê barê pakêta takekesî ya GSO li gorî malbata protokolan digihîje 65507 bytean ji bo IPv4 an 65487 bytean ji bo IPv6-ya xwezayî (dema ceribandina `gso_max_seg` têk diçe an tê daxistin, 1 vedigerîne). Dema navok `UDP_SEGMENT` piştgirî nake an ji ber derbaskirina sînorê xeletî çêdibe, pakêt bi xweber tên parçekirin an ji bo şandinê rêya `sendmmsg` tê bikaranîn.

### Qutikên Doméya Unix

Pêdivî ye taybetmendiya `uds` vekirî bibe.

- `LinuxDriver` pêkanîna `UdsDriver` vedigire, û bi awayekî zêde `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` û `uds_shutdown` pêşkêş dike, bi piştgiriya qutikên rê û navborî.

### Çalakiyên Pelê û Danîna Copy-ya Sifir

- دوای خستن بەکارى تایبەتمەندیى `fs`، `LinuxFile` بەرگەی دەکرێت (`raw_fd` و `AsRawFd`)، `LinuxDriver` `FsDriver` جێبەجێ دەکات، `Cap::direct_io` ڕاستە، `file_open`، `file_read_at`، `file_write_at`، `file_sync` (لە ژێر `io_uring` `SyncMode::Data` و `SyncMode::Barrier` ڕێڕەوى `IORING_FSYNC_DATASYNC` دەگرن، لە ژێر `epoll` هاوتا `fdatasync`، `SyncMode::Full` ڕێڕەوى `fsync` دەگرێت)، `file_set_len`، `file_alloc`، `file_advise`، `file_stat`، `file_close`، بنەڕەتى `file_drop`، و `fs_stat`، `fs_mkdir`، `fs_mkdir_all`، `fs_unlink`، `fs_rmdir`، `fs_rename`، `fs_sync_dir`، `fs_read_dir`.
- کاتى هەردووی `fs` و `tcp` خستن بەکار، `LinuxDriver` `SendFileDriver::send_file_raw` جێبەجێ دەکات: `io_uring` ڕەچەڵە جۆرى ناو-نوک کاش دەکات و بە `splice` بە شێوەی نەئاسۆسى بێناوچەى فایل بۆ سیستەمى ئاسۆسى جەریان گواشتەوە دەکات، `epoll` `sendfile(2)` بۆ ناردنى هەمان بێ-کۆپى بەکاردەهێنێت.
- `io_uring` بۆرى فیکسکراو پشتگیرى دەکات: `register_buf_li` لیستى `IoSliceRaw` بۆ تۆمارکردنى `IORING_REGISTER_BUFFERS`، `file_read_fixed_at` و `file_write_fixed_at` بەپێی ناسنامەى شوێن ڕێڕەوى `READ_FIXED` / `WRITE_FIXED` دەگرن، تێچووى قوفڵى بەرگى هەر بارى ڕەت دەکرێتەوە؛ `unregister_buf_li` ڕەتکردنەوە، لە تێکشوونى دراڤەر پێش داخستنى لوپا خۆکار ڕەت دەکرێتەوە.
- `register_buf_li` ڕێگایە `unsafe`ە: لە ماوەى تۆمارکردندا ناونیشان و درێجى بۆر دەبێت سەلامەت بمێننەوە، نەتوانرێت ئازاد بکرێن یان دوبارە دابەش بکرێن. بەشەکی پشتى `epoll` خشتەى بۆرى فیکسکراو نییە، تۆمارکردن `Unsupported` گەڕاندنەوە دەکات، ڕەتکردنەوە کارى بەتاڵە.

### Komîla Krîs a ne-Linux

لە ئامانجى نە-Linux دا دراڤەر، ژێرژینگ و جۆرەکانى فایل بەرگەى ناکرێن، ناوى کرات بەتاڵە، دڵنیابوون لە کارگەى سەرەوەی لە macOS، Windows و بارودۆخەکانى تر بۆ کۆمپاڵ و پشکینینى بەر-بە-پلاتفۆرم.

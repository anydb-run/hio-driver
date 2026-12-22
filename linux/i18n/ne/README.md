# hio_linux

hio runtime को Linux backend, जसले `io_uring` completion-type event loop र `epoll` readiness-type event loop दुवै प्रदान गर्छ; सिङ्गल core execution loop को लागि topology probe, cross-thread wakeup, fixed file slot, TCP, kernel TLS, UDP batch र segmentation aggregation, Unix domain socket, र file async primitives प्रदान गर्छ।

एक release ले runtime environment अनुसार backend आफ्टो छान्छ: नयाँ kernel ले `io_uring` लिन्छ, पुरानो kernel वा restricted container ले `epoll` मा fallback गर्छ। दुवै loop ले समान public type share गर्छन्, `LinuxDriver` र सबै handle compilation-time backend enum हुन्, protocol layer ले actual implementation को ज्ञात हुनु पर्दैन।

Completion-type kernel request return भएसम्म buffer र description state हराइरकछ, ordinary system thread कुनै ring मा affiliated हुँदैन। `hio_linux` ले ring instance, in-flight slot र buffer pool सिङ्गल worker core मा pin गर्छ, cross-thread मा केवल wakeup handle `LinuxWake` share गर्छ; wakeup ले shared atomic awake flag बाट प्राथमिकता दिन्छ, same process को worker core ले message ring बाट completion event direct delivery गर्न सक्छ।

## मुख्य विशेषताहरू

- Dual backend auto-adaptation: `LinuxBackend` ले auto, forced `io_uring`, र forced `epoll` मा भेद गर्छ; auto mode ले probe conclusion लाई process-level tri-state cache (अज्ञात, उपलब्ध, उपलब्ध छैन) मा राख्छ। अज्ञात हुँदा पहिले `io_uring_disabled` हेरेर actual ring बनाउँछ, सफल भए उपलब्ध record, capability reject भए उपलब्ध छैन record; उपलब्ध हुँदा direct ring बनाउँछ, runtime मा disable भए उपलब्ध छैन record; उपलब्ध छैन हुँदा direct `epoll` लिन्छ। transient resource shortage मा केवल fallback, cache परिवर्तन गर्दैन।
- Fail भए fallback: `io_uring_setup` ले `ENOSYS`, `EPERM`, `EACCES`, वा `EINVAL` return गर्दा permanent उपलब्ध छैन record र `epoll` मा switch; `io_uring_disabled=2` system probe गर्दैन। transient shortage बाहेकका अन्य error लाई as-is upthrow र cache गर्दैन।
- Handle cross-backend immediate error: `epoll` loop को socket वा file लाई `io_uring` driver मा दिँदा `InvalidInput` पाइन्छ, त्यो loop मा affiliated नभएको descriptor छुन्छैन।
- Zero-wrapper kernel interface: submission queue entries, completion queue entries र shared ring header लाई kernel ABI मा byte-by-byte map गरिन्छ, compile-time size र offset assertions द्वारा validate गरिन्छ, र third-party wrapper library बाट होइन।
- Progressive feature negotiation: ring initialization kernel version support को आधारमा `EINVAL` flags फर्काएर degrade गर्छ, opcode probing र ring descriptor registration दुवै best-effort enable गर्छन् र availability नभए generic path मा fall back गर्छन्।
- Hybrid cross-core wake: `LinuxWake` awake flag, `eventfd` र target ring descriptor पकई राख्छ; target core dormant नभएको बेला system call trigger हुँदैन, cross worker core मा `IORING_OP_MSG_RING` zero-handle delivery ले priority राख्छ, र ordinary thread `eventfd` मा fall back गर्छ।
- Async cancellation र orphan reclaim: `OpFuture` in-flight state discard हुँदा buffer ownership लाई slot context मा hand off गर्छ र async cancel को queue मा राख्छ, kernel late return पछि buffer, buffer ring borrowed block र new receive descriptor release गर्छ।
- एकल-पटक सबमिट प्रतीक्षा: जगाउने पोलिङ र स्टेजेड सबमिट एउटै `submit_and_wait(1, ...)` मार्फत सँगै कर्नेलमा प्रवेश गर्छन्, प्रतीक्षा टर्नले अब सबमिटका लागि थप सिस्टम कल तिर्दैन।
- अस्थायी बफर पुनर्प्रयोग: छोटो-पथ खुलने र सानो स्क्याटर-ग्यटहर ड्राइभभित्रको `ScratchPool` साझा गर्छन्, पथ बफर र `iovec` तालिका चक्र अनुसार पुनर्प्रयोग हुन्छन्, निष्क्रिय अवस्थामा रिटेनसन-सीमा अनुसार रिक्लेम थ्रोटल गरिन्छ।
- एकल स्लट खोज: सम्पन्न इभेन्टले एउटै `get_checked_mut` ले एकासै जनरेसन प्रमाणित गरी स्लट प्राप्त गर्छ, मुक्त भइसकेका वा अवधि सकिन पुगेका कम्प्लेक्सन सिधै खारेज गरिन्छन्, दोहोरो तालिका-खोज हुँदैन।
- सिंक्रनस डिस्ट्रक्सन: `LinuxFile` र `LinuxSock` एक-कोर `Rc<OwnedFd>` साझा गर्छन्, चल्दै गरेका प्रत्येक अपरेसनले क्लोन धेरथुन्छ; `Drop` ले डिफाल्ट `file_drop` / `sock_drop` मार्फत कल गार्ने थ्रेडमा क्यान्सेल-सुरक्षित रूपमा रिहाइन्छ, कुनै कार्य क्युमा जोडिँदैन।
- सशर्त निष्क्रिय रिक्लेम: `has_dirty_reclaim` slab मा रिक्लेमयोग्य पृष्ठ देखिए, रिक्लेम हुक दर्ता गरियो, वा स्टेजेड बफर रिटेनसन-सीमा ओगटियो तब मात्र सत्य हुन्छ; त्यसैले निष्क्रिय-लुपले अमालमा ब्लक हुन सक्छ स्पिनिङ नगराइरहँदा।
- Orthogonal feature slices: `uring`, `poll` र `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` सबै independently gated compilation; non-Linux target मा empty crate compile हुन्छ, upper layer workspace ले cross-platform check पूरा गर्न सक्छ।
- हार्डवेयर र वातावरण पत्ता लगाउने: साझा टोपोलोजी पत्ता लगाउने प्रक्रियाले एउटै ट्राभर्समा प्रत्येक अनुमति प्राप्त CPU को `cpu_capacity` पढ्छ; स्न्यापस्टले प्रत्यक्ष रूपमा अन्तिम Perf/Eff वर्गीकरण दिन्छ (`/sys/devices/cpu_atom/cpus` सूची र `cpu_capacity` का चरम मानहरू; दुवैमा कुनै जानकारी नभएमा Perf मानिन्छ); `tune` मोड्युलले यस प्रक्रियाको cgroup v2 को `cpu.max` (वा v1 को `cpu,cpuacct` माउन्टअन्तर्गतको `cpu.cfs_quota_us`) पूर्वज शृङ्खलाअनुसार CPU कोटा निर्धारण गर्छ, र ACPI प्लेटफर्मका गियर स्तर वा ब्याट्री अवस्थाबाट कम-शक्ति मोड पत्ता लगाउँछ; `ProfileEnv` लाई `hio` को रन-टाइम बिल्डरले जोड्छ, जसले आधारभूत पृष्ठ आकार र पूर्वनिर्धारित मानहरू मात्र बोक्छ; कोटा, कम-शक्ति अवस्था र टोपोलोजी स्न्यापस्टलाई `HardwareProfile` व्युत्पन्न गर्दा समायोजन गरिन्छ। `probe_eff_cpu_li` ले एउटै पत्ता लगाउने प्रक्रियाभित्र ऊर्जा-दक्षता कोरहरूको सूची दिन्छ, `confine_eff_cpu` ले ब्लक गरिएका वर्करहरूलाई उक्त समुच्चयमा सीमित गर्छ, र `bind_local_numa` ले पहिलो अनुमति प्राप्त कोरको NUMA नोडमा `MPOL_PREFERRED` सेट गर्छ; टोपोलोजी पहिलेदेखि नै हातमा भएका कलरहरूले नोड प्रत्यक्ष निर्दिष्ट गर्न `bind_local_numa_node` प्रयोग गर्छन्; कर्नेलले समर्थन नगरेमा, अनुमति अपर्याप्त भएमा वा नोड सीमाबाहिर भएमा `false` फर्काइन्छ, विफलता हुँदैन।
- Shared Linux primitives: topology, clock, signal engine, batch directory scan, process spawn, shared memory, file watch, र kernel TLS ले [hio_linux_sys](https://docs.rs/hio_linux_sys) मा centralized implementation, यो crate ले contract binding र re-export मात्र गर्छ।

## Feature gating

- डिफल्ट सुविधाहरू (`uring`, `poll`): दुईवटा ब्याकएन्डमध्ये एउटा छान्न सकिन्छ
- `uring` (`hio_uring` सक्रिय पार्नेसहित): `io_uring` सम्पन्नता-आधारित लूप र `hio_uring` का रुद्धि रिङ अपरेकोड स्थिराङ्कहरू
- `poll` (`hio_epoll` सक्रिय पार्नेसहित): `epoll` रेडी-आधारित लूप
- `net` (`hio_posix/net` र दुवै ब्याकएन्डका `net` सक्रिय पार्नेसहित): दुवै ब्याकएन्डले साझा गर्ने `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`; `io_uring` का फिक्स्ड फाइल स्लट तालिका
- `tcp` (`net`, `hio_posix/tcp` र दुवै ब्याकएन्डका `tcp` सक्रिय पार्नेसहित): `TcpDriver`; `io_uring` बफर रिङमा होस्ट गरिएका इनबाउन्ड प्याकेटहरू (`ENOBUFS` पुनःपूर्तिसहित) र `SEND_ZC`; `epoll` रेडी-आधारित इनबाउन्ड/आउटबाउन्ड ड्राइभिङ
- `ktls` (`hio_linux_sys/ktls` सक्रिय पार्नेसहित): `SOL_TLS` / `TCP_ULP` कुञ्जी इन्स्टलेसन; `tcp` पनि सक्रिय गर्दा `LinuxSock` ले `AsKtlsFd` कार्यान्वयन गर्छ, यो सुविधा सक्रिय भएपछि `ktls_supported` ले पत्ता लगाएको परिणाम जनाउँछ, र `install_ktls` ले `install_ktls_stream` मार्फत इनबाउन्ड/आउटबाउन्ड कुञ्जीहरू इन्स्टल गर्छ
- `udp` (`net`, `hio_posix/udp` र दुवै ब्याकएन्डका `udp` सक्रिय पार्नेसहित): `UdpDriver`, समूहगत इनबाउन्ड/आउटबाउन्ड, `set_ttl` / `dont_frag_ok` र ननब्लकिङ बर्स्ट-फास्ट पाथ; `io_uring` मा थप GSO/GRO सेगमेन्टेसन तथा एकत्रीकरण
- `uds` (`net`, `hio_posix/uds` र दुवै ब्याकएन्डका `uds` सक्रिय पार्नेसहित): `UdsDriver` कार्यान्वयन, `AF_UNIX` पाथ र एब्स्ट्र्याक्ट सोकेटहरूको एसिङ्क्रोनस कनेक्सन स्थापना तथा इनबाउन्ड/आउटबाउन्ड
- `fs` (`hio_posix/fs`, `hio_linux_sys/fs` र दुवै ब्याकएन्डका `fs` सक्रिय पार्नेसहित): `LinuxFile`, `FsDriver` का निश्चित-स्थान रिड/राइट, `O_DIRECT`, `fsync`/`fdatasync`, प्री-एलोकेसन र डाइरेक्टरी व्यवस्थापन
- `signal` (`hio_posix/signal`, `hio_linux_sys/signal` र दुवै ब्याकएन्डका `signal` सक्रिय पार्नेसहित): `SignalDriver`, `LinuxSignal`; दुवै ब्याकएन्डले `sigaction` प्रोसेसर र वकअप डिस्क्रिप्टर स्लटहरू साझा गर्छन्
- `shm` (`hio_linux_sys/shm` र दुवै ब्याकएन्डका `shm` सक्रिय पार्नेसहित): `ShmDriver` र `LinuxShm`
- `proc` (`hio_linux_sys/proc` र दुवै ब्याकएन्डका `proc` सक्रिय पार्नेसहित): `ProcSpawnDriver`, `proc_spawn` र `proc_kill`
- `tty` (`hio_posix/tty` र दुवै ब्याकएन्डका `tty` सक्रिय पार्नेसहित): `TtyDriver` र `PosixRawGuard`
- `watch` (`hio_linux_sys/watch` र दुवै ब्याकएन्डका `watch` सक्रिय पार्नेसहित): `WatchDriver`, डाइरेक्टरी निगरानी, प्रक्रिया समाप्ति प्रतीक्षा, रुद्धि डिस्क्रिप्टर प्रतीक्षा र `LinuxMountWatch` / `LinuxMountWatchHandle`

कमति `uring` वा `poll` मध्ये एक आवश्यक, अन्यथा Linux target compile fail। `fs` र `tcp` दुवै on भए, `LinuxDriver` ले `SendFileDriver` additionally implement: `io_uring` ले pipe pool `splice` लिन्छ, `epoll` ले `sendfile` लिन्छ।

## File layout

यो crate ले backend selection र portable handle layer मात्र राख्छ, दुई event loop को implementation आफ्नै backend crate मा हुन्छ।

- `src/lib.rs`: module organization, feature gating र crate root public exports।
- `src/tune.rs`: P/E core type र energy-efficiency core list, cgroup CPU quota, low-power state र NUMA local binding probe।
- `src/select/mod.rs`: `LinuxBackend` छनोट, एकपटकको पत्ता लगाउने कार्य, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` र विभिन्न ह्यान्डल एन्युमहरूका बीच करार-आधारित फरवार्डिङ; `forward!`, `forward_pair!`, `forward_async_triple!` जस्ता डिक्लेरेटिभ म्याक्रोले भेरिएन्टअनुसार फरवार्डिङ कार्यान्वयन जनरेट गर्छन्।
- `src/select/cache.rs`: प्रक्रिया-स्तरीय `io_uring` उपलब्धताको तीन-अवस्था क्यास (अज्ञात, उपलब्ध, अनुपलब्ध); प्रत्येक वर्क कोरले एउटै पत्ता लगाउने निष्कर्ष साझा गर्छ।
- `src/select/fut.rs`: ब्याकएन्डअनुसार सीधै future पठाउँछ, थप कोरुटिन स्तर थप्दैन, जसले अर्को पोलिङ र दोहोरो स्टेट मेसिन हटाउँछ।
- `src/select/net.rs`: दुवै ब्याकएन्डले साझा गर्ने `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw`, साथै `LinuxSock` को `AsKtlsFd` बटन इन्स्टलेसन।
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: सबै driver contract लाई current backend अनुसार `io_uring` वा `epoll` मा forward गर्छ।
- टोपोलोजी, क्लक, सिग्नल इन्जिन, ब्याच डाइरेक्टरी स्क्यानिङ, प्रोसेस डेरिभेसन, शेयर्ड मेमोरी, फाइल वाच र कर्नेल TLS hio_linux_sys ले कार्यान्वयन गर्छ; crate रूटले केवल `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` र kTLS इन्टरफेसहरू पुनः-एक्सपोर्ट गर्छ।
- `io_uring` completion-type implementation (kernel ABI, ring, cancel, wakeup, socket, buffer ring र file primitives) [hio_uring](https://docs.rs/hio_uring) मा हुन्छ।
- `epoll` readiness-type implementation [hio_epoll](https://docs.rs/hio_epoll) मा हुन्छ।
- `examples/wake_cancel.rs`: cross-thread wake, async no-op र timeout buffer return demonstration।

## Usage र Interface

तलको complete runnable example `examples/wake_cancel.rs` संग match गर्छ:

```rust
//! Single Linux event loop मा mixed wakeup, async no-op र timeout buffer return।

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

  /// io_uring लूप।
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Demo execution।
  pub fn run() -> io::Result<()> {
    // Raw no-op र timeout slot केवल completion-type backend मा हुन्छ।
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Ordinary system thread ring hold गर्दैन, त्यसैले event count मात्र बढाउन सक्छ।
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Async no-op same loop बाट complete हुन्छ।
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Timeout buffer लाई alive राख्छ, expiry पछि as-is return गर्छ।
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

### Backend Selection

- `LinuxBackend::Auto` default auto probe: environment variable `HIO_LINUX_BACKEND` priority, त्यसपछि `/proc/sys/kernel/io_uring_disabled` read, अन्त्यमा one-time actual `io_uring_setup` verify; successfully established ring direct use, additionally probe ring बनाउँदैन।
- `HIO_LINUX_BACKEND` ले `auto`, `uring`, `io_uring`, `epoll`, र `poll` accept गर्छ, अन्य value ले `InvalidInput` return गर्छ।
- `LinuxDriver::with_backend` ले explicitly backend force गर्न सकिन्छ; compiled-in नभएको backend मा `Unsupported` return गर्छ।
- `LinuxDriver::backend` ले actually use भएको `IoUring` वा `Epoll` return गर्छ।
- `LinuxPlatform::new_driver` ले `LinuxDriver::new` सँग equivalent, auto mode use गर्छ।

### Basic driver र cross-core wake

- `LinuxPlatform` `Platform` implement गर्छ, र `new_driver` मार्फत current thread मा bound `Rc<LinuxDriver>` र cross-thread passable `LinuxWake` बनाउँछ।
- `LinuxDriver` ले `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) कार्यान्वयन गर्छ र `cfg`, `live_slot_cnt`, `as_uring` र `as_epoll` उपलब्ध गराउँछ। कम्प्लिशन मेथडहरू र रिङ अवलोकन मेथडहरू (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) विशिष्ट लूपसँग सम्बन्धित हुन्छन्, `as_uring()` मार्फत `UringDriver` प्राप्त गरेपछि तिनलाई कल गरिन्छ।
- `LinuxWake` ले `RemoteWake` implement गर्छ, `wake` ordinary thread को लागि, `wake_from_core` calling thread ले driver hold गर्दा र दुईवटै side `io_uring` हुँदा message ring direct delivery priority, अन्यथा `eventfd` fallback।

### Topology detection र Clock

- `LinuxTopo` `Topology` implement गर्छ, system CPU, NUMA nodes, hyperthreading groups र cpuset/cgroup limits पढ्छ र core affinity binding प्रदान गर्छ।
- `LinuxClock` `Clock` implement गर्छ, `mono_now_ns` monotonic nanosecond timestamp return गर्छ।
- `platform::IS_NATIVE` current build Linux platform को लागि छ भन्ने संकेत गर्छ।

### Generic sockets र Fixed file table

`net` feature enable गर्नुपर्छ।

- `UnboundSock` ले specific event loop मा bind नभएको underlying socket descriptor wrap गर्छ (`AsRawFd` र `AsFd` implement, `domain` / `sock_type` ले protocol family र type हेर्छ), `sock_adopt` बाट target core मा migrate गर्न सकिन्छ।
- `LinuxSock` `io_uring` वा `epoll` variant बाट बनन्छ, `raw_fd`, `domain`, `sock_type`, र `detach_fd` प्रदान गर्छ; `io_uring` variant मा fixed file slot index `fixed_idx` पनि छ, ownership drop भए automatic slot unregister र descriptor close।
- `LinuxBufPool`, `LinuxManagedBuf` र `LinuxManagedBufRaw` ले पेज-आधारित एरिना व्यवस्थापन गरिएको रिसिभ बफर उपलब्ध गराउँछन्, `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` अवलोकन गर्न सकिन्छ, र सिधै `alloc` गरी एउटा बफर भाडामा लिउन सकिन्छ (फलस्वरूप `IoResult` फर्काउँछ); `tcp` सँगै खोल्दा `io_uring` भेरियन्टमा थप `pbuf_active`, `pbuf_inc` र `enobuf_cnt` हुन्छन्। यी तीनवटै अवलोकन `epoll` का पुलहरूमा `None` फर्काउँछन् (रेडी-टाइप ब्याकएन्डमा provided buffer ring हुँदैन), कम्प्लिशन-टाइप पुलहरूले सधैँ वास्तविक मान फर्काउँछन्; `epoll` भेरियन्टले कर्नेलको बाइट हिंटअनुसार आवश्यकताअनुसार बफर भाडामा लिन्छ।
- `LinuxDriver` को दुईवटै backend ले `NetDriver` implement गर्छ (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, default `sock_drop`); fixed file table observation (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll` मा zero return गर्छ।

### TCP transport र Kernel encryption

- `tcp` feature enable गर्दा, `LinuxDriver` `TcpDriver` implement गर्छ, जुन `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO connect support), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` र `tcp_shutdown` समावेश गर्छ।
- `tcp` र `ktls` दुवै एकैसाथ सक्रिय हुँदा `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` स्थिराङ्कहरू र `TlsCryptoInfo` शृङ्खलाका संरचनाहरू एक्सपोर्ट गरिन्छन्। `LinuxSock` को `AsKtlsFd` कार्यान्वयनले `ktls_supported` मार्फत `probe_kernel_tls` को क्यास्ड परिणाम जनाउँछ, र `install_ktls` ले `install_ktls_stream` मार्फत नन-स्ट्रिम ह्यान्डल अस्वीकार गरेपछि ट्रान्समिट र रिसिभ कुञ्जीहरू इन्जेक्ट गर्छ।

### UDP batch processing र Segment aggregation

`udp` feature enable गर्नुपर्छ।

- `LinuxDriver` ले `UdpDriver` कार्यान्वयन गर्छ, जसमा समकालिक कन्फिगरेसन (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), एसिङ्क्रोनस एकल-प्याकेट तथा ब्याच रिसिभ/सेन्ड (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), र नन-ब्लकिङ फास्ट-पाथ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) समावेश छन्।
- प्रति-ब्याच अधिकतम सीमा ब्याच क्षमताद्वारा निर्धारित हुन्छ; GSO को एकल-प्याकेट लोड सीमा प्रोटोकल परिवारअनुसार IPv4 मा 65507 बाइट / मूल IPv6 मा 65487 बाइटसम्म सीमित हुन्छ (`gso_max_seg` प्रोब असफल हुँदा वा डाउनग्रेड भएपछि 1 फर्काइन्छ); कर्नेलले `UDP_SEGMENT` समर्थन नगर्ने वा सीमा-नाघ त्रुटि दिने अवस्थामा स्वतः विभाजन गर्ने वा `sendmmsg` पाथमा स्विच गरी पठाउने।

### Unix domain sockets

`uds` feature enable गर्नुपर्छ।

- `LinuxDriver` `UdsDriver` implement गर्छ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` र `uds_shutdown` प्रदान गर्छ, path र abstract namespace sockets support गर्छ।

### File operations र Zero-copy send

- `fs` feature on भए `LinuxFile` (`raw_fd` र `AsRawFd`) export हुन्छ, `LinuxDriver` ले `FsDriver` implement गर्छ, `Cap::direct_io` सत्य, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` मा `SyncMode::Data` र `SyncMode::Barrier` ले `IORING_FSYNC_DATASYNC` लिन्छन्, `epoll` मा corresponding `fdatasync`, `SyncMode::Full` ले `fsync` लिन्छ), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, default `file_drop`, र `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- `fs` र `tcp` दुवै on भए, `LinuxDriver` ले `SendFileDriver::send_file_raw` implement गर्छ: `io_uring` ले in-core paired pipe cache र `splice` बाट async file region streaming socket मा transport गर्छ, `epoll` ले `sendfile(2)` बाट same zero-copy send गर्छ।
- `io_uring` ले fixed buffer support गर्छ: `register_buf_li` ले `IoSliceRaw` list बाट `IORING_REGISTER_BUFFERS` register गर्छ, `file_read_fixed_at` र `file_write_fixed_at` ले slot index अनुसार `READ_FIXED` / `WRITE_FIXED` लिन्छन्, every transfer को page lock overhead बचाउँछ; `unregister_buf_li` ले unregister, driver drop भए ring close भन्दा before automatic unregister।
- `register_buf_li` `unsafe` method हो: register period मा buffer address र length valid हुनुपर्छ, free वा reallocation हुनहुँदैन।`epoll` backend मा fixed buffer table छैन, registration ले `Unsupported` return गर्छ, unregistration no-op हो।

### गैर-Linux क्रस-बिल्ड

Non-Linux target मा driver, network र file type export हुँदैन, crate body खाली हुन्छ, upper layer workspace ले macOS, Windows र अन्य environment मा cross-platform compile र check पूरा गर्न सक्छ।

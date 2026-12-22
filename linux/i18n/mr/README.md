# hio_linux

hio रनटाइमची Linux बॅकएंड, जी `io_uring` कम्प्लीशन-टाइप इव्हेंट लूप आणि `epoll` रेडी-टाइप इव्हेंट लूप दोन्ही प्रदान करते; सिंगल-कोर एक्झिक्युशन लूपकडे टोपोलॉजी डिटेक्शन, क्रॉस-थ्रेड वॉकअप, फिक्स्ड फाइल स्लॉट्स, TCP, किनॅल TLS, UDP बॅच प्रोसेसिंग व सेगमेंटेशन अ‍ॅग्रीगेशन, Unix डोमेन सोकेट्स तसेच फाइल असिंक्रनस पुराइमरी उपलब्ध करून देते.

एक रिलीज रनटाइमन्यून बॅकएंड आपोआप निवडते: नवीन कर्नेलसाठी `io_uring`, जुने कर्नेल किंवा मर्यादित कँटेनरसाठी `epoll` वर परतते. दोन्ही लूप एकाच पब्लिक टाइप सेट शेअर करतात; `LinuxDriver` आणि प्रत्येक हँडल कॉम्पायल-टाइम बॅकएंडचे इनम आहेत; प्रोटोकॉल लेअरकडे प्रत्यक्ष अ‍ॅम्प्लेमेशनची जाणीव आवश्यक नाही.

कम्प्लीशन-टाइप कर्नेल रिक्वेस्ट परतण्यापर्यंत बफर व डिस्क्रिप्टर स्टेट धरून राहतात, तर सामान्य सिस्टम थ्रेड कोणत्याही रिंगशी संबंधित नसते. `hio_linux` रिंग इंस्टन्स, इन-फ्लाइट स्लॉट्स आणि बफर पूल एकाच वर्क कोरवर फिक्स करतो, फक्त क्रॉस-थ्रेड वॉकअप हँडल `LinuxWake` शेअर होते; वॉकअप सर्वप्रथम शेअर्ड अ‍ॅटॉमिक अवेक फ्लॅगने जाते, समप्रोसेस वर्क कोर थेट मेसेज रिंगमधून कम्प्लीशन इव्हेंट्स पोहोचवू शकतो.

## मुख्य वैशिष्ट्ये

- डुअल-बॅकएंड आपोआप अडॅप्टेशन: `LinuxBackend` ऑटो, मॅन्युअल `io_uring` आणि मॅन्युअल `epoll` मध्ये फरक करतो; ऑटो मोड डिटेक्शन निकाश प्रोसेस-लेव्हल ट्रि-स्टेट कॅशमध्ये (अज्ञात, उपलब्ध, उपलब्ध नाही) साठवतो. अज्ञात असताना सर्वप्रथम `io_uring_disabled` तपासून नंतर प्रत्यक्षात रिंग तयार करते, यशस्वी झाले तर उपलब्ध नोंदवतो, कॅपॅबिलिटी रिजेक्शन झाले तर उपलब्ध नाही नोंदवतो; उपलब्ध असताना थेट रिंग तयार करते, रनटाइमवर डिसेब्लेड झाले तर उपलब्ध नाही नोंदवते; उपलब्ध नसताना थेट `epoll` वापरते. क्षणिक स्रोत कमतरता फक्त फॉलबॅक करते, कॅश बदलत नाही.
- यशावर फॉलबॅक: `io_uring_setup` जेव्हा `ENOSYS`, `EPERM`, `EACCES` किंवा `EINVAL` परतवतो तेव्हा ती स्थायीरित्या उपलब्ध नाही म्हणून नोंदवून `epoll` वर झुगवते; `io_uring_disabled=2` असलेल्या सिस्टमवर डिटेक्शन करत नाही. क्षणिक कमतरतेव्यतिरिक्त इतर सर्व त्रुटी उघडत्याने वर जावू देत आणि कॅशमध्ये साठवत नाही.
- हँडल क्रॉस-बॅकएंड त्वरित एरर: `epoll` लूपचा सोकेट किंवा फाइल `io_uring` ड्रायव्हरकडे दिल्यास `InvalidInput` मिळते, त्या लूपकडच्या डिस्क्रिप्टरमध्ये हात घालत नाही.
- शून्य-रॅपिंग कर्नल इंटरफेस: सबमिट क्यू इटम्स, कम्प्लीशन क्यू इटम्स व शेअर्ड रिंग हेड्स कर्नल ABI नुसार बाइट-बा-बाइट मॅप होतात, कॉम्पायल-टाइम साइझ व ऑफसेट अ‍ॅरेशनने तपासले जातात, तृतीयक र‍ॅपिंग लायब्ररीने न करता.
- प्रगतिशील फीचर नेगोशिएशन: रिंग इनिशियलायझेशन कर्नल आवृत्तीच्या सपोर्टनुसार `EINVAL` फ्लॅग्सवर फॉलबॅक करते, ऑपकोड डिटेक्शन व रिंग डिस्क्रिप्टर रजिस्ट्रेशन संपूर्ण प्रयत्नांनी सक्षम करतो व उपलब्ध नसल्यास जनरल पाथवर परततो.
- मिक्स्ड क्रॉस-कोर वकअप: `LinuxWake` वॉकी फ्लॅग, `eventfd` व टार्गेट रिंग डिस्क्रिप्टर धरून असतो; टार्गेट कोर स्लिपिंगमध्ये नसेल तर सिस्टम कॉल टरिगर होत नाही, क्रॉस-वर्क-कोर प्राधान्यने `IORING_OP_MSG_RING` शून्य-हँडल डिस्पॅच वापरतो, साधे थ्रेड्स `eventfd` वर फॉलबॅक करतात.
- असिंक्रोनस कॅन्सेल व ऑर्फन रीक्लेम: `OpFuture` इन-फ्लाइट स्थितीत वार्षत केल्यास बफर ऑनरशाप स्लॉट कन्टेक्स्टला हस्तांतरित करून असिंक्रोनस कॅन्सेल क्यू करते, कर्नल लेट रिटर्ननंतर बफर, बफर रिंग लोन ब्लॉक किंवा नवीन रिसेव्ह डिस्क्रिप्टर मुक्त करतो.
- एकच सबमिट-प्रतीक्षा: वेकअप पोलिंग आणि स्थगित सबमिशन एकाच `submit_and_wait(1, ...)` द्वारे कर्नलमध्ये प्रवेश करतात; त्यामुळे प्रतीक्षेच्या फेरीत सबमिशनसाठी आता एक अतिरिक्त सिस्टम कॉल करावा लागत नाही.
- तात्पुरत्या बफरचा पुनर्वापर: लहान पथांसाठीचे ओपन आणि लहान स्कॅटर-गॅदर ऑपरेशन ड्राइव्हरमधील `ScratchPool` सामायिक करतात; पथ बफर आणि `iovec` सारणी प्रत्येक फेरीत पुन्हा वापरली जातात आणि निष्क्रिय असताना राखीव मर्यादेनुसार थ्रॉटल करून पुनःप्राप्त केली जातात.
- एकच स्लॉट शोध: पूर्णतेची घटना एकाच `get_checked_mut` ने जनरेशन सत्यापित करते आणि स्लॉट मिळवते; आधीच मुक्त केलेले किंवा कालबाह्य कंप्लीशन थेट टाकून दिले जातात, सारणीत पुन्हा शोध घेतला जात नाही.
- समकालिक डिस्ट्रक्शन: `LinuxFile` आणि `LinuxSock` सिंगल-कोर `Rc<OwnedFd>` सामायिक करतात; प्रगतीपथावरील ऑपरेशन्स प्रत्येकी क्लोन धारण करतात; `Drop` डीफॉल्ट `file_drop` / `sock_drop` मार्फत कॉल करणाऱ्या थ्रेडवर रद्दीकरणासह सुरक्षितपणे रिलीज करते आणि कोणतेही टास्क रांगेत टाकत नाही.
- अटींनुसार निष्क्रिय पुनःप्राप्ती: slab मध्ये पुनःप्राप्त करता येणारे पृष्ठ दिसले, पुनःप्राप्ती हुक नोंदणीकृत असला किंवा तात्पुरता बफर राखीव मर्यादेपेक्षा जास्त असल्यासच `has_dirty_reclaim` सत्य धारण करते; त्यामुळे निष्क्रिय लूप अनिर्बंध काळ ब्लॉक होऊ शकतो आणि निरर्थक फिरत नाही.
- लंबोकोन फीचर स्लाइसिंग: `uring`, `poll` आणि `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` प्रत्येक स्वतंत्रपणे गेटेड कॉम्पायल होतात; नॉन-Linux टार्गेटवर रिकामी लायब्ररी कॉम्पायल होते, ज्यामुळे वरच्या वर्कस्पेसला क्रॉस-प्लॅटफॉर्म चेक पूर्ण करता येते.
- हार्डवेअर आणि पर्यावरण शोध: शेअर्ड टोपॉलॉजी शोध एकाच ट्रॅव्हर्समध्ये प्रत्येक अनुमत CPU चा `cpu_capacity` वाचतो; स्नॅपशॉट थेट अंतिम Perf/Eff वर्गीकरण देते (`/sys/devices/cpu_atom/cpus` यादी आणि `cpu_capacity` ची टोकाची मूल्ये; दोन्हीमध्ये माहिती नसल्यास Perf म्हणून गणले जाते); `tune` मॉड्यूल सध्याच्या प्रक्रियेच्या cgroup v2 मधील `cpu.max` (किंवा v1 मधील `cpu,cpuacct` माउंटअंतर्गत `cpu.cfs_quota_us`) ची पूर्वज साखळी तपासून CPU कोटा निर्धारित करते, तसेच ACPI प्लॅटफॉर्मच्या पॉवर लेव्हल किंवा बॅटरी स्थितीवरून कमी-ऊर्जा मोड ओळखते; `ProfileEnv` हे `hio` च्या रन-टाइम बिल्डरद्वारे तयार केले जाते आणि त्यात केवळ मूलभूत पेज आकार व पूर्वनिर्धारित मूल्ये असतात; कोटा, कमी-ऊर्जा स्थिती आणि टोपॉलॉजी स्नॅपशॉट यांचा `HardwareProfile` निष्कर्षित करताना समायोजन केले जाते. `probe_eff_cpu_li` एकाच शोधात ऊर्जा-कार्यक्षम कोरची यादी देते; `confine_eff_cpu` ब्लॉकिंग वर्करला याच संचात मर्यादित करते; `bind_local_numa` पहिल्या अनुमत कोरच्या NUMA नोडवर `MPOL_PREFERRED` सेट करते—टोपॉलॉजी आधीच ताब्यात असलेले कॉलर `bind_local_numa_node` वापरून थेट नोड निर्दिष्ट करतात; कर्नेल समर्थन नसल्यास, परवानगी अपुरी असल्यास किंवा नोड सीमेबाहेर असल्यास ते `false` परत करते, विफल होत नाही.
- शेअर्ड Linux पुराइमरी: टोपोलॉजी, क्लॉक, सिग्नल इंजिन, बॅच डायरेक्टरी स्कॅन, प्रोसेस स्पॉर्न, शेअर्ड मेमरी, फाइल वॉचिंग आणि किनॅल TLS हे [hio_linux_sys](https://docs.rs/hio_linux_sys) केंद्रितपणे अ‍ॅम्प्लेमेटेड आहेत; हे crate फक्त कॉन्ट्रॅक्ट बांधणी आणि रि-एक्सपोर्ट करते.

## फीचर गेटिंग

- डीफॉल्ट वैशिष्ट्ये (`uring`, `poll`): दोन्ही बॅकएंडपैकी निवड करता येते
- `uring` (सोबत `hio_uring` सक्रिय): `io_uring` कम्प्लीशन-टाइप लूप आणि `hio_uring` चे रॉ रिंग ऑपरेशन-कोड स्थिरांक
- `poll` (सोबत `hio_epoll` सक्रिय): `epoll` रेडी-टाइप लूप
- `net` (सोबत `hio_posix/net` आणि दोन्ही बॅकएंडसाठी `net` सक्रिय): दोन्ही बॅकएंडसाठी सामायिक `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`; `io_uring` चे फिक्स्ड फाइल-स्लॉट टेबल
- `tcp` (सोबत `net`, `hio_posix/tcp` आणि दोन्ही बॅकएंडसाठी `tcp` सक्रिय): `TcpDriver`; `io_uring` बफर्ड रिंगद्वारे पॅकेट रिसीव्हचे व्यवस्थापन (`ENOBUFS` पुनर्पूर्तीसह) आणि `SEND_ZC`; `epoll` रेडी-ड्राइव्हन रिसीव्ह-सेंड
- `ktls` (सोबत `hio_linux_sys/ktls` सक्रिय): `SOL_TLS` / `TCP_ULP` की इंस्टॉलेशन; `tcp` सुद्धा सक्रिय असल्यास `LinuxSock` हे `AsKtlsFd` कार्यान्वित करते; हे वैशिष्ट्य सक्रिय केल्यानंतर `ktls_supported` शोध परिणाम सांगते आणि `install_ktls` हे `install_ktls_stream` मार्फत रिसीव्ह-सेंड कीज इंस्टॉल करते
- `udp` (सोबत `net`, `hio_posix/udp` आणि दोन्ही बॅकएंडसाठी `udp` सक्रिय): `UdpDriver`, बॅच रिसीव्ह-सेंड, `set_ttl` / `dont_frag_ok` आणि नॉन-ब्लॉकिंग बर्स्ट-फास्ट पाथ; `io_uring` मध्ये अतिरिक्त GSO/GRO सेग्मेंटेशन-अॅग्रिगेशन
- `uds` (सोबत `net`, `hio_posix/uds` आणि दोन्ही बॅकएंडसाठी `uds` सक्रिय): `UdsDriver` अंमलबजावणी, `AF_UNIX` पाथ आणि अॅब्स्ट्रॅक्ट सॉकेटसाठी अॅसिंक्रोनस कनेक्शन-निर्मिती व रिसीव्ह-सेंड
- `fs` (सोबत `hio_posix/fs`, `hio_linux_sys/fs` आणि दोन्ही बॅकएंडसाठी `fs` सक्रिय): `LinuxFile`, `FsDriver` चे निश्चित-पॉइंट रीड-राइट, `O_DIRECT`, `fsync`/`fdatasync`, प्री-अलोकेशन आणि डायरेक्टरी व्यवस्थापन
- `signal` (सोबत `hio_posix/signal`, `hio_linux_sys/signal` आणि दोन्ही बॅकएंडसाठी `signal` सक्रिय): `SignalDriver`, `LinuxSignal`; दोन्ही बॅकएंडसाठी सामायिक `sigaction` प्रोसेसर आणि वेक-अप डिस्क्रिप्टर स्लॉट
- `shm` (सोबत `hio_linux_sys/shm` आणि दोन्ही बॅकएंडसाठी `shm` सक्रिय): `ShmDriver` आणि `LinuxShm`
- `proc` (सोबत `hio_linux_sys/proc` आणि दोन्ही बॅकएंडसाठी `proc` सक्रिय): `ProcSpawnDriver`, `proc_spawn` आणि `proc_kill`
- `tty` (सोबत `hio_posix/tty` आणि दोन्ही बॅकएंडसाठी `tty` सक्रिय): `TtyDriver` आणि `PosixRawGuard`
- `watch` (सोबत `hio_linux_sys/watch` आणि दोन्ही बॅकएंडसाठी `watch` सक्रिय): `WatchDriver`, डायरेक्टरी निगराणी, प्रक्रिया-समाप्ती प्रतीक्षा, रॉ डिस्क्रिप्टर प्रतीक्षा आणि `LinuxMountWatch` / `LinuxMountWatchHandle`

किमान `uring` किंवा `poll` पैकी एक आवश्यक, अन्यथा Linux टार्गेटवर कॉम्पायल फेल होईल. `fs` आणि `tcp` दोन्ही चालू असताना, `LinuxDriver` तसेच `SendFileDriver` अ‍ॅम्प्लेमेटेड: `io_uring` पायप पूल `splice` वापरतो, `epoll` `sendfile` वापरतो.

## फाइल लेआउट

हे crate फक्त बॅकएंड निवड आणि पोर्टेबल हँडल लेअर ठेवते; दोन्ही इव्हेंट लूपची अ‍ॅम्प्लेमेशन त्यांच्या स्वतःच्या बॅकएंड crate मध्ये आहे.

- `src/lib.rs`: मॉड्यूल संघटना, फीचर गेटिंग व crate रुट पब्लिक एक्सपोर्ट्स.
- `src/tune.rs`: P/E कोअर टायप आणि इन-अफिसिएंसी कोअर यादी, cgroup CPU क्वॉटा, लो-पावर स्थिती आणि NUMA लोकल बाइंडिंग डिटेक्शन.
- `src/select/mod.rs`: `LinuxBackend` निवड, एकदाचा शोध, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` आणि विविध हँडल एन्युमरेशनसाठी कॉन्ट्रॅक्ट फॉरवर्डिंग; `forward!`, `forward_pair!`, `forward_async_triple!` यांसारखी घोषणात्मक मॅक्रो वेरिएंटनुसार फॉरवर्डिंग अंमलबजावणी तयार करतात.
- `src/select/cache.rs`: प्रक्रिया-स्तरीय `io_uring` उपलब्धतेचे तीन-स्थिती कॅश (अज्ञात, उपलब्ध, अनुपलब्ध); प्रत्येक वर्क कोर एकाच शोधाचा निष्कर्ष सामायिक करते.
- `src/select/fut.rs`: बॅकएंडनुसार थेट future पाठवते, कोणताही बाह्य कोरुटीन लेयर समाविष्ट करत नाही; त्यामुळे अतिरिक्त पोलिंग आणि पुनरावृत्तीचे स्टेट मशीन टाळले जाते.
- `src/select/net.rs`: दोन्ही बॅकएंडसाठी सामायिक `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` तसेच `LinuxSock` मधील `AsKtlsFd` की इंस्टॉलेशन.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: प्रत्येक ड्रायव्हर कॉन्ट्रॅक्ट सध्याच्या बॅकएंडनुसार `io_uring` किंवा `epoll` वर फॉरवर्ड.
- टॉपोलॉजी, क्लॉक, सिग्नल इंजिन, बॅच डायरेक्टरी स्कॅनिंग, प्रोसेस फॉर्किंग, शेअर्ड मेमरी, फाइल लिसनिंग आणि कर्नेल TLS हे hio_linux_sys द्वारे कार्यान्वित केलेले आहेत; crate रूट केवळ `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` आणि kTLS इंटरफेस पुनर्निर्याद करते.
- `io_uring` कम्प्लीशन-टाइप अ‍ॅम्प्लेमेशन (कर्नेल ABI, रिंग, कॅन्सलेशन, वॉकअप, सोकेट्स, बफर रिंग आणि फाइल पुराइमरी) [hio_uring](https://docs.rs/hio_uring) मध्ये आहे.
- `epoll` रेडी-टाइप अ‍ॅम्प्लेमेशन [hio_epoll](https://docs.rs/hio_epoll) मध्ये आहे.
- `examples/wake_cancel.rs`: क्रॉस-थ्रेड वकअप, असिंक्रोनस नॉप व टाइमआउट बफर रिटर्न डेमो.

## वापर व इंटरफेस

खालील संपूर्ण चालू-योग्य उदाहरण `examples/wake_cancel.rs` शी संबंधित आहे:

```rust
//! एकाच Linux इव्हेंट लूपवरील मिश्र वॉकअप, असिंक्रनस नॉप आणि टाइमआउट बफर रिक्लेम.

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

  /// io_uring लूप.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// डिमो चालवणे.
  pub fn run() -> io::Result<()> {
    // रॉ नॉप आणि टाइमआउट स्लॉट फक्त कम्प्लीशन-टाइप बॅकएंडवर उपलब्ध.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // सामान्य सिस्टम थ्रेड रिंग धरत नाही, त्यामुळे फक्त इव्हेंट काउंट वाढवू शकतो.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // असिंक्रनस नॉप त्याच लूपमधून पूर्ण होते.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // टाइमआउट बफरला जिवंत ठेवतो, समाप्त झाल्यावर मूळप्रमाणे परतवतो.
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

### बॅकएंड निवड

- `LinuxBackend::Auto` डीफॉल्ट ऑटो-डिटेक्शन: प्रथम पर्यावरण चर `HIO_LINUX_BACKEND`, नंतर `/proc/sys/kernel/io_uring_disabled` वाचणे, शेवटी एक प्रत्यक्ष `io_uring_setup` ने सत्यापन; यशस्वीरित्या तयार झालेली रिंग थेट वापरात येते, वेगळी प्रोब रिंग तयार केली जात नाही.
- `HIO_LINUX_BACKEND` ला `auto`, `uring`, `io_uring`, `epoll` आणि `poll` स्वीकारते, इतर व्हॅल्यूंकडे `InvalidInput` परतवते.
- `LinuxDriver::with_backend` ने बॅकएंड स्पष्टपणे मजबूर करता येते; कॉम्पायल न झालेल्या बॅकएंडकडे `Unsupported` परतवते.
- `LinuxDriver::backend` खरोखर वापरलेले `IoUring` किंवा `Epoll` परतवते.
- `LinuxPlatform::new_driver` ही `LinuxDriver::new` इतर अ‍ॅक्विव्हलेंट, ऑटो मोड वापरते.

### बेसिक ड्रायव्हर व क्रॉस-कोर वकअप

- `LinuxPlatform` `Platform` इम्प्लिमेंट करते, `new_driver` द्वारे सध्याच्या थ्रेडशी बद्ध `Rc<LinuxDriver>` व क्रॉस-थ्रेड व्हायन करू शकणारा `LinuxWake` तयार करते.
- `LinuxDriver` हे `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) कार्यान्वित करते आणि `cfg`, `live_slot_cnt`, `as_uring` व `as_epoll` उपलब्ध करून देते. पूर्णता-पद्धती व रिंग निरीक्षण पद्धती (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) विशिष्ट लूपशी संबंधित असून, `as_uring()` वापरून `UringDriver` मिळाल्यानंतर त्यांना कॉल केले जाते.
- `LinuxWake` `RemoteWake` अ‍ॅम्प्लेमेटेड, `wake` सामान्य थ्रेडसाठी, `wake_from_core` कॉलिंग थ्रेडने ड्रायव्हर धारण केले असताना आणि दोन्ही बाजू `io_uring` असताना प्रथम मेसेज रिंग डायरेक्ट डिलिव्हरी वापरतो, अन्यथा `eventfd` वर फॉलबॅक.

### टोपोलॉजी डिटेक्शन व क्लॉक

- `LinuxTopo` `Topology` इम्प्लिमेंट करते, सिस्टम CPU, NUMA नोड्स, हायपरथ्रेडिंग ग्रुप्स व cpuset/cgroup मर्यादा वाचून कोर अ‍ॅफिनिटि बंधन प्रदान करतो.
- `LinuxClock` `Clock` इम्प्लिमेंट करते, `mono_now_ns` मोनोटोनिक नॅनोसेकंड टाइमस्टॅम्प परतवतो.
- `platform::IS_NATIVE` सध्याचे बिल्ड Linux प्लॅटफॉर्मसाठी आहे की नाही हे दर्शवते.

### जनरल सॉकेट व फिक्स्ड फाइल टेबल

`net` फीचर सक्षम असणे आवश्यक.

- `UnboundSock` विशिष्ट इव्हेंट लूपशी बद्ध न झालेल्या लॉवर-लेवर सोकेट डिस्क्रिप्टरचा कॅप्स्युल करतो (`AsRawFd` आणि `AsFd` अ‍ॅम्प्लेमेटेड, `domain` / `sock_type` ने प्रोटोकॉल फॅमिली आणि टायप पाहता येते), `sock_adopt` द्वारे टार्गेट कोरवर हलवता येते.
- `LinuxSock` `io_uring` किंवा `epoll` व्हॅरिएंटने तयार होतो, `raw_fd`, `domain`, `sock_type` आणि `detach_fd` प्रदान करते; `io_uring` व्हॅरिएंटकडे फिक्स्ड फाइल स्लॉट इंडेक्स `fixed_idx` असतो, ऑव्नेरशिप डिस्ट्रक्शनवेळी स्लॉट आपोआप अनरजिस्टर करून डिस्क्रिप्टर बंद होतो.
- `LinuxBufPool`, `LinuxManagedBuf` आणि `LinuxManagedBufRaw` पृष्ठ-आधारित अॅरिनांमध्ये व्यवस्थापित रिसीव्ह बफर उपलब्ध करून देतात; ते `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` व `mapped_byte_cnt` यांचे निरीक्षण करतात तसेच थेट `alloc` करून एक बफर भाड्याने घेता येते (परिणामी `IoResult` मिळते); `tcp` सोबत सक्रिय केल्यास `io_uring` आवृत्तीत `pbuf_active`, `pbuf_inc` व `enobuf_cnt` देखील असतात; `epoll` पूलवरील ही तीन निरीक्षणे `None` परत करतात (रेडी-टाइप बॅकएंडमध्ये provided buffer ring नसते), पूर्णता-पूल नेहमीच विशिष्ट मूल्य परत करते; `epoll` आवृत्ती कर्नेलच्या बाइट-संकेतानुसार आवश्यकतेनुसार बफर भाड्याने घेते.
- `LinuxDriver` च्या दोन्ही बॅकएंड `NetDriver` अ‍ॅम्प्लेमेटेड (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, डीफॉल्ट `sock_drop`); फिक्स्ड फाइल टेबल निरीक्षण (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll` खाली शून्य परतवते.

### TCP ट्रान्सफर व कर्नल एन्क्रिप्शन

- `tcp` फीचर सक्षम केल्यास, `LinuxDriver` `TcpDriver` इम्प्लिमेंट करते, ज्यात `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO कनेक्शन सपोर्ट), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` व `tcp_shutdown` यांचा समावेश आहे.
- `tcp` आणि `ktls` दोन्ही एकाच वेळी सक्रिय केल्यास `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` स्थिरांक व `TlsCryptoInfo` मालिकेतील संरचना निर्यात केल्या जातात. `LinuxSock` मधील `AsKtlsFd` कार्यान्वयन `ktls_supported` द्वारे `probe_kernel_tls` चा कॅश केलेला परिणाम सांगते; `install_ktls` हे `install_ktls_stream` मार्फत नॉन-स्ट्रीम हँडल नाकारल्यानंतर ट्रान्समिशन व रिसेप्शन की इंजेक्ट करते.

### UDP बॅच प्रोसेसिंग व सेगमेंटेशन ऍग्रिगेशन

`udp` फीचर सक्षम असणे आवश्यक.

- `LinuxDriver` हे `UdpDriver` कार्यान्वित करते; यामध्ये समकालिक कॉन्फिगरेशन (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), असमकालिक एकल-पॅकेट व बॅच रिसेप्शन/ट्रान्समिशन (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) आणि नॉन-ब्लॉकिंग फास्ट पाथ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) यांचा समावेश आहे.
- एका बॅचची कमाल मर्यादा बॅच क्षमतेने निर्धारित केली जाते. GSO च्या एकल-पॅकेट लोडची कमाल मर्यादा प्रोटोकॉल फॅमिलीनुसार IPv4 च्या 65507 बाइट्स / मूल IPv6 च्या 65487 बाइट्स पर्यंत सीमित होते (`gso_max_seg` प्रोब अपयशी झाल्यास किंवा डाउनग्रेड झाल्यास 1 परत केले जाते). कर्नेल `UDP_SEGMENT` समर्थित न केल्यास किंवा मर्यादा ओलांडल्याने त्रु

### Unix डोमेन सॉकेट्स

`uds` फीचर सक्षम असणे आवश्यक.

- `LinuxDriver` `UdsDriver` इम्प्लिमेंट करते, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` व `uds_shutdown` प्रदान करतो, पाथ व अब्स्ट्रॅक्ट नेमस्पेस सॉकेट्स सपोर्ट करतो.

### फाइल ऑपरेशन्स व ज़يرو-कॉपि सेंड

- `fs` फीचर चालू केल्यावर `LinuxFile` (`raw_fd` आणि `AsRawFd`) एक्सपोर्ट होते, `LinuxDriver` `FsDriver` अ‍ॅम्प्लेमेटेड, `Cap::direct_io` खरी, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` खाली `SyncMode::Data` आणि `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` वापरतात, `epoll` खाली संबंधित `fdatasync`, `SyncMode::Full` `fsync` वापरतो), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, डीफॉल्ट `file_drop`, तसेच `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `fs` आणि `tcp` दोन्ही चालू असताना, `LinuxDriver` `SendFileDriver::send_file_raw` अ‍ॅम्प्लेमेटेड: `io_uring` कोर-आतन्य जोडी पायप कॅश करून `splice` द्वारे असिंक्रनसपणे फाइल क्षेत्राची हल्ला स्ट्रीमिंग सोकेटवर करतो, `epoll` त्याच झिरोकॉपी पाठवण्यासाठी `sendfile(2)` वापरतो.
- `io_uring` फिक्स्ड बफर सपोर्ट करते: `register_buf_li` `IoSliceRaw` यादीने `IORING_REGISTER_BUFFERS` रजिस्टर करते, `file_read_fixed_at` आणि `file_write_fixed_at` स्लॉट इंडेक्सनुसार `READ_FIXED` / `WRITE_FIXED` वापरतात, प्रत्येक ट्रान्सफरमधील पॉज-लॉक व्यवहार टाळतात; `unregister_buf_li` अनरजिस्टर करते, ड्रायव्हर डिस्ट्रक्शनवेळी रिंग बंद करण्याआधी आपोआप अनरजिस्टर होते.
- `register_buf_li` ही `unsafe` पद्धत आहे: रजिस्ट्रेशन कालावधीत बफर पत्ता आणि लांबी वैध राहिले पाहिजेत, रिलीज किंवा री-अ‍ॅलॉकेट करू नये. `epoll` बॅकएंडला फिक्स्ड बफर टेबल नाही, रजिस्ट्रेशन `Unsupported` परतवते, अनरजिस्ट्रेशन नॉप आहे.

### नॉन-Linux क्रॉस बिल्ड

नॉन-Linux टार्गेटवर ड्रायव्हर, नेटवर्किंग आणि फाइल टाइप्स एक्सपोर्ट नाहीत; crate शरीर रिकामे असते, ज्यामुळे वरच्या वर्कस्पेसला macOS, Windows इत्यादी पर्यावरणात क्रॉस-प्लॅटफॉर्म कॉम्पायल आणि चेक पूर्ण करता येते.

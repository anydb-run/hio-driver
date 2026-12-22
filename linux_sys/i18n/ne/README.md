# hio_linux_sys

hio runtime को Linux-विषेष प्रणाली प्रिमिटिभ पट्टी, जुन `io_uring` समाधान-प्रकार backend र `epoll` readiness-प्रकार backend दुवैले साझा गर्छन्: topolojī अनुसन्धान, एकान्त घण्टी, kernel TLS, directory bulk scan, process spawn, anonymous shared memory, signal engine, र `inotify` र `pidfd` मा आधारित file र process निगरानी।

दुई Linux backend को completion mechanism फरक छ, तर तलको system call लगभग एकै हुन्छ। यी प्रिमिटिभ एउटै ठाउँमा केन्द्रित गर्दा, backend ले event loop र contract binding मात्र राख्छ, kernel भिन्नता `cfg` र feature gate ले व्यक्त गर्छ।

## मुख्य विशेषताहरू

- Topolojī एकै पटक पढिन्छ: `probe_cpu_li` ले kernel ले रिपोर्ट गर्ने affinity mask र sysfs गुणहरू मात्र पढ्छ, container cpuset र `taskset` limitation स्वतः लागू हुन्छन्; big-core/small-core, NUMA node र SMT sibling group सबै एकसाथ parse हुन्छ, `LinuxTopo` र `LinuxClock` ले सिधै `Topology` र `Clock` implement गर्छन्।
- Core binding र clock छुट्टाछुट्टै: `pin_current` ले affinity mask र memory policy सेट गर्छ, `confine_current` ले thread लाई एक समूह CPU मा सीमित गर्छ र scheduling flexibility राख्छ, `pin_verify` ले current thread केवल target CPU मा बाँधिएको छैन भन्ने पुनः जाँच गर्छ, `mono_now_ns` ले `CLOCK_MONOTONIC` nanosecond पढ्छ।
- कर्नेल TLS ले कर्नेल ABI लाई जस्ताको तस्तै म्याप गर्छ: `TlsCryptoInfo` र तीनवटा रेकर्ड कुञ्जी संरचनाहरू `linux/tls.h` अनुसार बाइट-दर-बाइट विन्यासमा राखिन्छन्, आकार, अलाइनमेन्ट र अफसेटहरू कम्पाइल-टाइम असर्सनद्वारा प्रमाणित गरिन्छन्, र डिस्ट्रक्टरमा कुञ्जी बाइटहरू volatile लेखेर शून्य गरिन्छन्। `probe_kernel_tls` ले प्रक्रियाभित्र एकपटकको प्रोब परिणाम क्यास गर्छ; `install_ktls_stream` ले नन-स्ट्रीमिङ ह्यान्डल अस्वीकार गरेपछि `install_ktls_key` लाई हस्तान्तरण गर्छ, सफल भएपछि सकेसम्म `TLS_TX_ZEROCOPY` (कर्नेल `TLS_TX_ZEROCOPY_RO`, 5.19+) र `TLS_RX_EXPECT_NO_PAD` (6.0+) सक्रिय गर्छ; पुरानो कर्नेलले अस्वीकार गर्छ भने पनि इन्स्टलेशनमा असर पर्दैन।
- Process-level signal engine: `sigaction` handler ले lock-free generation counter बढाएर registered wakeup descriptor लेख्छ; `LinuxSignalState` ले generation अनुसार delivery लाई pending bit मा latch गर्छ, `0 -> 1` install र `1 -> 0` restore ले shared process disposition साझा गर्छ।
- एक-पथ डिरेक्टरी स्क्यान: `read_dir_bulk` ले एउटा डिरेक्टरी डिस्क्रिप्टरमा `getdents64` लाई लूप गर्छ, र प्रत्येक प्रविष्टिको मेटाडेटा पूरा गर्न त्यही डिस्क्रिप्टरमा `statx` प्रयोग गर्छ; पुरानो कर्नेलमा `fstatat` मा फर्किन्छ; ब्याच बफरहरू थ्रेड-लोकल रूपमा पुनःप्रयोग गरिन्छन् र पहिलोपटक आवंटन गर्दा मात्र शून्य गरिन्छन्। `volume_info` ले `statfs` र `FS_IOC_GETFLAGS` बाट उपलब्ध स्थान तथा केस-फोल्डिङ निर्धारण गर्छ।
- Race-free process spawn: path search, environment merge, argument encoding, inherited descriptor validation र standard stream wiring सबै `fork` पहिले पूरा हुन्छ; child process ले async-signal-safe system call मात्र प्रयोग गर्छ, `execve` विफलता close-on-exec error pipe मा फर्किन्छ र child process reap हुन्छ।
- Sealed anonymous shared memory: `shm_create` ले `memfd_create` द्वारा allocate र `F_SEAL_SHRINK` द्वारा seal गर्छ, `/dev/shm` naming conflict र crash residue टाढा राख्छ; `shm_from_raw` ले ownership handover अघि descriptor validity जाँच गर्छ।
- एकल डिस्क्रिप्टर लिसनिङ: `LinuxDirWatch` ले केवल एउटा नन-ब्लकिङ `inotify` डिस्क्रिप्टर र एउटा कर्नेल watch पहिचानकर्ता राख्छ, र इभेन्टको नाम मूल बाइटअनुसार विश्लेषण गरिन्छ; `open_pidfd` र `reap_pidfd` ले `pidfd` मार्फत उप-प्रक्रियाको समाप्ति प्रतीक्षा गर्छन्, पुराना कर्नेलमा `waitpid` मा फर्किन्छ। एउटै ह्यान्डलमा रहेका धेरै प्रतीक्षाहरू अलग-अलग दर्ज गरिन्छन्, र रद्द गर्दा केवल उक्त पटकको दर्ज गरिएको प्रतीक्षा मात्र हटाइन्छ; पोलिङ नेतृत्व हस्तान्तरण पूरा नभएसम्म, दर्ज गरिएको टोकनअनुसार अधिकार अर्को सक्रिय प्रतीक्षाकर्तालाई हस्तान्तरण गरिन्छ।

## Feature Gate

| Feature नाम    | सह-सक्रिय        | नयाँ क्षमता                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| डिफल्ट खाली फीचर | छैन              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) र `topo` मोड्युल (टोपोलोजी, कोर बाइन्डिङ, `parse_cpu_list`, मोनोटोनिक क्लक) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | छैन               | `ktls` मोड्युल: `SOL_TLS`, `TCP_ULP`, `TLS_*` स्थिराङ्कहरू, रेकर्ड कुञ्जी संरचना, `probe_kernel_tls`, `install_ktls_stream` र `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` र पुनः निर्यात गरिएको `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

गैर-Linux लक्ष्यहरूमा कुनै पनि मोड्युल कम्पाइल गरिँदैन, तैपनि crate सामान्य रूपमा बिल्ड हुन्छ, जसले सम्पूर्ण वर्कस्पेसको स्लाइस जाँच गर्न सजिलो बनाउँछ।

## File Layout

- `src/lib.rs`: module organization र feature gate।
- `src/topo.rs`: एफिनिटी मास्क, sysfs का ठूला–साना कोर र NUMA विश्लेषण, कोरसँग बाँध्ने कार्य, एकै पासमा शून्य अलोकन गर्ने `parse_cpu_list`, वर्तमान CPU, `LinuxTopo`, `LinuxClock` र `mono_now_ns`।
- `src/eventfd.rs`: दुई Linux backend साझा गर्ने wakeup counter creation र drain।
- `src/volume.rs`: volume block geometry र case-folding detection, bulk directory scan र mount snapshot साझा गर्छ।
- `src/ktls.rs`: कर्नेल TLS स्थिराङ्कहरू, रेकर्ड कुञ्जी संरचना, `probe_kernel_tls`, `install_ktls_stream` र `install_ktls_key` (`ktls` विशेषता)।
- `src/signal.rs`: `sigaction` handler, wakeup descriptor slot, process-level registry र signal handle (`signal` feature)।
- `src/fs_bulk.rs`: `getdents64` bulk scan र `statx` metadata (`fs` feature)।
- `src/proc.rs`: race-free `fork`/`execve` spawn, descriptor whitelist र signal delivery (`proc` feature)।
- `src/shm.rs`: `memfd` sealed shared memory को allocation, import र mapping (`shm` feature)।
- `src/watch.rs`: `inotify` डाइरेक्टरी निगरानी, `pidfd` प्रोसेस एक्जिट प्रतीक्षा र कच्चा डिस्क्रिप्टर पोलिङ मास्क (`watch` फिचर); `drive_dir_watch`, `wait_proc_exit` र `wait_raw_fd` ले दुई Linux ब्याकएन्डका बाँकी प्रतीक्षा प्रवाह भिन्नताहरूलाई एकत्र गर्छन्।
- `src/mount.rs`: `/proc/self/mountinfo` को स्न्यापशट, क्रमबद्ध अन्तर र `LinuxMountWatch` माउन्ट निगरानी (`watch` विशेषता)।

## Usage र Interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // केवल kernel affinity mask ले अनुमति गर्ने logical core फर्काउँछ, container cpuset र taskset स्वतः लागू हुन्छ।
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Current thread बाँध्छ, र read-back verify गर्छ।
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotonous nanosecond clock, origin स्वतन्त्र, केवल समान clock को reading सँग तुलना गर्न सकिन्छ।
  let _now = mono_now_ns();
  Ok(())
}
```

### Topolojī र Clock

`probe_cpu_li` ले अनुमति भएका logical core फर्काउँछ; `LinuxTopo` र `LinuxClock` ले क्रमशः `Topology` र `Clock` implement गर्छन्। `pin_current` ले thread बाँध्छ, `confine_current` ले thread लाई एक समूह core मा सीमित गर्छ र scheduling flexibility राख्छ, `pin_verify` ले read-back verify गर्छ।

### Kernel TLS

`TlsCryptoInfo` र पठन–प्रेषण रेकर्ड कुञ्जीहरू `linux/tls.h` को लेआउटअनुसार हुन्छन्, `probe_kernel_tls` ले एकपटकको पत्ता लगाउने परिणाम क्यास गर्छ, `install_ktls_stream` ले पहिले स्ट्रिम ह्यान्डल जाँच गर्छ र त्यसपछि `install_ktls_key` ले सोकेटमा कुञ्जी स्थापना गर्छ।

### Directory र Process Monitoring

`LinuxDirWatch::open` ले `inotify` लिसनिङ सिर्जना गर्छ, `drain_event_li` ले इभेन्टलाई मूल बाइटअनुसार विश्लेषण गर्छ; `open_pidfd` र `reap_pidfd` ले उप-प्रक्रियाको समाप्ति प्रतीक्षा गर्छन्, पुराना कर्नेलमा `waitpid` मा फर्किन्छ। साझा डिस्क्रिप्टरको पोलिङ गरिरहेको ह्यान्डल बन्द गर्दा जागृति प्राप्त हुन्छ र बन्द अवस्था फर्काइन्छ; कर्नेल लिसनिङ हटाउने कार्य कुनै पनि जागृति कलब्याकभन्दा पहिले हुन्छ, र कलब्याकमा उही पथको लिसनिङ पुनः खोल्दा त्यो प्रभावकारी रहन्छ।

### Shared Memory

`shm_create` ले `memfd_create` द्वारा allocate र `F_SEAL_SHRINK` द्वारा seal गर्छ, `shm_from_raw` ले descriptor handover अघि validity verify गर्छ।

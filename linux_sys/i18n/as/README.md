# hio_linux_sys

hio ৰাণটাইমৰ Linux-নিৰ্দিষ্ট ছিষ্টেম প্ৰিমিটিভ ভেট, `io_uring` কমপ্লেশন-বেণ্ডেণ্ড আৰু `epoll` ৰেডি-বেণ্ডেণ্ড দুটাৰে মিলি ব্যৱহাৰ কৰা হয়: টপ'ল'জি প্ৰ'বছিং, ম'ন'টনিক ঘড়ী, কেৰ্ণেল TLS, ডিৰেক্টৰিৰ বালক কান, প্ৰ'ছেছ স্প'নিং, অজ্ঞাত শেৰড মেমেৰি, ছিগনাল ইঞ্জিন, আৰু `inotify` আৰু `pidfd`-প্ৰতিষ্ঠিত ফাইল আৰু প্ৰ'ছেছ ৱাচিং।

দুটা Linux বেণ্ডেণ্ডৰ সম্পূৰ্ণ কৰাৰ পদ্ধতি বেলেগ, কিন্তু তলতৰ ছিষ্টেম কল প্ৰায় একে। এই প্ৰিমিটিভসমূহ এটা ঠাইলৈ কেন্দ্ৰীভূত কৰিলে, বেণ্ডেণ্ডত কেৱল ইভেণ্ট লুপ আৰু চত্ৰ বান্ডিং ৰৈ থাকে, কেৰ্ণেলৰ পাৰ্থক্য `cfg` আৰু ফীচাৰ গেটৰে প্ৰকাশ কৰা হয়।

## মূল বৈশিষ্ট্য

- টপ'ল'জি এয়ােবাৰ পঢ়ি শেষ: `probe_cpu_li`-এ কেৱল কেৰ্ণেলৰ পৰা ঘোষণা কৰা এফিনিটি ম'ছক আৰু sysfs গুণ বঢ়াই, ক'ন্টেৰ cpuset আৰু `taskset` সীমা স্বাভাৱিকভাৱে প্ৰকৃত হয়; ডাঙৰ-সৰু কোৰ, NUMA ন'ড আৰু SMT একে-কোৰ গোট একেলগে বিশ্লেষণ কৰা হয়, `LinuxTopo` আৰু `LinuxClock`-এ পোনপটীয়াকৈ `Topology` আৰু `Clock` প্ৰকৃত কৰে।
- কোৰ বান্ডিং আৰু ঘড়ী পৃথক: `pin_current`-এ এফিনিটি ম'ছক আৰু মেমেৰি পলিচি স'হাৰে, `confine_current`-এ থ্ৰেড এটা কোৰ গোটত সীমিত কৰি ছিডিউলিঙৰ ল'ৱৰ'সি ৰাখে, `pin_verify`-এ বৰ্তমান থ্ৰেডটোকে কেৱল লক্ষ্য CPU-ত বান্ডিত আছে নে নাই পুনৰ পৰীক্ষা কৰে, `mono_now_ns`-এ `CLOCK_MONOTONIC` নেন'ছেকেণ্ড পঢ়ে।
- কাৰ্নেল TLS-ক কাৰ্নেল ABI-ত হুবহু মেপ কৰা হয়: `TlsCryptoInfo` আৰু তিনিটা ৰেকৰ্ড কী গঠন `linux/tls.h` অনুসৰি বাইট-দৰে বিন্যস্ত কৰা হয়; আকাৰ, অলাইনমেণ্ট আৰু অফছেট কম্পাইল-সময়ৰ এছাৰ্শনে যাচাই কৰে, আৰু ডিষ্ট্ৰাক্টৰত কীৰ বাইটসমূহ `volatile` ৰাইটেৰে শূন্য কৰি দিয়া হয়। `probe_kernel_tls`-এ প্ৰক্ৰিয়াৰ ভিতৰত অন্বেষণৰ ফলাফল এবাৰ কেছ কৰে; `install_ktls_stream`-এ অ-ষ্ট্ৰীম হেণ্ডল প্ৰত্যাখ্যান কৰি `install_ktls_key`-লৈ পাঠায়, সফল হ’লে সৰ্বোচ্চ চেষ্টা কৰি `TLS_TX_ZEROCOPY` (কাৰ্নেল `TLS_TX_ZEROCOPY_RO`, 5.19+) আৰু `TLS_RX_EXPECT_NO_PAD` (6.0+) সক্ৰিয় কৰে; পুৰণি কাৰ্নেলে প্ৰত্যাখ্যান কৰিলেও ইনষ্টলেচনত প্ৰভাৱ নপৰে।
- প্ৰ'ছেছ-পৰ্যায়ৰ ছিগনাল ইঞ্জিন: `sigaction` হেণ্ডলাৰে কেৱল lock-বিহীন generation count বৃদ্ধি কৰে আৰু registered হৈ থকা wake-up descriptor-ত লিখে; `LinuxSignalState`-এ generation মতে dispatch latch pending bit-ত ৰাখে, `0 -> 1` ইনষ্টল আৰু `1 -> 0` ৰিষ্ট'ৰ এটাই প্ৰ'ছেছ হেণ্ডলিং ভাগ কৰে।
- একেবাৰীয়া ডাইৰেক্টৰী স্কেন: `read_dir_bulk`-এ এটা ডাইৰেক্টৰী ডেস্ক্ৰিপ্টৰত `getdents64` লুপ কৰে; প্ৰতিটো এণ্ট্ৰিৰ মেটাডেটা একে ডেস্ক্ৰিপ্টৰৰ `statx`-ৰে পূৰণ কৰে, পুৰণি কাৰ্নেলত `fstatat`-লৈ ৰ’বেক কৰে; বেচ বাফাৰ থ্ৰেড-ল’কেলভাৱে পুনৰ ব্যৱহাৰ কৰা হয়, কেৱল প্ৰথমবাৰ এল’কেট কৰি শূন্য কৰা হয়। `volume_info`-এ `statfs` আৰু `FS_IOC_GETFLAGS`-ৰ সহায়ত ষ্ট’ৰেজ আৰু কেছ-ফ’ল্ডিং নিৰ্ণয় কৰে।
- Race-বিহীন প্ৰ'ছেছ স্প'নিং: path সন্ধান, environment merge, argument encoding, inherited descriptor ৰ পৰীক্ষা আৰু standard stream wiring `fork`-ৰ আগতেই সমাপ্ত; চ'ড-প্ৰ'ছেছেছে কেৱল async-signal-safe ছিষ্টেম কল ব্যৱহাৰ কৰে, `execve` বিজয়া হ'লে close-on-exec error pipeline-ৰে প্ৰায়ে পঠিয়াই চ'ড-প্ৰ'ছেছ reclaim কৰা হয়।
- মোহা অজ্ঞাত শেৰড মেমেৰি: `shm_create`-এ `memfd_create`-ৰে বণ্টন কৰি `F_SEAL_SHRINK`-ৰে মোহা কৰে, `/dev/shm` naming conflict আৰু crash residue সঁৰাৰ কৰে; `shm_from_raw`-এ ownership গ্ৰহণৰ আগতে descriptor validity প্ৰ'বছ কৰে।
- একক ডেস্ক্ৰিপ্টৰ লিষ্টেনিং: `LinuxDirWatch`-এ মাত্ৰ এটা নন-ব্লকিং `inotify` ডেস্ক্ৰিপ্টৰ আৰু এটা কাৰ্নেল watch চিহ্ন ৰাখে; ইভেণ্টৰ নাম মূল বাইট অনুসৰি বিশ্লেষণ কৰা হয়; `open_pidfd` আৰু `reap_pidfd`-এ `pidfd` ব্যৱহাৰ কৰি উপ-প্ৰক্ৰিয়াৰ সমাপ্তি অপেক্ষা কৰে, পুৰণি কাৰ্নেলত `waitpid`-লৈ ৰিটাৰ্ন কৰে। একে হেণ্ডলত থকা একাধিক অপেক্ষা পৃথকে পৃথকে পঞ্জীয়ন কৰা হয়; বাতিল কৰিলে কেৱল এইবাৰৰ পঞ্জীয়নটোহে বাতিল হয়; পোলিং নেতৃত্ব হস্তান্তৰ সম্পূৰ্ণ নোহোৱালৈকে, পঞ্জীয়ন টোকেন অনুসৰি পৰৱৰ্তী জীৱিত অপেক্ষাকাৰীলৈ হস্তান্তৰ কৰা হয়।

## ফীচাৰ গেটিং

| ফীচাৰ নাম    | সংযুক্ত চালু         | নৱ বৈশিষ্ট্য                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| ডিফ’ল্ট খালী বৈশিষ্ট্য | নাই              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) আৰু `topo` মডিউল (টপ’লজি, ক’ৰ-বাইণ্ডিং, `parse_cpu_list`, মন’টনিক ক্লক) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | নাই               | `ktls` মডিউল: `SOL_TLS`, `TCP_ULP`, `TLS_*` কনষ্টেণ্ট, ৰেকৰ্ড কী গঠন, `probe_kernel_tls`, `install_ktls_stream` আৰু `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` আৰু পুনঃৰপ্তানি কৰা `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

অ-Linux লক্ষ্যত কোনো মডিউল কম্পাইল কৰা নহয়; তথাপিও crate-টো স্বাভাৱিকভাৱে বিল্ড হয়, যাৰ ফলত সমগ্ৰ ৱৰ্কস্পেচৰ চেকিং স্লাইচ কৰা সহজ হয়।

## ফাইল ৰূপৰাং

- `src/lib.rs`: ম'ডুল সজোৱা আৰু ফীচাৰ গেটিং।
- `src/topo.rs`: এফিনিটি মাস্ক, sysfs-ৰ ডাঙৰ-সৰু ক’ৰ আৰু NUMA পাৰ্সিং, ক’ৰ-বাইণ্ডিং, একেবাৰীয়া শূন্য-এল’কেচনৰ `parse_cpu_list`, বৰ্তমানৰ CPU, `LinuxTopo`, `LinuxClock` আৰু `mono_now_ns`।
- `src/eventfd.rs`: দুটা Linux বেণ্ডেণ্ডে মিলি ব্যৱহাৰ কৰা wake-up counter সৃষ্টি আৰু drain।
- `src/volume.rs`: ভ'লিউম ব্ল'ক জ্যামিতিক আৰু case-folding প্ৰ'বছা, বালক ডিৰেক্টৰি কান আৰু mount snapshot-ৰ বাবে ব্যৱহাৰ।
- `src/ktls.rs`: কাৰ্নেল TLS কনষ্টেণ্ট, ৰেকৰ্ড কী ষ্ট্ৰাক্ট, `probe_kernel_tls`, `install_ktls_stream` আৰু `install_ktls_key` (`ktls` বৈশিষ্ট্য)।
- `src/signal.rs`: `sigaction` হেণ্ডলাৰ, wake-up descriptor slot, প্ৰ'ছেছ-পৰ্যায়ৰ registry আৰু ছিগনাল handle (`signal` ফীচাৰ)।
- `src/fs_bulk.rs`: `getdents64` বালক কান আৰু `statx` মেটাডাটা (`fs` ফীচাৰ)।
- `src/proc.rs`: race-বিহীন `fork`/`execve` স্প'নিং, descriptor whitelist আৰু ছিগনাল dispatch (`proc` ফীচাৰ)।
- `src/shm.rs`: `memfd` মোহা শেৰড মেমেৰিৰ বণ্টন, import আৰু mapping (`shm` ফীচাৰ)।
- `src/watch.rs`: `inotify` ডাইৰেক্টৰী মনিটৰিং, `pidfd` প্ৰচেছ এক্সিটৰ বাবে অপেক্ষা আৰু কাঁচা ডেস্ক্ৰিপ্টৰ পলিং মাস্ক (`watch` বৈশিষ্ট্য); `drive_dir_watch`, `wait_proc_exit` আৰু `wait_raw_fd`-এ দুটা Linux বেকএণ্ডৰ মাজত বাকী থকা প্ৰতীক্ষা প্ৰবাহৰ পাৰ্থক্যবোৰ একত্ৰিত কৰে।
- `src/mount.rs`: `/proc/self/mountinfo`-ৰ স্নেপশট, ক্ৰমবদ্ধ ডিফাৰেন্স আৰু `LinuxMountWatch` মাউণ্ট লিছেনিং (`watch` বৈশিষ্ট্য)।

## ব্যৱহাৰ আৰু ইণ্টাৰফেছ

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // কেৱল কেৰ্ণেল এফিনিটি ম'ছকে অনুমতি দিয়া logical core ঘূৰাই আনে, ক'ন্টেৰ cpuset আৰু taskset স্বাভাৱিকভাৱে প্ৰকৃত হয়।
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // বৰ্তমান থ্ৰেড বান্ড কৰি, পঢ়ি-শেষ পৰীক্ষা কৰে।
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // ম'ন'টনিক নেন'ছেকেণ্ড ঘড়ী, প্ৰ'থম বিন্দু যিকোনো, একেই ঘড়ীৰ পঢ়িলৰ সৈতেহে তুলনা কৰিব পাৰি।
  let _now = mono_now_ns();
  Ok(())
}
```

### টপ'ল'জি আৰু ঘড়ী

`probe_cpu_li`-এ অনুমতি দিয়া logical core ঘূৰাই আনে; `LinuxTopo` আৰু `LinuxClock`-এ ক্ৰমে `Topology` আৰু `Clock` প্ৰকৃত কৰে। `pin_current`-এ থ্ৰেড বান্ড কৰে, `confine_current`-এ থ্ৰেড এটা কোৰ গোটত সীমিত কৰি ছিডিউলিঙৰ ল'ৱৰ'সি ৰাখে, `pin_verify`-এ পঢ়ি-শেষ পৰীক্ষা কৰে।

### কেৰ্ণেল TLS

`TlsCryptoInfo` আৰু ইনবাউণ্ড/আউটবাউণ্ড ৰেকৰ্ড কীসমূহ `linux/tls.h` অনুসৰি বিন্যস্ত; `probe_kernel_tls`-এ অন্বেষণৰ ফলাফল এবাৰ কেছ কৰে, `install_ktls_stream`-এ প্ৰথমে ষ্ট্ৰীম হেণ্ডল যাচাই কৰে, তাৰ পিছত `install_ktls_key`-এ ছকেটত কী ইনষ্টল কৰে।

### ডিৰেক্টৰি আৰু প্ৰ'ছেছ ৱাচিং

`LinuxDirWatch::open`-এ `inotify` লিষ্টেনিং সৃষ্টি কৰে, `drain_event_li`-এ মূল বাইট অনুসৰি ইভেণ্ট বিশ্লেষণ কৰে; `open_pidfd` আৰু `reap_pidfd`-এ উপ-প্ৰক্ৰিয়াৰ সমাপ্তি অপেক্ষা কৰে, পুৰণি কাৰ্নেলত `waitpid`-লৈ ৰিটাৰ্ন কৰে। শ্বেয়াৰ কৰা ডেস্ক্ৰিপ্টৰ পোলিং কৰি থকা হেণ্ডল বন্ধ কৰা হ'লে জাগ্ৰতকৰণ পোৱা যায় আৰু বন্ধ অৱস্থা ঘূৰাই দিয়া হয়; কাৰ্নেল লিষ্টেনিং অঞ্জৰন কৰাটো যিকোনো জাগ্ৰতকৰণ কলবেকৰ আগতে সম্পন্ন হয়, কলবেকত একে পাথৰ লিষ্টেনিং পুনৰ খুলিলে সেয়া বৈধ হৈ থাকে।

### শেৰড মেমেৰি

`shm_create`-এ `memfd_create`-ৰে বণ্টন কৰি `F_SEAL_SHRINK`-ৰে মোহা কৰে, `shm_from_raw`-এ descriptor গ্ৰহণৰ আগতে validity পৰীক্ষা কৰে।

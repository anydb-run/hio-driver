# hio_linux

hio ৰাণ'তাইমৰ Linux পশীন, একেলগে `io_uring` সম্পূৰ্ণতা-ভিত্তিক ইভেণ্ট চক্ৰ আৰু `epoll` প্ৰস্তুতি-ভিত্তিক ইভেণ্ট চক্ৰ আগবঢ়ায়, আৰু একক-কোৰ প্ৰতিষ্ঠা চক্ৰলৈ টপ'ল'জি প্ৰ'ব'ন, ক্ৰছ-থ্ৰেড জাগোৱা, স্থিৰ ফাইল ছ্ল'ট, TCP, ক'ৰ্নেল TLS, UDP এক্স-ব'চ প্ৰ'চাৰ আৰু ছেগমেণ্ট এগ্ৰিগেশ্যন, Unix ড'মেইন স'কেট আৰু ফাইল অ-চিঙ্ক প্ৰ'মিটি আগবঢ়ায়।

প্ৰতিটো ৰিলিজ পৰিৱেশৰ ভিত্তিত স্বয়ংক্ৰিয়ভাৱে পশীন বাছনি কৰে: নতুন ক'ৰ্নেলত `io_uring` চলায়, পুৰণি ক'ৰ্নেল বা সীমিত কনটেইনাৰত `epoll` লৈ প্ৰত্যাহান কৰে। দুয়োটা চক্ৰে একেটো প্ৰকাশন ত্ৰপ বাট্যাকৰণ ভাগ কৰে, `LinuxDriver` আৰু প্ৰতিটো হেণ্ডল কম্পাইল-টাইম পশীনৰ এনুম, প্ৰট'ক'ল স্তৰত প্ৰকৃত বাট্যাকৰণৰ পৰিচয় পাব প্ৰয়োজন নহয়।

সম্পূৰ্ণতা-ভিত্তিক ক'ৰ্নেল আবেদনে ঘূৰাই দিৰ আগলৈকে বফাৰ আৰু বিৱৰণ অৱস্থা ধৰি ৰাখে, সাধাৰণ প্ৰিষ্টেম থ্ৰেড কোনও ৰিংৰ সৈতে সম্পৰ্কিত নহয়। `hio_linux` ৰিং ইনষ্টাঞ্চ, চলন্ত ছ্ল'ট আৰু বফাৰ প'ল একক ৱৰ্ক কোৰত স্থিৰ কৰি ৰাখে, কেৱল ক্ৰছ-থ'ৰেড জাগোৱা হেণ্ডল `LinuxWake` ভাগ কৰে; জাগোৱাত প্ৰথমে ভাগ-আঁৰা এটমিক জাগ্ৰত চিহ্নৰ দিশে যায়, একে প্ৰ'চেছৰ ৱৰ্ক কোৰে সম্বাৰেশ্যলভাৱে বাৰ্তা ৰিংৰ মাজেৰে সম্পূৰ্ণতা ইভেণ্ট প্ৰেৰণ কৰিব পাৰে।

## মূল বৈশিষ্ট্য

- দুয়োটা পশীন স্বয়ংক্ৰিয় উপযোগী: `LinuxBackend` ৰে স্বয়ংক্ৰিয়, চকি ৰাখি থকা `io_uring` আৰু চকি ৰাখি থকা `epoll` ৰ মাজত পৃথকীকৰণ কৰে; স্বয়ংক্ৰিয় পদ্ধতিয়ে প্ৰ'ব'নৰ সিদ্ধান্ত প্ৰ'চেছ-স্তৰৰ ত্ৰি-অৱস্থা ক্যাছত (অজ্ঞাত, উপলব্ধ, অউপলব্ধ) সংৰক্ষিত কৰে। অজ্ঞাত অৱস্থাত প্ৰথমে `io_uring_disabled` চাওক, তাৰপিছত প্ৰকৃত ৰিং সৃষ্টি কৰক, সফল হ'লে উপলব্ধ চিহ্নিত কৰক, ক্ষমতা অসমৰ্থনাৰ ক্ষেত্ৰত অউপলব্ধ চিহ্নিত কৰক; উপলব্ধ অৱস্থাত প্ৰত্যক্ষভাৱে ৰিং সৃষ্টি কৰক, চলা-সময়ত নিষিদ্ধ হ'লে অউপলব্ধ চিহ্নিত কৰক; অউপলব্ধ অৱস্থাত প্ৰত্যক্ষভাৱে `epoll` ৰ দাওঁ। তাৎকালিক সংস্থান ঘাটনিতে কেৱল প্ৰত্যাহান কৰে, ক্যাছ সলনি নকৰে।
- ব্যৰ্থতাত প্ৰত্যাহান: `io_uring_setup` ৰে `ENOSYS`, `EPERM`, `EACCES` বা `EINVAL` ঘূৰাই দিলে স্থায়ী অউপলব্ধ হিচাপে চিহ্নিত কৰি `epoll` লৈ সলনি কৰা হয়; `io_uring_disabled=2` ব্যৱস্থাত প্ৰ'ব'ন কৰা নহয়। তাৎকালিক ঘাটনিৰ পৰিৱৰ্তে আন ত্ৰুটিবোৰক পৰিপূৰ্ণভাৱে ওপৰলৈ পঠিয়াই দিয়া হয় আৰু ক্যাছ নকৰা হয়।
- হেণ্ডল পশীন-সংযোগী প্ৰতিষ্ঠা ত্ৰুটি: `epoll` চক্ৰৰ স'কেট বা ফাইল `io_uring` ড্ৰাইভাৰক দিলে `InvalidInput` পোৱা যায়, সেই চক্ৰৰ অনুকলনৰ বিৱৰক স্পৰ্শ নকৰা হয়।
- শূন্য-এন'ক্যাপচুলেশ্বন কোৰ ইণ্টাফেছ: ছ'বমিট কোৱিউ আইটেম, কমপ্লিচন কোৱিউ আইটেম আৰু শ্বেৰড বেল হেড কোৰ ABI-ৰ প্ৰতি-বাইট মানচিত্ৰিত, কাম্পাইল-টাইম সাইজ আৰু অফচাৰ্ট চেষ্টৰে পৰীক্ষিত, তৃতীয়-পক্ষৰ এন'ক্যাপচুলেশ্বন লাইব্ৰেৰীৰ মাজেৰে নাযায়।
- ধাপে-ধাপে বৈশিষ্ট্য চুক্তি: বেল ইনিচিয়ালাইজেচনে কোৰ সংস্কৰণৰ সমৰ্থন মানসম্পৰ্কে `EINVAL` ফ'লাগত ফেৰ'ব'ক কৰে, অপাৰেচন কোড চিৰাজন আৰু বেল ডেছক্ৰিপ্টাৰ ৰেজিস্ট্ৰেশ্বন দুয়োটাই চেষ্টা কৰি সকলো সকলো সাধাৰণ পথলৈ ফেৰ'ব'ক হয়।
- মিশ্ৰিত ক্ৰছ-ক'ৰ জাগ্ৰত্ব: `LinuxWake`-ত স্ফুৰিত চিহ্ন, `eventfd` আৰু লক্ষ্য বেল ডেছক্ৰিপ্টাৰ থাকে; লক্ষ্য ক'ৰ নিদ্ৰিত নহ'লে ছিষ্টেম কল নালাগে, ক্ৰছ-কাম-ক'ৰৰ বাবে `IORING_OP_MSG_RING` শূন্য-হ'ণ্ডল পঠিয়াই প্ৰাধান্যেৰে যায়, সাধাৰণ থ্ৰেডে `eventfd`-ত ফেৰ'ব'ক কৰে।
- এচিংক্ৰোনছ বাতিল আৰু অপিত পুনৰুদ্ধাৰ: `OpFuture` ভয়ামান অৱস্থাত বৰাক কৰিলে বফাৰ মালিকানা স্ল'ট ক'ণটেক্সটলৈ হস্তান্তৰ কৰি এচিংক্ৰোনছ বাতিল পাত্ৰা কৰে, কোৰ বিলম্বিত পুনৰ্বৰ্তনৰ পিছত বফাৰ, বফাৰ বেলৰ পৰিৱৰ্তিত খণ্ড বা নতুন প্ৰাপ্ত ডেছক্ৰিপ্টাৰ মুকলি কৰে।
- একক submit-and-wait: wake polling আৰু staged submission একেটা `submit_and_wait(1, ...)` ৰে kernel-লৈ সোমায়, wait round-ই submit-ৰ বাৰু বোৰা system call দিব নালাগে
- ৰিবুজ temp buffer: short-path open আৰু সৰু scatter-gather ৰ driver-ৰ ভিতৰৰ `ScratchPool` ৰ share কৰে, path buffer আৰু `iovec` table round-ৰ সৈতে পুনৰব্যৱহাৰ হয়, idle অৱস্থাত retain cap অনুসৰি reclaim কৰা হয়
- একক slot lookup: completion event-এ একেটা `get_checked_mut` ৰে generation validate কৰি slot লয়, free হোৱা বা expired completion-সমূহ direct-কৈ discard কৰা হয়, table-ত পুনৰ search কৰা নহয়
- Synchronous destruct: `LinuxFile` আৰু `LinuxSock` ৰ মাজত একেটা `Rc<OwnedFd>` share কৰা হয়, in-flight operation-সমূহত প্ৰতিটোৰে clone থাকে; `Drop`-এ default `file_drop` / `sock_drop` ৰে calling thread-ত cancellation-safe ৰহৈ release কৰে, task-ত queue নকৰে
- Conditional idle reclaim: `has_dirty_reclaim` সলনি হ'ব slab-ত reclaimable page পোৱা, reclaim hook register হোৱা, বা staged buffer-ই retain cap অতিক্ৰম কৰিলেহ'তহে; idle loop-এ infinite-লৈ block হ'ব পাৰে spin নকৰি
- উপৰিক্ৰম বৈশিষ্ট্য স্ল'চ: `uring`, `poll` আৰু `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` প্ৰতিটো স্বাধীন গেট-ক'ম্পাইল কৰে; Linux-বিদেশী লক্ষ্যত খালী লাইব্ৰি হিচাপে ক'ম্পাইল হয়, নিশ্চিত কৰে যে ওপৰৰ ৱৰ্ক্স্পেসে ক্ৰছ-প্ল্যাটফৰ্ম পৰীক্ষা সম্পূৰ্ণ কৰিব পাৰে।
- হাৰ্ডৱেৰ আৰু পৰিৱেশ অন্বেষণ: শ্বেয়াৰ্ড টপলজি অন্বেষণে একেটা ট্ৰাভাৰ্ছলত প্ৰতিটো অনুমোদিত CPU-ৰ `cpu_capacity` পঢ়ে; ছনাপটে প্ৰত্যক্ষেই চূড়ান্ত Perf/Eff শ্ৰেণীবিভাজন দিয়ে (`/sys/devices/cpu_atom/cpus` তালিকা আৰু `cpu_capacity`-ৰ চৰম মান; দুয়োটাৰে তথ্য নাথাকিলে Perf বুলি গণ্য কৰা হয়); `tune` মডিউলে বৰ্তমান প্ৰক্ৰিয়াৰ cgroup v2-ৰ `cpu.max` (অথবা v1 `cpu,cpuacct` মাউণ্টৰ অধীনস্থ `cpu.cfs_quota_us`) পূৰ্বপুৰুষ শৃংখল অনুসৰণ কৰি CPU কোটা নিৰ্ণয় কৰে, ACPI প্লেটফৰ্মৰ পাৱাৰ লেভেল বা বেটাৰীৰ অৱস্থাৰ পৰা কম-শক্তিৰ মোড চিনাক্ত কৰে; `ProfileEnv`-ক `hio`-ৰ ৰানটাইম বিল্ডাৰে সংযোজন কৰে, ই কেৱল মৌলিক পেজ আকাৰ আৰু পূৰ্বনিৰ্ধাৰিত মানবোৰ বহন কৰে; কোটা, কম-শক্তি আৰু টপলজিৰ ছনাপট `HardwareProfile` নিৰ্ণয় কৰাৰ সময়ত গণনাত অন্তৰ্ভুক্ত কৰা হয়। `probe_eff_cpu_li`-এ একেটা অন্বেষণৰ ভিতৰতে শক্তি-দক্ষ কোৰৰ তালিকা দিয়ে, `confine_eff_cpu`-এ ব্লক কৰা worker-ক এই সমষ্টিৰ ভিতৰত সীমাবদ্ধ কৰে, `bind_local_numa`-এ প্ৰথম অনুমোদিত কোৰৰ NUMA ন'ডত `MPOL_PREFERRED` সেট কৰে; ইতিমধ্যে টপলজি ধাৰণ কৰা কলাৰে পোনপটীয়াকৈ ন'ড নিৰ্দিষ্ট কৰিবলৈ `bind_local_numa_node` ব্যৱহাৰ কৰে; কাৰ্নেলে সমৰ্থন নকৰিলে, অনুমতি অপৰ্যাপ্ত হ'লে অথবা ন'ড সীমা অতিক্ৰম কৰিলে, ব্যৰ্থ নহৈ `false` ঘূৰাই দিয়ে।
- ভাগ-আঁৰা Linux প্ৰ'মিটি: টপ'ল'জি, ঘড়ী, সংকেত ইঞ্জিন, এক্স-ব'চ ডাইৰেক্টৰী স্কেনিং, প্ৰ'চেছ প্ৰেৰণ, ভাগ-আঁৰা মেম'ৰী, ফাইল পৰিৱৰ্তন পৰিচয় আৰু ক'ৰ্নেল TLS [hio_linux_sys](https://docs.rs/hio_linux_sys) ৰে কেন্দ্ৰীভূতভাৱে বাট্যাকৰণ কৰা হয়, এই crate ৰে কেৱল চুক্তি বন্ধন আৰু পুনঃন্যায় কৰা হয়।

## বৈশিষ্ট্য গেটিং

- ডিফ'ল্ট বৈশিষ্ট্যসমূহ (`uring`, `poll`): দুয়োটা বেকএণ্ডৰ পৰা বাছনি কৰিব পাৰি
- `uring` (`hio_uring` সক্ৰিয় কৰাৰ সৈতে): `io_uring`-ৰ সম্পূৰ্ণতা-ধৰণৰ লুপ আৰু `hio_uring`-ৰ ৰ' ৰিং অপাৰেচন ক'ডৰ ধ্ৰুৱকসমূহ
- `poll` (`hio_epoll` সক্ৰিয় কৰাৰ সৈতে): `epoll`-ৰ ৰেডি-ধৰণৰ লুপ
- `net` (`hio_posix/net` আৰু দুয়োটা বেকএণ্ডৰ `net` সক্ৰিয় কৰাৰ সৈতে): দুয়োটা বেকএণ্ডৰ বাবে উমৈহতীয়া `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`; `io_uring`-ৰ স্থিৰ ফাইল-স্ল'ট তালিকা
- `tcp` (`net`, `hio_posix/tcp` আৰু দুয়োটা বেকএণ্ডৰ `tcp` সক্ৰিয় কৰাৰ সৈতে): `TcpDriver`; `io_uring`-ৰ বাফাৰ্ড ৰিংৰ জৰিয়তে পেকেট গ্ৰহণ (সহিত `ENOBUFS` পুনৰ-পূৰণ) আৰু `SEND_ZC`; `epoll`-ৰ ৰেডি-ড্ৰাইভড পঠন-প্ৰেৰণ
- `ktls` (`hio_linux_sys/ktls` সক্ৰিয় কৰাৰ সৈতে): `SOL_TLS` / `TCP_ULP` কী ইনষ্টলেচন; `tcp` একেলগে সক্ৰিয় কৰিলে `LinuxSock`-এ `AsKtlsFd` বাস্তৱায়ন কৰে; এই বৈশিষ্ট্য সক্ৰিয় হোৱাৰ পিছত `ktls_supported`-এ অন্বেষণৰ ফলাফল প্ৰতিবেদন কৰে, `install_ktls`-এ `install_ktls_stream`-ৰ জৰিয়তে পঠন-প্ৰেৰণ কী ইনষ্টল কৰে
- `udp` (`net`, `hio_posix/udp` আৰু দুয়োটা বেকএণ্ডৰ `udp` সক্ৰিয় কৰাৰ সৈতে): `UdpDriver`, গোটে গোটে পঠন-প্ৰেৰণ, `set_ttl` / `dont_frag_ok` আৰু নন-ব্লকিং বাৰ্চুৱাল-ফাষ্ট পাথ; `io_uring`-ত অতিৰিক্তভাৱে GSO/GRO সেগমেণ্টেচন আৰু একত্ৰীকৰণ
- `uds` (`net`, `hio_posix/uds` আৰু দুয়োটা বেকএণ্ডৰ `uds` সক্ৰিয় কৰাৰ সৈতে): `UdsDriver` বাস্তৱায়ন, `AF_UNIX` পাথ আৰু এবষ্ট্ৰেক্ট ছকেটৰ এছিংক্ৰনাছ কানেকচন স্থাপন-পঠন-প্ৰেৰণ
- `fs` (`hio_posix/fs`, `hio_linux_sys/fs` আৰু দুয়োটা বেকএণ্ডৰ `fs` সক্ৰিয় কৰাৰ সৈতে): `LinuxFile`, `FsDriver`-ৰ নিৰ্দিষ্ট স্থানত পঠন-লেখন, `O_DIRECT`, `fsync`/`fdatasync`, পূৰ্ব-আৱণ্টন আৰু ডাইৰেক্টৰি ব্যৱস্থাপনা
- `signal` (`hio_posix/signal`, `hio_linux_sys/signal` আৰু দুয়োটা বেকএণ্ডৰ `signal` সক্ৰিয় কৰাৰ সৈতে): `SignalDriver`, `LinuxSignal`; দুয়োটা বেকএণ্ডে `sigaction` হেণ্ডলাৰ আৰু ৱেক-আপ ডিছ্ক্ৰিপ্টৰ স্ল'ট উমৈহতীয়াকৈ ব্যৱহাৰ কৰে
- `shm` (`hio_linux_sys/shm` আৰু দুয়োটা বেকএণ্ডৰ `shm` সক্ৰিয় কৰাৰ সৈতে): `ShmDriver` আৰু `LinuxShm`
- `proc` (`hio_linux_sys/proc` আৰু দুয়োটা বেকএণ্ডৰ `proc` সক্ৰিয় কৰাৰ সৈতে): `ProcSpawnDriver`, `proc_spawn` আৰু `proc_kill`
- `tty` (`hio_posix/tty` আৰু দুয়োটা বেকএণ্ডৰ `tty` সক্ৰিয় কৰাৰ সৈতে): `TtyDriver` আৰু `PosixRawGuard`
- `watch` (`hio_linux_sys/watch` আৰু দুয়োটা বেকএণ্ডৰ `watch` সক্ৰিয় কৰাৰ সৈতে): `WatchDriver`, ডাইৰেক্টৰি নিৰীক্ষণ, প্ৰক্ৰিয়া বন্ধ হোৱাৰ অপেক্ষা, ৰ' ডিছ্ক্ৰিপ্টৰ অপেক্ষা আৰু `LinuxMountWatch` / `LinuxMountWatchHandle`

কমেও `uring` বা `poll` ৰ এটা প্ৰয়োজন, নহলে Linux লক্ষ্য ক'ম্পাইল ব্যৰ্থ হ'ব। একেলগে `fs` আৰু `tcp` খোলা হ'লে, `LinuxDriver` ৰে অতিৰিক্তভাৱে `SendFileDriver` বাট্যাকৰণ কৰে: `io_uring` ৰে পাইপ প'লৰ `splice` চলায়, `epoll` ৰে `sendfile` চলায়।

## ফাইল সজাওৱা

এই crate ৰে কেৱল পশীন বাছনি আৰু প'ৰ্টেবল হেণ্ডল স্তৰ ধৰি ৰাখিছে, দুয়োটা ইভেণ্ট চক্ৰৰ বাট্যাকৰণ প্ৰতিটোৰ নিজৰ পশীন crate ত থাকে।

- `src/lib.rs`: ম'ডুলাৰ সংগঠন, বৈশিষ্ট্য গেটিং আৰু ক্ৰেট মূল প্ৰকাশ প্ৰকাশ।
- `src/tune.rs`: P/E কোৰ প্ৰকাৰ আৰু শক্তি-দক্ষ কোৰ তালিকা, cgroup CPU কোটা, নিম্ন-শক্তি অৱস্থা আৰু NUMA স্থানীয় বন্ধন প্ৰ'ব'ন।
- `src/select/mod.rs`: `LinuxBackend` বাছনি, একবাৰীয়া অন্বেষণ, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` আৰু বিভিন্ন হেণ্ডল এনুমৰ কন্ট্ৰেক্ট ফৰৱাৰ্ডিং; `forward!`, `forward_pair!`, `forward_async_triple!` আদি ঘোষণামূলক মেক্ৰ'সমূহে ভেৰিয়েণ্ট অনুসৰি ফৰৱাৰ্ডিং বাস্তৱায়ন উৎপন্ন কৰে।
- `src/select/cache.rs`: প্ৰক্ৰিয়া-স্তৰীয় `io_uring` উপলব্ধতাৰ তিনি-অৱস্থাৰ কেছ (অজ্ঞাত, উপলব্ধ, অনুপলব্ধ); প্ৰতিটো ৱৰ্ক কোৰে একেটা অন্বেষণৰ ফলাফল উমৈহতীয়াকৈ ব্যৱহাৰ কৰে।
- `src/select/fut.rs`: বেকএণ্ড অনুসৰি পোনপটীয়াকৈ future প্ৰেৰণ কৰে, কোনো অতিৰিক্ত ক'ৰুটিন স্তৰ নথাকে; ফলত আৰু এবাৰ প'লিং আৰু পুনৰাবৃত্তি হোৱা ষ্টেট মেচিনৰ প্ৰয়োজন নপৰে।
- `src/select/net.rs`: দুয়োটা বেকএণ্ডৰ বাবে উমৈহতীয়া `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw`, আৰু `LinuxSock`-ৰ `AsKtlsFd` বুটাম ইনষ্টলেচন।
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: প্ৰতিটো ড্ৰাইভাৰ চুক্তিক বৰ্তমান পশীনৰ মতে `io_uring` বা `epoll` লৈ পূৰ্বপ্ৰেৰণ কৰা।
- টপলজি, ঘড়ী, সংকেত ইঞ্জিন, বাচালীয় ডাইৰেক্টৰী স্কেনিং, প্ৰক্ৰিয়া উৎপত্তি, শ্বেয়াৰ্ড মেমৰী, ফাইল নিৰীক্ষণ আৰু কাৰ্নেল TLS hio_linux_sys-এ বাস্তৱায়িত কৰে; crate ৰুটে কেৱল `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` আৰু kTLS ইণ্টাৰফেচ পুনঃৰপ্তানি কৰে।
- `io_uring` সম্পূৰ্ণতা-ভিত্তিক বাট্যাকৰণ (ক'ৰ্নেল ABI, ৰিং, বাতিল, জাগোৱা, স'কেট, বফাৰ ৰিং আৰু ফাইল প্ৰ'মিটি) [hio_uring](https://docs.rs/hio_uring) ত থাকে।
- `epoll` প্ৰস্তুতি-ভিত্তিক বাট্যাকৰণ [hio_epoll](https://docs.rs/hio_epoll) ত থাকে।
- `examples/wake_cancel.rs`: ক্ৰছ-থ্ৰেড জাগ্ৰত্ব, এচিংক্ৰোনছ খালী কৰণ আৰু টাইম-আউট বফাৰ পুনৰুদ্ধাৰ প্ৰদৰ্শন।

## ব্যৱহাৰ আৰু ইণ্টাফেছ

তলত প্ৰদত্ত সম্পূৰ্ণ চলাব পৰা উদাহৰণ `examples/wake_cancel.rs`-ৰ সৈতে মিলে:

```rust
//! এটা Linux ইভেণ্ট চক্ৰত সংযোজিত জাগোৱা, অ-চিঙ্ক খালী অপাৰেশ্যন আৰু সময়-সীমা বফাৰ পুনৰুদ্ধাৰ।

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

  /// io_uring লুপ।
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// প্ৰদৰ্শন চলাওক।
  pub fn run() -> io::Result<()> {
    // প্ৰকৃত খালী অপাৰেশ্যন আৰু সময়-সীমা ছ্ল'ট কেৱল সম্পূৰ্ণতা-ভিত্তিক পশীনত আছে।
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // সাধাৰণ প্ৰিষ্টেম থ্ৰেডে ৰিং ধৰি নৰাখে, সেয়ে কেৱল ইভেণ্ট গণনা বৃদ্ধি কৰিব পাৰে।
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // অ-চিঙ্ক খালী অপাৰেশ্যন একেটা চক্ৰৰ জৰিয়তে সম্পূৰ্ণ হয়।
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // সময়-সীমাই বফাৰ সজীৱ ৰাখে, সময়-সীমাৰ পিছত প্ৰকৃততে পুনৰুদ্ধাৰ কৰা হয়।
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

### পশীন বাছনি

- `LinuxBackend::Auto` ৰ প্ৰাথমিক স্বয়ংক্ৰিয় প্ৰ'ব'ন: পৰিৱেশ চলক `HIO_LINUX_BACKEND` অগ্ৰাধিকাৰ, তাৰপিছত `/proc/sys/kernel/io_uring_disabled` পঢ়া, শেষত এটা প্ৰকৃত `io_uring_setup` পৰীক্ষা কৰা; সফলভাৱে নিৰ্মিত ৰিং প্ৰত্যক্ষভাৱে ব্যৱহাৰ কৰা হয়, প্ৰ'ব'ন ৰিং নুখোলা হয়।
- `HIO_LINUX_BACKEND` ৰ `auto`, `uring`, `io_uring`, `epoll` আৰু `poll` গ্ৰহণ কৰা হয়, আন মানৰ `InvalidInput` ঘূৰাই দিয়া হয়।
- `LinuxDriver::with_backend` ৰে প্ৰকৃতভাৱে পশীন চকি ৰাখিব পাৰি; ক'ম্পাইল নকৰা পশীনে `Unsupported` ঘূৰাই দিয়ে।
- `LinuxDriver::backend` ৰে প্ৰকৃততে ব্যৱহৃত `IoUring` বা `Epoll` ঘূৰাই দিয়ে।
- `LinuxPlatform::new_driver` ৰ `LinuxDriver::new` ৰ সৈতে সমতুল্য, স্বয়ংক্ৰিয় পদ্ধতি ব্যৱহাৰ কৰে।

### প্ৰাথমিক ড্ৰাইভাৰ আৰু ক্ৰছ-ক'ৰ জাগ্ৰত্ব

- `LinuxPlatform`-এ `Platform` অৱয়ৱ কৰে, `new_driver`-ৰে বৰ্তমান থ্ৰেডলৈ বন্ধ `Rc<LinuxDriver>` আৰু থ্ৰেড-আন্‌ৰ স্থানান্তৰযোগ্য `LinuxWake` সৃষ্টি কৰে।
- `LinuxDriver`-এ `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) বাস্তৱায়িত কৰে আৰু `cfg`, `live_slot_cnt`, `as_uring` তথা `as_epoll` প্ৰদান কৰে। সম্পূৰ্ণতা-ধৰণৰ পদ্ধতিসমূহ আৰু ৰিং নিৰীক্ষণ পদ্ধতিসমূহ (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) নিৰ্দিষ্ট লুপৰ অন্তৰ্গত; `as_uring()`-ৰ জৰিয়তে `UringDriver` পোৱাৰ পাছত সেইবোৰ কল কৰা হয়।
- `LinuxWake` ৰে `RemoteWake` বাট্যাকৰণ কৰে, `wake` সাধাৰণ থ্ৰেডৰ বাবে, `wake_from_core` ৰে প্ৰেৰক থ্ৰেডে ড্ৰাইভাৰ ধৰি ৰখা আৰু দুয়োপাকৈ `io_uring` হ'লে বাৰ্তা ৰিং পোনপটীয়া প্ৰেৰণ অগ্ৰাধিকাৰত চলায়, নহ'লে `eventfd` লৈ প্ৰত্যাহান কৰে।

### ট'প'ল'জী চিৰাজন আৰু ঘড়ী

- `LinuxTopo`-এ `Topology` অৱয়ৱ কৰে, ছিষ্টেম CPU, NUMA ন'ড, হাইপাৰ-থ্ৰেডিং গ্ৰুপ আৰু cpuset/cgroup সীমা পঢ়ি ক'ৰ ঐকীয়তা বন্ধ কৰে।
- `LinuxClock`-এ `Clock` অৱয়ৱ কৰে, `mono_now_ns` এককালীন নান'ছেকেণ্ড টাইমষ্টাম ঘূৰাই দিয়ে।
- `platform::IS_NATIVE`-ে বৰ্তমান বিল্ড Linux প্লেটফ'ৰ্মৰ বাবে নে নহয় তা সূচায়।

### সাধাৰণ চকিট আৰু নিৰ্ধিত ফাইল টেবিল

`net` বৈশিষ্ট্য চলাব লাগিব।

- `UnboundSock` ৰে প্ৰকৃত ইভেণ্ট চক্ৰত সংযুক্ত নকৰা প্ৰকৃত স'কেট বিৱৰকৰ এংকাপ্সুলেশ্যন কৰে (`AsRawFd` আৰু `AsFd` বাট্যাকৰণ, `domain` / `sock_type` ৰে প্ৰ'ট'ক'ল পৰিবাৰ আৰু প্ৰকাৰ চোৱা যায়), `sock_adopt` ৰ জৰিয়তে লক্ষ্য কোৰলৈ পৰিৱৰ্তন কৰিব পাৰি।
- `LinuxSock` `io_uring` বা `epoll` ভ্যাপ্তিৰে গঠিত, `raw_fd`, `domain`, `sock_type` আৰু `detach_fd` আগবঢ়ায়; `io_uring` ভ্যাপ্তিৰে স্থিৰ ফাইল ছ্ল'ট ইণ্ডেক্স `fixed_idx` থাকে, মালিকানা বিলয়ৰ লগতে স্বয়ংক্ৰিয়ভাৱে ছ্ল'ট অৱতীৰ্ণ আৰু বিৱৰক বন্ধ কৰে।
- `LinuxBufPool`, `LinuxManagedBuf` আৰু `LinuxManagedBufRaw`-এ পৃষ্ঠা-এৰিনা অনুসৰি পৰিচালিত গ্ৰহণ বাফাৰ প্ৰদান কৰে; ইহঁতে `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` নিৰীক্ষণ কৰিব পাৰে, লগতে পোনপটীয়াকৈ `alloc` কৰি এটা বাফাৰ ভাড়াত ল'ব পাৰে (ফলত `IoResult` ঘূৰি আহে); একেলগে `tcp` সক্ৰিয় কৰিলে `io_uring` সংস্কৰণত অতিৰিক্তভাৱে `pbuf_active`, `pbuf_inc` আৰু `enobuf_cnt` থাকে, এই তিনিটা নিৰীক্ষণ `epoll`-ৰ পুলত `None` ঘূৰাই দিয়ে (ৰেডি-ধৰণৰ বেকএণ্ডত provided buffer ring নাথাকে), সম্পূৰ্ণতা-ধৰণৰ পুলে সদায় নিৰ্দিষ্ট মান ঘূৰাই দিয়ে; `epoll` সংস্কৰণে কাৰ্নেলৰ বাইট-ইংগিত অনুসৰি প্ৰয়োজনমতে বাফাৰ ভাড়াত লয়।
- `LinuxDriver` ৰ দুয়োটা পশীনে `NetDriver` বাট্যাকৰণ কৰে (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, প্ৰাথমিক `sock_drop`); স্থিৰ ফাইল তালিকা পৰীক্ষা (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll` ত শূন্য ঘূৰাই দিয়ে।

### TCP পৰিবহণ আৰু কোৰ এনক্ৰিপশ্বন

- `tcp` বৈশিষ্ট্য চলালে, `LinuxDriver`-এ `TcpDriver` অৱয়ৱ কৰে, য'ত `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO সংযোগ সমৰ্থন), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` আৰু `tcp_shutdown` অন্তৰ্ভুক্ত।
- `tcp` আৰু `ktls` একেলগে সক্ৰিয় কৰিলে `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` ধ্ৰুৱক আৰু `TlsCryptoInfo` শৃংখলৰ গঠন ৰপ্তানি কৰা হয়। `LinuxSock`-ৰ `AsKtlsFd` বাস্তৱায়নে `ktls_supported`-ৰ জৰিয়তে `probe_kernel_tls`-ৰ কেছ কৰা ফলাফল প্ৰকাশ কৰে; `install_ktls`-এ `install_ktls_stream`-ৰ জৰিয়তে অ-ষ্ট্ৰীম হেণ্ডল প্ৰত্যাখ্যান কৰাৰ পাছত প্ৰেৰণ-গ্ৰহণ কী সন্নিৱেশ কৰে।

### UDP এটাই'ংগ আৰু খণ্ড সমষ্টি

`udp` বৈশিষ্ট্য চলাব লাগিব।

- `LinuxDriver`-এ `UdpDriver` বাস্তৱায়িত কৰে, য'ত সমলয়ীয় কনফিগাৰেচন (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), অসমলয়ীয় একক-পেকেট আৰু বাচাল প্ৰেৰণ-গ্ৰহণ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) তথা অ-ব্লকিং দ্ৰুত-পথ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) অন্তৰ্ভুক্ত।
- একটা বাচালৰ সৰ্বোচ্চ সীমা বাচালৰ ধাৰণক্ষমতাই নিৰ্ধাৰণ কৰে; GSO-ৰ একক-পেকেট লোডৰ সৰ্বোচ্চ সীমা প্ৰট'কল-পৰিয়াল অনুসৰি IPv4-ত 65507 বাইট / মূল IPv6-ত 65487 বাইটলৈ সংকুচিত হয় (`gso_max_seg` প্ৰ'ব বিফল হ'লে বা ডাউনগ্ৰেড হ'লে 1 ঘূৰাই দিয়া হয়); কাৰ্নেলে `UDP_SEGMENT` সমৰ্থন নকৰিলে বা সীমা অতিক্ৰমৰ ত্ৰুটি হ'লে স্বয়ংক্ৰিয়ভাৱে বিভাজন কৰে অথবা `sendmmsg` পথলৈ সলনি কৰি প্ৰেৰণ কৰে।

### Unix ডমেইন চকিট

`uds` বৈশিষ্ট্য চলাব লাগিব।

- `LinuxDriver`-এ `UdsDriver` অৱয়ৱ কৰে, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` আৰু `uds_shutdown` প্ৰদান কৰে, পথ আৰু অ'বষ্ট্ৰেক্ট নেমছ্পেস চকিট সমৰ্থন কৰে।

### ফাইল অপাৰেচন আৰু শূন্য-কপাই প্ৰেৰণ

- `fs` বৈশিষ্ট্য খোলাৰ পিছত `LinuxFile` (`raw_fd` আৰু `AsRawFd`) পুনঃন্যায় কৰা হয়, `LinuxDriver` ৰে `FsDriver` বাট্যাকৰণ কৰে, `Cap::direct_io` সত্য, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` ত `SyncMode::Data` আৰু `SyncMode::Barrier` ৰে `IORING_FSYNC_DATASYNC` চলায়, `epoll` ত প্ৰতিৰূপ `fdatasync`, `SyncMode::Full` ৰে `fsync` চলায়), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, প্ৰাথমিক `file_drop`, আৰু `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- একেলগে `fs` আৰু `tcp` খোলা হ'লে, `LinuxDriver` ৰে `SendFileDriver::send_file_raw` বাট্যাকৰণ কৰে: `io_uring` ৰে কোৰ-অন্তৰ্নিহা যোৰ পাইপ ক্যাছ কৰি `splice` ৰ জৰিয়তে ফাইল অঞ্চলক স্ট্ৰিমিং স'কেটলৈ অ-চিঙ্ক হাঁহিত কৰে, `epoll` ৰে `sendfile(2)` ৰ জৰিয়তে একেটা জিৰ'ক'পী প্ৰেৰণ সম্পূৰ্ণ কৰে।
- `io_uring` ৰে স্থিৰ বফাৰ সাপ'ৰ্ট কৰে: `register_buf_li` ৰে `IoSliceRaw` তালিকাত `IORING_REGISTER_BUFFERS` নিৰ্ণয় কৰে, `file_read_fixed_at` আৰু `file_write_fixed_at` ৰে ছ্ল'ট ইণ্ডেক্সৰ মতে `READ_FIXED` / `WRITE_FIXED` চলায়, প্ৰতিটো প্ৰেৰণৰ পেজ-ল'কৰ ব্যয় আঁতৰাই দিয়ে; `unregister_buf_li` ৰে অৱতীৰ্ণ কৰে, ড্ৰাইভাৰ বিলয়ৰ পৰমতে ৰিং বন্ধৰ আগতে স্বয়ংক্ৰিয়ভাৱে অৱতীৰ্ণ কৰে।
- `register_buf_li` ৰ `unsafe` পদ্ধতি: নিৰ্ণয়ৰ সময়ত বফাৰ পৰিচয় আৰু দৈৰ্ঘ্য প্ৰকৃততে উপলব্ধ হৈ থাকিব লাগে, বিলয় বা পুনঃপ্ৰতিষ্ঠা নকৰিব পাৰে। `epoll` পশীনত স্থিৰ বফাৰ তালিকা নাই, নিৰ্ণয়ে `Unsupported` ঘূৰাই দিয়ে, অৱতীৰ্ণ খালী অপাৰেশ্যন।

### Linux-বিহীন ক্ৰছ-বিল্ড

Linux-বিদেশী লক্ষ্যত ড্ৰাইভাৰ, নেটৱৰ্ক আৰু ফাইল প্ৰকাৰ পুনঃন্যায় নকৰা, crate মূল খালী, নিশ্চিত কৰে যে ওপৰৰ ৱৰ্ক্স্পেসে macOS, Windows আদি পৰিৱেশত ক্ৰছ-প্ল্যাটফৰ্ম ক'ম্পাইল আৰু পৰীক্ষা সম্পূৰ্ণ কৰিব পাৰে।

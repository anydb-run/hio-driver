# hio_linux

hio ਰਨਟਾਈਮ ਦਾ ਲਿਨਕਸ ਬੈਕਊਂਡ, ਜੋ ਇਕਸਾਰ `io_uring` ਕੰਪਲੀਸ਼ਨ-ਟਾਈਪ ਇਵੈਂਟ ਲੂਪ ਅਤੇ `epoll` ਰੈਡੀ-ਟਾਈਪ ਇਵੈਂਟ ਲੂਪ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ, ਸਿੰਗਲ-ਕੋਰ ਐਕਜ਼ੀਊਸ਼ਨ ਲੂਪ ਲਈ ਟੋਪੋਲੋਜੀ ਪ੍ਰੋਬਿੰਗ, ਕਰਾਸ-ਥ੍ਰੈੱਡ ਵੇਕਅੱਪ, ਫਿਕਸਡ ਫਾਈਲ ਸਲਾਟ, TCP, ਕਰਨਲ TLS, UDP ਬੈਚ ਪ੍ਰੋਸੈਸਿੰਗ ਅਤੇ ਸੈਗਮੈਂਟ ਐਗਰੀਗੇਸ਼ਨ, Unix ਡੋਮੇਨ ਸਾਕੇਟ ਅਤੇ ਫਾਈਲ ਐਸਿੰਕ੍ਰੋਨਸ ਪ੍ਰਿਮਿਟਿਵ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।

ਇੱਕ ਰਿਲੀਜ਼ ਚਾਲੂ ਐਨਵਾਇਰਨਮੈਂਟ ਅਨੁਸਾਰ ਬੈਕਊਂਡ ਆਪਣੇ ਆਪ ਚੁਣਦੀ ਹੈ: ਨਵਾਂ ਕਰਨਲ `io_uring` 'ਤੇ ਚੱਲਦਾ ਹੈ, ਪੁਰਾਣਾ ਕਰਨਲ ਜਾਂ ਰਿਸਟ੍ਰੈਕਟਡ ਕੰਟੇਨਰ `epoll` 'ਤੇ ਫੌਲਬੈਕ ਕਰਦਾ ਹੈ। ਦੋਵੇਂ ਲੂਪ ਇੱਕੋ ਜੋਖਮ ਤੇ ਖੁੱਲ੍ਹੇ ਟਾਈਪ ਸਾਂਝੇ ਕਰਦੇ ਹਨ, `LinuxDriver` ਅਤੇ ਹਰ ਹੈਂਡਲ ਕੰਪਾਈਲ-ਟਾਈਮ ਬੈਕਊਂਡ ਦਾ ਏਨੰਮ ਹੈ, ਪ੍ਰੋਟੋਕੋਲ ਲੇਅਰ ਨੂੰ ਅਸਲ ਇੰਪਲੀਮੈਂਟਸ਼ਨ ਬਾਰੇ ਜਾਣਕਾਰੀ ਦੀ ਲੋੜ ਨਹੀਂ।

ਕੰਪਲੀਸ਼ਨ-ਟਾਈਪ ਕਰਨਲ ਡਿਮੈਂਡ ਵਾਪਸ ਕਰਨ ਤੋਂ ਪਹਿਲਾਂ ਬਾਫਰ ਅਤੇ ਡੈਸਕ੍ਰਿਪਟਰ ਸਟੇਟ ਰੱਖਦੇ ਰਹਿੰਦੇ ਹਨ, ਅਤੇ ਆਮ ਸਿਸਟਮ ਥ੍ਰੈੱਡ ਕਿਸੇ ਿੰਗ ਨਾਲ ਸੰਬੰਧਿਤ ਨਹੀਂ ਹੁੰਦੇ। `hio_linux` ਰਿੰਗ ਇੰਸਟੈਂਸ, ਇਨ-ਫਲਾਈਟ ਸਲਾਟ ਅਤੇ ਬਾਫਰ ਪੂਲ ਨੂੰ ਇੱਕ ਸਿੰਗਲ ਵਰਕਿੰਗ ਕੋਰ 'ਤੇ ਫਿਕਸ ਕਰਦਾ ਹੈ, ਅਤੇ ਸਿਰਫ਼ ਕਰਾਸ-ਥ੍ਰੈੱਡ ਵੇਕਅੱਪ ਹੈਂਡਲ `LinuxWake` ਸਾਂਝਾ ਕਰਦਾ ਹੈ; ਵੇਕਅੱਪ ਪਹਿਲਾਂ ਸਾਂਝੇ ਐਟੋਮਿਕ ਵੇਕਫੁਲ ਫਲੈਗ ਦੇ ਰਾਹੇ ਤੋਂ ਚੱਲਦਾ ਹੈ, ਇਸੇ ਪ੍ਰੋਸਸ ਦੇ ਵਰਕਿੰਗ ਕੋਰ ਸਿੱਧੇ ਮੈਸੇਜ ਰਿੰਗ ਰਾਹੀਂ ਕੰਪਲੀਸ਼ਨ ਇਵੈਂਟ ਡਿਲੀਵਰ ਕਰ ਸਕਦੇ ਹਨ।

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਦੋਹਰੇ ਬੈਕਊਂਡ ਆਟੋਮੈਟਿਕ ਐਡੈਪਟੇਸ਼ਨ: `LinuxBackend` ਆਟੋਮੈਟਿਕ, ਫੋਰਸ `io_uring` ਅਤੇ ਫੋਰਸ `epoll` ਵਿਚਕਾਰ ਫਰਕ ਕਰਦਾ ਹੈ; ਆਟੋ ਮੋਡ ਪ੍ਰੋਬਿੰਗ ਨਤੀਜੇ ਨੂੰ ਪ੍ਰੋਸਸ-ਲੇਵਲ ਟ੍ਰੀ-ਸਟੇਟ ਕੈਸ਼ (ਅਣ-ਜਾਣ, ਉਪਲਬਧ, ਅ-ਉਪਲਬਧ) ਵਿੱਚ ਸੰਭਾਲਦਾ ਹੈ। ਅਣ-ਜਾਣ ਹੋਣ ਤੇ ਪਹਿਲਾਂ `io_uring_disabled` ਜਾਂਚਦਾ ਹੈ ਤੇ ਫਿਰ ਅਸਲੀ ਰਿੰਗ ਬਣਾਉਂਦਾ ਹੈ, ਸਫਲ ਤੇ ਉਪਲਬਧ ਨੋਟ ਕਰਦਾ ਹੈ, ਕੈਪੇਬਿਲਿਟੀ ਰਿਥਿਊਜ਼ ਤੇ ਅ-ਉਪਲਬਧ ਨੋਟ ਕਰਦਾ ਹੈ; ਉਪਲਬਧ ਤੇ ਸਿੱਧਾ ਰਿੰਗ ਬਣਾਉਂਦਾ ਹੈ, ਰਨਟਾਈਮ 'ਤੇ ਡਿਸੇਬਲ ਹੋਣ ਤੇ ਅ-ਉਪਲਬਧ ਨੋਟ ਕਰਦਾ ਹੈ; ਅ-ਉਪਲਬਧ ਤੇ ਸਿੱਧਾ `epoll` 'ਤੇ ਚਲਦਾ ਹੈ। ਟੈਂਪੋਰਰੀ ਰਿਸੋਰਸ ਸ਼ਾਰਤ ਸਿਰਫ਼ ਫੌਲਬੈਕ ਕਰਦੀ ਹੈ, ਕੈਸ਼ ਨਹੀਂ ਬਦਲਦੀ।
- ਫੇਲ੍ਹ ਤੇ ਫੌਲਬੈਕ: `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` ਜਾਂ `EINVAL` ਲਾਉਟ ਕਰੇ ਤੇ ਅ-ਉਪਲਬਧ ਨੋਟ ਕੀਤਾ ਜਾਂਦਾ ਹੈ ਅਤੇ `epoll` 'ਤੇ ਚੱਲਦਾ ਹੈ; `io_uring_disabled=2` ਵਾਲੀ ਸਿਸਟਮ ਪ੍ਰੋਬਿੰਗ ਨਹੀਂ ਕਰਦੀ। ਟੈਂਪੋਰਰੀ ਸ਼ਾਰਤ ਤੋਂ ਬਿਲਕੁਲ ਹੋਰ ਗਲਤੀਆਂ ਵੀਰਤ ਵਜੋਂ ਉੱਪਰ ਫੋਰਡ ਹੁੰਦੀਆਂ ਹਨ ਅਤੇ ਕੈਸ਼ ਨਹੀਂ ਹੁੰਦੀਆਂ।
- ਹੈਂਡਲ ਕਰਾਸ-ਬੈਕਊਂਡ ਤੁਰੰਤ ਗਲਤੀ ਦਿੰਦਾ ਹੈ: `epoll` ਲੂਪ ਦਾ ਸਾਕੇਟ ਜਾਂ ਫਾਈਲ `io_uring` ਡ੍ਰਾਈਵਰ ਨੂੰ ਦੇਣ ਤੇ `InvalidInput` ਮਿਲਦਾ ਹੈ, ਜੋ ਕਿਸੇ ਇਹ ਲੂਪ ਨਾਲ ਨਹੀਂ ਸੰਬੰਧਿਤ ਡੈਸਕ੍ਰਿਪਟਰ 'ਤੇ ਹੱਥ ਨਹੀਂ ਲਾਉਂਦਾ।
- Zero-encapsulation kernel interface: submit queue items, completion queue items ਤੇ shared ring headers kernel ABI ਦੇ ਅਨੁਸਾਰ byte-by-byte map ਕੀਤੇ ਜਾਂਦੇ ਹਨ, compile-time size ਤੇ offset assertions ਨਾਲ verify ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਕਿਸੇ third-party wrapper library ਰਾਹੀਂ ਨਹੀਂ।
- Progressive feature negotiation: ring initialization kernel version support ਦੇ ਹਿਸਾਬ ਨਾਲ `EINVAL` flags 'ਤੇ fallback ਕਰਦਾ ਹੈ, opcode probing ਤੇ ring descriptor registration ਦੋਵੇਂ best-effort basis 'ਤੇ enable ਕੀਤੇ ਜਾਂਦੇ ਹਨ ਤੇ missing ਹੋਣ 'ਤੇ generic path 'ਤੇ fallback ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
- Hybrid cross-core wakeup: `LinuxWake` awake flag, `eventfd` ਤੇ target ring descriptor hold ਕਰਦਾ ਹੈ; target core dormant ਨਾ ਹੋਣ 'ਤੇ system call trigger ਨਹੀਂ ਹੁੰਦਾ, cross worker-core priority `IORING_OP_MSG_RING` zero-handle delivery ਰਾਹੀਂ ਜਾਂਦਾ ਹੈ, normal threads `eventfd` 'ਤੇ fallback ਕਰਦੇ ਹਨ।
- Async cancellation ਤੇ orphan reclamation: `OpFuture` in-flight state 'ਚ discard ਕੀਤਾ ਜਾਣ 'ਤੇ buffer ownership slot context 'ਤੇ transfer ਕਰਦਾ ਹੈ ਤੇ async cancel queue 'ਚ enqueue ਕਰਦਾ ਹੈ, kernel delayed return ਤੋਂ ਬਾਅਦ buffers, buffer ring borrowed blocks ਜਾਂ new receive descriptors release ਕੀਤੇ ਜਾਂਦੇ ਹਨ।
- ਇੱਕ-ਦਾਰਾ submit_and_wait: ਆਗਾਹ ਪੋਲਿੰਗ ਅਤੇ ਸਟੈਜਡ ਸਬਮਿਸ਼ਨ ਇੱਕੋ `submit_and_wait(1, ...)` ਰਾਹੀਂ ਕਰਨਲ ਵਿੱਚ ਸ਼ਾਮਲ ਹੁੰਦੇ ਹਨ, ਵੇਂਟ ਰਾਊਂਡ ਸਬਮਿਸ਼ਨ ਲਈ ਵਾਧੂ ਸਿਸਟਮ ਕਾਲ ਦੇ ਨਹੀਂ ਦੇਂਦਾ।
- ਟੈਂਪੋਰਰੀ ਬ੍ਰਾਫ ਦੁਬਾਰਾ ਵਰਤਣ: ਛੋਟੇ ਪਾਥ ਓਪਨਿੰਗ ਅਤੇ ਛੋਟਾ ਸਕੈਟਰ-ਗੱਠਰ ਡ੍ਰਾਈਵਰ ਦੇ ਅੰਦਰ `ScratchPool` ਨੂੰ ਸਾਂਝਾ ਕਰਦੇ ਹਨ, ਪਾਥ ਬ੍ਰਾਫ ਅਤੇ `iovec` ਟੇਬਲ ਰਾਊਂਡਾਂ ਨਾਲ ਦੁਬਾਰਾ ਵਰਤੇ ਜਾਂਦੇ ਹਨ, ਆਡ਼ਲ ਸਮੇਂ ਰਿਜ਼ਰਵ ਸੀਲਿੰਗ 'ਤੇ ਥ੍ਰੋਟਲ ਰੀਕਲਾਮ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।
- ਇੱਕ-ਦਾਰਾ ਸਲਾਟ ਖੋਜ: ਕੰਪਲੀਸ਼ਨ ਈਵੰਟ ਇੱਕ `get_checked_mut` ਨਾਲ ਟਾਈਰ ਜਾਂਚ ਅਤੇ ਸਲਾਟ ਪ੍ਰਾਪਤੀ ਇੱਕੋ ਵੇਲੇ ਕਰਦਾ ਹੈ, ਰਿਲੀਜ਼ ਹੋਏ ਜਾਂ ਖ਼ਤਮ ਹੋਏ ਕੰਪਲੀਸ਼ਨ ਸਿੱਧਾ ਨਿਕਸ਼ ਕੀਤੇ ਜਾਂਦੇ ਹਨ, ਟੇਬਲ ਦੁਬਾਰਾ ਖੋਜਿਆ ਨਹੀਂ ਜਾਂਦਾ।
- ਸੰਕ੍ਰਿਸ਼ਟ ਡਿਸਟ੍ਰਕਸ਼ਨ: `LinuxFile` ਅਤੇ `LinuxSock` ਇੱਕੋ ਕੋਰ `Rc<OwnedFd>` ਨੂੰ ਸਾਂਝਾ ਕਰਦੇ ਹਨ, ਚੱਲ ਰਹੀਆਂ ਓਪਰੇਸ਼ਨਾਂ ਹਰ ਇੱਕ ਕਲੋਨ ਹੋਲਡ ਕਰਦੀ ਹੈ; `Drop` ਮੂਲ `file_drop` / `sock_drop` ਰਾਹੀਂ ਕਾਲ ਕਰਨ ਵਾਲੇ ਥ੍ਰੈਡ 'ਤੇ ਸੁਰੱਖਿਅਤ ਢੰਗ ਨਾਲ ਰਿਲੀਜ਼ ਕਰਦਾ ਹੈ, ਟਾਸਕ ਕੋਅ ਵਿੱਚ ਨਹੀਂ ਢੇਰਦਾ।
- ਸ਼ਰਤੀ ਆਡ਼ਲ ਰੀਕਲਾਮ: `has_dirty_reclaim` ਸਿਰਫ਼ ਤਦ ਸੱਚ ਕੀਤੀ ਜਾਂਦੀ ਹੈ ਜਦੋਂ ਸਲੇਬ ਵਿੱਚ ਰੀਕਲਾਮ-ਯੋਗ ਪੇਜ ਹੋਣ, ਰੀਕਲਾਮ ਹੁੱਕ ਰਿਜਿਸਟਰ ਹੋਵੇ, ਜਾਂ ਸਟੈਜਡ ਬ੍ਰਾਫ ਰਿਜ਼ਰਵ ਸੀਲਿੰਗ ਤੋਂ ਉੱਭਰੇ, ਇਸਲਈ ਬਜੀ-ਸਪਿੰਨ ਲੂਪ ਅਨੰਤ ਕਾਲ ਪ੍ਰਤੀ ਠੇਡ ਸਕਦਾ ਹੈ ਬਿਨਾਂ ਚੱਕਰ ਕੱਟੇ।
- ਆਰਥੋਗੋਨਲ ਫੀਚਰ ਸਲਾਈਸ: `uring`, `poll` ਅਤੇ `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` ਹਰ ਇੱਕ ਅਲੱਗ-ਅਲੱਗ ਗੇਟਡ ਕੰਪਾਈਲ ਹੁੰਦਾ ਹੈ; ਗੈਰ-ਲਿਨਕਸ ਟਾਰਗੇਟ ਲਈ ਖਾਲੀ ਲਾਇਬ੍ਰੇਰੀ ਕੰਪਾਈਲ ਹੁੰਦੀ ਹੈ, ਇਸ ਨਾਲ ਅਪਰ-ਲੇਅਰ ਵਰਕਸਪੇਸ ਕਰਾਸ-ਪਲੇਟਫਾਰਮ ਚੈੱਕ ਪੂਰੇ ਕਰ ਸਕਦਾ ਹੈ।
- ਹਾਰਡਵੇਅਰ ਅਤੇ ਐਨਵਾਇਰਨਮੈਂਟ ਡੀਟੈਕਸ਼ਨ: ਸਾਂਧੇ ਟੋਪੋਲੋਜੀ ਡੀਟੈਕਸ਼ਨ ਵਿੱਚ, ਇੱਕੋ ਟਰੈਵਰਸਲ 'ਚ ਹਰ ਇਜਾਜ਼ਤਦਾਰ CPU ਦਾ `cpu_capacity` ਪੜ੍ਹਿਆ ਜਾਂਦਾ ਹੈ, ਸਨੈਪਸ਼ਟ ਸਿੱਧਾ ਅੰਤਿਮ Perf/Eff ਵੰਗ ਦਿੰਦਾ ਹੈ (`/sys/devices/cpu_atom/cpus` ਯਾਦਚੀ ਅਤੇ `cpu_capacity` ਦੇ ਊਨਤਾ-ਮਾਖਾਣ, ਦੋਵੇਂ ਬਿਨਾਂ ਜਾਣਕਾਰੀ ਹੋਣ 'ਤੇ Perf ਮੰਨਿਆ ਜਾਂਦਾ ਹੈ); `tune` ਮੋਡਿਊਲ ਮੌਜੂਦੇ ਪ੍ਰਾਸੈਸ ਦੇ cgroup v2 `cpu.max` (ਜਾਂ v1 `cpu,cpuacct` ਮਾਉਂਟ ਹੇਠ `cpu.cfs_quota_us`) ਦੇ ਪਿਛਲੇ-ਜੋੜ ਚੈਨ ਰਾਹੀਂ CPU ਕੁਆਟਾ ਤੈਅ ਕਰਦਾ ਹੈ, ACPI ਪਲੈਟਫਾਰਮ ਗੇਅਰ ਜਾਂ ਬੈਟਰੀ ਸਟੇਟ ਤੋਂ ਲੋ-ਪਾਵਰ ਮੋਡ ਤੈਅ ਕਰਦਾ ਹੈ; `ProfileEnv` ਨੂੰ `hio` ਦਾ ਰਨ-ਬਿਲਡਰ ਜੋੜਦਾ ਹੈ, ਇਹ ਸਿਰਫ਼ ਬੇਸਿਕ ਪੇਜ ਸਾਇਜ਼ ਅਤੇ ਪ੍ਰੀਸੈੱਟ ਲੈਂਦਾ ਹੈ, ਕੁਆਟਾ, ਲੋ-ਪਾਵਰ ਅਤੇ ਟੋਪੋਲੋਜੀ ਸਨੈਪਸ਼ਟ `HardwareProfile` ਦੀ ਡੈਡਿਊਕਸ਼ਨ 'ਚ ਮੋੜੇ ਜਾਂਦੇ ਹਨ। `probe_eff_cpu_li` ਉਸੇ ਡੀਟੈਕਸ਼ਨ 'ਚ ਊਨਰਜੀ-ਕੁਸ਼ਲ ਕੋਰਾਂ ਦੀ ਯਾਦਚੀ ਦਿੰਦਾ ਹੈ, `confine_eff_cpu` ਬਲੌਕਿੰਗ ਵਰਕਰਾਂ ਨੂੰ ਉਸ ਜੋੜ 'ਤੇ ਸੀਮਿਤ ਕਰਦਾ ਹੈ, `bind_local_numa` ਪਹਿਲੇ ਇਜਾਜ਼ਤਦਾਰ ਕੋਰ ਦੇ NUMA ਨੋਡ ਲਈ `MPOL_PREFERRED` ਰੱਖਦਾ ਹੈ, ਜੋ ਕਾਲਰ ਪਹਿਲਾਂ ਤੋਂ ਟੋਪੋਲੋਜੀ ਰੱਖਦਾ ਹੈ ਉਹ `bind_local_numa_node` ਨਾਲ ਸਿੱਧਾ ਨੋਡ ਦੱਸਦਾ ਹੈ; ਕਿਰਨਲ ਸਹਿਅਤਾ ਨਾ ਹੋਣ, ਪ੍ਰਾਪਤੀ ਘੱਟ ਹੋਣ ਜਾਂ ਨੋਡ ਰੇਂਜ ਬਾਹਰ ਹੋਣ 'ਤੇ `false` ਮੁੜ ਦਿੱਤਾ ਜਾਂਦਾ ਹੈ, ਫੇਲ ਨਹੀਂ ਹੁੰਦਾ।
- ਸਾਂਝਾ ਲਿਨਕਸ ਪ੍ਰਿਮਿਟਿਵ: ਟੋਪੋਲੋਜੀ, ਕਲਾਕ, ਸਿਗਨਲ ਇੰਜਿਨ, ਬੈਚ ਡਾਇਰੈਕਟਰੀ ਸਕੈਨ, ਪ੍ਰੋਸਸ ਸਪੌਨ, ਸ਼ੇਅਰਡ ਮੈਮੋਰੀ, ਫਾਈਲ ਵਾਚ ਅਤੇ ਕਰਨਲ TLS, [hio_linux_sys](https://docs.rs/hio_linux_sys) ਵਿੱਚ ਕੇਂਦ੍ਰਿਕ ਤੌਰ 'ਤੇ ਇੰਪਲੀਮੈਂਟ ਹੁੰਦੇ ਹਨ, ਇਹ crate ਸਿਰਫ਼ ਕੰਟਰੈਕਟ ਬਾਈਂਡਿੰਗ ਅਤੇ ਰੀ-ਐਕਸਪੋਰਟ ਕਰਦਾ ਹੈ।

## Feature Gates

- ਮੁੱਲ ਫੀਚਰ (`uring`, `poll`): ਦੋਵੇਂ ਬੈਕੈਂਡ ਚੋਣਯੋਗ
- `uring` (ਸਹਿ-ਛੇਤੀ `hio_uring` ਖੋਲ੍ਹਦਾ ਹੈ): `io_uring` ਕੰਪਲੀਸ਼ਨ-ਤਰ੍ਹਾਂ ਦਾ ਚੱਕਰ ਅਤੇ `hio_uring` ਦੇ ਮੂਲ ਰਿੰਗ ਓਪਰੇਟ-ਕੋਡ ਸਥਾਇਰ
- `poll` (ਸਹਿ-ਛੇਤੀ `hio_epoll` ਖੋਲ੍ਹਦਾ ਹੈ): `epoll` ਰਿਡੀ-ਤਰ੍ਹਾਂ ਦਾ ਚੱਕਰ
- `net` (ਸਹਿ-ਛੇਤੀ `hio_posix/net`, ਦੋਵਾਂ ਬੈਕੈਂਡਾਂ ਦਾ `net` ਖੋਲ੍ਹਦਾ ਹੈ): ਦੋਵਾਂ ਬੈਕੈਂਡਾਂ 'ਚ ਸਾਂਧੇ `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`; `io_uring` ਦੇ ਸਥਿਰ ਫਾਈਲ ਆਪ-ਸਥਾਨ ਸਾਰਣੀ
- `tcp` (ਸਹਿ-ਛੇਤੀ `net`, `hio_posix/tcp`, ਦੋਵਾਂ ਬੈਕੈਂਡਾਂ ਦਾ `tcp` ਖੋਲ੍ਹਦਾ ਹੈ): `TcpDriver`; `io_uring` ਬੁਫ਼ਰ-ਰਿੰਗ ਸੰਭਾਲੀ ਹੋਈ ਪਾਕੇਟ ਪ੍ਰਾਪਤੀ (ਸਮੇਤ `ENOBUFS` ਮੁੜ-ਭਰੋਟ) ਅਤੇ `SEND_ZC`, `epoll` ਰਿਡੀ-ਚਾਲਿਤ ਭੇਜ/ਪ੍ਰਾਪਤ
- `ktls` (ਸਹਿ-ਛੇਤੀ `hio_linux_sys/ktls` ਖੋਲ੍ਹਦਾ ਹੈ): `SOL_TLS` / `TCP_ULP` ਕੁੰਜੀ ਸਥਾਪਨਾ; ਇੱਕੋ ਵੇਲੇ `tcp` ਖੋਲ੍ਹੇ ਹੋਣ 'ਤੇ `LinuxSock` `AsKtlsFd` ਅਮਲ ਕਰਦਾ ਹੈ, ਇਸ ਫੀਚਰ ਖੋਲ੍ਹਿਆਂ ਬਾਅਦ `ktls_supported` ਡੀਟੈਕਸ਼ਨ ਨਤੀਜਾ ਰਿਪੋਰਟ ਕਰਦਾ ਹੈ, `install_ktls` `install_ktls_stream` ਰਾਹੀਂ ਭੇਜ/ਪ੍ਰਾਪਤ ਕੁੰਜੀਆਂ ਸਥਾਪਤ ਕਰਦਾ ਹੈ
- `udp` (ਸਹਿ-ਛੇਤੀ `net`, `hio_posix/udp`, ਦੋਵਾਂ ਬੈਕੈਂਡਾਂ ਦਾ `udp` ਖੋਲ੍ਹਦਾ ਹੈ): `UdpDriver`, ਬੈਚ ਭੇਜ/ਪ੍ਰਾਪਤ, `set_ttl` / `dont_frag_ok` ਅਤੇ ਗੈਰ-ਬਲੌਕਿੰਗ ਫੁਰਤ ਤੇਜ਼ ਰਾਹ; `io_uring` ਵਿੱਚ ਉਪਰੋਕਤ ਤੋਂ ਬਿਨਾਂ GSO/GRO ਸੈਗਮੈਂਟ-ਆਗਰੀਗੇਸ਼ਨ
- `uds` (ਸਹਿ-ਛੇਤੀ `net`, `hio_posix/uds`, ਦੋਵਾਂ ਬੈਕੈਂਡਾਂ ਦਾ `uds` ਖੋਲ੍ਹਦਾ ਹੈ): `UdsDriver` ਅਮਲ, `AF_UNIX` ਪਾਥ ਅਤੇ ਅਬਸਟ੍ਰੈਕਟ ਸਾਕੈਟ ਦੀ ਐਸਿੰਕ ਸੰਧੀ-ਸਥਾਪਨ/ਭੇਜ-ਪ੍ਰਾਪਤ
- `fs` (ਸਹਿ-ਛੇਤੀ `hio_posix/fs`, `hio_linux_sys/fs`, ਦੋਵਾਂ ਬੈਕੈਂਡਾਂ ਦਾ `fs` ਖੋਲ੍ਹਦਾ ਹੈ): `LinuxFile`, `FsDriver` ਸਥਿਰ ਸਥਾਨ ਪੜ੍ਹ/ਲਿਖ, `O_DIRECT`, `fsync`/`fdatasync`, ਪਹਿਲ-ਵੰਡ ਅਤੇ ਡਾਇਰੈਕਟਰੀ ਪ੍ਰਬੰਧਨ
- `signal` (ਸਹਿ-ਛੇਤੀ `hio_posix/signal`, `hio_linux_sys/signal`, ਦੋਵਾਂ ਬੈਕੈਂਡਾਂ ਦਾ `signal` ਖੋਲ੍ਹਦਾ ਹੈ): `SignalDriver`, `LinuxSignal`; ਦੋਵੇਂ ਬੈਕੈਂਡ ਸਾਂਧੇ `sigaction` ਹੈਂਡਲਰ ਅਤੇ ਜਾਗਾਈ-ਵੇਰੀਫਾਇਰ ਆਪ-ਸਥਾਨ
- `shm` (ਸਹਿ-ਛੇਤੀ `hio_linux_sys/shm`, ਦੋਵਾਂ ਬੈਕੈਂਡਾਂ ਦਾ `shm` ਖੋਲ੍ਹਦਾ ਹੈ): `ShmDriver` ਅਤੇ `LinuxShm`
- `proc` (ਸਹਿ-ਛੇਤੀ `hio_linux_sys/proc`, ਦੋਵਾਂ ਬੈਕੈਂਡਾਂ ਦਾ `proc` ਖੋਲ੍ਹਦਾ ਹੈ): `ProcSpawnDriver`, `proc_spawn` ਅਤੇ `proc_kill`
- `tty` (ਸਹਿ-ਛੇਤੀ `hio_posix/tty`, ਦੋਵਾਂ ਬੈਕੈਂਡਾਂ ਦਾ `tty` ਖੋਲ੍ਹਦਾ ਹੈ): `TtyDriver` ਅਤੇ `PosixRawGuard`
- `watch` (ਸਹਿ-ਛੇਤੀ `hio_linux_sys/watch`, ਦੋਵਾਂ ਬੈਕੈਂਡਾਂ ਦਾ `watch` ਖੋਲ੍ਹਦਾ ਹੈ): `WatchDriver`, ਡਾਇਰੈਕਟਰੀ ਮੋਨਿਟਰਿੰਗ, ਪ੍ਰਾਸੈਸ-ਨਿਕਲਾਅ ਇੰਤਜ਼ਾਰ, ਮੂਲ ਵੇਰੀਫਾਇਰ ਇੰਤਜ਼ਾਰ ਅਤੇ `LinuxMountWatch` / `LinuxMountWatchHandle`

ਔੜ ਘੱਟੋ ਘੱਟ `uring` ਜਾਂ `poll` ਵਿੱਚੋਂ ਇੱਕ ਚਾਹੀਦਾ ਹੈ, ਨਹੀਂ ਤੇ ਲਿਨਕਸ ਟਾਰਗੇਟ ਕੰਪਾਈਲ ਫੇਲ੍ਹ ਹੋਵੇਗਾ। `fs` ਅਤੇ `tcp` ਦੋਵੇਂ ਖੁੱਲ੍ਹੇ ਹੋਣ ਤੇ, `LinuxDriver` ਵਾਧੇ ਨਾਲ `SendFileDriver` ਅਦਾ ਕਰਦਾ ਹੈ: `io_uring` ਪਾਈਪ ਪੂਲ ਰਾਹੀਂ `splice` ਵਰਤਦਾ ਹੈ, `epoll` `sendfile` ਵਰਤਦਾ ਹੈ।

## File Layout

ਇਹ crate ਸਿਰਫ਼ ਬੈਕਊਂਡ ਚੋਣ ਅਤੇ ਪੋਰਟੇਬਲ ਹੈਂਡਲ ਲੇਅਰ ਰੱਖਦਾ ਹੈ, ਦੋਵੇਂ ਇਵੈਂਟ ਲੂਪ ਦੇ ਇੰਪਲੀਮੈਂਟਸ਼ਨ ਆਪਣੇ-ਆਪਣੇ ਬੈਕਊਂਡ crate ਵਿੱਚ ਹਨ।

- `src/lib.rs`: module organization, feature gates ਤੇ crate root public exports।
- `src/tune.rs`: P/E ਕੋਰ ਟਾਈਪ ਅਤੇ ਏਨਰ-ਐਫੀਸ਼ੀਅੰਟ ਕੋਰ ਲਿਸਟ, cgroup CPU ਕੁਆਟਾ, ਲੋ-ਪਾਵਰ ਸਟੇਟ ਅਤੇ NUMA ਲੋਕਲ ਬਾਈਂਡਿੰਗ ਪ੍ਰੋਬਿੰਗ।
- `src/select/mod.rs`: `LinuxBackend` ਚੋਣ, ਇੱਕ-ਦੱਮ ਡੀਟੈਕਸ਼ਨ, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` ਅਤੇ ਹਰ ਹੈਂਡਲ ਐਨੰਮ ਦਾ ਕਾਨਫਰਟ ਆਗੇ-ਪਾਠ; `forward!`, `forward_pair!`, `forward_async_triple!` ਆਦਿ ਐਡੇਕਲੇਟਿਵ ਮੈਕਰੋ ਹਰ ਵੇਰੀਐਂਟ ਅਨੁਸਾਰ ਆਗੇ-ਪਾਠ ਅਮਲ ਬਣਾਉਂਦੇ ਹਨ।
- `src/select/cache.rs`: ਪ੍ਰਾਸੈਸ-ਪੱਧਰੀ `io_uring` ਉਪਲਬਧਤਾ ਤਿੰਨ-ਅਵਸਥਾ ਕੈਸ਼ (ਅਣਜਾਣ, ਉਪਲਬਧ, ਅਉਪਲਬਧ), ਹਰ ਕੰਮ-ਕੋਰ ਇੱਕੋ ਡੀਟੈਕਸ਼ਨ ਨਤੀਜਾ ਸਾਂਝਾ ਕਰਦਾ ਹੈ।
- `src/select/fut.rs`: ਬੈਕੈਂਡ ਅਨੁਸਾਰ ਸਿੱਧਾ future ਪਾਦਾ ਹੈ, ਕੋਈ ਐਕਸਟਰਾ ਕੋਰੋਟੀਨ ਪਰਸਤ ਨਹੀਂ, ਇੱਕ ਵਾਰ ਜ਼ਿਆਦਾ ਪੋਲਿੰਗ ਅਤੇ ਦੁਹਰਾਅ ਸਟੇਟ-ਮੈਸ਼ੀਨ ਛੁਡਦਾ ਹੈ।
- `src/select/net.rs`: ਦੋਵਾਂ ਬੈਕੈਂਡਾਂ 'ਚ ਸਾਂਧੇ `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw`, ਅਤੇ `LinuxSock` ਦਾ `AsKtlsFd` ਕੁੰਜੀ-ਅਨੁਸਾਰ ਸਥਾਪਨ।
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: ਹਰ ਡ੍ਰਾਈਵਰ ਕੰਟਰੈਕਟ ਨੂੰ ਚਾਲੂ ਬੈਕਊਂਡ ਅਨੁਸਾਰ `io_uring` ਜਾਂ `epoll` ਉੱਤੇ ਫੋਰਵਰਡ ਕਰਦਾ ਹੈ।
- ਟੋਪੋਲੋਜੀ, ਕਲਾਕ, ਸਿਗਨਲ ਇੰਜਣ, ਬੈਚ ਡਾਇਰੈਕਟਰੀ ਸਕੈਨਿੰਗ, ਪ੍ਰੋਸੈਸ ਡੈਰੀਵੇਸ਼ਨ, ਸਾਂਝੀ ਮੈਮੋਰੀ, ਫ਼ਾਈਲ ਲਿਸਨਿੰਗ ਅਤੇ ਕਰਨਲ TLS ਨੂੰ hio_linux_sys ਦੁਆਰਾ ਲਾਗੂ ਕੀਤਾ ਗਿਆ ਹੈ; crate ਦੀ ਰੂਟ ਮੋਡਿਊਲ ਕੇਵਲ `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` ਅਤੇ kTLS ਇੰਟਰਫੇਸ ਨੂੰ ਮੁੜ-ਐਕਸਪੋਰਟ ਕਰਦੀ ਹੈ।
- `io_uring` ਕੰਪਲੀਸ਼ਨ-ਟਾਈਪ ਇੰਪਲੀਮੈਂਟਸ਼ਨ (ਕਰਨਲ ABI, ਰਿੰਗ, ਕੈਂਸਲ, ਵੇਕਅੱਪ, ਸਾਕੇਟ, ਬਾਫਰ ਰਿੰਗ ਅਤੇ ਫਾਈਲ ਪ੍ਰਿਮਿਟਿਵ) [hio_uring](https://docs.rs/hio_uring) ਵਿੱਚ ਹੈ।
- `epoll` ਰੈਡੀ-ਟਾਈਪ ਇੰਪਲੀਮੈਂਟਸ਼ਨ [hio_epoll](https://docs.rs/hio_epoll) ਵਿੱਚ ਹੈ।
- `examples/wake_cancel.rs`: cross-thread wakeup, async no-op ਤੇ timeout buffer return demo।

## Usage ਤੇ Interface

ਹੇਠ ਦਿੱਤਾ complete runnable example `examples/wake_cancel.rs` ਨਾਲ corresponding ਹੈ:

```rust
//! ਸਿੰਗਲ ਲਿਨਕਸ ਇਵੈਂਟ ਲੂਪ 'ਤੇ ਮਿਕਸਡ ਵੇਕਅੱਪ, ਐਸਿੰਕ੍ਰੋਨਸ ਨਾਪ ਅਤੇ ਟਾਈਮਆਊਟ ਬਾਫਰ ਰੀਟਰਨ।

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

  /// io_uring ਲੂਪ।
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// ਡੈਮੋ ਚਲਾਉਂਦਾ ਹੈ।
  pub fn run() -> io::Result<()> {
    // ਰਾਅ ਨਾਪ ਅਤੇ ਟਾਈਮਆਊਟ ਸਲਾਟ ਸਿਰਫ਼ ਕੰਪਲੀਸ਼ਨ-ਟਾਈਪ ਬੈਕਊਂਡ ਵਿੱਚ ਹਨ।
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // ਆਮ ਸਿਸਟਮ ਥ੍ਰੈੱਡ ਰਿੰਗ ਨਹੀਂ ਰੱਖਦਾ, ਇਸ ਲਈ ਸਿਰਫ਼ ਇਵੈਂਟ ਕਾਊਂਟ ਵਧਾ ਸਕਦਾ ਹੈ।
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // ਐਸਿੰਕ੍ਰੋਨਸ ਨਾਪ ਉਸੇ ਲੂਪ ਰਾਹੀਂ ਕੰਪਲੀਟ ਹੁੰਦਾ ਹੈ।
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // ਟਾਈਮਆਊਟ ਬਾਫਰ ਲਾਈਵ ਰੱਖਦਾ ਹੈ, ਮਤ ਕਟੇ ਤੇ ਅਸਲੀ ਰੂਪ ਵਿੱਚ ਵਾਪਸ ਕਰਦਾ ਹੈ।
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

### ਬੈਕਊਂਡ ਚੋਣ

- `LinuxBackend::Auto` ਡੀਫੌਲਟ ਆਟੋਮੈਟਿਕ ਪ੍ਰੋਬਿੰਗ ਕਰਦਾ ਹੈ: ਐਨਵਾਇਰਨਮੈਂਟ ਵੇਰੀਏਬਲ `HIO_LINUX_BACKEND` ਪਹਿਲਾਂ, ਫਿਰ `/proc/sys/kernel/io_uring_disabled` ਪੜ੍ਹਦਾ ਹੈ, ਅਤੇ ਅੰਤ ਵਿੱਚ ਇੱਕ ਅਸਲੀ `io_uring_setup` ਵੈਰੀਫਾਈ ਕਰਦਾ ਹੈ; ਠੀਕ ਤਰ੍ਹਾਂ ਬਣੀ ਰਿੰਗ ਸਿੱਧੀ ਵਰਤੋਂ ਵਿੱਚ ਰਹਿੰਦੀ ਹੈ, ਵਾਧੇ ਤੋਂ ਪ੍ਰੋਬਿੰਗ ਰਿੰਗ ਨਹੀਂ ਬਣਾਈ ਜਾਂਦੀ।
- `HIO_LINUX_BACKEND` `auto`, `uring`, `io_uring`, `epoll` ਅਤੇ `poll` ਭਾਅਵੇਂ ਭਰਦਾ ਹੈ, ਹੋਰ ਮੁੱਲ `InvalidInput` ਭੇਦਦਾ ਹੈ।
- `LinuxDriver::with_backend` ਬੈਕਊਂਡ ਨੂੰ ਖੁੱਲ੍ਹਮਖੁੱਲ੍ਹ ਫੋਰਸ ਕਰ ਸਕਦਾ ਹੈ; ਕੰਪਾਈਲ ਨਾ ਹੋਈ ਬੈਕਊਂਡ ਦੀ ਮੰਗ ਤੇ `Unsupported` ਭੇਦਦਾ ਹੈ।
- `LinuxDriver::backend` ਅਸਲ ਵਰਤੇ ਹੋਏ `IoUring` ਜਾਂ `Epoll` ਭੇਦਦਾ ਹੈ।
- `LinuxPlatform::new_driver` `LinuxDriver::new` ਦੇ ਬਰਾਬਰ ਹੈ, ਆਟੋ ਮੋਡ ਵਰਤਦਾ ਹੈ।

### Basic Driver ਤੇ Cross-Core Wakeup

- `LinuxPlatform` `Platform` implement ਕਰਦਾ ਹੈ, `new_driver` ਰਾਹੀਂ current thread 'ਤੇ bind ਕੀਤਾ `Rc<LinuxDriver>` ਤੇ cross-thread passable `LinuxWake` create ਕਰਦਾ ਹੈ।
- `LinuxDriver`, `IoDriver` ਨੂੰ ਲਾਗੂ ਕਰਦਾ ਹੈ（`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`）ਅਤੇ `cfg`, `live_slot_cnt`, `as_uring` ਅਤੇ `as_epoll` ਵੀ ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ। ਕੰਪਲੀਸ਼ਨ-ਟਾਈਪ ਮੈਥਡ ਅਤੇ ਰਿੰਗ-ਆਬਜ਼ਰਵੇਸ਼ਨ ਮੈਥਡ（`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`）ਵਿਸ਼ੇਸ਼ ਲੂਪ ਨਾਲ ਸੰਬੰਧਿਤ ਹਨ, `as_uring()` ਰਾਹੀਂ `UringDriver` ਪ੍ਰਾਪਤ ਕਰਨ ਤੋਂ ਬਾਅਦ ਕਾਲ ਕੀਤੇ ਜਾਂਦੇ ਹਨ।
- `LinuxWake` `RemoteWake` ਅਦਾ ਕਰਦਾ ਹੈ, `wake` ਆਮ ਥ੍ਰੈੱਡ ਲਈ ਹੈ, `wake_from_core` ਕਾਲਿੰਗ ਥ੍ਰੈੱਡ ਡ੍ਰਾਈਵਰ ਰੱਖਦਾ ਹੋਣ ਅਤੇ ਦੋਵੇਂ ਸਿਰੇ `io_uring` ਹੋਣ 'ਤੇ ਪਹਿਲਾਂ ਮੈਸੇਜ ਰਿੰਗ ਸਿੱਧੇ ਡਿਲੀਵਰੀ ਵਰਤਦਾ ਹੈ, ਨਹੀਂ ਤੇ `eventfd` 'ਤੇ ਫੌਲਬੈਕ ਕਰਦਾ ਹੈ।

### Topology Detection ਤੇ Clock

- `LinuxTopo` `Topology` implement ਕਰਦਾ ਹੈ, system CPU, NUMA nodes, hyperthread groups ਤੇ cpuset/cgroup limits read ਕਰਦਾ ਹੈ ਤੇ core affinity binding ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ।
- `LinuxClock` `Clock` implement ਕਰਦਾ ਹੈ, `mono_now_ns` monotonic nanosecond timestamp return ਕਰਦਾ ਹੈ।
- `platform::IS_NATIVE` current build Linux platform 'ਤੇ targeted ਹੈ ਜਾਂ ਨਹੀਂ, ਇਹ indicate ਕਰਦਾ ਹੈ।

### Generic Socket ਤੇ Fixed File Table

`net` feature enable ਕਰਨਾ ਲਾਜ਼ਮੀ ਹੈ।

- `UnboundSock` ਕਿਸੇ ਖਾਸ ਇਵੈਂਟ ਲੂਪ ਨਾਲ ਅਜੇ ਜੋੜੇ ਨਾ ਗਏ ਆਧਾਰ ਸਾਕੇਟ ਡੈਸਕ੍ਰਿਪਟਰ ਦਾ ਅੰਗੂਠੀ ( `AsRawFd` ਅਤੇ `AsFd` ਅਦਾ ਕਰਦਾ, `domain` / `sock_type` ਪ੍ਰੋਟੋਕੋਲ ਫੈਮਿਲੀ ਅਤੇ ਟਾਈਪ ਦੇਖਣ ਲਈ), `sock_adopt` ਰਾਹੀਂ ਟਾਰਗੇਟ ਕੋਰ ਉੱਤੇ ਤਬਦੀਲ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ।
- `LinuxSock` `io_uring` ਜਾਂ `epoll` ਵੇਰੀਏਂਟ ਤੋਂ ਬਣਦਾ ਹੈ, `raw_fd`, `domain`, `sock_type` ਅਤੇ `detach_fd` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ; `io_uring` ਵੇਰੀਏਂਟ 'ਚ ਫਿਕਸਡ ਫਾਈਲ ਸਲਾਟ ਇੰਡੈਕਸ `fixed_idx` ਵੀ ਹੁੰਦਾ ਹੈ, ਆਪਣੇ ਆਪ ਵਾਲਾ ਡਿਸਟ੍ਰਾਕਸ਼ਨ ਸਲਾਟ ਅਨ-ਰਜਿਸਟਰ ਅਤੇ ਡੈਸਕ੍ਰਿਪਟਰ ਬੰਦ ਕਰਦਾ ਹੈ।
- `LinuxBufPool`, `LinuxManagedBuf` ਅਤੇ `LinuxManagedBufRaw` ਪੇਜ-ਅਰੀਨਾ ਅਨੁਸਾਰ ਪ੍ਰਬੰਧਿਤ ਰਿਸੀਵ ਬਫਰ ਪ੍ਰਦਾਨ ਕਰਦੇ ਹਨ, `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` ਦੀ ਸਮੀਖਿਆ ਕਰਦੇ ਹਨ, ਅਤੇ ਸਿੱਧੇ `alloc` ਰਾਹੀਂ ਇੱਕ ਬਫਰ ਕਿਰਾਏ 'ਤੇ ਲੈ ਸਕਦੇ ਹਨ（`IoResult` ਵਾਪਸ ਕਰਦਾ ਹੈ）; `tcp` ਵੀ ਚਾਲੂ ਹੋਣ 'ਤੇ `io_uring` ਵੇਰੀਐਂਟ ਵਿੱਚ ਵਾਧੇ ਨਾਲ `pbuf_active`, `pbuf_inc` ਅਤੇ `enobuf_cnt` ਹੁੰਦੇ ਹਨ, ਇਹ ਤਿੰਨ ਸਮੀਖਿਆਵਾਂ `epoll` ਦੇ ਪੂਲ 'ਤੇ `None` ਵਾਪਸ ਕਰਦੇ ਹਨ（ਤਿਆਰੀ-ਪ੍ਰਕਾਰ ਦਾ ਬੈਕਐਂਡ provided buffer ring ਨਹੀਂ ਰੱਖਦਾ）, ਪੂਰਣਤਾ-ਪ੍ਰਕਾਰ ਦਾ ਪੂਲ ਹਮੇਸ਼ਾ ਕਨਕਰੀਟ ਮੁੱਲ ਵਾਪਸ ਕਰਦਾ ਹੈ; `epoll` ਵੇਰੀਐਂਟ ਕਰਨਲ ਬਾਈਟ ਹਿੰਟਾਂ ਰਾਹੀਂ ਲੋੜ ਮੁਤਾਬਕ ਕਿਰਾਏ 'ਤੇ ਲੈਂਦਾ ਹੈ।
- `LinuxDriver` ਦੇ ਦੋਵੇਂ ਬੈਕਊਂਡ `NetDriver` ਅਦਾ ਕਰਦੇ ਹਨ (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, ਡੀਫੌਲਟ `sock_drop`); ਫਿਕਸਡ ਫਾਈਲ ਟੇਬਲ ਆਬਜ਼ਰਵੇਸ਼ਨ (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll` 'ਚ ਜ਼ੀਰੋ ਭੇਦਦੇ ਹਨ।

### TCP Transport ਤੇ Kernel Encryption

- `tcp` feature enable ਕਰਨ 'ਤੇ, `LinuxDriver` `TcpDriver` implement ਕਰਦਾ ਹੈ, ਜਿਸ 'ਚ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO connect support), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ਤੇ `tcp_shutdown` include ਹਨ।
- `tcp` ਅਤੇ `ktls` ਦੋਵੇਂ ਇੱਕੋ ਸਮੇਂ ਚਾਲੂ ਕਰਨ 'ਤੇ, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` ਸਥਿਰਾਂਕ ਅਤੇ `TlsCryptoInfo` ਸੀਰੀਜ਼ ਦੀਆਂ ਸੰਰਚਨਾਵਾਂ ਐਕਸਪੋਰਟ ਕੀਤੀਆਂ ਜਾਂਦੀਆਂ ਹਨ। `LinuxSock` ਦਾ `AsKtlsFd` ਐਕਸ਼ਨ `ktls_supported` ਰਾਹੀਂ `probe_kernel_tls` ਦਾ ਕੈਸ਼ ਨਤੀਜਾ ਰਿਪੋਰਟ ਕਰਦਾ ਹੈ, `install_ktls` `install_ktls_stream` ਰਾਹੀਂ ਗੈਰ-ਸਟ੍ਰੀਮ ਹੈਂਡਲ ਰੱਦ ਕਰਨ ਤੋਂ ਬਾਅਦ ਭੇਜਣ/ਪ੍ਰਾਪਤ ਕਰਨ ਵਾਲੀਆਂ ਕੁੰਜੀਆਂ ਇੰਜੈਕਟ ਕਰਦਾ ਹੈ।

### UDP Batching ਤੇ Segment Aggregation

`udp` feature enable ਕਰਨਾ ਲਾਜ਼ਮੀ ਹੈ।

- `LinuxDriver` `UdpDriver` ਨੂੰ ਲਾਗੂ ਕਰਦਾ ਹੈ, ਜਿਸ ਵਿੱਚ ਸਿੰਕਰਨਾਈਜ਼ਡ ਕੌਨਫ਼ਿਗਰੇਸ਼ਨ（`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`）, ਐਸਿੰਕਰਨਾਈਜ਼ਡ ਸਿੰਗਲ-ਪੈਕੇਟ ਅਤੇ ਬੈਚ ਭੇਜਣ/ਪ੍ਰਾਪਤੀ（`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`）ਅਤੇ ਨਾਨ-ਬਲਾਕਿੰਗ ਫਾਸਟ ਪਾਥ（`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`）ਸ਼ਾਮਲ ਹਨ।
- ਇੱਕ ਬੈਚ ਦੀ ਉੱਪਰੀ ਸੀਮਾ ਬੈਚ ਸਮਰੱਥਾ ਦੁਆਰਾ ਨਿਰਧਾਰਤ ਹੁੰਦੀ ਹੈ, GSO ਸਿੰਗਲ-ਪੈਕੇਟ ਲੋਡ ਦੀ ਉੱਪਰੀ ਸੀਮਾ ਪ੍ਰੋਟੋਕੋਲ-ਫੈਮਿਲੀ ਅਨੁਸਾਰ IPv4 65507 ਬਾਈਟਾਂ / ਨੇਟਿਵ IPv6 65487 ਬਾਈਟਾਂ ਤੱਕ ਸੰਕੁਚਿਤ ਹੁੰਦੀ ਹੈ（`gso_max_seg` ਪ੍ਰੋਬ ਫੇਲ ਹੋਣ ਜਾਂ ਡਾਊਨਗ੍ਰੇਡ ਤੋਂ ਬਾਅਦ 1 ਵਾਪਸ ਕਰਦਾ ਹੈ）; ਜੇ ਕਰਨਲ `UDP_SEGMENT` ਦਾ ਸਮਰਥਨ ਨਹੀਂ ਕਰਦਾ ਜਾਂ ਸੀਮਾ-ਉਲੰਘਣ ਤਰੁੱਟੀ ਦਿੰਦਾ ਹੈ, ਤਾਂ ਆਪਣੇ-ਆਪ ਵੰਡ ਕੀਤੀ ਜਾਂਦੀ ਹੈ ਜਾਂ `sendmmsg` ਪਾਥ 'ਤੇ ਸਵਿੱਚ ਕਰਕੇ ਭੇਜਿਆ ਜਾਂਦਾ ਹੈ।

### Unix Domain Socket

`uds` feature enable ਕਰਨਾ ਲਾਜ਼ਮੀ ਹੈ।

- `LinuxDriver` `UdsDriver` implement ਕਰਦਾ ਹੈ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ਤੇ `uds_shutdown` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ, path ਤੇ abstract namespace sockets support ਕਰਦਾ ਹੈ।

### File Operations ਤੇ Zero-Copy Send

- `fs` ਫੀਚਰ ਖੁੱਲ੍ਹਣ ਤੇ `LinuxFile` (`raw_fd` ਅਤੇ `AsRawFd`) ਐਕਸਪੋਰਟ ਹੁੰਦਾ ਹੈ, `LinuxDriver` `FsDriver` ਅਦਾ ਕਰਦਾ ਹੈ, `Cap::direct_io` ਸੱਚ ਹੋਣ 'ਤੇ, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` 'ਚ `SyncMode::Data` ਅਤੇ `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` ਵਰਤਦੇ ਹਨ, `epoll` 'ਚ `fdatasync` ਅਨੁਰੂਪ ਹੁੰਦੇ ਹਨ, `SyncMode::Full` `fsync` ਵਰਤਦਾ ਹੈ), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ਡੀਫੌਲਟ `file_drop`, ਅਤੇ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`।
- `fs` ਅਤੇ `tcp` ਦੋਵੇਂ ਖੁੱਲ੍ਹੇ ਹੋਣ 'ਤੇ, `LinuxDriver` `SendFileDriver::send_file_raw` ਅਦਾ ਕਰਦਾ ਹੈ: `io_uring` ਕੋਰ-ਲੋਕਲ ਜੋੜੀ ਪਾਈਪ ਕੈਸ਼ ਕਰਦਾ ਹੈ ਅਤੇ `splice` ਰਾਹੀਂ ਫਾਈਲ ਰੇਂਜ ਨੂੰ ਸਟ੍ਰੀਮਿੰਗ ਸਾਕੇਟ ਉੱਤੇ ਐਸਿੰਕ੍ਰੋਨਸ ਰੂਪ ਵਿੱਚ ਮੋਟਰ ਕਰਦਾ ਹੈ, `epoll` `sendfile(2)` ਰਾਹੀਂ ਉਸੇ ਜ਼ੀਰੋ-ਕੋਪੀ ਸੈਂਡ ਪੂਰਾ ਕਰਦਾ ਹੈ।
- `io_uring` ਫਿਕਸਡ ਬਾਫਰ ਸਪੋਰਟ ਕਰਦਾ ਹੈ: `register_buf_li` `IoSliceRaw` ਲਿਸਟ ਰਾਹੀਂ `IORING_REGISTER_BUFFERS` ਰਜਿਸਟਰ ਕਰਦਾ ਹੈ, `file_read_fixed_at` ਅਤੇ `file_write_fixed_at` ਸਲਾਟ ਇੰਡੈਕਸ ਰਾਹੀਂ `READ_FIXED` / `WRITE_FIXED` ਵਰਤਦੇ ਹਨ, ਹਰ ਟ੍ਰਾਂਸਫਰ 'ਚ ਪੇਜ ਲਾਕ ਖਰਚ ਤੋਂ ਬਚਦੇ ਹਨ; `unregister_buf_li` ਅਨ-ਰਜਿਸਟਰ ਕਰਦਾ ਹੈ, ਡ੍ਰਾਈਵਰ ਡਿਸਟ੍ਰਾਕਸ਼ਨ 'ਤੇ ਰਿੰਗ ਬੰਦ ਕਰਨ ਤੋਂ ਪਹਿਲਾਂ ਆਪਣੇ ਆਪ ਅਨ-ਰਜਿਸਟਰ ਹੁੰਦਾ ਹੈ।
- `register_buf_li` `unsafe` ਮੈਥਡ ਹੈ: ਰਜਿਸਟ੍ਰੇਸ਼ਨ ਦੌਰਾਨ ਬਾਫਰ ਦਾ ਪਤਾ ਅਤੇ ਲੰਬਾਈ ਭਰੋਸੇਯੋਗ ਰਹਿਣੀ ਚਾਹੀਦੀ ਹੈ, ਫ੍ਰੀ ਜਾਂ ਰੀਆਲਾਕ ਦਾ ਖ਼ੁਦ ਨਾ ਹੋਵੇ। `epoll` ਬੈਕਊਂਡ 'ਚ ਫਿਕਸਡ ਬਾਫਰ ਟੇਬਲ ਨਹੀਂ ਹੁੰਦੀ, ਰਜਿਸਟ੍ਰੇਸ਼ਨ `Unsupported` ਭੇਦਦੀ ਹੈ, ਅਨ-ਰਜਿਸਟ੍ਰੇਸ਼ਨ ਖਾਲੀ ਐਕਸ਼ਨ ਹੈ।

### ਗੈਰ-Linux ਕ੍ਰਾਸ-ਬਿਲਡ

ਗੈਰ-ਲਿਨਕਸ ਟਾਰਗੇਟ 'ਚ ਡ੍ਰਾਈਵਰ, ਨੈੱਟਵਰਕ ਅਤੇ ਫਾਈਲ ਟਾਈਪ ਐਕਸਪੋਰਟ ਨਹੀਂ ਹੁੰਦੇ, crate ਮੁੱਖ ਭਾਗ ਖਾਲੀ ਹੁੰਦਾ ਹੈ, ਇਸ ਨਾਲ ਅਪਰ-ਲੇਅਰ ਵਰਕਸਪੇਸ macOS, Windows ਆਦਿ ਐਨਵਾਇਰਨਮੈਂਟ ਵਿੱਚ ਕਰਾਸ-ਪਲੇਟਫਾਰਮ ਕੰਪਾਈਲ ਅਤੇ ਚੈੱਕ ਪੂਰੇ ਕਰ ਸਕਦਾ ਹੈ।

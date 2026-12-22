# hio_linux

ຕັ້ງແດນຮຽ່ນ Linux ຂອງ hio runtime, ໃຫ້ທັງ `io_uring` ລູບປະຕິບັດການແບບສຳເຣັດການ ແລະ `epoll` ລູບປະຕິບັດການແບບພ້ອມ, ນຳໃຫ້ແກ່ລູບປະຕິບັດການ core ດຽວ: ການກວດຈັບ topology, ການຕັບຕື້ນລ່າງຖ້ຽວ, ສະໝອງໄຟລ໌ແປດໂຕ, TCP, ເຄີແນວ TLS, ການປະມຸນ UDP ແລະ ການເອກະພາບ segment, Unix domain socket ແລະ ອະນຸພັນ file ບໍ່ກຳນົດເວລາ.

ຜົນຜະລິດໜຶ່ງຈະເລືອກຕັ້ງແດນຮຽ່ນອັດຕະໂນມັດຕາມສະພາບແວດລ້ອມ runtime: ເຄີແນວໃໝ່ໃຊ້ `io_uring`, ເຄີແນວເກົ່າ ຫຼື ຮ່າງ container ຈຳກັດຈະກັບຄືນໃຊ້ `epoll`. ລູບທັງສອງແບບແບ່ງໃຊ້ຊຸດ type ທາງເງື່ອນດຽວກັນ, `LinuxDriver` ແລະ ຕົວແທນແຕ່ລະຕົ້ນແມ່ນ enum ຂອງຕັ້ງແດນຮຽ່ນທາງ compile-time, ຊັ້ນ protocol ບໍ່ຕ້ອງຮູ້ຈິງການຈັດການ.

ຄວາມຕ້ອງການຂອງ kernel ແບບສຳເຣັດການ ຈະຄັບໄວ້ buffer ແລະ ສະພາບຂອງເຄື່ອງສະແດງ ຈົນກ່ວາກັບຄືນ, ອັນຖ້ຽວລະບົບທຳມະດາກໍບໍ່ຢູ່ໃນ ring ເທື່ອ. `hio_linux` ເຊື່ອມ ring instance, ສະໝອງທີ່ຢູ່ໃນການ ແລະ buffer pool ເຂົ້າກັບ core worker ດຽວ, ແບ່ງໃຊ້ພຽງຕົວແທນການຕັບຕື້ນ `LinuxWake` ລ່າງຖ້ຽວ; ການຕັບຕື້ນໃຊ້ shared atomic flag ລ້າງກ່ອນ, core worker ໃນກຳປັບດຽວກັນສາມາດຮັບເຫດການສຳເຣັດຜ່ານ message ring ໄດ້ໂດຍກົງ.

## ຄຸນສົມບັດຫຼັກ

- ການປັບຕົວອັດຕະໂນມັດຕັ້ງແດນຮຽ່ນສອງຢ່າງ: `LinuxBackend` ປັບແຍກ auto, ແກ້ງ `io_uring` ແລະ ແກ້ງ `epoll`; ຮູບແບບ auto ຈະເກັບຜົນການກວດຈັບໃນ cache ສາມສະພາບຂອງກຳປັບ (ບໍ່ຮູ້, ໃຊ້ໄດ້, ບໍ່ໃຊ້ໄດ້). ເມື່ອບໍ່ຮູ້ ຈະກວດ `io_uring_disabled` ກ່ອນ ແລ້ວຈຶ່ງສ້າງ ring ຈິງ, ສຳເຣັດລົງໄວ້ໃຊ້ໄດ້, ຖືກຮ້າຍລົງໄວ້ບໍ່ໃຊ້ໄດ້; ເມື່ອໃຊ້ໄດ້ ຈະສ້າງ ring ໂດຍກົງ, ຖ້າຖືກ disable ໃນ runtime ຈະປັບລົງໄວ້ບໍ່ໃຊ້ໄດ້; ຖ້າບໍ່ໃຊ້ໄດ້ ຈະໃຊ້ `epoll` ໂດຍກົງ. ການຂາດຫາຍຊັບພະຍາກອນຊົ່ວຄາວພຽງກັບຄືນ, ບໍ່ປ່ຽນ cache.
- ລົ້ມເຫລວແມ່ນກັບຄືນ: ເມື່ອ `io_uring_setup` ກັບຄືນ `ENOSYS`, `EPERM`, `EACCES` ຫຼື `EINVAL` ຈະລົງໄວ້ບໍ່ໃຊ້ໄດ້ຖາວອນ ແລະ ປ່ຽນໃຊ້ `epoll`; ລະບົບທີ່ `io_uring_disabled=2` ບໍ່ກວດ. ຄວາມຜິດອື່ນນອກຈາກການຂາດຫາຍຊົ່ວຄາວ ຈະສົ່ງຂຶ້ນແບບເດືອດ ແລະ ບໍ່ເກັບໃນ cache.
- ຕົວແທນຫາຕັ້ງແດນຮຽ່ນແຕກຕ່າງກັນ ແຈ້ງຄວາມຜິດທັນທີ: ນຳ socket ຫຼື file ຂອງ loop `epoll` ໄປໃຫ້ driver `io_uring` ຈະໄດ້ຮັບ `InvalidInput`, ບໍ່ແຕກຕົວສະແດງທີ່ບໍ່ແມ່ນຂອງ loop ນັ້ນ.
- ບໍ່ໃຊ້ wrapper ຂອງ kernel interface: submission queue entry, completion queue entry ແລະ shared ring head ສະທ້ອນຕາມ kernel ABI ທຸກ byte, ກວດສອບຜ່ານ compile-time size ແລະ offset assertions, ບໍ່ຜ່ານ library ຈາກພາກສາມ
- ການປຽບປະສັງຄຸນສົມບັດແບບເລືອດເຊິ່ງ: ການ init ring ຈະ fallback flag `EINVAL` ຕາມ version ຂອງ kernel, opcode probe ແລະ ring descriptor registration ທຸກຂໍ້ຈະ enable ເມື່ອສາມາດໄດ້ ແລະ ກັບກ່ອນໄປ generic path ເມື່ອບໍ່ມີ
- ການຕື່ນຂ້າມ core ແບບປະສົມ: `LinuxWake` ຮັບ clear flag, `eventfd` ແລະ target ring descriptor; ເມື່ອ target core ບໍ່ແມ່ນ idle ຈະບໍ່ trigger system call, ຂ້າມ worker core ຈະໃຊ້ `IORING_OP_MSG_RING` zero-handle delivery ກ່ອນ, thread ທົ່ວໄປຈະ fallback `eventfd`
- ການຍົກເລີກ async ແລະ ການກວກແກ້ orphan: `OpFuture` ເມື່ອຖືກ drop ໃນ in-flight state ຈະ hand over buffer ownership ໄປຫາ slot context ແລະ queue async cancel, ເມື່ອ kernel delay-return ຈຶ່ງ release buffer, buffer ring borrowed block ຫຼື new receive descriptor
- ສົມທົບ-ລໍຖ້າຮອບດຽວ: ການຕັ້ງສະຖານະເຕືອນ ແລະ ການສົ່ງເຂົ້າສະໜາມຊົ່ວ່າງ ເຂົ້າສູ່ kernel ຮ່ວມກັນຜ່ານ `submit_and_wait(1, ...)` ດຽວກັນ, ຮອບລໍຖ້າບໍ່ຕ້ອງຈ່າຍ syscall ເພີ່ມອີກຄັ້ງສຳລັບການສົ່ງເຂົ້າ.
- ໃຊ້ຄືນ buffer ຊົ່ວ່າງ: ການເປີດ path ສັ້ນ ແລະ scatter-gather ບໍລິມາດນ້ອຍ ໃຊ້ຮ່ວມ `ScratchPool` ໃນ driver, path buffer ແລະ ຕາຕະລາງ `iovec` ຖືກໃຊ້ຄືນຕາມທຸກຮອບ, ເວລາໄດ້ວ ຈະຖືກລະລາຍຢ່າງເປັນຂັ້ນຕອນຕາມຂີດຈຳກັດເກັບຮັກສາ.
- ຄົ້ນຫາ slot ຄັ້ງດຽວ: ເຫດການສຳເລັດໃຊ້ `get_checked_mut` ຄັ້ງດຽວ ກວດສອບ generation ແລະ ເອີ້ນ slot ຕົ້ນຕໍ່, ເຫດການທີ່ຖືກລະລາຍ ຫຼື ຜ່າສະໄໝ ຈະຖືກຖ່າຍບໍ່ມີການຄົ້ນຫາຕາຕະລາງຊ້ຳ.
- ທຳລາຍໂດຍປະສານ: `LinuxFile` ແລະ `LinuxSock` ໃຊ້ຮ່ວມ `Rc<OwnedFd>` ໜ່ວຍດຽວ, ຂໍ້ມູນ in-flight ແຕ່ລະອັນຖື clone; `Drop` ແລ່ນຜ່ານ `file_drop` / `sock_drop` ທຳມະດາ ແລ້ວລະລາຍຢ່າງປອດໄພໃນ thread ທີ່ເອີ້ນ ໂດຍບໍ່ຕ້ອງແຈ້ງເພີ່ມໜ້າທີ່.
- ລະລາຍ idle ທີ່ມີເງື່ອນໄຂ: `has_dirty_reclaim` ຈະຖືກຕັ້ງເປັນ true ອີກທາງແດນໃດໜຶ່ງ: slab ມີໜ້າທີ່ທີ່ສາມາດລະລາຍໄດ້, ມີ reclaim hook ທີ່ຖືກຈັດທະນາ, ຫຼື buffer ຊົ່ວ່າງເກີນຂີດຈຳກັດເກັບຮັກສາ, ດັ່ງນັ້ນ loop ໄດ້ວ ສາມາດ block ຖາວອນໂດຍບໍ່ຕ້ອງ spin.
- ແຜ່ນ feature ແຍກອອກ: `uring`, `poll` ແລະ `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` ແຕ່ລະຕົ້ນ compilation ແຍກອອກເປັນເອກະລາດ; ລຸກເປົ້າທີ່ບໍ່ແມ່ນ Linux ຈະ compile ຂາຍ library ທຸ້ງ, ເຮັດໃຫ້ workspace ຊັ້ນເທິສາມາດສຳເຣັດການກວດສອບຫຼາຍ platform ໄດ້.
- ການກວດຈັບຮາດແວ ແລະ ສະພາບແວດລ້ອມ: ການກວດຈັບໂທໂພໂລຊີແບບແບ່ງປັນຈະອ່ານ `cpu_capacity` ຂອງແຕ່ລະ CPU ທີ່ໄດ້ຮັບອະນຸຍາດໃນການທ່ອງຜ່ານຄັ້ງດຽວກັນ, ໂດຍ snapshot ຈະໃຫ້ການຈັດປະເພດ Perf/Eff ສຸດທ້າຍໂດຍກົງ (ລາຍການ `/sys/devices/cpu_atom/cpus` ແລະ ຄ່າສູງສຸດ/ຕ່ຳສຸດຂອງ `cpu_capacity`; ຖ້າບໍ່ມີຂໍ້ມູນທັງສອງຢ່າງ ຈະຖືວ່າເປັນ Perf); ໂມດູນ `tune` ຈະກວດສອບໂຄ໊ຕາ CPU ຕາມສາຍລຳດັບບັນພະບຸລຸດຂອງ `cpu.max` ໃນ cgroup v2 ຂອງໂປຣເຊສນີ້ (ຫຼື `cpu.cfs_quota_us` ພາຍໃຕ້ການ mount `cpu,cpuacct` ໃນ v1), ແລະ ກວດສອບໂໝດກິນໄຟຕ່ຳຈາກລະດັບແພລດຟອມ ACPI ຫຼື ສະຖານະແບັດເຕີຣີ; `ProfileEnv` ຖືກປະກອບຂຶ້ນໂດຍຜູ້ສ້າງການດຳເນີນງານຂອງ `hio`, ໂດຍພົກພາພຽງຂະໜາດໜ້າພື້ນຖານ ແລະ ຄ່າທີ່ກຳນົດໄວ້ລ່ວງໜ້າ, ສ່ວນໂຄ໊ຕາ, ໂໝດກິນໄຟຕ່ຳ ແລະ snapshot ໂທໂພໂລຊີຈະຖືກປ່ຽນຄ່າໃນຂະນະທີ່ສ້າງ `HardwareProfile`. `probe_eff_cpu_li` ຈະໃຫ້ລາຍການຄອບເຊີທີ່ມີປະສິດທິພາບດ້ານພະລັງງານພາຍໃນການກວດຈັບຄັ້ງດຽວກັນ, `confine_eff_cpu` ຈະຈຳກັດ worker ທີ່ຖືກ block ໃຫ້ຢູ່ໃນຊຸດນີ້, `bind_local_numa` ຈະຕັ້ງຄ່າ `MPOL_PREFERRED` ໃຫ້ກັບໂນດ NUMA ຂອງຄອບເຊີທຳອິດທີ່ໄດ້ຮັບອະນຸຍາດ; ຜູ້ເອີ້ນໃຊ້ທີ່ມີໂທໂພໂລຊີຢູ່ແລ້ວຈະປ່ຽນໄປໃຊ້ `bind_local_numa_node` ເພື່ອລະບຸໂນດໂດຍກົງ; ຖ້າເຄີເນລບໍ່ສະໜັບສະໜູນ, ສິດທີ່ບໍ່ພຽງພໍ ຫຼື ໂນດຢູ່ນອກຂອບເຂດ ຈະສົ່ງຄືນ `false` ແລະ ບໍ່ເກີດຄວາມລົ້ມເຫຼວ.
- ອະນຸພັນ Linux ທົ່ວໄປ: topology, ໂມງ, signal engine, ການ scan directory ເປັນ batch, ການ spawn ກຳປັບ, shared memory, ການລາຍເຖິງ file ແລະ kernel TLS ເຮັດດ້ວຍໃນ [hio_linux_sys](https://docs.rs/hio_linux_sys) ຈຸດໃຕ້, crate ນີ້ພຽງຈຶ່ງຈຳກັດ contract ແລະ ຂຶ້ນໃໝ່ export.

## Feature gate

- ຄຸນສົມບັດໂດຍປົກກະຕິ (`uring`, `poll`): ສາມາດເລືອກໄດ້ສອງ backend
- `uring` (ພ້ອມທັງເປີດ `hio_uring`): ລູບແບບ completion ຂອງ `io_uring` ແລະ ຄ່າຄົງທີ່ຂອງຮັດສັງເຄາະ raw ring ຂອງ `hio_uring`
- `poll` (ພ້ອມທັງເປີດ `hio_epoll`): ລູບແບບ readiness ຂອງ `epoll`
- `net` (ພ້ອມທັງເປີດ `hio_posix/net`, `net` ສອງ backend): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` ທີ່ສອງ backend ໃຊ້ຮ່ວມກັນ; ແຖວສະລັອດໄຟລ໌ຄົງທີ່ຂອງ `io_uring`
- `tcp` (ພ້ອມທັງເປີດ `net`, `hio_posix/tcp`, `tcp` ສອງ backend): `TcpDriver`; ການຈັດການຮັບແພັກເກດດ້ວຍ buffer ring ຂອງ `io_uring` (ລວມທັງການເຕີມເຕັມໃໝ່ເມື່ອເກີດ `ENOBUFS`) ແລະ `SEND_ZC`, ການຂັບເຄື່ອນການສົ່ງ-ຮັບດ້ວຍ readiness ຂອງ `epoll`
- `ktls` (ພ້ອມທັງເປີດ `hio_linux_sys/ktls`): ການຕິດຕັ້ງກະລຸນາ `SOL_TLS` / `TCP_ULP`; ເມື່ອເປີດ `tcp` ຮ່ວມກັນ, `LinuxSock` ຈະຈັດການ `AsKtlsFd`; ຫຼັງຈາກເປີດຄຸນສົມບັດນີ້, `ktls_supported` ຈະລາຍງານຜົນການກວດຈັບ, `install_ktls` ຈະຕິດຕັ້ງກະລຸນາສົ່ງ-ຮັບຜ່ານ `install_ktls_stream`
- `udp` (ພ້ອມທັງເປີດ `net`, `hio_posix/udp`, `udp` ສອງ backend): `UdpDriver`, ການສົ່ງ-ຮັບເປັນກຸ່ມ, `set_ttl` / `dont_frag_ok` ແລະ ເສັ້ນທາງໄວແບບ non-blocking burst; `io_uring` ຍັງມີການແບ່ງສ່ວນ ແລະ ການລວມ GSO/GRO
- `uds` (ພ້ອມທັງເປີດ `net`, `hio_posix/uds`, `uds` ສອງ backend): ການຈັດການຂອງ `UdsDriver`, ການສ້າງການເຊື່ອມຕໍ່ແບບ asynchronous ດ້ວຍເສັ້ນທາງ `AF_UNIX` ແລະ ແອບສະແຕຣັກເຊັດໂຊເຄັດ, ພ້ອມທັງການສົ່ງ-ຮັບ
- `fs` (ພ້ອມທັງເປີດ `hio_posix/fs`, `hio_linux_sys/fs`, `fs` ສອງ backend): `LinuxFile`, ການອ່ານ-ຂຽນແບບຈຳກັດຈຸດຂອງ `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, ການຈັດສັນລ່ວງໜ້າ ແລະ ການຈັດການໄດເຣັກທໍຣີ
- `signal` (ພ້ອມທັງເປີດ `hio_posix/signal`, `hio_linux_sys/signal`, `signal` ສອງ backend): `SignalDriver`, `LinuxSignal`; `sigaction` handler ແລະ ສະລັອດໄດສະຄຣິບຕົກລະບາຍທີ່ໃຊ້ຮ່ວມກັນໂດຍສອງ backend
- `shm` (ພ້ອມທັງເປີດ `hio_linux_sys/shm`, `shm` ສອງ backend): `ShmDriver` ແລະ `LinuxShm`
- `proc` (ພ້ອມທັງເປີດ `hio_linux_sys/proc`, `proc` ສອງ backend): `ProcSpawnDriver`, `proc_spawn` ແລະ `proc_kill`
- `tty` (ພ້ອມທັງເປີດ `hio_posix/tty`, `tty` ສອງ backend): `TtyDriver` ແລະ `PosixRawGuard`
- `watch` (ພ້ອມທັງເປີດ `hio_linux_sys/watch`, `watch` ສອງ backend): `WatchDriver`, ການຕິດຕາມໄດເຣັກທໍຣີ, ການລໍຖ້າການອອກຈາກຂອງໂປຣເຊສ, ການລໍຖ້າໄດສະຄຣິບດິບ ແລະ `LinuxMountWatch` / `LinuxMountWatchHandle`

ຕ້ອງມີ `uring` ຫຼື `poll` ໂດຍໜ້ອຍໜຶ່ງ, ສັ້ນນີ້ Linux target ຈະ compile ວັນ. ເມື່ອເປີດ `fs` ແລະ `tcp` ດ້ວຍກັນ, `LinuxDriver` ຈະເຮັດ `SendFileDriver` ເພີ່ມ: `io_uring` ໃຊ້ pipe pool ຜ່ານ `splice`, `epoll` ໃຊ້ `sendfile`.

## ແຜນທີ່ file

crate ນີ້ປັດໄວ້ພຽງການເລືອກຕັ້ງແດນຮຽ່ນ ແລະ ຊັ້ນ portable handle, ການສ້າງລູບປະຕິບັດການທັງສອງແບບຢູ່ໃນ backend crate ຂອງແຕ່ລະຕົ້ນ.

- `src/lib.rs`: module organization, feature gate ແລະ public exports ຂອງ crate root
- `src/tune.rs`: ແບບ core P/E ແລະ ລາຍຊື່ effective core, cgroup CPU quota, ສະພາບ low-power ແລະ ການກວດຈັບ NUMA local binding.
- `src/select/mod.rs`: ການເລືອກ `LinuxBackend`, ການກວດຈັບເທື່ອດຽວ, ການສົ່ງຕໍ່ສັນຍາລັກຂອງ `LinuxDriver` / `LinuxWake` / `LinuxPlatform` ແລະ ລາຍການ enum ຂອງ handle ຕ່າງໆ; ແມັໂຄໂຣແບບປະກາດເຊັ່ນ `forward!`, `forward_pair!`, `forward_async_triple!` ຈະສ້າງການຈັດການສົ່ງຕໍ່ຕາມແຕ່ລະ variant.
- `src/select/cache.rs`: ການເຊື່ອງສະຖານະ 3 ລະດັບຂອງຄວາມສາມາດໃນການໃຊ້ `io_uring` ໃນລະດັບໂປຣເຊສ (ບໍ່ຮູ້, ໃຊ້ໄດ້, ໃຊ້ບໍ່ໄດ້), ໂດຍ worker core ທຸກໂຕຈະແບ່ງປັນຜົນການກວດຈັບຄັ້ງດຽວກັນ.
- `src/select/fut.rs`: ສົ່ງ future ໂດຍກົງຕາມ backend, ບໍ່ຫໍ່ຢູ່ໃນ coroutine ອີກຊັ້ນໜຶ່ງ, ຈຶ່ງຫຼຸດການ polling ເພີ່ມອີກຄັ້ງ ແລະ ມາຊີນສະຖານະທີ່ຊ້ຳຊ້ອນອອກ.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` ທີ່ສອງ backend ໃຊ້ຮ່ວມກັນ, ພ້ອມທັງການຕິດຕັ້ງ `AsKtlsFd` key ຂອງ `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: ສົ່ງໂອນ driver contract ແຕ່ລະຕົ້ນຕາມຕັ້ງແດນຮຽ່ນປັດຈຸບັນໄປຫາ `io_uring` ຫຼື `epoll`.
- ໂທໂປໂລຊີ, ນາຍົກ, ເຄື່ອງຈັກສັນຍານ, ການສະແກນໄດເຣັກທໍຣີແບບກຸ່ມ, ການສ້າງໂປຣເຊສ, ໜ່ວຍຄວາມຈຳແບ່ງປັນ, ການຕິດຕາມໄຟລ໌ ແລະ TLS ເຄີເນລ ຖືກຈັດການໂດຍ hio_linux_sys, ຮາກຂອງ crate ພຽງແຕ່ສົ່ງອອກຄືນ `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` ແລະ ອິນເຕີເຟດ kTLS.
- `io_uring` ການສ້າງແບບສຳເຣັດການ (kernel ABI, ring, cancellation, wake, socket, buffer ring ແລະ file primitives) ຢູ່ໃນ [hio_uring](https://docs.rs/hio_uring).
- `epoll` ການສ້າງແບບພ້ອມ ຢູ່ໃນ [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: cross-thread wake, async nop ແລະ timeout buffer return demonstration

## ການໃຊ້ ແລະ interface

ຕົວຢ່າງແບບ full-runnable ຕາມນີ້ກ່ຽວກັບ `examples/wake_cancel.rs`:

```rust
//! ການຕັບຕື້ນປະສົມ, ອະນຸພັນ async no-op ແລະ ການຄາດຫວັງ buffer ກັບຄືນ ຢູ່ເທິງ Linux event loop ດຽວ.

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

  /// ລູບ io_uring.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// ການ run demo.
  pub fn run() -> io::Result<()> {
    // ອະນຸພັນ raw no-op ແລະ ສະໝອງ timeout ມີພຽງໃນຕັ້ງແດນຮຽ່ນແບບສຳເຣັດການ.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // ອັນຖ້ຽວລະບົບທຳມະດາບໍ່ຄຸ້ມ ring, ດັ່ງນັ້ນໄດ້ພຽງເພີ່ມ event count ໄດ້.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // ອະນຸພັນ no-op ສຳເຣັດຜ່ານ loop ດຽວກັນ.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // ການ timeout ຈະຮັກສາ buffer ໃຫ້ມີຊີວິດ, ເວລາສຸດຈະກັບຄືນແບບເດືອດ.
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

### ການເລືອກຕັ້ງແດນຮຽ່ນ

- `LinuxBackend::Auto` ເດີມຈະກວດຈັບອັດຕະໂນມັດ: ຕົວແປງໝວດ `HIO_LINUX_BACKEND` ລ້າງກ່ອນ, ດັ່ງນັ້ນອ່ານ `/proc/sys/kernel/io_uring_disabled`, ສຸດທ້າຍໃຊ້ `io_uring_setup` ຈິງຄັ້ງໜຶ່ງຢືນຢັນ; ring ທີ່ສ້າງສຳເຣັດຈະໃຊ້ໄດ້ທັນທີ, ບໍ່ສ້າງ ring ກວດຈັບເພີ່ມ.
- `HIO_LINUX_BACKEND` ຮັບ `auto`, `uring`, `io_uring`, `epoll` ແລະ `poll`, ຄ່າອື່ນກັບຄືນ `InvalidInput`.
- `LinuxDriver::with_backend` ສາມາດແກ້ງຕັ້ງແດນຮຽ່ນໂດຍກົງໄດ້; ຖ້າຮ້ອງຂໍຕັ້ງແດນຮຽ່ນທີ່ບໍ່ໄດ້ compile ເຂົ້າມາ ຈະກັບຄືນ `Unsupported`.
- `LinuxDriver::backend` ກັບຄືນ `IoUring` ຫຼື `Epoll` ທີ່ໃຊ້ຈິງ.
- `LinuxPlatform::new_driver` ເທົ່າກັບ `LinuxDriver::new`, ໃຊ້ mode auto.

### ການຕໍ່ driver ຫຼັກ ແລະ cross-core wake

- `LinuxPlatform` implement `Platform`, ໃຊ້ `new_driver` ສ້າງ `Rc<LinuxDriver>` ທີ່ bind ກັບ thread ທີ່ກຳລັງໃຊ້ ແລະ `LinuxWake` ທີ່ສາມາດ pass ຂ້າມ thread
- `LinuxDriver` ຈັດການ `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) ແລະ ສະໜອງ `cfg`, `live_slot_cnt`, `as_uring` ແລະ `as_epoll`. ເມທອດແບບສຳເລັດ ແລະ ເມທອດສັງເກດລູບ (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) ເປັນຂອງລູບແຕ່ລະແບບ, ຫຼັງຈາກໄດ້ `UringDriver` ຜ່ານ `as_uring()` ແລ້ວ ຈຶ່ງເອີ້ນໃຊ້.
- `LinuxWake` ເຮັດ `RemoteWake`, `wake` ໃຫ້ຖ້ຽວທຳມະດາໃຊ້, `wake_from_core` ເມື່ອຖ້ຽວ caller ເກັບ driver ື້ນ ແລະ ສອງຂາງແມ່ນ `io_uring` ທັງໆ ຈະເລືອກໃຊ້ message ring ຊຳລະໂດຍກົງກ່ອນ, ສັ້ນນີ້ກັບໄປໃຊ້ `eventfd`.

### Topology probing ແລະ clock

- `LinuxTopo` implement `Topology`, ຕົກລົງ system CPU, NUMA nodes, SMT groups ແລະ cpuset/cgroup limits ແລະ ປະກອບ core affinity binding
- `LinuxClock` implement `Clock`, `mono_now_ns` ຄືນ monotonic nanosecond timestamp
- `platform::IS_NATIVE` ສະແດງວ່າ build ນີ້ target ເປັນ Linux platform ຫຼືບໍ່

### General socket ແລະ fixed file table

ຕ້ອງ enable `net` feature

- `UnboundSock` ຄຸ້ມ raw socket descriptor ທີ່ຍັງບໍ່ bind ເຂົ້າກັບ event loop ດີເລີ່ງ (ເຮັດ `AsRawFd` ແລະ `AsFd`, `domain` / `sock_type` ເບິ່ງ protocol family ແລະ ຕົວ), ສາມາດຍ້າມໄປ target core ໄດ້ຜ່ານ `sock_adopt`.
- `LinuxSock` ສ້າງຈາກ variant ຂອງ `io_uring` ຫຼື `epoll`, ໃຫ້ `raw_fd`, `domain`, `sock_type` ແລະ `detach_fd`; variant ຂອງ `io_uring` ອີກມີ fixed file slot index `fixed_idx`, ຕາມ ownership drop ຈະ auto-unregister ສະໝອງ ແລະ ຕັ້ງຕົວສະແດງ.
- `LinuxBufPool`, `LinuxManagedBuf` ແລະ `LinuxManagedBufRaw` ສະໜອງບັບເຟີຮັບຂໍ້ມູນທີ່ຈັດການຕາມເດີ່ນໜ້າ, ສັງເກດ `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, ແລະ ສາມາດ `alloc` ແຈກຈ່າຍໄດ້ໂດຍກົງ (ສົ່ງຄືນ `IoResult`); ເມື່ອເປີດ `tcp` ຮ່ວມກັນ, ຮູບແບບ `io_uring` ຍັງມີ `pbuf_active`, `pbuf_inc` ແລະ `enobuf_cnt`; ສາມຄ່າສັງເກດນີ້ຈະສົ່ງຄືນ `None` ຫຼາຍເດີ່ນຂອງ `epoll` (ເບື້ອງຫຼັງແບບສຳເລັດແລ້ວບໍ່ມີ provided buffer ring), ເດີ່ນແບບສ�
- ຕັ້ງແດນຮຽ່ນທັງສອງຂອງ `LinuxDriver` ເຮັດ `NetDriver`（`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, ເດີມ `sock_drop`）; ການ observe ຕາບ້ານ fixed file（`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`）ຕາມ `epoll` ຈະກັບຄືນສູນ.

### TCP transfer ແລະ kernel crypto

- ເມື່ອ enable `tcp` feature, `LinuxDriver` ຈະ implement `TcpDriver`, ລວມ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (support TFO connect), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ແລະ `tcp_shutdown`
- ເມື່ອເປີດໃຊ້ທັງ `tcp` ແລະ `ktls` ພ້ອມກັນ, ຈະສົ່ງອອກຄ່າຄົງທີ່ `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` ແລະ ຊຸດໂຄງສ້າງ `TlsCryptoInfo`. ການຈັດການ `AsKtlsFd` ຂອງ `LinuxSock` ໃຊ້ `ktls_supported` ເພື່ອລາຍງານຜົນຄັດເກັບຂອງ `probe_kernel_tls`, ແລະ `install_ktls` ຈະສັກເຂົ້າກີລະສັງເຄາະການສົ່ງ-ຮັບ ຫຼັງຈາກ `install_ktls_stream` ປະຕິເສດ handle ທີ່ບໍ່ແມ່ນແບບ stream.

### UDP batching ແລະ segment aggregation

ຕ້ອງ enable `udp` feature

- `LinuxDriver` ຈັດການ `UdpDriver`, ລວມມີການກຳນົດຄ່າແບບ sync (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), ການຮັບ-ສົ່ງແບບ async ທັງແບບແພັກເກດດຽວ ແລະ ແບບກຸ່ມ (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ແລະ ເສັ້ນທາງໄວແບບບໍ່ລໍຖ້າ (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- ຂີດຈຳກັດສູງສຸດຕໍ່ແຕ່ລະ batch ຖືກກຳນົດໂດຍຄວາມຈຸຂອງ batch, ຂີດຈຳກັດຂະໜາດ payload ຕໍ່ແພັກເກດດຽວຂອງ GSO ຈະຫຼຸດລົງຕາມປະເພດ protocol ໄປເຖິງ IPv4 65507 ໄບຕ໌ / IPv6 ດັງເດີມ 65487 ໄບຕ໌ (ຖ້າ probe `gso_max_seg` ລົ້ມເຫຼວ ຫຼື ຖືກຫຼຸດລະດັບ, ຈະສົ່ງຄືນຄ່າ 1); ຖ້າ kernel ບໍ່ຮອງຮັບ `UDP_SEGMENT` ຫຼື ລາຍງານຂໍ້ຜິດພາດເນື່ອງຈາກເກີນຂີດ, ຈະແບ່ງຂໍ້ມູນໂດຍອັດຕະໂນມັດ ຫຼື ປ່ຽນໄປໃຊ້ເສັ້ນທາງ `sendmmsg` ເພື່ອສົ່ງ.

### Unix domain socket

ຕ້ອງ enable `uds` feature

- `LinuxDriver` implement `UdsDriver`, ປະກອບ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ແລະ `uds_shutdown`, support path ແລະ abstract namespace sockets

### File operations ແລະ zero-copy send

- ເມື່ອເປີດ feature `fs` ຈະ export `LinuxFile`（`raw_fd` ແລະ `AsRawFd`）, `LinuxDriver` ເຮັດ `FsDriver`, `Cap::direct_io` ເປັນ true, `file_open`, `file_read_at`, `file_write_at`, `file_sync`（ຕາມ `io_uring` ໃຊ້ `SyncMode::Data` ແລະ `SyncMode::Barrier` ໄປ `IORING_FSYNC_DATASYNC`, ຕາມ `epoll` ໃຊ້ `fdatasync` ຕາມກັນ, `SyncMode::Full` ໄປ `fsync`）, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ເດີມ `file_drop`, ແລະ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- ເມື່ອເປີດ `fs` ແລະ `tcp` ດ້ວຍກັນ, `LinuxDriver` ເຮັດ `SendFileDriver::send_file_raw`: `io_uring` ຈະ cache pipe ສອງຝ່ຢູ່ໃນ core ແລະ ໃຊ້ `splice` ຍ້າມ file range ໄປຫາ streaming socket ໂດຍ async, `epoll` ປ່ຽນໃຊ້ `sendfile(2)` ສຳເຣັດການສົ່ງ zero-copy ດຽວກັນ.
- `io_uring` ຮອງຮັບ fixed buffer: `register_buf_li` ໃຊ້ `IoSliceRaw` list ນຳໃສ່ `IORING_REGISTER_BUFFERS`, `file_read_fixed_at` ແລະ `file_write_fixed_at` ໃຊ້ slot index ໄປ `READ_FIXED` / `WRITE_FIXED`, ປັດ overhead ຂອງ lock page ໃນທຸກຄັ້ງທີ່ສົ່ງ; `unregister_buf_li` ຕັ້ງບໍ່ໃຊ້, ເວລາ driver ສິ້ນສຸດ ກໍ auto-unregister ກ່ອນຈະ close ring.
- `register_buf_li` ເປັນວິທີ `unsafe`: ເວລາ register ທີ່ address ແລະ ວັດຊາ buffer ຕ້ອງຍັງມີປະສິດທິພາບ, ບໍ່ໄດ້ຖືກ free ຫຼື ຈັດໃໝ່. ຕັ້ງແດນຮຽ່ນ `epoll` ບໍ່ມີ fixed buffer table, register ກັບຄືນ `Unsupported`, unregister ເປັນ no-op.

### ການ cross-build ທີ່ບໍ່ແມ່ນ Linux

ຕາມ target ທີ່ບໍ່ແມ່ນ Linux ຈະບໍ່ export driver, network ແລະ file type, crate body ທຸ້ງ, ເຮັດໃຫ້ workspace ຊັ້ນເທິສາມາດ compile ແລະ ກວດສອບຫຼາຍ platform ໄດ້ໃນ macOS, Windows ແລະ ອື່ນໆ.

# hio_linux

hio хөдөлгөөний Linux хойд тал, `io_uring` гүйцэтгэл түрхэн үйл явдлын мөчир болон `epoll` бэлэн түрхэн үйл явдлын мөчир нэгтгэн, нэг цонхны гүйцэтгэлд тополуцийн илрүүлэлт, хэсэг хоорондын ямаралтын үйлдэл, тогтмол файл цонхны байрлал, TCP, цөмний TLS, UDP цөөнлөг боловсруулалт болон хуваалт нэгтгэл, Unix мужийн зохил болон файлын асинхрон анхан эдллийг хангадаг.

Нэг төлбөр нь хөдөлгөөний орчинд автоматаар хойд талыг сонгодог: шинэ цөм нь `io_uring` замаар, хуучин цөм эсвэл хязгаарлагдмал бүрхүүлэгч нь `epoll` руу буцна. Хоёр мөчир нь нэг хуваагддаг нээлттэй төрлийг хуваасан, `LinuxDriver` болон бүх зэрэглэл нь компиляцийн үеийн хойд талын тоолол, протоколын давхарга нь бодит гүйцэтгэлийг мэдэх шаардлагагүй.

Гүйцэтгэл түрхэн цөмний хүсэлт буцаахаас өмнө хэсэг хугацаанд дутуулагдмол болон тайлбарын төлвийг барьсаар байна, энгийн системийн хэсэг нь аль ч гэрэнд багтдаггүй. `hio_linux` нь гэрний загвар, дундаас явсан цонх болон дутуулагдмолын цөөнлийг нэг ажиллалт цонхны хөдөлгөөнд тогтмол болгож, зөвхөн хэсэг хоорондын ямаралтын зэрэглэл `LinuxWake`-ийг хуваалдаг; ямаралт нь түрхүүн атомич ямаралтын тэмдэглэлийг ухаж, нэг процессийн ажиллалт цонх нь шууд мессежийн гэрээр гүйцэтгэл үйл явдлыг хэргэлдэж чадна.

## Үндсэн онцлогууд

- Хоёр хойд талын автоматаар тохиргох: `LinuxBackend` нь автоматаар, шаардлагатай `io_uring` болон шаардлагатай `epoll`-ийг ялгаж; автоматаар нь илрүүлэлтийн дүнг process түвшний гурван төлвийн хаяхад (мэдэгдэжгүй, боломжтой, боломжгүй) хадгалдаг. Мэдэгдэжгүй үед эхлээд `io_uring_disabled`-ийг шалгаж дараа нь бодит гэр барьж, амжилттай бол боломжтой гэж тэмдэглэж, чадварын таслалтаар боломжгүй гэж тэмдэглэх; боломжтой үед шууд гэр барьж, хөдөлгөөний үед таслалт бол боломжгүй гэж дахин тэмдэглэх; боломжгүй үед шууд `epoll` замаар. Түрхүүн нөөцнүүдийн цэлүүр зөвхөн буцаж, хаягаа өөрчлөхгүй.
- Алдаагаар буцаах: `io_uring_setup` нь `ENOSYS`, `EPERM`, `EACCES` эсвэл `EINVAL`-ийг буцаах үед тогтмол боломжгүй гэж тэмдэглэж `epoll`-д шилжүүлнэ; `io_uring_disabled=2` систем илрүүлэлт хийхгүй. Түрхүүн цэлүүргээс бус өөр алдаа бүтэн дээш буцааж хаягддаггүй.
- Зэрэглэл хоёр хойд талын хооронд шууд алдаа: `epoll` мөчирний зохил эсвэл файл нь `io_uring` хөдөлгөөнд өгөгдөх үед `InvalidInput` авах ба тухайн мөчирний тайлбартай хоцрохгүй.
- Wrapper-гүй kernel интерфейс: SQE, CQE болон shared ring head-ийг kernel ABI-д байт бүрээрээ тодорхойлж, compile-time size болон offset assertion-аар шалгадаг, гуравдугаар талын wrapper library-г ашиглахгүй.
- Нэг алхам алхамаар feature negotiation: ring init-ийн үед kernel version-ийн дэмжлэгийн түвшинд тулгуурлан `EINVAL` flag-аар буцна, opcode probe болон ring descriptor registration-ийг бүрэн ашиглахыг оролдсон бөгөөд барагдахгүй үед нийтлэг замд буцна.
- Nэгдсэн cross-core wake: `LinuxWake` нь wake flag, `eventfd` болон target ring descriptor-ийг агуулна; target core хэвтээгүй үед syscall үүсгэхгүй, cross work-core-д эхний ээлжээр `IORING_OP_MSG_RING` zero-handle delivery-г ашиглах бөгөөд энгийн thread нь `eventfd`-д буцна.
- Асинхрон cancel болон orphan reclaim: `OpFuture` in-flight төлөвт хаягдах үед buffer ownership-ийг slot context-д шилжүүлж async cancel-ыг queue-д оруулна, kernel delay-тэй return болсноос хойш buffer, buffer ring-ийн borrow block эсвэл шинэ receive descriptor-ийг чөлөөлнө.
- Нэг удаагийн илгээлтийн хүлээлт: Ямар polling ба түр хугацааны илгээлт нэг `submit_and_wait(1, ...)`-ээр нийлүүлэгдэн kernel-д орж, хүлээх тойрог илгээлтийн нэмэлт syscall хийхгүй.
- Бичил бүфферийг дахин ашиглах: Богион зам дарааллыг нээх болон жижиг scatter-gather нь driver доторх `ScratchPool`-ийг хамтын ашигладаг; зам бүффер болон `iovec` хүснэгт тойрог бүрт дахин ашиглагдаж, сул байх үед хадгалалтын дээд хэмжээгээр хяналттайгаар чөлөөлөгддөг.
- Нэг удаагийн slot хайлт: Бүрэн дуусах үйл явдал нэг `get_checked_mut`-ээр нэгэн зэрэг үеийг баталгаажуулж slot-ийг авдаг; чөлөөлсөн эсвэл хугацаа нь дууссан бүрэн дуусах үйл явдлыг шууд хаяж, хүснэгтийг давтлан хайхгүй.
- Нийлбэрлэгдсэн задгайлт: `LinuxFile` ба `LinuxSock` нь нэг `Rc<OwnedFd>`-ийг хамтын ашигладаг, явдалтай үйлдлүүд тус бүр нь clone барьдаг; `Drop` нь анхны `file_drop` / `sock_drop`-ээр дуудагч урсгал дотор аюулгүйгаар чөлөөлөгдөн, даалгавар дараалалд оруулахгүй.
- Нөхцөлт сул байдал дахь чөлөөлөлт: `has_dirty_reclaim` нь зөвхөн slab-д чөлөөлж болох хуудас гарсан, чөлөөлөлтийн hook бүртгэгдсэн эсвэл түр хугацааны бүффер хадгалалтын дээд хэмжээг дагаж хэтэрсэн үед л true болгоно; тул сул байдлын хугарч нь хязгааргүйгээр block хийж хугаралгүй явах боломжтой.
- Зэргэлцээгүй онцлог хэсэг: `uring`, `poll` болон `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` тус бүр тусдаа хяналттайгаар компиляц хийгдэж; Linux бус зорилтууд хоосон сан болж, дээд давхаргын ажлын орон зайг нэг цонхны шалгалтыг дуусгах боломжийг баталгаажуулна.
- Хардуер болон орчны судалгаа: Нийтлэг топологийн судалгаа нэг явцдаа зөвшөөрөгдсэн бүх CPU-ийн `cpu_capacity`-г уншиж, хуудас нь эцсийн Perf/Eff ангиллыг шууд олгодог (`/sys/devices/cpu_atom/cpus` жагсаалт болон `cpu_capacity`-ийн хэмжигдэхүүн; мэдээлэл байхгүй бол Perf гэж үзнэ); `tune` модуль энэ процессийн cgroup v2-ийн `cpu.max` (эсвэл v1 `cpu,cpuacct` хавсаргаанд `cpu.cfs_quota_us`) эцгүүдийн чингээгээр CPU хязгаарыг тодорхойлж, ACPI платформын түвшин эсвэл хувийн батареийн төлөвөөр дорой хүчдлийн горимыг тодорхойлдог; `ProfileEnv`-ийг `hio`-ийн ажиллагааны бүтээгч цуглуулж, зөвхөн суурь хуудасны хэмжээ болон урьдчилсан тохирлыг агуулж, хязгаар, дорой хүчдэл болон топологийн хуудас нь `HardwareProfile`-ийг гаргаж авах үед хөрвүүлэн тооцогддог. `probe_eff_cpu_li` нэг судалгааны явцад энергийн үр ашигтай зөгийн жагсаалтыг олгож, `confine_eff_cpu` хөшиглөгч worker-ийг уг олонлог дээр хязгаарлаж, `bind_local_numa` эхний зөвшөөрөгдсэн зөгийн NUMA тасалгааг `MPOL_PREFERRED`-д тохиргож, топологийг ашиглаж буй дуудлага тал `bind_local_numa_node`-д тасалгааг шууд зааж өгнө; дотоод дэмжихгүй, ийц хүрэлцэхгүй эсвэл тасалгаа гадны үед `false` буцааж амжилтгүй болохгүй.
- Хуваагддаг Linux анхан эдлэл: топологи, цаг, дохионы хөдөлгүүр, цөөнлөг хүснэгтийн скан, процессын ялгаварлалт, хуваагддаг дутуулагдмол, файлын чухлуулт болон цөмний TLS нь [hio_linux_sys](https://docs.rs/hio_linux_sys)-д нэгтгэн гүйцэтгэгдэж, энэ crate зөвхөн гэрээ холболт болон дахин гаргахыг хийх.

## Feature gate-үүд

- Гадны онцлогууд (`uring`, `poll`): Хос backend-ийг сонгох боломжтой
- `uring` (`hio_uring`-ийг хамт асаана): `io_uring` гүйцэтгэл бүтэн мөчир болон `hio_uring`-ийн суурь мөчрийн үйлдлийн код тогтмолууд
- `poll` (`hio_epoll`-ийг хамт асаана): `epoll` бэлэн байдал мөчир
- `net` (`hio_posix/net`, хоёр backend-ийн `net`-ийг хамт асаана): Хоёр backend-д нийтлэг `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`; `io_uring` суурь файлын орон зайн хүснэгт
- `tcp` (`net`, `hio_posix/tcp`, хоёр backend-ийн `tcp`-ийг хамт асаана): `TcpDriver`; `io_uring` дэлгүүрийн мөчрийн удирдлагад буцаж авах ( `ENOBUFS`-ийг дахин нөхөхөөр ) болон `SEND_ZC`, `epoll` бэлэн байдалд удирдах илгээх/авалт
- `ktls` (`hio_linux_sys/ktls`-ийг хамт асаана): `SOL_TLS` / `TCP_ULP` түлхүүр сууриа; `tcp`-ийг хамт асаасан үед `LinuxSock` нь `AsKtlsFd`-ийг хэрэгжүүлж, уг онцлог асаасны дараа `ktls_supported` судалгааны үр дүнг тайлан гаргаж, `install_ktls` нь `install_ktls_stream`-ээр илгээх/авалтын түлхүүр суурина
- `udp` (`net`, `hio_posix/udp`, хоёр backend-ийн `udp`-ийг хамт асаана): `UdpDriver`, хөдөлгөөнт илгээх/авалт, `set_ttl` / `dont_frag_ok` болон хөшиглөлгүй дэлгүүр хурдан зам; `io_uring` дээрх GSO/GRO хэсэглэл/нэгдүүлэлт
- `uds` (`net`, `hio_posix/uds`, хоёр backend-ийн `uds`-ийг хамт асаана): `UdsDriver` хэрэгжилт, `AF_UNIX` замаас болон абстракт сокет-ийн асинхрон холболт/илгээх/авалт
- `fs` (`hio_posix/fs`, `hio_linux_sys/fs`, хоёр backend-ийн `fs`-ийг хамт асаана): `LinuxFile`, `FsDriver` тогтмол байрлалд унших/бичих, `O_DIRECT`, `fsync`/`fdatasync`, урьдчилан заагаж авах болон каталогийн удирдлага
- `signal` (`hio_posix/signal`, `hio_linux_sys/signal`, хоёр backend-ийн `signal`-ийг хамт асаана): `SignalDriver`, `LinuxSignal`; Хоёр backend-д нийтлэг `sigaction` боловсруулагч болон идэвхжүүлэх дүрвэр орон зай
- `shm` (`hio_linux_sys/shm`, хоёр backend-ийн `shm`-ийг хамт асаана): `ShmDriver` болон `LinuxShm`
- `proc` (`hio_linux_sys/proc`, хоёр backend-ийн `proc`-ийг хамт асаана): `ProcSpawnDriver`, `proc_spawn` болон `proc_kill`
- `tty` (`hio_posix/tty`, хоёр backend-ийн `tty`-ийг хамт асаана): `TtyDriver` болон `PosixRawGuard`
- `watch` (`hio_linux_sys/watch`, хоёр backend-ийн `watch`-ийг хамт асаана): `WatchDriver`, каталогийн хяналт, процесс дуусалтыг хүлээх, суурь дүрвэр хүлээх болон `LinuxMountWatch` / `LinuxMountWatchHandle`

`uring` эсвэл `poll`-ын аль нэгэн нь хамгийн багадаа шаардагдах ба өөр эсвэл Linux зорилт компиляц алдаа гарах. `fs` болон `tcp`-ийг нэгтгэн нээх үед `LinuxDriver` нь нэмэлтээр `SendFileDriver`-ийг гүйцэтгэнэ: `io_uring` нь хөргүүрлэг цонхны `splice` замаар, `epoll` нь `sendfile` замаар.

## Файлын бүтэц

Энэ crate нь зөвхөн хойд талын сонголты болон шилжих зэрэглэлийн давхаргыг хадгалж, хоёр үйл явдлын мөчрийн гүйцэтгэл нь тус тусын хойд талын crate-д байрладаг.

- `src/lib.rs`: module organization, feature gate болон crate root public export.
- `src/tune.rs`: P/E цонхны төрөл болон бага идэвхлэгдлийн цонхны жагсаалт, cgroup CPU хуваари, бага идэвхлэгдлийн төлөв болон NUMA орон нутгийн холболтын илрүүлэлт.
- `src/select/mod.rs`: `LinuxBackend` сонголт, нэг удаагийн судалгаа, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` болон бүх эдлэгч enum-ын гэрээг шилжүүлэх; `forward!`, `forward_pair!`, `forward_async_triple!` гэх мэт дэкларатив максууд хувилбараар шилжүүлэх хэрэгжилтийг үүсгэнэ.
- `src/select/cache.rs`: Процессийн түвшний `io_uring` боломжтой байдалын гурван төлөвийн кэш (сонгоггүй, боломжтой, боломжгүй), бүх ажиллагааны зөг ижил судалгааны дүнг нийтлэн ашиглах.
- `src/select/fut.rs`: Backend-ээр шууд future-ийг шууд хаях, нэг давхар coroutine-оор хаажгүй, нэмэлт нэг polling болон давхардсан төлөвийн машиныг хамгааж хадгална.
- `src/select/net.rs`: Хоёр backend-д нийтлэг `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw`, мөн `LinuxSock`-ийн `AsKtlsFd` түлхүүрээр сууриа.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Тус бүрийн хөдөлгүүрийн гэрээг одоо хэрэглэж буй хойд талыгаар `io_uring` эсвэл `epoll`-д дамжуулах.
- Топологи, цаг, дохионы движок, каталогийн багц скан, процессын уралдаан, хуваалцсан санах ойн систем, файлыг хянах болон ядроны TLS-ийг hio_linux_sys хэрэгжүүлдэг. Crate-ийн үндсэн нэр зай нь зөвхөн `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` болон kTLS интерфэйсийг дахин гаргаж өгнө.
- `io_uring` гүйцэтгэл түрхэн гүйцэтгэл (цөмний ABI, гэр, цуцлах, ямаралт, зохил, дутуулагдмол гэр болон файлын анхан эдлэл) нь [hio_uring](https://docs.rs/hio_uring)-д байрладаг.
- `epoll` бэлэн түрхэн гүйцэтгэл нь [hio_epoll](https://docs.rs/hio_epoll)-д байрладаг.
- `examples/wake_cancel.rs`: cross-thread wake, async nop болон timeout buffer return demo.

## Хэрэглээ болон interface

Дараах бүрэн ажиллах жишээ нь `examples/wake_cancel.rs`-тэй мөн бүрт:

```rust
//! Нэг Linux үйл явдлын мөчир дээр холимог ямаралт, асинхрон хоосон үйлдэл болон хугацаа хэтэрсэн дутуулагдмол буцаах.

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

  /// io_uring давталт.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Хөдөлгөөний демонстраци.
  pub fn run() -> io::Result<()> {
    // Анхан хоосон үйлдэл болон хугацаа хэтэрсэн цонхны байрлал зөвхөн гүйцэтгэл түрхэн хойд талд байдаг.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Энгийн системийн хэсэг нь гэр барьдаггүй учраас зөвхөн үйл явдлын тооллыг дээшлүүлж чадна.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Асинхрон хоосон үйлдэл нь ижил мөчрөөр гүйцэтгэгдэнэ.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Хугацаа хэтэрх нь дутуулагдмолыг амьд болгож, хугацаа дуусаж хүрсэн үед өгөгдсөн байдалдаа буцаана.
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

### Хойд талын сонголт

- `LinuxBackend::Auto` нь дефолтаар автоматаар илрүүлдэг: орчны хувьсагч `HIO_LINUX_BACKEND` эхний байр, дараа нь `/proc/sys/kernel/io_uring_disabled`-ийг унших, эцэст нь нэг бодит `io_uring_setup`-ээр баталгаажуулах; амжилттай барьсан гэрийг шууд хэрэглэх бөгөөд нэмэлт илрүүлэлтын гэр үүсгэхгүй.
- `HIO_LINUX_BACKEND` нь `auto`, `uring`, `io_uring`, `epoll` болон `poll`-ийг хүлээн авч, бусад утга нь `InvalidInput` буцаана.
- `LinuxDriver::with_backend` нь хойд талыг харагдахуйд шаардаж чадна; компиляцдаггүй хойд талыг хүсвэл `Unsupported` буцаана.
- `LinuxDriver::backend` нь бодит хэрэглэж буй `IoUring` эсвэл `Epoll`-ийг буцаана.
- `LinuxPlatform::new_driver` нь `LinuxDriver::new`-тэй адил бөгөөд автоматаар горим хэрэглэнэ.

### Үндсэн driver болон cross-core wake

- `LinuxPlatform` нь `Platform`-ыг гүйцэтгэнэ, `new_driver`-ээр одоогийн thread-д холбогдсон `Rc<LinuxDriver>` болон thread хооронд дамжуулах боломжтой `LinuxWake`-ийг бүрдүүлнэ.
- `LinuxDriver` нь `IoDriver`-ийг (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) хэрэгжүүлж, `cfg`, `live_slot_cnt`, `as_uring`, `as_epoll`-ийг хангана. Бүтээгдсэн ажиллагааны болон давталтын ажиглалтын аргууд (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) нь тодорхой давталтад хамаарах бөгөөд `as_uring()`-аар `UringDriver`-ийг авсны дараа дуудна.
- `LinuxWake` нь `RemoteWake`-ийг гүйцэтгэнэ, `wake` нь энгийн хэсэгт зориулсан, `wake_from_core` нь дуудлага хийсэн хэсэг нь хөдөлгүүр барьсан бөгөөд хоёр тал нь `io_uring` үед эхлээд мессежийн гэрийн шууд хэрэгслээр дамжуулж, өөрөөр бол `eventfd`-д буцна.

### Толологийн илрүүлэлт болон цаг

- `LinuxTopo` нь `Topology`-ийг гүйцэтгэнэ, системийн CPU, NUMA node, SMT group болон cpuset/cgroup хязгаарыг уншина, core affinity binding-ийг бий болгоно.
- `LinuxClock` нь `Clock`-ийг гүйцэтгэнэ, `mono_now_ns` нь монотонон наносекунд хугацааны шинж тэмдгийг буцаана.
- `platform::IS_NATIVE` нь үүнийг Linux платформд зориулсан гэдгийг илэрхийлнэ.

### Нийтлэг socket болон тогтмол файл хуудас

`net` feature-ийг нээх шаардлагатай.

- `UnboundSock` нь одоо тодорхой үйл явдлын мөчрэд холбогдөөгүй үндсэн зохилын тайлбарыг хаалгана (`AsRawFd` болон `AsFd` гүйцэтгэх, `domain` / `sock_type`-ээр протоколын аил болон төрлийг харах) бөгөөд `sock_adopt`-ээр зорилт цонх руу шилжүүлж чадна.
- `LinuxSock` нь `io_uring` эсвэл `epoll` хувилгаар бүрдэж, `raw_fd`, `domain`, `sock_type` болон `detach_fd` хангана; `io_uring` хувилгад нэмэлтээр тогтмол файл цонхны индекс `fixed_idx` бөгөөд эзэн зааглагдмолын зааглагдах үед цонхны байрлалыг автоматаар цуцлаж тайлбарыг хаана.
- `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` нь хуудасны аренаар удирдлагатай хүлээн авах буфер хангаж, `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`-ийг ажиглана. Мөн шууд `alloc` хийж нэг буфер түрээслэн авч болно (`IoResult` буцаана). `tcp`-тэй хамт ашиглахад `io_uring` хувилбар нь мөн `pbuf_active`, `pbuf_inc`, `enobuf_cnt`-ийг хангана. Эдгээр гурван ажиглалт `epoll`-ийн буферийн аренаас `None` буцаана (бэлэн төлөвтэй backend-д provided buffer ring байдаггүй), харин бүтээгдсэн ажиллагааны буферийн аренаас үргэлж тодорхой утга буцаана. `epoll` хувилбар нь ядроны байтны зааврын дагуу шаардлагатай үед түрээслэн авна.
- `LinuxDriver`-ийн хоёр хойд тал нь `NetDriver`-ийг гүйцэтгэнэ (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, дефолт `sock_drop`); тогтмол файл хуудасны ажиглалт (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) нь `epoll`-д тэг буцаана.

### TCP дамжуулалт болон kernel encryption

- `tcp` feature нээсний дараа `LinuxDriver` нь `TcpDriver`-ийг гүйцэтгэнэ, `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO connect-ийг дэмждэг), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` болон `tcp_shutdown`-ийг агуулна.
- `tcp` болон `ktls`-ийг зэрэг асаахад `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` тогтмолууд болон `TlsCryptoInfo` цуврал бүтцийг гаргаж өгнө. `LinuxSock`-ийн `AsKtlsFd` хэрэгжилт `ktls_supported`-аар `probe_kernel_tls`-ийн кэшлэсэн үр дүнг мэдээлнэ. `install_ktls` нь `install_ktls_stream`-аар урсгал биш дескрипторыг татгалзсаны дараа илгээх болон хүлээн авах түлхүүрүүдийг оруулна.

### UDP багын боловсруулалт болон сегментийн нэгжлэлт

`udp` feature-ийг нээх шаардлагатай.

- `LinuxDriver` нь `UdpDriver`-ийг хэрэгжүүлж, синхрон тохиргоо (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), асинхрон нэг багц болон багцлан илгээх/хүлээн авах (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), мөн блоклогдохгүй хурдан замаар ажиллах аргуудыг (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) хамарна.
- Нэг багцын дээд хязгаар нь багцын багтаамжаар тодорхойлогдоно. GSO-ийн нэг багцын ачааллын дээд хязгаар нь протоколын бүлгээс шалтгаалан IPv4-д 65507 байт / уугуул IPv6-д 65487 байт болж хязгаарлагдана (`gso_max_seg`-ийн шинжилгээ бүтэлгүйтэх эсвэл буурахад 1 буцаана). Ядро `UDP_SEGMENT`-ийг дэмжихгүй эсвэл хязгаараас хэтэрсэн алдаа буцаах үед автоматаар хуваах эсвэл `sendmmsg` замаар илгээхэд шилжинэ.

### Unix доменний socket

`uds` feature-ийг нээх шаардлагатай.

- `LinuxDriver` нь `UdsDriver`-ийг гүйцэтгэнэ, `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` болон `uds_shutdown`-ийг бий болгоно, path болон abstract namespace socket-ийг дэмждэг.

### Файл үйлдэл болон zero-copy илгээ

- `fs` онцлогийг нээсний дараа `LinuxFile` (`raw_fd` болон `AsRawFd`) гаргана, `LinuxDriver` нь `FsDriver`-ийг гүйцэтгэнэ, `Cap::direct_io` шинжээ, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring`-д `SyncMode::Data` болон `SyncMode::Barrier` нь `IORING_FSYNC_DATASYNC` замаар, `epoll`-д харьцуулбал `fdatasync`, `SyncMode::Full` нь `fsync` замаар), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, дефолт `file_drop` болон `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `fs` болон `tcp`-ийг нэгтгэн нээх үед `LinuxDriver` нь `SendFileDriver::send_file_raw`-ийг гүйцэтгэнэ: `io_uring` нь цонхны доторх хосуудыг хөргүүрлэг цонхуудаар хаяглан `splice`-ээр асинхрон зөөлж файлын бүсийг орсон зохилд шилжүүлнэ, `epoll` нь ижилхэн нууц хуурах илгээлтийг `sendfile(2)`-ээр гүйцэтгэнэ.
- `io_uring` нь тогтмол дутуулагдмолыг дэмжнэ: `register_buf_li` нь `IoSliceRaw` жагсаалтаар `IORING_REGISTER_BUFFERS`-ийг бүртгэлд, `file_read_fixed_at` болон `file_write_fixed_at` нь цонхны индексээр `READ_FIXED` / `WRITE_FIXED` замаар явж, зөрүү бүрээр барьцлах хуудасны зардлыг хураана; `unregister_buf_li` нь цуцлаж, хөдөлгүүр зааглагдах үед гэрийг хаахаас өмнө автоматаар цуцлах.
- `register_buf_li` нь `unsafe` арга: бүртгэлийн явцад дутуулагдмолын хаяг ба урт нь хүчинтэй байх ёстой, чөлөөлөгдөх эсвэл дахин зааглагдахгүй байх. `epoll` хойд талд тогтмол дутуулагдмолын хуудас байхгүй, бүртгэл нь `Unsupported` буцаж, цуцлалт нь хоосон үйлдэл болно.

### Linux биш cross-build

Linux бус зорилт дор хөдөлгүүр, сүлжээ болон файлын төрлүүд гаргахгүй, crate-ийн гол хэсэг нь хоосон бөгөөд дээд давхаргын ажлын орон зай macOS, Windows гэх мэт орчинд нэг цонхны компиляц ба шалгалтыг дуусгах боломжийг баталгаажуулна.

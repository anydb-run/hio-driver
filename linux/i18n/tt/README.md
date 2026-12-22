# hio_linux

hio runtime Linux аркасы: бер үк вакытта `io_uring` тәмамланучы вакыйга циклы һәм `epoll` әзерлек циклын тәкъдим итә; бер ядро үтәлү циклына топология эзләү, аралык уяту, беркетелгән файл слотлары, TCP, ядро TLS, UDP төркемле эшкәртү һәм сегмент агрегациясе, Unix dominio socketлары һәм файл асинхрон примо-операцияларын бирә.

Бер чыгарылыш мохит буенча автоматик арка сайлый: яңа ядро `io_uring` аша бара, көнек ядро яки чикләнгән контейнер `epoll` кырына кайта. Ике цикл бер үк ачык типларны уртак итә; `LinuxDriver` һәм һәр дескриптор — компиляция вакытындагы арка enum'ы, протокол катламы чыннан да нәрсә эшләнгәнен белергә тиеш түгел.

Тәмамланучы ядро соравы кайту алдына кадәр буферны һәм тасвир халәтен тотып тора, гади система токаны исә һинди дә циклга буйсынмый. `hio_linux` цикл инстансын, баручы слотларны һәм буфер пулын бер эш ядросына беркетә; аралык уртакланучы ялгыз уяту дескрипторы `LinuxWake` гына; уяту алды белән уртак атомар уяндырылган билгесенә бара, бер үк процесс ядросындагы эш ядросы турыдан-туры хабәр циклы аша тәмамлану вакыйгасын җибәрә ала.

## Төп үзенчәлекләр

- Ике арка автоматик адаптасы: `LinuxBackend` автоматик, мәҗбүри `io_uring` һәм мәҗбүри `epoll` аерала; автоматик режим эзләү нәтиҗәсен процесс дәрәҗәсендәге өч халәт кешәсенә (белемһес, файдаланырга мөмкин, файдаланырга ярамый) саклый. Билгесез вакытта беренче `io_uring_disabled` кара, аннары чын цикл төзи, уңышлы булса файдаланырга мөмкин дип билгелә, мөмкинлек кире тапшырылса ярамый дип яза; файдаланырга мөмкин булса турыдан-туры цикл төзи, үтәлү вакытында тыелса ярамый дип билгели; ярамый булса туры `epoll` кылына. Вакытлы ресурс кыскачлыгы гына кырына, кешә үзгәрми.
- Җиңүдә кырына: `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` яки `EINVAL` кире кайтара басып мәнгә ярамый дип билгеләнә һәм `epoll` кылына күчә; `io_uring_disabled=2` системалары эзләү итми. Вакытлы кыскачлыктан тыш башка хаталар үз халәтендә югары тапшырыла һәм кешәгә язылмый.
- Дескрипторлар аралык аркаларда иртәрәк хата: `epoll` циклының socket яки файлны `io_uring` хәрәкәткәче бирсә, `InvalidInput` кайтыр, шул циклга буйсынмаган дескрипторларга тию юк.
- Нуль капламсыз ядро интерфейсы: тапшыру тәртибе элементлары, тәмамлау тәртибе элементлары һәм уртак түгәрәк башы ядро ABI буенча байт-байт карата, компиляция вакытындагы зурлык һәм офсет тикшерүләре белән раслана, өченче тараф каплам кушылмый.
- Адымлап мөмкинлекләрне килешү: түгәрәк инициализациясе ядро версиясенең яракшылыгы буенча `EINVAL` тамгасын кире кайтыра, операция кодларын ачыклау һәм түгәрәк тасвирлама теркәлүе мөмкин булганча активлаштырыла, юк булганда гомуми юлга кире кайта.
- Катнаш чип аша будыру: `LinuxWake` ягу тамгасын, `eventfd` һәм максат түгәрәк тасвирламасын тотып тора; максат чипы уйып тормаса системалы чакыру активлашмый, чипләр арасында `IORING_OP_MSG_RING` нуль-сәңкә тапшыруы өстенлек итә, гади тредлар `eventfd` кына куллана.
- Асинхрон баш тарту һәм ятимнәрне җыю: `OpFuture` юлдагы халәттә ташланганда буфер мөлкәтен слот контекстына тапшыра һәм асинхрон баш тартуны тәртипкә куя, ядро кичектереп кире кайткач буферларны, буфер түгәрәгеннән алынган битләрне яки яңа кабул итү тасвирламаларын азат итә.
- Бер тапшыру көтүе: уяту циклы һәм вакытлы тапшыру бер үк `submit_and_wait(1, ...)` аша ядрога керәләр; көтү циклы тапшыру өчен өстәреннән бер системалы чакырыу түләми.
- Вакытлы буфернең кайтанышы: кыска юл ачулары һәм кечкенә таралма-җыймалар драйвер эчендәге `ScratchPool`не уртак кулланалар, юл буферы һәм `iovec` таблицасы цикллар аша кайтанып кулланыла, буш булганда сакланган чик буенча чикләнгән рәвештә кабыз алына.
- Бер тапшыру слот эзләү: тулыштыру вакыйгасы бер тапшырым `get_checked_mut` аша дәверне тикшереп слотны ала; бушатылган яки мөдәте узган тулыштырулар турыдан-туры аталалалалар, таблицаны кабат тикшермәсләр.
- Синхрон юк итү: `LinuxFile` һәм `LinuxSock` бер уртак `Rc<OwnedFd>`не кулланалар, бара торган операцияләр аның копияләрен тоталар; `Drop` тәгълим `file_drop` / `sock_drop` аша чакыру төшкәндә имин рәвештә җибәрелә, задачаларны чиратка куймый.
- Шартлы буш кабыз алу: `has_dirty_reclaim` slab-та кабыз алына торган бит бар, кабыз алу хуҗы теркәлгән яки вакытлы буфер сакланган чиктән арткан очракта гына чын ителә, шуңа күрә бошта әйләнү циклы чиксез көтә алып бошта әйләнми.
- Перпендикуляр мөмкинлек кисемнәре: `uring`, `poll` һәм `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` — һәрберсе аерым компиляция контроле астында; Linux булмаган максатлар буш library булып компиляцияләнә, югары эш урыны платформа-ара тикшерүне тәмамларга мөмкинлек бирә.
- Җиһазлар һәм мохитне ачыклау: уртак топологияне ачыклау бер үк йөрештә рөхсәт ителгән һәр CPUның `cpu_capacity` кыйммәтен укый; моменталь күчермә ахырдагы Perf/Eff классификациясен турыдан-туры бирә (`/sys/devices/cpu_atom/cpus` исемлеге һәм `cpu_capacity` экстремаль кыйммәтләре; икесе дә мәгълүмат бирмәсә, Perf дип санала); `tune` модуле әлеге процесс cgroup v2 `cpu.max` (яки v1 `cpu,cpuacct` бәйләнешендәге `cpu.cfs_quota_us`) ата-баба чылбыры буенча CPU квотасын ачыклый, ACPI платформа дәрәҗәсе яки батарея торышы буенча аз куәтле режимны билгели; `ProfileEnv` `hio` эшкәртүчесе тарафыннан җыела һәм нигез сәхифә зурлыгы белән алдан билгеләнгән кыйммәтләрне генә йөртә, ә квота, аз куәтле режим һәм топология моменталь күчермәсе `HardwareProfile` чыгарылганда исәпкә алына; `probe_eff_cpu_li` бер үк ачыклау эчендә энергия нәтиҗәле үзәкләр исемлеген бирә, `confine_eff_cpu` блоккачак workerларны шушы җыелма белән чикли, `bind_local_numa` беренче рөхсәт ителгән үзәкнең NUMA төененә `MPOL_PREFERRED` билгели; топологияне инде тотучы чакыручылар төенне турыдан-туры билгеләү өчен `bind_local_numa_node` куллана; ядро ярдәм итмәсә, хокуклар җитмәсә яки төен чикләрдән тыш булса, хата белән туктау урынына `false` кайтарыла.
- Уртак Linux примо-операциялары: топология, сәгать, сигнал двигатель, төркемле каталог сканерлау, процесс чыгару, уртак яд, файл тыңлау һәм ядро TLS [hio_linux_sys](https://docs.rs/hio_linux_sys) үзәкләп төзелгән, бу crate бары тик килешү бәйләү һәм яңадан экспортилау гына ясый.

## Мөмкинлекләрне контрольләү

- Дәүмәли үзенчәлекләр (`uring`, `poll`): ике backend арасыннан сайлап була
- `uring` (`hio_uring`ны да кабызу белән): `io_uring` тәмамлану циклы һәм `hio_uring`ның чүп-чар цикл операция кодлары константалары
- `poll` (`hio_epoll`ны да кабызу белән): `epoll` әзерлек циклы
- `net` (`hio_posix/net` һәм ике backend `net`ын да кабызу белән): ике backend өчен уртак `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`; `io_uring` даими файл урыннары таблицасы
- `tcp` (`net`, `hio_posix/tcp` һәм ике backend `tcp`ын да кабызу белән): `TcpDriver`; `io_uring` буфер циклында пакетларны кабул итүне идарә итү (`ENOBUFS` очрагында яңадан тутыруны исәпкә алып) һәм `SEND_ZC`, `epoll` әзерлеге нигезендә керү-чыгуны идарә итү
- `ktls` (`hio_linux_sys/ktls`ны да кабызу белән): `SOL_TLS` / `TCP_ULP` ачкычларын урнаштыру; `tcp` белән бергә кабызылганда `LinuxSock` `AsKtlsFd`ны гамәлгә ашыра, ә бу үзенчәлек кабызылганнан соң `ktls_supported` ачыклау нәтиҗәсен хәбәр итә, `install_ktls` исә `install_ktls_stream` аша керү-чыгу ачкычларын урнаштыра
- `udp` (`net`, `hio_posix/udp` һәм ике backend `udp`ын да кабызу белән): `UdpDriver`, күпләп керү-чыгу, `set_ttl` / `dont_frag_ok` һәм блоксыз шаккатыргыч тиз юл; `io_uring`та шулай ук GSO/GRO бүленешен берләштерү бар
- `uds` (`net`, `hio_posix/uds` һәм ике backend `uds`ын да кабызу белән): `UdsDriver` гамәлгә ашыруы, `AF_UNIX` юллары һәм абстракт сокетлар аша асинхрон тоташу һәм керү-чыгу
- `fs` (`hio_posix/fs`, `hio_linux_sys/fs` һәм ике backend `fs`ын да кабызу белән): `LinuxFile`, `FsDriver` белән билгеләнгән урыннарга уку-язу, `O_DIRECT`, `fsync`/`fdatasync`, алдан бүлеп бирү һәм каталогларны идарә итү
- `signal` (`hio_posix/signal`, `hio_linux_sys/signal` һәм ике backend `signal`ын да кабызу белән): `SignalDriver`, `LinuxSignal`; ике backend өчен уртак `sigaction` эшкәрткече һәм уяту дескрипторы урыннары
- `shm` (`hio_linux_sys/shm` һәм ике backend `shm`ын да кабызу белән): `ShmDriver` һәм `LinuxShm`
- `proc` (`hio_linux_sys/proc` һәм ике backend `proc`ын да кабызу белән): `ProcSpawnDriver`, `proc_spawn` һәм `proc_kill`
- `tty` (`hio_posix/tty` һәм ике backend `tty`ын да кабызу белән): `TtyDriver` һәм `PosixRawGuard`
- `watch` (`hio_linux_sys/watch` һәм ике backend `watch`ын да кабызу белән): `WatchDriver`, каталогларны күзәтү, процессның тәмамлануын көтү, чүп-чар дескрипторларны көтү һәм `LinuxMountWatch` / `LinuxMountWatchHandle`

Аз дигәндә `uring` яки `poll` берсе кирәк, югыйса Linux максаты компиляция җиңә. `fs` һәм `tcp` бергә ачылса, `LinuxDriver` өстәмә итеп `SendFileDriver` үтә: `io_uring` ядро-эчендә парлы трубалар пулы аша `splice` бара, `epoll` `sendfile` кылына.

## Файл урнаштыруы

Бу crate арка сайлау һәм портатив дескриптор катламын гына тотып кала, ике вакыйга циклының үтәлеше үз-үзенең арка crate'ларында.

- `src/lib.rs`: модул оештыруы, мөмкинлекләр контрольлеге һәм crate түбәсендәге җәмәгать экспортлары.
- `src/tune.rs`: P/E ядро типлары һәм энергия-тигезләнгән ядро исемлеге, cgroup CPU квотасы, түбән энергия халәте һәм NUMA локаль бәйләү эзләү.
- `src/select/mod.rs`: `LinuxBackend` сайлау, бер тапкыр ачыклау, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` һәм төрле дескриптор перечислениеләре арасында контрактларны тапшыру; `forward!`, `forward_pair!`, `forward_async_triple!` кебек декларатив макрорлар вариантларга карап тапшыру гамәлгә ашыруларын булдыра.
- `src/select/cache.rs`: процесс дәрәҗәсендәге `io_uring` кулланылышлылык халәтләренең өч кыйммәтле кэшы (билгесез, кулланылышлы, кулланылышсыз); һәр эшче үзәк бер үк ачыклау нәтиҗәсен уртак куллана.
- `src/select/fut.rs`: backend буенча futureны турыдан-туры тапшыра, өстәмә корутин катламын тутырмый, шуңа күрә өстәмә бер цикл һәм кабатланучы халәт машинасы кирәкми.
- `src/select/net.rs`: ике backend өчен уртак `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw`, шулай ук `LinuxSock`ның `AsKtlsFd` ачкычларын урнаштыруы.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: һәр хәрәкәткәче килешүен чын арка буенча `io_uring` яки `epoll` кылына юллау.
- Топологья, сәгать, сигнал движиге, партиялы каталог сканирулавы, процесс килеп чыгуы, уртак хәтер, файл кузатучысы һәм ядро TLS `hio_linux_sys` эчендә эшләнә; crate түбәсе бары тик `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` һәм kTLS интерфейсларын кайта чыгара.
- `io_uring` тәмамланучы үтәлеше (ядро ABI, цикл, кире тапшыру, уяту, socket, буфер циклы һәм файл примо-операциялары) [hio_uring](https://docs.rs/hio_uring) crate'ында.
- `epoll` әзерлек үтәлеше [hio_epoll](https://docs.rs/hio_epoll) crate'ында.
- `examples/wake_cancel.rs`: тредлар арасындагы будыру, асинхрон башкарусыз операция һәм вакыт чыгу буферын кире кайтару күрсәтмәсе.

## Куллану һәм интерфейс

Төбәлдә тулы эшләүче күрмә `examples/wake_cancel.rs` файлына туры килә:

```rust
//! Бер Linux вакыйга циклында катнаш уяту, асинхрон буш операция һәм вакыт чиге буфер кайтарылышы.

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

  /// io_uring циклы.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Демо үтәлеше.
  pub fn run() -> io::Result<()> {
    // Чын буш операция һәм вакыт чиге слотлары бары тик тәмамланучы аркада бар.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Гади система токаны цикл тотмый, шуңа бары тик вакыйга санын арттыра ала.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Асинхрон буш операция шул ук цикл аша тәмамлана.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Вакыт чиге буферне яшәргә мәҗбүр итә, вакыт җиткәч чын халәтендә кайтарыла.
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

### Арка сайлау

- `LinuxBackend::Auto` заманча автоматик эзләү: мохит үзгәрүчесе `HIO_LINUX_BACKEND` алдында, аннары `/proc/sys/kernel/io_uring_disabled` укый, ахырларда бер чын `io_uring_setup` белән тикшерә; уңышлы төзелгән цикл турыдан-туры кулланыла, өстәвеннән эзләү циклы тудырылмый.
- `HIO_LINUX_BACKEND` `auto`, `uring`, `io_uring`, `epoll` һәм `poll` кабул итә, башка кыйммәтләр `InvalidInput` кайтарыла.
- `LinuxDriver::with_backend` ачык итеп арканы мәҗбүр итә ала; компиляциягә кермәгән арка соралса `Unsupported` кайтыр.
- `LinuxDriver::backend` чыннан да кулланылган `IoUring` яки `Epoll` кайтыр.
- `LinuxPlatform::new_driver` `LinuxDriver::new` тәңгәллә, автоматик режим куллана.

### Нигезә драйвер һәм чип аша будыру

- `LinuxPlatform` `Platform` тормышка ашый, `new_driver` аша җирле тредкә тоташтырылган `Rc<LinuxDriver>` һәм тредлар арасында бирелә торган `LinuxWake` тудыра.
- `LinuxDriver` `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) гамәлиенә ия, шулай ук `cfg`, `live_slot_cnt`, `as_uring` һәм `as_epoll` тәкъдим итә. Тәмамлау төре ысуллары һәм әйләнә күзәтү ысуллары (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) конкрет әйләнәгә карый, `as_uring()` аша `UringDriver` алып чакырыла.
- `LinuxWake` `RemoteWake` үтә, `wake` гади токанның файдасына, `wake_from_core` чакыручы токан хәрәкәткәчеге тотканда һәм ике як та `io_uring` булганда хабәр циклы аша турыдан-туры җибәрүне алдыга ала, югыйса `eventfd` кырына.

### Топологияне ачыклау һәм сәгать

- `LinuxTopo` `Topology` тормышка ашый, система CPU, NUMA төерләрен, гипертред төркемнәрен һәм cpuset/cgroup чикләрен укый һәм чип аффинность тоташтыруын тәэмин итә.
- `LinuxClock` `Clock` тормышка ашый, `mono_now_ns` монотон наносекунд вакыт тамгасын кайтара.
- `platform::IS_NATIVE` хәзерге төзү Linux платформасына юнәлтелгәнен билгели.

### Гомуми сокетлар һәм тотыштырылган файл җыелмасы

`net` мөмкинлеге ачылганга тиеш.

- `UnboundSock` конкрет вакыйга циклына бәйләнмәгән аскы socket дескрипторын каплый (`AsRawFd` һәм `AsFd` үтә, `domain` / `sock_type` протокол гаиләсе һәм тип карый), `sock_adopt` аша максат ядросына күчерелә ала.
- `LinuxSock` `io_uring` яки `epoll` вариантларыннан тора, `raw_fd`, `domain`, `sock_type` һәм `detach_fd` бирә; `io_uring` варианты өстәвеннән беркетелгән файл слоты индексы `fixed_idx` бар, мөлкәт юкка чыгу автоматик рәвештә слотны бетереп дескрипторны ябал.
- `LinuxBufPool`, `LinuxManagedBuf` һәм `LinuxManagedBufRaw` бәтләр аренасы буенча идарә ителүче кабул буферлары тәкъдим итәләр, `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` күзәтәләр һәм турыдан-туры `alloc` аша бер блокны йаратырга (кайтарыла `IoResult`) мөмкин; `tcp` бервакытта ачык булганда `io_uring` варианты өстенә `pbuf_active`, `pbuf_inc` һәм `enobuf_cnt` бар, өч күзәтү `epoll` пулында `None` кайтара (ярыклы артык буфер әйләнәсе юк), тәмамлау пулы ишетеп конкрет кыйммәтне кайтара; `epoll` варианты ядро байт күрсәткече буенча кирәк булганда йарата.
- `LinuxDriver` ике аркасы да `NetDriver` үтә (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, заманча `sock_drop`); беркетелгән файл таблицасы күзәтү (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll` астында нуль кайтыр.

### TCP тапшыру һәм ядро шифрлау

- `tcp` мөмкинлеге ачылганнан соң, `LinuxDriver` `TcpDriver` тормышка ашый: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO тоташтыруы яраклы), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` һәм `tcp_shutdown`.
- `tcp` һәм `ktls` бервакытта ачык булганда, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` константалары һәм `TlsCryptoInfo` сериясе структуралары чыгарыла. `LinuxSock`ның `AsKtlsFd` гамәли `ktls_supported` аша `probe_kernel_tls` кэш нәтиҗәсен хәбәр итә, `install_ktls` `install_ktls_stream` аша агым булмаган җайланмаларны башта ташлап, аннары җибәрү-алу ачкычларын урнаштыра.

### UDP җыелма эшкәртү һәм фрагмент җыелтыру

`udp` мөмкинлеге ачылганга тиеш.

- `LinuxDriver` `UdpDriver` гамәлиенә ия, синхрон конфигурация (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), асинхрон берпакетлы һәм партиялы җибәрү-алу (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) һәм блоксыз тиз юллар (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`) кертә.
- Партия чиге партия сәләте белән билгеләнә; GSO берпакетлы йөк чиге протокол гаиләсе буенча IPv4 өчен 65507 байт / төп IPv6 өчен 65487 байтка җыела (`gso_max_seg` зонды уңышсыз яки түбәнәйтелгәнндә 1 кайтыла); ядро `UDP_SEGMENT` ярамаган яки чикне арттыру хатасы булганда автоматик кисеп җибәрә яки `sendmmsg` юлына күчә.

### Unix домен сокетлары

`uds` мөмкинлеге ачылганга тиеш.

- `LinuxDriver` `UdsDriver` тормышка ашый: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` һәм `uds_shutdown` тәэмин итә, юл һәм абстракт namespace сокетларын тотый.

### Файл операцияләре һәм нуль-копия җибәрү

- `fs` мөмкинлеге ачылганнан соң `LinuxFile` (`raw_fd` һәм `AsRawFd`) экспортилана, `LinuxDriver` `FsDriver` үтә, `Cap::direct_io` чын, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` астында `SyncMode::Data` һәм `SyncMode::Barrier` `IORING_FSYNC_DATASYNC` кылына, `epoll` астында туры килә `fdatasync`, `SyncMode::Full` `fsync` кылына), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, заманча `file_drop`, һәм `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `fs` һәм `tcp` бергә ачылганда, `LinuxDriver` `SendFileDriver::send_file_raw` үтә: `io_uring` ядро-эчендә парлы трубаларны кешәли һәм `splice` аша файл интервалларын агынты socket'ка асинхрон күчерә, `epoll` шул ук нуль-копия җибәрүне `sendfile(2)` белән тәмамлый.
- `io_uring` беркетелгән буферларны танып бирә: `register_buf_li` `IoSliceRaw` исемлеге белән `IORING_REGISTER_BUFFERS` регистрацияли, `file_read_fixed_at` һәм `file_write_fixed_at` слот индексы буенча `READ_FIXED` / `WRITE_FIXED` кылына бара, һәр тапшырудагы бит тоту чыгымен кыскарта; `unregister_buf_li` бетерә, хәрәкәткәчеге юкка чыкканда цикл ябылганга кадәр автоматик бетерелә.
- `register_buf_li` `unsafe` ысулы: регистрация вакытында буфер адресы һәм озынлыгы яшәргә тиеш, ирекле яки яңадан бүлеп бирелергә ярамый. `epoll` аркасында беркетелгән буфер таблицасы юк, регистрация `Unsupported` кайтыр, бетерү буш операция.

### Linux булмаган кросс-компиляция

Linux булмаган максатларда хәрәкәткәчеләр, челтәр һәм файл типлары экспортланмый, crate төпе буш, югары эш урыны macOS, Windows һәм башка мохитләрдә платформа-ара компиляция һәм тикшерүне тәмамларга мөмкинлек бирә.

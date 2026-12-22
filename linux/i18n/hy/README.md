# hio_linux

hio ռունթայինի Linux ավագամային հատվածը, որը միաժամանակ առաջարկում է `io_uring` ավարտման հիման վրա իրադարձական ցիկլ և `epoll` պատրաստության հիման վրա իրադարձական ցիկլ, մեկ միջուկի կատարողական ցիկլին տրամադրելով տոպոլոգիայի հայտնաբերում, միջնմանիշային արթուն դարձնում, ամրագրված ֆայլային փոթոկներ, TCP, միջուկային TLS, UDP-ի խմբավորված մշակում և ֆրագմենտացման միավորում, Unix տիրույթային սոկետներ և ֆայլային ասինխրոնային տարրական ֆունկցիաներ։

Մեկ թողարկումը ըստ կիրառման միջավայրի ինքնաճանաչում է ավագամային հատվածը. նոր միջուկները օգտագործում են `io_uring`, հնացած միջուկները կամ սահմանափակված կոնտեյներները վերադառնում են `epoll`։ Երկու ցիկլերը կիսում են միևնույն բաց տիպերի հավաքածուն, `LinuxDriver`-ը և բոլոր ձեռոցկաները հավելյալ շրջանի ավագամային հատվածի էներջներ են, պրոտոկոլային շերտը պետք չունի իմանալ իրական իրականացումը։

Ավարտման հիման վրա միջուկային հարցումները մինչև վերադարձը պահում են արձանագրություններն ու նկարագրչական վիճակը, իսկ սովորական համակարգային նմանիշները կապ չունեն որևէ մանժի հետ։ `hio_linux`-ը ամրագրում է մանժի օրինակը, ընթացիկ փոթոկներն ու արձանագրության պուլը մեկ աշխատանքային միջուկին, միայն միջնմանիշային կիսվող արթուն դարձնման ձեռոցկանը՝ `LinuxWake`-ը. արթուն դարձնումը գլխավորապես անցնում է ընդհանուր ատոմային արթուն կարգադրանքով, նույն գործընթացի աշխատանքային միջուկները կարող են ուղղակի ուղարկել ավարտման իրադարձություններ հաղորդագրությունների մանժով։

## Հիմնական առանձնահատկություններ

- Երկպետական ինքնաճանաչում՝ `LinuxBackend`-ը տարբերում է ինքնավար, հարկադրված `io_uring` և հարկադրված `epoll` ռեժիմները. ինքնավար ռեժիմը հայտնաբերման արդյունքը պահում է գործընթացային մակարդակի եռաձև հիշողության մեջ (անհայտ, հասանելի, անհասանելի)։ Անհայտ դեպքում նախ ստուգվում է `io_uring_disabled`, ապա իրականում կառուցվում է մանժը. հաջողության դեպքում գրանցվում է որպես հասանելի, ունակության մերժման դեպքում՝ որպես անհասանելի. հասանելի դեպքում մանժը ուղղակի կառուցվում է, եթե գործողության ժամանակ արգելված է, ապա վերագրանցվում է որպես անհասանելի. անհասանելի դեպքում ուղղակի անցնում է `epoll`։ Ժամանակավոր ռեսուրսների պակասը միայն վերադարձ է, հիշողությունը չի փոխվում։
- Չարհաջողությունը անմիջապես վերադարձ է. `io_uring_setup`-ը, եթե վերադարձնում է `ENOSYS`, `EPERM`, `EACCES` կամ `EINVAL`, գրանցվում է որպես մշտական անհասանելի և անցնում է `epoll`։ `io_uring_disabled=2` համակարգերը հայտնաբերում չեն կատարում։ Ժամանակավոր պակասից բացի մյուս սխալները փոփոխված չեն վերցվում և հիշողության մեջ չեն պահվում։
- Ձեռոցկաների միջպետական անմիջապես սխալներ՝ `epoll` ցիկլի սոկետը կամ ֆայլը `io_uring` ավագամային հատվածին փոխանցելը հանգեցնում է `InvalidInput` սխալի, այլ ցիկլին պատկանող նկարագրիչներին չի հպվում։
- Զրո wrapper-ով kernel ինտերֆեյս. submission queue entry-ները, completion queue entry-ները և shared ring header-ը mapվում են byte-by-byte kernel ABI-ով, ստուգվում են compile-time size և offset assertion-ներով, առանց third-party wrapper library-ների։
- Աստիճանական feature negotiation. ring initialization-ը kernel version-ի աջակցության աստիճանով հետ է գցում `EINVAL` flag-երը, opcode probing-ը և ring descriptor registration-ը best-effort միացվում են և բացակայության դեպքում վերադառնում ընդհանուր ուղի։
- Հիբրիդային cross-core wakeup. `LinuxWake`-ը պահում է awake flag, `eventfd` և target ring descriptor；երբ target core-ը sleeping չէ, system call չի triggerվում, cross-worker-core-երի դեպքում առաջնահերթություն է տրվում `IORING_OP_MSG_RING` zero-handle delivery-ին, իսկ սովորական thread-երը fallback են անում `eventfd`-ին։
- Ասինխրոն cancel և orphan reclamation. երբ `OpFuture`-ի in-flight վիճակը drop է արվում, այն buffer-ի ownership-ը փոխանցում է slot context-ին և queue է անում ասինխրոն cancel, իսկ kernel-ի delayed return-ից հետո ազատում է buffer-ը, bufring-ից վերցված block-ը կամ նոր ստացված descriptor-ը։
- Մեկ ներկայացման սպասում։ Արթնացման պոլինգը և փուլային ներկայացումը մեկazon `submit_and_wait(1, ...)`-ով միասին մտնում են կենգույլ, սպասման ցիկլը ներկայացման համար չի էլ վճարում լրացուցիչ համակարգի կանչ։
- Ժամանակավոր բուֆերի վերաօգտագործում։ Քարճ ճանապարհի բացումը և փոքր արտափոխադիր-միավորված հոսքը միասին օգտագործում են վարորդի ներսի `ScratchPool`-ը, ճանապարհի բուֆերը և `iovec` աղյուսակը վերաօգտագործվում են ցիկլերի ընթացքում, անգործ ժամանակահատվածներին ապաշնորհվում են պահպանման սահմանից ըստ թեմպավորմամբ։
- Մեկանոց օկի հարցում։ Ավարտման իրադարձները մեկazon `get_checked_mut`-ով միաժամանակ զգելի փոփոխությունը ստուգում են և օկը ստանում, ապաշնորհված կամ ժամկետանց ավարտումները ուղղակի անտեսվում են, աղյուսակի կրկնակի հարցում չկա։
- Համաշեղ ոչնչացում։ `LinuxFile`-ը և `LinuxSock`-ը համատեղում են մեկից `Rc<OwnedFd>`-ը, ընթացիկ գործողությունների յուրաքանչյուրը կապակցված է կլոնի հետ։ `Drop`-ը չեղարկված `file_drop` / `sock_drop`-ով զանգի փառապի մեջ անվտանգ ապաշնորհում է, խնդիրների հերթ չի դնում։
- Պայմանավորված անգործ ապաշնորհում։ `has_dirty_reclaim`-ը ճշմարիտ է միայն այն դեպքում, երբ slab-ում ապաշնորհելի էջեր կան, ապաշնորհման փեղ գրանցված է կամ փուլային բուֆերը գերազանցել է պահպանման սահմանը, անմեկանի ցիկլերը անսահմանափակ արգելափակվում են առանց անմեկանի աշխատանքի։
- Ուղղահայաց հատկությունների հատվածներ՝ `uring`, `poll` և `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` յուրաքանչյուրն ինքնուրույն հսկողությամբ է հավելվում. ոչ-Linux նպատակները հավելվում են որպես դատարկ գրադարար, որպեսզի ավելի բարձր մշակված տարածքում կարող լինի կատարել տարբեր համակարգերի ստուգում։
- Հարդվերային և միջավայրային հետազոտություն։ Ընդհանուր տոպոլոգիայի հետազոտությունը մեկ ուղղակի անցումի ընթացքում կարդում է յուրաքանչյուր թույլատրված CPU-ի `cpu_capacity`-ը, անհապաղ լուսանկարն ուղղակի ցույց է տալիս վերջնական Perf/Eff դասավորությունը (`/sys/devices/cpu_atom/cpus` ցուցակը և `cpu_capacity`-ի ծայրահեգ արժեքները, եթե երկուսն էլ չկան՝ համարվում է Perf)։ `tune` մոդուլը այս գործընթացի cgroup v2-ի `cpu.max`-ի (կամ v1 `cpu,cpuacct` մոնտաժի տակ `cpu.cfs_quota_us`) անուշավորների շղթայով որոշում է CPU քվոտան, ACPI պլատֆորմայի արժեքից կամ բաղայի վիճակից՝ ցածր էներգիայի ռեժիմը։ `ProfileEnv`-ը `hio`-ի runtime կառուցիչը հավաքում է և պարունակում է միայն հիմնական էջի չափն ու նախաընտրությունները, իսկ քվոտան, ցածր էներգիան ու տոպոլոգիայի լուսանկարը հաշվարկվում են `HardwareProfile`-ը տարրապետելիս։ `probe_eff_cpu_li`-ն նույն հետազոտության ընթացքում տալիս է էներգաարդյունավետ կեռերի ցուցակը, `confine_eff_cpu`-ն զուգահեռ աշխատողներին սահմանափակում է այդ հավաքածուի ներսում, `bind_local_numa`-ն առաջին թույլատրված կեռի NUMA նոդի համար Կոնֆիգուրացնում է `MPOL_PREFERRED`-ը, իսկ տոպոլոգիա ունեցող կոչողը փոխարինում է `bind_local_numa_node`-ով՝ ուղղակի նշելով նոդը։ Միջուկը չի ապահովում, ավելացումներ անբավարար են կամ նոդը սահմաններից դուրս լինելիս վերադարձնում է `false`՝ ձախողում չի համարվում։
- Ընդհանուր Linux տարրական ֆունկցիաներ՝ տոպոլոգիա, ժամացույց, ազդանշանային շարժիչ, խմբային դիրեկտորիայի քննություն, գործընթացների արտանետում, ընդհանուր հիշողություն, ֆայլային մոնիտորինգ և միջուկային TLS-ը կոնցենտրացված ձևափոխված են [hio_linux_sys](https://docs.rs/hio_linux_sys)-ում, այս crate-ը միայն պայմանագրային կապեր և կրկնօգտագործում է։

## Feature gate-եր

- Նախնական ատրիբուտներ (`uring`, `poll`)։ Երկու backend-ից ընտրելի
- `uring` (նույնն է բացում `hio_uring`-ը)։ `io_uring`-ի ավարտման-հիմնված ցիկլն ու `hio_uring`-ի քաղցր օպերացիոն կոդերի հաստատուններ
- `poll` (նույնն է բացում `hio_epoll`-ը)։ `epoll`-ի readiness-հիմնված ցիկլ
- `net` (նույնն է բացում `hio_posix/net`-ը, երկու backend-ների `net`-ը)։ Երկու backend-ներին ընդհանուր `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`։ `io_uring`-ի ֆիքս ֆայլերի շեղարկանների աղյուսակը
- `tcp` (նույնն է բացում `net`-ը, `hio_posix/tcp`-ը, երկու backend-ների `tcp`-ը)։ `TcpDriver`։ `io_uring`-ի buffer ring-ի կառավարվող ստացումը (ներառ `ENOBUFS` ամբողջացում) և `SEND_ZC`։ `epoll`-ի readiness-ցուցադիր ընթերցում/գրում
- `ktls` (նույնն է բացում `hio_linux_sys/ktls`-ը)։ `SOL_TLS` / `TCP_ULP` բանալու հիմնադրում։ `tcp` նույնքան բացված լինելիս `LinuxSock`-ը Իմպլեմենտացնում է `AsKtlsFd`։ Այս ատրիբուտը բացելուց հետո `ktls_supported`-ը հաղորդում է հետազոտության արդյունքը, `install_ktls`-ը `install_ktls_stream`-ի միջոցով Կատարում է ընթերցման/գրման բանալու հիմնադրումը
- `udp` (նույնն է բացում `net`-ը, `hio_posix/udp`-ը, երկու backend-ների `udp`-ը)։ `UdpDriver`, խմբային ընթերցում/գրում, `set_ttl` / `dont_frag_ok` և անաղմնապարտ burst-ի արագ ուղի։ `io_uring`-ը լրացուցիչ ունի GSO/GRO ֆրագմենտացիոն խառնում
- `uds` (նույնն է բացում `net`-ը, `hio_posix/uds`-ը, երկու backend-ների `uds`-ը)։ `UdsDriver`-ի Իմպլեմենտացիա, `AF_UNIX` ուղիներ և հայեցակարող socket-ների ասինխրոն կապի հաստատում ու ընթերցում/գրում
- `fs` (նույնն է բացում `hio_posix/fs`-ը, `hio_linux_sys/fs`-ը, երկու backend-ների `fs`-ը)։ `LinuxFile`, `FsDriver` ֆիքս ընթերցում/գրում, `O_DIRECT`, `fsync`/`fdatasync`, նախնական վերաբաշխում և ֆոլդերների կառավարում
- `signal` (նույնն է բացում `hio_posix/signal`-ը, `hio_linux_sys/signal`-ը, երկու backend-ների `signal`-ը)։ `SignalDriver`, `LinuxSignal`։ Երկու backend-ներին ընդհանուր `sigaction` մշակիչ և արթնացնող նկարագրիչների շեղարկաններ
- `shm` (նույնն է բացում `hio_linux_sys/shm`-ը, երկու backend-ների `shm`-ը)։ `ShmDriver` և `LinuxShm`
- `proc` (նույնն է բացում `hio_linux_sys/proc`-ը, երկու backend-ների `proc`-ը)։ `ProcSpawnDriver`, `proc_spawn` և `proc_kill`
- `tty` (նույնն է բացում `hio_posix/tty`-ը, երկու backend-ների `tty`-ը)։ `TtyDriver` և `PosixRawGuard`
- `watch` (նույնն է բացում `hio_linux_sys/watch`-ը, երկու backend-ների `watch`-ը)։ `WatchDriver`, ֆոլդերների կանգնում, գործընթացի ավարտի սպասում, քաղցր նկարագրիչների սպասում և `LinuxMountWatch` / `LinuxMountWatchHandle`

Կարևոր է առնվազն `uring`-ի կամ `poll`-ի մեկը, հակառակ դեպքում Linux նպատակի հավելումը ձալում է։ Միաժամանակ `fs` և `tcp` բացված լինելիս `LinuxDriver`-ը լրացուցիչ իրականացնում է `SendFileDriver`. `io_uring` օգտագործում է խողովակապանակների պուլից `splice`, `epoll`-ը՝ `sendfile`։

## Ֆայլերի դասավորություն

Այս crate-ը պահպանում է միայն ավագամային հատվածի ընտրությունն ու տեղափոխելի ձեռոցկաների շերտը, երկու իրադարձական ցիկլերի իրականացումը գտնվում են իրենց համապատասխան ավագամային հատվածի crate-երում։

- `src/lib.rs`. module organization, feature gates և crate root-ի public exports։
- `src/tune.rs`. P/E միջուկների տիպեր և էներգիայի արդյունավետություն ունեցող միջուկների ցուցակ, cgroup CPU բաշխում, ցածր սպառումի վիճակ և NUMA տեղական կապի հայտնաբերում։
- `src/select/mod.rs`։ `LinuxBackend` ընտրություն, մեկանգամյա հետազոտություն, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` և յուրաքանչյուր handle enum-ի contract forwarding։ `forward!`, `forward_pair!`, `forward_async_triple!` և այլ ցուցմաբանական մակրոներ յուրաքանչյուր վարիանտի համար Գեներելում են forwarding իմպլեմենտացիա։
- `src/select/cache.rs`։ Գործընթացային մակարդակի `io_uring` հասանելիության եռակի վիճակի լիստ (անհայտ, հասանելի, անհասանելի), յուրաքանչյուր աշխատող կեռը հանդիսանում է նույն հետազոտության արդյունքով։
- `src/select/fut.rs`։ Յուրաքանչյուր backend-ի համար ուղղակի future ուղարկում, արտաքին coroutine շերտ չի ավելացնվում, խնայում է լրացուցիչ poll և կրկնվող state machine։
- `src/select/net.rs`։ Երկու backend-ներին ընդհանուր `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw`, ինչպես նաև `LinuxSock`-ի `AsKtlsFd` բանալու հիմնադրումը։
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`. Յուրաքանչյուր ավագամային հատվածի պայմանագիրը ըստ ընթացիկ ավագամային հատվածի փոխանցվում է `io_uring`-ի կամ `epoll`-ի։
- Թոպոլոգիան, ժամացույցը, ազդանշանային շարժիչը, պանակների խմբային սկանավորումը, պրոցեսների ածանցումը, կիսված հիշողությունը, ֆայլերի լսումը և կորիզային TLS-ը իրականացվում են hio_linux_sys-ի կողմից, իսկ crate-ի արմատային մոդուլը վերաթողարկում է միայն `LinuxTopo`-ը, `LinuxClock`-ը, `mono_now_ns`-ը, `LinuxSignal`-ը, `LinuxShm`-ը, `LinuxDirWatch`-ը, `LinuxMountWatch`-ը, `LinuxMountWatchHandle`-ը և kTLS ինտերֆեյսները։
- `io_uring` ավարտման հիման վրա իրականացումը (միջուկային ABI, մանժ, չեղարկում, արթուն դարձնում, սոկետներ, արձանագրության մանժ և ֆայլային տարրական ֆունկցիաներ) գտնվում է [hio_uring](https://docs.rs/hio_uring)։
- `epoll` պատրաստության հիման վրա իրականացումը գտնվում է [hio_epoll](https://docs.rs/hio_epoll)։
- `examples/wake_cancel.rs`. cross-thread wakeup, ասինխրոն no-op և timeout buffer return-ի demo։

## Օգտագործում և ինտերֆեյս

Հետևյալ ամբողջական runnable օրինակը համապատասխանում է `examples/wake_cancel.rs`-ին.

```rust
//! Մեկ Linux իրադարձական ցիկլի վրա խառը արթուն դարձնում, ասինխրոնային ոչ-օպերացիա և ժամանակի անցնելու դեպքում արձանագրության վերադարձ։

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

  /// io_uring ցիկլ։
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Կատարման նմուշ։
  pub fn run() -> io::Result<()> {
    // Ինքնաբույյթ ոչ-օպերացիան և ժամանակի անցնելու փոթոկը գոյություն ունեն միայն ավարտման հիման վրա ավագամային հատվածում։
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Սովորական համակարգային նմանիշները մանժ չունեն, և փոխարեն կարող են միայն բարձրացնել իրադարձությունների հաշվիչը։
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Ասինխրոնային ոչ-օպերացիան կատարվում է նույն ցիկլով։
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Ժամանակի անցնելը արձանագրությունը ողջ է պահում, ժամանակի անցնելուց հետո փոփոխված վերադարձ է։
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

### Ավագամային հատվածի ընտրություն

- `LinuxBackend::Auto`-ը ըստ ամենայնի ինքնաճանաչում է հայտնաբերում. առաջնահաջույց փոփոխական `HIO_LINUX_BACKEND`, ապա կարդում է `/proc/sys/kernel/io_uring_disabled`, վերջում՝ մեկ իրական `io_uring_setup` ստուգում. հաջողությամբ կառուցված մանժը ուղղակի օգտագործվում է, լրացուցիչ հայտնաբերման մանժ չի ստեղծվում։
- `HIO_LINUX_BACKEND`-ը ընդունում է `auto`, `uring`, `io_uring`, `epoll` և `poll`, այլ արժեքները վերադարձնում են `InvalidInput`։
- `LinuxDriver::with_backend`-ը թույլ է տալիս շարունակապես հարկադրել ավագամային հատված. ապրոպայում չհավելված ավագամային հատվածը վերադարձնում է `Unsupported`։
- `LinuxDriver::backend`-ը վերադարձնում է իրականում օգտագործվող `IoUring` կամ `Epoll`։
- `LinuxPlatform::new_driver`-ը համարժեք է `LinuxDriver::new`-ին, ըստ ամենայնի ինքնաճանաչ մոդ։

### Հիմնական driver և cross-core wakeup

- `LinuxPlatform`-ը իրականացնում է `Platform`, `new_driver`-ի միջոցով ստեղծելով ընթացիկ thread-ին bindած `Rc<LinuxDriver>` և cross-thread փոխանցելի `LinuxWake`։
- `LinuxDriver`-ը իրականացնում է `IoDriver`-ը (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) և ապահովում է `cfg`, `live_slot_cnt`, `as_uring` ու `as_epoll`։ Ավարտման տիպի մեթոդներն ու շրջանակի դիտարկման մեթոդները (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) վերաբերում են կոնկրետ շրջանակին և կանչվում են `as_uring()`-ի միջոցով `UringDriver` ստանալուց հետո։
- `LinuxWake`-ը իրականացնում է `RemoteWake`, `wake` նպատակավորված է սովորական նմանիշների համար, `wake_from_core`-ը, երբ կանչող նմանիշը ունի ավագամային հատված և երկու կողմերը `io_uring` են, առաջնահաջույց ընտրում է հաղորդագրությունների մանժի ուղղակի մատուցում, իսկ այլ դեպքում՝ `eventfd`։

### Topology probing և clock

- `LinuxTopo`-ն իրականացնում է `Topology`, ընթերցում է system CPU-երը, NUMA node-երը, SMT group-երը և cpuset/cgroup սահմանափակումները և տրամադրում է core affinity binding։
- `LinuxClock`-ը իրականացնում է `Clock`, `mono_now_ns`-ը վերադարձնում է monotonic nanosecond timestamp։
- `platform::IS_NATIVE`-ը ցույց է տալիս, թե արդյոք ընթացիկ build-ը target է Linux platform-ին։

### Ընդհանուր socket-եր և fixed file table

Պահանջվում է միացնել `net` feature-ը։

- `UnboundSock`-ը գոհարկված է դեռևս կոնկրետ իրադարձական ցիկլի հետ կապ չունեցող շարժառիթ սոկետային նկարագրիչներից (իրականացնում է `AsRawFd` և `AsFd`, `domain` / `sock_type` դիտարկում են պրոտոկոլային ընտանիքն ու տիպը), կարող է `sock_adopt`-ով փոխանցվել նպատակային միջուկին։
- `LinuxSock`-ը ձուլված է `io_uring` կամ `epoll` արժեքներից, առաջարկում է `raw_fd`, `domain`, `sock_type` և `detach_fd`. `io_uring` արժեքը ունի նաև ամրագրված ֆայլային փոթոկի ինդեքս `fixed_idx`, ունակության լուծումից հետո ավտոմատ չեղարկում է փոթոկը և փակում նկարագրիչը։
- `LinuxBufPool`-ը, `LinuxManagedBuf`-ը և `LinuxManagedBufRaw`-ը ապահովում են էջային արենաներով կառավարվող ընդունման բուֆերներ, թույլ են տալիս դիտարկել `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` և կարող են անմիջապես `alloc`-ով վարձակալել մեկ բուֆեր (վերադարձնում է `IoResult`)։ `tcp`-ի հետ միաժամանակ օգտագործելիս `io_uring` տարբերակն ունի նաև `pbuf_active`, `pbuf_inc` և `enobuf_cnt` — երեք դիտարկում, որոնք `epoll`-ի բուֆերային արենայի դեպքում վերադարձնում են `None` (պատրաստված հետնաբաժնում provided buffer ring չկա), իսկ ավարտման տիպի արենաները միշտ վերադարձնում են կոնկրետ արժեքներ։ `epoll` տարբերակը կորիզի բայթային ցուցումների համաձայն վարձակալում է բուֆերներ ըստ կարիքի։
- `LinuxDriver`-ի երկու ավագամային հատվածները երկուսն էլ իրականացնում են `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, ըստ ամենայնի `sock_drop`). Ամրագրված ֆայլային աղյուսակի դիտարկում (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll`-ի դեպքում վերադարձնում է զրո։

### TCP transport և kernel encryption

- `tcp` feature-ը միացնելուց հետո `LinuxDriver`-ը իրականացնում է `TcpDriver`, ներառյալ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (աջակցում է TFO connection establishment), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` և `tcp_shutdown`։
- Միաժամանակ `tcp`-ն և `ktls`-ը միացնելիս արտահանվում են `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` հաստատունները և `TlsCryptoInfo` շարքի կառուցվածքները։ `LinuxSock`-ի `AsKtlsFd` իրականացումը `ktls_supported`-ի միջոցով հաղորդում է `probe_kernel_tls`-ի կաշված արդյունքը, իսկ `install_ktls`-ը `install_ktls_stream`-ի միջոցով մերժում է ոչ հոսքային դիսկրիպտորները և ներարկում ուղարկման ու ընդունման բանալիները։

### UDP batching և segmentation aggregation

Պահանջվում է միացնել `udp` feature-ը։

- `LinuxDriver`-ը իրականացնում է `UdpDriver`-ը՝ ներառյալ համաժամանակեցված կարգավորումները (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), անհամաժամանակեցված առանձին փաթեթների ու խմբային ընդունման-ուղարկման մեթոդները (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) և ոչ բլոկացնող արագ ուղիները (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)։
- Մեկ խմբի առավելագույն ծավալը որոշվում է խմբի տարողունակությամբ, իսկ GSO-ի առանձին փաթեթի բեռի առավելագույնը կախված արձանագրության ընտանիքից՝ հասնելով IPv4-ի 65507 բայթի կամ բնիկ IPv6-ի 65487 բայթի (`gso_max_seg`-ի զննումը ձախողվելու կամ նվազեցվելու դեպքում վերադարձվում է 1)։ Երբ կորիզը չի աջակցում `UDP_SEGMENT`-ին կամ գերազանցման պատճառով սխալ է հաղորդում, փաթեթն ինքնաբերաբար բաժանվում է կամ օգտագործվում է `sendmmsg` ուղին։

### Unix domain socket-եր

Պահանջվում է միացնել `uds` feature-ը։

- `LinuxDriver`-ը իրականացնում է `UdsDriver`, տրամադրում է `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` և `uds_shutdown`, աջակցում է pathname և abstract namespace socket-ներին։

### Ֆայլային գործողություններ և zero-copy send

- `fs` հատկության բացումից հետո արտահանվում է `LinuxFile` (`raw_fd` և `AsRawFd`), `LinuxDriver`-ը իրականացնում է `FsDriver`, `Cap::direct_io` ճիշտ է, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring`-ի դեպքում `SyncMode::Data` և `SyncMode::Barrier` անցնում են `IORING_FSYNC_DATASYNC`, `epoll`-ի դեպքում՝ համապատասխան `fdatasync`, `SyncMode::Full` անցնում է `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ըստ ամենայնի `file_drop`, ինչպես նաև `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`։
- Միաժամանակ `fs` և `tcp` բացված լինելիս `LinuxDriver`-ը իրականացնում է `SendFileDriver::send_file_raw`. `io_uring` պահում է միջուկում զույգ խողովակապանակներ և `splice`-ով ասինխրոնային փոխանցում ֆայլային միջակայքը օղակաձև սոկետի, `epoll` օգտագործում է `sendfile(2)` նույն զրո-օգտված փոխանցման համար։
- `io_uring` աջակցում է ամրագրված արձանագրություններ. `register_buf_li` `IoSliceRaw` ցուցակով գրանցում է `IORING_REGISTER_BUFFERS`, `file_read_fixed_at` և `file_write_fixed_at` ըստ փոթոկի ինդեքսի անցնում են `READ_FIXED` / `WRITE_FIXED`, խնայելով յուրաքանչյուր փոխանցման էջամատիչ ծախսը. `unregister_buf_li` չեղարկում է, ավագամային հատվածի լուծումից նաև մանժը փակելուց առաջ ավտոմատ չեղարկում է։
- `register_buf_li` `unsafe` մեթոդ է. գրանցման ընթացքում արձանագրության հասցեն ու երկարությունը պետք է մնան արժեքավոր, չեն կարող ազատվել կամ վերաբաշխվել։ `epoll` ավագամային հատվածում ամրագրված արձանագրությունների աղյուսակ չկա, գրանցումը վերադարձնում է `Unsupported`, չեղարկումը՝ դատարկ օպերացիա։

### Ոչ Linux cross build

Ոչ-Linux նպատակներում ավագամային հատվածների, ցանցային ու ֆայլային տիպերը չեն արտահանվում, crate-ի հիմնական մասը դատարկ է, որպեսզի ավելի բարձր մշակված տարածքում macOS, Windows և այլ միջավայրերում կարող լինի կատարել տարբեր համակարգերի հավելում և ստուգում։

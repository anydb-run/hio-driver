# hio_linux

A hio futtató Linux-hátszíne, amely egyidejűleg `io_uring` befejezésalapú és `epoll` készenlétalapú eseménytörlőt biztosít, az egyetlen magos végrehajtási ciklushoz kínálva topológia-felmérést, szál-átmeneti ébresztést, fix fájlslotokat, TCP-t, kernel TLS-t, UDP tömegkezelést és szegmensen aggregálást, Unix-domén socketeket, valamint fájl aszinkron primitíveket.

Egy release a futtatókörnyezet alapján automatikusan választ hátszínt: az újabb kernel az `io_uring`-t használja, a régebbi kernel vagy korlátozott konténer pedig az `epoll`-ra esik vissza. Mindkét törlő ugyanazt a nyilvános típuskészletet osztja; a `LinuxDriver` és az egyes fogantyúk fordítási idejű hátszín-enumerációk, így a protokollrétegnek nem kell ismernie a tényleges implementációt.

A befejezésalapú kernelkérések visszatérésükig folyamatosan tartják a puffert és a leíró állapotát, a rendszerszálak pedig nem tartoznak egyetlen gyűrűhöz sem. Az `hio_linux` egyetlen munkamághoz rögzíti a gyűrű példányt, a futó slotokat és a puffertárat, kizárólag a szál-átmeneti ébresztési fogantyút, a `LinuxWake`-t oszthatja meg; az ébresztés először a megosztott atomi éberségi jelet használja, azonos processzben lévő munkamag közvetlenül az üzenetgyűrűn keresztül juttatja el a befejezési eseményt.

## Fő jellemzők

- Két hátszín automatikus illeszkedése: a `LinuxBackend` három módot különböztet meg – automatikus, kényszeres `io_uring` és kényszeres `epoll`; az automatikus mód a felderítés eredményét processzszintű háromállapotú gyorsítótárazásba (ismeretlen, elérhető, nem elérhető) tárolja. Ismeretlen állapotnál először az `io_uring_disabled`-t ellenőrzi, majd ténylegesen létrehozza a gyűrűt; siker esetén elérhetőnek, képességi elutasítás esetén nem elérhetőnek jelöli; elérhetőnél közvetlenül létrehozza a gyűrűt, futásidőben történő letiltás esetén pedig átjelöli nem elérhetőre; nem elérhetőségnél közvetlenül `epoll`-ra vált. Az ideiglenes erőforrás-hiány csak visszaköt, a gyorsítótárat nem módosítja.
- Sikertelenség esetén azonnali visszakötés: ha az `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` vagy `EINVAL`-t ad vissza, akkor tartósan nem elérhetőnek jelöli, és `epoll`-ra vált; `io_uring_disabled=2` esetén a rendszer nem felderít. Az ideiglenes hiányon kívüli további hibákat változtatatlanul továbbítja a felső rétegnek, és nem tárolja őket.
- Fogantyúk hátszín-átmenete azonnali hiba: ha egy `epoll` törlő socketjét vagy fájlját `io_uring` hajtóművel próbáljuk használni, `InvalidInput` hibát kapunk, és nem érintjük meg az adott törlőhöz nem tartozó leírókat.
- Burkolat nélküli kernel-API: a beküldési sor elemek, a teljesítési sor elemek és a megosztott gyűrűfej kernel-ABI szerint bájt-bájt szinten leképeződik, fordítási korabeli méret- és eltolás-assertíókkal ellenőrizve, harmadik féltől származó burkolatolókönyvtár nélkül.
- Fokozatos funkciómegegyeztetés: a gyűrű inicializálása kernel-verzió szerinti támogatottság szerint `EINVAL` zászlóra esik vissza, a műveletkód-felderítés és a gyűrűleíró-regisztráció mind best-effort alapú, hiány esetén általános útra tér vissza.
- Vegyes magközti ébresztés: a `LinuxWake` ébredési zászlót, `eventfd`-t és célgyűrűleírót tartalmaz; ha a célmag nem alvó állapotban van, nem generál rendszerhívást, munkamagok között elsődlegesen `IORING_OP_MSG_RING` null fogantyús továbbítást használ, általános szálak esetén `eventfd`-re esik vissza.
- Aszinkron cancelálás és árvák visszanyerése: az `OpFuture` futó állapotban eldobva átadja a buffer-tulajdonjogot a slot-kontextusnak és aszinkron cancelálást soroz be, kernel késleltetett visszatérése után pedig felszabadítja a buffert, buffer-gyűrű kölcsönzött blokkot vagy új fogadó leírót.
- Várakozás egyetlen beküldéssel: az ébresztés lekérdezése és az előkészített beküldés ugyanazzal a `submit_and_wait(1, ...)` hívással kerül a kernelbe, így a várakozási körökben a beküldés már nem igényel külön rendszerhívást.
- Átmeneti pufferek újrafelhasználása: a rövid elérési utat használó megnyitások és a kisméretű scatter–gather műveletek közösen használják az illesztőprogramban lévő `ScratchPool`-t; az elérésiút-pufferek és az `iovec`-táblák ciklusonként újrahasznosulnak, tétlen állapotban pedig a visszanyerésük a megtartási felső korlátnak megfelelően, szabályozottan történik.
- Egyetlen rekeszkeresés: a befejezési események egyetlen `get_checked_mut` hívással egyszerre ellenőrzik a generációt és szerzik meg a rekeszt; a már felszabadított vagy lejárt befejezéseket a rendszer azonnal eldobja, ismételt táblakeresés nélkül.
- Szinkron destrukció: a `LinuxFile` és a `LinuxSock` egy közös, egymagos `Rc<OwnedFd>`-t használ, a folyamatban lévő műveletek pedig egy-egy klónt birtokolnak; a `Drop` az alapértelmezett `file_drop` / `sock_drop` útján a hívó szálon, megszakításbiztosan végzi a felszabadítást, feladatok várólistára helyezése nélkül.
- Feltételes erőforrás-visszanyerés tétlen állapotban: a `has_dirty_reclaim` csak akkor kap igaz értéket, ha a slabben visszanyerhető lapok jelennek meg, visszanyerési horog van regisztrálva, vagy az átmeneti puffer meghaladja a megtartási felső korlátot; így a tétlen ciklus korlátlan ideig blokkolhat aktív várakozás nélkül.
- Ortogonális funkció-szeletek: az `uring`, `poll` és a `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` mind önállóan kapcsolt fordítást kap; nem Linux célnál üres könyvtárként fordul, így a felsőrétegű munkaterületek teljesíthetik a platformok közti ellenőrzést.
- Hardver- és környezetzárda: a megosztott topológiafeltárás egyetlen átvizsgálási ciklusban olvassa ki az engedélyezett CPU-k `cpu_capacity` értékét, a pillanatkép közvetlenül adja meg a végső Perf/Eff besorolást (a `/sys/devices/cpu_atom/cpus` lista és a `cpu_capacity` szélsőértékei, ha mindkettőből hiányzik az információ, Perf-ként kezeli); a `tune` modul a folyamat cgroup v2 `cpu.max` (vagy a v1 `cpu,cpuacct` csatolás alatti `cpu.cfs_quota_us`) ős-ágcsoportjain keresztül állapítja meg a CPU kvótát, az ACPI platform-szint vagy az akkumulátor-állapot alapján határozza meg az alacsony energiafogyasztású módot; a `ProfileEnv`-t a `hio` futási építője szerkeszti, csak az alaplapméretet és az előre beállított értékeket viszi, a kvóta, az alacsony energiafogyasztás és a topológia-pillanatkép a `HardwareProfile` levezetésénél kerül átszámításra. A `probe_eff_cpu_li` ugyanannak a feltárásnak keretében adja meg az energiahatékony magok listáját, a `confine_eff_cpu` a blokkoló workereket ezen halmazra korlátozza, a `bind_local_numa` az első engedélyezett mag NUMA-csomppontjára állítja be a `MPOL_PREFERRED` értéket, a már topológiával rendelkező hívóoldal a `bind_local_numa_node` használatával adja meg közvetlenül a csomppontot; ha a kernel nem támogatja, hiányzik a jogosultság, vagy a csomppont túlmutat a határon, `false`-t ad vissza hiba nélkül.
- Közös Linux primitívek: a topológia, óra, jel-motor, tömeges könyvtárszkennelés, folyamat-levezetés, megosztott memória, fájl-figyelés és kernel TLS központosan a [hio_linux_sys](https://docs.rs/hio_linux_sys) implementálja; ez a crate csak szerződés-kötést és továbbexportálást végez.

## Feature-gate

- Alapértelmezett funkciók (`uring`, `poll`): két backend közül lehet választani
- `uring` (együtt a `hio_uring`-gal): `io_uring` teljesítésalapú ciklus és a `hio_uring` nyers gyűrű-utasítókód-állapotai
- `poll` (együtt a `hio_epoll`-lal): `epoll` készenléti ciklus
- `net` (együtt a `hio_posix/net`, a két backend `net`): a két backend közös `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`; `io_uring` rögzített fájlfajl-slots tábla
- `tcp` (együtt a `net`, a `hio_posix/tcp`, a két backend `tcp`): `TcpDriver`; `io_uring` puffergyűrű-kezeléses fogadás (`ENOBUFS` újratöltéssel) és `SEND_ZC`, `epoll` készenléti vezérlésű adás-fogadás
- `ktls` (együtt a `hio_linux_sys/ktls`): `SOL_TLS` / `TCP_ULP` kulcs telepítés; ha a `tcp` is engedélyezett, a `LinuxSock` implementálja a `AsKtlsFd`-t, a funkció engedélyezése után a `ktls_supported` jelentési eredményt, `install_ktls` az `install_ktls_stream` révén telepíti az adás-fogadás kulcsait
- `udp` (együtt a `net`, a `hio_posix/udp`, a két backend `udp`): `UdpDriver`, batch adás-fogadás, `set_ttl` / `dont_frag_ok` és nemblokkolós burst gyors útvonal; `io_uring` emellett GSO/GRO szeletelési-összetévesítés
- `uds` (együtt a `net`, a `hio_posix/uds`, a két backend `uds`): `UdsDriver` implementáció, `AF_UNIX` útvonal és absztrakt socket aszinkron kapcsolat-létrehozás, adás-fogadás
- `fs` (együtt a `hio_posix/fs`, a `hio_linux_sys/fs`, a két backend `fs`): `LinuxFile`, `FsDriver` direkt olvasás/írás, `O_DIRECT`, `fsync`/`fdatasync`, előfoglalás és könyvtárkezelés
- `signal` (együtt a `hio_posix/signal`, a `hio_linux_sys/signal`, a két backend `signal`): `SignalDriver`, `LinuxSignal`; a két backend közös `sigaction` kezelő és ébrendezési leíró-slots
- `shm` (együtt a `hio_linux_sys/shm`, a két backend `shm`): `ShmDriver` és `LinuxShm`
- `proc` (együtt a `hio_linux_sys/proc`, a két backend `proc`): `ProcSpawnDriver`, `proc_spawn` és `proc_kill`
- `tty` (együtt a `hio_posix/tty`, a két backend `tty`): `TtyDriver` és `PosixRawGuard`
- `watch` (együtt a `hio_linux_sys/watch`, a két backend `watch`): `WatchDriver`, könyvtár-figyelés, folyamat-bezárási várakozás, nyers leíró várakozás és `LinuxMountWatch` / `LinuxMountWatchHandle`

Legalább az `uring` vagy a `poll` egyikének bekapcsolása szükséges, egyébként a Linux cél fordítása sikertelen lesz. Ha az `fs` és a `tcp` egyszerre engedélyezve van, a `LinuxDriver` emellett `SendFileDriver`-t is implementál: `io_uring` esetben a cső-pool `splice`-jét használja, `epoll` esetben pedig `sendfile`-t.

## Fájl-elrendezés

Ez a crate csak a hátszín-választást és a hordozható fogantyú-réteget tartja, a két eseménytörlő implementációja a saját hátszín crate-ekben található.

- `src/lib.rs`: modul-szerkezet, feature-gate és crate gyök exportálások.
- `src/tune.rs`: P/E magtípusok és hatékony maglista, cgroup CPU-kvóta, alacsony fogyasztású állapot és NUMA helyi kötési felderítés.
- `src/select/mod.rs`: `LinuxBackend` választás, egyszeri feltárás, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` és a különböző nyelvi kezelő-szövetségek továbbítás; `forward!`, `forward_pair!`, `forward_async_triple!` és egyéb deklaratív makrók a változatok szerint generálják a továbbítási implementációkat.
- `src/select/cache.rs`: folyamatszintű `io_uring` elérhetőségi háromállapotú cache (ismeretlen, elérhető, nem elérhető), minden munkamag azonos feltárás-eredményt oszt meg.
- `src/select/fut.rs`: backend szerinti közvetlen future-átadás, nem csavar köré coroutine-t, elkerülve egy extra pollingot és a duplikált állapotgépet.
- `src/select/net.rs`: a két backend közös `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw`, valamint a `LinuxSock` `AsKtlsFd` kulcsalapú telepítése.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: az egyes hajtómű-szerződések jelenlegi hátszín szerinti átirányítása `io_uring`-ra vagy `epoll`-ra.
- A topológia-, óra- és jelmotorokat, a tömeges könyvtárszkennelést, a folyamat-átágítást, a megosztott memóriát, a fájlfelügyeletet és a kernel TLS-t a hio_linux_sys valósítja meg; a crate gyökere csak a `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` és a kTLS interfészeket exportálja újra.
- A `io_uring` befejezésalapú implementáció (kernel ABI, gyűrű, lemondás, ébresztés, socketek, puffergyűrű és fájlprimitívek) itt található: [hio_uring](https://docs.rs/hio_uring).
- Az `epoll` készenlétalapú implementáció itt található: [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: szálközti ébresztés, aszinkron NOP és timeout buffer-visszadás demó.

## Használat és interfész

Az alábbi teljesen futtatható példa a `examples/wake_cancel.rs`-t követi:

```rust
//! Egyszeres Linux eseménytörlőn történő kevert ébresztés, aszinkron noop és időtúllépéses puffer-visszaadás.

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

  /// io_uring ciklus.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Futtatási demó.
  pub fn run() -> io::Result<()> {
    // A nyers noop és az időtúllépéses slotok csak befejezésalapú hátszínen léteznek.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // A rendszerszálak nem birtokolnak gyűrűt, ezért csak esemény-számlálót tudnak növelni.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Az aszinkron noop ugyanabban a törlőben fejeződik be.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Az időtúllépés életben tartja a puffert, lejárata után változatlanul adja vissza.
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

### Hátszín-választás

- A `LinuxBackend::Auto` alapértelmezetten automatikus felderítést végez: elsőként a `HIO_LINUX_BACKEND` környezeti változót használja, majd beolvassa a `/proc/sys/kernel/io_uring_disabled` fájlt, végül egy valódi `io_uring_setup`-pal ellenőrzi; a sikeresen létrehozott gyűrűt azonnal üzembe helyezik, nem hoznak létre extra felderítő gyűrűt.
- A `HIO_LINUX_BACKEND` elfogadja az `auto`, `uring`, `io_uring`, `epoll` és `poll` értékeket; más érték esetén `InvalidInput`-t ad.
- A `LinuxDriver::with_backend` explicit módon kényszeríthet hátszínt; ha a kért hátszín nem fordítódott be, `Unsupported`-t ad.
- A `LinuxDriver::backend` a ténylegesen használt `IoUring`-t vagy `Epoll`-t adja vissza.
- A `LinuxPlatform::new_driver` a `LinuxDriver::new`-val ekvivalens, automatikus módot használ.

### Alapvető driver és magközti ébresztés

- A `LinuxPlatform` implementálja a `Platform`-t, a `new_driver` segítségével létrehoz egy a jelenlegi szálhoz köthető `Rc<LinuxDriver>`-t és szálközöti továbbítható `LinuxWake`-t.
- A `LinuxDriver` megvalósítja az `IoDriver` interfészt (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), valamint biztosítja a `cfg`, `live_slot_cnt`, `as_uring` és `as_epoll` tagokat. A befejezési és a gyűrűfigyelő módszerek (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) a konkrét gyűrűhöz tartoznak, és az `as_uring()` segítségével lekért `UringDriver` példányon hívhatók meg.
- A `LinuxWake` implementálja a `RemoteWake`-t; a `wake` rendszerszálak számára érhető el, a `wake_from_core` pedig akkor, ha a hívó szál hajtóművel rendelkezik és mindkét vége `io_uring`, először az üzenetgyűrű közvetlen eljuttatását használja, egyébként `eventfd`-re esik vissza.

### Topológiai felderítés és óra

- A `LinuxTopo` implementálja a `Topology`-t, olvassa a rendszer CPU-ját, NUMA csomópontokat, hyperthreading csoportokat és cpuset/cgroup korlátokat, biztosítva mag-afinitás köthetést.
- A `LinuxClock` implementálja a `Clock`-ot, a `mono_now_ns` monoton nanoszekundumos időbélyget ad vissza.
- A `platform::IS_NATIVE` azt jelzi, hogy az aktuális build Linux platformra céloz-e.

### Umum socket és rögzített fájltáblázat

A `net` feature engedélyezése szükséges.

- Az `UnboundSock` egy konkrét eseménytörlőhöz még nem kötött alacsony szintű socket leírást takar (implementálja az `AsRawFd`-t és az `AsFd`-t; a `domain` / `sock_type` a protokollcsoportot és a típust mutatja), és a `sock_adopt`-on keresztül áthelyezhető a célmagra.
- A `LinuxSock` `io_uring` vagy `epoll` változatból áll; biztosítja a `raw_fd`, `domain`, `sock_type` és `detach_fd`-t; az `io_uring` változatban fix fájlslot-index is van, a `fixed_idx`, amely a tulajdonlás felszabadításakor automatikusan lejegyzékeli a slotot és lezárja a leíró.
- A `LinuxBufPool`, a `LinuxManagedBuf` és a `LinuxManagedBufRaw` oldalonkénti arénákban kezelt fogadó puffereket biztosít, megfigyelhető a `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` és `mapped_byte_cnt`, valamint közvetlenül lefoglalható egy puffér `alloc`-tal (`IoResult` visszaadásával). Ha egyidejűleg `tcp` is be van kapcsolva, az `io_uring`-változat további `pbuf_active`, `pbuf_inc` és `enobuf_cnt` megfigyelési pontot kínál; ezek az `epoll`-alapú puffertárolókon `None`-t adnak vissza (a készenléti háttérrendszer nem rendelkezik provided buffer ringgel), a befejezési puffertárolók mindig konkrét értéket adnak; az `epoll`-változat a kernel bájtos jelzése alapján igény szerint foglal le puffereket.
- A `LinuxDriver` mindkét hátszíne implementálja a `NetDriver`-t (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, az alapértelmezett `sock_drop`); a fix fájltábla figyelése (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) `epoll` alatt nullát ad.

### TCP transzfer és kernel-kriptó

- A `tcp` feature engedélyezése után a `LinuxDriver` implementálja a `TcpDriver`-t, lefedve a `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (TFO kapcsolódással), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` és `tcp_shutdown` metódusokat.
- Ha egyszerre be van kapcsolva a `tcp` és a `ktls`, exportálásra kerülnek az `install_ktls_key`, a `SOL_TLS`, a `TCP_ULP`, a `TLS_TX`/`TLS_RX`, a `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, a `TLS_CIPHER_*` konstansok, valamint a `TlsCryptoInfo` szerkezetek sorozata. A `LinuxSock` `AsKtlsFd` megvalósítása a `ktls_supported` segítségével jelenti a `probe_kernel_tls` gyorsítótárazott eredményét; az `install_ktls` az `install_ktls_stream` révén, miután elutasítja a nem stream jellegű leírókat, beinjektálja az adatküldő és -fogadó kulcsokat.

### UDP batch-műveletek és segment-aggregáció

A `udp` feature engedélyezése szükséges.

- A `LinuxDriver` megvalósítja az `UdpDriver` interfészt, amely tartalmazza a szinkron konfigurációt (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), az aszinkron egycsomag- és kötegelt küldést-fogadást (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), valamint a nem blokkoló gyors utakat (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- A kötegenkénti felső határt a köteg kapacitása határozza meg; a GSO egycsomagos terhelés felső határa a protokollcsaládtól függően IPv4 esetén 65507 bájtra, natív IPv6 esetén 65487 bájtra korlátozódik (ha a `gso_max_seg`-vizsgálat sikertelen, vagy visszaesés következik be, 1-et ad vissza); ha a kernel nem támogatja az `UDP_SEGMENT` opciót, vagy túllépési hiba jelentkezik, az adatok automatikusan felosztásra, illetve a `sendmmsg` útvonalra váltva kerülnek elküldésre.

### Unix domain socket

A `uds` feature engedélyezése szükséges.

- A `LinuxDriver` implementálja a `UdsDriver`-t, biztosítva a `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` és `uds_shutdown` metódusokat, útvonalas és absztrakt névtér socket-ekkel.

### Fájlműveletek és null buffer másolású küldés

- Az `fs` funkció engedélyezése esetén exportálódik a `LinuxFile` (`raw_fd` és `AsRawFd`), a `LinuxDriver` implementálja a `FsDriver`-t; `Cap::direct_io` igaz, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring` alatt `SyncMode::Data` és `SyncMode::Barrier` az `IORING_FSYNC_DATASYNC`-t, `epoll` alatt a `fdatasync`-t, `SyncMode::Full` pedig a `fsync`-t használja), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, az alapértelmezett `file_drop`, valamint `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Ha az `fs` és a `tcp` egyszerre engedélyezve van, a `LinuxDriver` implementálja a `SendFileDriver::send_file_raw`-t: `io_uring` esetén a magon belüli párosított csőket gyorsítótárazza, és `splice`-sal aszinkron módon juttat el fájl-intervallumokat stream socket-re, `epoll` esetén pedig `sendfile(2)`-val hajtja végre a szintén nullamásolásos küldést.
- Az `io_uring` fix puffert támogat: a `register_buf_li` `IoSliceRaw` listával regisztrál `IORING_REGISTER_BUFFERS`-re, a `file_read_fixed_at` és a `file_write_fixed_at` slot-index alapján `READ_FIXED` / `WRITE_FIXED` utasításokat ad ki, elkerülve minden transzfernél a lapzárási költséget; a `unregister_buf_li` lejegyzékezi, a hajtómű felszabadításakor a gyűrű bezárása előtt automatikusan lejegyzékezi.
- A `register_buf_li` `unsafe` metódus: a regisztráció ideje alatt a puffer címe és hossza érvényben marad, nem szabad felszabadítani vagy újrafoglalni. Az `epoll` hátszínben nincs fix puffer-tábla, a regisztráció `Unsupported`-t ad, a lejegyzékelés üres művelet.

### Nem Linux cross-build

Nem Linux céloknál nem exportálódik hajtómű-, hálózat- és fájltípus; a crate törzse üres, így a felsőrétegű munkaterületek macOS, Windows és más környezetben is elvégezhetik a platformok közti fordítást és ellenőrzést.

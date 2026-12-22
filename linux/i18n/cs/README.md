# hio_linux

Linux backend hio runtime poskytuje jak `io_uring` kompletační událostní smyčku, tak `epoll` událostní smyčku podle připravenosti; jednonukleové výkonné smyčce nabízí detekci topologie, probuzení napříč vlákny, pevné souborové sloty, TCP, jaderný TLS, UDP sbalování a agregaci segmentů, Unix doménové sockety a asynchronní souborové prvoznaky.

Uvolnění podle běhového prostředí automaticky vybere backend: nová jádra používají `io_uring`, stará jádra nebo omezené kontejnery přepadnou na `epoll`. Obě smyčky sdílejí stejnou sadu veřejných typů, `LinuxDriver` i jednotlivé handlery jsou enumerace podle kompilačního backendu; protokolská vrstva nemusí znát skutečnou implementaci.

Kompletační požadavky jádra drží bufer i stav popisu do jejich vrácení, běžná systémová vlákna však k žádné smyčce nepřiřazená. `hio_linux` připevní instanci smyčky, in-flight sloty a buferové pooly na jedno pracovní jádro; napříč vlákny se sdílí pouze probuzovací handler `LinuxWake`. Probuzení preferuje sdílenou atomární flag připravenosti, pracovní jádro ve stejném procesu může kompletační události doručit přímo přes message smyčku.

## Klíčové vlastnosti

- Automatické přizpůsobení dvou backendů: `LinuxBackend` rozlišuje automatický režim, nucený `io_uring` a nucený `epoll`; automatický režim ukládá závěr detekce do procesní trojstavové cache (neznámé, dostupné, nedostupné). Při neznámém nejdřív zkontroluje `io_uring_disabled`, pak skutečně vytvoří smyčku – úspěch zapíše jako dostupné, odmítnutí funkcí jako nedostupné; při dostupném vytvoří smyčku přímo, pokud je v době běhu zakázána, přejde na nedostupné; při nedostupném jde rovnou na `epoll`. Dočasné nedostatky zdrojů způsobí jen přepad, cache se nezmění.
- Selhání = přepad: pokud `io_uring_setup` vrátí `ENOSYS`, `EPERM`, `EACCES` nebo `EINVAL`, zapíše se trvale nedostupné a přepne se na `epoll`; systém s `io_uring_disabled=2` se nedetekuje. Zbývající chyby kromě dočasného nedostatku se vrací bez změny a neukládají se do cache.
- Handlery napříč backendy okamžitě chybová: předání socketu nebo souboru z `epoll` smyčky do `io_uring` driveru vrátí `InvalidInput` a nedotkne deskriptor, který dané smyčce nepatří.
- Jádrové rozhraní bez obalu: položky fronty odesílání, položky fronty dokončení a sdílené záhlaví prstence jsou po bajt mapovány podle jádrového ABI, ověřovány kompilačními tvrzeními o velikosti a posunech, bez obalovacích knihoven třetích stran.
- Postupná dohoda o vlastnostech: inicializace prstence se podle míry podpory dané verze jádra vrací na flagy `EINVAL`, detekce operátorů a registrace deskriptorů prstence se usilovně povolují a při nedostupnosti se vrací na univerzální cestu.
- Hybridní probuzení napříč jádry: `LinuxWake` drží příznak bdělosti, `eventfd` a deskriptor cílového prstence; pokud cílové jádro nespí, systémové volání se neprovádí, napříč pracovními jádry se dává přednost bezúchytové odeslance `IORING_OP_MSG_RING`, běžná vlákna se vrací na `eventfd`.
- Asynchronní zrušení a úklid osiřelých: `OpFuture` při zahození v letícím stavu předá vlastnictví bufferů slotovému kontextu a zařadí asynchronní zrušení, po zpožděném vrácení jádra se uvolňují buffere, zapůjčené bloky prstence bufferů nebo nové příjmové deskriptory.
- Jednorázové odeslání s čekáním: rozbuzení pollů i odložené odeslání společně s jediným `submit_and_wait(1, ...)` vstupují do jádra; čekací kolo již neplatí za odeslání navíc jedno systémové volání.
- Opětivé použití dočasného bufferu: otevírání krátké cesty i malé operace scatter-gather sdílejí `ScratchPool` v ovladači; buffer cesty i tabulka `iovec` se opakovaně používají v každém kole, při nečinnosti se uvolňují s omezením dle limitu výdrže.
- Jednorázové vyhledání slotu: události dokončení jedním `get_checked_mut` zároveň ověří generaci a získají slot; uvolněné či expirované dokončení se okamžitě zahodí, bez opakování dotazu v tabulce.
- Synchronní destrukce: `LinuxFile` a `LinuxSock` sdílejí jedno `Rc<OwnedFd>`; každá probíhající operace drží klon. `Drop` přes výchozí `file_drop` / `sock_drop` v volajícím vlákně uvolní způsobem bezpečným vůči ukončení operací, bez zařazení úlohy do fronty.
- Podmíněné uvolnění při nečinnosti: `has_dirty_reclaim` se nastaví na pravdivo pouze, pokud se v slabu objeví uvolnitelné stránky, jsou-li registrovány hooky pro uvolnění, nebo překročí dočasné buffery limit výdrže; smyčka nečinnosti tak může neomezeně blokovat, aniž by se marně točila.
- Ortogonální feature řezy: `uring`, `poll` a `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` se každé samostatně řídí kompilačními bránami; ne-Linux cíle se kompilují do prázdné knihovny, takže horní workspace může dokončit křížplatformní kontrolu.
- Detekce hardwaru a prostředí: Detekce sdílené topologie během jediného průchodu načte `cpu_capacity` každého povoleného CPU; snímek přímo poskytne konečnou klasifikaci Perf/Eff (seznam `/sys/devices/cpu_atom/cpus` a extrémy `cpu_capacity`; pokud oba údaje chybějí, použije se Perf). Modul `tune` posuzuje kvótu CPU podle řetězce nadřazených cgroup v2 daného procesu (`cpu.max`, případně v1 `cpu.cfs_quota_us` pod připojením `cpu,cpuacct`) a nízkopříkonový režim podle úrovně platformy ACPI nebo stavu baterie. `ProfileEnv` sestavuje runtime builder `hio` a přenáší pouze základní velikost stránky a předvolby; kvóta, nízkopříkonový režim a snímek topologie se započítají při odvození `HardwareProfile`. `probe_eff_cpu_li` během jediné detekce poskytne seznam energeticky efektivních jader, `confine_eff_cpu` omezí blokující worker na tuto množinu a `bind_local_numa` nastaví `MPOL_PREFERRED` pro NUMA uzel prvního povoleného jádra; volající, kteří již mají topologii, místo toho použijí `bind_local_numa_node` k přímému určení uzlu. Pokud jádro podporu nenabízí, chybí oprávnění nebo je uzel mimo rozsah, vrátí se `false` namísto selhání.
- Sdílené Linux prvoznaky: topologie, hodiny, signálový engine, hromadné skenování adresářů, start procesů, sdílená paměť, sledování souborů a jaderný TLS jsou centralizovaně implementovány v [hio_linux_sys](https://docs.rs/hio_linux_sys); tento crate pouze vazí smlouvy a přeexportuje.

## Bránění vlastností

- Výchozí funkce (`uring`, `poll`): lze vybrat jeden ze dvou backendů
- `uring` (současně se zapne `hio_uring`): dokončovací cyklus `io_uring` a konstanty operací s původním okruhem `hio_uring`
- `poll` (současně se zapne `hio_epoll`): cyklus připravenosti `epoll`
- `net` (současně se zapnou `hio_posix/net` a oba backendy `net`): `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` a `LinuxManagedBufRaw` sdílené oběma backendy; tabulka pevných slotů souborů `io_uring`
- `tcp` (současně se zapnou `net`, `hio_posix/tcp` a oba backendy `tcp`): `TcpDriver`; hostování příjemních paketů v vyrovnávacím okruhu `io_uring` (včetně opětovného doplnění při `ENOBUFS`) a `SEND_ZC`; odesílání i příjem řízené cyklem připravenosti `epoll`
- `ktls` (současně se zapne `hio_linux_sys/ktls`): instalace klíčů `SOL_TLS` / `TCP_ULP`; při současném zapnutí `tcp` implementuje `LinuxSock` `AsKtlsFd`, po aktivaci této funkce `ktls_supported` hlásí výsledek detekce a `install_ktls` prostřednictvím `install_ktls_stream` instaluje klíče pro příjem i odesílání
- `udp` (současně se zapnou `net`, `hio_posix/udp` a oba backendy `udp`): `UdpDriver`, hromadný příjem a odesílání, `set_ttl` / `dont_frag_ok` a neblokovací rychlá cesta pro nárazové přenosy; `io_uring` navíc nabízí segmentaci a agregaci GSO/GRO
- `uds` (současně se zapnou `net`, `hio_posix/uds` a oba backendy `uds`): implementace `UdsDriver` a asynchronní vytváření spojení, příjem i odesílání cest `AF_UNIX` a abstraktních soketů
- `fs` (současně se zapnou `hio_posix/fs`, `hio_linux_sys/fs` a oba backendy `fs`): `LinuxFile`, pevně orientované čtení a zápis `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, předalokace a správa adresářů
- `signal` (současně se zapnou `hio_posix/signal`, `hio_linux_sys/signal` a oba backendy `signal`): `SignalDriver` a `LinuxSignal`; oba backendy sdílejí zpracovatele `sigaction` a sloty probouzejících deskriptorů
- `shm` (současně se zapne `hio_linux_sys/shm` a oba backendy `shm`): `ShmDriver` a `LinuxShm`
- `proc` (současně se zapne `hio_linux_sys/proc` a oba backendy `proc`): `ProcSpawnDriver`, `proc_spawn` a `proc_kill`
- `tty` (současně se zapne `hio_posix/tty` a oba backendy `tty`): `TtyDriver` a `PosixRawGuard`
- `watch` (současně se zapne `hio_linux_sys/watch` a oba backendy `watch`): `WatchDriver`, sledování adresářů, čekání na ukončení procesů, čekání na původní deskriptory a `LinuxMountWatch` / `LinuxMountWatchHandle`

Vyžaduje se alespoň jeden z `uring` nebo `poll`, jinak selže kompilace pro Linux cíl. Při současném zapnutí `fs` a `tcp` navíc `LinuxDriver` implementuje `SendFileDriver`: `io_uring` používá pipe pool `splice`, `epoll` používá `sendfile`.

## Rozložení souborů

Tento crate drží pouze vrstvu výběru backendu a portabilní handlery; implementace obou událostních smyček se nachází v příslušných backend cratech.

- `src/lib.rs`: organizace modulů, bránění vlastností a veřejné exporty kořene crate.
- `src/tune.rs`: typy jader P/E a seznam efekturních jader, cgroup CPU kvóta, stav nízkého výkonu a detekce lokálního NUMA vazby.
- `src/select/mod.rs`: výběr `LinuxBackend`, jednorázová detekce a přenosy podle smluv mezi `LinuxDriver` / `LinuxWake` / `LinuxPlatform` a jednotlivými výčty handleů; deklarativní makra jako `forward!`, `forward_pair!` a `forward_async_triple!` generují implementace přenosů podle variant.
- `src/select/cache.rs`: procesní třístavová mezipaměť dostupnosti `io_uring` (neznámá, dostupná, nedostupná); všechna pracovní jádra sdílejí výsledek jediné detekce.
- `src/select/fut.rs`: futures se přímo předávají podle backendu bez další vrstvy korutin, čímž se eliminuje další průchod a duplikace stavového automatu.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` sdílené oběma backendy a instalace klíčů `AsKtlsFd` v `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: forward smluv jednotlivých driverů podle aktuálního backendu do `io_uring` nebo `epoll`.
- Topologii, časovač, ovladač signálů, hromadné skenování adresářů, odvozování procesů, sdílenou paměť, sledování souborů a TLS v jádře implementuje modul hio_linux_sys; kořenový crate pouze znovu exportuje `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` a rozhraní kTLS.
- Kompletační implementace `io_uring` (jaderná ABI, smyčka, zrušení, probuzení, sockety, buferová smyčka a souborové prvoznaky) se nachází v [hio_uring](https://docs.rs/hio_uring).
- Ready implementace `epoll` se nachází v [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demonstrace probuzení napříč vlákny, asynchronních no-op a vrácení bufferů s časovým limitem.

## Použití a rozhraní

Níže uvedený kompletně spustitelný příklad odpovídá `examples/wake_cancel.rs`:

```rust
//! Smíšené probuzení, asynchronní NOP a vrácení buferu s expirací na jedné Linux událostní smyčce.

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

  /// Smyčka io_uring.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Spuštění dema.
  pub fn run() -> io::Result<()> {
    // Raw NOP a expirační sloty existují pouze v kompletačním backendu.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Běžná systémová vlákna neudrží smyčku, takže mohou pouze zvýšit událostní počítadlo.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asynchronní NOP se dokončí přes tutéž smyčku.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Expirace podrží bufer v životě, po uplynutí se vrátí bez změny.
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

### Výběr backendu

- `LinuxBackend::Auto` výchozí automatická detekce: proměnná prostředí `HIO_LINUX_BACKEND` má prioritu, dále se čte `/proc/sys/kernel/io_uring_disabled`, nakonec se ověří jedním reálným `io_uring_setup`; úspěšně vytvořená smyčka se rovnou uvede do provozu, nevytvoří se žádná navíc detekční smyčka.
- `HIO_LINUX_BACKEND` přijímá `auto`, `uring`, `io_uring`, `epoll` a `poll`, ostatní hodnoty vracejí `InvalidInput`.
- `LinuxDriver::with_backend` umožňuje explicitní nucení backendu; požadování nekompilovaného backendu vrátí `Unsupported`.
- `LinuxDriver::backend` vrací skutečně používané `IoUring` nebo `Epoll`.
- `LinuxPlatform::new_driver` je ekvivalent `LinuxDriver::new`, používá automatický režim.

### Základní ovladač a probuzení napříč jádry

- `LinuxPlatform` implementuje `Platform`, prostřednictvím `new_driver` vytváří `Rc<LinuxDriver>` vázané na aktuální vlákno a `LinuxWake` přenosný napříč vlákny.
- `LinuxDriver` implementuje `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) a poskytuje `cfg`, `live_slot_cnt`, `as_uring` a `as_epoll`. Metody dokončení a pozorování smyčky (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) patří ke konkrétní smyčce a volají se po získání `UringDriver` prostřednictvím `as_uring()`.
- `LinuxWake` implementuje `RemoteWake`; `wake` pro běžná vlákna, `wake_from_core` preferuje přímé doručení přes message smyčku, když volající vlákno drží driver a oba konce jsou `io_uring`, jinak přepadne na `eventfd`.

### Detekce topologie a hodiny

- `LinuxTopo` implementuje `Topology`, čte systémová CPU, NUMA uzly, hyperthreading skupiny a omezení cpuset/cgroup a poskytuje jádrové vázání podle afinity.
- `LinuxClock` implementuje `Clock`, `mono_now_ns` vrací monotonní nanosekundové časové razítko.
- `platform::IS_NATIVE` označuje, zda aktuální build je cílen na linuxovou platformu.

### Všeobecné sockety a pevná tabulka souborů

Vyžaduje zapnutí vlastnosti `net`.

- `UnboundSock` encapsuluje základní deskriptor socketu ještě nepřiřazeného konkrétní událostní smyčce (implementuje `AsRawFd` a `AsFd`, `domain` / `sock_type` zobrazí protokolovou rodinu a typ); přes `sock_adopt` lze migrovat na cílové jádro.
- `LinuxSock` se skládá z variant `io_uring` nebo `epoll`, poskytuje `raw_fd`, `domain`, `sock_type` a `detach_fd`; varianta `io_uring` má navíc index pevného souborového slotu `fixed_idx`, při destrukci vlastnictví se slot automaticky odregistrová a deskriptor zavře.
- `LinuxBufPool`, `LinuxManagedBuf` a `LinuxManagedBufRaw` poskytují přijímací vyrovnávací paměti spravované podle stránkových arén, umožňují pozorovat `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` a `mapped_byte_cnt` a lze jimi přímo `alloc` pronajmout jednu oblast (vrací se `IoResult`). Při současném zapnutí `tcp` mají varianty `io_uring` navíc `pbuf_active`, `pbuf_inc` a `enobuf_cnt`; tato tři pozorovaná hodnota vrací na aréně `epoll` hodnotu `None` (připravený backend nemá provided buffer ring), zatímco aréna dokončení vždy vrací konkrétní hodnotu. Varianta `epoll` si podle doporučení jádra o velikosti bajtů pronajímá paměť podle potřeby.
- Oba backends `LinuxDriver` implementují `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, výchozí `sock_drop`); pozorování pevné souborové tabulky (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) pod `epoll` vrací nulu.

### TCP přenos a jádrové šifrování

- Po zapnutí vlastnosti `tcp` implementuje `LinuxDriver` `TcpDriver`, pokrývající `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (podpora TFO vytváření spojení), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`.
- Při současném zapnutí `tcp` a `ktls` se exportují konstanty `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` a řady struktur `TlsCryptoInfo`. Implementace `AsKtlsFd` u `LinuxSock` hlásí prostřednictvím `ktls_supported` výsledky mezipaměti `probe_kernel_tls` a `install_ktls` po odmítnutí neprůtokových popisovačů prostřednictvím `install_ktls_stream` vloží klíče pro příjem a odesílání.

### UDP dávkování a agregace segmentů

Vyžaduje zapnutí vlastnosti `udp`.

- `LinuxDriver` implementuje `UdpDriver`, včetně synchronní konfigurace (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynchronního přenosu jednotlivých paketů a dávek (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) a neblokujících rychlých cest (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Horní hranice jedné dávky určuje kapacita dávky; horní hranice užitečného zatížení jednotlivého paketu GSO se podle rodiny protokolů shoduje s 65507 bajty pro IPv4 a 65487 bajty pro nativní IPv6 (po selhání nebo snížení úrovně sondy `gso_max_seg` se vrací 1). Pokud jádro nepodporuje `UDP_SEGMENT` nebo hlásí překročení limitu, systém automaticky rozděluje datagram nebo přepne na cestu `sendmmsg`.

### Unix doménové sockety

Vyžaduje zapnutí vlastnosti `uds`.

- `LinuxDriver` implementuje `UdsDriver`, poskytuje `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`, podpora socketů s cestičkou i abstraktním namespace.

### Souborové operace a zero-copy odesílání

- Po zapnutí feature `fs` se exportuje `LinuxFile` (`raw_fd` a `AsRawFd`), `LinuxDriver` implementuje `FsDriver`, `Cap::direct_io` je pravdivé, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (pod `io_uring` `SyncMode::Data` i `SyncMode::Barrier` jdou přes `IORING_FSYNC_DATASYNC`, pod `epoll` odpovídá `fdatasync`, `SyncMode::Full` jde přes `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, výchozí `file_drop`, dále `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Při současném zapnutí `fs` a `tcp` `LinuxDriver` implementuje `SendFileDriver::send_file_raw`: `io_uring` cachuje v jádru spárované pipe a přes `splice` asynchronně přenáší souborový interval do stream socketu, `epoll` používá `sendfile(2)` pro totožné zero-copy odesílání.
- `io_uring` podporuje pevné buffery: `register_buf_li` registruje `IORING_REGISTER_BUFFERS` jako seznam `IoSliceRaw`, `file_read_fixed_at` a `file_write_fixed_at` jdou podle indexu slotu přes `READ_FIXED` / `WRITE_FIXED`, což eliminuje při každém přenosu overhead lockování stránek; `unregister_buf_li` odregistruje, při destrukci driveru se automaticky odregistruje i před zavřením smyčky.
- `register_buf_li` je `unsafe` metoda: v průběhu registrace musí adresa a délka bufferů zůstat validní, nesmí se uvolnit ani realokovat. Backend `epoll` nemá pevnou buferovou tabulku, registrace vrací `Unsupported`, odregistrace je no-op.

### Nelinuxové křížové buildy

Pod ne-Linux cíli se driver, síťové ani souborové typy neexportují; tělo crate je prázdné, což zajišťuje, že horní workspace může dokončit křížplatformní kompilaci a kontrolu v macOS, Windows a jiných prostředích.

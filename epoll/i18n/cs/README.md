# hio_epoll

Backend s detekcí připravenosti pro Linux v běhovém prostředí hio. Jednojádrovou smyčku událostí nese na jediném deskriptoru `epoll`; poskytuje probuzení mezi vlákny, topologii a hodinové údaje, správu připravenosti soketů, TCP, UDP, Unix doménové sokety, operace se soubory, naslouchání signálům a odesílání přes `sendfile`.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) lze použít přímo, nebo se v automatickém režimu v případě, že jádro `io_uring` nepodporuje (např. verze nižší než 5.1) nebo jsou v kontejneru omezená oprávnění, přepne na tento crate. Obě sdílejí stejný soubor veřejných typů a smlouvu ovladače [hio_trait](https://docs.rs/hio_trait), takže protokoly vyšších vrstev nemusí znat skutečný backend.

`epoll` nedokáže ovládat běžné soubory; volání týkající se disku se svěřují sdílenému vláknku diskového poolu spuštěnému na vyžádání, dokončovací události se vracejí do smyčky událostí prostřednictvím probuzení.

## Klíčové vlastnosti

- Smyčka událostí s jediným deskriptorem: `epoll_create1` vytvoří smyčku, `epoll_pwait2` s nanosekundovým časováním sklízí připravené události (na starších jádrech se spadne na `epoll_wait` zaokrouhlený nahoru na milisekundy), v jednom kole maximálně 128 událostí, po neaktivním rekvilování se zachová 32 slotů.
- Spouštění na hraně: při převzetí soketu se jednou zaregistruje zájem o čtení `EPOLLIN | EPOLLET | EPOLLRDHUP` a čtecí hrana oznamuje pouze skutečné přechody stavu. `EPOLLET` platí podle registrované položky, nikoli podle bitu události, takže zápisový zájem `EPOLLOUT` je též spouštěn na hraně: při prvním zastavení zapisovatele se začlení do téže registrace a zůstane v ní, poté každé zápisové `EAGAIN` vyvolá oznamení nové hrany připravenosti k zápisu ze strany jádra a trvalé zastavení zápisu již nevyvolává `EPOLL_CTL_MOD`. Pro každý soket se zaznamenává režim zájmu zaregistrovaný jádrem a registrace se mění pouze při prvním vybavení; selhání úpravy vymaže bity připravenosti ve vyrovnávací paměti a předá chybu příštím čekání, nikdy se nepovažuje za připravenost.
- Bránění mezipaměti připravenosti čtení: jedno čtení kratší než kapacita buforu prokazuje vyprázdnění soketu, okamžitě se smažou `RD_READY` / `RD_ASSUMED`, další příjem se zastaví na `epoll_pwait2`; při plném čtení okna se mezipaměťové bity zachovají, okrajově spouštěné jádro neohlásí stejný stav čitelnosti opakovaně, mezipaměťové bity umožní dalšímu přijmu přímý vstup do jádra bez trvalého zastavení. Výsledek o nulových bajtech (poloviční uzavření vzdálenou stranou) také zachová mezipaměťové bity, následující čtení se nadále vrací 0. Dokumentace modulu explicitně uvádí tuto invariantu „vypráznit do `EAGAIN` nebo zachovat plné okno“.
- Vyrovnávací paměť připravenosti a ověření generace: obal rukojeti sdílí `Sock` ze sdíleného engine [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) a přímo obsahuje `Rc<SockReady>`; kritická cesta čte bity z vyrovnávací paměti, aniž by vypůjčovala ovladač nebo hledala v tabulce. `SockReadyTable` pro každý slot ověřuje generaci `ReadyKey`, takže zpožděné události jádra netrefí slot, který již byl uvolněn nebo znovu použit.
- Izolace polovičního uzavření a expirovaných chyb: `EPOLLRDHUP` se označí jako `RD_EOF`, označuje pouze uzavření zapisovací strany vzdálenou stranou, neprobouzí čekající zapisovatele; při `WouldBlock` se smaže mezipaměťová poloha bity a expirovaný `RD_ERR`, přetrvávající chyby se oznámí dalším `EPOLLERR`.
- Odesílání bez signálů: cesta `send` jednotně nese `MSG_NOSIGNAL`, reset vzdálenou stranou se vrátí jako chyba, nevzniká `SIGPIPE`.
- Hlídaní soketů s aktivním opovládáním: je `DriverCfg.net_busy_poll_us` nenulové, přejaté sokety (včetně `sock_from_std_tcp` / `sock_from_std_udp`) nastaví `SO_BUSY_POLL` jednorázově a podle aktuálního jádra volajícího vlákna nastaví `SO_INCOMING_CPU`, takže síťová vrstva nechá soft-IRQ příjmu paketů daného soketu na stejném jádru. Když jádro nepodporuje nebo zamítne libovolnou volbu, ponechá se výchozí cesta přerušení, převzetí nadále uspěje.
- Probuzení mezi vlákny: `EpollWake` se skládá z `eventfd` a sdíleného `AwakeFlag`. Během běhu cílové smyčky se pouze nastaví flag, zápis do počítadla se provede až při blížícím se uspání cílové smyčky; po uzavření smyčky je probuzení prázdnou operací.
- Čisté kolo bez půjček: stav nasazení signálů se ukládá na `EpollDriver`, při absenci naslouchání se celé kolo signalizačních půjček přeskočí; čtyři vláknem lokální zpožděné uvolňovací fronty nejprve zkontrolují prázdnost, prázdné kolo neudělá degradaci slabé referencí ani nebere frontu na půjčku.
- Reuse generických slotů: sloty pro naslouchání adresářům / procesům / surovým deskriptorům a naslouchání přípojení spravuje `GenSlab` z [hio_slab](https://docs.rs/hio_slab), lokalizace podle indexu a generace v O(1), opožděné jádrové události nedorazí na uvolněný nebo znovu vyuzitý slot.
- Sdílená perzistentní registrace monitorování: vlastní monitorování adresářů ovladače sdílí jeden popisovač `inotify`, při prvním použití se zaregistruje jednou a poté se pouze znovu nastaví jednorázový zájem, po ukončení čekání se jádrové registrace již nepřidávají ani neodstraňují. Venkovní `LinuxDirWatch` při každém čekání zaregistruje svůj popisovač do samostatného slotu; po zavření se uvolní spolu s popisovačem a každá souběžná instance má vlastní waker. Fronta odloženého uvolnění přenáší vlastnictví popisovače, takže zpožděné odhlášení náhodně neodstraní novou registraci se stejným číslem.
- Reuse sdíleného základu: [hio_posix](https://docs.rs/hio_posix) poskytuje vláknou pool souborů a soketové pomocné funkce, [hio_linux_sys](https://docs.rs/hio_linux_sys) poskytuje topologii, hodiny, signálový engine, hromadné skenování adresářů, spouštění procesů, sdílenou paměť, naslouchání souborům a opovládání surových deskriptorů; oba Linux backendy sdílejí stejnou implementaci.
- Nulová kopie v jádře: při současném zapnutí `fs` a `tcp` se implementuje `SendFileHost`, který pomocí `libc::sendfile` odesílá úsek souboru do streamovacího soketu; horní mez pro jeden přenos určuje `TRANSFER_MAX` tohoto hooku (1 MiB). Před každým voláním se nejprve zkontroluje bit připravenosti k zápisu ve vyrovnávací paměti a zastavení nastane pouze tehdy, pokud není připraven; po zaplnění odesílacího bufferu pokračuje v přenosu další kolo připravenosti k zápisu.
- Synchronní destruktor: `Drop` na `EpollSock` v volajícím vláknu bezpečně zruší zájmy, vrátí slot, zavře deskriptor a probudí zastavené úlohy; `EpollFile` sdílí deskriptor přes `Rc<OwnedFd>`, operace v průběhu drží každý svůj klon, poslední držitel uzavře. Vrchní vrstva přes výchozí `sock_drop` / `file_drop` přímo zahodí handle, uvolnění neposílá úlohy.
- Orthogonální feature slice: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – každý je samostatně gate-ovaný, odpovídající prymity se přinášejí podle potřeby; ne-Linuxové cíle se pořád dají kompilovat.

## Bránění vlastností

- Výchozí prázdné funkce: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (spolu se zapnutím `hio_posix/net`, `hio_reactor/net` a `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, stav připravenosti soketu a `NetDriver` / `NetStdDriver`
- `tcp` (spolu se zapnutím `net`, `hio_posix/tcp` a `hio_reactor/tcp`): implementace `TcpDriver`, vektorové odesílání a příjem, spravované přijímání s pronájmem bloků podle adaptivní třídy velikosti
- `udp` (spolu se zapnutím `net`, `hio_posix/udp` a `hio_reactor/udp`): implementace `UdpDriver`, hromadné odesílání a přijímání, odesílání a přijímání ECN a segmentované odesílání
- `uds` (spolu se zapnutím `net`, `hio_posix/uds` a `hio_reactor/uds`): implementace `UdsDriver`, sokety pro cesty a abstraktní namespace
- `fs` (spolu se zapnutím `hio_posix/fs`, `hio_linux_sys/fs` a `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, sdílený engine [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)
- `ktls` (spolu se zapnutím `hio_linux_sys/ktls`): při současném zapnutí `tcp` implementuje `EpollSock` rozhraní `AsKtlsFd`; `ktls_supported` hlásí výsledek zkoušky a `install_ktls` přes `install_ktls_stream` instaluje klíče pro odesílání a příjem
- `signal` (spolu se zapnutím `hio_posix/signal` a `hio_linux_sys/signal`): `SignalDriver`, rukojeť signálu je `LinuxSignal` z hio_linux_sys
- `shm` (spolu se zapnutím `hio_linux_sys/shm`): `ShmDriver` a `EpollShm`
- `proc` (spolu se zapnutím `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` a `proc_kill`
- `tty` (spolu se zapnutím `hio_posix/tty`): `TtyDriver` a `EpollRawGuard`
- `watch` (spolu se zapnutím `hio_linux_sys/watch`): `WatchDriver`, monitorování adresářů, čekání na ukončení procesů, čekání na surové popisovače a monitorování tabulky připojení `EpollMountWatch`

Při současném zapnutí `fs` a `tcp` implementuje `EpollDriver` navíc `SendFileHost` a `SendFileDriver`.

## Struktura souborů

- `src/lib.rs`: organizace modulů, bránění vlastností a veřejné exporty kořene crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, událostní smyčka `epoll`, sdílený stav připravenosti `ReactorInner`, pomocné vyprazdňování a odkládací fronta `hio_slab::DeferQueue` (změna zájmu o zápis, uvolnění socketu/listenera).
- `src/wake.rs`: `EpollWake` složený z `eventfd` a `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, implementace `ReactorHost`, forward `NetDriver` / `NetStdDriver` do sdíleného enginu a bránění mezipaměti připravenosti čtení (`note_stream_read`).
- `src/tcp.rs`: forward `TcpDriver` a rozprostřené odesílání s `MSG_NOSIGNAL` pro `StreamVecHost`.
- `src/udp.rs`: forward `UdpDriver` a packet-by-packet zádrž pro `UdpBatchHost`.
- `src/uds.rs`: forward `UdsDriver`; souborová cesta a abstraktní jmenný prostor jsou kódovány sdíleným enginem.
- `src/fs.rs`: nepřímořené handle `EpollFile`, bind `FsBlockHost` a forward `FsDriver`; obecné operace poskytuje `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, scatter-gather čtení/zapisování, rozsahové zámky, odkazy a časové otisky.
- `src/fs_bulk.rs`: svěřuje hromadné skenování adresářů a dotazy na svazky z hio_linux_sys do diskového poolu.
- `src/signal.rs`: `SignalDriver`, propojuje procesní signálový registr z hio_linux_sys.
- `src/watch.rs`: `WatchDriver` a tokenová slotová tabulka založená na `GenSlab`; adresáře, ukončení procesů a čekání na surové deskriptory.
- Monitorovací kanál pro tabulku montáží `EpollMountWatch` a tabulka slotů pro montáže založená na `GenSlab`; u každého vícestupňového čekání na témže kanálu je zaregistrována jedna instance `hio_slab::wait::WaitSet`, zrušení odstraní pouze vlastní registraci a po přijetí události se probudí všechna aktivní čekání.
- `src/proc.rs`: `ProcSpawnDriver`, binduje implementaci spouštění procesů z hio_linux_sys.
- `src/shm.rs`: `ShmDriver` a `EpollShm`.
- `src/splice.rs`: implementace `SendFileHost`, horní mez 1 MiB na jeden přenos a jedno volání `libc::sendfile`; `SendFileDriver` přeposílá do sdíleného skeletu `send_file_range`, opakování a zpětný odklon řeší hio_reactor.
- `src/net_ext.rs`: ladění soketů a export nativních handle pro `NetExtDriver`.
- `src/uds_pass.rs`: přenos více deskriptorů, `MAX_PASS_FD` a pomocné funkce odesílání/příjmu pocházejí ze sdíleného enginu.
- `src/tty.rs`: raw režim terminálu a čtení/zapisování rozměrů.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` a `epoll.rs` pokrývají gating připravenosti, slotovou tabulku a odkládací frontu; integrační testy jsou ve kořenovém adresáři `tests/`.
- Topologii a hodiny poskytuje hio_linux_sys, tento crate je neexportuje znovu.

## Použití a rozhraní

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Jiná vlákna mohou zklonovat EpollWake a zavolat wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Základní driver a probuzení mezi vlákny

- `EpollPlatform` implementuje `Platform`: `probe_topo` vrací `LinuxTopo` z hio_linux_sys, `new_driver` vytvoří `Rc<EpollDriver>` vázaný na aktuální vlákno a mezi vlákny klonovatelné `EpollWake`. `EpollDriver::new` je privátní, konstrukce jednotně prochází tímto vstupem.
- `EpollDriver` implementuje `IoDriver`: `flush_submit` (model připravenosti nemá odesílací frontu, vrací počet signálových odeslání uzamčených v tomto kole), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (vrací deskriptor `epoll`) a `local_wake`.
- `EpollDriver::cfg()` vrací platnou konfiguraci `DriverCfg`: před vytvořením se ověří parametry, `SqPoll`, `IoPoll` a `napi` se normalizují na čekání na přerušení, rozpočet pro busy polling soketů a `setup_tier` se ponechají beze změny; `register_aux_drain` registruje háček pro pomocné vyprazdňování se slabou referencí; po zapnutí `fs` hlásí `fs_pool_started` a spouští `fs_pool` diskový pool tohoto cyklu.
- `EpollWake` implementuje `RemoteWake`, `wake` lze zavolat z libovolného vlákna. Handle generuje `new_driver`, klony sdílejí stejný `eventfd`; po zavření smyčky se volání stane prázdnou operací.
- `hio_posix::aux::AuxDrain::drain` vrací počet položek zpracovaných v tomto kole. `submit_wait` před uspáním a po návratu vyprázdní každou registrovanou frontu, položky zapsané jádrem v jádrovém vláknu nečekají na časovače.

### Topologie a hodiny

- `LinuxTopo` z hio_linux_sys implementuje `Topology`, čte povolená logická CPU a poskytuje `pin_current` a `pin_verify` pro vázání na jádro.
- `LinuxClock` z hio_linux_sys implementuje `Clock`, `now_ns` čte monotónní hodiny; `mono_now_ns` vrací nanosekundový časový razítko stejné hodiny.
- `platform::IS_NATIVE` označuje, zda je aktuální build cílen na Linux platformu.

### Sokety a bufery

Vyžaduje zapnutí vlastnosti `net`.

- `UnboundSock` inkapsuluje deskriptory ještě nezařazené do smyčky, implementuje `AsRawFd` a `AsFd`, lze zobrazit protokol a typ pomocí `domain` a `sock_type` a migrovat na cílové jádro jako hodnotu.
- `EpollSock` je soket již přejatý smyčkou, poskytuje `raw_fd`, `domain`, `sock_type` a `AsRawFd`. Tento typ nelze sdílet mezi vlákny; po zavření `raw_fd` vrací `-1`.
- `EpollBufPool` a `EpollManagedBuf` jsou typové aliasy pro `ManagedBufPool` a `ManagedBuf` z [hio_buf](https://docs.rs/hio_buf), sdílejí stejnou implementaci jako ostatní backendy.
- `EpollDriver` implementuje `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` a výchozí `sock_drop`; dále implementuje `NetStdDriver`, poskytující `sock_from_std_tcp` a `sock_from_std_udp`.
- Nově vytvořené deskriptory se jednotně nastaví na neblokující a `FD_CLOEXEC`, a podle `SockCfg` se aplikují volby jako reuse adres, odesílací/přijímací bufery a `IPV6_V6ONLY`.

### TCP a odesílání souborů

Vyžaduje zapnutí vlastnosti `tcp`.

- `EpollDriver` implementuje `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`.
- `tcp_connect_with` nejprve dokončí běžné připojení a poté odešle první paket; asynchronní připojení signalizuje připravenost zapisu a pomocí `SO_ERROR` rozlišuje úspěch od odmítnutí.
- `tcp_recv_managed` přijímá pouze jádrem dodaná read-ready událení, půjčuje pool bloky podle 3-bitové adaptivní velikostní třídy na soket (K1/K2/K4/K16/K64, počáteční K4): při plném čtení kapacity bloku se stoupne o jedno, po souvislých krátkých čteních se sníž o jedno, `EAGAIN` zachová tředu. Horká cesta již `FIONREAD` nvolá ani nepotřebuje `MSG_PEEK` pro kontrolu zastaralého okraje; `FIONREAD` zůstává pouze jako veřejné rozhraní pro dotazování `NetExtDriver::sock_fionread`.
- Vektorové příjímání používá `readv`, vektorové odesílání používá `sendmsg` s `MSG_NOSIGNAL`, do 16 `iovec` se umístí na stack, nad toho se přesune na heap a je omezeno `UIO_MAXIOV`. `tcp_send_zc` na `epoll` nemá zero-copy cestu, je totožné s `tcp_send`.
- Při současném zapnutí `fs` a `tcp` předává `SendFileDriver::send_file_raw` rozsah souboru sdílenému skeletu `send_file_range`. Ověření, backoff zapisovatelných bitů i klasifikace chyb probíhají v `hio_reactor`; tento crate provede pouze jediný `sendfile`. Nulová délka se vrátí jako `Ok(0)` před oříznutím; `sendfile` ji vyloží jako odeslání až na konec souboru. Délka se ořízne podle rozsahu, který lze reprezentovat jako `i64`, a překročení posunu se hlásí jako chyba pouze tehdy, když je délka větší než nula.
- Po zapnutí `ktls` implementace `AsKtlsFd` u `EpollSock` prostřednictvím `ktls_supported` hlásí mezipaměťovaný výsledek `probe_kernel_tls`; `install_ktls` po odmítnutí ne-streamových popisovačů pomocí `install_ktls_stream` nainstaluje klíče pro příjem a odesílání; schopnost `ktls` u `EpollDriver` odpovídá `all(tcp, ktls)` a pokud není zapnuta, má hodnotu false.

### UDP přenos

Vyžaduje zapnutí vlastnosti `udp`.

- `EpollDriver` implementuje `UdpDriver`: synchronní konfigurace `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asynchronní odesílání/přijímání `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; neblokující fast path `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Horní hranice jedné dávky určuje kapacita dávky. Při dávkovém přijímání i odesílání se celá dávka nejprve zkusí zpracovat jediným `recvmmsg` nebo `sendmmsg`; pokud jádro tuto funkci nepodporuje, přejde se na postupné zpracování jednotlivých paketů pomocí `recvmsg` a `sendmsg`.
- `set_gro` nastavuje `UDP_GRO`; `gso_max_seg` jedinou zkouškovou operací detekuje podporu `UDP_SEGMENT` a podle adresní rodiny vrátí horní mez užitečné datové nálože (IPv4 65507, IPv6 65487). Při selhání zkoušky nebo selhání resetu vrátí 1. `udp_send_gso` sloučí segmenty do jednoho `sendmsg` s `UDP_SEGMENT`; počet segmentů je omezen kapacitou segmentace.
- Cílová adresa připojeného soketu se validuje kachem vzdálené strany uloženým při převzetí a `udp_connect`, batch odesílání nepovolá `getpeername` batch po batch; při neshodě cílové adresy se nadále zamítne jako `EISCONN`.

### Unix doménové sokety

Vyžaduje zapnutí vlastnosti `uds`.

- `EpollDriver` implementuje `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`, podpora souborových cest a abstraktních jmen s NUL prvním bytem.
- `uds_bind` při `EADDRINUSE` nejprve prozkoumá cestu; pouze staré položky, které jsou nadále soubor soketu a odmítají připojení, se smažou a zopakuje, aktivní naslouchače a běžné soubory zůstávají beze změny.

### Operace se soubory

Vyžaduje zapnutí vlastnosti `fs`.

- `EpollFile` poskytuje `raw_fd`, `AsRawFd` a `Debug`. Po zavření `raw_fd` vrací `-1`.
- `EpollDriver` implementuje `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, výchozí `file_drop`, dále `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` podporuje `O_DIRECT` a nápovědu k vyřazení cache; positionální čtení/zapisování používá `pread` a `pwrite` bez posouvání sdíleného souborového kurzoru; `SyncMode::Data` a `Barrier` v `file_sync` jdou přes `fdatasync`, `Full` přes `fsync`.
- `EpollDriver` implementuje `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` a `fs_set_time`.

### Signály

Vyžaduje zapnutí vlastnosti `signal`.

- `EpollDriver` implementuje `SignalDriver`, `Cap::signal` je `POSIX_SUPPORTED` a poskytuje `signal_open`, `signal_next` a `signal_close`; signálové handle je `hio_linux_sys::signal::LinuxSignal`, sdílí stejný procesní signálový registr a procesor jako backend `io_uring`.
- Stav nasazení se ukládá na driveru, `signal_open` nastaví true, `signal_close` a uzavření smyčky osvěží podle skutečného stavu; kolo bez naslouchání nepoužije signálový stav.

### Cross-platform build

Pod ne-Linux cílem je tělo crate prázdné, typy driverů, sítě, souborů a signálů neexistují. Vrchní workspace díky tomu dokončí cross-platform kompilaci a kontrolu v macOS, Windows a dalších prostředích.

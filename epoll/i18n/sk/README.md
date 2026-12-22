# hio_epoll

Linuxový ready-state backend pre hio runtime. Jedným popisovačom `epoll` prevádzkuje jedrovú slučku udalostí a poskytuje prebudenie naprieč vláknami, topológiu a hodiny, riadenie pripravenosti soketov, TCP, UDP, Unix doménové sokety, súborové operácie, monitorovanie signálov a odosielanie cez `sendfile`.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) možno používať priamo alebo sa v automatickom režime naň prepnúť, keď jadro nepodporuje `io_uring` (napr. verzia nižšia než 5.1) alebo keď sú v kontajneri obmedzené oprávnenia. Oba režimy zdieľajú rovnakú sadu verejných typov a zmluvu ovládača [hio_trait](https://docs.rs/hio_trait), takže protokoly vyššej úrovne nepotrebujú poznať skutočné backendové rozhranie.

`epoll` neumie ovládať bežné súbory; výzvy súvisiace s diskom sa odovzdávajú zdieľanému vláknu diskového poolu spustenému na vyžiadanie a dokončené udalosti sa vráť do slučky udalostí spolu s prebudením.

## Hlavné vlastnosti

- Jednoduchý popisovač slučka udalostí: `epoll_create1` vytvára slučku, `epoll_pwait2` so nanosekundovou exspiráciou zbiera hotovostné stavy (na starších jadrách sa odpojí na `epoll_wait` s milisekundovou exspiráciou zaokrúhľenou nahor), jeden cyklus spracuje max. 128 udalostí, po uvoľnení voľného stavu sa udrží 32 slotov.
- Spúšťanie na hranici: pri prevzatí soketu sa jednorazovo zaregistruje záujem o čítanie `EPOLLIN | EPOLLET | EPOLLRDHUP` a čítacia hranica oznamuje iba skutočný prechod stavu. `EPOLLET` sa aktivuje podľa registrovanej položky, nie podľa bitu udalosti, preto je aj záujem o zápis `EPOLLOUT` spúšťaný na hranici: pri prvom zastavení zapisovateľa sa zapíše do tej istej registrácie a zostáva v nej. Následne jadro pri každom zápise, pri ktorom nastane `EAGAIN`, oznámi novú hranicu dostupnosti na zápis; v stabilnom stave po zastavení zápisu sa už `EPOLL_CTL_MOD` nevyvoláva. Pre každý soket sa zaznamenáva režim záujmu registrovaný jadrom a registrácia sa mení iba pri prvom nastavení. Ak úprava zlyhá, bit pripravenosti vo vyrovnávacej pamäti sa vymaže a chyba sa prenesie do nasledujúceho čakania; nikdy sa nepovažuje za pripravenosť.
- Cache riadenie čitateľskej hotovosti: ak je jedno čítanie kratšie ako kapacita bufferu, dokáže sa, že soket je vyčerpaný, a okamžite sa vymaže `RD_READY` / `RD_ASSUMED`; ďalšie prijímanie stojí na `epoll_pwait2`. Keď sa prečíta celé okno, cache bit sa zachová; okrajovo spúšťané jadro nebude opakovane oznamovať rovnaký čitateľný stav, cache bit umožňuje ďalšiemu prijímajúcemu vstúpiť priamo do jadra bez trvalého státia. Výsledok nula bytov (half-close od protistrany) tiež zachová cache bit, ďalšie čítania vráť priamo 0. Dokumentácia modulu uvádza túto invariantnosť „vyčerpanie na `EAGAIN` alebo zachovanie plného okna".
- Vyrovnávacia pamäť pripravenosti a overovanie generácií: obal handle zdieľa `Sock` z engine [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) a priamo obsahuje `Rc<SockReady>`. Na horúcej ceste sa bit pripravenosti číta z vyrovnávacej pamäte bez požičiavania ovládača ani vyhľadávania v tabuľke. `SockReadyTable` pre každú pozíciu overuje generáciu `ReadyKey`, takže oneskorené udalosti jadra nemôžu zasiahnuť uvoľnenú alebo znovu použitú pozíciu.
- Half-close a izolácia expirovaných chýb: `EPOLLRDHUP` sa zaznamená ako `RD_EOF`, označuje len, že protistrana uzavrela zapisovaciu stranu, neprobí čakajúcich zapisovateľov; pri strete s `WouldBlock` sa vymažú cache bity a expirované `RD_ERR`, stále existujúce chyby oznamuje ďalšie `EPOLLERR`.
- Odosielanie bez signálu: `send` cesta jednotne používa `MSG_NOSIGNAL`, reset protistrany sa vráti ako chyba, `SIGPIPE` sa nevygeneruje.
- Soket busy-polling: keď je `DriverCfg.net_busy_poll_us` nenulové, adoptované sokety (vrátane `sock_from_std_tcp` / `sock_from_std_udp`) jednorazovo nastaví `SO_BUSY_POLL` a podľa aktuálneho jadra volajúceho vlákna nastaví `SO_INCOMING_CPU`, aby sieťový stack nechal softové prerušenia príjmu pre tento soket na tom istom jadre. Ak jadro nepodporuje alebo odmieta ktorýkoľvek parameter, zachová sa len predvolaná cesta prerušení, adopcia stále úspešná.
- Prebudenie naprieč vláknami: `EpollWake` pozostáva z `eventfd` a zdieľaného `AwakeFlag`. Kým cieľová slučka beží, len sa nastaví vlajka; do počítadla sa zapíše až keď cieľ ide do spánku; po uzatvorení slučky je prebudenie no-op.
- Čistý cyklus s nulovým požičaním: signálový obranný stav sa cacheuje na `EpollDriver`, keď nie sú žiadne monitorovania, celý cyklus preskočí požičanie signálového stavu; štyri thread-local lazy-free zväzky najprv skontrovali prázdnosť, prázdny cyklus nerobí demóciu weak-reference ani neberie požičanie zväzku.
- Prekrúženie generičnej slotovej tabuľky: sloty pre monitorovanie adresárov, procesov, raw popisovačov a mount monitorov udržiava `GenSlab` z [hio_slab](https://docs.rs/hio_slab) s O(1) lokalizáciou podľa indexu a generácie; oneskorené jadrové udalosti neposedia uvoľnené alebo prekrúžené sloty.
- Zdieľaná trvalá registrácia počúvania: vlastné počúvanie adresára ovládača zdieľa jeden deskriptor `inotify`. Pri prvom použití sa zaregistruje jednorazovo a následne sa opätovne nastavuje iba jednorazový záujem; po skončení čakania sa jadrovo registrované položky nepridávajú ani neodstraňujú. Vonkajší `LinuxDirWatch` pri každom čakaní zaregistruje svoj deskriptor do samostatnej pozície a po zatvorení sa uvoľní spolu s deskriptorom; každá súbežná inštancia má vlastný waker. Fronta oneskoreného uvoľnenia nesie vlastníctvo deskriptora, takže oneskorené odhlásenie náhodne neodstráni novú registráciu s rovnakým číslom.
- Prekrúženie zdieľaného základu: [hio_posix](https://docs.rs/hio_posix) poskytuje súborové vlákna poolu a soketové pomôcky, [hio_linux_sys](https://docs.rs/hio_linux_sys) poskytuje topológiu, hodiny, signálový engine, hromadné skenovanie adresárov, spúšťanie procesov, zdieľanú pamäť, súborový monitoring a raw popisovačové poll; oba Linuxové backendy zdieľajú rovnakú implementáciu.
- Nulové kopírovanie v jadre: pri súčasnom zapnutí `fs` a `tcp` sa implementuje `SendFileHost`, ktorý pomocou `libc::sendfile` odosiela úsek súboru do tokového soketu. Hornú hranicu jedného volania určuje `TRANSFER_MAX` daného závesu (1 MiB). Pred každým volaním sa najprv overí bit dostupnosti na zápis vo vyrovnávacej pamäti a zastavenie nastane iba v prípade, že nie je pripravený. Po naplnení odosielacej vyrovnávacej pamäte pokračuje v prenos ďalšie kolo, keď sa zápis stane pripraveným.
- Synchrónna deštrukcia: `Drop` pre `EpollSock` na volajúcom vlákne cancellation-safe odhlási záujom, vráti slot, zavrie popisovač a prebudí čakajúce úlohy; `EpollFile` zdieľa popisovač cez `Rc<OwnedFd>`, bežiace operácie držia kópie, posledný držiteľ zavre. Horná vrstva cez predvolené `sock_drop` / `file_drop` jednoducho zahodí handle, uvoľnenie nedispečuje úlohu.
- Ortogonálne feature rezy: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – každý je samostatne gatingovaný, príslušné prímiv sa načítavajú podľa potreby; ciele iné ako Linux zostávajú kompilovateľné.

## Feature gate

- Predvolané prázdne funkcionality: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (súčasne sa zapnú `hio_posix/net`, `hio_reactor/net`, `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, stav pripravenosti soketu a `NetDriver` / `NetStdDriver`
- `tcp` (súčasne sa zapnú `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementácia `TcpDriver`, odosielanie a prijímanie pomocou vektorov a spravované prijímanie paketov s prenájmom blokov podľa adaptívnej triedy veľkosti
- `udp` (súčasne sa zapnú `net`, `hio_posix/udp`, `hio_reactor/udp`): implementácia `UdpDriver`, hromadné odosielanie a prijímanie, ECN pri odosielaní a prijímaní a segmentované odosielanie
- `uds` (súčasne sa zapnú `net`, `hio_posix/uds`, `hio_reactor/uds`): implementácia `UdsDriver`, sokety s cestami a v abstraktnom menovom priestore
- `fs` (súčasne sa zapnú `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, zdieľaný engine [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)
- `ktls` (súčasne sa zapne `hio_linux_sys/ktls`): pri súčasnom zapnutí `tcp` implementuje `EpollSock` rozhranie `AsKtlsFd`, `ktls_supported` hlási výsledok detekcie a `install_ktls` prostredníctvom `install_ktls_stream` nainštaluje kľúče na odosielanie a prijímanie
- `signal` (súčasne sa zapnú `hio_posix/signal`, `hio_linux_sys/signal`): `SignalDriver`, handle signálu je `LinuxSignal` z hio_linux_sys
- `shm` (súčasne sa zapne `hio_linux_sys/shm`): `ShmDriver` a `EpollShm`
- `proc` (súčasne sa zapne `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` a `proc_kill`
- `tty` (súčasne sa zapne `hio_posix/tty`): `TtyDriver` a `EpollRawGuard`
- `watch` (súčasne sa zapne `hio_linux_sys/watch`): `WatchDriver`, počúvanie adresárov, čakanie na ukončenie procesov, čakanie na surové deskriptory a `EpollMountWatch` na počúvanie tabuľky pripojení

Pri súčasnom zapnutí `fs` a `tcp` implementuje `EpollDriver` navyše `SendFileHost` a `SendFileDriver`.

## Súborová štruktúra

- `src/lib.rs`: organizácia modulov, feature gate a verejné exporty na koreni crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` udalostný cyklus, zdieľaný stav hotovosti `ReactorInner`, pomocné vyskúvanie a odložená fronta `hio_slab::DeferQueue` (zmeny záujmu o zápis, uvoľnenie soketu/poslúchateľa).
- `src/wake.rs`: `EpollWake` zložené z `eventfd` a `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, implementácia `ReactorHost`, presmerovanie `NetDriver` / `NetStdDriver` do zdieľaného engine a cache riadenie čitateľskej hotovosti (`note_stream_read`).
- `src/tcp.rs`: presmerovanie `TcpDriver` a rozložité odosielanie `MSG_NOSIGNAL` pre `StreamVecHost`.
- `src/udp.rs`: presmerovanie `UdpDriver` a po-paketové odpojenie `UdpBatchHost`.
- `src/uds.rs`: presmerovanie `UdsDriver`; súborový súbor a abstraktný namespace kóduje zdieľaný engine.
- `src/fs.rs`: nepríhľadný handle `EpollFile`, viazanie `FsBlockHost` a presmerovanie `FsDriver`; všeobecné operácie poskytuje `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, rozptýlené/zoskupené čítanie/zápis, intervalové závery, odkazy a časové pečiatky.
- `src/fs_bulk.rs`: odovzdá hromadné skenovanie adresárov a dotazovanie na informácie o zvitkoch z hio_linux_sys na diskový pool.
- `src/signal.rs`: `SignalDriver`, napojenie procesovej úrovňovej signálovej registračnej tabuľky z hio_linux_sys.
- `src/watch.rs`: `WatchDriver` a token slot tabuľka založená na `GenSlab`; čakanie na adresár, ukončenie procesu a raw popisovač.
- `src/mount.rs`: Tabuľa monitorovania pripojení `EpollMountWatch` a tabuľa slotov pripojení založená na `GenSlab`; každé z viacerých čakaní na tom istom monitore má jednu zaregistrovanú inštanciu `hio_slab::wait::WaitSet`, zrušenie odstráni iba vlastnú registráciu a príchod udalosti prebudí všetky aktívne čakania.
- `src/proc.rs`: `ProcSpawnDriver`, viazanie implementácie spúšťania procesov z hio_linux_sys.
- `src/shm.rs`: `ShmDriver` a `EpollShm`.
- `src/splice.rs`: implementácia `SendFileHost` s hornou hranicou 1 MiB na jedno volanie a jedným volaním `libc::sendfile`; `SendFileDriver` presmeruje volanie na zdieľaný kostrbový kód `send_file_range`, opakovanie a odďaľovanie realizuje hio_reactor.
- `src/net_ext.rs`: optimalizácia soketov a export natívneho handle pre `NetExtDriver`.
- `src/uds_pass.rs`: prenos viacero popisovačov, `MAX_PASS_FD` a pomôcky pre odosielanie/prijímanie pochádzajú zo zdieľaného engine.
- `src/tty.rs`: raw režim terminálu a čítanie/zápis rozmerov.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` a `epoll.rs` pokrývajú gating hotovosti, tabuľku slotov a odloženú frontu; integračné testy sa nachádzajú v koreňovom adresári `tests/`.
- Topológiu a hodiny poskytuje hio_linux_sys, tento crate ich neexportuje znovu.

## Použitie a rozhranie

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Iné vlákna môžu sklonovať EpollWake a zavolať wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Základné ovládanie a prebudenie naprieč vláknami

- `EpollPlatform` implementuje `Platform`: `probe_topo` vráti `LinuxTopo` z hio_linux_sys, `new_driver` vytvorí `Rc<EpollDriver>` viazaný na aktuálne vlákno a `EpollWake`, ktorý sa dá sklonovať naprieč vláknami. `EpollDriver::new` je privátne, konštrukcia prechádza vždy touto bránou.
- `EpollDriver` implementuje `IoDriver`: `flush_submit` (ready-state model nemá odosielači front, vráti počet signálov doručených v tomto cykle), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (vráti popisovač `epoll`) a `local_wake`.
- `EpollDriver::cfg()` vráti platnú hodnotu `DriverCfg`: pred vytvorením sa overia parametre, `SqPoll`, `IoPoll` a `napi` sa normalizujú na čakanie na prerušenie, rozpočet pre aktívne vyhovovanie soketu a `setup_tier` sa ponechajú nezmenené; `register_aux_drain` zaregistruje háčik na pomocné vyprázdňovanie so slabou referenciou; po aktivácii `fs` `fs_pool_started` a `fs_pool` resp. hlásia a spúšťajú diskový pool daného cyklu.
- `EpollWake` implementuje `RemoteWake`, `wake` sa dá zavolať z ľubovoľného vlákna. Handle generuje `new_driver`, kópie zdieľajú rovnaký `eventfd`; po uzatvorení slučky sa volanie stane no-op.
- `hio_posix::aux::AuxDrain::drain` vráti počet položiek spracovaných v tomto cykle. `submit_wait` pred spánkom aj po návrate vyprázdni registrované zdroje, položky vtlačované jadrými vláknami nečakajú na časovač.

### Topológia a hodiny

- `LinuxTopo` z hio_linux_sys implementuje `Topology`, načíta povolené logické CPU a poskytuje `pin_current` a `pin_verify` na viazanie jadra.
- `LinuxClock` z hio_linux_sys implementuje `Clock`, `now_ns` číta monotónne hodiny; `mono_now_ns` vráti nanosekundový časový údaj z rovnakých hodín.
- `platform::IS_NATIVE` označuje, či aktuálna build smeruje do Linuxovej platformy.

### Sokety a buffere

Vyžaduje zapnutý feature `net`.

- `UnboundSock` zapúšťa popisovač ešte nepripojený k nejakej slučke, implementuje `AsRawFd` a `AsFd`, `domain` a `sock_type` zobrazia protokolovú rodinu a typ, a cez hodnotu sa dá premiestniť na cieľové jadro.
- `EpollSock` je soket už adoptovaný slučkou, poskytuje `raw_fd`, `domain`, `sock_type` a `AsRawFd`. Tento typ sa nedá preniesť naprieč vláknami; po uzavretí `raw_fd` vráti `-1`.
- `EpollBufPool` a `EpollManagedBuf` sú typové aliasy pre `ManagedBufPool` a `ManagedBuf` z [hio_buf](https://docs.rs/hio_buf), zdieľané s ostatnými backendmi.
- `EpollDriver` implementuje `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` a predvolené `sock_drop`; navyše implementuje `NetStdDriver` s `sock_from_std_tcp` a `sock_from_std_udp`.
- Nové popisovače sa jednotne nastavujú ako neblokujúce s `FD_CLOEXEC` a podľa `SockCfg` sa aplikujú opcie ako opakovanie adresy, odosielači/prijímači buffere a `IPV6_V6ONLY`.

### TCP a odosielanie súborov

Vyžaduje zapnutý feature `tcp`.

- `EpollDriver` implementuje `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` a `tcp_shutdown`.
- `tcp_connect_with` najprv dokončí bežné pripojenie a potom odoslela prvý paket; asynchrónne pripojenie signálom zapisovateľnej hotovosti a pomocou `SO_ERROR` rozlíši úspech od zamietnutia.
- `tcp_recv_managed` prijíma len jadrovo odoslané čitateľné hotovosti, pre každý soket 3-bitovú adaptívnu veľkostnú triedu (K1/K2/K4/K16/K64, počiatočne K4) si požičiava bloky z poolu: prečítanie celého bloku zvýši stupeň, séria krátkych čítaní zníži stupeň, `EAGAIN` zachová stupeň. Horúca cesta už nezavolá `FIONREAD` ani nepotrebuje `MSG_PEEK` na kontrolu zastaraného okraja; `FIONREAD` zostáva len ako verejné dotazovacie rozhranie `NetExtDriver::sock_fionread`.
- Vektorové prijímanie používa `readv`, vektorové odosielanie `sendmsg` s `MSG_NOSIGNAL`; do 16 `iovec` položiek sa umiestni na stack, nad limit sa presunie na heap a obmedzuje `UIO_MAXIOV`. `tcp_send_zc` na `epoll` nemá zero-copy cestu, funguje rovnako ako `tcp_send`.
- Pri súčasnom zapnutí `fs` a `tcp` odovzdá `SendFileDriver::send_file_raw` rozsah súboru zdieľanej kostrici `send_file_range`. Overovanie, presun bitu zapisovateľnosti a triedenie chýb prebiehajú v hio_reactor; tento crate vykoná iba jediný `sendfile`. Nultú dĺžku vráti `Ok(0)` ešte pred jej ostrihnutím a `sendfile` ju vyhodnotí ako odoslanie až po koniec súboru. Dĺžka sa osekne na rozsah, ktorý možno reprezentovať ako `i64`, pričom prekročenie posunu nahlási chybu iba vtedy, ak je dĺžka väčšia než nula.
- Po aktivácii `ktls` implementácia `AsKtlsFd` v `EpollSock` hlási pomocou `ktls_supported` výsledok z vyrovnávacej pamäte `probe_kernel_tls`; `install_ktls` po zamietnutí neprotokových popisovačov cez `install_ktls_stream` nainštaluje kľúče na odoslanie a prijímanie; schopnostný bit `ktls` v `EpollDriver` sa rovná `all(tcp, ktls)`, pri deaktivácii je false.

### UDP prenos

Vyžaduje zapnutý feature `udp`.

- `EpollDriver` implementuje `UdpDriver`: synchroná konfigurácia `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asynchrónne odosielanie/prijímanie `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; neblokovacia rýchla cesta `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Hornú hranicu jednej dávky určuje kapacita dávky. Pri dávkovom prijímaní a odosielaní sa celá dávka najprv pokúsi spracovať jediným volaním `recvmmsg` alebo `sendmmsg`; ak jadro túto funkciu nepodporuje, prejde sa na postupné volania `recvmsg` a `sendmsg` pre jednotlivé balíky.
- `set_gro` nastaví `UDP_GRO`; `gso_max_seg` jediným testovacím pokusom overí podporu `UDP_SEGMENT` a podľa adresnej rodiny vráti hornú hranicu užitočnej nálože (65507 pre IPv4, 65487 pre IPv6); ak test alebo reset zlyhajú, vráti 1. `udp_send_gso` zoskupí segmenty do jediného volania `sendmsg` s `UDP_SEGMENT`, pričom počet segmentov obmedzuje kapacita segmentácie.
- Cieľová adresa pre pripojený soket sa overuje kópiou protistrany z adopcie a `udp_connect`, hromadné odosielanie nevola `getpeername` po každej šarži; nezhoda cieľovej adresy sa zamietne s `EISCONN`.

### Unix doménové sokety

Vyžaduje zapnutý feature `uds`.

- `EpollDriver` implementuje `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` a `uds_shutdown`, podporuje cesty v súborevom systéme a abstraktné mená s NUL ako prvým byteom.
- `uds_bind` pri strete s `EADDRINUSE` najprv zistí cestu; vymaže a skúsi znova len ak stále existuje socket súbor s zamietnutým spojením, aktívni listeneri a bežné súbory zostanú nedotknuté.

### SÚBOROVÉ OPERÁCIE

Vyžaduje zapnutý feature `fs`.

- `EpollFile` poskytuje `raw_fd`, `AsRawFd` a `Debug`. Po uzavretí `raw_fd` vráti `-1`.
- `EpollDriver` implementuje `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, predvolené `file_drop` a navyše `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` podporuje `O_DIRECT` a výzvu na vypnutie cache; čítanie/zápis s pozíciou používa `pread` a `pwrite` bez posúvania zdieľaného súborového kurzora; `file_sync` s `SyncMode::Data` a `Barrier` ide cez `fdatasync`, `Full` cez `fsync`.
- `EpollDriver` implementuje `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` a `fs_set_time`.

### Signály

Vyžaduje zapnutý feature `signal`.

- `EpollDriver` implementuje `SignalDriver`, `Cap::signal` je `POSIX_SUPPORTED` a poskytuje `signal_open`, `signal_next` a `signal_close`; signálový handle je `hio_linux_sys::signal::LinuxSignal`, zdieľaný s `io_uring` backendom – rovnaká procesová úrovňová signálová registrácia a handler.
- Obranný stav sa cacheuje v driveri, `signal_open` nastaví pravdu, `signal_close` a uzavretie slučky ho obnovia podľa skutočného stavu; cykly bez monitorovania nepožičiavajú signálový stav.

### Cross-platform build

Na ne-Linuxových cieľoch je telo crate prázdne – typy ovládania, siete, súborov aj signálov neexistujú. Horné workspace tak dokážu dokončiť cross-platform kompiláciu a kontrolu v prostrediach ako macOS, Windows a pod.

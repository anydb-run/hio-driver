# hio_epoll

A hio futtatókörnyezet Linux készenlét-alapú backendje. Egyetlen `epoll` leíróval hordozza a magonkénti eseménykörfutást, és biztosít processzenkeresztüli ébresztést, topológia- és óraműkezelést, socket-készenlét-kezelést, TCP-t, UDP-t, Unix domain socket-eket, fájl-műveleteket, szignálfigyelést és `sendfile`-küldést.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) közvetlenül használható, automatikus módban pedig akkor esik erre vissza, ha a kernel nem támogatja az `io_uring`-et (pl. 5.1 alatti verzió esetén), vagy korlátozottak a konténer jogosultságai. Mindkettő ugyanazt a nyilvános típuskészletet és a [hio_trait](https://docs.rs/hio_trait) meghajtói szerződését osztja meg, így a felsőszintű protokolloknak nem kell tudniuk, melyik háttérrendszer működik valójában.

Az `epoll` nem hajtóképes szokványos fájlokat; a lemeget érintő hívásokat egy igény szerint indított közös lemezpool-szálra bízza, a befejező események ébresztéssel térnek vissza az eseménykörfutásba.

## Főbb jellemzők

- Egyesített leíró-alapú eseménykörfutás: az `epoll_create1` hozza létre a körfutást, az `epoll_pwait2` nanosekundumos időtúllépéssel szedi a készenléteket (régebbi magoknál felkerekített milliszekundumos `epoll_wait`-ra esik vissza), egy körfutáskörben legfeljebb 128 esemény, inaktív helyvonzás után 32 slotot tart.
- Élkihámlás: a szocset elfogásakor egyszer regisztrálják az `EPOLLIN | EPOLLET | EPOLLRDHUP` olvasási érdeklődést; az olvasási élkihámlás csak a tényleges állapotváltást jelzi. Az `EPOLLET` a regisztrált elemek szerint lép érvénybe, nem az eseménybit szerint, ezért az `EPOLLOUT` írási érdeklődés is élkihámlásos: amikor az író először leáll, ugyanabba a regisztrációba kerül és állandóan ott marad; ezután minden `EAGAIN`-t eredményező írásnál a kernel új írhatósági élkihámlást jelez, a stabil állapotban tartott írási leállás pedig már nem generál `EPOLL_CTL_MOD`-ot. Minden szocsetnél rögzítik a kernel által már bejegyzett érdeklődési módot, és csak az első beállítás módosítja a regisztrációt; a módosítás sikertelensége esetén a gyorsítótárazott készenléti bitet törlik és a hibát a következő várakozásnak adják át, soha nem kezelik készenlétként.
- Olvasási oldal készenlét-gyorsítótárazott kapuzás: ha egy olvasás a puffer kapacitásánál rövidebb, az bizonyítja, hogy a socket kiürült, azonnal törli a `RD_READY` / `RD_ASSUMED` jeleket, a következő befogadás megáll az `epoll_pwait2`-n; a teljes ablak kitöltése esetén megőrzi a gyorsítótárazott jeleket, az él-kioldású mag nem ismétli meg ugyanazt az olvasható állapotot, a gyorsítótárazott jelek a következő befogadást közvetlenül a magba engednek, nem állnak meg tartósan. Nulla byte eredmény (társ fél félzár) esetén is megőrzi a gyorsítótárazott jeleket, a következő olvasások továbbra is közvetlenül 0-t adnak vissza. A modul dokumentációja rögzíti ezt a „kiürítés `EAGAIN`-ig vagy teljes ablak megőrzése" invariánsát.
- Készenléti gyorsítótár és generációs ellenőrzés: a kezelőcsomag a motor [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock` típusát osztja meg, és közvetlenül tartja az `Rc<SockReady>` referenciát; a forró úton a gyorsítótárazott bitet olvassa, nem kölcsönöz meghajtót és nem néz utána a táblázatnak. A `SockReadyTable` minden résnél ellenőrzi a `ReadyKey` generációját, így a késett kernel események nem érnek el már felszabadított vagy újrahasznosított réseket.
- Félzár és lejárthiba szeparáció: az `EPOLLRDHUP`-t `RD_EOF`-ként rögzíti, ami csak azt jelzi, hogy a társ fél lezárta az írás oldalt, nem ébreszti az írásvárakozót; `WouldBlock` esetén törli a gyorsítótárazott jeleket és a lejárt `RD_ERR`-t, a még fennálló hibát a következő `EPOLLERR` jelenti.
- Szignálküldés nélküli: a `send` úton egységesen `MSG_NOSIGNAL`-t visel, a társ resetje hibaként jön vissza, nem `SIGPIPE`-t generál.
- Socket-busy polling: ha a `DriverCfg.net_busy_poll_us` nem nulla, a socket-átvétel (beleértve a `sock_from_std_tcp` / `sock_from_std_udp`-t) egyszerre beállítja a `SO_BUSY_POLL`-t, és a hívó szál aktuális magja szerint beállítja a `SO_INCOMING_CPU`-t, hogy a hálózati réteg a socket bejövő csomagjainak lágy megszakítását ugyanazon magon tartsa. Ha a mag bármelyik opciót nem támogat vagy elutasít, csak az alapértelmezett megszakítási úton marad, az átvétel továbbra is sikeres.
- Processzenkeresztüli ébresztés: az `EpollWake` egy `eventfd`-ből és egy megosztott `AwakeFlag`-ból áll. A céls kör futás közben csak a jelet állítja, csak akkor írja a számlálót, amikor a cél épp elalvás előtt van; a kör bezárása utáni ébresztés üres művelet.
- Tiszta kör nulla kölcsönzés: a szignál-felszerelési állapotot az `EpollDriver`-n gyorsítótárazzák, nincs figyelemnél az egész kör kihagyja a szignál-állapot kölcsönzését; a négy szál-helyi késleltetett felszabadítási sor előbb ürességet vizsgálat, üres kör nem végez gyenge utalás lefokozást és nem veszi a sor kolcsonzését.
- Generációs slot-tábla újrafelhasználása: a könyvtár / folyamat / nyers leíró figyelők és a mount figyelők slotjait a [hio_slab](https://docs.rs/hio_slab) `GenSlab`-ja karbantartja, index és generáció szerint O(1) helyben; a késlekedő mag-események nem találnak szabadított vagy újrahasznált slotot.
- Megosztott, állandó figyelőregisztráció: a meghajtó saját könyvtárfigyelése egy `inotify` leírást oszt meg; első használatkor egyetlen regisztrációt végez, utána csak az egyszeri érdeklődést erősíti meg újra, a várakozás befejezése után pedig nem ad hozzá és nem távolít el kernelregisztrációt. A külső `LinuxDirWatch` minden várakozáskor külön résen regisztrálja saját leírását; bezáráskor az a leírással együtt felszabadul, a párhazamos műveletek mindegyike saját wakerrel rendelkezik. A késleltetett felszabadítási sor a leírást tulajdonjoggal hordozza magában, így a késett törlés nem távolítja el tévedésből az azonos azonosítójú, újrahasznosított új regisztrációt.
- Közös alap újrafelhasználása: a [hio_posix](https://docs.rs/hio_posix) fájl-szálpoolt és socket-segédet biztosít, a [hio_linux_sys](https://docs.rs/hio_linux_sys) topológiát, óraműveket, szignál-motort, tömbkönyvtár-olvasást, folyamat szülemítést, megosztott memóriát, fájlfigyelést és nyers leíró poll-t; a két Linux backend ugyanannak a megvalósításnak a közös hasznosítása.
- Kernelbeli nullamásolás: ha egyszerre engedélyezik a `fs`-t és a `tcp`-t, akkor `SendFileHost` megvalósítás lép életbe; a `libc::sendfile` segítségével fájltartományt küld a stream-szocsetbe, az egy lépésben feldolgozható maximális mennyiséget pedig a horog `TRANSFER_MAX` értéke határozza meg (1 MiB). Minden blokknál először megnézik a gyorsítótárazott írhatósági bitet; csak ha nem áll készen, áll le. Ha a küldőpuffer megtelik, a következő íráskészenléti kör folytatja a továbbítást.
- Szinkron tisztítás: az `EpollSock` `Drop`-ja a hívó szálban megszakításbiztosan leirattatja az érdeklődést, visszaadja a slotot, bezárja a leírást és ébreszti az álló feladatot; az `EpollFile` `Rc<OwnedFd>`-vel osztja meg a leírást, a futó műveletek mindegyike egy klónt tart, az utolsó birtokos zárja be. A felső szint az alapértelmezett `sock_drop` / `file_drop`-pal közvetlenül eldobja a fogantyút, a felszabadítás nem generál feladatot.
- Ortogonális feature-szeletek: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – egyenként kapuzva, a megfelelő primitívak igény szerinti bevonásával; nem Linux célrendszeren is fordítható.

## Funkciókapuzás

- Alapértelmezett üres funkciók: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (együtt a `hio_posix/net`, a `hio_reactor/net` és a `hio_buf` engedélyezésével): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, a szocset készenléti állapota, valamint a `NetDriver` / `NetStdDriver`
- `tcp` (együtt a `net`, a `hio_posix/tcp` és a `hio_reactor/tcp` engedélyezésével): `TcpDriver` megvalósítás, vektoros küldés és fogadás, adaptív méretosztály szerint bérelt, kezelőcsomagolt csomagfogadás
- `udp` (együtt a `net`, a `hio_posix/udp` és a `hio_reactor/udp` engedélyezésével): `UdpDriver` megvalósítás, tömeges küldés és fogadás, ECN-küldés és -fogadás, valamint tagolt küldés
- `uds` (együtt a `net`, a `hio_posix/uds` és a `hio_reactor/uds` engedélyezésével): `UdsDriver` megvalósítás, útvonal- és absztrakt névtéri szocsetek
- `fs` (együtt a `hio_posix/fs`, a `hio_linux_sys/fs` és a `hio_fsblock` engedélyezésével): `EpollFile`, `FsDriver`, `FsExtDriver`, megosztva a [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) motorral
- `ktls` (együtt a `hio_linux_sys/ktls` engedélyezésével): ha a `tcp` is engedélyezve van, az `EpollSock` megvalósítja az `AsKtlsFd` interfészt; a `ktls_supported` jelzi az észlelés eredményét, az `install_ktls` pedig az `install_ktls_stream` segítségével telepíti a küldési és fogadási kulcsokat
- `signal` (együtt a `hio_posix/signal` és a `hio_linux_sys/signal` engedélyezésével): `SignalDriver`, ahol a jelkezelő a hio_linux_sys `LinuxSignal` típusa
- `shm` (együtt a `hio_linux_sys/shm` engedélyezésével): `ShmDriver` és `EpollShm`
- `proc` (együtt a `hio_linux_sys/proc` engedélyezésével): `ProcSpawnDriver`, `proc_spawn` és `proc_kill`
- `tty` (együtt a `hio_posix/tty` engedélyezésével): `TtyDriver` és `EpollRawGuard`
- `watch` (együtt a `hio_linux_sys/watch` engedélyezésével): `WatchDriver`, könyvtárfigyelés, folyamat-kilépés várakozása, nyers leírószámok várakozása és a csatolási táblázat figyelése: `EpollMountWatch`

Ha egyszerre engedélyezik a `fs`-t és a `tcp`-t, az `EpollDriver` emellett a `SendFileHost` és a `SendFileDriver` interfészt is megvalósítja.

## Forrásfájlok elrendezése

- `src/lib.rs`: modul-szerkezet, funkciókapuzás és crate gyökér nyilvános exportálás.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` eseménykör, közös készenléti állapot `ReactorInner`, segéd-drain és `hio_slab::DeferQueue` halogató sor (írásérdeklődés-változás, szoket/monitor felszabadítás).
- `src/wake.rs`: `eventfd` és `AwakeFlag`-ból álló `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` megvalósítás, `NetDriver` / `NetStdDriver` a közös motorba való továbbítás, valamint olvasási oldal készenlét-gyorsítótárazott kapuzás (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` továbbítás és `StreamVecHost` `MSG_NOSIGNAL`-los szétosztó küldése.
- `src/udp.rs`: `UdpDriver` továbbítás és `UdpBatchHost` csomagonkénti visszatérés.
- `src/uds.rs`: `UdsDriver` továbbítás; útvonal- és absztrakt névtér a közös motor kódolja.
- `src/fs.rs`: átláthatatlan `EpollFile` fogantyú, `FsBlockHost` kötés és `FsDriver` továbbítás; általános műveleteket a `hio_fsblock::op` biztosít.
- `src/fs_ext.rs`: `FsExtDriver`, szóródott-gyűjtő olvasás-írás, intervallum-zár, link és időbélyeg.
- `src/fs_bulk.rs`: a hio_linux_sys tömbkönyvtár-olvasását és kötetinformatot a lemezpoolra bízza.
- `src/signal.rs`: `SignalDriver`, hio_linux_sys processzus-szintű szignálregisztráció kapcsolata.
- `src/watch.rs`: `WatchDriver` és `GenSlab`-alapú token-slot-tábla; könyvtár, folyamat leállás és nyers leíró várakozás.
- `src/mount.rs`: a csatolási táblázat figyelése `EpollMountWatch` és `GenSlab` alapú csatolási réstáblázat; ugyanazon a figyelőn lévő több várakozás mindegyikéhez egy `hio_slab::wait::WaitSet` bejegyzés tartozik, a törléskor csak a saját kerül eltávolításra, az esemény érkezése pedig felébreszti az összes élő várakozást.
- `src/proc.rs`: `ProcSpawnDriver`, hio_linux_sys folyamat-szülemítési megvalósítás kötye.
- `src/shm.rs`: `ShmDriver` és `EpollShm`.
- `src/splice.rs`: a `SendFileHost` megvalósítása, egy lépésben legfeljebb 1 MiB-ben, egyetlen `libc::sendfile` hívással; a `SendFileDriver` a megosztott `send_file_range` vázra irányítja tovább a kérést, az újrapróbálkozást és a visszakozást pedig a hio_reactor kezeli.
- `src/net_ext.rs`: `NetExtDriver` socket-hangolása és natív fogantyú exportálás.
- `src/uds_pass.rs`: több leíró átvitel, `MAX_PASS_FD` és fogadás-küldés segéd a közös motortól.
- `src/tty.rs`: terminál nyers mód és méret olvasás-írás.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` és `epoll.rs` lefedik a készenléti kapuzást, a slot-táblát és a halogató sort; az integrációs tesztek a `tests/` gyökérkönyvtárban találhatók.
- Topológia és óramű a hio_linux_sys biztosítja, ez a crate nem ismétli meg az exportálást.

## Használat és interfész

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Egyéb szál a `EpollWake`-ot klónozva hívhatja a `wake`-et.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Alaphajtómű és processzenkeresztüli ébresztés

- Az `EpollPlatform` implementálja a `Platform`-t: `probe_topo` a hio_linux_sys `LinuxTopo`-ját adja vissza, `new_driver` az aktuális szálhoz kötött `Rc<EpollDriver>`-t és processzenkeresztüli klónozható `EpollWake`-et hoz létre. `EpollDriver::new` privát, a konstrukció mindig ezen a bejáraton keresztül történik.
- Az `EpollDriver` implementálja az `IoDriver`-t: `flush_submit` (készenlét-alapú modellnél nincs beküldési sor, a jelenlegi körben zárolt szignál-kiutalások számát adja vissza), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (`epoll` leírást ad vissza) és `local_wake`.
- `EpollDriver::cfg()` visszaadja az érvényes `DriverCfg`-et: a konstrukció előtt ellenőrzi a paramétereket, a `SqPoll`, `IoPoll` és `napi` megszakításos várakozássá normalizálódik, a socket elfoglaltság-vizsgálati keret és a `setup_tier` változatlanul megmarad; a `register_aux_drain` gyenge referenciás segéd ürítéshorogot regisztrál; az `fs` bekapcsolása után a `fs_pool_started` és az `fs_pool` rendre jelent és indít el az adott ciklus lemezcsomagját.
- Az `EpollWake` implementálja a `RemoteWake`-et, `wake` bármely szálból hívható. A fogantyút a `new_driver` generálja, a klónok ugyanazt az `eventfd`-ot osztják; a kör bezárása utáni hívás üres művelet.
- A `hio_posix::aux::AuxDrain::drain` a jelenlegi körben feldolgozott elemek számát adja vissza. A `submit_wait` elalvás előtt és visszatérés után is leüriti a regisztrált forrásokat, a mag-szálba tolva elemeknek nem kell időzítőre várni.

### Topológia és óramű

- A hio_linux_sys `LinuxTopo` implementálja a `Topology`-t, a használható logikai CPU-kat olvassa és `pin_current`, `pin_verify` magköthetést biztosít.
- A hio_linux_sys `LinuxClock` implementálja a `Clock`-ot, `now_ns` a monoton óraműt olvassa; `mono_now_ns` ugyanannak az óraműnek a nanosekunderbeli időbélyegét adja vissza.
- A `platform::IS_NATIVE` jelzi, hogy a jelenlegi build Linux platformra céloz-e.

### Socket-ek és pufferok

A `net` funkció bekapcsolása szükséges.

- Az `UnboundSock` egy olyan leírót csomagol, amely még nem tartozik semmilyen körfutáshoz, implementálja az `AsRawFd`-t és az `AsFd`-t, a `domain` és `sock_type`-tel a protokollcsalád és típus megtekinthető, és a cél magra értékszerint áthelyezhető.
- Az `EpollSock` egy a kör által átvett socket, biztosítja `raw_fd`, `domain`, `sock_type` és `AsRawFd`. A típus nem processzenkeresztüli; bezárás után `raw_fd` -1-et ad vissza.
- Az `EpollBufPool` és `EpollManagedBuf` a [hio_buf](https://docs.rs/hio_buf) `ManagedBufPool` és `ManagedBuf` típus-aliasai, más backendekkel is közös megvalósítás.
- Az `EpollDriver` implementálja a `NetDriver`-t: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` és alapértelmezett `sock_drop`; emellett implementálja a `NetStdDriver`-t is, `sock_from_std_tcp` és `sock_from_std_udp`-val.
- Az újonnan létrehozott leírók egységesen nem blokkolós és `FD_CLOEXEC` állapotba kerülnek, és a `SockCfg` szerint alkalmazza az cím újrafelhasználást, fogadó-küldő buffert és `IPV6_V6ONLY`-t.

### TCP és fájl küldése

A `tcp` funkció bekapcsolása szükséges.

- Az `EpollDriver` implementálja a `TcpDriver`-t: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` és `tcp_shutdown`.
- A `tcp_connect_with` először befejezi a szokványos kapcsolatot, majd elküldi az első csomagot; az aszinkron kapcsolatot az írható készenlét jelzi, és `SO_ERROR`-val különbözteti meg a sikert elutasítástól.
- `tcp_recv_managed` csak a mag által áthelyezett olvasási készenlétet fogad, socketonként 3 bites adaptív méretosztály (K1/K2/K4/K16/K64, kezdeti K4) szerint bérel pool-csomagokat: ha a csomag kapacitásának teljesét kiolvasa, egy osztállyal felfelé lépcsőz, folyamatos rövid olvasások után egy osztállyal lefelé, `EAGAIN`-nél az osztályt megtartja. A forró úton már nem hívja `FIONREAD`-t, és nem szükséges `MSG_PEEK`-lel átvizsgálni elavult él-kioldásokat; a `FIONREAD` csak a `NetExtDriver::sock_fionread` nyilvános képességi lekérdező interfészként maradt meg.
- Vektoros fogadás `readv`, vektoros küldés `MSG_NOSIGNAL`-los `sendmsg`, 16 darabnál kevesebb `iovec`-t a stacken tart, többet a heapre helyez és `UIO_MAXIOV` korlátra támaszkodik. `tcp_send_zc` az `epoll`-on nincs nulla-átmásolási úton, megegyezik a `tcp_send`-dal.
- Amikor az `fs` és a `tcp` egyszerre van engedélyezve, a `SendFileDriver::send_file_raw` a fájltartományt átadja a megosztott `send_file_range` váznak; az érvényesítés, az írható bit visszahúzódása és a hibakategóriák mind az hio_reactorban történnek, ez a crate csupán egyetlen `sendfile` hívást hajt végre. A nulla hossz a vágás előtt `Ok(0)`-t ad vissza; a `sendfile` ezt úgy értelmezi, hogy a fájl végéig kell küldeni. A hosszt az `i64` által reprezentálható tartományra csonkítják; az eltolás túllépése csak akkor eredményez hibát, ha a hossz nagyobb, mint nulla.
- A `ktls` bekapcsolása után az `EpollSock` `AsKtlsFd` megvalósítása a `ktls_supported` segítségével jelenti a `probe_kernel_tls` gyorsítótárazott eredményét, az `install_ktls` pedig az `install_ktls_stream` révén, miután elutasítja a nem stream-alapú fogantyúkat, telepíti a fogadási és küldési kulcsokat; az `EpollDriver` `ktls` képességbitje megegyezik az `all(tcp, ktls)` értékével, bekapcsolás nélkül hamis.

### UDP átvitel

A `udp` funkció bekapcsolása szükséges.

- `EpollDriver` implementálja a `UdpDriver`-t: szinkron konfiguráció `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; aszinkron adás-vétel `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; nem blokkoló gyorsút `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Egyetlen batch felső határát a batch kapacitás határozza meg. A batches be- és küldése elsődlegesen egyetlen `recvmmsg` illetve `sendmmsg` hívással teljesíti az egész batch-t; ha a kernel nem támogatja, egyenkénti `recvmsg` illetve `sendmsg` hívásokra áll át.
- A `set_gro` beállítja az `UDP_GRO` opciókat; a `gso_max_seg` egyetlen próbálkozó beállítással felméri az `UDP_SEGMENT` támogatását, és a címcsaládtól függően visszaadja a terhelési felső határt (IPv4: 65507, IPv6: 65487); ha a felderítés vagy a visszaállítás sikertelen, 1-et ad vissza. Az `udp_send_gso` a szegmenseket egyetlen, `UDP_SEGMENT` opcióval ellátott `sendmsg` hívásba egyesíti; a szegmensek száma a szegmentációs kapacitás korlátaihoz igazodik.
- Kapcsolt socketnél a célcímet az átvétel és `udp_connect` gyorsítótárazott társa ellenőrzi, tömbös küldésnél nem minden tömbönként hív `getpeername`-t; ha a célcím nem egyezik meg, továbbra is `EISCONN`-nal utasítja el.

### Unix domain socket

A `uds` funkció bekapcsolása szükséges.

- Az `EpollDriver` implementálja az `UdsDriver`-t: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` és `uds_shutdown`, fájlrendszer-útvonalakat és NUL-kezdő absztrakt nevek támogat.
- `uds_bind` `EADDRINUSE` esetén először az útvonalat felderíti; csak akkor törli az elavult bejegyzést ha továbbra is socket-fájl és elutasítja a kapcsolatot, aktív figyelők és szokványos fájlok érintetlenek maradnak.

### Fájl-műveletek

A `fs` funkció bekapcsolása szükséges.

- Az `EpollFile` biztosítja `raw_fd`, `AsRawFd` és `Debug`. Bezárás után `raw_fd` -1-et ad vissza.
- Az `EpollDriver` implementálja a `FsDriver`-t: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, alapértelmezett `file_drop`, valamint `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` támogatja a `O_DIRECT`-et és a gyorsítótár-letilasztó hint-je; eltolásos olvasás-írás `pread` és `pwrite`, nem mozgatja a megosztott fájlkurzort; `file_sync` `SyncMode::Data` és `Barrier` `fdatasync`-on, `Full` `fsync`-on működik.
- Az `EpollDriver` implementálja a `FsExtDriver`-t: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` és `fs_set_time`.

### Szignálok

A `signal` funkció bekapcsolása szükséges.

- Az `EpollDriver` implementálja a `SignalDriver`-t, `Cap::signal` `POSIX_SUPPORTED`, biztosítja `signal_open`, `signal_next` és `signal_close`; a szignál-fogantyú maga a `hio_linux_sys::signal::LinuxSignal`, az `io_uring` backenddel is közös processzus-szintű szignál-regisztráció és kezelő.
- A felszerelési állapotot a hajtóműven gyorsítótárazzák, `signal_open` igazra állítja, `signal_close` és a kör bezárásakor a valós állapot szerint frissíti; figyelő nélküli kör nem kölcsönzi a szignál-állapotot.

### Platformok közti fordítás

Nem-Linux cél esetén a crate törzse üres, hajtómű, hálózat, fájl és szignál típusok nem léteznek. A felső szintű munkaterület emiatt macOS, Windows és más környezetben is platformok közti fordítást és ellenőrzést végezhet.

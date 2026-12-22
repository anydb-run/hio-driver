# hio_posix

A hio futtatókörnyezetének közös POSIX alapja, amely a Linux és a macOS backendek által megosztott szerves Unix-képességeket fogja össze: rendszerhívás-újrapróbálás, socket-címek és -opciók, Unix-domén socketek, fájlrendszer-hívások és jel-térképezés. A Linuxra sajátos topológia-észlelés, jel-motor, tömbös könyvtár-keresés, folyamat-szűlés és fájlmegfigyelés a [hio_linux_sys](https://docs.rs/hio_linux_sys) biztosítja; a megosztott memória-mappázás és a gyermekfolyamat-környezet-kódolás hordozható részei itt maradnak; a blokkoló fájl-poolt és az általános fájl-szerződést a [hio_fsblock](https://docs.rs/hio_fsblock) biztosítja.

A két rendszerbackend készenléti hurka különbözik, de az alaphelyzetű rendszerhívások szinte azonosak. Ezen kódok egyetlen helyre koncentrálásával a backendek csupán a saját teljesítési mechanizmusukat őrzik meg; a mag-illesztés eltéréseit a `cfg` ágak központilag fejezik ki.

## Főbb jellemzők

- Socket-cím egyetlen kódolása: a `SockAddrBuf` egyszerre támogatja a Linux rögzített hosszúságú címeit és a Darwin `sin_len` előtagját; a bind, connect, accept és a névkérdezés közös használatra.
- A Unix-domén-socketek ismétlődő példányainak megszüntetése: a `SockAddrUn`, a `bind_fd` és a `reclaim_stale` egységesen kezeli a fájlútvonalakat, a Linux absztrakt névterét és a maradvány-socketek észlelését.
- Egyesített jel-térképezés: a POSIX jel-sorszámok és a `SignalKind` közötti átalakítás egyetlen példányban tartandó. A Linux `sigaction` kezelője, a felébresztő leíró helyei és a folyamat-szintű nyilvántartás a hio_linux_sys viseli; a macOS `kqueue` megtartja saját telepítési és továbbítási mechanizmusát.
- Hordozható megosztott memória: a `PosixShm` egységesíti a `MAP_SHARED` mappázást, a háttér-objektum hossz-ellenőrzését, a leíró befogadását és felszabadítását; a létrehozási módot továbbra is a backendek szolgáltatják.
- Gyermekfolyamat-alap: az `encode_env_pair` / `build_envp` a fork vagy `posix_spawn` előtt befejezi a környezet kódolását, a `proc_kill` egységesen kézbesíti a szabványos jeleket.
- Gyenge horogregiszter: az `AuxList` a [hio_slab](https://docs.rs/hio_slab) `WeakHookList` típusát használja a gyenge horgok tárolására; minden körben az életben lévő horgokat `Rc`-vé frissíti és átadja a hívó félnek; a visszahívás a kölcsönzés befejezése után fut, rekurzív ciklussal; az elhalt horgakat az adott kiürítés során eltávolítja.

## Feature-átjárás

- Alapértelmezett üres funkciók: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, egész számú socketopciók, `configure_fd`, `apply_sock_cfg`, `iov_dst`; a `net_ext` életben tartás, linger, broadcast, TTL, multicast, `sock_fionread`, kötegelt küldés felső határa és segédadat-segédjei
- `tcp` (a `net` bekapcsolásával együtt): `connect_in_progress` / `take_sock_error` (megosztva az `uds` modullal)
- `udp` (a `net` bekapcsolásával együtt): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linuxon emellett az `UdpAux`, a `set_gro`, valamint a `GSO_OFF` / `GSO_STUCK` állapotok
- `uds` (a `net` bekapcsolásával együtt): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, az `uds_pass` `CmsgPassBuf` típusa (a `MAX_PASS_FD` felső határ a `hio_trait` szerződésben van definiálva), valamint a `SCM_RIGHTS` vezérlőüzenetek kódolási, dekódolási és ellenőrzési segédjei; az `extract_pass_fd_into` közvetlenül hozzáadja a hívó fél leírólistájához, ideiglenes `Vec` nélkül
- `fs`: POSIX-es megnyitás, szinkronizálás, előallokáció, ajánlás, tartományzár és linkelés segédjei
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Nem Unix célplatformokon egyetlen modul sem kerül fordításra; a crate normálisan felépíthető, ami a teljes workspace szelet-ellenőrzését könnyíti.

## Fájl-elrendezés

- `src/lib.rs`: modul-szervezés és feature-átjárás.
- `src/err.rs`: hiba-fogadás, jel-megszakítás újrapróbálása és érvénytelen paraméter-konstrukció.
- `src/aux.rs`: segítő teljesítési hook-nyilvántartás `AuxList` (alrétegen a `hio_slab::WeakHookList`) és a felébresztő lista felszabadítása.
- `src/guard.rs`: nyers leíró segédei: `check_raw_fd` és `set_cloexec`.
- `src/net.rs`: socketcímek, névlekérdezés, egész számú opciók, konfigurációalkalmazás, valamint a küldési és fogadási méretek szintenkénti kezelése.
- `src/net_ext.rs`: életben tartás, linger, broadcast, TTL, multicast, `sock_fionread`, kötegelt küldés felső határa, valamint segédadatok dekódolása.
- `src/udp.rs`: Linux-adatgramok GSO/GRO-észlelési állapotát kezelő `UdpAux` és a `set_gro`.
- `src/uds.rs`: Unix-domén socket-címek, megnyitás, kötése és maradék fájl felszabadítása.
- `src/uds_pass.rs`: `SCM_RIGHTS` leíróátadás, `CmsgPassBuf` vezérlőpuffer, valamint ellenőrzési és vezérlőüzenet-kódolási segédjei.
- `src/fs.rs`: POSIX fájl- és könyvtár-rendszerhívás segédei.
- `src/signal.rs`: POSIX jel-sorszámok és jel-típusok térképezése, a backendek és a hio_linux_sys közös használatára.
- `src/shm.rs`: `MAP_SHARED` mappázás és megosztott memória leíró befogadása.
- `src/proc.rs`: gyermekfolyamat-környezet kódolása és jel kézbesítése.
- `src/tty.rs`: terminálinformációk lekérdezése és nyers mód őrje.

## Használat és interfész

Az alábbi példákhoz a `net` feature engedélyezése szükséges:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4 és IPv6 címek egyetlen kódolása; a bind, connect, accept ugyanazon a pufon osztozik.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Rendszerhívás jel által megszakítva újrapróbálva, egyéb hiba eredeti formában visszaküldve.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Zárt leíró elutasítása, hogy a -1 ne kerüljön át a magba.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socket-címek

A `SockAddrBuf` egyszerre képes tárolni a Linux rögzített hosszúságú címeit és a Darwin `sin_len` prefixét; a `from_addr`, `as_ptr`, `addr_len` és `to_addr` lefedik a bind, connect, accept és névlekérdezés műveleteket. A címtárolás igény szerint inicializálódik: a `from_addr` csak az aktív változatot írja, a `to_addr` hossz alapján csak a már írt prefixet olvassa; a küldési útvonal már nem tisztítja ki a tárolás hátsó részét.

### Socketoptimalizálás

A `net` modul biztosítja a címek kódolásához és az egész számú opciók kezeléséhez szükséges alapfüggvényeket; a `net_ext` ezekre építve megvalósítja az életben tartást, a linger beállítását, a broadcastet, a TTL-t, az IPv4-multicastot, a `sock_fionread`-et és a `sock_peer`-t. Az `apply_sock_cfg` a `SockCfg` beállításait alkalmazza a leíróra, a `connect_in_progress` és a `take_sock_error` az aszinkron kapcsolatlétesítést kezeli; az `udp` bekapcsolása után elérhetővé válik a `set_sock_tos` / `set_sock_ttl` is, amelyek a címcsalád alapján az IPv4 vagy IPv6 mezőket írják meg.

### Adatgram-offload

Az `UdpAux` minden Linux-adatgram-socket `UDP_SEGMENT`-észlelési állapotát gyorsítótárban tárolja: a `GSO_OFF` azt jelzi, hogy a kernel elutasította vagy kikapcsolta a funkciót, a `GSO_STUCK` pedig azt, hogy a semleges visszaállítás sikertelen volt, és a kernel ettől kezdve az észlelt szegmenshossz alapján osztja szét a csomagokat. Mindkét állapot letiltottnak számít; a `gso_max_seg` ezekre rendre 1-et, illetve a `GSO_PROBE_SEG` értékét adja vissza. A `set_gro` kapcsolja be vagy ki a fogási oldali összevonást; ha a kernel nem támogatja ezt az opciót, a korábbi viselkedés megmarad.

### Rendszerhívás-újrapróbálás

A `retry_eintr` `EINTR` visszatérés esetén újrafuttatja a bezárkózást, a `retry_eintr_size` az `isize`-t visszaadó rendszerhívásokat kezeli; egyéb hiba azonnal `IoError` formában tért vissza, az `interrupted` és a `would_block` az újrapróbálás és a készenlét megkülönböztetésére szolgál.

### Leíró segédek

A `check_raw_fd` a mag átadása előtt elutasítja a zárt leírókat, a `set_cloexec` a leírókat bezárás-azonnal-felszabadítás jelöléssel látja el.

### Leíróátadás

Az `uds_pass` modul a `SCM_RIGHTS` leíróátadást csomagolja: a `CmsgPassBuf` szóigazítású vezérlőpuffert biztosít, egyetlen üzenet legfeljebb a szerződésben meghatározott `MAX_PASS_FD` leírót tartalmazhat. A `validate_send_pass` és a `validate_recv_pass` a rendszerhívás előtt ellenőrzi a terhelés hosszát, a leírólistát és a fogadási kapacitást; a `fill_pass_cmsg` a `SCM_RIGHTS` üzenetet írja a `CmsgPassBuf`-ba anélkül, hogy második határellenőrzést végezne. Az `extract_pass_fd_li` kinyeri a leírókat, nem-Linux platformokon beállítja rajtuk az `FD_CLOEXEC`-et; `MSG_CTRUNC` miatt bekövetkező csonkolás vagy aszinkron törlés (a `close_pass_fd_li` révén) esetén a már telepített leírókat O(1) tárigénnyel, null heap-allokációval zárja be.

### Gyenge hook-nyilvántartás

Az `AuxList` `Weak<dyn AuxDrain>` típussal regisztrál ürítési hook-ot: a `register` hozzáad, a `take_live` élthető hookká emeli, a `give_back` visszajuttat, a `reclaim_idle` kapacitás szerint kivágja a meghalt elemeket, a `has_idle_capacity` az eseményköri döntéshez szolgál, hogy szükséges-e az ürítés, a `wake_li` a kölcsönzés befejezése után lefuttatja a visszajelzés-függvényt.

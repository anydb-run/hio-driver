# hio_reactor

Az hio készenlét-alapú back-endjei által megosztott szocket-motor, amelyet a Linux `epoll` és a macOS `kqueue` is megoszt: egyszálú készenlét-cache, generációs készenlét-tábla, a stream / datagram / Unix domain összes művelete, valamint a kezelt pufferpool visszaadási hook-ja.

Mindkét back-end készenlét-várakozási, `EAGAIN`-újraprüfési, tömbös metaadat-dekódolási és pufferbérleti logikája teljesen azonos; a különbség csak a regisztrációs hívásokban és néhány stratégiai konstansban mutatkozik. A motor központosítása után a back-endek csak az eseményloopot, a nyilvános handle-típusokat és a platform rendszerszintű hívásokat tartják meg.

## Fő jellemzők

- Egyszálú készenlét-cache: minden szocket saját cache-ben tárolt készenlét-biteket és ébresztőt tartalmaz; a forró útvonal közvetlenül a handle-ból olvas, nem kölcsönöz drivert és nem táblázatos keresést végez; a loop csak weak slot-ot tart meg, hogy a kernel-eseményeket handle-okká alakítsa vissza.
- Szegmentált generációs készenlét-tábla: a slot-okat `READY_PER_SEG` méretű szegmensekben osztják ki; a generáció nő és körbe megy, hogy az elavult események ne értsék el az újrahasznált slot-ot; a végüres szegmenseket a takarítási körön levágják, a közepi üres szegmenseket helyben újrahasznosítják, az aktív loopot nem ébreszti a takarítási időzítő.
- Sztatikus monomorfizációs bekötés: a `ReactorHost` csak a regisztrációt, az írás-készenlét-felkészítést, a takarítási hook-ot és a platform-stratégiát írja le; a `Sock<H>`, `SockReadyTable` és egyéb megosztott típusokat fordítási időben monomorfizálják back-endenként, dinamikus dispatch nélkül.
- Egységes protokoll-megvalósítás: a stream, datagram, Unix domain, kiterjesztett opciók és `SCM_RIGHTS` leíró-átadás mind egyszer van megírva; a back-endeknek csak hivatkozniuk kell az `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` makrókra, a szerződés-átirányítást fordítási időben generálják.
- Platform-eltérések koherenciája: a Linux igény szerinti írás-készenléte, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC`, valamint a Darwin állandó kettős szűrője, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` mind a `ReactorHost` konstansokba és `UdpBatchHost` / `StreamVecHost` / `SendFileHost` hook-okba konvergálnak; a `SendFileHost` csak a hívásonkénti felső korlátot és egyetlen kernel-hívást nyilatkozik.
- A kezelt pufferok a tulajdonos szálnál maradnak: a pufferpool csak weak takarítási hook-ot regisztrál (`hio_slab::WeakHookList`), a valós blokkokat a pool birtokolja, és az a szál takarítja, ahol létrehozták; a tétlen kapcsolatok nem foglalnak olvasási puffert.
- Kapcsolt datagramok: az `udp_send_connected` / `try_send_connected` elhagyja a célcímeket, közvetlenül a `send`-en keresztül megy, elkerülve a `EISCONN`-t a kapcsolt szocketen.
- Tárcím-cache: az öröklés és a `udp_connect` rögzíti a kapcsolt datagram-szocket tárcímét; küldéskor ezzel ellenőrzi a célcímeket, nem kell minden híváskor `getpeername`-t futtatni; sikertelen kapcsolás esetén újra a kernelből olvassa, a cache csak a tényleges állapotot tükrözi.
- Datagram-hangolás központosítása: a `SockReady` tárolja a Linux `UdpAux` GSO felderítési állapotát; a `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` és `dont_frag_ok` a `hio_posix::udp` és `hio_posix::net` alá terelődik, mindkét back-end azonos következtetésre jut ugyanazon szocketen.
- Spekulatív olvasási forró útvonal: a kezelt csomagfogadás, ha a cache-ben lévő kernel-olvasási készenlét még érvényes, először olvasási próbát végez, majd parkol; a teljes ablak kitöltése után hátralevő adatokra nem kell várni a következő kernel-eseményre; az elutasított érdeklődés-változtatást először hibaként jelenti.

## Feature-kapuzás

- Alapértelmezetten üres: `ReactorInner`（hálózati rész nélkül üres állapot）
- `net`（egyben engedélyezi a `hio_posix/net`-et, `hio_buf`-ot, `hio_slab`-ot, `libc`-t）: `ReactorHost`, `Sock`, `UnboundSock`, készenlét-tábla, stream I/O és kiterjesztett opciók
- `tcp`（egyben engedélyezi a `net`-et, `hio_posix/tcp`-t, `hio_posix/fs`-t）: TCP bind/listen/connect, kezelt fogadás, szórt-összegyűjtő I/O, `StreamVecHost` és fájlküldő váz `send_file_range`
- `udp`（egyben engedélyezi a `net`-et, `hio_posix/udp`-t）: datagram I/O, tömbablakok, ECN, GSO (Linux; macOS-en ekvivalens üres művelet), `UdpBatchHost`
- `uds`（egyben engedélyezi a `net`-et, `hio_posix/uds`-t）: Unix domain bind/connect/listen és `SCM_RIGHTS` leíró-átadás

Nem-Unix célpontoknál semmilyen modul nem fordul, a crate normálisan buildelhető, így a teljes workspace szeleteléses ellenőrzése is könnyen lehetséges.

## Fájl-elrendezés

- `src/lib.rs`: modul-szervezés és platform-kapuzás.
- `src/host.rs`: `ReactorHost` szerződés és `ReactorInner` megosztott állapot.
- `src/ready.rs`: `SockReady` cache (Linux GSO felderítési állapot és datagram tárcím-cache-t tartalmazva), `ReadyEvent` dekódolása és `SockReadyTable` generációs tábla.
- `src/net.rs`: `Sock`, `UnboundSock`, szocket nyitás/átvétel/zárás, készenlét-várakozás és kezelt pufferpool, tárcím-cache hozzáférés.
- `src/op.rs`: minden szocket-művelet által megosztott készenlét-újrapróbálási loop (készenlét-bit → rendszerszintű hívás → `EINTR` újraprüfés / `EAGAIN` parkolás).
- `src/send_file.rs`: `SendFileHost` hook és `send_file_range`; a fájl-szakasz validálás, írható bit backoff, rövid átvitel halmozása, fájlvégi detektálás és hibabeosztás mind egy helyre van vonva.
- `src/tcp.rs`: stream műveletek és `StreamVecHost` szórt-küldési hook.
- `src/udp.rs`: datagram tömbtábla, ECN dekódolás, GSO ablak, kapcsolt küldés és `UdpBatchHost` hook.
- `src/uds.rs`: Unix domain stream műveletek.
- `src/net_ext.rs`: kiterjesztett szocket-opciók, nem-fogyasztó leselkedés és szórt datagramok.
- `src/uds_pass.rs`: `SCM_RIGHTS` leíró-átadás.
- `tests/unit/ready.rs`: készenlét-cache és generációs slot-tábla egységtesztek; `tests/ready.rs`, `tests/udp.rs` és `tests/tcp_vec.rs` lefedik a nyilvános útvonalakat.

## Használat és interfész

Az alábbi példákhoz a `net` feature engedélyezése szükséges:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Egy még nem egy ciklushoz rendelt szocket megnyitása; szálon át migrálható a célmaghoz, majd odahelyezésre kerül.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Szocket-kezelők

`UnboundSock` a még nem regisztrált deskriptort jelöli, szálon át költözhető; a `sock_adopt` a célmagon veszi át, a `sock_from_std_tcp` és a `sock_from_std_udp` pedig az alapkönyvtár-kezelőt kapja át. A `Sock<H>` egyetlen maghoz tartozik, a `ready` a saját készenléti gyorsítótárat adja vissza, a `belongs_to` pedig a tartozást ellenőrzi.

### Készenléti táblázat

`SockReadyTable` segmentált slotokkal és kódmegjelölésekkel tárolja a kezelőket; a `ReadyKey` a kernel-esemény-kulcsot kódolja; a `SockReady` olvasási- és íráskészenlétet, EOF-ot és hiba-biteket gyorsítótáraz, a forró útvonal közvetlenül a kezelőt olvassa, nem kölcsönöz a drivertől.

### Fájlok küldése

A `tcp` funkció engedélyezése szükséges. A `send_file_range` egy fájli tartományt pumpál folyékony szocketbe, blokkonként egy kernel-hívás, az adat nem megy át a felhasználói terülaton:

- A kezelő tartozásának és bezárásának ellenőrzése minden várakozás előtt: ha a kezelő nem ehhez a ciklushoz tartozik, vagy a deskriptor már bezárva van, azonnal hibával tér vissza.
- Csak folyékony szoketeket fogad el; datagram-kezelő esetén `InvalidInput`-t ad vissza.
- A nulla hossz a metszés (clamp) előtt `Ok(0)`-t ad vissza: a `sendfile` a nulla hosszt a fájl végéig történő küldésként értelmezi, ezt nem lehet átadni a kernelnek, így ha az offset túllép, de a hossz nulla, akkor sem ad hibát.
- A hosszt a kernel előjel nélküli offset hátralévő megfogalmazható tartományára metszük; ha az offset ezt a határt haladja meg, hiba következik, ha a metszés eredménye nulla, szintén `Ok(0)`-t adunk vissza.
- Minden körben először a gyorsítótárazott írható bitet ellenőrizzük, csak ha nem készen, várjuk az íráskészenlétet; egy hamis felébresztés nem vezet elkerülhetetlenül sikertelen kernel-híváshoz.
- Minden blokk az `off + küldött` pozíciótól indul, a hossza nem haladja meg a `SendFileHost::TRANSFER_MAX` értékét; minden kör várakozása után újból elemezzük a cél deskriptort, a bezárt kezelő nem ad át régi deskriptort a kernelnek.
- Először a lépés haladását adjuk hozzá, majd a fájl végét ellenőrizzük: ha a hívás sikeres, de nem haladt előre, a küldött mennyiség szerint fejezzük be.
- `EINTR` esetén azonnal újrapróbáljuk; `WouldBlock` esetén töröljük az írható bitet és a következő körig várakozunk; a többi hibát továbbítjuk.
- A háttérrendszer csak a `SendFileHost::TRANSFER_MAX` és a `send_file_step` elemet biztosítja: előbbi a blokkmax, utóbbi a kernel-hívás eredményét és a haladás mértékét (bájtszámban) adja vissza, a szignál-megszakítást is érintetlenül jelenti, a kategorizálást egységesen a váz (skeleton) végzi.

### Háttérrendszer bekötése

A `ReactorHost` csak a regisztrációt, az íráskész-észlelést, az eldobási horogokat és a platform-stratégiát írja le; a `ReactorInner` a megosztott állapotot és a gyenge eldobási horogokat tárolja. Amennyiben minden háttérrendszer megvalósítja a `ReactorHost`-t, a folyamatos, datagram- és Unix-tartományi műveleteket ez a crate monomorfizáltan generálja.

A `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` a `*Driver` továbbítási implementációit generálja; a háttérrendszer csak a nyilvános kezelőt, a platform rendszermeghívásokat és kevés horogot tart meg; az átveszés (adoptálás) során a deskriptor hangolását a `ReactorHost::tune_adopted` látja el, alapértelmezetten semmit nem módosít. A Unix-tartományi és fájlrendszeri szerződéseket az `uds_driver_impl!` és a `hio_fsblock::fs_driver_impl!` generálja.

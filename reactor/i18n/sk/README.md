# hio_reactor

Zdieľaný socketový engine pre readiness backendy hio, založený na Linux `epoll` a macOS `kqueue`: jednovýberové readiness kešovanie, generická readiness tabuľka, všetky operácie prúdov / datagramov / Unix domén, vrátane hookov na vrátenie pre manažovaný buffеровý pool.

Logika readiness čakania, opakovania pri `EAGAIN`, dávkového dekodovania metadát a požičiavania buffrov je v oboch backendoch úplne rovnaká; rozdiely sú len v registračných volaniach a niekoľkých konštantách stratégie. Po centralizácii engine sa v backendoch zachovávajú iba event loop, verejné typy handles a platformové systémové volania.

## Kľúčové vlastnosti

- Jednovýberové readiness kešovanie: každý socket má kešovaný readiness bit a wake-uper, horúca cesta číta handle priamo – bez požičiavania drivera ani dohľadu v tabuľke; slučka drží iba slabé sloty, ktoré rekonštruujú kernel eventy do handles.
- Segmentovaná generická readiness tabuľka: sloty sa alokujú v segmentoch podľa `READY_PER_SEG`, generácia sa inkrementuje a cykluje, čím sa predchádza nájdeniu starých eventov na prepožičaných slotoch; voľné segmenty na konci sa odseknú v recycle kole, voľné stredné segmenty sa opäť použijú na mieste, aktívne slučky nespúšťa recycle timer.
- Statická monomorfizácia: `ReactorHost` opisuje iba registráciu, readiness pre zápis, recycle hooky a platformovú stratégiu; zdieľané typy ako `Sock<H>`, `SockReadyTable` sa v čase kompilácie monomorfizujú pre každý backend – bez dynamickej distribúcie.
- Unifikovaná implementácia protokolu: prúdy, datagramy, Unix doména, rozšírené optie a prenos deskriptorov `SCM_RIGHTS` sú implementované len raz; backendy používajú len makrá `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`, zmluvné forwardovanie sa generuje v čase kompilácie.
- Platformové rozdiely sú konzolidované: Linux on-demand readiness pre zápis, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC` a Darwin permanentný dvojitý filter, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` sa zoskupujú do konštánt `ReactorHost` a hookov `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` deklaruje len limit na jednu operáciu a jedno kernel volanie.
- Manažované buffere zostávajú na vlastnom jadre: buffеровý pool registruje iba weak recycle hooky (`hio_slab::WeakHookList`), skutočné bloky vlastní pool a recykluje sa na jadre, kde boli vytvorené; neaktívne spojenia neobsadzujú read buffere.
- Pripojené datagramy: `udp_send_connected` / `try_send_connected` vynecháva cieľovú adresu a ide priamo cez `send`, čím sa vyhnú `EISCONN` na pripojených socketoch.
- Peers keš: adopcia a `udp_connect` zaznamenávajú peer pripojeného datagram socketu, pri odosielaní sa používa na overenie cieľovej adresy – bez opakovaného volania `getpeername`; pri neúspechu spojenia sa znova číta z kernelu, keš odráža iba skutočný stav.
- Centralizácia datagram tuningu: `SockReady` uchováva GSO probe stav Linux `UdpAux`; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` a `dont_frag_ok` sa forwardujú do `hio_posix::udp` a `hio_posix::net`, obe backendy dostanú konzistentný záver pre ten istý socket.
- Spekulatívna read fast-path: manažované prijímanie pri platnom kešovanom kernel read readiness najprv skúsi read a potom sa parkuje – data zo splneného okna sa nemusí čakať na ďalší kernel event; odmietnutá zmena záujmu stále najprv hlási chybu.

## Feature gating

- Výchozí prázdny: `ReactorInner` (pri absencii network časti je v prázdnom stave)
- `net` (zapne aj `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, readiness tabuľka, stream read/write a rozšírené optie
- `tcp` (zapne aj `net`, `hio_posix/tcp`, `hio_posix/fs`): TCP bind/listen/connect, manažované prijímanie, scatter read/write, `StreamVecHost` a send file skeleton `send_file_range`
- `udp` (zapne aj `net`, `hio_posix/udp`): datagram read/write, dávkové okno, ECN, GSO (Linux; macOS je ekvivalentná no-op), `UdpBatchHost`
- `uds` (zapne aj `net`, `hio_posix/uds`): Unix doména bind/connect/listen a prenos deskriptorov `SCM_RIGHTS`

Ne-Unix ciele nekompilujú žiadne moduly, crate sa stále buduje normálne, čo uľahčuje workspace-wide slice kontrolu.

## Štruktúra súborov

- `src/lib.rs`: organizácia modulov a platformové gating.
- `src/host.rs`: zmluva `ReactorHost` a zdieľaný stav `ReactorInner`.
- `src/ready.rs`: `SockReady` keš (vrátane Linux GSO probe stavu a datagram peers kešu), dekodovanie `ReadyEvent` a generická tabuľka `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, otvorenie/prijatie/uzavretie socketov, readiness čakanie a manažovaný buffеровý pool, prístup k peers kešu.
- `src/op.rs`: zdieľaný readiness retry slučka pre všetky socket operácie (readiness bit → systémové volanie → `EINTR` retry / `EAGAIN` park).
- `src/send_file.rs`: `SendFileHost` hooky a `send_file_range`, overenie súborového rozsahu, backoff zapisovateľného bitu, akumulácia krátkych transferov, determinácia konca súboru a klasifikácia chýb sú tu centralizované.
- `src/tcp.rs`: stream operácie a `StreamVecHost` scatter send hooky.
- `src/udp.rs`: datagram batched tabuľka, ECN dekodovanie, GSO okno, connected send a `UdpBatchHost` hooky.
- `src/uds.rs`: Unix doména stream operácie.
- `src/net_ext.rs`: rozšírené socket optie, nekonsumujúci peek a scatter datagramy.
- `src/uds_pass.rs`: prenos deskriptorov `SCM_RIGHTS`.
- `tests/unit/ready.rs`: unit testy readiness kešu a generických slot tabuliek; `tests/ready.rs`, `tests/udp.rs` a `tests/tcp_vec.rs` pokrývajú verejné cesty.

## Použitie a rozhranie

Nasledujúce príklady vyžadujú aktiváciu feature `net`:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Otvorenie soketu, ktorý ešte neprislúcha žiadnej slučke; možno ho presunúť cez vlákna na cieľové jadro a následne osvojiť.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Úchyt soketu

`UnboundSock` vyjadruje deskriptor, ktorý ešte nie je registrovaný; možno ho presúvať medzi vláknami. `sock_adopt` ho osvojí na cieľovom jadre, `sock_from_std_tcp` a `sock_from_std_udp` prevzímajú úchyty štandardnej knižnice. `Sock<H>` patrí len na jedno jadro; `ready` vráta zabudovanú hotovostnú medzicu, `belongs_to` overuje prislúchosť.

### Tabuľka hotovosti

`SockReadyTable` ukladá úchyty do segmentovaných slotov pomocou kóden; `ReadyKey` koduje kľúč jadrovej udalosti. `SockReady` udržiava medzicu hotovostných stavov pre čítanie a zápis, EOF a chybových bitov; kritická cesta číta úchyt priamo, bez požičania si ovládača.

### Odoslanie súboru

Vyžaduje zapnutý trait `tcp`. `send_file_range` posiela rozsuh súboru cez streamovací soket; každý blok vyžaduje jedno jadrované volanie, payload neprechádza používateľským priestorom:

- Kontrola prislúchosťi a uzavretia úchytu predchádza akémukoľvek čakaniu: ak úchyt nepatrí tomuto slučke alebo deskriptor už bol uzavretý, okamžite sa hlási chyba.
- Prijíma sa len streamovacie sokety; úchyt datagramového soketu vráti `InvalidInput`.
- Nulová dĺžka vráti `Ok(0)` pred stláčaním: `sendfile` interpretuje nulovú dĺžku ako odoslanie do konca súboru, čo sa nedá odovzdať jadru; preto ani presahujúci offset s nulovou dĺžkou nevyvolá chybu.
- Dĺžka sa stláča podľa zostávajúceho reprezentovateľného rozsahu so znakovým offsetom jadra; presah tohoto rozsahu offsetom spôsobí chybu, stlačenie na nulu vráta rovnako `Ok(0)`.
- V každej iterácii sa najprv skontroluje hotovostný zápisový bit v medzici; čakanie na zápisovú hotovosť nastáva len pri jej chýbaní – falošné prebudenie nepovedie k odsúdenému jadrovanému volaniu.
- Každý blok sa počíta od `off + odoslané`; dĺžka neprekročí `SendFileHost::TRANSFER_MAX`; po každom čakaní sa znova vyhodnotí cieľový deskriptor – uzavretý úchyt nepredevzda zastaraný deskriptor jadru.
- Najprv sa sčíta pokrok tohto kroku a až potom sa overí koniec súboru: ak volanie bolo úspešné, ale nepokročilo, ukončí sa podľa odoslaného množstva.
- `EINTR` sa okamžite opakuje; `WouldBlock` po zrušení zápisového bitu sa zastaví do ďalšej iterácie; ostatné chyby sa presunú vyššie.
- Backend poskytuje len `SendFileHost::TRANSFER_MAX` a `send_file_step`: prvý je horná hranica pre jeden blok, druhý vráta výsledok jadrovaného volania aj počet pokročených bajtov; prerušenie signálom sa hlási rovnako, klasifikáciu jednotne vykonáva kostra.

### Napojenie backendu

`ReactorHost` opisuje len registráciu, nasadenie zápisovej hotovosti, hook na zber a platforrnú stratégiu; `ReactorInner` ukladá zdieľaný stav a slabý hook na zber. Po implementácii `ReactorHost` v jednotlivých backendoch sa operácie streamov, datagramov a Unix domén generujú monomorfizmom tohto crate-u.

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` generujú presmerovacie implementácie `*Driver`; backend si ponecháva iba verejné úchyty, platforrné systémové volania a niekoľko hookov; doladenie deskriptora pri osvojení zabezpečuje `ReactorHost::tune_adopted`, predvolene sa nič nemení. Zmluvy pre Unix domény a súborový systém generujú `uds_driver_impl!` a `hio_fsblock::fs_driver_impl!`.

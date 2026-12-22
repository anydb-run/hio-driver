# hio_reactor

Sdílený socketový engine pro ready backends v hio, sdílený mezi Linux `epoll` a macOS `kqueue`: jednonukleová ready cache, generační ready tabulka, všechny operace pro streamy / datagramy / Unix domény a hook pro vrácení do spravovaného buffer poolu.

Ready wait, retry `EAGAIN`, dekódování hromadných metadat a logika pronájmu bufferů jsou pro oba backends zcela identické; liší se pouze registrací a několika konstantami politika. Po konsolidaci engine na jednom místě backends si ponechávají jen event loop, veřejné typy handle a platformní system call.

## Klíčové vlastnosti

- Jednonukleová ready cache: každý socket má vestavěnou cache ready bitů a wake-up, horká cesta čte přímo z handle, ani nepůjčuje driver ani nevyhledává tabulku; smyčka si ponechává jen slabé sloty pro rekonstrukci handle z jádrových eventů.
- Segmentovaná generační ready tabulka: sloty se alokují v segmentech po `READY_PER_SEG`, generace se inkrementují s wrap-around, aby staré eventy nenarazily na reužitý slot; volné segmenty na konci se zkracují při úklidovém kole, prázdné střední segmenty se reužívají na místě, aktivní smyčku neprobouzí úklidový timer.
- Statická monomorfizace: `ReactorHost` popisuje pouze registraci, nastavení write-ready, úklidový hook a platformní politiky; sdílené typy jako `Sock<H>`, `SockReadyTable` se v době kompilace monomorfizují pro každý backend, bez dynamické dispatche.
- Unifikovaná implementace protokolu: streamy, datagramy, Unix domény, rozšířené optiony a přenos descriptorů `SCM_RIGHTS` se píšou jen jednou; backends stačí odkazovat na makra `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`, forward kontraktů se generuje v době kompilace.
- Platformní rozdíly jsou sjednocené: Linux on-demand write-ready, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC` a Darwin trvalé dvojité filtry, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` se sjednocují do konstant `ReactorHost` a hooků `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` deklaruje pouze jednorázový limit a jednu jádrovou volání.
- Spravované buffery zůstávají v příslušném CPU jádru: buffer pool registruje jen slabý úklidový hook (`hio_slab::WeakHookList`), skutečné bloky stále vlastní pool a uvolňují se v jádru, které je vytvořilo; nečinné spojení neobsazují read buffery.
- Připojené datagramy: `udp_send_connected` / `try_send_connected` vynechávají cílovou adresu, používají přímo `send`, čímž se vyhne `EISCONN` na připojeném socketu.
- Cache protějšku: adopce a `udp_connect` zaznamenávají protějšek připojeného datagramového socketu, při odesílání se jím ověřuje cílová adresa, už se neprovádí `getpeername` při každém volání; při selhání spojení se jádro přečte znovu, cache odráží pouze skutečný stav.
- Centralizace datagramové optimalizace: `SockReady` ukládá stav Linux `UdpAux` GSO probe; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` a `dont_frag_ok` se forwardují do `hio_posix::udp` a `hio_posix::net`, oba backends dostanou konzistentní závěr pro stejný socket.
- Spekulativní read fast path: spravovaný příjem při stále platné cacheované jádrové read-ready nejprve zkusí read a pak parkuje, data zůstalá po dočtení celého okna nečekají na další jádrový event; odmítnutá změna zájmu se nejdřív nahlásí jako chyba.

## Gate funkcí

- Výchozí: prázdný – `ReactorInner` (prázdný stav, pokud není zahrnuta síťová část)
- `net` (související feature: `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, ready tabulka, streamové odesílání a příjem a rozšířené optiony
- `tcp` (související feature: `net`, `hio_posix/tcp`, `hio_posix/fs`): TCP bind/listen/connect, spravovaný příjem, scatter-gather odesílání a příjem, `StreamVecHost` a kostra `send_file_range`
- `udp` (související feature: `net`, `hio_posix/udp`): datagramové odesílání a příjem, hromadná okna, ECN, GSO (Linux; na macOS ekvivalentní no-op), `UdpBatchHost`
- `uds` (související feature: `net`, `hio_posix/uds`): Unix doménový bind/connect/listen a přenos descriptorů `SCM_RIGHTS`

Cíle jiná než Unix nekompilují žádné moduly, crate se staví bez problémů, což usnadňuje kontrolu pro jednotlivé kombinace feature v celém workspace.

## Struktura souborů

- `src/lib.rs`: organizace modulů a platformní gate.
- `src/host.rs`: kontrakt `ReactorHost` a sdílený stav `ReactorInner`.
- `src/ready.rs`: cache `SockReady` (včetně stavu Linux GSO probe a cache datagramového protějšku), dekódování `ReadyEvent` a generační tabulka `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, otevírání/převzímání/uzavírání socketů, ready wait a spravovaný buffer pool, přístup k cache protějšku.
- `src/op.rs`: sdílená ready retry smyčka pro všechny socketové operace (ready bit → system call → retry `EINTR` / park `EAGAIN`).
- `src/send_file.rs`: hook `SendFileHost` a `send_file_range`, validace souborového intervalu, back-off zapisovatelného bitu, akumulace krátkých přenosů, detekce konce souboru a klasifikace chyb — vše sjednoceno na tomto místě.
- `src/tcp.rs`: streamové operace a hook `StreamVecHost` pro scatter-gather odesílání.
- `src/udp.rs`: hromadná datagramová tabulka, dekódování ECN, GSO okno, odesílání přes připojený socket a hook `UdpBatchHost`.
- `src/uds.rs`: streamové operace Unix domény.
- `src/net_ext.rs`: rozšířené socket optiony, nekonsumující peek a scatter-gather datagramy.
- `src/uds_pass.rs`: přenos descriptorů `SCM_RIGHTS`.
- `tests/unit/ready.rs`: unit testy pro ready cache a generační slot tabulku; `tests/ready.rs`, `tests/udp.rs` a `tests/tcp_vec.rs` pokrývají veřejné cesty.

## Použití a rozhraní

Následující příklady vyžadují zapnutou feature `net`:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Otevřený soket dosud nepřiřazený cyklu; lze ho přesunout přes vlákna na cílové jádro a tam osvojit.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Úchytys soketů

`UnboundSock` značí dosud neregistrovaný popisovač, který se dá přesunout přes vlákna; `sock_adopt` ho osvojí na cílovém jádře, `sock_from_std_tcp` a `sock_from_std_udp` převezmou úchytys standardní knihovny. `Sock<H>` náleží pouze jednomu jádru, `ready` vrací vestavěnou mezipaměť připravenosti, `belongs_to` ověřuje přirození.

### Tabulka připravenosti

`SockReadyTable` ukládá úchyty v segmentovaných slotách a kódách, `ReadyKey` kóduje klíč jádrové události; `SockReady` mezipaměťuje připravenost čtení a zápisu, EOF i chybové bity, na horké cestě se úchyt čte přímo, bez zapůjčení ovladače.

### Odesílání souborů

Vyžaduje zapnutý znak `tcp`. `send_file_range` odešle rozsah souboru do streamového socketu; každý blok vyžaduje jedno systémové volání, plat data neputují přes uživatelský prostor:

- Kontrola vlastnictví a uzavření úchytu předchází jakémukoli čekání: pokud úchyt nepatří tomuto cyklu nebo je popisovač již uzavřený, vrátí se chyba.
- Přijímá pouze streamové sokety; datagramový úchyt vrací `InvalidInput`.
- Nulová délka se před ořezáním vrátí jako `Ok(0)`: `sendfile` interpretuje nulovou délku jako odeslání do konce souboru, nelze to předat jádru, proto i přesahující ofsak s nulovou délkou chybu nevyhodí.
- Délka se ořezává do zbývajícího vyjadratelného rozsahu podepsaného ofsaku jádra; když ofsak tento rozsah přesáhne, vrací se chyba, po ořezu nulová délka opět dává `Ok(0)`.
- V každém kole se nejdřív zkontroluje mezipaměťovaný zapisovatelný bit; na zapisovatelnost se čeká jen tehdy, když není připraveno, falešné probuzení nezpůsobí zbytečné systémové volání.
- Každý blok se počítá od `off + odesláno`, délka nepřesahuje `SendFileHost::TRANSFER_MAX`; po každém čekání se cílový popisovač znovu zanalyzuje, uzavřený úchyt nepředá jádru zastaralý popisovač.
- Nejprve se sčítá postup tohoto kroku, pak se kontroluje konec souboru: při úspěšném volání bez postupu se ukončí podle odeslané částky.
- `EINTR` se okamžitě zopakuje, `WouldBlock` smaže zapisovatelný bit a zaparkuje do příštího kola, zbývající chyby se propustí nahoru.
- Backend poskytuje pouze `SendFileHost::TRANSFER_MAX` a `send_file_step`: první je limit jednoho bloku, druhý vrací výsledek systémového volání a počet odešlaných bajtů; přerušení signálem se hlásí beze změny, kategorizaci sjednocuje kostra.

### Napojení backendu

`ReactorHost` popisuje jen registraci, zajištění zapisovatelnosti, reklamní háček a platformní strategii; `ReactorInner` ukládá sdílený stav a slabý reklamní háček. Jakmile backend implementuje `ReactorHost`, operace s proudy, datagramy a Unixovými doménami se monomorficky generují tímto crate.

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` generují forwardovací implementace `*Driver`; backend si ponechá jen veřejné úchyty, platformní systémová volání a pár háčků; doladění popisovače při osvojení řeší `ReactorHost::tune_adopted`, výchozí chování nic nemění. Smlouvy pro Unixové domény a souborové systémy generuje `uds_driver_impl!` a `hio_fsblock::fs_driver_impl!`.

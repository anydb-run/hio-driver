# hio_reactor

Dijeljeni mehanizam soketa za hio spremnosne backende, ponovno koristi Linuxov `epoll` i macOSov `kqueue`: spremna predmemorija za jedno jezgro, generacijska tablica spremnosti, sve operacije za tokove / datagrame / Unix domenu te kuke za povraćanje upravljanog spremničkog bazena.

Logika čekanja spremnosti, ponovnih pokušaja s `EAGAIN`, dekodiranja metapodataka u skupovima i najma spremnika u oba backenda potpuno je ista; razlike su samo u pozivima registracije i nekoliko konstanti politike. Nakon što je mehanizam objedinjen na jednom mjestu, backendi zadržavaju samo ciklus događaja, javne tipove ručki i platformne sistemske pozive.

## Ključne značajke

- Spremna predmemorija za jedno jezgro: svaki soket ima vlastitu predmemoriranu bit spremnosti i signalizator; vrući put izravno čita ručku, bez posuđivanja od upravljačkog programa ni pretraživanja tablice; ciklus zadržava samo slabe pozicije koje događaje iz jezgre vraćaju u ručke.
- Segmentirana generacijska tablica spremnosti: pozicije se dodjeljuju u segmentima od `READY_PER_SEG`, generacija se povećava i vraća na početak, čime se sprječava da stari događaji pogodite ponovno iskorištene pozicije; prazni segmenti na kraju skraćuju se pri ciklusu povrata, prazni segmenti u sredini ponovno se koriste na mjestu, a aktivni ciklusi neće biti probuđeni tajmerom za povrat.
- Statička pojednostavljena integracija: `ReactorHost` opisuje samo registraciju, postavljanje spremnosti za pisanje, kuke za povrat i platformne politike; dijeljeni tipovi poput `Sock<H>` i `SockReadyTable` kompajliraju se pojednostavljeno za svaki backend, bez dinamičke distribucije.
- Objedinjena implementacija protokola: tokovi, datagrami, Unix domena, proširene opcije i prijenos deskriptora `SCM_RIGHTS` svi se pišu samo jednom; backend samo poziva makroe `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!` i `net_driver_impl!`, a proslijeđivanje ugovora generira se tijekom kompajliranja.
- Koherecija platformnih razlika: Linuxovo pisanje spremnosti po potrebi, `MSG_NOSIGNAL` i `MSG_CMSG_CLOEXEC`, kao i Darwinovi stalni dvostruki filtri, `SO_NOSIGPIPE` te `recvmsg_x` / `sendmsg_x` / `writev`, svi se usklađuju u konstante `ReactorHost` i kuke `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` samo navodi jedinični gornji prag i jedan poziv jezgre.
- Upravljeni spremnici ostaju na matičnom jezgru: spremnički bazen registrira samo slabe kuke za povrat (`hio_slab::WeakHookList`), dok stvarne blokove i dalje posjeduje bazen te ih povlači jezgro na kojem su stvoreni; prazne veze ne zauzimaju predmemoriju za čitanje.
- Datagrami s uspostavljenoj vezom: `udp_send_connected` / `try_send_connected` izostavljaju odredišnu adresu i izravno pozivaju `send`, čime se izbjegava `EISCONN` na soketima s uspostavljenoj vezom.
- Predmemorija suprotnog kraja: preuzimanje i `udp_connect` bilježe suprotni kraj datagramskog soketa s uspostavljenoj vezom; pri slanju se on koristi za provjeru odredišne adrese, pa se `getpeername` više ne poziva svaki put; u slučaju neuspjeha veze ponovno se čita stanje iz jezgre, tako da predmemorija odražava samo stvarno stanje.
- Središnje upravljanje prilagodbom datagrama: `SockReady` sprema stanje detekcije GSO-a iz Linuxova `UdpAux`; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` i `dont_frag_ok` proslijeđuju se `hio_posix::udp` i `hio_posix::net`, pa oba backenda za isti soket dolaze do istog zaključka.
- Speculativni brzi put čitanja: kada je predmemorirana spremnost jezgre za prihvaćanje paketa još uvijek valjana, upravljeni prijem pokušava prvo pročitati prije nego što zastane; podaci preostali nakon punog prozora ne moraju čekati sljedeći događaj jezgre; odbijene promjene interesa i dalje se najprije prijavljuju kao pogreške.

## Kontrola značajki

- Zadano prazno: `ReactorInner` (kada ne uključuje mrežni dio, nalazi se u praznom stanju)
- `net` (istodobno uključuje `hio_posix/net`, `hio_buf`, `hio_slab` i `libc`): `ReactorHost`, `Sock`, `UnboundSock`, tablica spremnosti, prijenos i primanje tokova te proširene opcije
- `tcp` (istodobno uključuje `net`, `hio_posix/tcp` i `hio_posix/fs`): vezanje / praćenje / povezivanje TCP-a, upravljeni prijem, hashirani prijenos i primanje, `StreamVecHost` te okvir za slanje datoteka `send_file_range`
- `udp` (istodobno uključuje `net` i `hio_posix/udp`): prijenos i primanje datagrama, prozori u skupovima, ECN, GSO (Linux; na macOS-u ekvivalentno prazna operacija), `UdpBatchHost`
- `uds` (istodobno uključuje `net` i `hio_posix/uds`): vezanje / povezivanje / praćenje Unix domene i prijenos deskriptora `SCM_RIGHTS`

Za ciljeve koji nisu Unix ne kompajlira se nijedan modul, ali se crate i dalje može normalno izgraditi, što olakšava provjeru presjeka cijelog radnog prostora.

## Raspored datoteka

- `src/lib.rs`: organizacija modula i platformna kontrola.
- `src/host.rs`: ugovor `ReactorHost` i zajedničko stanje `ReactorInner`.
- `src/ready.rs`: predmemorija `SockReady` (uključujući stanje detekcije GSO-a za Linux i predmemoriju suprotnog kraja za datagrame), dekodiranje `ReadyEvent` te generacijska tablica `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, otvaranje / preuzimanje / zatvaranje soketa, čekanje spremnosti, upravljeni spremnički bazen i pristup predmemoriji suprotnog kraja.
- `src/op.rs`: zajednički ciklus ponovnog pokušaja spremnosti za sve operacije soketa (bit spremnosti → sistemski poziv → ponovni pokušaj `EINTR` / zastajanje `EAGAIN`).
- `src/send_file.rs`: kuka `SendFileHost` i `send_file_range`; provjera raspona datoteke, izbjegavanje bita za pisanje, zbrajanje kratkih prijenosa, utvrđivanje kraja datoteke i razvrstavanje pogrešaka svi su objedinjeni na ovom mjestu.
- `src/tcp.rs`: operacije tokova i hashirana kuka za slanje `StreamVecHost`.
- `src/udp.rs`: tablica skupova datagrama, dekodiranje ECN-a, prozor GSO, slanje s uspostavljenoj vezom i kuka `UdpBatchHost`.
- `src/uds.rs`: operacije tokova Unix domene.
- `src/net_ext.rs`: proširene opcije soketa, nepotrošačko osmatranje i hashirani datagrami.
- `src/uds_pass.rs`: prijenos deskriptora `SCM_RIGHTS`.
- `tests/unit/ready.rs`: jedinični testovi predmemorije spremnosti i generacijske tablice pozicija; `tests/ready.rs`, `tests/udp.rs` i `tests/tcp_vec.rs` pokrivaju javne putanje.

## Korištenje i sučelja

Sljedeći primjeri zahtijevaju uključivanje značajke `net`:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Otvori soket koji još ne pripada nijednoj petlji; može se premjestiti između nitiju na ciljanu jezgru, a zatim usvojiti.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Ručka soketa

`UnboundSock` predstavlja još neregistrirani opisnik, može se premjestiti između nitiju; `sock_adopt` usvaja na ciljnoj jezgri, `sock_from_std_tcp` i `sock_from_std_udp` preuzimaju ručke standardne knjižnice. `Sock<H>` pripada samo jednoj jezgri, `ready` vraća ugrađeni keš spremnosti, `belongs_to` provjerava pripadnost.

### Tablica spremnosti

`SockReadyTable` pohranjuje ručke pomoću segmentiranih utora i oznaka, `ReadyKey` kodira ključ događaja jezgre; `SockReady` kešira spremnost za čitanje i pisanje, EOF te bitove greške, topli putovi direktno čitaju ručku, bez pozajmljivanja iz drajera.

### Slanje datoteke

Zahtijeva uključenu `tcp` značajku. `send_file_range` šalje raspon datoteke kroz strujni soket, jedan poziv jezgre po bloku, opterećenje ne prolazi kroz korisnički prostor:

- Provjera pripadnosti ručke i zatvaranja prethodi svakom čekanju: ako ručka ne pripada ovoj petlji ili je opisnik već zatvoren, odmah se javlja greška.
- Prihvaćeni su samo strujni soketi; ručka datograma vraća `InvalidInput`.
- Nula duljina vraća `Ok(0)` prije skraćivanja: `sendfile` protumačuje nula duljinu kao slanje do kraja datoteke, što se ne može predati jezgri, stoga se ne javlja greška ni kad je pomak van raspona, a duljina je nula.
- Duljina se skraćuje prema preostalom predstavljanom opsegu znakovnog pomaka jezgre; ako pomak prijeđe taj opseg, javlja se greška, a ako skraćivanje rezultira nulom, također se vraća `Ok(0)`.
- Svaki krug prvo provjerava keširani bit pisivosti; čekanje pisive spremnosti dolazi tek kad nije spreman, lažno buđenje ne donosi osuđeni poziv jezgre.
- Svaki blok se računa od `off + poslane_byteove`, duljina ne prelazi `SendFileHost::TRANSFER_MAX`; nakon svakog čekanja u krugu ponovno se analizira ciljni opisnik, zatvorena ručka ne predaje zastarjeli opisnik jezgri.
- Prvo se zbroji napredak ovog koraka, pa se provjeri kraj datoteke: ako je poziv uspio, ali se nije postigao napredak, završava se s ukupno poslanim.
- `EINTR` se odmah ponovljava, `WouldBlock` briše bit pisivosti i stavlja u stanje mirovanja do sljedećeg kruga, ostale greške se proslijeđuju.
- Pozadinski sloj samo pruža `SendFileHost::TRANSFER_MAX` i `send_file_step`: prvo je gornja granica po bloku, drugo vraća rezultat poziva jezgre i broj byteova napredka, prekid signala se također prijavljuje neobrađeno, a klasificiranje obavlja isključivo okosnica.

### Povezivanje pozadinskog sloja

`ReactorHost` samo opisuje registraciju, postavljanje pisive spremnosti, kuke za oslobađanje i platformenu strategiju; `ReactorInner` pohranjuje zajedničko stanje i slabe kuke za oslobađanje. Nakon što svaki pozadinski sloj implementira `ReactorHost`, operacije strujanja, datograma i Unix domene generiraju se monomorfno iz ove crate.

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` generiraju prosljedbene implementacije `*Driver`; pozadinski sloj zadržava samo javne ručke, platformene sustavske pozive i nekoliko kuka; prilagodbu opisujućeg simbola pri usvojenju preuzima `ReactorHost::tune_adopted`, zadanim ponašanjem ne vrši nikakve izmjene. Ugovore za Unix domenu i datotečni sustav generiraju `uds_driver_impl!` i `hio_fsblock::fs_driver_impl!`.

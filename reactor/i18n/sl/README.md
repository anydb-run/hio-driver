# hio_reactor

Deljeni socketni pogon za hio-jeva pripravljenostna ozadja, ki ga delita Linux `epoll` in macOS `kqueue`: enojedrski pripravljenostni predpomnilnik, generacijska pripravljenostna tabela, vse operacije za toke / datograme / domeno Unix ter kljuki za vračanje v upravljanem medpomnilnem skladišču.

Pripravljenostno čakanje, ponovni poskusi `EAGAIN`, razkodiranje sklopnih metapodatkov in logika najemanja medpomnilnika sta v obeh ozadjih popolnoma enaka; razlike so le v klicih registracije in nekaterih konstantah politike. Ko je pogon združen na enem mestu, ozadja hranijo le zanko dogodkov, javne tipe ročic in platformne sistemsko klice.

## Glavne lastnosti

- Enojedrski pripravljenostni predpomnilnik: vsak socket ima svoje predpomnjeni pripravljenostni biti in budilnik, vroča pot neposredno bere ročico, ne posožuje gonilniku in ne išče po tabli; zanka hrani le šibke celice, da jedrske dogodke pretvori nazaj v ročice.
- Segmentirana generacijska pripravljenostna tabela: celice se dodelujejo po segmentih `READY_PER_SEG`, generacija se povečuje in zavrti, da se izognemo starih dogodkov, ki bi zadeli ponovno uporabljene celice; prosti končni segmenti se odsekajo v kolesu odzdevanja, prazni srednji segmenti se ponovno uporabijo na mestu, aktivne zanke ne prebudí odzdevaški časovnik.
- Statična monomorfizacija: `ReactorHost` opisuje le registracijo, opremljeno pripravljenost pisanja, odzdevaške kljuke in platformno politiko; deljeni tipi, kot so `Sock<H>`, `SockReadyTable`, se v času prevajanja monomorfizirajo za vsako ozadje, brez dinamične distribucije.
- Združena protokolska implementacija: toki, datograme, domena Unix, razširjene možnosti in prenos deskriptorjev `SCM_RIGHTS` se zapišejo le enkrat; ozadja samo sklicujejo makre `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`, posredovanje pogodbe pa se generira v času prevajanja.
- Platformne razlike so lokalizirane: Linuxov po-potrebnostni pripravljenost pisania, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC` ter Darwino stalni dvojni filter, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` se združijo v konstante `ReactorHost` in kljuke `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` izpostavi le zgornjo mejo na klic in en jedrski klic.
- Upravljeni medpomniki ostanejo v jedru, ki jih ima: skladišče hrani le šibke odzdevaške kljuke (`hio_slab::WeakHookList`), dejanske bloke še vedno poseduje skladišče in jih odzdeva v jedru, ki ga je ustvarilo, proste povezave ne zasedajo bralnih medpomnikov.
- Povezani datograme: `udp_send_connected` / `try_send_connected` izpustita ciljni naslov in neposredno uporabita `send`, s čimer se izognejo `EISCONN` na povezanih soketih.
- Predpomnilnik nasprotnika: posvojevanje in `udp_connect` zabeležita nasprotnika povezanih datograma socketov, pri pošiljanju z njim preverita ciljni naslov, namesto da vsakokrat klicata `getpeername`; ob neuspehu povezave ponovno prebereta jedro, predpomnilnik odraža samo dejanski stanje.
- Usmerjanje prilagajanja datogramov: `SockReady` hrani stanje GSO raziskave za Linux `UdpAux`; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` in `dont_frag_ok` se usmerijo na `hio_posix::udp` in `hio_posix::net`, oba ozadji za isti socket dobita skladne sklepe.
- Spekulative bralna hitra pot: upravljanje prejemanja najprej poskusi branje, nato počiva, ko še velja predpomnjen jedrski bralni pripravljenost; podatki, ki ostanejo po izpolnitvi celotnega okna, ne čakajo na naslednji jedrski dogodek; zavrnjena sprememba zanimanja najprej poroča napako.

## Zastavice lastnosti

- Privzeto prazno: `ReactorInner` (prazno stanje, ko ni mrežnega dela)
- `net` (sočasno omogoči `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, pripravljenostna tabela, točno pošiljanje in prejemanje ter razširjene možnosti
- `tcp` (sočasno omogoči `net`, `hio_posix/tcp`, `hio_posix/fs`): vezanje/poslušanje/povezovanje TCP, upravljanje prejemanja, razpršeno pošiljanje in prejemanje, `StreamVecHost` in okvir za pošiljanje datotek `send_file_range`
- `udp` (sočasno omogoči `net`, `hio_posix/udp`): datogramesno pošiljanje in prejemanje, sklopno okno, ECN, GSO (Linux; na macOS ekvivalenten prazen klic), `UdpBatchHost`
- `uds` (sočasno omogoči `net`, `hio_posix/uds`): vezanje/povezovanje/poslušanje domene Unix in prenos deskriptorjev `SCM_RIGHTS`

Ne-Unix cilji ne prevajajo nobenega modula, crate se še vedno pravilno zgradi, kar olajša preverjanje rezov po celotnem delovnem prostoru.

## Razporeditev datotek

- `src/lib.rs`: organizacija modulov in platformno omejevanje.
- `src/host.rs`: pogodba `ReactorHost` in deljeno stanje `ReactorInner`.
- `src/ready.rs`: predpomnilnik `SockReady` (vključno s stanjem GSO raziskave za Linux in predpomnilnikom nasprotnika datogramov), razkodiranje `ReadyEvent` in generacijska tabela `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, odpiranje/posvojevanje/zapiranje socketov, pripravljenostno čakanje in upravljanje medpomnilnega skladišča, dostop do predpomnilnika nasprotnika.
- `src/op.rs`: deljena ponovna zanka pripravljenosti za vse socketne operacije (pripravljenostni bit → sistemski klic → ponovni poskus `EINTR` / počivanje `EAGAIN`).
- `src/send_file.rs`: kljuki `SendFileHost` in `send_file_range`, preverjanje datotečnih območij, odstopanje zapisljivih bitov, seštevanje kratkih prenosov, določanje konca datoteke in klasifikacija napak so združeni na enem mestu.
- `src/tcp.rs`: točne operacije in kljuki `StreamVecHost` za razpršeno pošiljanje.
- `src/udp.rs`: sklopna tabela datogramov, razkodiranje ECN, GSO okno, povezano pošiljanje in kljuki `UdpBatchHost`.
- `src/uds.rs`: točne operacije domene Unix.
- `src/net_ext.rs`: razširjene socketne možnosti, zazrtanje brez porabe in razpršeni datograme.
- `src/uds_pass.rs`: prenos deskriptorjev `SCM_RIGHTS`.
- `tests/unit/ready.rs`: enotni testi za predpomnilnik pripravljenosti in generacijsko tabelo celic; `tests/ready.rs`, `tests/udp.rs` in `tests/tcp_vec.rs` pokrivajo javne poti.

## Uporaba in vmesnik

Naslednji primeri zahtevajo omogočeno lastnost `net`:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Odpri soket, ki še ni pripisan zanki; ga je mogoče prenesti med niti na ciljno jedro in ga nato prevzeti.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Ročaji za soket

`UnboundSock` predstavlja še neregistriran deskriptor, ki ga je mogoče premakniti med niti; `sock_adopt` ga prevzame na ciljnem jedru, `sock_from_std_tcp` in `sock_from_std_udp` prevzameta ročaje standardne knjižnice. `Sock<H>` pripada samo enemu jedru, `ready` vrne vgrajeni predpomnilnik pripravljenosti, `belongs_to` pa preveri pripadnost.

### Tabela pripravljenosti

`SockReadyTable` s segmentiranimi sloti in oznakami shranjuje ročaje, `ReadyKey` pa kodira jedrski ključ za dogodek; `SockReady` predpomni pripravljenost za branje in zapisovanje, EOF ter bit napake – na topli poti se ročaj bere neposredno, brez posoje pogona.

### Pošiljanje datoteke

Zahtevuje vklop značilnosti `tcp`. `send_file_range` pošlje odsek datoteke v tokovni soket; na blok eden jedrski klic, obremenitev pa ne potuje skozi uporabniški prostor:

- Preverjanje pripadnosti in zaprtosti ročaja predhaja vsakršnemu čakanju: če ročaj ne pripada tej zanki ali je deskriptor že zaprt, se neposredno vrne napaka.
- Pridobljen je samo tokovni soket; ročaj za datagram vrne `InvalidInput`.
- Ničelna dolžina se vrne kot `Ok(0)` še pred omejitvijo: `sendfile` ničelno dolžino razume kot pošiljanje do konca datoteke, kar ni mogoče predati jedru, zato ni napake tudi, ko odmik preseže meje, dolžina pa je nič.
- Dolžina se omeji glede na preostali razpon, ki ga jedro s predznakom še zna predstaviti; če odmik presega ta razpon, se vrne napaka, omejena na nič pa prav tako vrne `Ok(0)`.
- Vsak krog najprej preveri predpomnjeni zapisni bit; če še ni pripravljen, počaka na pripravljenost za zapisovanje – lažno prebujanje ne prinese nujno neuspešnega jedrskega klica.
- Vsak blok se šteje od `off + posredovano`, dolžina pa ne presega `SendFileHost::TRANSFER_MAX`; po vsakem čakanju se ciljni deskriptor znova razreši – zaprt ročaj zastarelega deskriptorja jedru ne bo predal.
- Najprej se sešteje napredek tega koraka, nato pa preveri konec datoteke: če klic uspe, a se ne premakne, se konča s skupno posredovano količino.
- `EINTR` se neposredno ponovi, `WouldBlock` počisti zapisni bit in počaka do naslednjega kroga, ostale napake pa se usmerijo navzgor.
- Zadnja stran zagotovi le `SendFileHost::TRANSFER_MAX` in `send_file_step`: prvo je zgornja meja za en blok, drugo pa vrne izid jedrskega klica ter število napredovanih bajtov – prekinitev signala se poroča takšno, kot je; klasificiranje združeno opravi ogrodje.

### Priključitev zadnje strani

`ReactorHost` opisuje le registracijo, postavitev pripravljenosti za zapisovanje, klice za predelavo in platformno strategijo; `ReactorInner` hrani deljeno stanje ter šibke klice za predelavo. Ko vsaka zadnja stran izvede `ReactorHost`, so operacije tokov, datagramov in Unix domen monomorfno generirane s tem paketom.

`tcp_driver_impl!`, `udp_driver_impl!` in `net_driver_impl!` generirajo posredne izvedbe za `*Driver`; zadnja strata obdrži le javne ročaje, platformne sistemske klice in manjšo število klicev. Uskladitev deskriptorjev ob prevzemu opravlja `ReactorHost::tune_adopted`, privzeto pa brez kakršnihkoli sprememb. Pogodbo za Unix domene in datotečni sistem generirata `uds_driver_impl!` ter `hio_fsblock::fs_driver_impl!`.

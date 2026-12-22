# hio_reactor

hio:n valmiustyyppisten backendien jaettu soketimoottori, joka käyttää Linuxin `epoll`- ja macOS:n `kqueue`-mekanismeja: yhden ytimen valmiusvälimuisti, sukupolvien valmiustaulukko, kaikki virta-/datagramma-/Unix-domain-operaatiot sekä hallitun puskurialueen palautushookit.

Molempien backendien valmiusodotus, `EAGAIN`-uudelleenkäyttö, metatietojen eräpurkaminen ja puskurien vuokrauslogiikka ovat täysin samat; erot rajoittuvat rekisteröintikutsuihin ja muutamaan strategian vakioon. Kun moottori on keskitetty yhteen kohtaan, backendit säilyttävät vain tapahtumalohkon, julkiset käsitte-tyypit ja alustan järjestelmäkatsojat.

## Keskeiset ominaisuudet

- Yhden ytimen valmiusvälimuisti: jokaisella soketilla on oma valmiusbitinsä ja herättimensä; kuumalla polulla käsitte luetaan suoraan ilman ajurin lainaamista tai taulukon tarkistamista. Lohkossa säilytetään vain heikkoja paikkoja, joilla ytimen tapahtumat palautetaan käsitteiksi.
- Jakotettu sukupolvien valmiustaulukko: paikat jaetaan lohkoina `READY_PER_SEG`-yksiköinä, ja sukupolvi kasvaa kierrettäen, jotta vanhat tapahtumat eivät osu uudelleenkäytettyihin paikkoihin. Tyhjät loppulohkot katkaistaan kierrätyskierroksella, keskiosan tyhjät lohkot käytetään uudelleen samassa paikassa, eikä aktiivista lohkoa herätä kierrätysajastin.
- Staattinen yksistämistyyppinen liitäntä: `ReactorHost` kuvaa vain rekisteröinnin, kirjoitusvalmiuden asettamisen, kierrätyshookit ja alustan strategiat. `Sock<H>`, `SockReadyTable` ja muut jaetut tyypit yksistetään käännösaikaisesti kullekin backendille ilman dynaamista jakelua.
- Yhdistetty protokollatoteutus: virta-, datagramma- ja Unix-domain-operaatiot, laajennusoptiot sekä `SCM_RIGHTS`-kuvaajien välitys kirjoitetaan vain kerran. Backendien tarvitsee vain viitata makroihin `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!` ja `net_driver_impl!`; sopimusvälitys generoidaan käännösaikaisesti.
- Alustakohtaiset erot kootaan yhteen: Linuxin tarpeen mukaan asettava kirjoitusvalmius, `MSG_NOSIGNAL` ja `MSG_CMSG_CLOEXEC` sekä Darwinin pysyvät kaksoissuodattimet, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` kootaan `ReactorHost`-vakioiksi ja `UdpBatchHost` / `StreamVecHost` / `SendFileHost`-hookiksi. `SendFileHost` määrittelee vain kertakohtaisen ylärajan ja yhden ydinkutsun.
- Hallitut puskurit pysyvät omalla ytimellään: puskurialueelle rekisteröidään vain heikko kierrätyshookki (`hio_slab::WeakHookList`); varsinaiset lohkot säilyvät alueen omistuksessa ja kierrätetään niiden luoneella ytimellä. Tyhjät yhteydet eivät varaa vastaanottopuskuria.
- Yhdistetyt datagrammat: `udp_send_connected` / `try_send_connected` jättävät kohdeosoitteen pois ja käyttävät suoraan `send`-kutsua, jotta yhdistetyille soketeille ei aiheutuisi `EISCONN`-virhettä.
- Vastapäävälimuisti: omiminen ja `udp_connect` tallentavat yhdistetyn datagrammasoketin vastapään. Lähetettäessä sitä käytetään kohdeosoitteen tarkistamiseen, joten `getpeername`-kutsua ei tarvita joka kerta. Yhteyden epäonnistuessa ydin luetaan uudelleen, ja välimuisti kuvastaa aina todellista tilaa.
- Datagrammojen optimointi keskitetään: `SockReady` säilyttää Linuxin `UdpAux`-GSO-tunnistustilan. `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` ja `dont_frag_ok` välittyvät moduuleille `hio_posix::udp` ja `hio_posix::net`, jolloin molemmat backendit saavat samalle soketille saman lopputuloksen.
- Spekulatiivinen nopea lukupolku: kun hallitun vastaanoton ytimen lukemisvalmius on edelleen voimassa välimuistissa, luetaan ensin ja pysähdytään vasta sitten; ikkunan täyteen lukematta jääneitä tietoja ei tarvitse odottaa seuraavaa ydintapahtumaa. Hylättyjä kiinnostuksenmuutoksia ilmoitetaan silti ensin virheenä.

## Ominaisuuksien hallinta

- Oletuksena tyhjä: `ReactorInner` (tyhjä tila, kun verkkokomponentteja ei sisälly)
- `net` (kääntää myös `hio_posix/net`, `hio_buf`, `hio_slab` ja `libc`): `ReactorHost`, `Sock`, `UnboundSock`, valmiustaulukko, virta-I/O ja laajennusoptiot
- `tcp` (kääntää myös `net`, `hio_posix/tcp` ja `hio_posix/fs`): TCP:n sitominen/kuuntelu/yhteys, hallittu vastaanotto, hajautettu I/O, `StreamVecHost` ja tiedoston lähetysrunko `send_file_range`
- `udp` (kääntää myös `net` ja `hio_posix/udp`): datagramma-I/O, eräikkunat, ECN, GSO (Linux; macOS:ssä vastaava tyhjäoperaatio), `UdpBatchHost`
- `uds` (kääntää myös `net` ja `hio_posix/uds`): Unix-domain-sitominen/yhteys/kuuntelu ja `SCM_RIGHTS`-kuvaajien välitys

Ei-Unix-kohteille ei käännetä yhtään moduulia, mutta crate rakentaa silti normaalisti, mikä helpottaa koko työtilan osittaista tarkistusta.

## Tiedostorakenne

- `src/lib.rs`: moduulien järjestely ja alustakohtainen hallinta.
- `src/host.rs`: `ReactorHost`-sopimus ja `ReactorInner`-tilan jaetut tiedot.
- `src/ready.rs`: `SockReady`-välimuisti (sisältäen Linuxin GSO-tunnistustilan ja datagrammojen vastapäävälimuistin), `ReadyEvent`-purkaminen ja `SockReadyTable`-sukupolvitaulukko.
- `src/net.rs`: `Sock`, `UnboundSock`, sokettien avaaminen/omiminen/sulkeminen, valmiusodotus ja hallitut puskurialueet, vastapäävälimuistin käyttö.
- `src/op.rs`: kaikkien sokettien operaatioille yhteinen valmiuden uudelleenkäyttölohko (valmiusbiti → järjestelmäkatsoja → `EINTR`-uudelleenkäyttö / `EAGAIN`-pysähdys).
- `src/send_file.rs`: `SendFileHost`-hookit ja `send_file_range`. Tiedostoalueiden tarkistus, kirjoituskykyisen kohdan siirtäminen, lyhyiden siirtojen kerrytys, tiedoston lopun määrittäminen ja virheiden luokittelu on koottu tähän kohtaan.
- `src/tcp.rs`: virtaoperaatiot ja `StreamVecHost`-hajautetun lähetyksen hookit.
- `src/udp.rs`: datagrammojen erätaulukko, ECN-purkaminen, GSO-ikkuna, yhdistetty lähetys sekä `UdpBatchHost`-hookit.
- `src/uds.rs`: Unix-domain-virtaoperaatiot.
- `src/net_ext.rs`: sokettien laajennusoptiot, kuluttamaton katseleminen ja hajautetut datagrammat.
- `src/uds_pass.rs`: `SCM_RIGHTS`-kuvaajien välitys.
- `tests/unit/ready.rs`: valmiusvälimuistin ja sukupolvien paikkataulukon yksikkötestit; `tests/ready.rs`, `tests/udp.rs` ja `tests/tcp_vec.rs` kattavat julkiset polut.

## Käyttö ja rajapinnat

Seuraavat esimerkit edellyttävät `net`-ominaisuuden käyttöönottoa:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Avaa soken, joka ei vielä ole liitetty mihinkään silmukkaan; se voidaan siirtää säieni välillä kohteen ydinlle adoptoitavaksi.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Sokenkäynneet

`UnboundSock` edustaa rekisteröimättömää deskriptoria, jota voidaan siirtää säieni välillä; `sock_adopt` adoptoi kohteen ydinllä, `sock_from_std_tcp` ja `sock_from_std_udp` ottavat haltuun standardikirjaston käynneet. `Sock<H>` kuuluu vain yhteen ytimeen, `ready` palauttaa oman valmiusvälimuistinsa, `belongs_to` tarkistaa omistajuuden.

### Valmiustaulukko

`SockReadyTable` tallentaa käynneet segmentoitujen paikkojen ja koodinimien avulla, `ReadyKey` koodaa ytimen tapahtumakeyet; `SockReady` välimuistaa luku- ja kirjoitusvalmiuden, EOF:n sekä virhemitat; kuumapolussa käynnit luetaan suoraan, driveria ei lainata.

### Tiedoston lähetys

`tcp`-toiminto on otettava käyttöön. `send_file_range` lähettää tiedon välivuon streaming-soken kautta, yksi ytinkutsu per lohko; kuorma ei kulje käyttäjätilan kautta:

- Käynnin omistajuuden ja sulkemisen tarkistus edeltää kaikkia odotuksia: jos käynni ei kuulu tähän silmukkaan tai deskriptori on jo suljettu, virhe palautetaan välittömästi.
- Vain streaming-sokit hyväksytään; datagrammkäynnit palauttavat `InvalidInput`.
- Nollapituus palauttaa `Ok(0)` ennen rajausta: `sendfile` tulkitsee nollapituuden lähetyksenä tiedon loppuun, joten sitä ei voida delegoita ytimeen; siksi offsetin ollessa alueen ulkopuolella mutta pituuden ollessa nolla virhettä ei palauteta.
- Pituus rajataan ytimen signed offsetin jäljellä olevan esittävän alueella; jos offseti ylittää kyseisen alueen, virhe palautetaan, ja rajauksen jälkeen nollaksi jäävä pituus palauttaa samoin `Ok(0)`.
- Jokaisella kieroksella ensin tarkistetaan välimuistin kirjoitettavuusbiti; vasta kun valmiutta ei ole, odotetaan kirjoitusvalmiutta. Väärä herätys ei johda turhaan ytimen kutsuun, joka epäonnistuisi.
- Jokainen lohko aloittaa kohdasta `off + lähetetty`, ja pituus ei ylitä `SendFileHost::TRANSFER_MAX`ia; jokaisella kieroksella odotuksen jälkeen kohteen deskriptori ratkaistaan uudelleen, jotta suljetut käynnit eivät välitä vanhaa deskriptoria ytimeen.
- Ensin lasketaan tämän askeleen eteenmeno, ja vasta sen jälkeen tarkistetaan tiedon loppu: jos kutsu onnistuu mutta eteenmeno ei ole, lopetetaan lähetettyjen määrän perusteella.
- `EINTR` uudelleennytetään välittömästi; `WouldBlock` nollaa kirjoitettavuusbitin ja pysäyttää seuraavaan kierrokseen; muut virheet palautetaan yläkerrassa.
- Backendi tarjoaa vain `SendFileHost::TRANSFER_MAX`in ja `send_file_step`in: ensiksi mainittu on yksilohkon rajamitta, jälkimmäinen palauttaa ytinkutsun tuloksen ja siirtyneiden tavun määrän; signaalin keskeytys palautetaan asiansa mukaan, ja luokittelu tehdään yksiläisesti runkon tasolla.

### Backendin liitäntä

`ReactorHost` kuvaa vain rekisteröinnin, kirjoitusvalmiuden asettelun, takaisinottohookin ja alustan strategian; `ReactorInner` säilyttää jaetun tilan ja heikon takaisinottamisen hookin. Kun jokainen backendi toteuttaa `ReactorHost`in, streamaus-, datagrammi- ja Unix-domain-toiminnot generoidaan tässä krossissa monomorffisena.

`tcp_driver_impl!`, `udp_driver_impl!` ja `net_driver_impl!` generoivat `*Driver`in edelleenohjausestototeutukset; backendi säilyttää vain julkiset käynnit, alustan syskutsut ja muutaman hookin; deskriptorin hienosäätö adoptoinnissa hoituu `ReactorHost::tune_adopted`in kautta, oletus ei tee muutoksia. Unix-domainin ja tiedostojärjestelmän sopimus generoidaan `uds_driver_impl!`n ja `hio_fsblock::fs_driver_impl!`n kautta.

# hio_posix

hio-runtimein POSIX-yhteisperusta, joka yhdistää Linuxin ja macOSin backendtien välillä jaettavat perus-Unix-ominaisuudet: järjestelmäkuulujen uudelleenyritys, pistorasi osoitteet ja optiot, Unix-domain-pistorasiat, tiedostojärjestelmän kutsut ja signaalikartta. Linuxin erikoiset topologian tunnistus, signaalimoottori, eräkköiset hakemistoscanit, prosessien luonti ja tiedostoseuranta on [hio_linux_sys](https://docs.rs/hio_linux_sys) -tarjoama; jakaman muistimappaukset ja aliprosessin ympäristökoodauksen siirrettävät osat jäävät tänne; blokkaava tiedostoalusta ja yleinen tiedostosopimus on [hio_fsblock](https://docs.rs/hio_fsblock) -tarjoama.

Kuiden järjestelmäbackendien valmiuskiertojen ovat erilaisia, mutta pohjatasoisen järjestelmäkuulut ovat lähes identtisiä. Tämän koodin sijoittaminen yhteen kohtaan, backendit pitävät vain omat suoritusmekanisminsa, ja ytimen mukautusvaihtelut ilmaistaan keskitetysti `cfg`-haaroilla.

## Keskeiset ominaisuudet

- Yhteinen koodaus pistorasi osoitteille: `SockAddrBuf` tukee sekä Linuxin kiinteän pituuden osoitteita että Darwinin `sin_len`-etuliitteen, ja bind, connect, accept ja nimenhaku jakavat sen.
- Eliminoi päällekkäiset Unix-domain-socket-kopiot: `SockAddrUn`, `bind_fd` ja `reclaim_stale` käsittelevät yhtenäisesti tiedostopolun, Linuxin abstraktin nimetilan ja jäljelle jääneiden sokettien tunnistamisen.
- Yhteinen signaalikartta: POSIX-signaalienumeroiden ja `SignalKind`:n välinen muunnos ylläpidetään vain yhdessä. Linuxin `sigaction`-käsittelijä, herätyskuvauksen sijo ja prosessitasoisen rekisterin tarjoaa hio_linux_sys; macOS `kqueue` säilyttää omat asennus- ja siirto-mekanisminsa.
- Siirrettävä jakama muisti: `PosixShm` yhdistää `MAP_SHARED`-mappauksen, taustalehtion pituuden tarkistuksen, kuvauksen rekisteröinnin ja vapautuksen; luontotavan tarjoavat silti kumpikin backend.
- Aliprosessin perusta: `encode_env_pair` / `build_envp` suorittaa ympäristön koodauksen ennen forkia tai `posix_spawn`ia; `proc_kill` lähettää standardin signaalit yhtenäisesti.
- Heikkojen koukkujen rekisteri: `AuxList` käyttää [hio_slab](https://docs.rs/hio_slab) -kirjaston `WeakHookList`-rakennetta heikkojen koukkujen säilyttämiseen, nostaa jokaisella kierroksella elossa olevat koukut `Rc`-viittauksiksi ja luovuttaa ne kutsujalle; takaisinkutsut suoritetaan lainauksen päätyttyä ja tukevat rekursoivia silmukoita, kuolleet koukut katkaistaan samalla tyhjennyskerralla.

## Ominaisuusportin

- Oletusarvoisesti tyhjät ominaisuudet: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, kokonaisluku-sokettiasetukset, `configure_fd`, `apply_sock_cfg` ja `iov_dst`; `net_ext` keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, eräkoon yläraja sekä apuohjelmat aputietoihin.
- `tcp` (aktivoi samalla `net`): `connect_in_progress` / `take_sock_error` (jaetaan `uds`:n kanssa)
- `udp` (aktivoi samalla `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linuxissa lisäksi `UdpAux`, `set_gro` sekä `GSO_OFF` / `GSO_STUCK`-tilat
- `uds` (aktivoi samalla `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `uds_pass`-moduulin `CmsgPassBuf` (`MAX_PASS_FD`-yläraja määritellään `hio_trait`-rajapinnassa) sekä `SCM_RIGHTS`-ohjausviestien koodaukseen, dekoodaukseen ja tarkistukseen liittyvät aputoiminnot; `extract_pass_fd_into` lisää suoraan kutsujan tiedostokuvauksilistaan ilman väliaikaisetta `Vec`-tallennetta
- `fs`: POSIX-avaukset/synkronoinnit/ennakkoalokoinnit/neuvonta/aluekohtaiset lukot/linkitysaputoiminnot
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Unixin ulkopuolisilla alustoilla yhdenkään moduulia ei koota; kriteen rakennus toimii silti normaalisti, mikä helpottaa koko workspaceen leikkaustarkistusta.

## Tiedostorakenne

- `src/lib.rs`: moduulien organisointi ja ominaisuusportit.
- `src/err.rs`: virheen käsittely, signaalikatkaisun uudelleenyritys ja virheellisten argumenttien rakenne.
- `src/aux.rs`: avustavien suorituskiertä rekisteri `AuxList` (alustana `hio_slab::WeakHookList`) ja herätyslistojen palautus.
- `src/guard.rs`: alkuperäisten kuvauksien avustimet `check_raw_fd` ja `set_cloexec`.
- `src/net.rs`: sokettiosoitteet, nimitietojen haku, kokonaislukuasetukset, asetusten soveltaminen sekä lähetys- ja vastaanottokokojen porrastus.
- `src/net_ext.rs`: keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, eräkoon yläraja sekä aputietojen dekoodaus.
- `src/udp.rs`: Linuxin datagrammojen GSO/GRO-tunnistustila `UdpAux` ja `set_gro`.
- `src/uds.rs`: Unix-domain-pistorasi osoitteet, avaus, sitominen ja jääneiden tiedostojen palautus.
- `src/uds_pass.rs`: `SCM_RIGHTS`-tiedostokuvausten välitys, `CmsgPassBuf`-ohjauspuskuri sekä aputoiminnot tarkistuksiin ja ohjausviestien koodaukseen ja dekoodaukseen.
- `src/fs.rs`: POSIX-tiedostojen ja hakemistojen järjestelmäkuulujen avustimet.
- `src/signal.rs`: POSIX-signaalienumeroiden ja signaalilajien kartta, jota backendit ja hio_linux_sys jakavat.
- `src/shm.rs`: `MAP_SHARED`-mappaus ja jakaman muistin kuvauksien rekisteröinti.
- `src/proc.rs`: aliprosessin ympäristön koodaus ja signaalien lähettäminen.
- `src/tty.rs`: terminaalitietojen haku ja raatilatilan vartiointi.

## Käyttö ja rajapinta

Seuraava esimerkki vaatii `net`-ominaisuuden:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Yhteinen koodaus IPv4- ja IPv6-osoitteille; bind, connect ja accept jakavat saman puskin.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Uudelleenyritys, jos järjestelmäkuulu katkaistaan signaalilla; muut virheet palautetaan sellaisenaan.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Hylätty suljetut kuvaukset, jotta -1 ei mene ytimeen。
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Pistorasi osoitteet

`SockAddrBuf` mahtaa sekä Linuxin kiinteäpituisen osoitteen että Darwinin `sin_len`-etuliitteen; `from_addr`, `as_ptr`, `addr_len` ja `to_addr` kattavat bind-, connect-, accept-toiminnot sekä nimitietojen haun. Osoitettallennus allokoidaan tarpeen mukaan: `from_addr` kirjoittaa vain aktiivisen variantin, `to_addr` lukee pituuden perusteella vain jo kirjoitetun etuliitteen, eikä lähetyspolku enää tyhjennä tallennuksen loppuosaa.

### Sokettien optimointi

`net`-moduuli tarjoaa osoitteiden koodaukseen ja kokonaislukuasetuksiin liittyvät perustoiminnot; `net_ext` toteuttaa niiden pohjalta keep-aliven, lingerin, broadcastin, TTL:n, IPv4-multicastin, `sock_fionread`-toiminnon ja `sock_peer`-toiminnon. `apply_sock_cfg` soveltaa `SockCfg`:n tiedostokuvaan, `connect_in_progress` ja `take_sock_error` käsittelevät asynkronista yhteyden muodostamista; kun `udp` on otettu käyttöön, saataville tulevat lisäksi `set_sock_tos` / `set_sock_ttl`, jotka kirjoittavat osoiteperheestä riippuen IPv4- tai IPv6-kentät.

### Datagrammien offload

`UdpAux` välimuistaa jokaisen Linuxin datagrammasoketin `UDP_SEGMENT`-tunnistustilan: `GSO_OFF` tarkoittaa, että ydin on hylännyt tai poistanut sen käytöstä, ja `GSO_STUCK` tarkoittaa, että neutraali nollaus epäonnistui ja ydin jakaa datagrammat tästä eteenpäin tunnistetun segmenttipituuden mukaisesti; molempia tiloja pidetään poistettuna käytöstä, ja `gso_max_seg` palauttaa niille vastaavasti arvon 1 ja `GSO_PROBE_SEG`. `set_gro` kytkkee vastaanottopuolen yhdistämisen, ja jos ydin ei toteuta tätä asetusta, aiempi toiminta säilyy.

### Järjestelmäkuulujen uudelleenyritys

`retry_eintr` toistaa sulkemiskutsun, kun paluuarvo on `EINTR`; `retry_eintr_size` käsittelee `isize`-arvoa palauttavat järjestelmäkuulut; muut virheet palautetaan heti `IoError`:na; `interrupted` ja `would_block` erottavat uudelleenyrityksen valmiudesta.

### Kuvauksen avustimet

`check_raw_fd` hylkää suljetut kuvaukset ennen ytimelle luovuttamista; `set_cloexec` merkitsee kuvauksen sulkemisvapautettavaksi.

### Tiedostokuvausten välitys

`uds_pass`-moduuli kapseloi `SCM_RIGHTS`-tiedostokuvausten välityksen: `CmsgPassBuf` tarjoaa sanaan kohdistetun ohjauspuskurin, ja yksittäinen viesti voi sisältää enintään rajapinnan `MAX_PASS_FD`-määrän tiedostokuvauksia. `validate_send_pass` ja `validate_recv_pass` tarkistavat ennen järjestelmäkutsua kuorman pituuden, käsittelytunnusluettelon ja vastaanottokapasiteetin; `fill_pass_cmsg` kirjoittaa `SCM_RIGHTS`-viestin `CmsgPassBuf`-puskuriin ilman toista rajatarkistusta, `extract_pass_fd_li` poimii tiedostokuvaukset ja merkitsee ne `FD_CLOEXEC`:llä Linuxin ulkopuolisilla alustoilla, ja jos vastaanotto katkeaa `MSG_CTRUNC`-leikkauksen tai asynkronisen peruutuksen (`close_pass_fd_li`) vuoksi, jo asennetut tiedostokuvaukset suljetaan O(1)-tilavaatimuksella ja ilman dynaamista allokointia.

### Heikkojen hookkien rekisteri

`AuxList` rekisteröi tyhjennyskoukut `Weak<dyn AuxDrain>` -tyypillä; `register` lisää ne, `take_live` päivittää elossa olevat koukut, `give_back` palauttaa ne, `reclaim_idle` poistaa kuolleita kohteita kapasiteetin mukaan, `has_idle_capacity` kertoo tapahtumakierrolle, tarvitaanko tyhjennystä, ja `wake_li` suorittaa palautuskutsun käytön päätyttyä.

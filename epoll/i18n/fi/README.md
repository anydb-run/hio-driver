# hio_epoll

hio-runtimejärjestelmän Linux-valmiustilataksan toteutus. Yhden `epoll`-kuvausmerkin avulla se toteuttaa yksiydintä tapahtelakiertoa ja tarjoaa kielien välistä herätystä, topologian ja kellon, sokettivalmiushallintaa, TCP:ttä, UDP:tä, Unix-domain-soketteja, tiedostotoimintoja, signaalikuuntelua ja `sendfile`-lähetyksen.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) -kotelua voidaan käyttää suoraan, tai automaattitilassa se voi siirtyä tähän koteloon, jos ydin ei tue `io_uring`-ominaisuutta (esim. versio alle 5.1) tai kontin käyttöoikeudet ovat rajoitetut. Molemmat jakavat saman julkisten tyyppien joukon ja [hio_trait](https://docs.rs/hio_trait) -ajurisopimuksen; ylemmän tason protokollat eivät tarvitse tietää taustajärjestelmästä.

`epoll` ei voi ajaa tavallisia tiedostoja; levyn tiedostoihin liittyvät kutsut luovutetaan tarpeessa käynnistyväksi jaetulle levyketjulle, ja valmiistapahtumat palaavat tapahtelakiertoon herätyksen myötä.

## Ydinominaisuudet

- Yksittäisen kuvausmerkin tapahtelakierto: `epoll_create1` luo kierroksen, `epoll_pwait2` poimii valmiudet nanosekunnin aikakatkaisulla (vanhemmat ytimet palautuvat kokonaiseksi millisekunniksi pyöristettyyn `epoll_wait`iin), enintään 128 tapahtumaa kierrosta kohti, varattomien palautuksen jälkeen varataan 32 paikkaa.
- Reunatapahtuma: sokeetin omaksumisessa rekisteröidään kerran `EPOLLIN | EPOLLET | EPOLLRDHUP`-lukukiinnostus, ja lukupuolen reunatapahtumat ilmoittavat vain todelliset tilasiirtymät. `EPOLLET` vaikuttaa rekisteröinnin kohdan perusteella eikä tapahtumabitin perusteella, joten myös kirjoitustiokin `EPOLLOUT` on reunatapahtuma: se liitetään samaan rekisteröintiin kirjoittajan ensimmäisen pysähtymisen yhteydessä ja pysyy siinä, ja sen jälkeen jokaisesta `EAGAIN`-virheestä ydin ilmoittaa uuden kirjoitettavuusreunan; vakaa pysähtyminen ei enää tuota `EPOLL_CTL_MOD`-kutsua. Jokaiselle sokeetille tallennetaan ytimessä jo rekisteröidyt kiinnostusmoodit, ja rekisteröintiä muutetaan vain ensiasennuksessa. Muutose virhe tyhjentää välimuistin valmiusbitit ja siirtää virheen seuraavaan odotukseen; sitä ei koskaan käsitellä valmiustilana.
- Lukupinnan valmiuscache-ovitus: kun yksittäinen luku on lyhyempi kuin puskurin kapasiteetti, se osoittaa sokin tyhjennetyksi, ja `RD_READY` / `RD_ASSUMED` tyhjennetään heti; seuraava vastaanotto pysähtyy `epoll_pwait2`:hin; kun koko ikkuna luetaan, cachebitit säilytetään, laakeripohjainen ydin ei raportoi samaa luettavissa-tilaa uudelleen, ja cachebitit mahdollistavat seuraavan vastaanoton siirtymisen suoraan ytimeen pysyvän pysähdytykseen. Nollatulos (kumppanin puolisulkeminen) säilyttää myös cachebitit, ja myöhemmät luet palauttavat suoraan 0:n. Moduulin dokumentaatiossa mainitaan tämä "tyhjennä `EAGAIN`:iin tai säilytä täysi ikkuna" invarianti.
- Valmiusvälimuisti ja sukupolvitarkistus: kahva kietoo jaetun moottorin [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock`-rakenteen ja pitää suoraan `Rc<SockReady>`-viittausta; kuumalla polulla lukee välimuistin bittiä ilman ajurin lainaamista tai taulutarkistusta; `SockReadyTable` tarkistaa jokaiselle kohdalle `ReadyKey`-sukupolven, joten myöhässä saapuvat ydintapahtumat eivät osu vapautettuihin tai uudelleenkäytettyihin kohtiin.
- Puolisulkeminen ja vanhentuneiden virheiden eristys: `EPOLLRDHUP` kirjataan `RD_EOF`:ksi, mikä kertoo vain kumppanin kirjoituspinnan sulkemisesta, ei herätä kirjoitusodottajia; `WouldBlock` tyhjentää cachebitit ja vanhentuneet `RD_ERR`:t, edelleen olemassa olevat virheet raportoidaan seuraavalla `EPOLLERR`:llä.
- Signaalittomuus: `send`-polku käyttää johdonmukaisesti `MSG_NOSIGNAL`:ia, kumppanin reset palautuu virheenä, ei synny `SIGPIPE`:tä.
- Sokettien kiirekierto: kun `DriverCfg.net_busy_poll_us` on nollasta poikkeava, adoptoidut soketit (myös `sock_from_std_tcp` / `sock_from_std_udp`) asettavat `SO_BUSY_POLL`:in kerralla, ja `SO_INCOMING_CPU`:n kutsuvaiheen kierron mukaan, jotta verkkopino pitää sokin vastaanottopehmosisäyksen samalla ytimellä. Jos ydin ei tue tai hylkää jokaista valintaa, vain oletuspehmosisäyspolku säilytetään, adoptio onnistuu silti.
- Kielenvälinen herätys: `EpollWake` koostuu `eventfd`:stä ja jaetusta `AwakeFlag`:sta. Kohdekierto pyöriessä asetetaan vain lippu; laskuri kirjoitetaan vasta kun kohde on nukkumaan; kierroksen sulkemisen jälkeen herätys on tyhjätoiminto.
- Siisti kierros ilman lainauksia: signaaliaktivoinnin tila cacheataan `EpollDriver`:ssä; ilman kuuntelijoita koko kierroksen signaalitilan lainaus ohitetaan; neljä kierven lokaalivapautusjonoa tarkistetaan ensin tyhjyyden, tyhjässä kierroksessa ei tehdä heikkoa viittaustasoa eikä jonon lainausta.
- Polvinäyttöpaikkien uudelleenkäyttö: hakemistojen / prosessien / raakakuvausten kuuntelut ja liitännäiskuituuden kuuntelun paikat ylläpidetään [hio_slab](https://docs.rs/hio_slab) `GenSlab`:issa, O(1)-sijoitus indeksi- ja polvinäyttöjen perusteella, viivyttelyytymet eivät osu vapautettuihin tai uudelleenkäytettymiin paikkoihin.
- Jaettu kuuntelun pysyvä rekisteröinti: ajurin oma hakemistokuuntelu jakaa yhden `inotify`-kuvakkeen; se rekisteröidään kerran ensimmäisellä käyttökerralla, minkä jälkeen vain kertaluontoista kiinnostusta uudelleenasehdutaan, ja odotuksen päätyttyä ei lisätä tai poisteta ydinrekisteröintejä. Ulkoinen `LinuxDirWatch` rekisteröi jokaisella odotuskerralla oman kuvakkeensa omalle kohdalleen, ja sulkeminen vapauttaa kuvakkeen mukana; jokaisella rinnakkaisella polulla on oma waker-objekti. Viivästetty vapautusjono kantaa kuvakkeen omistajuuden, joten myöhässä saapuvat poistamiset eivät vahingossa poista samaa numeroa käyttävää uutta rekisteröintiä.
- Jaetun pohjan uudelleenkäyttö: [hio_posix](https://docs.rs/hio_posix) tarjoaa tiedostoketjun ja sokettien avustajat, [hio_linux_sys](https://docs.rs/hio_linux_sys) tarjoaa topologian, kellon, signaalimoottorin, koodihakemistotarkistuksen, prosessiluomisen, jaetun muistin, tiedostoseurannan ja raakakuvausten kiertelyn, molemmat Linux-takanat jakavat samaa toteutusta.
- Ydinsisäinen nollakopiointi: kun `fs` ja `tcp` ovat molemmat käytössä, toteutetaan `SendFileHost`, joka siirtää tiedostovälin virtaussokeettiin `libc::sendfile`-kutsulla; yhden kutsun enimmäismäärä määräytyy kyseisen koukun `TRANSFER_MAX`-arvosta (1 MiB). Ennen kutakin lohkoa tarkistetaan välimuistin kirjoitettavuus, ja pysähdään vasta jos ei ole valmista; lähetyspuskurin täyttyessä seuraava kirjoitusvalmiuskierros jatkaa siirtoa.
- Synkroninen tuhoaminen: `EpollSock`:n `Drop` purkee kiinnikkeet, palauttaa paikan, sulkee kuvausmerkin ja herättyy pysähtyneet tehtävä kutsuvaiheessa; `EpollFile` jakaa kuvausmerkin `Rc<OwnedFd>`:llä, käynnissä olevat operaatiot pitävät kloonin, viimeinen haltija sulkee. Ylempi taso hylkää käsitteet suoraan oletusarvoisilla `sock_drop` / `file_drop`-toimilla, vapautus ei alusta tehtäviä.
- Ortogonaaliset ominaisuusleikkaukset: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – kukin on portittu, ja vastaavat primitiivit tuodaan tarvittaessa; ei-Linux-kohdetta varten käännös onnistuu silti.

## Ominaisuusovitus

- Oletusarvoisesti tyhjät ominaisuudet: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (aktivoi myös `hio_posix/net`, `hio_reactor/net` ja `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, sokeetin valmiustila sekä `NetDriver` / `NetStdDriver`
- `tcp` (aktivoi myös `net`, `hio_posix/tcp` ja `hio_reactor/tcp`): `TcpDriver`-toteutus, vektorisat I/O, hallittu vastaanotto mukautuvan kokoluokan mukaisten lohkovuokrausten avulla
- `udp` (aktivoi myös `net`, `hio_posix/udp` ja `hio_reactor/udp`): `UdpDriver`-toteutus, eräsato I/O, ECN-lähetys ja -vastaanotto sekä lohkoitettu lähetys
- `uds` (aktivoi myös `net`, `hio_posix/uds` ja `hio_reactor/uds`): `UdsDriver`-toteutus, polku- ja abstraktin nimetilan sokeetit
- `fs` (aktivoi myös `hio_posix/fs`, `hio_linux_sys/fs` ja `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver` sekä jaettu [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) -moottori
- `ktls` (aktivoi myös `hio_linux_sys/ktls`): kun `tcp` on myös käytössä, `EpollSock` toteuttaa `AsKtlsFd`-rajapinnan; `ktls_supported` ilmoittaa kartoituksen tuloksen; `install_ktls` asentaa lähetys- ja vastaanottoavaimet `install_ktls_stream`-kutsun kautta
- `signal` (aktivoi myös `hio_posix/signal` ja `hio_linux_sys/signal`): `SignalDriver`; signaalikahva on `hio_linux_sys`-moduulin `LinuxSignal`
- `shm` (aktivoi myös `hio_linux_sys/shm`): `ShmDriver` ja `EpollShm`
- `proc` (aktivoi myös `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` ja `proc_kill`
- `tty` (aktivoi myös `hio_posix/tty`): `TtyDriver` ja `EpollRawGuard`
- `watch` (aktivoi myös `hio_linux_sys/watch`): `WatchDriver`, hakemistokuuntelu, prosessin lopputilauksen odotus, alkuperäiskuvakkeen odotus sekä kiinnitystaulukon kuuntelu `EpollMountWatch`

Kun `fs` ja `tcp` ovat molemmat käytössä, `EpollDriver` toteuttaa lisäksi `SendFileHost`- ja `SendFileDriver`-rajapinnat.

## Tiedostoasettelu

- `src/lib.rs`: moduulien organisaatio, ominaisuusovitus ja crate-juurien julkiset eksportit.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll`-tapahtelakierto, yhteinen valmiustila `ReactorInner`, apurityhjennys ja `hio_slab::DeferQueue`:n viivästetty joukko (kirjoituskiinnostuksen muutokset, sokettien/kuuntelijoiden vapauttaminen).
- `src/wake.rs`: `eventfd`- ja `AwakeFlag`-perusteinen `EpollWake`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost`-toteutus, `NetDriver` / `NetStdDriver` jaetun moottorin puolelle, sekä lukupinnan valmiuscache-ovitus (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver`-siirto ja `StreamVecHost`:n `MSG_NOSIGNAL`-hajautuslähetykset.
- `src/udp.rs`: `UdpDriver`-siirto ja `UdpBatchHost`:n paketti-paketti palautus.
- `src/uds.rs`: `UdsDriver`-siirto; polku ja abstraktinimiavaruus koodataan jaetussa moottorissa.
- `src/fs.rs`: opakiin `EpollFile`-käsite, `FsBlockHost`-linkki ja `FsDriver`-siirto; yleiset operaatiot tarjotaan `hio_fsblock::op`:issa.
- `src/fs_ext.rs`: `FsExtDriver`, hajautettu/kerätty luku/kirjoitus, välilukot, linkit ja aikaleimat.
- `src/fs_bulk.rs`: hio_linux_sys:n erähakemistotarkistus ja levytietokysely luovutetaan levyketjulle suoritettavaksi.
- `src/signal.rs`: `SignalDriver`, yhdistää hio_linux_sys:n prosessin tason signaalirekisterin.
- `src/watch.rs`: `WatchDriver` ja `GenSlab`-pohjainen token-paikkataulu; hakemistot, prosessien lopputapahtumat ja raakakuvausten odotus.
- `src/mount.rs`: Mount-taulukko kuuntelee `EpollMountWatch`-tapahtumia ja käyttää `GenSlab`-pohjaista mount-lohkotaulukkoa; samalla kuuntelijalla olevat useat monilähetysodotukset rekisteröivät kukin oman `hio_slab::wait::WaitSet`-olionsa. Peruutuksessa vain oma odotus poistetaan, ja tapahtuman saapuessa kaikki elossa olevat odotukset herätetään.
- `src/proc.rs`: `ProcSpawnDriver`, linkkaa hio_linux_sys:n prosessiluontototeutuksen.
- `src/shm.rs`: `ShmDriver` ja `EpollShm`.
- `src/splice.rs`: `SendFileHost`-toteutus; yhden kutsun enimmäismäärä 1 MiB ja yksi `libc::sendfile`-kutsu. `SendFileDriver` siirtää pyynnön jaetulle runkolle `send_file_range`; uudelleenyrittäminen ja backoff hoidetaan `hio_reactor`-moduulissa.
- `src/net_ext.rs`: `NetExtDriver`:n sokettisäädöt ja natiivikäsittelyiden eksportti.
- `src/uds_pass.rs`: monikuvausmentäys, `MAX_PASS_FD` ja lähetys/vastausavustajat tulevat jaetusta moottorista.
- `src/tty.rs`: terminaalin raakamoodi ja kokojen luku/kirjoitus.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` ja `epoll.rs` kattavat valmiusportit, paikkataulun ja viivästetyn jonon; integraatiotestit sijaitsevat `tests/`-juuressa.
- Topologia ja kello tarjotaan hio_linux_sys:stä, tämä crate ei uudelleeneksportoi niitä.

## Käyttö ja liitin

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Muita kiertoja voi kloona EpollWake ja kutsua wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Perusajastaja ja kielenvälinen herätys

- `EpollPlatform` toteuttaa `Platform`: `probe_topo` palauttaa hio_linux_sys:n `LinuxTopo`:n, `new_driver` luo tämän kierron kiinnitetyksi `Rc<EpollDriver>`:ksi ja kielenvälisesti kloonoitavaksi `EpollWake`:ksi. `EpollDriver::new` on yksityinen, konstruktio kulkee aina tätä kautta.
- `EpollDriver` toteuttaa `IoDriver`: `flush_submit` (valmiusmallissa ei ole lähetysjonoa, palauttaa tämän kierroksen lukittuna olevat signaalien lähetysluvut), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (palauttaa `epoll`-kuvausmerkin) ja `local_wake`.
- `EpollDriver::cfg()` palauttaa voimaan tulevan `DriverCfg`-asetuksen: ennen luomista parametrit validoidaan, `SqPoll`, `IoPoll` ja `napi` yhdenmukaistetaan keskeytysodotukseksi, sockelettien kiireispyöritysbudjetti ja `setup_tier` säilytetään ennallaan; `register_aux_drain` rekisteröi heikon viittauksen perusteen toimivaan apu-tyhjennyshookiin; kun `fs` otetaan käyttöön, `fs_pool_started` ja `fs_pool` ilmoittavat vastaavasti tämän kierron levyresurssialueen valmiudesta ja käynnistävät sen.
- `EpollWake` toteuttaa `RemoteWake`, `wake` voidaan kutsua mistä kierrosta tahansa. Käsite luodaan `new_driver`:ssä, kloonit jakavat saman `eventfd`:n; kierroksen sulkemisen jälkeen kutsu on tyhjätoiminto.
- `hio_posix::aux::AuxDrain::drain` palauttaa tämän kierroksen käsiteltyjen kirjojen lukumäärän. `submit_wait` tyhjentää rekisteröidyt lähteet kerran ennen nukkumista ja kerran paluun jälkeen, kierron kierron kirjoittamat kirjot eivät vaadi ajastinta.

### Topologia ja kello

- hio_linux_sys:n `LinuxTopo` toteuttaa `Topology`:n, lukee käytettävissä olevat loogiset CPU:t ja tarjoaa `pin_current`, `pin_verify` kiinnityksen.
- hio_linux_sys:n `LinuxClock` toteuttaa `Clock`:n, `now_ns` lukee monotonikellon; `mono_now_ns` palauttaa saman kellon nanosekunnin aikaleiman.
- `platform::IS_NATIVE` osoittaa, onko nykyinen kompioituutus Linux-alustalle.

### Soketit ja puskurit

Vaatii `net`-ominaisuuden aktivoitumisen.

- `UnboundSock` kapseloi kuvausmerkin joka ei ole vielä kierron omistama, toteuttaa `AsRawFd` ja `AsFd`, `domain` ja `sock_type` näyttää protokollaperheen ja tyypin, ja siirtyy arvoittain kohteytimelle.
- `EpollSock` on kierron adoptoima soketti, tarjoaa `raw_fd`, `domain`, `sock_type` ja `AsRawFd`. Tätä tyyppiä ei voi siirtää kierron välillä; sulkemisen jälkeen `raw_fd` palauttaa `-1`.
- `EpollBufPool` ja `EpollManagedBuf` ovat [hio_buf](https://docs.rs/hio_buf) -kirjastossa `ManagedBufPool`in ja `ManagedBuf`in tyyppialiaseet, ja ne jakavat saman toteutuksen muiden backendien kanssa.
- `EpollDriver` toteuttaa `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` ja oletus `sock_drop`; toteuttaa myös `NetStdDriver`, tarjoaa `sock_from_std_tcp` ja `sock_from_std_udp`.
- Uudet deskriptorit asetetaan yhtenäisesti ei-blockaaviksi ja `FD_CLOEXEC`:llä, ja `SockCfg`:n perusteella sovelletaan valintoja kuten osoitteen uudelleenkäyttö, lähetyksen ja vastaanoton bufferointi sekä `IPV6_V6ONLY`.

### TCP ja tiedoston lähetykset

Vaatii `tcp`-ominaisuuden aktivoitumisen.

- `EpollDriver` toteuttaa `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`.
- `tcp_connect_with` suorittaa tavallisen yhteyden ja lähettää sitten ensimmäisen paketin; asynkroninen yhteys käyttää kirjoitettavuusvalmiutta signaalina, ja `SO_ERROR` erottaa onnistumisen ja hylkäyksen.
- `tcp_recv_managed` hyväksyy vain ytimen toimittaman lukuvalmiuden, jokaiselle soketille 3 bitin itsenäisesti soviteltu kokoluokka (K1/K2/K4/K16/K64, alkuluku K4) vuokranuttiin puskurin lohko: kun lohkot täytetään kokonaan, siirrytään ylemmäs luokkaan, peräkkäisten lyhyiden lukujen jälkeen alaspäin, `EAGAIN` pitää luokan. Kuumapolku ei enää kutsu `FIONREAD`:iä eikä `MSG_PEEK` vanhentuneiden laakerien uudelleentarkistusta; `FIONREAD` säilytetään vain `NetExtDriver::sock_fionread`-julkisena kyvykkyyskyselynä.
- Vektorivastaukset käyttävät `readv`:tä, vektori-lähetykset `MSG_NOSIGNAL`:iä sisältävää `sendmsg`:ä, enintään 16 `iovec`-alkiota pinoon, ylittyessä siirrettyä varastoon ja `UIO_MAXIOV`:n rajattua. `tcp_send_zc` ei `epoll`:issa ole nollakopiointipolkua, sama kuin `tcp_send`.
- Kun `fs` ja `tcp` otetaan käyttöön samanaikaisesti, `SendFileDriver::send_file_raw` luovuttaa tiedostoalueen jaetulle runkotoiminnolle `send_file_range`. Tarkistukset, kirjoitettavuusbitin takaisinkytkentä ja virheiden luokittelu tapahtuvat hio_reactorissa; tämä crate suorittaa vain yhden `sendfile`-kutsun. Nollapituus palauttaa `Ok(0)` ennen leikkausta, ja `sendfile` tulkitsee sen tarkoittavan tiedoston loppuun lähettämistä. Pituus rajataan `i64`:n edustaman alueen mukaan, ja siirtymän ylitys aiheuttaa virheen vain, jos pituus on suurempi kuin nolla.
- Kun `ktls` on käytössä, `EpollSock`-olion `AsKtlsFd`-toteutus ilmoittaa `ktls_supported`-ominaisuuden avulla `probe_kernel_tls`-toiminnon välimuistissa tallennetun tuloksen. `install_ktls` hylkää `install_ktls_stream`-funktion kautta kaikki ei-suoratoimiset tunnukset ja asentaa sen jälkeen lähetys- ja vastaanottoavaimet. `EpollDriver`-olion kykybit `ktls` on `all(tcp, ktls)`; jos `ktls` ei ole käytössä, arvo on false.

### UDP-lähetys

Vaatii `udp`-ominaisuuden aktivoitumisen.

- `EpollDriver` toteuttaa `UdpDriver`:n: synkroninen konfigurointi `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asynkroninen lähetys ja vastaanotto `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; ei-estävä pikapolku `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Yhden erän yläraa määrää erän kapasiteetti. Erän vastaanotossa ja lähetyksessä pyritään suorittamaan koko erä yhdellä `recvmmsg`- tai `sendmmsg`-kutsulla; jos ydin ei tue toimintoja, palataan paketti kerrallaan suoritettaviin `recvmsg`- ja `sendmsg`-kutsuihin.
- `set_gro` asettaa `UDP_GRO`:n; `gso_max_seg` testaa yhdellä kerralla `UDP_SEGMENT`-tuen ja palauttaa kuorman enimmäisrajan osoiteperheen mukaan (IPv4: 65507, IPv6: 65487). Jos testaus tai nollaaminen epäonnistuu, palautetaan arvo 1. `udp_send_gso` yhdistää segmentit yhdeksi `sendmsg`-kutsuksi, jossa käytetään `UDP_SEGMENT`-ominaisuutta; segmenttien lukumäärää rajoittaa segmenttikapasiteetti.
- Yhdistetyn sokin kohde-osoite tarkistetaan adoptiolla ja `udp_connect`:illa cacheatun kumppanin perusteella; erälähetys ei kutsu `getpeername`:tä erää kohti; kohdeosoitteen ei-osuma hylätään silti `EISCONN`:llä.

### Unix-domain-soketit

Vaatii `uds`-ominaisuuden aktivoitumisen.

- `EpollDriver` toteuttaa `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ja `uds_shutdown`, tukee tiedostojärjestelmäpolkuja ja abstrakteja nimiä, joiden ensimmäinen merkki on NUL.
- Kun `uds_bind` kohdataa `EADDRINUSE`:n, se tutkii ensin polun; vain vanhentuneet sisäänpäin suuntautuneet esineet, jotka ovat edelleen sokettitiedostoja ja hylkäävät yhteydet, poistetaan ja toistetaan; aktiiviset kuuntelijat ja tavalliset tiedostot jätetään koskematta.

### Tiedostotoiminnot

Vaatii `fs`-ominaisuuden aktivoitumisen.

- `EpollFile` tarjoaa `raw_fd`:n, `AsRawFd`:n ja `Debug`:n. Sulkemisen jälkeen `raw_fd` palauttaa `-1`.
- `EpollDriver` toteuttaa `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, oletus `file_drop` sekä `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` ja `fs_read_dir`.
- `file_open` tukee `O_DIRECT`:iä ja cachetta sammutuksen ohjeita; osoitetut luvut ja kirjoitukset käyttävät `pread`:iä ja `pwrite`:tä eivätkä siirrä jaettua tiedostokursoria; `file_sync`:n `SyncMode::Data` ja `Barrier` kulkevat `fdatasync`:n kautta, `Full` `fsync`:n kautta.
- `EpollDriver` toteuttaa `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` ja `fs_set_time`.

### Signaalit

Vaatii `signal`-ominaisuuden aktivoitumisen.

- `EpollDriver` toteuttaa `SignalDriver`:n, `Cap::signal` on `POSIX_SUPPORTED` ja tarjoaa `signal_open`:n, `signal_next`:n ja `signal_close`:n; signaalin käsite on `hio_linux_sys::signal::LinuxSignal`, joka jakaa saman prosessin tason signaalirekisteröinnin ja käsittelijän `io_uring`-takaosien kanssa.
- Signaaliaktivoinnin tila cacheataan ajastajassa; `signal_open` asettaa tosiarvon, `signal_close` ja kierroksen sulkeminen päivittävät todellisen tilan mukaan; kierrokset ilman kuuntelijoita eivät lainaa signaalitilaa.

### Monialustakompilaatio

Ei-Linux-tavoitteissa crate:n runko on tyhjä; ajastajat, verkkotyypit, tiedostotyypit ja signaalityyppit eivät ole olemassa. Ylempi työtila voi näin suorittaa monialustakompilaation ja tarkistuksen macOS-, Windows- ja muissa ympäristöissä.

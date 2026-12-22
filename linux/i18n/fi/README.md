# hio_linux

hio:n Linux-tausta ajonaikaiselle, joka tarjoaa sekä `io_uring`-perusteen suorituskeskeisen tapahtusilmukan että `epoll`-perusteen valmiuspohjaisen tapahtusilmukan. Yhden ydinmoodin suorituslenkille tarjotaan topologian tunnistus, lankojen välinen herättäminen, kiinnitetty tiedostolokero, TCP, ydin-TLS, UDP:n erätoiminto ja segmenttien aggregointi, Unix-domain-pistorasiat sekä tiedostojen asynkroniset primitiivit.

Julkaisu valitsee taustan automaattisesti ajoympäristön mukaan: uusi ydin käyttää `io_uring`iä, vanha ydin tai rajoitettu konttori palauttaa `epoll`:iin. Molemmat silmukat jakavat samat julkiset tyypit; `LinuxDriver` ja kaikki kahvat ovat käännösajankoodissa taustojen luetelmia, joten protokollataso ei tarvitse tietää, mikä toteutus on käytössä.

Suorituskeskeinen ydinpyyntö pitää puuressa puskurit ja kuvauksen tilan palautuessa asti, ja tavallinen järjestelmälanga ei kuulu mihinkään rengas. `hio_linux` kiinnittää rengasinstanssin, käynnissä olevat lokerot ja puskuripoolin yhteen työydinelle ja jakaa lankojen välillä ainoastaan herätyskahvasen `LinuxWake`; herättäminen käyttää etusijassa jaettua atomista herätysmerkkiä, ja saman prosessin työydin voi välittää suoritustapahtumia suoraan viestirenkaan kautta.

## Keskeiset ominaisuudet

- Kaksoistaustan automaattinen sopeutuminen: `LinuxBackend` erottaa automaattisen, pakotetun `io_uring`:n ja pakotetun `epoll`:n; automaattinen tila tallentaa tunnistustuloksen prosessin tasoisella kolmen tilan välimuistiin (tuntematon, käytettävissä, käytettämätön). Tuntemattoman tilan tapauksessa ensin katsotaan `io_uring_disabled`, sitten luodaan rengas todella: onnistuminen merkitään käytettäväksi, kyvyn hylkäys merkitään käytettämättömäksi; käytettävissä-tilassa rengas luodaan suoraan, ja jos se kielletään ajonaikana, se merkitään käytettämättömäksi; käytettämättömässä tilassa siirrytään suoraan `epoll`:iin. Ohimenevä resurssipuute palauttaa vain, muuttamatta välimuistia.
- Hylkäys virheessä: jos `io_uring_setup` palauttaa `ENOSYS`, `EPERM`, `EACCES` tai `EINVAL`, se merkitään pysyvästi käytettämättömäksi ja siirrytään `epoll`:iin; `io_uring_disabled=2` -järjestelmässä ei suoriteta tunnistusta. Ohimenevän resurssipuetten lisäkkeet välitetään yläpäähän sellaisenaan eikä niitä tallenneta välimuistiin.
- Kahvojen taustojen välinen välitön virhe: jos `epoll`-silmukan pistorasia tai tiedosto annetaan `io_uring`-ajajalle, palautetaan `InvalidInput`, eikä kosketa kyseisen silmukan kuulumattomia kuvaajia.
- Ydintalirajapinta ilman käyttörakenteita: lähetysjono-erät, valmiistapahtuman erät ja jaettu rengaskirjasto kartoitetaan ydin-ABI:lle tavulta toiselle, validoidaan käännösaikaisilla koko- ja siirtymäassertioilla, ilman kolmannen osapuolen käyttörakenteita.
- Vaiheittain etenevä toiminnallisuusneuvottelu: rengasaloitus palauttaa `EINVAL`-merkin ydintason tukitason mukaan, toimintokoodien havaitseminen ja renkakuvausten rekisteröinti aktivoitavat parhaansa mukaan ja palautuvat yleistään polusta puuttuessa.
- Sekaherätys väreiden välillä: `LinuxWake` sisältää valmiuserän, `eventfd`-tunnuksen ja kohderengas kuvauksen; jos kohdeväre on valvova, järjestelmäpyyntöä ei käynnistetä, ja työväreiden välisessä yhteydessä viestirenkaan `IORING_OP_MSG_RING` käsittämätön toimitus on ensisijainen, tavallisille liikännöille palautetaan `eventfd`.
- Asynkronin perumisen ja orvottuneen palauttaminen: `OpFuture` siirtää puskuomistajuuden lohkokontekstiin, kun kulkeva tila hylätään, ja jonottaa asynkronin perumisen; ydintason viivästynyt palautus vapauttaa puskureiden, puskurengas lainalohkojen tai uusien vastaanotettujen kuvausten.
- Yksittäinen lähettys ja odotus: herätyspollinointi ja väliaikainen lähetys siirtyvät ydinteen samalla `submit_and_wait(1, ...)`-kutsulla, jolloin odotuskierros ei enää maksa erillistä järjestelmäkutsua lähtöön.
- Väliaikapuskien uudelleenkäyttö: lyhytpolun avaukset ja pienet hajautuskoot jakavat kuljettimen sisäinen `ScratchPool`; polkupuskut ja `iovec`-taulukot uudelleenkäytetään kierros kerrallaan, ja irtiotto valvotaan säilytysrajan mukaan.
- Yksittäinen slot-haku: valmiutustapahtumat käyttävät yhtä `get_checked_mut`-kutsua sukupolven validointiin ja slotin varaukseen samassa yhteydessä; vapautetut tai vanhentuneet valmiutukset hylätään suoraan ilman toista taulukkohakua.
- Synkroninen purkaminen: `LinuxFile` ja `LinuxSock` jakavat yhden `Rc<OwnedFd>`-kappaleen; meneillään olevat operaatiot pitävät kukin kloonin; `Drop` vapautaa kutsuväylällä peruutusturvallisesti oletus-`file_drop` / `sock_drop`-polun kautta ilman tehtäväjonottamista.
- Ehtomainen irtiotto: `has_dirty_reclaim` asetetaan toteen vain, kun slab-sivussa on palautettavia sivuja, palautushook on rekisteröity tai väliaikainen puskuri ylittää säilytysrajan; tyhjälle kierrosleikkaus voi siten lohkoa äärettömästi ilman tyhjäpyörimistä.
- Ristiintyvät ominaisuusviipaleet: `uring`, `poll` sekä `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` voidaan kääntää itsenäisesti; ei-Linux-tavoitteilla koodi kääntyy tyhjäksi kirjastoksi, jotta yläpäädyn työtila voi suorittaa alustojen väliset tarkistukset.
- Laitteistotutkinta ja ympäristön hahmottelu: yhteinen topologian hahmottelu lukee jokaisen sallitun CPU:n `cpu_capacity`-arvon samassa kierroksessa, ja snapshot antaa suoraan lopullisen Perf/Eff-luokituksen (`/sys/devices/cpu_atom/cpus`-lista ja `cpu_capacity`-rajat – jos kummastakaan ei ole tietoa, luokitus on Perf); `tune`-moduuli määrittää CPU-määrärahan tämän prosessin cgroup v2:n `cpu.max`:n (tai v1:n `cpu,cpuacct`-mountauksen `cpu.cfs_quota_us`:n) esivanhempien ketjusta sekä matalan teho -tilan ACPI-alustan tasosta tai pariston tilasta; `ProfileEnv` kokoaa hion ajonaikainen rakentaja, ja se kantaa vain perusyksikön koon ja esiasetukset – määräraha, matala teho ja topologian snapshot muunnetaan, kun `HardwareProfile` johdetaan. `probe_eff_cpu_li` antaa energiatehokkaiden ydین luettelon samassa tutkinnassa, `confine_eff_cpu` rajoittaa estävät työntekijät siihen joukkoon, `bind_local_numa` asettaa `MPOL_PREFERRED`-politiikan ensimmäiselle sallitun ydین NUMA-solmulle; topologian jo haltissaan oleva kutsuja käyttää `bind_local_numa_node`a suoraan solmun määrittelyyn; jos ydintuote ei tue, oikeudet eivät riitä tai solmu on alueen ulkopuolella, palautetaan `false` ilman virhettä.
- Jaetut Linux-primitiivit: topologia, kello, signaalimoottori, eräkohtainen hakemistonskan, prosessin lohdotus, jaettu muisti, tiedoston valvonta ja ydin-TLS on toteutettu keskittämällä [hio_linux_sys](https://docs.rs/hio_linux_sys) -kirjastoon; tämä crate toimii vain sopimusten sitomisena ja uudelleenviitteenä.

## Toiminnallisuuden ohjaus

- Oletusominaisuudet (`uring`, `poll`): kaksitahtoinen backend valittavissa
- `uring` (myös `hio_uring`): `io_uring`-suorituskierto ja `hio_uring`:n alkuperäiset renkaan opcodet
- `poll` (myös `hio_epoll`): `epoll`-valmiuskierto
- `net` (myös `hio_posix/net`, molemmat backendit `net`): molempien backendien yhteiset `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`; `io_uring`:n kiinteä tiedoston slot-taulukko
- `tcp` (myös `net`, `hio_posix/tcp`, molemmat backendit `tcp`): `TcpDriver`; `io_uring`:n buferirenkaan hallinnassa oleva vastaanotto (mukaan lukien `ENOBUFS`-täydennys) ja `SEND_ZC`, `epoll`:n valmiusajoitettu lähetys ja vastaanotto
- `ktls` (myös `hio_linux_sys/ktls`): `SOL_TLS` / `TCP_ULP`-avaimen asennus; kun `tcp` on myös käytössä, `LinuxSock` toteuttaa `AsKtlsFd`:n; tämän ominaisuuden jälkeen `ktls_supported` raportoi tutkintatuloksen ja `install_ktls` asettaa lähetys- ja vastaanottoavaimet `install_ktls_stream`:n kautta
- `udp` (myös `net`, `hio_posix/udp`, molemmat backendit `udp`): `UdpDriver`, erälähetys/-vastaanotto, `set_ttl` / `dont_frag_ok` ja ei-estävä purkausreitti; `io_uring`:llä lisäksi GSO/GRO-segmentointi ja -aggregointi
- `uds` (myös `net`, `hio_posix/uds`, molemmat backendit `uds`): `UdsDriver`:n toteutus, `AF_UNIX`-polku ja abstraktien soketien asynkroninen yhteys, lähetys ja vastaanotto
- `fs` (myös `hio_posix/fs`, `hio_linux_sys/fs`, molemmat backendit `fs`): `LinuxFile`, `FsDriver`:n kohdennettu luku/kirjoitus, `O_DIRECT`, `fsync`/`fdatasync`, esivaraukset ja hakemistonhallinta
- `signal` (myös `hio_posix/signal`, `hio_linux_sys/signal`, molemmat backendit `signal`): `SignalDriver`, `LinuxSignal`; molemmat backendit käyttävät yhteistä `sigaction`-käsittelijää ja herätyskuvausasanan slotin
- `shm` (myös `hio_linux_sys/shm`, molemmat backendit `shm`): `ShmDriver` ja `LinuxShm`
- `proc` (myös `hio_linux_sys/proc`, molemmat backendit `proc`): `ProcSpawnDriver`, `proc_spawn` ja `proc_kill`
- `tty` (myös `hio_posix/tty`, molemmat backendit `tty`): `TtyDriver` ja `PosixRawGuard`
- `watch` (myös `hio_linux_sys/watch`, molemmat backendit `watch`): `WatchDriver`, hakemistoseuranta, prosessin lopputilan odotus, alkuperäisten kuvausasanien odotus sekä `LinuxMountWatch` / `LinuxMountWatchHandle`

Vähintään `uring` tai `poll` toinen tarvitaan, muuten Linux-tavoite käännös epäonnistuu. Kun sekä `fs` että `tcp` on käytössä, `LinuxDriver` toteuttaa lisäksi `SendFileDriver`:n: `io_uring` käyttää putkipoolin `splice`iä, `epoll` käyttää `sendfile`iä.

## Tiedostorakenne

Tämä crate sisältää ainoastaan taustan valinnan ja siirrettävän kahvatason; molempien tapahtusilmukoiden toteutukset sijaitsevat omien taustojen crateissa.

- `src/lib.rs`: moduulirakenne, toiminnallisuuden ohjaus ja krasin juuren julkiset vientiä.
- `src/tune.rs`: P/E-ytimen tyyppi ja energiatehokkaiden ytimien luettelo, cgroup CPU-kanto, matalan tehon tila ja NUMA-paikkaisen sitoutuksen tunnistus.
- `src/select/mod.rs`: `LinuxBackend`n valinta, kertatutkinta, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` ja erilaisten kaulustenumeraatioiden sopimuspohjainen uudelleenlähetys; `forward!`, `forward_pair!`, `forward_async_triple!` jne. deklaratiiviset makrot generoivat uudelleenlähetystoteutukset variaattikohtaisesti.
- `src/select/cache.rs`: prosessin tason `io_uring`-käytettävyyden kolmen tilan välimuisti (tuntematon, käytettävissä, ei käytettävissä), jokainen työydin jakaa saman tutkinnon tuloksen.
- `src/select/fut.rs`: future luovutetaan suoraan backendiin ilman coroutine-kietomusta, säästäen ylimääräisen pyyhälön ja toistuvan tilakoneen.
- `src/select/net.rs`: molempien backendien yhteiset `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` sekä `LinuxSock`:n `AsKtlsFd`-avaimen asennus.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Kunkin ajajan sopimus ohjataan nykyisen taustan mukaan joko `io_uring`- tai `epoll`:iin.
- Topologia, kellot, signaalimoottori, hakemistojen erilliskäynnistys, prosessien haarautuminen, jaettu muisti, tiedostojen valvonta ja ytimen TLS toteutetaan moduulilla hio_linux_sys; crate-juuri re-exportaa vain `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` sekä kTLS-liittymän.
- `io_uring`-suorituskeskeinen toteutus (ydin ABI, rengas, peruutus, herättäminen, pistorasiat, puskurirengas ja tiedostoprimitiivit) on [hio_uring](https://docs.rs/hio_uring) -kirjastossa.
- `epoll`-valmiuspohjainen toteutus on [hio_epoll](https://docs.rs/hio_epoll) -kirjastossa.
- `examples/wake_cancel.rs`: liikännän yli tapahtuva herätys, asynkronin tyhjätoperaatiot ja aikakatkaisun puskuomistajuuden palautuksen esimerkki.

## Käyttö ja rajapinta

Seuraava täysi toimiva esimerkki vastaa `examples/wake_cancel.rs`:

```rust
//! Yhden Linux-tapahtusilmukan yhdistetty herättäminen, asynkroninen tyhjätoiminto ja aikakatkaisun puskurin palautus.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// io_uring-silmukka.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Suoritusdemonstratio.
  pub fn run() -> io::Result<()> {
    // Raaka tyhjätoiminto ja aikakatkaiselokero ovat ainoastaan suorituskeskeisessä taustassa.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Tavallinen järjestelmälanga ei omista rengasta, joten se voi ainoastaan nostaa tapahtumalaskurin arvoa.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asynkroninen tyhjätoiminto suoritetaan saman silmukan kautta.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Aikakatkaisu pitää puskurin elossa ja palauttaa sen muuttumattomana ajon päätyttyä.
    let mut timeout = pin!(uring(&driver).timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Taustan valinta

- `LinuxBackend::Auto` tunnistaa oletuksena automaattisesti: ympäristömuuttuja `HIO_LINUX_BACKEND` ensin, sitten `/proc/sys/kernel/io_uring_disabled`:n lukeminen, ja lopuksi todellisen `io_uring_setup`:n suoritus; onnistuneesti luotu rengas otetaan suoraan käyttöön ilman erillistä tunnistusrenkaan luomista.
- `HIO_LINUX_BACKEND` hyväksyy arvot `auto`, `uring`, `io_uring`, `epoll` ja `poll`; muut arvot palauttavat `InvalidInput`:n.
- `LinuxDriver::with_backend` voi pakottaa taustan eksplisiittisesti; koodissa ei ole käännetty taustaa pyydetäessä palautetaan `Unsupported`.
- `LinuxDriver::backend` palauttaa käytössä olevan `IoUring`- tai `Epoll`-arvon.
- `LinuxPlatform::new_driver` on ekvivalentti `LinuxDriver::new`:lle ja käyttää automaattista tilaa.

### Perusdriveri ja väreiden välillä tapahtuva herätys

- `LinuxPlatform` toteuttaa `Platform`:in; `new_driver`-metodilla luodaan nykyisen liikännän yhteen kytkeytyneen `Rc<LinuxDriver>` sekä liikännän välillä siirrettävä `LinuxWake`.
- `LinuxDriver` toteuttaa `IoDriver`-rajapinnan (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) ja tarjoaa lisäksi `cfg`, `live_slot_cnt`, `as_uring` sekä `as_epoll`. Valmistumismenetelmät ja rengasobservaatiomenetelmät (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) kuuluvat tiettyyn silmukkaan ja ne kutsutaan hankkimalla `UringDriver` metodilla `as_uring()`.
- `LinuxWake` toteuttaa `RemoteWake`:n; `wake` on käytettävissä tavallisille lankojen, ja `wake_from_core` käyttää etusijassa viestirenkaan suoraa lähetystä, kun kutsuva langa omistaa ajajan ja molemmat päät ovat `io_uring`-taustalla, muuten palautetaan `eventfd`:iin.

### Topologian tunnistus ja kello

- `LinuxTopo` toteuttaa `Topology`:n; lukee järjestelmä-CPU:t, NUMA-solmut, hyperthreading-ryhmät ja cpuset/cgroup-rajoitukset sekä tarjoaa väreiden sitomisen.
- `LinuxClock` toteuttaa `Clock`:in; `mono_now_ns` palauttaa monotonisen nanosekunnin aikaleiman.
- `platform::IS_NATIVE` osoittaa, onko nykyinen käännös suunnattu Linux-alustalle.

### Yleiset pistorasiat ja kiinteät tiedostotaulut

Vaatii `net`-toiminnallisuuden.

- `UnboundSock` kapseloi pohjapistorasioiden kuvaajan, joka ei ole sitoutunut tiettyyn tapahtusilmukka (toteuttaa `AsRawFd`:n ja `AsFd`:n, `domain` / `sock_type` näyttää protokollaperheen ja tyypin), ja sen siirto määräydelle ydille tapahtuu `sock_adopt`in kautta.
- `LinuxSock` koostuu `io_uring`- tai `epoll`-muunnelmasta ja tarjoaa `raw_fd`, `domain`, `sock_type` ja `detach_fd`; `io_uring`-muunnelmassa on kiinnitetyn tiedostolokeron indeksi `fixed_idx`, joka poistuu automaattisesti omistuksen purkautuessa ja sulkee kuvaajan.
- `LinuxBufPool`, `LinuxManagedBuf` ja `LinuxManagedBufRaw` tarjoavat sivuareenojen hallitsemia vastaanottopuskureita, joista voidaan tarkkailla arvoja `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` ja `mapped_byte_cnt`. Niillä voidaan suorittaa `alloc`-kutsu vuokrataksensa suoraan yhden puskurin (palauttaa `IoResult`). Kun `tcp` on käytössä, `io_uring`-variantissa on lisäksi `pbuf_active`, `pbuf_inc` ja `enobuf_cnt`. Nämä kolme observointia palauttavat `epoll`-pohjaisissa puskureissa `None` (valmiustyyppisessä backendissa ei ole provided buffer ring -rengasta), kun taas valmistumispohjaiset puskurit palauttavat aina konkreettisen arvon. `epoll`-variantti vuokraa puskureita ytimen antamien bitti-ilmoitusten perusteella tarpeen mukaan.
- `LinuxDriver`:n molemmat taustat toteuttavat `NetDriver`:n (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, oletus `sock_drop`); kiinnitetyn tiedostotaulukon havainnointi (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) palauttaa nollan `epoll`:issa.

### TCP-siirto ja ydintason kryptaus

- Kun `tcp`-toiminnallisuus on auki, `LinuxDriver` toteuttaa `TcpDriver`:n, kattaa `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (tukee TFO-yhteyden luontoa), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`.
- Kun `tcp` ja `ktls` otetaan käyttöön samanaikaisesti, moduuli exportaa vakiot `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION` ja `TLS_CIPHER_*` sekä `TlsCryptoInfo`-sarjan rakenteet. `LinuxSock`-luokan `AsKtlsFd`-toteutus ilmoittaa `probe_kernel_tls`-kutsun välimuistituloksen ominaisuudella `ktls_supported`, ja `install_ktls` hylkää `install_ktls_stream`-metodin kautta kaikki ei-suoratoistotyyppiset tunnukset ennen lähetys- ja vastaanottoavainten syöttämistä.

### UDP-erittely ja segmentointiyhdistäminen

Vaatii `udp`-toiminnallisuuden.

- `LinuxDriver` toteuttaa `UdpDriver`-rajapinnan, joka sisältää synkronisen konfiguroinnin (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), epäsynkronisen yksittäispakettien sekä erien lähetys- ja vastaanotokäsittelyn (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) sekä ei-estävän nopean polun (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Yhden erän yläraja määräytyy erän kapasiteetin mukaan. GSO-yksittäispaketin kuormituksen yläraja supistuu protokollaperheen mukaan IPv4:n 65507 tavaan tai alkuperäisen IPv6:n 65487 tavaan (jos `gso_max_seg`-tunnistus epäonnistuu tai alennetaan, arvo palautetaan 1). Jos ydin ei tue `UDP_SEGMENT`-ominaisuutta tai ylitys aiheuttaa virheen, paketti jaetaan automaattisesti tai lähetys siirtyy `sendmmsg`-polulle.

### Unix-domain-pistorasiat

Vaatii `uds`-toiminnallisuuden.

- `LinuxDriver` toteuttaa `UdsDriver`:n, tarjoaa `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ja `uds_shutdown`; tukee polkua ja abstraktin tilaverron pistorasioita.

### Tiedosto-operaatiot ja nollakopion lähetys

- Kun `fs`-ominaisuus on käytössä, `LinuxFile` viitataan (jossa `raw_fd` ja `AsRawFd`), `LinuxDriver` toteuttaa `FsDriver`:n, `Cap::direct_io` on tosi, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring`:ssä `SyncMode::Data` ja `SyncMode::Barrier` käyttää `IORING_FSYNC_DATASYNC`iä, `epoll`:ssä vastaava `fdatasync`, `SyncMode::Full` käyttää `fsync`:iä), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, oletus `file_drop`, sekä `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Kun sekä `fs` että `tcp` on käytössä, `LinuxDriver` toteuttaa `SendFileDriver::send_file_raw`:n: `io_uring` välimuistii ydin sisäpariputket ja siirtää tiedoston alueen virtauspistorasiaan asynkronisesti `splice`illä, `epoll` käyttää `sendfile(2)`iä samanlaisen nollakopioisen lähetyksen suorittamiseen.
- `io_uring` tukee kiinnitettyjä puskureita: `register_buf_li` rekisteröi `IoSliceRaw`-luettelon `IORING_REGISTER_BUFFERS`iin, `file_read_fixed_at` ja `file_write_fixed_at` käyttää lokeroindexin perusteella `READ_FIXED` / `WRITE_FIXED`iä säästäen sivujen lukitus kulutuksen jokaiselta siirrolta; `unregister_buf_li` poistaa rekisteröinnin, ja ajajan purkautuessa ne poistetaan automaattisesti ennen renkaan sulkemista.
- `register_buf_li` on `unsafe`-menetelmä: rekisteröinnin aikana puskurin osoite ja pituus täytyy pysyä voimassa, niitä ei saa vapauttaa tai uudelleenallooida. `epoll`-taustassa ei ole kiinnitettyä puskuripöytää, rekisteröinti palauttaa `Unsupported`:in ja poisto on tyhjätoiminto.

### Ei-Linux-ristikäännökset

Ei-Linux-tavoitteilla ei viitata ajajiin, verkkotyyppien ja tiedostotyyppien, crate:n pääosa on tyhjä, jotta yläpäädyn työtila voi suorittaa alustojen väliset käännös ja tarkistukset macOS:llä, Windows:llä yms. ympäristöissä.

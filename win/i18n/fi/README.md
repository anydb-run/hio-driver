[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_win

hio-ajonaikaisen Windows-taustatoteutus MSVC-työkaluketjulle, toteutettu suoraan valmistumisporttien ja Windows 11:n `IoRing`:n päälle. Se tarjoaa yksiytimiselle suoritussilmukalle prosessoriryhmien topologian, säikeidenväliset herätykset sekä TCP-, UDP-, Unix-toimialueen soketti- ja tiedostoprimitiivit.

Windowsin valmistumisportit eivät erottele tapahtumatyyppejä, ja yhdellä odotuksella voidaan kerätä useita valmistumistietueita. `hio_win` luo jokaiselle silmukalle yksityisen portin, jonka rinnakkaisuusaste on 1, ja keskittää toimintojen lähetyksen, valmistuneiden keräyksen ja herätykset samaan säikeeseen. Kun loogisia prosessoreita on yli 64, affiniteetti koodataan prosessoriryhmien mukaan. Tiedostokerros ohjaa Windows 11:ssä `IoRing`:n valmistumistapahtumat `NtAssociateWaitCompletionPacket`-kutsun kautta samaan porttiin, ja vanhemmat ytimet sekä tukemattomat toiminnot palaavat Overlapped-toteutukseen.

## Keskeiset ominaisuudet

- Useat prosessoriryhmät: `WinTopo` lukee `GetLogicalProcessorInformationEx`-kutsulla prosessoriytimet, NUMA-solmut ja ryhmäaffiniteetin sekä suodattaa `GetProcessGroupAffinity`-kutsulla pois prosessorit, joita prosessi ei voi käyttää. CPU-tunniste koodataan muodossa `ryhmänumero << 6 | ryhmän sisäinen bitti`, ja sijoituksessa kutsutaan `SetThreadGroupAffinity`-funktiota.
- Ilman allokaatioita toimivat valmistumispaikat: jokainen meneillään oleva toiminto varaa 64 tavun kokoisen, välimuistirivin mukaan tasatun paikan, jonka ensimmäiset 32 tavua kattavat täsmälleen 64-bittisen `OVERLAPPED`-rakenteen. Ytimen palauttama osoite on paikan osoite, ja 4 KB:n sivujen kantaosoitevälimuisti selvittää sen takaisin paikaksi. Vieraat tai vanhentuneet osoitteet hylätään suoraan dereferoimatta niitä. Yksi `GetQueuedCompletionStatusEx`-kutsu kerää enintään 256 tietuetta.
- Herätys ilman järjestelmäkutsua: `WinWake` koordinoi lähettäjää ja kohdesilmukkaa jaetulla kolmitilaisella lipulla, jonka tilat ovat käynnissä, ilmoitettu ja jouten. Jos kohdesilmukka on käynnissä tai sillä on jo odottava ilmoitus, vain atomista lippua muutetaan. Vasta kun kohde on siirtynyt joutilaaksi, herätystietue lähetetään `PostQueuedCompletionStatus`-kutsulla.
- Laajennusosoittimien laiska selvitys: `AcceptEx`, `GetAcceptExSockaddrs`, `ConnectEx`, `TransmitFile`, `WSARecvMsg` ja `WSASendMsg` kysellään kerran kutakin osoiteperhettä kohden kussakin silmukassa, ja tulos tallennetaan välimuistiin. Myös epäonnistuminen tallennetaan. Alustuksessa osoiteperheet kartoitetaan `XP1_IFS_HANDLES`-arvolla. Jos ne ovat tuettuja, asetetaan `FILE_SKIP_COMPLETION_PORT_ON_SUCCESS` ja `FILE_SKIP_SET_EVENT_ON_HANDLE`, jolloin synkronisesti valmistuvista toiminnoista ei enää lähetetä tietueita.
- Hallittu vastaanotto: `tcp_recv_managed` odottaa ensin luettavuutta nollatavuisella `WSARecv`-kutsulla varaamatta puskuria. Sen jälkeen se lukee luettavissa olevien tavujen määrän `FIONREAD`-kutsulla, lainaa vihjeen perusteella lähimmän kokoluokan puskurin ja lukee tiedot siihen kerralla.
- UDP-segmentointi ja -yhdistely: `UDP_SEND_MSG_SIZE` tarjoaa lähetyspuolen segmentoinnin (USO), enintään 512 segmenttiä kerralla. IPv4-hyötykuorman enimmäiskoko on 65 507 tavua ja IPv6-hyötykuorman 65 487 tavua. `UDP_RECV_MAX_COALESCED_SIZE` ottaa käyttöön vastaanottopuolen yhdistelyn (URO), ja `UDP_COALESCED_INFO` sekä liikenneluokka puretaan `WSAMSG`-ohjauspuskurista rajat tarkistaen. Soketin haltuunotossa `SIO_UDP_CONNRESET` poistaa käytöstä ICMP:n porttia ei tavoiteta -virheiden raportoinnin.
- Unix-toimialueen soketit: Windows 10:stä lähtien tuetut `AF_UNIX`-virtasoketit, joiden polut koodataan UTF-8:ksi ja päätetään NUL-merkkiin. Tyhjät polut, abstraktit nimet, sisäiset NUL-merkit ja liian pitkät polut hylätään. Asiakas sitoo itsensä ennen yhdistämistä kolmitavuiseen tyhjään osoitteeseen. `WSAEADDRINUSE`-tilanteessa poistetaan vain sellaiset vanhentuneet sokettitiedostot, jotka ovat edelleen uudelleenjäsennyskohteita ja joiden yhteyskoe palauttaa `WSAECONNREFUSED`-virheen.
- Tiedosto- ja hakemistoprimitiivit: Windows 11:n `IoRing` hoitaa sijaintiin kohdistuvat luvut ja kirjoitukset sekä tyhjennykset, kun taas tiedoston loppuun lisäävät kirjoitukset, metatietotoiminnot ja vanhat ytimet käyttävät Overlapped-toteutusta. Estävät kutsut, kuten avaukset aikakatkaisupoluilla, pituuden muutokset ja hakemistojen luetteloinnit, siirretään yksisäikeiselle `FsOffload`-komponentille, joka käynnistyy ensimmäisellä käyttökerralla. `TransmitFile` lähettää tiedoston osan sokettiin, enintään 0x7FFF_FFFE tavua kerralla.

## Ominaisuuksien ohjaus

| Ominaisuuden nimi | Ottaa käyttöön myös | Uudet toiminnot |
| ---------- | -------- | --------------------------------------------------------------------------------------------------- |
| Oletus, ei ominaisuuksia | Ei mitään | `WinPlatform`, `WinDriver`, `WinWake`, `WinTopo`, `WinClock`, `mono_now_ns`, `AuxDrain`, `WinError` |
| `net` | Ei mitään | `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, `NetDriver`-toteutus |
| `tcp` | `net` | `TcpDriver`-toteutus, yhteydenmuodostus `AcceptEx`/`ConnectEx`-kutsuilla, vektorisoitu lähetys ja vastaanotto sekä hallittu pakettien vastaanotto |
| `udp` | `net` | `UdpDriver`-toteutus, 64 paketin erälähetys ja -vastaanotto, USO/URO, ECN |
| `uds` | `net` | `UdsDriver`-toteutus, `AF_UNIX`-polkujen koodaus ja vanhentuneiden polkujen kierrätys |
| `fs` | Ei mitään | `WinFile`, `IoRingSummary`, `FsDriver`-toteutus, `IoRing`-kartoitus ja `FsOffload` |
| `signal` | Ei mitään | `WinSignal`, `SignalDriver`-toteutus, `simulate_ctrl_event` |

Kun `fs` ja `tcp` ovat käytössä samanaikaisesti, `WinDriver` toteuttaa lisäksi `SendFileDriver`-rajapinnan ja tarjoaa `send_file_handle`- sekä `send_file_raw`-funktiot, jotka suorittavat tiedoston siirron sokettiin `TransmitFile`-kutsulla.

## Tiedostorakenne

- `src/lib.rs`: moduulijako, ominaisuuksien ohjaus ja crate-juuren julkiset viennit.
- `src/error.rs`: `WinError` ja sen muunnos `io::Error`-tyypiksi.
- `src/iocp.rs`: `WinPlatform`, `WinDriver`, `AuxDrain`, paikkataulu, sivuosoitevälimuisti ja valmistumisportin keräys.
- `src/topo.rs`: `WinTopo`, prosessoriryhmien ja NUMA:n kartoitus, `WinClock`, `mono_now_ns`.
- `src/wake.rs`: kolmitilainen hereilläololippu ja `PostQueuedCompletionStatus`-herätys; toteuttaa `WinWake`:n.
- `src/ioring.rs`: `IoRing`:n dynaaminen lataus, `IoRingBridge`, `IoRingSummary` ja odotuksen valmistumispakettien liittäminen.
- `src/net.rs`: `UnboundSock`, `WinSock`, `WinBufPool`, `WinManagedBuf`, Winsock-laajennusten välimuisti ja osoitteiden koodaus.
- `src/tcp.rs`: `TcpDriver`-toteutus, `AcceptEx`/`ConnectEx`, vektorisoitu lähetys ja vastaanotto, hallittu pakettien vastaanotto sekä `TransmitFile`.
- `src/udp.rs`: `UdpDriver`-toteutus, erälähetys ja -vastaanotto, USO/URO-ohjausviestit ja pakettikohtainen varatoteutus.
- `src/uds.rs`: `UdsDriver`-toteutus, paikallisten osoitteiden koodaus ja vanhentuneiden polkujen kierrätys.
- `src/fs.rs`: `WinFile`, `FsDriver`, `SendFileDriver`, `FsOffload` ja Overlapped-tiedostoprimitiivit.
- `src/signal.rs`: konsolitapahtumien tilaus ja `WinSignal`.
- `examples/wake_cancel.rs`: esittely säikeidenvälisistä herätyksistä, apulähteiden tyhjennyksestä, vaiheistetuista lähetyksistä ja joutilaan tilan kierrätyksestä.

## Käyttö ja rajapinnat

Seuraava täydellinen ja suoritettava esimerkki vastaa tiedostoa `examples/wake_cancel.rs`:

```rust
//! Cross-thread wake, auxiliary drain and staged flush on one Windows loop.

#[cfg(target_os = "windows")]
use std::io;

#[cfg(target_os = "windows")]
mod imp {
  use std::{
    cell::Cell,
    io,
    rc::{Rc, Weak},
    sync::{
      Arc,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
    thread,
    time::{Duration, Instant},
  };

  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};
  use hio_win::{AuxDrain, WinClock, WinPlatform, WinTopo, mono_now_ns};

  /// Time the demonstration lets its sender run.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Pause between two wake-ups of the sender.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Bound of the short wait that ends the demonstration.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Items the producer pushes per wake-up.
  const ITEM_CNT: usize = 3;

  /// Auxiliary source drained by the loop before and after every wait.
  struct DrainHook {
    /// Items a producer pushed and the loop has not released yet.
    pending: Arc<AtomicUsize>,
    /// Items this hook released over the life of the loop.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let topo = WinPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // Windows addresses at most 64 CPUs per processor group, so placement uses
    // the group-aware affinity the topology encoded into the CPU identifier.
    WinTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = WinPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // The loop keeps only a weak handle, so the source owns its own lifetime.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // A plain operating-system thread owns no loop, so it raises the wake
    // counter and pushes work for the auxiliary drain.
    let stop = Arc::new(AtomicBool::new(false));
    let sender_stop = Arc::clone(&stop);
    let sender_pending = Arc::clone(&pending);
    let sender = thread::spawn(move || -> io::Result<()> {
      while !sender_stop.load(Ordering::Relaxed) {
        sender_pending.fetch_add(ITEM_CNT, Ordering::Relaxed);
        wake.wake()?;
        thread::sleep(SEND_PAUSE);
      }
      Ok(())
    });

    let clock = WinClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // A wake that lands before the loop resets to idle only turns the next turn
    // into a non-blocking scan without a kernel record, so the sender keeps
    // ringing until one wake record was really harvested.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake record must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // No operation is staged for the kernel, so the flush hands nothing over.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // A bounded wait returns after its timer even with no completion.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Idle reclamation returns every slot and abandoned payload.
    driver.reclaim_idle();
    assert_eq!(driver.live_slot_cnt(), 0, "every slot must be released");
    assert_eq!(driver.orphan_cnt(), 0, "no abandoned future may remain");
    Ok(())
  }
}

#[cfg(target_os = "windows")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "windows"))]
fn main() {}
```

### Perusajuri ja säikeidenvälinen herätys

- `WinPlatform` toteuttaa `Platform`-rajapinnan, `probe_topo` palauttaa `WinTopo`:n ja `new_driver` luo nykyiseen säikeeseen sidotun `Rc<WinDriver>`-olion sekä säikeestä toiseen siirrettävissä olevan `WinWake`-olion. Vastaavasti voidaan käyttää myös `WinDriver::new`-funktiota.
- `WinDriver` toteuttaa `IoDriver`-rajapinnan: `flush_submit` tyhjentää ensin apulähteet ja signaalitoimitukset ja, kun `fs` on käytössä, myös rengasjonon. `submit_wait(None)` odottaa valmistumista, herätystä tai signaalia, `Some(d)` rajoittaa odotuksen kestoa, ja nollakesto suorittaa vain yhden estämättömän keräyksen. `reclaim_idle` kierrättää joutilaat paikkasivut, orvot hyötykuormat ja vanhentuneet heikot koukut. Lisäksi tarjolla ovat `has_dirty_reclaim`, `raw_poll_handle` ja `local_wake`.
- `WinDriver` sisältää funktiot `cfg`, `iocp_raw`, `register_reclaim`, `wake_event_cnt`, `live_slot_cnt`, `live_page_cnt`, `orphan_cnt`, `register_aux_drain`, `nop` ja `nop_with_buf`. Kun `net` on käytössä, saatavilla on lisäksi `wsa_ext_query_cnt`.
- `AuxDrain::drain` palauttaa tällä kierroksella käsiteltyjen kohteiden määrän. `submit_wait` tyhjentää rekisteröidyt lähteet kerran ennen ytimeen siirtymistä ja kerran palattuaan, joten ydinsäikeen lisäämät kohteet eivät vaadi ajastimen odottamista ja muiden säikeiden lisäämät kohteet saapuvat herätyksen mukana.
- `WinWake` toteuttaa `RemoteWake`-rajapinnan, ja `wake`-funktiota voi kutsua mistä tahansa säikeestä. Kahvan sulkemisen jälkeen kutsu ei tee mitään. Jos kohdesilmukka on käynnissä tai sillä on jo odottava ilmoitus, vain jaettua lippua muutetaan; herätystietue lähetetään vain kohteen ollessa jouten. `post_cnt` laskee todelliset ytimeen menevät lähetykset.

### Topologian kartoitus ja kello

- `WinTopo` toteuttaa `Topology`-rajapinnan, lukee prosessoriytimet, NUMA-solmut ja prosessoriryhmät sekä suodattaa ne prosessin käytettävissä olevien ryhmien mukaan. Se järjestää `allowed_cpu_li`:n solmun, fyysisen ytimen ja numeron mukaan. `pin_current` sitoo nykyisen säikeen ryhmäaffiniteetilla, ja `pin_verify` tarkistaa sitouksen lukemalla ryhmänumeron ja maskin takaisin.
- `WinClock` toteuttaa `Clock`-rajapinnan, ja sekä `now_ns` että `mono_now_ns` lukevat suorituskykylaskuria. Taajuus luetaan ja tallennetaan välimuistiin vain ensimmäisessä kyselyssä, ja muunnoksessa käytetään 128-bittisiä väliarvoja ylivuodon välttämiseksi.
- `platform`-moduuli on olemassa vain Windows-käännöksissä, ja `IS_NATIVE` on aina tosi.

### Yleiset soketit ja puskurit

Edellyttää `net`-ominaisuutta.

- `UnboundSock` kääre sellaisen deskriptorin, joka ei vielä kuulu mihinkään silmukkaan. Se toteuttaa `AsRawSocket`- ja `AsSocket`-rajapinnat, ja `domain`- sekä `sock_type`-funktioilla voi tarkastella protokollaperhettä ja tyyppiä. Olon voi siirtää arvona säikeestä toiseen.
- `WinSock` on silmukan haltuun ottama soketti. Se tarjoaa funktiot `raw_socket`, `raw_handle`, `domain`, `sock_type`, `skip_iocp_on_success` ja `is_bound` sekä toteuttaa `AsRawSocket`-rajapinnan. Kun `tcp` on käytössä, se toteuttaa lisäksi `AsKtlsFd`:n. Hajotuksessa kaikki kahvaan liittyvät meneillään olevat toiminnot peruutetaan ennen deskriptorin sulkemista.
- `WinBufPool` tarjoaa funktiot `buf_cap`, `buf_len`, `live_block_cnt`, `total_arena_cnt` ja `mapped_byte_cnt`. `WinManagedBuf` tarjoaa funktiot `len`, `cap`, `is_empty`, `class` ja `as_slice` sekä toteuttaa `Deref<[u8]>`- ja `AsRef<[u8]>`-rajapinnat.
- `WinDriver` toteuttaa `NetDriver`-rajapinnan ja tarjoaa funktiot `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new` ja `sock_close`. Kaikki soketit avataan Overlapped-tilassa ja ei-perittävinä, ja ne asetetaan estämättömiksi. Haltuunotossa ne sidotaan tämän silmukan porttiin, ja `SockCfg`:n mukaisesti otetaan käyttöön osoitteen uudelleenkäyttö, `TCP_NODELAY`, lähetys- ja vastaanottopuskurit sekä `IPV6_V6ONLY`.

### TCP-tiedonsiirto

- Kun `tcp`-ominaisuus on käytössä, `WinDriver` toteuttaa `TcpDriver`-rajapinnan: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`.
- `tcp_accept_unbound` vastaanottaa yhteyden `AcceptEx`:llä. Uusi deskriptori avataan portin ulkopuolella, joten sen voi siirtää ensin toiselle ytimelle ja ottaa vasta sitten haltuun. `tcp_connect` ja `tcp_connect_with` muodostavat yhteyden `ConnectEx`:llä, ja jälkimmäinen lähettää ensimmäisen paketin kättelyn mukana.
- Vektorisoidussa lähetyksessä ja vastaanotossa käytetään enintään 16 upotettua `WSABUF`-rakennetta, minkä jälkeen siirrytään kekoon. `tcp_send_zc` on sama kuin `tcp_send`, sillä päällekkäinen lähetys ei itsessään kopioi kutsujan puskuria.
- `tcp_recv_managed` odottaa luettavuutta nollatavuisella `WSARecv`-kutsulla, lukee `FIONREAD`:n ja lainaa vihjeen perusteella pienimmän sopivan allaslohkon. Jos joku toinen lukija ehtii viedä tiedot, allaslohko palautetaan ja odotus aloitetaan uudelleen.
- Kun `fs` ja `tcp` ovat käytössä samanaikaisesti, `WinDriver::send_file_handle` ja `SendFileDriver::send_file_raw` siirtävät tiedot `TransmitFile`-kutsulla paloittain, enintään 0x7FFF_FFFE tavua palaa kohden. Jos tiedosto päättyy ennenaikaisesti, palautetaan jo lähetettyjen tavujen määrä.

### UDP-eräkäsittely ja segmentointi

Edellyttää `udp`-ominaisuutta.

- `WinDriver` toteuttaa `UdpDriver`-rajapinnan, joka sisältää synkronisen määrityksen (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), asynkroniset yksittäispakettien ja erien lähetys- ja vastaanottotoiminnot (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) sekä estämättömät nopeat polut (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Yhdessä erässä voi olla enintään 64 datagrammia, ja segmentoidussa lähetyksessä enintään 512 segmenttiä. `gso_max_seg` lukee `UDP_SEND_MSG_SIZE`-arvon ja selvittää, tukeeko palveluntarjoaja USO:a. Tuettuna se palauttaa koko hyötykuorman budjetin, muuten 1. Segmentoinnin puuttumisesta tai raja-arvojen ylityksestä johtuvat virheet palauttavat lähetyksen automaattisesti pakettikohtaiseksi.
- `set_gro` kytkee vastaanoton yhdistelyn päälle tai pois `UDP_RECV_MAX_COALESCED_SIZE`-asetuksella. Jos palveluntarjoaja ei tue sitä, asetus ohitetaan. Vastaanotettujen viestien ohjauspuskurin tietueet tarkistetaan yksitellen pituuksien ja siirtymien perusteella, ja katkaistu tai vioittunut tietue lopettaa purkamisen.
- `set_tos_ecn` kirjoittaa IPv4:ssä `IP_TOS`-kenttään ja IPv6:ssa `IPV6_TCLASS`-kenttään. Vastaanottopäässä ECN-koodipisteeksi otetaan kaksi alinta bittiä liikenneluokasta, jonka `IP_RECVTOS` tai `IPV6_RECVTCLASS` on liittänyt viestiin.
- Datagrammisokettien haltuunotossa asetus `SIO_UDP_CONNRESET = FALSE` estää sen, että ICMP:n porttia ei tavoiteta -virhe näkyisi myöhemmissä vastaanotoissa `WSAECONNRESET`-virheenä. Samalla otetaan käyttöön `IP_RECVTOS`, ja IPv6:ssa lisäksi `IPV6_RECVTCLASS` ja `IP_RECVTOS`.

### Unix-toimialueen soketit

Edellyttää `uds`-ominaisuutta.

- `WinDriver` toteuttaa `UdsDriver`-rajapinnan ja tarjoaa funktiot `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ja `uds_shutdown`.
- Polun on oltava tiedostojärjestelmäpolku, joka voidaan koodata UTF-8:ksi. Hylätään tyhjät polut, abstraktit nimet, joiden ensimmäinen tavu on NUL, sisäiset NUL-merkit sekä pituudet, jotka eivät loppu-NUL-merkkeineen mahdu `sun_path`-kenttään.
- Windows edellyttää, että `ConnectEx`:n kohdesoketilla on jo paikallinen osoite, joten asiakas sitoo soketin ensin kolmitavuiseen tyhjään osoitteeseen. `AcceptEx` varaa jokaisessa vastaanotossa molempien osapuolten täydet osoitetallennustilat sekä dokumentaation vaatiman lisävaran.
- Kohdatessaan `WSAEADDRINUSE`-virheen `uds_bind` tarkistaa kohteen. Vain sellaiset sokettitiedostot poistetaan ennen uutta yritystä, jotka ovat edelleen uudelleenjäsennyskohteita ja joiden yhteyskoe palauttaa `WSAECONNREFUSED`-virheen. Aktiiviset kuuntelijat, tavalliset tiedostot, hakemistot ja symboliset linkit jätetään ennalleen.

### Tiedostotoiminnot ja nollakopiointilähetys

Edellyttää `fs`-ominaisuutta.

- `WinFile` toteuttaa `AsRawHandle`- ja `Debug`-rajapinnat. Kahvaa säilytetään `Rc<OwnedHandle>`-muodossa, ja jokainen meneillään oleva toiminto omistaa oman klooninsa. Vaikka future peruutettaisiin ja arvo hylättäisiin, viimeinen omistaja sulkee kahvan.
- `WinDriver` toteuttaa `FsDriver`-rajapinnan: `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat` ja `file_close` sekä `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` ja `fs_read_dir`.
- `file_read_at` ja `file_write_at` lähetetään `IoRing`:iin, kun se on käytettävissä. Tiedoston loppuun lisäävät kirjoitukset ja tukemattomat tiedostokahvat siirtyvät Overlapped-toteutukseen. `file_sync` käyttää ensisijaisesti renkaan tyhjennystä ja epäonnistumisen jälkeen `FsOffload`-komponenttia. `file_set_len` ja `file_alloc` toteutetaan `SetFileInformationByHandle`-kutsun `FileEndOfFileInfo`- ja `FileAllocationInfo`-rakenteilla; jälkimmäinen vain kasvattaa varausta eikä pienennä sitä. `file_advise` ei muuta dataa vaan palauttaa suoraan onnistumisen.
- `overlapped_read_at` ja `overlapped_write_at` pakottavat valmistumisporttipolun, mikä helpottaa palautushaaran varmistamista myös renkaita tukevilla ytimillä. `fs_offload_pending_cnt`- ja `fs_offload_orphan_cnt`-laskureilla voidaan seurata keskeneräisiä sekä peruutettuja mutta vielä keräämättömiä tehtäviä.
- `FsOffload` käynnistyy ensimmäisessä estävässä tiedostokutsussa ja suorittaa yhdessä säikeessä avaukset, synkronoinnit, pituuksien muutokset, esivaraukset sekä metatieto- ja hakemistotoiminnot. Tehtävät toimitetaan kanavan kautta, ja valmistumistulokset palaavat silmukkaan yhden herätyksen kera. Silmukasta poistuttaessa kanava suljetaan ensin, minkä jälkeen odotetaan säikeen päättymistä.
- `ioring_info` palauttaa `Option<IoRingSummary>`-arvon, jonka kentät `version`, `sq_size` ja `cq_size` sekä `can_read`, `can_write`, `can_flush` ja `can_cancel` kuvaavat nykyistä rengasta. `ioring_sentinel_cnt` ja `ioring_cqe_cnt` keräävät tilastot herätystietueista ja valmistumistapahtumista. Kun rengas ei ole käytettävissä, kaikki toiminnot pysyvät Overlapped-varatoteutuksessa.

### Konsolisignaalit

Edellyttää `signal`-ominaisuutta.

- `WinSignal` on konsolitapahtuman tilauksen kahva, ja `WinDriver` toteuttaa `SignalDriver`-rajapinnan. `signal_supported` palauttaa `SignalSet::SHUTDOWN`-joukon, joka kattaa keskeytyksen, poistumisen, sulkemisen, uloskirjautumisen ja sammutuksen. `CTRL_CLOSE_EVENT` kuvataan arvoon `SignalKind::Close`; `SignalKind::Hangup` on vain Unixissa, ja tässä se ilmoitetaan tukemattomaksi. `signal_open` tarkistaa pyydetyn joukon, ja `signal_next` odottaa seuraavaa toimitusta. Kahvalla on vain heikko viittaus omistavaan silmukkaan, joten silmukan tuhouduttua kutsut palauttavat virheen. Kahvan käyttö toisen silmukan ajurin kautta hylätään, ja `signal_close` vapauttaa tilauksen idempotentisti. Aiemmat toimitukset kerätään ennen uuden kahvan avaamista, joten tapahtumia ei toisteta uudelle kahvalle.

### Ristikäännös muille kuin Windows-alustoille

Muulla kuin Windows-kohteella ajuri-, verkko-, tiedosto- ja signaalimoduuleja ei käännetä. Viedään vain `WinError` sekä `From<WinError> for io::Error`, eikä `platform`-moduuliakaan ole olemassa. Näin ylemmän tason työtila voidaan kääntää ja tarkistaa alustojen välisesti Linuxissa, macOS:ssä ja muissa ympäristöissä.

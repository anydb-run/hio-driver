# hio_mac

hio-ajonkerroksen macOS-takapää, toteutettu suoraan `kqueue`:n `kevent64`-rajapintaan perustuen; tarjoaa yksiydysajonahalle topologian ja laatutasojen hallinnat, poikkijäisen herättämisen, socket-valmiusvälimuistin, TCP-, UDP- ja Unix-domain-socketin sekä tarpeen mukaan käynnistettävän tiedostopoolin.

macOS:issa ei ole `eventfd`:tä eikä asynkroniaa lähetystä voi lähettää socketteihin. `hio_mac` käyttää yhtä `kqueue`-kuvaa ajonauteen; lähetys, keräys ja herättäminen tuodaan samalle polulle. Tavallisia tiedostoja ei voi ohjata `kqueue`:lla, joten ne luovutetaan tarpeen mukaan käynnistettävälle tiedostopooli-säärille.

## Ydintoiminnot

- Yksideskriptoristapohjainen tapahtumakierto: alutukset, keräykset ja herätykset jakavat saman `kqueue`:n; muutokset jaetaan 128 kohdan erinä ytimelle ja luetaan `EV_ERROR`-vastaukset, tapahtuerajana on myös 128.
- Reunatriggertoiminen valmius: ensimmäisessä adossiassa väliaikaisesti tallennetaan `EVFILT_READ` ja `EVFILT_WRITE` (`EV_CLEAR`); seuraavassa `submit_wait`-kierrossa lähetetään erärekisteröinti, vakiintuneessa välitilassa muutoksia ei enää lähetetä; käsittely käärii yhteisen moottorin `hio_reactor::Sock`-tyypin, suora yhteys `Rc<SockReady>`-yksiydysvälimuistiin, kuumapolulla ei lukkoja. Lähetysmenestyksen jälkeen kirjoitetaan suoraan `set_registered(true)` kulutetun etuliiton perusteella, `udata`:ta ei enää dekoodata eikä tauluun haeta, parittamien suodattimien merkkauksen kustannus ei riipu muutoksen pituudesta; kulutettu etuliitto etenee `change_head`-osoittimella, hakaan ei enää siirretä. Jos etuliitto katkaistaan parin keskeltä, pari pysyy odottavana ja vain kulutettu määrä vähennetään; socketin vapauttamisessa vain sen muutokselle asettaan hautakivimerkki ja vastaava odottava kohde poistetaan, halkan tiivistetään kerralla seuraavassa lähetysvaiheessa, ei enää järjestetä muita indeksejä socketikohtaisesti.
- Viivästetty vapautus partioina: kun kuva on lainassa kierron sulkemisen hetkellä, vapautettavat kohtaat lajitellaan kierron mukaan jonoon; joka kierroksella otetaan vain oman kierron partio, muiden partioiden odottavat vapautukset eivät osallistu skannaukseen, katoaneiden partioiden ryhmät vapautetaan samassa säärissä ennen ydinkirjauksen valmistumista.
- Perussivut ja kohdistuksen mukautuminen: `getattrlistbulk`-eräpuskuri pyöristetään ylöspäin `hio_buf::page_byte()`-funktion mukaan; `F_PREALLOCATE`-väli pyöristetään ulospäin `hio_buf::io_align()`-funktion mukaan (perussivu vähintään 4 KiB), eikä 4 KiB:tä enää tulkita Apple Siliconin sivukokoksi.
- Erikkylmäinen herätys: `MacWake` pitää yhteisen herätyssuurteen ja rekisteröidyn `EVFILT_USER`:n; kun kohdekierros on käynnissä, muuttuu vain lippu, ja `NOTE_TRIGGER` lähetetään ytimelle vasta silloin, kun kohde on unessa tai aikanunee.
- Laatutasojen sijoittaminen: `MacTopo` tulkistaa suorituskyky- ja tehoefektiivisytydinten `hw.perflevel*`-arvoista, sijoitettaessa asetetaan `pthread`:n laatutasoluokat ja lisätään Mach-välitunnisteen kohdistusvihje; ajonauha käyttää `QOS_CLASS_USER_INTERACTIVE`:ää, estävät työjäset voivat hakea `QOS_CLASS_UTILITY`:n `background_worker_init`:n kautta, ydinkirjauksen hylkäyessä vain peritty luokka säilytetään; tiedostopoolin järsen luokat havaitsee `hio_fsblock` itsenäisesti.
- Valinnainen tiedostopooli: `hio_fsblock::FsPool` käynnistyy ensimmäisessä tiedostotoiminnossa, työjäset asettuvat suorituskykyydilleen `QOS_CLASS_USER_INITIATED`-luokalla välttääkseen synkronipurkausten poikkiryhmien herättämisviiveet; ydin ja työjäset kommunikoivat kahden 128 tavun kohdistetun yksittäisen tuottajan-yksittäisen kuluttajan renkaan välityksellä, renkaan slotit rajataan yhteen välikohteeseen (`FsOp` ≤ 48 tavua, `SubJob` ja `DoneJob` ≤ 64 tavua), tyhjät `OpenPath`- ja `IovSet`-kotelo palautetaan pooliin toisokäyttöön.
- Synkroninen hajotus: `MacFile`:n ja `MacSock`:n `Drop` vapauttaa deskriptorin ja valmiusrekisteröinnin suoraan kutsuvassa säikeessä oletusarvoisten `file_drop` / `sock_drop` -toimintojen kautta eikä varaa tehtäviä tai edellytä silmukan olevan käynnissä.
- Ortogonaalisten ominaisuuksien siivut: `net`, `tcp`, `udp`, `uds`, `fs`, `watch`, `shm`, `proc`, `tty` ja `signal` hallitaan kukin omalla portillaan, ja vastaavat primitiivit otetaan käyttöön tarpeen mukaan.

## Ominaisuuksien ovitus

- Oletusarvoisesti tyhjät ominaisuudet: `MacPlatform`, `MacDriver`, `MacWake`, `MacTopo`, `MacClock`, `mono_now_ns` ja `AuxDrain`
- `net` (viihdyttää samalla `hio_posix/net`, `hio_reactor/net`, `ihash` ja `hio_slab`): `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `hio_reactor`-yhteinen valmiustaulukko
- `tcp` (viihdyttää samalla `net`, `hio_posix/tcp` ja `hio_reactor/tcp`): `TcpDriver`-implementaatio, `connectx`-yhteyden luonti, vektorimuotoinen lähetys ja vastaanotto sekä hallittu paketinvastaanotto `kevent64_s::data`-vihjeen perusteella
- `idle` (viihdyttää samalla `tcp`, `hio_posix/idle` ja `hio_slab/idle`): `IdlePoll`, yksityinen kertakäyttöinen `kqueue`-kyseljärely tyhjyyden erävalvontaa varten
- `udp` (viihdyttää samalla `net`, `hio_posix/udp` ja `hio_reactor/udp`): `UdpDriver`-implementaatio, erämuotoinen lähetys ja vastaanotto, ECN-lähetys ja -vastaanotto sekä yhdistettyjen sokettien kohdeosoitteen tarkistus
- `uds` (kytkee päälle myös `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`, `UdsHandlePassDriver` (`SCM_RIGHTS`-monikahvan atominen siirto)
- `fs` (kytkee päälle myös `hio_fsblock`, `hio_posix/fs`): `MacFile`, `hio_fsblock`:n `FsOp`/`FsPool`, täysi asynkronisten tiedostojen sarja sekä `FsExtDriver`, `FsBulkDirDriver` (`getattrlistbulk`)
- `watch` (kytkee päälle myös `hio_posix/fs`, `hio_fsblock` ja `hio_slab`): `WatchDriver` (`EVFILT_VNODE`/`EVFILT_PROC`/putki) ja `MountWatchDriver` (`EVFILT_FS` + `getfsstat`); hakemisto- ja liitostaulukkaskannaukset suoritetaan levyaltaassa
- `shm` (kytkee päälle myös `hio_posix/shm`): `ShmDriver` ja `MacShm` (`shm_open` + `mmap`)
- `proc` (kytkee päälle myös `hio_posix/proc`): `ProcSpawnDriver` (`posix_spawnp`-valkolistan perintä, `Suspend`/`Resume`/`Kill`)
- `tty` (kytkee päälle myös `hio_posix/tty`): `TtyDriver` ja `MacRawGuard`
- `signal` (kytkee päälle myös `hio_posix/signal`, `parking_lot`, `hio_slab`): `SignalDriver` ja `MacSignal` (`EVFILT_SIGNAL`)

Kun sekä `fs` että `tcp` ovat päällä, `MacDriver` toteuttaa lisäksi `SendFileHost`:n ja `SendFileDriver`:n, jotka Darwinin `sendfile`:llä siirtävät tiedostoalueen pistokkeeseen.

## Tiedostorakenne

- `src/lib.rs`: moduulirakenne, ominaisuuksien ovitus ja crate-juuren julkiset vientit.
- `src/tune.rs`: alustariippomatonta puhtaa johtopäätöstä: laatutasoluokkien kartoitus, odotusaikojen pyöristys asteikon mukaan, `io_align`-välialueiden pyöristys ja havaitsemisen palautus, testattavissa ei-Darwin-isäntäjärsissä.
- `src/topo.rs`: `MacTopo`-topologian tulkinta ja laatutasojen sijoittaminen, peruslehden ja matalan tehon havaitseminen, `MacClock`, `mono_now_ns`.
- `src/wake.rs`: yhteinen herätyssuurre ja `EVFILT_USER`:in perusteella toteutettu `MacWake`:n herätys.
- `src/kqueue.rs`: `MacPlatform`, `MacDriver` ja `kevent64`-tapahtumasilmukka, jaettu valmiustila `ReactorInner`; väliaikaistaulu käyttää `change_head`-kursoria ja hautakivimerkintää poistaakseen pistokekohtaisen siirtelyn, `compact_dead_change` tiivistää kerralla seuraavalla lähetyksellä, vapautus- ja kirjoituskiinnostuksen muutokset menevät `hio_slab::DeferQueue`:hen, aputyhjennysrekisteröinti käyttää uudelleen `hio_posix::aux`:ia.
- `src/watch.rs`: hakemistojen, prosessien poistumisten ja raakadeskriptorien kuuntelun `WatchDriver`-toteutus; paikkataulu käyttää uudelleen `hio_slab::GenSlab`:ia, kuuntelutunnus säilyttää yläbitin watch-merkinnän, suljetut kahvat menevät `DeferQueue`-viivejonoon.
- `src/net.rs`: `UnboundSock`, `MacSock`, `MacBufPool`, `MacManagedBuf`, `ReactorHost`-toteutukset sekä `NetDriver` / `NetStdDriver` -ohjaukset yhteiseen moottoriin.
- `src/tcp.rs`: `TcpDriver`-edelleenlähetys, `connectx`-yhteydenmuodostus, `SendFileHost`-toteutus (yksi `sendfile`, yläraja `u64::MAX`) ja `StreamVecHost`:n `writev`-hajasirrotuslähetys.
- `src/udp.rs`: `UdpDriver`-ohjaus ja `UdpBatchHost`:n `recvmsg_x`/`sendmsg_x`-eräkäsittely sekä paketikohtainen palautus.
- `src/uds.rs`: `UdsDriver`-ohjaus; Unix-domain-osoitteet, sitoutukset ja vanhentuneiden polkujen palautus yhteisen moottorin ja `hio_posix::uds`-moduulin kautta.
- `src/fs.rs`: läpikuuluton `MacFile`-käsittely, `FsBlockHost`-siteet, `FsDriver` ja `SendFileDriver`-ohjaus; `file_alloc` pyöristää välialueen `io_align`:iin ennen tiedostopoolille luovuttamista, tiedostopooli ja yleiset tiedostotoiminnot tulevat `hio_fsblock`:sta, POSIX-tiedostojärjestelmän apuvälineet tulevat `hio_posix`:stä.
- `src/fs_bulk.rs`: `FsBulkDirDriver`:n `getattrlistbulk`-eräskannaus ja välitietojen luku; eräpusku pyöristetään peruslehteen yläsuuntaan.
- `src/fs_ext.rs`: `FsExtDriver`:n hajasirrotusluku ja -kirjoitus, alueen lukitus, linkitys ja aikaleimat.
- `src/net_ext.rs`: `NetExtDriver`:n pistokkeen viritys, ei-kuluttava kurkkaus ja hajasirrotetut datagrammit.
- `src/uds_pass.rs`: `SCM_RIGHTS`-monikahvasiirto ja `MAX_PASS_FD`.
- `src/mount.rs`: `EVFILT_FS` + `getfsstat`-liitostaulukon tilannekuva ja erojen yhdistäminen (käyttää uudelleen `hio_trait::diff_mount_li`:tä, vapaan ja kokonaiskapasiteetin muutoksia ei lasketa uudelleenliitokseksi); kahvapaikat käyttävät uudelleen `hio_slab::GenSlab`:ia, lohkokoko, kokonaiskapasiteetti ja käytettävissä oleva kapasiteetti otetaan suoraan `statfs`:stä; suodatin rekisteröidään ennen ensimmäistä tilannekuvaa, tilannekuva ja `pathconf` suoritetaan levyaltaassa.
- `tests/unit/`-hakemistossa tiedostot `kqueue.rs`, `net.rs`, `mount.rs`, `watch.rs`, `topo.rs`, `tune.rs`, `signal.rs` ja `tcp.rs` kattavat väliaikaisen talletuksen lähetyksen, valmiustaulukon, alustan tunnistamisen, signaalivastaanoton, viivästetyn vapautuksen ja sulkemiskäsittelyn kohdeanalyysin; `tests/net_ready.rs` ja muut integraatiotestit sijaitsevat `tests/`-hakemiston juuressa.
- `examples/wake_cancel.rs`: erikkylmäisen herätyksen, avustavan tyhjennyksen, vaiheittaisen alutuksen ja tyhjennyksen talteenoton esittely.

## Käyttö ja rajapinnat

Seuraava täydellinen, ajokelpoinen esimerkki vastaa kohdetta [examples/wake_cancel.rs](https://atomgit.com/anydb/hio-driver/blob/main/mac/examples/wake_cancel.rs):

```rust
//! Poikkijäisen herättäminen, apujärjestelmän tyhjennys ja väliaikainen lähetys yhdellä macOS-ajonaudalla.

#[cfg(target_os = "macos")]
use std::io;

#[cfg(target_os = "macos")]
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

  use hio_mac::{AuxDrain, MacClock, MacPlatform, MacTopo, mono_now_ns};
  use hio_trait::{Clock, DriverCfg, IoDriver, Platform, RemoteWake, Topology};

  /// Demolle sallittu aika lähettäjän toimimiseksi.
  const WAIT_BOUND: Duration = Duration::from_secs(2);

  /// Väli lähettäjän kahden herättämisen välillä.
  const SEND_PAUSE: Duration = Duration::from_millis(1);

  /// Lyhyt odotusraja demon lopettamiseen.
  const SHORT_WAIT: Duration = Duration::from_millis(1);

  /// Tuottajan jokaisella herättämisellä lisättyjen kohteiden määrä.
  const ITEM_CNT: usize = 3;

  /// Apujärjestelmän lähteet, jotka ajonauha tyhjentää ennen ja jälkeen jokaisen odotuksen.
  struct DrainHook {
    /// Tuottajan lisätyt mutta ajonaudalla vielä vapauttamattomat kohteiden määrä.
    pending: Arc<AtomicUsize>,
    /// Kohteiden määrä, jotka tämä koukku vapauttaa ajonaudan elinkaaren aikana.
    drained: Cell<usize>,
  }

  impl AuxDrain for DrainHook {
    fn drain(&self) -> usize {
      let n = self.pending.swap(0, Ordering::AcqRel);
      self.drained.set(self.drained.get() + n);
      n
    }
  }

  /// Suorita demo.
  pub fn run() -> io::Result<()> {
    let topo = MacPlatform::probe_topo()?;
    let cpu_li = topo.allowed_cpu_li();
    assert!(!cpu_li.is_empty(), "the kernel must report a CPU");
    // macOS ei voi kiinnittää säärin tunnistetta, sijoitettaessa pyydetään valitun ytimen laatutasoluokat,
    // ja lisätään Mach-välitunnisteen kohdistusvihje sen viereen.
    MacTopo::pin_current(&cpu_li[0])?;

    let (driver, wake) = MacPlatform::new_driver(&DriverCfg::new())?;

    let pending = Arc::new(AtomicUsize::new(0));
    let hook = Rc::new(DrainHook {
      pending: Arc::clone(&pending),
      drained: Cell::new(0),
    });
    // Ajonauha pitää vain heikon viittauksen, lähde hallinsee omaa elinkaartaan itsenäisesti.
    driver.register_aux_drain(Rc::downgrade(&hook) as Weak<dyn AuxDrain>);

    // Tavallinen käyttöjärjestelmän sääri ei pidä ajonauta, joten se nostaa vain herättämislaskurin,
    // ja lisää apujärjestelmän tyhjennyksen työkohteen.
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

    let clock = MacClock;
    let start_ns = clock.now_ns();
    let deadline = Instant::now() + WAIT_BOUND;
    // Herättäminen, joka saapuu ennen ajonaudan nollauttamista tyhjään,
    // muuttaa vain seuraavan kierroksen ei-synkroniseksi skannaukseksi ilman ydintapahtumia, joten lähettäjä herättää jatkuvasti, kunnes todellinen herättämistapahtuma kerätään.
    while driver.wake_event_cnt() == 0 && Instant::now() < deadline {
      driver.submit_wait(Some(SEND_PAUSE))?;
    }
    stop.store(true, Ordering::Relaxed);
    sender.join().expect("sender thread panicked")?;
    assert!(
      driver.wake_event_cnt() >= 1,
      "a wake event must be harvested"
    );
    assert!(
      hook.drained.get() > 0,
      "the loop must drain the auxiliary source"
    );

    // Perusrakennus ei väliaikaisesti tallenna ydintapahtumia, joten huuhtelu ei lähetä mitään.
    let flushed = driver.flush_submit()?;
    assert_eq!(flushed, 0, "nothing was staged");

    // Rajattu odotus palaa aikakellon päätyttyä, vaikka tehtäviä ei olisi suoritettu.
    driver.submit_wait(Some(SHORT_WAIT))?;
    assert!(
      mono_now_ns() >= start_ns,
      "the clock must not run backwards"
    );

    // Tyhjien toipuminen vapauttaa purkausviiveistä jääneet puskuja.
    driver.reclaim_idle();
    assert_eq!(driver.pending_change_cnt(), 0);
    Ok(())
  }
}

#[cfg(target_os = "macos")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
```

### Perusohjain ja erikkylmäinen herätys

- `MacPlatform` toteuttaa `Platform`:n, `probe_topo` palauttaa `MacTopo`:n, `new_driver` luo nykyiselle säärille sidotun `Rc<MacDriver>`-tyypin ja poikkijäisesti siirrettävän `MacWake`:n, ja yrittää asettaa nykyisen säärin `QOS_CLASS_USER_INTERACTIVE`-luokkaan. `MacDriver::new` on vastineksessä käytettävissä; `new_with_tick` vastaanottaa odotusasteikon suoraan.
- `MacDriver` toteuttaa `IoDriver`:n ja tarjoaa `flush_submit`, `submit_wait`, `reclaim_idle` ja `local_wake`. `submit_wait(None)` odottaa valmiutta, herättämistä tai signaalia, `Some(d)` rajoittaa odotuksen keston; asennetun asteikon jälkeen nollaa suuremmat odotukset pyöristetään ylöspäin siihen, asettamaton asteikko tai nollaodotus säilyttää alkuperäisen keston, `i32::MAX`-sekuntia suurempi aikakatkaisu taltietaan.
- `MacDriver`:llä on lisäksi `cfg`, `timer_tick_ns`, `kq_fd`, `wake_event_cnt`, `pending_change_cnt` ja `register_aux_drain`. `net`-ominaisuudella saatavilla `ready_live_cnt`, `ready_seg_cnt`; `fs`-ominaisuudella saatavilla `fs_pool_started` ja `fs_pool`.
- `AuxDrain::drain` palauttaa tällä kierroksella käsitellyt kohtien määrän. `submit_wait` tyhjennä rekisteröidyt lähteet kerran ennen nukkumista ja kerran paluun jälkeen, joten ydinvielle syötetyt kohdat eivät tarvitse odottaa ajastinta; muiden vielle syötetyt kohdat saapuvat herätyksen yhteydessä.
- `MacWake` toteuttaa `RemoteWake`:n, ja `wake`:a voi kutsua millä viellä tahansa. Käsittimen sulkemisen jälkeen kutsu on tyhjätoiminto; kun kohdekierros on käynnissä, asetetaan vain yhteinen lippu; `EVFILT_USER` aktivoituu vasta, kun kohde on tyhjällä.

### Topologian havaitseminen ja kellot

- `MacTopo` toteuttaa `Topology`:n, lukee `hw.nperflevels`- sekä `hw.perflevel{level}.logicalcpu`- ja `hw.perflevel{level}.physicalcpu`-arvot, merkitsee tason 0 suorituskykyydimeksi ja loput tehokkuusydimeksi; puuttuessa palataan `hw.logicalcpu`:hin, `hw.ncpu`:hin ja `hw.physicalcpu`:hin.
- `pin_current` asettaa ydintyyppien perusteella `QOS_CLASS_USER_INTERACTIVE`:n tai `QOS_CLASS_UTILITY`:n ja kirjoittaa välimuistisidonnaisustunnisteen `thread_affinity_policy`:n kautta; `pin_verify` lukee sidonnaisuus­strategian takaisin, ja jos ydin ei tue kyselyä, käytetään tämän vielen palvelulaadun vinkkiä.
- `probe_page_byte` lukee ensin `hw.pagesize`:n, epäonnistuessaan palaa `hio_buf::page_byte()`:hin, sitten 4 KiB:hin; `probe_low_power` lukee vain `HIO_LOW_POWER`:n, puuttuva tai `0` tarkoittaa `false`, ei vahingossa aktivoi pakkopyöritystä havaitsemisen epäonnistuessa.
- `profile_env` yhdistää peruslehden, matalan tehon ja esiasetuksen `ProfileEnv`:ksi; macOS:issa ei ole NUMA:ta eikä cgroup-ryhmiä, molemmat pysyvät sammutettuina.
- `background_worker_init` voidaan syöttää suoraan `hio_exec::BlockingCfg::with_worker_init`:iin; kun `MacDriver` luodaan, sama perusalku asettaa nykyisen säie-olion interaktiiviseksi luokaksi. Molemmat käyttävät `pthread_set_qos_class_np`-perusalkua nykyisen säie-olion asettamiseen, ja epäonnistumisen tapauksessa vain peritty luokka säilytetään.
- `MacClock` toteuttaa `Clock`:in, ja sekä `now_ns` että `mono_now_ns` lukevat `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`. Tämä kello on commpage:ssa, näytteenotto ei mene järjestelmäkutsuun, ja se pysyy monotonisena prosessin elinkaaren ajan.
- `platform`-moduuli on olemassa vain macOS-kootuksissa, ja `IS_NATIVE` on aina tosi.

### Laitteiston sopeuttavat tasot

- Lehden koko seuraa `hw.pagesize`:tä, `io_align` ottaa `max(4 KiB, page_byte)`; Apple Siliconin 16 KiB -lehdet rajoittavat siten sekä suoraa I/O-puskuja että esivarauksenvälialueita.
- Ajonauha oletuksena säilyttää kutsujan tarkan odotuksen; kun `new_with_tick`:iin syötetään nollasta poikkeava asteikko, rajattu aikakatkaisu pyöristetään ylöspäin siihen, nollaaikakatkaisu suorittaa silti yhden ei-synkronisen skannauksen.
- P/E-ytimet määrätään `hw.perflevel*`-arvojen perusteella, puuttuessa kaikki palautetaan suorituskykyydiksi; ajonauha käyttää interaktiivista luokkaa, estävät säärät voivat asettaa työkaluluokan, asetukset voivat epäonnistua turvallisesti ajon aikana, ydinsidonnaiset säärät säilyttävät ydinsidontansa.
- Matala teho ilmoitetaan käynnistäjän kautta `HIO_LOW_POWER`-muuttujalla (ei tyhjä ja ei `0` tarkoittaa päälle); asetettaessa ajonkerrus pakottaa `Interrupt`:in ja sammuttaa NAPI:n, macOS-takapää ei itse arvioi akuntilan tilaa.

### Yleiset sovittimet ja puskit

Vaatii `net`-ominaisuuden käytössä.

- `UnboundSock` kapseloi deskriptorin, joka ei ole vielä sidottu kierrokseen, toteuttaa `AsRawFd`:n ja `AsFd`:n; protokollaperheen ja tyypin voi tarkastaa `domain`:n ja `sock_type`:n kautta, ja sen voi siirtää vielen välillä arvopohjaisesti.
- `MacSock` on kierrokseen kiinnitetty sovitin; se tarjoaa `raw_fd`, `domain`, `sock_type` ja `AsRawFd`. Tyyppiä ei voi siirtää eri vielle, ja tuhoamisessa palautetaan valmiuspaikka.
- `MacBufPool` ja `MacManagedBuf` ovat vastaavasti `hio_buf::ManagedBufPool`- ja `ManagedBuf`-tyyppien aliasnimet, ja ne jakavat saman toteutuksen muiden taustojen kanssa. Pooli tarjoaa `buf_cap`, `buf_len`, `live_buf_cnt`, `total_arena_cnt` ja `mapped_byte_cnt`; puskuri tarjoaa `len`, `cap`, `is_empty`, `class` ja `as_slice` sekä toteuttaa `Deref<[u8]>`, `AsRef<[u8]>`, `IoBuf`, `IoBufMut` ja `SetLen`.
- `MacDriver` toteuttaa `NetDriver`-rajapinnan ja tarjoaa `sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close` sekä oletusarvoisen `sock_drop`. Uudet kuvaimet asetetaan epäblokoiviksi, niille määrätään `FD_CLOEXEC` ja `SO_NOSIGPIPE`, ja `SockCfg`-määrityksen mukaiseksi asetetaan osoitteen uudelleenkäyttö, `TCP_NODELAY`, lähetys- ja vastaanotto puskuroiden koot sekä `IPV6_V6ONLY`. Lisäksi on `suspend_sock` ja `resume_sock`: tyhjäkäyntiparkkeerinnassa poistetaan vain pääkierron suodatin, mutta kuvain ja valmiusslotti säilytetään; palautettaessa kiinnitetään uudelleen samalle paikalle ilman uudelleenomaksumista eikä valmiustilaan allokointia.
- Osoitteen koodauksessa kirjoitetaan `sin_len`- tai `sin6_len`-arvo; dekoodauksessa tarkistetaan ensin, että pituus riittää kattamaan osoiteruudun ja vastaavan variantin, ja vasta sitten lukee kentät.

### TCP-siirto ja tiedostojen lähetys

- Kun `tcp`-ominaisuus on käytössä, `MacDriver` toteuttaa `TcpDriver`:n: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`.
- `tcp_connect_with` kutsuu `connectx`-funktiota lähettääkseen ensimmäisen paketin SYN-paketin mukana. Kun ydin torjuu yhteyden, virhe propagoidaan suoraan yläpäähän, eikä tavallisen `connect`-kutsun uudelleenyrityksellä peitä alkuperäistä syytä. Asynkronisen yhteyden muodostuksen päätyttyä `SO_ERROR`-tietoa käytetään onnistumisen ja torjunnan erottamiseen.
- Vektorilähetys ja -vastaanotto käyttävät `readv`:ä ja `writev`:ä; enintään 16 `iovec`-elementtiä tallennetaan pinoon, yli siirretään keräksylle ja rajoitetaan `IOV_MAX`:illa. `tcp_send_zc` Darwiniin ei tarjoa nollakopiointireittiä, vaan se on sama kuin `tcp_send`.
- `tcp_recv_managed` lukee valmiustapahtuman mukana kulkevan tavun vinkin, tarkistaa tarvittaessa `FIONREAD`:in ja yhden `MSG_PEEK`:n avulla, ja lainaa sitten pienimmän mahdollisen poolilokin vinkin perusteella; jos vinkki osuu tyhjää, poolilokki palautetaan ja kierros nukkui uudelleen.
- Kun sekä `fs` että `tcp` ovat käytössä, `MacDriver::send_file_fd` säilyttää paljaan kuvaimen rajapinnan ja välittää sisäisesti kutsun jaetulle `send_file_range`-runkoon. `SendFileDriver::send_file_raw` puolestaan käsittelee tiedostokuvaimen kuvaimeksi ja käyttää samaa rajapintaa. Tarkistukset, kirjoituskyvyn varautuminen ja virheiden luokittelu tapahtuvat `hio_reactor`-osassa. Tämä crate suorittaa vain yhden `sendfile`-kutsun: se luovuttaa kerralla jäljellä olevan määrän (`SendFileHost::TRANSFER_MAX` on `u64::MAX`). Darwin palauttaa myös `EAGAIN`-virheen tai signaalin keskeytyksen yhteydessä jo lähetettyjen tavujen määrän, jota käytetään tämän vaiheen etenemismääränä runkoon.
- Nollapituus palauttaa ennen leikkausta `Ok(0)`: `sendfile` tulkitsee tämän lähetykseksi tiedoston loppuun. Kun pituus on nollaa suurempi, `off_t`-tyypin ylärajan ylittävä siirtymä aiheuttaa `InvalidInput`-virheen, ja alue katkaistaan `off_t::MAX`:issa ilman kiertymistä negatiiviseksi siirtymäksi. Kohdekuvain käsitellään uudelleen jokaisen odotusjakson jälkeen, ja suljettu kuvain palauttaa `EBADF`:n ennen ydinkutsua.

### UDP-erä­kä­sit­te­ly ja ECN

Vaatii `udp`-ominaisuuden käytössä.

- `MacDriver` toteuttaa `UdpDriver`-rajapinnan ja sisältää synkroniset asetukset (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asynkroniset yksittäisen paketin ja erän lähetys- ja vastaanotuspisteet (`udp_recv_from`, `udp_recv_connected`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) sekä ei-estävät nopeat polut (`try_recv_from`, `try_recv_connected`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Erän yläraja määräytyy erän kapasiteetin perusteella. `recvmsg_x` ja `sendmsg_x` ratkaistaan `dlsym(RTLD_DEFAULT, ...)`-kutsulla ensimmäisellä käytöllä omistavan silmukkauskäyden ja käsitellään lokaalisti säilytettynä; erien tulospisteet eivät siten lue atomimuuttujia. Jos symboleita ei löydy tai ne palauttavat `ENOSYS`, `ENOTSUP` tai `EOPNOTSUPP`, palautetaan paketti kerrallaan `recvmsg`- ja `sendmsg`-poluille. Viritysdebuggissa `HIO_MAC_UDP_NO_MSG_X`-muuttujan asettaminen pakottaa paluupolun; muuttuja ja symbolit luetaan silmukkauskäydeltä vain kerran.
- `udp_send_connected` ja `try_send_connected` jättävät kohdeosoitteen pois yhteydessä olevassa soketissa, jotta XNU ei hylkäisi eksplisiittistä osoitetta virheellä `EISCONN`; `udp_recv_connected` ja `try_recv_connected` jättävät lähtöosoitteen pois ja palauttavat vain tavumäärän, mikä vastaa ytimen yhteydessä olevan soketin semantiikkaa.
- `MsghdrX` julistetaan XNU:n `struct msghdr_x`:n mukaisesti, ja käännösajan väitteet kiinnittävät julkisen `msghdr`-rakenteen jokaisen kentän offsetin sekä koko rakenteen koon ja alignerin XNU-rakenteeseen.
- Vastaanottaja lukee paketittaisen liikenneluokan `IP_RECVTOS`- tai `IPV6_RECVTCLASS`-ominaisuudella ja ottaa alimmat kaksi bittiä ECN-merkiksi; `set_tos_ecn` kirjoittaa `IP_TOS`:iin ja `IPV6_TCLASS`:iin.
- Liitetyn sovitin­ta kohdistuvan erälähetyksen yhteydessä `getpeername`-kutsulla luetaan vastapuoli ja verrataan paketti kerrallaan; epä­sovitu­su­teessa raportoidaan `EISCONN`, jotta `sendmsg_x` ei hiljaisesti ohita kohde­osoitetta liitettyn polulla.
- `set_gro` hyväksyy pyynnön mutta ei suorita yhteen­liit­tämistä; `gso_max_seg` palauttaa 1; `udp_send_gso` luovuttaa jokaisen osan erillisen datagrammin­a erä­kutsulle.

### Unix-domain-sovittimet

Vaatii `uds`-ominaisuuden käytössä.

- `MacDriver` toteuttaa `UdsDriver`:n ja tarjoaa `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ja `uds_shutdown`.
- Polun on oltava tyhjää eroava tiedostojärjestelmän polku: abstrakti nimi, jonka ensimmäinen tavu on NUL, hylätään, sisäinen NUL tai polku, joka yhdessä loppu-NUL:in kanssa ei mahdu `sun_path`:in pituuteen, tuottavat virheen; koodauksessa kirjoitetaan `sun_len`, ja pituus kattaa osoiteruudun, polun ja loppu-NUL:n.
- `uds_bind`-toiminnossa `EADDRINUSE`-virheen kohdalla suoritetaan ensin datagrammi­vilkaisu polkua kohti: vain vanhentunut merkintä, joka on yhä sovitintiedosto ja palauttaa `ECONNREFUSED`:n, poistetaan ja yritetään uudelleen; aktiivinen kuuntelija, tavallinen tiedosto, hakemisto ja symbolinen linkki jätetään sellaisiksi.

### Käsikäsitteiden viiväytetty vapautus

- Hakemistovalvontien ja liitämisvalvontien käsikäsitteet, kun silmukan tila on lainassa, tuhoutuvat ja luovutetaan lokaaliin `hio_slab::DeferQueue`-viiväytysjoukkoon; seuraava `submit_wait`-kierros sulkee ne. Käsikäsite pidetään auki, kunnes `EV_DELETE` on valmis, jotta ei vahingossa tuhottaisi uutta valvontaa, joka käyttää samaa kuvailevaa symbolia.
- `MacSignal` tuhoutuu, kun silmukan tila on lainassa, ja työntää paikan ja sukupolumerkin lokaaliin viiväytysjoukkoon; seuraava `submit_wait`-kierros viimeistelee paikan vapautuksen, `EV_DELETE`-kutsun ja prosessin tason armittamislaskurin vähennyksen. Kun silmukka suljetaan, silmukkaan jääneet jonotelmät hylätään suoraan, koska sammutus on jo vapauttanut kaiken.
- Kun socketien vapautusjono on tyhjä, ohitetaan heikkojen viittausten aleneminen ja omistajan vertailu, tyhjät kierrokset eivät enää maksa tätä ylikustannusta.
- `MacDirWatch` tuottaa vain hakemistotason likaistumistapahtumia (`name` on tyhjä, nolla kestonallokointia), ja kutsujava käyttää `FsBulkDirDriver`-ajajaa uudelleenskannaukseen; XNU:n `EVFILT_VNODE` ei palvella alitason tiedostonimiä, joten käsittelytunnus ei tallenna polkua eikä sisällä tilannekuvatilaa. Kun tilataan vain `RENAME`-tapahtumia, tilataan samalla hakemiston `NOTE_WRITE`-tapahtumia; hakemistossa tapahtuva kohteen nimenmuutos tuottaa yhden tyhjällä nimellä varustetun `RenameTo`-uudelleenskannausvihjeen.
- Kiinnitystaulukon `getfsstat` ja jokaisen kiinnityspisteen `pathconf` ohjataan kokonaan `MacDriver::fs_poolille`; verkkokiinnityksillä tai lepotilassa olevilla ulkoisilla kantoilla tapahtuvat estävät kutsut eivät pysäytä tapahtumakierron säiettä.
- Asennuksen valvonta rekisteröi ensin `EVFILT_FS`-seurannan `mount_watch_open`-funktiossa, ja ensimmäinen `mount_watch_next`-kutsu luo vain lähtötason; tämän jälkeen jokaisella kierroksella tyhjennetään ensin `dirty`-lippu, otetaan uusi tilannekuva ja tehdään ero-yhdistäminen, ja vain muutosten puuttuessa odotus keskeytetään. Tilannekuvan aikana saapuvat ilmoitukset herättävät seuraavan kierroksen välittömästi sen sijaan, että ne menettäisiin. Saman käsittelytunnuksen samanaikaiset odotukset saavat tilannekuvajärjestelyn lähetysjärjestyksen mukaisesti; vanha tilannekuva, joka palautetaan vasta uuden tilannekuvan jälkeen, hylätään, eikä lähtötasoa palauteta taaksepäin.
- Hakemiston odotukset rekisteröivät herättäjän odotustunnusten perusteella: ensimmäinen odotus käsitellään suoraan paikan päällä, ja vasta kilpailutilanteessa käytetään laiskasti `GenSlab<Waker>`-rakennetta; peruutuksessa poistetaan vain omat rekisteröinnit, ja tapahtuma herättää kaikki elossa olevat odotukset, mutta `pending`-arvon ottaa silti vain yksi odottaja; asennuksen odotuspaikat rekisteröivät `WaitSet`-rakenteen odottajien perusteella, ja samanaikaiset odotukset sekä peruutukset poistavat vain omat rekisteröinnit.
- `dir_watch_close` ja `mount_watch_close` tarkistavat käsittelytunnuksen omistajan; `MacDriverin` rajat ylittävät kutsut palauttavat `InvalidInputin`; käytetyt käsittelytunnukset vapauttaa edelleen niiden omistajakierto niiden destruktorissa.

### Tiedostotoiminnot ja levytyöpohja

`fs`- tai `watch`-ominaisuus on otettava käyttöön; `watchin` hakemistojen ja kiinnitystaulukoiden skannaukset käyttävät samaa levyreservuaaria.

- `MacFile` tarjoaa `raw_fd`, `AsRawFd` ja `Debug`. Deskriptori tallennetaan `Rc<OwnedFd>`-muodossa; käynnissä olevat toiminnot pitävät omia kopioitaan, ja tulevaisuuden kappaleen peruuttamisen sekä käsittimen hylkäämisen jälkeen sulkeminen hoituu viimeisen haltijan toimesta.
- `hio_fsblock::FsPool` käynnistyy tarpeen mukaan `MacDriver::fs_pool`:n kautta. `submit` palauttaa `FsFuture`:n, `submit_batch` palauttaa syöttöjärjestyksessä järjestetyn `Vec<FsFuture<R>>`:n, tulokset ovat kaikki `(FsOutcome, R)`; `live_slot_cnt`, `in_flight_cnt`, `skipped_cancel_cnt` ja `worker_qos` tarkkailua varten.
- `FsOp` tarjoaa `nop`:in, `callback`:in sekä epäturvalliset rakennus­menetelmät `read_at` ja `write_at`, jotka edellyttävät kutsujan varmistavan deskriptorin ja puskurin eloonjäämisen. Jos tulevaisuuden kappale hylätään liian aikaisin, renkaan paikan peruutuksilippu katkaisee suorituksen, ja hylätty taakka pysäytetään paikan viereen, missä ydinviela vapauttaa sen, kun valmiustapahtumat tyhjennetään.
- Ydin- ja työvielen välillä on kaksi 256 paikan yksituottaja-yksikuluttaja-renkautta, joiden kaksi indeksiä kukin vie yhden 128 tavun välimuistirivin; työviela suorittaa `SeqCst`-aitauksen ennen nukkumista ja ydinviela ennen ovikello­kutsua, jotta ARM64:llä ei tapahtu tallennuksen ja latauksen uudelleenjärjestelyä, joka menettäisi herätyksen. Työviela käsittelee operaation panikoinnin ja julistaa virhevalmiuden, jotta renkaan paikka ei menetetäisi pysyvästi.
- `MacDriver` toteuttaa `FsDriver`:n: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, oletus `file_drop`, sekä `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Darwinissa ei ole `O_DIRECT`:iä, `Cap::direct_io` on tosi, avattaessa `F_NOCACHE` asetetaan sulkeakseen kuvan yhdistetty välimuisti, vihjeen hylkäys aiheuttaa avauksen epäonnistumisen; `no_cache` sulkee välimuistin vain parhaan tietämän mukaan. Tavalliset luvut ja kirjoitukset annetaan työjärsille `pread`- ja `pwrite`-kutsujen kautta, yksittäinen pituus ei ylitä `i32::MAX`:iä; `O_APPEND`-lisäyksiä käyttävät käsittelyt käyttävät `write`:tä, koska XNU hylkää lisäyksen merkityksen `pwrite`:ssä.
- `file_sync`:ssä `SyncMode::Data` ja `SyncMode::Barrier` käyttävät `F_BARRIERFSYNC`:ää ja `SyncMode::Full` käyttää `F_FULLFSYNC`:ää; jos levyosio ei tue kyseistä komentoa, palataan `fsync`:iin. `fs_sync_dir` avaa hakemiston `O_DIRECTORY`-lipulla ja suorittaa `F_FULLFSYNC`:n.
- `file_alloc` pyöristää ensin `[off, off + len)`:n ulospäin `io_align`-arvolla, sitten käyttää `F_PREALLOCATE`:tä ja `F_PEOFPOSMODE`:a varataksensa kohteen loppuun, vaatiin yhtenäisyyden ensin, epäonnistuessaan poistaen yhtenäisyyden ja yrittäen uudelleen; pyöristyksen ylittäessä `i64::MAX`:n alkuperäinen välialue säilytetään rajan tarkistusta varten, alun perin rajan ulkopuolelle joutuvat pyynnöt palauttavat virheellisyyden, ei kiertymistä.
- `F_NOCACHE`:lla avatut kuvat eivät kulje yhdistettyä välimuistia, luku- ja kirjoituspuskuja sekä tiedostovälialueita tulisi sijoittaa `io_align`-rajoille; pusku puolelle taataan `hio_buf::AlignedBuf`:lla, `file_advise` käyttää `F_RDAHEAD`:tä jatkuvaa esilukua varten, `Advise::DontNeed` palautuu suoraan.

### Ei-macOS-ristikohtaus

Muuilla kuin macOS-tavoitteilla takapää-, verkkomoduuli ja tiedostomoduuli eivät käännellä, `platform`-moduuli puuttuu, crate sisältää vain tyhjän juurimoduulin. Ylätyöpöytä voi siten tehdä alustojen välisen käännöksen ja tarkistukset Linux-, Windows- ym. ympäristöissä.

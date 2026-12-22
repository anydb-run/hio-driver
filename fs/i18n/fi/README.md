# hio_fs

hio:n asynkinen tiedostojärjestelmätaso.

Se kattaa tallennusmoottorin kaikki levymuut vaatimukset yhden avauksen, parin osoitetun siirron ja joukon vapaatoimintojen avulla: siirton osoitteen mukainen luku ja kirjoitus, kolmitasoinen pysyvyys, tilan varaaminen, välimuistiohjeet, hakemistoluoonti, uudelleennimeäminen ja luettelu.

Koko rajapinnassa ei ole yhtäkään käyttöjärjestelmäkohtaista ehto-compilea; samat kutsut ajavat sekä muistisimulaation että kqueue-, io_uring- ja IOCP-taustapään.

Avausvaihtoehdot sitoutuvat johonkin kuljettajaan ja palauttavat suoraan `File`:n. `File` toteuttaa osoitetun vuokrauksen traitin, jolloin yleiset apurit eivät tarvitse tiettyä kuljettajatyppiä.

`DirectBufWriter` koota rajuista leikkauksista mistä tahansa pituudesta kokonaisia sektoreita ja kirjoittaa ne tiedostoon, joka on avattu välimuistittomassa tilassa. `FileBufReader` ja `FileBufWriter` lainaavat välimuistipoolista kerrallaan vain yhden lohkoon, ja käsitteellä ei ole varauksia, kun sitä ei ole käytössä.

`send_file` käynnistää ytimen siirron vain, kun tiedosto ja socket kuuluvat samaan kuljettajaan; `send_file_fallback` tarjoaa pölöityn välityksen taustapäille, joissa ei ole sendfilettä.

Kaikilla polkuparametreilla on omat itsenäiset elinkaarensa. Lyhytelinikäiset paikalliset polut voi luovuttaa suoraan mihin tahansa toimintoon ilman kuljettajan lainan pidentämistä.

Oletuksena `std` on käytössä, ja kirjasto tarjoaa kätevät rajapinnat `Path`/`OsString`-tyyppien käsittelyyn sekä kaksisuuntaiset muunnokset `std::io::Error`:iin. Kun `std` on poistettu käytöstä, rakennetaan `no_std + alloc`-tilassa ja polut välitetään `PathArg`:n kautta. `ext` ottaa käyttöön laajennetut metatiedot, välikorot, hajautettu–kerätty-I/O:n ja linkkausoperaatiot; `watch` ottaa käyttöön `FileWatch`:in. Molemmat edellyttävät `std`:n käytössä olemista.

## Suorituskyvyn arviointi

${ ./bench.md }

## Keskeiset piirteet

- Kuljettaja on konteksti: `OpenOpt::new(driver)` muistaa kuljettajan ja `open` palauttaa suoraan `File`:n; `File` toteuttaa sekä `AsyncReadAtRentin`, `AsyncWriteAtRentin` että `AsDriverFile`:n – osoitteen mukainen luku ei siirrä osoitinta, ja useat lukijat voivat jakaa saman käsitteen.
- Kolmitasoinen synkronointi: `sync_data` tyhjentää vain datan, `sync_barrier` luo metatiedotkin levylle ja `sync_all` ulottuu laitteen kirjoitusvälimuistin yli (macOS:ssa `F_FULLFSYNC`).
- Ajaton sektorien kokoaminen: `DirectBufWriter` säilyttää sisäisesti sektorin mukaan tasattu välimuistin; täyden sektorin kirjoitettuaan se tyhjennetään välittömästi levylle. `flush` täyttää viimeisen lohkon `FlushMode`:n mukaan – joko nollatäytöllä tai lukemalla alkuperäinen sektori takaisin ja säilyttämällä sen peräpään tavut. Lämpimällä polulla ei ole joukkomatrikkia.
- Poolitu striimaava luku ja kirjoitus: `FileBufReader` ja `FileBufWriter` lainaavat lohkot [BufPool](https://docs.rs/hio_buf):sta tarpeen mukaan, palauttavat ne tyhjetessä, ja tyhjät käsitteet eivät vie muistia.
- Ylisyöpiloton kopioiton: `send_file` asettaa vaatimuksia vain `SendFileDriverille`, `AsDriverFilelle` ja `AsDriverSockille`; se tarkistaa ensin, että tiedosto ja socket tulevat samasta kuljettajasta, ja luovuttaa sitten taustapään käynnistämään `sendfile`-, `SPLICE`- tai `TransmitFile`-siirron; tämä pakkaus ei siten riipu mistään verkkoprotokollopaketista.
- Käsittelyn lineaarinen omistusoikeus: `close` kuluttaa käsittelyn ja odottaa ajurin asynkronista sulkemista; tuhoaminen puolestaan vapauttaa käsittelyn synkronisesti kutsuvassa säieessä `file_drop`:n kautta – ei allokaatiota, ei riippuvuutta suorittimesta.

## Tiedostorakenne

- `src/error.rs`: `FsError`:n `Io`, `InvalidSectorSize` ja `DriverMismatch`-haarat, `Result`-alias sekä muunnos `std::io::Error`:iin.
- `src/opt.rs`: `OpenOpt`in ketjutettava rakentaja: luku ja kirjoitus, luonti, eksklusiivinen luonti, katkaisu, liittäminen perään, suora kirjoitus, välimuistiton tila ja oikeusbitit.
- `src/file.rs`: `File`n avaus, osoitetut siirrot, täyttöluenta ja tyhjennyskirjoitus, synkronointi, katkaisu, varaaminen, ohjeistus, metatiedot ja sulkeminen.
- `src/op.rs`: Koko tiedoston luku- ja kirjoitustoiminnot sekä hakeminhallinnan vapaatoiminnot, jotka ottavat kuljettajan ja polun.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` ja `DEFAULT_MAX_INFLIGHT_COST`, rajoittaa käynnissä olevien tavujen määrän I/O-luokan mukaan.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` ja `FileBufWriter`, jaettu keskeytysuudelleenyritys ja väliaikainen silmukka.
- `src/ext.rs`: `ext`-toiminnallisuuden laajennetut operaatiot, mukaan lukien aikaleimot, inode-tunnisteet, välikorot ja kovatelkkaukset sekä symboliset linkit.
- `src/watch.rs`: `watch`-toiminnallisuuden `FileWatch`, joka rajoittaa hakemistovalvonnan yhden tiedostonimen valvontaan.
- `src/send_file.rs`: `send_file` ja `send_file_fallback`.
- `examples/fs_direct.rs`: Täydellinen demo, jossa välimuistitonta kirjoitusta tehdään epätasoilla lohkoilla ja tulokset luetetaan takaisin ja tarkistetaan pölöytyneen lukijan kautta.

## Käyttö ja rajapinta

Seuraava täydellinen ajettava esimerkki vastaa `examples/fs_direct.rs`:tä:

```rust
//! Kirjoita parittoman pituuden kappaleita ei-puskotuun tiedostoon sektorikohtaisella kirjoittajalla ja lue ne takaisin poolitullaan lukuun.
//!
//! Simuloitu päätepää säilyttää koko esimerkin muistissa, joten sitä voi ajaa missä tahansa ympäristössä ilman todellisia kuvauksia. Jokainen future
//! ajetaan pienen silmukan avulla alla, ilman suorittimen kratea.

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// Kirjoittajalle annettujen kappaleiden pituudet, ei yhdenkään ole sektorikohtainen.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Hakemisto, johon esimerkki kirjoittaa.
const DIR: &str = "/demo";

/// Pollaa `fut`:ia silmukan vaiheiden välillä ja aja se loppuun.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // Simuloitu päätepää hylkää ei-puskotun avauksen, kunnes päätepää julistaa tuen.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Minkä tahansa pituuden kappaleet, jotka striimaataan koko sektoreiksi.
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // Leikkaa viimeisen sektorin nollatäyte logiikkaiseen pituuteen.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Lue takaisin kerralla yhden poolilohkon kautta, saadaan täsmälleen ne tavut.
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## Rajapinta

### Avaus

Jokainen `OpenOpt`-menetelmä kuluttaa ja palauttaa rakentajan; `open` lainaa rakentajan ja suorittaa avauksen. `direct(true)` vaatii, että taustapää tukee välimuistitonta siirtoa natiivisesti; jos laite ei pysty täyttämään tätä, avaus epäonnistuu välittömästi sen sijaan, että palautettaisiin hiljaisesti sivuvälimuistiin, joten kutsujan paluureitti on aina saavutettavissa.

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt` noutaa alimman `hio_trait::OpenOpt`:n ja `driver` sitoutuneen kuljettimen.

### Osoitettu siirto ja tallennushallinta

`File::read_at` ja `write_at` suorittavat kummassakin yhden siirron ja palauttavat todellisen tavumäärän sekä puskurin. `read_exact_at` ja `write_all_at` toistetaan sisäisesti, ja jokaisella kierroksella vain vielä käsittämätön osuus luovutetaan saman puskurin näkymään, ilman tavujen kopiointia koko prosessin aikana. `readv_at` ja `writev_at` edellyttävät, että driveri toteuttaa `FsExtDriver`:n, ja ne hyväksyvät hajautettu–kerätty-puskureita ja kutsutaan `&self`-tilassa; `read_to_end(off, prealloc_max)` lukee osoitetusta siirrostusta tiedoston loppuun.

`sync_data`, `sync_barrier` ja `sync_all` vastaavat kolmea persistoinnin tasoa; `set_len` katkaisee tai laajentaa, `allocate` varaa tilaa ilman tiedoston pidentämistä, `advise` ilmoittaa pääsytilan, `stat` lukee metatiedot, `close` kuluttaa käsittelyn ja odottaa vapautumista; tuhoaminen puolestaan palauttaa synkronisesti `file_drop`:n kautta – kummassakaan reitissä ei vuoda kuvaajia.

`File::open` avaa vain lukuun, `File::create` avaa kirjoittamiseen ja katkaisee, `File::from_raw` ottaa haltuunsa taustapään jo avatun käsittelyn.

### I/O-suunnittelu

`IoSched` rajoittaa käynnissä olevien tavujen määrän `IoClass`:in ja `IoOpKind`:in mukaan; budjettia ylittävät pyynnöt pidetään odottamassa, ja suoritetaan vasta kun aiemmin valmis I/O palauttaa kiintiön.

- `new(max_inflight_cost)` ja `with_default` luovat suunnittelijakoneen; `DEFAULT_MAX_INFLIGHT_COST` on 4 MtB.
- `acquire` palauttaa `IoPermitFut`:in, ja kun `IoPermit` on saatu, operaatio voidaan aloittaa.
- `read_at`, `write_at`, `readv_at` ja `writev_at` suorittavat sallituissa rajoissa vastaavat kiinteän pisteen siirrot. Kaikki neljä ottavat vastaan vain `&File<D>`, ja eri siirtymiin kohdistuvat luku- ja kirjoitustoiminnot samalla tunnisteella voivat tapahtua rinnakkain. `readv_at` ja `writev_at` edellyttävät lisäksi `FsExtDriver`-rajapintaa.
- `set_share`, `share` ja `set_class_cfg` säätävät kunkin I/O-luokan osuudet ja kustannusparametrit.

### Laajennetut operaatiot

Kun `ext` on otettu käyttöön, `hio_fs::ext` tarjoaa `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` ja `unsafe fn from_raw`. Välikorot ja linkkausoperaatiot edellyttävät `FsExtDriver`:n.

Kun `watch` on otettu käyttöön, `FileWatch::open` vastaanottaa driverin, polun ja `WatchFilter`:n; `next` kirjoittaa hakemistotapahtumaa kutsujan tarjoamaan `Vec<DirEvent>`-rakenteeseen, ja `close` vapauttaa valvonnan.

### Sektorikirjoitus

`DirectBufWriter::new` käyttää 4 kt:n sektoreita; `with_sector` hyväksyy vähintään 4 kt:n kaksipotentin, ja virheellinen arvo palauttaa `FsError::InvalidSectorSize`:n.

`write` hyväksyy leikkauksen mistä tahansa pituudesta; täyden sektorin kirjoitettuaan se tyhjennetään levylle. `flush` täyttää viimeisen lohkon, jonka jälkeen kirjoittaminen voi jatkua. `close` täyttää, katkaisee tarvittaessa kirjoitettuun pituuteen ja sulkee. Kirjoitusvirheen tapahtuessa sektori säilyy sisäisesti väliaikaisesti, ja seuraava `write` tai `flush` yrittää sitä uudelleen ensin – kutsujan ei tarvitse lähettää sitä uudelleen.

`flush_mode` valitsee täyttöstrategian: `FlushMode::ZeroPad` täyttää vain nollilla; `FlushMode::ReadModifyWrite` lukee ensin alkuperäisen sektorin takaisin ja säilyttää loogisen lopun jälkeen olevat tallennetut tavut. `sync_on_flush` saa jokaisen levylle tyhjennyksen ulottua laitteen kirjoitusvälimuistiin. `exact_len` tekee tiedoston pituudesta loogisen kirjoituksen pituuden – tämä toimii vain nollatäytön yhteydessä, sillä lue-muuta-ja-kirjoita on tarkoitettu juuri sektorin peräpään säilyttämiseen.

### Pölöity virtaava luku ja kirjoitus

`FileBufReader::new` käyttää 64 kt:n lohkoja; `with_class` määrää `SizeClass`:in. `fill_buf` lainaa nykyisen ikkunan, `consume` palauttaa kulutetun etuliitteen, ja `read` sekä `read_exact` kopioivat suoraan kutsujan leikkaukseen. Ikkunan tyhjennessä välimuisti palautetaan välittömästi; `release_idle` palauttaa lukemattoman ikkunankin välimuistipooliin ja vetää tiedostosiirron takaisin lukemattomiin tavuihin, jotka seuraava luku hakee uudelleen.

`FileBufWriter::new` ja `with_class` toimivat samalla tavalla. `write_all` siirtää tavut väliaikaisesti pölölohkoihin ja lähettää ne, kun lohko täyttyy; `flush` lähettää jäljelle jäävät tavut ja palauttaa välimuistin. Lyhyt luku jatkuu siirrosta, josta se pysähtyi; `Interrupted` yritetään uudelleen sisäisesti, ja välimuistilohkoja ei lainata uudelleen.

Välimuistittomia tiedostoja varten käytä `DirectBufWriter`:iä: pölöity kirjoittaja voi lähettää `flush`:ssä alle yhden sektorin pituisen määrän.

### Kopioiton tiedonsiirto

`send_file` hyväksyy `AsDriverFile`:n ja `AsDriverSock`:in; sen tarkistettua, että molemmat kuuluvat samaan kuljettajaan, se toistaa ytimen siirtoja, kunnes pyydetty määrä on toimitettu tai tiedoston loppu on saavutettu, ja palauttaa todellisen siirretyn tavuluvun.

`send_file_fallback` on tarkoitettu siirtoihin, joissa on vain `AsyncWriteRent`: lainaa 64 kt:n lohkoja välimuistipoolista, lukee ja kirjoittaa ne, ja palauttaa lohkon jokaisen lähetyksen jälkeen. Jokaisen lukuoperaation kirjoitettavissa oleva alue rajataan pyydettyyn väliin – kuljettaja ei lue tämän välin ulkopuolelta.

### Vapaatoiminnot

`read` lukee koko tiedoston, `write` ylikirjoittaa koko tiedoston, `metadata` lukee polun metatiedot; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` ja `read_dir` vastaavat samannimisiä hakemistoimintoja; `list_file_li` palauttaa vain hakemossa olevien tavallisten tiedostojen nimet.

## Suorituskyvyn arvioinnin erittely

${ ./bench/detail.md }

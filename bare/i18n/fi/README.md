# hio_bare

hion bare-metali- ja unikernel-takapuolet. Se korvaa käyttöjärjestelmäsovitukset yhdellä lautasen koodin tarjoamalla `BarePlatHook`-komponentilla: monotoninen kello, `wfi`-pitkäuni ja ydinten väliset katkaisut sekä kaksi suorituskiertoa lohkolaitteille ja verkkokorteille. Alueomaiset kyvyt kuten levyjen luentelu, kiinnityksen kuuntelu, jaettu muisti, tehtäväeristys, konsoli ja signaalit liitetään modulaaristen aluekoukkujen kautta, joten kaikkia laitteita ei tarvitse tunkea samaan rajapintaan.

Kuljettimet riippuvat vain `core`:sta ja `alloc`:sta, ja ne kääntyvät suoraan `target_os = "none"`:lla. Toimittamiset kuuluvat yhä kierrossäikeelle: runtime noutaa deskriptorit toimittamajonosta ja ohjelma laitetta, ja laite tarkistaessaan palauttaa `BareDoneItem`:n hookin valmiusrinkiin. Hook suorittaa vain allokaatiottomia, lukittomia keskeytyspuolen toimintoja. Alueelliset hookit suoritetaan synkronisesti omistajaydintä, niissä voi pidätä lautasen lukkoja lyhyesti, mutta niitä ei saa estää tai nukkua.

## Ydintoiminnot

- Kaksi toimittamaringkiä ja kaksi valmiusrinkiä: lohkolaitteen ja verkon pyynnöt jonotetaan erikseen, lautasen koodi noutaa deskriptorit jonon mukaan, ja keskeytyspuoli palauttaa valmiudet slot-avaimen mukaan.
- Slotitaulun kasvu tarpeeseen: kuljettimen käynnistyessä ei varata slotteja etukäteen; kapasiteetti kasvaa sivu sivulta ensimmäisestä kirjoituksesta asti `sq_cap`-rajaa saakka, ja slot-osoitteet pysyvät vakaana deskriptorin koko elinkaaren ajan.
- Epoch-ohjattu uudelleenkäyttöestö: slotin vapautuessa epoch nostetaan, ja tehtäväperuutuksen jälkeen myöhässä tulevat valmiudet lasketaan vanhentuneiksi epoch-eron vuoksi, eivätkä ne osu uudelleenkäytettyyn slotiin.
- Nollatappioherätys: herätystunnus ja suoritusluku pakataan yhteen `AtomicU64`-muuttujaan, jolloin yhdellä CAS-toiminnolla otetaan ilmoitus omaksi ja siirrytään seuraavaan sukupolveen. Ennen nukkumaanmenoa vahvistus tehdään samassa kriittisessä alueessa; pitkiä odotuksia varten käytetään `wfi`-ohjausta yhdessä ydinten välisten katkaisujen kanssa.
- Ortogonaaliset ominaisuudet: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` ovat kukin itsenäisiä; kaikki on oletusarvoin suljettu, ja ne voi yhdistellä vapaasti käännöksiin `aarch64-unknown-none`- ja `x86_64-unknown-none`-tavoitteille.
- Liitettävät aluetunnisteen hookit: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` liitetään menetelmällä `BareDriver::set_*_hook`; puuttuessa hooki saa vastaavan kyvyn palauttamaan arvon `Unsupported`, ja `cap()` sammuttaa kyseisen kyvyn.
- Käsittelyn omistustarkistus: asennuksen ja signaalien seuranta-käsittelyt sisältävät omistajatunnisteen; toiselle kuljettimelle luovutettaessa palautetaan `InvalidInput`, ettei vahingossa toimittaisi liiottomatonta slotia.
- Ei riippuvuutta standardikirjastosta: driverien sisäiset virheet toteuttavat käsin kirjoitetun `Display`-raitaoitteen ja muunnetaan `hio_trait::IoError`-arvoiksi, säilyttäen laitteen alkuperaisen tilakoodin; alan hookit palauttavat suoraan `IoResult`-arvon, ja julkinen rajapinta ei paljasta sisäisiä virhenumeroita.

## Ominaisuusportit

| Ominaisuuden nimi   | Avaa myös     | Uudet kyvyt                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Oletuksena tyhjä   | Ei mitään           | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`, `BareFile`, `FsBulkDirDriver` ja `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm`    | Ei mitään           | `ShmDriver`, `BareShmRegion`, `BareShmHook` ja tasausvakiot                    |
| `proc`   | Ei mitään           | `ProcSpawnDriver`, `BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`, `BareRawGuard`, `BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`, `BareSignal`, `BareSignalHook`                            |

`hio_slab` otetaan käyttöön vain niissä siivuissa, jotka tarvitsevat kierrätettävän slottitaulun; `shm` ja `proc` hoituvat täysin toimialueen koukuilla, eikä tätä riippuvuutta vedetä mukaan.

## Tiedostorakenne

| Tiedosto                     | Sisältö                                                                 |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Moduulien vienti ja julkinen rajapinta.                                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` ja portabli `BareNullHook`.           |
| `src/driver/`            | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, deskriptorijonot ja tarpeen mukaan kasvava slottitaulu. |
| `src/future.rs`          | Valmiutta odottava operatiotehtävä: tila, kiinteän pituuden tulos, luku- ja kirjoituspuskuri.                 |
| `src/error.rs`           | Sisäisten virheiden luokitus ja valmiustilan dekodeeraus.                                         |
| `src/event_queue.rs`     | Asennuksen, hakemiston ja konsolin yhteinen tapahtumajono.                                   |
| `src/op.rs`              | Deskriptorin op-koodit, vaihtoehdobiitit ja valmiusliput.                                   |
| `src/fs.rs`              | `FsDriver`:n toteutus ja `BareFile`.                                       |
| `src/fs_bulk.rs`         | `FsBulkDirDriver`:n toteutus: massahakemisto ja volyymitiedot.                           |
| `src/net.rs`             | `NetDriver`:n toteutus, `BareSock`, `BareUnboundSock` ja `BareBufPool`.    |
| `src/watch.rs`           | `WatchDriver`:n toteutus, `BareDirWatch` ja hakemistotapahtumajono.                  |
| `src/mount.rs`           | `MountWatchDriver`:n toteutus, `BareMountWatch` ja hot-plug-tapahtumajono.         |
| `src/shm.rs`             | `ShmDriver`:n toteutus ja `BareShmRegion`.                                 |
| `src/proc.rs`            | `ProcSpawnDriver`:n toteutus ja lopputilan kysely.                               |
| `src/tty.rs`             | `TtyDriver`:n toteutus, `BareRawGuard` ja konsolitapahtumajono.                  |
| `src/signal.rs`          | `SignalDriver`:n toteutus, `BareSignal` ja keskeytysviivaston jakelu.                   |
| `tests/bare_sim.rs`      | Deterministinen simulaatio: valmiusinjektoinnit, ydinten välinen keskeytys, aikakatkaisut ja peruutukset.                         |
| `tests/bare_ext_sim.rs`  | Alueellisten hookien simulaatio: volyymiluenta, asennus, jakosivut, tehtävät, konsoli ja signaalit.             |

## Käyttö ja rajapinta

Lausasen koodi toteuttaa hookin ensin ja luovuttaa kuljettimen kierrossäikeelle:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Lausasen hookin runko: jokainen metodi lukee tai ohjaa vastaavaa hardwarea.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Lue lausasen ajastin
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Uudelleen tarkista herätys-epoch, sitten wfi tai hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Laukkaise ydinten välinen keskeytys
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Siirrä odottavat lohkot valmiiksi out_li:hin
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Siirrä odottavat verkkovalmiudet out_li:hin
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Kierrossäike aluksi tyhjentää väliaikaiset deskriptorit, ohjelmoi niillä laitetta, sitten odottaa valmiutta tai ydinten välistä herätystä.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Ohjelmoi lohkolaite item_li[..n]:illä.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` hyväksyy `Arc<dyn BarePlatHook>`:n; lausasen koodi voi säilyttää saman hookin käsittelyn käytettäväksi keskeytysinjektoinnissa, kun taas kierrossäikeessä pysyy `Rc<BareDriver>`.

### Kuljettimet

- `new` / `new_on`: luo kuljettimen ja herätyskäsittelyn `DriverCfg`:n mukaan, logiikkaprosessori on oletusarvona nolla.
- `with_shared_hook`: luo kuljettimen jaetulla hookilla, jotta lausasen puoli voi säilyttää keskeytysportin.
- `now_ns`: lukee lausasen monotonisen kellon, toteuttaen samalla `Clock`:in.
- `flush_submit`: siirrä väliaikaiset deskriptorit toimittamajonoon; kun `submit_all` on falsen, siirretään enintään 32 kerrallaan.
- `drain_blk_submit_li` / `drain_net_submit_li`: nouda deskriptorit laitetyypin mukaan, palauta kirjoitetun lukumäärä.
- `submit_wait`: ensin lähetetään pyyntö ja tyhjennetään kaksi suorituskiertoa. Jos suorituksia ei ole, siirrytään aikakatkaisun jälkeen `wfi`-tilaan; jos ydinten välinen katkaisu herättää, palautetaan nolla.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: keskeneräisten slottien, vanhentuneiden valmistumisten, peruutuksen jälkeen valmistumisen vapauttamien orpojen, väliaikaisten deskriptorien ja noutoa odottavien deskriptorien laskurit.
- `local_wake`: palauta tähän kierrokseen viittaava `BareWake`.
- `BareQueue` erottaa lohkolaite- ja verkkolähetysjonot; `slot_leak_cnt` raportoi slotit, joita ei ole palautettu ajurin tuhoutuessa, lautatasoisia vuototarkistuksia varten.

### Alusta ja topologia

- `BarePlatform<H>` toteuttaa `Platform`:in: `probe_topo` palauttaa yksiydinisen `BareTopo`:n, `new_driver` rakentaa hookin `H::default()`:lla; laitteet, joissa tarvitaan ajonaikaista parametreja, käyttävät suoraan `BareDriver::new_on`:a.
- `BareTopo::new` (ja `Default`) muodostaa yksiydinisen homogeenisen suorituskykytopologian, `with_cpu_li` ottaa vastaan laudan oman prosessoritaulun; `pin_current` tallentaa nykyisen ytimen, `pin_verify` tarkistaa tallennuksen.
- `BareWake` toteuttaa `RemoteWake`:n: `wake` lisää herätystunnusta ja laukaisee ydinten välisen katkaisun; `wake_from_core` asettaa vain käsittelymerkin, jos lähdeydin on jo omistava ydin, eikä laukaise katkaisua.

### Tiedostojärjestelmä

Kun `fs` on käytössä, toteutetaan `FsDriver`; käsittelyn tyyppi on `BareFile`, ja `Cap::direct_io` on tosa.

- Avaa, lue, kirjoita, sync, pituuden muutos, ennallosaaminen, pääsyviite ja sulje kulkevat kaikki lohkotoimittamajonon kautta; puskurit ja polut on tehtävässä pidettyä valmiuteen asti.
- `file_stat` ja `fs_stat` kopioivat laitteen palauttaman `FileStat`:in slotin tulopuskurista; tulopuskuri on kiinteästi 128 tavua.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` ja `fs_sync_dir` palauttavat vain tilan.
- `fs_read_dir` palauttaa `Unsupported`:n: hakemistomerkinnät sisältävät muuttuvan pituuden tiedostonimet, joita kiinteän pituuden deskriptorin ABI ei voi esittää; laitteen on määriteltävä oma merkimuoto.

### Verkko

Kun `net` on käytössä, toteutetaan `NetDriver`.

- `sock_open` varaa soketin numeron ja lähettää ohjausdeskriptorin verkon toimittamajonoon; vaihtoehdobiitit löytyvät `op`-moduulista; `sock_adopt` muuntaa liittämätön käsittelyn kierrosomistajalle kuuluvaksi `BareSock`:iksi.
- `buf_pool_new` palauttaa `BareBufPool`:n ja kirjaa palasumman ja palakohtaisen tavumäärän; jos palasumma tai palakohtainen tavumäärä on nolla, hylkää. `ManagedBuf` on `Vec<u8>`.
- `sock_close` kulkee verkon valmiusringin kautta ja palauttaa käsittelyn valmiutettaessa.

### Seuranta

Kun `watch` on käytössä, toteutetaan `WatchDriver`.

- `dir_watch_open` tallentaa polun ja suodatusbiitit, hylkää tyhjän suodatteen; kun laite noutaa hakemistomuutoksen kierrossäikeessä, se kutsuu `inject_dir_event`:iä, ja kuljettimen lukitsee tapahtuman ja herättää vastaavan tehtävän.
- Seurannan käsittelyn tuhoaminen puhdistaa omat tapahtumansa ja odottajansa; myös ilman eksplisiittistä `dir_watch_close`-kutsua ei jää jälkeä.
- `dir_watch_next` noutaa kerralla kaikki kyseisen kuuntelun tapahtumat; samaa kuuntelua voivat odottaa useat tehtävät samanaikaisesti, jokainen odotus rekisteröidään erikseen, ja peruutus poistaa vain itsen jättämättä jäljelle tapahtumia.
- `dir_watch_close` on idempotentti; suljetuksen jälkeiset tapahtumia hylkäätään, ja myöhemmät odotukset palauttavat `Closed`:in.
- `proc_wait_exit` ja `raw_fd_wait` käyttävät verkko-suorituskiertoa ja purkavat vastaavasti poistumistilan ja valmiusmerkin. Raakatunnistimen kuuntelukäsittely on `BareRawHandle`. Kun aliprosessi poistuu, lauta lähettää verkko-suorituskierteeseen `PROC_WAIT`-suorituksen; synkronista kyselyhaaraa ei ole.

### Alueelliset hookit

Toimialuekoukut tallennetaan ajuriin muodossa `&'static dyn`, ja ne asennetaan `set_*_hook`-funktiolla. Asentamattomat koukut saavat vastaavan kutsun palauttamaan `Unsupported`, ja `IoDriver::cap()` tyhjentää vastaavan bitin; `CAP`-vakio heijastaa edelleen käännönaikaisia ominaisuuksia. `BareNullHook` on täysin tyhjä toteutus alustakoukuista, ja sitä käytetään testeissä sekä sellaisissa lautakäynnistyksissä, joissa laitteistoa ei ole vielä kytketty.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` ja `volume_info` tukevat `FsBulkDirDriver`:iä; `mount_list` antaa asennuksen seurantaan alkuhetkin. Hakemistomerkinnät tuotetaan lausasen vainluku-volyymikerroksen suoraan, ei lohko-deskriptoreiden kautta.
- `MountWatchDriver` (`watch`): `mount_watch_open` siemenöi hetkikuvan hookilla ensimmäisellä avaamisella; kortti raportoi kuumäytön `inject_mount_event`-kutsulla, ajuri päivittää hetkikuvan ja herättää kaikki odottavat tehtävät, samaa kuuntelua tuetaan usean yhtäaikaisen odotuksen kanssa. Kun yhden kuuntelun puskereita on yli 8, ne taitetaan yhdeksi `Overflow`-tapahtumaksi ja kutsujan on luettava uudelleen `mount_list`. Käsittelytunniste kantaa omistajan tunnistemies, siirto toiseen ajuriin palauttaa `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` palauttaa varatusta fyysisten sivujen altaasta suoran kuvauksen perusosoitteen ja fyysisen kahvan; ajuri tarkistaa tasauksen ja pituuden, ja `BareShmRegion` palauttaa kiintiön `shm_free`-funktiolla tuhoutuessaan. Oletustasaus on 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` tukee 16 KiB:iin asti (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` ottaa `shm_adopt`-funktiolla haltuunsa siirretyn alueen ja palauttaa oletuksena `Unsupported`.
- `BareProcHook` (`proc`): `spawn` palauttaa pid:n ja standardivirtaputkien käsittelyt, `signal` lähettää `ProcSignal`-tapahtuman. Kun aliprosessi poistuu, lauta lähettää verkko-suorituskierteeseen `PROC_WAIT`-suorituksen, jonka `proc_wait_exit` purkaa `ProcExitStatus`-tilaksi.
- `BareConsoleHook` (`tty`): `info` palauttaa `TtyInfo`n ja `set_raw` palauttaa vaihdon edeltäneen raaka-tilan; `BareRawGuard`in tuhoaja palauttaa tilan tarkasti, ja se voidaan upottaa turvallisesti. Kortti raportoi näppäinpainalluksen, keskeytysnäppäimen tai ikkunan koon muutoksen `inject_tty_event`-kutsulla, `tty_next_event` herättää kaikki odottavat tehtävät ja samaa konsolia tuetaan usean yhtäaikaisen odotuksen kanssa; yhden tapahtuman yläraja on `BARE_TTY_EVENT_MAX` ja tapahtumatyyppit ovat `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): katkaisukäsittelijä asettaa vain atomisen bittikuvion, ja `take_pending` tyhjentää sen kierrätysytimellä. Ajuri lukitsee kunkin signaalin sitä pyytäneeseen kuuntelijaan ja herättää tehtävän; toistuvat signaalit yhdistetään. `inject_signal` mahdollistaa kierrätyskaistan suorittaman välittömän lähetyksen. Kuuntelukäsittely tarkistaa omistajuuden samoin; ulkoinen käsittely palauttaa `InvalidInput`-virheen.

## Deskriptorin ABI

`BareSubmitItem` on `#[repr(C)]` 12 kentän deskriptori (sisältäen `_pad`-täytekentän), ja `slot_key` = 0 tarkoittaa vain ohjausta ilman valmiuden palautusta. `op`-moduuli määrittelee vakinaiset op-koodit:

- Tiedostojen operaatiot 1–16, verkon operaatiot 32 ja 33, seurannan operaatiot 48 ja 49.
- `flag` kantaa avausvaihtoehdot, sync-taso, pääsyviite tai valmiussuunta; `handle` on tiedosto-, soketti-, seuranta- tai prosessikäsittely; `off` ja `arg0`, `arg1` kantavat siirtymän ja lisäskalaarit; `addr` ja `len` kuvaavat syöttöä, `out_addr` ja `out_len` kuvaavat kiinteän pituuden tulostetta.

`BareDoneItem` on `#[repr(C)]` 16 tavun kirjaus: `slot_key` osoittaa slotiin, `res` on tavumäärä, käsittely tai negatiivinen tila, ja `flag` on valmius- tai lopputilalippu. Negatiivinen tila kartoitetaan `IoError`:iin, ja alkuperäinen koodi säilytetään.

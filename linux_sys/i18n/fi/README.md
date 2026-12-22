# hio_linux_sys

hio-tulkkarin Linuxiin omistettu järjestelmäprimitiivien alakerros, jota yhteisesti käyttävät `io_uring`-suoritusvalmiuspohjainen backend ja `epoll`-valmiuspohjainen backend: topologian havaitseminen, monotoninen kello, ydintason TLS, hakemiston massaskeenaus, prosessin perustaminen, nimetön yhteismuisti, signaali-moottori sekä `inotify`- ja `pidfd`-perusteinen tiedostojen ja prosessien seuranta.

Kummankin Linux-backendin suoritusvalmiusmekanismi eroaa, mutta alempiarvoiset järjestelmäpuhelut ovat lähes identtiset. Primitiivien keskittäminen yhteen kohteeseen takaa, että backendit sisältävät vain tapahtulosyklin ja rajapintasopimuksen; ydintason erot ilmaistaan `cfg`-konfiguraation ja ominaisuusovituksen avulla.

## Ydintoiminnot

- Topologia luetaan kerralla: `probe_cpu_li` lukee ainoastaan ytimen ilmoittaman läheisyysmaskin ja sysfs-ominaisuudet; kontin cpuset- ja `taskset`-rajoitukset tulevat automaattisesti voimaan; suuret ja pienet ydint, NUMA-solmut ja SMT-samatydinyhteisöt tulkitaan yhdessä; `LinuxTopo` ja `LinuxClock` toteuttavat suoraan `Topology`- ja `Clock`-rajapinnat.
- Ydinsidonta ja kello ovat erillään: `pin_current` asettaa läheisyysmaskin ja muististrategian, `confine_current` rajaa säieen CPU-ryhmään säilyttäen aikataulutusjoustavuuden, `pin_verify` tarkistaa, onko nykyinen säie sidottu vain kohde-CPU:lle, ja `mono_now_ns` lukee `CLOCK_MONOTONIC`-nanosekunnit.
- Ytimen TLS kartuttaa ytimen ABI:n sellaisenaan: `TlsCryptoInfo` ja kolme tietueavaimen rakennetta sijoitetaan bittitarkasti `linux/tls.h`-mukaisesti. Koko, kohdistus ja siirtymät vahvistetaan käännösaikaisilla assertioilla, ja avainbaitit nollataan hajotuksen yhteydessä volatile-kirjoituksilla. `probe_kernel_tls` välimuistittaa havaintotuloksen kerran prosessin sisällä; `install_ktls_stream` hylkää ei-virta-avaukset ja ohjaa käsittelyn `install_ktls_key`-funktiolle. Onnistumisen jälkeen se pyrkii ottamaan käyttöön `TLS_TX_ZEROCOPY` (ytimen `TLS_TX_ZEROCOPY_RO`, 5.19+) ja `TLS_RX_EXPECT_NO_PAD` (6.0+). Vanhoissa ytimissä näiden hylkäys ei estä asennusta.
- Prosessitason signaali-moottori: `sigaction`-käsittelijä vain lisää lukottoman sukupolven laskentaa ja kirjoittaa rekisteröidyn herätysdeskriptoria; `LinuxSignalState` lukitsee toimituksen sukupolven mukaan käsittelemättömäksi merkiksi, ja `0 -> 1` -asennus sekä `1 -> 0` -palautus jakavat yhden prosessin käsittelytavan.
- Yhden läpikulkun hakemistotarkastelu: `read_dir_bulk` kutsuu `getdents64`-funktiota toistuvasti yhdellä hakemistodeskriptorilla, ja jokainen merkintä täydennetään metatiedoilla samalla deskriptorilla tehdyllä `statx`-kutsulla; vanhoissa ytimissä käytetään `fstatat`-funktiota. Eräpuskurit kierrätetään säiettä kohden ja allokoidaan sekä nollataan vain ensimmäisellä kertaa. `volume_info` määrittää käytettävissä olevan tilan ja kirjainkokon eroton `statfs`- ja `FS_IOC_GETFLAGS`-kutsuilla.
- Kilpailuvapaa prosessin perustaminen: polun haku, ympäristön yhdistäminen, parametrien koodaus, perityn deskriptorin validointi ja standardivirtojen kytkentä suoritetaan kaikki ennen `fork`-kutsua; tytäraprosessi käyttää vain asynkronisia signaaleja turvallisia järjestelmäpuheluita, ja `execve`:n epäonnistuessa virhe välitetään close-on-exec -virheroan, jolloin tytäraprosessi siivotaan.
- Lukittu nimetön yhteismuisti: `shm_create` varaa muistia `memfd_create`:lla ja lukitsii sen `F_SEAL_SHRINK`-tiivisteellä, välttäen `/dev/shm`-nimiryhmiä ja kaatumisjäämiä; `shm_from_raw` tarkistaa deskriptorin kelvollisuuden ennen omistajuuden ottamista haltuun.
- Yhden descripterin kuuntelu: `LinuxDirWatch` ylläpitää vain yhtä ei-silputtavaa `inotify`-descripteria ja yhtä ytimen watch-tunnistetta; tapahtumien nimet tulkitaan alkuperäisten bittien mukaan. `open_pidfd` ja `reap_pidfd` odottavat aliprosessin päättymistä `pidfd`:n kautta, ja vanhemmilla ytimillä palautuu `waitpid`:ään. Useat odotukset samalla tunnisteella rekisteröidään erikseen, ja peruutus poistaa vain kyseisen rekisteröinnin; jos kyselyjohtajuuden luovutus on kesken, valtuudet siirretään rekisteröidyn merkin perusteella seuraavalle elossa olevalle odottajalle.

## Ominaisuusovitus

| Ominaisuuden nimi | Yhdessä aktivoituva | Uudet toiminnot |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Oletusarvoisesti tyhjä ominaisuus | Ei mitään              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) ja `topo`-moduuli (topologia, ytimien sitominen, `parse_cpu_list`, monotoninen kello) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls`    | Ei mitään               | `ktls`-moduuli: `SOL_TLS`, `TCP_ULP`, `TLS_*`-vakiot, tietueavaimen rakenteet, `probe_kernel_tls`, `install_ktls_stream` ja `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` sekä uudelleen exportattu `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Muille kuin Linux-kohteille mitään moduuleja ei käännetä, mutta crate voidaan silti koota normaalisti, mikä helpottaa koko työtilan osien tarkastelua.

## Tiedostorakenne

- `src/lib.rs`: moduulien organisaatio ja ominaisuusovitus.
- `src/topo.rs`: affiniteettimaskit, sysfsin suurten ja pienten ytimien sekä NUMA:n käsittely, ytimien sitominen, yhden läpikulkun nolla-allokaation `parse_cpu_list`, nykyinen CPU, `LinuxTopo`, `LinuxClock` ja `mono_now_ns`.
- `src/eventfd.rs`: molempien Linux-backendien yhteinen herätyslaskurin luonti ja tyhjennys.
- `src/volume.rs`: volyymin lohkometria ja kirjainmerkkien kohtuuduksen tunnistus, yhteinen massahakemistoskeenaaukselle ja kiinnitysnäkymälle.
- `src/ktls.rs`: ytimen TLS-vakiot, tietueavaimen rakenteet, `probe_kernel_tls`, `install_ktls_stream` ja `install_ktls_key` (`ktls`-ominaisuus).
- `src/signal.rs`: `sigaction`-käsittelijä, herätysdeskriptorin paikat, prosessitason rekisteri ja signaalikäsittelimet (`signal`-ominaisuus).
- `src/fs_bulk.rs`: `getdents64`-massaskeenaus ja `statx`-metatiedot (`fs`-ominaisuus).
- `src/proc.rs`: kilpailuvapaa `fork`/`execve`-perustaminen, deskriptorin valkoluettelo ja signaalitoimitus (`proc`-ominaisuus).
- `src/shm.rs`: `memfd`-tiivisteiden varaaminen, tuonti ja kartoitus (`shm`-ominaisuus).
- `src/watch.rs`: `inotify`-hakemistovalvonta, `pidfd`-prosessin lopetuksen odotus ja raa'an tiedostokuvauksen poll-maski (`watch`-ominaisuus); `drive_dir_watch`, `wait_proc_exit` ja `wait_raw_fd` kokoavat yhteen kahden Linux-taustatoteutuksen ainoat jäljellä olevat odotusprosessin erot.
- `src/mount.rs`: `/proc/self/mountinfo`-kuvakaappaus, lajittelu ja erotus sekä `LinuxMountWatch`-asennuskuuntelu (`watch`-ominaisuus).

## Käyttö ja rajapinta

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Palaa vain ydintason läheisyysmaskin sallimat logiikkaydint; kontin cpuset ja taskset tulevat automaattisesti voimaan.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Sidon nykyisen säleen ja tarkista uudelleen.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotoninen nanosekunnikello, alkupiste mielivaltaista, vertailtava vain saman kellon lukemien kanssa.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologia ja kello

`probe_cpu_li` palauttaa sallitut logiikkaydint; `LinuxTopo` ja `LinuxClock` toteuttavat `Topology`- ja `Clock`-rajapinnat. `pin_current` sitoo säleen, `confine_current` rajaa säleen CPU-ryhmään säilyttäen aikataulutusjoustavuuden, ja `pin_verify` tarkistaa uudelleen.

### Ydintason TLS

`TlsCryptoInfo` sekä lähetys- ja vastaanottotietueiden avaimet sijoitetaan `linux/tls.h`-mukaisesti. `probe_kernel_tls` välimuistittaa havaintotuloksen yhden kerran, ja `install_ktls_stream` tarkistaa ensin, että avaus on virta-avauksena, minkä jälkeen `install_ktls_key` asentaa avaimen sokettiin.

### Hakemiston ja prosessin seuranta

`LinuxDirWatch::open` luo `inotify`-kuuntelun ja `drain_event_li` tulkitsee tapahtumat alkuperäisten bittien mukaan; `open_pidfd` ja `reap_pidfd` odottavat aliprosessin päättymistä, ja vanhemmilla ytimillä palautuu `waitpid`:ään. Kun jaettua descripteria kysyvässä tunniste suljetaan, se saa herätyksen ja palauttaa sulkutilan; ytimen kuuntelun poistaminen tapahtuu ennen mitä tahansa herätyskutsua, ja kutsussa samaisen polun kuuntelun uudelleen avaaminen pitää sen voimassa.

### Yhteismuisti

`shm_create` varaa muistia `memfd_create`:lla ja lukitsii sen `F_SEAL_SHRINK`-tiivisteellä; `shm_from_raw` tarkistaa deskriptorin kelvollisuuden ennen sen ottamista haltuun.

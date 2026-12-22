# hio_fsblock

hio:n valmiustyyppiin perustuvien taustapalvelinten yhteinen estoava tiedostomoottori, jota Linuxin `epoll` ja macOSin `kqueue` käyttävät uudelleen: laiskasti käynnistyvä yhden suorituslankan levyalusta, lankojen välillä peruutusvarma tiedostokäsittely sekä `FsDriver`n ja `FsExtDriver`n yleiset toteutukset.

Valmiuskierto ei voi ajaa tavallisia tiedostoja suoraan, joten kaikki mahdollisesti estoavat kutsut luovutetaan levyalustan suorituslankalle. Moottorin keskittämisen jälkeen molemmat taustapalvelimet pitävät vain tapahtumakierron ja valmiustaulun, eikä kummankaan tarvitse enää omaa tiedostojärjestelmäkoodia.

## Keskeiset ominaisuudet

- Läiskäynnistetty levytieli: `FsPool` luo yhden työntekijälangan vasta ensimmäisen tiedosto-operaation yhteydessä; pelkkä verkkosilmukka ei vie levykieloja eikä renkamuistia.
- Tyhjennyskoukku: `FsPool` toteuttaa `hio_trait::AuxDrain` (uudelleenviety `hio_posix::aux`:sta), ja valmiuskehys tyhjentää valmiit kohteet ennen valvontaa.
- Yksivälimuistirivin rengaspaikka: ydin ja suorituslanka siirtävät tehtäviä kahden 128 B tasatutun yksituottajan/yksikuluttajan renkaan kautta, ja `FsOp`, `SubJob` sekä `DoneJob` on rajoitettu yhden välimuistirivin sisälle.
- Peruutusvarma käsittely: `BlockFile` jakaa kuvaustunnisteen `Rc<OwnedFd>`:n, ja kun se jossain vaiheessa hylätään, vireillä olevat operaatiot pitävät kuvaustunnistetta yllä, vasta viimeinen omistaja sulkee sen todella.
- Puskurit pysyvät omistavassa ytimeen: hajotetut puskurit [hio_slab](https://docs.rs/hio_slab):n palautusvartija luo uudelleen ja vapauttaa valmiin tai perutun tehtävän yhteydessä; hylätyt kuormat pysyvät paikan vieressä ja tuhotaan aina siinä ytimeen, joka ne loi.
- Yhtenäinen tiedostosopimus: `FsBlockHost` abstrahoi taustapalvelimen kierron ja levyalustan, `op`-moduuli toteuttaa generiset open/read/write/sync/alloc/advise/stat, hakemistotoiminnot, hashin lukemisen ja kirjoittamisen, tavutasan lukon sekä linkitustoiminnot.
- Lisäyskirjoituksen semantiikka: lisäyskäsittelyn hashin kirjoitus kulkee `writev`:n kautta, `O_APPEND` ei hylää `pwritev`:llä XNU:ssa, eikä siirtoargumentti ylikirjoita olemassa olevaa sisältöä.
- Alustavien erojen kapsulointi: `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` jne. Linuxin ja Darwinin väliset erot pidetään `hio_posix`:n `cfg`-haaroissa, tämä paketti hoitaa vain ajoitusta ja käsittelyjen elinajan.

## Ominaisuusportaat

| Ominaisuus    | Mukaan avattu | Uusi toiminnallisuus |
| ---------- | -------- | -------------------------------------------------------------- |
| Oletuksena tyhjät piirteet | Ei       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Ei-Unix-tavoitteilla mitään moduulia ei käännellä, mutta crate voidaan silti rakentaa normaalisti, mikä helpottaa koko työtilavan viipaleen tarkistusta.

## Tiedostojen rakenne

- `src/lib.rs`: moduulien järjestys ja alustaportaat.
- `src/pool.rs`: laiskasti käynnistyvä levyalusta, kaksi SPSC-rengasta, lähettäminen, peruutus, palautus ja suorituslanka.
- `src/file.rs`: peruutusta jakavaa kuvaustunnistetta käyttävä `BlockFile`-käsittely.
- `src/op/`: `FsBlockHost`, `file.rs` / `dir.rs` generiset `FsDriver`/`FsExtDriver`-operaatiot sekä `macros.rs`:n `impl_fsblock_file!`, `fs_driver_impl!` ja `fs_ext_driver_impl!`.

## Käyttö ja rajapinnat

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimaalinen herätyskäsittely: levyalusta käyttää tätä herättääkseen sen omistavan tapahtumakierron, kun operaatio on valmis.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Rakenne käynnistää suorituslankansa; myöhemmät tiedostotoiminnot lähetetään yhdenmukaisesti kahden SPSC-renkaan kautta.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Levyalusta

`FsPool::start` käynnistää yhden työntekijälangan; `submit` ja `submit_batch` palauttavat `FsFuture`n, ja futuren hylkääminen peruuttaa operaation. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` ja `worker_qos` paljastavat ajon tilan; `reclaim_idle` talpoaa tyhjät paikat.

### Tiedostokäsittely

`BlockFile::from_owned_fd` kääskee kuvaustunnisteen, `cloned_fd`-operaatiot vireessä olevat pitävät kukin yhden `Rc<OwnedFd>`:n, `detach_fd` irrottaa kuvaustunnisteen ennen sulkemista; `belongs_to` määrittää, kuuluuko käsittely nykyiseen ajuriin.

### Ajurin operaatiot

`FsBlockHost` abstrahoi backend-silmukan ja levypoolin; `hio_fsblock::op`:n generiset funktiot, kuten `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat` ja `fs_read_dir`, lähettävät pyynnöt pooliin ja palauttavat täyden `FsDriver`/`FsExtDriver`-toteutuksen. `run_fd_blocking` mahdollistaa sulkujohdon siirtämisen työläiseen, jossa pidetään `Rc<OwnedFd>`-viitettä; `file_target` tarkistaa ensin kädysen omistuksen ja noutaa sen jälkeen deskriptorin.

`()`- tai `bool`-arvoa palauttavat operaatiot käyvät `run_blocking_unit_with`- / `run_blocking_bool_with`-reitiltä (kuvaustunnusversiot: `run_fd_blocking_unit` / `run_fd_blocking_bool`): tulos palautetaan valmiin kohdan mukana, eikä erillistä tulospaikkaa enää varata.

Hajapaloittu luku- ja kirjoitusoperaatio jakaa puskurin suoraan poolattuihin segmenttitaulukoihin; segmenttitaulukon asettelu vastaa ytimen `iovec`-asettelua, eikä riviin mahtuvaa suuremmille vektoreille enää rakenneta väliviilaustaulukkoa.

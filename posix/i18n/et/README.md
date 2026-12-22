# hio_posix

hio ajutäitja POSIX ühine baas, mis hõlmab Linuxi ja macOSi backendide jagatavaid tavalisi Unixi võimeid：süsteemiväljakutsete kordamine, soketi aadressid ja valikud, Unixi domeeni soketid, failisüsteemi väljakutsed ja signaalikaardistamine. Linuxile omased topoloogia tuvastus, signaalimootor, kaustade massiskaneerimine, protsesside häälemine ja failide jälgimine pakub [hio_linux_sys](https://docs.rs/hio_linux_sys)；jagatud mälu kaardistuse ja alamprotsessi keskkonna kodeerimise porteeritavad osad jäävad siia；blokeeriva failipooli ja üldise faililepingu pakub [hio_fsblock](https://docs.rs/hio_fsblock).

Kahe süsteemi backendi valmolekuringid erinevad, kuid aluskihi süsteemiväljakutsed on peaaegu identsed. Need koodid asuvad ühes kohas；backendid hoiavad ainult oma lõpetusmehhanismi，tuuma kohandamise erinevused väljendatakse koondatult `cfg` harudes.

## Põhiomadused

- Ühekordne soketi aadressi kodeerimine：`SockAddrBuf` toetab nii Linuxi fikseeritud pikkusega aadresse kui Darwini `sin_len` eesliitu；bind, connect, accept ja nime päring jagavad sama buferit.
- Elimineerimine duplikaatseid Unixi domeenisoostiste koopiasid: `SockAddrUn`, `bind_fd`, `reclaim_stale` käsitlevad ühtselt failiteid, Linuxi abstraktset nimesaiku ja vananenud soketite tuvastamist.
- Ühtne signaalikaardistamine：POSIX signaalide numbrite ja `SignalKind` vaheline teisendus hoitakse ühes kohas. Linuxi `sigaction` käsitleja, äratajamiskirjeldajate kohad ja protsessitasandi registrituur kannab hio_linux_sys；macOS `kqueue` hoiab oma paigaldus- ja edastusmehhanismi.
- Porteeritav jagatud mäluruum：`PosixShm` ühendab `MAP_SHARED` kaardistamise, taustobjekti pikkuse kontrolli, kirjeldajate korje ja vabastamise；loomismeetod pakuvad endiselt iga backend.
- Alamprotsessi baas：`encode_env_pair` / `build_envp` lõpetavad keskkonna kodeerimise enne fork või `posix_spawn`；`proc_kill` edastab ühtlaselt standardseid signaale.
- Nõrkade hookide register: `AuxList` kasutab [hio_slab](https://docs.rs/hio_slab) `WeakHookList`-i nõrkade hookide hoidmiseks; iga vooru käigus elavad hookid tõstetakse `Rc`-ks ja antakse edasi kuttevale; tagasisandid käivituvad laenu lõppemisel, sisseütlematut tsükli lubatult, ja surnud hookid kaotatakse samas tühjendusvoorus.

## Omaduste väravad

- Vaikimisi tühi omadused: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, tervarvulised soketivalikud, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext`-i eluhoid, linger, laialülitus, TTL, mitmelevi, `sock_fionread`, partii piirid ja abiväärtuste abivahendid
- `tcp` (kaasaegneb `net`-i): `connect_in_progress` / `take_sock_error` (jagatud `uds`-iga)
- `udp` (kaasaegneb `net`-i): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linuxil lisaks `UdpAux`, `set_gro` ja `GSO_OFF` / `GSO_STUCK` olekud
- `uds` (kaasaegneb `net`-i): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `uds_pass`-i `CmsgPassBuf` (`MAX_PASS_FD` piir on defineeritud `hio_trait` lepingus) ja `SCM_RIGHTS` juhtsõnumite kodeerimis-dekodeerimise ning kontrolli abivahendid; `extract_pass_fd_into` lisab otse kuttevale kirjeldajate nimekirja, ilma ajutise `Vec`-ita
- `fs`: POSIX avamise/sünkroonimise/eelvaru/soovituse/ala-klambri/linkide abivahendid
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Mitt-Unixi sihtmärgil ei kompileerita ühtegi moodulit；crate ikka ehitatakse korralikult, mis võimaldab kogu töökoha lõikekontrolli.

## Failide paigutus

- `src/lib.rs`：Moodulite korraldus ja omaduste väravad.
- `src/err.rs`：Vead püüdmine, signaaliga katkestamise kordamine ja kehtetu parameetri konstrueerimine.
- `src/aux.rs`：Abilõpetuse hooja registrituur `AuxList` (aluskatana `hio_slab::WeakHookList`) ja äratajanimekirja korje.
- `src/guard.rs`：Toore kirjeldaja abivahendid `check_raw_fd` ja `set_cloexec`.
- `src/net.rs`: soketi aadressid, nime päringud, tervarvulised valikud, seadiste rakendamine ja saatmis- ja vastuvõtmisuuruste astmendel.
- `src/net_ext.rs`: eluhoid, linger, laialülitus, TTL, mitmelevi, `sock_fionread`, partii piirid ja abiväärtuste dekodeerimine.
- `src/udp.rs`: Linuxi andmeagramide GSO/GRO tuvastusolek `UdpAux` ja `set_gro`.
- `src/uds.rs`：Unixi domeeni soketi aadressid, avamine, sidumine ja järelejäänud failide korje.
- `src/uds_pass.rs`: `SCM_RIGHTS` kirjeldajate edastus, `CmsgPassBuf` juhtpusser, kontrollid ja juhtsõnumite kodeerimis-dekodeerimise abivahendid.
- `src/fs.rs`：POSIX faili ja kausta süsteemiväljakutsete abivahendid.
- `src/signal.rs`：POSIX signaalide numbrid ja signaaliliikide kaardistamine, jagatud kõikide backendide ja hio_linux_sys vahel.
- `src/shm.rs`：`MAP_SHARED` kaardistamine ja jagatud mälu kirjeldajate korje.
- `src/proc.rs`：Alamprotsessi keskkonna kodeerimine ja signaalide edastamine.
- `src/tty.rs`: terminali infopäringud ja toore režiimi kaitsja.

## Kasutamine ja liides

Järgnev näide nõuab `net` omaduse sisselülitamist：

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Ühekordne IPv4 ja IPv6 aadressi kodeerimine；bind, connect, accept jagavad sama buferit.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Kui süsteemiväljakut katkestab signaal, korratakse；muud vead tagastatakse muutumatult.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Keeld suletud kirjeldajaid, et vältida -1 tuule edastamist.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Soketi aadressid

`SockAddrBuf` mahutab korraga nii Linuxi fikse pikkusega aadresse kui Darwini `sin_len` eesliitu; `from_addr`, `as_ptr`, `addr_len` ja `to_addr` katavad bind, connect, accept ning nime päringud. Aadressihoidla inizialiseeritakse vajadusel: `from_addr` kirjutab ainult aktiivse variandi, `to_addr` lugemisel ainult kirjutatud eesliitu pikkuse järgi, saatmisraamatus ei tühjendata hoiu lõppu enam.

### Soketite häälestus

`net` moodul pakub aadresside kodeerimise ja tervarvuliste valikute põhistukke; `net_ext` rakendab sellel eluhoidu, lingerit, laialülitust, TTL-d, IPv4 mitmelevi, `sock_fionread`-i ja `sock_peer`-i. `apply_sock_cfg` rakendab `SockCfg`-i kirjeldajale, `connect_in_progress` ja `take_sock_error` käsitlevad asünkronse ühenduse loomist; `udp` aktiveerimisel lisaks `set_sock_tos` / `set_sock_ttl`, kirjutades aadressikogumi järgi IPv4- või IPv6-välju.

### Andmeagramide offload

`UdpAux` salvestab iga Linuxi andmeagrami soketi `UDP_SEGMENT` tuvastusoleku: `GSO_OFF` tähendab, et tuum keeldus või see on suletud, `GSO_STUCK` tähendab neutraalse lähtestamise ebaõnnestumist, tuum jagab edaspidi tuvastuse pikkuse järgi; mõlemat olekut peetakse kehtetuks, `gso_max_seg` tagastab vastavalt 1 ja `GSO_PROBE_SEG`. `set_gro` lülitab vastuvõtmispuhul ühendamist; kui tuum seda valikut ei toeta, jääb käitumine muutmata.

### Süsteemiväljakutsete kordamine

`retry_eintr` käivitab sulge uuesti, kui tagastatakse `EINTR`；`retry_eintr_size` käitleb `isize` tagastavaid süsteemiväljakutseid；muud vead tagastatakse kohe `IoError`-ina；`interrupted` ja `would_block` eristavad kordamist ja valmisolekut.

### Kirjeldajate abivahendid

`check_raw_fd` keeldab enne tuule edastamist suletud kirjeldajaid；`set_cloexec` märgib kirjeldaja käivitamisel suletavaks.

### Kirjeldajate edastus

`uds_pass` moodul klapib `SCM_RIGHTS` kirjeldajate edastuse: `CmsgPassBuf` pakub sõnakujujuhtevast juhtpusserit, üks sõnum mahutab maksimaalselt lepingus defineeritud `MAX_PASS_FD` kirjeldajat. `validate_send_pass` ja `validate_recv_pass` kontrollivad koormuse pikkust, käepideme nimekirja ja vastuvõtmisvõimet enne süsteemikõne sisenemist; `fill_pass_cmsg` kirjutab `SCM_RIGHTS` sõnumi `CmsgPassBuf`-i, teist piirikontrolli enam ei tehta, `extract_pass_fd_li` tõstab kirjeldajad ja märgib mitte-Linuxi platvormidel `FD_CLOEXEC`-i, `MSG_CTRUNC` lõikamise või asünkronse tühistuse (`close_pass_fd_li`) korral sulgeb paigaldatud kirjeldajad O(1) mahu ja nulli paigalustega.

### Nõrga hooja registrituur

`AuxList` registreerib `Weak<dyn AuxDrain>` abil tühjenduskrüügid, `register` lisab, `take_live` tõstab elavaid krüüke, `give_back` tagastab, `reclaim_idle` prunnib surnud elemendid mahtuvuse järgi, `has_idle_capacity` aitab sündmustsüklil otsustada, kas tühjendus on vajalik, `wake_li` käitab tagasiside funktsiooni laenu lõpus.

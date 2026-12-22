# hio_posix

Die POSIX-gemeenskaplike basis van die hio-uitytvoering, wat die gewone Unix-funksies huisves wat deur die Linux- en macOS-agterkante gedeel word: stelseloproepe-hersiening, sokkel-adresse en opsies, Unix-domein-sokkels, lêersisteem-oproepe en seine-kartering. Linux-eie topologiese ontginning, seine-enjin, grootskaal omap-skandeer, prosesseraad en lêer-monitoring word deur [hio_linux_sys](https://docs.rs/hio_linux_sys) verskaf; die oorplantbare deel van gedeelde geheue-kartering en subproses-omgewinkodering bly hier; die blokkerende lêerpoel en universele lêer-ooreenkoms word deur [hio_fsblock](https://docs.rs/hio_fsblock) verskaf.

Die twee stelsel-agterkante het verskillende gereedheidslusse, maar die onderliggende stelseloproepe is byna identies. Hierdie kode in een plek te plaas, beteken die agterkante behou slegs hul eie voltoei-meganismes, en kern-aanpassingsverskille word sentraal deur `cfg`-takke uitgedruk.

## Kernkenmerke

- Een-kodeer sokkel-adresse: `SockAddrBuf` ondersteun beide Linux se vaste-lengte-adresse en Darwin se `sin_len`-voorvoegsel; bind, connect, accept en naamkeries word saam gebruik.
- Elimineer duplikaat Unix-domein-sokkelkopieë: `SockAddrUn`, `bind_fd` en `reclaim_stale` hanteer lêerpaaie, Linux se abstrakte naamruimte en oorblywende sokkelporsie-opsporing op 'n eenvormige manier.
- Gekombineerde seine-kartering: Die omsetting tussen POSIX-seine-nommers en `SignalKind` word slegs in een plek onderhou. Linux se `sigaction`-hanterders, wakker-beskrywer-slotte en prosesse-vregisterruimte word deur hio_linux_sys gedra; macOS se `kqueue` behou sy eie installasie- en oordragmeganisme.
- Oorplantbare gedeelde geheue: `PosixShm` verenig `MAP_SHARED`-kartering, agtersteun-objek-lengteverifikasie, beskrywer-insameling en vrylating; die skepmeganisme word steeds deur die agterkante verskaf.
- Subproses-basis: `encode_env_pair` / `build_envp` voltooi omgewinkodering voor fork of `posix_spawn`; `proc_kill` stuur gestandaardiseerde seine saam.
- Swakhaak-registreerlys: `AuxList` gebruik [hio_slab](https://docs.rs/hio_slab) se `WeakHookList` om swak hake te stoor; elke ronde word lewendige hake na `Rc` opgegradeer en aan die oproeper oorhandig; terugroepe word ná die einde van die leenperioda uitgevoer en kan in 'n herintrekbare lus terugkeer; dooie hake word saam met dieselfde ontlading gekap.

## Funksiegate

- Verstek-ontbrekende kenmerke: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, heelgetal-sokkelopsies, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext` se lewenshouer-, linger-, uitsaaidiens-, TTL-, multicasting-, `sock_fionread`-, batchlimiet- en hulpdata-ondersteuning
- `tcp` (skakel ook `net` aan): `connect_in_progress` / `take_sock_error` (word saam met `uds` gebruik)
- `udp` (skakel ook `net` aan): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux het ook `UdpAux`, `set_gro` en die `GSO_OFF` / `GSO_STUCK`-toestande
- `uds` (skakel ook `net` aan): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` van `uds_pass` (die `MAX_PASS_FD`-limiet word in die `hio_trait`-kontrak gedefinieer) en `SCM_RIGHTS`-beheerboodskap kodeer-/ontkoder- en valideringshulpmiddels; `extract_pass_fd_into` voeg direk by die oproeper se beskrywerlys, sonder 'n tydelike `Vec`
- `fs`: POSIX oopmaak/sinchronisering/vooraf-toekenning/aanbeveling/reikwijdtevergrendeling/skakel-hulpmiddels
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Nie-Unix doeleindes kompilieer geen module nie; die pakket kan steeds normaal bou, wat werkruimtesnitkies vergemaklik.

## Lêerplaasverdeling

- `src/lib.rs`: Modulêre organisering en funksiegate.
- `src/err.rs`: Foutvang, seine-interrupsie-hersiening en ongeldige argument-konstruksie.
- `src/aux.rs`: Bykomende voltooi-haak-vregisterruimte `AuxList` (onderliggend is `hio_slab::WeakHookList`) en wakkerlys-herwinnig.
- `src/guard.rs`: Raw-beskrywerhulpe `check_raw_fd` en `set_cloexec`.
- `src/net.rs`: Sokkeladresse, naamopsoek, heelgetalopsies, konfigurasietoepassing en gestuurde/ontvangs-groottes.
- `src/net_ext.rs`: Lewenshouer, linger, uitsaaidiens, TTL, multicasting, `sock_fionread`, batchlimiet en hulpdata-onthulling.
- `src/udp.rs`: GSO/GRO-opsporings-toestande `UdpAux` en `set_gro` vir Linux-datagramme.
- `src/uds.rs`: Unix-domein-sokkel-adresse, oop, bind en oorblywende lêer-herwinnig.
- `src/uds_pass.rs`: `SCM_RIGHTS`-beskrywerdeurvoer, `CmsgPassBuf`-beheerbuffer, validering en beheerboodskap kodeer-/ontkoder-hulpmiddels.
- `src/fs.rs`: POSIX-lêer- en omapstelseloproep-hulpe.
- `src/signal.rs`: POSIX-seine-nommers en seine-soort-kartering, vir alle agterkante en hio_linux_sys saam.
- `src/shm.rs`: `MAP_SHARED`-kartering en gedeelde geheue-beskrywer-insameling.
- `src/proc.rs`: Subproses-omgewinkodering en seine-lewering.
- `src/tty.rs`: Terminaalinligting-opsoek en ru-modus wagter.

## Gebruik en koppelvlak

Die volgende voorbeelde vereis die `net`-funksie:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Een-kodeer IPv4- en IPv6-adresse; bind, connect, accept deel dieselfde buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Stelseloproepe wat deur seine onderbreek word, word hersien; ander foute word soos hulle is teruggegee.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Slotte beskrywers word afgewys om -1 aan die kern oorgedra te word.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Sokkel-adresse

`SockAddrBuf` huisves Linux se vaste-lengte adresse en Darwin se `sin_len`-voorskif gelyktydig; `from_addr`, `as_ptr`, `addr_len` en `to_addr` dek bind, connect, accept en naamopsoek. Adresbergingsruimte word op aanvraag geïnisialiseer: `from_addr` skryf slegs die aktiewe variant, `to_addr` lees volgens lengte slegs die reeds geskrewe voorskif, en die stuurpad maak nie meer die bergingsruimte se agterkant skoon nie.

### Sokkelafstemming

Die `net`-module verskaf basiese funksies vir adreskodeer en heelgetalopsies; `net_ext` implementeer daarop lewenshouer, linger, uitsaaidiens, TTL, IPv4-multicasting, `sock_fionread` en `sock_peer`. `apply_sock_cfg` pas `SockCfg` op 'n beskrywer toe; `connect_in_progress` en `take_sock_error` behartig asinchronie verbindingoprigting. Nadat `udp` geaktiveer is, is `set_sock_tos` / `set_sock_ttl` ook beskikbaar, wat volgens adresfamilie IPv4- of IPv6-velds skryf.

### Datagramontlaaiing

`UdpAux` kas die `UDP_SEGMENT`-opsporings-toestand vir elke Linux-datagram-sokkel: `GSO_OFF` beteken die kern het dit geweier of dit is afgeskakel, `GSO_STUCK` beteken die neutrale herstel het gefaal en die kern verdeel voortaan volgens die opsporingssegmentlengte; beide toestande word as gedeaktiveer beskou, en `gso_max_seg` lewer onderskeidelik 1 en `GSO_PROBE_SEG` terug. `set_gro` skakel ontvangs-kant versmelting aan; as die kern die opsie nie implementeer nie, bly die oorspronklike gedrag behou.

### Stelseloproep-hersiening

`retry_eintr` herloop die sluiting by `EINTR`-terugkeer; `retry_eintr_size` hanteer stelseloproepe wat `isize` teruggee; ander foute word onmiddellik as `IoError` teruggegee; `interrupted` en `would_block` word gebruik om herproe en gereed te onderskei.

### Beskrywerhulpe

`check_raw_fd` wys slotte beskrywers af voor hulle aan die kern oorgedra word; `set_cloexec` merk die beskrywer as sluit-op-vrylating.

### Beskrywerdeurvoer

Die `uds_pass`-module inkapsuleer `SCM_RIGHTS`-beskrywerdeurvoer: `CmsgPassBuf` verskaf 'n woord-uitgeligte beheerbuffer, en 'n enkele boodskap kan hoogstens die `MAX_PASS_FD`-beskrywers dra soos in die kontrak gedefinieer. `validate_send_pass` en `validate_recv_pass` valideer die ladinglengte, handtekeninglys en ontvangshoeëlik voor die stelselaanroep; `fill_pass_cmsg` skryf die `SCM_RIGHTS`-boodskap na `CmsgPassBuf` sonder 'n tweede grensbeoordeling; `extract_pass_fd_li` onttrek beskrywers en merk `FD_CLOEXEC` op nie-Linux-platforms. By `MSG_CTRUNC`-afkapting of asinchronie kansellasie (`close_pass_fd_li`) word reeds geïnstalleerde beskrywers in O(1)-ruimte en sonder hoop-toewysing gesluit.

### Swak-haak-vregisterruimte

`AuxList` registreer vullingshake met `Weak<dyn AuxDrain>`; `register` voeg dit by, `take_live` verhoog die lewende hake, `give_back` gee dit terug, `reclaim_idle` sny dooie items volgens kapasiteit af, `has_idle_capacity` laat die gebeurtenislus bepaal of vulling nodig is, en `wake_li` voer die terugroepfunksie uit nadat die uitleen geëindig het.

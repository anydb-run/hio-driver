# hio_posix

hios felles POSIX-grunnlag under kjøring, som samler generelle Unix-funksjoner delt av Linux- og macOS-backendene: nye forsøk på systemkall, socketadresser og -alternativer, Unix-domenesockets, filsystemkall og signalmapping. Linux-spesifikk topologioppdagelse, signalmotor, bulkskanning av kataloger, prosessopprettelse og filovervåking leveres av [hio_linux_sys](https://docs.rs/hio_linux_sys), mens de portable delene av delt minnemapping og koding av underprosessmiljøer ligger her. Den blokkerende filpoolen og de generelle filkontraktene leveres av [hio_fsblock](https://docs.rs/hio_fsblock).

De to system-backendene har ulike klarhetssløyfer, men de underliggende systemkallene er nesten identiske. Ved å samle denne koden på ett sted beholder backendene bare sine egne fullføringsmekanismer, mens forskjellene i kjernetilpasningen uttrykkes samlet gjennom `cfg`-grener.

## Kjernefunksjoner

- Koding av socketadresser én gang: `SockAddrBuf` dekker både Linux' fastlengdeadresser og Darwins `sin_len`-prefiks, og brukes felles av bind, connect, accept og navneoppslag.
- Fjern dupliserte kopier av Unix-domene-sokler: `SockAddrUn`, `bind_fd` og `reclaim_stale` håndterer filstier, Linux' abstrakte navnerom og gjenkjenning av gjenværende sokler på enhetlig måte.
- Enhetlig signalmapping: Konverteringen mellom POSIX-signalnumre og `SignalKind` vedlikeholdes bare ett sted. Linux' `sigaction`-håndterere, spor for oppvåkningsdeskriptorer og prosessomfattende register ligger i hio_linux_sys, mens macOS `kqueue` beholder sin egen mekanisme for installasjon og levering.
- Portabelt delt minne: `PosixShm` samler `MAP_SHARED`-mapping, lengdekontroll av underliggende objekter samt overtakelse og frigivelse av deskriptorer, mens opprettelsen fortsatt skjer via hver backend.
- Grunnlag for underprosesser: `encode_env_pair` / `build_envp` koder miljøet før fork eller `posix_spawn`, mens `proc_kill` leverer standardsignaler på en enhetlig måte.
- Registreringsregister for svake kroker: `AuxList` bruker `WeakHookList` fra [hio_slab](https://docs.rs/hio_slab) til å lagre svake kroker. I hver runde oppgraderes de levende krokene til `Rc` og overleveres til anropssiden; tilbakekallene kjøres etter at lånet er avsluttet, og sløyfen er rekursiv. Døde kroker fjernes i samme tømmeoperasjon.

## Funksjonsstyring

- Standardverdier for tomme trekk: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, sokkelalternativer som heltall, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext` med keepalive, linger, kringkasting, TTL, multicast, `sock_fionread`, batchgrenser og hjelp til kontrolldata
- `tcp` (aktiverer også `net`): `connect_in_progress` / `take_sock_error` (delt med `uds`)
- `udp` (aktiverer også `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux har dessuten `UdpAux`, `set_gro` og statusene `GSO_OFF` / `GSO_STUCK`
- `uds` (aktiverer også `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` i `uds_pass` (grensen `MAX_PASS_FD` er definert i `hio_trait`-kontrakten) samt koding, dekoding og validering av kontrollmeldinger for `SCM_RIGHTS`; `extract_pass_fd_into` legger filbeskrivelsene direkte til anropssidens liste, uten behov for en midlertidig `Vec`
- `fs`: POSIX-åpning/synkronisering/forhåndsallokering/anbefaling/områdelåser/lenker
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

På mål som ikke er Unix kompileres ingen moduler, men crate-en kan fortsatt bygges normalt, slik at det er enkelt å kontrollere utsnitt av hele arbeidsområdet.

## Filstruktur

- `src/lib.rs`: Modulorganisering og funksjonsstyring.
- `src/err.rs`: Feilfangst, nye forsøk etter signalavbrudd og konstruksjon av feil for ugyldige argumenter.
- `src/aux.rs`: Register over hjelpekroker for fullføring, `AuxList` (med `hio_slab::WeakHookList` i bunnen), og gjenvinning av oppvåkningslister.
- `src/guard.rs`: Hjelpefunksjoner for rå deskriptorer: `check_raw_fd` og `set_cloexec`.
- `src/net.rs`: Sokkeladresser, navneoppslag, alternativer som heltall, anvendelse av konfigurasjon og inndeling av send- og mottaksstørrelser.
- `src/net_ext.rs`: Keepalive, linger, kringkasting, TTL, multicast, `sock_fionread`, batchgrenser og dekoding av kontrolldata.
- `src/udp.rs`: GSO/GRO-undersøkelsesstatusen `UdpAux` og `set_gro` for Linux-datagrammer.
- `src/uds.rs`: Adresser, åpning, binding og gjenvinning av etterlatte filer for Unix-domenesockets.
- `src/uds_pass.rs`: Overføring av filbeskrivelser via `SCM_RIGHTS`, kontrollbufferen `CmsgPassBuf` samt hjelp til validering og koding/dekoding av kontrollmeldinger.
- `src/fs.rs`: Hjelpefunksjoner for POSIX-systemkall mot filer og kataloger.
- `src/signal.rs`: Mapping mellom POSIX-signalnumre og signaltyper, til felles bruk for backendene og hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED`-mapping og overtakelse av deskriptorer for delt minne.
- `src/proc.rs`: Miljøkoding og signallevering for underprosesser.
- `src/tty.rs`: Innhenting av terminalinformasjon og beskyttelse av råmodus.

## Bruk og grensesnitt

Eksemplene nedenfor krever at `net`-funksjonen er aktivert:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Kod IPv4- og IPv6-adresser én gang, slik at bind, connect og accept deler samme buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Prøv systemkall på nytt når de avbrytes av signaler; andre feil returneres uendret.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Avvis lukkede deskriptorer slik at -1 ikke sendes til kjernen.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socketadresser

`SockAddrBuf` rommer både Linux' adresser med fast lengde og Darwins `sin_len`-prefiks. `from_addr`, `as_ptr`, `addr_len` og `to_addr` dekker bind, connect, accept og navneoppslag. Adresselagringen initialiseres ved behov: `from_addr` skriver bare den aktive varianten, mens `to_addr` leser ved en gitt lengde kun den allerede skrevne prefiksen. Sendestien sletter ikke lenger den bakre delen av lagringen.

### Sokkeloptimalisering

`net`-modulen tilbyr grunnleggende funksjoner for adressekoding og alternativer som heltall; `net_ext` bygger videre på dette med keepalive, linger, kringkasting, TTL, IPv4-multicast, `sock_fionread` og `sock_peer`. `apply_sock_cfg` anvender `SockCfg` på en filbeskrivelse, mens `connect_in_progress` og `take_sock_error` håndterer asynkron oppretting av forbindelser. Når `udp` er aktivert, kommer dessuten `set_sock_tos` / `set_sock_ttl`, som skriver til IPv4- eller IPv6-feltene avhengig av adressefamilien.

### Utlasting av datagrammer

`UdpAux` cacher `UDP_SEGMENT`-undersøkelsesstatusen for hver Linux-datagramm-sokkel: `GSO_OFF` betyr at kjernen nekter funksjonen eller at den er deaktivert, mens `GSO_STUCK` betyr at en nøytral tilbakestilling mislyktes, og at kjernen fra da av deler opp data etter den undersøkte segmentlengden. Begge tilstandene regnes som deaktivert, og `gso_max_seg` returnerer henholdsvis 1 og `GSO_PROBE_SEG`. `set_gro` slår sammen mottak på mottakssiden; dersom kjernen ikke støtter dette alternativet, beholdes den opprinnelige atferden.

### Nye forsøk på systemkall

`retry_eintr` kjører closure-en på nytt når `EINTR` returneres, og `retry_eintr_size` håndterer systemkall som returnerer `isize`. Andre feil returneres umiddelbart som `IoError`, og `interrupted` og `would_block` brukes til å skille mellom nye forsøk og klarhet.

### Hjelpefunksjoner for deskriptorer

`check_raw_fd` avviser lukkede deskriptorer før de overleveres til kjernen, og `set_cloexec` merker deskriptoren for frigivelse ved lukking.

### Overføring av filbeskrivelser

`uds_pass`-modulen kapsler inn overføring av filbeskrivelser via `SCM_RIGHTS`: `CmsgPassBuf` tilbyr en ordjustert kontrollbuffer, og én melding kan inneholde opptil `MAX_PASS_FD` filbeskrivelser som definert i kontrakten. `validate_send_pass` og `validate_recv_pass` validerer nyttelengden, listen over håndtak og mottakskapasiteten før systemkallet utføres; `fill_pass_cmsg` skriver `SCM_RIGHTS`-meldingen til `CmsgPassBuf` uten en ny grensekontroll. `extract_pass_fd_li` henter filbeskrivelsene og markerer dem med `FD_CLOEXEC` på ikke-Linux-plattformer. Ved avkorting på grunn av `MSG_CTRUNC` eller asynkron avbrytelse (`close_pass_fd_li`) lukkes de installerte filbeskrivelsene med O(1)-plass og ingen heap-allokering.

### Register over svake kroker

`AuxList` registrerer tømmekroker med `Weak<dyn AuxDrain>`; `register` legger dem til, `take_live` oppgraderer aktive kroker, `give_back` returnerer dem, `reclaim_idle` fjerner døde poster i henhold til kapasiteten, `has_idle_capacity` brukes av hendelsessløyfen til å avgjøre om det er nødvendig å tømme, og `wake_li` kjører tilbakekallet etter at lånet er avsluttet.

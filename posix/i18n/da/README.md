# hio_posix

Fælles POSIX-underlag for hio-runtime, som samler de almindelige Unix-funktioner, som Linux- og macOS-backend deler: systemkalds genprøvning, socketadresser og -tilvalg, Unix-domænesokker, filsystemkald og signalmappning. Linux-specifik topologiopdagelse, signalmotor, batchkatalogscanning, procesafledning og filovervågning leveres af [hio_linux_sys](https://docs.rs/hio_linux_sys); den portabable del af shared memory-mappning og underproces miljøkoding forbliver her; blokerende filpulje og generel filkontrakt leveres af [hio_fsblock](https://docs.rs/hio_fsblock).

De to systemers backends har hver sin ready-loop, men de underliggende systemkald er næsten identiske. Ved at samle denne kode ét sted bevarer hver backend kun sin egen kompletionsmekanisme, og forskellene i kernetilpasning udtrykkes samlet i `cfg`-grene.

## Kerneegenskaber

- Éngangskoderet socketadresse: `SockAddrBuf` understøtter både Linux' fastlængdeadresser og Darwins `sin_len`-præfiks; bind, connect, accept og navnssøgning deler samme buffer.
- Fjern duplikerede Unix-domænesokkelfiler: `SockAddrUn`, `bind_fd` og `reclaim_stale` håndterer filstier, Linux' abstrakte navnerum og detektering af efterladte sokkelfiler på én samlet måde.
- Samlet signalmappning: Konversionen mellem POSIX-signalnumre og `SignalKind` vedligeholdes ét sted. Linux' `sigaction`-behandlere, wake-up-descriptors slotte og procesniveauregister håndteres af hio_linux_sys; macOS `kqueue` bevarer sin egen installations- og transmissionsmekanisme.
- Portabel shared memory: `PosixShm` samler `MAP_SHARED`-mappning, validering af backende objekts længde, descriptor-indtagelse og frigivelse; oprettelsesmetode forbliver ved hver backend.
- Underprocesunderlag: `encode_env_pair` / `build_envp` færdiggør miljøkoding før fork eller `posix_spawn`, og `proc_kill` leverer standard-signaler samlet.
- Registreringsregister for svage hooks: `AuxList` bruger `WeakHookList` fra [hio_slab](https://docs.rs/hio_slab) til at gemme svage hooks. I hver runde opgraderes de aktive hooks til `Rc` og overgives til kaldende kode; callbacks afvikles efter låningens afslutning og understøtter rekursive løkker, mens døde hooks fjernes ved samme tømningsoperation.

## Featuregating

- Standardværdier uden funktioner: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, sokkelindstillinger som heltal, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext` understøtter keepalive, linger, broadcast, TTL, multicast, `sock_fionread`, batchgrænser og hjælpefunktioner til assisterede data.
- `tcp` (aktiverer samtidig `net`): `connect_in_progress` / `take_sock_error` (deles med `uds`)
- `udp` (aktiverer samtidig `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux har desuden `UdpAux`, `set_gro` samt tilstandene `GSO_OFF` / `GSO_STUCK`
- `uds` (aktiverer samtidig `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` i `uds_pass` (grænsen `MAX_PASS_FD` defineres i `hio_trait`-kontrakten) samt hjælp til kodning, afkodning og validering af kontrolmeddelelser med `SCM_RIGHTS`; `extract_pass_fd_into` føjer filbeskrivere direkte til den kaldendes liste uden midlertidig `Vec`
- `fs`: POSIX-hjælp til åbning, synkronisering, forhåndsallokering, anbefalinger, områdelåse og links
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Ikke-Unix-mål kompilerer ingen moduler; crate'en kan stadig bygges normalt, hvilket gør det let at udføre slicesjæk på hele arbejdsområdet.

## Filstruktur

- `src/lib.rs`: Modulorganisation og featuregating.
- `src/err.rs`: Fejlcatching, signalafbrydelsens genprøvning og konstruktion af ugyldige parametre.
- `src/aux.rs`: Hjælpende kompletionshooks-register `AuxList` (underliggende: `hio_slab::WeakHookList`) og genindvinding af vågneliste.
- `src/guard.rs`: Rådescriptorhjælp `check_raw_fd` og `set_cloexec`.
- `src/net.rs`: Sokkeladresser, navneopslag, heltalsindstillinger, anvendelse af konfigurationer samt opdeling af sende- og modtagelsesstørrelser.
- `src/net_ext.rs`: Keepalive, linger, broadcast, TTL, multicast, `sock_fionread`, batchgrænser samt afkodning af assisterede data.
- `src/udp.rs`: Detektering af GSO/GRO-tilstand for Linux-datagrammer via `UdpAux` og `set_gro`.
- `src/uds.rs`: Unix-domænesocket-adresser, åbning, binding og genindvinding af resterende filer.
- `src/uds_pass.rs`: Overførsel af filbeskrivere med `SCM_RIGHTS`, kontrolbufferen `CmsgPassBuf` samt hjælp til validering og kodning/afkodning af kontrolmeddelelser.
- `src/fs.rs`: POSIX fil- og katalogsystemkaldshjælp.
- `src/signal.rs`: POSIX signalnumre og signaltype-mappning, delt af alle backends og hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED`-mappning og indtagelse af shared memory-descriptors.
- `src/proc.rs`: Underproces miljøkoding og signallevering.
- `src/tty.rs`: Hentning af terminaloplysninger og beskyttelse af råtilstand.

## Brug og grænseflade

Følgende eksempler kræver, at `net`-feature er aktiveret:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Éngangskoderet IPv4- og IPv6-adresse; bind, connect og accept deler samme buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Systemkald genprøves, når de afbrydes af signaler; andre fejl returneres uændret.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Afviser lukkede descriptors for at undgå at overgive -1 til kernen.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socketadresse

`SockAddrBuf` rummer både Linux' adresser med fast længde og Darwins `sin_len`-præfiks. `from_addr`, `as_ptr`, `addr_len` og `to_addr` dækker bind, connect, accept og navneopslag. Adresselagret initialiseres efter behov: `from_addr` skriver kun den aktive variant, mens `to_addr` kun læser det allerede skrevne præfiks i overensstemmelse med længden; afsendelsesstien rydder ikke længere den resterende del af lageret.

### Sokkeloptimering

`net`-modulet leverer grundlæggende funktioner til kodning af adresser og heltalsindstillinger; `net_ext` implementerer ovenpå disse keepalive, linger, broadcast, TTL, IPv4-multicast, `sock_fionread` og `sock_peer`. `apply_sock_cfg` anvender `SockCfg` på en filbeskriver, mens `connect_in_progress` og `take_sock_error` håndterer asynkron oprettelse af forbindelser. Når `udp` er aktiveret, tilføjes desuden `set_sock_tos` / `set_sock_ttl`, som skriver til IPv4- eller IPv6-felter alt efter adressfamilien.

### Aflastning af datagrammer

`UdpAux` cachelager detekteringsstatus for `UDP_SEGMENT` for hver Linux-datagrammsokkel: `GSO_OFF` betyder, at kernen afviser eller har deaktiveret funktionen, mens `GSO_STUCK` betyder, at en neutral nulstilling mislykkedes, og at kernen fremover opdeler data efter den detekterede segmentlængde. Begge tilstande betragtes som deaktiverede, og `gso_max_seg` returnerer henholdsvis 1 og `GSO_PROBE_SEG`. `set_gro` aktiverer eller deaktiverer sammenføring på modtagelsessiden; hvis kernen ikke understøtter indstillingen, bevares den oprindelige adfærd.

### Systemkalds genprøvning

`retry_eintr` genkører closuren ved `EINTR`-returnering; `retry_eintr_size` håndterer systemkald, der returnerer `isize`; andre fejl returneres øjeblikkeligt som `IoError`, og `interrupted` og `would_block` bruges til at skelne mellem genprøvning og beredskab.

### Descriptorhjælp

`check_raw_fd` afviser lukkede descriptors før overgivelse til kernen; `set_cloexec` markerer descriptor som close-on-exec.

### Overførsel af filbeskrivere

`uds_pass`-modulet indkapsler overførsel af filbeskrivere med `SCM_RIGHTS`: `CmsgPassBuf` leverer en ordjusteret kontrolbuffer, hvor en enkelt meddelelse højst kan bære `MAX_PASS_FD` filbeskrivere ifølge kontrakten. `validate_send_pass` og `validate_recv_pass` validerer payloadlængden, listen over håndtag og modtagelseskapaciteten, før systemkaldet udføres; `fill_pass_cmsg` skriver `SCM_RIGHTS`-meddelelsen til `CmsgPassBuf` uden en yderligere grænsekontrol. `extract_pass_fd_li` henter filbeskriverne og markerer dem med `FD_CLOEXEC` på ikke-Linux-platforme. Ved afkortning på grund af `MSG_CTRUNC` eller asynkron annullering (`close_pass_fd_li`) lukkes de allerede installerede filbeskrivere med O(1)-pladsforbrug og uden heap-allokering.

### Svage hooks-register

`AuxList` registrerer tømningshooks med `Weak<dyn AuxDrain>`; `register` føjer dem til, `take_live` opgraderer de aktive hooks, `give_back` returnerer dem, `reclaim_idle` fjerner døde poster i forhold til kapaciteten, `has_idle_capacity` giver eventloopet mulighed for at afgøre, om der er behov for tømning, og `wake_li` kører callbacken efter lånet er afsluttet.

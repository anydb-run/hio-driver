# hio_posix

POSIX-fellesgrunnlaget i hio-runtime, som inneheld dei vanlege Unix-evnane som Linux- og macOS-bakendene deler: systemkall-retry, sokkeladresse og -val, Unix-domene-sokklar, filsystemkall og signalkartlegging. Linux-eigne topologideteksjon, signalmotor, partisk mappeinlesing, prosessutleiding og filovervaking blir levert av [hio_linux_sys](https://docs.rs/hio_linux_sys); den overførlege delen av delt minnemapping og barnprosess-miljøkoding heldst her; blokkuande filpool og generisk filkontrakt blir levert av [hio_fsblock](https://docs.rs/hio_fsblock).

Dei to systembakendene har ulike klarheitslupar, men dei underliggjande systemkalla er nesten identiske. Ved å halde denne koden samla på eitt staden, beheld kvar bakende berre sin eigen fullferdingsmekanisme; kjernelagde adaptionsvariar blir sentralisert i `cfg`-greiningar.

## Kjerneegenskapar

- Éin enkel koding av sokkeladresse: `SockAddrBuf` støttar både fastlengde-adressar i Linux og `sin_len`-prefiks i Darwin; bind, connect, accept og namnesøking delar den.
- Fjern dupliserte Unix-områdesokkellar: `SockAddrUn`, `bind_fd` og `reclaim_stale` handterer filstiar, Linux sitt abstrakte namnerom og gjenkjenning av gjenverande sokkellar på ein samla måte.
- Samla signalkartlegging: konverteringa mellom POSIX signalnummer og `SignalKind` blir berre vedlikehalden i éin kopi. Linux-`sigaction`-handlarar, vekkjarbeskrivarkvarnatar og prosessnivå-registry blir berre i hio_linux_sys; macOS `kqueue` held sin eigen installasjons- og overføringsmekanisme.
- Overførleg delt minne: `PosixShm` samlar `MAP_SHARED`-mapping, lengdskontroll av bakkonstruktet, innrullering og frigjering av beskrivarar; skapemåten blir levert av kvar sin bakende.
- Barnprosess-grunnlag: `encode_env_pair` / `build_envp` fullfører miljøkoding før fork eller `posix_spawn`; `proc_kill` leverer standardsignal samla.
- Registreringsregister for svake krokop: `AuxList` bruker `WeakHookList` frå [hio_slab](https://docs.rs/hio_slab) til å lagre svake krokop. I kvar runde oppgraderer han overlevande krokop til `Rc` og gir dei til kallaren; tilbakekalla blir køyrd etter at lånet er avslutta, og sløyfer kan vere reentrant. Døde krokop blir fjerna saman med resten under same tøming.

## Trekkportslar

- Standardverd for tomme funksjonar: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` og `MAX_IOV_CNT`.
- `net`: `SockAddrBuf`, `sock_name`, sokkelval for heiltal, `configure_fd`, `apply_sock_cfg` og `iov_dst`; `net_ext` handterer inaktivitetstid, linger, kringkasting, TTL, multicast, `sock_fionread`, batchgrenser og hjelp til hjelpedata.
- `tcp` (med `net` aktivert): `connect_in_progress` / `take_sock_error` (delte med `uds`).
- `udp` (med `net` aktivert): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux har dessutan `UdpAux`, `set_gro` og statusane `GSO_OFF` / `GSO_STUCK`.
- `uds` (med `net` aktivert): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` i `uds_pass` (grensa `MAX_PASS_FD` er definert i `hio_trait`-kontrakten), samt hjelp til koding, dekoding og validering av kontrollmeldingar med `SCM_RIGHTS`; `extract_pass_fd_into` legg filskildarane direkte til lista til kallaren utan mellombels `Vec`.
- `fs`: POSIX-hjelp til opning, synkronisering, førehandsallokering, råd, områdelåsing og lenkjer.
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig` og `sig_to_kind`.
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd` og `shm_from_raw_fd`.
- `proc`: `encode_env_pair`, `build_envp` og `proc_kill`.
- `tty`: `PosixRawGuard`, `tty_info` og `tty_set_raw`.

For ikkje-Unix-mål blir ingen modul komplitert; crate-en kan likevel byggast som vanleg, noko som gjer det enklare å gjere delkontroll over heile arbeidsrommet.

## Filstruktur

- `src/lib.rs`: modultorganisering og trekkportslar.
- `src/err.rs`: feilfangst, signal-interrupt-retry og konstruksjon av uvaldige parameter.
- `src/aux.rs`: hjelpefull fullferdingshook-registry `AuxList` (grunnlag: `hio_slab::WeakHookList`) og vekjarlister-gjenvinning.
- `src/guard.rs`: rå beskrivarhjelp `check_raw_fd` og `set_cloexec`.
- `src/net.rs`: Sokkeladresse, namneoppslag, val for heiltal, konfigurasjonsbruk og gradert in-/utsendingsstorleik.
- `src/net_ext.rs`: Inaktivitetstid, linger, kringkasting, TTL, multicast, `sock_fionread`, batchgrenser og dekoding av hjelpedata.
- `src/udp.rs`: GSO/GRO-avdekningsstatusen `UdpAux` for Linux-datagram og `set_gro`.
- `src/uds.rs`: Unix-domene-sokkeladresse, åpning, binding og gjenvinning av gjenværende filer.
- `src/uds_pass.rs`: Overføring av filskildarar med `SCM_RIGHTS`, kontrollbuffert for `CmsgPassBuf` og hjelp til validering og koding/dekoding av kontrollmeldingar.
- `src/fs.rs`: POSIX fil- og mappe systemkall-hjelp.
- `src/signal.rs`: POSIX signalnummer og signaltype-kartlegging, delagt mellom alle bakendar og hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED`-mapping og delt-minne-beskrivar-innrullering.
- `src/proc.rs`: barnprosess-miljøkoding og signallevering.
- `src/tty.rs`: Henting av terminalinformasjon og vern for råmodus.

## Bruk og grensesnitt

Følgande døme krev at `net`-trekkt er aktivert:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Éin enkel koding av IPv4- og IPv6-adressar; bind, connect og accept delar same buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Systemkall som blir avbrote av signal vert reatt; andre feil vert returnerte uberyrd.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Avviser stengte beskrivarar for å unngå å gje -1 til kjernen.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Sokkeladresse

`SockAddrBuf` rommar både Linux-adresser med fast lengde og Darwin-prefiksen `sin_len`. `from_addr`, `as_ptr`, `addr_len` og `to_addr` dekkjer bind, connect, accept og namneoppslag. Adresselagringa blir initialisert etter behov: `from_addr` skriv berre den aktive varianten, medan `to_addr` berre les det skrive prefikset ut frå lengda. Utsendingsstien tømmer ikkje lenger resten av lagringsområdet.

### Sokkeloptimalisering

`net`-modulen tilbyr grunnleggjande funksjonar for adressekoding og val for heiltal; `net_ext` byggjer vidare på desse med inaktivitetstid, linger, kringkasting, TTL, IPv4-multicast, `sock_fionread` og `sock_peer`. `apply_sock_cfg` set `SockCfg` i kraft på filskildaren, medan `connect_in_progress` og `take_sock_error` handterer asynkron oppretting av samband. Når `udp` er aktivert, kjem dessutan `set_sock_tos` / `set_sock_ttl`, som skriv til IPv4- eller IPv6-felt ut frå adressefamilien.

### Utlasting av datagram

`UdpAux` bufrer avdekningsstatusen for `UDP_SEGMENT` for kvar Linux-datagramm sokkel: `GSO_OFF` tyder at kjernen nektar støtta eller at han er deaktivert, medan `GSO_STUCK` tyder at ein nøytral tilbakestilling mislykkast, og at kjernen frå då av deler opp data etter den avdekka segmentstorleiken. Begge statusane blir rekna som deaktiverte, og `gso_max_seg` returnerer høvesvis 1 og `GSO_PROBE_SEG`. `set_gro` slår samanmelding på mottakarsida av eller på; dersom kjernen ikkje støttar denne funksjonen, held han den opphavlege åtferda.

### Systemkall-retry

`retry_eintr` køyrer lukka på nytt når `EINTR` vert returnert; `retry_eintr_size` handterer systemkall som returnerer `isize`; andre feil vert umiddelbart returnerte som `IoError`, medan `interrupted` og `would_block` skil mellom retry og klarheit.

### Beskrivarhjelp

`check_raw_fd` avviser stengte beskrivarar før dei handast til kjernen; `set_cloexec` markerer beskrivaren som steng-ved-exec.

### Overføring av filskildarar

`uds_pass`-modulen kapslar inn overføring av filskildarar med `SCM_RIGHTS`: `CmsgPassBuf` tilbyr ei ordjustert kontrollbuffert, og éin melding kan ta med høgst `MAX_PASS_FD` filskildarar som definert i kontrakten. `validate_send_pass` og `validate_recv_pass` validerer nyttelengda, handteringslista og mottakskapasiteten før systemkallet blir utført; `fill_pass_cmsg` skriv `SCM_RIGHTS`-meldinga inn i `CmsgPassBuf` utan ei ny grensekontroll. `extract_pass_fd_li` hentar ut filskildarane og markerer dei med `FD_CLOEXEC` på ikkje-Linux-plattformer. Ved `MSG_CTRUNC`-avkorting eller asynkron avbrotning (gjennom `close_pass_fd_li`) blir installerte filskildarar lukka med O(1)-plass og utan heap-tilordning.

### Svak-hook-registry

`AuxList` registrerer tømmekrokar med `Weak<dyn AuxDrain>`; `register` legg dei til, `take_live` oppgraderer dei aktive krokane, `give_back` leverer dei tilbake, `reclaim_idle` fjernar døde element etter kapasitet, `has_idle_capacity` lèt hendingssløyfa avgjere om det trengst tøming, og `wake_li` køyrer tilbakekallet etter at lånet er avslutta.

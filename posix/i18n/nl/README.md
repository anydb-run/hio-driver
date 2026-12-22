# hio_posix

POSIX-gedeelde basislaag van de hio-runtime, met daarin de algemene Unix-functies die door de Linux- en macOS-backends worden gedeeld: systeemcall-hervatting, socket-adressen en -opties, Unix domein sockets, bestandssysteemcalls en signaal-mappings. Linux-specifiek topologie-onderzoek, de signaal-engine, batch-verbuuring van mappen, proces-afleiding en bestandsbewaking worden aangeleverd door [hio_linux_sys](https://docs.rs/hio_linux_sys); het portabelle deel van shared-memory-mappings en kindproces-omgevingscodering blijft hier; de blokkerende bestandspool en algemene bestandscontracten worden aangeleverd door [hio_fsblock](https://docs.rs/hio_fsblock).

De ready-loops van de twee systembackends verschillen, maar de onderliggende systeemcalls zijn vrijwel identiek. Door deze code op één plek te concentreren, houdt een backend alleen z'n eigen voltooiingsmechanisme; de verschillen in kernaanpassing worden gecentraliseerd in `cfg`-takken.

## Belangrijkste kenmerken

- Eénmalige codering van socket-adressen: `SockAddrBuf` ondersteunt zowel de vaste-lengte-adressen van Linux als de `sin_len`-prefix van Darwin; bind, connect, accept en naamopvraging delen dezelfde buffer.
- Dubbele kopieën van Unix-domeinsokkets elimineren: `SockAddrUn`, `bind_fd` en `reclaim_stale` verwerken bestandspaden, het Linux-abstractienamespace en de detectie van achtergebleven sokkets op een uniforme manier.
- Gecombineerde signaal-mapping: de conversie tussen POSIX-signaalnummers en `SignalKind` wordt slechts één keer onderhouden. De `sigaction`-handlers, wake-descriptorslots en procesniveau-registratie van Linux worden gedragen door hio_linux_sys; macOS `kqueue` behoudt z'n eigen installatie- en doorgeefmechanisme.
- Portable shared memory: `PosixShm` verenigt `MAP_SHARED`-mappings, validatie van de lengte van het backing-object, descriptor-inname en -vrijgave; de aanmaakmethode blijft per backend worden geleverd.
- Kindproces-basis: `encode_env_pair` / `build_envp` voltooien de omgevingscodering vóór `fork` of `posix_spawn`; `proc_kill` zendt unificaat standaard signalen.
- Register voor zwakke hooks: `AuxList` gebruikt de `WeakHookList` van [hio_slab](https://docs.rs/hio_slab) om zwakke hooks op te slaan; in elke ronde worden de overgebleven hooks opgewaardeerd naar `Rc` en aan de aanroeper overgedragen. Callbacks worden uitgevoerd nadat de lening is beëindigd en ondersteunen herintrapbare lussen; dode hooks worden in dezelfde legronde verwijderd.

## Feature-gating

- Standaard lege functies: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, sokketopties als integers, `configure_fd`, `apply_sock_cfg`, `iov_dst`; in `net_ext`: keepalive, linger, broadcast, TTL, multicast, `sock_fionread`, batchlimieten en hulpmiddelen voor hulpdata
- `tcp` (inschakelt ook `net`): `connect_in_progress` / `take_sock_error` (gedeeld met `uds`)
- `udp` (inschakelt ook `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux heeft daarnaast `UdpAux`, `set_gro` en de statussen `GSO_OFF` / `GSO_STUCK`
- `uds` (inschakelt ook `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, de `CmsgPassBuf` van `uds_pass` (de limiet `MAX_PASS_FD` is gedefinieerd in het `hio_trait`-contract), en hulpmiddelen voor coderen, decoderen en valideren van `SCM_RIGHTS`-besturingsberichten; `extract_pass_fd_into` voegt beschrijvers rechtstreeks toe aan de lijst van de aanroeper, zonder een tijdelijke `Vec`
- `fs`: POSIX-hulpmiddelen voor openen, synchroniseren, vooraf toewijzen, adviseren, bereiksloten en koppelingen
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Op niet-Unix-doelen wordt geen enkel module gecompileerd; de crate kan nog steeds probleemloos gebouwd worden, wat handig is voor workspace-wide feature-snijcontrole.

## Bestandslayout

- `src/lib.rs`: module-organisatie en feature-gating.
- `src/err.rs`: foutvangst, signaal-interrupt-hervatting en invalid-parameterconstructie.
- `src/aux.rs`: registratie van auxiliary-completielhoeken `AuxList` (onderliggend `hio_slab::WeakHookList`) en hergebruik van de wake-list.
- `src/guard.rs`: raw-descriptorhulpen `check_raw_fd` en `set_cloexec`.
- `src/net.rs`: sokketadressen, naamopzoeken, integeropties, toepassing van configuraties en grootte-indeling voor verzending en ontvangst.
- `src/net_ext.rs`: keepalive, linger, broadcast, TTL, multicast, `sock_fionread`, batchlimieten en decodering van hulpdata.
- `src/udp.rs`: GSO/GRO-detectiestatus `UdpAux` en `set_gro` voor Linux-datagrammen.
- `src/uds.rs`: Unix domein socket-adressen, openen, binden en hergebruik van residuele bestanden.
- `src/uds_pass.rs`: `SCM_RIGHTS`-overdracht van beschrijvers, de `CmsgPassBuf`-besturingsbuffer, en hulpmiddelen voor validatie en codering/decodering van besturingsberichten.
- `src/fs.rs`: POSIX-bestands- en mappensysteemcall-hulpen.
- `src/signal.rs`: mapping van POSIX-signaalnummers naar signaaltypes, gedeeld door alle backends en hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED`-mappings en shared-memory-descriptorinname.
- `src/proc.rs`: kindproces-omgevingscodering en signaalafgifte.
- `src/tty.rs`: terminalinformatie opvragen en een bewaker voor de ruwe modus.

## Gebruik en interfaces

De volgende voorbeelden vereisen dat de `net`-feature is ingeschakeld:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4- en IPv6-adressen worden éénmalig gecodeerd; bind, connect en accept delen dezelfde buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Systeemcalls die door een signaal worden onderbroken, worden herhaald; andere fouten worden ongewijzigd teruggegeven.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Weigert reeds gesloten descriptors om te voorkomen dat -1 naar de kernel wordt gestuurd.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socket-adressen

`SockAddrBuf` biedt plaats aan zowel de vaste adresgrootte van Linux als het `sin_len`-prefix van Darwin; `from_addr`, `as_ptr`, `addr_len` en `to_addr` dekken bind, connect, accept en naamopzoeken. De adresopslag wordt naar behoefte geïnitialiseerd: `from_addr` schrijft alleen de actieve variant, `to_addr` leest voor een opgegeven lengte alleen het reeds geschreven prefix, en de verzendroute maakt de achterkant van de opslag niet langer leeg.

### Sokketoptimalisatie

De `net`-module levert basisfuncties voor adrescodering en integeropties; `net_ext` implementeert daarop keepalive, linger, broadcast, TTL, IPv4-multicast, `sock_fionread` en `sock_peer`. `apply_sock_cfg` past `SockCfg` toe op een beschrijver; `connect_in_progress` en `take_sock_error` verwerken asynchrone verbindingsopzetten. Met `udp` ingeschakeld zijn er tevens `set_sock_tos` / `set_sock_ttl`, die afhankelijk van de adresfamilie IPv4- of IPv6-velden invullen.

### Datagramoffload

`UdpAux` cachel de `UDP_SEGMENT`-detectiestatus voor elk Linux-datagrammestikket: `GSO_OFF` geeft aan dat de kernel de functie heeft geweigerd of uitgeschakeld; `GSO_STUCK` geeft aan dat een neutrale reset is mislukt en de kernel voortaan pakketten splitst volgens de segmentlengte van de probe. Beide statussen worden als uitgeschakeld beschouwd; `gso_max_seg` geeft respectievelijk 1 en `GSO_PROBE_SEG` terug. `set_gro` schakelt de samenvoeging aan de ontvangstkant in; als de kernel deze optie niet ondersteunt, blijft het oorspronkelijke gedrag behouden.

### Systeemcall-hervatting

`retry_eintr` herstart de closure bij een `EINTR`-return; `retry_eintr_size` behandelt systeemcalls die `isize` teruggeven. Overige fouten worden onmiddellijk als `IoError` teruggegeven; `interrupted` en `would_block` dienen om hervatting van ready te onderscheiden.

### Descriptorhulpen

`check_raw_fd` weigert reeds gesloten descriptors vóór ze aan de kernel worden overhandigd; `set_cloexec` markeert een descriptor als close-on-exec.

### Overdracht van beschrijvers

De `uds_pass`-module kapselt de `SCM_RIGHTS`-overdracht van beschrijvers in: `CmsgPassBuf` levert een op woordgrenzen uitgelijnde besturingsbuffer; één bericht bevat maximaal `MAX_PASS_FD` beschrijvers, zoals gedefinieerd in het contract. `validate_send_pass` en `validate_recv_pass` controleren vóór de systeemoproep de payloadlengte, de lijst met handles en de ontvangstcapaciteit. `fill_pass_cmsg` schrijft het `SCM_RIGHTS`-bericht in de `CmsgPassBuf` zonder een tweede grenscontrole uit te voeren. `extract_pass_fd_li` extraheert de beschrijvers en markeert ze op niet-Linux-platforms met `FD_CLOEXEC`; bij `MSG_CTRUNC`-afkapping of asynchrone annulering (`close_pass_fd_li`) worden de reeds geïnstalleerde beschrijvers gesloten met O(1)-ruimte en zonder heap-allocatie.

### Weak-hakenregistratie

`AuxList` registreert leegmaak-hooks met `Weak<dyn AuxDrain>`; `register` voegt ze toe, `take_live` promoot actieve hooks, `give_back` geeft ze terug, `reclaim_idle` verwijdert dode items op basis van de capaciteit, `has_idle_capacity` laat de eventloop bepalen of leegmaken nodig is, en `wake_li` voert de callback uit nadat het lenen is voltooid.

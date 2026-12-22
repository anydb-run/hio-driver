# hio_posix

Fonament POSIX públic del runtime hio, que allotja les capacitats Unix comunes compartides pels backends de Linux i macOS: reintent de crides al sistema, adreces i opcions de socket, sockets de domini Unix, crides al sistema de fitxers i mapeig de senyals. La detecció de topologia exclusiva de Linux, el motor de senyals, l'escaneig massiu de directoris, la derivació de processos i la monitorització de fitxers són proporcionats per [hio_linux_sys](https://docs.rs/hio_linux_sys); la part portàtil del mapeig de memòria compartida i la codificació d'entorn de subprocess es mantenen aquí; el pool de fitxers bloquejant i el contracte genèric de fitxers són proporcionats per [hio_fsblock](https://docs.rs/hio_fsblock).

Els dos backends de sistema tenen bucles de disponibilitat diferents, però les crides al sistema subjacents són gairebé idèntiques. Col·locant aquest codi en un sol lloc, els backends només mantenen els seus respectius mecanismes de finalització; les diferències d'adaptació al nucli s'expressen de forma centralitzada mitjançant branques `cfg`.

## Característiques principals

- Codificació en un sol pas de l'adreça de socket: `SockAddrBuf` admet simultàniament les adreces de longitud fixa de Linux i el prefix `sin_len` de Darwin; bind, connect, accept i la consulta de noms les comparteixen.
- Eliminació de còpies duplicades de sòcols Unix: `SockAddrUn`, `bind_fd` i `reclaim_stale` gestionen de manera unificada les rutes de fitxer, els espais de noms abstractes de Linux i la detecció de sòcols residuals.
- Mapeig de senyals unificat: la conversió de números de senyal POSIX a `SignalKind` es manté en una única còpia. Els gestors `sigaction` de Linux, els llocs de descriptors d'activació i el registre a nivell de procés els porta hio_linux_sys; el `kqueue` de macOS manté el seu propi mecanisme d'instal·lació i pas.
- Memòria compartida portàtil: `PosixShm` unifica el mapeig `MAP_SHARED`, la validació de longitud de l'objecte de suport, l'adopció i alliberament de descriptors; el mètode de creació segueix sent proporcionat per cada backend.
- Fonament de subprocess: `encode_env_pair` / `build_envp` completa la codificació de l'entorn abans de fork o `posix_spawn`; `proc_kill` lliura senyals estàndard de forma unificada.
- Registre de ganxos febles: `AuxList` utilitza `WeakHookList` de [hio_slab](https://docs.rs/hio_slab) per emmagatzemar els ganxos febles; en cada ronda, els ganxos vius es promouen a `Rc` i es lliuren al cridador; les crides de tornada s'executen un cop acaba el préstec i admeten bucles reentrants; els ganxos ja morts s'eliminen en la mateixa buidatge.

## Portades de característiques

- Característiques buides per defecte: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, opcions de sòcol numèriques, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext`: keepalive, linger, difusió, TTL, multicast, `sock_fionread`, límit de lot i utilitats de dades auxiliars
- `tcp` (activa `net`): `connect_in_progress` / `take_sock_error` (compartit amb `uds`)
- `udp` (activa `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux inclou també `UdpAux`, `set_gro` i els estats `GSO_OFF` / `GSO_STUCK`
- `uds` (activa `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` de `uds_pass` (el límit `MAX_PASS_FD` es defineix al contracte de `hio_trait`) i utilitats de codificació, descodificació i validació de paquets de control `SCM_RIGHTS`; `extract_pass_fd_into` afegeix directament els descriptors a la llista del cridador, sense necessitat d'un `Vec` temporal
- `fs`: utilitats POSIX d'obertura/sincronització/preassignació/advisory/bloqueig per rangos/enllaços
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Els objectius no Unix no compilen cap mòdul; el crate continua construint-se correctament, afavorint la verificació de tallades de tot el workspace.

## Disposició de fitxers

- `src/lib.rs`: organització de mòduls i portades de característiques.
- `src/err.rs`: captura d'errors, reintent d'interrupció per senyal i construcció de paràmetres invàlids.
- `src/aux.rs`: registre de ganxes auxiliars de finalització `AuxList` (el subjacent és `hio_slab::WeakHookList`) i recuperació de la llista d'activació.
- `src/guard.rs`: auxili de descriptors crús `check_raw_fd` i `set_cloexec`.
- `src/net.rs`: adreces de sòcol, consulta de noms, opcions numèriques, aplicació de configuració i classificació de dimensions de rebuda i enviament.
- `src/net_ext.rs`: keepalive, linger, difusió, TTL, multicast, `sock_fionread`, límit de lot i descodificació de dades auxiliars.
- `src/udp.rs`: estat de detecció GSO/GRO dels datagrames de Linux, `UdpAux` i `set_gro`.
- `src/uds.rs`: adreces de socket de domini Unix, obertura, vinculació i recuperació de fitxers residuals.
- `src/uds_pass.rs`: transferència de descriptors mitjançant `SCM_RIGHTS`, búfer de control `CmsgPassBuf` i utilitats de validació i codificació/descodificació de paquets de control.
- `src/fs.rs`: auxili de crides al sistema de fitxers i directoris POSIX.
- `src/signal.rs`: mapeig de números de senyal POSIX i tipus de senyal, compartit per cada backend i hio_linux_sys.
- `src/shm.rs`: mapeig `MAP_SHARED` i adopció de descriptors de memòria compartida.
- `src/proc.rs`: codificació de l'entorn de subprocess i lliurament de senyals.
- `src/tty.rs`: consulta d'informació del terminal i guarda del mode brut.

## Ús i interfície

Els següents exemples requereixen activar la característica `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Codificació en un sol pas d'adreces IPv4 i IPv6; bind, connect i accept comparteixen el mateix bufer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Les crides al sistema interrompudes per senyal es reintenten; els altres errors es tornen tal qual.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Rebolts els descriptors ja tancats, per evitar passar -1 al nucli.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adreces de socket

`SockAddrBuf` conté tant les adreces de longitud fixa de Linux com el prefix `sin_len` de Darwin; `from_addr`, `as_ptr`, `addr_len` i `to_addr` cobreixen bind, connect, accept i consulta de noms. L'emmagatzematge de l'adreça s'inicialitza sota demanda: `from_addr` només escriu la variant activa, `to_addr` només llegeix el prefix ja escrit segons la longitud, i la ruta d'enviament ja no esbuixa la cua de l'emmagatzematge.

### Ajustos de sòcol

El mòdul `net` ofereix funcions bàsiques de codificació d'adreces i opcions numèriques; `net_ext` hi implementa keepalive, linger, difusió, TTL, multicast IPv4, `sock_fionread` i `sock_peer`. `apply_sock_cfg` aplica `SockCfg` al descriptor, i `connect_in_progress` amb `take_sock_error` gestionen la connexió asíncrona; en activar `udp`, també hi ha `set_sock_tos` / `set_sock_ttl`, que escriuen els camps IPv4 o IPv6 segons la família d'adreces.

### Descàrrega de datagrames

`UdpAux` emmagatzema en memòria cau l'estat de detecció de `UDP_SEGMENT` de cada sòcol de datagrames de Linux: `GSO_OFF` indica que el nucli ho rebutja o que està desactivat, i `GSO_STUCK` indica que el restableiximent neutral ha fallat i que el nucli fragmentarà a partir d'aleshores segons la longitud de segment provada; ambdós estats es consideren desactivats, i `gso_max_seg` retorna 1 i `GSO_PROBE_SEG` respectivament. `set_gro` activa o desactiva la fusió al costat de rebuda; si el nucli no implementa aquesta opció, es manté el comportament original.

### Reintent de crides al sistema

`retry_eintr` reinicia el tancament quan es retorna `EINTR`; `retry_eintr_size` tracta crides al sistema que retornen `isize`; els altres errors es retornen immediatament com a `IoError`; `interrupted` i `would_block` serveixen per distingir reintent de disponibilitat.

### Auxilis de descriptors

`check_raw_fd` rebolts els descriptors tancats abans de passar-los al nucli; `set_cloexec` marca el descriptor com a alliberat en tancar.

### Transferència de descriptors

El mòdul `uds_pass` encapsula la transferència de descriptors mitjançant `SCM_RIGHTS`: `CmsgPassBuf` proporciona un búfer de control alineat per paraules, i un únic missatge pot portar com a màxim `MAX_PASS_FD` descriptors segons el contracte. `validate_send_pass` i `validate_recv_pass` validen la longitud de la càrrega, la llista de manetes i la capacitat de rebuda abans d'entrar a la crida de sistema; `fill_pass_cmsg` escriu el missatge `SCM_RIGHTS` al `CmsgPassBuf` sense una segona comprovació de límits, i `extract_pass_fd_li` extreu els descriptors i, en plataformes que no siguin Linux, els marca amb `FD_CLOEXEC`; en cas de truncament per `MSG_CTRUNC` o cancel·lació asíncrona (`close_pass_fd_li`), tanca els descriptors ja instal·lats amb un consum d'espai O(1) i sense cap assignació de muntanya.

### Registre de ganxes dèbils

`AuxList` registra ganxos de buidat mitjançant `Weak<dyn AuxDrain>`; `register` els afegeix, `take_live` actualitza els ganxos actius, `give_back` els retorna, `reclaim_idle` elimina els elements ja morts segons la capacitat, `has_idle_capacity` permet al bucle d'esdeveniments determinar si cal buidar, i `wake_li` executa el callback un cop finalitza el préstec.

# hio_posix

POSIX spoločný základ runtime hio, ktorý obsahuje bežné Unix schopnosti zdieľané backendmi Linux a macOS: opakovanie systémových volaní, adresy a možnosti soketov, Unix domain sokety, systémové volania súborového systému a mapovanie signálov. Špecificky pre Linux – topologické snímanie, signálový engine, hromadné skenovanie directorií, odvodzovanie procesov a monitorovanie súborov – zabezpečuje [hio_linux_sys](https://docs.rs/hio_linux_sys); portovateľná časť mapovania zdieľanej pamäte a kódovania prostredia detského procesu zostáva tu; blokový súborový pool a univerzálna súborová zmluva zabezpečuje [hio_fsblock](https://docs.rs/hio_fsblock).

Hotovostné slučky dvoch systémových backendov sa líšia, ale základné systémové volania sú takmer rovnaké. Tieto kódy sú umiestnené na jednom mieste, backends si ponechávajú iba vlastný mechanizmus dokončenia; rozdiely v prispôsobení jadra vyjadruje centralizovaný `cfg` odbočka.

## Hlavné vlastnosti

- Jedno kódovanie adresy soketu: `SockAddrBuf` podporuje zároveň fixnú dĺžku adresy Linux a `sin_len` prefix Darwin, zdieľaný pre bind, connect, accept a dopyt názvu.
- Odstránenie duplicitných kópií Unixových doménových soketov: `SockAddrUn`, `bind_fd` a `reclaim_stale` jednotne spracúvajú cesty k súborom, abstraktné názvové priestory Linuxu a detekciu pozostatkových soketov.
- Jednotné mapovanie signálov: prevod medzi číslom POSIX signálu a `SignalKind` sa udržiava len na jednom mieste. `sigaction` handler, sloty spúšťacieho deskriptora a procesná registrácia Linux nesie hio_linux_sys; macOS `kqueue` si ponecháva vlastný mechanizmus inštalácie a prenosu.
- Portovateľná zdieľaná pamäť: `PosixShm` jednotne spracúva `MAP_SHARED` mapovanie, kontrolu dĺžky zázemného objektu, absorpciu a uvoľnenie deskriptora; spôsob vytvorenia stále zabezpečujú jednotlivé backends.
- Základ detského procesu: `encode_env_pair` / `build_envp` dokončí kódovanie prostredia pred fork alebo `posix_spawn`, `proc_kill` jednotne odosiela štandardné signály.
- Registrár slabých háčikov: `AuxList` používa `WeakHookList` z [hio_slab](https://docs.rs/hio_slab) na ukladanie slabých háčikov; v každom kole sa žijúce háčiky povýšia na `Rc` a odovzdajú sa volajúcemu; spätné volania sa spúšťajú po skončení požičiavania a podporujú reentrabilné cykly, mŕtve háčiky sa odstránia pri tom istom vyprázdnení.

## Ovládanie vlastností

- Predvolané prázdne funkcie: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, celočíselné možnosti soketov, `configure_fd`, `apply_sock_cfg`, `iov_dst`; v `net_ext` keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, limit dávkovania a pomocné funkcie na spracovanie pomocných údajov
- `tcp` (vrátane zapnutia `net`): `connect_in_progress` / `take_sock_error` (zdieľané s `uds`)
- `udp` (vrátane zapnutia `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux navyše ponúka `UdpAux`, `set_gro` a stavy `GSO_OFF` / `GSO_STUCK`
- `uds` (vrátane zapnutia `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` v `uds_pass` (limit `MAX_PASS_FD` je definovaný v zmluve `hio_trait`) a pomocné funkcie na kódovanie, dekódovanie a overovanie riadiacich správ `SCM_RIGHTS`; `extract_pass_fd_into` priamo dopĺňa popisovače do zoznamu volajúceho bez dočasného `Vec`
- `fs`: pomocné funkcie pre POSIX otváranie/synchronizáciu/predalokáciu/odporúčania/zámočenie rozsahov/odkazy
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Ne-Unix cieľ neprekompiluje žiadny modul, crate sa stále správne zostaví, čo uľahčuje kontrolu celého rezu pracoviska.

## Štruktúra súborov

- `src/lib.rs`: Organizácia modulov a ovládanie vlastností.
- `src/err.rs`: Zachytenie chýb, opakovanie po signálovom prerúšení a konštrukcia neplatných parametrov.
- `src/aux.rs`: Registrácia pomocných dokončovacích hákov `AuxList` (základ je `hio_slab::WeakHookList`) a opätovné získanie zoznamu spúšťania.
- `src/guard.rs`: Pomocníka pre surový deskriptor `check_raw_fd` a `set_cloexec`.
- `src/net.rs`: adresy soketov, vyhľadávanie názvov, celočíselné možnosti, aplikácia konfigurácie a stupňovité veľkosti odosielania a prijímania.
- `src/net_ext.rs`: keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, limit dávkovania a dekódovanie pomocných údajov.
- `src/udp.rs`: stavy detekcie GSO/GRO pre Linuxové datagramové sokety `UdpAux` a `set_gro`.
- `src/uds.rs`: Adresa Unix domain soketu, otvorenie, viazanie a opätovné získanie reziduálneho súboru.
- `src/uds_pass.rs`: prenos popisovačov cez `SCM_RIGHTS`, riadiaci buffer `CmsgPassBuf` a pomocné funkcie na overovanie a kódovanie/dekódovanie riadiacich správ.
- `src/fs.rs`: Pomocníka pre systémové volania POSIX súborov a directorií.
- `src/signal.rs`: Mapovanie čísla POSIX signálu na druh signálu, zdieľaný medzi backendmi a hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED` mapovanie a absorpcia deskriptora zdieľanej pamäte.
- `src/proc.rs`: Kódovanie prostredia detského procesu a odosielanie signálov.
- `src/tty.rs`: získavanie informácií o termináli a strážca režimu raw.

## Použitie a rozhranie

Nasledujúce príklady vyžadujú zapnutú vlastnosť `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Jedno kódovanie adresy IPv4 a IPv6, bind, connect, accept zdieľajú rovnaký buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Ak systémové volanie preruší signál, opaková sa; iné chyby sa vracajú bez zmeny.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Odmietne zavretý deskriptor, aby sa -1 neprepisalo do jadra.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adresa soketu

`SockAddrBuf` zároveň pojme pevné adresy Linuxu aj predponu `sin_len` systému Darwin; `from_addr`, `as_ptr`, `addr_len` a `to_addr` pokrývajú bind, connect, accept a vyhľadávanie názvov. Ukladanie adresy sa inicializuje podľa potreby: `from_addr` zapisuje iba aktívnu variantu, `to_addr` podľa dĺžky iba číta už zapísanú predponu a odosielacia cesta už nevyprázdňa chvost úložiska.

### Vyladenie soketov

Modul `net` poskytuje základné funkcie na kódovanie adries a celočíselné možnosti; `net_ext` na nich implementuje keep-alive, linger, broadcast, TTL, IPv4 multicast, `sock_fionread` a `sock_peer`. `apply_sock_cfg` aplikuje `SockCfg` na popisovač, `connect_in_progress` a `take_sock_error` riešia asynchrónne vytváranie spojenia; po zapnutí `udp` pribúdajú `set_sock_tos` / `set_sock_ttl`, ktoré podľa adresnej rodiny zapisujú polia IPv4 alebo IPv6.

### Odľahčenie datagramov

`UdpAux` ukladá do vyrovnávacej pamäte stav detekcie `UDP_SEGMENT` pre každý Linuxový datagramový soket: `GSO_OFF` znamená, že jadro odmietlo alebo funkciu vyplo, `GSO_STUCK` znamená, že neutrálny reset zlyhal a jadro bude ďalej rozdeľovať dáta podľa detekovanej veľkosti segmentu; oba stavy sa považujú za zakázané a `gso_max_seg` vracia v poradí 1 a `GSO_PROBE_SEG`. `set_gro` prepína zlučovanie na prijímacej strane; ak jadro túto možnosť neimplementuje, zachová sa pôvodné správanie.

### Opakovanie systémových volaní

`retry_eintr` pri návrate `EINTR` prebeží closure, `retry_eintr_size` spracúva systémové volania vracejúce `isize`; iné chyby sa okamžite vrátia ako `IoError`, `interrupted` a `would_block` rozlišujú opakovanie a hotovosť.

### Pomocníka pre deskriptory

`check_raw_fd` pred odovzdáním do jadra odmieta zavretý deskriptor, `set_cloexec` označí deskriptor na uvoľnenie pri zavretí.

### Prenos popisovačov

Modul `uds_pass` obaľuje prenos popisovačov cez `SCM_RIGHTS`: `CmsgPassBuf` poskytuje riadiaci buffer zarovnaný na slovo a jedna správa môže niesť najviac `MAX_PASS_FD` popisovačov podľa zmluvy. `validate_send_pass` a `validate_recv_pass` pred systémovým volaním overia dĺžku nákladu, zoznam úchytov a kapacitu prijímača; `fill_pass_cmsg` zapisuje správu `SCM_RIGHTS` do `CmsgPassBuf` bez ďalšej hranicovej kontroly, `extract_pass_fd_li` extrahuje popisovače a na platformách iných než Linux nastaví `FD_CLOEXEC`; pri oreze `MSG_CTRUNC` alebo asynchrónnom zrušení (`close_pass_fd_li`) zavrie nainštalované popisovače s priestorovou náročnosťou O(1) a bez alokácie na kope.

### Registrácia slabých hákov

`AuxList` registruje odvolávacie háčky pomocou `Weak<dyn AuxDrain>`; `register` ich pridáva, `take_live` aktualizuje háčky aktívnych položiek, `give_back` ich vracia, `reclaim_idle` odstraňuje mŕtve položky podľa kapacity, `has_idle_capacity` umožňuje event loopu určiť, či je potrebné vyprázdniť zásobník, a `wake_li` po skončení požičiavania spustí spätné volanie.

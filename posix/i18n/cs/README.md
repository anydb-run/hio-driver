# hio_posix

POSIX společný základ pro běhové prostředí hio, obsahující běžné Unixové schopnosti sdílené mezi backendy Linux a macOS: opakování systémových volání, adresy a volby socketů, unixové doménové sokety, volání souborového systému a mapování signálů. Vyskytující se pouze v Linuxu detekce topologie, signálový engine, dávkové skenování adresářů, generování procesů a monitorování souborů zajišťuje [hio_linux_sys](https://docs.rs/hio_linux_sys); přenositelné části mapování sdílené paměti a kódování prostředí dceřiných procesů zůstávají zde; blokující souborový pool a obecná souborová smlouva zajišťuje [hio_fsblock](https://docs.rs/hio_fsblock).

Smyčky hotovosti obou systémových backendů se liší, ale podkladová systémová volání jsou téměř totožná. Uložení tohoto kódu na jednom místě umožňuje backendům ponechat si pouze vlastní mechanismy dokončení; rozdíly v adaptaci jádra jsou vyjádřeny centralizovaně prostřednictvím `cfg` odvětví.

## Klíčové vlastnosti

- Jednorázové kódování socketové adresy: `SockAddrBuf` zároveň podporuje adresy pevné délky v Linuxu i prefix `sin_len` v Darwinu; bind, connect, accept a dotazy na jméno jej sdílejí.
- Odstranění duplicitních kopií Unixových doménových soketů: `SockAddrUn`, `bind_fd` a `reclaim_stale` jednotně zpracovávají souborové cesty, abstraktní jmenné prostory Linuxu a detekci pozůstatkových soketů.
- Unifikovaná mapace signálů: konverze mezi čísly POSIX signálů a `SignalKind` se udržuje pouze na jednom místě. Průvodce `sigaction` v Linuxu, sloty buzení deskriptorů a procesní registr zajišťuje hio_linux_sys; `kqueue` v macOS si zachovává vlastní mechanismus instalace a přenosu.
- Přenositelná sdílená paměť: `PosixShm` unifikuje mapování `MAP_SHARED`, validaci délky záložního objektu, inkorporaci a uvolnění deskriptorů; způsob vytvoření stále zajišťují jednotlivé backends.
- Základ pro dceřiné procesy: `encode_env_pair` / `build_envp` dokončí kódování prostředí před fork nebo `posix_spawn`; `proc_kill` jednotně doručí standardní signály.
- Registr slabých háčků: `AuxList` používá `WeakHookList` z [hio_slab](https://docs.rs/hio_slab) k ukládání slabých háčků; v každém kole převede živé háčky na `Rc` a předá je volající straně; zpětné volání se spustí po skončení zápůjčky, je rekurzivní, mrtvé háčky se odstraní při stejném vyprázdnění.

## Brány vlastností

- Výchozí prázdné funkce: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, celočíselné soketové volby, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext` – keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, limit hromadné operace a pomocné funkce pro pomocná data
- `tcp` (spolu se zapnutím `net`): `connect_in_progress` / `take_sock_error` (sdíleno s `uds`)
- `udp` (spolu se zapnutím `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux navíc nabízí `UdpAux`, `set_gro` a stavy `GSO_OFF` / `GSO_STUCK`
- `uds` (spolu se zapnutím `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` v `uds_pass` (limit `MAX_PASS_FD` je definován ve smlouvě `hio_trait`) a pomocné funkce pro kódování, dekódování a ověřování řídicích zpráv `SCM_RIGHTS`; `extract_pass_fd_into` přímo přidává popisovače do seznamu volající strany bez dočasné `Vec`
- `fs`: pomocné funkce pro POSIX otevření, synchronizaci, předpřidělení, doporučení, rozsahové zámky a odkazy
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Neunixové cíle nezkompilují žádný modul; crate se stále správně sestaví, což usnadňuje kontrolu řezů celého workspace.

## Rozvržení souborů

- `src/lib.rs`: Organizace modulů a brány vlastností.
- `src/err.rs`: Zachycení chyb, opakování při přerušení signálem a konstrukce neplatných parametrů.
- `src/aux.rs`: Registr auxiliary dokončovacích háčků `AuxList` (podklad `hio_slab::WeakHookList`) a úklid seznamu buzení.
- `src/guard.rs`: Asistence surových deskriptorů `check_raw_fd` a `set_cloexec`.
- `src/net.rs`: adresy soketů, dotazy na název, celočíselné volby, aplikace konfigurace a stupňování velikostí odesílání a příjmu.
- `src/net_ext.rs`: keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, limit hromadné operace a dekódování pomocných dat.
- `src/udp.rs`: stavy detekce GSO/GRO pro datagramy Linuxu, `UdpAux` a `set_gro`.
- `src/uds.rs`: Adresy unixových doménových socketů, otevírání, vazba a úklid reziduálních souborů.
- `src/uds_pass.rs`: předávání popisovačů `SCM_RIGHTS`, řídicí vyrovnávací paměť `CmsgPassBuf`, ověřování a pomocné funkce pro kódování a dekódování řídicích zpráv.
- `src/fs.rs`: Volání systémových funkcí POSIX pro soubory a adresáře.
- `src/signal.rs`: Mapování čísel POSIX signálů a druhů signálů, sdílená mezi backendy a hio_linux_sys.
- `src/shm.rs`: Mapování `MAP_SHARED` a inkorporace deskriptorů sdílené paměti.
- `src/proc.rs`: Kódování prostředí dceřiných procesů a doručování signálů.
- `src/tty.rs`: dotaz na informace o terminálu a strážný mechanismus pro raw režim.

## Použití a rozhraní

Následující příklad vyžaduje aktivaci vlastnosti `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Jednorázové kódování IPv4 a IPv6 adres; bind, connect, accept sdílejí tutéž bufu.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Systémová volání přerušená signálem se opakují; ostatní chyby se vracejí nezměněné.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Zamítnutí uzavřeného deskriptoru, aby se -1 nedostalo do jádra.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adresy socketů

`SockAddrBuf` současně pojme pevně dlouhé adresy Linuxu i předponu `sin_len` systému Darwin; `from_addr`, `as_ptr`, `addr_len` a `to_addr` pokrývají bind, connect, accept a dotazy na název. Úložiště adres se inicializuje podle potřeby: `from_addr` zapisuje pouze aktivní variantu, `to_addr` podle délky čte pouze již zapsanou předponu, odesílací cesta již nevymazuje zadní část úložiště.

### Vyladění soketů

Modul `net` poskytuje základní funkce pro kódování adres a celočíselné volby; `net_ext` na nich implementuje keep-alive, linger, broadcast, TTL, IPv4 multicast, `sock_fionread` a `sock_peer`. `apply_sock_cfg` aplikuje `SockCfg` na popisovač, `connect_in_progress` a `take_sock_error` zpracovávají asynchronní navázání spojení; po zapnutí `udp` přibývají `set_sock_tos` / `set_sock_ttl`, které podle adresního rodu zapisují do pole IPv4 nebo IPv6.

### Odlehčení datagramů

`UdpAux` ukládá do mezipaměti stav detekce `UDP_SEGMENT` pro každý datagramový soket Linuxu: `GSO_OFF` znamená, že jádro funkci odmítlo nebo vypnulo, `GSO_STUCK` znamená, že neutrální reset selhal a jádro od této chvíle rozděluje datagramy podle zjištěné délky segmentu; oba stavy se považují za zakázané, `gso_max_seg` vrací v uvedeném pořadí 1 a `GSO_PROBE_SEG`. `set_gro` zapíná nebo vypíná slučování na přijímací straně; pokud jádro tuto volbu nepodporuje, zachová se původní chování.

### Opakování systémových volání

`retry_eintr` při návratu `EINTR` zavolá uzavření znovu; `retry_eintr_size` zpracovává systémová volání vracící `isize`; ostatní chyby se okamžitě vrací jako `IoError`; `interrupted` a `would_block` slouží k rozlišení opakování a hotovosti.

### Asistence deskriptorů

`check_raw_fd` před odevzdáním do jádra zamítne uzavřené deskriptory; `set_cloexec` označí deskriptor jako uvolnit při zavření.

### Předávání popisovačů

Modul `uds_pass` obaluje předávání popisovačů `SCM_RIGHTS`: `CmsgPassBuf` poskytuje na slovo zarovnanou řídicí vyrovnávací paměť, přičemž jedna zpráva může nést nejvýše `MAX_PASS_FD` popisovačů definovaných ve smlouvě. `validate_send_pass` a `validate_recv_pass` před vstupem do systémového volání ověřují délku užitečného zatížení, seznam popisovačů a přijímací kapacitu; `fill_pass_cmsg` zapisuje zprávu `SCM_RIGHTS` do `CmsgPassBuf` bez druhého ověření hranic, `extract_pass_fd_li` extrahuje popisovače a na platformách jiných než Linux nastavuje `FD_CLOEXEC`; při oříznutí `MSG_CTRUNC` nebo asynchronním zrušení (`close_pass_fd_li`) uzavře nainstalované popisovače s prostorovou náročností O(1) a bez alokace na haldě.

### Registr slabých háčků

`AuxList` registruje hooky vyprázdnění pomocí `Weak<dyn AuxDrain>`, `register` přidá, `take_live` povýší živý hook, `give_back` vrátí, `reclaim_idle` odřízne mrtvé položky podle kapacity, `has_idle_capacity` slouží cyklu událostí pro určení, zda je vyprázdnění zapotřebí, `wake_li` spustí zpětné volání po ukončení vypůjčení.

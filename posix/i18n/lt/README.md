# hio_posix

hio vykdomosios aplinkos POSIX bendrasis pagrindas, kuriame kaupiamos Linux ir macOS backendams bendros paprastosios Unix galimybės: sistemos iškvietimų pakartojimas, lizdų adresai ir parinktys, Unix domenų lizdai, failų sistemos iškvietimai ir signalų atvaizdavimas. Tik Linux skirtas topologijos aptikimas, signalų variklis, masinis katalogų nuskaitymas, procesų generavimas ir failų stebėjimas teikiami per [hio_linux_sys](https://docs.rs/hio_linux_sys), bendrojo atminio atvaizdavimo ir dukros proceso aplinkos kodavimo portuojamosios dalys lieka čia; blokuojantis failų baseinas ir bendrasis failų sutarties aprašymas teikiami per [hio_fsblock](https://docs.rs/hio_fsblock).

Abiejų sistemos backendų pasirengimo ciklai skiriasi, bet apatiniai sistemos iškvietimai beveik identiški. Šį kodą suskeliame vienoje vietoje, backendai laiko tik savo užbaigimo mechanizmus, o branduolio adaptacijos skirtumus centruotai reiškia `cfg` šakos.

## Pagrindinės savybės

- Vieno kartų lizdo adreso kodavimas: `SockAddrBuf` vienu metu palaiko Linux fikso ilgio adresus ir Darwin `sin_len` prefiksą; bind, connect, accept ir pavadinimo užlausos juos pasidalija.
- Eliminuojamos dubliuojamos Unix domeno soketų kopijos: `SockAddrUn`, `bind_fd`, `reclaim_stale` vieningai tvarko failų kelius, Linux abstrakčiųjų pavadinimų erdves bei likusio soketo aptikimą.
- Bendras signalų atvaizdavimas: POSIX signalų numerių ir `SignalKind` konversija palaikoma vienoje vietoje. Linux `sigaction` apdorotojai, pabudimo deskriptoriaus vietos ir procesų registras nešami per hio_linux_sys; macOS `kqueue` laiko savo diegimo ir perdavimo mechanizmus.
- Portuojama bendroji atmintis: `PosixShm` vieningai valdo `MAP_SHARED` atvaizdavimą, rezervinio objekto ilgio patikrinimą, descriptorių perėmimą ir atlaisvinimą; sukūrimo būdą vis tiek teikia kiekvienas backendas.
- Dukros proceso pagrindas: `encode_env_pair` / `build_envp` prieš fork arba `posix_spawn` užbaigia aplinkos kodavimą, `proc_kill` vieningai perduoda standartinius signalus.
- Silpnųjų kabliukų registras: `AuxList` naudoja [hio_slab](https://docs.rs/hio_slab) `WeakHookList` silpniems kabliukams saugoti; kiekviename cikle gyvujantys kabliukai atnaujinami į `Rc` ir perduodami kviečiančiajai; atšaukimo funkcijos vykdomos baigus skolinimą, ciklas yra įtraukiamasis, o mirę kabliukai pašalinami vienu ištuštinimo veiksmu.

## Funkcijų valdymas

- Numatytos tuščios funkcijos: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, sveikųjų skaičių soketo parinktys, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext` – gyvybingumo, linger, transliacijos, TTL, multicast, `sock_fionread`, didžiausio siuntinio ir pagalbos duomenų funkcijos
- `tcp` (kartu įjungiant `net`): `connect_in_progress` / `take_sock_error` (bendrai naudojama su `uds`)
- `udp` (kartu įjungiant `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux taip pat turi `UdpAux`, `set_gro` bei `GSO_OFF` / `GSO_STUCK` būsenas
- `uds` (kartu įjungiant `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `uds_pass` `CmsgPassBuf` (`MAX_PASS_FD` viršutinė riba apibrėžta `hio_trait` sutartyje) bei `SCM_RIGHTS` kontrolinių pranešimų kodavimo, dekodavimo ir patikros pagalbos funkcijos; `extract_pass_fd_into` tiesiogiai papildo kviečiančiosios pusės deskriptorių sąrašą, nereikaujant laikino `Vec`
- `fs`: POSIX atidarymo, sinchronizavimo, išankstinio priskyrimo, rekomendacijų, intervalo blokavimų ir nuorodų pagalbos funkcijos
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Ne-Unix tikslams nei vienas modulis nekompiliuojamas, crate vis tiek sėkmingai pastatoma, palengvina visos darbo erdvės pjūvio patikrinimą.

## Failų išdėstymas

- `src/lib.rs`: modulių organizavimas ir funkcijų valdymas.
- `src/err.rs`: klaidų gaudymas, signalo nutraukimo pakartojimas ir netinkamų parametrų konstravimas.
- `src/aux.rs`: papildomo užbaigimo pakabų registras `AuxList` (apatinis lygis – `hio_slab::WeakHookList`) ir pabudimo sąrašo atgavimas.
- `src/guard.rs`: žiedo deskriptoriaus pagalba `check_raw_fd` ir `set_cloexec`.
- `src/net.rs`: soketo adresai, pavadinimų paieška, sveikųjų skaičių parinktys, konfigūracijos taikymas ir siuntimo bei priėmimo dydžių klasifikavimas.
- `src/net_ext.rs`: gyvybingumas, linger, transliacija, TTL, multicast, `sock_fionread`, didžiausio siuntinio dydis ir pagalbos duomenų dekodavimas.
- `src/udp.rs`: Linux datagramų GSO/GRO aptikimo būsena `UdpAux` ir `set_gro`.
- `src/uds.rs`: Unix domenų lizdų adresai, atidarymas, prisijungimas ir likusio failo atgavimas.
- `src/uds_pass.rs`: `SCM_RIGHTS` deskriptorių perdavimas, `CmsgPassBuf` kontrolinis buferis, patikra bei kontrolinių pranešimų kodavimo ir dekodavimo pagalba.
- `src/fs.rs`: POSIX failų ir katalogų sistemos iškvietimų pagalba.
- `src/signal.rs`: POSIX signalų numerių ir signalų rūšių atvaizdavimas, skirtas bendram naudojimui backendams ir hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED` atvaizdavimas ir bendrojo atminio deskriptorių perėmimas.
- `src/proc.rs`: dukros proceso aplinkos kodavimas ir signalų perdavimas.
- `src/tty.rs`: terminalo informacijos paieška ir žaliuojo režimo apsauga.

## Naudojimas ir sąsaja

Toliau pateikiami pavyzdžiai reikalauja įjungto `net` funkcijos:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Vieno kartų IPv4 ir IPv6 adresų kodavimas, bind, connect, accept dalijasi tuo pačiu buferiu.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Kai sistemos iškvietimas nutraukiamas signalu, jis pakartojamas; kitos klaidos grąžinamos be pakeitimų.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Atmetamas jau uždarytas deskriptorius, kad -1 nebūtų perduotas branduoliui.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Lizdo adresas

`SockAddrBuf` vienu metu talpina ir fiksuoto ilgio Linux adresus, ir Darwino `sin_len` priešdėlius; `from_addr`, `as_ptr`, `addr_len` ir `to_addr` padengia bind, connect, accept bei pavadinimų paieškas. Adreso saugykla inicijuojama pagal poreikį: `from_addr` užrašo tik aktyvią variaciją, `to_addr` pagal ilgį tik nuskaito jau užrašytą priešdėlį, o siuntimo kelyje saugyklos galas nebesivalomas.

### Soketo optimizavimas

`net` modulis pateikia pagrindines adreso kodavimo ir sveikųjų skaičių parinkčių funkcijas; `net_ext` remdamasis jomis įgyvendina gyvybingumą, linger, transliaciją, TTL, IPv4 multicast, `sock_fionread` ir `sock_peer`. `apply_sock_cfg` pritaiko `SockCfg` deskriptoriui, o `connect_in_progress` ir `take_sock_error` tvarko asinchroninį ryšio užmezgimą; įjungus `udp` taip pat pasiekiami `set_sock_tos` / `set_sock_ttl`, kurie pagal adresų šeimą užrašo IPv4 arba IPv6 laukus.

### Datagramų iškrovimas

`UdpAux` talpina kiekvieno Linux datagramų soketo `UDP_SEGMENT` aptikimo būseną: `GSO_OFF` reiškia, kad branduolys atsisakė arba funkcija išjungta, o `GSO_STUCK` – kad neutralus atstatymas nepavyko ir branduolys nuo šiol skaido duomenis pagal aptikto segmento ilgį; abi būsenos laikomos išjungtomis, o `gso_max_seg` atitinkamai grąžina 1 ir `GSO_PROBE_SEG`. `set_gro` įjungia arba išjungia priėmimo pusės sujungimą; kai branduolys neįgyvendina šios parinkties, išlieka ankstesnis elgesys.

### Sistemos iškvietimų pakartojimas

`retry_eintr` grąžinus `EINTR` paleidžia uždarąją funkciją iš naujo, o `retry_eintr_size` tvarko sisteminius kvietimus, grąžinančius `isize`; kitos klaidos nedelsiant grąžinamos kaip `IoError`, o `interrupted` ir `would_block` padeda atskirti pakartojimą nuo pasiruošimo.

### Deskriptorių pagalba

`check_raw_fd` prieš perduodant branduoliui atmeta jau uždarytus deskriptorius, `set_cloexec` žymima deskriptorių kaip uždarymo-atliejamas.

### Deskriptorių perdavimas

`uds_pass` modulis enkapsuliuoja `SCM_RIGHTS` aprašiklių perdavimą: `CmsgPassBuf` teikia žodžio dydžiu lygiuotą kontrolinį buferį, vienoje žinutėje pagal sutartį nešama ne daugiau kaip `MAX_PASS_FD` aprašiklių. `validate_send_pass` ir `validate_recv_pass` prieš atliekant sisteminius kvietimus validuoja apkrovos ilgį, rankovių sąrašą ir priėmimo talpą; `fill_pass_cmsg` įrašo `SCM_RIGHTS` žinutę į `CmsgPassBuf`, antrojo ribos patikrinimo nebeatlieka, `extract_pass_fd_li` ištraukia aprašiklius ir ne-Linux platformose priskiria `FD_CLOEXEC` žymą, o susidarius `MSG_CTRUNC` nutraukimui ar asinchroniniam atšaukimui (`close_pass_fd_li`) uždaro įreštus aprašiklius O(1) erdvėje, be jokio heipo priskyrimo.

### Silpnas pakabų registras

`AuxList` naudoja `Weak<dyn AuxDrain>` ištušinimo kablių registracijai, `register` įtraukia, `take_live` pakelia gyvavimo kablius, `give_back` grąžina, `reclaim_idle` pagal talpą iškelia mirusius elementus, `has_idle_capacity` leidžia įvykių ciklui nustatyti, ar reikia ištušinti, `wake_li` po paskolinimo pabaigos paleidžia atšaukimą.

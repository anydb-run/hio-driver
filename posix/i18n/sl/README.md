# hio_posix

Skupna POSIX osnova vrtnega okolja hio, ki vsebuje običajne Unix zmogljivosti, skupne za Linux in macOS strežnika: ponovni poskusi sistemskih klicev, naslovi in možnosti vtičnic, Unix-odrske vtičnice, klici v sistemu datotek in preslikava signalov. Iskanje topologije, signalni pogon, pošiljsko skeniranje imenikov, izviranje procesov in spremljanje datotek, značilno samo za Linux, zagotavlja [hio_linux_sys](https://docs.rs/hio_linux_sys); prenosljivi del preslikave skupnega pomnilnika in kodiranja okolja podprocesov pa ostaja tukaj; blokiralni datotečni bazen in splošna datotečna pogodba pa jih zagotavlja [hio_fsblock](https://docs.rs/hio_fsblock).

Cikli pripravljenosti dveh sistemskih strežnikov se razlikujeta, a osnovni sistemski klici so skoraj enaki. S to kodo na enem mestu se strežniki ohranijo le s svojimi mehanizmi dokončanja; razlike v prilagoditvi jedru pa se centralno izražajo prek `cfg` veji.

## Osnovne značilnosti

- Enokratno kodiranje naslova vtičnice: `SockAddrBuf` hkrati podpira Linuxove naslove s fiksno dolžino in Darwinov `sin_len` predpono; `bind`, `connect`, `accept` in poizvedba imena jih uporabljajo skupaj.
- Odprava podvojenih kopij Unixovih domenskih vtičnic: `SockAddrUn`, `bind_fd` in `reclaim_stale` enotno obravnavajo datotečne poti, Linuxov abstraktni imenski prostor ter zaznavanje ostankov vtičnic.
- Enotna preslikava signalov: pretvorba med POSIX oznakami signalov in `SignalKind` se vzdržuje le na enem mestu. `sigaction` obravnavalci, vrstice za bujenje deskriptorja in procesna registracija, značilni za Linux, so nosilci hio_linux_sys; macOS `kqueue` pa obdrži svoj mehanizem namestitve in posredovanja.
- Prenosljivi skupni pomnilnik: `PosixShm` enotno obravnava `MAP_SHARED` preslikavo, preverjanje dolžine podpornega predmeta, prevzem in sproščanje deskriptorja; način ustvarjanja pa še vedno zagotavljajo posamezni strežniki.
- Osnova podprocesov: `encode_env_pair` / `build_envp` dokončata kodiranje okolja pred `fork` ali `posix_spawn`; `proc_kill` pa enotno posreduje standardne signale.
- Registr šibkih kavljev: `AuxList` z `WeakHookList` iz [hio_slab](https://docs.rs/hio_slab) shranjuje šibke kavlje; v vsakem krogu preživete kavlje nadgradi v `Rc` in jih preda klicalcu; povratni klici se izvedejo po koncu izposoje, ciklus pa je ponovljiv; mrtvi kavlji se ob istem praznjenju odstranijo.

## Vrati značilnosti

- Privzeto prazne značilnosti: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, celoštevilske možnosti vtičnic, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext` zagotavlja ohranjanje aktivnosti, linger, oddajanje, TTL, večpredmetno pošiljanje, `sock_fionread`, zgornjo mejo množičnih pošiljk ter pomoč pri pomožnih podatkih.
- `tcp` (skupaj z vklopom `net`): `connect_in_progress` / `take_sock_error` (skupaj z `uds`)
- `udp` (skupaj z vklopom `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux poleg tega ponuja `UdpAux`, `set_gro` ter stanji `GSO_OFF` / `GSO_STUCK`
- `uds` (skupaj z vklopom `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` v `uds_pass` (zgornja meja `MAX_PASS_FD` je definirana v pogodbi `hio_trait`), pa tudi pomoč pri kodiranju, dekodiranju in preverjanju kontrolnih sporočil `SCM_RIGHTS`; `extract_pass_fd_into` neposredno doda opisnike seznamu klica, brez začasne `Vec`
- `fs`: pomoč pri POSIX-ovem odpiranju, sinhronizaciji, predhodni alokaciji, predlogih, območnih zaklepanjih in povezavah
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Cilji, ki niso Unix, ne prevajajo nobenega modula; crate se lahko še vedno pravilno sestavi, kar omogoča preverjanje posameznih rezov čez celo delovno področje.

## Razporeditev datotek

- `src/lib.rs`: organizacija modulov in vrati značilnosti.
- `src/err.rs`: ujetje napak, ponovni poskusi ob prekinitvi signala in gradnja neveljavnih parametrov.
- `src/aux.rs`: registracija pomožnih dokončevalnih kljuk `AuxList` (v osnovi `hio_slab::WeakHookList`) in prenova seznama za bujenje.
- `src/guard.rs`: pomožni elementi za surovi deskriptor `check_raw_fd` in `set_cloexec`.
- `src/net.rs`: naslovi vtičnic, poizvedbe imen, celoštevilske možnosti, uporaba nastavitev in razvrščanje velikosti pošiljanja ter sprejemanja.
- `src/net_ext.rs`: ohranjanje aktivnosti, linger, oddajanje, TTL, večpredmetno pošiljanje, `sock_fionread`, zgornja meja množičnih pošiljk in dekodiranje pomožnih podatkov.
- `src/udp.rs`: stanji zaznavanja GSO/GRO za Linuxove datagramske vtičnice `UdpAux` in `set_gro`.
- `src/uds.rs`: naslovi Unix-odrske vtičnice, odpiranje, vezanje in prenova preostalih datotek.
- `src/uds_pass.rs`: prenos opisnikov `SCM_RIGHTS`, kontrolni predpomnilnik `CmsgPassBuf` ter pomoč pri preverjanju in kodiranju/dekodiranju kontrolnih sporočil.
- `src/fs.rs`: pomožni elementi za POSIX sistemske klice datotek in imenikov.
- `src/signal.rs`: preslikava oznak signalov in vrst signalov po POSIX, skupna vsem strežnikom in hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED` preslikava in prevzem deskriptorjev skupnega pomnilnika.
- `src/proc.rs`: kodiranje okolja podprocesov in posredovanje signalov.
- `src/tty.rs`: poizvedbe o informacijah terminala in varovalo za surovi način.

## Uporaba in vmesnik

Spodnji primeri zahtevajo omogočeno značilnost `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Enokratno kodiranje naslovov IPv4 in IPv6; `bind`, `connect` in `accept` uporabljajo isti vpad.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Ko sistemski klic prekli signal, se ponovno poskusi; ostale napake se vrnejo nespremenjene.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Zavrne zaprte deskriptorje, da se jedru ne odda -1.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Naslovi vtičnic

`SockAddrBuf` hkrati sprejema Linuxove naslove s stalno dolžino in Darwinov predponi `sin_len`; `from_addr`, `as_ptr`, `addr_len` in `to_addr` pokrijejo bind, connect, accept ter poizvedbe imen. Naslovni pomnilnik se inicializira po potrebi: `from_addr` piše le v aktivno različico, `to_addr` pa glede na dolžino samo bere že zapisano predpono; pošiljna pot ne briše več končnega dela pomnilnika.

### Izboljšave nastavitev vtičnic

Modul `net` zagotavlja osnovne funkcije za kodiranje naslovov in celoštevilske možnosti; `net_ext` na njih implementira ohranjanje aktivnosti, linger, oddajanje, TTL, IPv4 večpredmetno pošiljanje, `sock_fionread` in `sock_peer`. `apply_sock_cfg` nastavitve iz `SockCfg` uporabi na opisniku, `connect_in_progress` in `take_sock_error` pa obravnavata asinhrono vzpostavljanje povezave; po vklopu `udp` sta na voljo še `set_sock_tos` / `set_sock_ttl`, ki glede na družino naslovov zapišeta vrednosti v IPv4 ali IPv6.

### Razkladanje datagramov

`UdpAux` predpomni stanje zaznavanja `UDP_SEGMENT` za vsako Linuxovo datagramsko vtičnico: `GSO_OFF` pomeni, da je jedro zavrnilo ali izklopilo GSO, `GSO_STUCK` pa, da je nevtralno ponastavljanje spodletelo in da bo jedro odslej razdeljevalo po dolžini zaznanega segmenta; obe stanji se obravnavata kot onemogočeni, `gso_max_seg` pa vrne oziroma 1 in `GSO_PROBE_SEG`. `set_gro` vklopi ali izklopi združevanje na sprejemni strani; če jedro te možnosti ne podpira, ohrani prvotno ravnanje.

### Ponovni poskusi sistemskih klicev

`retry_eintr` ponovno izvede zaprto funkcijo ob vrnitvi `EINTR`; `retry_eintr_size` obravnava sistemske klice, ki vrnejo `isize`; ostale napake se takoj vrnejo kot `IoError`, `interrupted` in `would_block` pa služita za ločitev ponovnih poskusov in pripravljenosti.

### Pomožni elementi za deskriptorje

`check_raw_fd` pred oddajo jedru zavrne zaprte deskriptorje; `set_cloexec` označi deskriptor, da se ob izvedbi sprosti.

### Prenos opisnikov

Modul `uds_pass` zajema prenos opisnikov `SCM_RIGHTS`: `CmsgPassBuf` zagotavlja kontrolni predpomnilnik, poravnan po besedni meji, pri čemer lahko eno sporočilo prenese največ `MAX_PASS_FD` opisnikov iz pogodbe. `validate_send_pass` in `validate_recv_pass` pred sistemskim klicem preverita dolžino nosilca, seznam ročajev ter sprejemno zmogljivost; `fill_pass_cmsg` zapiše sporočilo `SCM_RIGHTS` v `CmsgPassBuf` brez drugega preverjanja meja, `extract_pass_fd_li` pa izvleče opisnike in na sistemih, ki niso Linux, nanje nastavi `FD_CLOEXEC`. Ob obrezanju zaradi `MSG_CTRUNC` ali asinhroni prekinitvi (z `close_pass_fd_li`) zapre že nameščene opisnike z O(1) prostorom in brez alokacije na kupu.

### Registracija šibkih kljuk

`AuxList` z `Weak<dyn AuxDrain>` registrira kavlje za praznjenje; `register` jih doda, `take_live` nadgradi kavlje za žive elemente, `give_back` jih vrne, `reclaim_idle` glede na zmogljivost odstrani mrtve elemente, `has_idle_capacity` omogoča dogodkovnemu krogu ugotoviti, ali je potrebno praznjenje, `wake_li` pa po koncu izposoje izvede povratni klic.

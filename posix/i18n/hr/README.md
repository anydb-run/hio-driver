# hio_posix

POSIX zajednička podloga hio runtimea, koja obuhvaća uobičajene Unix mogućnosti koje dijele Linux i macOS backendi: ponovno pokretanje sustavnih poziva, adrese i opcije soketa, Unix domenski soketi, pozivi datotečnog sustava i mapiranje signala. Linux-specifično otkrivanje topologije, signalni motor, preračunavanje direktorija u šarži, izvođenje procesa i praćenje datoteka osigurava [hio_linux_sys](https://docs.rs/hio_linux_sys), prijenosive dijelove mapiranja dijeljene memorije i kodiranja okoliša podprocesija ostavljamo ovdje; blokirajući datotečni bazen i opći datotečni ugovor osigurava [hio_fsblock](https://docs.rs/hio_fsblock).

Petlja spremnosti dva sustavska backenda se razlikuje, ali osnovni sustavni pozivi gotovo su identični. Pripisivanjem ovih koda na jedno mjesto, backendi zadržavaju isključivo vlastiti mehanizam dovršavanja, a razlike u prilagodbi jezgre izražava se ujedničeno putem `cfg` grana.

## Ključne značajke

- Jednokratno kodiranje adrese soketa: `SockAddrBuf` podržava i Linuxove adrese fiksne duljine i Darwinov prefiks `sin_len`, a bind, connect, accept i upit imena dijele isti interfejs.
- Uklanjanje duplikata Unix domenskih utičnica: `SockAddrUn`, `bind_fd` i `reclaim_stale` objedinjeno obrađuju putanje datoteka, Linuxov apstraktni nazivni prostor i otkrivanje preostalih utičnica.
- Ujednačeno mapiranje signala: pretvorba između POSIX brojeva signala i `SignalKind` održava se na jednom mjestu. Linuxov `sigaction` procesor, sloti budenja opisa i registar na razini procesa preuzima hio_linux_sys; macOS `kqueue` zadržava vlastiti mehanizam instalacije i proslijeđivanja.
- Prijenosiva dijeljena memorija: `PosixShm` ujednačava `MAP_SHARED` mapiranje, provjeru duljine pozadinskog objekta, preuzimanje i oslobađanje opisa, dok se način stvaranja i dalje osigurava od svakog backend-a.
- Podloga podprocesija: `encode_env_pair` / `build_envp` dovršava kodiranje okoliša prije fork-a ili `posix_spawn`-a, a `proc_kill` ujednačeno isporučuje standardne signale.
- Registracija slabih kukica: `AuxList` koristi `WeakHookList` iz [hio_slab](https://docs.rs/hio_slab) za pohranu slabih kukica; u svakoj rundi preživjele kukice se uzdižu u `Rc` i predaju pozivatelju; povratni pozivi se izvršavaju nakon završetka posudbe, petlje su ponovno ulazne; mrtve kukice uklanjaju se prilikom istog pražnjenja.

## Upravljanje značajkama

- Značajke koje po zadani nisu aktivirane: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, opcije utičnice kao cijeli brojevi, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext` – keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, gornja granica grupnih operacija i pomoć za prateće podatke
- `tcp` (uz uključivanje `net`): `connect_in_progress` / `take_sock_error` (zajednički s `uds`)
- `udp` (uz uključivanje `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux dodatno nudi `UdpAux`, `set_gro` te stanja `GSO_OFF` / `GSO_STUCK`
- `uds` (uz uključivanje `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` iz `uds_pass` (gornja granica `MAX_PASS_FD` definirana je u ugovoru `hio_trait`) te pomoć za kodiranje, dekodiranje i provjeru kontrolnih poruka `SCM_RIGHTS`; `extract_pass_fd_into` izravno dodaje opisnike popisu pozivatelja, bez privremene `Vec`
- `fs`: POSIX-ove pomoćne funkcije za otvaranje, sinkronizaciju, prethodnu alokaciju, preporuke, blokiranje raspona i poveznice
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Ciljevi koji nisu Unix ne kompiliraju nijedan modul, crate se i dalje može normalno izgraditi, što olakšava provjeru isječaka cijelog radnog prostora.

## Raspored datoteka

- `src/lib.rs`: organizacija modula i upravljanje značajkama.
- `src/err.rs`: hvatanje pogrešaka, ponovno pokretanje nakon prekid signala i konstruiranje nevaljanih parametara.
- `src/aux.rs`: registar pomoćnih sidri dovršavanja `AuxList` (osnovni sloj je `hio_slab::WeakHookList`) i oporavak liste budenja.
- `src/guard.rs`: pomoćni elementi sirovih opisa `check_raw_fd` i `set_cloexec`.
- `src/net.rs`: adrese utičnica, upiti imena, opcije kao cijeli brojevi, primjena konfiguracije i višerazinska obrada veličina slanja i primanja.
- `src/net_ext.rs`: keep-alive, linger, broadcast, TTL, multicast, `sock_fionread`, gornja granica grupnih operacija i dekodiranje pratećih podataka.
- `src/udp.rs`: stanja detekcije GSO/GRO za Linuxove datagramske utičnice, `UdpAux` i `set_gro`.
- `src/uds.rs`: adrese Unix domenskog soketa, otvaranje, vezanje i oporavak preostalih datoteka.
- `src/uds_pass.rs`: prijenos opisnika putem `SCM_RIGHTS`, kontrolni međuspremnik `CmsgPassBuf` te pomoć za provjeru i kodiranje/dekodiranje kontrolnih poruka.
- `src/fs.rs`: pomoćni sustavni pozivi za POSIX datoteke i direktorije.
- `src/signal.rs`: mapiranje POSIX brojeva signala i vrsta signala, zajednički za sve backend-e i hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED` mapiranje i preuzimanje opisa dijeljene memorije.
- `src/proc.rs`: kodiranje okoliša podprocesija i isporuka signala.
- `src/tty.rs`: upiti informacija o terminalu i zaštita u sirovom načinu rada.

## Upotreba i sučelje

Slijedeći primjeri zahtijevaju uključenu značajku `net`:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Jednokratno kodiranje IPv4 i IPv6 adresa; bind, connect i accept dijele isti međuspremnik.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Ponovno pokretanje kada sustavni poziv prekinu signal; ostale greške vraćaju se bez promjena.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Odbacivanje zatvorenog opisa kako bi se izbjeglo proslijeđivanje -1 jezgri.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adrese soketa

`SockAddrBuf` istodobno prima Linuxove adrese fiksne duljine i Darwinov prefiks `sin_len`; `from_addr`, `as_ptr`, `addr_len` i `to_addr` nadopisuju radnje bind, connect, accept i upita imena. Pohrana adrese inicijalizira se po potrebi: `from_addr` zapisuje samo aktivnu varijantu, `to_addr` za zadane duljine samo čita već zapisane prefikse, a putanja slanja više ne briše završni dio pohrane.

### Prilagodba utičnica

`net` modul pruža osnovne funkcije za kodiranje adresa i opcije kao cijele brojeve; `net_ext` na toj osnovi implementira keep-alive, linger, broadcast, TTL, IPv4 multicast, `sock_fionread` i `sock_peer`. `apply_sock_cfg` primjenjuje `SockCfg` na opisnik, dok `connect_in_progress` i `take_sock_error` obrađuju asinkrono uspostavljanje veze; nakon uključivanja `udp` dostupni su i `set_sock_tos` / `set_sock_ttl`, koji prema adresnoj obitelji zapisuju IPv4 ili IPv6 polja.

### Otpremanje datagrama

`UdpAux` predmemorira stanje detekcije `UDP_SEGMENT` za svaku Linuxovu datagramske utičnice: `GSO_OFF` označava da je jezgra odbila značajku ili da je ona isključena, dok `GSO_STUCK` označava neuspjeh neutralnog resetiranja te da će jezgra od tada dijeliti podatke prema detektiranoj duljini segmenta; oba stanja smatraju se isključenima, a `gso_max_seg` vraća redom 1 i `GSO_PROBE_SEG`. `set_gro` prebacuje spajanje na strani primanja; ako jezgra ne implementira tu opciju, zadržava se prijašnje ponašanje.

### Ponovno pokretanje sustavnih poziva

`retry_eintr` ponovno izvršava zatvoren kod kada se vrati `EINTR`, a `retry_eintr_size` obrađuje sustavne pozive koji vraćaju `isize`; ostale greške odmah se vraćaju kao `IoError`, a `interrupted` i `would_block` služe za razlikovanje ponovnog pokretanja od spremnosti.

### Pomoćni elementi opisa

`check_raw_fd` odbacuje zatvorene opise prije nego se prosliježe jezgri, a `set_cloexec` označava opis za oslobađanje pri zatvaranju.

### Prijenos opisnika

`uds_pass` modul enkapsulira prijenos opisnika putem `SCM_RIGHTS`: `CmsgPassBuf` pruža kontrolni međuspremnik poravnan po riječima, pri čemu jedna poruka može prenijeti najviše `MAX_PASS_FD` opisnika definiranih ugovorom. `validate_send_pass` i `validate_recv_pass` prije poziva sustavu provjeravaju duljinu korisnog tereta, popis rukovaljaka i kapacitet primanja; `fill_pass_cmsg` zapisuje poruku `SCM_RIGHTS` u `CmsgPassBuf` bez dodatne provjere granica, dok `extract_pass_fd_li` izdvaja opisnike i na platformama koje nisu Linux označava ih kao `FD_CLOEXEC`. Kod skraćenja zbog `MSG_CTRUNC` ili asinkrone otkazane operacije (`close_pass_fd_li`) zatvara već instalirane opisnike uz prostor O(1) i bez alokacije na hrpi.

### Slabi registar sidri

`AuxList` registrira čučnjeve za pražnjenje pomoću `Weak<dyn AuxDrain>`; `register` ih dodaje, `take_live` nadograđuje čučnjeve aktivnih stavki, `give_back` ih vraća, `reclaim_idle` uklanja mrtve stavke prema kapacitetu, `has_idle_capacity` služi ciklusu događaja za određivanje treba li izvršiti pražnjenje, a `wake_li` izvršava povratnu funkciju nakon završetka posudbe.

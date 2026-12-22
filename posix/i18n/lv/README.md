# hio_posix

hio izpildlaika POSIX kopīgais pamats, kurā apvienotas Linux un macOS backend kopīgās parastās Unix spējas: sistēmu izsaukumu atkārtošana, ligzdu adreses un opcijas, Unix domēna ligzdas, failu sistēmas izsaukumi un signālu karti. Linux specīfiskā topoloģijas noteikšana, signālu dzinējs, masveida katalogu skenēšana, procesu atdalīšana un failu uztveršana tiek nodrošināta ar [hio_linux_sys](https://docs.rs/hio_linux_sys); kopīgās atmiņas kartēšana un apakšprocesu vides kodēšanas portablie daļas paliek šeit; bloķējošais failu krājums un vispārīgais failu līgums tiek nodrošināts ar [hio_fsblock](https://docs.rs/hio_fsblock).

Abu sistēmu backend gatavības cikli ir atšķirīgi, bet pamatā esošie sistēmu izsaukumi ir gandrīz vienādi. Šīs kodu daļas tiek sakopotas vienā vietā; backend saglabā tikai savus pabeigšanas mehānismus, bet kodola pielāgošanas atšķirības tiek centralizēti izteiktas ar `cfg` zari.

## Galvenās īpašības

- Viena kodēta ligzdu adrese: `SockAddrBuf` vienlaikus atbalsta Linux fiksētā garuma adreses un Darwin `sin_len` priekšstāvu; bind, connect, accept un nosaukuma vaicājumi lieto kopīgu.
- Atkārtojumu Unix domēna ligzdu kopiju novēršana: `SockAddrUn`, `bind_fd` un `reclaim_stale` vienoti apstrādā failu ceļus, Linux abstrakto nosaukumu telpu un palikušo ligzdu noteikšanu.
- Vienota signālu atbilstība: POSIX signālu numuru un `SignalKind` pārvēršana tiek uzturēta tikai vienu reizi. Linux `sigaction` apstrādātājs, uzmudināšanas deskriptoru sloti un procesa līmeņa reģistrs tiek nes ar hio_linux_sys; macOS `kqueue` saglabā savus instalēšanas un nodošanas mehānismus.
- Portablā kopīgā atmiņa: `PosixShm` vienoti apstrādā `MAP_SHARED` kartēšanu, rezerves objekta garuma pārbaudi, deskriptoru iekļaušanu un atbrīvošanu; izveides veidus joprojām nodrošina katra backend.
- Apakšprocesu pamats: `encode_env_pair` / `build_envp` pārzēdē vidi pirms fork vai `posix_spawn`; `proc_kill` vienoti nosūta standarta signālus.
- Vājo āķu reģistrs: `AuxList` izmanto [hio_slab](https://docs.rs/hio_slab) moduļa `WeakHookList`, lai glabātu vājos āķus; katrā ciklā izdzīvojušie āķi tiek paaugstināti līdz `Rc` un nodoti izsaukējam; atgriešanas funkcijas tiek izpildītas pēc aizdevuma beigām, cikls ir atkārtots, bet mirušie āķi tiek izgriezti kopā ar vienu iztukšošanas reizi.

## Funkciju vārti

- Noklusējuma tukšās funkcijas: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, veselu skaitļu ligzdu opcijas, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext` nodrošina dzīvības uzturēšanu, linger, apraidi, TTL, grupu apraidi, `sock_fionread`, masveida pārraides ierobežojumu un palīgdatu palīgfunkcijas
- `tcp` (arī ieslēdzot `net`): `connect_in_progress` / `take_sock_error` (kopīgi ar `uds`)
- `udp` (arī ieslēdzot `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux papildus nodrošina `UdpAux`, `set_gro` un `GSO_OFF` / `GSO_STUCK` statusus
- `uds` (arī ieslēdzot `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `uds_pass` moduļa `CmsgPassBuf` (ierobežojums `MAX_PASS_FD` definēts `hio_trait` saskaņā), kā arī `SCM_RIGHTS` vadības ziņojumu kodēšanas, dekodēšanas un validācijas palīgfunkcijas; `extract_pass_fd_into` tieši pievieno desriptorus izsaukēja sarakstam, nepieprasot pagaidu `Vec`
- `fs`: POSIX atvēršanas, sinhronizācijas, iepriekšējas allokācijas, ieteikumu, diapazona slēdžu un saikņu palīgfunkcijas
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Ne-Unix mērķi nekompilē nevienu moduli; crate joprojām tiek veiksmīgi izveidots, kas atvieglo visu darbvietas sagriešanas pārbaudes.

## Failu izkārtojums

- `src/lib.rs`: moduļu organizācija un funkciju vārti.
- `src/err.rs`: kļūdu fiksēšana, signāla pārtraukuma atkārtošana un neatbilstīgu parametru kļūdu veidošana.
- `src/aux.rs`: palīgs pabeigšanas hooku reģistrs `AuxList` (pamatslānis ir `hio_slab::WeakHookList`) un uzmudināšanas saraksta atgriešana.
- `src/guard.rs`: neapstrādātu deskriptoru palīgi `check_raw_fd` un `set_cloexec`.
- `src/net.rs`: ligzdu adreses, vārdu meklēšana, veselu skaitļu opcijas, konfigurācijas piemērošana un pārraides/uzņemšanas izmēru sadalījums.
- `src/net_ext.rs`: dzīvības uzturēšana, linger, apraide, TTL, grupu apraide, `sock_fionread`, masveida pārraides ierobežojums un palīgdatu dekodēšana.
- `src/udp.rs`: Linux datagrammu GSO/GRO noteikšanas statuss `UdpAux` un `set_gro`.
- `src/uds.rs`: Unix domēna ligzdu adreses, atvēršana, piesaiste un atlikušo failu atgriešana.
- `src/uds_pass.rs`: `SCM_RIGHTS` desriptoru nodošana, `CmsgPassBuf` vadības buferis, validācija un vadības ziņojumu kodēšanas, dekodēšanas palīgfunkcijas.
- `src/fs.rs`: POSIX failu un katalogu sistēmu izsaukumu palīgi.
- `src/signal.rs`: POSIX signālu numuri un signālu veidu atbilstība, kopīgai lietošanai visiem backend un hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED` kartēšana un kopīgās atmiņas deskriptoru iekļaušana.
- `src/proc.rs`: apakšprocesu vides kodēšana un signālu nodošana.
- `src/tty.rs`: termināļa informācijas iegūšana un neapstrādātā režīma aizsardzība.

## Lietošana un saskarne

Šajā piemērā jāieslēg `net` funkcija:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Vienu kodētu IPv4 un IPv6 adresi; bind, connect, accept lieto kopīgu buferi.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Sistēmu izsaukums tiek atkārtots, ja signāls to pārtrauc; citas kļūdas tiek atgrieztas nemainītas.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Noraida aizvērtus deskriptorus, lai izvairītos no -1 nodošanas kodolam.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Ligzdu adreses

`SockAddrBuf` vienlaikus uzņem gan Linux fiksēta garuma adreses, gan Darwin `sin_len` prefiksu; `from_addr`, `as_ptr`, `addr_len` un `to_addr` pārklāj bind, connect, accept un vārdu meklēšanu. Adreses tiek inicializētas pēc vajadzības: `from_addr` raksta tikai aktīvo variantu, `to_addr` pēc garuma tikai lasa jau ierakstīto prefiksu, un pārraides ceļš vairs netīra atmiņas beigas.

### Ligzdu optimizēšana

`net` modulis nodrošina adreses kodēšanas un veselu skaitļu opciju pamatfunkcijas; `net_ext` uz tām īsteno dzīvības uzturēšanu, linger, apraidi, TTL, IPv4 grupu apraidi, `sock_fionread` un `sock_peer`. `apply_sock_cfg` piemēro `SockCfg` desriptoram, bet `connect_in_progress` un `take_sock_error` apstrādā asinhronu savienojuma izveidi; pēc `udp` ieslēgšanas pievienojas arī `set_sock_tos` / `set_sock_ttl`, kas atkarībā no adreses saimes raksta IPv4 vai IPv6 laukus.

### Datagrammu atslodze

`UdpAux` kešglabā katra Linux datagrammu ligzdas `UDP_SEGMENT` noteikšanas statusu: `GSO_OFF` norāda, ka kodols atteicās vai funkcija ir izslēgta, bet `GSO_STUCK` — ka neitrāla atiestatīšana neizdevās un kodols turpmāk sadalīs datus pēc noteiktā segmenta garuma; abi statusi tiek uzskatīti par izslēgtiem, un `gso_max_seg` attiecīgi atgriež 1 vai `GSO_PROBE_SEG`. `set_gro` ieslēdz vai izslēdz apvienošanu saņemšanas pusē; ja kodols šo opciju neīsteno, saglabājas iepriekšējā darbība.

### Sistēmu izsaukumu atkārtošana

`retry_eintr` pārkļauj slēgumu, kad tiek atgriezta `EINTR`; `retry_eintr_size` apstrādā sistēmu izsaukumus, kas atgriež `isize`; citas kļūdas tūlītēji tiek atgrieztas kā `IoError`; `interrupted` un `would_block` izmanto, lai atšķirtu atkārtošanu no gatavības.

### Deskriptoru palīgi

`check_raw_fd` pirms nodošanas kodolam noraida aizvērtus deskriptorus; `set_cloexec` zīmē deskriptoram close-on-exec rīku.

### Desriptoru nodošana

`uds_pass` modulis ietver `SCM_RIGHTS` desriptoru nodošanu: `CmsgPassBuf` nodrošina vārdu izlīdzinātu vadības buferi, un vienā ziņojumā var pārraidīt ne vairāk kā saskaņā noteikto `MAX_PASS_FD` desriptoru skaitu. `validate_send_pass` un `validate_recv_pass` pirms sistēmas izsaukuma veikšanas pārbauda lietderīgās slodzes garumu, rokturu sarakstu un uzņemšanas ietilpību; `fill_pass_cmsg` ieraksta `SCM_RIGHTS` ziņojumu `CmsgPassBuf` bez atkārtotas robežas pārbaudes, bet `extract_pass_fd_li` izvelk desriptorus un ne-Linux platformās atzīmē tos ar `FD_CLOEXEC`. Saskaroties ar `MSG_CTRUNC` apgriešanu vai asinhronu atcelšanu (`close_pass_fd_li`), jau instalētie desriptori tiek aizvērti, izmantojot O(1) vietu un bez kaudzes allokācijām.

### Vājais hooku reģistrs

`AuxList` reģistrē tukšošanas āķus, izmantojot `Weak<dyn AuxDrain>`; `register` tos pievieno, `take_live` paaugstina dzīvo āķu līmeni, `give_back` tos atgriež, `reclaim_idle` pēc ietilpības noņem mirušos elementus, `has_idle_capacity` ļauj notikumu cilpai noteikt, vai nepieciešams iztukšot, bet `wake_li` pēc aizdevuma beigām izpilda atgriezenisko saiti.

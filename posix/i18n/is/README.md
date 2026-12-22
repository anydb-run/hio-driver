# hio_posix

POSIX sameiginlegur grunnur hio-keyrslutímans, sem geymir algengar Unix-getur sem Linux- og macOS-afurendarnir deila: endurraðun kerlakalla, sokkurlýsingar og valmöguleikar, Unix-svæðisokkur, skráakerfiskallar og boðavíxlun. Linux-eiginleg topólofræðigreining, boðavél, talsmagnsmálaskýring, ferlismyndun og skráavakt eru veitt af [hio_linux_sys](https://docs.rs/hio_linux_sys); flytjanlegir hlutar sameiginlegs minnismyndunar og barnferlis umhverfiskóðunar eru hýst hér; lokandi skráapoll og algengar skráasamningur eru veittir af [hio_fsblock](https://docs.rs/hio_fsblock).

Afurendarnir tveir hafa mismunandi tilbúningshringja, en undirliggjandi kerlakallar eru nær samir. Með því að leggja þessa kóða á einn stað halda afurendarnir eingönnu sínum lúkværktökum; kjarnafrámunir eru taldir miðlæglega með `cfg`-greindum.

## Kjarna eiginleikar

- Sokkurlýsing kóðuð einu sinni: `SockAddrBuf` styðgir bæði fasta stærð Linux-lýsinga og `sin_len`-forskröðun Darwin; bind, connect, accept og nafnaupplýsingar deila sömu búningi.
- Fjarlægðu tvítekningar Unix-dómsnetfletta: `SockAddrUn`, `bind_fd` og `reclaim_stale` vinna sameiginlega úr fíluleiðum, Linux-úthugsuðu nafnrýminu og greiningu á eftirstandandi netfletum.
- Samhæfð boðapeningur: breyting á POSIX boðanúmerum og `SignalKind` er viðhaldið einu sinni. Linux-`sigaction`-höndlar, vekjuaðgerðir lýsara og ferlislaga skrá eru borin af hio_linux_sys; macOS `kqueue` heldur sínum eigin setningar- og sendikerfum.
- Flytjanlegt sameiginlegt minni: `PosixShm` samhæfir `MAP_SHARED`-myndun, lengdarákvörðun viðbótarhluta, tekju- og frelsun lýsara; myndunarleiðir eru samt veittar af hverju afturenda.
- Grunnur barnferla: `encode_env_pair` / `build_envp` klára umhverfiskóðun áður en fork eða `posix_spawn`; `proc_kill` sendir stálla boð samhæft.
- Skrá af veikum krókum: `AuxList` notar `WeakHookList` úr [hio_slab](https://docs.rs/hio_slab) til að geyma veikja króka; í hverri umferð eru lifandi krókar uppfærðir í `Rc` og afhentir kallarunum; afturkallanir keyra eftir að lánið lýkur og geta farið í endurkallanlegar lykkjur, en dauðir krókar eru fjarlægðir í sömu tæmingu.

## Eiginleikahleðslur

- Sjálfgefnir auðir eiginleikar: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, heiltalsvalkostir fyrir netfleti, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext` veitir stuðning fyrir keepalive, linger, útsendingu, TTL, fjöldasendingu, `sock_fionread`, hámark fyrir hópviðfangsefni og hjálparfyrirbæri fyrir viðbótargögn.
- `tcp` (virkjar einnig `net`): `connect_in_progress` / `take_sock_error` (deilt með `uds`)
- `udp` (virkjar einnig `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux býður einnig `UdpAux`, `set_gro` og ástandin `GSO_OFF` / `GSO_STUCK`
- `uds` (virkjar einnig `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` í `uds_pass` (hámarkið `MAX_PASS_FD` er skilgreint í `hio_trait`-samningnum) ásamt hjálparfyrirbærum fyrir kóðun, afkóðun og staðfestingu stýriskilaboða `SCM_RIGHTS`; `extract_pass_fd_into` bætir lýsingunum beint við lista kallarans án tímabundins `Vec`
- `fs`: POSIX-hjálp fyrir opnun, samstillingu, forskiptingu, ráðleggingar, sviðslásana og hlekkja
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Á ó-Unix markmörkum eru engir hlutar kompiðaðir, kristillinn byggist samt eðlilega, auðveldar skurðgreiningu á heila vinnusviðinu.

## Skráarröðun

- `src/lib.rs`: Hólur-skipanir og eiginleikahleðslur.
- `src/err.rs`: Viltameðhöndlun, endurraðun við boðarökun og ólgildra ráðgerða mykun.
- `src/aux.rs`: Hjálparleggjaskrá `AuxList` (undirliggjandi `hio_slab::WeakHookList`) og skera vektalýsara.
- `src/guard.rs`: Frumlýsarahjálp `check_raw_fd` og `set_cloexec`.
- `src/net.rs`: Netfletisheimildir, nafnleit, heiltalsvalkostir, beiting stillinga og stigbundið mál fyrir sendingu og móttöku.
- `src/net_ext.rs`: Keepalive, linger, útsending, TTL, fjöldasending, `sock_fionread`, hámark fyrir hópviðfangsefni og afkóðun hjálpargagna.
- `src/udp.rs`: Ástand `UdpAux` fyrir könnun á GSO/GRO í Linux-dagranetfletum ásamt `set_gro`.
- `src/uds.rs`: Unix-svæðisokkurlýsingar, opnun, festing og endurupptaka leifarfruma.
- `src/uds_pass.rs`: Flutningur lýsinga með `SCM_RIGHTS`, stýribuffið `CmsgPassBuf`, staðfesting og hjálparfyrirbæri fyrir kóðun og afkóðun stýriskilaboða.
- `src/fs.rs`: POSIX skrá- og málkerfiskallar hjálpur.
- `src/signal.rs`: POSIX boðanúmer og tegundir boða, sameiginlegt fyrir afurendana og hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED`-myndun og endurupptaka sameiginlegs minnis lýsara.
- `src/proc.rs`: Barnferlis umhverfiskóðun og boðsending.
- `src/tty.rs`: Upplýsingaleit um terminala og vörður fyrir frumstæðu ham.

## Notkun og gagnflutningur

Dæmið hér undir krefst þess að `net` eiginleiki sé opnaður:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Kóða IPv4- og IPv6-lýsingar einu sinni; bind, connect og accept deila sömu búningi.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Kerlakall sem rofið er af boði er endurraðað; aðrar villur skilaðar sem staðan er.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Hata lokaða lýsara til að forðast að skila -1 kjarnanum.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Sokkurlýsingar

`SockAddrBuf` rúmar bæði föstum Linux-heimildum og `sin_len`-forskeyti Darwin; `from_addr`, `as_ptr`, `addr_len` og `to_addr` yfirskipta bind, connect, accept og nafnleit. Heimildarminnið er frumstillt að þörfum: `from_addr` skrifar aðeins virka afbrigðið, `to_addr` les aðeins forskeytið sem þegar hefur verið skrifað eftir lengd, og sendingarleiðin tæmir ekki lengur afturhluta minnisins.

### Stillingu netfletta

`net`-einingin veitir grunnföll fyrir heimildarkóðun og heiltalsvalkosti; `net_ext` byggir á þeim og útfærir keepalive, linger, útsendingu, TTL, IPv4-fjöldasendingu, `sock_fionread` og `sock_peer`. `apply_sock_cfg` setur `SockCfg` í gildi á lýsingunni, en `connect_in_progress` og `take_sock_error` vinna úr ósamhliða tengingum; eftir að `udp` hefur verið virkjað bætast `set_sock_tos` / `set_sock_ttl` við og skrifa IPv4- eða IPv6-reiti eftir heimildarfjölskyldu.

### Afhleðsla dagrama

`UdpAux` geymir könnunarstöðu `UDP_SEGMENT` fyrir hvern Linux-dagranetflet: `GSO_OFF` merkir að kjarninn hafnaði eiginleikanum eða hann hefur verið slökkt, en `GSO_STUCK` merkir að hlutlaus endurstilling tókst ekki og kjarninn mun frá þeim tíma skipta gögn eftir könnunarstykklengdinni; báðir staðirnir teljast óvirkir og `gso_max_seg` skilar annars vegar 1 og hins vegar `GSO_PROBE_SEG`. `set_gro` kveikir eða slökkvar sameiningu á móttöku; þegar kjarninn styður ekki þennan valkost er upprunalega hegðunin haldin.

### Kerlakalla endurraðun

`retry_eintr` endurraðar lúkjunni við `EINTR`; `retry_eintr_size` meðhöndlar kerlakalla sem skila `isize`; aðrar villur skilaðar strax sem `IoError`; `interrupted` og `would_block` greina á milli endurraðunar og tilbúnings.

### Lýsarahjálp

`check_raw_fd` hatar lokaða lýsara áður en sent í kjarnann; `set_cloexec` merkir lýsara sem loka-þegar-opnað.

### Flutningur lýsinga

`uds_pass`-einingin hylur flutning lýsinga með `SCM_RIGHTS`: `CmsgPassBuf` veitir orðsamstillt stýribuff sem getur borið að hámarki `MAX_PASS_FD` lýsingar samkvæmt samningnum. `validate_send_pass` og `validate_recv_pass` kanna áður en kerfisföll eru kölluð lengd álagsins, lista yfir handföng og inntaksgetu; `fill_pass_cmsg` skrifar `SCM_RIGHTS`-skilaboðin í `CmsgPassBuf` án annarrar jaðarathugunar; `extract_pass_fd_li` sækir lýsingarnar og merkir `FD_CLOEXEC` á ekki-Linux-vettvöngum; við `MSG_CTRUNC`-skurð eða ósamhliða afbókun (`close_pass_fd_li`) eru settar lýsingar lokaðar með O(1) plássi og án höfuðminnisskipunar.

### Veikt leggjaskrá

`AuxList` skráir tæmingarhaka með `Weak<dyn AuxDrain>`; `register` bætir þeim við, `take_live` uppfærir lifandi haka, `give_back` skilar þeim aftur, `reclaim_idle` fjarlægir dauðar innskráningar eftir getu, `has_idle_capacity` segir atburðarhringnum hvort þurfi að tæma, og `wake_li` keyrir afturkall eftir að lánið lýkur.

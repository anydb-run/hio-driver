# hio_posix

La POSIXa komuna bazo de la hio-rulumo, kiu enhavas la ĝenerajn Unix-ablojn komunan al la Linux- kaj macOS-malantaŭaĵoj: reprovado de sistemvokoj, soketaj adresoj kaj opcioj, Unix-domajnaj soketoj, dosiersistemaj vokoj kaj signala mapado. Al Linux apartaj topologiaj detektoj, signala motoro, grupigaj katalogo-senoj, procezaj ekzistigoj kaj dosieraj observoj estas provataj de [hio_linux_sys](https://docs.rs/hio_linux_sys); la portablej de komuna-memoria mapado kaj filproceza medio-ĉifrado restas ĉi tie; la blokema dosierpuro kaj ĝenerala dosierkontrakto estas provataj de [hio_fsblock](https://docs.rs/hio_fsblock).

La pretaj cikloj de la du sistemaj malantaŭaĵoj malsamas, sed la subaj sistemvokoj estas proksimume samaj. Metante ĉi tiun kodanĵon en unu loko, la malantaŭaĵoj retenas nur siajn proprajn kompletigaĵojn; la kernaj adapt-diferencoj estas kongrue esprimitaj per `cfg`-branĉoj.

## Ĉefaj trajtoj

- Unufoja ĉifrado de soketa adreso: `SockAddrBuf` samtempe subtenas la fiks-longan adreson de Linux kaj la `sin_len`-prefikson de Darwin; bind, connect, accept kaj nomo-ekzamenado estas komune uzataj.
- Elimigi la duplikigitajn kopiojn de Unix-domecaj soketoj: `SockAddrUn`, `bind_fd` kaj `reclaim_stale` nun unue tratas dosierajn vojojn, Linux-ajn abstraktajn nomspacojn kaj restintajn soketojn.
- Unuigita signala mapado: la konverto inter POSIX-signalaj numeroj kaj `SignalKind` estas nur unue prizorgata. La Linux-aj `sigaction`-traktantoj, vekaj priskribilaj lokoj kaj procea registaro estas portataj de hio_linux_sys; macOS `kqueue` retenas siajn proprajn instalajn kaj transdonajn mekanismojn.
- Portable komuna memo: `PosixShm` unue traktas `MAP_SHARED`-mapojn, fona-objekta longan kontrolon, priskribilan enigon kaj librigon; la kremanieron daŭre provas ĉiu malantaŭaĵo.
- Filproceza bazo: `encode_env_pair` / `build_envp` kompletigas la medio-ĉifradon antaŭ fork aŭ `posix_spawn`; `proc_kill` unue sendas standardajn signalojn.
- Registraro de malfortaj hokoj: `AuxList` uzas la `WeakHookList` de [hio_slab](https://docs.rs/hio_slab) por stoki malfortajn hokojn; ĉiu rundo promocias la vivajn hokojn al `Rc` kaj liveras ilin al la vokanto; la rekvizoj funkcias post la fina pruntado, permesante reenireblan cirklaĵon, kaj mortintaj hokoj estas fortranĉitaj dum la sama malplenigo.

## Trajta pordo

- Malplenaj trajtoj per defo: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, entiraj soketaj opcioj, `configure_fd`, `apply_sock_cfg`, `iov_dst`; la konservado, linger, difuzo, TTL, multicast, `sock_fionread`, bulk-limo kaj aux-datumaj helpoj de `net_ext`
- `tcp` (kun aktivigo de `net`): `connect_in_progress` / `take_sock_error` (komunaj kun `uds`)
- `udp` (kun aktivigo de `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; ĉe Linux aldoniĝas `UdpAux`, `set_gro` kaj la statoj `GSO_OFF` / `GSO_STUCK`
- `uds` (kun aktivigo de `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, la `CmsgPassBuf` de `uds_pass` (la limo `MAX_PASS_FD` estas difinita en la kontrakto de `hio_trait`) kaj la kodado/dekodado kaj validigo de `SCM_RIGHTS`-aj kontrolmesaĝoj; `extract_pass_fd_into` aldonas rekta al la priskribenda listo de la vokanto, sen provizora `Vec`
- `fs`: POSIX-aj helpoj por malfermo/sinkronigo/prealokado/sugesto/sferecaj ŝlosiloj/ligoj
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Ne-Unix-celoj ne kompilas iujn modulojn; la crate daŭre povas normale konstruiĝi, kio faciligas tutan laborspaca kontrolon.

## Dosiera aranĝo

- `src/lib.rs`: modula organizado kaj trajta pordo.
- `src/err.rs`: erara kapto, signala interrompa reprovado kaj nevalida parametro-ekstrukturo.
- `src/aux.rs`: helpa kompletiga hoka registaro `AuxList` (sube `hio_slab::WeakHookList`) kaj vek-lista rekuperado.
- `src/guard.rs`: krudaj priskribilaj helpiloj `check_raw_fd` kaj `set_cloexec`.
- `src/net.rs`: soketaj adresoj, nomkvaroj, entiraj opcioj, apliko de konfiguro kaj send-ricev grandeca gradigo.
- `src/net_ext.rs`: konservado, linger, difuzo, TTL, multicast, `sock_fionread`, bulk-limo kaj aux-datumaj dekodadoj.
- `src/udp.rs`: la GSO/GRO-esploraj statoj `UdpAux` kaj `set_gro` de Linux-datagram-soketoj.
- `src/uds.rs`: Unix-domajnaj soketaj adresoj, malfermo, ligado kaj restantaj dosieraj rekuperadoj.
- `src/uds_pass.rs`: `SCM_RIGHTS`-priskribenda transdonado, `CmsgPassBuf`-kontrolbufero, validigo kaj kontrolmesaĝa kodado/dekodado de helpoj.
- `src/fs.rs`: POSIX- dosieraj kaj katalogaj sistemvokaj helpiloj.
- `src/signal.rs`: POSIX- signalaj numeroj kaj signalaj tipoj mapado, komune uzebla de ĉiuj malantaŭaĵoj kaj hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED`-mapoj kaj komuna-memoria priskribila enigo.
- `src/proc.rs`: filproceza medio-ĉifrado kaj signala sendado.
- `src/tty.rs`: terminala informkvarado kaj raw-modusa gardisto.

## Uzado kaj interfaco

La sekvantaj ekzemploj postulas la aktivan `net`-trajton:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Unufoje ĉifri IPv4- kaj IPv6-adresojn; bind, connect, accept komune uzas saman bufron.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Kiam sistemvoko estas interrompita de signalo, reprovi; aliaj eraroj estas redonitaj netaŭgite.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Refuzi fermitajn priskribilojn, evite transdoni -1 al la kerno.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Soketaj adresoj

`SockAddrBuf` enhavas samtempe Linux-ajn fiksa-longajn adresojn kaj Darwin-ajn `sin_len`-prefiksojn; `from_addr`, `as_ptr`, `addr_len` kaj `to_addr` kovras bind, connect, accept kaj nomkvarojn. La adresstoko estas iniciale nur kiam bezonata: `from_addr` skribas nur la aktivan varianton, `to_addr` legas laŭ longeco nur la jam skribitan prefikson, kaj la senda vojo ne plu purigas la stokan malfonon.

### Soketa agordado

La `net`-modulo providas bazajn funkciojn por adresa kodado kaj entiraj opcioj; `net_ext` sur ĝi realigas konservadon, linger-on, difuzon, TTL-on, IPv4-multicast-on, `sock_fionread`-on kaj `sock_peer`-on. `apply_sock_cfg` metas `SockCfg`-on sur la priskribendaj, `connect_in_progress` kaj `take_sock_error` tratas asinkronan konektadon; kun aktivigita `udp`, aldoniĝas `set_sock_tos` / `set_sock_ttl`, kiuj laŭ la adresa familio skribas en IPv4-ajn aŭ IPv6-ajn kampojn.

### Datagrada ekŝargigo

`UdpAux` kaŝmemoras la `UDP_SEGMENT`-esplorstaton de ĉiu Linux-datagram-soketo: `GSO_OFF` signifas ke la kerno rifuzis aŭ ke ĝi estas fermita, `GSO_STUCK` signifas ke la neutra restarigo malsukcesis kaj la kerno tiamaniere fendetas laŭ la esplorsekva longo; ambaŭ statoj estas konsiderataj kiel malaktivigitaj, kaj `gso_max_seg` respektive renvenigas 1 kaj `GSO_PROBE_SEG`. `set_gro` ŝaltas la ricevflankan kunfandaĵon; se la kerno ne realigas ĉi tiun opcion, la origina kondukado restas.

### Sistemvoka reprovado

`retry_eintr` rerekuratas la fermitan funkcion kiam `EINTR` estas redonita; `retry_eintr_size` traktas sistemvokojn redontajn `isize`; aliaj eraroj estas tuj redonitaj kiel `IoError`; `interrupted` kaj `would_block` distinktigas reprovadon de preteco.

### Priskribilaj helpiloj

`check_raw_fd` refuzas fermitajn priskribilojn antaŭ ol transdoni ilin al la kerno; `set_cloexec` markas la priskribilon por aŭtomata librigado ĉe ekzekuto.

### Priskribenda transdonado

La `uds_pass`-modulo enkapsulas la `SCM_RIGHTS`-priskribendan transdonadon: `CmsgPassBuf` provizas vortalinian kontrolbuferon, kaj unu mesaĝo portas maksimume `MAX_PASS_FD` priskribendojn laŭ la kontrakto. `validate_send_pass` kaj `validate_recv_pass` validigas la ŝargolongojn, la maneblistojn kaj la ricevkapacemon antaŭ la eniro al la sistemvolaĵo; `fill_pass_cmsg` skribas `SCM_RIGHTS`-mesaĝon en `CmsgPassBuf` sen dua limkontrolo, kaj `extract_pass_fd_li` ekstraktas priskribendojn kaj markas `FD_CLOEXEC` sur ne-Linux-platformoj; renkontinte `MSG_CTRUNC`-tronkon aŭ asinkronan nuligon (`close_pass_fd_li`), oni fermas la jam instalitajn priskribendojn per O(1) spaco kaj nula ĥepa allokado.

### Malforta hoka registaro

`AuxList` registras drenihaklojn per `Weak<dyn AuxDrain>`, `register` aldonas, `take_live` promocias vivhaklojn, `give_back` redonas, `reclaim_idle` fortranĉas mortintajn erojn laŭ kapacito, `has_idle_capacity` ebligas al la eventciklo juĝi ĉu drenado bezonas, `wake_li` rulas la reagon post la prunto.

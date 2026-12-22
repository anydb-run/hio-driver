# hio_posix

Yr adeilad POSX cyffredin ar gyfer gweithredfa hio, yn cydgraffau galluoedd Unix cyffredin a rannir gan y bannau cefn Linux a macOS: ailarchwilio galwadau system, cyfeiriadau a opsiynau sôcet, sôcetau parth Unix, galwadau system ffeil a mapio signalau. Targanu topoleg unigol i Linux, engine signalau, rhoi cyflymiad cyfeiriadur, deilliad proses a gwyliwyr ffeil sydd yn cael eu darparu gan [hio_linux_sys](https://docs.rs/hio_linux_sys); mae'r rhannau trosglwyddadwy o fapio cof rhannol a chodio amgylchedd sub-proses yn cael eu cadw yma; mae pâr ffeil gwrthdaliwyr a chytundeb ffeil cyffredin yn cael eu darparu gan [hio_fsblock](https://docs.rs/hio_fsblock).

Mae cylchoedd parhad y ddau fan cefn system yn wahanol, ond mae'r galwadau system isefn yn agos at anghyffredinol. Mae rhoi'r cod hyn mewn lle unig, gan gadw i bob ban cefn ei fecanwaith gorffen ei hun, a chynrychioli gwahaniaethau addasu'r cnewyllyn mewn gangennau `cfg` ganolbwyntiol.

## Nodweddion craidd

- Codio cyfeiriad sôcet unwaith: mae `SockAddrBuf` yn cefnogaeth cyfeiriadau hyfer Linux a pherffex `sin_len` Darwin ar y cyd, ac yn defnyddio ar gyfer bind, connect, accept a holi enwau.
- Dileu copïau dyblyg o socedau parth Unix: mae `SockAddrUn`, `bind_fd` a `reclaim_stale` yn trin llwybrau ffeiliau, gofod enwau abstrac Linux a chanfod socedau gwynnol mewn ffordd unedig.
- Mapio signalau unedig: dim ond un copïau o newid rhifau signalau POSIX a `SignalKind`. Mae proseswr `sigaction` Linux, slotau gollyngiad a chofrestr lefel proses yn cael eu cario gan hio_linux_sys; mae `kqueue` macOS yn dal i gadw ei fecanwaith gosod a chymryd ei hun.
- Cof rhannol trosglwyddadwy: mae `PosixShm` yn uno mapio `MAP_SHARED`, dilysuo hyd gwrthlythrennol, casglu a rhyddhau dodescribwr, ond mae'r ffordd o greu yn parhau i'w darparu gan y bannau cefn.
- Adeilad sub-proses: mae `encode_env_pair` / `build_envp` yn gorffen codio amgylchedd cyn fork neu `posix_spawn`, mae `proc_kill` yn lwytho signalau safonol yn unedig.
- Cofrestr crogau gwan: mae `AuxList` yn defnyddio `WeakHookList` o [hio_slab](https://docs.rs/hio_slab) i storio crogau gwan; ym mhob rownd, mae crogau byw yn cael eu hardderbyn i `Rc` a'u trosglwyddo i'r galwch; rhedir galwadau ôl ar ôl i'r benthyg ddod i ben, mae'r gweithrediad yn ailgymryddadwy, a chaiff crogau marw eu tynnu wrth yr un tacluso.

## Gatoiadau nodweddion

- Nodweddion gwag rhagosgol: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, dewisiadau cyfanrifol soced, `configure_fd`, `apply_sock_cfg`, `iov_dst`; cymorth cadw byw, linger, darllediad, TTL, aelodaeth grŵp, `sock_fionread`, terfyn swp a data cymorth mewn `net_ext`
- `tcp` (yn galluogi `net` hefyd): `connect_in_progress` / `take_sock_error` (wedi'i rhannu â `uds`)
- `udp` (yn galluogi `net` hefyd): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; mae gan Linux hefyd `UdpAux`, `set_gro` a'r cyflyrau `GSO_OFF` / `GSO_STUCK`
- `uds` (yn galluogi `net` hefyd): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` o `uds_pass` (diffinnir y terfyn `MAX_PASS_FD` yng nghontract `hio_trait`) a chymorth codio/dadcodio a chadarnhau negeseuon rheoli `SCM_RIGHTS`; mae `extract_pass_fd_into` yn ychwanegu'n uniongyrchol at restr ddisgrifwyr y galwch, heb angen `Vec` dros dro
- `fs`: cymorth POSIX ar gyfer agor/cydamseru/rhogl-gymhareb/argymellu/clawr ystod/dangos
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Nid yw targeddi sydd dim yn Unix yn cyfrifo unrhyw foddol, mae'r crate yn parhau i godi'n normal, gan roi cyfle i wirio slice ar gyfer y gweithle gyfan.

## Trefn ffeiliau

- `src/lib.rs`: trefnu modlau a gatoiadau nodweddion.
- `src/err.rs`: dal gwallau, ailarchwilio torri signalau a chynllunio parametrau gwan.
- `src/aux.rs`: cofrestr croci gorffenolaid cynorthwyydd `AuxList` (yn seiliedig ar `hio_slab::WeakHookList`) a chadarnhau rhestr gollyngiad.
- `src/guard.rs`: cynorthwyydd dodescribwr craidd `check_raw_fd` a `set_cloexec`.
- `src/net.rs`: cyfeiriadau soced, ymholiad enw, dewisiadau cyfanrifol, cymhwyso cyfluniadau a graddio maint anfon a derbyn.
- `src/net_ext.rs`: cadw byw, linger, darllediad, TTL, aelodaeth grŵp, `sock_fionread`, terfyn swp a dadcodio data cymorth.
- `src/udp.rs`: cyflyrau archwilio GSO/GRO `UdpAux` a `set_gro` ar gyfer datagramau Linux.
- `src/uds.rs`: cyfeiriadau sôcet parth Unix, agor, parhau a chasglu ffeiliau sydd wedi goroesi.
- `src/uds_pass.rs`: pasio disgrifwyr `SCM_RIGHTS`, bwffer rheoli `CmsgPassBuf`, cymorth cadarnhau a chodio/dadcodio negeseuon rheoli.
- `src/fs.rs`: cynorthwyydd galwadau system ffeil a chyfeiriadur POSIX.
- `src/signal.rs`: mapio rhifau signalau POSIX a math signalau, ar gyfer pob ban cefn a hio_linux_sys.
- `src/shm.rs`: mapio `MAP_SHARED` a chasglu dodescribwr cof rhannol.
- `src/proc.rs`: codio amgylchedd sub-proses a lwytho signalau.
- `src/tty.rs`: ymholiad gwybodaeth terminal a gwarchod modd crai.

## Defnydd a rhyngwyneb

Mae'r enghreifftiau canlynol yn gofyn i `net` fod wedi'i agor:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Codio cyfeiriad IPv4 a IPv6 unwaith, defnyddio'r un buffer ar gyfer bind, connect, accept.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Ailarchwilio pan fydd galwad system wedi'i thorri gan signal, dychwelyd gwallau eraill fel y maen nhw.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Gwrthod dodescribwr sydd wedi'i cau, i osgoi rhoi -1 i'r cnewyllyn.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Cyfeiriadau sôcet

Mae `SockAddrBuf` yn dal cyfeiriadau hyd penodol Linux ac hefyd rhagflaenydd `sin_len` Darwin; mae `from_addr`, `as_ptr`, `addr_len` a `to_addr` yn cwmpasu bind, connect, accept ac ymholiad enw. Cynhwysir storio cyfeiriad ar ofyn: mae `from_addr` yn ysgrifennu dim ond y newidyn weithredol, mae `to_addr` yn darllen dim ond y rhagflaenydd a ysgrifennwyd yn ôl hyd; nid yw'r llwybr anfon bellach yn clirio gwanwyn y storio.

### Optimeiddio socedau

Mae'r modiwl `net` yn darparu ffwythiannau sylfaenol ar gyfer codio cyfeiriadau a dewisiadau cyfanrifol; mae `net_ext` yn adeiladu arno i gyflawni cadw byw, linger, darllediad, TTL, aelodaeth grŵp IPv4, `sock_fionread` a `sock_peer`. Mae `apply_sock_cfg` yn cymhwyso `SockCfg` i ddisgrifiwr; mae `connect_in_progress` a `take_sock_error` yn trin cysylltu angychwyn; ar ôl galluogi `udp`, ceir hefyd `set_sock_tos` / `set_sock_ttl`, sy'n ysgrifennu meysydd IPv4 neu IPv6 yn ôl teulu'r cyfeiriad.

### Dadlwytho datagramau

Mae `UdpAux` yn cachio cyflwr archwilio `UDP_SEGMENT` ar gyfer pob soced datagram Linux: mae `GSO_OFF` yn golygu bod y craidd wedi gwrthod neu ddileu'r nodwedd, tra bod `GSO_STUCK` yn golygu bod ailosod niwtral wedi methu a bod y craidd bellach yn rhannu data yn ôl hyd y segment archwilio; ystyrir y ddau gyflwr yn anableddu, ac mae `gso_max_seg` yn dychwelyd 1 a `GSO_PROBE_SEG` yn y drefn honno. Mae `set_gro` yn newid cyfuniad ochr dderbyn; os nad yw'r craidd yn cyflawni'r dewis hwn, cadwir ymddygiad gwreiddiol.

### Ailarchwilio galwadau system

Mae `retry_eintr` yn ail-ran glosb pan fydd `EINTR` wedi'i dychwelyd, mae `retry_eintr_size` yn trin galwadau system sy'n dychwelyd `isize`; gwallau eraill yn cael eu dychwelyd yn syth fel `IoError`, defnyddir `interrupted` a `would_block` i wahanu rhwng ailarchwilio a pharhad.

### Cynorthwyydd dodescribwr

Mae `check_raw_fd` yn gwrthod dodescribwr sydd wedi'i cau cyn ei roi i'r cnewyllyn, mae `set_cloexec` yn nodi dodescribwr fel "cau ar gau".

### Pasio disgrifwyr

Mae'r modiwl `uds_pass` yn amgáu pasio disgrifwyr `SCM_RIGHTS`: mae `CmsgPassBuf` yn darparu bwffer rheoli aliniad eiriau; gall neges unigol ddwyn hyd at `MAX_PASS_FD` o ddisgrifwyr fel y diffinnir yn y contract. Mae `validate_send_pass` a `validate_recv_pass` yn gwirio hyd y llwyth, rhestr y deilwyr a capasiti derbyn cyn mynd i mewn i galw system; mae `fill_pass_cmsg` yn ysgrifennu neges `SCM_RIGHTS` i `CmsgPassBuf` heb wneud ail wiriad terfyn; mae `extract_pass_fd_li` yn echdynnu disgrifwyr a chodi `FD_CLOEXEC` ar blatfformau sydd ddim yn Linux; pan fydd `MSG_CTRUNC` yn achosi torri neu pan fydd y gweithrediad yn cael ei ganslo'n angychwyn (`close_pass_fd_li`), cau'r disgrifwyr a osodwyd mewn gofod O(1) heb ddefnyddio'r heap.

### Cofrestr croci gwan

`AuxList` yn cofrestru crocennau gollwng â `Weak<dyn AuxDrain>`; mae `register` yn eu hychwanegu, `take_live` yn uwchraddio crocennau byw, `give_back` yn eu dychwelyd, `reclaim_idle` yn tynnu eitemau marw yn ôl y gallu, `has_idle_capacity` yn galluogi'r cylch digwyddiadau i benderfynu a oes angen gollwng, ac mae `wake_li` yn rhedeg y callback ar ôl i'r benthyg ddod i ben.

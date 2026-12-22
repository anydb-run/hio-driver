# hio_posix

Bun-bhonn POSIX coitcheann do runtime hio, a' cruinneachadh cumhachdan Unix choitcheann co-roinnte eadar na cùlaich Linux is macOS: ath-ghlacadh glaoch siostam, seòlaidhean is roghainnean soicseal, soicseal raon Unix, glaoch siostam-fhaidhlichean agus mapaichean comharran. Tha lorg toipeolaids sònraichte do Linux, eangal comharran, sganadh fo-luchan, cruthachadh pròiseis is ùidh fhaidhlichean air an toirt le [hio_linux_sys](https://docs.rs/hio_linux_sys); tha pàirt iom-churachdail na mapaiche cuimhne choitcheann is co-dhàimheadh àrainn fo-phròiseis an seo fhathast; tha pool fhaidhlichean blocaichte is conrach fhaidhle coitcheann air an toirt le [hio_fsblock](https://docs.rs/hio_fsblock).

Tha cearcall deiseil nan cùlaichan siostam eadar-dhealaichte, ach tha na glaochan siostam fo-inntinn cha mhòr co-ionann. Le bhith a' cur nan còd sin an aon àite, chan fheum na cùlaich ach an meacanaism crìochnachaidh aca fhèin a chumail, agus tha eadar-dhealachaidean inntinne air an cur an solas le earrannan `cfg` aonair.

## Prìomh fheartan

- Co-dhàimh aonair seòlaidhean soicseal: tha `SockAddrBuf` a' taiceachd seòlaidhean fad-sheasmhach Linux is ro-ràta `sin_len` Darwin, air a roinn eadar bind, connect, accept is sgrùdadh ainm.
- Toileachadh dhublaig socaidhean raoin Unix: bidh `SockAddrUn`, `bind_fd` agus `reclaim_stale` a' dèiligeadh gu coitcheann ri slighean faidhle, spàs ainmichte abstrach Linux agus lorg shocaidhean air fhàgail.
- Mapaichean comharran coitcheann: chan eil an tionndadh eadar àireamhan comharran POSIX agus `SignalKind` air a chumail ach aon uair. Tha earrann `sigaction` Linux, suidheachan dearbhair aibh is clàr aghaidh pròiseis air an cur air hio_linux_sys; tha `kqueue` macOS a' cumail an dòigh stàlaidh is cur-a-steach fhèin.
- Cuimhne choitcheann iom-churachdail: tha `PosixShm` a' cur a rèir `MAP_SHARED` mapaiche, dearbhadh fad oibricht a' cur às, cruinneachadh is sgaradh dearbhair, le dòighean cruthachaidh fhathast air an toirt seachad leis na cùlaich.
- Bun-bhonn fo-phròiseis: tha `encode_env_pair` / `build_envp` a' co-dhàimheadh an àrainn mus tèid fork no `posix_spawn`, `proc_kill` a' cur comharra stannardach gu aonair.
- Clàr-clàraichte geugan lag: bidh `AuxList` a' cleachdadh `WeakHookList` bho [hio_slab](https://docs.rs/hio_slab) gus geugan lag a stòradh; anns gach cuairt, thèid na geugan beò a dh'àrdachadh gu `Rc` agus a thoirt don neach-gairm; ruithidh na call-riaghailtean às deidh don iasadan crìochnachadh, faodar iad a chur an cèill ann an cearcall, agus thèid geugan marbh a ghearradh a-mach aig an aon àm ris an fhuasgladh.

## Geataichean feartan

- Feartan falamh àbhaisteach: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, roghainnean socaid slàn-àireamhach, `configure_fd`, `apply_sock_cfg`, `iov_dst`; ann an `net_ext`, keep-alive, linger, craoladh, TTL, multicast, `sock_fionread`, uachdar-bhuidhinn agus taic dhàta cuideachail
- `tcp` (còmhla ri `net` a chur air): `connect_in_progress` / `take_sock_error` (air a cho-roinn le `uds`)
- `udp` (còmhla ri `net` a chur air): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; a bharrachd air sin, tha `UdpAux`, `set_gro` agus staidsean `GSO_OFF` / `GSO_STUCK` aig Linux
- `uds` (còmhla ri `net` a chur air): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` ann an `uds_pass` (tha an uachdar `MAX_PASS_FD` air a mhìneachadh ann an cùmhnant `hio_trait`), agus taic airson còdachadh, de-chòdachadh agus dearbhadh phacaidhean-smachd `SCM_RIGHTS`; cuiridh `extract_pass_fd_into` na dearbh-thagraidhean ris an liosta aig an neach-gairm gu dìreach, gun `Vec` sealach a dhìth
- `fs`: taic POSIX airson fhosgladh/sioncronachadh/ro-ghabhail/moladh/glasadh raoin/ceanglaichean
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Chan eil spionnadan neo-Unix a' co-dhàimheadh sam bith, faodar am crate a thogail gu nòrmail fhathast, furasta deuchainn slice air an òrain-obrach gu lèir.

## Dèalamh fhaidhlichean

- `src/lib.rs`: Eagrachadh moduilean is geataichean feartan.
- `src/err.rs`: Gabhail mhearachd, ath-ghlacadh briseadh comharran is togail argamaidean mì-dhligheach.
- `src/aux.rs`: Clàr ceanglaichean crìochnachaidh taiceil `AuxList` (bun-bhonn `hio_slab::WeakHookList`) is cruinneachadh liosta aibh.
- `src/guard.rs`: Cabhag dearbhair bunait `check_raw_fd` is `set_cloexec`.
- `src/net.rs`: seòlaidhean socaid, lorg ainmean, roghainnean slàn-àireamhach, cur an gnìomh rèiteachaidh agus ìrean airson meudan tar-chuir is gabhail.
- `src/net_ext.rs`: keep-alive, linger, craoladh, TTL, multicast, `sock_fionread`, uachdar-bhuidhinn agus de-chòdachadh dhàta cuideachail.
- `src/udp.rs`: staidsean lorg GSO/GRO airson datagraman Linux, `UdpAux` agus `set_gro`.
- `src/uds.rs`: Seòlaidhean soicseal raon Unix, fosgladh, ceangal is cruinneachadh fhaidhlichean fàgailte.
- `src/uds_pass.rs`: giùlan dearbh-thagraidhean `SCM_RIGHTS`, bufer smachd `CmsgPassBuf`, dearbhadh agus taic airson còdachadh is de-chòdachadh phacaidhean-smachd.
- `src/fs.rs`: Cabhag glaoch siostam fhaidhlichean is fo-luchan POSIX.
- `src/signal.rs`: Mapaichean àireamhan comharran POSIX is seòrsan comharran, ri roinn le na cùlaich is hio_linux_sys.
- `src/shm.rs`: Mapaichean `MAP_SHARED` is cruinneachadh dearbhair cuimhne choitcheann.
- `src/proc.rs`: Co-dhàimheadh àrainn fo-phròiseis is cur comharran.
- `src/tty.rs`: lorg fiosrachaidh mu thèarmainn agus geuradair airson modh tùsail.

## Cleachdadh is eadar-aghaidh

Feumaidh na h-eisimpleadan gu h-ìosal an feart `net` a bhith air a chur air:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // A' co-dhàimheadh seòlaidhean IPv4 is IPv6 aon uair, a' cleachdadh an aon bhùfar airson bind, connect, accept.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Nuair a bhuaileas comharra glaoch siostam, ath-a' ruith; mhearachdan eile air an till a-mach mar a thà.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // A' ciontadh dearbhair a tha mu thràth dùinte, gus -1 a chur gu inntinn a sheachnadh.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Seòlaidhean soicseal

Bidh `SockAddrBuf` a' gabhail a-steach an dà chuid seòlaidhean le fad seasmhach Linux agus ro-ràdh `sin_len` Darwin; tha `from_addr`, `as_ptr`, `addr_len` agus `to_addr` a' còmhdach bind, connect, accept agus lorg ainmean. Thèid stòradh nan seòlaidhean a thòiseachadh a rèir feumalachd: chan eil `from_addr` a' sgrìobhadh ach an t-atharrachadh gnìomhach, agus chan eil `to_addr` a' leughadh ach a' ro-ràdh a chaidh a sgrìobhadh a rèir fhad; cha tèid deireadh an stòraidh a ghlanadh tuilleadh ann an slighe an t-sèididh.

### Mion-ghleusadh socaid

Bidh am moduil `net` a' solarachadh gnìomhan bunaiteach airson còdachadh seòlaidhean agus roghainnean slàn-àireamhach; bidh `net_ext` ga chur an gnìomh air an sin gus keep-alive, linger, craoladh, TTL, multicast IPv4, `sock_fionread` agus `sock_peer` a chur an gnìomh. Bidh `apply_sock_cfg` a' cur `SockCfg` an sàs anns an dearbh-thagraidh, agus bidh `connect_in_progress` agus `take_sock_error` a' làimhseachadh ceangal asioncronach; às dèidh `udp` a chur air, tha `set_sock_tos` / `set_sock_ttl` rim faighinn cuideachd, a' sgrìobhadh do fhaidhean IPv4 no IPv6 a rèir teaghlach na seòlaidh.

### Luchdachadh a-mach datagraman

Bidh `UdpAux` a' cacheachadh staidsean lorg `UDP_SEGMENT` airson gach socaid datagram Linux: tha `GSO_OFF` a' ciallachadh gun do dhiùlt an eintinneas e no gun deach a chur dheth, agus tha `GSO_STUCK` a' ciallachadh gun do theich ath-shuidheachadh neodrach agus gun roinn an t-eintinneas an dàta a-nis a rèir fhad na pàighidh a chaidh a lorg; thathar a' meas an dà staid mar chur dheth, agus tha `gso_max_seg` a' tilleadh 1 no `GSO_PROBE_SEG` fa leth. Bidh `set_gro` a' dùnadh no fosgladh co-aonadh air an taobh gabhail; mura dèan an t-eintinneas an roghainn seo a chur an gnìomh, cumaidh e air a' ghùlan thùsail.

### Ath-ghlacadh glaoch siostam

Tha `retry_eintr` a' re-run a' chunnt nuair a thilleas `EINTR`, `retry_eintr_size` a' làimhseachadh glaochan siostam a thilleas `isize`; mhearachdan eile air an till a-mach sa bhad le `IoError`, `interrupted` is `would_block` air an cleachdadh airson eadar-dhealachadh ath-ghlacadh is deiseil.

### Cabhag dearbhair

Tha `check_raw_fd` a' ciontadh dearbhair a tha mu thràth dùinte mus tèid a chur do inntinn, `set_cloexec` a' comharrachadh dearbhair mar sgaoil nuair a thathar a' dùnadh.

### Giùlan dearbh-thagraidhean

Bidh am moduil `uds_pass` a' pacaigeadh giùlan dearbh-thagraidhean `SCM_RIGHTS`: bidh `CmsgPassBuf` a' solarachadh bufer smachd co-thaobhail airson faclan, agus faodaidh gach teachdaireachd suas ri `MAX_PASS_FD` dearbh-thagraidh a rèir a' chùmhnaint a ghiùlan. Bidh `validate_send_pass` agus `validate_recv_pass` a' dearbhadh fhad a' phàighidh, liosta nan làimhseachaidhean agus comas gabhail mus tèid an gairm-shiostam a dhèanamh; bidh `fill_pass_cmsg` a' sgrìobhadh teachdaireachd `SCM_RIGHTS` gu `CmsgPassBuf` gun dàrna sgrùdadh crìche, agus bidh `extract_pass_fd_li` a' tarraing a-mach na dearbh-thagraidhean agus a' comharrachadh `FD_CLOEXEC` air iad air àrd-ùrlaran nach eil Linux; nuair a ghabhar ri gearradh `MSG_CTRUNC` no stad asioncronach (`close_pass_fd_li`), thèid na dearbh-thagraidhean a chaidh a stàladh a dhùnadh ann an àite O(1) agus gun alocaidh stac.

### Clàr nan ceanglaichean laig

`AuxList` a’ clàradh easgannan falamhachaidh le `Weak<dyn AuxDrain>`; bidh `register` gan cur ris, `take_live` ag ùrachadh nan easgannan beò, `give_back` gan tilleadh, `reclaim_idle` a’ gearradh a-mach nithean marbh a rèir comas, `has_idle_capacity` a’ leigeil le cuairt thachartasan co-dhùnadh a bheil feum air falamhachadh, agus `wake_li` a’ ruith an t-ghairm-filleadh às dèidh don fhuasgladh crìochnachadh.

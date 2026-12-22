# hio_reactor

Inneall sòcaid co-roinnte do chùl-raointean stèidhichte air rèidheachd ann an hio, air ath-chleachdadh bho `epoll` Linux is `kqueue` macOS: tasgadh-rèidh aon-chridhe, clàr-rèidh ginealaich, gach obrachadh airson sruthan / datagraman / raointean Unix, agus crùbhan tilleadh do phùtanan-buffair fo stiùir.

Tha feitheamh-rèidh, ath-chùis `EAGAIN`, fhuasgladh mòr-bhuidhne de mhèta-dhàta is loidsig leasachaidh-buffair aig an dà chùl-raon gu tur co-ionann; chan eil an t-eadar-dhealachadh ach anns na gairmean-clàraidh is beagan chunbhalan-polinidh. Nuair a tha an t-inneall air a chruinneachadh aig aon àite, chan eil aig na cùl-raointean ach an cearcall-tachartasan, seòrsaichean-làimhseachaidh fosgailte is gairmean-siostaim an t-ùrlàir.

## Prìomh fheartan

- Tasgadh-rèidh aon-chridhe: tha gach sòcaid a' giùlan a bith-rèidh is a brosnachair a fhèin ann an tasgadh; tha an t-slighe-theit a' leughadh an làimhseachaidh gu dìreach, gun iasad air an dràibhear agus gun sgrùdadh clàir; chan eil an cearcall a' gleidheadh ach slotan-lag gus tachartasan-kernel a thionndadh air ais gu làimhseachaidhean.
- Clàr-rèidh ginealaich roinnil: thèid slotan a thoirt seachad ann am mìnichean de `READY_PER_SEG`, thèid an ginealach a dh'àrdachadh is a chuairteachadh air ais, gus casg a chur air tachartasan-stal bho bhith a' bualadh slotan-ath-chleachdte; thèid na mìnichean-falamh aig a' cheann thall a ghearradh aig an chuairt-ath-thilleadh, thèid mìnichean-falamh sa mheadhan ath-chleachdadh san àite, is cha dùisg an t-àraich-ath-thilleadh cearcall-gnìomhach.
- Co-thaobhadh aon-sheòrsachaidh staitigeach: chan eil `ReactorHost` ach a' mìneachadh clàraidh, armachd-rèidh-sgrìobhaidh, crùbhan-ath-thilleadh is poileasaidhean-ùrlàir; thèid seòrsaichean-co-roinnte leithid `Sock<H>` is `SockReadyTable` aon-sheòrsachadh aig ùine-cruinneachaidh airson gach cùl-raon, gun sgaoileadh-dinimigeach.
- Coileanadh-protocol aon-ghnèitheach: tha sruthan, datagraman, raointean Unix, roghainnean-leudachaidh is giùlan-dhearbhadair `SCM_RIGHTS` uile air an sgrìobhadh aon turas a-mhàin; chan fheum na cùl-raointean ach na macrao `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` a thòirn a-steach, is thèid adhartachadh-cùmhnant a ghinteadh aig ùine-cruinneachaidh.
- Co-chruinneachadh eadar-dhealachaidhean-ùrlàir: tha rèidheachd-sgrìobhaidh Linux air iarrtas, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC`, is dà-sgrùdaiche-maireannach Darwin, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` uile a' cruinneachadh gu cunbhalan `ReactorHost` is crùbhan `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; chan eil `SendFileHost` ach ag ainmeachadh uachdar-aon-chairm is aon ghairm-kernel.
- Tha buffairean-fho-stiùir a' fuireach air an cridhe-a-n-igh: chan eil am pùtanan-buffair ach a' clàradh crùbhan-ath-thilleadh-lag (`hio_slab::WeakHookList`); tha na blocaichean-fhèin fhathast fo sheilbh a' phùtanan is air an ath-thilleadh air a' chridhe a chruthaich iad; chan eil ceanglaichean-falamh a' gabhail buffairean-leughaidh.
- Datagraman-ceangailte: leigeas `udp_send_connected` / `try_send_connected` seòladh-turais seachad agus tha iad a' dol dìreach tro `send`, a seachnadh `EISCONN` air sòcaidhean-ceangailte.
- Tasgadh-taobh-eile: clàraichidh gabhail-ann is `udp_connect` an taobh-eile aig sòcaidhean-datagram-ceangailte; nuair a tha a' cur-chuairt a' cleachdadh e gus seòladh-turais a dhearbhadh, chan eil `getpeername` air a ghairm gach turas tuilleadh; nuair a thilleidh ceangal a dh'fhalabh, thèid an kernel a leughadh a-rithist, is chan eil an tasgadh a' cainnt ach an staid-fhìor.
- Cruinneachadh-leasachaidh-datagram: glèidhidh `SockReady` staid-rannsachaidh GSO `UdpAux` Linux; thèid `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` is `dont_frag_ok` a chur ri `hio_posix::udp` is `hio_posix::net`, is gheibh an dà chùl-raon an aon cho-dhùnadh airson an aon sòcaid.
- Slighe-luath-leughaidh-spùla: nuair a tha rèidheachd-leughaidh-kernel tasgaidh fhathast dligheach, feuchaidh glacadh-fho-stiùir ri leughadh an toiseach mus stad e; chan fheum dàta-fuathach às dèidh uinneag-iomlan a lìonadh feitheamh ris an ath-thachartas-kernel; chaill-atharrachadh-ùidh air a diùltadh aithris mearachd an toiseach fhathast.

## Geataichean-feartan

- Falamh mar bhunait: `ReactorInner` (staid-fhalamh nuair nach eil pàirtean-lìonraidh ann)
- `net` (a' cur air `hio_posix/net`, `hio_buf`, `hio_slab`, `libc` gu bràth): `ReactorHost`, `Sock`, `UnboundSock`, clàr-rèidh, cur-chuairt is glacadh-srutha is roghainnean-leudachaidh
- `tcp` (a' cur air `net`, `hio_posix/tcp`, `hio_posix/fs` gu bràth): bind/listen/connect TCP, glacadh-fho-stiùir, cur-chuairt is glacadh-sgar, `StreamVecHost` is frèam-cuir-faidhle `send_file_range`
- `udp` (a' cur air `net` is `hio_posix/udp` gu bràth): cur-chuairt is glacadh-datagram, uinneag-mòr-bhuidhne, ECN, GSO (Linux; air macOS tha e co-ionann ri gnìomh-falamh), `UdpBatchHost`
- `uds` (a' cur air `net` is `hio_posix/uds` gu bràth): bind/connect/listen raointean Unix is giùlan-dhearbhadair `SCM_RIGHTS`

Chan eil amasan nach eil Unix a' cruinneachadh modail sam bith; faodar an crate fhathast a thogail gu ceart, a tha a' dèanamh sgrùdadh-sliseag air a' ghnìomharann gu lèir nas fhasa.

## Cruinneachadh-faidhlichean

- `src/lib.rs`: eagrachadh-modulan is geatachadh-ùrlàir.
- `src/host.rs`: cùmhnant `ReactorHost` is staid-co-roinnte `ReactorInner`.
- `src/ready.rs`: tasgadh `SockReady` (a' gabhail a-steach staid-rannsachaidh GSO Linux is tasgadh-taobh-eile-datagram), fhuasgladh `ReadyEvent` is clàr-ginealaich `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, fosgladh/gabhail-ann/dùnadh-sòcaid, feitheamh-rèidh is pùtanan-buffair-fho-stiùir, cothrom air tasgadh-taobh-eile.
- `src/op.rs`: cearcall-ath-chùis-rèidh co-roinnte airson gach obrachadh-sòcaid (bit-rèidh → gairm-siostaim → ath-chùis `EINTR` / stad `EAGAIN`).
- `src/send_file.rs`: crùbhan `SendFileHost` is `send_file_range`; tha dearbhadh-raon-faidhle, tilleadh-bhit-sgrìobhaidh, cruinneachadh-tar-ghiùlain-goirid, dearbhadh-deireadh-faidhle is seòrsachadh-mhearachdan uile air an cruinneachadh aig a' phàirt-a' sin a-mhàin.
- `src/tcp.rs`: obrachaidhean-srutha is crùbhan-cuir-sgar `StreamVecHost`.
- `src/udp.rs`: clàr-mòr-bhuidhne-datagram, fhuasgladh-ECN, uinneag-GSO, cur-ceangailte is crùbhan `UdpBatchHost`.
- `src/uds.rs`: obrachaidhean-srutha raointean Unix.
- `src/net_ext.rs`: roghainnean-sòcaid-leudachaidh, coimheadan-gun-chleachdadh is datagraman-sgar.
- `src/uds_pass.rs`: giùlan-dhearbhadairean `SCM_RIGHTS`.
- `tests/unit/ready.rs`: deuchainnean-aonaid air tasgadh-rèidh is clàr-slotan-ginealaich; tha `tests/ready.rs`, `tests/udp.rs` is `tests/tcp_vec.rs` a' còmhdach nan slighean-fosgailte.

## Cleachdadh is eadar-aghaidh

Feumar am feart `net` a chur air airson nan eisimpleirean a leanas:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Fosgail sòcais nach eil fhathast ceangailte ri lùb; faodaidh e gluasad thar threadan gu cridhe targaid an uair sin gabhail a-steach.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Làimhseadairean sòcais

`UnboundSock` a' ciallachadh lèirsinneach nach eil fhathast air clàradh, faodaidh e gluasad thar threadan; `sock_adopt` a' gabhail a-steach air a' chridhe targaid, `sock_from_std_tcp` is `sock_from_std_udp` a' gabhail thar làimhseadairean a' phrìomh-lab. Tha `Sock<H>` a' buntainn ri aon chridhe a-mhàin, `ready` a' tilleadh càch-deise a-staigh, `belongs_to` a' dearbhadh ceangal.

### Clàr-deise

`SockReadyTable` a' stòradh làimhseadairean le slotaichean-roinneil is còdan, `ReadyKey` a' codeadh cionn-tachartais an cuingil; `SockReady` a' càchachadh deise leughadh is sgrìobhaidh, EOF is bitichean-mì-shaice, bidh slighe-teth a' leughadh làimhseadairean gu dìreach gun a' bheag an draibhear.

### Cuir faidhle

Feumaidh am feart `tcp` a bhith air a chur an sàs. `send_file_range` a' cur raon-faidhle a-steach do shòcais sruthach, gach bloc aon ghairm chuingil, chan eil an luchd a' dol tron an-spàs-cleachdaiche:

- Tha sgrùdadh ceangal làimhseadair is dùnadh a' toirt airson duamh sam bith: ma chan eil an làimhseadair ceangailte ri lùb sa bhad no ma tha an lèirsinneach air a dhùnadh, thèid mì-shaice a chur an cèill gu dìreach.
- Chan gabh ach sòcais sruthach a ghabhail, thèid `InvalidInput` a thilleadh do làimhseadairean puist-dàta.
- Thèid `Ok(0)` a thilleadh mus tèid a ghearradh: tha `sendfile` a' tuigsinn fad-nul mar chur chun deireadh-faidhle, chan urrainn a chur chun chuingil, mar sin chan eil mì-shaice a' tachairt nuair a tha an t-oifseach a-muigh is an fhad fada a-nul.
- Thèid an fhad a ghearradh gu raon-freagarrach an oifseach soidhnichte an cuingil, thèid mì-shaice a chur an cèill nuair a tha an t-oifseach a-muigh den raon sin, agus thèid `Ok(0)` a thilleadh cuideachd nuair a tha iad a' gearradh gu nialas.
- Ann an gach cuairt, sgrùdaich an càch bit-sgrìobhaidh an toiseach, chan eil feum air feitheamh air deise-sgrìobhaidh ach nuair nach eil iad deiseil, chan eil briseadh-folam a' toirt gu bhith a' dèanamh gairm chuingil a thèid a bhreith air.
- Tha gach bloc a' tòiseachadh bho `off + air a chur`, chan eil an fhad a' dol thairis air `SendFileHost::TRANSFER_MAX`; às dèidh gach feitheamh, ath-shoithich an lèirsinneach targaid, chan eil làimhseadairean-dhùinte a' cur lèirsinneach seann chun chuingil.
- A' cumail ris an t-siubhal sa cheum sa bhad a' toiseach, an uair sin sgrùdadh deireadh-faidhle: nuair a tha an gairm soirbheachail ach gun siubhal, crìochnaich a rèir an t-suim a chaidh a chur.
- `EINTR` a' feitheamh gu tur, `WouldBlock` a' glanadh an bit sgrìobhaidh an uair sin sgìth gu ath-ghluasad, mì-shaice eile a' tighinn sa bhad.
- Chan eil a' chùl-fhosglaidh a' toirt ach `SendFileHost::TRANSFER_MAX` agus `send_file_step`: 's e cùis-bloc am fear sa bhad, 's e toradh gairm-chuingil is àireamh bhaitean a shiubhail am fear eile, bidh briseadh comharraidh air a chur gu dìreach cuideachd, thèid roinneil a dhèanamh gu co-chòrdail leis an sgeilp.

### Cuingeadh cùl-fhosglaidh

`ReactorHost` a' mìneachadh clàradh, deise-lè sgrìobhaidh, criochan-glacadh is poileasaidh-plata a-mhàin; `ReactorInner` a' stòradh staid cho-roinnte is criochan-glacadh lag. Aon uair 's gu bheil gach cùl-fhosglaidh a' cur an sàs `ReactorHost`, thèid obrachadh sruth, puist-dàta is raon-Uinig a ghineadh le mono-morfachadh sa chrat seo.

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` a' gineadh cùisean-ath-thilleadh do `*Driver`, chan eil a' chùl-fhosglaidh a' cumail ach làimhseadairean-poblach, gairmean-siostaim-plata is beagan chriochan; tha gineadh-lèirsinneach aig an àm glacadh air a dhèanamh le `ReactorHost::tune_adopted`, chan eil atharrachadh sam bith air a dhèanamh gu dearbh. Tha gearr-thùsan raon-Uinig is siostam-faidhle air an dèanamh le `uds_driver_impl!` is `hio_fsblock::fs_driver_impl!`.

# hio_reactor

Injin soced a rennir gan y cefnannellau parod yn hio, a ailddefnyddir gan `epoll` Linux a `kqueue` macOS: cche parod craidd-un, tabl parod cenedlaethol, pob gweithrediad llif / datgram / maes Unix, a hwciau dychwelyd pwll byffer gwestionedig.

Mae aros parod, ailgais `EAGAIN`, dehifro metadata argrŵn a logic rhentu byfferau yn hollol yr un peth yn y ddau gefnannell; dim ond y galwadau cofrestru a rhai cysonion polisi sy'n wahanol. Ar ôl canoli'r injan mewn un lle, dim ond y dolen digwyddiadau, mathau dull cyhoeddus a galwadau system platfform sydd ar ôl yn y cefnannell.

## Nodweddion craidd

- Cche parod craidd-un: mae gan bob soced ei bitiau parod a'i adfywgyddion ei hun yn y cche; mae'r llwybr poeth yn darllen y dull yn uniongyrchol heb fenthyg o'r gyriant na chwilio'r tabl; dim ond lleoedd gwan sydd ar ôl yn y dolen i adfer digwyddiadau'r gronfa i ddalwyr.
- Tabl parod cenedlaethol wedi'i segmentu: caiff lleoedd eu dosbarthu mewn segmentau o `READY_PER_SEG`, caiff cenhedlaethau eu cynyddu a chylchdroi'n ôl i osgoi dig
- Mewnosod monomorffig statig: dim ond cofrestru, gosod gwylio parodrwydd ysgrifennu, bachau adfer a strategaethau platfform y mae `ReactorHost` yn eu disgrifio; mae mathau a rennir fel `Sock<H>` a `SockReadyTable` yn cael eu monomeiddio ar gyfer pob cefndir yn ystod amser cyfieithu, heb ddosbarthu deinamig.
- Gweithrediad protocol unedig: dim ond un copi a ysgrifennir ar gyfer llifiau, datagramau, parthau Unix, opsiynau estynedig a throsglwyddo disgrifyddion `SCM_RIGHTS`; dim ond macro `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!` a `net_driver_impl!` sydd angen i'r cefndir eu cyfeirio, ac mae trosglwyddo'r contract yn cael ei gynhyrchu amser cyfieithu.
- Cydlyniad gwahaniaethau platfform: mae parodrwydd ysgrifennu ar alw Linux, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC`, ynghyd â dwy hidlydd parhaol Darwin, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev`, i gyd yn cael eu cyfuno'n gysonion `ReactorHost` a bachau `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; dim ond uchafswm un tro ac un alwad i'r cnewyllyn y mae `SendFileHost` yn eu datgan.
- Mae byfferau a reolir yn aros ar y craidd y maent yn perthyn iddo: dim ond bachau adfer gwan (`hio_slab::WeakHookList`) a gofrestrir yn y pwll byffer; mae'r blociau gwirioneddol yn parhau i fod yn eiddo i'r pwll ac yn cael eu hadfer ar y craidd a'u creodd, ac nid yw cysylltiadau segur yn meddiannu byffer darllen.
- Datagramau cysylltiedig: mae `udp_send_connected` / `try_send_connected` yn hepgor y cyfeiriad cyrchfan ac yn defnyddio `send` yn uniongyrchol, gan osgoi `EISCONN` ar socedau cysylltiedig.
- Cachu'r pen arall: mae ymgorffori a `udp_connect` yn cofnodi pen arall soced datagram cysylltiedig, ac yn ei ddefnyddio i wirio'r cyfeiriad cyrchfan wrth anfon, heb alw `getpeername` bob tro; pan fydd y cysylltiad yn methu, mae'n ailddarllen y cnewyllyn, fel mai dim ond y gwir gyflwr y mae'r cach yn ei adlewyrchu.
- Canoli tiwnio datagramau: mae `SockReady` yn cadw cyflwr canfod GSO `UdpAux` Linux; mae `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` a `dont_frag_ok` yn cael eu trosglwyddo i `hio_posix::udp` a `hio_posix::net`, fel bod y ddau gefndir yn cyrraedd yr un casgliad ar gyfer yr un soced.
- Llwybr cyflym darllen rhagdybiol: pan fydd parodrwydd darllen y cnewyllyn ar gyfer pecynnau a dderbyniwyd gan y rheolwr yn dal yn ddilys, ceisir darllen yn gyntaf cyn aros; nid oes angen aros am y digwyddiad cnewyllyn nesaf ar gyfer y data sy'n weddill ar ôl llenwi'r ffenestr gyfan; mae newidiadau diddordeb a wrthodwyd yn dal i adrodd y gwall yn gyntaf.

## Rheoli nodweddion

- Yn wag yn ddiofyn: `ReactorInner` (yn sefyllfa wag pan nad yw'n cynnwys y rhan rhwydwaith)
- `net` (yn galluogi `hio_posix/net`, `hio_buf`, `hio_slab`, `libc` ar yr un pryd): `ReactorHost`, `Sock`, `UnboundSock`, y tabl parodrwydd, anfon a derbyn llif ac opsiynau estynedig
- `tcp` (yn galluogi `net`, `hio_posix/tcp`, `hio_posix/fs` ar yr un pryd): rhwymo/gwrando/cysylltu TCP, derbyn a reolir, anfon a derbyn fectoraidd, `StreamVecHost` a'r fframwaith anfon ffeil `send_file_range`
- `udp` (yn galluogi `net`, `hio_posix/udp` ar yr un pryd): anfon a derbyn datagramau, ffenestr swp, ECN, GSO (Linux; ar macOS gweithrediad gwag cyfatebol), `UdpBatchHost`
- `uds` (yn galluogi `net`, `hio_posix/uds` ar yr un pryd): rhwymo/cysylltu/gwrando parth Unix a throsglwyddo disgrifyddion `SCM_RIGHTS`

Nid yw targedau nad ydynt yn Unix yn cyfieithu unrhyw fodiwlau, ond gall y crate adeiladu'n normal o hyd, gan hwyluso gwirio sleisiau ar draws y gweithle cyfan.

## Trefn ffeiliau

- `src/lib.rs`: trefnu modiwlau a rheoli platfformau.
- `src/host.rs`: contract `ReactorHost` a chyflwr a rennir `ReactorInner`.
- `src/ready.rs`: cach `SockReady` (gan gynnwys cyflwr canfod GSO Linux a chach pen arall datagramau), dadgodio `ReadyEvent` a thabl cenhedlaeth `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, agor/ymgorffori/cau socedau, aros am barodrwydd, pwll byfferau a reolir, a mynediad i'r cach pen arall.
- `src/op.rs`: y cylch ailgeisio parodrwydd a rennir gan bob gweithrediad soced (bit parodrwydd → galwad system → ailgeisio `EINTR` / aros `EAGAIN`).
- `src/send_file.rs`: bach `SendFileHost` a `send_file_range`; mae dilysu ystod ffeil, encilio o'r bit ysgrifennadwy, cronni trosglwyddiadau byr, pennu diwedd ffeil a dosbarthu gwallau i gyd yn cael eu canoli yn y lle hwn.
- `src/tcp.rs`: gweithrediadau llif a bach anfon fectoraidd `StreamVecHost`.
- `src/udp.rs`: tabl swp datagramau, dadgodio ECN, ffenestr GSO, anfon cysylltiedig a bach `UdpBatchHost`.
- `src/uds.rs`: gweithrediadau llif parth Unix.
- `src/net_ext.rs`: opsiynau soced estynedig, gwyliadwriaeth heb fwyta, a datagramau fectoraidd.
- `src/uds_pass.rs`: trosglwyddo disgrifyddion `SCM_RIGHTS`.
- `tests/unit/ready.rs`: profion uned ar y cach parodrwydd a'r tabl slotiau cenhedlaeth; mae `tests/ready.rs`, `tests/udp.rs` a `tests/tcp_vec.rs` yn cwmpasu'r llwybrau cyhoeddus.

## Defnydd a rhyngwynebau

Mae'r enghreifftiau canlynol angen galluogi'r nodwedd `net`:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Agor soced heb ei neilltuo i gylch eto; gellir ei drosglwyddo rhwng traciau i'r craidd targed cyn ei fabwysiadu.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Cylchredwr soced

Mae `UnboundSock` yn cynrychioli disgrifiadur heb ei gofrestru, a all symud rhwng traciau; mae `sock_adopt` yn ei fabwysiadu ar y craidd targed, tra bo `sock_from_std_tcp` a `sock_from_std_udp` yn cymryd drosodd cylchredwyr y llyfrgell safonol. Mae `Sock<H>` yn perthyn i un craidd yn unig; mae `ready` yn dychwelyd ei storfa barod ei hun, ac mae `belongs_to` yn gwirio ei berthynas.

### Tabl parodrwydd

Mae `SockReadyTable` yn defnyddio slotiau segmentol a chodau i gadw cylchredwyr, ac mae `ReadyKey` yn codio allweddi digwyddiadau'r kernel; mae `SockReady` yn storio parodrwydd darllen a ysgrifennu, EOF a bitiau gwall, ac mae'r llwybr poeth yn darllen y cylchredwr yn uniongyrchol heb fenthyg y gyriant.

### Anfon ffeil

Mae angen galluogi nodwedd `tcp`. Mae `send_file_range` yn anfon cyfnod o ffeil i soced lif, gyda galwad kernel unwaith fesul bloc, heb i'r llwythiant fynd trwy ofod y defnyddiwr:

- Rhaid gwirio perthynas y cylchredwr a'i gau cyn unrhyw aros: os nad yw'r cylchredwr yn perthyn i'r cylch hwn neu os yw'r disgrifiadur eisoes wedi'i gau, mae gwall yn cael ei adael yn syth.
- Dim ond socedau lif a dderbynnir; mae cylchredwyr datagramau yn dychwelyd `InvalidInput`.
- Os yw'r hyd yn sero cyn y clam, mae'n dychwelyd `Ok(0)`: mae `sendfile` yn dehongli hyd sero fel anfon i ben y ffeil, felly ni ellir ei roi i'r kernel; felly, os yw'r ystum y tu hwnt i'r terfyn ond mae'r hyd yn sero, ni chaiff gwall ei adael.
- Caiff y hyd ei gyfyngu yn ôl ystod y gweddill y gellir ei gynrychioli gan ystum arwyddogol y kernel; os yw'r ystum y tu hwnt i'r ystod honno, mae gwall yn cael ei adael, ac os yw'r hyd wedi'i gyfyngu yn sero, mae'n dychwelyd `Ok(0)` hefyd.
- Ym mhob tro, gwirir y bit ysgrifennu yn y storfa yn gyntaf; dim ond os nad yw'n barod y gellir aros am barodrwydd ysgrifennu, fel nad yw gwakes ffug yn arwain at alwad kernel a fyddai'n methu o reidrwydd.
- Ym mhob bloc, cyfrifir o `off + wedi'i anfon`, ac ni fydd y hyd yn fwy na `SendFileHost::TRANSFER_MAX`; ar ôl aros pob tro, dadansoddir y disgrifiadur targed eto, ac ni chaiff cylchredwr wedi'i gau roi'r disgrifiadur hynaf i'r kernel.
- Cyfrifir y cynnydd yn y cam hwn yn gyntaf cyn gwirio pen y ffeil: os yw'r galwad yn llwyddiannus ond heb symud ymlaen, mae'n dod i ben yn ôl y maint a anfonwyd.
- Caiff `EINTR` ei ailgeisio'n syth; mae `WouldBlock` yn clirio'r bit ysgrifennu ac yn aros tan y tro nesaf, tra bo gwallau eraill yn cael eu taflu i fyny.
- Mae'r cefn-droed yn darparu dim ond `SendFileHost::TRANSFER_MAX` a `send_file_step`: y cyntaf yw terfyn un darn, ac mae'r llall yn dychwelyd canlyniad y galwad cronfa a nifer y beintiau a symudodd ymlaen; mae intereithiadau signal yn cael eu rhapor yn union fel y maent hefyd, tra bod y dosbarthiad i gyd yn cael ei gwblhau gan y fframwaith.

### Cysylltu â'r cefn-droed

Mae `ReactorHost` yn disgrifio cofrestru, amddiffyniad barodrwdd ysgrifennu, crochennau adfer a strategaeth platfform dim ond; mae `ReactorInner` yn cadw cyflwr cydweithredol a chrochennau adfer gwan. Ar ôl i bob cefn-droed weithredu `ReactorHost`, mae llifiau, datganiadau a gweithrediadau parth Unix yn cael eu cynhyrchu'n unololganol gan y crate hwn.

Mae `tcp_driver_impl!`, `udp_driver_impl!` a `net_driver_impl!` yn cynhyrchu gweithrediadau ailgyfeirio ar gyfer `*Driver`; dim ond maniffestau cyhoeddus, galwadau system platfform a ychydig o grochennau sy'n cael eu cadw gan y cefn-droed. Mae optimeiddio disgrifwyr wrth fabwysiadu yn cael ei bartio i `ReactorHost::tune_adopted`, heb unrhyw newidiadau yn ddiofyn. Mae cytundebau parth Unix a system ffeiliau yn cael eu cynhyrchu gan `uds_driver_impl!` a `hio_fsblock::fs_driver_impl!`.

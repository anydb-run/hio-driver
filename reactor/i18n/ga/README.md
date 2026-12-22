# hio_reactor

Inneall sócmhais a roinneann cúlchliaigh réidhe hio, ábhair ó `epoll` Linux agus `kqueue` macOS: cáifeach réidhe in a gcóras, tábla réidhe ginearáileach, gach oibriú do shruthanna / phacáidí / domhain Unix, agus crotha ar ais do pholach buafair bhinnte.

Tá an tsoicre réidhe, iarraltas ar `EAGAIN`, dhíchódú meiteashonraí mórthimpeall agus loighic iasachta buafairí go hiomlán mar an gcéanna don dá chúlchlis; níl difríocht ach i nglaoigh cláraithe agus ábhar tairimreach aonraí. Nuair a bhíonn an t-inneall lúibhthe i gceann amháin, ní dhéanann na cúlchliaigh ach an timthriall imeachta, na cineálacha lámh uachtaraigh phoiblí agus gairí córais platfóir a choinneáil.

## Príomhghnéithe

- Cáifeach réidhe in a gcóras: tá suíomhanna réidhe achtaigh agus déascraí i ngach sócmhas; léann an cosán teann lámh uachtaracha go díreach, gan tiománaire a iasach ná tábla a bhreithniú; ní choinníonn an timthriall ach suíomhanna lag chun imeachtaí an chnámhchinn a dhéantachtú ina lámh uachtaracha.
- Tábla réidhe ginearáil roinnte: roinntear suíomhanna i mbearnaí de `READY_PER_SEG`, méadaíonn ginearáin agus cuairtear orthu, chun imeachtaí sean a bhaint amach de shuíomhanna athúsáidithe a sheachaint; giorraítear bearnaí saor an chodáin dheireannaigh sa chluas glanaithe, úsáidtear bearnaí folmha láir in áit, ní déascraítear timthriall ghníomhach ag an mhadlár glanaithe.
- Éisc mhonomorfach staiticiúil: ní dhéanann `ReactorHost` ach cláradh, uirlisréidh scríbe, crotha glanaithe agus polasaimh platfóir a achoimre; monomorfaithear cineálacha coiteann amhail `Sock<H>`, `SockReadyTable` ag an am cuimsiúcháin do gach cúlchlis, gan díomharcadh dinimiciúil.
- Gnóthachain chomhspréite: níoscríobhtar sruthanna, pacáidí, domhain Unix, roghanna leathnaithe agus aistríocht tuairiscitheora `SCM_RIGHTS` uathair amháin; ní gá do chúlchlis ach iarratas a dhéanamh ar mhacraí `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`, ginear aistríocht comhsholais ag an am cuimsiúcháin.
- Difríochtaí platfóir comhdhéanta: is é gá-réidh scríbe Linux, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC`, agus an deighilg-shcríobhán buan Darwin, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` a bhaineann le tairimneacha `ReactorHost` agus crotha `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; ní dhíseartaitheann `SendFileHost` ach teorainn aon ghlaoigh agus glaoch cnámhchinn amháin.
- Buafeir bhinnte i dteagmhas le bunú: ní ndíseartaitheann an poll buafair ach crotha lag glanaithe (`hio_slab::WeakHookList`), tá bloic fíor fós sa poll agus ghlactar sa chúinne a chruthaigh; ní ghlacann ceangal laisteach buafair léite.
- Pacáidí ceangailte: déanann `udp_send_connected` / `try_send_connected` cur síos ar chéim ar áit sprioc, ar `send` go díreach, chun `EISCONN` ar shócmhais ceangailte a sheachaint.
- Cáifeach partrí: tacaíonn ucht agus `udp_connect` partrí sócmhais phacáid ceangailte, é a úsáid chun an seoladh sprioc a bhailíochtaí ag an am seolta, níl `getpeername` á ghlaoch a thuas; ar theip ceangail, léigh an cnámhchinn arís, ní léiríonn an cáifeach ach stádas réidh.
- Laistean deighilte pacáidí: stóráiltear stádas tionsála GSO `UdpAux` Linux i `SockReady`; cuirimid `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` agus `dont_frag_ok` i `hio_posix::udp` agus `hio_posix::net`, taighde comhoiriúnach ón dá chúlchlis don tsoicmhas céanna.
- Cosán tapa léite speisialta: déanann faoi láimh léite iarracht a dhéanamh ar an léamh sula gcuirtear an stad, nuair atá an réidheacht léite an chnámhchinn atá sa cháifeach fós bailí; ní gá don bhíonadh a fhágann léamh fuinneog iomlán fanacht le himeacht an chnámhchinn eile; fágann athrú ábharaithe diúltaithe earráid a thuairisciú go dtuas ar dtús.

## Gát gine

- Réamhgháthan: `ReactorInner` (stádat folmha nuair nach gcuimsíonn sé cuid an eangail)
- `net` (ag glacadh isteach `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, tábla réidheachta, i/o sruth agus roghanna leathnaithe
- `tcp` (ag glacadh isteach `net`, `hio_posix/tcp`, `hio_posix/fs`): ceangal / luras / nasc TCP, faoi láimh léite, i/o scaipthe, `StreamVecHost` agus cnámhchinn chomhad seolta `send_file_range`
- `udp`（a chuardaíonn `net` agus `hio_posix/udp` freisin）: sealáid agus glacadh pacéadacha, fuinneog bhraiséil, ECN, GSO (Linux; feidhm ríthréitithe coibhéiseach ar macOS), `UdpBatchHost`
- `uds`（a chuardaíonn `net` agus `hio_posix/uds` freisin）: ceangal/reitine/claiste ar dháileadh Unix agus aistear tuirlíní `SCM_RIGHTS`

Ní dhírítear aon mhodúl ar spriocphointí neamh-Unix, ach féadtar an crate a thógáil go normál, le haghaidh seiceáil chéimniúil ar an spás-oibre iomlán.

## Suíomh comhaid

- `src/lib.rs`: eagraíocht mhodúl agus gateáil de réir plaforaim.
- `src/host.rs`: conradh `ReactorHost` agus staid cho-roinnte `ReactorInner`.
- `src/ready.rs`: glactha `SockReady` (i gceann staid scrúdaíochta GSO Linux agus glactha comhpháirtí pacéadacha), dhíchríochtú `ReadyEvent` agus tábla glúine `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, oscailt/gabháil/dúnadh comhsheoltóra, fanacht as réidhacht agus iarnán bhufair bheartaithe, rochtain ar ghlactha comhpháirtí.
- `src/op.rs`: ciorcal athchúrsáil réidhachta a roinneann gach oibríocht chomhsheoltóra (bit réidhachta → glaoch córais → athchúrsáil `EINTR` / fanacht `EAGAIN`).
- `src/send_file.rs`: An t-ancraí `SendFileHost` agus `send_file_range`; fíorú réimsí comhaid, cúlaíocht na mbití scríofa, carnadh aistrithe gearra, sainiú deireadh an chomhaid agus rangú earráidí—gach rud comhchruite anseo.
- Oibríochtaí srutha agus an t-ancraí seolta hashaithe `StreamVecHost`.
- Tábla báiste dátaighreama, díchódú ECN, fuinneog GSO, seoladh ceangailte agus an t-ancraí `UdpBatchHost`.
- Oibríochtaí srutha réimse Unix.
- `src/net_ext.rs`: Roghanna socaid leathnaithe, féachaint gan tomhaltas agus dátaighreama hashaithe.
- `src/uds_pass.rs`: Seoladh tuairisceoirí `SCM_RIGHTS`.
- Tástálacha aonaid ar an gcaisearbhán réidhe agus ar an tábla sliotán ghlúine; clúdaíonn `tests/ready.rs`, `tests/udp.rs` agus `tests/tcp_vec.rs` na bealaí poiblí.

## Úsáid agus comhéadain

Caithfear an gné `net` a chumasú le haghaidh na samplaí seo a leanas:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Oscail socket nach bhfuil ceangailte le timthriall fós; is féidir é a aistriú trasna snáithíní chuig croí sprioc agus é a ghlacadh ansin.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Láimhseálacha socket

Cuirtear `UnboundSock` in iúl do dhíscríbhneoireacht nach bhfuil cláraithe fós, agus is féidir í a aistriú trasna snáithíní; glacann `sock_adopt` í ar an gcroí sprioc, agus glacann `sock_from_std_tcp` agus `sock_from_std_udp` láimhseálacha an tsealaigh chaighdeánaigh ar a dtéarmaí. Ní bhaineann `Sock<H>` ach le croí amháin; tugann `ready` ar ais an t-uisc réidheachta atá lena, agus seiceálann `belongs_to` an ceangal.

### Tábla réidheachta

Coinníonn `SockReadyTable` láimhseálacha i sliotáin roinnte agus le heochracha; códaíonn `ReadyKey` eochracha teagmhas an chroíleagain; stóráiltear in `SockReady` bearta réidheachta léite agus scríofa, EOF agus earráideanna. Léitear an láimhseáil go díreach ar an gconair théarmach, gan an tiománaí a iasachtú.

### Comhad a sheoladh

Ní mór an gné `tcp` a chumasú. Seolann `send_file_range` réigiún comhaid isteach i socket sruthaithe; glaoch croíleagain amháin in aghaidh an bhloic, agus ní théann an lucht tríd an spás úsáideora:

- Tagann seiceáil cheangail an láimhseála agus a dhúnadh sula ndéantar aon fhánú: má bhaineann an láimhseáil leis an timthriall seo nach bhfuil, nó má tá an díscríbhneoireacht dúnta cheana, tugtar earráid ar ais láithreach.
- Ní ghlactar ach le sockets sruthaithe; tugtar `InvalidInput` ar ais do láimhseáil datagram.
- Má tá an fad nialasach, tugtar `Ok(0)` ar ais sula ndéantar an ghabháil: léiríonn `sendfile` fad nialasach mar sheoladh go deireadh an chomhaid, agus ní féidir é a thabhairt don chroíleagan; dá bhrí sin, ní thugtar earráid ar ais fiú má tá an t-imeall thar theorainn ach má tá an fad nialasach.
- Glactar leis an bhfad de réir an raoin iomaigh atá fós indéanta don imbhéal comharthaite ag an gcroíleagan; má tá an t-imeall thar an raon sin, tugtar earráid ar ais. Má éiríonn sé nialasach tar éis an ghabhála, tugtar `Ok(0)` ar ais freisin.
- Saothraítear gach babhta trí sheiceáil ar dtús an bhfuil an beart scríofa ar fáil sa t-uisc; mura bhfuil sé réidh, fanfar go dtí go mbeidh sé réidh le haghaidh scríbhneoireachta. Ní thabharfaidh dúisigh bhréagacha glaoch croíleagain a bheadh ciontaite chun teip.
- Ríomhtar gach bloc ó `off + an méid a seoladh cheana`, agus ní sháraíonn a fhad `SendFileHost::TRANSFER_MAX`; tar éis gach fánú, déantar an díscríbhneoireacht sprioc a pharsáil arís, agus ní thugtar díscríbhneoireacht shaorga don chroíleagan má tá an láimhseáil dúnta cheana.
- Cuirtear an mé
- Ath-triailear `EINTR` go díreach, glanann `WouldBlock` an giotán in-scríofa agus páirceálann sé go dtí an chéad timthriall eile, agus caitear na hearráidí eile suas.
- Ní sholáthraíonn an cúlroinn ach `SendFileHost::TRANSFER_MAX` agus `send_file_step`: is é an chéad cheann an uasteorainn blóic; filleann an dara ceann toradh ghlao na heithne agus líon na mbeart a chuir sé chun cinn; tuairiscítear cur isteach comharthaí beacht mar atá siad freisin, agus déanann an creat an t-aicmiú go haonchineálach.

### Comhtháthú cúlroinne

Ní chuireann `ReactorHost` síos ach ar chlárú, ar armáil um réidhscrìobh, ar chrúcaí athghabhála agus ar pholasaí ardáin; stórálann `ReactorInner` staid chomhroinnte agus crúca athghabhála lag. Tar éis do gach cúlroinn `ReactorHost` a chur i bhfeidhm, gintear oibríochtaí sruthanna, dathagraf agus fearann Unix go monaiteach ag an crate seo.

Gineann `tcp_driver_impl!`, `udp_driver_impl!` agus `net_driver_impl!` cur i bhfeidhm traschurtha do `*Driver`, agus ní choinníonn an cúlroinn ach láimhseálacha poiblí, glaonna córais ardáin agus roinnt crúcaí; is faoi `ReactorHost::tune_adopted` a bhíonn tiúnú tuairisceoirí agus iad á nglacadh, agus ní dhéanann sé aon athrú de réir réamhshocraithe. Gintear conradh fearann Unix agus an chórais comhad ag `uds_driver_impl!` agus `hio_fsblock::fs_driver_impl!`.

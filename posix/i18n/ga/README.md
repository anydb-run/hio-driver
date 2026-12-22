# hio_posix

Bonn poiblik POSIX do réthaíon hio, ag glacadh cumais ginearálta Unix a roinneann cúlraí Linux agus macOS: athshamhail glaoch córais, seoltaí agus roghanna suicead, suicead an ranga Unix, glaoch córais chomhais agus máipiú comharthaí. Soláthraíonn [hio_linux_sys](https://docs.rs/hio_linux_sys) aidigh toipeolaíocht, inneall comharthaí, scanáil mheáchain eolra, úpáráid próisis agus guthú faile; fanann na codanna iompairtha de mhapáil cuimhne roinnte agus codú timpeallachta próisis inláimhe anseo; soláthraíonn [hio_fsblock](https://docs.rs/hio_fsblock) paicín faile blocálta agus conradh ginearálta faile.

Tá lúibeachtaí ábhairthe difriúil ag dhá chúlra córais, ach tá na glaoch córais bhunúsacha beagnach comhionann. Cuirtear an cód seo i gceann áitt amháin; ní choinníonn na cúlraí ach a meicníc chríochnaithe féin, agus sainhrinn na ndifríochtaí oibreála coigil a shlochtar go lárnach le heangaile `cfg`.

## Príghnéisí

- Codú suicead seolta amháin: tacaíonn `SockAddrBuf` le seoltaí fad seasta Linux agus réamhfhhréamh `sin_len` Darwin araon, agus bind, connect, accept agus ceist a ainmneacha ina roinnt acu.
- Aistear a mhapáil chomhionann ar an ngnáthán Unix: láimhseáil `SockAddrUn`, `bind_fd`, `reclaim_stale` go comhshuntasach slíonna comhaid, spás ainmnaithe abstract Linux, agus anailís ar socaití fágtha.
- Máipiú comharthaí comhionann: níl ach leagan amháin de chonbharsa idir uimhreacha comharthaí POSIX agus `SignalKind`. Iompraíonn hio_linux_sys láimhneoir `sigaction` Linux, sloc ceannairí cúplála agus an cláradh próisis-leibhéil; coinníonn `kqueue` macOS a chuid meicníc suiteála agus seolta amach.
- Cuimhne roinnte iompairtha: láimhsíonn `PosixShm` go comhionann mhapáil `MAP_SHARED`, seiceáil fad earráid chúlaithe, ghabháil agus scaipeadh saighnéar; fearr an modh cruthaithe le gach cúlra.
- Bonn próisis inláimhe: déanann `encode_env_pair` / `build_envp` codú timpeallachta sula dtíonn `fork` nó `posix_spawn`; soláthraíonn `proc_kill` comharthaí caighdeánacha go hiomlán.
- Cládán roghann laigh: úsáideann `AuxList` `WeakHookList` ó [hio_slab](https://docs.rs/hio_slab) chun roghanna laigh a stóráil; gach turas, uasgreamaítear roghanna beo go `Rc` agus cuirtear iad le tairgtheoir; ríonn gáilitheoirí tar éis don asúr críochnú, ceadaíonn siad ath-ionsábháil, agus gearrtaar roghanna básaithe san aimsirm dréim anair aonair.

## Gheataí gniomha

- Gnéithe folma bunoscionn: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, roghanna socaití iomaithe, `configure_fd`, `apply_sock_cfg`, `iov_dst`; cainníocht beo, linger, bailc, TTL, meaiscchríoch, `sock_fionread`, teorainneacha bachainn agus tacaíocht sonraí cúnta ar `net_ext`
- `tcp` (comh-cheadaíonn `net`): `connect_in_progress` / `take_sock_error` (roinnte le `uds`)
- `udp` (comh-cheadaíonn `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; ar Linux, tá `UdpAux`, `set_gro` agus staid `GSO_OFF` / `GSO_STUCK` ann freisin
- `uds` (comh-cheadaíonn `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` i `uds_pass` (tá `MAX_PASS_FD` sainithe i gconradh `hio_trait`) agus eangú agus dhíchódú teachtairí rialaithe `SCM_RIGHTS` agus tacaíocht bailíochta; cuireann `extract_pass_fd_into` léarscáilí go díreach le liosta an tairgheora gan `Vec` séasúil a úsáid
- `fs`: tacaíocht dhéanach/sioncrona/pre-allocation/ghinnteoireacht/réimse-luc/nódhúil POSIX
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Ní dhéanann spriocanna neamh-Unix aon mhoduil a chompáil; is féidir an crate a thógáil go réidh, chun seiceáil ghearrán a dhéanamh ar an oileán oibre ar fad.

## Eagraíocht comhaid

- `src/lib.rs`: eagraíocht moduile agus gheataí gniomha.
- `src/err.rs`: ghabháil earráide, athshamhail chomhartha briseadh agus tógáil paraiméadar neamhbhailí.
- `src/aux.rs`: cláradh húc cúnta críochnaithe `AuxList` (ar bhonn `hio_slab::WeakHookList`) agus gaireacht liosta cúplála.
- `src/guard.rs`: cúnamh ar shaighnéar am `check_raw_fd` agus `set_cloexec`.
- `src/net.rs`: seoltaí socaití, anailís ar ainmneacha, roghanna iomaithe, cur i bhfeidhm cumraíochta agus grádú méid seolta/faighthe.
- `src/net_ext.rs`: cainníocht beo, linger, bailc, TTL, meaiscchríoch, `sock_fionread`, teorainneacha bachainn agus dhíchódú sonraí cúnta.
- `src/udp.rs`: staid anailíse GSO/GRO do phacáid sonraí Linux `UdpAux` agus `set_gro`.
- `src/uds.rs`: seoltaí suicead ranga Unix, oscailt, ceangal agus gaireacht comhaid fhágtha.
- `src/uds_pass.rs`: cistiú léarscáilí `SCM_RIGHTS`, buaf rialaithe `CmsgPassBuf`, bailíocht agus tacaíocht chódú/dhíchódú teachtairí rialaithe.
- `src/fs.rs`: cúnamh glaoch córais chomhais agus eolra POSIX.
- `src/signal.rs`: máipiú uimhreacha comharthaí POSIX agus aicmeanna comharthaí, le haghaidh úsáid a dhéanamh ag gach cúlra agus hio_linux_sys.
- `src/shm.rs`: mhapáil `MAP_SHARED` agus ghabháil saighnéar cuimhne roinnte.
- `src/proc.rs`: codú timpeallachta próisis inláimhe agus seoladh comharthaí.
- `src/tty.rs`: anailís ar fhaisnéis teirminéil agus cosaint mhodh amháin.

## Úsáid agus comhéagrú

Caithfear an gné `net` a chur chun cinn don shampla seo a leanas:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Codú amháin ar sheoltaí IPv4 agus IPv6; bind, connect, accept ar an bhfhuaimh chéanna.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Nuair a bhriseann comhartha glaoch córais, déantar aigh; aon earráid eile a fhill ar an oiread.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Díbháil saighnéar inbhéanaithe, chun -1 a sheachaint i dtreo an choigil.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Seoltaí suicead

Glanann `SockAddrBuf` seoltaí seasmhacha Linux agus réidh `sin_len` Darwin ag an am céanna; cuanann `from_addr`, `as_ptr`, `addr_len` agus `to_addr` bind, connect, accept agus anailís ar ainmneacha. Sainítear stóráil seoltaí de réir fiartha: sgríobhann `from_addr` athrúghabháil ghlan amháin, léann `to_addr` réidh scríofa de réir faid amháin, ní ghlanann slí sheolta níos déanaí cúl an stórála.

### Cumraíocht socaití

Soláthraíonn an mhodúl `net` gnáthfhheidhmeanna chódú seoltaí agus roghanna iomaithe; déanann `net_ext` cainníocht beo, linger, bailc, TTL, meaiscchríoch IPv4, `sock_fionread` agus `sock_peer` os a cion. Cuirtear `SockCfg` i bhfeidhm ar léarscáil le `apply_sock_cfg`, déanann `connect_in_progress` agus `take_sock_error` cumann asionchrónach; nuair a bhíonn `udp` cinnithe, tá `set_sock_tos` / `set_sock_ttl` ann freisin, a sgríobhann réimse IPv4 nó IPv6 de réir teaghlach seoltaí.

### Dhíghníomhú pacáid sonraí

Cuimhneach `UdpAux` staid anailíse `UDP_SEGMENT` do gach socait phacáid sonraí Linux: ciallaíonn `GSO_OFF` gur díbhraon an croí nó gur dhún sé, ciallaíonn `GSO_STUCK` gur theip ar athrú neodrach agus go n-ionsálfhaidh an croí de réir faid anailíse ó shin; measar an dá staid díbhraonthe, agus faightear 1 agus `GSO_PROBE_SEG` ó `gso_max_seg` araon. Oscailtear/duanann `set_gro` comhcheangal taobh faighthe, nuair nach ndéanann an croí an rogha chomhlán, coinnítear an mbaríochta bhunaidh.

### Athshamhail glaoch córais

Déanann `retry_eintr` an cluaine a athrith nuair a fhilltear `EINTR`; láimhsíonn `retry_eintr_size` glaoch córais a fhill `isize`; filltear aon earráid eile láithreach mar `IoError`; úsáidtear `interrupted` agus `would_block` chun an difríocht idir athshamhail agus ábhairt a dhéanamh soiléir.

### Cúnamh saighnéar

Díbháil `check_raw_fd` saighnéar inbhéanaithe sula seoltar chuig an gcoigil; cuireann `set_cloexec` ar an saighnéar comhartha go scaoileann sé ar dhúnadh.

### Cistiú léarscáilí

Greamaíonn an mhodúl `uds_pass` chistiú léarscáilí `SCM_RIGHTS`: soláthraíonn `CmsgPassBuf` buaf rialaithe ciorcalcomhchruite, iasachtaíonn gach teachtaireacht níos mó ná `MAX_PASS_FD` léarscáil de réir chonrada. Bailíonn `validate_send_pass` agus `validate_recv_pass` faid ísle, liosta lámhán agus cumas faighthe sular dul isteach i nglaoch córais; sgríobhann `fill_pass_cmsg` teachtaireachta `SCM_RIGHTS` isteach i `CmsgPassBuf` gan seiceáil teorantach eile a dhéanamh; táirgeann `extract_pass_fd_li` léarscáilí agus cuireann aicme `FD_CLOEXEC` ar platfóirm neamh-Linux, agus nuair a bhuaileann `MSG_CTRUNC` gearrtha nó cealaí asionchrónach (`close_pass_fd_li`), dúntar léarscáilí suite san spás O(1) gan aon achainn ar an gcumhrán.

### Cláradh húc lag

`AuxList` cláraíonn sliotán fholmaithe le `Weak<dyn AuxDrain>`; cuireann `register` é leis, ardaitheann `take_live` an sliotán beo, cuireann `give_back` ar ais é, baineann `reclaim_idle` na heilimintí marbh de réir na tola, úsáideann `has_idle_capacity` an timthriall imeachta chun a chinneadh an gá é a fholmú, agus riteann `wake_li` an t-aisghairp tar éis don fhostú críochnú.

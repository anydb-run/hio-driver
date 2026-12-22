# hio_posix

Msingi wa pamoja wa POSIX wa runtime ya hio, unaoandaa uwezo wa kawaida wa Unix kati ya backend za Linux na macOS: kujaribu tena maagizo ya mfumo, mabano na chaguo za soketi, soketi za eneo la Unix, maagizo ya mfumo wa faili na ramani ya ishara. Utambuzi wa topolojia wa Linux peke yake, injini ya ishara, uchunguzi wa directory nyingi kwa mkusanyiko, kuzaliwa kwa mchakato na usikilizi wa faili hutolewa na [hio_linux_sys](https://docs.rs/hio_linux_sys); sehemu zinazoweza kutumika mahali pamoja za ramani ya kumbukumbu ya pamoja na unakataji wa mazingira ya mchakato wa mtoto zimesherekea hapa; pwani ya faili zinazostahimili na mkataba wa jumla wa faili hutolewa na [hio_fsblock](https://docs.rs/hio_fsblock).

Mzunguko wa utayari wa backend mbili za mfumo si sawa, lakini maagizo ya mfumo ya msingi ni karibu sawa. Weka msimbo huu mahali pamoja, kila backend inaashiria tu mwendo wake wa kumaliza; tofauti za ulinganisho na kernel huonyeshwa kwa pamoja kwa tawi la `cfg`.

## Sifa za Msingi

- Unakataji mmoja wa mabano ya soketi: `SockAddrBuf` inaruhusu pamoja mabano ya urefu thabiti ya Linux na utangi wa `sin_len` wa Darwin; bind, connect, accept na utafutaji jina hutumika pamoja.
- Kuondoa nakala zilizopindika za soketi za eneo la Unix: `SockAddrUn`, `bind_fd` na `reclaim_stale` zinatibu kwa pamoja njia za faili, nafasi ya majina ya kibinafsi ya Linux na utambuzi wa soketi zilizobaki.
- Uwasilishaji wa ishara unaofanana: mabadiliko kati ya namba za ishara za POSIX na `SignalKind` huumaliwa mara moja tu. Kiendeshaji cha `sigaction` cha Linux, nafasi za kielelezi za kusegesha na rejistari ya mchakato huendeshwa na hio_linux_sys; `kqueue` ya macOS inahifadhi mwendo wake wa kubuni na kuletuma.
- Kumbukumbu ya pamoja inayoweza kutumika mahali pamoja: `PosixShm` hushughulikia kwa pamoja ramani ya `MAP_SHARED`, ukaguzi wa urefu wa kitu cha msingi, ukusanyaji na kutolewa kwa kielelezi; njia ya kubuni bado hutolewa na kila backend.
- Msingi wa mchakato wa mtoto: `encode_env_pair` / `build_envp` hufunga unakataji wa mazingira kabla ya fork au `posix_spawn`; `proc_kill` hutuma ishara ya kawaida kwa pamoja.
- Orodha ya usajili wa hook dhaifu: `AuxList` hutumia `WeakHookList` ya [hio_slab](https://docs.rs/hio_slab) kuhifadhi hook dhaifu; kila mzunguko hook zilizobaki hubadilishwa kuwa `Rc` na kuzalishwa kwa mpiga; callback hutekelezwa baada ya kukopa kukoma, mzunguko unaweza kuingiwa tena, na hook zilizokufa huondolewa pamoja na ukarabati mmoja.

## Udhibiti wa Sifa

- Sifa zisizo na thamani chaguo-msingi: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, chaguo za soketi za nambari, `configure_fd`, `apply_sock_cfg`, `iov_dst`; `net_ext` inahusu alive, linger, broadcast, TTL, multicast, `sock_fionread`, kikomo cha jumla na msaada wa data ya ziada
- `tcp` (ikiwa na kuwasha `net`): `connect_in_progress` / `take_sock_error` (hugawana na `uds`)
- `udp` (ikiwa na kuwasha `net`): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux pia ina `UdpAux`, `set_gro` na hali za `GSO_OFF` / `GSO_STUCK`
- `uds` (ikiwa na kuwasha `net`): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` ya `uds_pass` (kikomo cha `MAX_PASS_FD` kimefafanuliwa katika mkataba wa `hio_trait`), pamoja na msaada wa kuandika, kusoma na kuthibitisha ujumbe wa udhibiti wa `SCM_RIGHTS`; `extract_pass_fd_into` huongeza moja kwa moja katika orodha ya vifaa vya mpiga, bila kutumia `Vec` ya muda
- `fs`: msaada wa POSIX kwa kufungua, kusawazisha, kupanga mapema, kupendekeza, kuandamiza mipaka na viungo
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Mabukuko yasiyo ya Unix haitengenezi moduli yoyote; crate bado hujengwa kwa kawaida, inayoruhusu ukaguzi wa vipu vya eneo zote la kazi.

## Ushikiliaji wa Faili

- `src/lib.rs`: usanifishaji wa moduli na udhibiti wa sifa.
- `src/err.rs`: umeuzi wa makosa, kujaribu tena kwa kati-kati cha ishara na uundaji wa parameters isiyo sawa.
- `src/aux.rs`: rejistari ya kichujio cha kumaliza kwa msaada `AuxList` (msingi ni `hio_slab::WeakHookList`) na marejesheo ya orodha ya kusegesha.
- `src/guard.rs`: msaada wa kielelezi asilia `check_raw_fd` na `set_cloexec`.
- `src/net.rs`: anwani za soketi, utafutaji wa majina, chaguo za nambari, matumizi ya usanidi na ugawaji wa ukubwa wa kutuma na kupokea.
- `src/net_ext.rs`: alive, linger, broadcast, TTL, multicast, `sock_fionread`, kikomo cha jumla na utafsiri wa data ya ziada.
- `src/udp.rs`: hali ya utambuzi wa GSO/GRO ya datagramu za Linux, `UdpAux` na `set_gro`.
- `src/uds.rs`: mabano ya soketi za eneo la Unix, kufungua, kuunganisha na marejesheo ya faili zilizobaki.
- `src/uds_pass.rs`: uhamishaji wa vifaa kupitia `SCM_RIGHTS`, kumbukumbu ya udhibiti ya `CmsgPassBuf`, msaada wa kuthibitisha na kuandika/kusoma ujumbe wa udhibiti.
- `src/fs.rs`: msaada wa maagizo ya mfumo ya faili na directory za POSIX.
- `src/signal.rs`: ramani ya namba za ishara za POSIX na aina ya ishara, kwa pamoja na backend zote na hio_linux_sys.
- `src/shm.rs`: ramani ya `MAP_SHARED` na ukusanyaji wa kielelezi za kumbukumbu ya pamoja.
- `src/proc.rs`: unakataji wa mazingira ya mchakato wa mtoto na utoaji wa ishara.
- `src/tty.rs`: utafutaji wa taarifa za terminal na ulinzi wa hali ya awali.

## Matumizi na Kiingilio

Mifano zifuatazo huhitaji sifa ya `net` kuwashwa:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Unakataji mmoja wa mabano ya IPv4 na IPv6; bind, connect, accept hutumia buffer moja.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Maagizo ya mfumo yanapotwa na ishara hupitishwa tena; makosa mengine hurejea kama yaliyo.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Kukataa kielelezi ambayo imefungwa, kuepesha kutoa -1 kwa kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Mabano ya Soketi

`SockAddrBuf` hupata kwa wakati mmoja anwani za ukubwa thabiti za Linux na kiambishi cha `sin_len` cha Darwin; `from_addr`, `as_ptr`, `addr_len` na `to_addr` hufunika bind, connect, accept na utafutaji wa majina. Uhifadhi wa anwani huanzishwa kadiri inavyohitajika: `from_addr` huandika tu aina inayofanya kazi, `to_addr` husoma tu kiambishi kilichoandikwa kulingana na urefu; njia ya kutuma haifuti tena sehemu ya nyuma ya kumbukumbu.

### Kuboresha soketi

Moduli ya `net` hutoa vitendaji vya msingi vya kuandika anwani na chaguo za nambari; `net_ext` hutekeleza juu yake alive, linger, broadcast, TTL, multicast ya IPv4, `sock_fionread` na `sock_peer`. `apply_sock_cfg` huweka `SockCfg` kwenye kifaa; `connect_in_progress` na `take_sock_error` hutibu uunganishaji usio wa wakati mmoja; baada ya kuwasha `udp`, pia kuna `set_sock_tos` / `set_sock_ttl`, ambazo huandika viwango vya IPv4 au IPv6 kulingana na familia ya anwani.

### Kupunguza mzigo wa datagramu

`UdpAux` hifadhi hali ya utambuzi wa `UDP_SEGMENT` ya kila soketi ya datagramu ya Linux: `GSO_OFF` inamaanisha kwamba kernel imekataa au imezimwa, `GSO_STUCK` inamaanisha kwamba kurekebisha hali ya kati kumeshindwa na kernel itagawanya kuanzia sasa kwa kurejelea urefu wa sehemu iliyotambuliwa; hali zote mbili huchukuliwa kuwa zimezuiwa, `gso_max_seg` hurejesha 1 na `GSO_PROBE_SEG` mtawalia. `set_gro` hawasha au kuzima ulinganishaji upande wa kupokea; kernel isipotekeleza chaguo hili, tabia ya awali hubaki.

### Kujaribu Tena Maagizo ya Mfumo

`retry_eintr` hurejesha kufungua kifungo wakati `EINTR` inarudishwa; `retry_eintr_size` hushughulikia maagizo ya mfumo yanayorudisha `isize`; makosa mengine hurudishwa mara moja kama `IoError`; `interrupted` na `would_block` hutumika kutambua tofauti kati ya kupitisha tena na kutayari.

### Msaada wa Kielelezi

`check_raw_fd` hukataa kielelezi ambayo imefungwa kabla ya kuitolewa kwa kernel; `set_cloexec` hualamini kielelezi kama kufungwa kwa kutolewa.

### Uhamishaji wa vifaa

Moduli ya `uds_pass` hufungashia uhamishaji wa vifaa kupitia `SCM_RIGHTS`: `CmsgPassBuf` hutoa kumbukumbu ya udhibiti iliyoendelezwa kwa maneno, na ujumbe mmoja unaweza kubeba vifaa vingi kiasi cha `MAX_PASS_FD` kilichowekwa katika mkataba. `validate_send_pass` na `validate_recv_pass` huthibitisha urefu wa mzigo, orodha ya vifaa na uwezo wa kupokea kabla ya kuingia kwenye wito wa mfumo; `fill_pass_cmsg` huandika ujumbe wa `SCM_RIGHTS` katika `CmsgPassBuf` bila kufanya ukaguzi mwingine wa mipaka; `extract_pass_fd_li` huchukua vifaa na, kwenye majukwaa yasiyo ya Linux, huweka alama ya `FD_CLOEXEC`; ikiwa kuna kukatwa kwa `MSG_CTRUNC` au kughairiwa kwa njia isiyo ya wakati mmoja (`close_pass_fd_li`), hufunga vifaa vilivyowekwa kwa nafasi ya O(1) na bila kutumia heap.

### Rejistari ya Kichujio Kuu

`AuxList` inatumia `Weak<dyn AuxDrain>` kurekodi mikanda ya kutosha, `register` huiongeza, `take_live` huinua kiwango cha mikanda inayobaki hai, `give_back` huirudisha, `reclaim_idle` hupunguza vipengele vilivyokufa kulingana na uwezo, `has_idle_capacity` hukuruhusu mzunguko wa matukio kuamua kama kuna haja ya kutosha, na `wake_li` hutekeleza kauli ya kurudisha baada ya kukopa kukamilika.

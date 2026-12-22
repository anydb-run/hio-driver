# hio_reactor

Inji ya soketi inayoshirikiwa na backend za utayari za hio, inayotumiwa upya na Linux `epoll` na macOS `kqueue`: kashfili ya utayari wa kiini kimoja, jedwali la utayari la uzimu, operesheni zote za mtiririko / datagramu / eneo la Unix, na mikuta ya marejeo ya tanki ya buferi iliyodhibitiwa.

Kungoja kwa utayari, marejeo ya `EAGAIN`, usogeaji wa mabati kwa jumla na mantiki ya mkoponi ya buferi ni sawa kabisa kati ya backend mbili; tofauti iko tu katika vitivio vya kusakisha na kadi chache za mbinu. Baada ya inji kuingiziwa mahali pamoja, backend huzuia mzunguko wa matukio, aina za vichwa vya msimamo na vitivio vya mfumo wa eneo.

## Sifa za msingi

- Kashfili ya utayari wa kiini kimoja: kila soketi ina alama za utayari zilizokashifiliwa na mchanganyiko wake; njia ya haraka inasoma moja moja kichwa, haina kukopa draiva wala kuangalia jedwali; mzunguko huhifadhi tu maeneo dhaifu yaliyorudisha matukio ya eneo kuwa vichwa.
- Jedwali la utayari la uzimu la sehemu: maeneo yanapatikana kwa sehemu kwa `READY_PER_SEG`, uzimu unapanuka na kuzunguka, kuzuia matukio ya kale kutumia maeneo yaliyorejeshwa; sehemu ya mwisho iliyo tupu hupunguzwa kwenye mzunguko wa uokoshaji, sehemu za kati tupu hutumiwa mahali pamoja, na mzunguko ulio hai hauwezi kuawishwa na tayari ya uokoshaji.
- Uingizaji wa umati mmoja wa kimuundo: `ReactorHost` inaeleza tu kusakisha, kuandaa utayari wa kuandika, mikuta ya uokoshaji na mbinu ya eneo; aina zinazoshirikiwa kama `Sock<H>`, `SockReadyTable` zinatumiwa kwa umati mmoja kwa kila backend wakati wa kutumia, bila usambazaji wa utendaji.
- Utekelezaji mmoja wa protokoli: mtiririko, datagramu, eneo la Unix, chaguzi za ziada na kupitisha `SCM_RIGHTS` wataevisi wanandika mara moja tu; backend inahitaji tu kutaja `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` makro; ushikilizaji wa mkataba hufungwa wakati wa kutumia.
- Tofauti za eneo zinasimamiwa ndani: utayari wa kuandika wa Linux kwa mahitaji, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC`, na vichujaji viwili vya kudumu vya Darwin, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` zote zinajikita katika kadi za `ReactorHost` na mikuta ya `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` inanujia tu kikomo cha mara moja na kitivio kimoja cha eneo.
- Bufa za imani zinasalia kwenye kiini chao: tanki ya buferi inasajili tu mikuta ya uokoshaji dhaifu (`hio_slab::WeakHookList`); sehemu halisi bado zinaokaliwa na tanki na kuokolewa kwenye kiini ambacho zilitengenezwa; mwingila wa tupu haishi buferi ya kusoma.
- Datagramu zenye muingiliano: `udp_send_connected` / `try_send_connected` zihusuu anwani ya lengo, zinaenda moja moja kwenye `send`, kuzuia `EISCONN` kwenye soketi iliyofungwa.
- Kashfili ya upande mwingine: kufugua na `udp_connect` zinarekodi upande mwingine wa soketi za datagramu zenye muingiliano; wakati wa kutuma hutumiwa kuthibitisha anwani ya lengo, `getpeername` haitumii mara kwa mara; ikiwa muingiliano haukafaulu, eneo linasomwa upya, kashfili inashereheka hali halisi tu.
- Usawazishaji wa datagramu unashikiliwa mahali pamoja: `SockReady` linahifadhi hali ya kutambua GSO ya Linux `UdpAux`; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` na `dont_frag_ok` hupitiwa kwa `hio_posix::udp` na `hio_posix::net`; backend mbili zinapata hitimisho lolote kwa soketi ileile.
- Njia ya haraka ya kusoma kwa mtihani: kupokea kwa imani, baada ya kufungua kwenye buferi inapoendelea kuwa na utayari wa kusoma wa eneo, husogeza kusoma kwanza kabla ya kukaa; data iliyobaki baada ya kusoma dirisho lote haihitaji kungoja tukio la eneo; marekebi ya kufichuliwa yaliyokataliwa bado yatafunuliwa kwanza kama makosa.

## Ukaguzi wa sifa

- Utukufu utukufu: `ReactorInner` (haina sehemu ya mtandao ni hali tupu)
- `net` (huanzisha `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, jedwali la utayari, kusoma/kutuma kwa mtiririko na chaguzi za ziada
- `tcp` (huanzisha `net`, `hio_posix/tcp`, `hio_posix/fs`): kuunda/kusikiliza/kufungua TCP, kupokea kwa imani, kutuma kwa sehemu, `StreamVecHost` na kizazi cha kutuma faili `send_file_range`
- `udp` (huanzisha `net`, `hio_posix/udp`): kusoma/kutuma datagramu, dirisho la jumla, ECN, GSO (Linux; macOS ni shughuli tupu ya kulingana), `UdpBatchHost`
- `uds` (huanzisha `net`, `hio_posix/uds`): kuunda/kufungua/kusikiliza eneo la Unix na kupitisha `SCM_RIGHTS` wataevisi

Vilele visivyo Unix havikuzi moduli yoyote; kitu cha crate kinaweza bado kujengwa vizuri, rahisi kwa ukaguzi wa sehemu za eneo lote.

## Muundo wa faili

- `src/lib.rs`: mpangilio wa moduli na ukaguzi wa eneo.
- `src/host.rs`: mkataba wa `ReactorHost` na hali inayoshirikiwa ya `ReactorInner`.
- `src/ready.rs`: kashfili ya `SockReady` (ikiwa na hali ya kutambua GSO ya Linux na kashfili ya upande mwingine wa datagramu), usogeaji wa `ReadyEvent` na jedwali la uzimu la `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, kufungua/kupokea/kufunga soketi, kungoja kwa utayari na tanki ya buferi iliyodhibitiwa, kufikia kashfili ya upande mwingine.
- `src/op.rs`: mzunguko wa marejeo wa utayari uliowasiliana wa operesheni zote za soketi (alama ya utayari → kitivio cha mfumo → marejeo ya `EINTR` / kukaa `EAGAIN`).
- `src/send_file.rs`: mikuta ya `SendFileHost` na `send_file_range`; uthibitisho wa kikabilisho cha faili, kupungua kwa alama ya kuandika, kujumlisha wa usafirishaji mfupi, uamuzi wa mwisho wa faili na makusanyo ya makosa zote zimeshikiliwa mahali hili.
- `src/tcp.rs`: operesheni za mtiririko na mikuta ya kutuma kwa sehemu za `StreamVecHost`.
- `src/udp.rs`: jedwali la jumla la datagramu, usogeaji wa ECN, dirisho la GSO, kutuma zenye muingiliano na mikuta ya `UdpBatchHost`.
- `src/uds.rs`: operesheni za mtiririko wa eneo la Unix.
- `src/net_ext.rs`: chaguzi za ziada za soketi, kubebua bila kutumia na datagramu za sehemu.
- `src/uds_pass.rs`: kupitisha `SCM_RIGHTS` wataevisi.
- `tests/unit/ready.rs`: majaribio ya kati ya kashfili ya utayari na jedwali la maeneo ya uzimu; `tests/ready.rs`, `tests/udp.rs` na `tests/tcp_vec.rs` hufunika njia za msimamo.

## Matumizi na kizingira

Mifano ifuatayo inahitaji sifa ya `net` kuwa imeanzishwa:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Fungua soketi ambayo bado haijaitawala mzunguko; inaweza kusafirishwa kati ya mifumo ya uendeshaji kwenda kwenye kiini cha lengo kisha ikakusanywe.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Mifuko ya Soketi

`UnboundSock` inawakilisha desipeta ambayo bado haijarejistrishwa; inaweza kutimwa kati ya mifumo ya uendeshaji; `sock_adopt` huchukua kwenye kiini cha lengo; `sock_from_std_tcp` na `sock_from_std_udp` humilikiwa mifuko ya maktaba ya kawaida. `Sock<H>` huli kiini kimoja tu; `ready` hurudisha hifadhi ya utayari iliyoundwa ndani; `belongs_to` huthibitisha uhai.

### Jedwali la Utayari

`SockReadyTable` huhifadhi mifuko kwa kutumia sehemu za nafasi na nembo; `ReadyKey` huunda kichujio cha tukio la kiini; `SockReady` huhifadhi tayari ya kusoma na kuandika, nchi ya EOF na alama za makosa; njia ya joto hurudhi mfumo moja moja, haiifai mshambulizi.

### Kutumwa Faili

Hitaji kuwashia kipengele cha `tcp`. `send_file_range` humwaga sehemu ya faili kwenye soketi ya mtiririko; kwa kila sehemu kiendesho la kiini mara moja; mzigo haujiki kwenye nafasi ya mtumiaji:

- Uhai wa mifuko na ukaguzi wa kufunga hufanyika kabla ya kutarajia lolote: kumefumo haiko katika mzunguko huu au desipeta imefungwa, taarifa ya kosa inatolewa moja moja.
- Hupokea soketi za mtiririko pekee; mifuko ya ripoti hurudisha `InvalidInput`.
- Urefu sifuri hurudisha `Ok(0)` kabla ya kukanda: `sendfile` huiandika urefu sifuri kama kumwaga hadi mwisho wa faili; haiwezi kutolewa kwa kiini, hivyo mpipo ukiwa nje ya mipaka lakini urefu ukiwa sifuri pia hataki kosa.
- Urefu hupimwa kulingana na sehemu inayobaki ya mpito wa alama katika kiini; mpipo ukiwa nje ya kipimo hicho kosa linatolewa; ukikanda na kupata sifuri pia hurudisha `Ok(0)`.
- Kila mzunguko huanza kwa kagua alama ya kuandika kwenye hifadhi; ikiwa haijatayari tu ndipo anatarajia tayari ya kuandika; kutawazwa usiku hakubadilishwa kwa kiendesho cha kiini kinachoshindwa.
- Kila sehemu inaanza kutoka `off + zilizotumwa`; urefu hauzidi `SendFileHost::TRANSFER_MAX`; baada ya kila mzunguko, desipeta ya lengo hufafanuliwa upya; mifuko iliyoungwa haiwani desipeta ya kale kwa kiini.
- Kwanza kuongeza maendeleo ya hatua hii kabla ya kutambua mwisho wa faili: kumbi imefanikiwa lakini haiendelei, mwisho unaamuliwa kulingana na zilizotumwa.
- `EINTR` hufanywa upya mara moja; `WouldBlock` hufuta alama ya kuandika kisha hushikilia hadi mzunguko ujao; matakamata mengine yanapitishwa.
- Kwa nyuma hutoa `SendFileHost::TRANSFER_MAX` na `send_file_step` tu: ya kwanza ni mpaka wa sehemu moja; ya pili hurudisha matokeo ya kiendesho cha kiini na idadi ya baiti zilizosonga; ukandamizaji wa alama pia hutolewa kama yako; mgati unafanywa kwa mshambulizi wa kati.

### Uunganishaji wa Kwa Nyuma

`ReactorHost` huandika rejistration, usimamizi wa tayari ya kuandika, hooks za kukusanya na mamlaka ya mfumo; `ReactorInner` huhifadhi hali ya pamoja na hooks za kukusanya. Kila kwa nyuma unafanya `ReactorHost`; matukio ya mtiririko, ripoti na kituo cha Unix yafanywa kwa crate hii.

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` hufanya `*Driver` za kufanyia; kwa nyuma huhifadhi mifuko ya umma, mifumo ya mfumo na hooks chache; utaratibu wa desipeta wakati wa kukusanya hufanywa na `ReactorHost::tune_adopted`; kwa chanzo haifanyi mabadiliko yoyote. Mikatano ya kituo cha Unix na mfumo wa faili hufanywa na `uds_driver_impl!` na `hio_fsblock::fs_driver_impl!`.

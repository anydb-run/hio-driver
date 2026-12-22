# hio_reactor

hio estas komuna soketa motoro por pretigaj fonoj, rebuzanta Linux `epoll` kaj macOS `kqueue`: unukerna preta kaŝmemoro, generacia preta tabelo, ĉiuj operacioj por fluoj / datagramoj / Unix-domajnoj, kaj redonaj hokoj por administritaj buferujoj.

La preta atendado, ripeto ĉe `EAGAIN`, malkodigo de masaj metadatoj kaj logiko de bufera presto estas tute samaj por ambaŭ fonoj; la diferenco limiĝas al registrilvokoj kaj kelkaj politikaj konstantoj. Post kiam la motoro estas centralizita, la fonoj konservas nur eventociklon, publikajn pritraktanto-tipojn kaj platformajn sistemo-vokojn.

## Ĉefaj trajtoj

- Unukerna preta kaŝmemoro: ĉiu soketo mem portas kaŝmemoran pretbiton kaj vekilon; la varma vojo rekte legas la pritraktanton, ne pruntas pelilon nek serĉas en tabelo; la ciklo konservas nur malfortajn slotojn por rekonstrui kernajn eventojn kiel pritraktantojn.
- Segmentita generacia preta tabelo: slotoj estas asignataj po `READY_PER_SEG` segmente; la generacio kreskas kaj revenas al la komenco, evitante ke malnovaj eventoj trafu rebuzitajn slotojn; liberaj segmentoj ĉe la fino estas fortranĉitaj dum rikolta rondo, liberaj segmentoj en la mezo estas rebuzitaj surloke, kaj aktiva ciklo ne estas vekita de la rikolta tempigilo.
- Statika unuigita aliro: `ReactorHost` priskribas nur registradon, skribpreta aktiviĝon, rikoltajn hokojn kaj platformajn politikojn; komune uzataj tipoj kiel `Sock<H>` kaj `SockReadyTable` estas unuigitaj dum kompilado por ĉiu fono, sen dinamika distribuo.
- Unuigita protokola efektivigo: fluoj, datagramoj, Unix-domajnoj, etendaj opcioj kaj priskribila transdono per `SCM_RIGHTS` estas ĉiuj efikitaj nur unufoje; la fonoj nur citu la makrojn `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`, kaj la kontrakta transdono estas generata dum kompilado.
- Platformaj diferencoj estas kunigitaj: Linux-aj laŭbezonaj skribpretecoj, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC`, kaj Darwin-aj daŭraj duobloj filtriloj, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` — ĉiuj estas kunigitaj en konstantojn de `ReactorHost` kaj hokojn de `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` deklaras nur unuopan supran limon kaj unu kernan vokon.
- Administritaj buferoj restas ĉe sia kerno: la buferujo registras nur malfortajn rikoltajn hokojn (`hio_slab::WeakHookList`); la realaj blokoj restas posedataj de la buferujo kaj estas rikoltataj ĉe la kerno, kiu ilin kreis; liberaj konektoj ne okupas legajn buferojn.
- Konektitaj datagramoj: `udp_send_connected` / `try_send_connected` preterlasas la celadreson kaj rekte iras per `send`, evitante `EISCONN` ĉe konektitaj soketoj.
- Kontraŭflanka kaŝmemoro: akceptado kaj `udp_connect` registras la kontraŭan flankon de konektita datagrama soketo; dum sendado ĝi estas uzata por kontroli la celadreson, do `getpeername` ne plu estas vokata ĉiufoje; ĉe malsukcesa konekto la kerno estas denove legata, kaj la kaŝmemoro reflektas nur la realan staton.
- Unuigita regultubo por datagramoj: `SockReady` konservas la GSO-eksplordan staton de Linux `UdpAux`; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` kaj `dont_frag_ok` estas transdonataj al `hio_posix::udp` kaj `hio_posix::net`, tiel ke ambaŭ fonoj atingas konsenton por la sama soketo.
- Spekula rapida legado: la administrata ricevanto, kiam la kaŝmemora kerna lega preteco ankoraŭ validas, unue provas legi antaŭ ol halti; datumoj restantaj post plena fenestra legado ne bezonas atendi la sekvan kernan eventon; rifuzitaj ŝanĝoj de intereso antaŭe raportas eraron.

## Ŝaltilo de trajtoj

- Defaŭlte malplena: `ReactorInner` (estas malplena stato kiam la retaj partoj ne estas inkluzivitaj)
- `net` (kune aktivigas `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, preta tabelo, flua sendado kaj ricevado kaj etendaj opcioj
- `tcp` (kune aktivigas `net`, `hio_posix/tcp`, `hio_posix/fs`): TCP-ligo/aŭskultado/konekto, administrata ricevado, hasa sendado kaj ricevado, `StreamVecHost` kaj la skeleta dosiersendado `send_file_range`
- `udp` (kune aktivigas `net`, `hio_posix/udp`): sendado kaj ricevado de datagramoj, masaj fenestroj, ECN, GSO (Linux; macOS havas ekvivalentan nulan operacion), `UdpBatchHost`
- `uds` (kune aktivigas `net`, `hio_posix/uds`): Unix-doma ligo/konekto/aŭskultado kaj `SCM_RIGHTS` priskribila transdono

Por ne-Unix-aj celoj neniu modulo estas kompilata; la crate tamen povas esti normale konstruita, faciligante kontroladon per tranĉoj en la tuta laborspaco.

## Dosierdispoziĝo

- `src/lib.rs`: modulorganizo kaj platforma ŝaltilo.
- `src/host.rs`: kontrakto de `ReactorHost` kaj komuna stato de `ReactorInner`.
- `src/ready.rs`: kaŝmemoro de `SockReady` (inkluzive de Linux-a GSO-eksplorda stato kaj datagrama kontraŭflanka kaŝmemoro), malkodigo de `ReadyEvent` kaj generacia tabelo `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, malfermado/akceptado/fermo de soketoj, preta atendado kaj administritaj buferujoj, aliro al kontraŭflanka kaŝmemoro.
- `src/op.rs`: komuna preta-ripeta ciklo por ĉiuj soketaj operacioj (pretbit → sistemo-voko → ripeto ĉe `EINTR` / haltado ĉe `EAGAIN`).
- `src/send_file.rs`: hokoj de `SendFileHost` kaj `send_file_range`; kontrolo de dosierintervaloj, retiriĝo de skribebla bito, amasigo de mallongaj transdonoj, determinado de dosierfino kaj klasifiko de eraroj — ĉio estas kunigita ĉi tie.
- `src/tcp.rs`: fluaj operacioj kaj hasa sendohoko de `StreamVecHost`.
- `src/udp.rs`: masa datagrama tabelo, malkodigo de ECN, GSO-fenestro, konektita sendado kaj hoko de `UdpBatchHost`.
- `src/uds.rs`: fluaj operacioj por Unix-domajnoj.
- `src/net_ext.rs`: etendaj soketaj opcioj, nekonsumenta rigardado kaj hasitaj datagramoj.
- `src/uds_pass.rs`: priskribila transdono per `SCM_RIGHTS`.
- `tests/unit/ready.rs`: unuopaj testoj por preta kaŝmemoro kaj generacia slototabelo; `tests/ready.rs`, `tests/udp.rs` kaj `tests/tcp_vec.rs` kovras la publikajn vojojn.

## Uzo kaj interfacoj

La jenaj ekzemploj postulas aktivigon de la trajto `net`:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Malfermi sokelon, kiu ankoraŭ ne apartenas al ciklo; eblas ĝin transloki tra fadenoj al la celo-kerno kaj poste adopti.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Sokelaj manubeloj

`UnboundSock` reprezentas deskriptoron ankoraŭ neregistritan, kiun eblas transloki inter feroj; `sock_adopt` adoptas ĝin en la celo-kerno, `sock_from_std_tcp` kaj `sock_from_std_udp` prenas la manubelojn de la standarda biblioteko. `Sock<H>` apartenas nur al unu kerno, `ready` rezultas la propan pretan kaŝmemoron, `belongs_to` kontrolas la aparteniĝon.

### Preta tabelo

`SockReadyTable` konservas manubelojn per segmentitaj slotoj kaj kodoj, `ReadyKey` kodiĝas la eventaŭj de la kerno; `SockReady` kaŝmemoras lega- kaj skribpretecon, EOF kaj eraro-biton, la varma vojo legas la manubelon rekte, sen prunti kondukilojn.

### Dosiersendo

Postulas enŝalti la `tcp`-econ. `send_file_range` sendas dosiecan intervalon en fluantan sokelon, por ĉiu bloko okazas unu nukla voko, kaj la ŝarĝo neiras tra la uzanta spaco:

- La kontrolado de aparteniĝo kaj fermiteco de la manubelo antaŭas ĉiun atendon: kiam la manubelo ne apartenas al tiu ĉi ciklo aŭ la deskriptoro jam estis fermita, oni eraras rekte.
- Acceptas nur fluantajn sokelojn; datagramaj manubeloj rezultas `InvalidInput`.
- Nul-longo rezultas `Ok(0)` antaŭ ol restrokti: `sendfile` interpretas nul-lonĝon kiel sendon ĝis la dosia fino, do ne eblas transdoni ĝin al la kerno; tial ankaŭ ofseto ekster la limo kun nula longo ne eraras.
- La longo estas restrokitata laŭ la restanta reprezentebla intervalo de la signita ofseto de la kerno; ofseto trans tiu limo eraras, kaj se post restroktado la longo fariĝas nulo, ankaŭ rezultas `Ok(0)`.
- Ĉiu rondo unue kontrolas la kaŝmemoran skribeblan biton; nur se ne preta, oni atendas skribpretecon; falsa vekiĝo ne donos certe malsucecan nuklan vokon.
- Ĉiu bloko komenciĝas de `off + jam-sendita`, la longo ne supras `SendFileHost::TRANSFER_MAX`; post ĉiu atendado en la rondo oni denove rezolvas la celan deskriptoron, jam fermita manubelo ne transdonos la malnovan deskriptoron al la kerno.
- Unue sumi la progresecon de tiu ĉi paŝo, poste determini la dosian finon: kiam la voko sukcesis sed ne progresis, oni finas laŭ la jam-sendita kvanto.
- `EINTR` reprovumas rekte; `WouldBlock` forigas la skribeblan biton kaj restas ĝis la sekva rondo; aliaj eraroj estas alportitaj supren.
- La malantaŭo provizas nur `SendFileHost::TRANSFER_MAX` kaj `send_file_step`: la unua estas la bloka maksimumo, la dua rezultas la nuklan vokrezulton kaj la nombro da bytoj, kiujn ĝi progresigis; signalaj interrompoj ankaŭ estas raportitaj kiel estas, kaj la klasifiko unue faratas de la skeleto.

### Malantaŭa konekto

`ReactorHost` priskribas nur registradon, skribeblecan gardadon, reciklan ŝipon kaj platforman politikon; `ReactorInner` konservas komunan staton kaj malfortan reciklan ŝipon. Post kiam ĉiu malantaŭo implementas `ReactorHost`, fluaj, datagramaj kaj Unix-dominaj operacioj estas unue generataj ene de tiu ĉi crate.

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` generas transdonajn implementojn por `*Driver`; la malantaŭo tenas nur publikajn manubelojn, platformajn sisteman vokon kaj malmultajn ŝipojn; la adaptado de deskriptoroj ĉe adopto estas farata de `ReactorHost::tune_adopted`, kun defaŭlte neniuj ŝanĝoj. La kontraktoj por la Unix-domejo kaj dosiersistemo estas generitaj de `uds_driver_impl!` kaj `hio_fsblock::fs_driver_impl!`.

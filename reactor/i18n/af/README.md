# hio_reactor

Die sokket-enjin wat deur hio se gereedheidsagtige agterkante gedeel word, hergebruik deur Linux se `epoll` en macOS se `kqueue`: gereedheidskas vir 'n enkele kern, generasionele gereedheidstabel, alle bedrywighede vir strome / datagramme / Unix-domeine, asook teruggee-haakpunte vir gehoste buffervalle.

Die gereedheidswagting, `EAGAIN`-herprobeer, massameta-ontleding en buffervenlogika van albei agterkante is presies dieselfde; die verskille lê slegs in die registrasie-aanroepe en 'n paar beleidkonstantes. Nadat die enjin in een plek saamgetrek is, behou die agterkante slegs die gebeurtenislus, openbare handleidingstipes en platform-stelselaanroepe.

## Kernkenmerke

- Gereedheidskas vir 'n enkele kern: elke sokket het 'n eie gekas gereedheidsbit en wekker; die warm pad lees direk die handleiding sonder om die drywer te leen of 'n tabel na te slaan. Die lus behou slegs swak sleuwe om kerngebeurtenisse weer in handleidings om te skakel.
- Gedeelde generasionele gereedheidstabel: sleuwe word in segmente van `READY_PER_SEG` toegewys, met generasies wat toenemend is en dan terugspoel, sodat ou gebeurtenisse nie hergebruikte sleuwe tref nie. Vrye segmente aan die einde word tydens herwinningsronde afgekap; leë segmente in die middel word ter plekke hergebruik; aktiewe lusse word nie deur die herwinningsaflaaier gewek nie.
- Statisese enkelsituasietoegang: `ReactorHost` beskryf slegs registrasie, skryf-gereedheidsbeskerming, herwinningshaakpunte en platformbeleid. Gedeelde tipes soos `Sock<H>` en `SockReadyTable` word tydens kompilering vir elke agterkant enkelsituasie-geïnstansieer, sonder dinamiese verspreiding.
- Eenharige protokolimplementering: strome, datagramme, Unix-domeine, uitgebreide opsies en die oordrag van beskrywers met `SCM_RIGHTS` word almal net een keer geskryf. Agterkante hoef slegs die makros `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!` en `net_driver_impl!` te verwys; die kontrakomleiding word tydens kompilering gegenereer.
- Platformverskille saamgetrek: Linux se skryf-gereedheid op aanvraag, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC`, asook Darwin se permanente dubbele filters, `SO_NOSIGPIPE` en `recvmsg_x` / `sendmsg_x` / `writev`, word almal saamgetrek tot konstantes in `ReactorHost` en haakpunte in `UdpBatchHost` / `StreamVecHost` / `SendFileHost`. `SendFileHost` verklaar slegs 'n eenmalige maksimum en een kernaanroep.
- Gehoste buffervalle bly by hul kern: die buffervalle registreer slegs swak herwinningshaakpunte (`hio_slab::WeakHookList`); die werklike blokke bly in besit van die val en word herwin deur die kern waar hulle geskep is. Vrye verbindings beset nie leesbuffervalle nie.
- Verbonde datagramme: `udp_send_connected` / `try_send_connected` laat die bestemmingsadres weg en gebruik direk `send`, om `EISCONN` op reeds verbonde sokkette te vermy.
- Teenkantkas: aanvaarding en `udp_connect` onthou die teenkant van 'n verbonde datagram-sokket. Tydens sending word dit gebruik om die bestemmingsadres te verifieer, sonder om elke keer `getpeername` aan te roep. As die verbinding misluk, word die kern weer gelees; die kas weerspieël slegs die werklike status.
- Sentralisering van datagramoptimalisering: `SockReady` bewaar die GSO-ondersoekstatus van Linux se `UdpAux`. `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` en `dont_frag_ok` word na `hio_posix::udp` en `hio_posix::net` deurgegee, sodat albei agterkante dieselfde gevolgtrekking vir dieselfde sokket kry.
- Spekulatiewe lees-snelweg: vir gehoste ontvangspakkette word, wanneer die gekasde kernleesgereedheid nog geldig is, eers probeer om te lees voordat die sokket stilgehou word. Data wat 'n volle venster volgemaak het, hoef nie op die volgende kerngebeurtenis te wag nie. Verwysde belangstellingsveranderinge meld steeds eers die fout.

## Kenmerkbeheer

- Standaard leeg: `ReactorInner` (is 'n leë toestand wanneer die netwerkgedeelte nie ingesluit is nie)
- `net` (skakel terselfdertyd `hio_posix/net`, `hio_buf`, `hio_slab` en `libc` aan): `ReactorHost`, `Sock`, `UnboundSock`, gereedheidstabel, stroomgebaseerde sending en ontvangs, en uitgebreide opsies
- `tcp` (skakel terselfdertyd `net`, `hio_posix/tcp` en `hio_posix/fs` aan): TCP-binding / -luister / -verbinding, gehoste ontvangs, hashtabelgebaseerde sending en ontvangs, `StreamVecHost` en die lêersendingskelet `send_file_range`
- `udp` (skakel terselfdertyd `net` en `hio_posix/udp` aan): datagramsending en -ontvangst, massavensters, ECN, GSO (Linux; macOS gebruik 'n ekwivalente leë operasie), `UdpBatchHost`
- `uds` (skakel terselfdertyd `net` en `hio_posix/uds` aan): Unix-domeinbinding / -verbinding / -luistering en die oordrag van beskrywers met `SCM_RIGHTS`

Vir nie-Unix-doelwitte word geen module gekompileer nie; die crate kan steeds normaal gebou word, wat skivetoetsing oor die hele werkruimte vergemaklik.

## Lêerindeling

- `src/lib.rs`: modulêre organisasie en platformbeheer.
- `src/host.rs`: die `ReactorHost`-kontrak en gedeelde status in `ReactorInner`.
- `src/ready.rs`: die `SockReady`-kas (insluitend Linux se GSO-ondersoekstatus en die datagramteenkantkas), `ReadyEvent`-ontleding en die generasionele tabel `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, sokketopening / -aanvaarding / -sluiting, gereedheidswagting, gehoste buffervalle en toegang tot die teenkantkas.
- `src/op.rs`: die gereedheidsherproeblus wat deur alle sokketbedrywighede gedeel word (gereedheidsbit → stelselaanroep → `EINTR`-herprobeer / `EAGAIN`-stilhouing).
- `src/send_file.rs`: die `SendFileHost`-haakpunt en `send_file_range`. Verifikasie van lêerintervalle, terugtrekking van skryfbare bits, optelling van kort oordragte, bepaling van die lêereinde en foutklassifikasie word almal hier saamgetrek.
- `src/tcp.rs`: stroombedrywighede en die `StreamVecHost`-hashtabelsendhaakpunt.
- `src/udp.rs`: datagrammassatabelle, ECN-ontleding, GSO-vensters, verbonde sending en die `UdpBatchHost`-haakpunt.
- `src/uds.rs`: Unix-domeinstroombedrywighede.
- `src/net_ext.rs`: uitgebreide sokketopsies, nie-verbruikende ondersoek en hashtabeldatagramme.
- `src/uds_pass.rs`: die oordrag van beskrywers met `SCM_RIGHTS`.
- `tests/unit/ready.rs`: eenheidstoetse vir die gereedheidskas en generasionele sleutetabel; `tests/ready.rs`, `tests/udp.rs` en `tests/tcp_vec.rs` dek die openbare paaie.

## Gebruik en koppelvlakke

Die volgende voorbeelde vereis dat die `net`-kenmerk aangeskakel word:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Maak 'n sokket oop wat nog nie aan 'n lus toegewys is nie; dit kan oor draadjies na die teikenkern verskuif en daarna aangeneem word.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Sokkethantering

`UnboundSock` dui 'n ongeregistreerde beskrywer aan wat oor draadjies verskuif kan word; `sock_adopt` neem dit by die teikenkern aan, terwyl `sock_from_std_tcp` en `sock_from_std_udp` hanterings van die standaardbibliotheek oorneem. `Sock<H>` behoort slegs aan een kern; `ready` lewer die ingeboude gereedheidskas, en `belongs_to` verifieer die toewysing.

### Gereedheidstabel

`SockReadyTable` gebruik verdeelde gleuwe en kodes om hanterings te stoor; `ReadyKey` kodeer kerngebeurtenissleutels; `SockReady` kas lees-/skryf-gereedheid, EOF en foutvlags. Die warm pad lees die hantering direk sonder om die drywer te leen.

### Stuur lêer

Die `tcp`-kenmerk moet aangeskakel wees. `send_file_range` stuur 'n lêerinterval na 'n stroomsokket; elke blok gebruik een kernoproep en die data gaan nie deur gebruikersruimte nie:

- Die hantering se toewysing en sluitingskontrole word voor enige wagting uitgevoer: as die hantering nie aan die huidige lus behoort nie of die beskrywer reeds gesluit is, word direk 'n fout gerapporteer.
- Slegs stroomsokkette word aanvaar; datagramhanterings lewer `InvalidInput` terug.
- 'n Lengte van nul lewer `Ok(0)` terug voordat die data ingeklem word: `sendfile` vertolk 'n lengte van nul as "stuur tot die einde van die lêer" en kan dit nie aan die kern oordra nie; daarom word 'n fout nie gerapporteer wanneer die verskuiwing buite die reikwydte val maar die lengte nul is nie.
- Die lengte word ingeklem volgens die oorblywende verteenwoordigbare gebied van die kern se getekende verskuiwing; as die verskuiwing buite dié gebied val, word 'n fout gerapporteer. Indien die ingeklemde lengte nul is, word `Ok(0)` eweneens teruggegee.
- Elke ronde word eers die kas se skryfbaarheidsvlag nagegaan; wagting vir skryf-gereedheid vind slegs plaas indien dit nie reeds gereed is nie. Valsie ontwaakgevalle lei dus nie tot 'n kernoproep wat noodwendig sal misluk nie.
- Elke blok begin by `off + reeds gestuur` en is hoogstens so lank soos `SendFileHost::TRANSFER_MAX`; ná elke wagting word die teikenbeskrywer weer ontleed, sodat 'n geslote hantering nie die ou beskrywer aan die kern oordra nie.
- Voeg eers die vooruitgang van die huidige stap by voordat die einde van die lêer gecontroleer word: indien die oproep slaag maar geen vooruitgang gemaak is nie, word die operasie volgens die reeds gestuurde hoeveelheid beëindig.
- `EINTR` word direk probeer; `WouldBlock` skakel die skryfbaarheidsvlag uit en wag tot die volgende ronde; ander foute word na bo gegooi.
- Die agterkant bied slegs `SendFileHost::TRANSFER_MAX` en `send_file_step`: eersgenoemde is die maksimum per blok, terwyl laasgenoemde die kernoproep se resultaat en die aantal byte waarmee dit vooruitgegaan het lewer. Signaalinterupsies word ook ongewysig gerapporteer; die klassifikasie word geheel en al deur die raamwerk afgehandel.

### Agterkant-integrasie

`ReactorHost` beskryf slegs registrasie, die opstel van skryf-gereedheidswaak, terugwinninghake en platformbeleid; `ReactorInner` stoor gedeelde toestand en swak terugwinninghake. Nadat elke agterkant `ReactorHost` geïmplementeer het, word stroom-, datagram- en Unix-domeinbedrywighede deur hierdie crate as enkelpatroon gegenereer.

`tcp_driver_impl!`, `udp_driver_impl!` en `net_driver_impl!` genereer die deurstuurimplementasies vir `*Driver`; die agterkant behou slegs openbare hanterings, platformstelseloproepe en 'n paar hake. Die aanpassing van beskrywers tydens oorneem word deur `ReactorHost::tune_adopted` afgehandel, wat standaard geen veranderinge aanbring nie. Die konvensies vir Unix-domeine en die lêerstelsel word deur `uds_driver_impl!` en `hio_fsblock::fs_driver_impl!` gegenereer.

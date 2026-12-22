# hio_reactor

hio-ren prestutasun-oinarratutako atzekakoek partekatzen duten socket-motorra, Linux-eko `epoll`-k eta macOS-eko `kqueue`-k berretzen dute: nukleo-bakarreko prestutasun-cacheta, belaunaldiko prestutasun-taula, fluxu / datagrama / Unix eremuko eragiketa guztiak, eta kudeatutako buffer-poolaren itzulketa-hook-ak.

Atzekako bien prestutasun-itea, `EAGAIN` saioak, metadatu-txosten deskodeketa eta buffer-maileketaren logika guztiz berdinak dira; ezberdintasunak izpieta deietan eta politik-constante gutxitan baino. Motorra toki bakarrean zentralizatu ondoren, atzekakoek gertaera-zikloa, esku-oin mota publikoak eta plataforma-sistema-ieiitzak bakarrik mantentzen dituzte.

## Ezaugarri nagusiak

- Nukleo-bakarreko prestutasun-cacheta: socket bakoitzak beraren prestutasun-bitak eta esnaria cachetan ditu, bide beroan zuzenean irakurtzen du esku-oina, ez du driver-a mailegatzen ez taula kontsultatzen; zikloak ahul-doiluak baino mantentzen ditu nukleo-gertaerak esku-oin bihurtzeko.
- Ataleka banatutako belaunaldiko prestutasun-taula: doiluak `READY_PER_SEG` arabera ataleka esleitzen dira, belaunaldia gora doa eta bira egiten du, zahar-gertaerek doilu berrietan ez jaurtitzeko; isiltasun-ataleak berreskuratze-biratan moztu egiten dira, erdiko huts-ataleak in-sutan bererabiltzen dira, eta aktibo-ziakloa berreskuratze-timerrek ez du esnatzen.
- Monotzatze estatikoko sarbidea: `ReactorHost`-k izpieta, idazketa-prestutasun prestaketa, berreskuratze-hook-ak eta plataforma-politika deskribatzen ditu soilik, `Sock<H>`, `SockReadyTable` eta bestelako mota partekatuek konpilazioan atzekako bakoitzarentzat monotzatzen dira, banaketa dinamikorik gabe.
- Protokolo inbigarriko inplementazioa: fluxua, datagrama, Unix eremua, aukera luzeak eta `SCM_RIGHTS` deskriptore-passaketa soilik behin idazten dira; atzekakoek `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` makroak erreferentzian hartu behar dituzte soilik, kontratu-iragarketa konpilazioan sortzen da.
- Plataforma-ezberdintasunen kokapena: Linux-en behar-arako idazketa-prestutasuna, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC`, eta Darwin-en gozagarri biko filtroa, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` guztiak `ReactorHost`-en konstanteetan eta `UdpBatchHost` / `StreamVecHost` / `SendFileHost` hook-etan bateratuta daude; `SendFileHost`-k behin besteko muga eta nukleo-ieiitz bakarra adierazten du soilik.
- Kudeatutako buffer-a bere nuklean mantentzen da: buffer-poolak ahul-berreskuratze-hook-a (`hio_slab::WeakHookList`) erregistratzen du soilik, benetako blokeak poolak berak du eta sortu zuen nuklean berreskuratzen dira, konektatze isilak irakurketa-bufferekin ez du lekua hartzen.
- Konektatutako datagramak: `udp_send_connected` / `try_send_connected`-ek helburu-helbidea baztertzen dute, zuzenean `send`-etik pasatzen dira, konektatutako socket-en `EISCONN` saihesteko.
- Auzoko cacheta: haur-esnaia eta `udp_connect`-ek konektatutako datagrama socket-en auzoa erregistratzen dute, bidatzean helburu-helbidea berreskatzeko erabiltzen dute, ez dute jokoan `getpeername` deiten; konektatzeak huts egiten duenean nukleoa berriro irakurten du, cachetak benetako egoera erakusten du soilik.
- Datagrama-txustapenaren zentroa: `SockReady`-k Linux-eko `UdpAux`-en GSO detekzio-egoera gordetzen du; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` eta `dont_frag_ok` `hio_posix::udp` eta `hio_posix::net`-ra pasatzen dira, atzekako bienak socket berean emaitza berdinak lortzen dituzte.
- Irakurketa espekulatuaren bide bizkorra: kudeatutako jasotzeak cacheko nukleo-irakurketa-prestutasuna indarpean dagoen bitartean, lehen saiatu-irakurtzen du eta gero gelditzen da, leiho-osoa betetzeko geratzen den datua ez du hurrengo nukleo-gertaera itxaroten behar; ukatutako interesa-aldaketak oraindik errorearen berri ematen du lehenik.

## Funtzio-mendaketa

- Lehenetsita hutsa: `ReactorInner` (sare-atalik gabe, egoera hutsa)
- `net` (harko `hio_posix/net`, `hio_buf`, `hio_slab`, `libc` aktibatuz): `ReactorHost`, `Sock`, `UnboundSock`, prestutasun-taula, fluxu-irakurketa/idazketa eta aukera luzeak
- `tcp` (harko `net`, `hio_posix/tcp`, `hio_posix/fs` aktibatuz): TCP lotura/entzuna/konektatzea, kudeatutako jasotzea, sakabanatutako bidatze/irakurketa, `StreamVecHost` eta fitxigune bidaltzerako oinarrizko egitura `send_file_range`
- `udp` (era berean `net` eta `hio_posix/udp` ere gaitzen ditu): datagrama bidatzea eta jasotzea, parteka-leihoak, ECN, GSO (Linux; macOS-an ekuibalente egin-ez da), `UdpBatchHost`
- `uds` (era berean `net` eta `hio_posix/uds` ere gaitzen ditu): Unix domeinuko lotura/konektatzea/entzutea eta `SCM_RIGHTS` deskribatzaile-pasapena

Unix ez diren helburuetan ez da modulurik konpilatzen; crate-ak modu normala eraiki dezake, lan-tartera oso baten zatiki-egiaztapena errazteko.

## Fitxategi-ezarrak

- `src/lib.rs`: moduluen antolaketa eta plataforma-balizketa.
- `src/host.rs`: `ReactorHost` kontrua eta `ReactorInner` partekatutako egoera.
- `src/ready.rs`: `SockReady` biltegai-a (Linux GSO detekzio-egoera eta datagrama kontrako biltegai-ak barne), `ReadyEvent` dekodetzea eta `SockReadyTable` belaunaldien taula.
- `src/net.rs`: `Sock`, `UnboundSock`, soketeen irekita/adoptzio/itxita, prestutasunaren itxaroten eta kudeatutako bufer-pila, kontrako biltegai-sarbitasuna.
- `src/op.rs`: sokete-operazio guztiek partekatutako prestutasun-berrizsaketa zikloa (prestutasun-bita → sistema-deia → `EINTR` berrizsaketa / `EAGAIN` geldiera).
- `src/send_file.rs`: `SendFileHost` hook-ak eta `send_file_range`; fitxategi-tartearen baliozkapena, idatziteko biten atzerapena, transferentzia laburren akumulatea, fitxategi-amaieraren detekzioa eta erroren sailkatzea dena hemen biltzen da.
- `src/tcp.rs`: fluxu-operazioak eta `StreamVecHost` banaka-bidatze hook-ak.
- `src/udp.rs`: datagrama parteka-taula, ECN dekodetzea, GSO leihoak, konektatutako bidatzea eta `UdpBatchHost` hook-ak.
- `src/uds.rs`: Unix domeinuko fluxu-operazioak.
- `src/net_ext.rs`: zabaldu sokete-aukerak, kontsumoz gain begiratzea eta banaka-datagramak.
- `src/uds_pass.rs`: `SCM_RIGHTS` deskribatzaile-pasapena.
- `tests/unit/ready.rs`: prestutasun biltegaiaren eta belaunaldien slot-taularen unitate-probak; `tests/ready.rs`, `tests/udp.rs` eta `tests/tcp_vec.rs` bide publikoak estaltzen dituzte.

## Erabilerak eta interfazeak

Hurrengo adibideek `net` ezaugarria piztea behar dute:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Ireki oraindik ez den ziklo batera esleitutako soketa; harizpien artean helburuko nukleora lekualda daiteke eta ondoren bereganatu.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Soketaren esku-hartzailea

`UnboundSock`-ek oraindik erregistratu gabeko deskribatzailea adierazten du, eta harizpien artean mugitu daiteke; `sock_adopt`-ek helburuko nukleoan bereganatzen du, eta `sock_from_std_tcp`-ek eta `sock_from_std_udp`-ek liburutegi estandarraren esku-hartzaileak bere gain hartzen dituzte. `Sock<H>`-ek nukleo bakar bati dagokio; `ready`-k bere prestutasun-buferra itzultzen du, eta `belongs_to`-k esleipena egiaztatzen du.

### Prestutasun-taula

`SockReadyTable`-k atalakatutako zirrikituak eta kodeak erabiltzen ditu esku-hartzaileak gordetzeko, eta `ReadyKey`-k nukleoaren gertaera-klabeak kodetzen ditu; `SockReady`-k irakurketa- eta idazketa-prestutasuna, EOF eta errore-biteak biltegiratzen ditu, eta bide berotan zuzenean irakurtzen du esku-hartzailea, gidaria maileguan hartu gabe.

### Fitxategiak bidaltzea

`tcp` ezaugarria aktibatu behar da. `send_file_range`-k fitxategi-tarte bat soketa estrimatu batera bidaltzen du, bloke bakoitzerako nukleo-dei bakar batekin, eta karga ez da erabiltzaile-espaziotik igarotzen:

- Esku-hartzailearen esleipena eta itxieraren egiaztapena edozein itxaronaldiren aurretik egiten dira: esku-hartzailea ziklo honi ez badagokio edo deskribatzailea itxi bada, zuzenean errorea itzultzen da.
- Soketa estrimatuak baino ez dira onartzen; datagrama-esku-hartzaileek `InvalidInput` itzultzen dute.
- Luzera zeroa bada, mugatu aurretik `Ok(0)` itzultzen da: `sendfile`-k luzera zeroa fitxategiaren amaierara bidaltzat jotzen du, eta ezin zaio nukleoari eman; beraz, desplazamendua mugatik kanpo dagoen arren, luzera zeroa denean ez da errorea itzultzen.
- Luzera nukleoaren desplazamendu sinatuko errepresentagarritasunaren gainerako tartean mugatzen da; desplazamendua tarte horretatik kanpo badago, errorea itzultzen da, eta mugatu ondoren zero bada, `Ok(0)` itzultzen da.
- Bira bakoitzean, lehenik biltegiratutako idazteko prestutasun-bit-a egiaztatzen da; prestutasunik ez badago, idazteko prestutasuna itxaroten da, eta esnatze faltsuek ez dute nahitaez huts egingo duen nukleo-dei bat eragingo.
- Bloke bakoitza `off + bidalitakoa`-tik kalkulatzen da, eta haren luzera ez da `SendFileHost::TRANSFER_MAX`-etik handiagoa; itxaronaldi bakoitzaren ondoren, helburuko deskribatzailea berriro analizatzen da, eta itxita dagoen esku-hartzaileak ez dio deskribatzaile zaharra nukleoari emango.
- Lehenik urrats honetan aurrerapenaren kopurua metatzen da, eta ondoren egiaztatzen da fitxategiaren amaiera: deia arrakastaz egiten bada baina ez bada aurrerapenik egiten, bidalitako kopuruaren arabera amaitzen da.
- `EINTR` zuzenean berriz saiatzen da; `WouldBlock`-ek idazteko prestutasun-bit-a garbitu ondoren hurrengo birara itxaroten da, eta gainerako erroreak gorantz transmititzen dira.
- Atzealdeak `SendFileHost::TRANSFER_MAX` eta `send_file_step` baino ez ditu eskaintzen: lehenengoa bloke

### Atzeko muturreko sarbidea

`ReactorHost`-k erregistroa, idazteko prestutasunaren armarra, berreraikuntzako kanpoak eta plataformaren politika deskribatzen ditu soilik; `ReactorInner`-k, berriz, partekatutako egoera eta berreraikuntzako kanpo ahulak gordetzen ditu. Atzeko mutur bakoitzak `ReactorHost` inplementatu ondoren, fluxuak, datagramak eta Unix domeinuko eragiketak crate honen monomorfizazio bidez sortzen dira.

`tcp_driver_impl!`, `udp_driver_impl!` eta `net_driver_impl!` makroek `*Driver`-en bidalketa-inplementazioak sortzen dituzte; atzealdea atzapar publikoak, plataformako sistema-deiak eta zatiak gutxi batzuk baino ez ditu mantentzen; adoptzioan deskriptoreen doikuntza `ReactorHost::tune_adopted`-k kudeatzen du, lehenengotik ez da aldaketarik egiten. Unix domeinuaren eta fitxategi-sistemaren kontratuak `uds_driver_impl!` eta `hio_fsblock::fs_driver_impl!` makroek sortzen dituzte.

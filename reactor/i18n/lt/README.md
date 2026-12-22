# hio_reactor

hio pasirengusiųjų tipo galinių dalių bendrasis soketų variklis, pernaudojantis Linux `epoll` ir macOS `kqueue`: vieno branduolio pasirengimo talpykla, kartotinė pasirengimo lentelė, visos srautų / datagramų / Unix srities operacijos, taip pat prižiūrimų buferių baseinų grąžinimo kabliukai.

Abiejų galinių dalių pasirengimo laukimas, `EAGAIN` pakartojimas, masinis metaduomenų dekodavimas ir buferių nuomos logika yra visiškai vienoda; skirtumas tik registracijos kvietimuose ir keliuose politikos konstantose. Varikliui susitelkus vienoje vietoje, galinė dalis išlaiko tik įvykių ciklą, viešus rankenių tipus ir platformos sisteminius kvietimus.

## Pagrindinės savybės

- Vieno branduolio pasirengimo talpykla: kiekvienas soketas turi savo talpykloje saugomą pasirengumo bitą ir sužadintuvą; karštasis kelias tiesiogiai skaito rankeną, nei skolinasi iš tvarkyklės, nei peržiūri lentelės; ciklas išlaiko tik silpnybes skyles, kad atkurtų branduolio įvykius kaip rankenes.
- Segmentuota kartotinė pasirengimo lentelė: skylės skirstomos `READY_PER_SEG` segmentais, kartotinės didinamos ir apverčiamos, kad seni įvykiai nepataikytų į pernaudojamas skyles; laisvi galiniai segmentai perėjimo etape nukerpami, o laisvi viduriniai segmentai pernaudojami vietoje; aktyvus ciklas nebus sužadintas perėjimo laikmačio.
- Statinis monomorfizmas: `ReactorHost` apibūdina tik registraciją, rašymo pasirengumo apsaugą, perėjimo kabliukus ir platformos politiką; bendri tipai, tokie kaip `Sock<H>`, `SockReadyTable`, kiekvienai galinei daliai kompiliacijos metu monomorfizuojami, be dinaminio delegavimo.
- Vieninga protokolo realizacija: srautai, datagramos, Unix sritis, plėtinio parinktys ir `SCM_RIGHTS` deskriptorių perdavimas rašomi tik kartą; galinė dalis tik nurodo makrožymenis `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`, o sutarčių delegavimas generuojamas kompiliacijos metu.
- Platformos skirtumų sutelkimas: Linux rašymo pasirengimas pagal poreikį, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC` ir Darwin nuolatiniai dvigubi filtrai, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` sutelkiami į `ReactorHost` konstantas ir `UdpBatchHost` / `StreamVecHost` / `SendFileHost` kabliukus; `SendFileHost` deklaruoja tik vienkartinį limitą ir vieną branduolio kvietimą.
- Prižiūrimi buferiai lieka savame branduolyje: buferių baseinas registruoja tik silpnus perėjimo kabliukus (`hio_slab::WeakHookList`), o faktinius blokus vis tiek valdo baseinas ir perima juos tame pačiame branduolyje, kuriame jie buvo sukurti; laisvi ryšiai neužima skaitymo buferių.
- Prijungtos datagramos: `udp_send_connected` / `try_send_connected` praleidžia tikslo adresą ir tiesiogiai naudoja `send`, kad prijungtame sokete nebūtų sugeneruotas `EISCONN`.
- Priešininko talpykla: perėmimas ir `udp_connect` užrašo prijungto datagramų soketo priešininką; siunčiant juo tikrinamas tikslo adresas, todėl kiekvieno kvietimo metu nebebūtina skambinti `getpeername`; ryšio nepavykus, duomenys iš naujo nuskaitomi iš branduolio, o talpykla atspindi tik realią būseną.
- Datagramų optimizavimo centralizavimas: `SockReady` išsaugo Linux `UdpAux` GSO tyrimo būseną; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` ir `dont_frag_ok` perduodami `hio_posix::udp` ir `hio_posix::net`, todėl abi galinės dalys tam pačiam soketui gauna vienodas išvadas.
- Spekuliacinis greitas skaitymo kelias: kai prižiūrimame priėmime talpykloje vis dar galioja branduolio skaitymo pasirengimas, pirmiausia bandoma perskaityti, o tik tada sustabdoma; duomenys, likę po viso lango užpildymo, nereikalauja laukti kito branduolio įvykio; atšauktas susidomėjimo pakeitimas vis tiek pirmiausia praneša apie klaidą.

## Savybių valdymas

- Numatytasis tuščias: `ReactorInner` (kai nėra tinklo dalies, būna tuščios būsenos)
- `net` (kartu įjungiami `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, pasirengimo lentelė, srautų siuntimas ir priėmimas bei plėtinio parinktys
- `tcp` (kartu įjungiami `net`, `hio_posix/tcp`, `hio_posix/fs`): TCP susiejimas / klausymas / ryšio užmezgimas, prižiūrimas priėmimas, maišinis siuntimas ir priėmimas, `StreamVecHost` bei failų siuntimo skeletas `send_file_range`
- `udp` (kartu įjungiami `net`, `hio_posix/udp`): datagramų siuntimas ir priėmimas, masiniai langai, ECN, GSO (Linux; macOS atveju – atitinkama tuščia operacija), `UdpBatchHost`
- `uds` (kartu įjungiami `net`, `hio_posix/uds`): Unix srities susiejimas / ryšio užmezgimas / klausymas ir `SCM_RIGHTS` deskriptorių perdavimas

Nesant Unix tikslo, nė vienas modulis nėra kompiliuojamas; crate vis tiek sėkmingai sukuriama, todėl patogu tikrinti visos darbo erdvės supjaustymus.

## Failų struktūra

- `src/lib.rs`: modulių organizavimas ir platformos valdymas.
- `src/host.rs`: `ReactorHost` sutartis ir bendra `ReactorInner` būsena.
- `src/ready.rs`: `SockReady` talpykla (įskaitant Linux GSO tyrimo būseną ir datagramų priešininko talpyklą), `ReadyEvent` dekodavimas ir `SockReadyTable` kartotinė lentelė.
- `src/net.rs`: `Sock`, `UnboundSock`, soketų atidarymas / perėmimas / uždarymas, pasirengimo laukimas ir prižiūrimi buferių baseinai, prieiga prie priešininko talpyklos.
- `src/op.rs`: visoms soketų operacijoms bendras pasirengimo pakartojimo ciklas (pasirengimo bitas → sistemos kvietimas → `EINTR` pakartojimas / `EAGAIN` sustabdymas).
- `src/send_file.rs`: `SendFileHost` kabliukai ir `send_file_range`; failo intervalų tikrinimas, rašomų bitų atitraukimas, trumpų perdavimų kaupimas, failo pabaigos nustatymas ir klaidų klasifikavimas sutelkti vienoje vietoje.
- `src/tcp.rs`: srautų operacijos ir `StreamVecHost` maišinio siuntimo kabliukai.
- `src/udp.rs`: datagramų masinės lentelės, ECN dekodavimas, GSO langai, prijungtas siuntimas ir `UdpBatchHost` kabliukai.
- `src/uds.rs`: Unix srities srautų operacijos.
- `src/net_ext.rs`: plėtinio soketų parinktys, nesuvartojamas stebėjimas ir maišinės datagramos.
- `src/uds_pass.rs`: `SCM_RIGHTS` deskriptorių perdavimas.
- `tests/unit/ready.rs`: pasirengimo talpyklos ir kartotinių skylių lentelės moduliniai testai; `tests/ready.rs`, `tests/udp.rs` ir `tests/tcp_vec.rs` apima viešus kelius.

## Naudojimas ir sąsajos

Šiems pavyzdžiams reikia įjungti `net` savybę:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Atidarykite lizdą, kuris dar nepriklauso ciklui; jį galima perkelti per gijas į tikslinį branduolį ir ten priglobti.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Lizdo rankena

`UnboundSock` žymi neregistruotą deskriptorių, kurį galima perkelti per gijas; `sock_adopt` priglobia jį tiksliniame branduolyje, o `sock_from_std_tcp` ir `sock_from_std_udp` perima standartinės bibliotekos rankenas. `Sock<H>` priklauso tik vienam branduoliui, `ready` grąžina jo vidinę paruoštumo talpyklą, o `belongs_to` patikrina priklausomybę.

### Paruoštumo lentelė

`SockReadyTable` rankenas saugo segmentuotose lizdose su kodais, o `ReadyKey` koduoja branduolio įvykių raktažodžius; `SockReady` talpykloje saugo skaitymo ir rašymo paruoštumo, EOF bei klaidų bitus, o karštajame kelyje tiesiogiai skaito rankenas, nesiskolindamas iš tvarkyklės.

### Failo siuntimas

Turi būti įjungta `tcp` funkcija. `send_file_range` siunčia failo intervalą į srautinį lizdą, kiekvienam blokui atliekant po vieną branduolio kvietimą; naudingasis krūvis neperduodamas per naudotojo erdvę:

- Priklausomybės ir uždarymo patikros atliekamos prieš bet kokį laukimą: jei rankena nepriklauso šiam ciklui arba deskriptorius jau uždarytas, iš karto grąžinama klaida.
- Priimami tik srautiniai lizdai; duomenų datagramų rankenos grąžina `InvalidInput`.
- Nulinis ilgis prieš apribojimą grąžina `Ok(0)`: `sendfile` nulinį ilgį interpretuoja kaip siuntimą iki failo pabaigos, todėl to negalima perduoti branduoliui; poslinkiui viršijant ribą, bet ilgį išlikus nuliniam, klaida negeneruojama.
- Ilgis apribojamas pagal branduolio žymimojo poslinkio likusį reprezentuojamą intervalą; poslinkiui išėjus už šio intervalo grąžinama klaida, o po apribojimo likus nuliui taip pat grąžinama `Ok(0)`.
- Kiekviename cikle pirmiausia tikrinamas talpykloje esantis rašymo paruoštumo bitas; laukiama rašymo paruoštumo tik kai jis nepasiektas, todėl klaidingas pažadinimas nesukelia branduolio kvietimo, kuris vis tiek būtų nepavykęs.
- Kiekvienas blokas skaičiuojamas nuo `off + 已发送`, o jo ilgis neviršija `SendFileHost::TRANSFER_MAX`; po kiekvieno laukimo tikslinis deskriptorius iš naujo analizuojamas, todėl uždaryta rankena neperduoda seno deskriptoriaus branduoliui.
- Pirmiausia sumuojamas šio žingsnio pažangos kiekis, tik tada tikrinama failo pabaiga: jei kvietimas sėkmingas, bet pažanga neįvyko, operacija baigiama pagal jau išsiųstą kiekį.
- `EINTR` iš karto bandoma iš naujo, `WouldBlock` išvalo rašymo paruoštumo bitą ir sustabdo operaciją iki kito ciklo, o kitos klaidos perduodamos aukščiau.
- Nugarinė dalis pateikia tik `SendFileHost::TRANSFER_MAX` ir `send_file_step`: pirmasis nurodo didžiausią vieno bloko dydį, o antrasis grąžina branduolio kvietimo rezultatą ir juo perkeltus baitus; signalo nutraukimas taip pat perduodamas nepakeistas, o klasifikavimą visiškai atlieka skeletas.

### Nugarinės dalies prijungimas

`ReactorHost` apibūdina tik registraciją, rašymo paruoštumo apsaugos nustatymą, išteklių grąžinimo kabliukus ir platformos strategijas; `ReactorInner` saugo bendrąją būseną ir silpnus išteklių grąžinimo kabliukus. Kiekviena nugarinės dalies implementacija įgyvendina `ReactorHost`, o srautų, duomenų datagramų ir Unix srities operacijų instancijas generuoja šis crate vienuoliu.

`tcp_driver_impl!`, `udp_driver_impl!` ir `net_driver_impl!` generuoja `*Driver` perdavimo implementacijas; nugarinėje dalyje lieka tik viešos rankenos, platformos sisteminiai kvietimai ir keli kabliukai. Priglaudimo metu deskriptoriaus optimizavimą atlieka `ReactorHost::tune_adopted`, kuris pagal nutylėjimą neatlieka jokių pakeitimų. Unix srities ir failų sistemos sutartis generuoja `uds_driver_impl!` ir `hio_fsblock::fs_driver_impl!`.

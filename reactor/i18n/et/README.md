# hio_reactor

hio valmisolekuvõimalikute tagaotste jagatud soketimootor, mis taaskasutab Linuxi `epoll`-i ja macOSi `kqueue`-d: ühetuumaline valmisoleku vahemälu, põlvkondlik valmisolekutabel, voogude / datagrammide / Unixi domeeni kõik operatsioonid ning hostitud puhverpordi tagastamise konksud.

Mõlema tagaotsa valmisoleku ootus, `EAGAIN`-i taaskatse, partiiandmete dekodeerimine ja puhvrite laenamise loogika on täiesti identsed; erinevus seisneb ainult registreerimiskõnedes ja mõnes üksikus strateegia konstandis. Pärast mootori koondamist ühte kohta säilitab tagaotsa ainult sündmuste tsükli, avalikud halduritüübid ja platvormipõhised süsteemikõned.

## Põhiomadused

- Ühetuumaline valmisoleku vahemälu: igal soketil on kaasas oma vahemällu salvestatud valmisolekubitt ja ärataja; kuum tee loeb haldurit otse, ilma draiverit laenamata ega tabelit küsimata. Tsükkel säilitab ainult nõrku pesi, et taastada tuuma sündmused halduriteks.
- Segmenteeritud põlvkondlik valmisolekutabel: pesad eraldatakse segmentide kaupa suurusega `READY_PER_SEG`, põlvkond kasvab ja kerib tagasi, vältides vanade sündmuste tabamast taaskasutatud pesi; vabad lõpuosad lõigatakse taaskasutusringil ära, keskosas olevad tühjad segmendid taaskasutatakse kohapeal ning aktiivset tsüklit ei äratata taaskasutuse ajastajaga.
- Staatiline monostaatiline juurdepääs: `ReactorHost` kirjeldab ainult registreerimist, kirjutamisvalmisoleku märguannete seadmist, taaskasutuskonksu ja platvormistrateegiat; jagatud tüübid nagu `Sock<H>` ja `SockReadyTable` monostatiseeritakse kompilatsiooni ajal iga tagaotsa jaoks, ilma dünaamilise jaotuseta.
- Ühtne protokolliimplementatsioon: vood, datagrammid, Unixi domeen, laiendatud valikud ja `SCM_RIGHTS`-i deskriptorite edastus kirjutatakse ainult üks kord; tagaotsa peab viitama ainult makrodele `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!` ja `net_driver_impl!`, lepinguline edastus genereeritakse kompilatsiooni ajal.
- Platvormierinevuste koondamine: Linuxi kirjutamisvalmisolek vajaduse korral, `MSG_NOSIGNAL` ja `MSG_CMSG_CLOEXEC` ning Darwini alaliselt aktiivsed topeltfiltrid, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` on kõik koondatud `ReactorHost` konstantideks ja `UdpBatchHost` / `StreamVecHost` / `SendFileHost` konksudeks; `SendFileHost` deklareerib ainult ühekordse piirmäära ja ühe tuumakõne.
- Hostitud puhverid jäävad oma tuuma juurde: puhverpordile registreeritakse ainult nõrk taaskasutuskonks (`hio_slab::WeakHookList`), tegelikud tükid jäävad pordi omandusse ja taaskasutatakse tuumas, mis need lõi; vabad ühendused ei hõivata lugemispuhverit.
- Ühendatud datagrammid: `udp_send_connected` / `try_send_connected` jätavad sihtasutuse välja ja kasutavad otse `send`-i, vältides `EISCONN`-i ühendatud soketitel.
- Vastaspoole vahemälu: omaksvõtmine ja `udp_connect` salvestavad ühendatud datagrammi-soketi vastaspoole; saatmisel kontrollitakse sellega sihtasutust, ilma et iga kõne korral tuleks `getpeername`-i kasutada. Ühenduse ebaõnnestumise korral loetakse tuum uuesti, nii et vahemälu peegeldab alati tegelikku olekut.
- Datagrammide optimeerimise keskne juhtimine: `SockReady` salvestab Linuxi `UdpAux`-i GSO tuvastamise oleku; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` ja `dont_frag_ok` edastatakse `hio_posix::udp`-le ja `hio_posix::net`-ile, nii et mõlemad tagaotsad saavad sama soketi kohta ühesuguse tulemuse.
- Spekulatiivne kiirtee lugemiseks: kui hostitud vastuvõetud paketi tuuma lugemisvalmidus on vahemälus endiselt kehtiv, proovitakse esmalt lugeda ja alles seejärel oodata; täielikku akent täitnud andmed ei pea järgmist tuuma sündmust ootama; tagasi lükatud huvide muutmised teatavad siiski esmalt veast.

## Omaduste juhtimine

- Vaikeolek on tühi: `ReactorInner` (võrguosa puudumisel on see tühi olek)
- `net` (sealhulgas `hio_posix/net`, `hio_buf`, `hio_slab` ja `libc`): `ReactorHost`, `Sock`, `UnboundSock`, valmisolekutabel, voogedastuse saatmine ja vastuvõtmine ning laiendatud valikud
- `tcp` (sealhulgas `net`, `hio_posix/tcp` ja `hio_posix/fs`): TCP sidumine / kuulamine / ühendamine, hostitud vastuvõtt, hajus saatmine ja vastuvõtmine, `StreamVecHost` ning faili saatmise skelett `send_file_range`
- `udp` (sealhulgas `net` ja `hio_posix/udp`): datagrammide saatmine ja vastuvõtmine, partiiaknad, ECN, GSO (Linux; macOSis vastav tühitoiming), `UdpBatchHost`
- `uds` (sealhulgas `net` ja `hio_posix/uds`): Unixi domeeni sidumine / ühendamine / kuulamine ning `SCM_RIGHTS`-i deskriptorite edastus

Mitte-Unixi sihtede korral ei kompileerita ühtegi moodulit; crate'i saab siiski tavapäraselt koostada, mis hõlbustab kogu tööruumi viilude kontrollimist.

## Failide paigutus

- `src/lib.rs`: moodulite korraldus ja platvormijuhitud sisse-/väljalülitamine.
- `src/host.rs`: `ReactorHost` leping ja `ReactorInner`-i jagatud olek.
- `src/ready.rs`: `SockReady` vahemälu (sealhulgas Linuxi GSO tuvastamise olek ja datagrammide vastaspoole vahemälu), `ReadyEvent`-i dekodeerimine ning `SockReadyTable`-i põlvkondlik tabel.
- `src/net.rs`: `Sock`, `UnboundSock`, soketite avamine / omaksvõtmine / sulgemine, valmisoleku ootus, hostitud puhverpordid ja vastaspoole vahemälu juurdepääs.
- `src/op.rs`: kõigi soketoperatsioonide ühine valmisoleku taaskatsesükkel (valmisolekubitt → süsteemikõne → `EINTR`-i taaskatse / `EAGAIN`-i ootus).
- `src/send_file.rs`: `SendFileHost`-i konks ja `send_file_range`; failiintervallide kontrollimine, kirjutatavate positsioonide tagasitõrjumine, lühikeste edastuste liitmine, faili lõpu kindlaksmääramine ja vigade klassifitseerimine on kõik koondatud siia.
- `src/tcp.rs`: voogoperatsioonid ja `StreamVecHost`-i hajus saatmiskonks.
- `src/udp.rs`: datagrammide partii tabel, ECN-dekodeerimine, GSO aknad, ühendatud saatmine ja `UdpBatchHost`-i konks.
- `src/uds.rs`: Unixi domeeni voogoperatsioonid.
- `src/net_ext.rs`: soketite laiendatud valikud, tarbimata vaatlus ja hajusad datagrammid.
- `src/uds_pass.rs`: `SCM_RIGHTS`-i deskriptorite edastus.
- `tests/unit/ready.rs`: valmisoleku vahemälu ja põlvkondlike pesade tabeli üksustestid; `tests/ready.rs`, `tests/udp.rs` ja `tests/tcp_vec.rs` katavad avalikud teed.

## Kasutamine ja liidesed

Järgmised näited nõuavad `net`-i omaduse lubamist:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Avage tsükkel pole veel omistatud sokett; seda saab üle teadrites sihttuuma viia ja seejärel omastada.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Soketi käsitleja

`UnboundSock` tähistab registreerimata kirjeldajat, mida saab üle teadrite liigutada; `sock_adopt` omastab selle sihttuumas, `sock_from_std_tcp` ja `sock_from_std_udp` võtavad üle standardraamatukogu käsitlejad. `Sock<H>` kuulub ainult ühele tuumale, `ready` tagastab selle sisseehitatud valmisolekupuhvri ning `belongs_to` kontrollib omistust.

### Valmisolekutabel

`SockReadyTable` salvestab käsitlejad segmenteeritud pesade ja koodnimede abil; `ReadyKey` kodeerib tuuma sündmuse võtme. `SockReady` puhverdab lugemis- ja kirjutamisvalmiduse, EOF-i ning vea märke; soojal teel loetakse käsitlejat otse ilma draiverit laenamata.

### Faili saatmine

Vajalik on `tcp` funktsionaalsuse lubamine. `send_file_range` saadab faili vahemiku voosoketisse, kasutades iga ploki kohta üht tuumakõnet; andmekülg ei läbi kasutajaruumi:

- Käsitleja omistus ja sulgemise kontroll tehakse enne mistahes ootust: kui käsitleja ei kuulu sellele tsüklile või on kirjeldaja juba suletud, tagastatakse viivitamata viga.
- Vastuvõetavad on ainult voosoketid; andmepakettide käsitlejate korral tagastatakse `InvalidInput`.
- Nullpikkuse korral tagastatakse enne piiramist `Ok(0)`: `sendfile` tõlgendab nullpikkust faili lõpuni saatmisena, mistõttu ei saa seda tuumale üle anda; seetõttu ei teatata veast ka siis, kui nihe on vahemikust väljas, kuid pikkus on null.
- Pikkus piiratakse tuuma allkirjastatud nihke ülejäänud esitatava vahemiku piiresse; kui nihe on sellest vahemikust väljas, teatatakse veast. Ka pärast piiramist nulliks jääva pikkuse korral tagastatakse `Ok(0)`.
- Igal tsüklil kontrollitakse esmalt puhvri kirjutamiskättesaadavuse märki ning oodatakse kirjutamisvalmidust ainult siis, kui see puudub; valeäratus ei põhjusta ette kindlalt ebaõnnestuvat tuumakõnet.
- Iga plokk arvutatakse alates `off + juba saadetud` pikkusega, mis ei ületa `SendFileHost::TRANSFER_MAX`-i; pärast iga ootust analüüsitakse sihtkirjeldajat uuesti ning suletud käsitleja ei anna vanat kirjeldajat tuumale üle.
- Esmalt liidetakse kokku selle sammuga edasiminek ja alles seejärel kontrollitakse faili lõppu: kui kõne õnnestub, kuid edasiminekut ei toimu, lõpetatakse juba saadetud mahu põhjal.
- `EINTR` korral proovitakse kohe uuesti, `WouldBlock` korral puhastatakse kirjutamiskättesaadavuse märk ja oodatakse järgmisse tsüklisse; ülejäänud vead lükatakse ülespoole.
- Tagapõhi pakub ainult `SendFileHost::TRANSFER_MAX`-i ja `send_file_step`-i: esimene määrab ühe ploki ülempiiri, teine tagastab tuumakõne tulemuse ja selle edasi liikunud baitide arvu; signaalist põhjustatud katkestused edastatakse samuti muutumatult ning klassifitseerimise teeb valmis skelett.

### Tagapõhja ühendamine

`ReactorHost` kirjeldab ainult registreerimist, kirjutamisvalmiduse seiret, taastekasutusankureid ja platvormipoliitikat; `ReactorInner` säilitab jagatud oleku ja nõrgad taastekasutusankurid. Pärast iga tagapõhja `ReactorHost`-i rakendamist genereerib see crate voo-, andmepaketi- ja Unixi-domääni toimingud üheainsa instantsina.

`tcp_driver_impl!`, `udp_driver_impl!` ja `net_driver_impl!` genereerivad `*Driver` edasi suunamise rakendused; tagaosas säilitatakse ainult avalikud käepidemed, platvormi süsteemikutsed ja mõned haakpunktid; omaks võtmisel toimuvate deskriptorite optimeerimise eest vastutab `ReactorHost::tune_adopted`, mis vaikimisi ei tee ühtegi muudatust. Unixi domeeni ja failisüsteemi lepingud genereerivad `uds_driver_impl!` ning `hio_fsblock::fs_driver_impl!`.

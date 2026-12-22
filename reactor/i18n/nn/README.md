# hio_reactor

hio-sokkelmotoren som backendane i klargjordsmodus delar, gjenbrukt frå Linux `epoll` og macOS `kqueue`: klargjordscache for éin kjerne, generasjonsbaserte klargjordstabellar, alle operasjonar for straumar / datagram / Unix-domene, og tilbakeleveringshookar for den forvalta bufrerpoolen.

Klargjordsventa, `EAGAIN`-gjenforsøk, avkoding av metadata i batchar og logikken for leige av bufrer er heilt identisk for begge backendane; skilnadene ligg berre i registreringskalla og nokre få strategikonstantar. Når motoren er samla éin stad, inneheld backendane berre hendingsslynga, dei offentlege handtattypene og plattformsystemkalla.

## Hovudtrekk

- Klagjordscache for éin kjerne: kvar sokkel har ein eigen cache med klargjordsbitar og vekkjarar; den varme stien les handtattar direkte, utan å låne drivaren eller slå opp i tabellar; slynga inneheld berre svake plasser som omformar kjernehendingsar til handtattar.
- Segmentert generasjonsbasert klargjordstabell: plasser vert tildelte i segment à `READY_PER_SEG`, generasjonstalet aukar og slår over for å hindre at gamle hendingar treff gjenbrukte plasser; ledige segment i enden vert kutta under gjeninnhenting, medan ledige segment midt i tabellen vert gjenbrukte på staden; aktive slynger vert ikkje vekte av gjeninnhetingstidtakaren.
- Statisk monomorfiseringsbasert tilgang: `ReactorHost` skildrar berre registrering, oppsett av skriveklarging, gjeninnhentingshookar og plattformstrategiar; delte typar som `Sock<H>` og `SockReadyTable` vert monomorfiserte for kvar backend under kompilering, utan dynamisk distribusjon.
- Einheitsleg protokollimplementasjon: straumar, datagram, Unix-domene, utvidingsalternativ og overføring av skildrar med `SCM_RIGHTS` skrivast berre éin gong; backendane treng berre å referere makroane `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!` og `net_driver_impl!`; kontraktsvidareføring vert generert under kompilering.
- Plattformskilnader samla: Linux sin skriveklarging ved behov, `MSG_NOSIGNAL` og `MSG_CMSG_CLOEXEC`, saman med Darwin sine permanente dobbeltfilter, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev`, vert alle samla i konstantar i `ReactorHost` og hookar i `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` deklarerer berre éin øvre grense per gang og eitt kjerneanrop.
- Forvalta bufrer vert verande på kjernen dei høyrer til: bufrerpoolen registrerer berre svake gjeninnhentingshookar (`hio_slab::WeakHookList`); dei faktiske blokkane eig framleis poolen og vert gjeninnheta på kjernen der dei vart oppretta; ledige samband tek ikkje opp lesabufrer.
- Datagram med fast samband: `udp_send_connected` / `try_send_connected` utelèt destinasjonsadressa og nyttar `send` direkte, slik at `EISCONN` på sokklar med fast samband vert unngått.
- Motpartscache: oppretting og `udp_connect` lagrar motparten til datagram-sokklar med fast samband; ved sending vert han brukt til å kontrollere destinasjonsadressa, slik at `getpeername` ikkje treng kallast kvar gong; ved mislykka oppretting vert kjernen lese på nytt, slik at cachen berre speglar den faktiske tilstanden.
- Sentralisert finjustering av datagram: `SockReady` lagrar GSO-sonderingstilstanden til Linux `UdpAux`; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` og `dont_frag_ok` vert sende vidare til `hio_posix::udp` og `hio_posix::net`, slik at begge backendane får same konklusjon for den same sokkelen.
- Spekulativ rask leseveg: når den forvalta kjernelesinga framleis er gyldig i cachen, vert det først prøvd å lese før køyinga stansar; data som blir verande att etter at heile vindauget er fullt, treng ikkje vente på neste kjernehending; avviste endringar i interesse vert framleis rapporterte som feil først.

## Funksjonsportar

- Tom som standard: `ReactorInner` (er i tom tilstand når nettverksdelen ikkje er med)
- `net` (slår òg på `hio_posix/net`, `hio_buf`, `hio_slab` og `libc`): `ReactorHost`, `Sock`, `UnboundSock`, klargjordstabell, straumbasert sending og mottak og utvidingsalternativ
- `tcp` (slår òg på `net`, `hio_posix/tcp` og `hio_posix/fs`): TCP-binding / -lytting / -oppretting, forvalta mottak, hashebasert sending og mottak, `StreamVecHost` og rammeverket for filsending `send_file_range`
- `udp` (slår òg på `net` og `hio_posix/udp`): datagramsending og -mottak, batchvindauge, ECN, GSO (Linux; macOS har ein tilsvarande tom operasjon), `UdpBatchHost`
- `uds` (slår òg på `net` og `hio_posix/uds`): Unix-domenebinding / -oppretting / -lytting og overføring av skildrar med `SCM_RIGHTS`

Ingen modular vert kompilerte for ikkje-Unix-mål, men crate-en kan framleis byggjast normalt, noko som gjer det enkelt å gjennomføre partielle kontroller over heile arbeidsområdet.

## Filoppbygging

- `src/lib.rs`: modulorganisering og plattformportar.
- `src/host.rs`: kontrakten til `ReactorHost` og den delte tilstanden i `ReactorInner`.
- `src/ready.rs`: cachen `SockReady` (inkludert GSO-sonderingstilstanden til Linux og motpartscachen for datagram), avkoding av `ReadyEvent` og den generasjonsbaserte tabellen `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, opning / innlemming / lukking av sokklar, klaringsvente, forvalta bufrerpool og tilgang til motpartscachen.
- `src/op.rs`: den felles slynga for gjenforsøk ved klarging for alle sokkeloperasjonar (klargjordsbit → systemanrop → `EINTR`-gjenforsøk / `EAGAIN`-stans).
- `src/send_file.rs`: hookane til `SendFileHost` og `send_file_range`; validering av filintervall, tilbaketrekking av skrivbare bitar, opphoping av korte overføringar, fastslåing av filslutt og feilklassifisering er alle samla her.
- `src/tcp.rs`: straumoperasjonar og hashebaserte sendehookar for `StreamVecHost`.
- `src/udp.rs`: batchtabell for datagram, ECN-avkoding, GSO-vindauge, sending med fast samband og hookane til `UdpBatchHost`.
- `src/uds.rs`: Unix-domeneoperasjonar for straumar.
- `src/net_ext.rs`: utvidingsalternativ for sokklar, ikkje-konsumerande peik og hashebaserte datagram.
- `src/uds_pass.rs`: overføring av skildrar med `SCM_RIGHTS`.
- `tests/unit/ready.rs`: einingstestar for klargjordscachen og den generasjonsbaserte plass-tabellen; `tests/ready.rs`, `tests/udp.rs` og `tests/tcp_vec.rs` dekkjer dei offentlege vegane.

## Bruk og grensesnitt

Følgjande døme krev at funksjonen `net` er slått på:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Opne ein sokkel som enno ikkje er knytt til ein sløyfe; kan flyttast på tvers av trådar til målkjernen og deretter overtakast.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Sokkelhandtak

`UnboundSock` representerer ein enno ikkje registrert deskriptor som kan flyttast på tvers av trådar; `sock_adopt` tek over på målkjernen, medan `sock_from_std_tcp` og `sock_from_std_udp` tek over handtak frå standardbiblioteket. `Sock<H>` høyrer berre til éin kjerne, `ready` gjev attende den medførde klarheitsbufringa, og `belongs_to` verifiserer tilhøyrsla.

### Klarheitsliste

`SockReadyTable` lagrar handtak i segmenterte spor med nøklar; `ReadyKey` kodar nøklar for kjernehendingar; `SockReady` bufrar bitar for lese- og skriveklarheit, EOF og feil, og den varme stien les direkte frå handtaket utan å låne drivaren.

### Send fil

`tcp`-funksjonaliteten må aktiverast. `send_file_range` sender eit filintervall til ein strømsokkel, éin blokk per kjernelåne, utan at nyttelasta går gjennom brukarrommet:

- Kontrollen av handtakstilhøyrsla og lukking skjer før all venting: Dersom handtaket ikkje høyrer til denne sløyfa, eller deskriptoren allereie er lukka, blir det rapportert feil direkte.
- Berre strømsokklar godkjennest; handtak for datagrammar returnerer `InvalidInput`.
- Null lengd gjev `Ok(0)` før innklemminga: `sendfile` tolkar null lengd som sending til slutten av fila, og dette kan ikkje overlatast til kjernen. Derfor blir det heller ikkje rapportert feil når forskyvinga er utanfor området, men lengda er null.
- Lengda blir avgrensa til det attverande representable området for det signerte forskyvingsverdien i kjernen. Dersom forskyvinga overstig dette området, blir det rapportert feil; dersom lengda etter avgrensinga er null, blir òg her `Ok(0)` gjeve.
- I kvar runde blir det først kontrollert om skrivebiten i bufringa er sett; venting på skriveklarheit skjer berre dersom den ikkje er klar. Falske oppvakingar fører dermed ikkje til eit kjernelåne som uansett ville ha mislykkast.
- Kvar blokk blir rekna frå `off + sendt`, og lengda overstig ikkje `SendFileHost::TRANSFER_MAX`. Etter kvar venting blir måldeskriptoren tolka på nytt, og eit lukka handtak sender ikkje den gamle deskriptoren til kjernen.
- Framdrifta i dette steget blir først lagd til før det blir vurdert om fila er slutt. Dersom anropet lukkast utan å flytte fram, blir operasjonen avslutta basert på kor mykje som allereie er sendt.
- `EINTR` blir forsøkt på nytt direkte, `WouldBlock` tømmer skrivebiten og ventar til neste runde, medan andre feil blir sendt vidare oppover.
- Bakenden tilbyr berre `SendFileHost::TRANSFER_MAX` og `send_file_step`: Førstnemnde er øvre grense for éin blokk, og sistnemnde gjev attende resultatet frå kjernelånet og talet på byte som vart flytta fram. Signalavbrot blir òg rapportert uendra, medan klassifiseringa blir utført heilt av rammeverket.

### Bakendtilkopling

`ReactorHost` beskriver berre registrering, oppsett av skriveklarheitsvarsel, oppryddingskrokar og plattformstrategiar; `ReactorInner` lagrar delt tilstand og svake oppryddingskrokar. Når kvar bakend implementerer `ReactorHost`, blir operasjonar for straumar, datagrammar og Unix-område genererte som éin monomorfisk instans av denne crate-en.

`tcp_driver_impl!`, `udp_driver_impl!` og `net_driver_impl!` genererer videresendingimplementasjonar for `*Driver`. Bakenden beheld berre offentlege handtak, plattformbaserte systemkall og nokre få krokar. Justeringa av deskriptoren ved overtaking blir handsama av `ReactorHost::tune_adopted`, som standard ikkje gjer nokon endringar. Kontraktane for Unix-område og filsystem blir genererte av `uds_driver_impl!` og `hio_fsblock::fs_driver_impl!`.

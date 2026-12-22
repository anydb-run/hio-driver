# hio_reactor

hio er den delte sokkelmotoren for klarhetsbaserte backend-systemer, gjenbrukt fra Linux `epoll` og macOS `kqueue`: klarhetscaching for ett kjerne, generasjonsbaserte klarhetstabeller, alle operasjoner for strømmer / datagrammer / Unix-domener, samt tilbakeleveringshaker for hostede buffertbassenger.

Logikken for klarhetsventing, `EAGAIN`-gjenforsøk, batchavkoding av metadata og buffeleie er identisk for de to backendene. Forskjellene begrenser seg til registreringsanrop og enkelte policykonstanter. Når motoren er samlet på ett sted, beholder backendene bare hendelsessløyfen, de eksponerte håndtattypene og plattformens systemanrop.

## Hovedegenskaper

- Klarhetscaching for ett kjerne: Hver sokkel har sin egen cache med klarhetsbit og vekker. Den varme veien leser håndtattet direkte, uten å låne fra drivprogrammet eller slå opp i tabeller; sløyfen beholder bare svake plasser som gjenoppretter håndtatt fra kjernehendelser.
- Segmentert, generasjonsbasert klarhetstabell: Plasser allokeres i segmenter på `READY_PER_SEG`, og generasjonen øker og slår over for å hindre at gamle hendelser treffer gjenbrukte plasser. Tomme segmenter i enden avskjæres under gjeninnhenting, mens tomme segmenter i midten gjenbrukes på stedet; aktive sløyfer vekkes ikke av gjeninnhentingsklokken.
- Statisk instansiering ved tilgang: `ReactorHost` beskriver bare registrering, oppsett av skriveklarhetsvarsler, gjeninnhentingshaker og plattformpolicy. Delte typer som `Sock<H>` og `SockReadyTable` instansieres ved kompilering for hver backend, uten dynamisk distribusjon.
- En enhetlig protokollimplementasjon: Strømmer, datagrammer, Unix-domener, utvidede alternativer og overføring av `SCM_RIGHTS`-deskriptorer skrives bare én gang. Backendene trenger bare å referere til makroene `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!` og `net_driver_impl!`; kontraktsvidersendelsen genereres ved kompilering.
- Samlede plattformforskjeller: Linux' klarhetsaktivering ved behov, `MSG_NOSIGNAL` og `MSG_CMSG_CLOEXEC`, samt Darwins permanente doble filtre, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` samles alle i konstanter i `ReactorHost` og haker som `UdpBatchHost` / `StreamVecHost` / `SendFileHost`. `SendFileHost` deklarerer bare en øvre grense per gang og ett enkelt kjerneanrop.
- Hostede buffere blir på sin kjerne: Buffertbassenger registrerer bare svake gjeninnhentingshaker (`hio_slab::WeakHookList`); de faktiske blokkene eies fortsatt av bassenget og gjeninnhentes på kjernen der de ble opprettet. Ledige forbindelser bruker ikke lesingbuffere.
- Datagrammer med etablert forbindelse: `udp_send_connected` / `try_send_connected` utelater destinasjonsadressen og bruker direkte `send`, slik at `EISCONN` på sokler med etablert forbindelse unngås.
- Motpartscache: Etter overtakelse og `udp_connect` registreres motparten for datagrammesokler med etablert forbindelse. Ved sending brukes den til å validere destinasjonsadressen, slik at `getpeername` ikke må kalles hver gang. Ved mislykket tilkobling leses kjernestatusen på nytt, slik at cachen bare gjenspeiler den faktiske tilstanden.
- Sentralisert finjustering av datagrammer: `SockReady` lagrer GSO-sonderingsstatusen til Linux' `UdpAux`. `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` og `dont_frag_ok` videresendes til `hio_posix::udp` og `hio_posix::net`, slik at begge backendene får samme konklusjon for den samme sokkelen.
- Spekulativ hurtigvei for lesing: Når kjernens klare status for mottak fortsatt er gyldig i cachen, prøver hostede mottak først å lese før de går i ventetilstand. Data som blir igjen etter at hele vinduet er lest, trenger ikke vente på neste kjernehendelse; avviste endringer i interesse blir likevel først rapportert som feil.

## Egenskapsbrytere

- Standard er tom: `ReactorInner` (er i tom tilstand når nettverksdelen ikke er inkludert)
- `net` (aktiverer samtidig `hio_posix/net`, `hio_buf`, `hio_slab` og `libc`): `ReactorHost`, `Sock`, `UnboundSock`, klarhetstabeller, strømvis sending og mottak samt utvidede alternativer
- `tcp` (aktiverer samtidig `net`, `hio_posix/tcp` og `hio_posix/fs`): TCP-binding, -lytting og -tilkobling, hostet mottak, hasjbasert sending og mottak, `StreamVecHost` samt rammeverk for filsending med `send_file_range`
- `udp` (aktiverer samtidig `net` og `hio_posix/udp`): sending og mottak av datagrammer, batchvinduer, ECN, GSO (Linux; macOS utfører en ekvivalent tom operasjon) og `UdpBatchHost`
- `uds` (aktiverer samtidig `net` og `hio_posix/uds`): binding, tilkobling og lytting for Unix-domener samt overføring av `SCM_RIGHTS`-deskriptorer

For mål som ikke er Unix, kompileres ingen moduler. Crate-en kan likevel bygges normalt, noe som gjør det enkelt å utføre snittkontroller i hele arbeidsområdet.

## Filstruktur

- `src/lib.rs`: modulorganisering og plattformbrytere.
- `src/host.rs`: kontrakten for `ReactorHost` og delt tilstand i `ReactorInner`.
- `src/ready.rs`: cachen `SockReady` (inkludert Linux' GSO-sonderingsstatus og datagrammotpartscache), avkoding av `ReadyEvent` og den generasjonsbaserte tabellen `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, åpning, overtakelse og lukking av sokler, klarhetsventing, hostede buffertbassenger og tilgang til motpartscachen.
- `src/op.rs`: den delte sløyfen for gjenforsøk ved klarhet for alle sokkeloperasjoner (klarhetsbit → systemanrop → `EINTR`-gjenforsøk / `EAGAIN`-venting).
- `src/send_file.rs`: haken `SendFileHost` og `send_file_range`. Validering av filintervaller, tilbaketrekking av skrivbare posisjoner, opphopning av korte overføringer, fastslåelse av filslutt og feilklassifisering er samlet her.
- `src/tcp.rs`: strømoperasjoner og den hasjbaserte sendehaken `StreamVecHost`.
- `src/udp.rs`: tabeller for batchvis datagrammehåndtering, ECN-avkoding, GSO-vinduer, sending med etablert forbindelse og haken `UdpBatchHost`.
- `src/uds.rs`: strømoperasjoner for Unix-domener.
- `src/net_ext.rs`: utvidede sokkelalternativer, ikke-forbrukende peiling og hasjbaserte datagrammer.
- `src/uds_pass.rs`: overføring av `SCM_RIGHTS`-deskriptorer.
- `tests/unit/ready.rs`: enhetstester for klarhetscachen og den generasjonsbaserte plass-tabellen; `tests/ready.rs`, `tests/udp.rs` og `tests/tcp_vec.rs` dekker de eksponerte veiene.

## Bruk og grensesnitt

Følgende eksempel krever at egenskapen `net` er aktivert:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Åpne en sokkel som ennå ikke er tildelt en løkke; kan flyttes over tråder til målkerne og deretter adopteres.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Sokkelsk nøkkel

`UnboundSock` representerer en ennå ikke registrert deskriptor, kan flyttes over tråder; `sock_adopt` adopterer på målkerne, `sock_from_std_tcp` og `sock_from_std_udp` overtar standardbibliotekets sk nøkler. `Sock<H>` tilhører bare én kjerne, `ready` returnerer den medfølgende readycachen, `belongs_to` validerer tilhørighet.

### Readytabell

`SockReadyTable` lagrer sk nøkler med segmenterte slots og koder; `ReadyKey` koder kjernens hendelsknapp; `SockReady` cacher readytilstand for les/skriv, EOF og feilbit. Den varme stien leser sk nøkkel direkte uten å låne driveren.

### Send fil

Må aktivere `tcp`-funksjonen. `send_file_range` sender filintervaller til en stream-sokkel, én kjernekall per blokk, lasten passerer ikke brukerrommet:

- Sk nøkkel-tilhørighet og lukkekontroller utføres før ethvert vent: hvis sk nøkkel ikke tilhører denne løkken, eller deskriptoren er allerede lukket, rapporteres feil umiddelbart.
- Bare stream-sokkeler aksepteres; datagram-sokkeler returnerer `InvalidInput`.
- Null lengde returnerer `Ok(0)` før klipping: `sendfile` tolker null lengde som sending til filens slutt, så den kan ikke overleveres til kjernen; derfor rapporteres ikke feil selv når forskytingen er ute for område men lengden er null.
- Lengden klippes til det gjenværende representerte intervallet for kjernens signerte forskytinger; når forskytingen overskrider dette intervallet rapporteres feil, og hvis klippen gir null returneres likevel `Ok(0)`.
- Hvert runde sjekkes først readycachens skrivbit; hvis ikke klar venter man på skrivityp; feilaktige våkninger unngår et kjernekall som er satt til å feile.
- Hver blokk starter ved `off + sendt`, lengden overskrider ikke `SendFileHost::TRANSFER_MAX`; hvert runde gjengjengir man målbeskrivelsen etter ventingen, slik at lukkede sk nøkler ikke leverer gamle beskrivelser til kjernen.
- Fremdriften for dette steget akkumuleres før filslutt sjekkes: ved vellykket kall uten fremdrift avsluttes med sendt mengde.
- `EINTR` gjentas direkte, `WouldBlock` rydder skrivbiten og stopper til neste runde, øvrige feil rapporteres videre.
- Bakenden leverer bare `SendFileHost::TRANSFER_MAX` og `send_file_step`: forste er blokkens øvre grense, andre returnerer kjernens resultat og antall bytes som ble fremdrifet; signalavbrott rapporteres også uendret, klassifisering håndteres jevnt av rammen.

### Baktkopling

`ReactorHost` beskriver bare registrering, skrivready-oppsett, gjenopptakingskrok og plattformasstrategi; `ReactorInner` lagrer delt tilstand og svak gjenopptakingskrok. Når hver backend implementerer `ReactorHost`, genereres strøm-, datagram- og Unix-domain-operasjoner monomorpist av dette crate-et.

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` genererer `*Driver`-videresendingsimplementasjoner; bakenden beholder bare offentlige sk nøkler, plattformas systemkall og noen få krokk; deskriptorjustering ved adopsjon håndteres av `ReactorHost::tune_adopted`, som som standard ikke foretar noen endringer. Unix-domain og filsystems kontrakt genereres av `uds_driver_impl!` og `hio_fsblock::fs_driver_impl!`.

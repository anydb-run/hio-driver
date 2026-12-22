# hio_reactor

hio's sokkelmotor til deling mellem klarhedsbaserede backends, genbrugt fra Linux `epoll` og macOS `kqueue`: klarhedscache for én kerne, generationstabel over klarhedsstatus, alle operationer for strømme / datagrammer / Unix-domæner samt returneringshooks for den hostede bufferpulje.

De to backends' klarhedsventer, `EAGAIN`-gentagelser, batch-afkodning af metadata og bufferudlejningslogik er fuldstændig identiske; forskellen ligger kun i registreringskaldene og få policykonstanter. Når motoren er samlet ét sted, beholder backenden kun begivenhedssløjfen, de offentlige handle-typer og platformens systemkald.

## Kernegenskaber

- Klarhedscache for én kerne: Hver sokkel har sin egen cache med klarhedsbit og vækker. Den varme sti læser direkte fra handle og låner hverken drivere eller slår op i tabeller. Sløjfen beholder kun svage slots, der oversætter kernebegivenheder tilbage til handles.
- Segmenteret generationsoptimeret klarhedstabel: Slots allokeres i segmenter på `READY_PER_SEG`. Generationstallet øges og omslynges, så gamle begivenheder ikke rammer genbrugte slots. Ledige segmenter i enden afkortes i genvindingsrunden; ledige segmenter i midten genbruges på stedet, så aktive sløjfer ikke vækkes af genvindingsuret.
- Statisk singleton-tilslutning: `ReactorHost` beskriver kun registrering, opsætning af skriveklarhed, genvindingshooks og platformspolitik. Delte typer som `Sock<H>` og `SockReadyTable` singletoniseres ved kompilering for hver backend — uden dynamisk distribution.
- Enfaldig protokollimplementering: Strømme, datagrammer, Unix-domæner, udvidede muligheder og overførsel af `SCM_RIGHTS`-beskrivere skrives kun én gang. Backenden skal blot referere makroerne `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`; kontraktvideregivelsen genereres ved kompilering.
- Platformsforskelle samlet ét sted: Linux' skriveklarhed efter behov, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC` samt Darwins permanente dobbelte filtre, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` konvergerer alle til konstanter i `ReactorHost` og hooks i `UdpBatchHost` / `StreamVecHost` / `SendFileHost`. `SendFileHost` deklarerer kun en øvre grænse pr. kald og ét enkelt kernekald.
- Hostede buffere forbliver på den tilhørende kerne: Bufferpuljen registrerer kun svage genvindingshooks (`hio_slab::WeakHookList`). De faktiske blokke ejes fortsat af puljen og genvindes på den kerne, hvor de blev oprettet. Ledige forbindelser optager ikke læsebuffere.
- Datagrammer med etableret forbindelse: `udp_send_connected` / `try_send_connected` udelader destinationsadressen og bruger direkte `send`, så `EISCONN` undgås på sokler med etableret forbindelse。
- Modpart-cache: Ved overtagelse og `udp_connect` registreres modparten for datagram-sokler med etableret forbindelse. Ved afsendelse bruges den til at kontrollere destinationsadressen, så `getpeername` ikke kaldes hver gang. Ved forbindelsesfejl læses kernen på ny; cachen afspejler kun den faktiske tilstand.
- Centraliseret finjustering af datagrammer: `SockReady` gemmer GSO-sonderingstilstanden fra Linux' `UdpAux`. `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` og `dont_frag_ok` videresendes til `hio_posix::udp` og `hio_posix::net`, så begge backends når frem til samme konklusion for den samme sokkel.
- Spekulativ hurtig læsesti: Den hostede modtagning prøver at læse først og ventefærdiggør derefter, når den cachelagrede kerneklarhed for læsning stadig er gyldig. Data, der efterlades efter at hele vinduet er læst, behøver ikke vente på næste kernebegivenhed. Afviste ændringer af interesse meddeles stadig først som fejl.

## Funktionssikring

- Standard er tom: `ReactorInner` (er en tom tilstand, når netværksdelen ikke medtages)
- `net` (aktiverer samtidig `hio_posix/net`, `hio_buf`, `hio_slab` og `libc`): `ReactorHost`, `Sock`, `UnboundSock`, klarhedstabeller, strømme-afsendelse og -modtagelse samt udvidede muligheder
- `tcp` (aktiverer samtidig `net`, `hio_posix/tcp` og `hio_posix/fs`): TCP-binding, -lytning og -forbindelse, hostet modtagelse, vektorbaseret afsendelse og modtagelse, `StreamVecHost` samt skelettet `send_file_range` til filafsendelse
- `udp` (aktiverer samtidig `net` og `hio_posix/udp`): Datagramafsendelse og -modtagelse, batchvinduer, ECN, GSO (Linux; macOS udfører en ækvivalent tom operation), `UdpBatchHost`
- `uds` (aktiverer samtidig `net` og `hio_posix/uds`): Unix-domænebinding, -forbindelse og -lytning samt overførsel af `SCM_RIGHTS`-beskrivere

Ingen moduler kompileres for ikke-Unix-mål, men crate'et kan stadig bygges normalt, hvilket gør det nemt at udføre slicesekseringer over hele arbejdsområdets filer.

## Filstruktur

- `src/lib.rs`: Modulorganisering og platformssikring.
- `src/host.rs`: `ReactorHost`-kontrakten og den delte tilstand i `ReactorInner`.
- `src/ready.rs`: `SockReady`-cachen (inkl. Linux' GSO-sonderingstilstand og datagram-modpart-cache), afkodning af `ReadyEvent` samt den generationsoptimerede `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, åbning, overtagelse og lukning af sokler, klarhedsventer og den hostede bufferpulje, adgang til modpart-cache.
- `src/op.rs`: Den fælles klarhedsgentagelsessløjfe for alle sokkeloperationer (klarhedsbit → systemkald → gentagelse ved `EINTR` / venten ved `EAGAIN`).
- `src/send_file.rs`: `SendFileHost`-hooken og `send_file_range`. Validering af filintervaller, tilbagetrækning ved skrivbare bits, akkumulering af korte overførsler, bestemmelse af filslutning og fejlklassificering er alle samlet her.
- `src/tcp.rs`: Strømoperationer og vektorbaserede afsendelseshooks i `StreamVecHost`.
- `src/udp.rs`: Batchtabeller for datagrammer, ECN-afkodning, GSO-vinduer, afsendelse med etableret forbindelse samt `UdpBatchHost`-hooken.
- `src/uds.rs`: Strømoperationer for Unix-domæner.
- `src/net_ext.rs`: Udvidede sokkelindstillinger, ikke-forbrugende peeking og vektorbaserede datagrammer.
- `src/uds_pass.rs`: Overførsel af `SCM_RIGHTS`-beskrivere.
- `tests/unit/ready.rs`: Enhedstest for klarhedscachen og den generationsoptimerede slotstabel. `tests/ready.rs`, `tests/udp.rs` og `tests/tcp_vec.rs` dækker de offentlige stier.

## Brug og grænseflader

Følgende eksempel kræver, at funktionen `net` er aktiveret:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Åbn et socket, der endnu ikke er tilknyttet en eventloop, og som kan migreres tværgående tråde til en målcore, hvorefter det adopteres.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Socket-håndtag

`UnboundSock` repræsenterer en ikke-registreret deskriptor, som kan flyttes tværgående tråde; `sock_adopt` adopterer på målcoren, `sock_from_std_tcp` og `sock_from_std_udp` overtager standardbibliotekets håndtag. `Sock<H>` tilhører kun én core, `ready` returnerer det indbyggede ready-cache, `belongs_to` validerer tilhørsforholdet.

### Ready-tabel

`SockReadyTable` gemmer håndtag via segmenterede slots og koder, `ReadyKey` koder kerne-eventnøglen; `SockReady` cacherer læse/skrive-klar, EOF og fejlbits. Varmpath læser direkte fra håndtaget og låner ikke driveren.

### Send fil

Kræver, at `tcp`-featuren er aktiveret. `send_file_range` sender et filinterval ind i en stream-socket, ét systemkald pr. blok, payload passerer ikke gennem brugerrummet:

- Håndtagstilhørsforhold og lukningstjek foregår før enhver vent: hvis håndtaget ikke tilhører denne loop eller deskriptoren er allerede lukket, returneres en fejl umiddelbart.
- Accepterer kun stream-socket; datagram-håndtag returnerer `InvalidInput`.
- Nul-længde returnerer `Ok(0)` før inddragelse: `sendfile` tolker nul-længde som send til filens ende, så det kan ikke overlades til kerne, derfor gives ingen fejl selv når offset er uden for intervallet men længde er nul.
- Længden inddrages ift. kernens signede offset's resterende repræsenterbare interval; hvis offset overskrider dette interval returneres en fejl, og inddraget nul-længde returnerer ligeledes `Ok(0)`.
- Hver runde tjør den cacherede skrivebare bit først; vent på skriv-klar foregår kun ved mangel, så falske opvågninger ikke udløser et systemkald, der er dømt til at fejle.
- Hver blok starter fra `off + antalsendte`, længden overskrider ikke `SendFileHost::TRANSFER_MAX`; efter hver ventning gen-parses mål-deskriptoren, så lukkede håndtag ikke afleverer et gammelt deskriptor til kerne.
- Fremskridt for trinnet akkumuleres først, derefter tjør filens ende: hvis kalldet lykkedes men ikke fremskredt, afslut baseret på den sendte mængde.
- `EINTR` genforsøger direkte, `WouldBlock` rydder skrivebare bit og parkerer til næste runde, øvrige fejl kastes op.
- Backend leverer kun `SendFileHost::TRANSFER_MAX` og `send_file_step`: forrige er blokens øvre grænse, sidste returnerer systemkaldets resultat og de fremskredne bytes; signal-interruption rapporteres ligeledes uændret, og kategorisering forenes af skellet.

### Backend-integration

`ReactorHost` beskriver kun registrering, skriv-klar opstilling, genopretningshooks og platform-strategi; `ReactorInner` gemmer delt tilstand og svage genopretningshooks. Når hver backend implementerer `ReactorHost`, genereres stream-, datagram- og Unix-domæneoperationer monomorfiseret af dette crate.

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` genererer `*Driver`-forward-implementationer; backend bevarer kun offentlige håndtag, platform-systemkald og få hooks. Deskriptoroptimering ved adoption håndteres af `ReactorHost::tune_adopted`, som standard uden ændringer. Unix-domæne og filsystemets kontrakt genereres af `uds_driver_impl!` og `hio_fsblock::fs_driver_impl!`.

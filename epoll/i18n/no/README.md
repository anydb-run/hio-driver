# hio_epoll

Kjapphetsbasert Linux-backend for hio-runtime. Den bærer en enkeltkjernet hendelsesløkke via én `epoll`-deskriptor, og tilbyr tverrtrådsoppvåkning, topologi og klokke, sokkelkjapphetsstyring, TCP, UDP, Unix-domensokler, filoperasjoner, signalovervåking og `sendfile`-sending.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) kan brukes direkte, eller i automatisk modus falle tilbake til denne crate-en når kjernen ikke støtter `io_uring` (f.eks. under 5.1) eller når containerrettighetene er begrensede. Begge deler det samme settet av offentlige typer og [hio_trait](https://docs.rs/hio_trait)-drivkontrakten, slik at protokollene på øverste nivå ikke trenger å kjenne til den faktiske backenden.

`epoll` kan ikke drive vanlige filer; diskrelaterte kall overføres til en delt diskpool-tråd som startes ved behov, og fullføringshendelser returneres til hendelsesløkken via oppvåkning.

## Kjerneegenskaper

- Enkel-deskriptor-hendelsesløkke: `epoll_create1` oppretter løkken, `epoll_pwait2` henter klarhendelser med nanosekundtimeout (gamle kjerner faller tilbake til `epoll_wait` avrundet opp til millisekunder), maks 128 hendelser per runde, 32 slott beholdes etter inaktiv gjenhenting.
- Kantutløst: Når en sokkel overtas, registreres leseinteressen `EPOLLIN | EPOLLET | EPOLLRDHUP` én gang; kantene på lesesiden rapporterer bare reelle tilstandsforandringer. `EPOLLET` virker per registrert element, ikke per hendelsesbit, og derfor er også skriveinteressen `EPOLLOUT` kantutløst: den føyes inn i samme registrering når skriveren for første gang stopper, og forblir deretter på plass. Deretter, hver gang en skriving møter `EAGAIN`, rapporterer kjernen en ny skrivbar kant; i stabil stans utløses det ikke lenger `EPOLL_CTL_MOD`. Per sokkel lagres det interessepaternen kjernen allerede har registrert, og registreringen endres bare ved første pålegging. Dersom endringen mislykkes, ryddes den hurtiglagrede beredskapsbiten og feilen videreføres til neste venting; den behandles aldri som beredskap.
- Leside klar-cache-porte: Når et lese er kortere enn bukkens kapasitet, beviser det at sokkelen er tømt, og `RD_READY` / `RD_ASSUMED` slettes umiddelbart; neste mottak stopper i `epoll_pwait2`; ved fullt vindu beholdes cache-biten, kantriggert kjerne rapporterer ikke lenger samme lesbar tilstand gjentatt, cache-biten lar neste mottak gå rett inn i kjernen uten å bli fastlåst permanent. Null-bytes resultat (motpart delvis lukket) beholder også cache-biten, påfølgende lesninger returnerer fortsatt 0 direkte. Modull dokumentasjon angir denne invarianten: «tøm til `EAGAIN` eller behold fullt vindu».
- Beredskapsbuffer og generasjonskontroll: Håndtaket kapsler den delte motorens [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock` og inneholder direkte en `Rc<SockReady>`; den varme leseruten henter bitene fra bufferen uten å låne drivstoffet eller slå opp i tabellen. `SockReadyTable` kontrollerer generasjonen til `ReadyKey` for hver plass; forsinkede kjernehendelser treffer ikke plasser som allerede er frigitt eller gjenbrukt.
- Delvis lukket og utløpt feilisolering: `EPOLLRDHUP` registreres som `RD_EOF`, indikerer kun at motparten har lukket skrivesiden, vekker ikke skrivevende; ved `WouldBlock` slettes cache-biten og utløpt `RD_ERR`, gjeldende feil rapporteres av neste `EPOLLERR`.
- Signalfri sending: `send`-stiene bærer alle `MSG_NOSIGNAL`, reset fra motpart returneres som feil, det oppstår ingen `SIGPIPE`.
- Sokkel-brusstråds: Når `DriverCfg.net_busy_poll_us` er ikke-null, stilles `SO_BUSY_POLL` engang for vedlagte sokler (inkludert `sock_from_std_tcp` / `sock_from_std_udp`), og `SO_INCOMING_CPU` stilles basert på kjernen den kallende tråden befinner seg på, slik at nettverksstacken holder mottaksinterript for denne sokkelen på samme kjerne. Når kjernen ikke støtter eller nekter noen av alternativene, beholdes standardinterriptstien, vedleggelse lykkes likevel.
- Tverrtrådsoppvåkning: `EpollWake` består av `eventfd` og delt `AwakeFlag`. Når målløkken kjører settes bare flagget, telleren skrives først når målet skal sovne; oppvåkning etter at løkken er lukket er en tom operasjon.
- Rengjort runde med null lån: Signalberedskap er cached i `EpollDriver`, uten lytting hopper hele runden over signaltilstandslån; fire trådslokke utsett frigjøringskøer sjekkes først for tomhet, tom runde gjør ingen svakreferanse-degradering og tar ingen kølån.
- Generasjonsbasert slotttabell gjenbruk: Slott for katalog/prosess/rå-deskriptor-lytting og monteringslytting vedlikeholdes av [hio_slab](https://docs.rs/hio_slab) sin `GenSlab`, lokalisert ved indeks og generasjon O(1), for sen kjernehendelse treffer aldri frislagte eller gjenbrukslote slott.
- Permanent delt registrering for overvåking: Drivstoffets egen katalogovervåking deler én `inotify`-beskriver. Den registreres én gang ved første bruk, og deretter bevæpnes bare den engangsinteressen på nytt; etter at ventingen er slutt legges det ikke til eller fjernes kjerneregistreringer. En ekstern `LinuxDirWatch` registrerer sin egen beskriver i en uavhengig plass ved hver venting og frigis sammen med beskriveren ved lukking; hver parallell kø har sin egen waker. Køen for forsinket frigjøring bærer eierskapet til beskriveren, slik at en forsinket avregistrering ikke ved en feil sletter en ny registrering som gjenbruker samme nummer.
- Gjenbruk av delt bunnplate: [hio_posix](https://docs.rs/hio_posix) tilbyr filtrådpool og sokkelhjelp, [hio_linux_sys](https://docs.rs/hio_linux_sys) tilbyr topologi, klokke, signalmotor, bulk-katalogskanning, prosessavledning, delt minne, filovervåking og rå-deskriptorpolling; begge Linux-ends deler samme implementasjon.
- Nullkopiering i kjernen: Når både `fs` og `tcp` er aktivert, implementeres `SendFileHost`. Via `libc::sendfile` sendes et filområde til en strømsokkel; den øvre grensen per operasjon er gitt av `TRANSFER_MAX` i kroken (1 MiB). Før hver blokk sjekkes den skrivbare biten i bufferen; det ventes bare hvis den ikke er klar. Når sendebufferten er full, videreføres overføringen i neste runde ved skriving beredskap.
- Synkron dekonstruksjon: `EpollSock` sin `Drop` registrerer interesser, gir tilbake slott, lukker deskriptor og vekker stoppete oppgaver på en avbrytingsikker måte i kallertråden; `EpollFile` deler deskriptor via `Rc<OwnedFd>`, pågående operasjoner holder hver sin klon, siste holder lukker. Øverste lag kaster håndteringene direkte via standard `sock_drop` / `file_drop`, frigjøring dispatcher ingen oppgaver.
- Ortogonale funksjonsskiver: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – hver med eget feature-flag, tilhørende primere importeres iht. behov; ikke-Linux-mål kan fortsatt kompileres.

## Feature-gating

- Standard tomme features: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (aktiverer i tillegg `hio_posix/net`, `hio_reactor/net`, `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, sokkelberedskap og `NetDriver` / `NetStdDriver`
- `tcp` (aktiverer i tillegg `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementasjon av `TcpDriver`, vektorisert sending og mottak, administrerte mottaksblokker leid per adaptiv størrelsesklasse
- `udp` (aktiverer i tillegg `net`, `hio_posix/udp`, `hio_reactor/udp`): implementasjon av `UdpDriver`, batchvis sending og mottak, ECN-sending og -mottak samt segmentert sending
- `uds` (aktiverer i tillegg `net`, `hio_posix/uds`, `hio_reactor/uds`): implementasjon av `UdsDriver`, stiebasierte og abstrakte navneromssokler
- `fs` (aktiverer i tillegg `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, delt bruk av motoren [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)
- `ktls` (aktiverer i tillegg `hio_linux_sys/ktls`): Når `tcp` også er aktivert, implementerer `EpollSock` `AsKtlsFd`. `ktls_supported` rapporterer deteksjonsresultatet, og `install_ktls` installerer sende- og mottaksnøkler via `install_ktls_stream`.
- `signal` (aktiverer i tillegg `hio_posix/signal`, `hio_linux_sys/signal`): `SignalDriver`, der signalhåndtaket er `LinuxSignal` fra `hio_linux_sys`.
- `shm` (aktiverer i tillegg `hio_linux_sys/shm`): `ShmDriver` og `EpollShm`
- `proc` (aktiverer i tillegg `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` og `proc_kill`
- `tty` (aktiverer i tillegg `hio_posix/tty`): `TtyDriver` og `EpollRawGuard`
- `watch` (aktiverer i tillegg `hio_linux_sys/watch`): `WatchDriver`, katalogovervåking, venting på prosessavslutning, venting på råbeskrivere og overvåking av monteringslisten via `EpollMountWatch`

Når både `fs` og `tcp` er aktivert, implementerer `EpollDriver` i tillegg `SendFileHost` og `SendFileDriver`.

## Filstuktur

- `src/lib.rs`: modulorganisasjon, feature-gating og offentlige eksporter fra crate-roten.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll`-hendelseløkke, delt tilberedningsstatus `ReactorInner`, draineringshjelp og `hio_slab::DeferQueue`-forsinket kø (skrivinteresseendringer, sokkel/lytterfrisett).
- `src/wake.rs`: `EpollWake` bestående av `eventfd` og `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost`-implementasjon, `NetDriver` / `NetStdDriver`-videresending til delte motor, samt leseside klar-cache-porte (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver`-videresending og `StreamVecHost` sin `MSG_NOSIGNAL` spredt sending.
- `src/udp.rs`: `UdpDriver`-videresending og `UdpBatchHost` sin pakke-for-pakke-fallback.
- `src/uds.rs`: `UdsDriver`-videresending; sti og abstrakt navnerom kodes av delte motor.
- `src/fs.rs`: opake `EpollFile`-håndtering, `FsBlockHost`-binding og `FsDriver`-videresending; generelle operasjoner tilbys av `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, scatter-gather lese/skrive, intervall-låser, lenker og tidsstempler.
- `src/fs_bulk.rs`: overfører hio_linux_sys bulk-katalogskanning og volumspørringer til diskpoolen for utførelse.
- `src/signal.rs`: `SignalDriver`, koblet til hio_linux_sys sin prosessnivå signalregistre.
- `src/watch.rs`: `WatchDriver` og `GenSlab`-basert token-slotttabell; katalog, prosessavsluttning og rå-deskriptorvent.
- `src/mount.rs`: Mount-tabellen lytter via `EpollMountWatch` og bruker en mountslot-tabell basert på `GenSlab`; for flerkanalsventing på samme lytter registreres én `hio_slab::wait::WaitSet` per venting. Ved avbrytelse fjernes bare den aktuelle ventingen, og når en hendelse ankommer, vekkes alle aktive ventinger.
- `src/proc.rs`: `ProcSpawnDriver`, bundet til hio_linux_sys sin prosessavledningsimplementasjon.
- `src/shm.rs`: `ShmDriver` og `EpollShm`.
- `src/splice.rs`: implementasjon av `SendFileHost`, med øvre grense på 1 MiB per operasjon og én `libc::sendfile`; `SendFileDriver` videresender til den delte grunnstrukturen `send_file_range`, mens gjenforsøk og tilbakehold håndteres i `hio_reactor`.
- `src/net_ext.rs`: `NetExtDriver` sin sokkeltilpassing og eksport av native håndtering.
- `src/uds_pass.rs`: flerdelt deskriptorpassing, `MAX_PASS_FD` og send/mottak-hjelp fra delte motor.
- `src/tty.rs`: terminal råmodus og dimensjonslese/skrive.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` og `epoll.rs` dekker tilberedningsport, slottavler og forsinkede køer; integrasjonstester ligger i rotmappen `tests/`.
- Topologi og klokke tilbys av hio_linux_sys, denne crateen eksporterer dem ikke på nytt.

## Bruk og grensesnitt

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Andre tråder kan klonne EpollWake og deretter kalle wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Basisdriver og tverrtrådsoppvåkning

- `EpollPlatform` implementerer `Platform`: `probe_topo` returnerer hio_linux_sys sin `LinuxTopo`, `new_driver` oppretter en `Rc<EpollDriver>` bundet til gjeldende tråd og en `EpollWake` som kan klonnes tverrtråds. `EpollDriver::new` er privat, konstruksjon går alltid via denne inngangen.
- `EpollDriver` implementerer `IoDriver`: `flush_submit` (klar-modellen har ingen innsendingskø, returnerer antallet signaler levert denne runden), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (returnerer `epoll`-deskriptor) og `local_wake`.
- `EpollDriver::cfg()` returnerer den gjeldende `DriverCfg`: Før konstruksjonen valideres parameterne. `SqPoll`, `IoPoll` og `napi` normaliseres til avbruddsventing, mens budsjettet for opptatt polling av sokker og `setup_tier` beholdes uendret. `register_aux_drain` registrerer en svakt referert hjelpetømhkrok. Når `fs` er aktivert, rapporterer `fs_pool_started` henholdsvis diskpuljen for denne syklusen, mens `fs_pool` starter den.
- `EpollWake` implementerer `RemoteWake`, `wake` kan kalles fra vilkårlig tråd. Håndteringen genereres av `new_driver`, kloner deler samme `eventfd`; kall etter at løkken er lukket er en tom operasjon.
- `hio_posix::aux::AuxDrain::drain` returnerer antall behandlet elementer denne runden. `submit_wait` tømmer registrerte kilder én gang før sovne og én gang etter retur, elementer skjøtt inn av kjernetråder trenger ikke vente på timer.

### Topologi og klokke

- hio_linux_sys sin `LinuxTopo` implementerer `Topology`, leser tillatne logiske CPU-er og tilbyr `pin_current` og `pin_verify` for kjernebinding.
- hio_linux_sys sin `LinuxClock` implementerer `Clock`, `now_ns` leser monotone klokke; `mono_now_ns` returnerer nanosekundtidsstempel for samme klokke.
- `platform::IS_NATIVE` angir om gjeldende build er rettet mot Linux-plattform.

### Sokler og buffere

Krever `net`-feature aktivert.

- `UnboundSock` kapsler en deskriptor som ennå ikke er tildelt noen løkke, implementerer `AsRawFd` og `AsFd`, `domain` og `sock_type` viser protokollfamilie og type, og migreres per verdi til mål-kjerne.
- `EpollSock` er en sokkel som er vedlagt en løkke, tilbyr `raw_fd`, `domain`, `sock_type` og `AsRawFd`. Denne typen kan ikke krosstråds; etter lusing returnerer `raw_fd` `-1`.
- `EpollBufPool` og `EpollManagedBuf` er henholdsvis typnavn for `ManagedBufPool` og `ManagedBuf` i [hio_buf](https://docs.rs/hio_buf), deler samme implementasjon med andre backend-er.
- `EpollDriver` implementerer `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` og standard `sock_drop`; implementerer i tillegg `NetStdDriver`, som tilbyr `sock_from_std_tcp` og `sock_from_std_udp`.
- Nye deskriptorer settes samlet til ikke-blokkerende og `FD_CLOEXEC`, og adresser-tilbakebruk, send/mottak-buff og `IPV6_V6ONLY` m.v. pålegges etter `SockCfg`.

### TCP og filsending

Krever `tcp`-feature aktivert.

- `EpollDriver` implementerer `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- `tcp_connect_with` fullfører først en vanlig tilkobling før første pakke sendes; asynkron tilkobling bruker skriveklar som signal, og `SO_ERROR` skiller suksess fra avvisning.
- `tcp_recv_managed` aksepterer kun kjernens leslåring, leier poolblokker etter per-sokkel 3-bits adaptiv størrelsesklasse (K1/K2/K4/K16/K64, initial K4): full lesning av blokkkapasiteten trappes en klasse opp, påfølgende korte lesninger trappes ned, `EAGAIN` beholder nivå. Varms stier kaller ikke lenger `FIONREAD` og trenger ikke lenger `MSG_PEEK` for å gjenkontrollere utdaterte kanter; `FIONREAD` beholdes kun som `NetExtDriver::sock_fionread` offentlig evnespørringsgrensesnitt.
- Vektorisert mottak bruker `readv`, vektorisert sending bruker `sendmsg` med `MSG_NOSIGNAL`, opp til 16 `iovec` legges på stakken, utover det flyttes til haken og begrenses av `UIO_MAXIOV`. `tcp_send_zc` har ingen null-kopi-sti på `epoll`, identisk med `tcp_send`.
- Når både `fs` og `tcp` er aktivert, overlater `SendFileDriver::send_file_raw` filområdet til den delte grunnstrukturen `send_file_range`; validering, unngåelse av skrivbare bitfeil og feilklassifisering håndteres i `hio_reactor`, mens denne crate-en bare utfører én `sendfile`. En lengde på null returnerer `Ok(0)` før avkortning, og `sendfile` tolker dette som sending til filslutten; lengden avkortes til et intervall som kan representeres som `i64`, og forskyvning utenfor gyldig område gir feil bare når lengden er større enn null.
- Når `ktls` er aktivert, rapporterer `AsKtlsFd`-implementasjonen i `EpollSock` det cachede resultatet av `probe_kernel_tls` via `ktls_supported`. `install_ktls` avviser ikke-strømformede håndtak via `install_ktls_stream` før den installerer sende- og mottaksnøklene. Evneflagget `ktls` i `EpollDriver` er lik `all(tcp, ktls)` og er falskt når `ktls` ikke er aktivert.

### UDP-overføring

Krever `udp`-feature aktivert.

- `EpollDriver` implementerer `UdpDriver`: synkron konfigurasjon `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asynkron inntak/utsending `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; ikke-blokkerende hurtigsti `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Den øvre grensen per batch bestemmes av batchkapasiteten. Batchmottak og -sending forsøker først å fullføre hele batchen med én `recvmmsg`- eller `sendmmsg`-kall; dersom kjernen ikke implementerer disse, faller systemet tilbake til `recvmsg` og `sendmsg` per pakke.
- `set_gro` setter `UDP_GRO`; `gso_max_seg` utfører ett forsøkssett for å avdekke støtte for `UDP_SEGMENT` og returnerer den maksimale nyttelaststørrelsen per adressefamilie (65507 for IPv4, 65487 for IPv6); ved feil i avdekking eller tilbakestilling returneres 1. `udp_send_gso` slår sammen segmentene i én `sendmsg` med `UDP_SEGMENT`, og antall segmenter begrenses av segmentkapasiteten.
- Destinasjonsadresse for koblet sokkel valideres mot motparten cached fra vedleggelse og `udp_connect`, batch sending kaller ikke `getpeername` per batch; uoverensstemmende destinasjonsadresse avvises fortsatt som `EISCONN`.

### Unix-domensokler

Krever `uds`-feature aktivert.

- `EpollDriver` implementerer `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`, støtter filsystemstier og abstrakte navn med NUL som første byte.
- `uds_bind` utforsker stien ved `EADDRINUSE`; bare foreldede oppføringer som fortsatt er sokkelfiler og nekter tilkobling slettes og prøves på nytt, aktive lyttere og vanlige filer beholdes som de er.

### Filoperasjoner

Krever `fs`-feature aktivert.

- `EpollFile` tilbyr `raw_fd`, `AsRawFd` og `Debug`. Etter lusing returnerer `raw_fd` `-1`.
- `EpollDriver` implementerer `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standard `file_drop`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir` og `fs_read_dir`.
- `file_open` støtter `O_DIRECT` og cache-avslutning-hint; posisjonsbasert lese/skrive bruker `pread` og `pwrite` uten å flytte delte filmarkør; `file_sync` sin `SyncMode::Data` og `Barrier` bruker `fdatasync`, `Full` bruker `fsync`.
- `EpollDriver` implementerer `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` og `fs_set_time`.

### Signal

Krever `signal`-feature aktivert.

- `EpollDriver` implementerer `SignalDriver`, `Cap::signal` er `POSIX_SUPPORTED`, og tilbyr `signal_open`, `signal_next` og `signal_close`; signalhåndtering er `hio_linux_sys::signal::LinuxSignal`, deler samme prosessnivå signalregistrering og -behandler som `io_uring`-backenden.
- Signalberedskap er cached i driveren, `signal_open` setter sann, `signal_close` og lukking av løkken oppdaterer basert på faktisk tilstand; rundene uten lytting låner ikke signaltilstand.

### Tverrplattform-build

På ikke-Linux-mål er crateens hoveddel tom; driver-, nettverks-, fil- og signaltyper eksisterer ikke. Overliggende workspace kan derfor fullføre tverrplatform-kompilering og sjekk i macOS, Windows m.v.

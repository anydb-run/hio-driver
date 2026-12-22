# hio_epoll

hio-runtidets Linux-readiness-baserede backend. Den bærer en enkeltcore-begivenhedsløkke på en enkelt `epoll`-beskrivelse og tilbyder tværgående trådvækling, topologi og ur, sokletilberedningshåndtering, TCP, UDP, Unix-domænesokler, filoperationer, signalovervågning og `sendfile`-sends.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) kan bruges direkte som dette crate, eller som fallback i automatisk tilstand, når kernen ikke understøtter `io_uring` (f.eks. versioner under 5.1) eller når containerrettighederne er begrænsede. Begge dele deler den samme sætning af offentlige typer og [hio_trait](https://docs.rs/hio_trait)-driverkontrakten, så protokollagene overfor behøver ikke at kende til den faktiske backend.

`epoll` kan ikke drive almindelige filer – diskrelaterede opkald afleveres til en delt diskpool-tråd, der startes efter behov, og færdighedsbegivenheder vender tilbage til begivenhedsløkken ved næste vækling.

## Kærnegenskaber

- Enkeltbeskrivelses-begivenhedsløkke: `epoll_create1` opretter løkken, `epoll_pwait2` samler tilberedning med nanosekundtimeout (ældre kerner falder tilbage til `epoll_wait` med opadrunderede millisekunder), maksimalt 128 begivenheder pr. runde, og 32 pladser holdes efter inaktiv genudvinding.
- Kantudløst betjening: Ved adoption af et sokkel registreres læseinteressen `EPOLLIN | EPOLLET | EPOLLRDHUP` én gang, og kantudløsningen på læsesiden rapporterer kun faktiske tilstandsskift. `EPOLLET` træder i kraft pr. registreringspost, ikke pr. hændelsesbit, så skriveinteressen `EPOLLOUT` er ligeledes kantudløst: Den inkorporeres i den samme registrering, når skribenten for første gang standses, og forbliver der permanent. Derefter rapporterer kernen en ny skrivbar kant ved hvert `EAGAIN`, og stabil skriveventestid producerer ikke længere `EPOLL_CTL_MOD`. Hvert sokkel registrerer den interessemønster, kernen allerede har tilmeldt; registreringen ændres kun ved første udstyr. Ved ændringsfejl ryddes den cachelagrede beredskabsbit, og fejlen videresendes til næste ventetid – den behandles aldrig som beredskab.
- Læside-tilberedningscache-gating: et kort læse under buffertørskens kapacitet beviser, at soklen er drænet – `RD_READY` / `RD_ASSUMED` ryddes med det samme, og næste modtagelse stopper i `epoll_pwait2`; et fuldt vinduelæse bevarer cache-biten, da en kantudløst kernen ikke rapporterer samme læseklarescore igen, så cache-biten lader næste modtagelse gå direkte ind i kernen uden at parkere permanent. Nul-byte-resultat (modpart har halvt lukket) bevarer ligeledes cache-biten, og efterfølgende læsninger returnerer fortsat 0 direkte. Moduldokumentationen fastsætter denne »dræn til `EAGAIN` eller bevar fuldt vindue«-invariant.
- Beredskabscache og generationskontrol: Håndtagsindpakningen deler [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs)-motorens `Sock` og indeholder direkte `Rc<SockReady>`. Den varme sti læser cachelagrede bits uden at låne driveren eller slå op i en tabel. `SockReadyTable` validerer `ReadyKey`-generationen for hvert slot, så forsinkede kernenændelser ikke rammer slots, der allerede er frigivet eller genbrugt.
- Halvluk og forbigangt fejlisolering: `EPOLLRDHUP` noteres som `RD_EOF`, der kun signalerer, at modpart har lukket skrive-siden, og vækker ikke skriveventende; ved `WouldBlock` ryddes cache-biten og forbigangt `RD_ERR`, mens stadig eksisterende fejl rapporteres ved næste `EPOLLERR`.
- Fejl-signal-sending: `send`-passet bærer altid `MSG_NOSIGNAL`; modpart-reset returneres som fejl uden at udløse `SIGPIPE`.
- Sokkel-busypolling: når `DriverCfg.net_busy_poll_us` er ikke-nul, sættes `SO_BUSY_POLL` én gang ved adoptering af sokler (inkl. `sock_from_std_tcp` / `sock_from_std_udp`), og `SO_INCOMING_CPU` sættes efter den kalderendes aktuelle core, så netværksstacken holder den pågældende soklens modtagelses-softinterrupt på samme core. Hvis kernen ikke understøtter eller afviser ét af optionerne, beholdes standard-interrupt-pisteen, og adoptering gennemføres stadig.
- Tværgående trådvækling: `EpollWake` består af `eventfd` og en delt `AwakeFlag`. Når målløkken kører, sættes kun flaget; tælleren skrives først, når løkken er ved at falde i dvale. Vækling efter løkkens lukning er et no-op.
- Rengøringsrunde nul-lån: signalvåbenstillstand er cache-t på `EpollDriver` – uden overvågning springes hele rundens signalstatus-lån over; fire tråds lokale forskydede frigørelseskøer kontrolleres for tomhed først – tomme runde foretager ingen svag reference-degradation og tager ingen kø-lån.
- Generationspladstabel-genbrug: katalog-/proces-/råbeskrivelse-overvågning og monteringsovervågningens pladser vedligeholdes af [hio_slab](https://docs.rs/hio_slab)'s `GenSlab`, lokaliseret O(1) pr. index og generation, så forsinkede kernebegivenheder ikke rammer frigjorte eller genbrugte pladser.
- Fælles permanent registrering af overvågning: Driverens eget katalogovervågning deler én `inotify`-beskrivelse, som registreres én gang ved første brug. Derefter genbevæbnedes kun engangsinteressen, og ved ventetidens afslutning tilføjes eller fjernes der ikke kernelregistreringer. Ekstern `LinuxDirWatch` registrerer sin egen beskrivelse i et separat slot ved hver ventetid; ved lukning frigives den sammen med beskrivelsen, og hver parallele sti har sin egen waker. Den forsinkede frigivelseskøe opretholder ejerskab af beskrivelsen, så en forsinket afinregistrering ikke ved en fejl sletter en ny registrering, der genbruger samme nummer.
- Genbrug af delt fundament: [hio_posix](https://docs.rs/hio_posix) leverer filtrådpool og sokkehelperer, [hio_linux_sys](https://docs.rs/hio_linux_sys) leverer topologi, ur, signalengine, batched katalogscanning, procesopspaltning, delt hukommelse, filovervågning og råbeskrivelsespolling – begge Linux-backend'er deler den samme implementering.
- Nulkopiering i kernen: Når både `fs` og `tcp` er aktiveret, implementeres `SendFileHost`, som via `libc::sendfile` sender et filinterval til en strømmesokkel. Grænsen pr. kald bestemmes af hookens `TRANSFER_MAX` (1 MiB). Før hvert blok kald tjekkes den cachelagrede skrivbare bit; kun hvis den ikke er klar, stoppes operationen. Når sendebufferten er fuld, fortsættes overførslen ved næste runde, hvor skriveberedskab opstår.
- Synkron dekonstruktion: `EpollSock`'s `Drop` afregistrerer interesser, returnerer pladsen, lukker beskrivelsen og våkker parkerede opgaver – alt på den kalderendes tråd, afbrudssikkert. `EpollFile` deler beskrivelsen via `Rc<OwnedFd>`; pågående operationer holder hver sin klon, og den sidste ejer lukker. Øverlaget smider håndtaget direkte via standard `sock_drop` / `file_drop` – frigørelse udløser ikke opgaver.
- Ortogene featureskiver: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` er hver for sig feature-gated og indfører de tilsvarende primitive efter behov; ikke-Linux-mål kan stadig kompileres.

## Feature-gating

- Standardmæssige tomme features: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (aktiverer samtidig `hio_posix/net`, `hio_reactor/net` og `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, sokkelberedskab samt `NetDriver` / `NetStdDriver`
- `tcp` (aktiverer samtidig `net`, `hio_posix/tcp` og `hio_reactor/tcp`): Implementering af `TcpDriver`, vektoriseret ind- og udatasendelse samt administreret modtagelse med blokudlejning efter adaptiv størrelsesklasse
- `udp` (aktiverer samtidig `net`, `hio_posix/udp` og `hio_reactor/udp`): Implementering af `UdpDriver`, batch ind- og udatasendelse, ECN-modtagelse og -afsendelse samt segmenteret afsendelse
- `uds` (aktiverer samtidig `net`, `hio_posix/uds` og `hio_reactor/uds`): Implementering af `UdsDriver` samt sokler med stispecifikation og abstrakt navnerum
- `fs` (aktiverer samtidig `hio_posix/fs`, `hio_linux_sys/fs` og `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver` samt deling af [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)-motoren
- `ktls` (aktiverer samtidig `hio_linux_sys/ktls`): Når `tcp` også er aktiveret, implementerer `EpollSock` `AsKtlsFd`. `ktls_supported` rapporterer detektionens resultat, og `install_ktls` installerer modtage- og sendenøgler via `install_ktls_stream`
- `signal` (aktiverer samtidig `hio_posix/signal` og `hio_linux_sys/signal`): `SignalDriver`, hvor signalhåndtagene er `LinuxSignal` fra hio_linux_sys
- `shm` (aktiverer samtidig `hio_linux_sys/shm`): `ShmDriver` og `EpollShm`
- `proc` (aktiverer samtidig `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` og `proc_kill`
- `tty` (aktiverer samtidig `hio_posix/tty`): `TtyDriver` og `EpollRawGuard`
- `watch` (aktiverer samtidig `hio_linux_sys/watch`): `WatchDriver`, katalogovervågning, ventetid på procesafslutning, ventetid på rå beskrivelser samt monteringsovervågning med `EpollMountWatch`

Når både `fs` og `tcp` er aktiveret, implementerer `EpollDriver` desuden `SendFileHost` og `SendFileDriver`.

## Filstruktur

- `src/lib.rs`: modulorganisation, feature-gating og crate-rot offentlige eksport.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll`-begivenhedsskifte, delte klarstatus `ReactorInner`, sekundær afdrain og `hio_slab::DeferQueue` udskydtkø (skift i skrivinteresse, frigivelse af sokkel/lytter).
- `src/wake.rs`: `EpollWake` sammensat af `eventfd` og `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost`-implementering, `NetDriver` / `NetStdDriver`-forwarding til delte engine, samt læside-tilberedningscache-gating (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver`-forwarding og `StreamVecHost`'s `MSG_NOSIGNAL` scatter-send.
- `src/udp.rs`: `UdpDriver`-forwarding og `UdpBatchHost`'s pakke-for-pakke-fallback.
- `src/uds.rs`: `UdsDriver`-forwarding; stispalte og abstrakt navnerum kodes af den delte engine.
- `src/fs.rs`: uigennemskueligt `EpollFile`-håndtag, `FsBlockHost`-binding og `FsDriver`-forwarding; generelle operationer leveres af `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, scatter-gather læse/skrive, interval-lås, links og tidsstempler.
- `src/fs_bulk.rs`: hio_linux_sys' batched katalogscanning og volumeninfo-forespørgsler afleveres til diskpoolen.
- `src/signal.rs`: `SignalDriver`, forbinde hio_linux_sys' procesniveau signalregistry.
- `src/watch.rs`: `WatchDriver` og `GenSlab`-baseret token-pladstabel; katalog, procesafslutning og råbeskrivelse-vent.
- `src/mount.rs`: Mounttabellytteren `EpollMountWatch` og den `GenSlab`-baserede tabel over mountpladser; hver af de flere ventegrupper på samme lytter har én registreret `hio_slab::wait::WaitSet`, og ved annullering fjernes kun den pågældende, mens ankomne begivenheder vækker alle aktive ventegrupper.
- `src/proc.rs`: `ProcSpawnDriver`, binding til hio_linux_sys' procesopspaltning.
- `src/shm.rs`: `ShmDriver` og `EpollShm`.
- `src/splice.rs`: Implementering af `SendFileHost` med grænse på 1 MiB pr. kald og ét `libc::sendfile`; `SendFileDriver` videresender til den fælse grundstruktur `send_file_range`, mens genprøvelse og backoff håndteres i hio_reactor.
- `src/net_ext.rs`: `NetExtDriver`'s sokkeljustering og native håndtag-eksport.
- `src/uds_pass.rs`: multi-descriptor passing, `MAX_PASS_FD` og send/modtag helperer fra delte engine.
- `src/tty.rs`: terminal raw-mode og størrelses læse/skrive.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` og `epoll.rs` dækker klar-feature-gating, slottabeller og udskydtkø; integrationstests finderes i `tests/`-rod.
- Topologi og ur leveres af hio_linux_sys – denne crate geneksporterer dem ikke.

## Brug og grænseflader

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Andre tråde kan kloner EpollWake og derefter kalde wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Grundlæggende driver og tværgående trådvækling

- `EpollPlatform` implementerer `Platform`: `probe_topo` returnerer hio_linux_sys' `LinuxTopo`, `new_driver` opretter en `Rc<EpollDriver>` bundet til den aktuelle tråd og en tværgående tråd-klonbar `EpollWake`. `EpollDriver::new` er privat; konstruktion sker udelukkende gennem denne indgang.
- `EpollDriver` implementerer `IoDriver`: `flush_submit` (tilberedningsmodellen har ingen submissionskø – returnerer antallet af signalleveringer låst denne runde), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (returnerer `epoll`-beskrivelsen) og `local_wake`.
- `EpollDriver::cfg()` returnerer den gældende `DriverCfg`: Før konstruktionen valideres parametrene, og `SqPoll`, `IoPoll` og `napi` normaliseres til interruptventen, mens budgettet for socket-busy-polling og `setup_tier` bevares uændret; `register_aux_drain` registrerer et svakt referencerbaseret hjælpeafstrømningshook; efter aktivering af `fs` rapporterer `fs_pool_started` og `fs_pool` henholdsvis status og starter diskpuljen for denne loop.
- `EpollWake` implementerer `RemoteWake`, `wake` kan kaldes fra vilkårlig tråd. Håndtaget genereres af `new_driver`; kloner deler samme `eventfd`. Efter løkkens lukning bliver kaldet et no-op.
- `hio_posix::aux::AuxDrain::drain` returnerer antallet af entreringer behandlet denne runde. `submit_wait` dræner registrerede kilder én gang før dvale og én gang efter return – entreringer skubbet af kerne-tråden behøver ikke at vente på timer.

### Topologi og ur

- hio_linux_sys' `LinuxTopo` implementerer `Topology`, læser tilladte logiske CPU'er og tilbyder `pin_current`, `pin_verify` CPU-binding.
- hio_linux_sys' `LinuxClock` implementerer `Clock`, `now_ns` læser monotont ur; `mono_now_ns` returnerer samme urs nanosekstidsstempel.
- `platform::IS_NATIVE` indikerer, om den aktuelle build sigter mod Linux-platform.

### Sokler og buffere

Kræver `net`-feature.

- `UnboundSock` inkapsulerer en beskrivelse, der endnu ikke tilhører en løkke, implementerer `AsRawFd` og `AsFd`, kan se protokolfamilie og type via `domain`, `sock_type`, og migrerer pr. værdi til målkernen.
- `EpollSock` er en sokkel, der er adopteret af løkken, og tilbyder `raw_fd`, `domain`, `sock_type` og `AsRawFd`. Typen kan ikke krydse tråde; efter lukning returnerer `raw_fd` `-1`.
- `EpollBufPool` og `EpollManagedBuf` er henholdsvis typealias for `ManagedBufPool` og `ManagedBuf` i [hio_buf](https://docs.rs/hio_buf), deler samme implementering som andre backend'er.
- `EpollDriver` implementerer `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` og standard `sock_drop`; implementerer desuden `NetStdDriver` med `sock_from_std_tcp` og `sock_from_std_udp`.
- Nye beskrivelser sættes ikke-blokerende med `FD_CLOEXEC` og får `SockCfg`-optioner som adressegenbrug, sende/modtagebuffer og `IPV6_V6ONLY`.

### TCP og sends

Kræver `tcp`-feature.

- `EpollDriver` implementerer `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` og `tcp_shutdown`.
- `tcp_connect_with` fuldfører først almindelig tilslutning og sender derefter første pakke; asynkron tilslutning signaleres ved skriveklar-tilberedning, og `SO_ERROR` skelner succes fra afvisning.
- `tcp_recv_managed` accepterer udelukkende kerneleveret læseklar-tilberedning og lejer poolblokke pr. sokkel med 3-bit adaptiv størrelsesklasse (K1/K2/K4/K16/K64, start K4): fuld blok stiger en gang, gentagne korte læsninger synker en gang, `EAGAIN` bevarer klassen. Varmpasset kalder ikke længere `FIONREAD`, og der kræves ikke `MSG_PEEK`-revalidering af forældede kanter; `FIONREAD` beholdes kun som `NetExtDriver::sock_fionread` offentlig evne-forespørgselsgrænseflade.
- Vektor-modtagelse bruger `readv`, vektor-sending bruger `sendmsg` med `MSG_NOSIGNAL`, op til 16 `iovec` placeres på stack, derudover flyttes til heap med begrænsning via `UIO_MAXIOV`. `tcp_send_zc` har ingen zero-copy-piste på `epoll` og opfører sig som `tcp_send`.
- Når både `fs` og `tcp` er aktiveret, overlader `SendFileDriver::send_file_raw` filintervallet til den delte skelet `send_file_range`. Validering, backoff for skrivbare bits og fejlklassificering håndteres i hio_reactor; dette crate udfører kun én `sendfile`. En nul-længde returneres som `Ok(0)` før klipning; `sendfile` fortolker den som afsendelse til filens ende. Længden afkortes til et interval, der kan repræsenteres som `i64`, og en forskydning uden for intervallet signaleres kun som fejl, når længden er større end nul.
- Efter aktivering af `ktls` rapporterer `AsKtlsFd`-implementeringen i `EpollSock` den cachelagrede resultaf fra `probe_kernel_tls` via `ktls_supported`; `install_ktls` afviser ikke-streaming-håndtag gennem `install_ktls_stream` og installerer derefter sende- og modtagenøgler; evnebiten `ktls` i `EpollDriver` er lig med `all(tcp, ktls)` og er falsk, hvis ikke aktiveret.

### UDP-transport

Kræver `udp`-feature.

- `EpollDriver` implementerer `UdpDriver`: synkron konfiguration `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asynkron afsending/modtagelse `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; ikke-blokerende hurtigsti `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Den maksimale grænse pr. batch bestemmes af batchkapaciteten. Batchmodtagelse og -afsendelse foretrækker at gennemføre hele batchen med ét enkelt kald af henholdsvis `recvmmsg` og `sendmmsg`; hvis kernen ikke implementerer dem, tilbagefalder til pakke-for-pakke `recvmsg` og `sendmsg`.
- `set_gro` sætter `UDP_GRO`; `gso_max_seg` sonder understøttelse af `UDP_SEGMENT` med et enkelt forsøgsindstilling og returnerer den maksimale nyttelast baseret på adressefamilien (IPv4 65507, IPv6 65487); ved mislykket sonding eller mislykket nulstilling returneres 1. `udp_send_gso` samler segmenterne i ét `sendmsg`-kald med `UDP_SEGMENT`, hvor antallet af segmenter begrænses af segmentkapaciteten.
- For tilsluttede sokler valideres destinationsadresse via adopteringens og `udp_connect`'s cache'ede modpart – batch-sending kalder ikke `getpeername` pr. batch; adressemismatch afvises stadig med `EISCONN`.

### Unix-domænesokler

Kræver `uds`-feature.

- `EpollDriver` implementerer `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` og `uds_shutdown`, understøtter filsystemstis og abstrakte navne (første byte NUL).
- `uds_bind` ved `EADDRINUSE` undersøger først stien; kun forældede indlægger, der stadig er soklefil og afviser tilslutning, slettes og forsøges igen – aktive lyttere og almindelige filer beholdes uændret.

### Filoperationer

Kræver `fs`-feature.

- `EpollFile` tilbyder `raw_fd`, `AsRawFd` og `Debug`. Efter lukning returnerer `raw_fd` `-1`.
- `EpollDriver` implementerer `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, standard `file_drop`, samt `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` understøtter `O_DIRECT` og cache-afslutningshint; positionerede læsninger/skrivninger bruger `pread` og `pwrite` uden at flytte den delte filcursor; `file_sync`'s `SyncMode::Data` og `Barrier` går via `fdatasync`, `Full` via `fsync`.
- `EpollDriver` implementerer `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` og `fs_set_time`.

### Signal

Kræver `signal`-feature.

- `EpollDriver` implementerer `SignalDriver`, `Cap::signal` er `POSIX_SUPPORTED`, og tilbyder `signal_open`, `signal_next` og `signal_close`; signalhåndtaget er `hio_linux_sys::signal::LinuxSignal` og deler samme procesniveau signalregistry og handler som `io_uring`-backenden.
- Våbenstillstand cache's på driveren, `signal_open` sætter den til sand, `signal_close` og løkkelukning opdaterer den til faktisk tilstand; runde uden overvågning låner ikke signalstatus.

### Tværplatforms-build

På ikke-Linux-mål er crate-legend tom – driver, netværk, fil og signaltyper eksisterer ikke. Det øverlagsworkspace kan derfor fuldføre tværplatforms-kompilering og tjek på macOS, Windows m.m.

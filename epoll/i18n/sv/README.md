# hio_epoll

Linux-baserad readiness-bakände för hio-runtime. Den kör en enkel kärnas eventloop via en enskild `epoll`-beskrivare och tillhandahåller uppväckning mellan trådar, topologi och klocka, socket readiness-hantering, TCP, UDP, Unix-domänsockets, filoperationer, signalbevakning samt `sendfile`-sändning.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) kan användas direkt eller, i automatläge, som fallback när kärnan inte stöder `io_uring` (t.ex. versioner under 5.1) eller när behörigheterna i en container är begränsade. De delar samma uppsättning publika typer och drivrutinskontraktet [hio_trait](https://docs.rs/hio_trait), så protokoll på högre nivå behöver inte känna till den faktiska backenden.

`epoll` kan inte driva vanliga filer; skivrelaterade anrop skickas till trådar i en delad skivpool som startas vid behov, och händelser för slutförda uppgifter återvänder till eventloopen via uppväckning.

## Huvudfunktioner

- Enskild beskrivare eventloop: `epoll_create1` skapar loopen, `epoll_pwait2` skördar redo-händelser med nanosekundstidstid (på äldre kärnor faller den tillbaka på `epoll_wait` avrundad uppåt till millisekunder), maximalt 128 händelser per varv, och efter återvinning av inaktiva resurser behålls 32 platser.
- Kantutlösning: vid socketmottagning registreras en gång ett läsintresse med `EPOLLIN | EPOLLET | EPOLLRDHUP`; lässidans kant rapporterar endast verkliga tillståndsövergångar. `EPOLLET` gäller per registrerad post, inte per händelsebit, och därför är även skrivintresset `EPOLLOUT` kantutlöst: vid första tillfället en skribent parkerar slås det samman med samma registrering och stannar kvar permanent; därefter rapporterar kärnan en ny skrivbar kant varje gång ett skrivande stöter på `EAGAIN`, och i steady state genererar skrivparkering inte längre någon `EPOLL_CTL_MOD`. För varje socket sparas det intresseläge som kärnan har registrerat; registreringen ändras endast vid första utrustandet. Vid misslyckad ändring rensas de buffrade beredskapsbitarna och felet skickas till nästa väntning, och behandlas aldrig som beredskap.
- Läs-sidans readiness-cache port: när en läsning är kortare än buffertstorleken bevisar det att socketen är tömd, och `RD_READY` / `RD_ASSUMED` rensas omedelbart så att nästa mottagning stannar i `epoll_pwait2`; när en läsning fyller hela fönstret behålls cache-biten, och den kantutlösta kärnan rapporterar inte samma läsbara tillstånd igen, så cache-biten låter nästa mottagning gå rakt in i kärnan utan att stanna för alltid. Nollbytesresultat (motpartens halva stängning) behåller också cache-biten, och påföljande läsningar fortsätter att direkt returnera 0. Moduldokumentationen specificerar denna invariant: "töm till `EAGAIN` eller behåll fullt fönster".
- Beredskapsbuffert och generationskontroll: handtagsomslutningen delar motorns [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock` och håller direkt en `Rc<SockReady>`; den varma vägen läser buffertbiten utan att låna drivrutinen eller slå upp i tabellen. `SockReadyTable` verifierar `ReadyKey`-generationen för varje slot, så försenade kärnhändelser träffar inte en slot som redan har frigjorts eller återanvänts.
- Isolering av halv stängning och utgångna fel: `EPOLLRDHUP` registreras som `RD_EOF`, vilket endast indikerar att motparten stängt skrivsidan och inte väcker skrivväntar; vid `WouldBlock` rensas cache-bitar och utgångna `RD_ERR`, och fel som fortfarande existerar rapporteras vid nästa `EPOLLERR`.
- Signalfri sändning: `send`-söken bär alltid `MSG_NOSIGNAL`, motpartens reset returneras som fel och orsakar inte `SIGPIPE`.
- Socket-buspollning: när `DriverCfg.net_busy_poll_us` är icke-noll sätter intagna sockets (inklusive `sock_from_std_tcp` / `sock_from_std_udp`) `SO_BUSY_POLL` en gång, och ställer in `SO_INCOMING_CPU` enligt anropstrådens aktuella kärna, så att nätverksstacken håller den här socketens mottagnings mjuk interrupt på samma kärna. Om kärnan inte stöder eller avser något alternativ behålls endast standard interrupt-söken, och intagningen lyckas fortfarande.
- Tvärdelning av uppväckning: `EpollWake` består av `eventfd` och en delad `AwakeFlag`. När mållöopen kör sätts bara flaggan, och räknaren skrivs först när mållöopen ska sova; uppväckning efter att loopen stängts är en no-op.
- Rent varv utan låning: signalbevakningsstatus cacheas på `EpollDriver`; vid frånvaro av bevakning hoppas hela varvet signalstatuslåning över; fyra trådslokala försenade frigivningsköer kontrolleras först för tomhet, och ett tomt varv gör ingen svagreferensnergradering och tar ingen kölåning.
- Generationsslotåteranvändning: katalog-/process-/råbeskrivarebevakare och monteringarbevakares platser underhålls av [hio_slab](https://docs.rs/hio_slab) `GenSlab`, lokaliserade O(1) per index och generation, så att sena kärnhändelser inte träffar frigjorda eller återanvända platser.
- Delad permanent registrering för övervakning: drivrutinens egen katalogövervakning delar en `inotify`-beskrivare; vid första användning registreras den en gång, därefter återaktiveras endast det engångsintresset och vid väntans slut läggs inga kärnregistreringar till eller tas bort. Extern `LinuxDirWatch` registrerar sin egen beskrivare i en separat slot vid varje väntning; vid stängning frigörs den tillsammans med beskrivaren, och varje parallell väg har sin egen waker. Kön för fördröjd frigöring bär äganderätten till beskrivaren, så en försenad avregistrering raderar inte av misstag en ny registrering som återanviter samma nummer.
- Återanvänd delad bas: [hio_posix](https://docs.rs/hio_posix) tillhandahåller filtrådpool och socket-hjälpmedel, [hio_linux_sys](https://docs.rs/hio_linux_sys) tillhandahåller topologi, klocka, signalengine, batchkatalogskanning, processavledning, delat minne, filbevakning och råbeskrivarepollning; båda Linux-bakändena delar samma implementation.
- Kärninternt nollkopiering: när både `fs` och `tcp` är aktiverade implementeras `SendFileHost`, som via `libc::sendfile` skickar ett filintervall till en strömsocket. Maximal storlek per anrop anges av hookens `TRANSFER_MAX` (1 MiB). Innan varje block anropas kontrolleras först den buffrade skrivbara biten; om den inte är redo parkeras anropet, och när sändningsbufferten är full fortsätter nästa skrivberedskapsomgång överföringen.
- Synkron destruktion: `EpollSock` `Drop` avregistrerar intresse, returnerar plats, stänger beskrivare och väcker uppehållna uppgifter säkert i anropstråden; `EpollFile` delar beskrivaren via `Rc<OwnedFd>`, löpande operationer håller kloner, och den sista innehavaren stänger. Överliggande källor kastas handtag direkt via standard `sock_drop` / `file_drop`, och frigivning dispatchar inga uppgifter.
- Ortogonala funktionsdelar: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` – var och en med egen gatekontroll, motsvarande primitiver införs efter behov; icke-Linux-mål kan fortfarande kompileras.

## Funktionsportar

- Standardmässigt tomma features: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (aktiverar även `hio_posix/net`, `hio_reactor/net`, `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, socketberedskap samt `NetDriver` / `NetStdDriver`
- `tcp` (aktiverar även `net`, `hio_posix/tcp`, `hio_reactor/tcp`): implementering av `TcpDriver`, vektorbaserad sändning och mottagning, samt hanterade mottagningspaket som hyrs ut i block enligt adaptiv storleksklass
- `udp` (aktiverar även `net`, `hio_posix/udp`, `hio_reactor/udp`): implementering av `UdpDriver`, batchvis sändning och mottagning, ECN-sändning/mottagning samt segmenterad sändning
- `uds` (aktiverar även `net`, `hio_posix/uds`, `hio_reactor/uds`): implementering av `UdsDriver`, sockets för sökvägar och abstrakta namnrymder
- `fs` (aktiverar även `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, delad [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)-motor
- `ktls` (aktiverar även `hio_linux_sys/ktls`): när `tcp` också är aktiverat implementerar `EpollSock` `AsKtlsFd`; `ktls_supported` rapporterar detekteringsresultatet och `install_ktls` installerar sändnings- och mottagningsnycklar via `install_ktls_stream`
- `signal` (aktiverar även `hio_posix/signal`, `hio_linux_sys/signal`): `SignalDriver`, där signalhandtaget är `LinuxSignal` från hio_linux_sys
- `shm` (aktiverar även `hio_linux_sys/shm`): `ShmDriver` och `EpollShm`
- `proc` (aktiverar även `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` och `proc_kill`
- `tty` (aktiverar även `hio_posix/tty`): `TtyDriver` och `EpollRawGuard`
- `watch` (aktiverar även `hio_linux_sys/watch`): `WatchDriver`, katalogövervakning, väntan på processavslut, väntan på råa beskrivare samt monterstabellövervakning `EpollMountWatch`

När både `fs` och `tcp` är aktiverade implementerar `EpollDriver` dessutom `SendFileHost` och `SendFileDriver`.

## Filstruktur

- `src/lib.rs`: modulsorganisation, funktionsportar och crate-rotens publika exporter.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll`-händelselängd, delad beredskapsstatus `ReactorInner`, sekundär dränning och `hio_slab::DeferQueue`-förseningskö (skrivintresseändringar, socket-/lyssnarsläpp).
- `src/wake.rs`: `EpollWake` bestående av `eventfd` och `AwakeFlag`.
- `src/net.rs`: `UnboundSock`、`EpollSock`、`EpollBufPool`、`EpollManagedBuf`、`ReactorHost`-implementation, `NetDriver` / `NetStdDriver` forwardering till delad engine, samt läs-sidans readiness-cache port (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` forwardering och `StreamVecHost` `MSG_NOSIGNAL` spridd sändning.
- `src/udp.rs`: `UdpDriver` forwardering och `UdpBatchHost` paketvis fallback.
- `src/uds.rs`: `UdsDriver` forwardering; sökvägs- och abstrakt namnrymds koderas av delad engine.
- `src/fs.rs`: opaker `EpollFile` handtag, `FsBlockHost` bindning och `FsDriver` forwardering; generella operationer tillhandahålls av `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, spridd/samlat läs/skriv, intervallskott, länkar och tidsstämplar.
- `src/fs_bulk.rs`: skickar hio_linux_sys batchkatalogskanning och volyminfofrågor till skivpoolen.
- `src/signal.rs`: `SignalDriver`, ansluter hio_linux_sys processnivå signalregister.
- `src/watch.rs`: `WatchDriver` och `GenSlab`-baserad tokenslottabell; katalogbevakning, processavslutavakt och råbeskrivareavakt.
- `src/mount.rs`: Mounttabellen lyssnar på `EpollMountWatch` och den `GenSlab`-baserade tabellen för mount-slots; för varje väntan på samma lyssnare finns en `hio_slab::wait::WaitSet`-registrering, avbrytning tar bort endast den egna posten, och när en händelse anländer väcks alla levande väntor.
- `src/proc.rs`: `ProcSpawnDriver`, binder hio_linux_sys processavledningsimplementation.
- `src/shm.rs`: `ShmDriver` och `EpollShm`.
- `src/splice.rs`: implementering av `SendFileHost` med övre gräns 1 MiB per anrop och ett enda anrop till `libc::sendfile`; `SendFileDriver` vidarebefordrar till den delade stommen `send_file_range`, medan omförsök och backoff hanteras i hio_reactor.
- `src/net_ext.rs`: `NetExtDriver` socketjustering och native handtagsexport.
- `src/uds_pass.rs`: flerbeskrivareöverföring, `MAX_PASS_FD` och sänd/mottagningshjälpmedel kommer från delad engine.
- `src/tty.rs`: terminalrawläge och storleksläs/skriv.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` och `epoll.rs` täcker gatekontroll för beredskap, slottabeller och förseningskö; integrationstester ligger i `tests/` rotkatalog.
- Topologi och klocka tillhandahålls av hio_linux_sys, det här crate:t exporterar dem inte igen.

## Användning och gränssnitt

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Andra trådar kan klona EpollWake och sedan kalla wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Basdrivare och tvärdelning av uppväckning

- `EpollPlatform` implementerar `Platform`: `probe_topo` returnerar hio_linux_sys `LinuxTopo`, `new_driver` skapar en trådbunden `Rc<EpollDriver>` och en tvärdelbar `EpollWake`. `EpollDriver::new` är privat, konstruktion sker alltid via denna ingång.
- `EpollDriver` implementerar `IoDriver`: `flush_submit` (readiness-modellen har ingen skickkö, returnerar antalet låsta signalleveranseringar för det här varvet), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (returnerar `epoll`-beskrivaren) och `local_wake`.
- `EpollDriver::cfg()` returnerar den aktiva `DriverCfg`: parametrar valideras innan konstruktion, `SqPoll`, `IoPoll` och `napi` normaliseras till avbrottsväntan, budgeten för socket-busy-polling och `setup_tier` behålls oförändrade; `register_aux_drain` registrerar en svag referens som hjälpkrok för tömning; när `fs` aktiveras rapporterar `fs_pool_started` respektive startar `fs_pool`, som är diskpoolen för den aktuella loopen.
- `EpollWake` implementerar `RemoteWake`, `wake` kan anropas från vilken tråd som helst. Handtaget skapas av `new_driver`, kloner delar samma `eventfd`; anrop efter att loopen stängts blir no-op.
- `hio_posix::aux::AuxDrain::drain` returnerar antalet bearbetade poster för det här varvet. `submit_wait` tömmer registrerade källor en gång före sova och en gång vid retur, poster som kört in i kärntråden behöver inte vänta på timer.

### Topologi och klocka

- hio_linux_sys `LinuxTopo` implementerar `Topology`, läser tillåtna logiska CPU:er och tillhandahåller `pin_current`、`pin_verify` kärnbindning.
- hio_linux_sys `LinuxClock` implementerar `Clock`, `now_ns` läser monotön klocka; `mono_now_ns` returnerar samma klockas nanosekunderstidstid.
- `platform::IS_NATIVE` anger om nuvarande build riktar sig till Linux-plattform.

### Sockets och buffertar

Kräver `net`-funktionsbit.

- `UnboundSock` kapslar in en beskrivare som inte ännu tillhör en loop, implementerar `AsRawFd` och `AsFd`, kan visa protokollfamilj och typ via `domain`、`sock_type`, och migreras per värde till målkärna.
- `EpollSock` är en socket som redan har tagits emot av loopen, tillhandahåller `raw_fd`、`domain`、`sock_type` och `AsRawFd`. Denna typ kan inte delas mellan trådar; efter stängning returnerar `raw_fd` `-1`.
- `EpollBufPool` och `EpollManagedBuf` är respektivvis typaliaser för `ManagedBufPool` och `ManagedBuf` i [hio_buf](https://docs.rs/hio_buf), delar samma implementation med andra bakändar.
- `EpollDriver` implementerar `NetDriver`: `sock_open`、`sock_adopt`、`buf_pool_new`、`sock_close` och standard `sock_drop`; implementerar även `NetStdDriver`, tillhandahåller `sock_from_std_tcp` och `sock_from_std_udp`.
- Nya beskrivare sätts alltid till icke-blockerande och `FD_CLOEXEC`, och `SockCfg` tillämpar adressåteranvändning, sänd/mottagningsbuffertar och `IPV6_V6ONLY` alternativ.

### TCP och sändfil

Kräver `tcp`-funktionsbit.

- `EpollDriver` implementerar `TcpDriver`: `tcp_bind`、`tcp_listen`、`tcp_local_addr`、`tcp_peer_addr`、`tcp_set_nodelay`、`tcp_accept_unbound`、`tcp_connect`、`tcp_connect_with`、`tcp_recv`、`tcp_recv_managed`、`tcp_recv_vec`、`tcp_send`、`tcp_send_zc`、`tcp_send_vec` och `tcp_shutdown`.
- `tcp_connect_with` slutför först en normal anslutning innan den skickar första paketen; asynkron anslutning signaleras av skrivbart redo-tillstånd, och `SO_ERROR` skiljer framgång från avvisning.
- `tcp_recv_managed` accepterar endast kärnlevererad läs- redo, och poolar block per socket 3-bit anpassningsstorleksklass (K1/K2/K4/K16/K64, initialt K4): vid full block kapacitet stiger en klass, vid konsekventa korta läsningar sjunker en klass, `EAGAIN` behåller klassen. Väghårn anropar inte längre `FIONREAD`, och kräver inte `MSG_PEEK` för att verifiera utgångna kanter; `FIONREAD` behålls endast som `NetExtDriver::sock_fionread` publikt förmågafrågan.
- Vektor-mottagning använder `readv`, vektor-sändning använder `sendmsg` med `MSG_NOSIGNAL`, 16 eller färre `iovec` placeras på stacken, överskridande flyttas till heap och begränsas av `UIO_MAXIOV`. `tcp_send_zc` har ingen zero-copy-sök på `epoll`, är samma som `tcp_send`.
- När både `fs` och `tcp` är aktiva överlämnar `SendFileDriver::send_file_raw` filintervallet till den delade grundstrukturen `send_file_range`; validering, avhopp vid skrivbara bitar och felklassificering hanteras i hio_reactor – denna crate utför bara ett enda `sendfile`-anrop. Noll längd returnerar `Ok(0)` innan truncering, och `sendfile` tolkar det som skick till filens slut; längden trunkeras till det intervall en `i64` kan representera, och offset utanför gränsen ger fel endast när längden är större än noll.
- När `ktls` aktiveras rapporterar `AsKtlsFd`-implementationen i `EpollSock` det cachade resultatet från `probe_kernel_tls` via `ktls_supported`; `install_ktls` installerar sändnings- och mottagningsnycklar efter att ha avvisat icke-strömmande handtag via `install_ktls_stream`. Förmågebiten `ktls` i `EpollDriver` är lika med `all(tcp, ktls)` och är falsk när `ktls` inte är aktiverat.

### UDP-transport

Kräver `udp`-funktionsbit.

- `EpollDriver` implementerar `UdpDriver`: synkron konfiguration `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asynkron I/O `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; icke-blockerande snabbspår `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Den övre gränsen per batch bestäms av batchkapaciteten. Batchin- och utsändning försöker först slutföra hela batchen med ett enda `recvmmsg` respektive `sendmmsg`-anrop; om kärnen saknar implementationen faller det tillbaka till paketvis `recvmsg` respektive `sendmsg`.
- `set_gro` ställer in `UDP_GRO`; `gso_max_seg` utför ett provanrop för att sondera stöd för `UDP_SEGMENT` och returnerar maximal nyttolast enligt adressfamilj (65507 IPv4, 65487 IPv6); misslyckad sondning eller återställning ger 1. `udp_send_gso` slår samman segment i ett enda `sendmsg`-anrop med `UDP_SEGMENT`, där antal segment begränsas av segmentkapaciteten.
- Hos anslutna sockets valideras destinationen via cachead motpart från intagning och `udp_connect`, batch sändning anropar inte `getpeername` per batch; vid ej matchande destination avvisas fortfarande per `EISCONN`.

### Unix-domänsockets

Kräver `uds`-funktionsbit.

- `EpollDriver` implementerar `UdsDriver`: `uds_bind`、`uds_listen`、`uds_accept_unbound`、`uds_connect`、`uds_recv`、`uds_send` och `uds_shutdown`, stöder filsystemssökvägar och abstrakta namn som börjar med NUL.
- `uds_bind` vid `EADDRINUSE` utforskar först sökvägen; endast om den fortfarande är en socketfil och en utgångn anslutningsavvisad post raderas och försöker igen, aktiva lyssnare och vanliga filer behålls.

### Filoperationer

Kräver `fs`-funktionsbit.

- `EpollFile` tillhandahåller `raw_fd`、`AsRawFd` och `Debug`. Efter stängning returnerar `raw_fd` `-1`.
- `EpollDriver` implementerar `FsDriver`: `file_open`、`file_read_at`、`file_write_at`、`file_sync`、`file_set_len`、`file_alloc`、`file_advise`、`file_stat`、`file_close`、standard `file_drop`, samt `fs_stat`、`fs_mkdir`、`fs_mkdir_all`、`fs_unlink`、`fs_rmdir`、`fs_rename`、`fs_sync_dir`、`fs_read_dir`.
- `file_open` stöder `O_DIRECT` och hint om att stänga cache; positionerade läs/skriv använder `pread` och `pwrite` utan att flytta delad filmarkör; `file_sync` `SyncMode::Data` och `Barrier` använder `fdatasync`, `Full` använder `fsync`.
- `EpollDriver` implementerar `FsExtDriver`: `file_from_raw`、`file_readv_at`、`file_writev_at`、`file_try_lock_range`、`file_unlock_range`、`fs_read_link`、`fs_symlink`、`fs_hard_link` och `fs_set_time`.

### Signal

Kräver `signal`-funktionsbit.

- `EpollDriver` implementerar `SignalDriver`, `Cap::signal` är `POSIX_SUPPORTED`, och tillhandahåller `signal_open`、`signal_next` och `signal_close`; signalhandtaget är `hio_linux_sys::signal::LinuxSignal`, delar samma processnivå signalregistrering och handler med `io_uring`-bakänden.
- Bevakningsstatus cacheas på drivaren, `signal_open` sätter sant, `signal_close` och loopstängning uppdaterar enligt faktisk status; varv utan bevakning låner ingen signalstatus.

### Tvärsplattformskompilering

På icke-Linux-mål är crate-huvudkroppen tom, drivare, nätverk, filer och signaltyper existerar inte. Överliggande arbetsrum kan därför slutföra tvärsplattformskompilering och kontroll på macOS, Windows och andra miljöer.

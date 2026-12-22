# hio_epoll

hio töökeskkonna Linuxi valmisoleku backend. See toetab ühetuumalist sündmuseloog ühe `epoll` deskriptoriga ning pakub lõimede üle äratamist, topoloogia ja kellad, sokettide valmisoleku haldust, TCP, UDP, Unixi domeni sokette, failioperatsioone, signaalide jälgimist ja `sendfile` edastamist.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) saab kasutada otse või automaatrežiimis tagasipöörduda sellega, kui tuum ei toeta `io_uring`-i (nt alla 5.1) või konteineri õigused on piiratud. Mõlemad jagavad samu avalikke tüüpe ja [hio_trait](https://docs.rs/hio_trait) draiverilepingut, mistõttu ülemise kihi protokoll ei pea tegelikku tagapõhja tundma.

`epoll` ei suuda juhtida tavapärasi faile; kettakäsitlused suunatakse ühisele kettapagule, mis käivitatakse vajadusel, ja valmisolekusündmused naasevad äratamisel tagasi sündmuselooga.

## Põhiomadused

- Ühe deskriptoriga sündmuseloog: `epoll_create1` loob looga, `epoll_pwait2` koristab valmisoleku nanosekunditaustajaga (vana kernel tahandub üles ümardatud millisekundilise `epoll_wait`i poole), ühes voorus maksimaalselt 128 sündmust; vaba kohtade tagasiandmisel hoitakse 32 kohta varus.
- Servakäivitamine: pesa vastuvõtmisel registreeritakse lugemishuvi `EPOLLIN | EPOLLET | EPOLLRDHUP` üks kord; lugemisserva teatatakse ainult tegelikust olekuüleminekust. `EPOLLET` kehtib registreerimiskirje alusel, mitte sündmusemärgi alusel, seega on ka kirjutamishuvi `EPOLLOUT` servapõhine: kirjutaja esimesel peatumisel liidetaksee sama registreeringusse ja jääb sinna püsivalt; seejärel teatab tuum iga `EAGAIN`-iga kokku puutuva kirjutamise korral uuest kirjutamisservast – stabiilses olekus kirjutamise peatumine ei tekita enam `EPOLL_CTL_MOD`-i. Iga pesa kohta salvestatakse tuumas registreeritud huvimuster; registreeringut muudetakse ainult esimesel seadistamisel. Muutmise ebaõnnestumisel tühjendatakse vahemälus olev valmisolekumärk ja viga edastatakse järgmisele ootusele – seda ei käsitata kunagi valmisolekuna.
- Lugemiskülje valmisolekuvahemälu kontroll: kui lugemine on lühem kui puhvri mahtuvus, tõestab see, et sokett on tühjendatud; `RD_READY` / `RD_ASSUMED` kustutatakse kohe ja järgmine vastuvõtmine seisab `epoll_pwait2`l. Kui lugemine täidab kogu akna, hoiatakse vahemälubit; ääretugevdatud kernel ei teavita enam sama lugemisoleku kohta kord, mistõttu vahemälubit võimaldab järgmisel vastuvõtmisel minna otse tuuma ilma püsivalt peatumata. Nullbaitide tulemus (teise pooluse poolt suletud) hoiab samuti vahemälubiti, edasised lugemised jätkavad 0 naasutamist. Mooduli dokumentatsioonis on kirjas invariant \"tühjendamine kuni `EAGAIN` või täisakna hoidmine\".
- Valmisoleku vahemälu ja põlvkonnakontroll: käepideme pakend jaotab mootori [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock`-i ning hoiab otse `Rc<SockReady>`; kuuel teel loetakse vahemälu märki, draiverit ei laenata ega tabelit päritata; `SockReadyTable` kontrollib igas pesas `ReadyKey` põlvkonda, mistõttu hilinenud tuumaüritused ei taba juba vabastatud või taaskasutatud pesasid.
- Pool suletud ja aegunud vigade eraldamine: `EPOLLRDHUP` kantakse ära kui `RD_EOF`, tähistades ainult seda, et teine pool sulges kirjutamiskülje; kirjutamisoootust ei ärgatata. `WouldBlock`-il kustutatakse vahemälubitid ja aegunud `RD_ERR`; endiselt eksisteeriv viga teavitatakse järgmisel `EPOLLERR`il.
- Signaalita edastamine: `send` teed kasutavad ühtlasi `MSG_NOSIGNAL`i; teise pooluse reset tagastatakse vigana, `SIGPIPE` ei tekita.
- Sokettide hõivatud ootlusringkond: kui `DriverCfg.net_busy_poll_us` on nullist erinev, seadistatakse omamistud sokettidele (sh `sock_from_std_tcp` / `sock_from_std_udp`) korraga `SO_BUSY_POLL` ning vastavalt kutsuva lõime praegusele tuulele `SO_INCOMING_CPU`, et võrgustak saaks selle soketi sissetulevate pakettide pehmestandardi hoida samal tuul. Kui kernel ei toeta või keeldub ühestki valikust, jääb vaikimisi standarditeel; omamine saab ikkagi edasi.
- Lõimede üle äratamine: `EpollWake` koosneb `eventfd`st ja jagatud `AwakeFlag`ust. Sihtlooga käimisel asetatakse ainult lipu; loendur kirjutatakse ainult siis, kui sihtloog hakkab undma. Loo suletud järgnev äratamine on tühi operatsioon.
- Puhkevoor null laenu: signaalijärelevalve olek vahemälust hoiab `EpollDriver`is; kui järelevalgijat pole, vahelehel signaalistatuse laenamine. Neli lõimekohalikku hilinenud vabastamise järge kontrollitakse esmalt tühjaks; tühja voorus ei tehta nõrgat viidet ega võeta järjest laenu.
- Generatsioonikoha tabeli taaskasutamine: kausta / protsessi / toore deskriptori järelevalve ja monteerimise järelevalve kohad haldab [hio_slab](https://docs.rs/hio_slab) `GenSlab`; asukohta määretakse indeksi ja generatsiooni alusel O(1)-ga, hilinenud tuuma sündmused ei taba vabastatud või uuesti kasutatud kohti.
- Jagatud püsiv kuulamisregistreering: draiveri enda kataloogikuulamine jagab ühte `inotify` kirjeldajat; esimesel kasutamisel registreeritakse üks kord, seejärel uuendatakse ainult ühekordset huvipakkumist – ootuse lõppedes tuuma registreeringuid enam ei lisata ega eemaldata. Väljastpoolt kasutatav `LinuxDirWatch` registreerib iga ootuse korral oma kirjeldaja eraldi pesasse; sulgemisel vabastatakse see koos kirjeldajaga – igal paralleelsel ootel on oma waker. Viivitusega vabastamise järjekord kannab kirjeldaja omandiõigust, mistõttu hilinenud kustutamine ei eemalda kogemata sama numbrit taaskasutavat uut registreeringut.
- Jagatud alusplaat: [hio_posix](https://docs.rs/hio_posix) pakub faililõime basseinu ja soketi abinõusid, [hio_linux_sys](https://docs.rs/hio_linux_sys) pakub topoloogiat, kellad, signaalimootorit, kauste bulk skannimist, protsessi tuletamist, jagatud mällu, failijärelevalvet ja toore deskriptori ringkonda; mõlemad Linuxi backendid jagavad sama implementatsiooni.
- Tuumasisene nullkoopimine: kui on lubatud korraga nii `fs` kui `tcp`, rakendatakse `SendFileHost`-i, mis saadab `libc::sendfile` kaudu faili vahemiku voogpessa. Ühe kõne ülempiir on antud selle haaki `TRANSFER_MAX`-iga (1 MiB); enne iga ploki kõnet kontrollitakse vahemälu kirjutamismärki – ootele jäetakse ainult siis, kui see pole valmis. Kui saatmispuffer on täis, jätkatakse edastamist järgmises kirjutamisvalmidusringis.
- Sünkroonne hävitamine: `EpollSock` `Drop` tühistab kutsuva lõimes turvaliselt huvi, tagastab koha, sulgeb deskriptori ja äratab paigutatud ülesandeid; `EpollFile` jagab deskriptorit `Rc<OwnedFd>` kaudu, igal käimasoleval operatsioonil on koopia, viimane omanik sulgeb. Ülemmarginaal käitab vaikimisi `sock_drop` / `file_drop` käikes otse; vabastamisel ei edastata ülesandeid.
- Ortogonaalsed omadusflagid: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` — igaüks on eraldi flagiga juhitav ja toob vajadusel sisse vastavad primaarsed toimingud; mitte-Linux sihtmärkidel on edasigi kompileeritav.

## Omaduste lükkimine

- Vaikimisi tühjad omadused: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (lubab ka `hio_posix/net`, `hio_reactor/net`, `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, pesa valmisoleku olek ning `NetDriver` / `NetStdDriver`
- `tcp` (lubab ka `net`, `hio_posix/tcp`, `hio_reactor/tcp`): `TcpDriver`-i rakendus, vektorpõhine saatmine ja vastuvõtmine ning adaptiivse suurusklassi järgi renditavate plokkidega hallatav vastuvõtt
- `udp` (lubab ka `net`, `hio_posix/udp`, `hio_reactor/udp`): `UdpDriver`-i rakendus, partipõhine saatmine ja vastuvõtmine, ECN-i saatmine ja vastuvõtmine ning fragmenteeritud saatmine
- `uds` (lubab ka `net`, `hio_posix/uds`, `hio_reactor/uds`): `UdsDriver`-i rakendus, teed ja abstraktse nimiruumi pesad
- `fs` (lubab ka `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver` ning jagatud [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) mootor
- `ktls` (lubab ka `hio_linux_sys/ktls`): kui on lubatud ka `tcp`, rakendab `EpollSock` liidest `AsKtlsFd`; `ktls_supported` teatab tuvastamise tulemusest ning `install_ktls` paigaldab saatmis- ja vastuvõtmeed `install_ktls_stream` kaudu
- `signal` (lubab ka `hio_posix/signal`, `hio_linux_sys/signal`): `SignalDriver`, mille signaalikäepide on hio_linux_sys `LinuxSignal`
- `shm` (lubab ka `hio_linux_sys/shm`): `ShmDriver` ja `EpollShm`
- `proc` (lubab ka `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` ja `proc_kill`
- `tty` (lubab ka `hio_posix/tty`): `TtyDriver` ja `EpollRawGuard`
- `watch` (lubab ka `hio_linux_sys/watch`): `WatchDriver`, kataloogikuulamine, protsessi lõppemise ootamine, algsete kirjeldajate ootamine ning kinnitustabeli kuulamine `EpollMountWatch`

Kui on lubatud korraga nii `fs` kui `tcp`, rakendab `EpollDriver` lisaks `SendFileHost`-i ja `SendFileDriver`-i.

## Failide paigutus

- `src/lib.rs`: moodulite organiseerimine, omaduste lükkimine ja crate juure avalikud ekspordid.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` sündmusring, jagatud valmisolekuseisund `ReactorInner`, abiväärtusteks tühjendus ja `hio_slab::DeferQueue` lükatud järjekord (kirjutushuvide muutus, pistikeseadme/kuulaja vabastamine).
- `src/wake.rs`: `EpollWake`, mis koosneb `eventfd`st ja `AwakeFlag`ust.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` implementatsioon, `NetDriver` / `NetStdDriver` jagatud mootorisse suunamine ning lugemiskülje valmisolekuvahemälu kontroll (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` suunamine ja `StreamVecHost` `MSG_NOSIGNAL` hajus saadetised.
- `src/udp.rs`: `UdpDriver` suunamine ja `UdpBatchHost` pakett-paketti taandumine.
- `src/uds.rs`: `UdsDriver` suunamine; teed ja abstraktsed nimeruumid kodeerib jagatud mootor.
- `src/fs.rs`: opaatne `EpollFile` käepide, `FsBlockHost` sidumine ja `FsDriver` suunamine; üldised operatsioonid pakub `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, hajutatud-kogutud lugemine-kirjutamine, vahemiku lukud, lingid ja ajaväärtused.
- `src/fs_bulk.rs`: hio_linux_sys kauste bulk skannimine ja salvestusandmete päringud suunatakse kettapagule.
- `src/signal.rs`: `SignalDriver`, sidub hio_linux_sys protsessitaseme signaaliregistri.
- `src/watch.rs`: `WatchDriver` ja `GenSlab`il põhinev token-koha tabel; kauste, protsessi lõppu ja toore deskriptori ootamine.
- `src/mount.rs`: Mountitabel jälgib `EpollMountWatch`-i ja `GenSlab`-il põhinevat mountislottiabelit; sama jälgija mitu ootust registreerivad igaüks ühe `hio_slab::wait::WaitSet`-i, tühistamisel eemaldatakse ainult enda oma ning sündmuse saabudes ärkavad kõik allesolevad ootajad.
- `src/proc.rs`: `ProcSpawnDriver`, sidub hio_linux_sys protsessi tuletamise implementatsiooni.
- `src/shm.rs`: `ShmDriver` ja `EpollShm`.
- `src/splice.rs`: `SendFileHost`-i rakendus – ühe kõne ülempiir 1 MiB ja üks `libc::sendfile`-i kõne; `SendFileDriver` suunab jagatud skeleti `send_file_range`-ile, taaskatsed ja taganemine toimuvad hio_reactor'is.
- `src/net_ext.rs`: `NetExtDriver` sokettide optimeerimine ja native käepide ekspordi.
- `src/uds_pass.rs`: mitme deskriptori edastamine; `MAX_PASS_FD` ja sissetuleku-kuvanduse abinõud tulevad jagatud mootorist.
- `src/tty.rs`: terminali toormood ja mõõtmete lugemine-kirjutamine.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` ja `epoll.rs` katavad valmisoleku juhtimist, slotitabelit ja lükatud järjekorda; integreerimiskatsed asuvad `tests/` juures.
- Topoloogia ja kellad pakub hio_linux_sys; seda crate'i ei ekspordi neid korduvat.

## Kasutamine ja liidesed

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Teine lõim võib kloonida EpollWake'i ja kutsuda wake'i.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Põhiline draiver ja lõimede üle äratamine

- `EpollPlatform` realiseerib `Platform`: `probe_topo` naaseb hio_linux_sys `LinuxTopo`, `new_driver` loob praegusele lõime sidutud `Rc<EpollDriver>` ja lõimede üle kloonitav `EpollWake`. `EpollDriver::new` on privaatne; konstrueerimine käib ühtlasi selle sissekände kaudu.
- `EpollDriver` realiseerib `IoDriver`: `flush_submit` (valmisolekumudelid ei omada esitamise järge, naaseb käesolevas voorus lukustatud signaaliedastuste arvu), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (naaseb `epoll` deskriptori) ja `local_wake`.
- `EpollDriver::cfg()` tagastab jõustuva `DriverCfg`-u: enne konstrueerimist kontrollitakse parameetreid, `SqPoll`, `IoPoll` ja `napi` ühtlustatakse katkestuseootuseks, pesa pingulootuse eelarve ja `setup_tier` säilitatakse muutmata; `register_aux_drain` registreerib nõrga viitega abistava tühjendushaagi; `fs` aktiveerimisel teatab `fs_pool_started` käesoleva tsükli kettapargi käivitamisest ja `fs_pool` käivitab selle.
- `EpollWake` realiseerib `RemoteWake`; `wake`i saab kutsuda mistahes lõimes. Käepide loob `new_driver`; koopia jagavad sama `eventfd`. Loo suletud järgnev kutsu on tühi operatsioon.
- `hio_posix::aux::AuxDrain::drain` naaseb käesolevas voorus töödeldud sissekannete arvu. `submit_wait` tühjendab registreeritud allikad undmisen eel ja naasmisel üks kord; pealõime sisestatud sissekanded ei pea ajastit ootama.

### Topoloogia ja kellad

- hio_linux_sys `LinuxTopo` realiseerib `Topology`i, loeb lubatud loogilisi CPU-sid ja pakub `pin_current`i, `pin_verify` tuumale sidumiseks.
- hio_linux_sys `LinuxClock` realiseerib `Clock`i; `now_ns` loeb monotoonseid kella; `mono_now_ns` naaseb sama kella nanosekundiaegseid silti.
- `platform::IS_NATIVE` näitab, kas käesolev kompileerimine on suunatud Linuxi platvormile.

### Soketid ja puhvrid

Vajalik `net` omaduse sisselülitamine.

- `UnboundSock` paabib veel ühelegi looga mitte kuuluva deskriptori, realiseerib `AsRawFd` ja `AsFd`, võimaldab `domain` ja `sock_type` abil vaadata protokolliperekonda ja tüüpi ning väärtusena sihttuule tuulele üle viia.
- `EpollSock` on juba looga omamist sokett, pakub `raw_fd`i, `domain`i, `sock_type` ja `AsRawFd`i. See tüüp ei saa lõimede üle liikuda; suletud `raw_fd` naaseb `-1`.
- `EpollBufPool` ja `EpollManagedBuf` on vastavalt [hio_buf](https://docs.rs/hio_buf) `ManagedBufPool` ja `ManagedBuf` tüübi aliasid; jagavad sama implementatsiooni teiste backendidega.
- `EpollDriver` realiseerib `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` ja vaikimisi `sock_drop`; lisaks realiseerib `NetStdDriver`, pakub `sock_from_std_tcp` ja `sock_from_std_udp`.
- Uued deskriptorid seatakse ühtlasi mittenõudvaks ja `FD_CLOEXEC`iks; rakendatakse `SockCfg` alusel aadressi taaskasutamist, sissetuleku-kuvanduse puhvreid ja `IPV6_V6ONLY` jms valikuid.

### TCP ja faili edastamine

Vajalik `tcp` omaduse sisselülitamine.

- `EpollDriver` realiseerib `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`.
- `tcp_connect_with` lõpetab tavalise ühenduse loomise enne esimese paketi saamist; asünkroonne ühenduse loomine kasutab kirjutatava valmisoleku signaalina ja `SO_ERROR`iga eristab edukust tagasilükkamisel.
- `tcp_recv_managed` aktsepteerib ainult tuuma poolt edastatud lugemisvalmiduse ning rendib pooliblocki iga soketi 3-bitise kohanduva suurusklassi (K1/K2/K4/K16/K64, algne K4) järgi: kui blokki mahtuvus on täielikult loetud, tõuseb üks tase; pärast järjestikke lühikesi lugemisi langeb üks tase; `EAGAIN` hoiab taset. Kuumal teel ei kutsuta enam `FIONREAD`-i ega vajata enam `MSG_PEEK`-i vananenud servade uuesti kontrollimiseks; `FIONREAD` jääb alles ainult `NetExtDriver::sock_fionread` avaliku võimekuse päringu liidestina.
- Vektori vastuvõtmine kasutab `readv`i, vektori edastamine kasutab `MSG_NOSIGNAL`iga `sendmsg`i; kuni 16 `iovec`i hoitakse pila, suurema puhul liigutatakse heapile ja piiratud `UIO_MAXIOV`-ga. `tcp_send_zc` ei omada `epoll`il nullkopeerimise teed, on identne `tcp_send`iga.
- Kui `fs` ja `tcp` on korraga aktiveeritud, annab `SendFileDriver::send_file_raw` failiintervalli jagatud skelettfunktsioonile `send_file_range`; valideerimine, kirjutatavate bitide tagasilükkamine ja vigade klassifitseerimine toimuvad kõik hio_reactor-is, samal ajal kui see crate teeb ainult ühe `sendfile`-kutsu. Nullpikkuse korral tagastatakse enne klemmitamist `Ok(0)` – `sendfile` tõlgendab selle faili lõpuni saatmisena; pikkus kärbitakse `i64`-ga esitatava vahemiku piiresse ning nihke väljumine vahemikust põhjustab vea ainult siis, kui pikkus on suurem kui null.
- `ktls` aktiveerimisel teatab `EpollSock`-i `AsKtlsFd` rakendus `ktls_supported` abil `probe_kernel_tls` vahemälu tulemusest; `install_ktls` lükkab `install_ktls_stream` kaudu tagasi mittevoolulised käsitlused ja installib seejärel saatmis- ja vastuvõtmevõtmed; `EpollDriver`-i võimebitt `ktls` võrdub `all(tcp, ktls)`-ga ning on aktiveerimata korral false.

### UDP edastus

Vajalik `udp` omaduse sisselülitamine.

- `EpollDriver` realiseerib `UdpDriver`: sünkroonne konfiguratsioon `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asünkroonne saatmine-vastuvõtt `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; mitteblokeeruv kiirtee `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Ühe partii ülempiir määratakse partii mahutavuse järgi. Partiipakete saatmisel ja vastuvõtmisel proovitakse esmalt kogu partiat ühe `recvmmsg`- või `sendmmsg`-kutsuga lõpule viia; kui tuumak seda ei toeta, lülitutakse tagasi paketi kaupa toimivatele `recvmsg`- ja `sendmsg`-kutsudele.
- `set_gro` seadistab `UDP_GRO`-sõna; `gso_max_seg` tuvastab ühe katsega `UDP_SEGMENT`-i toe olemasolu ja tagastab aadressi perekonna järgi koormuse ülempiiri (IPv4 puhul 65507, IPv6 puhul 65487), kuid tagastab 1, kui tuvastamine või lähtestamine ebaõnnestub; `udp_send_gso` ühendab segmendid üheks `sendmsg`-kutsuks koos `UDP_SEGMENT`-sõnaga, kusjuures segmentide arv piiratakse segmentide mahutavusega.
- Ühendatud soketi siht-aadressi kontrollib omamise ja `udp_connect` vahemälu teise pooluse; bulk edastamisel ei kutsuta iga partii `getpeername`i; siht-aadressi mittesobumisel keeldutakse ikkagi `EISCONN`-iga.

### Unixi domeni soketid

Vajalik `uds` omaduse sisselülitamine.

- `EpollDriver` realiseerib `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ja `uds_shutdown`; toetab failisüsteemi teed ja abstraktseid nimesid, mille esimene bait on NUL.
- `uds_bind` kohtab `EADDRINUSE`-i juures esmalt teede kontrolli; ainult endiselt soketi faili ja ühenduse tagasilükkavate vanade sissekannete kustutatakse ning proovitakse uuesti; aktiivsed järelevalvjad ja tavalised failid jäävad puutumata.

### Failioperatsioonid

Vajalik `fs` omaduse sisselülitamine.

- `EpollFile` pakub `raw_fd`i, `AsRawFd` ja `Debug`i. Suletud `raw_fd` naaseb `-1`.
- `EpollDriver` realiseerib `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, vaikimisi `file_drop`, ning `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` toetab `O_DIRECT`i ja vahemälu sulgemise viipa; asukoha lugemine-kirjutamine kasutab `pread`i ja `pwrite`-i, liigutamata jagatud faili kursorit; `file_sync` `SyncMode::Data` ja `Barrier` lähevad `fdatasync`-i, `Full` läheb `fsync`-i.
- `EpollDriver` realiseerib `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` ja `fs_set_time`.

### Signaalid

Vajalik `signal` omaduse sisselülitamine.

- `EpollDriver` realiseerib `SignalDriver`i; `Cap::signal` on `POSIX_SUPPORTED` ning pakub `signal_open`i, `signal_next`i ja `signal_close`i. Signaali käepide on `hio_linux_sys::signal::LinuxSignal`, jagab sama protsessitaseme signaalide registreerimist ja käsitlejat `io_uring` backendiga.
- Järelevalve olek vahemälust hoiab draiveris; `signal_open` paneb tõese, `signal_close` ja looga sulgemisel värskendatakse tegeliku oleku järgi; ilma järelevalvajata voor ei laena signaalistatust.

### Mitmeplatvormiline kompileerimine

Mitted Linuxi sihtmärkudel on crate peamine keha tühi; draiveri, võrgu, faili ja signaalitüüpe ei ole olemas. Ülemmarginaalset workspace suudab seetõttu lõpetada mitmeplatvormilise kompileerimise ja kontrolli macOS, Windows jms keskkondades.

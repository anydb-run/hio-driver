# hio_epoll

hio izpildes laika Linux gatavības tipa aizmugure. Tā izmanto vienu `epoll` deskriptoru, lai nes vienkodola notikumu ciklu, piedāvājot starpdaļītāja modināšanu, topoloģiju un pulksteni, ligzdu gatavības pārvaldību, TCP, UDP, Unix domēna ligzdas, failu darbības, signālu novērošanu un `sendfile` nosūtīšanu.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) var izmantot tieši, vai arī automātiskajā režīmā, ja kodols neatbalsta `io_uring` (piemēram, versija ir zemāka par 5.1) vai konteinera atļaujas ir ierobežotas, pārslēgties uz šo crate. Abi izmanto vienus un tos pašus publiskos tipus un [hio_trait](https://docs.rs/hio_trait) draivera saskaņas saskarni, tāpēc augstākā līmeņa protokoliem nav jāzina, kurš faktiskais aizmugures risinājums tiek izmantots.

`epoll` nevar virzīt parastus failus, disku izsaukumus uztver pa pieprasījumu uzsākts koplietotais diska baseina daļītājs, pabeigšanas notikumi kopā ar modinājumu atgriežas notikumu ciklā.

## Galvenās īpašības

- Viena deskriptora notikumu cikls: `epoll_create1` izveido ciklu, `epoll_pwait2` ar nanosekunžu laika limitu apkopo gatavību (vecāki kodoli atkāpjas uz augšup noapaļotu milisekunžu `epoll_wait`), vienā kārtā maksimāli 128 notikumi, pēc brīvā laika atgūšanas saglabāti 32 sloti.
- Robežas trigerēšana: pieņemot ligzdu (socket adoption), vienreiz reģistrē lasīšanas interesi `EPOLLIN | EPOLLET | EPOLLRDHUP`; lasīšanas puses robeža ziņo tikai par patiesām stāvokļa pārejām. `EPOLLET` nosakās pēc reģistrētā vienuma, nevis pēc notikuma bitiem, tāpēc arī rakstīšanas interese `EPOLLOUT` tiek trigerēta pēc robežas: tā tiek pievienota tam pašam reģistrējumam, kad rakstītājs pirmo reizi apstājas, un paliek tajā pastāvīgi. Pēc tam ikreiz, kad rakstīšanas laikā rodas `EAGAIN`, kodols ziņo par jaunu sarakstīšanas robežu; stabilā stāvoklī rakstīšanas apturēšana vairs nerada `EPOLL_CTL_MOD`. Katrai ligzda tiek reģistrēts kodolā jau izmantoto interešu režīms, un reģistrējums tiek mainīts tikai pirmajā konfigurēšanas reizē; ja modifikācija neizdodas, kešatmiņā esošie gatavības biti tiek dzēsti un kļūda tiek atstāta nākamajai gaidīšanai, nekādā gadījumā to neuzskatot par gatavību.
- Lasīšanas puses gatavības kešatmiņas vārti: ja viena lasīšana ir īsāka par bufera kapacitāti, tas pierāda, ka ligzda ir iztukšota, tūlīt notīra `RD_READY` / `RD_ASSUMED`, nākamā saņemšana apstājas `epoll_pwait2`; lasīšana pilnā logā saglabā kešatmiņas bitus, malas aktivizēts kodols vairs neziņo par to pašu lasāmo stāvokli, kešatmiņas bits ļauj nākamajai saņemšanai tieši iet kodolā, nevis pastāvīgi apstāties. Nulles bītes rezultāts (otra pusē pusāslaužts) saglabā kešatmiņas bitus, sekojošās lasīšanas turpina tieši atgriezt 0. Moduļa dokumentācija norāda šo "iztukšošanai līdz `EAGAIN` vai pilna loga saglabāšana" invarianti.
- Gatavības kešatmiņa un paaudžu validācija: roktura ietvars koplieto dzinēja [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock` un tieši satur `Rc<SockReady>`; karstajā ceļā gatavības bits tiek nolasīts no kešatmiņas, neaizņemot draiveri un neveicot tabulas meklēšanu. `SockReadyTable` katram slotam validē `ReadyKey` paaudzi, tāpēc nokavēti kodola notikumi nevar trāpīt jau atbrīvotā vai atkārtoti izmantotā slotā.
- Pusāslaužts un novecojušu kļūdu izolācija: `EPOLLRDHUP` tiek reģistrēts kā `RD_EOF`, kas norāda tikai, ka otrā pusē ir aizslēgusi rakstīšanas pusi, nemodina rakstīšanas gaidītājus; sastopot `WouldBlock`, notīra kešatmiņas bitus un novecojušo `RD_ERR`, joprojām esošās kļūdas ziņo nākamais `EPOLLERR`.
- Bez signālu nosūtīšanas: `send` ceļi vienmēr nes `MSG_NOSIGNAL`, otrās puses reset atgriežas kā kļūda, nerodot `SIGPIPE`.
- Ligzdu aktīvā novērošana: ja `DriverCfg.net_busy_poll_us` nav nulle, pieņemtajām ligzdam (arī `sock_from_std_tcp` / `sock_from_std_udp`) vienreiz tiek iestatīts `SO_BUSY_POLL`, un atbilstoši izsaukuma daļītāja pašreizējam kodolam iestatīts `SO_INCOMING_CPU`, lai tīkla stacks šīs ligzdas saņemšanas soft interrupts paliktu tajā pašā kodolā. Ja kodols neatbalsta vai noraida kādu no opcijām, paliek noklusējuma pārtraukumu ceļš, pieņemšana joprojām ir veiksmīga.
- Starpdaļītāja modināšana: `EpollWake` sastāv no `eventfd` un koplietotā `AwakeFlag`. Mērķa cikla darbības laikā tiek tikai iestatīts karogs, rakstītājs raksta skaitītāju tikai tad, kad mērķis ir gandrīz iet gulēt; cikla aizslēgšanas pēc modināšana ir tukša operācija.
- Tīras kārtas nulles aizņēmums: signālu aprīkojuma stāvoklis kešatmiņā uz `EpollDriver`, ja nav monitoru, visa kārta izlaiž signālu stāvokļa aizņēmumu; četri daļītāja lokālie aizkavētās atbrīvošanas rindu vispirms pārbauda tukšumu, tukša kārta neveic vājas atsauces degradāciju ne neaizņemas rindu aizņēmumu.
- Paaudžu slotu tabulas atkārtota izmantošana: kataloga / procesa / izejošo deskriptoru monitoru un piekļūdes monitoru sloti tiek uzturēti [hio_slab](https://docs.rs/hio_slab) `GenSlab` pa indeksa un paaudzes O(1) pozicionēšanu, vēlīgie kodola notikumi neuztver atbrīvotus vai pārlietotus slotus.
- Koplietota pastāvīga klausīšanās reģistrācija: draivera paša direktoriju klausīšanās koplieto vienu `inotify` desriptoru. Pirmajā lietošanas reizē tas tiek reģistrēts vienreiz, bet pēc tam tiek tikai no jauna aktivizēta vienreizēja interese; pēc gaidīšanas beigām kodola reģistrējumos vairs netiek pievienoti vai dzēsti ieraksti. Ārējais `LinuxDirWatch` katras gaidīšanas laikā reģistrē savu desriptoru neatkarīgā slotā; aizverot, tas tiek atbrīvots kopā ar desriptoru, un katrai paralēlai gaidīšanai ir sava waker. Nokavētas atbrīvošanas rinda nes līdzi desriptora īpašumtiesības, tāpēc nokavēta atcelšana nevar kļūdaini izdzēst jaunu reģistrāciju ar to pašu numuru.
- Koplietoto pamatdaļu atkārtota izmantošana: [hio_posix](https://docs.rs/hio_posix) piedāvā failu baseinu un ligzdu palīgus, [hio_linux_sys](https://docs.rs/hio_linux_sys) piedāvā topoloģiju, pulksteni, signālu motoru, sērijas kataloga skenēšanu, procesa atvasināšanu, koplietoto atmiņu, failu monitoru un izejošo deskriptoru novērošanu, divi Linux aizmugures dalās ar vienu un to pašu implementāciju.
- Nulles kopēšana kodolā: vienlaikus aktivizējot `fs` un `tcp`, tiek īstenots `SendFileHost`, kas ar `libc::sendfile` pārsūta faila diapazonu uz straumes ligzdu. Vienreizējās izsaukuma augšējo robežu nosaka šī āķa `TRANSFER_MAX` (1 MiB). Pirms katra bloka izsaukuma tiek pārbaudīts kešatmiņas sarakstīšanas bits; ja bloks vēl nav gatavs, darbība apstājas. Kad sūtīšanas buferis ir pilns, pārraide tiek turpināta nākamajā sarakstīšanas gatavības ciklā.
- Sinhrona iznīcināšana: `EpollSock` `Drop` izsaukuma daļītājā droši atceļ reģistrāciju, atgriež slotu, aizslēdz deskriptoru un modina apstātos uzdevumus; `EpollFile` ar `Rc<OwnedFd>` koplieto deskriptoru, ceļa uzdevumi tur kopijas, pēdējais turētājs aizslēdz. Augšējais slānis ar noklusējuma `sock_drop` / `file_drop` tieši izmet rokas, atbrīvošana neizsūta uzdevumus.
- Ortonālas īpašības šķēles: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` — katra ar saviem vārtiem, atbilstoši nepieciešamībai ieviešot attiecīgos primitīvus; ne-Linux mērķi joprojām ir kompilējami.

## Īpašību slāgi

- Noklusējuma tukšās funkcionalitātes: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (aktivizējot arī `hio_posix/net`, `hio_reactor/net` un `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, ligzdu gatavības stāvoklis un `NetDriver` / `NetStdDriver`
- `tcp` (aktivizējot arī `net`, `hio_posix/tcp` un `hio_reactor/tcp`): `TcpDriver` implementācija, vektoru sūtīšana un saņemšana, kā arī pārvaldītas datu pakotņu saņemšana, iznomājot blokus atbilstoši adaptīvajām izmēra klasiem
- `udp` (aktivizējot arī `net`, `hio_posix/udp` un `hio_reactor/udp`): `UdpDriver` implementācija, masveida sūtīšana un saņemšana, ECN sūtīšana un saņemšana, kā arī fragmentēta sūtīšana
- `uds` (aktivizējot arī `net`, `hio_posix/uds` un `hio_reactor/uds`): `UdsDriver` implementācija, ceļu un abstraktās nosaukumu telpas ligzdas
- `fs` (aktivizējot arī `hio_posix/fs`, `hio_linux_sys/fs` un `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, koplietojot [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) dzinēju
- `ktls` (aktivizējot arī `hio_linux_sys/ktls`): vienlaikus aktivizējot `tcp`, `EpollSock` īsteno `AsKtlsFd`; `ktls_supported` ziņo par noteikšanas rezultātu, bet `install_ktls` ar `install_ktls_stream` palīdzību instalē sūtīšanas un saņemšanas atslēgas
- `signal` (aktivizējot arī `hio_posix/signal` un `hio_linux_sys/signal`): `SignalDriver`; signāla rokturis ir hio_linux_sys `LinuxSignal`
- `shm` (aktivizējot arī `hio_linux_sys/shm`): `ShmDriver` un `EpollShm`
- `proc` (aktivizējot arī `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` un `proc_kill`
- `tty` (aktivizējot arī `hio_posix/tty`): `TtyDriver` un `EpollRawGuard`
- `watch` (aktivizējot arī `hio_linux_sys/watch`): `WatchDriver`, direktoriju klausīšanās, procesu iziešanas gaidīšana, izejvārdu gaidīšana un montāžas tabulas klausīšanās ar `EpollMountWatch`

Vienlaikus aktivizējot `fs` un `tcp`, `EpollDriver` papildus īsteno `SendFileHost` un `SendFileDriver`.

## Failu izkārtojums

- `src/lib.rs`: moduļu organizācija, īpašību slāgi un crate saknes publiskā eksportēšana.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` notikumu cikls, kopīgs gatavības stāvoklis `ReactorInner`, palīgiztukšošana un `hio_slab::DeferQueue` atliktā rinda (rakstīšanas interešu izmaiņas, ligzdu/lausas atbrīvošana).
- `src/wake.rs`: `EpollWake`, kas sastāv no `eventfd` un `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost` implementācija, `NetDriver` / `NetStdDriver` pārsūtīšana uz koplietojamo motoru, kā arī lasīšanas puses gatavības kešatmiņas vārti (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver` pārsūtīšana un `StreamVecHost` `MSG_NOSIGNAL` izkliedētā nosūtīšana.
- `src/udp.rs`: `UdpDriver` pārsūtīšana un `UdpBatchHost` pakše pa paksei atkāpe.
- `src/uds.rs`: `UdsDriver` pārsūtīšana; ceļš un abstraktā nosaukuma telpa tiek kodēti ar koplietojamā motora palīdzību.
- `src/fs.rs`: neaizsargāts `EpollFile` roka, `FsBlockHost` saiste un `FsDriver` pārsūtīšana; vispārīgās darbības nodrošina `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, izkliedētā/apkopotā lasīšana/rakstīšana, intervālu slēdzene, saites un laika zīmogumi.
- `src/fs_bulk.rs`: hio_linux_sys sērijas kataloga skenēšanu un datu nesēja informācijas vaicājumus nodod diska baseinam izpildīšanai.
- `src/signal.rs`: `SignalDriver`, kas savieno ar hio_linux_sys procesa līmeņa signālu reģistru.
- `src/watch.rs`: `WatchDriver` un uz `GenSlab` balstīta žetona slotu tabula; kataloga monitori, procesa iziešanas gaidīšana un izejošo deskriptoru gaidīšana.
- `src/mount.rs`: montāšanas tabulas klausītājs `EpollMountWatch` un uz `GenSlab` balstīta montāšanas slota tabula; katram no vairākiem gaidītājiem vienā klausītājā ir reģistrēts atsevišķs `hio_slab::wait::WaitSet` — atcelšana noņem tikai sevi, notikuma saņemšana modina visus aktīvos gaidītājus.
- `src/proc.rs`: `ProcSpawnDriver`, saistīts ar hio_linux_sys procesa atvasināšanas implementāciju.
- `src/shm.rs`: `ShmDriver` un `EpollShm`.
- `src/splice.rs`: `SendFileHost` implementācija ar 1 MiB vienreizējo augšējo robežu un vienu `libc::sendfile` izsaukumu; `SendFileDriver` pārsūta darbību koplietotajam skeletam `send_file_range`, bet atkārtotie mēģinājumi un atkāpšanās tiek pārvaldīti hio_reactor.
- `src/net_ext.rs`: `NetExtDriver` ligzdu vadīšana un natīvās rokas eksportēšana.
- `src/uds_pass.rs`: daudzu deskriptoru pārsūtīšana, `MAX_PASS_FD` un nosūtīšanas/saņemšanas palīgus sniedz koplietotais motors.
- `src/tty.rs`: termināļa neapstrādātais režīms un izmēra lasīšana/rakstīšana.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` un `epoll.rs` aptver gatavības vārtus, sprāgu tabulu un atliktās rindas; integrācijas testus atrod `tests/` saknē.
- Topoloģiju un pulksteni sniedz hio_linux_sys, šis crate tos neatkārtoti neeksportē.

## Izmantošana un saskarne

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Citi daļītāji var klonēt EpollWake un tad izsaukt wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Pamatvirzītājs un starpdaļītāja modināšana

- `EpollPlatform` implementē `Platform`: `probe_topo` atgriež hio_linux_sys `LinuxTopo`, `new_driver` izveido saistojošo šī daļītāja `Rc<EpollDriver>` un starpdaļītāja klonējamo `EpollWake`. `EpollDriver::new` ir privāts, konstruēšana vienmērnotiek caur šo izeju.
- `EpollDriver` implementē `IoDriver`: `flush_submit` (gatavības modelī nav nosūtīšanas rindas, atgriež šajā kārtā atslēgto signālu piegādes skaitu), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (atgriež `epoll` deskriptoru) un `local_wake`.
- `EpollDriver::cfg()` atgriež spēkā esošo `DriverCfg`: pirms konstrukcijas validē parametrus; `SqPoll`, `IoPoll` un `napi` normalizē uz pārtraukuma gaidīšanu, ligzdas aizņemtās gaidīšanas budžets un `setup_tier` saglabā nemainīti; `register_aux_drain` reģistrē vājas atsauces palīgiztukšošanas āķi; pēc `fs` ieslēgšanas `fs_pool_started` un `fs_pool` attiecīgi ziņo par un palaiž šī cikla diska pulku.
- `EpollWake` implementē `RemoteWake`, `wake` var izsaukt jebkurā daļītājā. Rokas ģenerē `new_driver`, klonas koplieto vienu un to pašu `eventfd`; cikla aizslēgšanas pēc izsaukums kļūst par tukšu operāciju.
- `hio_posix::aux::AuxDrain::drain` atgriež šajā kārtā apstrādāto ierakstu skaitu. `submit_wait` pirms miega un pēc atgriešanās katru reizi iztukšo reģistrētos avotus, kodola daļītāja ievadītie ieraksti nav jāgaida no timerim.

### Topoloģija un pulkstenis

- hio_linux_sys `LinuxTopo` implementē `Topology`, lasa atļautos lietoto loģisko CPU un piedāvā `pin_current`, `pin_verify` kodola piesaisti.
- hio_linux_sys `LinuxClock` implementē `Clock`, `now_ns` lasa monoto pulksteni; `mono_now_ns` atgriež tā paša pulkstenī nanosekunžu laika zīmogumu.
- `platform::IS_NATIVE` norāda, vai pašreizējā kompilācija ir domāta Linux platformai.

### Ligzdas un buferi

Nepieciešams ieslēgt `net` īpašību.

- `UnboundSock` apšauj vēl nesaistītu ar kādu ciklu deskriptoru, implementē `AsRawFd` un `AsFd`, ar `domain` un `sock_type` var apskatīt protokola saimi un tipu, un pārvietot pa vērtību uz mērķa kodolu.
- `EpollSock` ir cikla pieņemtā ligzda, kas sniedz `raw_fd`, `domain`, `sock_type` un `AsRawFd`. Šis tips nav pārneseams starp daļītājiem; aizslēgšanas pēc `raw_fd` atgriež `-1`.
- `EpollBufPool` un `EpollManagedBuf` ir attiecīgi [hio_buf](https://docs.rs/hio_buf) `ManagedBufPool` un `ManagedBuf` tipa aliasi, kas koplieto vienu un to pašu implementāciju ar citām aizmugurēm.
- `EpollDriver` implementē `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` un noklusējuma `sock_drop`; turpmāk implementē `NetStdDriver`, kas sniedz `sock_from_std_tcp` un `sock_from_std_udp`.
- Jauni izveidotie deskriptori vienm tiek iestatīti kā neblokējoši un ar `FD_CLOEXEC`, un pēc `SockCfg` tiek piemērotas adreses atkārtošana, nosūtīšanas/saņemšanas buferi un `IPV6_V6ONLY` u. c. opcijas.

### TCP un failu nosūtīšana

Nepieciešams ieslēgt `tcp` īpašību.

- `EpollDriver` implementē `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` un `tcp_shutdown`.
- `tcp_connect_with` vispirms pabeidz parasto savienošanu un tad nosūta pirmo paketi; asinhronā savienošanai rakstāmās gatavības signāls, un `SO_ERROR` atšķir veiksmi no atteikuma.
- `tcp_recv_managed` akceptē tikai kodola piegādāto lasīšanas gatavību, katras ligzdas 3 bitu adaptīvo izmēra klasi (K1/K2/K4/K16/K64, sākotnēji K4) rezervē baseina blokus: lasot pilnu bloku kapacitāti, kāpj vienu pakāpi, pēc nepārtrauktām īsām lasīšanasām, krist vienu pakāpi, `EAGAIN` saglabā pakāpi. Karstajā ceļā vairs neizsauc `FIONREAD` un vairs nav nepieciešams `MSG_PEEK`, lai pārbaudītu novecojušas malas; `FIONREAD` paliek tikai kā `NetExtDriver::sock_fionread` publiskais spēju vaicājuma saskarne.
- Vektoru saņemšanai lieto `readv`, vektoru nosūtīšanai `sendmsg` ar `MSG_NOSIGNAL`, līdz 16 `iovec` tiek novietoti uz kaites, to virsotne pārvietota uz kaudzi un ierobežota ar `UIO_MAXIOV`. `tcp_send_zc` `epoll` nav nulles kopēšanas ceļš, tā ir tāda pati kā `tcp_send`.
- Vienlaikus ieslēdzot `fs` un `tcp`, `SendFileDriver::send_file_raw` nodoļ faila diapazonu kopīgajam skeletam `send_file_range`; validācija, rakstāmās bita atkāpšanās un kļūdu klasifikācija notiek `hio_reactor`, bet šajā crate tiek izpildīts tikai viens `sendfile`. Nulles garums pirms apgriešanas atgriež `Ok(0)`, un `sendfile` to interpretē kā nosūtīšanu līdz faila beigām; garums tiek apgriezts atbilstoši `i64` reprezentējamajam diapazonam, bet nobīdes pārsniegšana tiek uzskatīta par kļūdu tikai tad, ja garums ir lielāks par nulli.
- Pēc `ktls` ieslēgšanas `EpollSock` `AsKtlsFd` īstenojums ar `ktls_supported` paziņo `probe_kernel_tls` kešatmiņas rezultātu; `install_ktls` caur `install_ktls_stream` noraida neplūsmas rokturus un pēc tam instalē sūtīšanas un saņemšanas atslēgas; `EpollDriver` spējas bits `ktls` ir `all(tcp, ktls)`, ja nav ieslēgts — `false`.

### UDP pārsūtīšana

Nepieciešams ieslēgt `udp` īpašību.

- `EpollDriver` realizē `UdpDriver`: sinhrona konfigurācija `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asinhrona sūtīšana/saņemšana `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; nebloķējošā ātrā ceļa `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Vienas partijas augšējā robeža tiek noteikta pēc partijas ietilpības. Partiju saņemšanai un nosūtīšanai vispirms tiek mēģināts ar vienu `recvmmsg` vai `sendmmsg` pabeigt visu partiju; ja kodols to neīsteno, tiek izmantots pakāpenisks `recvmsg` un `sendmsg` katram paketēm.
- `set_gro` iestatī `UDP_GRO`; `gso_max_seg` ar vienu izmēģinājuma iestatījumu nosaka `UDP_SEGMENT` atbalstu un atgriež lietderīgās slodzes augšējo robežu atbilstoši adreses saimei (IPv4 — 65507, IPv6 — 65487); ja izmēģinājums vai atiestatīšana neizdodas, tiek atgriezts 1; `udp_send_gso` apvieno segmentus vienā `sendmsg` ar `UDP_SEGMENT`, un segmentu skaitu ierobežo segmentācijas ietilpība.
- Saistītas ligzdas mērķa adrese tiek validēta pieņemšanas un `udp_connect` kešatmiņā saglabātais pretinieks, sērijas nosūtīšana neizsauc `getpeername` katru sēriju; mērķa adreses neatbilstības gadījumā joprojām tiek atteikts ar `EISCONN`.

### Unix domēna ligzdas

Nepieciešams ieslēgt `uds` īpašību.

- `EpollDriver` implementē `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` un `uds_shutdown`, atbalsta failu sistēmas ceļu un abstraktu nosaukumu, kura pirmais simbols ir NUL.
- `uds_bind` sastopot `EADDRINUSE` vispirms izpēta ceļu; tikai senie ieraksti, kas joprojām ir ligzdas faili un kur savienojums tika noraidīts, tiek dzēsti un mēģināti atkārtoti, aktīvi monitori un parastie faili paliek neskarti.

### Failu darbības

Nep

- `EpollFile` sniedz `raw_fd`, `AsRawFd` un `Debug`. Aizslēgšanas pēc `raw_fd` atgriež `-1`.
- `EpollDriver` implementē `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, noklusējuma `file_drop`, kā arī `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` atbalsta `O_DIRECT` un kešatmiņas izslēgšanas padomu; norādītas pozīcijas lasīšana/rakstīšana izmanto `pread` un `pwrite`, nepārvietojot koplietoto faila kursoru; `file_sync` `SyncMode::Data` un `Barrier` izmanto `fdatasync`, `Full` izmanto `fsync`.
- `EpollDriver` implementē `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` un `fs_set_time`.

### Signāli

Nepieciešams ieslēgt `signal` īpašību.

- `EpollDriver` implementē `SignalDriver`, `Cap::signal` ir `POSIX_SUPPORTED`, un sniedz `signal_open`, `signal_next` un `signal_close`; signālu roka ir `hio_linux_sys::signal::LinuxSignal`, kas koplieto vienu un to pašu procesa līmeņa signālu reģistrāciju un apstrādātāju ar `io_uring` aizmuguri.
- Aprīkojuma stāvoklis kešatmiņā uz virzītāja, `signal_open` iestatīta uz patiesu, `signal_close` un cikla aizslēgšanas laikā atsvaidzota pēc reālā stāvokļa; kārta bez monitoriem neaizņemas signālu stāvokli.

### Krossplatformas kompilācija

Ne-Linux mērķos crate pamatdaļa ir tukša, virzītāja, tīkla, failu un signālu tipi neeksistē. Augšējā darba telpa tāpēc var pabeigt krossplatformas kompilāciju un pārbaudi macOS, Windows u. c. vidēs.

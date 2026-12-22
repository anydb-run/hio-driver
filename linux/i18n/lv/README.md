# hio_linux

hio darbspējas vides Linux aizmugure, kas vienlaikus nodrošina `io_uring` pabeigšanas tipa notikumu ciklu un `epoll` gatavības tipa notikumu ciklu, piedāvājot vienkodola izpildes ciklam topoloģijas noteikšanu, starpvēdņu modināšanu, fiksētus faila slotus, TCP, kodola TLS, UDP partiju apstrādi un segmentu agregāciju, Unix domēna ligzdas un failu asinhronās primitīvas.

Viena izlaide automātiski izvēlas aizmuguri atbilstoši darbspējas videi: jauns kodols izmanto `io_uring`, vecs kodols vai ierobežots konteineris pārslēdzas uz `epoll`. Abi cikli koplieto vienu un to pašu publisko tipu kopumu; `LinuxDriver` un katra roktava ir kompilācijas laika aizmugures varbūve, protola slānim nav jāzina par faktiskā ieviešanas detaļām.

Pabeigšanas tipa kodola pieprasījumi pirms atgriešanas turpina turēt buferus un aprakstītāja stāvokli, savukārt parastās sistēmas vādes nepieder nevienam gredzenam. `hio_linux` fiksē gredzena instanci, lidojošos slotus un buferu pulku vienā darba kodolā, vienīgi starpvēdēm kopīga modināšanas roktava ir `LinuxWake`; modināšana prioritāri izmanto kopīgo atomāro modināšanas karogu, vienprocesā darba kodolā var tieši caz ziņu gredzenu piegādāt pabeigšanas notikumus.

## Galvenās iezīmes

- Dubultās aizmugures automātā pielāgošana: `LinuxBackend` atšķir automātisko, piespiedu `io_uring` un piespiedu `epoll`; automātiskajā režīmā noteikšanas rezultātu saglabā procesa līmeņa trīs stāvokļu kešatmiņā (nezināms, pieejams, nepieejams). Nezināmā gadījumā vispirms pārbauda `io_uring_disabled`, tad faktiski izveido gredzenu — veiksmi fiksē kā pieejamu, spējas atteikumu kā nepieejamu; pieejamā gadījumā tieši izveido gredzenu, ja darbā laicā to atslēdz, maina uz nepieejamu; nepieejamā gadījumā tieši izmanto `epoll`. Pagaidu resursu trūkums tikai pārslēdz, nemaina kešatmiņu.
- Neveiksme nekavējoties pārslēdz: ja `io_uring_setup` atgriež `ENOSYS`, `EPERM`, `EACCES` vai `EINVAL`, fiksē kā pastāvīgi nepieejamu un pārslēdz uz `epoll`; sistēmās ar `io_uring_disabled=2` atlāiste netiek veikta. Pagaidu trūkumu gadījumā atlikušie kļūdas tiek pārvadātas nemainītas un netiek kešotas.
- Roktavas starpaizmugužu tūlītēja kļūda: `epoll` cikla ligzdu vai failu nododot `io_uring` vadītājam, saņem `InvalidInput`, nesaskaroties ar aprakstītājiem, kas nepieder šim ciklam.
- Nulles enkapsulācijas kodola saskarne: sūtījuma rindas ieraksti, pabeigtības rindas ieraksti un kopīgais gredzena galvene ir kodola ABI byte-līmenī kartēti, validēti ar kompilācijas laika izmēra un nobīdes apgalvojumiem, bez trešo pušu enkapsulācijas bibliotēkām.
- Pakāpenīga īpašumu saskaņošana: gredzena inicializēšana atkarībā no kodola versijas atbalsta līmeņa atgriežas pie `EINVAL` zīmēm; operatora kodu izpēte un gredzena aprakstītāju reģistrācija tiek centīgi aktivizētas, un trūkuma gadījumā atgriežas pie universālā ceļa.
- Jauktā starp-kodolu modināšana: `LinuxWake` tur modrības karoti, `eventfd` un mērķa gredzena aprakstītāju; ja mērķa kodols nav bezdarbībā, sistēmas izsaukums netiek aktivizēts, starp darba kodoliem prioritāri izmanto `IORING_OP_MSG_RING` nulles roktura piegādi, parastās vītnes atgriežas pie `eventfd`.
- Asinhrona atcelšana un bāreņu atgūšana: `OpFuture` ceļā esošajā stāvoklī, kad tiek atlaists, nodod bufera īpašuma tiesas spraudņa kontekstam un izveido asinhronu atcelšanas rindu, pēc kodola aizkavētā atgriešanas izlaiž bufera zonu, buferu gredzena aizņēmuma bloku vai jauno saņemšanas aprakstītāju.
- Vienreizējā iesniegšanas gaida: atmodināšanas polinga un starpprodukta iesniegums nonāk kodolā kopā ar to pašu `submit_and_wait(1, ...)`; gaidīšanas kārtas vairs nenošauj papildu sistēmas izsaukumu iesniegumam.
- Pagaidu buferu atkārtota izmantošana: īsa ceļa atvēršana un maza izkliedētā apvienošana koplieto vadītājā esošo `ScratchPool`; ceļa buferi un `iovec` tabula tiek atkārtoti izmantoti katra kārtā, un bezdarbības laikā atpakaļgūšana notiek ar plūsmas regulējumu pēc rezervēšanas limitam.
- Vienreizēja vietas meklēšana: pabeigšanas notikums izmanto vienu `get_checked_mut`, vienlaikus pārbaudot paaudzi un iegūstot vietu; atbrīvotas vai beigušās pabeigšanas tiek tieši izmestas, tabulu netiek saskata otrreiz.
- Sinhrona destrukcija: `LinuxFile` un `LinuxSock` koplieto vienkodola `Rc<OwnedFd>`; katra procesa darbība tur klonu; `Drop` caucam noklusējuma `file_drop` / `sock_drop` atcelšanas drošībā atbrīvo izsauces vārtā, neiekļaujot uzdevumus rindā.
- Kondicionāla bezdarbības atpakaļgūšana: `has_dirty_reclaim` tiek iestatīta kā patiesa tikai tad, ja slānī ir atbrīvojamas lapas, reģistrēta atpakaļgūšanas āķa, vai starpprodukta buferis pārsniedz rezervēšanas limitu; tukšgājiņa cikls līdz ar to var bezgalīgi bloķēties, ne tukšgājot.
- Ortonā īpašumu šķēles: `uring`, `poll` un `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` — katrs neatkarīgi slāgs kompilācijā; ne-Linux mērķos kompilējas tukša bibliotēka, garantējot, ka augstākās līmeņa darba telpa var pabeigt starplatformu pārbaudes.
- Aparatūras un vides noteikšana: kopīgās topoloģijas noteikšanā vienā un tajā pašā iterācijā tiek nolasīts katra atļautā CPU rādītājs `cpu_capacity`; momentuzņēmums tieši nosaka galīgo Perf/Eff klasifikāciju (saraksts `/sys/devices/cpu_atom/cpus` un `cpu_capacity` galējās vērtības; ja nav pieejama neviena informācija, tiek pieņemts Perf); modulis `tune` CPU kvotu nosaka, sekojot pašreizējā procesa cgroup v2 `cpu.max` (vai v1 `cpu,cpuacct` montējuma `cpu.cfs_quota_us`) priekšteču ķēdei, bet zemas enerģijas patēriņa režīmu nosaka pēc ACPI platformas līmeņa vai akumulatora stāvokļa; `ProfileEnv` sastāpa `hio` izpildes veidotājs, nesot tikai pamatlappušu izmēru un iepriekš iestatītās vērtības, savukārt kvotas, zemas enerģijas patēriņa režīms un topoloģijas momentuzņēmums tiek pārskaitļoti, izvedot `HardwareProfile`. Funkcija `probe_eff_cpu_li` vienā un tajā pašā noteikšanā nodrošina energoefektīvo kodolu sarakstu; `confine_eff_cpu` ierobežo bloķējošos darbiniekus līdz šim kopumam; `bind_local_numa` pirmajam atļautajam kodolam piešķir NUMA mezglam `MPOL_PREFERRED`, bet izsaukēji, kuriem topoloģija jau ir pieejama, izmanto `bind_local_numa_node`, lai tieši norādītu mezglu; ja kodols to neatbalsta, trūkst tiesību vai mezgls ir ārpus robežām, tiek atgriezts `false`, nevis izraisīta kļūda.
- Kopīgas Linux primitīvas: topoloģija, pulkstenis, signālu dzinējs, partiju kataloga skenēšana, procesu atvasa, kopīgā atmiņa, failu novērošana un kodola TLS centralizēti ieviests [hio_linux_sys](https://docs.rs/hio_linux_sys); šis kreits veic tikai līguma saistīšanu un pāreksportu.

## Īpašumu vārtu kontrole

- Noklusējuma funkcijas (`uring`, `poll`): abas beigu sistēmas ir izvēlējamas
- `uring` (līdztekus iespējojot `hio_uring`): `io_uring` pabeigšanas tipa cikls un `hio_uring` elementāro apla kodu konstantes
- `poll` (līdztekus iespējojot `hio_epoll`): `epoll` gatavības tipa cikls
- `net` (līdztekus iespējojot `hio_posix/net` un abas beigu sistēmas `net`): abām beigu sistēmām kopīgi izmantojamie `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`; `io_uring` fiksēto failu slota tabula
- `tcp` (līdztekus iespējojot `net`, `hio_posix/tcp` un abas beigu sistēmas `tcp`): `TcpDriver`; `io_uring` bufera apla pārvaldīta pakotu saņemšana (ieskaitot `ENOBUFS` papildināšanu) un `SEND_ZC`, savukārt `epoll` gatavības vadīta nosūtīšana un saņemšana
- `ktls` (līdztekus iespējojot `hio_linux_sys/ktls`): `SOL_TLS` / `TCP_ULP` atslēgu instalēšana; ja vienlaikus iespējots arī `tcp`, `LinuxSock` īsteno `AsKtlsFd`, bet pēc šīs funkcijas iespējošanas `ktls_supported` atgriež noteikšanas rezultātu, savukārt `install_ktls` ar `install_ktls_stream` starpniecību instalē saņemšanas un nosūtīšanas atslēgas
- `udp` (līdztekus iespējojot `net`, `hio_posix/udp` un abas beigu sistēmas `udp`): `UdpDriver`, masveida saņemšana un nosūtīšana, `set_ttl` / `dont_frag_ok` un nebloķējošais straujā ceļš; `io_uring` papildus nodrošina GSO/GRO segmentu apvienošanu
- `uds` (līdztekus iespējojot `net`, `hio_posix/uds` un abas beigu sistēmas `uds`): `UdsDriver` implementācija, `AF_UNIX` ceļu un abstrakto ligzdu asinhrona savienojuma izveide, saņemšana un nosūtīšana
- `fs` (līdztekus iespējojot `hio_posix/fs`, `hio_linux_sys/fs` un abas beigu sistēmas `fs`): `LinuxFile`, `FsDriver` fiksētas pozīcijas lasīšana un rakstīšana, `O_DIRECT`, `fsync`/`fdatasync`, iepriekšēja piešķiršana un direktoriju pārvaldība
- `signal` (līdztekus iespējojot `hio_posix/signal`, `hio_linux_sys/signal` un abas beigu sistēmas `signal`): `SignalDriver`, `LinuxSignal`; abas beigu sistēmas kopīgi izmanto `sigaction` apstrādātāju un modināšanas deskriptoru slotus
- `shm` (līdztekus iespējojot `hio_linux_sys/shm` un abas beigu sistēmas `shm`): `ShmDriver` un `LinuxShm`
- `proc` (līdztekus iespējojot `hio_linux_sys/proc` un abas beigu sistēmas `proc`): `ProcSpawnDriver`, `proc_spawn` un `proc_kill`
- `tty` (līdztekus iespējojot `hio_posix/tty` un abas beigu sistēmas `tty`): `TtyDriver` un `PosixRawGuard`
- `watch` (līdztekus iespējojot `hio_linux_sys/watch` un abas beigu sistēmas `watch`): `WatchDriver`, direktoriju uzraudzība, procesu iziešanas gaidīšana, elementāro deskriptoru gaidīšana un `LinuxMountWatch` / `LinuxMountWatchHandle`

Nepieciešams vismaz `uring` vai `poll` — citādi Linux mērķa kompilācija kļūdās. Ja vienlaikus iedarbināts `fs` un `tcp`, `LinuxDriver` papildus ievieš `SendFileDriver`: `io_uring` izmanto cauruļu pulka `splice`, `epoll` izmanto `sendfile`.

## Failu izkārtojums

Šis kreits satur tikai aizmugures izvēli un pārnēsājamā roktavu slāni; abu notikumu ciklu ieviešanas atrodas katrās savā aizmugures kreits.

- `src/lib.rs`: moduļu organizācija, īpašumu vārtu kontrole un crate saknes publiskā izlaiste.
- `src/tune.rs`: P/E kodolu tipi un enerģoefektīvo kodolu saraksts, cgroup CPU kvota, zemas darbspējas stāvoklis un NUMA lokālās saites atlāiste.
- `src/select/mod.rs`: `LinuxBackend` izvēle, vienreizēja noteikšana, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` un dažādu identifikatoru uzskaitījumu līguma tālākpārdošana; deklarējošie makro `forward!`, `forward_pair!`, `forward_async_triple!` u. c. ģenerē tālākpārdošanas implementācijas atbilstoši variantiem.
- `src/select/cache.rs`: procesa līmeņa `io_uring` pieejamības trīs stāvokļu kešatmiņa (nezināms, pieejams, nepieejams); visi darba kodoli kopīgi izmanto vienu un to pašu noteikšanas secinājumu.
- `src/select/fut.rs`: future tiek tieši novirzīti atbilstoši beigu sistēmai, bez papildu korutīnas slāņa, tādējādi izvairoties no vēl vienas aptaujas un atkārtota stāvokļu automāta.
- `src/select/net.rs`: abām beigu sistēmām kopīgi izmantojamie `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw`, kā arī `LinuxSock` funkcija `AsKtlsFd` atslēgu instalēšanai.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Katras vadītājas līgumu pārsūta atbilstoši pašreizējai aizmugurei uz `io_uring` vai `epoll`.
- Topoloģiju, pulksteni, signālu dzinēju, masveida direktoriju skenēšanu, procesu radīšanu, koplietoto atmiņu, failu uzraudzību un kodola TLS īsteno hio_linux_sys; crate sakne tikai pārdod `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` un kTLS saskarnes.
- `io_uring` pabeigšanas tipa ieviešana (kodola ABI, gredzeni, atcelšana, modināšana, ligzdas, buferu gredzeni un failu primitīvas) atrodas [hio_uring](https://docs.rs/hio_uring).
- `epoll` gatavības tipa ieviešana atrodas [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: starp-vītnes modināšana, asinhrona tukša darbība un laika limita bufera atgriešanas demonstrācija.

## Lietošana un saskarnes

Tālāk izvērstais pilnībā izpildāms piemērs atbilst `examples/wake_cancel.rs`:

```rust
//! Jaukta modināšana, asinhrona tukša darbība un laika limitā bufera atgriešana vienā Linux notikumu ciklā.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// io_uring cikls.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Darbības demonstrācija.
  pub fn run() -> io::Result<()> {
    // Bruto tukša darbība un laika limitācijas sloti pastāv tikai pabeigšanas tipa aizmugurē.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Parastās sistēmas vādes nesatur gredzenu, tāpēc var tikai palielināt notikumu skaitītāju.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asinhrona tukša darbība tiek pabeigta caz to pašu ciklu.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Laika limitācija tur buferu dzīvu, pēc ienāšanas atgriež nemainītu.
    let mut timeout = pin!(uring(&driver).timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Aizmugures izvēle

- `LinuxBackend::Auto` noklusējumā automātiski nosaka: vides mainīgais `HIO_LINUX_BACKEND` ir prioritāri, pēc tam izlasa `/proc/sys/kernel/io_uring_disabled`, visbeidzot ar vienu faktiskas `io_uring_setup` validāciju; veiksmīgi izveidotais gredzens tieši tiek izmantots, papildus atlāistes gredzens netiek radīts.
- `HIO_LINUX_BACKEND` pieņem `auto`, `uring`, `io_uring`, `epoll` un `poll`; citas vērtības atgriež `InvalidInput`.
- `LinuxDriver::with_backend` ļauj eksplicīti piespiest aizmuguri; pieprasīta aizmugure, kas nav iekompilēta, atgriež `Unsupported`.
- `LinuxDriver::backend` atgriež faktiski izmantoto `IoUring` vai `Epoll`.
- `LinuxPlatform::new_driver` ir ekvivalents `LinuxDriver::new`, izmantojot automātisko režīmu.

### Pamata vadītājs un starp-kodolu modināšana

- `LinuxPlatform` realizē `Platform`, ar `new_driver` izveido šai vītnei piesaistītu `Rc<LinuxDriver>` un starp vītnēm pārnēsājamo `LinuxWake`.
- `LinuxDriver` īsteno `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) un nodrošina `cfg`, `live_slot_cnt`, `as_uring` un `as_epoll`. Pabeigšanas metodes un cikla novērošanas metodes (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) ir saistītas ar konkrētu ciklu un tiek izsauktas, izmantojot `as_uring()` un iegūstot `UringDriver`.
- `LinuxWake` ievieš `RemoteWake`; `wake` domāts parastām vādes, `wake_from_core` tad, kad izsaucešajā vādei ir vadītājs un abi gali ir `io_uring`, prioritāri izmanto ziņu gredzena tiešo piegādi, citādi atkāpjas uz `eventfd`.

### Topoloģijas noteikšana un pulkstenis

- `LinuxTopo` realizē `Topology`, lasa sistēmas CPU, NUMA mezglus, hiperšķēluma grupas un cpuset/cgroup ierobežojumus un sniedz kodola afinitātes piesaisti.
- `LinuxClock` realizē `Clock`, `mono_now_ns` atgriež monotono nanosekundo laika zīmogu.
- `platform::IS_NATIVE` norāda, vai pašreizējā uzbūve ir vērsta uz Linux platformu.

### Vispārīgas ligzdas un fiksēto failu tabula

Nepieciešams ieslēgt `net` īpašumu.

- `UnboundSock` apkorpusē pamatligzdas aprakstītāju, kas vēl nav saistīts ar konkrētu notikumu ciklu (ievieš `AsRawFd` un `AsFd`, `domain` / `sock_type` atver protokola ģimeni un tipu), to var pārcelt uz mērķa kodolu ar `sock_adopt`.
- `LinuxSock` sastāv no `io_uring` vai `epoll` variantiem, piedāvājot `raw_fd`, `domain`, `sock_type` un `detach_fd`; `io_uring` variantā ir arī fiksētas faila slotes indekss `fixed_idx`, kas kopā ar īpašnieka destrukciju automātiski atceļ slotu un aizver aprakstītāju.
- `LinuxBufPool`, `LinuxManagedBuf` un `LinuxManagedBufRaw` nodrošina pēc lapu arēnām pārvaldītu saņemšanas buferu krātuvi, ļauj novērot `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` un `mapped_byte_cnt`, kā arī tieši rezervēt vienu buferi ar `alloc` (atgriežot `IoResult`). Ieslēdzot `tcp`, `io_uring` varianta papildus ir `pbuf_active`, `pbuf_inc` un `enobuf_cnt`; šīs trīs novērošanas metodes `epoll` krātuvē atgriež `None` (gatavības tipa aizmugurē nav nodrošināta buferu gredzena), savukārt pabeigšanas tipa krātuve vienmēr atgriež konkrētu vērtību; `epoll` variants rezervē buferus pēc vajadzības, pamatojoties uz kodola sniegtajām baitu norādēm.
- `LinuxDriver` abas aizmugures ievieš `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, noklusētais `sock_drop`); fiksētās failu tabulas novērošana (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) zem `epoll` atgriež nulli.

### TCP pārsūtīšana un kodola šifrēšana

- Ieslēdzot `tcp` īpašumu, `LinuxDriver` realizē `TcpDriver`, kas ietver `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (atbalstot TFO savienojuma izveidi), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` un `tcp_shutdown`.
- Vienlaikus ieslēdzot `tcp` un `ktls`, tiek eksportēti `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` konstantes un `TlsCryptoInfo` struktūru sērija. `LinuxSock` īstenotā `AsKtlsFd` ar `ktls_supported` paziņo `probe_kernel_tls` kešatmiņas rezultātu, bet `install_ktls` pēc `install_ktls_stream` atteikuma strādāt ar nestreama deskriptoriem ievieto sūtīšanas un saņemšanas atslēgas.

### UDP partiju apstrāde un segmentu agregācija

Nepieciešams ieslēgt `udp` īpašumu.

- `LinuxDriver` īsteno `UdpDriver`, ietverot sinhrono konfigurāciju (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asinhronu atsevišķu pakotņu un partiju saņemšanu un sūtīšanu (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`), kā arī nebloķējošo ātro ceļu (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Partijas maksimālo lielumu nosaka partiju ietilpība; GSO atsevišķas pakotnes lietderīgās slodzes maksimums atbilstoši protokola saimei sasniedz 65507 baitus IPv4 un 65487 baitus vietējā IPv6 gadījumā (ja `gso_max_seg` zondēšana neizdodas vai tiek veikta degradācija, tiek atgriezta 1). Ja kodols neatbalsta `UDP_SEGMENT` vai pārāk liela lieluma dēļ rodas kļūda, pakotne tiek automātiski sadalīta vai tiek pārslēgts uz `sendmmsg` ceļu.

### Unix domēna ligzdas

Nepieciešams ieslēgt `uds` īpašumu.

- `LinuxDriver` realizē `UdsDriver`, sniedzot `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` un `uds_shutdown`, atbalstot ceļa un abstraktā telpas ligzdas.

### Failu darbības un nulles kopēšanas sūtīšana

- Iedarbinot `fs` īpašumu, eksportē `LinuxFile` (`raw_fd` un `AsRawFd`), `LinuxDriver` ievieš `FsDriver`, `Cap::direct_io` ir patiess, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (zem `io_uring` `SyncMode::Data` un `SyncMode::Barrier` izmanto `IORING_FSYNC_DATASYNC`, zem `epoll` atbilstoši `fdatasync`, `SyncMode::Full` izmanto `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, noklusētais `file_drop`, kā arī `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Vienlaikus iedarbinot `fs` un `tcp`, `LinuxDriver` ievieš `SendFileDriver::send_file_raw`: `io_uring` kešo kodolā savārtu cauruļu pāri un ar `splice` asinhroni pārvieto faila intervālu uz plūstošo ligzdu, `epoll` izmanto `sendfile(2)`, lai pabeigtu to pašu nulles kopijas pārsūtīšanu.
- `io_uring` atbalsta fiksētus buferus: `register_buf_li` ar `IoSliceRaw` sarakstu reģistrē `IORING_REGISTER_BUFFERS`, `file_read_fixed_at` un `file_write_fixed_at` pēc slotes indeksa izmanto `READ_FIXED` / `WRITE_FIXED`, atbrīvojot no lapu slēgšanas izmaksām katrā pārsūtīšanā; `unregister_buf_li` atceļ, vadītāja destrukcijā pirms gredzena aizvēršanas arī automātiski atceļ.
- `register_buf_li` ir `unsafe` metode: reģistrācijas laikā bufera adresei un garumam jābūt spēkā, to nedrīkst atbrīvot vai pārpiešķirt. `epoll` aizmugurē nav fiksētā bufera tabula, reģistrācija atgriež `Unsupported`, atcelšana ir tukša darbība.

### Ne-Linux krusteniskā uzbūve

Ne-Linux mērķos vadītāji, tīkla un failu tipi netiek eksportēti; kreita saturs ir tukšs, garantējot, ka augstākās līmeņa darba telpa var pabeigt starplatformu kompilāciju un pārbaudes macOS, Windows u.c. vidēs.

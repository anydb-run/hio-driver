# hio_epoll

hio-ruktied se Linux-klaarheid-gebaseerde agterkant. Dit dra 'n enkeldraadgebeurtenislus op 'n enkele `epoll`-beskrywer en verskaf kruisdraad-wek, topologie en klok, sokkels-hereidheidsbestuur, TCP, UDP, Unix-domein-sokkels, lêeroperasies, seinluidsensing en `sendfile`-versending.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) Hierdie crate kan direk gebruik word, of in outomatiese modus as die kernel `io_uring` nie ondersteun nie (byvoorbeeld onder 5.1) of wanneer containerbevoegdhede beperk is, na hierdie crate terugval. Albei deel dieselfde openbare tipes en die [hio_trait](https://docs.rs/hio_trait)-drywerkontrak, sodat hoërvlakprotokolle nie die werklike agterkant hoef waar te neem nie.

`epoll` kan nie gewone lêers aanstuur nie; skootverwante roepies word aan op-vra-aandagdelike gedeelde skootpoel-draaies oorgedra en voltooi-gebeurtenisse keer via wek na die gebeurtenislus terug.

## Kernkenmerke

- Enkele-beskrywer-gebeurtenislus: `epoll_create1` skep die lus, `epoll_pwait2` oogst hereidheid met nanosekonde-tydverloop (ouer kerne spring terug na na bo afgeronde millisekonde `epoll_wait`), ten hoogste 128 gebeurtenisse per rondte, 32 plekke word na onwerklike opskrap behou.
- Randuitlokkend: wanneer 'n sokkel oorgeneem word, word eenmalig `EPOLLIN | EPOLLET | EPOLLRDHUP`-leesbelangstelling geregistreer, en die leesrand rapporteer slegs werklike toestandoorgange. `EPOLLET` tree in werking volgens die geregistreerde item, nie volgens die gebeurtenisbit nie; daarom is skryfbelangstelling `EPOLLOUT` ook randuitlokkend: wanneer die skrywer die eerste keer stilhou, word dit by dieselfde registrasie gevoeg en bly dit daar. Daarna rapporteer die kernel elke keer wanneer `EAGAIN` tydens 'n skryf voorkom 'n nuwe skryfbare rand; in 'n stabiele toestand veroorsaak skryfonderbrekings en soortgelyke gebeure nie meer `EPOLL_CTL_MOD` nie. Vir elke sokkel word die kernel se reeds geregistreerde belangstellingsmodus aangeteken, en die registrasie word slegs tydens die eerste toerusting gewysig. Indien die wysiging misluk, word die voorskombuffervlag gewis en die fout aan die volgende wagting oorgelaat; dit word nooit as gereed beskou nie.
- Leesrand hereidheidskag-gat: wanneer 'n lees korter is as bufferkapasiteit, word die sokkel ontledig bewys en `RD_READY` / `RD_ASSUMED` word onmiddellik geskrap; die volgende ontvang word by `epoll_pwait2` gestop. Wanneer 'n lees die hele venster vul, word kagbits behou; die rand-getrigde kernel sal dieselfde leesbare toestand nie herrapporteer nie, en kagbits laat die volgende ontvang direk in die kernel ingaan sonder om permanent te parkeer. Null-bitsresultate (teenoefens half-toe) behou ook kagbits, en volgende leesies gaan voort om 0 direk terug te gee. Die moduledokumentasie stel hierdie "ontleeg tot `EAGAIN` of vol venster behou"-onveranderlik op.
- Gereedheidskas en geslagsverifikasie: die hanteeromhulsel deel die enjin se [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock` en hou direk `Rc<SockReady>`; die warm pad lees die kasbit sonder om die drywer te leen of 'n tabel na te slaan. `SockReadyTable` verifieer vir elke gleuf die `ReadyKey`-geslag, sodat vertraagde kernelgebeurtenisse nie tref reeds vrygestelde of hergebruikte gleuwe nie.
- Half-toe en verouderde-fout-isolesie: `EPOLLRDHUP` word as `RD_EOF` geregistreer, wat sliks aan dat die teenoefens die skryfkant toegehou het, en skryfwagters word nie geweek nie; by `WouldBlock` word kagbits en verouderde `RD_ERR` geskrap en steeds bestaande foute word deur die volgende `EPOLLERR` gerapporteer.
- Geen sein-versending nie: `send`-pads dra uniform `MSG_NOSIGNAL`; teenoefens-herstel word as fout teruggegee en geen `SIGPIPE` word gegenereer nie.
- Sokkelsig-roling: wanneer `DriverCfg.net_busy_poll_us` nie-nul is, word aangenome sokkels (insluitend `sock_from_std_tcp` / `sock_from_std_udp`) `SO_BUSY_POLL` een keer ingestel en `SO_INCOMING_CPU` volgens die roepende draad se huidige kernel ingestel, sodat die netwerkstap daardie sokkel se ontvang-softirq op dieselfde kernel laat; as die kernel nie die opsie ondersteun of dit afvry nie, bly die verstelde onderbrekingpad behou en aanneming slaag steeds.
- Kruisdraad-wek: `EpollWake` bestaan uit `eventfd` en 'n gedeelde `AwakeFlag`. Terwyl die teikendus loop word slegs die vlag gestel; die teller word slegs geskryf wanneer die teiken aan die slaap is om te gaan; wek na lussluiting is 'n nulloperasie.
- Skoon-rond nul-leen: seine-wapentoestand word op `EpollDriver` gekas; rondes sonder luisterders slaan seine-toestandleen heeltemal oor; vier draad-plaaslike vertraagde-vrylating-reekse toets eerste of hulle leeg is; leë rondes doen nie swakverwysing-downgrade nie en neem ook nie reekslot nie.
- Generasie-plasstabel-hergebruik: gids / proses / ruwe-beskrywer-luisterder- en montering-luisterderplekke word deur [hio_slab](https://docs.rs/hio_slab) se `GenSlab` onderhou, O(1) gelokaleer deur indeks en generasie; late kerngebeurtenisse tref nie vrygestelde of hergebruikte plekke nie.
- Gedeelde aanhoudende registrasie van luisteraars: Die drywer se eie gids-luisteraar deel een `inotify`-beskrywer; dit word eenmaal by eerste gebruik geregistreer, waarna slegs die eenmalige belangstelling heraktiveer word en geen kernregistrasies meer bygevoeg of verwyder word nadat die wagting eindig nie. Eksterne `LinuxDirWatch` registreer by elke wagting sy eie beskrywer in 'n onafhanklike sleuf; sluiting stel die beskrywer vry, en elke parallelle pad het sy eie waker; die vertragingsvrystellingsry dra die eienaarskap van die beskrywer, sodat 'n vertraagde deregistrasie nie per ongeluk 'n nuwe registrasie met dieselfde nommer verwyder wat reeds hergebruik is nie.
- Gedeelde-ondertekst-hergebruik: [hio_posix](https://docs.rs/hio_posix) verskaf lêerdraadpoel en sokkelhulpies; [hio_linux_sys](https://docs.rs/hio_linux_sys) verskaf topologie, klok, sein-enjin, grootskaal-gidskanning, prosess-inspel, gedeelde geheue, lêerluidsensing en ruwe-beskrywer-roling; beide Linux-achterkante deel dieselfde implementasie.
- Nul-kopie binne die kern: Wanneer `fs` en `tcp` gelyktydig aangeskakel word, word `SendFileHost` geïmplementeer; dit gebruik `libc::sendfile` om 'n bestandsinterval na 'n stroomsocket te stuur, met die per-roep maksimum wat deur dié haak se `TRANSFER_MAX` bepaal word (1 MiB); voor elke blokoproep word eers die kashouding se skryfbaarheid nagegaan, en die operasie wag totdat dit gereed is. Wanneer die stuurbuffer vol is, word die oordrag deur die volgende skryfklare ronde voortgesit.
- Sinkrone destruktuur: `EpollSock` se `Drop` skrap op die roepende draad veilige belang-afregistrasie, keer plekke terug, maak beskrywers toe en wek geparkeerde taken; `EpollFile` deel beskrywers via `Rc<OwnedFd>`; in-og-operasies hou elkeen 'n kloning en laaste houder maak toe. Hoërvlak gooi handvattels direk weg via verstelde `sock_drop` / `file_drop`; vrylating stuur nie taken nie.
- Orthogonale kenmerksnedings: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` word elk afsonderlik begrens; die ooreenkommende primities word op aanvraag ingevoer; nie-Linux-doelwitte kan steeds gekompileer word.

## Eienskappe-portale

- Standaard leë eienskappe: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (skakel outomaties `hio_posix/net`, `hio_reactor/net`, `hio_buf` saam): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, socket-gereedheidsstatusse en `NetDriver` / `NetStdDriver`
- `tcp` (skakel outomaties `net`, `hio_posix/tcp`, `hio_reactor/tcp` saam): `TcpDriver`-implementering, vektor-uitlewering en -ontvangs, bestuurde pakketontvangs wat blokke volgens 'n aanpasbare grootteklas huur
- `udp` (skakel outomaties `net`, `hio_posix/udp`, `hio_reactor/udp` saam): `UdpDriver`-implementering, massale uitlewering en -ontvangs, ECN-uitlewering en -ontvangs en gefragmenteerde uitlewering
- `uds` (skakel outomaties `net`, `hio_posix/uds`, `hio_reactor/uds` saam): `UdsDriver`-implementering, pad- en abstrakte-naamruimte-sockets
- `fs` (skakel outomaties `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` saam): `EpollFile`, `FsDriver`, `FsExtDriver`, gedeelde [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs)-enjin
- `ktls` (skakel outomaties `hio_linux_sys/ktls` saam): Wanneer `tcp` ook aangeskakel word, implementeer `EpollSock` `AsKtlsFd`; `ktls_supported` rapporteer die opsporingsresultate; `install_ktls` installeer die uitlewerings- en ontvangsleutels deur `install_ktls_stream`
- `signal` (skakel outomaties `hio_posix/signal`, `hio_linux_sys/signal` saam): `SignalDriver`, die seinhandel is `LinuxSignal` uit hio_linux_sys
- `shm` (skakel outomaties `hio_linux_sys/shm` saam): `ShmDriver` en `EpollShm`
- `proc` (skakel outomaties `hio_linux_sys/proc` saam): `ProcSpawnDriver`, `proc_spawn` en `proc_kill`
- `tty` (skakel outomaties `hio_posix/tty` saam): `TtyDriver` en `EpollRawGuard`
- `watch` (skakel outomaties `hio_linux_sys/watch` saam): `WatchDriver`, gids-luisteraars, wagting vir prosesbeëindiging, wagting vir ruwe beskrywers en monteringstabel-luisteraar `EpollMountWatch`

Wanneer `fs` en `tcp` gelyktydig aangeskakel word, implementeer `EpollDriver` bykomend `SendFileHost` en `SendFileDriver`.

## Lêer-uitleg

- `src/lib.rs`: modulorganisasie, eienskap-portale en crate-wortel openbare uitvoere.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll`-gebeurselussiklus, gedeelde bereidheidsstatus `ReactorInner`, hulp-ontlediging en `hio_slab::DeferQueue` uitgestelde reserwe (skryf-intresse-veranderinge, sokkel/lus-vrylating).
- `src/wake.rs`: `EpollWake` saamgestel uit `eventfd` en `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, `ReactorHost`-implementasie, `NetDriver` / `NetStdDriver`-voortstuur na die gedeelde enjin, en leesrand hereidheidskag-gat (`note_stream_read`).
- `src/tcp.rs`: `TcpDriver`-voortstuur en `StreamVecHost` se `MSG_NOSIGNAL`-strooi-uitsend.
- `src/udp.rs`: `UdpDriver`-voortstuur en `UdpBatchHost` se per-pakkette-terugspring.
- `src/uds.rs`: `UdsDriver`-voortstuur; paaie en abstrakte naamruimtes word deur die gedeelde enjin gekodeer.
- `src/fs.rs`: ontrasbare `EpollFile`-handvattels, `FsBlockHost`-binding en `FsDriver`-voortstuur; algemene operasies word deur `hio_fsblock::op` verskaf.
- `src/fs_ext.rs`: `FsExtDriver`, strooi-versamel-lees/skryf, interval-sluitings, skakels en tydstempels.
- `src/fs_bulk.rs`: hio_linux_sys se grootskaal-gidskanning en volume-inligting-voorwerpe word na skootpoel-uitvoering oorgedra.
- `src/signal.rs`: `SignalDriver`, verbind hio_linux_sys se prosess-vlak seintekenskryf.
- `src/watch.rs`: `WatchDriver` en `GenSlab`-gebaseerde token-plasstabel; gids-, prosess-uittrappas- en ruwe-beskrywer-wagte.
- Die monteringstabel monitor `EpollMountWatch` en 'n monteringgleuftabel gebaseer op `GenSlab`; meervoudige wagte op dieselfde monitor het elk 'n `hio_slab::wait::WaitSet`-inskrywing, kansellasie verwyder slegs homself, en wanneer 'n gebeurtenis aankom, word alle lewende wagte ontwaak.
- `src/proc.rs`: `ProcSpawnDriver`, verbind hio_linux_sys se prosess-inspelimplementasie.
- `src/shm.rs`: `ShmDriver` en `EpollShm`.
- `src/splice.rs`: `SendFileHost`-implementering, per-roep maksimum 1 MiB en een `libc::sendfile`; `SendFileDriver` stuur na die gedeelde skelet `send_file_range`; herprobeslag en aftog word in hio_reactor hanteer.
- `src/net_ext.rs`: `NetExtDriver` se sokkel-afstel en inheemse handvattels-eksport.
- `src/uds_pass.rs`: multi-beskrywer-oordrag; `MAX_PASS_FD` en stuur/ontvang-hulpies kom van die gedeelde enjin.
- `src/tty.rs`: termynale-ruwe modus en grootte-lees/skryf.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` en `epoll.rs` dek bereidheidsbegrensing, slotetabel en uitgestelde reserwe; integratieteste is in die `tests/`-wortelgids.
- Topologie en klok word deur hio_linux_sys verskaf; hierdie crate heruitvoer dit nie.

## Gebruik en koppelvlakke

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Ander draaies kan EpollWake kloon en dan wake roep.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Basis-drywer en kruisdraad-wek

- `EpollPlatform` implementeer `Platform`: `probe_topo` gee hio_linux_sys se `LinuxTopo` terug; `new_driver` skep 'n `Rc<EpollDriver>` gekoppel aan die huidige draad en 'n kruisdraad-kloonbare `EpollWake`. `EpollDriver::new` is privaat; konstruksie gaan uniform deur hierdie instap.
- `EpollDriver` implementeer `IoDriver`: `flush_submit` (klaarmodul het geen voorlegtingskoeël nie; gee die seinaantals wat hierdie rondte reeds vasgehou is terug), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (gee `epoll`-beskrywer terug) en `local_wake`.
- `EpollDriver::cfg()` gee die van krag wordende `DriverCfg` terug: voor konstruksie word die parameters gevalideer, `SqPoll`, `IoPoll` en `napi` word genormaliseer na onderbrekingswag, die sokkies besige poling-begroting en `setup_tier` word as sulks behoue; `register_aux_drain` registreer 'n swak-verwysing-hulpaafvoerhaak; nadat `fs` geaktiveer is, rapporteer `fs_pool_started` en `fs_pool` onderskeidelik die skyfpoel van hierdie siklus en skakel dit aan.
- `EpollWake` implementeer `RemoteWake`; `wake` kan op enige draad geroep word. Handvattels word deur `new_driver` gegenereer; klonings deel dieselfde `eventfd`; na lussluiting word roep 'n nulloperasie.
- `hio_posix::aux::AuxDrain::drain` gee hierdie rondte se verwerkte items terug. `submit_wait` skrap geregistreerde bronne een keer voor slaap en een keer na terugkeer; items wat deur kernetraaies ingestoot word, hoef nie vir timers te wag nie.

### Topologie en klok

- hio_linux_sys se `LinuxTopo` implementeer `Topology`, lees toegelate logiese CPUs en verskaf `pin_current`, `pin_verify` kernelbinding.
- hio_linux_sys se `LinuxClock` implementeer `Clock`; `now_ns` lees die monotone klok; `mono_now_ns` gee dieselfde klok se nanosekonde-tydstempel terug.
- `platform::IS_NATIVE` dui aan of die huidige opbou na Linux-platvorm gerig is.

### Sokkels en buffers

Vereis dat `net`-eienskap aktief is.

- `UnboundSock` verpak 'n beskrywer wat nog nie aan 'n lus toegewys is nie, implementeer `AsRawFd` en `AsFd`; `domain` en `sock_type` kan protokolgesin en tipe nagaan; per waarde na die teikenkernel migreer.
- `EpollSock` is 'n sokkel wat reeds deur die lus aanvaar is, verskaf `raw_fd`, `domain`, `sock_type` en `AsRawFd`. Hierdie tipe kan nie draad oor nie; na sluiting gee `raw_fd` `-1` terug.
- `EpollBufPool` en `EpollManagedBuf` is tipes aliasies vir `ManagedBufPool` en `ManagedBuf` in [hio_buf](https://docs.rs/hio_buf) onderskeidelik, en deel dieselfde implementasie met ander agterkante.
- `EpollDriver` implementeer `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` en verstelde `sock_drop`; implementeer ook `NetStdDriver`, verskaf `sock_from_std_tcp` en `sock_from_std_udp`.
- Nuwe beskrywers word uniform na nie-blokkerend en `FD_CLOEXEC` gestel; adreshergebruik, stuur/ontvang-buffers en `IPV6_V6ONLY` ens. opsies word per `SockCfg` toegepas.

### TCP en lêerversending

Vereis dat `tcp`-eienskap aktief is.

- `EpollDriver` implementeer `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` en `tcp_shutdown`.
- `tcp_connect_with` voltooi eers 'n gewone verbinding en stuur dan die eerste pakkie; asinkrone verbinding gebruik skryfbare hereidheid as sein en `SO_ERROR` om sukses van afwysering te onderskei.
- `tcp_recv_managed` aanvaar slegs kernleverde leeshereidheid en huur poelblokke per 3-bit aanpassende grootteklas per sokkel (K1/K2/K4/K16/K64, beginnende K4): wanneer 'n lees blokkapasiteit vul, trap 'n vlak op; na opeenvolgende kort leesies trap 'n vlak af; `EAGAIN` handhaaf die vlak. Hot-pad roep nie langer `FIONREAD` nie en benodig nie meer `MSG_PEEK` om verouderde rande te herbevestig nie; `FIONREAD` word slegs behou as `NetExtDriver::sock_fionread` openbare vermoënaanvraag-koppelvlak.
- Vektorontvang gebruik `readv`; vekorstuur gebruik `sendmsg` met `MSG_NOSIGNAL`. Tot 16 `iovec` word op die stapel gehou; daaronder word na die hoop verskuif en deur `UIO_MAXIOV` beperk. `tcp_send_zc` het op `epoll` geen nul-kopieerpad nie, dieselfde as `tcp_send`.
- Wanneer `fs` en `tcp` gelyktydig aangeskakel word, gee `SendFileDriver::send_file_raw` die lêerinterval aan die gedeelde skelet `send_file_range` oor; validering, terugtrek van skryfbare bite en foutklassifikasie vind almal in hio_reactor plaas, en hierdie crate voer slegs een `sendfile` uit. 'n Lengte van nul lewer `Ok(0)` terug voordat dit ingeklem word, en `sendfile` vertolk dit as om tot die einde van die lêer te stuur; die lengte word afgekap volgens die interval wat deur `i64` voorgestel kan word, en 'n oorskrydende verskuiwing veroorsaak slegs 'n fout wanneer die lengte groter as nul is.
- Nadat `ktls` geaktiveer is, rapporteer die `AsKtlsFd`-implementering van `EpollSock` die gemaskerde resultaat van `probe_kernel_tls` deur middel van `ktls_supported`; `install_ktls` verwerp nie-stroomafhandeldinge deur `install_ktls_stream` voor dit stuur- en ontvangsleutels installeer; `EpollDriver` se vermoënvlag `ktls` is gelyk aan `all(tcp, ktls)` en is vals wanneer dit nie geaktiveer is nie.

### UDP-oordrag

Vereis dat `udp`-eienskap aktief is.

- `EpollDriver` implementeer `UdpDriver`: sinkron konfigurasie `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asinkron stuur/ontvang `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; nie-blokkerende vinnige pad `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Die boonste limiet per batch word deur die batchkapasiteit bepaal. Batchontvangs en -versending probeer eers die hele batch met een `recvmmsg` of `sendmmsg` voltooi; wanneer die kern dit nie ondersteun nie, val dit terug op afsonderlike `recvmsg`- en `sendmsg`-ogies vir elke pakket.
- `set_gro` stel `UDP_GRO` in; `gso_max_seg` bepaal met een proefinstelling of `UDP_SEGMENT` ondersteun word, en lewer die maksimum nutslaaigrootte terug volgens die adresfamilie (IPv4 65507, IPv6 65487). Indien die proef of herstel misluk, lewer dit 1 terug; `udp_send_gso` voeg segmente saam in een `sendmsg` met `UDP_SEGMENT`, en die aantal segmente word deur die segmentkapasiteit beperk.
- Verbonde sokkels se bestemmingsadres word deur aanneming en `udp_connect`-gekas teenoefens geverifieer; bats stuur roep nie per bat `getpeername` nie; bestemmingsadres-mismatch word steeds as `EISCONN` afgekeur.

### Unix-domein-sokkels

Vereis dat `uds`-eienskap aktief is.

- `EpollDriver` implementeer `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` en `uds_shutdown`; ondersteun lêersistem-paaie en abstrakte name met eerste byte NUL.
- `uds_bind` probeer by `EADDRINUSE` eers die pad; slegs verouderde items wat steeds sokkellêers is en verbinding weier, word uitgewis en hernuk; aktiewe luisterders en gewone lêers bly ongewysig.

### Lêeroperasies

Vereis dat `fs`-eienskap aktief is.

- `EpollFile` verskaf `raw_fd`, `AsRawFd` en `Debug`. Na sluiting gee `raw_fd` `-1` terug.
- `EpollDriver` implementeer `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, verstelde `file_drop`, asook `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` ondersteun `O_DIRECT` en geslote-kag-aanwysers; geposisioneerde lees/skryf gebruik `pread` en `pwrite` en beweeg nie die gedeelde lêerkursor nie; `file_sync` se `SyncMode::Data` en `Barrier` gaan deur `fdatasync`, `Full` deur `fsync`.
- `EpollDriver` implementeer `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` en `fs_set_time`.

### Seine

Vereis dat `signal`-eienskap aktief is.

- `EpollDriver` implementeer `SignalDriver`; `Cap::signal` is `POSIX_SUPPORTED` en verskaf `signal_open`, `signal_next` en `signal_close`; seinhandvattels is `hio_linux_sys::signal::LinuxSignal` en deel dieselfde prosess-vlak seintekenskryf en -verwerker met die `io_uring`-agterkant.
- Wapentoestand word op die drywer gekas; `signal_open` stel waar, `signal_close` en lussluiting versfris per werklike toestand; rondes sonder luisterders leen nie seine-toestand nie.

### Kruisplatform-opbou

Onder nie-Linux-doels is die crate-likedam leeg; drywer-, netwerk-, lêer- en seintipes bestaan nie. Die hoërvlak-werkruimte kan dus kruisplatform-kompilering en inspeksie op macOS, Windows, ens. omgewings voltooi.

# hio_epoll

Linuxov backend s pripravljenostjo za hio. Z enojnim opisnikom `epoll` nosi enojedrovno zanko dogodkov in ponuja budenje med niti, topologijo in ure, upravljanje pripravljenosti soketov, TCP, UDP, Unix domenske sokete, datotekčne operacije, poslušanje signalov ter pošiljanje prek `sendfile`.

[hio_linux](https://atomgit.com/anydb/hio-driver/blob/main/linux/i18n/zh/README.md) se lahko uporabi neposredno kot ta crate ali pa se v samodejnem načinu nanj preklada, kadar jedro ne podpira `io_uring` (npr. različice pred 5.1) ali so dovoljenja v vsebniku omejena. Oba delata z istim naborom javnih tipov in pogonskim vmesnikom [hio_trait](https://docs.rs/hio_trait); višjiprotokolarni sloji ne potrebujejo vedeti, katero dejansko zaledno rešitev uporabljajo.

`epoll` ne more poganjati navadnih datotek, klici s povezavo s disku pa se preusmerijo v skupno disko kopito, ki se zažije po potrebi; dogodki dokončanja se s budenjem vrnejo v zanko dogodkov.

## Glavne značilnosti

- Zanka dogodkov z enojnim opisnikom: `epoll_create1` ustvari zanko, `epoll_pwait2` obira pripravljenost s krajinskim nadzorstvom v nanosekundah (na starejših jedrih se nadomesti s `epoll_wait` s krajinsko zaokrožitvijo na milisekundo), v eni rundi največ 128 dogodkov, po sprostitvi prostih virov pa ostanejo rezervirana 32 mesta.
- Robno sprožanje: ob prevzemu vtičnice se enkrat registrira zanimanje za branje `EPOLLIN | EPOLLET | EPOLLRDHUP`, robno sproženje na strani branja pa sporoči le dejanske prehode stanja. `EPOLLET` velja glede na posamezni vnos registracije, ne glede na bit dogodka, zato je tudi zanimanje za pisanje `EPOLLOUT` robno sproženo: ko pisalec prvič zaustavi delo, se vključi v isto registracijo in v njej ostane trajno; vsakič, ko pisanje naleti na `EAGAIN`, jedro sporoči nov rob pisljivosti, v stabilnem stanju pa ponovno zaustavljanje pisanja ne povzroča več `EPOLL_CTL_MOD`. Za vsako vtičnico se beleži način zanimanja, ki ga jedro že pozna, registracija pa se spremeni le ob prvi opremlitvi; ob neuspehu spremembe se počisti predpomnjeni bit pripravljenosti, napaka pa se preda naslednjemu čakanju – nikoli se ne obravnava kot pripravljenost.
- Ganjanje predpomnilnika bralne pripravljenosti: kadar je branje krajše od prostornine predpomnilnika, se dokaže, da je soket izpraznjen, zato se takoj počistita `RD_READY` / `RD_ASSUMED` in naslednji prejem se ustavi na `epoll_pwait2`; kadar se prebere celotno okno, se predpomnjeni zastavici ohranita, ker jedro v obrobni obliki ne bo večkrat javljalo istega berljivega stanja, predpomnjeni zastavici pa omogočita naslednjemu prejemu vstop v jedro brez trajnega zaustavitve. Rezultat ničelnih bajtov (polova zaprta na drugi strani) prav tako ohrani predpomnjeni zastavici, nadaljnja branja pa nadaljujejo z neposrednim vračanjem 0. Dokumentacija modula navede to nianstanco »izprazni do `EAGAIN` ali ohrani polno okno«.
- Predpomnjenje pripravljenosti in preverjanje generacij: ovitek ročaja deli skupni motor [hio_reactor](https://atomgit.com/anydb/hio-driver/blob/main/reactor/src/lib.rs) `Sock` in neposredno drži `Rc<SockReady>`; vroča pot bere bit predpomnjenja, ne posoja gonilnika niti ne išče v tabeli; `SockReadyTable` za vsako režo preveri generacijo `ReadyKey`, zato zamujeni dogodki jedra ne zadenejo že sproščenih ali ponovno uporabljenih rež.
- Polova zaprta in ločevanje zastarelih napak: `EPOLLRDHUP` se zabeleži kot `RD_EOF`, kar pomeni le, da je drugi konec zaprl zapisno stran, ne da bi zbudil zapisno čakanje; ob `WouldBlock` se počistita predpomnjeni zastavici in zastareli `RD_ERR`, še vedno obstoječe napake pa se javijo s naslednjim `EPOLLERR`.
- Pošiljanje brez signalov: poti `send` vsebujejo `MSG_NOSIGNAL`, ponastavitev na drugi strani se vrne kot napaka, `SIGPIPE` se ne sproži.
- Zaposleno kroženje soketov: kadar `DriverCfg.net_busy_poll_us` ni ničelno, privzeti soketi (vključno s `sock_from_std_tcp` / `sock_from_std_udp`) enkrat namestijo `SO_BUSY_POLL` in glede na jedro, na katerem se trenutno nahaja kličoča nit, namestijo `SO_INCOMING_CPU`, da mrežni naboj drži mehko prekinitev sprejemanja za ta soket na istem jedru. Kadar jedro ne podpira ali zavrne katero od možnosti, se ohrani privzeti pot prekinitev, privzem pa se kljub temu uspešno izvede.
- Budenje med niti: `EpollWake` sestavljata `eventfd` in skupna `AwakeFlag`. Med delovanjem ciljne zanke se samo postavi zastavica; števec se zapiše šele, ko se ciljna zanka pripravlja na zasnem. Budenje po zaprtju zanke je prazna operacija.
- Čista runda brez posojanja: stanje signalnega poslušanja se predpomni v `EpollDriver`, kadar ni poslušanja, se cela runda preskoči posojanje stanja signalov; štiri niti-lokalni odložene sprostitvene vrste se najprej preverijo, ali so prazne, prazna runda pa ne izvaja spušcanja na šibke reference niti ne posoja vrste.
- Ponovna uporaba generacijskih tab: mesta za poslušanje imenikov / procesov / surovih opisnikov in poslušanje montaž urejuje `GenSlab` iz [hio_slab](https://docs.rs/hio_slab), preiskanje je O(1) glede na indeks in generacijo, zakasneli dogodki jedra ne zadenejo sproščenih ali znova uporabljenih mest.
- Skupna trajna registracija poslušanja: lastni imenikski poslušalnik gonilnika deli en deskriptor `inotify`; ob prvi uporabi se registrira enkrat, nato se ponovno namesti le enkratni interes, ob koncu čakanja pa v jedru ne dodajajo niti ne odstranjujejo registracij; zunanji `LinuxDirWatch` ob vsakem čakanju v ločeni reži registrira svoj deskriptor, ob zaprtju se sprosti skupaj z deskriptorjem, vsaka vzporedna pot ima svoj waker; vrsta za odloženo sproščanje nosi lastništvo deskriptorja, zato zamujena odjava ne izbriše novih registracij z ponovno uporabljenim enakim številko.
- Ponovna uporaba skupnega podstavka: [hio_posix](https://docs.rs/hio_posix) zagotavlja datotekčno nitno kopito in soketno pomožno orodje, [hio_linux_sys](https://docs.rs/hio_linux_sys) pa topologijo, ure, signalno gonilo, množično skeniranje imenikov, izpeljavo procesov, skupno pomnilnik, datotekčno poslušanje in surovo opisniško kroženje; oba Linuxov backenda delita isto izvedbo.
- Brezkopirno prenašanje v jedru: ob hkratnem vklopu `fs` in `tcp` se implementira `SendFileHost`, ki prek `libc::sendfile` pošlje območje datoteke v pretočni vtič; zgornjo mejo posameznega prenosa določa `TRANSFER_MAX` tega vpenjala (1 MiB); pred vsakim blokom se preveri bit predpomnjenja za pisanje, če ni pripravljen, se čaka; ko se pošiljalni predpomnilnik napolni, prenos nadaljuje naslednji krog, ko postane pripravljen za pisanje.
- Sinhrono razgradnja: `Drop` na `EpollSock` varno po preklicu na kličoči niti odpiše interes, vrne mesto, zapre opisnik in zbudi zaustavljene naloge; `EpollFile` z `Rc<OwnedFd>` deli opisnik, vsaka v teku operacija drži klon, zadnji lastnik zapre. Zgornja plast prek privzete `sock_drop` / `file_drop` neposredno odvrgne ročaj, sprostitev ne posreduje nalog.
- Ortogonalni funkcionalni razdelki: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` so vsaki samostojno zaklenjeni in po potrebi uvedejo ustrezne primitivne operacije; ne-Linux cilji se še vedno kompilirajo.

## Vrata značilnosti

- Privzeto prazne funkcionalnosti: `EpollPlatform`, `EpollDriver`, `EpollWake`
- `net` (skupaj z vklopom `hio_posix/net`, `hio_reactor/net` in `hio_buf`): `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, stanje pripravljenosti vtičev ter `NetDriver` / `NetStdDriver`
- `tcp` (skupaj z vklopom `net`, `hio_posix/tcp` in `hio_reactor/tcp`): implementacija `TcpDriver`, vektorsko pošiljanje in sprejemanje ter upravljanje sprejemnih paketov z najemom blokov po prilagodljivih razredih velikosti
- `udp` (skupaj z vklopom `net`, `hio_posix/udp` in `hio_reactor/udp`): implementacija `UdpDriver`, masovno pošiljanje in sprejemanje, ECN pošiljanje in sprejemanje ter razdeljeno pošiljanje
- `uds` (skupaj z vklopom `net`, `hio_posix/uds` in `hio_reactor/uds`): implementacija `UdsDriver`, vtiči za poti in abstraktne imenske prostore
- `fs` (skupaj z vklopom `hio_posix/fs`, `hio_linux_sys/fs` in `hio_fsblock`): `EpollFile`, `FsDriver`, `FsExtDriver`, skupno [hio_fsblock](https://atomgit.com/anydb/hio-driver/blob/main/fsblock/src/lib.rs) gonilno ogrodje
- `ktls` (skupaj z vklopom `hio_linux_sys/ktls`): ob sočasnem vklopu `tcp` `EpollSock` implementira `AsKtlsFd`, `ktls_supported` poroča o rezultatu zaznavanja, `install_ktls` prek `install_ktls_stream` namesti ključe za prenos in prejem
- `signal` (skupaj z vklopom `hio_posix/signal` in `hio_linux_sys/signal`): `SignalDriver`, ročica signala je `LinuxSignal` iz hio_linux_sys
- `shm` (skupaj z vklopom `hio_linux_sys/shm`): `ShmDriver` in `EpollShm`
- `proc` (skupaj z vklopom `hio_linux_sys/proc`): `ProcSpawnDriver`, `proc_spawn` in `proc_kill`
- `tty` (skupaj z vklopom `hio_posix/tty`): `TtyDriver` in `EpollRawGuard`
- `watch` (skupaj z vklopom `hio_linux_sys/watch`): `WatchDriver`, spremljanje imenikov, čakanje na izhod procesov, čakanje na surove deskriptorje in spremljanje montažne tabele `EpollMountWatch`

Ob sočasnem vklopu `fs` in `tcp` `EpollDriver` dodatno implementira `SendFileHost` in `SendFileDriver`.

## Razporeditev datotek

- `src/lib.rs`: organizacija modulev, vrati značilnosti in javni izvozi iz korena crate-a.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` dogodkovna zanka, skupno stanje pripravljenosti `ReactorInner`, pomožno praznjenje ter odložena vrsta `hio_slab::DeferQueue` (spremembe interesov za pisanje, sprostitev vzorcev/poslušalcev).
- `src/wake.rs`: `EpollWake` sestavljena iz `eventfd` in `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, izvedba `ReactorHost`, preusmerjanje `NetDriver` / `NetStdDriver` v skupno gonilo ter ganjanje predpomnilnika bralne pripravljenosti (`note_stream_read`).
- `src/tcp.rs`: preusmerjanje `TcpDriver` in `MSG_NOSIGNAL` razpršeno pošiljanje na `StreamVecHost`.
- `src/udp.rs`: preusmerjanje `UdpDriver` in povratni prenos paketa po paket na `UdpBatchHost`.
- `src/uds.rs`: preusmerjanje `UdsDriver`; pot in abstraktno imenoslovje koder skupno gonilo.
- `src/fs.rs`: netransparenten ročaj `EpollFile`, vezava `FsBlockHost` in preusmerjanje `FsDriver`; splošne operacije zagotavlja `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, razpršeno-skupno branje in zapisovanje, zaklenitve razponov, povezave in časovni žig.
- `src/fs_bulk.rs`: množično skeniranje imenikov in poizvedbe o diskih iz hio_linux_sys preda v disko kopito za izvedbo.
- `src/signal.rs`: `SignalDriver`, povezan z procesnim signaltim registrskim imenikom hio_linux_sys.
- `src/watch.rs`: `WatchDriver` in tablo žetonov mest na podlagi `GenSlab`; poslušanje imenikov, čakanje na izhod procesa in surove opisnike.
- `src/mount.rs`: poslušalec tabele priklopov `EpollMountWatch` in tabela reže za priklope na osnovi `GenSlab`; za večkratno čakanje na istem poslušalcu je registrirana posamezna `hio_slab::wait::WaitSet`, ob preklicu se odstrani le lastna registracija, ob prihodu dogodka pa se zbudijo vsa preostala čakanja.
- `src/proc.rs`: `ProcSpawnDriver`, povezan z izvedbo izpeljave procesov hio_linux_sys.
- `src/shm.rs`: `ShmDriver` in `EpollShm`.
- `src/splice.rs`: implementacija `SendFileHost`, zgorja 1 MiB na klic in en klic `libc::sendfile`; `SendFileDriver` posreduje na skupno ogrodje `send_file_range`, ponovni poskusi in odstopanje v hio_reactor.
- `src/net_ext.rs`: nastavitev soketov in izvoz surovih ročajev `NetExtDriver`.
- `src/uds_pass.rs`: prenos več opisnikov, `MAX_PASS_FD` in pomožno orodje za prejem/pošiljanje iz skupnega gonila.
- `src/tty.rs`: surov način končnice in branje/zapisovanje velikosti.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` in `epoll.rs` pokrivajo zaklep pripravljenosti, tabe slotov in odloženo vrsto; integracijski testi so v korenu `tests/`.
- Topologijo in ure zagotavlja hio_linux_sys, ta crate jih ne izvaža ponovno.

## Uporaba in vmesnik

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Druga niti lahko klonirajo EpollWake in nato kličejo wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Osnovno gonilo in budenje med niti

- `EpollPlatform` izvede `Platform`: `probe_topo` vrne `LinuxTopo` iz hio_linux_sys, `new_driver` ustvari `Rc<EpollDriver>` vezano na trenutno nit in kloniranje `EpollWake` med niti. `EpollDriver::new` je zaseben, gradnja poteka samo prek tega vhoda.
- `EpollDriver` izvede `IoDriver`: `flush_submit` (model pripravljenosti nima vrste oddaje, vrne število signalov, posrejenih v tej rundi), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (vrne `epoll` opisnik) in `local_wake`.
- `EpollDriver::cfg()` vrne veljavno `DriverCfg`: pred konstrukcijo se preverijo parametri, `SqPoll`, `IoPoll` in `napi` se normalizirajo v čakanje na prekinitve, proračun za zavzeto iskanje vtičnic in `setup_tier` pa se ohranita nespremenjena; `register_aux_drain` registrira kljuko za pomožno praznjenje z šibko referenco; po vklopu `fs` `fs_pool_started` in `fs_pool` oziroma poročata o disku in ga zagneta v tem ciklu.
- `EpollWake` izvede `RemoteWake`, `wake` lahko kličemo v poljubni niti. Ročaj ustvari `new_driver`, kloni delijo isti `eventfd`; po zaprtju zanke se klici spremenijo v prazno operacijo.
- `hio_posix::aux::AuxDrain::drain` vrne število predmetov, obdelanih v tej rundi. `submit_wait` pred zasnemo in po vrnitvi izprazni enkrat vsak registrirani vir, predmeti, ki jih je jedrna nita vnesla, ne čakajo na ure.

### Topologija in ure

- `LinuxTopo` iz hio_linux_sys izvede `Topology`, prebere dovoljene logične CPU in ponudi vezanje na jedro prek `pin_current` in `pin_verify`.
- `LinuxClock` iz hio_linux_sys izvede `Clock`, `now_ns` prebere monotočno uro; `mono_now_ns` vrne nanosekundni časovni žig iste ure.
- `platform::IS_NATIVE` označi, ali je trenutna gradnja namenjena Linuxu.

### Soketi in predpomnilniki

Potrebno je vklopiti značilnost `net`.

- `UnboundSock` obdela opisnik, ki še ni pripadajoč nobeni zanki, izvede `AsRawFd` in `AsFd`, s `domain` in `sock_type` se pregledata družina protokola in vrsta, po vrednosti pa se prenese na ciljno jedro.
- `EpollSock` je soket, ki ga je zanka že prevzela, ponuja `raw_fd`, `domain`, `sock_type` in `AsRawFd`. Ta tip ni mogoče prenašati med niti; po zaprtju `raw_fd` vrne `-1`.
- `EpollBufPool` in `EpollManagedBuf` sta tipovni vzdelec za `ManagedBufPool` in `ManagedBuf` v [hio_buf](https://docs.rs/hio_buf) ter z drugimi backendi delita isto izvedbo.
- `EpollDriver` izvede `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` in privzeti `sock_drop`; poleg tega izvede `NetStdDriver`, ki ponuja `sock_from_std_tcp` in `sock_from_std_udp`.
- Novi opisniki so uniformno nastavljeni na nenebloko in `FD_CLOEXEC`, po `SockCfg` pa se uporabijo možnosti za ponovno uporabo naslova, prejemno-pošiljalni predpomnilniki in `IPV6_V6ONLY`.

### TCP in pošiljanje datotek

Potrebno je vklopiti značilnost `tcp`.

- `EpollDriver` izvede `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` in `tcp_shutdown`.
- `tcp_connect_with` najprej konča navadno povezavo, nato pošlje prvi paket; asinhrona povezava se sproži s pripravljenostjo za zapis, z `SO_ERROR` pa se loči uspeh in zavrnitev.
- `tcp_recv_managed` sprejme le bralno pripravljenost, ki jo odda jedro, in najame kopito bloke po prilagodljivem velikostnem razredu na soket s 3 biti (K1/K2/K4/K16/K64, začetno K4): pri polnem branju bloka se dvigne na višji razred, po zaporednih krajših branjih spusti, `EAGAIN` ohrani razred. Vroča pot ne kliče več `FIONREAD` in ne potrebuje `MSG_PEEK` za preverjanje zastarelega roba; `FIONREAD` je ohranjen le kot javni vmesnik za poizvedbo zmožnosti `NetExtDriver::sock_fionread`.
- Vektorski prejem uporablja `readv`, vektorsko pošiljanje `sendmsg` s `MSG_NOSIGNAL`; do 16 vnosov `iovec` se postavi na zabo, nad tem se premakne na kup in je omejen z `UIO_MAXIOV`. `tcp_send_zc` na `epoll` nima poti ničelnega kopiranja, deluje enako kot `tcp_send`.
- Ko sta `fs` in `tcp` vklopljeni hkrati, `SendFileDriver::send_file_raw` preda območje datoteke skupnemu ogrodju `send_file_range`; preverjanje, umik zapisne pravice in razvrščanje napak potekajo v hio_reactor, ta crate pa izvede le en klic `sendfile`. Če je dolžina pred zajemanjem nič, se vrne `Ok(0)`, kar `sendfile` razume kot pošiljanje do konca datoteke; dolžina se skrajša na območje, ki ga lahko predstavlja `i64`, preseganje pomika pa se prikaže kot napaka le, če je dolžina večja od nič.
- Po vklopu `ktls` `AsKtlsFd` v `EpollSock` prek `ktls_supported` poroča o predpomnjenem rezultatu `probe_kernel_tls`, `install_ktls` pa po zavrnitvi nepretokovnih ročajev prek `install_ktls_stream` namesti ključe za pošiljanje in sprejemanje; zmožnostni bit `ktls` v `EpollDriver` je enak `all(tcp, ktls)` in je lažen, kadar je `ktls` izklopljen.

### UDP prenos

Potrebno je vklopiti značilnost `udp`.

- `EpollDriver` izvede `UdpDriver`: sinhrona konfiguracija `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; asinhrono pošiljanje in prejem `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; neblokirajoča hitra pot `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Zgornjo mejo enega sklopa določa zmogljivost sklopa. Za pošiljanje in sprejemanje celotnega sklopa se najprej poskusi uporabiti en klic `recvmmsg` oziroma `sendmmsg`; če jedro te funkcije ne podpira, se preklopi na zaporedne klice `recvmsg` in `sendmsg` za vsak paket.
- `set_gro` nastavi `UDP_GRO`; `gso_max_seg` z enim preizkusom ugotovi podporo za `UDP_SEGMENT` in glede na družino naslovov vrne zgornjo mejo uporabne podatkovne mase (65507 za IPv4 in 65487 za IPv6), ob neuspelem preizkusu ali ponastavitvi pa vrne 1; `udp_send_gso` združi segmente v en klic `sendmsg` z `UDP_SEGMENT`, pri čemer je število segmentov omejeno z zmogljivostjo segmentacije.
- Ciljni naslov povezanih soketov se preveri sproti proti naslovu, ki ga skupaj s prevzemom in `udp_connect` predpomni; množično pošiljanje ne kliče `getpeername` za vsako skupino; neujemanje ciljnega naslova se zavrne kot `EISCONN`.

### Unix domenski soketi

Potrebno je vklopiti značilnost `uds`.

- `EpollDriver` izvede `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` in `uds_shutdown`, podpira pot v datotečnem sistemu in abstraktna imena z NUL na prvem znaku.
- `uds_bind` ob `EADDRINUSE` najprej preveri pot; samo zastareli vnos, ki je še vedno soketna datoteka in zavrača povezavo, se izbriše in poskus se ponovi, aktivni poslušalci in običajne datoteke ostanejo nespremenjene.

### Datotekčne operacije

Potrebno je vklopiti značilnost `fs`.

- `EpollFile` ponuja `raw_fd`, `AsRawFd` in `Debug`. Po zaprtju `raw_fd` vrne `-1`.
- `EpollDriver` izvede `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, privzeti `file_drop`, ter `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` podpira `O_DIRECT` in namig za izklop predpomnjenja; pozicionirano branje in zapisovanje uporablja `pread` in `pwrite` ter ne premakne skupne datotekčne kazalke; `SyncMode::Data` in `Barrier` pri `file_sync` potekata prek `fdatasync`, `Full` prek `fsync`.
- `EpollDriver` izvede `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` in `fs_set_time`.

### Signali

Potrebno je vklopiti značilnost `signal`.

- `EpollDriver` izvede `SignalDriver`, `Cap::signal` je `POSIX_SUPPORTED`, ponuja `signal_open`, `signal_next` in `signal_close`; ročaj signala je `hio_linux_sys::signal::LinuxSignal`, s `io_uring` backendom deli isto procesno signaltim registrsko in procesorjevo.
- Stanje poslušanja se predpomni v gonilu, `signal_open` postavi na res, `signal_close` in zaprtje zanke osvežita glede na dejansko stanje; runde brez poslušanja ne posojajo stanja signalov.

### Pre-platformna gradnja

Na ciljih brez Linuxa je osnovno telo crate-a prazno, tipi za gonila, omrežje, datoteke in signale ne obstajajo. Zgornja delovna plošča zato lahko na okoljih, kot sta macOS in Windows, dokonča pre-platformno prevajanje in preverjanje.

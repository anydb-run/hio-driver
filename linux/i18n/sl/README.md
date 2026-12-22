# hio_linux

Linuxov backend hio-runtimeta, ki hkrati ponuja `io_uring` končanjsko in `epoll` pripravljenjsko dogodkovno zanko ter enojedrni izvedbeni zanki zagotavlja zaznavanje topologije, bujenje med nitmi, fiksne datotečne mesta, TCP, jedrski TLS, UDP pošiljanje v lotih in združevanje segmentov, Unix-domenske sokete ter asinčne datotečne primitive.

Izdani izdelek samodejno izbere backend glede na okolje izvajanja: nove jedro uporabljajo `io_uring`, starejša jedra ali omejeni kontejnerji pa upadejo na `epoll`. Obe zanki delita isti nabor javnih tipov, `LinuxDriver` in vsi ujeti so kompilacijsko-fazni enumi backendov, protokolna raven pa ne potrebuje zavedanja dejanske izvedbe.

Končanjski jedrski zahtevki do vrnitve obdržijo odseke in opisno stanje, običajni sistemski niti pa ne pripadajo nobeni zanki. `hio_linux` fiksira instanco zanke, v-teku mesta in odsekovni bazen na eno delovno jedro, med nitmi pa deli le bujilni ujet `LinuxWake`; bujenje raje poteka skozi skupno atomskega zavednega zastavica, delovno jedro v istem procesu pa lahko prek sporočilne zanke neposredno odda dokončane dogodke.

## Ključne značilnosti

- Samodejna prilagoditev dveh backendov: `LinuxBackend` loči samodejni, prisiljen `io_uring` in prisiljen `epoll`; samodejni način v procesni tri-stanski keš (neznano, na voljo, ni na voljo) shrani rezultate zaznave. Ko je neznan, najprej preveri `io_uring_disabled`, nato dejansko ustvari zanko – uspeh zapiše kot na voljo, zavračanje zmogljivosti kot ni na voljo; ko je na voljo, zanko ustvari neposredno, če pa jo med izvajanjem onemogočijo, zapiše ni na voljo; ko ni na voljo, neposredno uporabi `epoll`. Začasen primanjkljaj virov povzroči samo upad, keša ne spreminja.
- Neuspeh pomeni upad: če `io_uring_setup` vrne `ENOSYS`, `EPERM`, `EACCES` ali `EINVAL`, se zapiše kot trajno ni na voljo in preklopi na `epoll`; na sistemih z `io_uring_disabled=2` zaznava ne poteka. Ostale napake, razen začasnih primank, se preusmerijo nespremenjene in ne keširajo.
- Med-backendna takojšnja napaka: oddaja soketa ali datoteke iz `epoll` zanke `io_uring` goncu povzroči `InvalidInput` in ne doseže opisa, ki ne pripada tej zanki.
- Vmesnik jedra brez ovojov: vnosni predmeti pošiljanja, vnosni predmeti zaključev in skupne koloborske glave so bajto-za-bajto preslikane v jedrski ABI, preverjene z zgradbenimi trditvami o velikosti in odmikih, brez ovojnih knjižnic tretjih.
- Postopno pregovarjanje funkcionalnosti: inicializacija kolobora po stopnji podpornosti jedrske različice povrne zastavico `EINVAL`, raziskovanje operacijskih kod in registracija koloborskih opisovalcev se po najboljših močeh omogoči in v primeru manjkanja se povrne v splošno pot.
- Mešano medjedrsko bujenje: `LinuxWake` nosi zastavico zavednosti, `eventfd` in ciljni koloborski opisovalec; ko ciljno jedro ne spi, se klic sistema ne sproži, med delovnimi jedri pa prednostno poteka dostava brez ročejja prek `IORING_OP_MSG_RING`, običajne niti pa se vrnejo na `eventfd`.
- Asinhroni preklic in odprta revizija: ko se `OpFuture` zavrne v teku, lastnina pušterja prenese na kontekst režka in v vrsto se postavi asinhroni preklic; po zamudni vrnitvi jedra se sprostijo pušterji, koloborskemu pušterju izposojeni bloki ali novi sprejeti opisuvalci.
- Enkratna oddaja z čakanjem: Bujenje kroglaščenja in začasovana oddaja vstopata v jedro prek istega `submit_and_wait(1, ...)`, krog čakanja ne zahteva več dodatnega klica sistema za oddajo.
- Ponovna uporaba začasnih predpomnilnikov: Odpiranje kratkih poti in majhno razpršeno-zbiranje skupaj uporabljata `ScratchPool` v gonilniku; predpomnilnik poti in tabela `iovec` se med krogi ponovno uporabljata, ob prostem času pa se po zgornji meji rezervacije zasnovno črpata.
- Enkratno iskanje mesta: Dogodek dokončanja z enim klicem `get_checked_mut` hkrati preveri generacijo in pridobi mesto, sprosčene ali potekle dokona se neposredno zavrnejo, brez ponovnega iskanja v tabeli.
- Sinkrona razgradnja: `LinuxFile` in `LinuxSock` skupaj uporabljata en `Rc<OwnedFd>`, operacije v teku vsaka drži kopijo; `Drop` prek privzeti `file_drop` / `sock_drop` varno sprosti v klicni niti (varno tudi ob prekinitvi), brez vrstitve opravil.
- Pogojeno črpkanje ob prostem času: `has_dirty_reclaim` postane resnično le, ko slab ima obnovljive strani, ko je registrirana kljuka za črpkanje ali ko začasovani predpomnilnik preseže zgornjo mejo rezervacije; krog brez dela zato lahko neskončno čaka, ne da bi bil v prostem teku.
- Pravokotne lastnosti: `uring`, `poll` ter `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` so vsake samostojno nadzorovane s kompilacijo; cilji, ki niso Linux, se prevedejo v prazno knjižnico, kar zagotavlja, da zgornji delovni prostor lahko dokonča medplatformsko preverjanje.
- Zaznavanje strojne opreme in okolja: zaznavanje skupne topologije med enim prehodom prebere `cpu_capacity` vsakega dovoljenega CPU-ja; posnetek neposredno poda končno razvrstitev Perf/Eff (seznam `/sys/devices/cpu_atom/cpus` in skrajne vrednosti `cpu_capacity`; če nobenih podatkov ni, se šteje za Perf); modul `tune` po predniški verigi cgroup v2 trenutnega procesa preveri `cpu.max` (ali v v1 `cpu,cpuacct` pod montiranim `cpu.cfs_quota_us`), da določi kvoto CPU-ja, ter po platformskih stopnjah ACPI ali stanju baterije ugotovi način nizke porabe; `ProfileEnv` sestavi graditelj teka `hio` in prenaša le osnovno velikost strani in vnaprej nastavljene vrednosti, kvote, način nizke porabe in posnetek topologije pa se ob izpeljavi `HardwareProfile` preračunajo. `probe_eff_cpu_li` med enim zaznavanjem poda seznam učinkovitih jeder, `confine_eff_cpu` omeji blokirane delavce na to množico, `bind_local_numa` za NUMA vozlišče prvega dovoljenega jeder nastavi `MPOL_PREFERRED`; klicalec, ki že ima topologijo, namesto tega uporabi `bind_local_numa_node` za neposredno določitev vozlišča; če jedro ni podprto, manjkajo dovoljenja ali je vozlišče zunaj mej, se vrne `false` namesto napake.
- Skupne Linux primitive: topologija, ura, signalni gonilec, lotno brskanje po katalogih, izpeljavanje procesov, skupni pomnilnik, opazovanje datotek in jedrski TLS so centralno izvedeni v [hio_linux_sys](https://docs.rs/hio_linux_sys), ta crate pa samo veže pogodbo in ponovno izvozi.

## Vklapljanje funkcionalnosti

- Privzete zmogljivosti (`uring`, `poll`): mogoče je izbrati med dvema zaledjema
- `uring` (skupaj z vklopom `hio_uring`): ciklični način zaključevanja `io_uring` in konstante opkod izvornih krogov `hio_uring`
- `poll` (skupaj z vklopom `hio_epoll`): ciklični način pripravljenosti `epoll`
- `net` (skupaj z vklopom `hio_posix/net` in obeh zaledij `net`): skupni `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw` za obe zaledji; tabela fiksnih mest datotek `io_uring`
- `tcp` (skupaj z vklopom `net`, `hio_posix/tcp` in obeh zaledij `tcp`): `TcpDriver`; upravljanje sprejemanja paketov v predpomnilnem krogu `io_uring` (vključno z dopolnitvijo ob `ENOBUFS`) in `SEND_ZC`, upravljanje oddajanja in sprejemanja prek pripravljenosti `epoll`
- `ktls` (skupaj z vklopom `hio_linux_sys/ktls`): nameščanje ključev `SOL_TLS` / `TCP_ULP`; ob sočasnem vklopu `tcp` `LinuxSock` implementira `AsKtlsFd`, po vklopu te zmogljivosti pa `ktls_supported` poroča o rezultatu zaznavanja, `install_ktls` pa prek `install_ktls_stream` namesti ključe za oddajanje in sprejemanje
- `udp` (skupaj z vklopom `net`, `hio_posix/udp` in obeh zaledij `udp`): `UdpDriver`, masovno oddajanje in sprejemanje, `set_ttl` / `dont_frag_ok` ter neblokiran potek za hitre izbruhe; `io_uring` poleg tega zagotavlja razčlenjevanje in združevanje GSO/GRO
- `uds` (skupaj z vklopom `net`, `hio_posix/uds` in obeh zaledij `uds`): implementacija `UdsDriver` ter asinhrono vzpostavljanje povezav, oddajanje in sprejemanje za poti `AF_UNIX` in abstraktne vtičnice
- `fs` (skupaj z vklopom `hio_posix/fs`, `hio_linux_sys/fs` in obeh zaledij `fs`): `LinuxFile`, točkovno branje in pisanje `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, vnaprejšnja alokacija in upravljanje imenikov
- `signal` (skupaj z vklopom `hio_posix/signal`, `hio_linux_sys/signal` in obeh zaledij `signal`): `SignalDriver`, `LinuxSignal`; obe zaledji skupaj uporabljata obravnavalec `sigaction` in reže za signalizacijske deskriptorje za prebujanje
- `shm` (skupaj z vklopom `hio_linux_sys/shm` in obeh zaledij `shm`): `ShmDriver` in `LinuxShm`
- `proc` (skupaj z vklopom `hio_linux_sys/proc` in obeh zaledij `proc`): `ProcSpawnDriver`, `proc_spawn` in `proc_kill`
- `tty` (skupaj z vklopom `hio_posix/tty` in obeh zaledij `tty`): `TtyDriver` in `PosixRawGuard`
- `watch` (skupaj z vklopom `hio_linux_sys/watch` in obeh zaledij `watch`): `WatchDriver`, spremljanje imenikov, čakanje na izhod procesa, čakanje na izvorne deskriptorje ter `LinuxMountWatch` / `LinuxMountWatchHandle`

Potrebovan je vsaj `uring` ali `poll`, sicer kompilacija Linux cilja odpove. Ko sta omogočena hkrati `fs` in `tcp`, `LinuxDriver` dodatno izvede `SendFileDriver`: `io_uring` uporabi `splice` prek cevnega bazena, `epoll` pa `sendfile`.

## Razporeditev datotek

Ta crate obdrži samo izbiro backenda in prenosljivo ujetno raven; izvedbi obeh dogodkovnih zank sta v svojih backend crate.

- `src/lib.rs`: organizacija modulov, vklaplanje funkcionalnosti in javni izvoz na korenu crate.
- `src/tune.rs`: vrste P/E jeder in seznam jeder z nizko porabo, cgroup CPU kvote, stanje nizke porabe in zaznavanje lokalne NUMA povezave.
- `src/select/mod.rs`: izbira `LinuxBackend`, enkratno zaznavanje ter posredovanje pogodb `LinuxDriver` / `LinuxWake` / `LinuxPlatform` in različnih vrst handlejev; deklarativni makri, kot so `forward!`, `forward_pair!` in `forward_async_triple!`, glede na različico ustvarjajo implementacije posredovanja.
- `src/select/cache.rs`: procesna trojna predpomnilna stanja razpoložljivosti `io_uring` (neznano, razpoložljivo, nerazpoložljivo); vsa delovna jedra delijo isti rezultat zaznavanja.
- `src/select/fut.rs`: futureji se neposredno usmerjajo glede na zaledje, brez dodatne plasti korutin, s čimer se odpravita še ena zanka za preverjanje in ponavljajoče se stanje stroja.
- `src/select/net.rs`: za obe zaledji skupni `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` ter nameščanje ključev `AsKtlsFd` v `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: pogodbe posameznih gonilcev preusmeri v `io_uring` ali `epoll` glede na trenutni backend.
- Topologija, ura, signalni mehanizem, masovno pregledovanje imenikov, izpeljava procesov, skupni pomnilnik, spremljanje datotek in jedrski TLS se izvajajo v hio_linux_sys; korenski crate ponovno izvaža le `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` in vmesnik kTLS.
- `io_uring` končanjska izvedba (jedrski ABI, zanka, preklic, bujenje, soketi, buferjska zanka in datotečne primitive) je v [hio_uring](https://docs.rs/hio_uring).
- `epoll` pripravljenjska izvedba je v [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: demonstracija mednitnega bujenja, asinhronih praznih operacij in vrnitve pušterjev ob izteku časa.

## Uporaba in vmesnik

Naslednji popoln, zagon primer koderj ustreza `examples/wake_cancel.rs`:

```rust
//! Mešano bujenje, asinčno prazno delovanje in vrnitev odseka ob poteku časa na eni Linux dogodkovni zanki.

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

  /// Cikel io_uring.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Izvrši demo.
  pub fn run() -> io::Result<()> {
    // Surovo prazno delovanje in mesta poteka časa obstajata le na končanjskem backendu.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Običajni sistemski niti ne držijo zanke, zato lahko samo povečajo število dogodkov.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asinčno prazno delovanje se dokonča prek iste zanke.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Potek časa obdrži odsek živ, po zapadu pa ga vrne nespremenjen.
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

### Izbira backenda

- `LinuxBackend::Auto` privzeto samodejno zaznava: prednost ima spremenljivka okolja `HIO_LINUX_BACKEND`, nato se prebere `/proc/sys/kernel/io_uring_disabled`, na koncu pa enkratna dejanska `io_uring_setup` potrditev; uspešno ustvarjena zanka se takoj uporabi, brez dodatnega zaznavnega zanka.
- `HIO_LINUX_BACKEND` sprejme `auto`, `uring`, `io_uring`, `epoll` in `poll`, ostale vrednosti vrnejo `InvalidInput`.
- `LinuxDriver::with_backend` omogoča izrecno prisilitev backenda; zahtevan backend, ki ni preveden, vrne `Unsupported`.
- `LinuxDriver::backend` vrne dejansko uporabljeno `IoUring` ali `Epoll`.
- `LinuxPlatform::new_driver` je ekvivalent `LinuxDriver::new`, uporabi samodejni način.

### Osnovni gonilnik in medjedrsko bujenje

- `LinuxPlatform` izpelja `Platform`, prek `new_driver` ustvari `Rc<LinuxDriver>` pripeto trenutni niti in `LinuxWake`, ki ga je mogoče posredovati med niti.
- `LinuxDriver` izvaja `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) in zagotavlja `cfg`, `live_slot_cnt`, `as_uring` ter `as_epoll`. Metode tipa Completion in metode za opazovanje obroča (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) so vezane na konkreten cikel in se kličejo po pridobitvi `UringDriver` prek `as_uring()`.
- `LinuxWake` izvede `RemoteWake`, `wake` je namenjen običajnima nitma, `wake_from_core` pa, kadar kličoča nit drži gonilca in sta oba kraja `io_uring`, raje uporabi neposredno oddajo prek sporočilne zanke, sicer upade na `eventfd`.

### Raziskovanje topologije in ura

- `LinuxTopo` izpelja `Topology`, bere sistemske CPE, NUMA vozla, skupine pretiravanja in omejitve cpuset/cgroup ter zagotavlja vezavo jedrskih pripetosti.
- `LinuxClock` izpelja `Clock`, `mono_now_ns` vrne monotono nanosekundno časovno žago.
- `platform::IS_NATIVE` označi, ali je trenutna gradnja usmerjena na Linux platformo.

### Splošne vtičnice in tabela fiksnih datotek

Potrebuje vklop funkcionalnosti `net`.

- `UnboundSock` obdela spodnji opisek soketa, ki še ni povezan z določeno dogodkovno zanko (izvede `AsRawFd` in `AsFd`, `domain` / `sock_type` pokaže družino protokola in vrsto), prek `sock_adopt` pa se prenese na ciljno jedro.
- `LinuxSock` sestavljajo `io_uring` ali `epoll` varianti, ponujata `raw_fd`, `domain`, `sock_type` in `detach_fd`; `io_uring` varianti ima tudi indeks fiksnega datotečnega mesta `fixed_idx`, ob uničenju lastništva pa samodejno odjavi mesto in zapre opisek.
- `LinuxBufPool`, `LinuxManagedBuf` in `LinuxManagedBufRaw` zagotavljajo sprejemne predpomnilnike, upravljane z arenami na ravni strani, omogočajo opazovanje `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` in `mapped_byte_cnt` ter omogočajo neposredno najem ene strani prek `alloc` (vrača `IoResult`); ob hkratni vključitvi `tcp` imajo različice z `io_uring` dodatno `pbuf_active`, `pbuf_inc` in `enobuf_cnt`, kjer tri opazovanja na predpomnilniku `epoll` vrnejo `None` (zadnji deli s pripravljenostjo nimajo obroča s predvidenimi predpomnilniki), medtem ko predpomnilnik tipa Completion vedno vrne konkretno vrednost; različica `epoll` najema po potrebi ob jedrskem opozorilu o številu bajtov.
- Oba backenda `LinuxDriver` izvedeta `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, privzeti `sock_drop`); opazovanje tabele fiksnih datotek (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) pod `epoll` vrne ničlo.

### TCP prenos in jedrsko šifriranje

- Po vklopu funkcionalnosti `tcp` `LinuxDriver` izpelja `TcpDriver`, ki zajema `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (podpira vzpostavljanje TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` in `tcp_shutdown`.
- Ob hkratni vključitvi `tcp` in `ktls` se izvažajo `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, konstante `TLS_CIPHER_*` ter strukture iz serije `TlsCryptoInfo`. Implementacija `AsKtlsFd` na `LinuxSock` prek `ktls_supported` poroča o predpomnjenem rezultatu `probe_kernel_tls`, `install_ktls` pa prek `install_ktls_stream` zavrne nestreamne ročice in nato vstavi ključe za pošiljanje ter sprejemanje.

### UDP pošiljanje in sekciranje

Potrebuje vklop funkcionalnosti `udp`.

- `LinuxDriver` izvaja `UdpDriver`, ki vključuje sinhrono konfiguracijo (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asinhrono pošiljanje in sprejemanje posameznih paketov ter paketnih serij (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) in neblokiralne hitre poti (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Zgornja meja na posamezno serijo določa zmogljivost serije, zgornja meja obremenitve posameznega paketa pri GSO pa se glede na družino protokolov zmanjša na 65507 bajtov pri IPv4 oziroma 65487 bajtov pri izvornem IPv6 (če preizkus `gso_max_seg` ne uspe ali se zniža, se vrne 1); kadar jedro ne podpira `UDP_SEGMENT` ali se zaradi prekoračitve zgodi napaka, se samodejno razdeli ali preklopi na pot `sendmmsg` za pošiljanje.

### Unix domenske vtičnice

Potrebuje vklop funkcionalnosti `uds`.

- `LinuxDriver` izpelja `UdsDriver`, ponuja `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` in `uds_shutdown`, podpira vtičnice z potjo in abstraktnim imenskim prostorom.

### Datotečne operacije in pošiljanje brez kopičenja

- Ko je omogočena lastnost `fs`, se izvozi `LinuxFile` (`raw_fd` in `AsRawFd`), `LinuxDriver` izvede `FsDriver`, `Cap::direct_io` je resnično, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (pod `io_uring` `SyncMode::Data` in `SyncMode::Barrier` uporabita `IORING_FSYNC_DATASYNC`, pod `epoll` ustrezajo `fdatasync`, `SyncMode::Full` uporabi `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, privzeti `file_drop`, ter `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Ko sta hkrati omogočena `fs` in `tcp`, `LinuxDriver` izvede `SendFileDriver::send_file_raw`: `io_uring` predpomni parne cevi znotraj jedra in prek `splice` asinčno prenaša datotečno območje na tokovni socket, `epoll` pa uporabi `sendfile(2)` za enako pošiljanje brez kopiranja.
- `io_uring` podpira fiksne odseke: `register_buf_li` z registrom `IoSliceRaw` prijavi `IORING_REGISTER_BUFFERS`, `file_read_fixed_at` in `file_write_fixed_at` po indeksu mesta uporabita `READ_FIXED` / `WRITE_FIXED`, kar izogiba strošku zaklepanja strani ob vsakem prenosu; `unregister_buf_li` odjavi, ob uničenju gonilca pa se pred zapiranjem zanke samodejno odjavi.
- `register_buf_li` je `unsafe` metoda: med prijavo mora biti naslov in dolžina odseka veljavna, ne more se izprazniti ali ponovno dodeliti. `epoll` backend nima tabele fiksnih odsekov, prijava vrne `Unsupported`, odjava pa je prazno delovanje.

### Križna gradnja za ne-Linux

Na ciljih, ki niso Linux, se gonilci, omrežni in datotečni tipi ne izvozijo, osrednji del crate je prazen, kar zagotavlja, da zgornji delovni prostor lahko dokonča medplatformsko kompilacijo in preverjanje v okoljih kot so macOS, Windows itd.

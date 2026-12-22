# hio_linux

hio runtimei Linuxi tagakood, mis pakub samaaegselt `io_uring` lõpetusbaasne sündmussõltu ja `epoll` valmisolekubaasne sündmussõltu, pakkudes ühe tuuma täitmistsõlu jaoks topoloogia tuvastamist, lõimedeüle ärkamise, fikseeritud failislotte, TCP-t, kärje TLS-i, UDP partitöötlust ja segmentide koondamist, Unixi domeni sokette ning faili asünkroonseid primaate.

Üks väljalase valib tagakoodi automaatselt töökeskkonna järgi: uued kärjed kasutavad `io_uring`-i, vanemad kärjed või piiratud konteinerid taanduvad `epoll`-ile. Mõlemad sündmussõlud jagavad sama avalikku tüüpide komplekti, `LinuxDriver` ja iga käsitlus on kompileerimisaegne tagakoodi enum, protokollikat ei pea tundma tegelikku implementatsiooni.

Lõpetusbaasne kärje päring hoiab buffert ja kirjelduse olekut kuni tagasipöördumiseni, tavapärane süsteemilõim aga ei kuulu ühegi rõnga alla. `hio_linux` fikseerib rõnga instantsid, transiidis olevad slotted ja bufferipude ühele töötuumale, jagades lõimedeüle ainult ärkamiskäsitluse `LinuxWake`; ärkamine eelistab jagatud aatomit ärkema märgi, sama protsessi töötud saavad otse sõnumrõnga kaudu esitada lõpuseündmusi.

## Põhitunnused

- Kahetagekoodne automaatne kohanemine: `LinuxBackend` eristab automaatset, sunnituslikku `io_uring`-i ja sunnituslikku `epoll`-i; automaatrežiim salvestab tuvastamise tulemuse protsessitasandi kolmefaasilisse puhvreisse (tundmatu, kasutatav, kasutamata). Tundmatu juures küsitleb esmalt `io_uring_disabled`-i ja seejärel ehitab tegeliku rõnga, edukas märkib kasutatavaks, võimekuskeeld kasutamatuks; kasutatava juures ehitab otse rõnga, kui käitamisel keelatakse, muudab märkuse kasutamatuks; kasutamata juures kasutab otse `epoll`-i. Ajutine ressurssipuudus taandub ainult, muutmata puhverd.
- Ebaõnnestumisel taanduta: kui `io_uring_setup` tagastab `ENOSYS`, `EPERM`, `EACCES` või `EINVAL`, märgitakse püsivalt kasutamatuks ja lülitatakse `epoll`-ile; süsteemides, kus `io_uring_disabled=2`, ei toimu tuvastamist. Kõik muud vead, välja arvatud hetkeline puudus, heitatakse edasi muutmata ja ei kasseta.
- Käsitlused tekitavad kohesed veateated üle tagakoodide: `epoll` sõlme soketi või faili andmine `io_uring` juhtimisele tagastab `InvalidInput` ega puuduta mitte sellele rõngale kuuluvat kirjeldajat.
- Nulldimensiooniline tuumaliides: esitamise jada item, täitumise jada item ja jagatud ringipea on kaardistatud tuuma ABI järgi baidliviis, kontrollitakse kompileerimiseajaliste mõõtme- ja nihkeväidmetega, ilma kolmanda osapoole kimpude kasutamata.
- Astmeline funktsioonide läbirääkimised: ringi initialiseerimine taandab `EINVAL` lipud vastavalt tuuma versiooni toetusastmele; operatsioonikoodide tuvastamine ja ringi deskriptorite registreerimine püütavad lubada maksimaalset funktsionaalsust ning taanduvad puudumisel üldisele radale.
- Segatud tuumadevaheline ärkustamine: `LinuxWake` hoiab ärkvelipud, `eventfd`-i ja siimringi deskriptorit; kui siimtuum ei ole unis, ei käivita süsteemikõne, tuumadevaheline eelistab `IORING_OP_MSG_RING` nullkärake kättetoimetamist, tavalised niidid taanduvad `eventfd`-le.
- Asünkroonne tühistamine ja orvaanuritsamine: `OpFuture` edastab puferduse omandi salvi konteksti ja seab asünkroonse tühistamise järjekorda, kui lennul olekut kaotatakse; tuuma hilinenud tagasipöördumisel vabastatakse puferdus, puferdusringi laenatud klott või uuesti vastuvõetud deskriptor.
- Ühekordne esitamine-ootamine: ärkusepollimine ja ettevalmistatud esitamine sisenevad tuuma ühe sama `submit_and_wait(1, ...)` kaudu; ootamistsükkel ei maksa enam esitamise eest lisasüsteemkõudet.
- Kordustrüki baasi: lühitee avamine ja väike haja-kogumine jagavad draiveri sees olevat `ScratchPool`i; teepaferid ja `iovec` tabelid taanduvad kordumisi järgi, tühikäigul taastamine piiratakse säilituspiiranguga kohandatud sagedusega.
- Üksikordne slotti otsimine: lõppu sündmused kasutavad ühte `get_checked_mut` kutse, mis korraga kontrollib põlvkonda ja hõivab slotti; vabastatud või aegunud lõppu visatakse otse välja, taandatud lauaotsinguid ei tehta.
- Sünkroonne destruktor: `LinuxFile` ja `LinuxSock` jagavad ühe tuuma `Rc<OwnedFd>`; iga käimasolev operatsioon hoiab oma kloonide; `Drop` vabastab kutsuvates lõigatus tühistamiskindlalt vaikesed `file_drop` / `sock_drop` kaudu, ilma ülesandeid ridamata.
- Kontingentne tühikäigu taastamine: `has_dirty_reclaim` seatatakse tõeseks ainult siis, kui slabil ilmub taastatav leht, registreeritakse taastamise kinnitus või ettevalmistatud baas ületab säilituspiirangu; tühikäigu tsükkel saab seega lõputult blokeeruda ilma tühikäiguta.
- Ortogonaalsed omaduseliigendid: `uring`, `poll` ning `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` kompileeritakse sõltumatult; mittelinuxsi sihtmärk kompileeritakse tühjaks teekonnaks, tagades ülemise tööala platvormiülese kontrolli.
- Riistvara ja keskkonna tuvastamine: ühine topoloogia tuvastamine loeb ühe läbimise käigus iga lubatud protsessori `cpu_capacity` väärtuse; hetktõmmis annab otse lõpliku Perf/Eff klassifikatsiooni (`/sys/devices/cpu_atom/cpus` loend ja `cpu_capacity` äärmusväärtused; kui kumbki puudub, loetakse see Perf-iks); `tune` moodul määrab protsessori kvoodi, jälgides käesoleva protsessi cgroup v2 `cpu.max` (või v1 `cpu,cpuacct` kinnitamise all olevat `cpu.cfs_quota_us`) esivanemaheljet ning tuvastab madalvõimsusrežiimi ACPI platvormi jõurežiimide või aku seisundi põhjal; `ProfileEnv` koostab `hio` käivitusehitaja ning kannab ainult põhilehekülje suurust ja eelseadeid, samal ajal kui kvoodid, madalvõimsusrežiim ja topoloogia hetktõmmis arvestatakse ümber `HardwareProfile` tuletamisel. `probe_eff_cpu_li` annab ühe ja sama tuvastuskäigu käigus energiatõhusate tuumade loendi, `confine_eff_cpu` piirab blokeeriva töötleja selle kogumiga, `bind_local_numa` seadistab esimese lubatud tuuma NUMA-sõlmele `MPOL_PREFERRED`; kui kutsejõud omab juba topoloogiat, kasutatakse `bind_local_numa_node`-t sõlme otse määramiseks; kui tuumakordus ei toeta, puuduvad õigused või sõlme number on piiridest väljas, tagastatakse `false` ilma veata.
- Jagatud Linuxi primaadid: topoloogia, kellaajastus, signaalimootor, massilised kaustascanid, protsessi päritolu, jagatud mälu, failijälgimine ja kärje TLS on keskel implementeeritud [hio_linux_sys](https://docs.rs/hio_linux_sys), käesolev crate teeb ainult lepingulised seosed ja uuesteksportimise.

## Funktsioonide lukustus

- Vaikeomadused (`uring`, `poll`): mõlemat tagaotsa saab valida
- `uring` (kaasluv `hio_uring` lubamine): `io_uring`-i lõpetamistüüpi tsükkel ja `hio_uring`-i algsete ringioperatsioonide konstandid
- `poll` (kaasluv `hio_epoll` lubamine): `epoll`-i valmisolekutüüpi tsükkel
- `net` (kaasluv `hio_posix/net`-i ja mõlema tagaotsa `net`-i lubamine): mõlema tagaotsa ühised `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`, `LinuxManagedBufRaw`; `io_uring`-i fikseeritud failipesade tabel
- `tcp` (kaasluv `net`-i, `hio_posix/tcp`-i ja mõlema tagaotsa `tcp`-i lubamine): `TcpDriver`; `io_uring`-i puhverringi hallatav vastuvõtt (sealhulgas `ENOBUFS` täiendus) ja `SEND_ZC`, `epoll`-i valmisolekupõhine saatmine ja vastuvõtt
- `ktls` (kaasluv `hio_linux_sys/ktls`-i lubamine): `SOL_TLS` / `TCP_ULP` võtmete paigaldamine; kui `tcp` on samal ajal lubatud, rakendab `LinuxSock` `AsKtlsFd`-t; pärast selle omaduse lubamist teatab `ktls_supported` tuvastustulemusest ning `install_ktls` paigaldab saatmis- ja vastuvõtuvõtmed läbi `install_ktls_stream`-i
- `udp` (kaasluv `net`-i, `hio_posix/udp`-i ja mõlema tagaotsa `udp`-i lubamine): `UdpDriver`, hulgi saatmine ja vastuvõtt, `set_ttl` / `dont_frag_ok` ning mitteplokkiva rühma kiirteed; `io_uring`-il on lisaks GSO/GRO fragmentide koondamine
- `uds` (kaasluv `net`-i, `hio_posix/uds`-i ja mõlema tagaotsa `uds`-i lubamine): `UdsDriver`-i rakendus, `AF_UNIX` teed ja abstraktsete sokettide asünkroonne ühenduse loomine, saatmine ja vastuvõtt
- `fs` (kaasluv `hio_posix/fs`-i, `hio_linux_sys/fs`-i ja mõlema tagaotsa `fs`-i lubamine): `LinuxFile`, `FsDriver`-i kindlaksmääratud lugemine ja kirjutamine, `O_DIRECT`, `fsync`/`fdatasync`, eelvarumine ning kataloogihaldus
- `signal` (kaasluv `hio_posix/signal`-i, `hio_linux_sys/signal`-i ja mõlema tagaotsa `signal`-i lubamine): `SignalDriver`, `LinuxSignal`; mõlemad tagaotsad jagavad `sigaction`-i töötlejat ja äratusdeskreptori pesasid
- `shm` (kaasluv `hio_linux_sys/shm`-i ja mõlema tagaotsa `shm`-i lubamine): `ShmDriver` ja `LinuxShm`
- `proc` (kaasluv `hio_linux_sys/proc`-i ja mõlema tagaotsa `proc`-i lubamine): `ProcSpawnDriver`, `proc_spawn` ja `proc_kill`
- `tty` (kaasluv `hio_posix/tty`-i ja mõlema tagaotsa `tty`-i lubamine): `TtyDriver` ja `PosixRawGuard`
- `watch` (kaasluv `hio_linux_sys/watch`-i ja mõlema tagaotsa `watch`-i lubamine): `WatchDriver`, kataloogide jälgimine, protsesside lõppemise ootamine, algdeskreptorite ootamine ning `LinuxMountWatch` / `LinuxMountWatchHandle`

Vähemalt üks `uring` või `poll` on kohustuslik, muidu Linuxi sihtmärgi kompileerimine ebaõnnestub. Kui `fs` ja `tcp` on mõlemad sisse lülitatud, `LinuxDriver` implementeerib lisaks `SendFileDriver`-i: `io_uring` kasutab toruvaru `splice`-i, `epoll` kasutab `sendfile`-i.

## Failide paigutus

Käesolev crate hoiab ainult tagakoodi valikut ja portatiivse käsitluskihi, mõlema sündmussõlme implementatsioon asub vastavates tagakoodi cratetes.

- `src/lib.rs`: moodulite korraldus, funktsioonide lukustus ja crate juureka avalikud eksportid.
- `src/tune.rs`: P/E tuumatüübid ja energiatõhususeliste tuumade nimekiri, cgroup CPU kvoot, madala võimsuse olek ja NUMA lokaalse sidumise tuvastamine.
- `src/select/mod.rs`: `LinuxBackend`-i valik, ühekordne tuvastus, `LinuxDriver` / `LinuxWake` / `LinuxPlatform` ning eri käepidemete loendurite lepingulised edastused; deklaratiivsed makrod nagu `forward!`, `forward_pair!`, `forward_async_triple!` genereerivad edastusrakendused variandi järgi.
- `src/select/cache.rs`: protsessitasandi `io_uring`-i kättesaadavuse kolmeolekuline vahemälu (tundmatu, saadaval, mittesaadaval); kõik töötuumad jagavad sama tuvastustulemust.
- `src/select/fut.rs`: edastab future'ed otse tagaotsa järgi, ilma ühegi korutiinikihtita, vältides seega täiendavat küsitlemist ja olekumasina kordumist.
- `src/select/net.rs`: mõlema tagaotsa ühised `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` / `LinuxManagedBufRaw` ning `LinuxSock`-i `AsKtlsFd` võtmete paigaldamine.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Edastavad iga juhtimise lepingu jooksvale tagakoodile, kas `io_uring` või `epoll`.
- Topoloogia, kell, signaalimootor, kataloogide partii-skaneerimine, protsesside tuletamine, jagatud mälu, failide jälgimine ja tuuma TLS on rakendatud hio_linux_sys poolt; kasti root eksportib ainult `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` ja kTLS-liidese.
- `io_uring` lõpetusbaasne implementatsioon (kärje ABI, rõngad, tühistamine, ärkamine, soketid, bufferirõngad ja faili primaadid) asub [hio_uring](https://docs.rs/hio_uring).
- `epoll` valmisolekubaasne implementatsioon asub [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: lõbudevaheline ärkustamine, asünkroonne tühioperatsioon ja aegumise puferduse tagastamise demonstratsioon.

## Kasutamine ja liidesed

Järgmine täielikult tööandav näidis vastab `examples/wake_cancel.rs`-le:

```rust
//! Ühel Linuxi sündmussõlmel segasündmus, asünkroonsed tühjaoperatsioonid ja aegumisega bufferi tagastamine.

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

  /// io_uringi tsükkel.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Demo käivitamine.
  pub fn run() -> io::Result<()> {
    // Toorsed tühjaoperatsioonid ja aegumisslotted on ainult lõpetusbaasne tagakoodis.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Tavapärane süsteemilõim ei omada rõnga, seega saab ainult tõsta sündmusarvestit.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asünkroonsed tühjaoperatsioonid läbivad sama sündmussõlme.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Aegumine hoiab buffert elus, aegumisel tagastatakse muutmata.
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

### Tagakoodi valik

- `LinuxBackend::Auto` vaikimisi automaatne tuvastamine: keskkonnamuutuja `HIO_LINUX_BACKEND` esmalt, seejärel `/proc/sys/kernel/io_uring_disabled` lugemine, lõpuks üks tegelik `io_uring_setup` kontroll; edukalt loodud rõngas kasutatakse otse, lisatuvastusrõnga ei looda.
- `HIO_LINUX_BACKEND` aktsepteerib `auto`, `uring`, `io_uring`, `epoll` ja `poll`, muud väärtused tagastavad `InvalidInput`.
- `LinuxDriver::with_backend` saab selgesõnaliselt sunnitada tagakoodi; mittekompileeritud tagakoodi nõudmine tagastab `Unsupported`.
- `LinuxDriver::backend` tagastab tegelikult kasutatud `IoUring` või `Epoll`.
- `LinuxPlatform::new_driver` on võrdne `LinuxDriver::new`-ga, kasutab automaatset režiimi.

### Põhjajuht ja tuumadevaheline ärkustamine

- `LinuxPlatform` rakendab `Platform`-i, loodud `new_driver` kaudu käesolevale niidile sidutud `Rc<LinuxDriver>` ja lõbudevaheliselt edasiandmatav `LinuxWake`.
- `LinuxDriver` rakendab `IoDriver`-it (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) ning pakub `cfg`, `live_slot_cnt`, `as_uring` ja `as_epoll`. Lõpetamismeetodid ja ringi vaatlusmeetodid (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) kuuluvad konkreetsele tsüklile ning neid kutsutakse pärast `as_uring()` kaudu `UringDriver`-i hankimist.
- `LinuxWake` implementeerib `RemoteWake`, `wake` on tavapäraste lõimede kasutamiseks, `wake_from_core` eelistab sõnumrõnga otseset saatmist, kui kutsuv lõim omab juhtimist ja mõlemad on `io_uring`, muul juhul taandub `eventfd`-ile.

### Topoloogia tuvastamine ja kell

- `LinuxTopo` rakendab `Topology`-d, lugedes süsteemi CPU, NUMA sõlmed, ületuuma rühmad ja cpuset/cgroup piirangud ning pakkudes tuuma afiinsuse sidumist.
- `LinuxClock` rakendab `Clock`-i, `mono_now_ns` tagastab monotoonse nanosekundiajandese.
- `platform::IS_NATIVE` märgib, kas kehtiv kompileerimine on suunatud Linuxi platvormile.

### Üldised soketid ja fikseeritud failitabel

Nõuab `net` funktsiooni lubamist.

- `UnboundSock` mahutab veel konkreetsele sündmussõlmele mittesidumata alumise soketi kirjeldaja (implementeerib `AsRawFd` ja `AsFd`, `domain` / `sock_type` kuvab protokolliperekonda ja tüüpi), saab `sock_adopt` kaudu migrerida sihttuumale.
- `LinuxSock` koosneb `io_uring` või `epoll` variandist, pakub `raw_fd`, `domain`, `sock_type` ja `detach_fd`; `io_uring` variantil on ka fikseeritud failislotti indeks `fixed_idx`, mis omavillumuse lõppedes automaatselt tühistab slotti ja sulgeb kirjeldaja.
- `LinuxBufPool`, `LinuxManagedBuf` ja `LinuxManagedBufRaw` pakuvad lehekülgede areenide põhisel haldamisel vastuvõtupuhvreid, võimaldavad vaadelda `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt` ning võimaldavad otse `alloc`-iga ühe puhvri rentida (tagastades `IoResult`); kui `tcp` on samal ajal aktiveeritud, on `io_uring`-i variandil lisaks `pbuf_active`, `pbuf_inc` ja `enobuf_cnt` – need kolm vaatlust tagastavad `epoll`-i puhvribasse `None` (valmisoleku-tüüpi tagaosas puudub provided buffer ring), lõpetamispuhvrid tagastavad alati konkreetse väärtuse; `epoll`-i variant rendib tuuma baitide hoiatuste kohaselt puhvreid vajaduse korral.
- `LinuxDriver` mõlemad tagakoodid implementeerivad `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, vaikimisi `sock_drop`); fikseeritud failitabeli observatsioon (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) tagastab `epoll`-il nulli.

### TCP ülekanne ja tuumakrüütograafia

- `tcp` funktsiooni lubamisel rakendab `LinuxDriver` `TcpDriver`-i, hõlmates `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (toetab TFO ühendust), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ja `tcp_shutdown`.
- Kui `tcp` ja `ktls` on korraga aktiveeritud, eksportitakse `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` konstandid ning `TlsCryptoInfo` seeria struktuurid. `LinuxSock`-i `AsKtlsFd` rakendus teatab `ktls_supported` kaudu `probe_kernel_tls` vahemälu tulemusest; `install_ktls` tõrjub `install_ktls_stream` kaudu mittevoostu käsivõtmed ja süstib seejärel saatmis- ja vastuvõtmevõtmed.

### UDP partitsioneerimine ja segmentide agregeerimine

Nõuab `udp` funktsiooni lubamist.

- `LinuxDriver` rakendab `UdpDriver`-it, mis hõlmab sünkroonset konfigureerimist (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asünkroonseid üksikpakettide ja partii saatmis-vastuvõtmisoperatsioone (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ning mitteplokkivaid kiirteid (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Ühe partii ülempiir sõltub partii mahust; GSO üksikpaketi kasuliku koormise ülempiir koondub protokolliperekonna järgi IPv4 65507 baitini / kohaliku IPv6 65487 baitini (kui `gso_max_seg`-i sond ebaõnnestub või langetatakse, tagastatakse 1); kui tuum ei toeta `UDP_SEGMENT`-i või esineb ülempiiri ületamise tõrge, jagatakse andmed automaatselt või lülitutakse `sendmmsg`-i teele saatmiseks.

### Unixi domeni soketid

Nõuab `uds` funktsiooni lubamist.

- `LinuxDriver` rakendab `UdsDriver`-i, pakkudes `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ja `uds_shutdown`, toetades teekonna- ja abstraktse nimeruumi sokette.

### Failitehingud ja nullkoopia saatmine

- Kui `fs` omadus on sisse lülitatud, eksportitakse `LinuxFile` (`raw_fd` ja `AsRawFd`), `LinuxDriver` implementeerib `FsDriver`-i, `Cap::direct_io` tõene, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`io_uring`-il `SyncMode::Data` ja `SyncMode::Barrier` läbivad `IORING_FSYNC_DATASYNC`-i, `epoll`-il vastavalt `fdatasync`, `SyncMode::Full` läbib `fsync`-i), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, vaikimisi `file_drop`, ning `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Kui `fs` ja `tcp` on mõlemad sisse lülitatud, `LinuxDriver` implementeerib `SendFileDriver::send_file_raw`-i: `io_uring` vahendab tuuma sees paaris torusid ja kasutab `splice`-i asünkroonseks failivahemiku liikmiseks voo soketi, `epoll` kasutab `sendfile(2)`-t sama nullkope saatmise jaoks.
- `io_uring` toetab fikseeritud buffereid: `register_buf_li` registreerib `IoSliceRaw` nimekirjaga `IORING_REGISTER_BUFFERS`-i, `file_read_fixed_at` ja `file_write_fixed_at` läbivad slotti indeksiga `READ_FIXED` / `WRITE_FIXED`-i, säästes iga edastuse leheküljelukustumise kulud; `unregister_buf_li` tühistab, juhtimise lõppemisel registreerimine ka automaatselt tühistatakse enne rõnga sulgemist.
- `register_buf_li` on `unsafe` meetod: registreerimise ajal bufferi aadress ja pikkus peavad jääma kehtivaks, neid ei tohi vabastada ega ümber jagada. `epoll` tagakoodil puudub fikseeritud bufferitabel, registreerimine tagastab `Unsupported`, tühistamine on tühjaoperatsioon.

### Mitte-Linuxi ristkompilatsioon

Mittelinuxsi sihtmärgil ei eksportita juhtimise, võrgu ega faili tüüpe, crate peal on tühi, tagades ülemise tööala platvormiülese kompileerimise ja kontrolli macOS, Windows jne keskkondades.

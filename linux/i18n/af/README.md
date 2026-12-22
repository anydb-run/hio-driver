# hio_linux

die Linux-agterkant van hio se uitvoertyd, wat gelyktydig 'n `io_uring`-voltooiingsgebaseerde gebeurtenissiklus en 'n `epoll`-bereidheidsgebaseerde gebeurtenissiklus verskaf, en aan die enkeldraad-uitvoersiklus topologiese ontdekkings, interdraad-ontwekkings, vaste lêerslots, TCP, kern-TLS, UDP-batchverwerking en segmentasie-aggregasie, Unix-domein-sokkels en asinkrone lêerprimitiwe verskaf.

Elke vrystellingspak kies outomaties die agterkant op grond van die omgewing: nuwe kerne gebruik `io_uring`, terwyl ouer kerne of beperkte konteneiers terugval na `epoll`. Beide siklusse deel dieselfde stel openbare tipes; `LinuxDriver` en alle handvatsels is kompilieringstyd-agterkant-enums, en die protokol-lag hoef nie van die daadwerklike implementasie besked te hê nie.

Voltooiingsgebaseerde kernversoeke hou die buffer en beskrywerstand tot terugkeer vas, terwyl gewone stelseldraade nie aan enige ring geaffilieer is nie. `hio_linux` vas die ringinstansie, in-vaarre slots en bufferpoel aan 'n enkele werk-kern, en deel slegs die interdraad-ontwekkerhandvatsel `LinuxWake`; ontwekking gaan verhooglik deur die gedeelde atoomwakevlag, en werk-kerne in dieselfde proses kan voltooi-gebeurtenisse direk deur die boodskapring oorplaas.

## Kernkenmerke

- Dubbel-agterkant-outomasie: `LinuxBackend` onderskei outomaties, gedwonge `io_uring` en gedwonge `epoll`; outomatiese modus stoor die ontdekkingskonklusie in 'n proseskategorie-driestadige kas (onbekend, beskikbaar, onbeskikbaar). Onbekend: eers `io_uring_disabled` nagaan en dan 'n daadwerklike ring skep; sukses word as beskikbaar geregistreer, vermoë-weiering as onbeskikbaar; beskikbaar: ring direk skep, indien tydens uitvoering gedeaktiveer, word dit as onbeskikbaar herregistreer; onbeskikbaar: gaan direk na `epoll`. Tydelike hulpbrakgebrek val slegs terug, maar verander nie die kas nie.
- Faling beteken terugval: wanneer `io_uring_setup` `ENOSYS`, `EPERM`, `EACCES` of `EINVAL` teruggee, word dit as permanent onbeskikbaar geregistreer en na `epoll` geskakel; stelsels met `io_uring_disabled=2` word nie ondervrag nie. Foute wat nie tydelike hulpbrakgebrek is nie, word ongewysig omhoog gegee en nie gekas nie.
- Handvatsels meld onmiddellik foute oor agterkante: 'n `epoll`-siklus se sokkel of lêer aan 'n `io_uring`-driver oorgee gee `InvalidInput`, en raak nie beskrywers wat nie aan dié siklus hoort nie.
- Nul-omwikkeling kernkoppelvlak: stoor-ry-items, voltooi-ry-items en gedeelde ring-koppe word byte-vir-byte volgens kern ABI gemap, geverifieer deur kompiltietyd-grootte- en verskuiwingsassessies, sonder derde-party omwikkelbibliotek.
- Graduele eienskaps-sonderhandeling: ring-inisialisering val terug op `EINVAL`-vlagte volgens kernweergawe-ondersteuning; ops-kode-onderkenning en ringbeskrywerregistrasie word insgediens aktief gestel en val terug op 'n universele pad indien ontbrekend.
- Gemengde tussenskerf-wek: `LinuxWake` hou die wak-kenteken, `eventfd` en teiken-ringbeskrywer; as die teikenkern nie in slaap is nie, word geen stelselaanroeping aangestoot nie; tussenswerf-wek prioritiseer `IORING_OP_MSG_RING` nul-handvating-verskaffing, en gewone drade val terug op `eventfd`.
- Asinkrone kansellasie en wees-opruiming: `OpFuture` oordra buffer-eienaarskap na die sleu-konteks en rangskik asinkrone kansellasie as dit in op-pad-toestand weggegooi word; buffer-areas, buffer-ring geleende blokke of nuwe ontvang-beskrywers word slegs na die kern se vertraagde terugkeer vrygestel.
- Enkele stuur-wag: Ontwaak-poling en opgestapelde stuur betree die kernalik via dieselfde `submit_and_wait(1, ...)`, die wagronde betaal nie meer 'n ekstra stelseloproep vir die stuur nie.
- Herbruik van skrabkussings: Kortpad-oopmaak en klein versprei-samel deel die drywer se `ScratchPool`; padyenkussing en `iovec`-tabel word per ronde hergebruik; herwinning by onaktiwiteit word gedrempel binne die retensieplafon.
- Enkele slot-opsoek: Voltooi-gebeurtenisse gebruik een `get_checked_mut` om generasie te valideer en die slot gelyktydig te verkry; vrygemaakte of verouderde voltooiings word direk verwerp, sonder herhaalde tabelopsoek.
- Sinchronie destruksie: `LinuxFile` en `LinuxSock` deel 'n enkele `Rc<OwnedFd>`; lopende operasies hou elk 'n kloon; `Drop` via standaard `file_drop` / `sock_drop` vrylaai veilig en kanselselwig op die aanroepdraad, queue geen take nie.
- Kondisionele onaktiewe herwinning: `has_dirty_reclaim` word slegs waar gestel wanneer herwinbare bladsies in die slab verskyn, 'n herwinninghok geregistreer is, of die opgestapelde kussing die retensieplafon oorskry; draylusse kan dan onbegrensd blokkeer sonder dray.
- Ortognale funksie-snywerke: `uring`, `poll` en `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` word elk onafhanklik deur kompilasiegates gebeheer; nie-Linux-teikens word as leë libraries gekompileer, wat seker maak dat die bo-afwerkruimte kruisplattvormkontroles kan voltooi.
- Hardware- en omgewingsopsporing: Delde topologie-opsporing lees in dieselfde deurgang die `cpu_capacity` van elke toegelate CPU; die oomblikopname verskaf direk die finale Perf/Eff-klassifikasie (die `/sys/devices/cpu_atom/cpus`-lys en die uiterste waardes van `cpu_capacity`; indien albei ontbreek, word dit as Perf beskou); die `tune`-module bepaal die CPU-kwota deur die voorouerketting van hierdie proses se cgroup v2-`cpu.max` (of v1 se `cpu,cpuacct`-monteringsonderdeel `cpu.cfs_quota_us`) te volg, en bepaal laestroommodus volgens die ACPI-platformvlak of batterystatus; `ProfileEnv` word deur `hio` se uitvoeringsbouer saamgestel en dra slegs die basiese bladsygroottes en voorafgestelde waardes—kwota, laestroommodus en die topologie-omblikopname word ingereken wanneer `HardwareProfile` afgelei word. `probe_eff_cpu_li` verskaf binne dieselfde opsporing die lys van energie-doeltreffende kernoë; `confine_eff_cpu` beperk blokkerende werkers tot daardie versameling; `bind_local_numa` stel `MPOL_PREFERRED` in vir die NUMA-knooppunt van die eerste toegelate kern; oproepers wat reeds die topologie besit, gebruik eerder `bind_local_numa_node` om die knooppunt direk aan te dui; wanneer die kernel dit nie ondersteun nie, die bevoegdhede ontoereikend is of die knooppunt buite die reeks val, word `false` teruggegee sonder om te misluk.
- Gedeelde Linux-primitiwe: topologie, ure, sein-enjins, batch-gidsverwerking, prosessies, gedeelde geheue, lêer-aanskou en kern-TLS word in [hio_linux_sys](https://docs.rs/hio_linux_sys) sentraal geïmplementeer; hierdie crate doen slegs kontrakbinding en heruitvoering.

## Eienskappoorte

- Standaardkenmerke (`uring`, `poll`): Die dubbele agterkant kan gekies word
- `uring` (samesaam met `hio_uring`): Die voltooiingsgebaseerde lus van `io_uring` en die konstante ringoperasiekodes van `hio_uring`
- `poll` (samesaam met `hio_epoll`): Die gereedheidsgebaseerde lus van `epoll`
- `net` (samesaam met `hio_posix/net` en die twee agterkante se `net`): Die twee agterkante se gedeelde `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` en `LinuxManagedBufRaw`; die vaste lêersleutel-tabel van `io_uring`
- `tcp` (samesaam met `net`, `hio_posix/tcp` en die twee agterkante se `tcp`): `TcpDriver`; `io_uring` se geborgde ontvangkring met buffer (insluitend `ENOBUFS`-heraanvulling) en `SEND_ZC`, asook `epoll`-gereedheidsaangedrewe send en ontvang
- `ktls` (samesaam met `hio_linux_sys/ktls`): Sleutelinstallasie via `SOL_TLS` / `TCP_ULP`; wanneer `tcp` ook geaktiveer is, implementeer `LinuxSock` `AsKtlsFd`. Ná aktivering van hierdie kenmerk rapporteer `ktls_supported` die opsporingsresultaat, en `install_ktls` installeer die send- en ontvangsleutels deur `install_ktls_stream`
- `udp` (samesaam met `net`, `hio_posix/udp` en die twee agterkante se `udp`): `UdpDriver`, massale send en ontvang, `set_ttl` / `dont_frag_ok` en die nie-blokkerende skielike-spoedpad; `io_uring` beskik boonop oor GSO/GRO-segmentasie en -aggregasie
- `uds` (samesaam geaktiveer met `net`, `hio_posix/uds` en die twee agterkante se `uds`): `UdsDriver`-implementering, `AF_UNIX`-paaie en abstrakte sokkels vir asinchrone verbinding, ontvangs en versending
- `fs` (samesaam geaktiveer met `hio_posix/fs`, `hio_linux_sys/fs` en die twee agterkante se `fs`): `LinuxFile`, `FsDriver`-lees- en -skryfoperasies op vaste punte, `O_DIRECT`, `fsync`/`fdatasync`, vooraftoekenning en gidsbestuur
- `signal` (samesaam geaktiveer met `hio_posix/signal`, `hio_linux_sys/signal` en die twee agterkante se `signal`): `SignalDriver`, `LinuxSignal`; die twee agterkante deel `sigaction`-verwerkers en wekbeskrywergleuwe
- `shm` (samesaam geaktiveer met `hio_linux_sys/shm` en die twee agterkante se `shm`): `ShmDriver` en `LinuxShm`
- `proc` (samesaam geaktiveer met `hio_linux_sys/proc` en die twee agterkante se `proc`): `ProcSpawnDriver`, `proc_spawn` en `proc_kill`
- `tty` (samesaam geaktiveer met `hio_posix/tty` en die twee agterkante se `tty`): `TtyDriver` en `PosixRawGuard`
- `watch` (samesaam geaktiveer met `hio_linux_sys/watch` en die twee agterkante se `watch`): `WatchDriver`, gidsmonitering, wag vir prosesbeëindiging, wag vir ruwe beskrywers en `LinuxMountWatch` / `LinuxMountWatchHandle`

Ten minste een van `uring` of `poll` is vereis, anders faal die Linux-teikenskompilering. Wanneer `fs` en `tcp` gelyktydens aktief is, implementeer `LinuxDriver` bykomend `SendFileDriver`: `io_uring` gebruik pyp-pool `splice`, `epoll` gebruik `sendfile`.

## Lêerindeling

Hierdie crate hou slegs die agterkantkeuse en draagbare handvatsellaag; die implementasies van beide gebeurtenissikluses is in hul onderskeie agterkant-crates.

- `src/lib.rs`: moduleorganisasie, eienskappoorte en crate-wortel publieke eksport.
- `src/tune.rs`: P/E-kerntipes en energie-doeltreffende kernlys, cgroup CPU-kwotas, lae-verbruikstatus en NUMA-lokaal binding-ontdekking.
- `src/select/mod.rs`: `LinuxBackend`-keuse, eenmalige opsporing, kontrakherleiding van `LinuxDriver` / `LinuxWake` / `LinuxPlatform` en die verskillende handele-opsommings; deklaratoriese makros soos `forward!`, `forward_pair!` en `forward_async_triple!` genereer herleidingsimplementerings per variante.
- `src/select/cache.rs`: Proseskundige `io_uring`-beskikbaarheidskas met drie toestande (onbekend, beskikbaar, onbeskikbaar); elke werkskern deel dieselfde opsporingsresultaat.
- `src/select/fut.rs`: Stuur futures direk na die agterkant sonder om 'n korutienlaag te verpak, en sodoende 'n ekstra rondte opsporing en 'n oorbellende toestandsmasjien spaar uit.
- `src/select/net.rs`: Die `UnboundSock`, `LinuxSock`, `LinuxBufPool` en `LinuxManagedBuf` / `LinuxManagedBufRaw` wat deur die twee agterkante gedeel word, asook die sleutelgebaseerde installering van `AsKtlsFd` in `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: Voer die individue driver-kontrakte oor na die huidige agterkant, `io_uring` of `epoll`.
- Topologie, klok, sein-enjin, massakatalogusskandering, prosesafleiding, gedeelde geheue, lêermonitering en kernel-TLS word deur hio_linux_sys geïmplementeer; die crate-wortel heruitvoer slegs `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch`, `LinuxMountWatch`, `LinuxMountWatchHandle` en die kTLS-koppelvlak.
- `io_uring`-voltooiingsgebaseerde implementasie (kern-ABI, ring, kansellasie, ontwekking, sokkels, buffer-ring en lêerprimitiwe) is in [hio_uring](https://docs.rs/hio_uring).
- `epoll`-bereidheidsgebaseerde implementasie is in [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: oor-draad-wek, asinkrone no-op en timeout-buffer-tergawing demo.

## Gebruik en koppelvlakke

Die volgende volledige uitvoerbare voorbeeld stem ooreen met `examples/wake_cancel.rs`:

```rust
//! Gemengde ontwekking, asinkrone nie-gebeurtenis en tyduitloop-buffer-teruggewing op 'n enkele Linux-gebeurtenissiklus.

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

  /// io_uring-lus.
  fn uring(driver: &LinuxDriver) -> &hio_uring::UringDriver {
    driver.as_uring().expect("the io_uring backend")
  }

  /// Voer die demodemonstrasie uit.
  pub fn run() -> io::Result<()> {
    // Rou nie-gebeurtenis en tyduitloopslotte bestaan slegs op die voltooiingsgebaseerde agterkant.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // Gewone stelseldraade hou nie 'n ring, dus kan dit slegs die gebeurtenistegetal verhoog.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // Asinkrone nie-gebeurtenis word deur dieselfde siklus voltooi.
    let mut nop = pin!(uring(&driver).nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // Tyduitloop hou die buffer lewend en word na verloop ongewysig teruggegee.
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

### Agterkantkeuse

- `LinuxBackend::Auto` gebruik outomatiese ontdekking as verstek: die omgewingvariabele `HIO_LINUX_BACKEND` het prioriteit, dan word `/proc/sys/kernel/io_uring_disabled` gelees, en laastens word een werklike `io_uring_setup`-verifikasie gedoen; 'n suksesvol geskep ring word direk in gebruik geneem sonder om 'n bykomende ontdekkingsring te skep.
- `HIO_LINUX_BACKEND` aanvaar `auto`, `uring`, `io_uring`, `epoll` en `poll`; ander waardes gee `InvalidInput`.
- `LinuxDriver::with_backend` kan die agterkant eksplisiet dwing; 'n agterkant wat nie gekompileer is nie, gee `Unsupported`.
- `LinuxDriver::backend` gee die daadwerklik gebruikte `IoUring` of `Epoll` terug.
- `LinuxPlatform::new_driver` is ekwivalent aan `LinuxDriver::new` en gebruik outomatiese modus.

### Basiese stuurprogram en tussenskerf-wek

- `LinuxPlatform` implementeer `Platform`, en skep via `new_driver` 'n `Rc<LinuxDriver>` gebind aan die huidige draad, asook 'n `LinuxWake` wat oor drade oorgedra kan word.
- `LinuxDriver` implementeer `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`) en verskaf `cfg`, `live_slot_cnt`, `as_uring` en `as_epoll`. Voltooiingsmetodes en luswaarnemingsmetodes (`nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res`, `setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`) behoort tot die spesifieke lus en word aangeroep nadat `UringDriver` deur `as_uring()` verkry is.
- `LinuxWake` implementeer `RemoteWake`; `wake` word deur gewone draade gebruik, en `wake_from_core` gebruik verhooglik die boodskapring vir direkte inskakeling as die roepende draad 'n driver hou en beide eindes `io_uring` is, anders val dit terug na `eventfd`.

### Topologie-onderkenning en klok

- `LinuxTopo` implementeer `Topology`, lees stelsel CPU, NUMA-knope, hiperdraad-groepe en cpuset/cgroup-beperkinge, en bied kerf-affiniteitsbinding.
- `LinuxClock` implementeer `Clock`; `mono_now_ns` retourneer 'n monotoen nanosekonde-tydstempel.
- `platform::IS_NATIVE` dui aan of die huidige bou vir die Linux-platform is.

### Universele sokkels en vaste lêertabel

Benodig `net`-eienskap geaktiveer.

- `UnboundSock` inkapsuleer die onderliggende sokkelbeskrywer wat nog nie aan 'n spesifieke gebeurtenissiklus gebind is nie (implementeer `AsRawFd` en `AsFd`, `domain` / `sock_type` toon die protokolgeslag en -tipe), en kan via `sock_adopt` na die teiken-kern oorgeplaas word.
- `LinuxSock` bestaan uit 'n `io_uring`- of `epoll`-variant en bied `raw_fd`, `domain`, `sock_type` en `detach_fd`; die `io_uring`-variant het bykomend 'n vaste lêerslots-indeks `fixed_idx`, wat outomaties die slot afteken en die beskrywer sluit by eieganse dekonstruksie.
- `LinuxBufPool`, `LinuxManagedBuf` en `LinuxManagedBufRaw` verskaf ontvangpuffers wat volgens bladsy-arena's bestuur word en maak `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt` en `mapped_byte_cnt` waarneembaar; hulle kan direk `alloc` gebruik om 'n puffer toe te ken (terugkeerwaarde `IoResult`). Wanneer `tcp` saam geaktiveer word, beskik die `io_uring`-variant boonop oor `pbuf_active`, `pbuf_inc` en `enobuf_cnt`; die drie waarnemings lewer `None` op die `epoll`-poel (klaar-agterkante beskik nie oor 'n verskafte pufferlus nie), terwyl voltooiingspoele altyd konkrete waardes lewer; die `epoll`-variant ken puffers na gelang van die behoeftes toe op grond van die kernel se byte-aanwysings.
- Beide `LinuxDriver`-agterkante implementeer `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, verstek `sock_drop`); vaste lêertabel-waarneming (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`) gee onder `epoll` nul terug.

### TCP-oordrag en kern-versleuteling

- Nadat die `tcp`-eienskap geaktiveer is, implementeer `LinuxDriver` `TcpDriver`, wat `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (ondersteun TFO-verbinding), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` en `tcp_shutdown` dek.
- Wanneer `tcp` en `ktls` tegelyk geaktiveer word, word `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*`-konstantes en die `TlsCryptoInfo`-struktuurreeks uitgevoer. `LinuxSock` se `AsKtlsFd`-implementering rapporteer die gekashe resultate van `probe_kernel_tls` deur `ktls_supported`, en `install_ktls` spuit send- en ontvangsleutels in nadat `install_ktls_stream` nie-stroomgebaseerde handvatsels verwerp het.

### UDP-batchedeling en segment-aggregasie

Benodig `udp`-eienskap geaktiveer.

- `LinuxDriver` implementeer `UdpDriver`, insluitende sinchroniese konfigurasie (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`), asinkrone enkel- en batchontvangs en -aflewering (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) en vinnige nie-blokkerende paaie (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Die boonste limiet vir 'n enkele batch word deur die batchkapasiteit bepaal. Die boonste nuttige lading per GSO-pakket konvergeer volgens die protokolfamilie na 65507 grepe vir IPv4 / 65487 grepe vir oorspronklike IPv6 (as die `gso_max_seg`-ondersoek misluk of afgegradeer word, word 1 teruggegee); wanneer die kernel `UDP_SEGMENT` nie ondersteun nie of 'n oorskrydingsfout lewer, word data outomaties verdeel of na die `sendmmsg`-pad oorgeskakel vir aflewering.

### Unix-gebiedsokkels

Benodig `uds`-eienskap geaktiveer.

- `LinuxDriver` implementeer `UdsDriver`, wat `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` en `uds_shutdown` verskaf, en ondersteun paadjie- en abstrakte naamruimte-sokkels.

### Lêeroperasies en nul-kopie-stuur

- Met die `fs`-funksie aktief word `LinuxFile` (met `raw_fd` en `AsRawFd`) geëksporteer; `LinuxDriver` implementeer `FsDriver`, `Cap::direct_io` is waar, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (onder `io_uring`: `SyncMode::Data` en `SyncMode::Barrier` gebruik `IORING_FSYNC_DATASYNC`, onder `epoll`: die ooreenstemmende `fdatasync`; `SyncMode::Full` gebruik `fsync`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, verstek `file_drop`, asook `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Wanneer `fs` en `tcp` gelyktydens aktief is, implementeer `LinuxDriver` `SendFileDriver::send_file_raw`: `io_uring` kas in-kern paar-pyppe en gebruik `splice` om lêerintervalle asinkroon na stroomsokkels te verskuif; `epoll` gebruik `sendfile(2)` vir dieselfde nul-kopie stuur.
- `io_uring` ondersteun vaste buffers: `register_buf_li` registreer `IORING_REGISTER_BUFFERS` met 'n `IoSliceRaw`-lys, `file_read_fixed_at` en `file_write_fixed_at` gebruik die slotsindeks vir `READ_FIXED` / `WRITE_FIXED`, wat die bladselk-oorhead per oordrag voorkom; `unregister_buf_li` teken af, en by driver-dekonstruksie word dit outomaties afgeteken voordat die ring gesluit word.
- `register_buf_li` is 'n `unsafe`-metode: tydens registrasie moet buffer-addrasse en lengtes geldig bly, hulle kan nie vrygestel of hertoeken word nie. Die `epoll`-agterkant het geen vaste buffertabel nie; registrasie gee `Unsupported` terug, afteken is 'n leëoperasie.

### Nie-Linux kruis-bou

Onder nie-Linux-teikens word nie drivers, net- en lêertipes geëksporteer nie; die crate-hoofstuk is leeg, wat seker maak dat die bo-afwerkruimte op macOS, Windows en ander omgewings kruisplattvormkompilering en kontroles kan voltooi.

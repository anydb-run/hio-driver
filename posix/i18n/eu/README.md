# hio_posix

hio exekutatzailearen POSIX oinarri orokorra; Linux eta macOS atzeko epeek partekatzen dituzten Unix gaitasun arrunten bilduma: sistema deien berrirrikuslea, soketa helbideak eta aukerak, Unix domeinuaren sokoetak, fitxategi-sistemaren deiak eta seinale mapaketa. Linux-eko topologia detekzioa, seinale motorra, partekatutako direktorio eskaneaketa, prozesu jaiotza eta fitxategi entzunak [hio_linux_sys](https://docs.rs/hio_linux_sys)-ek ematen ditu; partekatutako memoriaren mapaketa eta haur-prozesuen ingurune-enkodieraren portagarri zatia hemen mantentzen da; blokeatutako fitxategi-ontzia eta fitxategi kontratu orokorra [hio_fsblock](https://docs.rs/hio_fsblock)-ek ematen du.

Bi sistema atzeko epen prestutasun-zikloak desberdinak dira, baina oinarrizko sistema deiek ia berdinak dira. Kode hau leku batean jartzean, atzeko epe bakoitzak bere osagai-mekanismoa soilik mantentzen du, eta nukleoko egokitzapen desberdintasunak `cfg` adarretan zentralizatuta adierazten dira.

## Ezaugarri nagusiak

- Soketa helbideak behin bakarrik enkodatu: `SockAddrBuf` Linux-eko finko luzerako helbideak eta Darwin-eko `sin_len` aurrarria aldi berean eusten die, eta bind, connect, accept eta izen-bilatzeak buffer berean partekatzen dute.
- Unix domeinu-socketen bikoizketak ezabatzea: `SockAddrUn`, `bind_fd` eta `reclaim_stale`-ek fitxategi-bideak, Linux-eko izendapen-espazio abstraktuak eta hondar-socketen detekzioa modu bateratuan tratatzen dituzte.
- Seinale mapaketa batzea: POSIX seinale zenbakiak eta `SignalKind` bihurketa bakarrik mantentzen da. Linux-eko `sigaction` kudeatzailea, pizte-deskribadun slotak eta prozesu-leroko erregistroa hio_linux_sys-ek darama; macOS-eko `kqueue`-k bere instalazio eta pasatze mekanismoa mantentzen du.
- Portagarri partekatutako memoria: `PosixShm`-k `MAP_SHARED` mapaketa, atzeko objektuaren luzera egiaztapena, deskribadun biltzea eta askatzea bateratzen ditu; sortze modua atzeko epe bakoitzak ematen du oraindik.
- Haur-prozesu oinarria: `encode_env_pair` / `build_envp` fork edo `posix_spawn` aurretik ingurune-enkodieroa burutzen du, eta `proc_kill`-k seinale estandarrak bat-batean bidaltzen du.
- Hanka ahulen erregistroa: `AuxList`-ek [hio_slab](https://docs.rs/hio_slab) liburutegiko `WeakHookList` erabiltzen du hanka ahulak gordetzeko; ziklo bakoitzean bizirik dauden hankak `Rc`-ra mailaka igotzen dira eta deitzaileari ematen zaizkio; itzulketak mailegua amaitu ondoren exekutatzen dira eta ziklo errekursiboak onartzen dituzte; hil dagoen hankak bera bera garbitzean kendu egiten dira.

## Ezaugarri kontrol-mekua

- Lehenetsitako ezaugarri hutsak: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec` eta `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, socket-aukera numerikoak, `configure_fd`, `apply_sock_cfg` eta `iov_dst`; `net_ext`-ek bizitasuna, linger-a, zabalpena, TTL-a, multicast-a, `sock_fionread`, bilduma-mugak eta datu laguntzaileak eskaintzen ditu
- `tcp` (`net` ere aktibatzen du): `connect_in_progress` / `take_sock_error` (`uds`-ekin partekatuta)
- `udp` (`net` ere aktibatzen du): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; Linux-ek, gainera, `UdpAux`, `set_gro` eta `GSO_OFF` / `GSO_STUCK` egoerak ditu
- `uds` (`net` ere aktibatzen du): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `uds_pass`-eko `CmsgPassBuf` (`MAX_PASS_FD` muga `hio_trait` kontratuan definituta dago) eta `SCM_RIGHTS` kontrol-mezuen kodetze-deskodetzea eta baliozkotzea laguntzeko funtzioak; `extract_pass_fd_into`-k deitzailearen deskriptore-zerrendari zuzenean gehitzen die, behin-behineko `Vec` bat erabili gabe
- `fs`: POSIX-eko irekiera / sinkronizazio / aurre-eskudurutza / gomendio / tarteko blokeo / esteka-laguntza
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Unix ez diren helburuen batek ez du modulurik konpilatzen, baina crate-ak normaldu eraikitzen jarraitzen du, osasun-espazio osoaren ebaketa egiteko erraz.

## Fitxategi antolaketa

- `src/lib.rs`: modular erakustapena eta ezaugarri kontrol-mekua.
- `src/err.rs`: akatsak harrapatzea, seinale etendurako berrirrikuslea eta baliogabeko argudiak eraikitzea.
- `src/aux.rs`: laguntza-osagai gailu erregistroa `AuxList` (oinarrizkoa `hio_slab::WeakHookList` delarik) eta pizte zerrendaren berreskuratzea.
- `src/guard.rs`: zuhurtzako deskribadun laguntzak `check_raw_fd` eta `set_cloexec`.
- `src/net.rs`: socket-helbideak, izen-bilaketak, aukera numerikoak, konfigurazioaren aplikazioa eta bidalketa-jasotze tamainen mailak.
- `src/net_ext.rs`: bizitasuna, linger-a, zabalpena, TTL-a, multicast-a, `sock_fionread`, bilduma-mugak eta datu laguntzaileen deskodetzea.
- `src/udp.rs`: Linux-eko datagramen GSO/GRO detekzio-egoerak, `UdpAux` eta `set_gro`.
- `src/uds.rs`: Unix domeinuaren soketa helbideak, irekitzea, lotzea eta gerora fitxategien berreskuratzea.
- `src/uds_pass.rs`: `SCM_RIGHTS` deskriptore-transferentzia, `CmsgPassBuf` kontrol-buferra, baliozkotzea eta kontrol-mezuen kodetze-deskodetzea laguntzeko funtzioak.
- `src/fs.rs`: POSIX fitxategi eta direktorioen sistema deien laguntza.
- `src/signal.rs`: POSIX seinale zenbakiak eta seinale motak mapaketa, atzeko epe guztiek eta hio_linux_sys-ek partekatzeko.
- `src/shm.rs`: `MAP_SHARED` mapaketa eta partekatutako memoriaren deskribadun biltzea.
- `src/proc.rs`: haur-prozesuen ingurune-enkodieraketa eta seinale bidaltzea.
- `src/tty.rs`: terminalaren informazio-bilaketak eta modu esperimentalaren zaintza.

## Erabilerak eta interfazeak

Hona hemen adibidea, `net` ezaugarria gaituta behar da:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // IPv4 eta IPv6 helbideak behin bakarrik enkodatu, bind, connect eta accept buffer berean partekatzen dute.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Sistema deia seinale batez etendutakoan berrirrikusi; beste akatsak zuzenean itzuli.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Itxitutako deskribadunak baztertu, -1 nukleora pasatu ez dadin.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Soketa helbideak

`SockAddrBuf`-ek Linux-eko luzera finkoko helbideak eta Darwin-eko `sin_len` prefikoa batera onartzen ditu; `from_addr`, `as_ptr`, `addr_len` eta `to_addr` funtzioek bind, connect, accept eta izen-bilaketak estaltzen dituzte. Helbideen biltegiratzea beharren arabera hasieratzen da: `from_addr`-ek aldaketa aktiboa bakarrik idazten du, `to_addr`-ek luzeraren arabera soilik idatzitako prefijoa irakurtzen du, eta bidalketa-bideak ez du biltegiratzearen bukaera garbitzen.

### Socketen doikuntza

`net` modulak helbideen kodetzea eta aukera numerikoen funtzio oinarriak eskaintzen ditu; `net_ext`-ek, haien gainean, bizitasuna, linger-a, zabalpena, TTL-a, IPv4 multicast-a, `sock_fionread` eta `sock_peer` implementatzen ditu. `apply_sock_cfg`-k `SockCfg` deskriptore batean aplikatzen du; `connect_in_progress` eta `take_sock_error` konexio asinkronoak kudeatzen dituzte; `udp` aktibatzean `set_sock_tos` / `set_sock_ttl` ere eskuragarri daude, helbide-familia arabera IPv4ko edo IPv6ko atalak idaztiz.

### Datagramen deskarga

`UdpAux`-ek Linux-eko datagrama-socket bakoitzaren `UDP_SEGMENT` detekzio-egoera cachean gordetzen du: `GSO_OFF`-ek adierazten du nukleoak uko egin ziotela edo desgaituta dagoela; `GSO_STUCK`-ek adierazten du berreskuratze neutroak huts egin duela, nukleoak hemendik detekzio-segmentuaren luzeraren arabera banatuko duela; bi egoerak desgaitutatzat hartzen dira, eta `gso_max_seg`-k, hurrenez hurren, 1 eta `GSO_PROBE_SEG` itzultzen ditu. `set_gro`-k jasotzealdeko batuketa aktibatzen edo desaktibatzen du; nukleoak aukera hori ez badu inplementatzen, jatorrizko portaera mantentzen da.

### Sistema deien berrirrikuslea

`retry_eintr`-k `EINTR` itzulten denean itzula berriz exekutatzen du; `retry_eintr_size`-k `isize` itzultzen duten sistema deiek kudeatzen dituzte; beste akatsak berehala `IoError` moduan itzultzen dira, eta `interrupted` eta `would_block` berrirrikuslea prestutasunetik bereizteko erabiltzen dira.

### Deskribadun laguntzak

`check_raw_fd`-k nukleora emate aurretik itxitutako deskribadunak baztertzen ditu; `set_cloexec`-k deskribadunak ixtean askatuko den moduan markatzen du.

### Deskriptoreen transferentzia

`uds_pass` modulak `SCM_RIGHTS` deskriptore-transferentzia kapsulatzen du: `CmsgPassBuf`-ek hitz-alineaturiko kontrol-buferra eskaintzen du; mezu bakar batek kontratuan definitutako `MAX_PASS_FD` deskriptore gehienez har ditzake. `validate_send_pass` eta `validate_recv_pass`-ek sistema-deialdia hasi aurretik kargaren luzera, kudeatzaileen zerrenda eta jasotzeko edukiera baliozkotzen dituzte; `fill_pass_cmsg`-k `SCM_RIGHTS` meza `CmsgPassBuf`-era idazten du, bigarren mugako egiaztapenik gabe; `extract_pass_fd_li`-k deskriptoreak ateratzen ditu eta Linux ez diren plataformetan `FD_CLOEXEC` markatzen du; `MSG_CTRUNC` etenpena edo bertan behera uzte asinkronoa (`close_pass_fd_li`) gertatzen denean, instalatutako deskriptoreak O(1) espazioan eta metaketa-alean inbertsiorik gabe ixten dira.

### Gailu ahul erregistroa

`AuxList`-ek `Weak<dyn AuxDrain>` erabiltzen du drainatzeko zuzenkizunak erregistratzeko; `register` sartzen du; `take_live` bizirik-izateko zuzenkizuna igotzen du; `give_back` itzultzen du; `reclaim_idle` kapasitàren arabera hil elementuak moztu; `has_idle_capacity` gertaera-zikloak drainatzeko beharra erabakitzeko balio du; `wake_li` mailegua amaitu ondoren atzeldun-deialdia exekutatzen du.

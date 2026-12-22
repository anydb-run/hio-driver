# hio_posix

Basa hevpar a POSIX-a hio runtime, hêzên Unix ên asayî yên di navbera backendên Linux û macOS de hevpar de li vir tên berhevkirin: dubarekirina bîlêkerên sîstemê, adres û hilbijartinên soketê, soketên qada Unix, bîlêkerên sîstema pelan û nêzîkbûna sînyalan. Anîna topolojiya tenê ya Linux, motorê sînyalan, skannkirina berhemî ya pelikan, çêkirina per-procês û lûtandina pelan ji [hio_linux_sys](https://docs.rs/hio_linux_sys) tên peydakirin; beşa veguherbar a nêzîkbûna bîra hevpar û kodkirina hawîra per-procês li vir tên bimandin; koma pelan a asteng û peymana pelan a gehankî ji [hio_fsblock](https://docs.rs/hio_fsblock) tên peydakirin.

Xelekên amadebûnê yên du backendên sîstemê cuda ne, lê bîlêkerên sîstemê yên binîn hema heman in. Ev kod li yek cih tên danîn, backend tenê mekanîzma temamkirina xwe ya taybet dihêlin, cudaîya guncandina kernekê bi serşoya `cfg` bi navendî tê xuyakirin.

## Taybetmendiyên bingehîn

- Yek car kodkirina adresa soketê: `SockAddrBuf` hem adresa dirêjî-sabit a Linux û hem pêşgirta `sin_len` a Darwin piştgirî dike, bind, connect, accept û pirsên navê bi hev re tên bikaranîn.
- Duterîna kopyayên dubare yên soketa domaina Unixê: `SockAddrUn`, `bind_fd`, `reclaim_stale` rêya pelan, navbera abstrak a Linuxê û tespîtkirina soketên mayî bi awayekî yekgirtî rêve dibin.
- Yekkirina nêzîkbûna sînyalan: Veguherandina hejmara sînyalên POSIX bo `SignalKind` tenê yek car tê parastin. Destnîşankerê `sigaction` a Linux, cihê nîşandewerên jiyandinê û qeyda asta procêsê ji hio_linux_sys tên bar kirin; `kqueue` ya macOS mekanîzma sazkirin û veguhastina xwe dihêlê.
- Bîra hevpar a veguherbar: `PosixShm` nêzîkbûna `MAP_SHARED`, sînîfkirina dirêjîya objektê paşerojî, girtin û berdana nîşandeweran bi yekgirtî dike, awayê çêkirinê hîn jî ji hêla her backend ve tên peydakirin.
- Basa per-procêsê: `encode_env_pair` / `build_envp` kodkirina hawîrê berî fork an `posix_spawn` temam dike, `proc_kill` sînyalên standart bi yekgirtî dihîne.
- Rejîstera hookên lawaz: `AuxList` bi `WeakHookList` a [hio_slab](https://docs.rs/hio_slab) hookên lawaz dihewîne; di her dorê de hookên sax hildibin û wekî `Rc` didin aliyê bangker; callback piştî bidawîbûna deynkirinê tê xebitandin û dikare vegerêje çerxê, hookên mirî jî di heman valakirinê de tên jêbirin.

## Deryanên taybetmendiyê

- Taybetmendiyên bingehîn ên vala: `retry_eintr`, `retry_eintr_size`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`, `MAX_IOV_CNT`
- `net`: `SockAddrBuf`, `sock_name`, vebijarkên soketê yên hejmarî, `configure_fd`, `apply_sock_cfg`, `iov_dst`; di `net_ext` de parastina zindîbûnê, linger, berdan, TTL, grûpebêjî, `sock_fionread`, sînorê batchê û alîkariyên daneyên alîgir
- `tcp` (bi vekirina `net` re): `connect_in_progress` / `take_sock_error` (bi `uds` re tê parvekirin)
- `udp` (bi vekirina `net` re): `enable_dgram_ecn`, `is_dont_frag`, `set_sock_tos` / `set_sock_ttl`; di Linuxê de herwiha `UdpAux`, `set_gro` û rewşên `GSO_OFF` / `GSO_STUCK` hene
- `uds` (bi vekirina `net` re): `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`, `connect_in_progress` / `take_sock_error`, `CmsgPassBuf` a `uds_pass` (sînorê `MAX_PASS_FD` di peymana `hio_trait` de hatiye pênasekirin) û alîkariyên kodkirin/vekodkirin û piştrastkirina peyamên kontrolê yên `SCM_RIGHTS`; `extract_pass_fd_into` rasterast li lîsteya desenderên aliyê bangker zêde dike û tu `Vec`-eke demkî naxwaze
- `fs`: alîkariyên POSIX ji bo vekirin / hevdemkirin / pêşvekirin / pêşniyarkirin / kilîdkirina navberê / girêdan
- `signal`: `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`
- `shm`: `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`
- `proc`: `encode_env_pair`, `build_envp`, `proc_kill`
- `tty`: `PosixRawGuard`, `tty_info`, `tty_set_raw`

Armanca ne-Unix tu modûlê nakompîl dike, crate hîn jî bi asayî tên çêkirin, ji bo kontrolkirina parçeyî ya tevahî qeraxa karê hêsan e.

## Ralçandina pelan

- `src/lib.rs`: Rêzkirina modûlan û deryanên taybetmendiyê.
- `src/err.rs`: Girtina xelean, dubarekirina qutbûna sînyalê û çêkirina argumentên ne-destûr.
- `src/aux.rs`: Qeyda lêzgînên temamkirina alîkar `AuxList` (binyat `hio_slab::WeakHookList`) û vegerandina lîsteya jiyandinê.
- `src/guard.rs`: Alîkarîyên nîşandewerên xeterîn `check_raw_fd` û `set_cloexec`.
- `src/net.rs`: navnîşanên soketê, lêgerîna navan, vebijarkên hejmarî, sepandina mîhengê û dabeşkirina pîvanên şandin û wergirtinê.
- `src/net_ext.rs`: parastina zindîbûnê, linger, berdan, TTL, grûpebêjî, `sock_fionread`, sînorê batchê û vekodkirina daneyên alîgir.
- `src/udp.rs`: rewşa tespîtkirina GSO/GRO ya datagramên Linuxê, `UdpAux` û `set_gro`.
- `src/uds.rs`: Adresên soketên qada Unix, vebûn, girêdan û vegerandina pelên mayî.
- `src/uds_pass.rs`: veguhastina desenderan bi `SCM_RIGHTS`, tampona kontrolê ya `CmsgPassBuf`, piştrastkirin û alîkariyên kodkirin/vekodkirina peyamên kontrolê.
- `src/fs.rs`: Alîkarîyên bîlêkerên sîstemê yên pel û pelikên POSIX.
- `src/signal.rs`: Nêzîkbûna hejmara sînyalên POSIX bi cureya sînyalan, ji bo bikaranîna hevpar a her backend û hio_linux_sys.
- `src/shm.rs`: Nêzîkbûna `MAP_SHARED` û girtina nîşandewerên bîra hevpar.
- `src/proc.rs`: Kodkirina hawîra per-procêsê û hînandina sînyalan.
- `src/tty.rs`: lêgerîna agahiyên terminalê û parastina moda raw.

## Bikaranîn û rûyê

Nerînên jêrîn hewceya vekirina taybetmendîya `net` e:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Yek car kodkirina adresa IPv4 û IPv6, bind, connect, accept heman bufferê bi hev re bikar tînin.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Dema bîlêkerê sîstemê ji aliyê sînyal ve tê qutkirin, dubare dike; xeleanên din wekî heman vedigerin.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Nîşandewerên girtî neqabûl dike, da ku -1 neyê dayîna kernekê.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Adresa soketê

`SockAddrBuf` hem navnîşanên bi dirêjahiya sabît ên Linuxê û hem jî pêşeya `sin_len` a Darwinê dihewîne; `from_addr`, `as_ptr`, `addr_len` û `to_addr` bind, connect, accept û lêgerîna navan digirin. Depokirina navnîşanê li gorî pêdiviyê tê destpêkirin: `from_addr` tenê guhertoya çalak dinivîse, `to_addr` li gorî dirêjahiyê tenê pêşeya nivîsandî dixwîne, û di rêya şandinê de beşa paşîn a depoyê êdî nayê valakirin.

### Rêkxistina soketan

Modula `net` fonksiyonên bingehîn ji bo kodkirina navnîşan û vebijarkên hejmarî peyda dike; `net_ext` li ser wan parastina zindîbûnê, linger, berdan, TTL, grûpebêjiya IPv4, `sock_fionread` û `sock_peer` pêk tîne. `apply_sock_cfg` `SockCfg` li ser desenderê dike, `connect_in_progress` û `take_sock_error` avakirina girêdanê ya asînkron rêve dibin; piştî vekirina `udp`, `set_sock_tos` / `set_sock_ttl` jî hene û li gorî malbata navnîşanê qadên IPv4 an IPv6 dinivîsin.

### Barkirina derveyî ya datagraman

`UdpAux` rewşa tespîtkirina `UDP_SEGMENT` a her soketeke datagrama Linuxê di bîra xwe de diparêze: `GSO_OFF` tê wê wateyê ku kernelê red kir an ew girtî ye; `GSO_STUCK` tê wê wateyê ku vegerandina bêalî bi ser neket û kernelê ji wê demê ve li gorî dirêjahiya segmenta tespîtkirî parçe dike. Her du rewş jî wekî neçalak tên hesibandin, û `gso_max_seg` bi rêzê 1 û `GSO_PROBE_SEG` vedigerîne. `set_gro` yekkirina aliyê wergirtinê vedike an digire; dema kernelê ev vebijark pêk nîne, tevgera berê tê parastin.

### Dubarekirina bîlêkerên sîstemê

`retry_eintr` dema `EINTR` vedigere, klozûrê dubare dike; `retry_eintr_size` bîlêkerên sîstemê yên ku `isize` vedigerin dike; xeleanên din bi serê xwe bi `IoError` vedigerin, `interrupted` û `would_block` ji bo cudakirina dubarekirin û amadebûnê tên bikaranîn.

### Alîkarîyên nîşandewerê

`check_raw_fd` berî dayîna kernekê nîşandewerên girtî neqabûl dike, `set_cloexec` nîşandewerê wekî "girtin-dem-çalak" nîşan dike.

### Veguhastina desenderan

Modula `uds_pass` veguhastina desenderan bi `SCM_RIGHTS` vedihewîne: `CmsgPassBuf` tampona kontrolê ya bi hevrêziya peyvê peyda dike û her peyamek dikare herî zêde `MAX_PASS_FD` desenderên di peymanê de hilgire. `validate_send_pass` û `validate_recv_pass` berî ketina nav gaziyên sistemê dirêjahiya barê, lîsteya handleyan û kapasîteya wergirtinê kontrol dikin; `fill_pass_cmsg` peyama `SCM_RIGHTS` di `CmsgPassBuf` de dinivîse û êdî kontrola duyemîn a sînoran nake, `extract_pass_fd_li` desenderan derdixe û li platformên ne-Linux `FD_CLOEXEC` nîşan dike. Dema `MSG_CTRUNC` an jî betalbûna asînkron (`close_pass_fd_li`) çêdibe, desenderên sazkirî bi cihê O(1) û bêyî veqetandina heapê tên girtin.

### Qeyda lêzgîn-dest

`AuxList` bi `Weak<dyn AuxDrain>` hookên valakirinê tomar dike; `register` wan lê zêde dike, `take_live` hookên saxmayî bilind dike, `give_back` wan vedigerîne, `reclaim_idle` li gorî kapasîteyê hêmanên mirî kêm dike, `has_idle_capacity` dihêle çerxa bûyeran diyar bike ka valakirin pêwîst e an na, û `wake_li` piştî bidawîbûna deynkirinê fonksiyona paşvevedanê dimeşîne.

# hio_reactor

Motori i soketeve i përbashkët midis backend-eve të gatishmjes së hio, i ripërdorur nga Linux `epoll` dhe macOS `kqueue`: keshi gatishmjeje për bërthamë të vetme, tavolinë gatishmjeje me gjenerata, të gjitha operacionet për rrjedhje / datagrame / domen Unix, si dhe hook-et kthimi të rezervuarit të buferëve të menaxhuar.

Logjika e pritjes së gatishmjes, përsëritja `EAGAIN`, dekodi i metadatenë në masë dhe huaxhirrja e buferëve është plotësisht e njëjtë për dy backend-et; dallimet janë vetëm thirrjet e regjistrimit dhe disa konstante politike. Pas qendrimit të motorit në një vend, backend-et mbajnë vetëm cinkun e ngjarjeve, tipet e duajave publike dhe thirrjet e sistemit të platformës.

## Veçori kryesore

- Keshi gatishmjeje për bërthamë të vetme: çdo soket ka të integruara bit-et e gatishmjes së keshuar dhe mungjësën; rruga e nxehtë lexon drejtpërdrejt duajën, pa huaxhirrur driverin dhe pa kontrolluar tabelën; cinku mban vetëm slotet e dobëta që rikthejnë ngjarjet e bërthamës në duaje.
- Tavolinë gatishmjeje me gjenerata të ndaruara: slotet ndahen sipas `READY_PER_SEG`, gjenerata rritet dhe rrotullohet, duke shmangur që ngjarjet e vjetra të godasin slotet e ripërdorura; segmentet e lira në fund presen në raundin e rikuperimit, segmentet bosh në mes ripërdoren në vend dhe cinku aktiv nuk zgjohet nga caktuesi i rikuperimit.
- Monotonizim statik: `ReactorHost` përshkruan vetëm regjistrimin, parashikimin e gatishmjes së shkrimit, hook-et e rikuperimit dhe politikat e platformës; tipe të përbashkëta si `Sock<H>`, `SockReadyTable` monotonohen në kohën e kompilimit për çdo backend, pa shpërndarje dinamike.
- Zbatim i unifikuar i protokolleve: rrjedhja, datagramet, domeni Unix, opsionet e zgjeruara dhe transmetimi i deskriptorëve me `SCM_RIGHTS` shkruhen vetëm një herë; backend-et duhet vetëm të referojnë makrat `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`; transmetimi i kontratës gjenerohet në kohën e kompilimit.
- Kohesioni i dallimeve të platformës: gatishmja e shkrimit sipas kërkesës në Linux, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC`, si dhe filtrat e dyfishtë rezident në Darwin, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev`, konvergohen në konstantet e `ReactorHost` dhe hook-et `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` shpall vetëm kufirin për thirrje të vetme dhe një thirrje të vetme bërthame.
- Buferët e menaxhuar mbeten në bërthamën e tyre: rezervuari regjistron vetëm hook-et e dobëta të rikuperimit (`hio_slab::WeakHookList`); bllokat e vërteta mbeten pronë e rezervuarit dhe rikupërohen në bërthamën që i krijoi; lidhjet bosh nuk zënë buferë leximi.
- Datagramet e lidhura: `udp_send_connected` / `try_send_connected` lënë anash adresën e destinacionit, shkojnë drejt te `send`, duke shmangur `EISCONN` në soketet e lidhura.
- Keshi i palës tjetër: adoptimi dhe `udp_connect` regjistrojnë palën tjetër të soketeve të datagramave të lidhura; gjatë dërgimit përdoret për të verifikuar adresën e destinacionit, pa thirrur më `getpeername` në çdo thirrje; në dështim lidhjeje ripërzgjidhet bërthama dhe keshi reflekton vetëm gjendjen reale.
- Koordina e optimizimeve të datagramave: `SockReady` ruaj gjendjen e sondimit GSO për `UdpAux` Linux; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` dhe `dont_frag_ok` kalojnë te `hio_posix::udp` dhe `hio_posix::net`; dy backend-et arrijnë në përfundim të njëjtë për të njëjtin soket.
- Rruga e shpejtë e leximit speculativ: pranimi i menaxhuar provon fillimisht leximin dhe pastaj ndalon kur gatishmja e leximit të bërthamës në kesh është ende e vlefshme; të dhënat e mbetura pas mbushjes së dritares së plotë nuk kërkojnë ngjarjen e radhës të bërthamës; ndryshimet e refuzuara të interesit raportojnë së pari gabimin.

## Portave të karakteristikeve

- Bosh domësisht: `ReactorInner` (gjendje bosh kur nuk përmban pjesën e rrjetit)
- `net` (aktivizon edhe `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, tavolina e gatishmjes, transmetimi i rrjedhjes dhe opsionet e zgjeruara
- `tcp` (aktivizon edhe `net`, `hio_posix/tcp`, `hio_posix/fs`): lidhja/monitorimi/lidhja TCP, pranimi i menaxhuar, transmetimi i shpërndarë, `StreamVecHost` dhe korniza e dërgimit të failes `send_file_range`
- `udp` (aktivizon edhe `net`, `hio_posix/udp`): transmetimi i datagramave, dritaret në masë, ECN, GSO (Linux; në macOS është operacion bosh ekuivalent), `UdpBatchHost`
- `uds` (aktivizon edhe `net`, `hio_posix/uds`): lidhja/lidhja/monitorimi i domenit Unix dhe transmetimi i deskriptorëve `SCM_RIGHTS`

Synet jo-Unix nuk kompiloton asnjë modul, por crate ndërtohet normalisht, duke e bërë të mundur kontrollin e feteve në të gjithë hapësirën e punës.

## Vendosja e faileve

- `src/lib.rs`: organizimi i moduleve dhe portave të platformës.
- `src/host.rs`: kontrata e `ReactorHost` dhe gjendja e përbashkët e `ReactorInner`.
- `src/ready.rs`: keshi i `SockReady` (përfshin gjendjen e sondimit GSO Linux dhe keshin e palës tjetër të datagramave), dekodi i `ReadyEvent` dhe tavolina me gjenerata `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, hapja/adoptimi/mbyllja e soketeve, pritja e gatishmjes dhe rezervuari i buferëve të menaxhuar, akses në keshin e palës tjetër.
- `src/op.rs`: cinku i përbashkët i përsëritjes së gatishmjes për të gjitha operacionet e soketeve (biti i gatishmjes → thirrje sistemi → përsëritje `EINTR` / ndalim `EAGAIN`).
- `src/send_file.rs`: hook-et e `SendFileHost` dhe `send_file_range`; verifikimi i intervalit të failes, çelës i bitit të shkrueshmërisë, akumulimi i transmetimeve të shkurtra, vendosja e fundit të failes dhe klasifikimi i gabimeve mblidhen të gjitha këtu.
- `src/tcp.rs`: operacionet e rrjedhjes dhe hook-et e dërgimit të shpërndarë `StreamVecHost`.
- `src/udp.rs`: tavolina në masë e datagramave, dekodi i ECN, dritaret e GSO, dërgimi i lidhur dhe hook-et `UdpBatchHost`.
- `src/uds.rs`: operacionet e rrjedhjes së domenit Unix.
- `src/net_ext.rs`: opsionet e zgjeruara të soketeve, vështrimi jo-konsumues dhe datagramet e shpërndara.
- `src/uds_pass.rs`: transmetimi i deskriptorëve `SCM_RIGHTS`.
- `tests/unit/ready.rs`: teste unitare për keshin e gatishmjes dhe tavolinën e gjeneratave të slotave; `tests/ready.rs`, `tests/udp.rs` dhe `tests/tcp_vec.rs` mbulojnë shtegjet publike.

## Përdorimi dhe interfaqet

Shembujt e mëposhtëm kërkojnë aktivizimin e karakteristikes `net`:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Hap një soket që ende nuk i përket ndonjë cikli; mund të transferohet ndër-fije te bërthama destinacion dhe pastaj të mirrohet.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Traktet e soketëve

`UnboundSock` përfaqëson një deskriptor ende i panregjistruar, i cili mund të transferohet ndër-fije; `sock_adopt` e mirron te bërthama destinacion, `sock_from_std_tcp` dhe `sock_from_std_udp` marrin në dorë traktet e bibliotekës standarde. `Sock<H>` i përket vetëm një bërthame, `ready` kthen kashën e integruar të gatishmërisë, `belongs_to` verifikon nënshtrimin.

### Tabela e gatishmërisë

`SockReadyTable` ruan traktet duke përdorur vende segmente dhe koda, `ReadyKey` enkodon çelësin e ngjarjeve të bërthamës; `SockReady` kashëzon bitet e gatishmërisë për lexim/shkrim, EOF dhe gabime, rruga e nxehtë lexon traktin direkt pa iu kthyer drejtuesit.

### Dërgim skedar

Duhet të aktivizohet veçoria `tcp`. `send_file_range` dërgon një interval skedar në një soket të rrjedhës, një thirrje bërthame për secilën bllok, barrja nuk kalon në hapësirën e përdoruesit:

- Verifikimi i nënshtrimit të traktit dhe i mbylljes vjen para çdo pritjeje: kur trakti nuk i përket këtij cikli ose deskriptori është tashmë i mbyllur, raportohet gabim direkt.
- Përfitohen vetëm soketa të rrjedhës, traktet datagramore kthejnë `InvalidInput`.
- Gjatësia zero kthen `Ok(0)` para presjes: `sendfile` e interpreton gjatësinë zero si dërgim te fundi i skedarit, nuk mund ti dorëzohet bërthamës, prandaj edhe kur zhvendosja është jashtë intervalit por gjatësia është zero, nuk raportohet gabim.
- Gjatësia preset sipas intervalit mbetur të paraqitjes së zhvendosjes me shenjë të bërthamës, kur zhvendosja e tejkalon atë interval raportohet gabim, presja te zero gjithashtu kthen `Ok(0)`.
- Çdo raund më parë konton bitin e shkruajshmërisë në kashë, vetëm kur nuk është i gatishëm pret për gatishmëri shkrimi, zgjimimet e rreme nuk sjellin një thirrje bërthame të dështuar paraprakisht.
- Çdo bllok llogaritet nga `off + dërguar`, gjatësia nuk e tejkalon `SendFileHost::TRANSFER_MAX`; çdo raund pas pritjes riparoen deskriptorin e destinacionit, traktet e mbyllura nuk i dorëzojnë bërthamës deskriptorin e vjetër.
- Së pari akumulohet avanci i hapit të tashëm dhe pastaj kontohet fundi i skedarit: kur thirrja arritet por nuk avancet, përfundohet sipas sasisë së dërguar.
- `EINTR` ripërsëdrit direkt, `WouldBlock` pastron bitin e shkruajshmërisë dhe pezullon deri në raundin tjetër, gabimet e tjera ngriten lart.
- Backendi ofron vetëm `SendFileHost::TRANSFER_MAX` dhe `send_file_step`: e para është kufiri për bllok, e dyta kthen rezultatin e thirrjes së bërthamës dhe numrin e byte-t të avancuar, ndërprerjet e sinjaleve raportohen ashtu siç janë, klasifikimi unifikohet nga korniza.

### Ndarja e backendit

`ReactorHost` përshkruan vetëm regjistrimin, armatimin e gatishmërisë për shkrim, harkat e rikuperimit dhe politikën e platformës; `ReactorInner` ruan gjendjen e përbashkët dhe harkat e dobët të rikuperimit. Pas implementimit të `ReactorHost` nga çdo backend, operacionet e rrjedhës, datagramore dhe të domain-it Unix gjenerohen monomorfikisht nga kjo krija.

`tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` gjenerojnë implementimet e rirugimit të `*Driver`, backendi ruan vetëm traktet e publikuara, thirrjet e sistemit të platformës dhe pak hark; rregullimi i deskriptorit gjatë mirimit mbahet nga `ReactorHost::tune_adopted`, parazgjedhja nuk bën asnjë ndryshim. Kontraktet e domain-it Unix dhe të sistemit të skedarit gjenerohen nga `uds_driver_impl!` dhe `hio_fsblock::fs_driver_impl!`.

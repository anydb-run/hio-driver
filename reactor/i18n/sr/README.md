# hio_reactor

Socketski inžin koji dele spremni backendovi hio, ponovno korišćen preko Linux `epoll` i macOS `kqueue`: kesh spremnosti za jedno jezgro, generacijska tabela spremnosti, sve operacije za tokove / datagrame / Unix domene, kao i hook-ovi za povraćanje upravljanog pool-a bafera.

Logika čekanja spremnosti, ponovnih pokušaja pri `EAGAIN`, dekodiranja masovnih metapodataka i iznajmljivanja bafera potpuno je ista za oba backend-a; razlike postoje samo u pozivima za registraciju i nekoliko konstanti politike. Kada se inžin koncentriše na jednom mestu, backend zadržava samo ciklus događaja, javne tipove ručki i platformske sistemske pozive.

## Osnovne karakteristike

- Kesh spremnosti za jedno jezgro: svaki socket ima sopstvene keširane bite spremnosti i budiča; na toplotnom putu direktno se čita ručka, ne pozajmljuje se drajver ni ne pretražuje tabela; ciklus zadržava samo slabe slotove koji događaje iz jezgra prevode u ručke.
- Segmentirana generacijska tabela spremnosti: slotovi se dodeljuju u segmentima po `READY_PER_SEG`, generacija se povećava i vraca u početno stanje, čime se sprečava da stari događaji pogode ponovo iskorištene slotove; slobodni segmenti na repu se skraćuju u ciklusu oporavka, prazni segmenti u sredini se ponovo koriste na licu mesta, a aktivni ciklusi se ne bude tajmerom za oporavak.
- Statička monomorfizacija pristupa: `ReactorHost` opisuje samo registraciju, postavljanje zaštite za spremnost pisanja, hook-ove za oporavak i platformsku politiku; zajednički tipovi poput `Sock<H>` i `SockReadyTable` monomorfizuju se u vreme kompajliranja za svaki backend, bez dinamičke distribucije.
- Ujedinjena implementacija protokola: za tokove, datagrame, Unix domene, proširene opcije i prenose deskriptora putem `SCM_RIGHTS` piše se samo jedna verzija; backend samo referencira makro-je `uds_driver_impl!`, `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!`, a forwardiranje ugovora generiše se u vreme kompajliranja.
- Koherentne platformske razlike: Linux-ova spremnost pisanja po potrebi, `MSG_NOSIGNAL`, `MSG_CMSG_CLOEXEC`, i Darwin-ovi stalni dvostruki filteri, `SO_NOSIGPIPE`, `recvmsg_x` / `sendmsg_x` / `writev` — sve se konverguju u konstante `ReactorHost` i hook-ove `UdpBatchHost` / `StreamVecHost` / `SendFileHost`; `SendFileHost` deklariše samo jednokratni limit i jedan poziv jezgru.
- Upravljeni baferi ostaju na svom jezgru: pool bafera registrova samo slabe hook-ove za oporavak (`hio_slab::WeakHookList`), stvarne blokove i dalje poseduje pool i oporavlja ih na jezgru gde su kreirani; slobodne konekcije ne zauzimaju bafer za čitanje.
- Povezani datagrami: `udp_send_connected` / `try_send_connected` izostavljaju odredišnu adresu i idu direktno kroz `send`, izbegavajući `EISCONN` na povezanim soketima.
- Kesh udaljenog kraja: posvojenje i `udp_connect` beleže udaljeni kraj povezanog datagramskog soketa; pri slanju koristi se za proveru odredišne adrese, pa se `getpeername` više ne poziva svaki put; pri neuspehu konekcije podaci se ponovo čitaju iz jezgra, kesh odražava samo stvarno stanje.
- Centralizovana podešavanja za datagrame: `SockReady` čuva status detekcije GSO-a iz Linux `UdpAux`; `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl` i `dont_frag_ok` prosleđuju se `hio_posix::udp` i `hio_posix::net`, tako da oba backend-a dobijaju dosledan zaključak za isti socket.
- Spekulativni brzi put čitanja: upravljeni prijem paketa, dok je keširana spremnost čitanja u jezgru još važeća, prvo pokuša da pročita pa se tek onda stavi u čekanju; podaci ostali nakon čitanja celog proзора ne moraju da čekaju sledeći događaj iz jezgra; odbijene promene interesa i dalje prvo prijavljuju grešku.

## Kontrola feature-a

- Podrazumevano prazno: `ReactorInner` (kada ne sadrži mrežni deo, u praznom stanju)
- `net` (zajedno uključuje `hio_posix/net`, `hio_buf`, `hio_slab`, `libc`): `ReactorHost`, `Sock`, `UnboundSock`, tabela spremnosti, prima i šalje tokove i proširene opcije
- `tcp` (zajedno uključuje `net`, `hio_posix/tcp`, `hio_posix/fs`): TCP bind / listen / connect, upravljeni prijem, scatter-gather prima i šalje, `StreamVecHost` i skelet slanja datoteke `send_file_range`
- `udp` (zajedno uključuje `net`, `hio_posix/udp`): prima i šalje datagrame, masovni prozori, ECN, GSO (Linux; na macOS ekvivalentna prazna operacija), `UdpBatchHost`
- `uds` (zajedno uključuje `net`, `hio_posix/uds`): Unix domena bind / connect / listen i `SCM_RIGHTS` prenos deskriptora

Za ne-Unix targete se ne kompajlira nijedan modul, crate se i dalje može normalno izgraditi, što olakšava provere sekcija u celom radnom prostoru.

## Struktura fajlova

- `src/lib.rs`: organizacija modula i platformska kontrola pristupa.
- `src/host.rs`: ugovor `ReactorHost` i zajedničko stanje `ReactorInner`.
- `src/ready.rs`: kesh `SockReady` (uključuje status detekcije GSO-a na Linux-u i kesh udaljenog kraja za datagrame), dekodiranje `ReadyEvent` i generacijska tabela `SockReadyTable`.
- `src/net.rs`: `Sock`, `UnboundSock`, otvaranje / preuzimanje / zatvaranje soketa, čekanje spremnosti i upravljeni pool bafera, pristup keshu udaljenog kraja.
- `src/op.rs`: zajednički ciklus ponovnih pokušaja spremnosti za sve operacije soketa (bit spremnosti → sistemska poziva → ponovni pokušaj pri `EINTR` / pauza pri `EAGAIN`).
- `src/send_file.rs`: hook-ovi `SendFileHost` i `send_file_range`; provera intervala datoteke, backoff pismenih bitova, akumulacija krataka transfera, utvrđivanje kraja datoteke i klasifikacija grešaka — sve se skuplja na ovom mestu.
- `src/tcp.rs`: operacije tokova i scatter-gather hook za slanje `StreamVecHost`.
- `src/udp.rs`: masovna tabela datagrama, dekodiranje ECN-a, GSO prozori, slanje povezanog i hook-ovi `UdpBatchHost`.
- `src/uds.rs`: operacije tokova za Unix domenu.
- `src/net_ext.rs`: proširene opcije soketa, ne-konzumirajuće posmatranje i scatter-gather datagrami.
- `src/uds_pass.rs`: `SCM_RIGHTS` prenos deskriptora.
- `tests/unit/ready.rs`: unit testovi za kesh spremnosti i generacijsku tabelu slotova; `tests/ready.rs`, `tests/udp.rs` i `tests/tcp_vec.rs` pokrivaju javne putanje.

## Upotreba i interfejsi

Sledeći primeri zahtevaju uključivanje `net` feature-a:

```rust
use hio_reactor::net::sock_open;
use hio_trait::{Domain, IoResult, SockCfg, SockType};

fn main() -> IoResult<()> {
  // Отворити сокет који још није приписан циклусу; може се пренети између нити на циљно језгро и потом преузети.
  let unbound = sock_open(Domain::V4, SockType::Stream, &SockCfg::new())?;
  assert_eq!(unbound.domain(), Domain::V4);
  assert_eq!(unbound.sock_type(), SockType::Stream);
  Ok(())
}
```

### Дескриптор сокета

`UnboundSock` означава нерегистровани дескриптор који се може премештати између нити; `sock_adopt` преузима га на циљном језгру, док `sock_from_std_tcp` и `sock_from_std_udp` преузимају дескрипторе стандардне библиотеке. `Sock<H>` припада само једном језгру; `ready` враћа сопствени кеш спремања, а `belongs_to` проверава припадност.

### Табела спремања

`SockReadyTable` користи сегментиране слотове и ознаке за чување дескриптора, док `ReadyKey` кодира кључеве догађаја језгра; `SockReady` кешира битове за спремање за читање и писање, EOF и грешке; критични пут директно чита дескриптор без позајмљивања драјвера.

### Слање датотеке

Потребно је омогућити функцију `tcp`. `send_file_range` шаље део датотеке у стриминшки сокет, при чему се сваки блок шаље једним позивом језгра, а подаци не пролазе кроз кориснички простор:

- Провера припадности дескриптора и затварања обавља се пре сваког чекања: ако дескриптор не припада овом циклусу или је већ затворен, одмах се враћа грешка.
- Прихватају се само стриминшки сокети; за датограмске дескрипторе враћа се `InvalidInput`.
- Нулта дужина враћа `Ok(0)` пре ограничења: `sendfile` нулту дужину тумачи као слање до краја датотеке, па се тај случај не може предати језгру; стога се не враћа грешка ни када је помак ван граница, а дужина је нула.
- Дужина се ограничава преосталим представљивим интервалом за потписане помаке у језгру; ако помак излази из тог интервала, враћа се грешка. Ако је ограничена дужина нула, такође се враћа `Ok(0)`.
- У свакој итерацији најпре се проверава кеш бит за писање; чекање на спремање за писање обавља се само ако он није подешен, тако да лажни буђења не доводе до позива језгра који је унапред осуђен на неуспех.
- Сваки блок рачуна се од `off + послато`, а дужина не прелази `SendFileHost::TRANSFER_MAX`; након сваког чекања циљни дескриптор се поново анализира, тако да затворени дескриптори не буду предати језгру.
- Најпре се сабира напредак у текућем кораку, па се затим проверава крај датотеке: ако позив успе, али нема напретка, поступак се завршава на основу послате количине.
- `EINTR` се директно поново покушава; `WouldBlock` брише бит за писање и зауставља поступак до следеће итерације, док се остале грешке прослеђују навише.
- Позадински систем пружа само `SendFileHost::TRANSFER_MAX` и `send_file_step`: први представља горњу границу једног блока, а други враћа резултат позива језгра и број бајтова којима је напредовао; прекид сигналом се такође преноси непромењен, док класификацију обавља искључиво оквирни код.

### Прикључивање позадинског система

`ReactorHost` описује само регистрацију, постављање спремања за писање, куке за ослобађање ресурса и платформске политике; `ReactorInner` чува заједничко стање и слабе куке за ослобађање ресурса. Након што сваки позадински систем реализује `ReactorHost`, операције за токове, датограме и Unix домене генерише овај crate као синглтон.

`tcp_driver_impl!`, `udp_driver_impl!` и `net_driver_impl!` генеришу реализације прослеђивања за `*Driver`; позадински систем задржава само јавне дескрипторе, платформске системске позиве и неколико кука; подешавање дескриптора при преузимању обавља `ReactorHost::tune_adopted`, које подразумевано не уноси никакве измене. Уговоре за Unix домене и датотеке генеришу `uds_driver_impl!` и `hio_fsblock::fs_driver_impl!`.

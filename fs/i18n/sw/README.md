# hio_fs

Tasmo ya mfumo faili wa usindikao wa hio.

Kupitia kufungua kimoja, jozi ya usafirishaji wa mahali na kikundi cha vitendo huru, inagusa mahitaji yote ya injini ya hifadhi kwa diski: kusoma na kuandika kwa ofseti, uthabiti wa ngazi tatu, uhifadhi wa nafasi, ishara za kumbukumbu, kutengeneza saraka, kubadilisha jina na orodha.

KATI cha kifaa chote hakuna uchanganuzi wa hali wa mfumo wa uendeshaji; alama ile ile inaweza kuendesha utelezi wa kumbukumbu na kundi la nyuma la kqueue, io_uring na IOCP.

Chaguo za kufungua huamuliwa kwa drivari fulani na kurudisha `File` moja kwa moja. `File` imetelezea sifa ya kutumia mahali; msaada wa jumla halihitaji kujulisha aina maalum ya drivari.

`DirectBufWriter` huchanganya vipande vya urefu wowote vichanganyikiwa kufanana na sekta nzima, na kuandika katika faili iliyofunguliwa kwa njia isiyo na kumbukumbu. `FileBufReader` na `FileBufWriter` huchukua sehemu moja tu kutoka puli ya kumbukumbu kwa wakati; mfunguo unaposhikamana haziendelei kuchukua nafasi ya kumbukumbu.

`send_file` huanzisha usafirishaji wa kiini tu unapofaa faili na soketi zikiwa chini ya drivari ile ile; `send_file_fallback` hutoa mpakaji wa mabadiliko kwa makundi ya nyuma yasiyo na sendfile.

Vipengele vya njia vyote vina utu wa maisha huru. Njia za ndani zenye utu mfupi zinaweza kuwaletewa vitendo vyoyote moja kwa moja, bila ya kuongeza muda wa kutumia drivari.

Kwa chaguo msingi, `std` inawashwa, ikitoa mkonongo rahisi wa `Path`/`OsString` na kubadilishana na `std::io::Error`; ikiwa imezimwa, inajengwa kwa `no_std + alloc`, njia hutumwa kupitia `PathArg`. `ext` inawasha metadata ya ziada, visawa vya sehemu, I/O ya kusambaza-kusanywa na vitendo vya viungo, `watch` inawasha `FileWatch`, na viwili hivyo vinahitaji `std`.

## Tathmini ya Utendaji

${ ./bench.md }

## Sifa kuu

- Drivari ni muktamo: `OpenOpt::new(driver)` huhifadhi drivari, `open` hurudisha `File` moja kwa moja; `File` inaendeleza `AsyncReadAtRent`, `AsyncWriteAtRent` na `AsDriverFile` pamoja; kusoma kwa ofseti haiendelezi kikokoto, wasomaji wengi wanaweza kushiriki mfunguo mmoja.
- Mshikamano wa ngazi tatu: `sync_data` huchukunua data tu, `sync_barrier` hushikamana na meta-data, `sync_all` inapita kumbukumbu ya kuandika ya kifaa (macOS ni `F_FULLFSYNC`).
- Uunganishaji wa sekta otomatiki: `DirectBufWriter` kwenye inahifadhi kumbukumbu iliyowekwa sawa na sekta; sekta iliyojaa inahifadhiwa mara moja; wakati wa `flush`, sehemu ya mwisho hujaa kulingana na `FlushMode` — kujaza sifuri, au kusoma sekta ya awali ili hifadhi baiti za mwisho. Hakuna ugawaji wa heap kwenye njia ya moto.
- Kusoma na kuandika kwa mzunguko wa kipanda: `FileBufReader` na `FileBufWriter` huhii mada kutoka [BufPool](https://docs.rs/hio_buf) kwa mahitaji; mara tu inapokatwa inarudishwa; mishakiri iliyotulia haichukui nafasi kumbukumbu.
- Usafirishaji bila nakala bila kuingiliana: `send_file` ina takwimu `SendFileDriver`, `AsDriverFile` na `AsDriverSock` tu; inakagua kwanza faili na soketi zikiwa zinatoka drivari ile ile, kisha kupeleka kwenye kundi la nyuma ili kuzindua `sendfile`, `SPLICE` au `TransmitFile`; hivyo kitu hiki hakitumii kitu chochote cha protokoli ya mtandao.
- Umiliki wa mstari wa vishikilia: `close` hutumia kishikilia na kusubiri kiendeshi kifunge kwa njia isiyosawazana; uharibifu hupitia `file_drop` ili kukitoa kishikilia kwa usawazaji kwenye thread inayotoa wito, bila ugawaji wowote na bila kutegemea kitekelezaji.

## Mpangilio wa faili

- `src/error.rs`: tawi za `FsError` — `Io`, `InvalidSectorSize`, na `DriverMismatch` — pamoja na alama ya `Result` na mageuzi kufikia `std::io::Error`.
- `src/opt.rs`: `OpenOpt` muundaji wa mnyororo, hufunika kusoma na kuandika, kuundwa, kuundwa kwa uhakika, kupanga, kuongeza, kuandika moja kwa moja, bila kumbukumbu na biti za ruhusa.
- `src/file.rs`: kufungua `File`, usafirishaji wa mahali, kusoma kujaza na kuandika kupuuza, mshikamano, kupanga, uhifadhi wa nafasi, ishara, meta-data na kufunga.
- `src/op.rs`: vifaa huru vya kusoma na kuandika faili nzima na usimamizi wa saraka, hupokea drivari na njia.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` na `DEFAULT_MAX_INFLIGHT_COST`, kufunga baiti zinazopita kwa aina za I/O.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` na `FileBufWriter`; mzunguko wa pamoja wa kurudia baada ya ukatili na kusafirisha kwa wakati.
- `src/ext.rs`: vitendo vya ziada chini ya sifa ya `ext`, ikiwa na alama za muda, inode, visawa vya sehemu na viungo vilivyoimara, viungo vya alama.
- `src/watch.rs`: `FileWatch` chini ya sifa ya `watch`, inasawazisha dirisho kwa jina la faili moja tu.
- `src/send_file.rs`: `send_file` na `send_file_fallback`.
- `examples/fs_direct.rs`: onyesho kamili la kuandika vipande vya asilia bila kumbukumbu, kisha kusoma kupitia msomaji wa mabaka ili kukagua.

## Matumizi na kioleso

Mfano kamili unaoja ekithikali hapa chini unalingana na `examples/fs_direct.rs`:

```rust
//! Kupitia mwandishi wa usahihi wa sekta, vipande vya urefu wa witini huliandikishwa kwenye faili isiyo na kumbukumbu, kisha huzusoma tena kupitia kisomaji cha kipanda.
//!
//! Backend ya uigizaji huhifadhi mfano mzima kwenye kumbukumbu, hivyo hakuhitaji kugusa maelezo halisi ili kutumika katika mazingira yoyote. Kila future inaendeshwa
//! na mzunguko mdogo unaofuata; hakuhitaji crate ya mkakili.

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// Vimo vya vipande vinavyotolewa kwa mwandishi; vyote havi na usahihi wa sekta.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Directory inayotumiwa kuingiza mfano.
const DIR: &str = "/demo";

/// Kusogeza `fut` kati ya hatua za mzunguko, kuendelea hadi kumalizi.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // Kabla ya backend kutoa maendeleo, backend ya uigizaji itakataa kufungua isiyo na kumbukumbu.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Vipande vya urefu wowote, vinavyoandikishwa kwa mto kuwa sekta kamili.
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // Kukata zero-padding ya sekta ya mwisho kuelekea urefu wa mantiki.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Kusoma tena kwa mada moja ya kipanda, na kupata baibiti hizo kwa usahihi.
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## Kifaa

### Kufungua

Kila kazi ya `OpenOpt` haitumia na kurejesha muundaji; `open` hutumia muundaji kumaliza kufungua. `direct(true)` hataja kundi la nyuma linaanza usafirishaji usio na kumbukumbu; iki kifaa hakikwepa, kufungua hushindwa mara moja, si kukataa polepole kwenye kumbukumbu ya ukurasa; hivyo nguzo ya kushuka ya alama yako iweza kufikiwa.

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt` hutoa `hio_trait::OpenOpt` ya chini, `driver` hutoa driver iliyojumlishwa.

### Usafirishaji wa mahali na utawala wa hifadhi

`File::read_at` na `write_at` kila moja hufungua usafirishaji mmoja, ikirudisha idadi halisi ya baiti na bufa. `read_exact_at` na `write_all_at` zinazungusha ndani, kila mara zikituma sehemu isiyobadilishwa tu kwa mtazamo wa bufa ile ile, hakuna kufuta baiti baina yote. `readv_at` na `writev_at` zinahitaji driver kufanya `FsExtDriver`, zikikubali bufa za kusambaza-kusanywa na kutwa kwa `&self`; `read_to_end(off, prealloc_max)` inaandika kutoka offset iliyowekwa hadi mwisho wa faili.

`sync_data`, `sync_barrier` na `sync_all` zinahusiana na viwango vitatu vya kudumu; `set_len` hupunguza au kuongeza urefu wa faili, `allocate` hutenga nafasi bila kuongeza urefu wa faili, `advise` hutoa kidokezo kuhusu muundo wa ufikiaji, `stat` husoma metadata, na `close` hutumia kishikilia na kusubiri kikombolewe; uharibifu hupitia `file_drop` ili kukirudisha kishikilia kwa usawazaji, na hakuna kielezi kinachovuja kwenye njia zozote kati ya hizo mbili.

`File::open` hufungua kwa njia ya kusoma tu; `File::create` huanza kuandika na kupanga; `File::from_raw` huchukua mfunguo uliowachwa kwenye kundi la nyuma.

### Usadidisha wa I/O

`IoSched` inafunga baiti zinazopita kwa `IoClass` na `IoOpKind`, maombi yaliyozidi bajeti yanashikwa kwanza, na kisha yanatolewa baada ya I/O iliyokamilika kurejeshi kiasi chake.

- `new(max_inflight_cost)` na `with_default` zinaunda msadidishi, `DEFAULT_MAX_INFLIGHT_COST` ni 4 MiB.
- `acquire` inarudisha `IoPermitFut`, ikisubiri hadi `IoPermit` kabla ya kufungua kitendo.
- `read_at`、`write_at`、`readv_at`、`writev_at` hutekeleza uhamishaji unaolingana wa sehemu maalumu ndani ya idhini; zote nne zinakubali tu `&File<D>`, na operesheni za kusoma na kuandika kwenye ofseti tofauti za hifadhi moja zinaweza kutekelezwa kwa wakati mmoja; `readv_at` na `writev_at` pia hutaka `FsExtDriver`.
- `set_share`, `share`, `set_class_cfg` hazidisha hisa na vigezo vya gharama kwa aini za I/O.

### Vitendo vya Ziada

Kwa kuwasha `ext`, `hio_fs::ext` inatoa `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` na `unsafe fn from_raw`. Visawa vya sehemu na vitendo vya viungo vinahitaji `FsExtDriver`.

Kwa kuwasha `watch`, `FileWatch::open` inapokea driver, njia na `WatchFilter`, `next` inandika tukio la dirisho kwenye `Vec<DirEvent>` iliyotolewa na mwamini, `close` inazima udhibiti.

### Kuandika sekta

`DirectBufWriter::new` hutumia sekta za 4KB; `with_sector` hukubali nini yoyote isiyo chini ya 4KB ambayo ni nguvu ya 2; thamani isiyo ya kawaida inarudisha `FsError::InvalidSectorSize`.

`write` hukubali kipande cha urefu wowote; sehemu nzima inapojaa inahifadhiwa; `flush` hujaza sehemu ya mwisho, baadae bado inaweza kuandika; `close` hujaza, hupanga hadi urefu ulioandikwa iliwa hitaja na kufunga. Ukipotea, sekta hiyo bado inaendelea kuhifadhiwa ndani; mbele mbele ya `write` au `flush` itajaribu tena; alama yako haitajipatia tena.

`flush_mode` huchagua njia ya kujaza: `FlushMode::ZeroPad` inafanya kujaza sifuri tu; `FlushMode::ReadModifyWrite` kwanza husoma sekta ya awali, huhifadhi baiti zilizohifadhiwa baadae ya mwisho wa mantiki. `sync_on_flush` inaweza kila wakati wa kuhifadhi kufika kwenye kumbukumbu ya kuandika ya kifaa. `exact_len` inaweza urefu wa faili kulingana na urefu wa kuandika wa mantiki; inafaa kwa kujaza sifuri tu — kusoma-kurekebisha-kuandika kwa msingi ni ili kuhifadhi mwisho wa sekta.

### Kusoma na kuandika kwa mtiririko wa mabaka

`FileBufReader::new` hutumia mabaka ya 64KB; `with_class` huchunguza `SizeClass`. `fill_buf` hutoa dirisha la sasa; `consume` hurejesha awali; `read` na `read_exact` hupiga nakala moja kwa moja kwenye kipande cha alama yako. Dirisha linapokoma, kumbukumbu inarejeshwa mara moja; `release_idle` hurejesha dirisha lisilokoma kwa puli ya kumbukumbu, na kurudisha ofseti ya faili kwenye baiti zisizosomwa; mkutano wa keshu utakuzipata tena.

`FileBufWriter::new` na `with_class` zina matumizi sawa. `write_all` huhifadhi baiti kwa wakati kwenye mabaka ya puli; inapojaa huwasilisha; `flush` huwasilisha baiti zilizobaki na kurejesha kumbukumbu. Kusoma fupi kunasomea kutoka ofseti ya kusimama; `Interrupted` inajaribiwa ndani; sehemu za kumbukumbu hazijarudi tena.

Faili isiyo na kumbukumbu iweke `DirectBufWriter`: muandika wa puli wakati wa `flush` hawezi kuwasilisha urefu usiokomaa sekta moja.

### Kujambulia faili bila nakala

`send_file` hupokea `AsDriverFile` na `AsDriverSock`; inapokagua zote mbili zikiwa zinatoka drivari ile ile, inaanza mzunguko wa usafirishaji wa kiini hadi urefu wa maombi ufike au mwisho wa faili uthukane; inarudisha idadi halisi ya baiti zilizosafirishwa.

`send_file_fallback` inayenga usafirishaji wenye `AsyncWriteRent` tu: kulingana na 64KB huchukua sehemu kutoka puli ya kumbukumbu; inasomwa inauandikwa; sehemu inarejeshwa baadae ya kila wasilisho. Kila sehemu inayoweza kuandika inapunguzwa hadi sehemu ya maombi; drivari haisomi nje ya sehemu.

### Vitendo huru

`read` husoma faili nzima; `write` hupiga kati faili nzima; `metadata` husoma meta-data ya njia; `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` na `read_dir` zinalingana na vitendo vya saraka vya jina hilo; `list_file_li` hurudisha majina ya faili za kawaida zilizomo chini ya saraka tu.

## Maelezo ya Tathmini ya Utendaji

${ ./bench/detail.md }

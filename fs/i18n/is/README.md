# hio_fs

Ósamhæft fyrrikerfislag skráakerfisins í hio.

Með einni opnun, pörum staðbundinna flutninga og hópi frjálsoðra þaknar hún öllum kröfum geymsluvélstækis við disk: les- og ritun eftir afli, þriggja stiga varanleiki, plássundirbúningur, búferlhvösun, mappagerð, endurnefning og skráning.

Engin kerfaðstæða klónun er í heilu gagnmörkinu; boð getur drifið bæði minnissimulun, kqueue, io_uring og IOCP bakenda.

Opuunarvalkostir bindast ákveðnu drifkerfi og skila `File` beint. `File` útfærir staðbundna leiguseigleika; almennt hjálparforrit þarf ekki að nefna sérstakt drifkerfi.

`DirectBufWriter` setur saman lítil skeið af hví er lengd í heila hlið og ritar í skrá opnað án búferlar. `FileBufReader` og `FileBufWriter` lána aðeina blokk úr búferlapólki í einu; stöðvaður handfangur upptaka ekki lengur búferl.

`send_file` ræsir kjarni-flutning aðeins þegar skrá og tómi eru í sama drifkerfi; `send_file_fallback` veitir pólkaðan miðlara fyrir bakenda án sendfile.

Allar leiðargögn eiga sjálfstæðan líftíma. Skammlífs staðbundnar leiðir geta verið beint sendar í hvaða aðgerð sem er án þess að línast drifkerf láningu.

Staðlað gildi: `std` er virkt, veitir hentug gáttargögn fyrir `Path`/`OsString` og tvítekt umbreytingu við `std::io::Error`; þegar óvirkt er byggt með `no_std + alloc`, slóðir gefnar inn með `PathArg`. `ext` virkjar aukafrumgögn, svæðissperrur, dreifing/söfnun I/O og tengilaaðgerðir, `watch` virkjar `FileWatch`, báðar krefjast `std`.

## Frammistöðumat

${ ./bench.md }

## Kjarnaeiginleikar

- Drifkerfi er samhengi: `OpenOpt::new(driver)` minnst drifkerfið, `open` skilar `File` beint; `File` útfærir samtímis `AsyncReadAtRent`, `AsyncWriteAtRent` og `AsDriverFile`; lestur eftir afli flykkir ekki vísiborð, fleiri lesarar geta deilt sama handfangi.
- Þriggja stiga samhæfing: `sync_data` skrifar aðeins gögn, `sync_barrier` skrifar gjaldskrá saman, `sync_all` fer fram að skrifbúferli tækis (á macOS er það `F_FULLFSYNC`).
- Sjálfvirk hliðarstykking: `DirectBufWriter` heldur innri hliðarsamhæfðri búferl; skrifun heildar hliðar skrifar strjá; `flush` fyllir síðustu blokk að `FlushMode` — núllfylling eða lestur uppruna hliðar til að varðveita hala-bytturnar. Engin stakkgreiðsla á varmaleið.
- Pottuð streymandi lesun og skrif: `FileBufReader` og `FileBufWriter` lána blaka úr [BufPool](https://docs.rs/hio_buf) eftir þörf, skila þeim strax þegar tómt er, og hvílandar hnitar uppi ekki minni.
- Núllskynja án kryssáætlanir: `send_file` skorar aðeins `SendFileDriver`, `AsDriverFile` og `AsDriverSock`, athreiknar fyrst að skrá og tómi séu frá sama drifkerfi, þá sendir í bakenda til að ræsa `sendfile`, `SPLICE` eða `TransmitFile`; pakkinn varðar því ekki einhverskonars netprótokoll-pökk.
- Línleg eiging hnífs: `close` eyðir hniðinu og bíður eftir að drifverkið loki lokun ósamstillt; afvinnarinn losar hnið samstillt í kallþráðnum með `file_drop`, engar staðfærslur og ræðst ekki af framkvæmdara.

## Skráaslag

- `src/error.rs`: greinurnar `Io`, `InvalidSectorSize` og `DriverMismatch` í `FsError`, `Result` gæslunafn og umbreyting í `std::io::Error`.
- `src/opt.rs`: `OpenOpt` keðjubúnaður, þaknar les- og ritun, sköpun, einungis-sköpun, störfun, auðka, beinritun, án búferl og réttibita.
- `src/file.rs`: `File` opnun, staðbundinn flutningur, fyllta-lestur og tómt-ritun, samhæfing, störfun, undirbúningur, hvösun, gjaldskrá og lokun.
- `src/op.rs`: Heildarskrá les- og ritun og mappastjórn frjálsar fall, tekur við drifkerfi og leið.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` og `DEFAULT_MAX_INFLIGHT_COST`, takmarkar bytjumark í ferli eftir I/O tegund.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` og `FileBufWriter`, sameiginleg endurraun vegna afbrota og umðótarúma.
- `src/ext.rs`: útvíkkuaðgerðir undir `ext` eiginleik, þar á meðal tímamerki, inode, svæðissperrur og harðtenglar, táknatenglar.
- `src/watch.rs`: `FileWatch` undir `watch` eiginleik, takmarkar skráaþögn að einu skrárheiti.
- `src/send_file.rs`: `send_file` og `send_file_fallback`.
- `examples/fs_direct.rs`: Fullkomin sýni af óbúfrafrita af sléttum brotum, svo lesið aftur gegnum pólkaðan lesara til að staðfesta.

## Notkun og viðmót

Eftirfarandi fullkomið keyranlegt dæmi samsvarar `examples/fs_direct.rs`:

```rust
//! Skrifar blaka af ójöfnri lengd í ópuffaða skrá með sektórsamstilltum skrifa, lesið svo aftur með pottuðri lesara.
//!
//! Mótbakurinn heldur allan dæmið í minni, svo hægt er að keyra í hvaða umhverfi sem er án þess að snerta raunverulega lýsara. Hver future er
//! drifin af litlu hvarfinu hér að neðan, án þess að þörf sé á keyrslugerð crate.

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

/// Stærðir blaka sem skilað er skrifa, engin er sektórjafnað.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Höfnun sem dæmið skrifar til.
const DIR: &str = "/demo";

/// Hefur `fut` milli hvarfsstiga, drivar því þar til lokið er.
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
  // Áður en mótbakurinn tiltalar stuðning, hleypur mótbakurinn frá ópuffaðri opnun.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Blakar af hvaða lengd sem er, streymda og tengd í heila sektóra.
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
  // Skurðu núllfyllslu síðasta sektors aftur í rökfræðilega lengd.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Lestu aftur einn pottblaka í einu, fengið nákvæmlega þau bít.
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

## Gagnmörk

### Opnun

Hver aðgerð `OpenOpt` notar og skilar búnum, `open` lánaðir búna og klára opnun. `direct(true)` krefst þess að bakendi opni óbúfrafrautungur innra; ef tæki getur ekki uppfyllt, opnun mistekist beint en ekki kyrra aftur á síðu-búferl; afvikagrenndir kallaðans eru því alltaf nálganlegir.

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

`raw_opt` tekur út liggjandi `hio_trait::OpenOpt`, `driver` tekur út háðan hreyjara.

### Staðbundinn flutningur og geymslustjórn

`File::read_at` og `write_at` hvort tveggja startar einn flutning og skilar raunverulegum bytum og búferli. `read_exact_at` og `write_all_at` keyra í innri hring, hverju sinni er eingöngu ómeðhöndluður hluti skilað sem sýn af sömu búferli, engin bytafyrirmyndun allan tíma. `readv_at` og `writev_at` krefjast að stjóri hafi `FsExtDriver`, þau grepi dreifing/söfnun búferli og kalla með `&self`; `read_to_end(off, prealloc_max)` lesur frá tilgreindri fráviki að enda skráar.

`sync_data`, `sync_barrier` og `sync_all` svara þremur stigum varanleikar; `set_len` styttir eða stækkar, `allocate` áskyrar rúmmikið án þess að lenga skrá, `advise` gefur til kynna aðgongumynstur, `stat` les lýsigögn, `close` eyðir hniðinu og bíður eftir losun; afvinnarinn gefur hnið til baka samstillt með `file_drop`, og báðar leiðir leka enga lísinga.

`File::open` opnar aðeins-lesandi, `File::create` ritar og störfar, `File::from_raw` tekur við handfang sem bakendi opnaði.

### I/O skipulag

`IoSched` takmarkar bytjumark í ferli eftir `IoClass` og `IoOpKind`, beiðni sem fer yfir fjárlag verður hvíld, og keyrir áfram þegar lokið I/O skilar qvótu.

- `new(max_inflight_cost)` og `with_default` mynda stjórnendann, `DEFAULT_MAX_INFLIGHT_COST` er 4 MiB.
- `acquire` skilar `IoPermitFut`, bíður eftir því að `IoPermit` sé fengið áður en aðgerð er startuð.
- `read_at`, `write_at`, `readv_at` og `writev_at` framkvæma samsvarandi staðbundna gagnamiðlun innan leyfis; allar fjórar aðferðirnar taka aðeins `&File<D>`, og lesi- og skriftaraðgerðir við mismunandi færi á sama handföngu geta farið fram samtímis; `readv_at` og `writev_at` krefjast einnig `FsExtDriver`.
- `set_share`, `share`, `set_class_cfg` stilla hlutfall og kostafæri fyrir hverja I/O tegund.

### Útvíkkuaðgerðir

Þegar `ext` er virkt veitir `hio_fs::ext` `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` og `unsafe fn from_raw`. Svæðissperrur og tengilaaðgerðir krefjast `FsExtDriver`.

Þegar `watch` er virkt tekur `FileWatch::open` stjóra, slóð og `WatchFilter`, `next` skrifar skráamálsgögn í `Vec<DirEvent>` sem kalli grepi, `close` frágripir þögnina.

### Hliðarritun

`DirectBufWriter::new` notar 4KB hlið, `with_sector` tekur við hvaða tveggja veldi sem er ekki minna en 4KB; ógild gild skila `FsError::InvalidSectorSize`.

`write` tekur við hvaða lengd skeið sem er; skrifun heildar hliðar skrifar strjá; `flush` fyllir síðustu blokk, þá er hægt að halda áfram að skrifa; `close` fyllir, störfar eftir þörfum í ritunarlengd og lokar. Ef ritun mistekist er hliðin enn við innri búferl; næsta `write` eða `flush` reynir fyrst aftur; kallaðandi þarf ekki að senda aftur.

`flush_mode` velur fyllingaraðferð: `FlushMode::ZeroPad` gerir aðeins núllfyllingu, `FlushMode::ReadModifyWrite` les fyrst uppruna hlið, varðveitir geymda bytja eftir lógískum enda. `sync_on_flush` gerir að hvert skrif fer fram að skrifbúferli tækis. `exact_len` gerir skralengd jafna lógískri ritunarlengd, virkist aðeins við núllfyllingu — lesa-breyta-skrifa varðar náttúrulega fyrir að varðveita háls hliðar.

### Pólkaður streymi-les- og ritun

`FileBufReader::new` notar 64KB blokkir, `with_class` tilgreinir `SizeClass`. `fill_buf` lánaðir núverandi glugga, `consume` skilar forskeyti, `read` og `read_exact` skynja beint í kallaðanda-skeið. Glugga lesinn tomur skila búferl strjá; `release_idle` skilar glugga sem er ekki lesinn tomur til búferlapóls, og flykk skrá-afli aftur við ólesna bytja; næsta lestur fær þær aftur.

`FileBufWriter::new` og `with_class` hafa sömu notkun. `write_all` geymir bytja í pól-blokk; fullskrift skilar; `flush` skilar eftirstandandi bytjum og skila búferl. Stuttur lestur heldur áfram frá stöðvaða afli; `Interrupted` endurprófað innra; búferlblokk er ekki aftur lánad.

Fyrir óbúfrafraðir notaðu `DirectBufWriter`: pólkaður ritari gæti skilið minna en eina hlið í `flush`.

### Núllskynja skráarsending

`send_file` tekur við `AsDriverFile` og `AsDriverSock`; athreiknaði að báð séu frá sama drifkerfi, lyxlar ræsingu kjarnaflutnings þangað til beiðlunarlengd náð eða skráloka er náð; skila raunverulegum fluttum bytjum.

`send_file_fallback` er fyrir flutninga sem hafa aðeins `AsyncWriteRent`: lánaðir blokkir 64KB úr búferlapólki, lesið skilað strjá, blokkur skilað eftir hvert skipti. Skrifanleg svæði hvert lestur er lokað inn í beiðlunarsvæði; drifkerfi les ekki utan svæðis.

### Frjálsoðir

`read` les heildarskrá, `write` skynja heildarskrá, `metadata` les leiðar-gjaldskrá, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` og `read_dir` samsvara sönnau mappaaðgerðir, `list_file_li` skila aðeins nöfnum venjulegra skrám í mappanum.

## Nánari upplýsingar um frammistöðumat

${ ./bench/detail.md }

# hio_fs

An ìre siostam-faidhnichear asynchraidh aig hio.

Le fosgladh aonadach, càra glusaid stèidhichte is seata obraichean saora, cuibhsidh e gach riatanas aig an innleadaireachd-stòraidh ris a' mhaise: leughadh is sgrìobhadh a-rèir sgaoileadh, trì ìrean seasmhachd, glèidheadh àite, molaidhean cruinne, cruthachadh caibideil, ath-ainmeachadh is liostadh.

Chan eil còd-criochnaich siostaim-oibriosan anns an eadar-aghaidh gu lèir; faodaidh an aon ghairm cur air adhart eileamaid-similidh sa mheacanaidh no cùl-fhiosgaidhean kqueue, io_uring is IOCP.

Tha roghainnean fosglaidh ceangailte ri draibhear sònraichte agus thilleidh iad `File` gu dìreach. Tha `File` a' cur an gnìomh an fheart glèidh stèidhichte; chan fheum euslaintichean coitcheann ainm a chur air seòrsa draibhair shònraichte.

Tha `DirectBufWriter` a' cur tursan bheaga de dh'fhaid sam bith còmhla gu sgàirtean làn, a' sgrìobhadh do fhaidhlichean fosgaichte gun bhùfar. Tha `FileBufReader` is `FileBufWriter` a' iasadachadh aon bhloc bhon phòla-bhùfar aig aon àm; nuair a tha an làmh-dèanta neo-gnìomhach, chan eil e a' cumail bùfar tuilleadh.

Cha do `send_file` toiseachadh air gluasad cruinn ach nuair a tha am faidhle is an stoc a' freumhanachd san aon draibhear; bho `send_file_fallback` thèid pòla-atharrachadh a thoirt do chùl-fhiosgaidhean gun sendfile.

Tha beatha-innse sgarraichte aig gach paramadair slighe. Faodaidh slighean ionadail le beatha ghoiridh a bhi air an cur gu dìreach don t-seirbheis sam bith, gun mhochar a bhith a' leudachadh iasad an draibhichir.

`std` air a chur an gnìomh le dìreach, a toirt eadar-aghaidhean furla airson `Path`/`OsString` agus eadar-theachd ri `std::io::Error`; nuair a thèid a dhùnadh, togar e le `no_std + alloc`, agus chur slighean a-steach tro `PathArg`. `ext` a chur an gnìomh meata-dhàta leudachaidh, criathran raon, I/O sgapad is cruinneachaidh agus obrachaidhean ceangail; `watch` a chur an gnìomh `FileWatch`; feumaidh an dà chuid `std`.

## Measadh Coileanaidh

${ ./bench.md }

## Prìomh shonraichean

- Draibhear mar thùs: cuimnichidh `OpenOpt::new(driver)` an draibhear, agus thilleidh `open` `File` gu dìreach; tha `File` a' cur an gnìomh `AsyncReadAtRent`, `AsyncWriteAtRent` is `AsDriverFile` aig an aon àm, chan eil leughadh a-rèir sgaoileadh a' ghluasad chùrsa, is faodaidh leughadairean iomlan an aon làmh-dèanta a roinn.
- Trì ìrean cùis: `sync_data` a' falamhachadh dàta a-mhàin, `sync_barrier` a' cur meata-dàta air a' mhaise cuideachd, `sync_all` a' ruigh thairis air cruinne-sgrìobhaidh an uidheim (air macOS, is e `F_FULLFSYNC` a th' ann).
- Ceangal sgàirtean fèin-ghluasadach: tha `DirectBufWriter` a' cumail bùfar co-thaobhaichte ris an sgàirte sa bhroinn, a' fhalamhachadh gu maise sa bhad nuair a thèid sgàirte làn a sgrìobhadh; nuair a thèid `flush`, tèid an bloc mu dheireadh a lìonadh a rèir `FlushMode`—lìonadh niallach, no a' leughadh a-mach an t-sgàirte thùsail gus bytaichean a' chinn a chumail. Chan eil sgaradh-stak air an t-slighe teth.
- Leughadh-sgrìobhadh sruthaidh poileach: bidh `FileBufReader` is `FileBufWriter` a' aigh blocaichean air feum bho [BufPool](https://docs.rs/hio_buf), a' tilleadh nuair a tha iad falamh, chan eil làmhainnnean ùidhle a' gabhail cuimhne.
- Gun chopa is gun eisimeachd chros: chan eil `send_file` a' ciallachadh ach `SendFileDriver`, `AsDriverFile` is `AsDriverSock`, a' dearbhadh an toiseach gu bheil am faidhle is an stoc a' tigh bho aon draibhear, an uair sin ga thoirt don chùl-fhiosgadh gus `sendfile`, `SPLICE` no `TransmitFile` a ghluasad; chan eil an paca seo a' gabhail ris paca pròtacail lìonra sam bith.
- Seilbh shreathach air an làimhseachan: bidh `close` a' chur às don làimhseachan 's a' feitheamh ris an tairbhead a dhùnadh gu neo-shioncronach; bidh an sgaoilear a' sgaoileadh an làimhseachain gu sioncronach air an t-snàth a ghairm tro `file_drop`, gun roinneadh sam bith, agus gun urra air rùinteach.

## Suidheachadh nan faidhlichean

- `src/error.rs`: na roinnean `Io`, `InvalidSectorSize`, `DriverMismatch` aig `FsError`, an t-ainm-eile `Result` is an t-atharrachadh gu `std::io::Error`.
- `src/opt.rs`: dealbhadairean slainge `OpenOpt`, a' cuibheannachd leughadh/sgrìobhadh, cruthachadh, cruthachadh eadar-dhealaichte, gearradh, cur-ris, sgrìobhadh dìreach, gun chruinne is bitichean cead.
- `src/file.rs`: fosgladh, glusadan stèidhichte, leughadh-lìonaidh is falamhachadh-sgrìobhaidh, cùis, gearradh, glèidheadh, moladh, meata-dàta is dùnadh `File`.
- `src/op.rs`: feum-ghnàthaichean saora airson leughadh/sgrìobhadh a' fhaidhliche gu lèir is riaghladh caibideilean, a' gabhail draibhear is slighe.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` agus `DEFAULT_MAX_INFLIGHT_COST`, a crìochnachadh bithean a tha a' siubhal a rèir roinnean I/O.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` is `FileBufWriter`, an cearcall cumanta ath-iarraidh briseadh is stùcaireachd.
- `src/ext.rs`: obrachaidhean leudachaidh fo an feart `ext`, a' toirt a-steach clàr-àm, inode, criathran raon is ceanglaichean cruaidh, ceanglaichean-riochd.
- `src/watch.rs`: `FileWatch` fo an feart `watch`, a thuineachadh cùram fadail gu aon ainm-faidhle.
- `src/send_file.rs`: `send_file` is `send_file_fallback`.
- `examples/fs_direct.rs`: sealladh gu lèir air sgrìobhadh diofar bhlòcan corra gun bhùfar, an uair a' leughadh air ais tro leughadair pòlaichte airson dearbhadh.

## Cleachdadh is eadar-aghaidh

Tha an eisimpleir iomlan ruithichte gu h-àrd co-ionann ris `examples/fs_direct.rs`:

```rust
//! Sgrìobh blocaichean fad neo-chuibheasach gu faidhle neo-bhùfar le sgrìobhadair co-thaobhachad sector, an uair sin leugh air ais le leughadair poileach.
//!
//! Bidh an cùl-fhèithne a' mheasadh a' cumail an eisimpleir gu lèir ann an cuimhne, mar sin faodar a rith ann an suidheachadh sam bith gun tuairmeir fìor a chur an urra. Bidh gach àm-thàbhachd air
//! a ghuidheadh leis an cearcall beag gu h-ìosal, gun feum crate a' ruith.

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

/// Meudan nan blocaichean a chaidh a thoirt don sgrìobhadair, uile neo-chuibheasach sector.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// An fo-theachd far an deach an eisimpleir a sgrìobhadh.
const DIR: &str = "/demo";

/// Poll `fut` eadar na ceumannan an cearcall, a' cur gu soirbheachas.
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
  // Mus dearraich an cùl-fhèithne gu bheil taic ann, bidh an cùl-fhèithne a' mheasadh a' dhiùbhaladh fosgladh neo-bhùfar.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Blocaichean de fhad sam bith, air an ceangal gu sruthach gu sectoran slàn.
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
  // A' gearradh lìonadh nollag an sector mu dheireadh air ais don fhad loidsgeach.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Leugh air ais aon uair tro bhloca poileach aon, faigh na bytes sin dìreach.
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

## Eadar-aghaidh

### A' fosgladh

Tha gach modh de `OpenOpt` a' cleachdadh is a' tilleadh an dealbhadaireachd, bho `open` thèid an dealbhadaireachd a iasadachadh gus an fhosgladh a chrìochnachadh. Tha `direct(true)` a' feàrrainn gu bheil an cùl-fhiosgadh a' fosgladh glusaid gun bhùfar gu tur; nuair nach urrainn don uidheam sàsachd a thoirt, thathar a' milleadh gu dìreach an fosgladh, chan e a bhith a' tilleadh gu ciar-cruinn gu tur, mar sin tha an t-seòrsa leasachaidh aig an neach-gairm an-còmhla ri ruighinn.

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

Thogaidh `raw_opt` an `hio_trait::OpenOpt` fo-bhùth, agus thogaidh `driver` an draibhear ceangailte.

### Glusadan stèidhichte is riaghladh stòraidh

`File::read_at` agus `write_at` a cur air seach aon ghluasad, a thilleadh an àireamh bithean fìor agus a' chuibhneachain. `read_exact_at` agus `write_all_at` a cuairteachadh a-staigh, gach turas a chur dìreach pàirt nach do dheasaich gu sealladh na cuibhneachain aon, gun copaidh bithean a-riamh. `readv_at` agus `writev_at` a feumainn an dràibhear a choileanadh `FsExtDriver`, a ghabhail cuibhneachan sgapad is cruinneachaidh agus ga ghairm le `&self`; `read_to_end(off, prealloc_max)` a leughadh bho an t-atharrachadh sònraichte gu deireadh a' chuid-fhaidhlich.

Tha `sync_data`, `sync_barrier`, `sync_all` a' freagairt ris na trì ìrean maireasachd; bidh `set_len` a' gearradh no a' leudachadh, bidh `allocate` a' cur àite air dòigh gun an fhaidhle a leudachadh, bidh `advise` a' toirt comhair mu phàtran coisrig, bidh `stat` a' leughadh an meta-dhàta, bidh `close` a' chur às don làimhseachan 's a' feitheamh leis a bhith air a sgaoileadh; bidh an sgaoilear a' tilleadh gu sioncronach tro `file_drop`, chan eil bruidhneach air a sgaoileadh air dà shlabhraidh.

Tha `File::open` a' fosgladh ann an modh-lughaidh a-mhàin, `File::create` a' sgrìobhadh is a' gearradh, `File::from_raw` a' gabhail an làmh-dèanta a tha air a bhith fosgaichte mu thràth le an cùl-fhiosgadh.

### Sgioba I/O

`IoSched` a crìochnachadh bithean a tha a' siubhal a rèir `IoClass` agus `IoOpKind`, bidh gach iarrtas thar an tasgaidh air a chur air fàille gus am bi an I/O crìochnaichte a' tilleadh an cead, an uair sin a leigeil maigh.

- `new(max_inflight_cost)` agus `with_default` a chruthachadh an sgìobaiche, `DEFAULT_MAX_INFLIGHT_COST` 4 MiB.
- `acquire` a thilleadh `IoPermitFut`, a feitheamh gu bheil `IoPermit` ann, agus an uair sin toiseachd air obrach.
- `read_at`, `write_at`, `readv_at`, agus `writev_at` a’ dèanamh na h-iomlaid shuidhichte iomchaidh taobh a-staigh nan ceadan; chan eil gin dhiubh a’ gabhail ach `&File<D>`, agus faodar leughadh is sgrìobhadh aig suidheachaidhean eadar-dhealaichte air an aon làmh-riaghlaidh a dhèanamh còmhla; feumaidh `readv_at` agus `writev_at` cuideachd `FsExtDriver` a bhith rim faighinn.
- `set_share`, `share`, `set_class_cfg` a ghabhail pàirtean is pàiramaidean cosgais gach roinn I/O.

### Obrachaidhean Leudachaidh

As deidh `ext` a chur an gnìomh, bidh `hio_fs::ext` a toirt seachad `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` agus `unsafe fn from_raw`. Bidh criathran raon is obrachaidhean ceangail a feumainn `FsExtDriver`.

As deidh `watch` a chur an gnìomh, bidh `FileWatch::open` a ghabhail dràibhear, slighe is `WatchFilter`, `next` a sgrìobhadh eachdraidhean fadail ann an `Vec<DirEvent>` a shòrtaich an neach-gairm, `close` a leigeil maigh a' chùraim.

### Sgrìobhadh sgàirtean

Tha `DirectBufWriter::new` a' cleachdadh sgàirtean 4KB, gabhaidh `with_sector` eagal sam bith 2-umhail nach eil nas lugha na 4KB, luach neo-laghail a' tilleadh `FsError::InvalidSectorSize`.

Gabhaidh `write` slaid sam bith, nuair a thèid sgàirte làn a sgrìobhadh thèid a fhalamhachadh gu maise; bho `flush` thèid an bloc mu dheireadh a lìonadh, is faodaidh sgrìobhadh a dhèanamh an uair sin; bho `close` thèid a lìonadh, a ghearbadh gu fad sgrìobhaidh as iarraidh, agus a dhùnadh. Nuair a thèid sgrìobhadh a mhilleadh, tha an sgàirte fhathast air a stòradh a-staigh, an ath `write` no `flush` a' feuchdainn a-rithist an toiseach, chan fheum an neach-gairm a chur a-rithist.

Bho `flush_mode` thèid dòigh lìonaidh a thaghadh: tha `FlushMode::ZeroPad` dìreach a' lìonadh le niallan, `FlushMode::ReadModifyWrite` a' leughadh an t-sgàirte thùsail a-righ a' chiad, a' cumail nan bytaichean air an stòradh às dèidh an deireadh loidsgeach. Tha `sync_on_flush` a' cur gach falamhachadh gu cruinne-sgrìobhaidh an uidheim. Tha `exact_len` a' cur fad a' fhaidhliche co-ionann ri fad sgrìobhaidh loidsgeach, chan eil e a' cur an gnìomh ach fo lìonadh niallach—leughadh-atharrachadh-sgrìobhadh air a bheil cruth-atharrachadh ann airson cinn an t-sgàirte a chumail.

### Leughadh is sgrìobhadh sruthadaireach pòlaichte

Tha `FileBufReader::new` a' cleachdadh blocan 64KB, tha `with_class` a' seòrsachadh `SizeClass`. Tha `fill_buf` a' toirt a-mach an uinneag làithreach, tha `consume` a' tilleadh an ceann-lì, tha `read` is `read_exact` a' copadh gu dìreach don t-silid aig an neach-gairm. Nuair a thèid an uinneag a leughadh gu falamh, thèid a' bhùfar a thilleadh sa bhad; tha `release_idle` a' tilleadh uinneagan nach eil air an fhalamhachadh don phòla-bhùfar cuideachd, is a' toirt air ais an t-sgaoileadh-faidhliche gu bytaichean neo-leughate, an ath leughadh a' faicinn orra a-rithist.

Tha `FileBufWriter::new` is `with_class` a' gabhail an aon dòigh. Tha `write_all` a' cur bytaichean an àite ann am blocan pòla, a' cur a-null nuair a thèid a lìonadh; tha `flush` a' cur a-null nan bytaichean fàgailte is a' tilleadh a' bhùfar. Tha leughadh goirid a' leanadh bho an sgaoileadh far a stad, tha `Interrupted` a' feuchdainn a-rithist sa bhroinn, chan eil a' bhloc-bhùfar a' toirt a-mach a-rithist.

Airson faidhlichean gun bhùfar, cleachd `DirectBufWriter`: faodaidh sgrìobhaire pòlaichte fada nas lugha na aon sgàirte a chur a-null nuair a thèid `flush`.

### Glusaid faidhlichean gun chopa

Gabhaidh `send_file` `AsDriverFile` is `AsDriverSock`, an dèidh dearbhadh gu bheil an dà a' freumhanachd san aon draibhear, a' cearcallachadh air glusadan cruinn gus an tèid an fhad iarraidh a lìbhrigeadh no ceann an fhaidhliche a lorg, a' tilleadh àireamh nan bytaichean a chaidh a ghluasad.

Tha `send_file_fallback` airson glusadan le `AsyncWriteRent` a-mhàin: a' iasadachadh blocan bhon phòla-bhùfar aig 64KB, a' leughadh is a' sgrìobhadh sa bhad, a' tilleadh blocaig aig aon chur-a-null. Thèid raon-sgrìobhaidh gach leughaidh a dh'fhuarachadh don earrann iarraidh, chan eil an draibhear a' leughadh a-muigh na h-earrainn.

### Obraichean saora

Tha `read` a' leughadh a' fhaidhliche gu lèir, tha `write` a' còmhdach a' fhaidhliche gu lèir, tha `metadata` a' leughadh meata-dàta slighe, tha `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` is `read_dir` co-ionann ri obair caibideil den aon ainm, tha `list_file_li` dìreach a' tilleadh ainmean faidhlichean àbhaisteach fon chiùb.

## Mion-fhiosrachadh Measachaidh Coileanaidh

${ ./bench/detail.md }

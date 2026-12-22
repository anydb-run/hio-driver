# hio_fsblock

Engineya pelan a blokeker a payînda ji bo dûv-dêlên hio yên xwepêka amadebûnê, ji Linux `epoll` û macOS `kqueue` tê vejehtîkirin: kolana dîskê ya bi xêla kar a yekane a destpêka dereng, destekên pelan yên bi ewlehiya betalkirinê di navbera xêlan de, û domandina jiyanî ya `FsDriver` û `FsExtDriver`.

Xwepêka amadebûnê nikare rasterast pelên normal bimeşîne, ji ber vê yekê hemû bixwînên ku dikarin bloke bibin tên bidestxistina xêla kar a kolana dîskê. Piştî ku engine li cihê yekane kom bû, her du dûv-dêl tenê xwepêka bûyeran û tabloya amadebûnê dihêlin, û koda pergalê pelan ya her yekê nayê dubarekirin.

## Taybetmendiya bingehîn

- Koma dîskan a destpêkirina dereng: `FsPool` tenê di dema operasyona pelî ya yekem de têra xwe ya kar a yekane çêdike; gera torê ya paqij ne têra xwe ya dîskê û ne bîra çerxê dagir dike.
- Xwekera drênanê: `FsPool` `hio_trait::AuxDrain` wergirtiye (ji hêla `hio_posix::aux` ve ji nû ve tê derxistin), loop-a amadebûnê berî razanê tiştên temamkirî drên dike.
- Qefasa xeta bîrê ya yekane: bingeh û xêla kar bi du xewên SPSC yên 128 B rastkirî bi hev re karê didin hev, `FsOp`, `SubJob` û `DoneJob` hemû di nav xeta bîrê ya yekane de sînorkirin.
- Desteka bêbetalkirinê: `BlockFile` bi `Rc<OwnedFd>` nîşandarê navberî parve dike, dema ku bi terikkirinê were hilweşandin operasyonên di nav de hîn jî nîşandarê digirin, tenê xwezkariya dawî rastînê digire.
- Bufer li bingeha xwe dimîne: buferên qetandî ji hêla [hio_slab](https://docs.rs/hio_slab) ve guncav diqewime û dema temamkirinê an betalkirinê venaveşiyar dike; bîhêra hatî terikandin li aliyê qefasê dimîne, û her dem li ser bingeha ku wê çêkirî tê xwarin.
- Mîqarata pelan a yekgirtî: `FsBlockHost` xwepêka dûv-dêl û kolana dîskê ji hev veqetandiye, modûla `op` bi domandina jiyanî open/read/write/sync/alloc/advise/stat, operasyonên perran, xwandin û nivîsandina hashê, kilîdkirina qonaxên byte û operasyonên girêdanê domandiye.
- Wateya nivîsandina zêdekirinê: nivîsandina hashê ya desteka zêdekirinê ji `writev` derbas dibe, `O_APPEND` li ser XNU ji ber `pwritev` nayê terikandin, parametreya cihê jî nayê dagirtina naverên heber.
- Cûdahiya paltformê kom: cûdahiyên Linux û Darwin ên `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` hwd li bin-şaxên `cfg` yên `hio_posix` de tên rawestandin, ev pake tenê bersêwbare ji bo planînkirinê û jiyana destekan.

## Kontrola taybetmendiyan

| Navê taybetmendî | Bi hev ve destpêkê | Hêza nû zêdekirî |
| ---------- | -------- | -------------------------------------------------------------- |
| Taybetmendiya vala ya domandî | Tune | `FsPool`、`FsOp`、`FsFuture`、`FsOutcome`、`BlockFile`、`FsBlockHost`、`run_fd_blocking`、`detached_worker_cnt` |

Armancên ne-Unix tu modûlek nacomilênin, crate hîn jî bi serkeftî avakirinê dike, ku hêsan e kontrola şikandinê li ser hemû workspace.

## Pêkanîna pelan

- `src/lib.rs`: rêzkirina modûlan û kontrola paltformê.
- `src/pool.rs`: kolana dîskê ya destpêka dereng, du xewên SPSC, sekinandin, betalkirin, veguhestin û xêla kar.
- `src/file.rs`: desteka `BlockFile` ya nîşandarê navberî ya parvekirî di navbera betalkirinan de.
- `src/op/`: operasyonên jenerîk ê `FsDriver`/`FsExtDriver` ji `FsBlockHost`, `file.rs` / `dir.rs`, û `impl_fsblock_file!`、`fs_driver_impl!` û `fs_ext_driver_impl!` di `macros.rs` de.

## Bikaranîn û rûpêş

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Desteka jiyanîn a herî kêm: piştî ku kolana dîskê operasyonê temam bike, bi wê xwepêka bûyeran a xwe ya girêdayî didilêje.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Avakirin bi xwe xêla kar dest pê dike; operasyonên pelên dû re hemû bi hev ve li ser du xewên SPSC tên sekinandin.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Kolana dîskê

`FsPool::start` têra xwe ya kar a yekane dest pê dike; `submit` û `submit_batch` `FsFuture` vedigerînin, avêtina future-ê wekî betalkirin e. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` û `worker_qos` rewşa xebatê nîşan didin, `reclaim_idle` jî cihên vala vedigire.

### Destekên pelan

`BlockFile::from_owned_fd` nîşandarê derdixe, `cloned_fd` her operasyona di nav de `Rc<OwnedFd>` yek digire, `detach_fd` berî girtinê nîşandarê ji destê derdixe; `belongs_to` piştrast dike ka destek ji drîvê nûn û ne.

### Operasyonên drîvê

`FsBlockHost` loop-a paşîn û pool-a dîskê dike abstrakt; fonksiyonên jenerîk wek `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` di `hio_fsblock::op` de daxwazan dibêjin bo pool û wateya temam a `FsDriver`/`FsExtDriver` vedigerînin. `run_fd_blocking` dixe ku closureyek bi `Rc<OwnedFd>` bigre û bikeve xêza kar; `file_target` pêşî xwedîbûna handleyê kontrol dike û paşê deskriptorê digire.

Operasyonên ku `()` an `bool` vedigerînin bi `run_blocking_unit_with` / `run_blocking_bool_with` tên meşandin (`run_fd_blocking_unit` / `run_fd_blocking_bool` guhertoyên wan ên bi descriptor in): encam bi hêmana temamkirî ve vedigere, û ne cihê encamê yê cuda nayê veqetandin.

Xwendin û nivîsandina heşkirî bufferê rasterast di nav tabloya parçeyên komkirî de dabeş dike; avahiya tabloya parçeyan bi `iovec`-a navokê re yek e, û ji bo vectorên ji naverê rêzê derbas dibin jî ne tabloya navîn a slice-ê nayê avakirin.

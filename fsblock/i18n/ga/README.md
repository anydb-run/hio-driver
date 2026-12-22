# hio_fsblock

Inneal comhad blocálach a roinntear ag na cúlraí réidhtheachta hio, atá á ré-úsáid ag Linux `epoll` agus macOS `kqueue`: taineamail díisce le hainnlí oibre amháin a thosaíonn go mall, láimhseálacha comhaid sábháilte ó chealú tras-ainnlí, agus gné choitianta `FsDriver` agus `FsExtDriver`.

Ní féidir leis an gcrích réidhtheachta comhaid ghinearálta a thiomnú go díreach, mar sin tugtar gach glao a d'fhéadfadh blocáil don ainnlí oibre sa taineamail. Nuair a bhíonn an t-inneal lántiontaithe i áit amháin, ní bhíonn leis an dá chúlra ach an ciorcad ócáide agus an tábla réidhtheachta, agus ní choinníonn siad aon chóid chórais chomhaid faoi leith arís.

## Príomhghnéithe

- Tosú mall an phoill diosca: ní chruthaíonn `FsPool` an t-aon snáithe oibre amháin ach ar an gcéad oibríocht chomhaid; ní úsáideann timthriall líonra glan aon snáithe diosca ná cuimhne bhallu.
- Gancló dréanaithe: cruthaíonn `FsPool` ar `hio_trait::AuxDrain` (athasoláthaithe ag `hio_posix::aux`), agus dréanaíonn an léim réidhthábhacháilacha eilinní críochnaithe roimh dul i gcodladh.
- Sleamhnán cróin aon-chatáin: aistríonn an cnámh agus an t-ainnlí oibre tascanna trí dhá chróin aon-ghinteoir/aon-ithir aonair a shonraíonn 128 B, agus tá gach ceann de `FsOp`, `SubJob` agus `DoneJob` teorantach don chatáin aonair.
- Láimhseáil sábháilte ó chealú: roinneann `BlockFile` an t-earnáireach trí `Rc<OwnedFd>`, fós dháileann gníomhúin a bhfuil i mbun oibre an t-earnáireach nuair a bhaintear an láimhseáil sa todhchaí, ní dhéanann an tiocán deireanach ach é a dhúnadh.
- Ní fhágann na buafairí cnámh a d'ainíonn siad: athchompachtáiltear agus saotairtear na buafairí roinnte ag gléas atchóirithe [hio_slab](https://docs.rs/hio_slab) ar chríochnú nó ar chealú; parcaáiltear luchtaithe tairgthe cois an sleamhnáin agus braisítear iad go bríoch ar an gcnámh a ndearnadh iad a chruthú ann.
- Constracht chomhaid aonaithe: aibstrtóireann `FsBlockHost` an ciorcad tacaíochta agus an taineamail díisce; déanann modúl `op` gné choitianta open/read/write/sync/alloc/advise/stat, oibríochtaí athair, i/g scaipthe, líogáil raon báit agus oibríochtaí naisc.
- Séimeantach cur-leis: téann scríbhneacha scaipthe an láimhséalaithe cur-leis trí `writev`, ní dhéanfaidh `O_APPEND` dhíoladh le `pwritev` ar XNU, agus ní scriosfaidh an paraiméad pasairíne aábhair atá ann cheana.
- Díluchtáil difríochtaí foinsí: fanann `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` agus difríochtaí eile idir Linux agus Darwin i ngreanna `cfg` i `hio_posix`, ní dhéanann an pacáiste seo ach aonailt agus saolré na láimhséalaithe.

## Gaire ghné

| Ainm ghné     | Oscailte le linn | Cumas nua                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Gné folamh réamhshocraithe | Gan       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost`, `run_fd_blocking`, `detached_worker_cnt` |

Ní dhéanann spriocanna neamh-Unix aon mhodúl a chompálú, is féidir leis an gcrate fós a bhfoirmiú go gnéitheasach, atá oiriúnach do sheiceáil shlíseanna ar fud an oibreáin.

## Cur chuigh comhaid

- `src/lib.rs`: eagraíocht mhodúl agus gaire foinsí.
- `src/pool.rs`: taineamail díisce mall-thosaithe, dhá chróin SPSC, seoladh, cealú, aisghabháil agus ainnlí oibre.
- `src/file.rs`: láimhseáil `BlockFile` atá ag roinnt earnáireach tras chealuithe.
- `src/op/`: `FsBlockHost`, oibríochtaí ghinearálta `FsDriver`/`FsExtDriver` i `file.rs` / `dir.rs`, chomh maith le `impl_fsblock_file!`, `fs_driver_impl!` agus `fs_ext_driver_impl!` i `macros.rs`.

## Úsáid agus comhéadain

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Láimhseáil chreacha arbhí: úsáidtear í chun an ciorcad ócáide a bhaineann léi a chreachtadh nuair a bhíonn an taineamail díisce críochnaithe.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Tosaíonn an cruthú an t-ainnlí oibre; cuirtear gach gníomh comhaid ina dhiaidh sin go díreach isteach sna dhá chróin SPSC.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Taineamail díisce

Tosaíonn `FsPool::start` an t-aon snáithe oibre amháin; tugann `submit` agus `submit_batch` `FsFuture` ar ais, agus cealaítear an oibríocht nuair a dhíoltar an t-future. Nochtann `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` agus `worker_qos` staid feidhmithe, agus athghabhann `reclaim_idle` sliotáin neamhúsáidte.

### Láimhseáil comhaid

Cuimilíonn `BlockFile::from_owned_fd` an t-earnáireach, tugann `cloned_fd` do gach oibríocht atá i mbun oibre a `Rc<OwnedFd>` féin, baintear `detach_fd` ón earnáireach roimh dúnadh; aithníonn `belongs_to` an áil an láimhseáil le an tiománaí reatha.

### Oibríochtaí tiomána

Abstractaíonn `FsBlockHost` an léim cúlchúigis agus an páil díasca; sa `hio_fsblock::op`, cuirtear ceist chun an páil trí fheidhmeanna ghinearálta amhail `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir`, agus tabhairtear de ais na táthaithe iomlána `FsDriver`/`FsExtDriver`. Ligean `run_fd_blocking` do chasán dul isteach i ngéal obairach agus gan `Rc<OwnedFd>` a bheadh ann, agus ní bhailíonn `file_target` ach an dearscríopt tar éis úinéireacht an chluas a bheith seiceáilte ar dtús.

Téann oibríochtaí a thugann `()` nó `bool` ar ais trí `run_blocking_unit_with` / `run_blocking_bool_with` (is leaganacha déanadóirí iad `run_fd_blocking_unit` / `run_fd_blocking_bool`): tagann an toradh ar ais leis an eintireacht chomhlíonta, agus ní dhéantar sliotán toraidh ar leith a leithdháileadh a thuilleadh.

Roinneann léitheoireacht agus scríbhneoireacht scaipthe an mbufair go díreach isteach sa tábla earranní atá poillithe; tá leagan amach an tábla earranní comhsheasmhach le `iovec` an chroí, agus ní dhéantar tábla meánleathán a chruthú a thuilleadh do veicteoirí a sháraíonn an fhad ábhair an riain.

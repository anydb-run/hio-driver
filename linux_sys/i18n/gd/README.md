# hio_linux_sys

Bunn nan srùidean siostam sònraichte do Linux ann an ùine-rith hio, air a roinn eadar cùl-bhùth crìochnachaidh `io_uring` is cùl-bhùth deiseil `epoll`: sgrùdadh toipeolachais, uaireadan aon-sheòla, TLS niucailich, sganadh sgioba dhàireachd, ginealach pròiseise, cuimhne cho-roinna neo-airmnaichte, einnsean comharra, is sealladh air faidhnean is pròiseisean stèidhte air `inotify` is `pidfd`.

Tha crìochnachaidhean nan dà chùl-bhùth Linux eadar-dhealaichte, ach tha na gairmean siostam fo-làmh cha mhòr co-ionann. Air na srùidean a chruinneachadh ann an aon àite, chan eil cùl-bhùth a' cumail ach cearcall-tachairt is ceangal-chonradh; tha eadar-dhealachaidhean niucail air an abairt tro `cfg` is càil-feart.

## Prìomh fheartan

- Tha toipeolachas air a lughdachadh aon uair: tha `probe_cpu_li` a' leughadh a-mhàin na masg-chlìoimh aithghearr is feartan sysfs a tha an niucail a' deabhadh; tha cpuset an soith is crìoch `taskset` a' bith ann gu nàdarra; tha meacanaig meadh-mòr, nodan NUMA is aonadan SMT co-ionann air an lughdachadh, agus tha `LinuxTopo` is `LinuxClock` a' cur `Topology` is `Clock` an gnìomh gu dìreach.
- Tha ceangal niucail is uaireadan air an sgaradh: tha `pin_current` a' socair na masg-chlìoimh is poileataig chuimhne, tha `confine_current` a' cur crìoch air snàithlean ann an aonad CPU a-mhàin le gus-lìog gairm-machaire a' cumail, tha `pin_verify` a' dearbhadh a bheil an snàithlean làithreach ceangailte ris an CPU targaid a-mhàin, is tha `mono_now_ns` a' leughadh naigheimh-earannan `CLOCK_MONOTONIC`.
- Tha TLS an cridhe a' mapadh ABI an cridhe gu faireach: tha `TlsCryptoInfo` is na trì structar eanchail-fhoirmle air an leagan byte gu byte a rèir `linux/tls.h`, tha meud, ceangal is sgaoileadh air an dearbhadh le dearbhadh-ùidh aig ùine co-dhèanamh, agus tha eanchail-fhoirmle air an nollaich le sgrìobhadh volatile aig an destructor. Tha `probe_kernel_tls` a' cùl-fhrithealadh aon toradh sgrùdadh taobh a-staigh an t-seannsa; tha `install_ktls_stream` a' cur às do làmh neo-bheagan-fhoirmle an uair sin a' cur thairis `install_ktls_key`, agus às dèidh soirbheachaidh a' feuchainn ri `TLS_TX_ZEROCOPY` (cridhe `TLS_TX_ZEROCOPY_RO`, 5.19+) is `TLS_RX_EXPECT_NO_PAD` (6.0+) a chur air, ach chan eil cur às le cridhean seann a' toirt buaidh air an stàladh.
- Einnsean comharrain aig ìre phròiseise: chan eil làmh-ann `sigaction` ach àireamhaiche gun luath a' cur ris is a' sgrìobhadh don fhiosaire bhrùthadh a chaidh a chlàradh; tha `LinuxSignalState` a' cumail lìonaidh tro ghlacaidh don t-suimean-pàirteach, is tha `0 -> 1` a chuir a-steach is `1 -> 0` a tharraing air ais a' roinn aon làimhseachadh pròiseise.
- Sganadh aon-thur sa chatalag: tha `read_dir_bulk` a' cearcall `getdents64` air aon fhiosraiche catalag, gach inbhe le `statx` air an aon fhiosraiche a' còmaich eòlas-mìos, le tairgse air `fstatat` air cridhean seann; tha buafair batch a' cùl-fhrithealadh tro bhith-pàrtaidh, a' roinn is a' nollaich a-mhàin aig a' chiad tur. Tha `volume_info` a' tomhas spàs is cuimseachd litir-mhòra le `statfs` is `FS_IOC_GETFLAGS`.
- Ginealach pròiseise gun aoidion: tha lorg slat, meòrachadh àrainneachd, codadh parameters, dearbhadh fiosairean oisglach is ceangal sruthan stannardach uile deiseil mus tèid `fork`; chan eil am pròiseas a-mhàin a' gabhail gairmean siostam a tha sàbhail gu comharran neo-eisimeileach, agus nuair a theas `execve` thèid earr air feadh phìob earraidh close-on-exec a chur air ais agus an pròiseas a-mhàin air a thomhas.
- Cuimhne cho-roinna neo-airmnaichte le siubhlachd: tha `shm_create` a' sgrìobhadh le `memfd_create` is a' siubhlachadh le `F_SEAL_SHRINK`, a' seachnadh dùbhlachd ainm `/dev/shm` is fàilligeadh; tha `shm_from_raw` a' dearbhadh dligheachd fiosair mus tèid seilbh a ghabhail.
- Èisteachd le dì-thagraiche singilte: chan eil `LinuxDirWatch` a’ cumail ach aon dì-thagraiche `inotify` neo-bhacadh agus aon chomharra-èisteachd an earrainn; thèid ainmean thachartasan a mhìneachadh mar bhaidsean thùsail; cleachdaidh `open_pidfd` agus `reap_pidfd` `pidfd` gus feitheamh ri pròiseasan fo-sgrios tuiteam, agus air earrainnean seann-sgoile thèid `waitpid` a chleachdadh mar roghainn eile; thèid iomadh feitheamh air an aon làimhseachadh a chlàradh fa leth, agus nuair a thèid an cur às cha tèid ach an clàradh seo a chur às; mura h-eil iomlaid cheannardais a’ phollachaidh air a chrìochnachadh, thèid an cead a thoirt don ath fhear-èisteachd beò a rèir an t-sònrachaidh chlàraichte.

## Càil-feart

| Ainm feart | A' cur an gnìomh cuideachd | Comas ùr |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Feart àbhaisteach falamh | gun aon | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) is moduil `topo` (topo, ceangal-CPU, `parse_cpu_list`, uair aon-ghnàth) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls`    | gun aon | moduil `ktls`: `SOL_TLS`, `TCP_ULP`, constants `TLS_*`, structaran eanchail-fhoirmle, `probe_kernel_tls`, `install_ktls_stream` is `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm` | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` is `POSIX_SUPPORTED` air a chur air ais |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Chan eil moduil sam bith a' co-dhèanamh air stuthan nach eil Linux; faodaidh an crate a bhith a' togail gu ciallach fhathast, a' dèanamh sgrùdadh slice air an workspace gu lèir furasta.

## Sgrìobhadh faidhnean

- `src/lib.rs`: òrgainn mhodullan is càil-feart.
- `src/topo.rs`: masg-affinity, cridhe-mòr/cridhe-beag sysfs is NUMA a' parsachadh, ceangal-CPU, `parse_cpu_list` aon-thur gun roinn, CPU an-dràsta, `LinuxTopo`, `LinuxClock` is `mono_now_ns`.
- `src/eventfd.rs`: cruthachadh is falamhachadh àireamhaiche bhrùthadh co-roinnte eadar an dà chùl-bhùth Linux.
- `src/volume.rs`: gèomataireachd blocan làimhe is lughdachadh litrichean mòra-beaga, co-roinnte eadar sganadh sgioba dhàireachd is sgrìn-mhaidheant.
- `src/ktls.rs`: constants TLS an cridhe, structaran eanchail-fhoirmle, `probe_kernel_tls`, `install_ktls_stream` is `install_ktls_key` (feart `ktls`).
- `src/signal.rs`: làmh-ann `sigaction`, slat fhiosaire bhrùthadh, clàraiche pròiseise is làmh-riaghlaidh comharran (feart `signal`).
- `src/fs_bulk.rs`: sganadh sgioba `getdents64` is meata-dhata `statx` (feart `fs`).
- `src/proc.rs`: ginealach `fork`/`execve` gun aoidion, liosta-geal fiosairean is lìonadh comharran (feart `proc`).
- `src/shm.rs`: sgrìobhadh, tòimhseachadh is maip fhaighinn air cuimhne cho-roinna siubhlach `memfd` (feart `shm`).
- `src/watch.rs`: sùil air pasgan `inotify`, feitheamh air fàgail pròiseas `pidfd` agus masg ceisteachaidh tuairisgeul amh (feart `watch`); cruinnichidh `drive_dir_watch`, `wait_proc_exit` agus `wait_raw_fd` na h-eadar-dhealachaidhean a tha air fhàgail ann an sruth fettheamh an dà backend Linux.
- `src/mount.rs`: sgrìobhainn `/proc/self/mountinfo`, diff air a earràigh is fasgadh mhuinn le `LinuxMountWatch` (feart `watch`).

## Cleachdadh is eagrachadh

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // A' toirt a-mach a-mhàin na niucean loidsgeach a bheir a masg-chlìoimh aithghearr a-steach; tha cpuset an soith is crìoch `taskset` a' bith ann gu nàdarra.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // A' ceangal an t-snàithlean làithreach, agus a' dearbhadh a-rithist.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Uaireadan aon-sheòla ann an naigheimh-earannan, tùs saor, chan urrainnear ach a choimeasadh le leughaidhean den aon uaireadan.
  let _now = mono_now_ns();
  Ok(())
}
```

### Toipeolachas is uaireadan

Tha `probe_cpu_li` a' toirt a-mach na niucean loidsgeach ceadaichte; tha `LinuxTopo` is `LinuxClock` a' cur `Topology` is `Clock` an gnìomh fa leth. Tha `pin_current` a' ceangal snàithlean, tha `confine_current` a' cur crìoch air snàithlean ann an aonad niucean le gus-lìog gairm-machaire a' cumail, is tha `pin_verify` a' dearbhadh a-rithist.

### TLS niucailich

Tha `TlsCryptoInfo` is eanchail-fhoirmle cur is faigh air an leagan a rèir `linux/tls.h`, tha `probe_kernel_tls` a' cùl-fhrithealadh toradh sgrùdadh aon tur, tha `install_ktls_stream` a' dearbhadh làmh beagan-fhoirmle an toiseach, an uair sin `install_ktls_key` a' cur eanchail air an socket.

### Sealladh dàireachd is pròiseisean

`LinuxDirWatch::open` cruthaicheas èisteachd `inotify`, agus mìnicheas `drain_event_li` na tachartasan mar bhaidsean tùsail; cleachdaidh `open_pidfd` agus `reap_pidfd` `pidfd` gus feitheamh ri pròiseasan fo-sgrios tuiteam, agus air earrainnean seann-sgoile thèid `waitpid` a chleachdadh mar roghainn eile; nuair a thèid làimhseachadh a tha a’ pollachadh dì-thagraiche co-roinnte a dhùnadh, gheibh e lànachadh agus tillidh e staid dùinte; thèid an èisteachd earrainn a chur às mus tèid call-back lànachaidh sam bith a ruith, agus ma thèid èisteachd air an aon slighe ath-thòiseachadh taobh a-staigh a’ chall-back, cumaidh i a h-èifeachdas.

### Cuimhne cho-roinna

Tha `shm_create` a' sgrìobhadh le `memfd_create` is a' siubhlachadh le `F_SEAL_SHRINK`, is tha `shm_from_raw` a' dearbhadh dligheachd fiosair mus tèid seilbh a ghabhail.

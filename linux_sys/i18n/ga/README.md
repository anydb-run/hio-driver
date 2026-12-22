# hio_linux_sys

Bonn phrionsabal córais speisialta Linux do an runtime hio, á roinn choiteann ag cúil `io_uring` críochnaitheach agus cúil `epoll` ábhairtheach: scrúdú toipeolaíochta, clog aonairse, TLS néacleáin, sganáil mhaisch chomhadlann, díorthú próiseas, cuimhne roinnte anonna, innlín chomhartha, agus breathnú ar chomhaid agus ar phróisis bunaithe ar `inotify` agus ar `pidfd`.

Tá meicníochtaí críochnaithe éagsúla ag an dá chúil Linux, ach tá gairí córais faoi bhun sin beagnach comhionann. Ag lón na bprionsabal seo in áit amháin, ní mór a choinneáil ag an gcúil ach fáinne tachairt agus ceangal conarbh; is féidir difríochtaí néacleáin a chur in iúl le `cfg` agus le geataí gnaí.

## Príomghnéithe

- Toipeolaíocht: léamh aon uair — ní líníonn `probe_cpu_li` ach an mhásc ghaolmhaireachta a shocraíonn an néacleán agus airíonna sysfs; tá srianta cpuset an ghoirtéire agus `taskset` éifeachtach go nádúrtha; parsáiltear cearc mhóra agus beaga, nódanna NUMA agus grúpaí SMT ar fad; cuimeann `LinuxTopo` agus `LinuxClock` `Topology` agus `Clock` go díreach.
- Ceangal croí agus clog scartha: socraíonn `pin_current` an mhásc ghaolmhaireachta agus polas cuimhne; srianann `confine_current` an tsnáithe le grúpa CPU agus coimeáid sileasúl an scéimh; deimhníonn `pin_verify` arís an bhfuil an tsnáithe reatha ceangailte don CPU sprioc amháin; léann `mono_now_ns` nánais ó `CLOCK_MONOTONIC`.
- Mapáil dhíreach TLS an chroíleachta go ABI an chroíleachta: tá `TlsCryptoInfo` agus na trí struchtúr eochair taifeadaithe leaganaithe beart ar bheart de réir `linux/tls.h`; déantar a méid, a gcomhthreomhacht agus a mbeannuithe a sheiceáil le dearbhuithe tráth comhchláraithe, agus scriostar baitheanna na n-eochair le hscríobh volatile agus an struchtúr á chur in ord. Cadhnraíonn `probe_kernel_tls` torthaí an bhrathaithe uair amháin sa phróiseas; diúltaíonn `install_ktls_stream` do láimhseálaithe nach srutha iad agus aistríonn sé go `install_ktls_key`; má éiríonn leis, déanann sé a dhícheall `TLS_TX_ZEROCOPY` (croíleacht `TLS_TX_ZEROCOPY_RO`, 5.19+) agus `TLS_RX_EXPECT_NO_PAD` (6.0+) a chumasú; ní chuireann diúltú i gcroíleachtaí seanraibh isteach ar an suiteáil.
- Innlín chomhartha ar leibhéal an phróiseas: ní dhéanann láimhneoir `sigaction` ach cuntas gineartha gan sioncán a mhéadú agus é a scríobh i léarscáilín cuimhnithe cláraithe; lachann `LinuxSignalState` seachadadh go bithí feichte de réir ghineartha; roinneann bunú `0 -> 1` agus athchóras `1 -> 0` díreach phróiseas amháin.
- Scaipeadh aon-thurais ar chomhadlann: déanann `read_dir_bulk` ciorcal ar `getdents64` ar dhiscríbhneoir comhadlainne amháin, agus úsáidtear `statx` ar an discríbhneoir céanna chun sonraí maitreata gach iontrála a chomhlánú; i gcroíleachtaí seanraibh, téitear ar ais go `fstatat`; athúsáidtear an buifer gairde ag gach snáithe agus ní dhéantar é a leithdháileáil ná a ghlanadh ach ar an gcéad uair. Déanann `volume_info` spás agus comhlánú litreacha móra/íseala a chinneadh trí `statfs` agus `FS_IOC_GETFLAGS`.
- Díorthú próiseas gan comhthuairc: déantar lorg slí, meascadh comhchionais, codú airm, deimhniú léarscáilíní oidhreacha agus snáithiú sruthanna caighdeánacha go léir roimh `fork`; úsáideann an gcléach gairí córais shábháilte comhartha asiontrónaí níos mó; filleann teip `execve` ar píopa earráide dúnta-ar-níbhéartú agus bailítear an gcléach.
- Cuimhne roinnte anonna shíolta: aicseann `shm_create` le `memfd_create` agus síollann le `F_SEAL_SHRINK`, ag seachaint coinbhlicthe ainmneacha `/dev/shm` agus fágáil crolachta; scrúdaíonn `shm_from_raw` bailíocht an léarscáilín sula nglacfar an óstáras.
- Éisteacht le monaithreoir amháin: ní bhíonn ag `LinuxDirWatch` ach fáin `inotify` neamhbhacach amháin agus comhartha faireachais croíleagáin amháin; parsáiltear ainm na himeachta de réir na mbaitheanna bunaidh; úsáideann `open_pidfd` agus `reap_pidfd` `pidfd` chun fanacht go scoirfeadh próiseas fo-chineáil, agus ar chroíleagáin sheanfhheidhmeacha níl ach filleadh ar `waitpid`. Cláraítear gach fanacht ar an láimhseáil chéanna ar leithligh; nuair a chuirtear deireadh leo, níl ach an clárú reatha á chur as feidhm; má bhíonn aistriú ceannais fógróireachta neamhiomlán, aistrítear é chuig an gcéad fhanaithe beo eile de réir an gcaintín cláraithe.

## Geataí gnaí

| Ainm gnaí    | Gnóthaí comhluaithe         | Cumas nua                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Gné bholgán réamhshocraithe | Gan ceann              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) agus an modúl `topo` (topail, nascadh le croí, `parse_cpu_list`, clog monatóireachta) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Gan ceann               | Modúl `ktls`: `SOL_TLS`, `TCP_ULP`, tairisigh `TLS_*`, struchtúir eochair taifeadaithe, `probe_kernel_tls`, `install_ktls_stream` agus `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` agus `POSIX_SUPPORTED` atá ardfholáirithe                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Ar thosaigh nach Linux iad, ní chompailtítear aon mhodúl; is féidir an crate a thógáil go gnáth, rud a chabhraíonn le seiceáil ghearrchúrsach ar an spás oibre go hiomlán.

## Leagan comhaid

- `src/lib.rs`: eagraíocht na módúil agus geataí gnaí.
- `src/topo.rs`: mascanna comhghaolmhóra, anailís sysfs ar chroíthe móra/beaga agus ar NUMA, nascadh le croí, `parse_cpu_list` aon-thuras le leithdháileadh nialasach, an CPU reatha, `LinuxTopo`, `LinuxClock` agus `mono_now_ns`.
- `src/eventfd.rs`: cruthú agus dréanadh cuntas cuimhnithe a roinntear idir an dá chúil Linux.
- `src/volume.rs`: gaeiméadracht bloic toirte agus scrúdú fálaithe uachtar/íochtar, a roinntear idir sganáil mhaisch chomhadlann agus scannán cónaithe.
- `src/ktls.rs`: tairisigh TLS an chroíleacain, struchtúir eochrach taifid, `probe_kernel_tls`, `install_ktls_stream` agus `install_ktls_key` (gné `ktls`).
- `src/signal.rs`: láimhneoir `sigaction`, slocaí léarscáilín cuimhnithe, áireamhán leibhéal an phróiseas agus láithne chomhartha（gné `signal`）.
- `src/fs_bulk.rs`: sganáil mhaisch `getdents64` agus meiteashonraí `statx`（gné `fs`）.
- `src/proc.rs`: díorthú `fork`/`execve` gan comhthuairc, liosta bháin léarscáilíní agus seachadadh comhartha（gné `proc`）.
- `src/shm.rs`: aicseáil, allmhaíocht agus mapáil chomhchúis roinnte shiolta `memfd`（gné `shm`）.
- `src/watch.rs`: monatóireacht ar eolaire le `inotify`, fanacht le scor próisis trí `pidfd` agus masc vótaíochta tuairisceora amh (gné `watch`); cruinníonn `drive_dir_watch`, `wait_proc_exit` agus `wait_raw_fd` na difríochtaí atá fágtha sa sreabhadh feithimh idir an dá chúlaobh Linux.
- `src/mount.rs`: grianghraf `/proc/self/mountinfo`, difríocht ordaithe agus monatóireacht naisc `LinuxMountWatch` (gné `watch`).

## Úsáid agus comhéagán

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Ní fhillíonn ach cearcalla loighciúla a cheadaíonn másc ghaolmhaireachta an néacleáin; tá srianta cpuset an ghoirtéire agus taskset éifeachtach go nádúrtha.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Ceanglaigh an tsnáithe reatha, agus déan léamh ar ais chun deimhniú.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Clog nánais aonairse; bunphointe ar bith; is féidir comparáid a dhéanamh le léamhanna ón gclog céanna amháin.
  let _now = mono_now_ns();
  Ok(())
}
```

### Toipeolaíocht agus clog

Fillíonn `probe_cpu_li` cearcalla loighciúla ceadaithe; cuimeann `LinuxTopo` agus `LinuxClock` `Topology` agus `Clock` de réir a chéile. Ceanglaíonn `pin_current` an tsnáithe; srianann `confine_current` an tsnáithe le grúpa cearc agus coimeáid sileasúl an scéimh; deimhníonn `pin_verify` trí léamh ar ais.

### TLS néacleáin

Tá `TlsCryptoInfo` agus eochracha taifid seolta agus fáilte arna n-eagrú de réir `linux/tls.h`; cachlaíonn `probe_kernel_tls` toradh aon thúscair amháin, seiceálann `install_ktls_stream` lámhach srutha ar dtús, agus ansin a shuiteálann `install_ktls_key` an eochair ar an socat.

### Breathnú comhadlann agus próisis

Cruthaíonn `LinuxDirWatch::open` éisteacht `inotify`; parsáiltear imeachtaí ag `drain_event_li` de réir na mbaitheanna bunaidh; fanann `open_pidfd` agus `reap_pidfd` go scoirfeadh próiseas fo-chineáil, agus ar chroíleagáin sheanfheidhmeacha níl ach filleadh ar `waitpid`. Nuair a dhúnfar láimhseáil atá ag fógróireacht ar fháin chomhroinnte, gheobhaidh sí spreagadh agus filleadh staid dúnta; déantar an fhaireachtas croíleagáin a dhíchlárú sula mbíonn aon chur i gcrích spreagtha á dhéanamh, agus má athosclaítear faireachtas ar an gcosán céanna laistigh den chur i gcrích, fanann sé bailí.

### Cuimhne roinnte

Aicseann `shm_create` le `memfd_create` agus síollann le `F_SEAL_SHRINK`; deimhníonn `shm_from_raw` bailíocht an léarscáilín roimh óstáras a ghabháil.

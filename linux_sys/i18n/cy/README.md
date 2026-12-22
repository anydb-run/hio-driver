# hio_linux_sys

Sylfaen rhinnydd systemau penodol-Linux ar gyfer amrediad hio, a rannir gan gefn cwblhau `io_uring` a chefn barod `epoll`: archwilio topled, cloc monotonig, craidd TLS, gwehidi mas ar directorïau, deilliad broses, stôr gyffredinol enwau, peiriain signalau, ac golygu ffeiliau a brosesau seiliedig ar `inotify` a `pidfd`.

Mae mecanyddiau cwblhau'r ddau grefn Linux yn wahanol, ond mae'r galwadau system dan eu gwynt bron yn union yr un fath. Mae canoli'r rhinnyddion hyn mewn un lle, mae cefnau'n cadw cylchoedd digwyddiad a chydlyniadau cymeriadau yn unig, ac mae gwahaniaethau craidd yn cael eu mynegi drwy `cfg` a gataidd nodweddion.

## Nodweddion craidd

- Caiff topled ei darllen i'r unwaith: nid yw `probe_cpu_li` ond yn darllen gorchuddau hybyddraeth a phriodweddau sysfs a adroddir gan y craidd; mae cyfyngiadau cpuset gwrthrychau a `taskset` yn gweithredu'n naturiol; caiff cernyn mawr/llai, nodedd NUMA a grwpiau cernyn un SMT eu dadansoddi gyda' i gyd, ac mae `LinuxTopo` a `LinuxClock` yn gweithredu `Topology` a `Clock` yn uniongyrchol.
- Caiff pinio CPU a chloc eu gwahanu: mae `pin_current` yn gosod gorchudd hybyddraeth a pholis stôr, mae `confine_current` yn cyfyngu thred i grŵp o GPs a'n cadw hyblygrwydd sefydlu, mae `pin_verify` yn ail-archwilio a yw'r thred cyfredol wedi'i binio at GB targed yn unig, ac mae `mono_now_ns` yn darllen nanomodrion `CLOCK_MONOTONIC`.
- Mae TLS craidd yn mapio ABI craidd fel y mae: mae `TlsCryptoInfo` a'r tri strwythur allwedd record wedi'u trefnu bwt am fwt yn ôl `linux/tls.h`, gyda maint, cydbwysedd ac ymestyniad yn cael eu gwirio gan weithredau cyfnod cyfansoddi; caiff bythodau allwedd eu sero trwy sgrifennu volatile wrth ddadgysylltu. Mae `probe_kernel_tls` yn cau canlyniad archwilio unwaith o fewn proses; mae `install_ktls_stream` yn gwrthod handle anllif ac yn pasio at `install_ktls_key`, ac ar lwyddiant mae'n ceisio agor `TLS_TX_ZEROCOPY` (craidd `TLS_TX_ZEROCOPY_RO`, 5.19+) a `TLS_RX_EXPECT_NO_PAD` (6.0+); nid yw gwrthod gan gweithgareddau craidd hyn yn effeithio ar osod.
- Peiriain signalau lefel broses: nid yw prorydd `sigaction` ond yn cynyddu cyfrif cenhedlaeth heb law ac yn ysgrifennu i ddisgrifion gofrydd wedi'u cofrestro; mae `LinuxSignalState` yn lathro cyflwyno i bitau ar y gweithio yn ôl cenhedlaeth, ac mae gosod `0 -> 1` a chynullu `1 -> 0` yn rhannu gweithrediad broses unigol.
- Gweithgynhyrddiad cyfeiriadur un tro: mae `read_dir_bulk` yn cylchdroi `getdents64` ar ddisgrifwr cyfeiriadur unigol, gan ddefnyddio `statx` ar yr un disgresifwr i lenwi metadata pob cofnod, gyda gweithgareddau craidd hyn yn ymddisoddi i `fstatat`; mae bwyllgennin bach yn cael eu hailddefnyddio yn lleol thŵn, a dim ond ar y ddarostyngiad cyntaf eu dosbarthu a'u sero. Mae `volume_info` yn penderfynu gofod a phlygu cymeriannau trwy `statfs` a `FS_IOC_GETFLAGS`.
- Deilliad broses heb wrthdaro: caiff chwilio llwybr, cyfuno amgylchyn, codi paramedrau, dilysu disgrifion etifeddwch a rhwydro llifon safonol eu cwblhau cyn `fork`; nid yw broses fer ond yn defnyddio galwadau system ddiogel signalau anghydlynol, ac mae methiant `execve` yn cael ei ddychwelyd trwy bibell gwall close-on-exec ac yn casglu'r broses fer.
- Stôr gyffredinol enwau wedi'i siglau: mae `shm_create` yn dosbarthu drwy `memfd_create` ac yn siglau gyda `F_SEAL_SHRINK`, osgoi gwrthdaro enw `/dev/shm` a thueddiad difrod; mae `shm_from_raw` yn archwilio dilysrwydd disgrifion cyn cymeryd eiddo.
- Gwrando un ddeilliadur: mae `LinuxDirWatch` yn dal dim ond un ddeilliadur `inotify` heb rwystro ac un nodiannydd gwylio'r kernel, ac mae enwau digwyddiadau yn cael eu dehongli yn ôl y byciau gwreiddiol; mae `open_pidfd` a `reap_pidfd` yn defnyddio `pidfd` i aros nes i brosesau plentyn orffen, ac mae kernel hynol yn dychwelyd at `waitpid`. Mae arosoedd lluosog ar yr un llwybr yn cael eu cofrestru ar wahân, ac mae canslo yn diddymu'r cofrestriad presennol yn unig; pan nad yw trosglwyddo arweinyddiaeth arolygu wedi cwblhau, caiff y token cofrestredig ei drosglwyddo i'r arosyn nesaf sydd yn dal i fyw.

## Gataidd nodweddion

| Enw nodwedd    | A agor ynghyd         | Gallu newydd                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Nodwedd ddefail wag | Dim | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) a modul `topo` (topoleg, rhwymo craidd, `parse_cpu_list`, cloc unigrymus) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Dim               | Modul `ktls`: `SOL_TLS`, `TCP_ULP`, cysonion `TLS_*`, strwythurau allwedd record, `probe_kernel_tls`, `install_ktls_stream` a `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` a'r `POSIX_SUPPORTED` a ail-allforiwyd                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Nid yw targedau nad ydynt yn Linux yn llunio unrhyw fodiwl; mae'r crate yn dal i adeiladu fel arfer, er mwyn hwyluso archwiliad tafelli ar draws y gweithle cyfan.

## Drefn ffeiliau

- `src/lib.rs`: trefn modïau a gataidd nodweddion.
- `src/topo.rs`: màs affinedd, dosrannu creiddiau mawr/bach a NUMA o sysfs, pinio creiddiau, `parse_cpu_list` un pas heb ddyrannu, y CPU cyfredol, `LinuxTopo`, `LinuxClock` a `mono_now_ns`.
- `src/eventfd.rs`: creu a gollwng cyfrifwyr gofrydd a rannir gan y ddau grefn Linux.
- `src/volume.rs`: geometreg bloc cyfwng ac archwilio plygu caplusrwydd, i'w rhannu gan wehidi mas directorïau a lluniau gosod.
- `src/ktls.rs`: cysonion TLS y cnewyllyn, strwythurau allwedd cofnod, `probe_kernel_tls`, `install_ktls_stream` a `install_ktls_key` (nodwedd `ktls`).
- `src/signal.rs`: prorydd `sigaction`, sleo disgrifion gofrydd, cyfrifiadur lefel broses a llawysgriftau signalau (nodwedd `signal`).
- `src/fs_bulk.rs`: gwehidi mas `getdents64` a metadat `statx` (nodwedd `fs`).
- `src/proc.rs`: deilliad heb wrthdaro `fork`/`execve`, rhestr wen disgrifion a chynullu signalau (nodwedd `proc`).
- `src/shm.rs`: dosbarthu, mewnforio a mapio stôr gyffredinol siglawd `memfd` (nodwedd `shm`).
- `src/watch.rs`: monitro cyfeiriadur `inotify`, aros am derfyniad proses `pidfd` a masg polio disgrifydd crai (nodwedd `watch`); mae `drive_dir_watch`, `wait_proc_exit` a `wait_raw_fd` yn crynhoi'r gwahaniaethau olaf sydd ar ôl yn y llif aros rhwng y ddau gefn Linux.
- `src/mount.rs`: ciplun o `/proc/self/mountinfo`, gwahaniaeth wedi'i drefnu a gwylio mowntio `LinuxMountWatch` (nodwedd `watch`).

## Defnydd a rhyngwyneb

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Nid yw ond yn dychwelyd cernynau logicol a ganiatir gan gorchudd hybyddraeth y craidd; mae cpuset gwrthrychau a taskset yn gweithredu'n naturiol.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Bino'r thred cyfredol, ac ail-darllen i ddilysu.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Cloc nanomodrion monotonig, tarddiad unrhyw, dim ond i'w chymharu ag arddangosion yr un cloc.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topled a chloc

Mae `probe_cpu_li` yn dychwelyd cernynau logicol a ganiatir; mae `LinuxTopo` a `LinuxClock` yn gweithredu `Topology` a `Clock` yn unigol. Mae `pin_current` yn binio thred, mae `confine_current` yn cyfyngu thred i grŵp o geryn a'n cadw hyblygrwydd sefydlu, mae `pin_verify` yn ail-darllen i ddilysu.

### Craidd TLS

Mae `TlsCryptoInfo` a'r allweddi cofnod anfon/derbyn yn dilyn cynllun `linux/tls.h`; mae `probe_kernel_tls` yn cadw canlyniad un prawf mewn cache; mae `install_ktls_stream` yn dilysu'r ddolen ffrwd yn gyntaf, ac yna mae `install_ktls_key` yn gosod yr allwedd ar y soced.

### Golygu directorïau a brosesau

Mae `LinuxDirWatch::open` yn creu gwrando `inotify`, ac mae `drain_event_li` yn dehongli digwyddiadau yn ôl y byciau gwreiddiol; mae `open_pidfd` a `reap_pidfd` yn aros nes i brosesau plentyn orffen, ac mae kernel hynol yn dychwelyd at `waitpid`. Pan fydd llwybr sy'n arolygu ddeilliadur cydweithredol yn cael ei gau, bydd yn derbyn ysgytwad ac yn dychwelyd cyflwr cau; mae dadgofrestru'r gwylio'r kernel yn digwydd cyn unrhyw alwad yn ôl ysgytwad, ac mae ailagor y gwylio ar yr un llwybr o fewn yr alwad yn ôl yn ei gadw'n ddilys.

### Stôr gyffredinol

Mae `shm_create` yn dosbarthu drwy `memfd_create` ac yn siglau gyda `F_SEAL_SHRINK`, mae `shm_from_raw` yn dilysu dilysrwydd disgrifion cyn cymeryd eu gweithrediad.

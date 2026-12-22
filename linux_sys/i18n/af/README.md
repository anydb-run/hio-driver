# hio_linux_sys

Die Linux-opsione stelselprimitiefbasis van hio se loopstelsel, gedeel deur `io_uring`-voltooi-tipe en `epoll`-gereed-tipe agterkante: topologie-ontdekking, monoton klok, kernel TLS, gidsmassaskandering, prosesaanmaai, anonieme gedeelde geheue, sein-enjin, asook `inotify`- en `pidfd`-gebaseerde lêer- en prosesaandag.

Die voltooi-meganismes van die twee Linux-agterkante verskil, maar die onderliggende stelselaanroepe is byna identies. Hierdie primitiewe word by een plek sentraal geplaas; die agterkant behou slegs die gebeurtenislus en kontrakbinding, en kernerlvarkomstes word deur `cfg` en fiksiegatkontrole uitgedruk.

## Kernkenmerke

- Topologie word in een leessiklus voltooi: `probe_cpu_li` lees slegs die deur die kernel gerapporteerde affine-maske en sysfs-eienskappe; houer-cpuset- en `taskset`-beperkings tree outomaties in; groot- en kleinkerne, NUMA-nodes en SMT-same-kernelgroepe word saam ontleed; `LinuxTopo` en `LinuxClock` implementeer `Topology` en `Clock` direk.
- Kernbind en klok is geskei: `pin_current` stel die affine-maske en geheue-strategie in; `confine_current` beperk die draad tot 'n groep CPU's en behou skeduleringsbuigsaamheid; `pin_verify` herbevestig of die huidige draad slegs aan die teiken-CPU gebind is; `mono_now_ns` lees `CLOCK_MONOTONIC`-nanosekondes.
- Kernel TLS karteer die kernel-ABI soos dit is: `TlsCryptoInfo` en die drie rekordse sleutelstrukture word volgens `linux/tls.h` byte-vir-byte gerangskik; grootte, uitlyning en verskuiwing word deur kompileringstyd-asseverasies gevalideer, en sleutelbytes word tydens dekonstruksie met `volatile`-skrywings op nul gestel. `probe_kernel_tls` kas die opsporingsresultaat eenmalig per proses; `install_ktls_stream` verwerp nie-stroomhandvatsels en oorgee dan na `install_ktls_key`, wat na sukses op beste-effek-basis `TLS_TX_ZEROCOPY` (kernel se `TLS_TX_ZEROCOPY_RO`, 5.19+) en `TLS_RX_EXPECT_NO_PAD` (6.0+) aktiveer; weiering deur ouer kernels beïnvloed nie die installasie nie.
- Prosedegradese sein-enjin: die `sigaction`-verwerker verhoog slegs die onvergrendel generasieteller en skryf na die geregistreerde wek-deskriptor; `LinuxSignalState` latch die lewering per generasie na 'n onafgehandelde bit; `0 -> 1`-installasie en `1 -> 0`-herstel deel 'n enkele prosedehandling.
- Eéndeurloop-katalogusskandering: `read_dir_bulk` roep `getdents64` in 'n lus op een katalogusbeskrywer toe en vul metadata vir elke item aan met `statx` op dieselfde beskrywer; op ouer kernels val dit terug op `fstatat`. Die batchbuffer word deur 'n draadlokale hergebruik en word slegs die eerste keer toegewys en op nul gestel. `volume_info` bepaal beskikbare ruimte en hoof-/kleinkas-samenvouing met `statfs` en `FS_IOC_GETFLAGS`.
- Vry-van-ras prosesaanmaai: pagsoek, omgewingsamevoeging, parameter-kodering, geërfde deskriptor-verifikasie en standaarstroom-bedraging word almal voor `fork` voltooi; die kindproses gebruik slegs asinhron seineveilige stelselaanroepe; 'n `execve`-mislukking word via 'n close-on-exec foutbuis teruggevoer en die kindproses word herstel.
- Geverselle anonieme gedeelde geheue: `shm_create` verseer met `memfd_create` en verseël met `F_SEAL_SHRINK`, wat `/dev/shm`-naamkollies en val-residue voorkom; `shm_from_raw` toets die deskriptor se geldigheid voordat eigendom oorgeneem word.
- Enkeldeskriptor-luister: `LinuxDirWatch` handhaaf slegs een nie-blokkerende `inotify`-deskriptor en een kern waakidentifikator; gebeurtenisname word volgens die oorspronklike grepe ontleed; `open_pidfd` en `reap_pidfd` gebruik `pidfd` om op die afloop van subprosesse te wag, ouer kerne val terug op `waitpid`. Verskeie wagoperasies op dieselfde hanteerder word elk afsonderlik aangeteken; kansellasie trek slegs die huidige aanmelding terug; solank die oordrag van opsporingsleierskap nog nie voltooi is nie, word dit volgens die aanmeldtoken aan die volgende lewende wagter oorgedra.

## Fiksiegatkontrole

| Fiksienaam    | Vergeselende aktivering         | Nuwe vaardigheid                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Verstek-lege eienskap | Geen              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) en die `topo`-module (topologie, kernbinding, `parse_cpu_list`, monotoonklok) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Geen               | `ktls`-module: `SOL_TLS`, `TCP_ULP`, `TLS_*`-konstantes, rekordse sleutelstrukture, `probe_kernel_tls`, `install_ktls_stream` en `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` en die heruitgevoerde `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Vir nie-Linux-doelwitte word geen module gekompileer nie; die crate kan steeds normaal gebou word, wat snyplaatkontroles oor die hele werkruimte vergemaklik.

## Lêer-uitleg

- `src/lib.rs`: Moduulorganisasie en fiksiegatkontrole.
- `src/topo.rs`：affiniteitsmaskers, ontleeding van sysfs-grootkern en NUMA, kernbinding, `parse_cpu_list` met nul-toewysing in een deurloop, die huidige CPU, `LinuxTopo`, `LinuxClock` en `mono_now_ns`.
- `src/eventfd.rs`: Wekker-teller-skep en -ontleeg, gedeel deur beide Linux-agterkante.
- `src/volume.rs`: Volume-blokgeometrie en grootte-kleinletters-opsaming-ontdekking, gebruik deur gidsmassaskandering en bergingsnapskoot.
- `src/ktls.rs`：kern-TLS-konstantes, rekordsleutel-struktuur, `probe_kernel_tls`, `install_ktls_stream` en `install_ktls_key` (`ktls`-kenmerk).
- `src/signal.rs`: `sigaction`-verwerker, wek-deskriptorskuf, prosedegradese register en sein-handvatsels (`signal`-fiksie).
- `src/fs_bulk.rs`: `getdents64`-massaskandering en `statx`-metadata (`fs`-fiksie).
- `src/proc.rs`: Vry-van-ras `fork`/`execve`-aanmaai, deskriptor-wyslys en sein-lewering (`proc`-fiksie).
- `src/shm.rs`: `memfd`-verseëlde gedeelde geheue toewysing, invoer en uitwerking (`shm`-fiksie).
- `src/watch.rs`: `inotify`-gidsmonitering, `pidfd`-prosesbeëindigingwag en rou-beskrywer-peilingmasker (`watch`-kenmerk); `drive_dir_watch`, `wait_proc_exit` en `wait_raw_fd` versamel die oorblywende verskille in die wagvloei tussen twee Linux-agterkante.
- `src/mount.rs`：`/proc/self/mountinfo`-skoonbeeld, gesorteerde verskille en `LinuxMountWatch`-monitering van montering (`watch`-kenmerk).

## Gebruik en koppelvlak

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Stel slegs logiese kerne wat deur die kernel affine-maske toegelaat word terug; houer-cpuset en taskset tree outomaties in.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Bind die huidige draad en lees terug om te verifieer.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monoton nanosekondeklok; oorsprong willekeurig, slegs vergelykbaar met leesings van dieselfde klok.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologie en klok

`probe_cpu_li` stel die toegelate logiese kerne terug; `LinuxTopo` en `LinuxClock` implementeer onderskeidelik `Topology` en `Clock`. `pin_current` bind die draad; `confine_current` beperk die draad tot 'n groep kerne en behou skeduleringsbuigsaamheid; `pin_verify` lees terug om te verifieer.

### Kernel TLS

`TlsCryptoInfo` en die stuur- en ontvangsrekordsleutels volg die uitleg van `linux/tls.h`; `probe_kernel_tls` kas die resultaat van een ondersoek, `install_ktls_stream` verifieer eers die stroomhandvat, en `install_ktls_key` installeer dan die sleutel op die sokkel.

### Gids- en prosesaandag

`LinuxDirWatch::open` skep `inotify`-luistering, en `drain_event_li` ontleed gebeurtenisse volgens die oorspronklike grepe; `open_pidfd` en `reap_pidfd` wag op die afloop van subprosesse, ouer kerne val terug op `waitpid`. Wanneer 'n hanteerder wat 'n gedeelde deskriptor besig is om op te spoor, gesluit word, ontvang dit 'n ontwakingsboodskap en gee die afgeslote toestand terug; die ontkoppel van die kernluistering vind voor enige ontwakings terugroepfunksies plaas, en die heropen van die luistering vir dieselfde pad binne die terugroep bly geldig.

### Gedeelde geheue

`shm_create` verseer met `memfd_create` en verseël met `F_SEAL_SHRINK`; `shm_from_raw` verifieer geldigheid voordat die deskriptor se eigendom oorgeneem word.

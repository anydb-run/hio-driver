# hio_linux_sys

Baza bingehîn a pirr-çavkaniyên sîstemê yên tenê Linux ê ji bo dema çalakkirina hio, ku bi hev re ji aliyê paşxaneyê `io_uring` (têkçûn) û paşxaneyê `epoll` (amadebûn) ve tê parvekirin: şopandina topoloxiyê, saeta monoton, TLS-a navxweyî, lêzkirina pergalan bi karanîna pir, çêkirina pêvajo, bîrxaniya hevbeş a bênav, motorê sînyalan, û guhdarîkirina pel û pêvajo bi bingeha `inotify` û `pidfd`.

Mekanîzmaya qedandina du paşxaneyên Linux cuda in, lê banga sîstemê yên binê nêzîkî wek hev in. Ev pirr-çavkanî di cihê yek de tên komkirin, paşxane tenê xelelê bûyeran û girêdana peymanê dihêlin, cûdahiya navxweyî ji hêla `cfg` û girtina taybetmendiyan ve tê diyarkirin.

## Taybetmendiyên Bingehîn

- Topoloxî bi carekê tê xwendin: `probe_cpu_li` tenê maska nêzîkbûnê ya ku navxweyî dibêje û taybetmendiyên sysfs dixwîne, sînorkirinên cpuset a konteynerê û `taskset` bi xweber bandor dikin; kerên mezin û biçûk, node-ên NUMA û koma kerên SMT bi hev re tên şîrovekirin, `LinuxTopo` û `LinuxClock` rasterast `Topology` û `Clock` pêk tînin.
- Girandina kerê ji saetê veqetandin: `pin_current` maska nêzîkbûnê û polîtîkaya bîrxanê danîn, `confine_current` hilberê di ser komek CPU de sînorkir û nermiya rêzkirinê parast, `pin_verify` dîsa kontrola kir ka hilbera niha tenê li CPU-ya armancê gihîştî ye, `mono_now_ns` nanosecan `CLOCK_MONOTONIC` dixwîne.
- TLS-ê navokê bi awayekî rasterast ABI-ya navokê nexş dike: `TlsCryptoInfo` û sê strukturên mifteyên tomaran li gorî `linux/tls.h` bi byte bi byte tên rêzkirin; pîvan, hevahengî û dûrbûn bi îdiayên dema derbirînê tên piştrastkirin, û byteyên mifteyê di dema hilweşandinê de bi nivîsandina volatile tên sifirkirin. `probe_kernel_tls` encama keşfê carekê di nav pêvajoyê de di cache de diparêze; `install_ktls_stream` piştî redkirina handle-ên ne-streamî kar radigihîne `install_ktls_key`, û piştî serkeftinê hewl dide `TLS_TX_ZEROCOPY` (navok: `TLS_TX_ZEROCOPY_RO`, 5.19+) û `TLS_RX_EXPECT_NO_PAD` (6.0+) çalak bike; redkirina ji aliyê navokên kevn ve bandorê li sazkirinê nake.
- Motorê sînyalên asteya pêvajo: hilgênera `sigaction` tenê hejmarbixa bê-dor a nifşê zêde dike û di deskriptora vekirinê ya qeydkirî de dinivîse; `LinuxSignalState` li gorî nifşê radestkirinê li bitê çawa-çêtînê digire, sazkirina `0 -> 1` û veguherandina `1 -> 0` bûyerê pêvajo-tekane parve dikin.
- Skaneka tenê ya peldankê: `read_dir_bulk` li ser yek descriptor-a peldankê `getdents64` bi çerx dixebitîne; her entry bi `statx` li ser heman descriptor metadata temam dike; ji bo navokên kevn `fstatat` tê bikaranîn. Buffer-a batchê ji aliyê thread-local ve ji nû ve tê bikaranîn, tenê di careka pêşîn de tê veqetandin û sifirkirin. `volume_info` bi `statfs` û `FS_IOC_GETFLAGS` cihê depokirinê û rewşa mezin-kîçikî a navan diyar dike.
- Çêkirina pêvajo ya bê-şer: lêzkirina rêyê, tevlihevkirina jîngehê, kodkirina parametreyan, kontrolkirina deskriptorên mîras û girandina herêmên standard hemû berî `fork` tên qedandin; pêvajoya zarok tenê banga sîstemê yên asînkron û ewle li hember sînyalan bikar tîne, têkçûna `execve` bi boriya xeletiyê ya close-on-exec dîvê tê vegerandin û pêvajoya zarok tê berhevkirin.
- Bîrxaniya hevbeş a bênav a mûhrkirî: `shm_create` bi `memfd_create` cihê bîr xweş û bi `F_SEAL_SHRINK` mûhr dike, ji nûbûna navê `/dev/shm` û bîna qelsiyê dûr dike; `shm_from_raw` berî stûna dewlemendiya xwe, karîgeriya deskriptorê dîsa lêkolîn dike.
- Çavdêrîya descrîptorê yekane: `LinuxDirWatch` tenê yek descrîptora `inotify` ya ne-blok û nîşana yek watch a kernelê digire; navên bûyeran li ser bîta orîjînal tên parçekirin; `open_pidfd` û `reap_pidfd` bi `pidfd` re ji berdana zarok-procesan çavdêrî dikin, li ser kernelên kevn dîsa `waitpid` tên bikaranîn. Çend çavdêrî li ser heman destgîrî her yek bi serê xwe dike nîşan; betalkirin tenê vê nîşanê dibêje; dema veguhastina serokatiya polîngê nehatine temamkirin, li gorî nîşana tokeyê dide çavdêrkirina jiyayî ya paşê.

## Girtina Taybetmendiyan

| Navê taybetmendiyê | Wekî hev vekirî | Hêza zêde |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Taybetmendiya vala ya bingehîn | Na              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) û moduleya `topo` (topoloji, bind-core, `parse_cpu_list`, saeta monotonic) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls`    | Na               | Moduleya `ktls`：`SOL_TLS`、`TCP_ULP`、sabîtên `TLS_*`、avahiya mifteya tomaran、`probe_kernel_tls`、`install_ktls_stream` û `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`、`shm_create`、`unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`、`hio_slab`、`parking_lot` | `LinuxSignal`、`LinuxSignalState` û `POSIX_SUPPORTED` ku ji nû ve tê derxistin                    |
| `watch`   | `hio_posix`, `ihash`, `hio_slab` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

Ji bo armancên ne-Linux tu modul nayê berhevkirin，crate dîsa jî dikare bi awayekî normal were avakirin，da ku kontrolkirina perçeyan li seranserê workspaceê hêsan bibe。

## Rêzkirina Pelan

- `src/lib.rs`: rêzkirina modûlan û girtina taybetmendiyan.
- `src/topo.rs`：maskeya nêzîkbûnê、şîrkirina navokên mezin/bîçûk ên sysfs û NUMA、girêdana navokan、`parse_cpu_list` ya derbasa yekane ya bê veqetandinê、CPUya heyî、`LinuxTopo`、`LinuxClock` û `mono_now_ns`。
- `src/eventfd.rs`: çêkirin û valakirina hejmarbixa vekirinê ya ku ji hêla her du paşxaneyên Linux ve tê parvekirin.
- `src/volume.rs`: cihêbûna blokên qertelê û lêzkirina tevgera mezin-biçûk, ji bo lêzkirina pergalan bi karanîna pir û çêketina mûşekira barkirinê tê parvekirin.
- `src/ktls.rs`：sabîtên TLS yên kernelê、avahiya mifteya tomaran、`probe_kernel_tls`、`install_ktls_stream` û `install_ktls_key`（taybetmendiya `ktls`）。
- `src/signal.rs`: hilgênera `sigaction`, cihên deskriptora vekirinê, qayda-navxweyî ya asteya pêvajo û destgira sînyalên (taybetmendiya `signal`).
- `src/fs_bulk.rs`: lêzkirina `getdents64` ya bi karanîna pir û metadata ya `statx` (taybetmendiya `fs`).
- `src/proc.rs`: çêkirina `fork`/`execve` ya bê-şer, lîsteya spakirina deskriptoran û radestkirina sînyalan (taybetmendiya `proc`).
- `src/shm.rs`: danîn, kişandin û xêzkirina bîrxaniya hevbeş a mûhrkirî ya `memfd` (taybetmendiya `shm`).
- `src/watch.rs`: guhdarîkirina rêgezê ya `inotify`, li benda derketina pêvajoyê ya `pidfd` û maskeya pollkirinê ya deskrîptora xav (taybetmendiya `watch`); `drive_dir_watch`, `wait_proc_exit` û `wait_raw_fd` cudahiyên pêvajoya bendewariyê yên ku tenê di her du paşperdeyên Linux de mane kom dikin.
- `src/mount.rs`：snapshota `/proc/self/mountinfo`、cudahiya rêzkirî û guhdarîkirina montajê bi `LinuxMountWatch`（taybetmendiya `watch`）。

## Bikaranîn û Navber

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Tenê kera lojîk a ku maska nêzîkbûna navxweyî dihêlê vedigere, cpuset a konteynerê û taskset bi xweber bandor dikin.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Hilbera niha dişopîne û bi xwendina dîsa kontrol dike.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Saeta monoton a nanosecan, xala eslê xwe erê, tenê dikare bi xwendina heman saetê were berawirdkirin.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topoloxî û Saet

`probe_cpu_li` kera lojîk a destûrkirî vedigere; `LinuxTopo` û `LinuxClock` bi serê xwe `Topology` û `Clock` pêk tînin. `pin_current` hilberê dişopîne, `confine_current` hilberê di ser komek keran de sînorkir û nermiya rêzkirinê parast, `pin_verify` bi xwendina dîsa kontrol dike.

### TLS-a Navxweyî

`TlsCryptoInfo` û mifteyên tomarên wergirtin û şandinê li gorî rêzkirina `linux/tls.h` tên saz kirin，`probe_kernel_tls` encama yek car tespîtkirinê di cache de diparêze，`install_ktls_stream` pêşî handleya herikînê kontrol dike，paşê `install_ktls_key` mifteyê li ser soketê saz dike。

### Guhdarîkirina Pergalan û Pêvajo

`LinuxDirWatch::open` `inotify` çavdêrîyê çêdike, `drain_event_li` bûyeran li ser bîta orîjînal parçe dike; `open_pidfd` û `reap_pidfd` ji berdana zarok-procesan çavdêrî dikin, li ser kernelên kevn dîsa `waitpid` tên bikaranîn. Dema destgîrîya ku descrîptora parûve di-polîne hatiye girtin, dirandin werdigire û rewşa girtî vedigerîne; veqetandina çavdêrîya kernelê berî her callbacka dirandinê ye; çavdêrîya heman rêyê ya di callback de nû hatî vekirin bi bandor dimîne.

### Bîrxaniya Hevbeş

`shm_create` bi `memfd_create` cihê bîr xweş û bi `F_SEAL_SHRINK` mûhr dike, `shm_from_raw` berî stûna deskriptorê karîgeriyê kontrol dike.

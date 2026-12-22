# hio_linux_sys

La Linux-ekzema bazo de sistempaj primumoj por la hio-rulumtempo, komune uzata de la `io_uring`-kompletiga fono kaj la `epoll`-preta fono: topologia detektado, monotona horloĝo, nuklea TLS, grupdosieruma skanado, proceza forigo, anona komuna memoro, signala motoro, kaj dosiera kaj proceza viglilado bazita sur `inotify` kaj `pidfd`.

La kompletigaj mekanismoj de la du Linux-fonoj diferas, sed la subaj sistemapeloj estas preskaŭ samaj. Tuj primumojn oni kunigas en unu loko; la fonoj tenas nur la eventaĉan cirkon kaj kontrakta ligo, kaj la nukleajn diferencojn esprimas `cfg` kaj trajta portalo.

## Nuklejaj ecoj

- Topologio estas unufoje legita: `probe_cpu_li` nur legas la nukle raportitan afinitetan maskon kaj sysfs-aj atributoj; la kontenera cpuset kaj `taskset`-limoj nature validas; grandaj kaj malgrandaj nukleoj, NUMA-nodoj kaj SMT-samnukleaj grupoj estas konjunkce analizitaj; `LinuxTopo` kaj `LinuxClock` rekte implementas `Topology` kaj `Clock`.
- Nukle-ligado kaj horloĝo estas apartigitaj: `pin_current` metas la afinitetan maskon kaj memortradicion, `confine_current` limas la ŝnuraton al grupo da CPU-oj kaj tenas agendotradiceblecon, `pin_verify` rekonfirmas ĉu la nuna ŝnurato estas nur ligita al la celo-CPU, `mono_now_ns` legas `CLOCK_MONOTONIC` nanosekundojn.
- La kerna TLS rekte mapas la kernan ABI: `TlsCryptoInfo` kaj la tri strukturoj de registroŝlosiloj estas aranĝitaj baiton post baiton laŭ `linux/tls.h`; iliaj grandeco, alineo kaj ofsetoj estas kontrolataj per kompiltaj asertoj, kaj la ŝlosilaj baitoj estas nuligitaj per volatile-skribo dum malkonstruado. `probe_kernel_tls` kaŝmemoras unufoje la detektadrezulton ene de la procezo; `install_ktls_stream` rifuzas nefluajn pritraktantojn kaj transdonas al `install_ktls_key`; post sukceso ĝi klopodas aktivigi `TLS_TX_ZEROCOPY` (kerna `TLS_TX_ZEROCOPY_RO`, 5.19+) kaj `TLS_RX_EXPECT_NO_PAD` (6.0+); rifuzo de malnovaj kernoj ne influas la instaladon.
- Proceza nivela signala motoro: la `sigaction`-traktanto nur incrementas senŝlosilan generacian nombro-n kaj skribas en registritan vek-deskriptoron; `LinuxSignalState` laŭ generacio ŝlosas la liveron al atenda bito; `0 -> 1` instalo kaj `1 -> 0` restaŭro komunas unu procezan traktadon.
- Unufoja direktora skano: `read_dir_bulk` cirklas `getdents64` sur unu direktora pritraktanto, kaj por ĉiu eniro kompletigas metadatumojn per `statx` sur la sama pritraktanto; ĉe malnovaj kernoj ĝi retroiras al `fstatat`. La amas-bufero estas reakirata laŭtempe kaj estas asignata kaj nuligata nur unufoje. `volume_info` determinas la disponeblan spacon kaj la sakomfaldadon per `statfs` kaj `FS_IOC_GETFLAGS`.
- Senkonkurenca proceza forigo: vojaĉa serĉo, ambienta kunfando, argumenta kodigo, hereda deskriptora kontrolo kaj norma flu-alkroĉo estas ĉiuj finitaj antaŭ `fork`; la infana procezo nur uzas asinkron-signal-sekurajn sistemapelojn; `execve`-fiasko estas retrosendita per close-on-exec-erara tubo kaj la infana procezo estas rekuperita.
- Sigilita anona komuna memoro: `shm_create` allokas per `memfd_create` kaj sigilas per `F_SEAL_SHRINK`, evitante `/dev/shm`-nomkonegojn kaj kraŝ-restaĵojn; `shm_from_raw` detektas deskriptoran validecon antaŭ preni posedaĵon.
- Unu-priskribila rigardado: `LinuxDirWatch` tenas nur unu neblokadan `inotify`-priskribilon kaj unu kerna rigardmarkilon; eventonomoj analizatas laŭ krudaj bajtoj. `open_pidfd` kaj `reap_pidfd` atendas per `pidfd` la finon de infana procezo; malnova kerno reiras al `waitpid`. Pluraj atendoj sur la sama pozo registriĝas aparte; nuligo rezilias nur la ĉi-rangan registradon; kiam la transigo de pola gvidado ne finiĝis, transigi per registra tokeno al la sekva vivanta atendanto.

## Trajta portalo

| Trajtnomo    | Kunŝaltataj         | Nova kapableco                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Defaŭlta malplena funkcio | Neniu              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) kaj la modulo `topo` (topologio, kernoligo, `parse_cpu_list`, monota horloĝo) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Neniu               | Modulo `ktls`: `SOL_TLS`, `TCP_ULP`, konstantoj `TLS_*`, strukturoj de registroŝlosiloj, `probe_kernel_tls`, `install_ktls_stream` kaj `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` kaj la reekspedita `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Por ne-Linuxaj celoj neniu modulo estas kompilita; la crate tamen restas normale konstruebla, kio faciligas kontroladon per tranĉado de la tuta laborspaco.

## Dosieraro

- `src/lib.rs`: modula organizado kaj trajta portalo.
- `src/topo.rs`: afinecaj maskoj, analizo de sysfs pri grandaj kaj malgrandaj kernoj kaj NUMA, kernoligo, unufoja nula-alloka `parse_cpu_list`, la nuna CPU, `LinuxTopo`, `LinuxClock` kaj `mono_now_ns`.
- `src/eventfd.rs`: vekanta kontatoro kreo kaj malplenalado komune uzata de la du Linux-fonoj.
- `src/volume.rs`: voluma blokgeometrio kaj grandmalgranda faldodetekto, por grupdosieruma skanado kaj mont-snapŝuto komune.
- `src/ktls.rs`: konstantoj de kerna TLS, strukturoj de registroŝlosiloj, `probe_kernel_tls`, `install_ktls_stream` kaj `install_ktls_key` (funkcio `ktls`).
- `src/signal.rs`: `sigaction`-traktanto, vek-deskriptora spaco, proceza nivela registro kaj signala poŝeno (`signal`-trajto).
- `src/fs_bulk.rs`: `getdents64`-grupskanado kaj `statx`-metadatumoj (`fs`-trajto).
- `src/proc.rs`: senkonkurenca `fork`/`execve`-forigo, deskriptora blanklisto kaj signala livero (`proc`-trajto).
- `src/shm.rs`: `memfd`-sigilita komuna memora aloko, importo kaj mapado (`shm`-trajto).
- `src/watch.rs`: `inotify`-observado de dosierujoj, `pidfd`-atendo por proceza eliro kaj krudpriskribila enketmasko (trajto `watch`); `drive_dir_watch`, `wait_proc_exit` kaj `wait_raw_fd` kunigas la solajn restantajn diferencojn de la atendfluo inter la du Linuxaj malantaŭaĵoj.
- `src/mount.rs`: instantbildo de `/proc/self/mountinfo`, ordigita diferencigo kaj montada aŭskultado per `LinuxMountWatch` (funkcio `watch`).

## Uzado kaj interfaco

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Nur rendimento de logikaj nukleoj permisitaj de la nuklea afiniteta masko; kontenera cpuset kaj taskset nature validas.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Ligas la nunan ŝnuraton kaj re-legas por kontrolo.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotona nanosekunda horloĝo, arbitra origo, komparebla nur kun samhorloĝaj legoj.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologio kaj horloĝo

`probe_cpu_li` rendimento de permesitaj logikaj nukleoj; `LinuxTopo` kaj `LinuxClock` rekte implementas `Topology` kaj `Clock`. `pin_current` ligas la ŝnuraton, `confine_current` limas la ŝnuraton al grupo de nukleoj kaj tenas agendotradiceblecon, `pin_verify` re-legas por kontrolo.

### Nuklea TLS

`TlsCryptoInfo` kaj la sendaj kaj ricevaj registroŝlosiloj estas aranĝitaj laŭ `linux/tls.h`. `probe_kernel_tls` kaŝmemoras unufoje la detektadrezulton, `install_ktls_stream` unue kontrolas la fluon de la pritraktanto, kaj poste `install_ktls_key` instalas la ŝlosilon sur la soklo.

### Dosieruma kaj proceza viglilado

`LinuxDirWatch::open` kreas `inotify`-rigardon; `drain_event_li` analizas eventojn laŭ krudaj bajtoj. `open_pidfd` kaj `reap_pidfd` atendas la finon de infana procezo; malnova kerno reiras al `waitpid`. Pozo, kiu polas komunan priskribilon, kiam fermita, ricevas vekon kaj revenas fermitan staton; la maldiro de la kerna rigardado antaŭas ajnan vekon funkciovokon; rekreo de rigardo sur la sama vojo en la funkciovoko restas valida.

### Komuna memoro

`shm_create` allokas per `memfd_create` kaj sigilas per `F_SEAL_SHRINK`; `shm_from_raw` kontrolo validon antaŭ preni la deskriptoron.

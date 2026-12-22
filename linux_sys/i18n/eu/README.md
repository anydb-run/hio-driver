# hio_linux_sys

hio exekutze-denborako Linux-en sistemako primitiba oinarria, `io_uring` osaketa-osoko atzealdea eta `epoll` presteko atzealdea elkarrekin erabiltzen dutena: topologia detekzioa, erloju monotonoa, nukleoko TLS, direktorio-eskaneatze masiboa, prozesu sortzea, partekatutako memorio anonimoa, seinale-motorra, eta `inotify` eta `pidfd`-n oindarritutako fitxeruren eta prozesuen azpik begiratzea.

Linux atzealde biko osaketa-mekanismoak ezberdinak dira, baina azpiko deitura-sistemak ia berdinak dira. Primitiba horiek toki bakar batean biltzeko, atzealdeak gertaera-zikloa eta kontratuko loturak bakarrik mantentzen ditu, nukleoen desberdintasunak `cfg`-k eta ezaugarri-iragazleek adierazten dituzte.

## Ezaugarri nagusiak

- Topologia irakurketa bakarrean: `probe_cpu_li`-k nukleok emandako mihise-lagina eta sysfs atributuak soilik irakurten ditu, kontaineraren cpuset eta `taskset` murrizketak berez aplikatzen dira; nuklo handiak eta txikiak, NUMA nodoak eta SMT nuklo-taldeak batera parseatzen dira, `LinuxTopo`-k eta `LinuxClock`-ek `Topology` eta `Clock` zuzenean inplementatzen dituzte.
- Nukloei lotzea eta erlojua bereizita: `pin_current`-k mihise-lagina eta memorio-estrategia ezartzen ditu, `confine_current`-k hila CPU talde batean murrizten du ordenatze-malgutasuna gordeta, `pin_verify`-k hil unekoak CPU helburuari bakarrik lotuta dagoen egiaztatzen du, `mono_now_ns`-k `CLOCK_MONOTONIC`-en nanosegundoak irakurten ditu.
- Kernelaren TLS-a zuzenean mapatzen du kernelaren ABIarekin: `TlsCryptoInfo` eta hiru erregistro-klabe-egitura `linux/tls.h`-ren arabera bytez-byte kokatzen dira; tamaina, alineazioa eta desplazamendua konpilazio-aldiko baieztapenek egiaztatzen dituzte, eta klabe-byteak destrukzioan `volatile` idazketaz zeroztatu egiten dira. `probe_kernel_tls`-k detekzio-emaitza behin bakarrik cacheatzen du prozesuaren barruan; `install_ktls_stream`-k ez-bideko deskriptoreak baztertzen ditu eta gero `install_ktls_key`-ri pasatzen die; arrakastaz gero, `TLS_TX_ZEROCOPY` (kernelaren `TLS_TX_ZEROCOPY_RO`, 5.19+) eta `TLS_RX_EXPECT_NO_PAD` (6.0+) aktibatzeko ahalegina egiten du, eta kernel zaharrek hori baztertzea ez du instalazioa kaltetzen.
- Prozesu-mailako seinale-motorra: `sigaction` prozesatzaileak blokeorik gabeko generazio-zenbaketa zenbatu eta erregistratutako esnaile-deskribatzailean idazten du soilik; `LinuxSignalState`-k generazio bakoitzean entregak zaineko bitorretan finkatzen ditu, `0 -> 1` instalazioak eta `1 -> 0` berrezarpenak prozesu-kudeaketa bakarra partekatzen dute.
- Zuzeneko eskaneatze bakarra: `read_dir_bulk`-k `getdents64` errepikatzen du zuzeneko deskriptore batean, eta elementu bakoitzaren metadatuak deskriptore berean `statx` bidez betetzen ditu; kernel zaharretan `fstatat`-ra itzultzen da. Tarte-buferrak hari-lokalen bidez berrerabiltzen dira, eta lehen aldiz bakarrik esleitzen eta zeroztatu egiten dira. `volume_info`-k `statfs` eta `FS_IOC_GETFLAGS` erabiltzen ditu espazioa eta maiuskula-minuskulen trukatzea zehazteko.
- Konkurentziarik gabeko prozesu sortzea: bide-bilaketa, ingurune-elkarketa, parametro-enkodaketa, ondare-deskribatzaileen egiaztapena eta fluxo estandarraren konektorea `fork` aurretik betetzen dira; ondorengo prozesuak seinale asinko seguruak diren deitura-sistemak bakarrik erabiltzen ditu, `execve` huts egin balio close-on-exec akats-pipeline bidez bidaltzen da eta ondorengo prozesua berreskuratzen da.
- Finkatutako memorio partekatua anonimoa: `shm_create`-k `memfd_create`-rekin esleitzen eta `F_SEAL_SHRINK`-rekin finkatzen du, `/dev/shm` izen-bakarrikasuna eta puskalduren hondakinak saihesteko; `shm_from_raw`-k jabetza hartu aurretik deskribatzailearen balioztatzea egiaztatzen du.
- Deskriptore bakarreko entzuketan: `LinuxDirWatch`-ek deskriptore `inotify` ez-blokeatzaile bat eta nukleoaren watch identifikatzaile bat mantentzen ditu soilik; gertaeren izenak jatorrizko byteen arabera deskodetzen dira; `open_pidfd` eta `reap_pidfd` funtzioek `pidfd` bidez itxaroten dute azpiprozesuaren irteeran, eta nukleo zaharretan `waitpid`-era itzultzen dira. Eskuarki bera dagoen itxaropen anitzak bereizita erregistratzen dira, eta bertan behera uzteak oraingo erregistroa baino ezabatzen du; polling-lidergo-transferentzia amaitu aurretik, erregistro-tokenoaren arabera hurrengo itxaropen bizirauleari ematen zaio kontrola.

## Ezaugarri-iragazleak

│ Ezaugarriaren izena    │ Elkarrekin gaitutakoa         │ Gaitasun berria                                                                                       │
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Oinarrizko ezaugarri hutsa | Ez dago | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) eta `topo` modulua (topologia, nukleoetara lotzea, `parse_cpu_list`, ordu monotonoa) |
│ `fs`      │ `hio_posix/fs`   │ `read_dir_bulk`, `volume_info`                                                                  │
| `ktls` | Ez dago | `ktls` modulua: `SOL_TLS`, `TCP_ULP`, `TLS_*` konstanteak, erregistro-klabe-egiturak, `probe_kernel_tls`, `install_ktls_stream` eta `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm` | `hio_posix/shm` | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal` | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` eta berralespeneko `POSIX_SUPPORTED` |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Linuxez kanpoko helburuetan ez da modulurik konpilatzen; crate-a hala ere behar bezala eraiki daiteke, lan-espazio osoan zatiketa-egiaztapenak errazteko.

## Fitxategi-nolakoa

- `src/lib.rs`: moduluen antolaketa eta ezaugarri-iragazleak.
- `src/topo.rs`: afin-maskarak, sysfs-eko nukleo handi-txikien eta NUMAren analisia, nukleoetara lotzea, behin bakarrik exekutatzen den eta banaketarik ez duen `parse_cpu_list`, uneko CPUa, `LinuxTopo`, `LinuxClock` eta `mono_now_ns`.
- `src/eventfd.rs`: Linux atzealde biko elkarrekin erabiltzen duten esnaile-zenbaketa sortu eta husteko.
- `src/volume.rs`: bloke-geometria bolumenetako eta letra-handi/txikien elkartzea detektatzeko, direktorio-eskaneatze masiboa eta munta-argazkiak elkarrekin erabiltzeko.
- `src/ktls.rs`: kernelaren TLS konstanteak, erregistro-klabe-egiturak, `probe_kernel_tls`, `install_ktls_stream` eta `install_ktls_key` (`ktls` ezaugarria).
- `src/signal.rs`: `sigaction` prozesatzailea, esnaile-deskribatzaileen tokia, prozesu-mailako erregistroa eta seinale-ehunak (`signal` ezaugarria).
- `src/fs_bulk.rs`: `getdents64` eskaneatze masiboa eta `statx` metadatuak (`fs` ezaugarria).
- `src/proc.rs`: konkurentziarik gabeko `fork`/`execve` sortzea, deskribatzaileen zuri-zerrenda eta seinale-entregak (`proc` ezaugarria).
- `src/shm.rs`: `memfd` memorio partekatuekin finkatutako esleipena, sarrera eta mapaketa (`shm` ezaugarria).
- `src/watch.rs`：`inotify` bidezko direktorioen jarraipena、`pidfd` bidezko prozesuen irteeraren itxaronaldia eta deskriptore gordinen inkesta-maskara（`watch` ezaugarria）；`drive_dir_watch`、`wait_proc_exit` eta `wait_raw_fd` funtzioek bi Linux backend-en artean geratzen diren itxaronaldi-fluxuen desberdintasunak biltzen dituzte.
- `src/mount.rs`: `/proc/self/mountinfo`-ren instantzia, ordenatutako diferentziak eta `LinuxMountWatch` muntaketa-entzunda (`watch` ezaugarria).

## Erabilera eta interfazeak

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Nukleok mihise-laginak onartzen dituen nuklo logikoak bakarrik itzultzen du, kontaineraren cpuset eta taskset berez aplikatzen dira.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Hil unea nukloei lotu, eta irakurketa-egiaztapena egin.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Erloju monotonoa nanosegundoetan, jatorria arbitrarykoa, erloju bereko irakurketekin bakarrik konpara daiteke.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologia eta erlojua

`probe_cpu_li`-k onartutako nuklo logikoak itzultzen ditu; `LinuxTopo`-k eta `LinuxClock`-ek `Topology` eta `Clock` inplementatzen dute hurrenez hurren. `pin_current`-k hila nukloei lotzen du, `confine_current`-k hila nuklo talde batean murrizten du ordenatze-malgutasuna gordeta, `pin_verify`-k irakurketa-egiaztapena egiten du.

### Nukleoko TLS

`TlsCryptoInfo` eta bidalketa-jasotzeko erregistro-klabeak `linux/tls.h`-ren arabera kokatzen dira; `probe_kernel_tls`-k detekzio-emaitza behin bakarrik cacheatzen du, `install_ktls_stream`-k lehenik bideko deskriptorea egiaztatzen du, eta gero `install_ktls_key`-k klabea soketan instalatu egiten du.

### Direktorioen eta prozesuen azpik begiratzea

`LinuxDirWatch::open` funtzioak `inotify` entzuketa sortzen du, eta `drain_event_li` funtzioak gertaerak jatorrizko byteen arabera deskodetzen ditu; `open_pidfd` eta `reap_pidfd` funtzioek azpiprozesuaren irteeran itxaroten dute, eta nukleo zaharretan `waitpid`-era itzultzen dira. Deskriptore partekatua erlojuaren bidez zaintzen ari den eskuarkia ixten denean, eskuarkiak esnatze-seinalea jasotzen du eta itxieraren egoera itzultzen du; nukleoaren entzuketa desaktibatzea edozein esnatze-kolbain lehenago egiten da, eta kolban bide bererako entzuketa berraktibatzeak baliozkotasuna mantentzen du.

### Memoria partekatua

`shm_create`-k `memfd_create`-rekin esleitzen eta `F_SEAL_SHRINK`-rekin finkatzen du, `shm_from_raw`-k deskribatzailea hartzeari aurretik balioztatzea egiaztatzen du.

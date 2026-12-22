# hio_linux_sys

hio vykdymo aplinkos tik Linux skirtas sistemos primityvų pagrindas, kurį bendrai naudoja `io_uring` užbaigimu grindžiamas ir `epoll` pasirengimu grindžiamas posistemiai: topologijos nustatymas, monotoninis laikrodis, branduolio TLS, paketinis katalogų nuskaitymas, procesų paleidimas, anoniminė bendroji atmintis, signalų modulis ir failų bei procesų stebėjimas naudojant `inotify` ir `pidfd`.

Dviejuose Linux posistemiuose naudojami skirtingi užbaigimo mechanizmai, tačiau jų pagrindu veikiantys sistemos kviestiniai beveik vienodi. Sutelkus šiuos primityvus vienoje vietoje, posistemiuose lieka tik įvykių ciklai ir kontraktų susiejimai, o branduolio skirtumai išreiškiami `cfg` ir funkcijų požymių valdymu.

## Pagrindinės savybės

- Topologija nuskaitoma vienu kartu: `probe_cpu_li` nuskaito tik branduolio pateiktą priskyrimo kaukę ir sysfs atributus, todėl konteinerio cpuset ir `taskset` apribojimai automatiškai taikomi; kartu apdorojami dideli ir maži branduoliai, NUMA mazgai bei to paties branduolio SMT grupės, o `LinuxTopo` ir `LinuxClock` tiesiogiai įgyvendina `Topology` ir `Clock`.
- Prisegimas prie branduolių ir laikrodis atskirti: `pin_current` nustato priskyrimo kaukę ir atminties strategiją, `confine_current` leidžia gijai veikti tik nurodytoje CPU grupėje ir išlaiko planavimo lankstumą, `pin_verify` pakartotinai patikrina, ar dabartinė gija prisegta tik prie tikslinio CPU, o `mono_now_ns` grąžina `CLOCK_MONOTONIC` laiką nanosekundėmis.
- Branduolio TLS atitinka branduolio ABI be pokyčių: `TlsCryptoInfo` ir trys įrašo raktų struktūros išdėstytos baitas po baitą pagal `linux/tls.h`; dydis, lygiavimas ir poslinkiai patikrinami kompiliacijos metu teiginiais, o raktų baitai destrukcijos metu nulinami „volatile" rašymu. `probe_kernel_tls` proceso viduje vieną kartą įsimena aptikimo rezultatą; `install_ktls_stream` atmetusi nestrimingą rankeną perduoda `install_ktls_key`, o sėkmės atveju stengiasi įjungti `TLS_TX_ZEROCOPY` (branduolio `TLS_TX_ZEROCOPY_RO`, 5.19+) ir `TLS_RX_EXPECT_NO_PAD` (6.0+); senesnių branduolių atmetimas netrukdo diegimui.
- Proceso mastu veikiantis signalų modulis: `sigaction` apdorotojas tik padidina be užrakto veikiantį kartų skaitiklį ir rašo į užregistruotą pažadinimo deskriptorių; `LinuxSignalState` pagal kartą užfiksuoja pristatymą laukimo bituose, o `0 -> 1` įdiegimas ir `1 -> 0` atkūrimas naudoja bendrą proceso signalų apdorojimo būseną.
- Vienkartinis katalogo nuskaitymas: `read_dir_bulk` vienoje katalogo rankenoje cikliška atlieka `getdents64`, kiekvienam įrašui toje pačioje rankenoje naudojant `statx` papildyti metaduomenis; senesniems branduoliams grįžtama prie `fstatat`. Partijų buferis pakartotinai naudojamas per gijos vietinę sritį ir allokuojamas bei nulinamas tik pirmą kartą. `volume_info` erdvę ir didžiųjų bei mažųjų raidžių suliejimą nustato pagal `statfs` ir `FS_IOC_GETFLAGS`.
- Procesai paleidžiami be lenktynių: kelio paieška, aplinkos sujungimas, argumentų kodavimas, paveldimų deskriptorių patikra ir standartinių srautų sujungimas atliekami prieš `fork`; antriniame procese naudojami tik sistemos kviestiniai, saugūs asinchroninių signalų kontekste, apie `execve` nesėkmę pranešama per close-on-exec klaidų kanalą, o antrinis procesas surenkamas.
- Užsandarinta anoniminė bendroji atmintis: `shm_create` paskiria atmintį naudodama `memfd_create` ir užsandarina ją su `F_SEAL_SHRINK`, taip išvengiant `/dev/shm` vardų konfliktų ir po žlugimo likusių objektų; `shm_from_raw` prieš perimdama deskriptoriaus nuosavybę patikrina jo tinkamumą.
- Vieno deskriptoriaus stebėjimas: `LinuxDirWatch` laiko tik vieną neblokuojamą `inotify` deskriptorių ir vieną branduolio stebėjimo identifikatorių, įvykio pavadinimai interpretuojami pradiniais baisais; `open_pidfd` ir `reap_pidfd` naudoja `pidfd` dukterinio proceso pabaigos laukimui, o senesnėse branduolio versijose pereinama prie `waitpid`. Toje pačioje rankenėje keli laukimai registruojami atskirai, atšaukimas panaikina tik dabartinę registraciją; kol nebaigtas dabijimo vadovavimo perdavimas, registracijos žetonas perduodamas kitam gyvam laukiančiajam.

## Funkcijų požymių valdymas

| Požymio pavadinimas | Kartu įjungiama | Naujos galimybės |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Numatytosios tuščios funkcijos | Nėra              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) ir `topo` modulis (topologija, branduolių pririšimas, `parse_cpu_list`, monotoniškasis laikrodis) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls`    | Nėra               | `ktls` modulis: `SOL_TLS`, `TCP_ULP`, `TLS_*` konstantos, įrašo raktų struktūros, `probe_kernel_tls`, `install_ktls_stream` ir `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` ir iš naujo eksportuojamas `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Ne-Linux tikslais jokie moduliai nekompiliuojami, crate vis tiek sėkmingai sukompiliuojama, o tai palengvina viso darbo srities karpinių patikrą.

## Failų išdėstymas

- `src/lib.rs`: modulių struktūra ir funkcijų požymių valdymas.
- `src/topo.rs`: afiniteto kaukė, sysfs didžiųjų ir mažųjų branduolių bei NUMA analizė, CPU pririšimas, vieno praejo, be priskyrimo `parse_cpu_list`, dabartinis CPU, `LinuxTopo`, `LinuxClock` ir `mono_now_ns`.
- `src/eventfd.rs`: dviejų Linux posistemių bendrai naudojamo pažadinimo skaitiklio kūrimas ir ištuštinimas.
- `src/volume.rs`: tomo blokų geometrijos ir raidžių registro sutapatinimo nustatymas, bendrai naudojamas paketiniame katalogų nuskaityme ir prijungimų momentinėse kopijose.
- `src/ktls.rs`: branduolio TLS konstantos, įrašo raktų struktūra, `probe_kernel_tls`, `install_ktls_stream` ir `install_ktls_key` (`ktls` funkcija).
- `src/signal.rs`: `sigaction` apdorotojas, pažadinimo deskriptorių lizdai, proceso masto registras ir signalų valdiklis (`signal` požymis).
- `src/fs_bulk.rs`: `getdents64` paketinis nuskaitymas ir `statx` metaduomenys (`fs` požymis).
- `src/proc.rs`: `fork`/`execve` paleidimas be lenktynių, deskriptorių baltasis sąrašas ir signalų pristatymas (`proc` požymis).
- `src/shm.rs`: `memfd` užsandarintos bendrosios atminties paskirstymas, importavimas ir atvaizdavimas (`shm` požymis).
- `src/watch.rs`: `inotify` katalogų stebėjimas, `pidfd` proceso pabaigos laukimas ir neapdorotų deskriptorių apklausos maskė (`watch` funkcija); `drive_dir_watch`, `wait_proc_exit` ir `wait_raw_fd` sutelkia vienintelius likusius dviejų Linux back-endų laukimo eigos skirtumus.
- `src/mount.rs`: `/proc/self/mountinfo` momentinis vaizdas, surūšintas skirtumas ir `LinuxMountWatch` montavimo stebėjimas (`watch` funkcija).

## Naudojimas ir sąsajos

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Grąžinami tik loginiai branduoliai, kuriuos leidžia branduolio priskyrimo kaukė; konteinerio cpuset ir taskset apribojimai automatiškai taikomi.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Prisegama dabartinė gija, o priskyrimas patikrinamas pakartotinai nuskaitant.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotoninis nanosekundžių laikrodis su savavališku atskaitos tašku; galima lyginti tik to paties laikrodžio rodmenis.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topologija ir laikrodis

`probe_cpu_li` grąžina leidžiamus loginius branduolius; `LinuxTopo` ir `LinuxClock` atitinkamai įgyvendina `Topology` ir `Clock`. `pin_current` prisega giją, `confine_current` leidžia gijai veikti tik nurodytoje branduolių grupėje ir išlaiko planavimo lankstumą, o `pin_verify` pakartotinai nuskaito būseną ir ją patikrina.

### Branduolio TLS

`TlsCryptoInfo` ir siuntimo bei gaunamų įrašo raktai išdėstomi pagal `linux/tls.h` išdėstymą, `probe_kernel_tls` vienkartinį tyrimo rezultatą saugo talpykloje, `install_ktls_stream` pirmiausia patikrina srauto rankenę, o `install_ktls_key` raktą įdiegia ant lizdo.

### Katalogų ir procesų stebėjimas

`LinuxDirWatch::open` sukuria `inotify` stebėjimą, `drain_event_li` įvykius interpretuoja pradiniais baisais; `open_pidfd` ir `reap_pidfd` laukia dukterinio proceso pabaigos, o senesnėje branduolyje pereinama prie `waitpid`. Uždarius rankenę, kuri dabija bendrinamą deskriptorių, gaunamas pažadinimas ir grąžinama uždarymo būsena; branduolio stebėjimo registracijos panaikinimas atliekamas prieš bet kokį pažadinimo grįžtamąjį skambutį, o tame skambutyje atidarius to paties kelio stebėjimą, jis išlieka galiojantis.

### Bendroji atmintis

`shm_create` paskiria atmintį naudodama `memfd_create` ir užsandarina ją su `F_SEAL_SHRINK`, o `shm_from_raw` prieš perimdamas deskriptorių patikrina jo tinkamumą.

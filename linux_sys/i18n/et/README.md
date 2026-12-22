# hio_linux_sys

hio runtime Linuxi spetsiifiline süsteemiprimitiivide alus, mida jagavad nii `io_uring` lõpetuspõhine kui ka `epoll` valmisolekupõhine tagapoolne: topoloogia tuvastus, monotoonne kell, kärna TLS, kausta massskaneerimine, protsesside tuletamine, anonüümne jagatud mälu, signaalimootor ning `inotify` ja `pidfd` baasil toimiv faili- ja protsessiuurija.

Kahel Linuxi tagapoolsel on lõpetusmehhanismid erinevad, aga aluses olevad süsteemikutsed on peaaegu identsed. Need primitiivid on koondatud ühte kohta, tagapoolsed hoiavad ainult sündmuse tsüklit ja lepingusidumist, kärna erinevusi väljendatakse `cfg` ja funktsioonidega juhtimise kaudu.

## Põhiomadused

- Topoloogia loetakse ühe korraga ära: `probe_cpu_li` loeb ainult kärna teatatud afiinsusmaske ja sysfs atribuudid, konteineri cpuset ja `taskset` piirangud kehtivad loomulikult; suured/väikesed tuumad, NUMA sõlmud ja SMT samatuumarühmad analüüsitakse korraga, `LinuxTopo` ja `LinuxClock` teostavad otseselt `Topology` ja `Clock`.
- Tuumasidevõtmine ja kell on lahutatud: `pin_current` määrab afiinsusmaski ja mälu strateegia, `confine_current` piirab lõime ühele tuumade hulgale, säilitades skelleerimise paindlikkust, `pin_verify` kinnitab, kas praegune lõim on seotud ainult sihttuumaga, `mono_now_ns` loeb `CLOCK_MONOTONIC` nanosekundid.
- Tuuma TLS kaardistab tuuma ABI ilma muudatusteta: `TlsCryptoInfo` ja kolm salvestusvõtme struktuuri on paigutatud baitide kaupa vastavalt `linux/tls.h`-le; suurus, joondus ja nihe kontrollitakse kompilatsiooniaegsete assert'idega, võtmebaidid nullitakse hävitamisel volatile kirjutistega. `probe_kernel_tls` vahemäluhaldab protsessis avastamistulemuse üks kord; `install_ktls_stream` lükkab tagasi mittevooguhalduri ja edastab ülesande `install_ktls_key`-le, õnnestumisel püütakse aktiveerida `TLS_TX_ZEROCOPY` (tuuma `TLS_TX_ZEROCOPY_RO`, 5.19+) ja `TLS_RX_EXPECT_NO_PAD` (6.0+); vanemates tuumades keeldumine ei mõjuta paigaldamist.
- Protsessitasandi signaalimootor: `sigaction` käsitleja ainult suurendab lukustusvaba põlvkonna loendurit ja kirjutab registreeritud äratuse kirjeldajasse; `LinuxSignalState` paistab esitused põlvkondade järgi ooteoleku bitidele, `0 -> 1` paigaldamine ja `1 -> 0` taastamine jagavad üht protsessitasandi käsitlemist.
- Ühe läbimänguga kataloogiskaneerimine: `read_dir_bulk` kutsub ühe kataloogideskriptori korral ringlusse `getdents64`-i, iga kirje metaandmed täiendatakse sama deskriptoriga tehtud `statx`-iga, vanemates tuumades taguküljendus `fstatat`-ile; parti puhverit taaskasutatakse lõikukohtaliselt, eraldatakse ja nullitakse ainult esimest korda. `volume_info` määrab ruumi ja suurtähtede sulandumise `statfs`-i ning `FS_IOC_GETFLAGS`-i põhjal.
- Konfliktivaba protsesside tuletamine: otsimisradade otsing, keskkonna liitmine, parameetrite kodeerimine, pärandatud kirjeldajate valideerimine ja standardvoo seotus viiakse lõpule enne `fork`-i; tütarprotsess kasutab ainult asünkroonse signaaliga turvalisi süsteemikutsed, `execve` ebaõnnestumisel veakood edastatakse close-on-exec veajuhiku kaudu ja tütarprotsess korjatakse.
- Pitseeritud anonüümne jagatud mälu: `shm_create` jagab `memfd_create` abil ja pitseerib `F_SEAL_SHRINK`-iga, vältides `/dev/shm` nimekonflikti ja kriisiajajääke; `shm_from_raw` tuvastab kirjeldaja kehtivsuse enne omandusse võtmist.
- Ühe deskriptoriga jälgimine: `LinuxDirWatch` hoiab ainult üht mittetõkestavat `inotify` deskriptorit ja üht tuuma watch-tunnist; sündmuse nimi analüüsitakse algsete baitidena; `open_pidfd` ja `reap_pidfd` ootavad aliprotsessi lõppu `pidfd` abil, vanematel tuumadel tagasi `waitpid`-ile. Sama käepideme mitu ootust registreeritakse eraldi, tühistamine eemaldab ainult käesoleva registreeringu; kui pollingi juhtrolli üleandmine pole lõpetatud, edastatakse see registreerimismärgiga järgmisele elusolevale ootajale.

## Funktsioonipordid

| Funktsiooni nimi | Kaasamääratud | Uus võimekus |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Vaikeomadus tühjale | Puudub              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) ja `topo` moodul (topoloogia, protsessorile sidumine, `parse_cpu_list`, monotoonne kell) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls`    | Puudub               | `ktls` moodul: `SOL_TLS`, `TCP_ULP`, `TLS_*` konstandid, salvestusvõtme struktuurid, `probe_kernel_tls`, `install_ktls_stream` ja `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` ja taaseksportitud `POSIX_SUPPORTED`                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Mitte-Linuxi sihtmärkidel ei kompileerita ühtegi moodulit; crate'i saab siiski tavapäraselt ehitada, mis hõlbustab kogu tööruumi lõigete kontrolli.

## Failide paigutus

- `src/lib.rs`: moodulite korraldus ja funktsioonipordid.
- `src/topo.rs`: afiinsusmaskid, sysfs-i suurte ja väikeste tuumade ning NUMA analüüs, protsessorile sidumine, ühe läbimänguga nulleraldusega `parse_cpu_list`, praegune protsessor, `LinuxTopo`, `LinuxClock` ja `mono_now_ns`.
- `src/eventfd.rs`: kahel Linuxi tagapoolsel jagatud äratuse loenduri loomine ja tühjendamine.
- `src/volume.rs`: vööndi blokeogeomeetria ja kirjavormi voltimise tuvastus, mida kasutavad massikaustaskaneerimine ja kinnituste snapshoot.
- `src/ktls.rs`: tuuma TLS konstandid, salvestusvõtme struktuurid, `probe_kernel_tls`, `install_ktls_stream` ja `install_ktls_key` (`ktls` omadus).
- `src/signal.rs`: `sigaction` käsitleja, äratuse kirjelduse kohad, protsessitasandi registreer ja signaalikäsitlus (funktsioon `signal`).
- `src/fs_bulk.rs`: `getdents64` massskaneerimine ja `statx` metaandmed (funktsioon `fs`).
- `src/proc.rs`: konfliktivaba `fork`/`execve` tuletamine, kirjeldajate valgenimekiri ja signaalide esitamine (funktsioon `proc`).
- `src/shm.rs`: `memfd`-ga pitseeritud jagatud mälupunkti jagamine, import ja kaardistamine (funktsioon `shm`).
- `src/watch.rs`: `inotify` kataloogi jälgimine, `pidfd` protsessi väljumise ootamine ja toore failideskriptori küsitlusmask (`watch` funktsioon); `drive_dir_watch`, `wait_proc_exit` ja `wait_raw_fd` koondavad kahe Linuxi backendi ainsad allesjäänud ootamisvoo erinevused.
- `src/mount.rs`: `/proc/self/mountinfo` hetktõmmis, sorteeritud erinevused ja `LinuxMountWatch` kinnitusjälgimine (`watch` omadus).

## Kasutus ja liides

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Tagastab ainult kärna afiinsusmaski lubatud loogilised tuumad, konteineri cpuset ja taskset kehtivad loomulikult.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Sidub praeguse lõime ning loeb tagasi kinnituse.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotoonne nanosekundikell, alguspunkt suvaline, võrdelis ainult sama kella lugemiste.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topoloogia ja kell

`probe_cpu_li` tagastab lubatud loogilised tuumad; `LinuxTopo` ja `LinuxClock` teostavad vastavalt `Topology` ja `Clock`. `pin_current` sidub lõime, `confine_current` piirab lõime ühele tuumade hulgale, säilitades skelleerimise paindlikkust, `pin_verify` loeb tagasi kinnituse.

### Kärna TLS

`TlsCryptoInfo` ja saatmis-vastuvõtu salvestusvõtmed on paigutatud vastavalt `linux/tls.h`-le; `probe_kernel_tls` vahemäluhaldab avastamistulemuse üks kord, `install_ktls_stream` kontrollib esmalt vooguhaldurit ja seejärel `install_ktls_key` paigaldab võtme soketile.

### Kausta ja protsessiuring

`LinuxDirWatch::open` loob `inotify`-jälgimise, `drain_event_li` analüüsib sündmust algsete baitidena; `open_pidfd` ja `reap_pidfd` ootavad aliprotsessi lõppu, vanematel tuumadel tagasi `waitpid`-ile. Jagatud deskriptorit ringhääletav käepide, mille suletakse, saab äratuse ja tagastab suletud oleku; tuuma jälgimise tühistamine toimub enne mis tahes äratuskutsesid, kutses sama tee jälgimise uuesti avamine säilitab kehtivuse.

### Jagatud mälu

`shm_create` jagab `memfd_create` abil ja pitseerib `F_SEAL_SHRINK`-iga, `shm_from_raw` valideerib kirjeldaja kehtivsuse enne omandusse võtmist.

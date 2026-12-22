# hio_linux_sys

Msingi wa kizungusho cha mfumo cha Linux katika hio runtime, kinavyotumika pamoja na backend ya kamilisho `io_uring` na backend ya ukaribu `epoll`: ushonjo wa topolojia, saa ya monotoniki, TLS ya kernel, uscani wa kikundi wa direktori, kuzalisha prosesi, kumbukumbu pamoja isiyoitwa jina, injini ya alama, pamoja na usikivu wa faili na prosesi uliotegemea `inotify` na `pidfd`.

Mekaniki za kamilisho za backend mbili za Linux hazifanani, lakini viteto vya mfumo chini viko karibu sawa. Kusadili kizungusho hiki mahali mmoja, backend zinaachwa zikiwa na mzunguko wa matukio na kiunga cha ahadi, tofauti za kernel zinaonyeshwa kupitia `cfg` na ngao za sifa.

## Sifa kuu

- Topolojia inasomwa mara moja: `probe_cpu_li` inasoma tu maski ya utulivu na sifa za sysfs zinazoripotiwa na kernel, kizuizi cha cpuset cha kontena na `taskset` linaaathiriwa moja kwa moja; vituvi vya ukubwa, nodi za NUMA na kundi la kioti moja la SMT humchambuliwa kwa pamoja, `LinuxTopo` na `LinuxClock` zinakidhi `Topology` na `Clock` moja kwa moja.
- Kuweka kwenye kioti na saa zimegarizwa: `pin_current` huweka maski ya utulivu na utaratibu wa kumbukumbu, `confine_current` huzidisha thread kwenye kundi la CPU lakini huweka utulivu wa mpangaaji, `pin_verify` huthibitisha tena kuwa thread ya sasa imeunganishwa kwenye CPU dhaifu pekee, `mono_now_ns` inasoma `CLOCK_MONOTONIC` kwa nanosekondi.
- Uchoraji wa TLS ya kernel unaondokea ABI ya kernel: `TlsCryptoInfo` na miundo mitatu ya fungu la siri ya rekodi huwekwa byte kwa byte kulingana na `linux/tls.h`; ukubwa, mpangilio na ofseti huthibitishwa kwa uthibitisho wa wakati wa uundaji, na byte za siri hufutwa kwa uandikaji wa `volatile` wakati wa uharibifu. `probe_kernel_tls` huhifadhi matokeo ya uchunguzi mara moja ndani ya mchakato; `install_ktls_stream` hukataa mikanda isiyo ya mtiririko kisha huipitisha kwa `install_ktls_key`, na ikiwa inafanikiwa hujaribu kuweka `TLS_TX_ZEROCOPY` (kernel `TLS_TX_ZEROCOPY_RO`, 5.19+) na `TLS_RX_EXPECT_NO_PAD` (6.0+); kukataa kwa kernel za zamani hukuwahi kuathiri usanidi.
- Injini ya alama ya kiwango cha prosesi: msimamizi wa `sigaction` huongeza tu hesabu ya zamu isiyozuiliwa na kuandika katika maelezo ya kutawala yaliyorejistrishwa; `LinuxSignalState` inasimama alama kwenye nafasi ya kutegemsha kwa kila zamu, usajili wa `0 -> 1` na urejesho wa `1 -> 0` wanaendelea pamoja na utambuzi mmoja wa prosesi.
- Ukaguzi wa direktori kwa safari moja: `read_dir_bulk` huzunguka `getdents64` kwenye desifaya moja ya direktori, kila kilele huziba metadeta kwa `statx` kwenye desifaya hiyo hiyo; kwa kernel za zamani hurejea kwa `fstatat`; kikwato cha vikundi hutumiwa tena kwa kila thread, huku kikigawanywa na kufutwa mara ya kwanza tu. `volume_info` hutumia `statfs` na `FS_IOC_GETFLAGS` kubaini nafasi na kugeuza herufi kubwa na ndogo.
- Kuzalisha prosesi bila ushindani: utafutaji wa njia, mchanganyiko wa mazingira, upakuzi wa vipengele, uhakiki wa maelezo ya urithi na uunganishaji wa michanjo ya msingi vyote vimekamilika kabla ya `fork`; mtoto anatumia vitendo tu vya mfumo vilivyo salama kwa alama za asynkroni, kushindwa kwa `execve` hurudiwa kupitia paimu ya hitilafu ya close-on-exec na mtoto anakamatwa.
- Kumbukumbu pamoja isiyoitwa jina iliyofungwa: `shm_create` hutumia `memfd_create` kugawanya na kufunga kwa `F_SEAL_SHRINK`, kuzuia mgongano wa jina kwenye `/dev/shm` na mabaki ya uwezo; `shm_from_raw` inahakiki ustawi wa maelezo kabla ya kuchukua mamlaka.
- Ufuatiliaji wa descriptor moja: `LinuxDirWatch` huweka descriptor moja isiyo ya kuzuia ya `inotify` pamoja na alama moja ya kufuatilia ya kernel; majina ya matukio yamechambuliwa kulingana na byte za asili; `open_pidfd` na `reap_pidfd` hutumia `pidfd` kusubiri mchakato wa mtoto kumalizika, huku kerneli za zamani zikirejea kwenye `waitpid`. Masubiri mengi kwenye handle moja hurajiswa kila mmoja; kufuta huondoa usajili wa safari hii tu; wakati uhamishaji wa uongozi wa polling haujakamilika, huhamishiwa kwa tokeni zilizorejisiwa kwenye msubiri anayeendelea kuwepo.

## Ngao za sifa

| Jina la sifa    | Huanzisha pamoja   | Uwezo mpya                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Sifa chache chaguo-msingi | Hakuna              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) na moduli ya `topo` (topolojia, kuunganisha kwenye kiini, `parse_cpu_list`, saa ya monotoniki) |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | Hakuna               | Moduli ya `ktls`: `SOL_TLS`, `TCP_ULP`, vigezo vya `TLS_*`, miundo ya fungu la siri ya rekodi, `probe_kernel_tls`, `install_ktls_stream` na `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`、`close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` na `POSIX_SUPPORTED` iliyoelezwa upya                    |
| `watch`   | `hio_posix`、`ihash`、`hio_slab` | `LinuxDirWatch`、`LinuxMountWatch`、`MountInfoEntry`、`parse_mountinfo`、`snapshot_mount_li`、`diff_mount_li`、`open_pidfd`、`reap_pidfd`、`try_reap_pid`、`raw_poll_mask`、`decode_poll_ready`、`drive_dir_watch`、`wait_proc_exit`、`wait_raw_fd` |

Lengo zisizo za Linux hazitafsiri moduli yoyote; crate bado inaweza kujengwa kwa kawaida, jambo linalorahisisha ukaguzi wa vipande katika eneo lote la kazi.

## Mpangilio wa faili

- `src/lib.rs`: muundo wa moduli na ngao za sifa.
- `src/topo.rs`: masi ya afiniti, uchanganuzi wa viini vikubwa na vidogo vya sysfs pamoja na NUMA, kufungamana na viini, `parse_cpu_list` inayofanya ugawaji mara moja bila kuongeza alokesheni, CPU ya sasa, `LinuxTopo`, `LinuxClock` na `mono_now_ns`.
- `src/eventfd.rs`: kuzalisha na kupuuza kiasi cha kutawala kinachotumika pamoja na backend mbili za Linux.
- `src/volume.rs`: uchambuzi wa jiometri ya kibao cha voliamu na kupangwa herufi, kwa uscani wa kikundi wa direktori na picha ya kuunganisha.
- `src/ktls.rs`: vigezo vya TLS vya kerneli, muundo wa ufichu wa rekodi, `probe_kernel_tls`, `install_ktls_stream` na `install_ktls_key` (sifa ya `ktls`).
- `src/signal.rs`: msimamizi wa `sigaction`, nafasi za maelezo ya kutawala, rejista ya kiwango cha prosesi na mikono ya alama (sifa ya `signal`).
- `src/fs_bulk.rs`: uscani wa kikundi wa `getdents64` na metadata ya `statx` (sifa ya `fs`).
- `src/proc.rs`: kuzalisha bila ushindani cha `fork`/`execve`, orodha ya maelezo ya kuridhimiwa na kuleta alama (sifa ya `proc`).
- `src/shm.rs`: mgawanyo, ukaguzi na ramani ya kumbukumbu pamoja iliyo fungwa ya `memfd` (sifa ya `shm`).
- `src/watch.rs`: ufuatiliaji wa saraka wa `inotify`, kungojea mchakato kumalizika kwa `pidfd` na maski ya upollaji wa kielezo ghafi (kipengele cha `watch`); `drive_dir_watch`, `wait_proc_exit` na `wait_raw_fd` huunganisha tofauti zilizobaki za mtiririko wa kungojea kati ya backend mbili za Linux
- `src/mount.rs`: picha ya haraka ya `/proc/self/mountinfo`, tofauti zilizopangwa na usikilizaji wa uunganishaji wa `LinuxMountWatch` (sifa ya `watch`).

## Matumizi na vichujio

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Inarudi kioti cha mantiki kinachoruhusiwa na maski ya utulivu ya kernel, kizuizi cha cpuset cha kontena na taskset linaathiriwa moja kwa moja.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Inaunganisha thread ya sasa, na kuthibitisha upya.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Saa ya nanosekondi ya monotoniki, chanzo chala isiyo na maana, inaweza kulinganishwa tu na somo la saa ile ile.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topolojia na saa

`probe_cpu_li` inarudi kioti cha mantiki kinachoruhusiwa; `LinuxTopo` na `LinuxClock` zikikidhi `Topology` na `Clock` tofauti. `pin_current` inaunganisha thread, `confine_current` huzidisha thread kwenye kundi la kioti na kuweka utulivu wa mpangaaji, `pin_verify` inathibitisha upya.

### TLS ya kernel

`TlsCryptoInfo` pamoja na ufichu wa rekodi za kutuma na kupokea zimepangwa kulingana na mpangilio wa `linux/tls.h`; `probe_kernel_tls` huhifadhi matokeo ya ukaguzi mmoja, kisha `install_ktls_stream` haliangalia kwanza kifungu cha mtiririko, na baadaye `install_ktls_key` huingiza ufichu kwenye soketi.

### Usikivu wa direktori na prosesi

`LinuxDirWatch::open` huunda kufuatilia `inotify`, `drain_event_li` huchambua matukio kulingana na byte za asili; `open_pidfd` na `reap_pidfd` husubiri mchakato wa mtoto kumalizika, huku kerneli za zamani zikirejea kwenye `waitpid`. Handle inayopigwa polling kwenye descriptor ya pamoja zinapofungwa, imapokea mwamko na kurudisha hali ya kufungwa; kufuta kufuatilia kwa kernel hutokea kabla ya callback yoyote ya mwamko, na kuanzisha upya kufuatilia kwenye njia hiyo ndani ya callback kunabaki sahihi.

### Kumbukumbu pamoja

`shm_create` hutumia `memfd_create` kugawanya na kufunga kwa `F_SEAL_SHRINK`, `shm_from_raw` inahakiki ustawi wa maelezo kabla ya kuchukua mamlaka.

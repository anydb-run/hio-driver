# hio_bare

Baremetalový a unikernelový backend pro hio. Místo systémových volb používá `BarePlatHook` poskytovaný kódem na úrovni desky: monotónní časovač, dlouhý spánek pomocí `wfi` a mezijádrové přerušení, spolu s dokončovacím okruhem pro bloková zařízení a pro síťovou kartu. Oblasti jako vyjmenovávání svazků, naslouchání připojování, sdílená paměť, izolace úloh, konzole a signály jsou připojovány přes zasouvatelné háčky pro jednotlivé oblasti, takže není nutné vtěsnat všechna zařízení do jediného rozhraní.

Řidiči závisí pouze na `core` a `alloc` a lze je přímo kompilovat pro `target_os = "none"`. Podávání zůstává v kompetenci vlákna smyčky: běhové prostředí bere deskriptory z podávacích front a programuje zařízení, po dokončení zařízení se do dokončovacího prstence háku doplní `BareDoneItem`; hák provádí pouze operace na straně přerušení bez alokace a bez blokujících zámků. Doménové háky se synchronně provádějí na jádru vlastníka, mohou krátce držet zámek na úrovni desky, ale nesmí blokovat ani usínat.

## Základní vlastnosti

- Dva podávací prstence a dva dokončovací prstence: požadavky na bloková zařízení a síť se frontují zvlášť, kód na úrovni desky bere deskriptory podle fronty a na straně přerušení se dokončení dopĺňují podle klíče slotu.
- Růst tabulky slotů podle potřeby: při spustení řidiče se sloty nerezervují, kapacita roste od prvního zápisu po stránkách až po horní limit `sq_cap`, adresa slotu zůstává stabilní po celou dobu životního cyklu deskriptoru.
- Ochrana generacemi proti přepoužití: při uvolnění slotu se generace zvýší, pozdní dokončení po zrušení úlohy je kvůli neshodě generace počítáno jako zastaralé a nepřisoudí se přepoužitému slotu.
- Probuzení bez ztráty: identifikátor probuzení a počet dokončení jsou zabaleny do jednoho `AtomicU64`, jedním CAS se oznámení převezme a generace posune; před usnutím se ve stejné kritické sekci provede ověření, dlouhé čekání se realizuje pomocí `wfi` a mezijádrového přerušení.
- Ortogonální vlastnosti: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` jsou navzájem nezávislé; výchozí stav je vše vypnuto, libovolná kombinace lze kompilovat pro `aarch64-unknown-none` i `x86_64-unknown-none`.
- Modulární doménové háky: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` se napojují přes `BareDriver::set_*_hook`; při chybějícím háku odpovídající schopnost vrátí `Unsupported`, `cap()` tuto schopnost současně vypne.
- Ověření vlastnictví úchopu: úchopy pro sledování připojení a sledování signálů nese identifikátor vlastníka, při předání cizímu řidiči se vrátí `InvalidInput`, nedojde k neoprávněné manipulaci s cizím slotem.
- Bez závislosti na standardní knihovně: interní implementace chyb ovladače ručně píše `Display` a převádí je na `hio_trait::IoError`, přičemž zachovává původní stavový kód zařízení; doménové háčky vrací přímo `IoResult`, veřejné rozhraní neukazuje vnitřní chybový výčet.

## Řízení funkcí

| Název funkce | Současně zapíná | Nové schopnosti |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Výchozí prázdné | žádné | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net` | `hio_slab` | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool` |
| `fs` | `hio_slab` | `FsDriver`, `BareFile`, `FsBulkDirDriver` a `BareBlkVolumeHook` |
| `watch` | `hio_slab` | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm` | žádné | `ShmDriver`, `BareShmRegion`, `BareShmHook` a zarovnávací konstanty |
| `proc` | žádné | `ProcSpawnDriver`, `BareProcHook` |
| `tty` | `hio_slab` | `TtyDriver`, `BareRawGuard`, `BareTtyEvent` |
| `signal` | `hio_slab` | `SignalDriver`, `BareSignal`, `BareSignalHook` |

`hio_slab` se zavádí pouze v řezech, které potřebují recyklovatelnou tabulku slotů; `shm` a `proc` jsou plně zajištěny doménovými háčky a tuto závislost nepřitahují.

## Rozložení souborů

| Soubor                   | Obsah                                                               |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Export modulů a veřejné rozhraní.                                   |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` a portabilní `BareNullHook`.        |
| `src/driver/` | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, fronta deskriptorů a tabulka slotů rostoucí podle potřeby. |
| `src/future.rs`          | Úlohy operací čekající na dokončení: stav, výsledek pevné délky, čtení a zápisové buffery. |
| `src/error.rs`           | Klasifikace vnitřních chyb a dekodování stavu dokončení.            |
| `src/event_queue.rs`     | Společná fronta událostí pro připojení, adresáře a konzoli.        |
| `src/op.rs`              | Operační kódy deskriptorů, opcí bity a dokončovací značka.          |
| `src/fs.rs`              | Implementace `FsDriver` a `BareFile`.                               |
| `src/fs_bulk.rs`         | Implementace `FsBulkDirDriver`: hromadové adresáře a informace o svazku. |
| `src/net.rs`             | Implementace `NetDriver`, `BareSock`, `BareUnboundSock` a `BareBufPool`. |
| `src/watch.rs`           | Implementace `WatchDriver`, `BareDirWatch` a fronta adresářových událostí. |
| `src/mount.rs`           | Implementace `MountWatchDriver`, `BareMountWatch` a fronta událostí o připojení a vypojení. |
| `src/shm.rs`             | Implementace `ShmDriver` a `BareShmRegion`.                          |
| `src/proc.rs`            | Implementace `ProcSpawnDriver` a dotaz na stav ukončení.            |
| `src/tty.rs`             | Implementace `TtyDriver`, `BareRawGuard` a fronta konzolových událostí. |
| `src/signal.rs`          | Implementace `SignalDriver`, `BareSignal` a distribuce bitmapy přerušení. |
| `tests/bare_sim.rs`      | Deterministická simulace: vstřikování dokončení, mezijadrová přerušení, timeouth a zrušení. |
| `tests/bare_ext_sim.rs`  | Simulace doménových háků: výččet svazků, připojení, sdílené stránky, úlohy, konzole a signály. |

## Použití a rozhraní

Kód na úrovni desky nejprve implementuje hák a poté předá řidič vláknu smyčky:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Kostra háku na úrovni desky: každá metoda čte nebo ovládá příslušný hardware.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Čtení časovače na desce
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Znovu ověří generaci buzení, poté wfi nebo hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Vyvolání mezijadrového přerušení
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Přesun oczekávajících blokových dokončení do out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Přesun oczekávajících síťových dokončení do out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Vlákno smyčky nejdřív vyprázdní dočasné deskriptory, programuje jimi zařízení a poté čeká na dokončení nebo buzení z jiného jádra.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programování blokového zařízení pomocí item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` přijímá `Arc<dyn BarePlatHook>`, kód na úrovni desky si může ponechat úchop pro tentýž hák pro injikci přerušení, zatímco vlákno smyčky nadále drží `Rc<BareDriver>`.

### Řidič

- `new` / `new_on`: vytváří řidič a buzech úchop podle `DriverCfg`, logický procesor má výchozí hodnotu nula.
- `with_shared_hook`: vytváří řidič se sdíleným hákem, aby se na úrovni desky mohl podržet vstupní bod pro přerušení.
- `now_ns`: čte monotonní hodiny na desce, současně splňuje `Clock`.
- `flush_submit`: přesouvá dočasné deskriptory do dostupné podávací fronty; když `submit_all` je false, přesune se najednou nejvýše 32 položek.
- `drain_blk_submit_li` / `drain_net_submit_li`: bere deskriptory podle kategorie zařízení, vrátí počet zapsaných položek.
- `submit_wait`: nejprve se odesílá požadavek, poté se vyprázdní oba dokončovací okruhy; pokud žádné dokončení nepřijde, podle časového limitu se přejde do `wfi`, a pokud ho probudí mezijádrové přerušení, vrátí nulu.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: počet slotů v letu, zastaralých dokončení, osiřelých položek uvolněných dokončením po zrušení, dočasně uložených deskriptorů a deskriptorů čekajících na vyzvednutí.
- `local_wake`: vrátí `BareWake` ukazující na tuto smyčku.
- `BareQueue` rozlišuje bloková zařízení a síťové fronty odesílání; `slot_leak_cnt` hlásí sloty, které nebyly vráceny při destrukci ovladače, pro deskové testy k ověření úniků.

### Platforma a topologie

- `BarePlatform<H>` implementuje `Platform`: `probe_topo` vrací jednoprocesorové `BareTopo`, `new_driver` sestaví hák pomocí `H::default()`; desky vyžadující běhové parametry používají přímo `BareDriver::new_on`.
- `BareTopo::new` (a `Default`) vytváří jednojádrovou homogenní výkonnostní topologii, `with_cpu_li` přijímá tabulku procesorů dodanou deskou; `pin_current` zaznamená aktuální jádro, `pin_verify` záznam ověří.
- `BareWake` implementuje `RemoteWake`: `wake` zvýší identifikátor probuzení a spustí mezijádrové přerušení; `wake_from_core` v případě, že zdrojové jádro je shodné s vlastnickým jádrem, pouze nastaví příznak čekající akce, aniž by spouštělo přerušení.

### Souborový systém

Po zapnutí `fs` se implementuje `FsDriver`, typ úchopu je `BareFile`, `Cap::direct_io` je pravda.

- Otevření, čtení, zápis, synchronizace, změna délky, předalokace, doporučení přístupu a uzavření probíhají přes podávací frontu blokového zařízení; buffery a cesty drží úlohy do dokončení.
- `file_stat` a `fs_stat` zkopírují `FileStat` zapsaný zařízením z výsledné buffery slotu; výsledná buffear má pevnou velikost 128 bajtů.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` a `fs_sync_dir` doplní pouze stav.
- `fs_read_dir` vrací `Unsupported`: záznamy adresáře mají proměnlivou délku jména souborů, rozhraní deskriptorů pevné délky to nedokáže vyjádřit; deska potřebuje vlastní formát záznamů.

### Síť

Po zapnutí `net` se implementuje `NetDriver`.

- `sock_open` přiřadí číslo soketu a odešle ovládací deskriptor do podávací fronty sítě, opcí bity viz modul `op`; `sock_adopt` promění nespárovaný úchop v smyčkově vlastněný `BareSock`.
- `buf_pool_new` vrátí `BareBufPool`, zaznamená počet bloků a bajtů na blok; nulový počet bloků nebo nulový počet bajtů na blok se odmítne. `ManagedBuf` je `Vec<u8>`.
- `sock_close` probíhá přes dokončovací prstenec sítě, po dokončení se úchop vrátí.

### Sledování

Po zapnutí `watch` se implementuje `WatchDriver`.

- `dir_watch_open` uloží cestu a filtrační bity, prázdný filtr se odmítne; deska po záznamu změny adresáře ve vláknu smyčky volá `inject_dir_event`, řidič zadrží událost a pobudí příslušnou úlohu.
- Při destrukci úchopu pro sledování se vymažou jeho události a čekatelé; i bez explicitního `dir_watch_close` nic nezůstane.
- `dir_watch_next` v jediném volání odebere všechny události daného sledování; stejné sledování může současně čekat více úloh, každé čekání se nezávisle eviduje, zrušení čekání odebrá pouze sebe samu a nezanechá žádné zbytkové události.
- `dir_watch_close` je idempotentní, události po uzavření se zahodí, pozdější čekání vrátí `Closed`.
- `proc_wait_exit` a `raw_fd_wait` využívají síťový dokončovací okruh a dekódují postupně stav ukončení a příznak připravenosti; handle pro naslouchání na původních deskriptorech je `BareRawHandle`. Při ukončení podprocesu deska do síťového okruhu vloží dokončení `PROC_WAIT`, bez synchronního dotazovacího větvování.

### Doménové háky

Doménové hooky jsou v ovladači uloženy jako `&'static dyn` a zavěšují se pomocí `set_*_hook`. Nezavěšený hook způsobí, že příslušné volání vrátí `Unsupported`, a `IoDriver::cap()` vymaže odpovídající bit; konstanta `CAP` stále odráží vlastnosti z doby kompilace. `BareNullHook` je plně prázdná implementace platformních hooků pro testy a spouštění na deskách, které ještě nejsou připojeny k hardwaru.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` a `volume_info` podporují `FsBulkDirDriver`; `mount_list` poskytuje počáteční snímek pro sledování připojení. Záznamy adresářů produkuje přímo vrstva jen pro čtení svazku na úrovni desky, neprocházejí deskriptorym blokového zařízení.
- `MountWatchDriver` (`watch`): `mount_watch_open` při prvním otevření osije snímek prostřednictvím háčku; deska hlásí horké zapojení přes `inject_mount_event`, ořadač aktualizuje snímek a rozbudí všechny čekající úlohy, stejné sledování podporuje více souběžných čekání. Přesáhne-li zpožděná fronta jednoho sledování 8 událostí, sbalí se do jednoho `Overflow`, volající strana by měla znovu přečíst `mount_list`. Úchyt nese identifikátor vlastníka, předání jinému ořadači vrátí `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` vrací z fondu rezervovaných fyzických stránek přímo mapovanou základní adresu a fyzický handle; ovladač ověřuje zarovnání a délku, `BareShmRegion` při destrukci vrátí kvótu přes `shm_free`. Výchozí zarovnání je 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` podporuje až 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` převezme již převedenou oblast přes `shm_adopt`, ve výchozím případě vrací `Unsupported`.
- `BareProcHook` (`proc`): `spawn` vrací pid a handle potrubí standardních proudů, `signal` doručuje `ProcSignal`; při ukončení podprocesu deska do síťového okruhu vloží dokončení `PROC_WAIT`, které `proc_wait_exit` dekóduje jako `ProcExitStatus`.
- `BareConsoleHook` (`tty`): `info` vrací `TtyInfo`, `set_raw` vrátí původní stav před přepnutím; `BareRawGuard` při destrukci přesně obnoví daný stav, lze ho bezpečně vnořit. Deska hlásí stisky kláves, stisk zrušovací klávesy nebo změnu velikosti okna přes `inject_tty_event`, `tty_next_event` rozbudí všechny čekající úlohy, stejná konzole podporuje více souběžných čekání; horní limit pro jedno volání je `BARE_TTY_EVENT_MAX`, typy událostí jsou `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): obsluha přerušení pouze nastavuje bity v atomární bitové mapě, `take_pending` ji na cyklickém jádře vyprazdňuje; ovladač každý signál zaznamená na naslouchacím objektu, který ho požadoval, a probudí úlohu, opakované signály se slučují. `inject_signal` umožňuje cyklickému vláknu signál doručit přímo. U handleů naslouchání se rovněž ověřuje vlastnictví; externí handle vrátí `InvalidInput`.

## ABI deskriptorů

`BareSubmitItem` je deskriptor s 12 poli v `#[repr(C)]` (včetně explicitního pole `_pad`), `slot_key` rovný nule znamená pouze ovládání bez vracení dokončení. Modul `op` definuje stabilní operační kódy:

- Souborové operace 1–16, síťové operace 32 a 33, sledovací operace 48 a 49.
- `flag` nese možnosti otevření, úroveň synchronizace, doporučení přístupu nebo směr připravenosti; `handle` je úchop souboru, socketu, sledování nebo procesu; `off` s `arg0` a `arg1` nese posun a dodatečné skaláry; `addr` a `len` popisují vstup, `out_addr` a `out_len` popisují výstup pevné délky.

`BareDoneItem` je záznam o 16 bajtech v `#[repr(C)]`: `slot_key` ukazuje zpět na slot, `res` je počet bajtů, úchop nebo záporný stav, `flag` je značka připravenosti nebo ukončení. Záporný stav se mapuje na `IoError`, původní kód se zachová.

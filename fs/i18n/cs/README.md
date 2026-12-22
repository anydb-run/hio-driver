# hio_fs

Asynchronní vrstva souborového systému knihovny hio.

Jedním otevřením, párem posuvných přenosů a skupinou volných operací pokrývá všechny požadavky storage engine na disk: čtení a zápis podle offsetu, tři úrovně perzistence, rezervování prostoru, cache advisories, vytváření katalogů, přejmenovávání a výpis.

Celé rozhraní neobsahuje žádné podmíněné kompilování podle operačního systému; stejné volání ovládá jak simulační paměť, tak backendy kqueue, io_uring i IOCP.

Otevřené možnosti jsou vázány na konkrétní ovladač a vrací přímo `File`. `File` implementuje traity posuvného pronájmu, takže univerzální pomocné funkce nemusí uvádět konkrétní typ ovladače.

`DirectBufWriter` skládá úseky libovolné délky do celých sektorů a zapisuje je do souborů otevřených v režimu bez bufferu. `FileBufReader` a `FileBufWriter` z bufferového poolu vypůjčí vždy jen jeden blok; když handle přestane být aktivní, blok se uvolní.

`send_file` spustí jádrový přenos pouze tehdy, když soubor a socket patří ke stejnému ovladači; `send_file_fallback` poskytuje poolovanou promezovací cestu pro backendy bez sendfile.

Všechny parametry cesty mají vlastní nezávislý životní cyklus. Lokální cesty s krátkým životním cyklem lze předat libovolné operaci bez nutnosti prodlužovat půjčení ovladače.

Výchozí je povolený `std`, který poskytuje pohodlné rozhraní pro `Path`/`OsString` i vzájemnou konverzi s `std::io::Error`; po vypnutí se builduje s `no_std + alloc`, cesty se předávají přes `PathArg`. `ext` povolí rozšířená metadata, zamykání rozsahů, rozptýlené a sběrové I/O i operace s odkazy, `watch` povolí `FileWatch`, oba vyžadují `std`.

## Hodnocení výkonu

${ ./bench.md }

## Klíčové vlastnosti

- Ovladač je kontext: `OpenOpt::new(driver)` zapamatuje ovladač, `open` vrací přímo `File`; `File` zároveň implementuje `AsyncReadAtRent`, `AsyncWriteAtRent` a `AsDriverFile`, čtení podle offsetu neposouvá kurzor a více čtenářů může sdílet stejný handle.
- Tři úrovně synchronizace: `sync_data` vyčistí jen data, `sync_barrier` zapíše i metadata na disk, `sync_all` projde až za write cache zařízení (na macOS jde o `F_FULLFSYNC`).
- Automatické skládání sektorů: `DirectBufWriter` vnitřně drží sektorově zarovnaný buffer, plný sektor se okamžitě zapíše na disk; při `flush` se poslední blok dokončí podle `FlushMode` — nulovým doplněním, nebo přečtením původního sectoru a zachováním jeho závěrečných bajtů. Na kritické cestě nedochází k alokaci z heapu.
- Poolované proudové čtení a zápis: `FileBufReader` i `FileBufWriter` zapůjčují bloky z [BufPool](https://docs.rs/hio_buf) podle potřeby, po vyprázdnění je okamžitě vracejí; nevyužívané deskriptory nezabírají paměť.
- Zero-copy bez křížových závislostí: `send_file` omezuje jen `SendFileDriver`, `AsDriverFile` a `AsDriverSock`, nejprve ověří, že soubor a socket pocházejí ze stejného ovladače, pak ovladač spustí `sendfile`, `SPLICE` nebo `TransmitFile`; tento balíček tedy nezávisí na žádném síťovém protokolu.
- Lineární vlastnictví deskriptoru: `close` spotřebuje deskriptor a čeká na asynchronní uzavření ovladačem; destruktor ho uvolní synchronně v volajícím vlákně přes `file_drop`, s nulovou alokací a bez závislosti na spouštěči.

## Rozložení souborů

- `src/error.rs`: odvětví `Io`, `InvalidSectorSize` a `DriverMismatch` chyby `FsError`, alias `Result` a konverze do `std::io::Error`.
- `src/opt.rs`: řetězový builder `OpenOpt` pokrývající čtení/zápis, vytvoření, exkluzivní vytvoření, truncování, přidávání, přímý zápis, bypass cache a bits oprávnění.
- `src/file.rs`: otevírání, posuvné přenosy, čtení s doplněním a zápis s vyprazdňováním, synchronizace, truncování, rezervace, advisories, metadata a zavírání `File`.
- `src/op.rs`: volné funkce pro čtení/zápis celého souboru a správu katalogů, přijímají ovladač a cestu.
- `src/sched.rs`: `IoSched`, `IoPermit`, `IoPermitFut` a `DEFAULT_MAX_INFLIGHT_COST`, omezení bajtů v přenosu podle kategorie I/O.
- `src/buf_io/`: `DirectBufWriter`, `FlushMode`, `FileBufReader` i `FileBufWriter`, sdílená smyčka opakování po přerušení a dočasného ukládání.
- `src/ext.rs`: rozšířené operace pod feature `ext`, včetně časových štítků, inode, zamykání rozsahů a hard linků, symbolických odkazů.
- `src/watch.rs`: `FileWatch` pod feature `watch`, zúší sledování adresáře na jediný název souboru.
- `src/send_file.rs`: `send_file` a `send_file_fallback`.
- `examples/fs_direct.rs`: kompletní ukázka zápisu fragmentů nepravidelné velikosti bez bufferu s následným přečtením a ověřením pomocí poolovaného čteče.

## Použití a rozhraní

Následující kompletní spustitelný příklad odpovídá `examples/fs_direct.rs`:

```rust
//! Sectorem zarovnaný zapisovač zapíše bloky liché délky do souboru bez mezipaměti a poolovaný čtenář je poté přečte zpět.
//!
//! Simulovaný backend drží celý příklad v paměti, takže ho lze spustit v jakémkoli prostředí aniž by se dotýkal skutečných deskriptorů. Každý future je
//! poháněn malou smyčkou níže, není potřeba žádný crate pro executor.

use std::{
  future::Future,
  io,
  path::Path,
  pin::pin,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_buf::BufPool;
use hio_fs::{DirectBufWriter, File, FileBufReader, FlushMode, OpenOpt, read as read_all};
use hio_mock::MockDriver;
use hio_trait::DriverCfg;

/// Velikosti bloků předaných zapisovači – žádné nejsou sectorem zarovnány.
const CHUNK_LEN_LI: [usize; 4] = [13, 317, 5000, 1];

/// Adresář, do kterého příklad zapisuje.
const DIR: &str = "/demo";

/// Mezi kroky smyčky opakovaně dotazuje `fut` a pohání ho dokud nedojde k dokončení.
fn block_on<F: Future>(driver: &MockDriver, fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    driver.tick();
  }
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  // Předtím, než backend deklaroval podporu, simulovaný backend odmítal otevírání bez mezipaměti.
  driver.set_direct_io(true);

  block_on(&driver, hio_fs::create_dir_all(&*driver, DIR))?;
  let path = Path::new(DIR).join("log.bin");

  // Bloky libovolné délky se streamově skládají do celých sektorů.
  let chunk_li: Vec<Vec<u8>> = CHUNK_LEN_LI
    .iter()
    .enumerate()
    .map(|(idx, &len)| vec![idx as u8 + 1; len])
    .collect();
  let file = block_on(
    &driver,
    OpenOpt::new(Rc::clone(&driver))
      .read(true)
      .write(true)
      .create(true)
      .truncate(true)
      .direct(true)
      .open(&path),
  )?;
  let mut writer = DirectBufWriter::new(file);
  writer.flush_mode(FlushMode::ZeroPad);
  // Nulový doplněk posledního sektoru se ořezá zpět na logickou délku.
  writer.exact_len(true);
  for chunk in &chunk_li {
    block_on(&driver, writer.write(chunk))?;
  }
  let written = writer.pos();
  block_on(&driver, writer.close())?;
  println!("staged {written} bytes into whole sectors");

  // Načteno zpět najednou přes jeden poolový blok – získají se přesně tyto bajty.
  let expect: Vec<u8> = chunk_li.concat();
  let file = block_on(&driver, File::open(Rc::clone(&driver), &path))?;
  let mut reader = FileBufReader::new(file, Rc::new(BufPool::new()));
  let mut got = vec![0u8; expect.len()];
  block_on(&driver, reader.read_exact(&mut got))?;
  block_on(&driver, reader.close())?;

  assert_eq!(got, expect, "the pooled reader must reproduce the payload");
  let stored = block_on(&driver, read_all(&driver, &path))?;
  println!("read {} bytes back through the pooled reader", got.len());
  println!("stored length on the file is {}", stored.len());
  Ok(())
}
```

## Rozhraní

### Otevírání

Každá metoda `OpenOpt` builder spotřebuje a vrátí; `open` vypůjčí builder a dokončí otevření. `direct(true)` vyžaduje, aby backend nativně umožnil přenos bez bufferu; když zařízení tuto podmínku nesplní, otevření se nepodaří přímo místo tichého přepadení na page cache — degradační větva volajícího je tak vždy dosažitelná.

```rust
let file = OpenOpt::new(driver)
  .read(true)
  .write(true)
  .create_new(true)
  .direct(true)
  .mode(0o640)
  .open("payload.bin")
  .await?;
```

`raw_opt` vyzve spodní `hio_trait::OpenOpt`, `driver` vyzve vázaný ovladač.

### Posuvné přenosy a správa úložiště

`File::read_at` a `write_at` každý zahájí jeden přenos a vrátí skutečný počet bajtů a buffer. `read_exact_at` a `write_all_at` se interně cyklovaní, při každém kroce se do zobrazení stejného bufferu předá jen dosud nezpracovaný úsek, po celou dobu bez kopírování bajtů. `readv_at` a `writev_at` vyžadují, aby driver implementoval `FsExtDriver`, přijímají rozptýlené a sběrové buffery a volají se přes `&self`; `read_to_end(off, prealloc_max)` čte od zadaného offsetu do konce souboru.

`sync_data`, `sync_barrier` a `sync_all` odpovídají třem úrovním perzistence; `set_len` soubor zkrátí nebo rozšíří, `allocate` rezervuje prostor bez prodloužení souboru, `advise` informuje o režimu přístupu, `stat` načte metadata, `close` spotřebuje deskriptor a čeká na jeho uvolnění; destruktor ho přes `file_drop` synchronně vrátí – na žádné z obou cest nedochází k úniku deskriptoru.

`File::open` otevře v režimu pouze pro čtení, `File::create` vytvoří pro zápis s truncováním, `File::from_raw` přebere již otevřený handle z backendu.

### I/O plánování

`IoSched` podle `IoClass` a `IoOpKind` omezuje bajty v přenosu; požadavky přesahující rozpočet se nejdřív pozastaví, až hotové I/O vrátí kvótu, pak se propustí.

- `new(max_inflight_cost)` a `with_default` vytvoří plánovač, `DEFAULT_MAX_INFLIGHT_COST` je 4 MiB.
- `acquire` vrátí `IoPermitFut`, po získání `IoPermit` lze zahájit operaci.
- `read_at`, `write_at`, `readv_at` a `writev_at` provádějí v rámci povolení odpovídající přenosy s pevným posunem; všechny čtyři přijímají pouze `&File<D>` a čtení či zápis se stejným deskriptorem, ale různým posunem, mohou probíhat souběžně; `readv_at` a `writev_at` navíc vyžadují `FsExtDriver`.
- `set_share`, `share`, `set_class_cfg` upravují podíl a parametry nákladu jednotlivých kategorií I/O.

### Rozšířené operace

Po povolení `ext` poskytuje `hio_fs::ext` `birthtime_ns`, `ino`, `try_lock_range`, `unlock_range`, `read_link`, `symlink`, `hard_link`, `set_time` a `unsafe fn from_raw`. Zamykání rozsahů a operace s odkazy vyžadují `FsExtDriver`.

Po povolení `watch` `FileWatch::open` přijímá driver, cestu a `WatchFilter`, `next` zapíše události adresáře do `Vec<DirEvent>` poskytnutého volajícím, `close` uvolní sledování.

### Sektorový zápis

`DirectBufWriter::new` používá 4 KB sektory, `with_sector` přijme libovolnou mocninu dvojky nejméně 4 KB; neplatná hodnota vrací `FsError::InvalidSectorSize`.

`write` přijme řez libovolné délky, plný sektor se okamžitě zapíše na disk; `flush` dokončí poslední blok, poté lze pokračovat zápisem; `close` dokončí, při potřebě truncuje na zapsanou délku a zavře. Při selhání zápisu sektor zůstává dočasně interně; následující `write` nebo `flush` ho nejprve zopakuje, volající nemusí data odevzdávat znovu.

`flush_mode` zvolí způsob dokončení: `FlushMode::ZeroPad` pouze doplní nulami, `FlushMode::ReadModifyWrite` nejprve přečte původní sektor a zachová bajty za logickým koncem. `sync_on_flush` způsobí, že každý zápis na disk projde write cache zařízení. `exact_len` nastaví délku souboru na logickou zapsanou délku, platí pouze při nulovém doplnění — read-modify-write slouží právě k zachování závěru sectoru.

### Poolované streamování čtení a zápisu

`FileBufReader::new` používá bloky 64 KB, `with_class` určí `SizeClass`. `fill_buf` vypůjčí aktuální okno, `consume` vrátí prefix, `read` a `read_exact` zkopírují přímo do slice volajícího. Vypuštěné okno se okamžitě vrátí do poolu; `release_idle` vrátí i nepročtené okno do bufferového poolu a posune offset souboru zpět na nepročtené bajty, které příští čtení znovu načte.

`FileBufWriter::new` a `with_class` se používají stejně. `write_all` dočasně ukládá bajty do poolového bloku, plný blok se okamžitě odesle; `flush` odesle zbývající bajty a vrátí buffer. Krátký zápis pokračuje od pozastaveného offsetu, `Interrupted` se interně opakuje, bufferový blok se kvůli tomu nepůjčuje znovu.

Pro soubory bez bufferu použijte `DirectBufWriter`: poolovaný zápisovatel může při `flush` odeslat méně než jeden sektor.

### Přenos souborů bez kopírování

`send_file` přijme `AsDriverFile` a `AsDriverSock`, po ověření, že oba patří ke stejnému ovladači, v smyčce spouští jádrové přenosy, dokud se nedostaví požadovaná délka nebo se nedosáhne konce souboru; vrátí skutečně přenesený počet bajtů.

`send_file_fallback` je určena pro přenosy, které mají pouze `AsyncWriteRent`: v blocích 64 KB vypůjčuje z bufferového poolu, načte a ihned zapíše; blok se po každém odeslání vrátí. Zapsatelný rozsah každého čtení se zúží na požadovaný interval, ovladač nečte mimo tento interval.

### Volné operace

`read` načte celý soubor, `write` přepíše celý soubor, `metadata` načte metadata cesty, `create_dir`, `create_dir_all`, `remove_file`, `remove_dir`, `rename`, `sync_dir` a `read_dir` odpovídají katalogovým operacím se stejným názvem, `list_file_li` vrací pouze názvy běžných souborů v katalogu.

## Podrobnosti hodnocení výkonu

${ ./bench/detail.md }

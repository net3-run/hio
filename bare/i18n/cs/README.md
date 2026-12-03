# hio_bare

Backend hio pro holé železo a unikernel. Nahrazuje systémová volání jedním `BarePlatHook` dodávaným kódem na úrovni desky: monotónní hodiny, krátké čekání `sevl`/`wfe`, dlouhý spánek `wfi` a mezi-jaderová přerušení, a dva dokonovací kruhy pro bloková zařízení a síťové karty. Doménové schopnosti – vyčíslování svazků, naslouchání připojení, sdílená paměť, izolace úloh, konzole i signály – se připojují přes odnímatelné doménové háčky, takže není nutné vtěsnat všechna zařízení do jednoho rozhraní.

Řidiči závisí pouze na `core` a `alloc` a lze je přímo kompilovat pro `target_os = "none"`. Podávání zůstává v kompetenci vlákna smyčky: běhové prostředí bere deskriptory z podávacích front a programuje zařízení, po dokončení zařízení se do dokončovacího prstence háku doplní `BareDoneItem`; hák provádí pouze operace na straně přerušení bez alokace a bez blokujících zámků. Doménové háky se synchronně provádějí na jádru vlastníka, mohou krátce držet zámek na úrovni desky, ale nesmí blokovat ani usínat.

## Základní vlastnosti

- Dva podávací prstence a dva dokončovací prstence: požadavky na bloková zařízení a síť se frontují zvlášť, kód na úrovni desky bere deskriptory podle fronty a na straně přerušení se dokončení dopĺňují podle klíče slotu.
- Růst tabulky slotů podle potřeby: při spustení řidiče se sloty nerezervují, kapacita roste od prvního zápisu po stránkách až po horní limit `sq_cap`, adresa slotu zůstává stabilní po celou dobu životního cyklu deskriptoru.
- Ochrana generacemi proti přepoužití: při uvolnění slotu se generace zvýší, pozdní dokončení po zrušení úlohy je kvůli neshodě generace počítáno jako zastaralé a nepřisoudí se přepoužitému slotu.
- Probuzení bez ztráty: generace probuzení a počet dokončení jsou sloučeny do jednoho `AtomicU64`, jedna CAS převezme oznámení a posune generaci; před usnutím se ve stejné kritické sekci ověří, krátké čekání používá `sevl`/`wfe`, dlouhé čekání používá `wfi` plus meziprocesorové přerušení.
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

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Vyvolání sev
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
- `submit_wait`: nejdřív podá, poté vyprázdní oba dokončovací prstence; při absenci dokončení podle časového limitu vstoupí do krátkého čekání nebo `wfi`, při buzení mezijadrovým přerušením vrátí nulu.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: počet slotů v letu, zastaralých dokončení, osiřelých položek uvolněných dokončením po zrušení, dočasně uložených deskriptorů a deskriptorů čekajících na vyzvednutí.
- `local_wake`: vrátí `BareWake` ukazující na tuto smyčku.
- `BareQueue` rozlišuje bloková zařízení a síťové fronty odesílání; `slot_leak_cnt` hlásí sloty, které nebyly vráceny při destrukci ovladače, pro deskové testy k ověření úniků.

### Platforma a topologie

- `BarePlatform<H>` implementuje `Platform`: `probe_topo` vrací jednoprocesorové `BareTopo`, `new_driver` sestaví hák pomocí `H::default()`; desky vyžadující běhové parametry používají přímo `BareDriver::new_on`.
- `BareTopo::new` (a `Default`) vytváří jednojádrovou homogenní výkonnostní topologii, `with_cpu_li` přijímá tabulku procesorů dodanou deskou; `pin_current` zaznamená aktuální jádro, `pin_verify` záznam ověří.
- `BareWake` implementuje `RemoteWake`: `wake` zvýší generaci buzení a vyvolá mezijadrové přerušení, `wake_from_core` použije `sev`, když zdrojové jádro je zároveň jádrem vlastníka.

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
- `dir_watch_next` jednorázově vezme všechny události daného sledování; při zrušení úlohy se vymažou pouze čekatelé, bez zbývající událostí.
- `dir_watch_close` je idempotentní, události po uzavření se zahodí, pozdější čekání vrátí `Closed`.
- `proc_wait_exit` a `raw_fd_wait` procházejí síťovým dokončovacím kruhem a dekódují stav ukončení, respektive příznak připravenosti; sledovací handle surového deskriptoru je `BareRawHandle`. Pokud je současně povolen `proc` a je zavěšen hook, `proc_wait_exit` se nejprve zeptá `BareProcHook::wait_exit`; když hook vrátí `Unsupported`, vrátí se k dokončovacímu kruhu.

### Doménové háky

Doménové hooky jsou v ovladači uloženy jako `&'static dyn` a zavěšují se pomocí `set_*_hook`. Nezavěšený hook způsobí, že příslušné volání vrátí `Unsupported`, a `IoDriver::cap()` vymaže odpovídající bit; konstanta `CAP` stále odráží vlastnosti z doby kompilace. `BareNullHook` je plně prázdná implementace platformních hooků pro testy a spouštění na deskách, které ještě nejsou připojeny k hardwaru.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` a `volume_info` podporují `FsBulkDirDriver`; `mount_list` poskytuje počáteční snímek pro sledování připojení. Záznamy adresářů produkuje přímo vrstva jen pro čtení svazku na úrovni desky, neprocházejí deskriptorym blokového zařízení.
- `MountWatchDriver` (`watch`): při prvním otevření `mount_watch_open` použije hák k naplnění snímku; deska hlásí připojení/vypojení přes `inject_mount_event`, řidič aktualizuje snímek a pobudí čekající úlohy. Při zácpě přes 8 položek u jednoho sledování se zmažou na jednu `Overflow`, volající straně je třeba znovu číst `mount_list`. Úchop nese identifikátor vlastníka, předání jinému řidiči vrátí `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` vrací z fondu rezervovaných fyzických stránek přímo mapovanou základní adresu a fyzický handle; ovladač ověřuje zarovnání a délku, `BareShmRegion` při destrukci vrátí kvótu přes `shm_free`. Výchozí zarovnání je 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` podporuje až 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` převezme již převedenou oblast přes `shm_adopt`, ve výchozím případě vrací `Unsupported`.
- `BareProcHook` (`proc`): `spawn` vrátí pid a úchopy potrubí pro standardní proudy, `signal` odešle `ProcSignal`, `wait_exit` nahlásí `ProcExitStatus`; `proc_wait_status` zpřístupňuje dotaz na stav ukončení.
- `BareConsoleHook` (`tty`): `info` vrací `TtyInfo`, `set_raw` vrací původní stav před přepnutím; `BareRawGuard` při destrukci tento stav přesně obnoví a lze bezpečně vnořovat. Deska pomocí `inject_tty_event` hlásí stisk klávesy, stisk přerušovací klávesy nebo změnu velikosti okna, `tty_next_event` probudí čekající úlohu; limit jedné události je `BARE_TTY_EVENT_MAX`, typy událostí jsou `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): rutinka obsluhy přerušení pouze nastaví bity atomové bitmapy, `take_pending` vyprázdní na jádru smyčky; řidič zadrží každý typ signálu do sledování, které si ho vyžádalo, a pobudí úlohy, opakované signály se sloučí. `inject_signal`/`inject_signal_set` umožňují vláknu smyčky přímé odeslání. Úchopy pro sledování ověřují vlastníka stejně, cizí úchop vrátí `InvalidInput`.

## ABI deskriptorů

`BareSubmitItem` je deskriptor s 12 poli v `#[repr(C)]` (včetně explicitního pole `_pad`), `slot_key` rovný nule znamená pouze ovládání bez vracení dokončení. Modul `op` definuje stabilní operační kódy:

- Souborové operace 1–16, síťové operace 32 a 33, sledovací operace 48 a 49.
- `flag` nese možnosti otevření, úroveň synchronizace, doporučení přístupu nebo směr připravenosti; `handle` je úchop souboru, socketu, sledování nebo procesu; `off` s `arg0` a `arg1` nese posun a dodatečné skaláry; `addr` a `len` popisují vstup, `out_addr` a `out_len` popisují výstup pevné délky.

`BareDoneItem` je záznam o 16 bajtech v `#[repr(C)]`: `slot_key` ukazuje zpět na slot, `res` je počet bajtů, úchop nebo záporný stav, `flag` je značka připravenosti nebo ukončení. Záporný stav se mapuje na `IoError`, původní kód se zachová.


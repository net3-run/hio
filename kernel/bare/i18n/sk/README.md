# hio_bare

Backend pre hio v režime baremetal a unikernel. Namiesto systémových volaní používa `BarePlatHook` dodávané kódom úrovne dosky: monotónny čas, krátke čakanie `sevl`/`wfe`, dlhé usnutie `wfi` a medzijadrové prerušenia, a dva kompletačné prstence pre blokové zariadenia a sieťové karty. Funkcie ako enumerácia zväzov, sledovanie montovania, zdieľaná pamäť, izolácia úloh, konzola a signály sa pripájajú prostredníctvom odoberateľných doménových hákov, bez nutnosti vtĺkať všetky zariadenia do jediného rozhrania.

Riešenie závisí len na `core` a `alloc` a dá sa priamo kompilovať na `target_os = "none"`. Odovzdávanie zostáva pod kontrolou slučkového vlákna: runtime preberá deskriptory z odovzdávacej fronty a programuje zariadenie; po dokončení zariadenia dopĺňa `BareDoneItem` do dokončujúceho kružníka háčika. Háčik vykonáva len operácie na strane prerušenia bez alokácie a bez blokujúcich zámkov. Doménové háčiky sa synchronne vykonávajú na vlastníckom jadre, môžu krátkodobo držať zámky úrovnou dosky, ale nesmú blokovať ani zaspávať.

## Hlavné vlastnosti

- Dva odovzdávacie kružníky a dva dokončujúce kružníky: požiadavky blokových zariadení a sietí sa frontujú oddelene; kód úrovnou dosky preberá deskriptory podľa fronty, strana prerušenia dopĺňa dokončenia podľa kľúča slotu.
- Rast tabuľky slotov podľa potreby: pri štarte riešenia sa sloty nevyhradzujú vopred, kapacita rastie stránkovými prírastkami pri prvom zápise až po limit `sq_cap`; adresa slotu zostáva stabilná po celý životný cyklus deskriptora.
- Číslo generácie proti opätovnému použitiu: pri uvoľnení slotu sa číslo generácie zvýši; oneskorené dokončenia po zrušení úlohy sa kvôli neshode generácie počítajú ako zastarané a nezasia opäť použité sloty.
- Bezstratové prebudzenie: Generácia prebudenia a počet dokončení sú zabalené do jedného `AtomicU64`, kde jeden CAS prevezme notifikáciu a posunie generáciu; overenie sa vykonáva v rovnakom kritickom úseku pred usnutím, krátke čakanie používa `sevl`/`wfe`, dlhé čakanie používa `wfi` spolu s medijadrovým prerušením.
- Ortogonálne vlastnosti: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` sú navzájom nezávislé; predvolane sú všetky vypnuté, dajú sa ľubovoľne kombinovať a kompilovať pre `aarch64-unknown-none` aj `x86_64-unknown-none`.
- Zásuvné doménové hooky: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` sa registrujú cez `BareDriver::set_*_hook`; ak hook chýba, príslušná schopnosť vráti `Unsupported` a `cap()` následne túto schopnosť tiež vypne.
- Overenie vlastníctva úchytu: úchyt pre monitorovanie pripojení a monitorovanie signálov nese identifikátor vlastníka; ak sa prenesie do iného riešenia, vráti sa `InvalidInput` a nedôjde k omylnému zásahu do nesúvisiacich slotov.
- Žiadna závislosť na štandardnej knižnici: interná implementácia chýb v ovladači má ručne implementované `Display` a prevedie sa na `hio_trait::IoError`, pričom sa zachovávajú pôvodné stavové kódy zariadenia; doménové háky vracejú priamo `IoResult`, verejné rozhranie neodhaluje internú chybovú enumeráciu.

## Prepínanie funkcií

| Názov funkcie | Spriegozené | Nové schopnosti                                                        |
| -------- | ------------ | ------------------------------------------------------------------------ |
| Výchozia prázdna | Žiadne | `BareDriver`, `BarePlatform`, `BareQueue`, `BareSubmitItem`, `BareDoneItem`, `BarePlatHook`, `BareNullHook`, `BareTopo`, `BareWake`, `slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`, `BareSock`, `BareUnboundSock`, `BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`, `BareFile`, `FsBulkDirDriver` a `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`, `MountWatchDriver`, `BareDirWatch`, `BareMountWatch`, `BareRawHandle` |
| `shm`    | Žiadne       | `ShmDriver`, `BareShmRegion`, `BareShmHook` a konštanty zarovnania       |
| `proc`   | Žiadne       | `ProcSpawnDriver`, `BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`, `BareRawGuard`, `BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`, `BareSignal`, `BareSignalHook`                            |

`hio_slab` sa zavádza iba v rezoch, ktoré vyžadujú uvoľniteľnú tabuľku slotov; `shm` a `proc` sú plne riešené doménovými háčikmi a netiahnu túto závislosť.

## Ukladanie súborov

| Súbor                    | Obsah                                                                |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Exporty modulov a verejné rozhranie.                                 |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` a prenositeľný `BareNullHook`.        |
| `src/driver/`            | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake`, fronty deskriptorov a tabuľka slotov s rastom podľa potreby. |
| `src/future.rs`          | Úlohy čakajúce na dokončenie: stav, výsledok fixnej dĺžky, čítači a zápisní bufre. |
| `src/error.rs`           | Klasifikácia interných chýb a dekodovanie stavu dokončenia.          |
| `src/event_queue.rs`     | Fronta udalostí spoločná pre pripojenia, adresáre a konzolu.         |
| `src/op.rs`              | Oper kód deskriptora, optionálne bity a znacovky dokončenia.         |
| `src/fs.rs`              | Implementácia `FsDriver` a `BareFile`.                               |
| `src/fs_bulk.rs`         | Implementácia `FsBulkDirDriver`: hromadné adresáre a informácie o zväzoch. |
| `src/net.rs`             | Implementácia `NetDriver`, `BareSock`, `BareUnboundSock` a `BareBufPool`. |
| `src/watch.rs`           | Implementácia `WatchDriver`, `BareDirWatch` a fronta udalostí adresára. |
| `src/mount.rs`           | Implementácia `MountWatchDriver`, `BareMountWatch` a fronta udalostí horúceho výberu. |
| `src/shm.rs`             | Implementácia `ShmDriver` a `BareShmRegion`.                         |
| `src/proc.rs`            | Implementácia `ProcSpawnDriver` a dopyt o stave ukončenia.           |
| `src/tty.rs`             | Implementácia `TtyDriver`, `BareRawGuard` a fronta udalostí konzoly. |
| `src/signal.rs`          | Implementácia `SignalDriver`, `BareSignal` a doručenie cez bitový map. |
| `tests/bare_sim.rs`      | Deterministická simulácia: vkladanie dokončení, medzijadrové prerušenia, časové limity a zrušenia. |
| `tests/bare_ext_sim.rs`  | Simulácia doménových háčikov: enumerácia zväzov, pripojenia, zdieľané stránky, úlohy, konzola a signály. |

## Používanie a rozhranie

Kód úrovnou dosky najprv implementuje háčik a potom prenechá riešenie slučkovému vláknu:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Rámec háčika úrovnou dosky: každá metóda číta alebo riadi príslušný hardvér.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Prečítanie časovača dosky
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Spustenie sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Opätovné overenie generácie prebuzenia, potom wfi alebo hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Spustenie medzijadrového prerušenia
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Presunutie neošetrených blokových dokončení do out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // Presunutie neošetrených sieťových dokončení do out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Slučkové vlákno najprv vyfiltruje predbežné deskriptory, nímich programuje zariadenie, potom čaká na dokončenie alebo medzijadrové prebudenie.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Programovanie blokového zariadenia pomocou item_li[..n].
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` akceptuje `Arc<dyn BarePlatHook>`, kód úrovnou dosky si môže ponechať úchyt toho istého háčika pre vkladanie prerušení, zatiaľ čo slučkové vlákno naďalej drží `Rc<BareDriver>`.

### Riešenie

- `new` / `new_on`: vytvorenie riešenia a úchytu prebuzenia podľa `DriverCfg`, logické jadro predvolane nula.
- `with_shared_hook`: vytvorenie riešenia so zdieľaným háčikom, čo uľahčí kódu úrovnou dosky ponechať vstupný bod prerušenia.
- `now_ns`: prečítanie monotónneho časovača dosky, zároveň spĺňa `Clock`.
- `flush_submit`: presúna predbežné deskriptory do dostupnej odovzdávacej fronty; ak `submit_all` je false, za jedenkrát najviac 32 položiek.
- `drain_blk_submit_li` / `drain_net_submit_li`: vyberie deskriptory podľa kategórie zariadenia, vráti počet zapísaných položiek.
- `submit_wait`: najprv odovzdá, potom vyprázdni dva dokončujúce kružníky; pri absencii dokončení vstúpi podľa časového limitu do krátkeho čakania alebo `wfi`, pri prebudení medzijadrovým prerušením vráti nula.
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: Počet slotov v behu, zastaraných dokončení, osirelcov uvoľnených dokončením po zrušení, dočasných deskriptorov a čakajúcich deskriptorov.
- `local_wake`: vráti `BareWake` ukazujúci na toto slučkové vlákno.
- `BareQueue` rozlišuje odosielacie fronty blokového zariadenia a siete; `slot_leak_cnt` hlási sloty, ktoré sa pri deštruktore ovládača ešte nevrátili, slúži na kontrolu únikov v testoch na úrovni dosky.

### Platforma a topológia

- `BarePlatform<H>` implementuje `Platform`: `probe_topo` vráti jednjadrový `BareTopo`, `new_driver` konštruuje háčik pomocou `H::default()`; dosky vyžadujúce parametre v prevádzke používajú priamo `BareDriver::new_on`.
- `BareTopo::new` (a `Default`) vytvára jednajadrovú homogénnu výkonnostnú topológiu; `with_cpu_li` prijme tabuľku procesorov dodávanú s doskou; `pin_current` zaznamená aktuálne jadro, `pin_verify` overí záznam.
- `BareWake` implementuje `RemoteWake`: `wake` zvýši generáciu prebuzenia a spustí medzijadrové prerušenie, `wake_from_core` pri zdroji rovnajúcom sa vlastníckemu jadru prejdí na `sev`.

### Súborový systém

Po zapnutí `fs` implementuje `FsDriver`, typ úchytu je `BareFile`, `Cap::direct_io` je true.

- Otvorenie, čítanie, zápis, synchronizácia, úprva dĺžky, predvyhrádanie, prístupová rada a uzavretie idú cez blokovú odovzdávaciu frontu; bufre a cesty drží úloha do dokončenia.
- `file_stat` a `fs_stat` kopírujú `FileStat` vrátený zariadením z výsledkového bufra slotu; výsledkový buffr má fixnú dĺžku 128 bajtov.
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` a `fs_sync_dir` dopĺňajú len stav.
- `fs_read_dir` vráti `Unsupported`: záznamy adresára majú premenlivú dĺžku názvu súboru, fixný deskriptorový ABI to nevie vyjadriť, doska potrebuje vlastný formát záznamov.

### Sieť

Po zapnutí `net` implementuje `NetDriver`.

- `sock_open` pridelí číslo soketu a odovzdá riadiaci deskriptor do sieťovej odovzdávacej fronty, optionálne bity sú v module `op`; `sock_adopt` premení neviazaný úchyt na slučkom vlastnený `BareSock`.
- `buf_pool_new` vráti `BareBufPool`, zaznamená počet blokov a bajty na blok; ak je počet blokov alebo bajty na blok nula, odmieta. `ManagedBuf` je `Vec<u8>`.
- `sock_close` ide cez sieťový dokončujúci kružník, po dokončení sa úchyt vráti.

### Monitorovanie

Po zapnutí `watch` implementuje `WatchDriver`.

- `dir_watch_open` uloží cestu a filtračné bity, odmieta prázdny filter; doska po zísaní zmeny adresára slučkovým vláknom volá `inject_dir_event`, riešenie zaznamená udalosti a prebudí príslušnú úlohu.
- Pri zničení monitorovacieho úchytu sa vymaže vlastné udalosti a čakatelia, aj bez explicitného `dir_watch_close` nezostane nič.
- `dir_watch_next` jednorazovo preberie všetky udalosti daného monitorovania; pri zrušení úlohy sa vypocú len čakatelia, bez zvyšných udalostí.
- `dir_watch_close` je idempotentný, udalosti po uzatvorení sa zahodia, ďalšie čakania vráťia `Closed`.
- `proc_wait_exit` a `raw_fd_wait` používajú sieťový dokončovacie kruhy, pritom rozdešifrujú stav ukončenia a príznak hotovosti; sledovacie uchu pre hrubý deskriptor je `BareRawHandle`. Ak je súčasne zapnuté `proc` a priradený háčik, `proc_wait_exit` najprv opýta `BareProcHook::wait_exit`; ak háčik vráti `Unsupported`, prejdeme späť na dokončovacie kruhy.

### Doménové háčiky

Doménové háčiky sa v ovládači ukladajú v tvare `&'static dyn`, pripájajú sa cez `set_*_hook`. Nepripojený háčik spôsobí, že príslušné volanie vráti `Unsupported`; `IoDriver::cap()` odstráni príslušný bit; konštanta `CAP` stále odzrkadľuje funkcie z času kompilácie. `BareNullHook` je úplne prázdna implementácia platformového háčika, určená pre testovanie a spúšťanie na doskách, ktoré ešte nemajú pripojený hardvér.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` a `volume_info` podporujú `FsBulkDirDriver`; `mount_list` poskytne počiatočný snímkom pre monitorovanie pripojení. Záznamy adresára produkuje len čitateľná vrstva zväzu dosky, nejdú cez blokový deskriptor.
- `MountWatchDriver` (`watch`): `mount_watch_open` pri prvom otvorení osiaje snímkom cez háčik; doska nahlasuje horúce výbery cez `inject_mount_event`, riešenie aktualizuje snímok a prebudí čakajúce úlohy. Ak hromadenie jedného monitorovania presiahne 8, preloží sa na jeden `Overflow`, volajúci by mal opätovne prečítať `mount_list`. Úchyt nese identifikátor vlastníka, prenesenie do iného riešenia vráti `InvalidInput`.
- `BareShmHook` (`shm`): `shm_alloc` vráti základnú adresu priameho mapovania a fyzické uchu z rezervovaného poolu fyzických strán; ovládač overí zarovnanie a dĺžku, `BareShmRegion` po deštruktore vráti kvótu cez `shm_free`. Výchozie zarovnanie je 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` podporuje až 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` cez `shm_adopt` prevzme už prenesenú oblasť, výchozia hodnota vráti `Unsupported`.
- `BareProcHook` (`proc`): `spawn` vráti pid a úchyt pipy štandardných prúdok, `signal` doručí `ProcSignal`, `wait_exit` nahlasuje `ProcExitStatus`; `proc_wait_status` odhaľuje dopyt o stave ukončenia.
- `BareConsoleHook` (`tty`): `info` vráti `TtyInfo`, `set_raw` vráti pôvodný stav pred prepnutím; `BareRawGuard` po deštruktore presne obnoví tento stav, bezpečne sa dá hniezdiť. Doska hlási stlačenie kľúča, stlačenie storna alebo zmenu veľkosti okna cez `inject_tty_event`; `tty_next_event` prebudí čakajúce úlohy; horná hranica pre jedno udanie je `BARE_TTY_EVENT_MAX`, typ udania je `BareTtyEvent` / `BareTtyEventKind`.
- `BareSignalHook` (`signal`): rutina prerušenia len nastaví atómový bitmap, `take_pending` vyprázdni na slučkovom jadre; riešenie zaznamená každý signál na monitorovanie, ktoré o ne požiadalo, a prebudí úlohu, opakované signály sa zlúčia. `inject_signal`/`inject_signal_set` umožňujú slučkovému vláknu priamy vklad. Monitorovací úchyt rovnako overuje vlastníka, vonkajší úchyt vráti `InvalidInput`.

## Deskriptorové ABI

`BareSubmitItem` je 12-políčkový deskriptor `#[repr(C)]` (vč. explicitného dopĺňacieho poľa `_pad`), `slot_key` nula znamená len riadenie, bez spätného vracia dokončenia. Modul `op` poskytuje stabilné oper kódy:

- Súborové operácie 1 až 16, sieťové operácie 32 a 33, monitorovacie operácie 48 a 49.
- `flag` nese optionálne bity otvorenia, úroveň synchronizácie, prístupovú radu alebo smer hotovosti; `handle` je úchyt súboru, soketu, monitorovania alebo procesu; `off` a `arg0`, `arg1` nesú ofsady a ďalšie skalárne hodnoty; `addr` a `len` popisujú vstup, `out_addr` a `out_len` popisujú výstup fixnej dĺžky.

`BareDoneItem` je 16-bajtový záznam `#[repr(C)]`: `slot_key` odkazuje späť na slot, `res` je počet bajtov, úchyt alebo záporný stav, `flag` je značka hotovosti alebo ukončenia. Záporný stav sa mapuje na `IoError`, pôvodný kód sa zachováva.


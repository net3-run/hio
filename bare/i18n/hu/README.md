# hio_bare

hio bare-metal és unikernel háttérkelléke. A lapkaszintű kódotól biztosított `BarePlatHook` helyettesíti az operációs rendszer-hívásokat: monotón óra, `sevl`/`wfe` rövid várakozás, `wfi` hosszú alvás és magok közötti megszakítások, valamint két befejezésgyűrű a blokk eszközök és a hálózati kártyák számára. A kötélenumerálás, csatolási figyelés, közös memória, feladat-elválasztás, konzol és jelek doménum-képességei beépíthető doménhook-okon keresztül csatlakoznak, így nem kell minden eszközt egyetlen interfészbe beleszorítani.

A driver csak a `core` és az `alloc` függőségekre támaszkodik, és `target_os = "none"` esetén közvetlenül fordítható. A submit-ot továbbra is a ciklus-szál kezeli: a runtime a submit-gyűrűből veszi ki a deskriptorokat és programozza az eszközöket, az eszköz befejezése után a hook befejezési gyűrűjébe íródik vissza a `BareDoneItem`; a hook csak allokalást nem igénylő, blokkolást nem igénylő, lock-mentes megszakítási oldali műveleteket végez. A domain-hookok az owner magon szinkronban futnak, rövid ideig tarthatják a táblaszintű lock-ot, de nem blokkolhatnak és nem alhatnak.

## Főbb jellemzők

- Két submit-gyűrű és két befejezési gyűrű: a blokk- és a hálózati kérések külön-külön sorba állnak, a táblaszintű kód gyűrűnként veszi ki a deskriptorokat, a megszakítási oldal pedig slot-kulcs alapján tölti vissza a befejezéseket.
- Slot-tábla növekedése igény szerint: a driver indításkor nem fenntart slot-ot, a kapacitás az első írásnál oldalonként nő a `sq_cap` limitig, a slot-címek pedig a deskriptor teljes élettartama alatt stabilak maradnak.
- Generációs kód az újrahasználat ellen: a slot felszabadításakor a generációs kód növekedik; a lemondott feladatok késői befejezései a generációs kód-eltérés miatt elavultnak (stale) számítanak, és nem érik el az újrahasznált slot-ot.
- Nulla veszteséges ébresztés: alvás előtt ugyanabban a kritikus tartományban ellenőrzik az ébresztési generációt és a befejezési számlálót; rövid várakozáshoz `sevl`/`wfe`, hosszú várakozáshoz `wfi` plusz magközi megszakítás.
- Ortogonális funkciók: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` mindegyike független; alapértelmezetten mind kikapcsolva, tetszőleg kombinálva fordítható `aarch64-unknown-none` és `x86_64-unknown-none` célra.
- Cserélhető domain-hookok: a `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` a `BareDriver::set_*_hook` (vagy `with_*_hook`) függvénnyel csatolható; hook hiányában a megfelelő funkció `Unsupported`-ot ad vissza, a `cap()` pedig kikapcsolja a kapcsolódó kapacitást.
- Nyíl-azonosítási ellenőrzés: a csatolás-figyelési és a szignál-figyelési nyilak owner-azonosítót hordoznak; ha egy másik driver használja őket, `InvalidInput`-ot adnak vissza, és nem működtetnek meg idegen slot-ot.
- Standard könyvtár-függéstől mentes: a driverek belső hiba-kezelése kézzel írt `Display` implementációval működik és `hio_trait::IoError`-re alakítja, megőrizve az eszköz eredeti állapotkódjait; a doménhook-ok közvetlenül `IoResult`-t adnak vissza, a nyilvános interfész nem teszi láthatóvá a belső hibaenumereket.

## Fájl-elrendezés

| Fájl                     | Tartalom                                                             |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | Modul-exportok és publikus interfész.                                |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` és a portolható `BareNullHook`.       |
| `src/driver.rs`          | `BareDriver`, `BarePlatform`, `BareTopo`, `BareWake` és a slot-tábla. |
| `src/future.rs`          | Befejezésre váró operációs feladatok: állapot, fix hosszúságú eredmény, olvasási buffer és írási buffer. |
| `src/error.rs`           | Belső hibaklasszifikáció és befejezési állapot dekódolása.          |
| `src/event_queue.rs`     | Csatolás-, könyvtár- és konzol-eseményekhez közös esemény-sor.      |
| `src/op.rs`              | Deskriptor opkódok, opcióbitek és befejezési jelzőbitek.             |
| `src/fs.rs`              | `FsDriver` implementáció és `BareFile`.                               |
| `src/fs_bulk.rs`         | `FsBulkDirDriver` implementáció: batch könyvtár és kötet-információ.  |
| `src/net.rs`             | `NetDriver` implementáció, `BareSock`, `BareUnboundSock` és `BareBufPool`. |
| `src/watch.rs`           | `WatchDriver` implementáció, `BareDirWatch` és a könyvtár-esemény-sor. |
| `src/mount.rs`           | `MountWatchDriver` implementáció, `BareMountWatch` és a hotplug esemény-sor. |
| `src/shm.rs`             | `ShmDriver` implementáció és `BareShmRegion`.                         |
| `src/proc.rs`            | `ProcSpawnDriver` implementáció és kilépési állapot-levél.            |
| `src/tty.rs`             | `TtyDriver` implementáció, `BareRawGuard` és a konzol-esemény-sor.    |
| `src/signal.rs`          | `SignalDriver` implementáció, `BareSignal` és a megszakítás bit-kép juttatása. |
| `tests/bare_sim.rs`      | Determinisztikus szimuláció: befejezés-injekció, magközi megszakítás, időtúllépés és lemondás. |
| `tests/bare_ext_sim.rs`  | Domain-hook szimuláció: kötet-szövegezés, csatolás, megosztott oldalak, feladatok, konzol és szignálok. |

## Használat és interfész

A táblaszintű kód először a hook-ot valósítja meg, majd a driver-t átadja a ciklus-szálnak:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// Táblaszintű hook váz: minden módszer a megfelelő hardvert olvassa vagy hajtja.
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // Olvassa a táblaszintű timer-t
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // Továbbítja a sev-et
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // Ellenőrizze újra az ébresztési generációt, majd wfi vagy hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // Triggereli a magközi megszakítást
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // A függő blokk-befejezéseket vigye át az out_li-be
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // A függő hálózati befejezéseket vigye át az out_li-be
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // A ciklus-szál először kilöki a bufferelt deskriptorokat, ezzel programozza az eszközöket, majd vár a befejezésre vagy a magközi ébresztésre.
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // Az item_li[..n] segítségével programozza a blokkesszközt.
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

A `BareDriver::with_shared_hook` egy `Arc<dyn BarePlatHook>`-ot fogad el; a táblaszintű kód megtarthatja ugyanannak a hook-nak a nyílását a megszakítás-injekcióhoz, miközben a ciklus-szál továbbra is `Rc<BareDriver>`-t tart.

### Driver

- `new` / `new_on`: `DriverCfg` alapján hoz létre driver-t és ébresztési nyíl-t; a logikai processzor alapértelmezése nulla.
- `with_shared_hook`: megosztott hook-kal hoz létre driver-t, így a táblaszintű oldal megtarthatja a megszakítási belépési pontot.
- `now_ns`: a táblaszintű monoton órát olvassa, egyben kielégíti a `Clock`-ot.
- `flush_submit`: a bufferelt deskriptorokat viszi át a kivételezhető submit-gyűrűbe; ha `submit_all` hamis, egyszerre maximum 32-et visz át.
- `drain_blk_submit_li` / `drain_net_submit_li`: eszköz-típus szerint vesz ki deskriptorokat, visszaadja az írott darabszámot.
- `submit_wait`: először submit, majd mindkét befejezési gyűrű kiürítése; befejezés hiányában időtúllépés alapján rövid várakozásba vagy `wfi`-be lép, magközi megszakításra ébredve pedig zert ad vissza.
- `live_slot_cnt` / `stale_cnt` / `reaped_cnt` / `stage_cnt` / `submit_cnt`: futó slot-ok, elavult befejezések, szedett befejezések, bufferelt deskriptorok és kivételre váró deskriptorok száma.
- `local_wake`: visszaad a jelenlenti ciklusra mutató `BareWake`-ot.

### Platform és topológia

- A `BarePlatform<H>` implementálja a `Platform`-t: `probe_topo` egyetlen magú `BareTopo`-t ad vissza, `new_driver` az `H::default()`-tal konstruálja a hook-ot; futási idejű paramétereket igénylő táblák közvetlenül a `BareDriver::new_on`-t használják.
- `BareTopo::with_core_cnt` homogén teljesítmény-magokat konstruál, `with_cpu_li` a tábla saját processzor-tábláját fogadja el; `pin_current` rögzíti a jelenlegi magot, `pin_verify` ellenőrzi a rögzítést.
- A `BareWake` implementálja a `RemoteWake`-t: `wake` növeli az ébresztési generációt és triggereli a magközi megszakítást, `wake_from_core` akkor, ha a forrás-mag egyben az owner-mag, `sev`-et használ helyette.

### Fájlrendszer

`fs` engedélyezése esetén implementálja a `FsDriver`-t; a nyíl-típusa `BareFile`, a `Cap::direct_io` igaz.

- Nyitás, olvasás, írás, szinkronizálás, hossz-módosítás, előre-foglalás, hozzáférési javaslat és bezárás mindegyike a blokk-submit-gyűrűn keresztül megy; a buffer-ek és az utak a befejezésig a feladat tartja.
- A `file_stat` és a `fs_stat` az eszköz által visszairt `FileStat`-ot a slot-eredmény buffer-ből másolja ki; az eredmény-buffer 128 byte-os fix hosszúságú.
- A `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` és `fs_sync_dir` csak állapotot ír vissza.
- `fs_read_dir` `Unsupported`-ot ad: a könyvtár-rekordok változó hosszúságú fájlnévvel rendelkeznek, a fix hosszúságú deskriptor ABI nem képes ezt reprezentálni, a táblának saját rekord-formátumot kell használnia.

### Hálózat

`net` engedélyezése esetén implementálja a `NetDriver`-t.

- `sock_open` socket-azonosítókat oszt ki, és a hálózati submit-gyűrűbe küld vezérlő deskriptorokat; az opcióbitek a `op` modulban találhatók; `sock_adopt` a nem kötött nyíl-t a ciklus által birtokolt `BareSock`-ká alakítja.
- `buf_pool_new` `BareBufPool`-t ad; rögzíti a darabszámot és a darabonkénti byte-számot; elutasítja, ha a darabszám vagy a darabonkénti byte-szám nulla. A `ManagedBuf` `Vec<u8>` típusú.
- `sock_close` a hálózati befejezési gyűrűn keresztül működik, befejezés után visszaadja a nyíl-t.

### Figyelés

`watch` engedélyezése esetén implementálja a `WatchDriver`-t.

- `dir_watch_open` elmenti az utat és a szűrőbiteket, elutasítja az üres szűrőt; a tábla a ciklus-szálon a könyvtár-megváltozások letételezése után meghívja az `inject_dir_event`-et, a driver latch-eli az eseményt és felébreszti a megfelelő feladatot.
- A figyelési nyíl destruktora törli a saját eseményeit és váróit; explicit `dir_watch_close` hiányában sem maradnak hátralevők.
- `dir_watch_next` egyszerre veszi ki a figyelés összes eseményét; feladat-megszakításkor csak a várókat törli, nem hagy eseményeket.
- `dir_watch_close` idempotens; bezárás utáni események eldobódnak, a későbbi várakozás `Closed`-et ad.
- A `proc_wait_exit` és a `raw_fd_wait` a hálózati befejezési gyűrűn keresztül működnek, külön-külön dekódolják a kilépési állapotot és a készenléti jelet; ha egyszerre engedélyezve van a `proc` és csatolt a hook, `proc_wait_exit` először megkérdezi a `BareProcHook::wait_exit`-et, ha a hook `Unsupported`-ot ad, visszatér a befejezési gyűrűhöz.

### Domain-hookok

A domain-hookok mind `&'static dyn` formában tárolódnak a driver-ben; `set_*_hook`-kal csatolhatók, `with_*_hook`-tal láncoltan a driver-t adja vissza. Csatolt hook hiányában a megfelelő hívás `Unsupported`-ot ad, az `IoDriver::cap()` lekapcsolja a kapcsolódó bit-et; a `CAP` konstans továbbra is a fordítási idejű funkciókat tükrözi.

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` és `volume_info` a `FsBulkDirDriver`-t támasztja alá; `mount_list` a csatolás-figyelésnek nyújtja az induló snapshott. A könyvtár-rekordokat a táblaszintű csak-olvasási kötet-réteg közvetlenül gyártja, nem megy blokk-deskriptoron keresztül.
- `MountWatchDriver` (`watch`): `mount_watch_open` az első megnyitásnál hook-kal seed-eli a snapshot-ot; a tábla `inject_mount_event`-tel jelenti a hotplug eseményeket, a driver frissíti a snapshot-ot és felébreszti a várakozó feladatokat. Ha egy figyelés 8-nál több eseményt halmoz fel, egyetlen `Overflow`-ba csavarodik; a hívónak újra kell olvasnia a `mount_list`-t. A nyíl owner-azonosítót hordoz; ha másik drivernek adják, `InvalidInput`-ot ad.
- `BareShmHook` (`shm`): `shm_alloc` a fenntartott fizikai oldaltömbből adja vissza a közvetlen mapping alapcímét és a fizikai nyíl-t; a driver ellenőrzi az igazítást és a hosszúságot, a `BareShmRegion` destrukciója `shm_free`-vel adja vissza a kvótát. Alapértelmezett igazítás 4 KiB, `shm_create_aligned` 16 KiB-ig támogat; `shm_from_raw` `shm_adopt`-tal veszi át a már áthelyezett területet, alapértelmezetten `Unsupported`-ot ad.
- `BareProcHook` (`proc`): `spawn` pid-t és standard stream csőnyíl-t ad vissza, `signal` `ProcSignal`-t juttat el, `wait_exit` `ProcExitStatus`-t jelez; `proc_wait_status` a kilépési állapot-keresést teszi elérhetővé.
- `BareConsoleHook` (`tty`): `info` `TtyInfo`-t ad vissza, `set_raw` az átállás előtti nyers állapotot; a `BareRawGuard` destrukciója pontosan visszaállítja ezt az állapotot, biztonságosan beágyazható. A tábla `inject_tty_event`-tel jelenti a billentyűzet-ütéseket, az abort billentyűt vagy az ablakméret-változást; `tty_next_event` felébreszti a várakozó feladatot.
- `BareSignalHook` (`signal`): a megszakító kezelőprogram csak atomi bit-képet állít be, `take_pending` a ciklus-magon üríti ki; a driver minden szignált latch-eli a azt kért figyélőhöz és felébreszti a feladatot, az ismétlődő szignálok összecsavarodnak. `inject_signal`/`inject_signal_set` a ciklus-szál közvetlen juttatásához. A figyelési nyílok ugyanígy ellenőrzik az owner-t; külső nyíl `InvalidInput`-ot ad.

## Deskriptor ABI

A `BareSubmitItem` egy 12 mezős `#[repr(C)]` deskriptor (a `_pad` explicit töltőmezővel); a `slot_key` nulla azt jelenti, hogy csak vezérlés történik, befejezés-visszavétel nélkül. Az `op` modul stabil opkódokat ad:

- Fájlműveletek 1-től 16-ig, hálózati műveletek 32 és 33, figyelési műveletek 48 és 49.
- A `flag` hordozza a nyitási opciókat, szinkronizációs szintet, hozzáférési javaslatot vagy készenléti irányt; a `handle` fájlt, socket-t, figyelőt vagy folyamat-nyíl-t jelent; `off` és `arg0`, `arg1` az eltolást és a hozzájuk tartozó skalár-értékeket hordozzák; `addr` és `len` bemenetet ír le, `out_addr` és `out_len` fix hosszúságú kimenetet.

A `BareDoneItem` egy 16 byte-os `#[repr(C)]` rekord: a `slot_key` a slot-ra mutat vissza, a `res` byte-szám, nyíl vagy negatív állapot, a `flag` készenléti vagy kilépési jelzés. A negatív állapotok `IoError`-ra leképeződnek, az eredeti kód megőrzésre kerül.

## Függőségek és állapot

Kizárólag [hio_trait](https://crates.io/crates/hio_trait) és [hio_slab](https://crates.io/crates/hio_slab) függőséggel rendelkezik, mindkettő alapértelmezett feature-ok nélkül.

A befejezési csatlakozási táblázat a `hio_slab::PagedSlab` és `InFlightSlot` újrafelhasználását alkalmazza; a jelcsatlakozások a `SignalTable`-t újrahasznosítják; a csatolási, konzol és könyvtár-eseménysorok a `GenSlab` + `VecDeque` újrafelhasználására épülnek. A generációs ellenőrzés és az ébresztés-pótlás így csak egyszer, a közös rétegben valósul meg, a `no_std` és `alloc` korlátozások pedig változatlanok.

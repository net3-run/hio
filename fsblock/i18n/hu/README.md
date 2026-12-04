# hio_fsblock

A hio készenlét-alapú háttérrendszereinek közös szinkron fájlmozzi, a Linux `epoll` és a macOS `kqueue` közös alapján: lazán indítható, egyetlen munkaszálú lemezi medence, szálon átívelő, törlésbiztos fájlkarré, valamint a `FsDriver` és a `FsExtDriver` általános megvalósítása.

A készenlét-ciklus nem tud közvetlenül egyszerű fájlokat hajtani, ezért az összes potenciálisan zároló hívást a lemezi medence munkaszálára bízunk. Az mozgóegység egyetlen helyre összpontosítása után a két háttérrendszer csak az eseményciklust és a készenlét-táblát tartja, a fájlrendszer kódbázisát már nem duplázzák meg.

## Fő jellemzők

- Lazán indítható lemezi medence: a `FsPool` csak az első fájlműveletkor hozza létre az egyetlen munkaszált, a tisztán hálózati ciklus nem foglal lemezi szált és gyűrűmemóriát; a `start_with_hook` a munkaszál indításakor végrehajtási osztályt vagy magkötést kérhet.
- Kiürítő akna: a `FsPool` egyszerre implementálja a `hio_posix::aux::AuxDrain` és a `hio_trait::AuxDrain` interfészeket, így a készenlét-ciklus bármelyik szerződést használva is ki tudja üríteni a kész elemeket a pihentetés előtt.
- Egy cache-soros gyűrűs slot: a főmag és a munkaszál két, 128 B-re igazított, egyszemélyes producer/egyszemélyes fogyasztó gyűrűn keresztül adja át egymásnak a feladatokat; a `FsOp`, a `SubJob` és a `DoneJob` mind egyetlen cache-sorba korlátozott.
- Törlésbiztos karré: a `BlockFile` `Rc<OwnedFd>`-vel osztja meg a leíróit, így még ha később el is dobják, a futó műveletek rögzítik a leírást, és csak az utolsó tulajdonos zárja le valóban.
- A pufferek a tulajdonos magon maradnak: a szétszedett puffereket az [hio_slab](https://docs.rs/hio_slab) helyreállító őrje teljesítéskor vagy törléskor újraépíti és felszabadítja; az elhagyott terhek a slot mellett parkolnak, és mindig az őket létrehozó magban destruálódnak.
- Egységes fájlszerződés: a `FsBlockHost` leírja a háttérrendszer ciklusát és a lemezi medencét, az `op` modul generic módon implementálja az open/read/write/sync/alloc/advise/stat műveleteket, a könyvtárműveleteket, a szórásos olvasást-írását, a bájtartomány-zárat és a link-műveleteket.
- Hozzáadásos írási szemuatika: a hozzáadási karré szórásos írásai a `writev`-t használják, az `O_APPEND` nem vész el a `pwritev` miatt XNU-n, és az offset paraméter sem írja felül a meglévő tartalmat.
- Platform-specifikus különbségek központosítva: a Linux és Darwin közötti eltérések – `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` – a `hio_posix` `cfg` ágaiban maradnak; ez a csomag csak az ütemezést és a karré élettartamát kezeli.

## Feature-kapusítás

| Feature | Együtt engedélyezett | Új képességek |
| ---------- | -------- | -------------------------------------------------------------- |
| Alapértelmezett üres feature | Nincs | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost` |

Non-Unix célplatformokon egyetlen modul sem fordítódik, a crate mégis normálisan építhető, így a teljes munkaterület szeletellenőrzését is lehetővé teszi.

## Fájl-elrendezés

- `src/lib.rs`: modulok szervezése és platform-alapú kapunyel.
- `src/pool.rs`: lazán indítható lemezi medence, két SPSC gyűrű, beküldés, törlés, visszavonás és munkaszál.
- `src/file.rs`: a törlés esetén is megosztott leíróval rendelkező `BlockFile` karré.
- `src/op.rs`: `FsBlockHost`, a generic `FsDriver`/`FsExtDriver` műveletimplementációk, valamint a háttérrendszer továbbításához használt `fs_driver_impl!` / `fs_ext_driver_impl!` makrók.

## Használat és interfész

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimális felébresztő karré: a lemezi medence az művelet befejezése után ezzel ébreszti a saját eseményciklusát.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // A konstrukció azonnal elindítja a munkaszált; a későbbi fájlműveletek mindkét SPSC gyűrűbe küldendők.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Lemezi medence

A `FsPool::start` elindítja az egyetlen munkaszált; a `start_with_hook` a munkaszál indításakor végrehajtási osztályt vagy magkötést kérhet. A `submit` és a `submit_batch` `FsFuture`-t ad vissza – a future eldobása törlést jelent. Az `in_flight_cnt`, a `live_slot_cnt`, a `skipped_cancel_cnt` és a `worker_qos` kiemelik a futási állapotot, a `reclaim_idle` pedig visszavonja a szabad slotokat.

### Fájlkarré

A `BlockFile::from_owned_fd` leírócsomagot hoz létre, a `cloned_fd` futó műveletei mindegyike egy `Rc<OwnedFd>`-et tartanak, a `detach_fd` a lezárás előtt leoldja a leírást; a `belongs_to` megállapítja, hogy a karré az aktuális driverhez tartozik-e.

### Driver műveletek

A `FsBlockHost` leírja a háttérrendszer ciklusát és a lemezi medencét; a `hio_fsblock::op` generic függvényei – `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` – a kéréseket a medencébe küldik, és visszaadják a teljes `FsDriver`/`FsExtDriver` implementációt.

# hio_fsblock

Zajednički blokajući datotečni motor za hio event-loop backendove, ponovno korišten preko Linux `epoll` i macOS `kqueue`: lenjo pokrenuti disk pool s jednim radnim nitom, datotečne ručke sigurne na otkaživanje između niti, te opće implementacije `FsDriver` i `FsExtDriver`.

Event loop ne može izravno pokretati obične datoteke, zato se svi pozivi koji mogu blokirati delegiraju radnoj niti disk poola. Nakon centralizacije motora na jednom mjestu, dva backenda zadržavaju samo event loop i tablu spremnosti, umjesto da svaki čuva vlastitu kopiju koda datotečnog sustava.

## Ključne značajke

- Lenjo pokretanje disk poola: `FsPool` stvara svoju jedinu radnu nit tek pri prvoj datotečnoj operaciji; čisti mrežni loopovi ne zauzimaju disk nit ni prsten memorije; `start_with_hook` može zatražiti klasu izvršavanja ili vezanje jezgre pri pokretanju radne niti.
- Hook za pražnjenje: `FsPool` implementira i `hio_posix::aux::AuxDrain` i `hio_trait::AuxDrain`; event loop za spremnost može pražniti završene stavke prije spavanja uz bilo koji ugovor.
- Jedno prstenasto utor po cache liniji: jezgra i radna nit preuzimaju zadatke kroz dva 128 B poravnana jednoproducentni/jednopotrošački prstena; `FsOp`, `SubJob` i `DoneJob` ograničeni su na jednu cache liniju.
- Ručka sigurna na otkaživanje: `BlockFile` dijeli deskriptore putem `Rc<OwnedFd>`; in-flight operacije i dalje fiksiraju deskriptor čak i kada se ručka odbaci, a tek zadnji vlasnik ga stvarno zatvara.
- Bufferi ostaju na svojoj jezgri: dekonstruirani bufferi se rekonstruiraju i oslobađaju čuvarom iz [hio_slab](https://docs.rs/hio_slab) pri završetku ili otkaživanju; napuščena opterećenja parkiraju se pored utora i uvijek se dekonstruiraju na jezgri koja ih je stvorila.
- Ujednačeni datotečni ugovor: `FsBlockHost` apstrahira backend loop i disk pool; modul `op` pruža generičke implementacije open/read/write/sync/alloc/advise/stat, direktorijskih operacija, raspršenog I/O-a, byte-range zaključavanja i operacija s linkovima.
- Semantika pisanja u dodavanje: raspršena pisanja na append ručkama idu kroz `writev`; `O_APPEND` ne biva odbacivan zbog `pwritev` na XNU-u, niti parametar pomaka prekriva postojeću sadržaj.
- Sprežene platformske razlike: razlike između Linuxa i Darwina poput `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` ostaju u `cfg` granama `hio_posix`; ovaj paket se bavi isključivo rasporedom i životnim ciklusom ručaka.

## Zatvaranje značajki

| Ime značajke | Povezano uključeno | Nova mogućnost |
| ---------- | -------- | -------------------------------------------------------------- |
| Zadana prazna značajka | Nijedno | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost` |

Ciljevi koji nisu Unix ne kompiliraju nijedan modul; crate se i dalje pravilno izgrađuje, što olakšava provjere sliceova po cijelom radnom prostoru.

## Raspored datoteka

- `src/lib.rs`: organizacija modula i zatvaranje platformi.
- `src/pool.rs`: lenjo pokretanje disk poola, dva SPSC prstena, predaja, otkaživanje, oporavak i radna nit.
- `src/file.rs`: ručka `BlockFile` koja dijeli deskriptore kroz otkaživanje.
- `src/op.rs`: `FsBlockHost`, generičke implementacije operacija `FsDriver`/`FsExtDriver`, te makroi `fs_driver_impl!` / `fs_ext_driver_impl!` za forwardiranje u backend.

## Korištenje i sučelje

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimalna buđena ručka: nakon što disk pool završi operaciju, koristi se za buđenje pripadajućeg event loopa.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konstrukcija pokreće radnu nit; naknadne datotečne operacije se uniformno predaju na dva SPSC prstena.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Disk pool

`FsPool::start` pokreće jedinu radnu nit; `start_with_hook` može zatražiti klasu izvršavanja ili vezanje jezgre pri pokretanju radne niti; `submit` i `submit_batch` vraćaju `FsFuture`, a odbacivanje futurea ga otkazuje. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` i `worker_qos` izlažu radno stanje, a `reclaim_idle` oporavlja neaktivne utora.

### Datotečna ručka

`BlockFile::from_owned_fd` omota deskriptor; in-flight operacije putem `cloned_fd` svaka drže jedan `Rc<OwnedFd>`; `detach_fd` skinuti deskriptor prije zatvaranja; `belongs_to` provjerava pripada li ručka trenutnom driveru.

### Operacije drivera

`FsBlockHost` apstrahira backend loop i disk pool; generičke funkcije u `hio_fsblock::op` poput `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` predaju zahtjeve poolu i vraćaju kompletne `FsDriver`/`FsExtDriver` implementacije.

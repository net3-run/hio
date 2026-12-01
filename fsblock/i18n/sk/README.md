# hio_fsblock

Blokujúci súborevý engine zdieľaný backendmi s pripravenosťovou slučkou v hio, opakovane použiteľný Linuxom `epoll` aj macOS `kqueue`: lenivo spúšťaný diskový pool s jedným pracovním vláknom, medzilákno zrušiteľno bezpečné súborevé úchytky a generická implementácia `FsDriver` a `FsExtDriver`.

Pripravenosťová slučka nemôže priamo ovládať bežné súbory, preto všetky potenciálne blokujúce volania sa odovzdávajú pracovnému vláknu diskového poolu. Po centralizácii engine na jednom mieste oba backends udržiavajú iba slučku udalostí a tabuľku pripravenosti, už neobsahujú vlastnú kópiu súborového systému.

## Kľúčové vlastnosti

- Lenivo spúšťaný diskový pool: `FsPool` vytvorí jediné pracovné vlákno až pri prvej súborevej operácii, čistá sieťová slučka nepoužíva diskové vlákno ani pamäť prstencov; `start_with_hook` umožňuje pri spustení pracovného vlákna požiadať o triedu výkonnosti alebo viazať na jadro.
- Háčik na vyprázdnenie: `FsPool` súčasne implementuje `hio_posix::aux::AuxDrain` aj `hio_trait::AuxDrain`, pripravenosťová slučka môže pomocou ktoréhokoľvek kontraktu vyprázdniť dokončené položky pred usnutím.
- Slot prstencového radu cache: jadro a pracovné vlákno odovzdávajú úlohy cez dva 128 B zarovnané prstence typu SPSC, `FsOp`, `SubJob` a `DoneJob` sú obmedzené na jeden rad cache.
- Zrušiteľno bezpečná úchytka: `BlockFile` zdieľa deskriptor cez `Rc<OwnedFd>`, keď sa neskôr uvoľní, bežné operácie stále držia deskriptor, až posledný vlastník ho skutočne zavrie.
- Buffery zostávajú v príslušnom jadre: rozložené buffery obnoví a uvoľní ochranný mechanizmus [hio_slab](https://docs.rs/hio_slab) pri dokončení alebo zrušení; zanechané záťaže čakajú pri slote a vždy sa zrušia v jadre, kde boli vytvorené.
- Zjednotené súborevé kontrakty: `FsBlockHost` abstrahuje backend slučku a diskový pool, modul `op` genericky implementuje open/read/write/sync/alloc/advise/stat, operácie s adresármi, rozptýlený/zbieraný čítanie a zápis, zámkovanie bajtových rozsahov a operácie s odkazmi.
- Semantika zápisu na koniec: rozptýlený zápis cez úchytku s pridaním prechádza cez `writev`, `O_APPEND` sa na XNU nestratí kvôli `pwritev`, parameter ofsady neprepiše existujúci obsah.
- Internalizácia platformných rozdielov: rozdiely medzi Linuxom a Darwinom, ako `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE`, zostávajú v `cfg` vetvách v `hio_posix`, tento balík zodpovedá iba za plánovanie a životný cyklus úchytiek.

## Bránenie vlastností

| Názov vlastnosti | Súčinne zapnuté | Nové schopnosti |
| ---------- | -------- | -------------------------------------------------------------- |
| Predvolaná prázdna vlastnosť | Žiadne | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost` |

Ne-Unixové ciele nekompilujú žiadne moduly, crate sa rovnako buduje, čo uľahčuje kontrolu rezov celého workspace.

## Usporiadanie súborov

- `src/lib.rs`: organizácia modulov a platformné bránenie.
- `src/pool.rs`: lenivo spúšťaný diskový pool, dva SPSC prstence, odovzdávanie, zrušovanie, reklamacia a pracovné vlákno.
- `src/file.rs`: úchytka `BlockFile` s medzilákno zrušiteľno zdieľaným deskriptorom.
- `src/op.rs`: `FsBlockHost`, generické implementácie operácií `FsDriver`/`FsExtDriver`, a makrá `fs_driver_impl!` / `fs_ext_driver_impl!` na prepínanie v backendoch.

## Použitie a rozhranie

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimálna budícka úchytka: diskový pool po dokončení operácie s ňou prebudí príslušnú slučku udalostí.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konštrukcia okamžite spustí pracovné vlákno; ďalšie súborevé operácie sa jednotne odovzdávajú do dvoch SPSC prstencov.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diskový pool

`FsPool::start` spustí jediné pracovné vlákno, `start_with_hook` môže pri spustení pracovného vlákna nastaviť triedu výkonnosti alebo viazať na jadro; `submit` a `submit_batch` vrátia `FsFuture`, zahoďanie future zruší operáciu. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` a `worker_qos` odhaľujú prevádzkový stav, `reclaim_idle` reklamuje voľné sloty.

### Súborevé úchytka

`BlockFile::from_owned_fd` zabali deskriptor, `cloned_fd` – bežné operácie každý držia jeden `Rc<OwnedFd>`, `detach_fd` odtrhne deskriptor pred zavretím; `belongs_to` zistí, či úchytka patrí aktuálnemu ovládaču.

### Operácie ovládača

`FsBlockHost` abstrahuje backend slučku a diskový pool; generické funkcie `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` v `hio_fsblock::op` odovzdajú žiadosti do poolu a vrátia úplnú implementáciu `FsDriver`/`FsExtDriver`.

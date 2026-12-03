# hio_fsblock

Motori i bllokuar i skedarëve, i ndarë nga backendet reaktive të hio, me ripërdorim të `epoll` në Linux dhe `kqueue` në macOS: baza e diskut me një punësi që ngarkohet nën vullnet, dorëzime skedarësh të sigurta ndaj anulimit ndër-përfaqësues, dhe implementim i përgjithshëm i `FsDriver` dhe `FsExtDriver`.

Cikli i ngjarjeve nuk mund të drejtojë direkt skedarët e zakonshëm, prandaj të gjithë thirrjet që mund të blokojnë dorëzohen te punësit e bazës së diskut. Pas qendrimit të motorit në një vend, dy backendet mbajnë vetëm ciklin e ngjarjeve dhe tabelën e gatishmërisë, duke hequr detyrimin e kodit të dyfishtë të sistemit të skedarëve.

## Karakteristika kryesore

- Baza e diskut me ngarkim nën vullnet: `FsPool` krijon punësin e vetëm vetëm në operacionin e parë të skedarëve, cikli i pastër rrjetesh nuk zë punësin e diskut as kujtesën e unazave; `start_with_hook` mund të kërkojë klasën ekzekutuese ose lidhjen me bërësin në fillimin e punësit.
- Hook-e zgjepjeje: `FsPool` implementon njëkohësisht `hio_posix::aux::AuxDrain` dhe `hio_trait::AuxDrain`, cikli i ngjarjeve me çdo kontratë mund të zbrazë elementët e përfunduar para gjumit.
- Vend i unazës me një rresht kësingu: qendra dhe punësit shkrirën detyrat përmes dy unazave të një-prodhues/i-nej konsumues me 128 B të ndjeshur, `FsOp`, `SubJob` dhe `DoneJob` kufizohen brenda një rreshti të vetëm kësingu.
- Dorëzime të sigurta ndaj anulimit: `BlockFile` ndan përshkruesin me `Rc<OwnedFd>`, kur të ardhme të hedhet, operacionet në rrugë ende e fiksë përshkruesin, vetë zotari i fundit e mbyll në të vërtetë.
- Buferset mbeten në bërësin e tyre: buferet e shndërruara rindërtohen dhe lihen nga rregulluesi i [hio_slab](https://docs.rs/hio_slab) kur përfundon ose anulolet; ngarkesa e braktisur parkon pranë vendit dhe gjithmonë shkatërron në bërësin që e krijoi.
- Kontratë e unifikuar e skedarëve: `FsBlockHost` abstragon ciklin e backendit dhe bazën e diskut, moduli `op` implementon me xhenere open/read/write/sync/alloc/advise/stat, operacionet e direktorive, lexim/shkrim hash, kufizimet e intervalit të bajteve dhe operacionet e lidhjeve.
- Semantika e shtesës: shkrimet hash të dorëzimit të shtesës kalojnë përmes `writev`, `O_APPEND` nuk e humbet me `pwritev` në XNU, as argumenti i zhvendosjes nuk e mbulon përmbajtjen ekzistuese.
- Dallimet e platformave të bashkueshme: dallimet Linux dhe Darwin si `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` mbahen në degët `cfg` të `hio_posix`, ky paket merr përgjegjësi vetëm për orkestër dhe ciklin jetësor të dorëzimeve.

## Kontrolli i veçorive

| Emri i veçorisë | Aktivizon bashkë | Aftësi të reja |
| ---------- | -------- | -------------------------------------------------------------- |
| Veçorë e bosh default | Asnjë | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost` |

Synet jo-Unix nuk kompilojnë asnjë modul, crate mund ende të ndërtohet normalisht, e lehtësuar për kontrollimin e fshirave në tërë hapësirën e punës.

## Struktura e skedarëve

- `src/lib.rs`: organizimi i moduleve dhe kontrolli i platformave.
- `src/pool.rs`: baza e diskut me ngarkim nën vullnet, dy unaza SPSC, dërgimi, anulimi, rikthejta dhe punësit.
- `src/file.rs`: dorëzimi `BlockFile` me përshkrues të ndarë përmes anulimit.
- `src/op.rs`: `FsBlockHost`, implementimet xhenere të `FsDriver`/`FsExtDriver`, si dhe makrot `fs_driver_impl!` / `fs_ext_driver_impl!` për transferimin e backendit.

## Përdorimi dhe interfaci

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

//// Dorëzimi minimal i zgjimave: pas përfundimit të operacionit nga baza e diskut, e zgjon ciklin e ngjarjeve që i përket.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Ndërtimi fillon punësin; operacionet e mëvonshme të skedarëve dërgohen uniformisht në dy unaza SPSC.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Baza e diskut

`FsPool::start` fillon punësin e vetëm, `start_with_hook` mund të kërkojë klasën ekzekutuese ose lidhjen me bërësin në fillimin e punësit; `submit` dhe `submit_batch` kthejnë `FsFuture`, hedhja e futures e anulon. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` dhe `worker_qos` zbulojnë gjendjen e funksionimit, `reclaim_idle` rikthen vendet e papërdorura.

### Dorëzimet e skedarëve

`BlockFile::from_owned_fd` mbështjet përshkruesin, `cloned_fd` operacionet në rrugë çdo i mban një `Rc<OwnedFd>`, `detach_fd` e zëpërdor përshkruesin para mbylljes; `belongs_to` vlerëson nëse dorëzimi i përket driverit aktual.

### Operacionet e driverit

`FsBlockHost` abstragon ciklin e backendit dhe bazën e diskut; funksionet xhenere si `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` në `hio_fsblock::op` dërgojnë kërkesat te baza dhe kthejnë implementime të plota të `FsDriver`/`FsExtDriver`.

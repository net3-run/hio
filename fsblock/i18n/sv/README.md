# hio_fsblock

hio:s delade blockerande filmotor för ready-state-backendar, återanvända från Linux `epoll` och macOS `kqueue`: en lat startad enarbetastråd diskpool, trädssäkra filehandles med avbokningssäkerhet samt generiska implementationer av `FsDriver` och `FsExtDriver`.

Eftersom ready-loopen inte kan direkt driva vanliga filer skickas alla potentiellt blockerande anrop till diskpoolens arbetskörningstråd. När motorn samlats till en enda plats behåller de två backendarna endast händelseloopen och ready-tabellen och lagrar inte längre varsin kopia av filsystemskoden.

## Centrala egenskaper

- Lat startad diskpool: `FsPool` skapar sin enda arbetskörningstråd först vid den första filoperationen; en ren nätverksloop upptar ingen disktråd eller ringminne. `start_with_hook` kan begära körklass eller kärnbinding vid arbetskörningstrådens start.
- Drain-hook: `FsPool` implementerar både `hio_posix::aux::AuxDrain` och `hio_trait::AuxDrain`, så ready-loopen kan med vilken avtalsform som helst utspola slutförda poster före vila.
- En enda cachrad per ringslott: kärnan och arbetskörningsträden utbyter uppgifter via två 128 B-justerade enhetsproducent/enhetskonsument-ringar; `FsOp`, `SubJob` och `DoneJob` är alla begränsade till en enda cachrad.
- Avbokningssäkra handtag: `BlockFile` delar deskriptorn via `Rc<OwnedFd>`; när handtaget framtida skräpsamlas kvarhåller in-flygande operationer fortfarande deskriptorn, och först det sista ägendet stänger faktiskt den.
- Buffertar stannar på sin kärna: upplösta buffertar återskapas och frigörs av [hio_slab](https://docs.rs/hio_slab):s återställningsvakt vid slutförande eller avbokning; övergivna laster parkeras vid sloten och dekonstrueras alltid på den kärna som skapade dem.
- Enhetligt filavtal: `FsBlockHost` abstraherar bort backend-loopen och diskpoolen; `op`-modulen ger generiska implementationer av open/read/write/sync/alloc/advise/stat, katalogoperationer, scatter-gather-läs/skriv, byteintervallslagrar och länksoperationer.
- Append-skrivsemantik: scatter-gather-skriv för append-handtag går via `writev`, så `O_APPEND` tappas inte på XNU till följd av `pwritev`, och offset-parametern skriver inte över befintligt innehåll.
- Plattformsskillnader kapslade: Linux- och Darwin-skillnader som `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` etc. kvarstår i `hio_posix`:s `cfg`-grener; detta paket ansvarar enbart för schemaläggning och handagslivscykel.

## Feature-portar

| Featurenamn | Medaktiveras | Ny förmåga                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Tom default-feature | Inget | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost` |

Icke-Unix-mål kompilerar inga moduler; krate bygger fortfarande normalt, vilket underlättar slice-kontroller över hela arbetsområdet.

## Filstruktur

- `src/lib.rs`: modulorganisation och plattformsportar.
- `src/pool.rs`: lat startad diskpool, två SPSC-ringar, inlämning, avbokning, återvinning och arbetskörningstråd.
- `src/file.rs`: `BlockFile`-handtag med avbokningssäker deskriptordelning.
- `src/op.rs`: `FsBlockHost`, generiska `FsDriver`/`FsExtDriver` operationsimplementeringar samt `fs_driver_impl!` / `fs_ext_driver_impl!`-makron för backend-omdirigering.

## Användning och gränssnitt

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimiväckhandtag: diskpoolen använder det för att väcka sin händelseloop efter slutförda operationer.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konstruering startar arbetskörningsträden; senare filoperationer inlämnas enhetligt till de två SPSC-ringarna.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diskpool

`FsPool::start` startar den enda arbetskörningsträden; `start_with_hook` kan begära körklass eller kärnbinding vid starten. `submit` och `submit_batch` returnerar `FsFuture` – skräpsamling av futuren avbokar. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` och `worker_qos` exponerar driftstatus medan `reclaim_idle` återvinner tomma slott.

### Filhandtag

`BlockFile::from_owned_fd` kapslar in deskriptorn; `cloned_fd` ger varje in-flygande operation en egen `Rc<OwnedFd>`; `detach_fd` löser loss deskriptorn innan stängning. `belongs_to` testar om handtaget tillhör aktuell drivrutin.

### Drivrutinsoperationer

`FsBlockHost` abstraherar bort backend-loopen och diskpoolen; de generiska funktionerna `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` m.fl. i `hio_fsblock::op` inlämner begäranden till poolen och levererar kompletta `FsDriver`/`FsExtDriver`-implementationer tillbaka.

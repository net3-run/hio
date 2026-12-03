# hio_fsblock

Den blokerende filmotor, som hios ready-baserede backends deler, genbruger Linux' `epoll` og macOS' `kqueue`: en dovnt startet diskpulje med én arbejdstråd, tværtråds-annulleringssikre filhåndtag samt generiske implementationer af `FsDriver` og `FsExtDriver`.

Ready-kredsløbet kan ikke direkte drive almindelige filer, så alle potentieltd blokérerende kald afleveres til diskpuljens arbejdstråd. Når motoren er centraliseret ét sted, beholder de to backends kun event-loop og ready-tabel og lagrer ikke længere hver sin filsystemkode.

## Kerneverdener

- Dovnt startede diskpulje: `FsPool` opretter sin eneste arbejdstråd først ved den første filoperation; rene netværkskredsløb besætter ikke disktråd eller ringehukommelse; `start_with_hook` kan anmode om klasse eller kerntilknytning, når arbejdstråden starter.
- Udtømningshooks: `FsPool` implementerer både `hio_posix::aux::AuxDrain` og `hio_trait::AuxDrain`, så ready-kredsløbet med begge kontrakter kan udtømme færdige elementer før søvn.
- Enkelt-cache-linjers ringslots: kernen og arbejdstråden udveksler opgaver gennem to 128 B justerede enkelt-producent/enkelt-forbruger-ringe; `FsOp`, `SubJob` og `DoneJob` er alle begrænset til én cache-linje.
- Annulleringssikre håndtag: `BlockFile` deler deskriptorer via `Rc<OwnedFd>`; når det senere smides, fastholder in-flight-operationer stadig deskriptoren, og kun den sidste ejer lukker den faktisk.
- Buffere bliver på deres kerne: nedtegnede buffere genopbygges og frigives af [hio_slab](https://docs.rs/hio_slab) genvindningsskrubber ved færdiggørelse eller annullering; forladte laster parkeres ved siden af deres slot og destrueres altid på den kerne, der skabte dem.
- Enet filkontrakt: `FsBlockHost` abstraherer backend-event-loop og diskpulje; `op`-modulet giver generiske implementationer af open/read/write/sync/alloc/advise/stat, katalogoperationer, hashede læs/skriv, byte-intervallåse og linkoperationer.
- Appenderingsskriv-semantik: appenderingshåndtags hashede skrifter går gennem `writev`; `O_APPEND` droppes ikke af `pwritev` på XNU, og offset-parameteren overskriver ikke eksisterende indhold.
- Platformsforskel holdt sammen: Linux- og Darwin-forskel for `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` osv. bevarer i `hio_posix`'s `cfg`-grene; denne pakke håndterer kun planlægning og håndtaglivscyklus.

## Feature-port

| Feature-navn     | Sammen slår til | Nye funktioner                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Default tomt feature | Ingen       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost` |

Ikke-Unix-mål kompillerer ingen module; kisten bygger stadig normalt, hvilket letter hele arbejdsområdets skæringskontrol.

## Filoplæg

- `src/lib.rs`: modulorganisation og platformport.
- `src/pool.rs`: dovnt startede diskpulje, to SPSC-ringe, indsendelse, annullering, genvinding og arbejdstråd.
- `src/file.rs`: `BlockFile`-håndtag med tværannulleringsdelt deskriptor.
- `src/op.rs`: `FsBlockHost`, generiske `FsDriver`/`FsExtDriver`-operationsimplementationer samt `fs_driver_impl!` / `fs_ext_driver_impl!`-makroer til backend-videresendelse.

## Anvendelse og grænseflade

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minimalt vågenhåndtag: diskpuljen bruger det til at vække den tilhørende event-loop, når operationer er færdige.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konstruktion starter arbejdstråden; efterfølgende filoperationer indsendes samlet til de to SPSC-ringe.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diskpulje

`FsPool::start` starter den eneste arbejdstråd; `start_with_hook` kan udføre en klasse eller binde en kerne ved arbejdstrådets start; `submit` og `submit_batch` returnerer `FsFuture`, bortkastelse af future annullerer. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` og `worker_qos` afslører driftsstatus; `reclaim_idle` genvinder inaktive slots.

### Filhåndtag

`BlockFile::from_owned_fd` pakker deskriptoren; `cloned_fd` giver hver in-flight-operation sin `Rc<OwnedFd>`; `detach_fd` fjerner deskriptoren før lukning; `belongs_to` afgør, om håndtaget tilhører den aktuelle driver.

### Driveroperationer

`FsBlockHost` abstraherer backend-event-loop og diskpulje; generiske funktioner i `hio_fsblock::op` som `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` indsender anmodninger til puljen og leverer komplette `FsDriver`/`FsExtDriver`-implementationer tilbage.

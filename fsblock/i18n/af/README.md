# hio_fsblock

Die geblokkeerde lêtermien wat deur hio se gereedstapsagtige agterkante gedeel word, hergebruik deur Linux `epoll` en macOS `kqueue`: 'n traag-gestarte enkel-werkdraad-diskpool, kruis-draad kansellering-veilige lêterhandvatsels, en 'n algemene implementasie van `FsDriver` en `FsExtDriver`.

Die gereedstapluslus kan nie gewone lêters direk bestuur nie, dus word alle moontlik geblokkeerde aanrope aan die werkdraad van die diskpool toegeken. Een die eenie in een plek gesentreer is, behou die twee agterkante slegs die gebeurtenislus en gereedstap-tabelle, en stoor nie langer elkeen 'n eie kopie van die lêtersisteemkode nie.

## Kernkenmerke

- Traag-gestarte diskpool: `FsPool` skep die enigste werkdraad slegs by die eerste lêteroperasie; suiwer netwerk-lusse gebruik geen diskdraad of ring-geheue nie. `start_with_hook` kan by die begin van die werkdraad 'n uitvoerkelas vra of aan 'n kern koppel.
- Uitdraai-hakies: `FsPool` implementeer beide `hio_posix::aux::AuxDrain` en `hio_trait::AuxDrain`, en die gereedstapluslus kan met enige kontrak die voltooide items uitdraai voordat dit inslaap.
- Enkele-kasreël-ring-slotte: die kern en die werkdraad oorgee take via twee 128 B-gelykte enkele-produkent/enkeel-verbruiker-ringe; `FsOp`, `SubJob` en `DoneJob` word almal binne 'n enkele kasreël beperk.
- Kansellering-veilige handvatsels: `BlockFile` deel die deskriptor via `Rc<OwnedFd>`; in-verblyf-operasies vanga die deskriptor selfs as die handvat later verwerp word, en slegs die laaste eienaar sluit hom werklik toe.
- Gevuite bly op hul eie kern: afgebreekte geviite word deur die [hio_slab](https://docs.rs/hio_slab) herstelwagter op voltooiing of kansellering herbou en vrygestel; verlate belasting word langs die slot geparkeer en word altyd op die kern waar dit geskep is, verwerf.
- Gevinifieerde lêterkontrak: `FsBlockHost` abstraher die agterkant-lus en diskpool, en die `op`-modul implementeer met generiese open/read/write/sync/alloc/advise/stat, gidsoperasies, verspreide lees/skryf, bajt-reikingslotte en skakeloperasies.
- Aanvoeg-skrif-semantika: die verspreide skryf van aanvoeg-handvatsels gaan deur `writev`; `O_APPEND` word nie op XNU deur `pwritev` verwerp nie, en die afstand-parameter oorskryf nie bestaande inhou nie.
- Platform-verskille ingesluit: Linux- en Darwin-verskille soos `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` word in die `cfg`-takke van `hio_posix` behou; hierdie pakket is slegs verantwoordelik vir skedulering en handvat-lewensiklus.

## Kenmerkbeheer

| Kenmerknaam     | Saam-aan | Nuwe vermoëens                                                       |
| ---------- | -------- | -------------------------------------------------------------- |
| Verstek leë kenmerk | Geen       | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost` |

Nie-Unix-doelwitte vertaal geen modul nie; die crate kan steeds korrek opgebou word, wat gemakslik sny-opsnyting van die volle werkruimte moontlik maak.

## Lêer-uitleg

- `src/lib.rs`: modul-organisasie en platformbeheer.
- `src/pool.rs`: traag-gestarte diskpool, twee SPSC-ringe, oorsending, kansellering, hergebruik en werkdraad.
- `src/file.rs`: `BlockFile`-handvat wat die deskriptor oor kansellering deel.
- `src/op.rs`: `FsBlockHost`, generiese `FsDriver`/`FsExtDriver`-operasie-implementasies, en die `fs_driver_impl!` / `fs_ext_driver_impl!`-makro's vir agterkant-oormelding.

## Gebruik en koppelvlak

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Minste wakker-handvat: die diskpool gebruik dit om die behorende gebeurtenislus wakker te maak nadat operasies voltooi is.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Konstruksie begin die werkdraad; alle gevolgse lêteroperasies word na die twee SPSC-ringe gestuur.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diskpool

`FsPool::start` begin die enigste werkdraad; `start_with_hook` kan by die begin van die werkdraad 'n uitvoerkelas kies of aan 'n kern koppel. `submit` en `submit_batch` teruggee `FsFuture`; 'n future wat verwerp word, word gekanselleer. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` en `worker_qos` onthul die uitdraai-toestand, en `reclaim_idle` hergebruik ongebruikte slotte.

### Leterhandvatsels

`BlockFile::from_owned_fd` verpak die deskriptor; in-verblyf-operasies hou elk een `Rc<OwnedFd>`; `detach_fd` verwyder die deskriptor voordat dit toegemaak word; `belongs_to` bepaal of die handvat by die huidige bestuurder hoort.

### Bestuurderoperasies

`FsBlockHost` abstraher die agterkant-lus en diskpool; generiese funksies in `hio_fsblock::op` soos `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` stuur versoekies na die pool en lewer 'n volledige `FsDriver`/`FsExtDriver`-implementasie terug.

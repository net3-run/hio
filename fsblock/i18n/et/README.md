# hio_fsblock

hio Readiness-taustkümble ühine blokeeriv failimootor, mida jagavad Linuxi `epoll`i- ja macOSi `kqueue`u taustkümbed: hingilise käivitamise ühetöölõiguline diskipulk, lõimedeülese tühistamiseohutu failikäsitlus ning `FsDriveri` ja `FsExtDriveri` üldine rakendus.

Valmisolekulõike ei suuda tavapärast faili otse käsitada, seetõttu suunatakse kõik potentsiaalselt blokeerivad kutsed diskipulga töölõigule. Mootori keskustamisel ühte kohale säilitavad mõlemad taustkümmed vaid sündmuslõike ja valmisolekuteabe, ilma et igaüks hoiaks eraldi failisüsteemi koodi.

## Põhiomadused

- Hingiline diskipulk käivitamine: `FsPool` loob ainsa töölõigu alles esimesel failitoimingul; puhas võrgusündmuslõike ei kulu diskilõiku ega ringmälumahtu; `start_with_hook` võimaldab töölõigu käivitamisel taotleda teostusklassi või tuumaga sidumist.
- Tühjendushaak: `FsPool` rakendab nii `hio_posix::aux::AuxDraini` kui ka `hio_trait::AuxDraini`, nii et valmisolekulõike saab igasuguse lepinguga säästerežiimi sisenemisel tühjendada lõpule saanud toimingud.
- Ühe cache-line ringilukk: südamik ja töölõik edastavad ülesandeid kahe 128 B joondatud ühtooja/ühtarbija (SPSC) ringi kaudu; `FsOp`, `SubJob` ja `DoneJob` on kõik piiratud ühe cache-line'iga.
- Tühistamiseohutu käsitlus: `BlockFile` jagab kirjeldust `Rc<OwnedFd>` kaudu; käsitluse hilisemal viskamisel fikseerivad käimasolevad toimingud siiski kirjelduse, ja alles viimane omanik sulgeb selle tegelikult.
- Puhvrid jäävad oma tuumale: demonteeritud puhvrid taastab ja vabastab [hio_slab](https://docs.rs/hio_slab) taastamisvalvur toiminguga lõpetamisel või tühistamisel; loobutud koormus parkitakse lukku kõrval ning hävib alati seda loonud tuumas.
- Ühendatud failileping: `FsBlockHost` abstraherib taustkümme loopi ja diskipulga; `op` moodul teostab üldistatult open/read/write/sync/alloc/advise/stat, kaustatoimingud, hajulugemine-kirjutamine, baitsialasuse lukud ja lingi toimingud.
- Liitkirjutamise semantika: liitkäsitluse hajukirjutamine suunatakse `writev` kaudu; XNU-l ei lüüta `O_APPEND` `pwritev` tõttu maha ega kata nihkeparameeter juba olemasolevat sisu.
- Platvormierinevuste keskmine: Linuxi ja Darwini erinevused nagu `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` jäävad `hio_posix` `cfg` haru sisse; see pakk vastutab ainult kavandamise ja käsitluse elutsükli eest.

## Omaduste lülitid

| Omadusnimi | Kaasavõetav | Uus võimekond                                                |
| ---------- | -------- | -------------------------------------------------------------- |
| Vaikimisi tühi omadus | Pole | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost` |

Mitte-Unix sihtudel ei koonata ühtegi moodulit; krati saab siiski korralikult ehitada, mis hõlbustab kogu tööruumi lõikude kontrollimist.

## Failide paigutus

- `src/lib.rs`: moodulite korraldus ja platvormilülitid.
- `src/pool.rs`: hingiline diskipulk, kaks SPSC ringi, esitamine, tühistamine, taandamine ja töölõik.
- `src/file.rs`: tühistamisel jagatud kirjeldusega `BlockFile` käsitlus.
- `src/op.rs`: `FsBlockHost`, üldistatud `FsDriver`/`FsExtDriver` toimingute rakendus ning taustkümme suunamiseks kasutatavad `fs_driver_impl!` / `fs_ext_driver_impl!` makrod.

## Kasutamine ja liides

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

//// Minimaalne äratamiskäsitlus: diskipulk kasutab seda toiminguga lõpetamisel, et ärata oma sündmuslõike.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Loomisel käivitatakse kohe töölõik; hilisemad failitoimingud esitatakse ühtse korra kaudu kahele SPSC ringile.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Diskipulk

`FsPool::start` käivitab ainsa töölõigu; `start_with_hook` võimaldab töölõigu käivitamisel määrata teostusklassi või siduda tuumaga; `submit` ja `submit_batch` tagastavad `FsFuture`, future viskamine tähendab tühistamist. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` ja `worker_qos` avaldavad käitumise olekut; `reclaim_idle` taandab vabad lükid.

### Failikäsitlused

`BlockFile::from_owned_fd` pakendab kirjelduse; `cloned_fd` – käimasolevad toimingud hoiavad igaüks oma `Rc<OwnedFd>`; `detach_fd` eraldab kirjelduse enne sulgemist; `belongs_to` kontrollib, kas käsitlus kuulub käesolevale juhtmele.

### Juhtme toimingud

`FsBlockHost` abstraherib taustkümme loopi ja diskipulga; `hio_fsblock::op` üldistatud funktsioonid `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` jne suunavad palveid pulka ja tagastavad täieliku `FsDriver`/`FsExtDriver` rakenduse.

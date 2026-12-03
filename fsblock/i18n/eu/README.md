# hio_fsblock

hio-ren prest-egoerako atzeko-atalak partekatzen duen blokeatzaile fitxategi-motorra, Linux `epoll` eta macOS `kqueue` bererabiliz: atzerkako abiadurako lan-hartzaile bakarreko disko-pila, lan-hartzaile arteko beheraketa-seguruak diren fitxategi-eranskinak, eta `FsDriver` eta `FsExtDriver`-ren inplementazio orokorra.

Prest-zikloak ezin du zuzenean gidatu ohiko fitxategiak, beraz blokeatu ditzakeen deiak disko-pilako lan-hartzaileari bidaltzen zaizkio. Motorra toku bakarrean biltzean, bi atzeko-atalak soilik gertaera-zikloa eta prest-taula mantentzen dituzte, fitxategi-sistemaren kodearen kopia bikoitzik gabe.

## Ezaugarri nagusiak

- Atzerkako abiadurako disko-pila: `FsPool`-k lehen fitxategi-eragiketan lan-hartzaile bakarra sortzen du, sare-soilik zikloek ez dute disko-hartzailea ezta erema-memoria ere erabiltzen; `start_with_hook`-k lan-hartzailea abiaraztean exekutazio-klasea eskatu edo nukleorako lotura egin dezake.
- Hutsarte-hookak: `FsPool`-k aldi berean `hio_posix::aux::AuxDrain` eta `hio_trait::AuxDrain` inplementatzen ditu, prest-zikloak bi kontratuetako edozein erabiliz amaitutako elementuak lo egiten hasi aurretin hutsar daiteke.
- Cache-lerro bakarreko eremoko slotak: nukleoa eta lan-hartzaileak bi 128 B lerrokatutako ekoizle-bakarra/kontsumitzaile-bakarra eremuen bidez aurrerapenak pasatzen dituzte, `FsOp`, `SubJob` eta `DoneJob` cache-lerro bakarrean mugatuta daude.
- Beheraketa-seguruak diren eranskinak: `BlockFile`-k `Rc<OwnedFd>` bidez deskribatzailea partekatzen du, etorkizunean bazterrita direnean zain dauden eragiketek deskribatzailea finkatzen dute oraindik, azken jabeak itxiten du benetan.
- Buferrak bere nuklean mantentzen dira: desmuntatutako buferrak [hio_slab](https://docs.rs/hio_slab) babes-leiarra amaitzean edo beheraketan berreraikita eta askatuta egiten dira; baztertutako karga slotaren alboan paratzen da, eta beti sortu zuen nuklean deskonposatzen da.
- Fitxategi-akordioa batzeko: `FsBlockHost`-k atzeko-atalaren zikloa eta disko-pila abstraktu egiten ditu, `op` moduluak generikoki inplementatzen ditu open/read/write/sync/alloc/advise/stat, direktorio-eragiketak, bektorial irakurketa/idazketa, byte-tarteko blokeoak eta esteka-eragiketak.
- Gehitze-idazketa esanahia: gehitze-eranskinen bektorial idazketa `writev` bidez doa, `O_APPEND` ez da `pwritev` XNU-n baztertzen, desplazamendu-argudiak ez du eduki leunako gainidatzen.
- Plataformatzako desberdintasunak elkartuta: `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` eta beste Linux eta Darwin desberdintasunak `hio_posix`-en `cfg` adarretan mantentzen dira, pakete honek soilik eskatzailea eta eranskinen bizitza-zikloa arduratzen du.

## Ezaugarri-portuak

| Ezaugarri-izena | Elkarrekin piztuta | Gaitasun berria |
| ---------- | -------- | -------------------------------------------------------------- |
| Ez dago lehenetsitako ezaugarriak | Ez | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost` |

Ez-Unix helburuek ez dute modulurik konpilatzen, crate-ak normal eraikitzen jarraitzen du, oso lan-tarterako tarte-kontsultarako erraztasunarekin.

## Fitxategi-multzoa

- `src/lib.rs`: modulu-antolaketa eta plataformatzako portuak.
- `src/pool.rs`: atzerkako abiadurako disko-pila, bi SPSC eremuak, komitua, beheraketa, errekuperazioa eta lan-hartzailea.
- `src/file.rs`: lan-hartzaile arteko beheraketan partekatutako deskribatzaileko `BlockFile` eranskina.
- `src/op.rs`: `FsBlockHost`, generiko `FsDriver`/`FsExtDriver` eragiketa-inplementazioak, eta atzeko-atalen aurrerarako `fs_driver_impl!` / `fs_ext_driver_impl!` makroak.

## Erabilera eta interfazea

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Ezkeren esnatzeko eranskina: disko-pilak eragiketa amaitzean bere gertaera-zikloa esnatzeko erabiltzen du.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Eraikitzean lan-hartzailea abiarazten da; ondorengo fitxategi-eragiketak bi SPSC eremuei bidaltzen zaizkio.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Disko-pila

`FsPool::start`-ek lan-hartzaile bakarra abiarazten du, `start_with_hook`-k lan-hartzailea abiaraztean exekutazio-klasea edo nukleo-lotura egin dezake; `submit` eta `submit_batch` `FsFuture` itzultzen dute, future baztertzean beheraketa egiten da. `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` eta `worker_qos` exekuzio-egoera azaltzen dute, `reclaim_idle` hutsuneak errekuperatzen ditu.

### Fitxategi-eranskina

`BlockFile::from_owned_fd` deskribatzailea biltzen du, `cloned_fd` zain dauden eragiketak bakoitzak `Rc<OwnedFd>` bat dute, `detach_fd` itxi aurretik deskribatzailea kendu egiten du; `belongs_to` eranskina uneko driver-a dela egiaztatzen du.

### Driver-eragiketak

`FsBlockHost`-k atzeko-atalen zikloa eta disko-pila abstraktu egiten du; `hio_fsblock::op`-eko `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` eta beste funtzio generikoak eskaerak pilari bidaltzen dituzte, eta `FsDriver`/`FsExtDriver` inplementazio osagaiak itzultzen dituzte.

# hio_fsblock

Inneal-faidhle blocaichte co-roinnte le cùl-earrannan-deiseil hio, air a chleachdadh le `epoll` Linux is `kqueue` macOS: puc-diasg aon-snaithlean-obrach le tòiseachadh moille, làmh-làimh-fhidhle tèaraint thar-chur-dheth eadar-snaithleanan, is cusaireachd ginealach `FsDriver` is `FsExtDriver`.

Chan urrainn do lùb-deiseil faidhliche àbhaisteach a stiùradh gu dìreach, mar sin chuirear gach gairm a dh'fhaodas blocaigh gu snàithlean-obrach a' phuc-diasg. Nuair a tha an t-inneal air a chruinneachadh aig aon àite, chan eil na cùl-earrannan dhà a' cumail ach an lùb-thachartais is an clàr-deiseil, chan eil gach fear a' glèidheadh a chòp de chòd siostam-faidhliche tuilleadh.

## Prìomh fheartan

- Puc-diasg tòisichte-mois: chruthaicheas `FsPool` an aon-snaithlean-obrach aig a' chiad obair-fidhle; chan eil lùb-lìon a-mhàin a' gabhail brath air snàithlean is cuimhne-fàinn; faodaidh `start_with_hook` iarraidh seòrsa-ruidhigidh no ceangal-niùclas nuair a thòisicheas an snàithlean-obrach.
- Crùch falamhaidh: tha `FsPool` a' cusaireachadh `hio_posix::aux::AuxDrain` is `hio_trait::AuxDrain` co-dhiù, 's urrainn do lùb-deiseil seusan nithean-crìochnaichte mus tèid a chadal le gin de na h-iomairt dhà.
- Slot aon-sreath-càchaidh: tha an cridhe is an snàithlean-obrach a' thasg `FsOp`, `SubJob` is `DoneJob` tro dhà fhàinne SPSC 128 B co-thaobhach, uile air an cur fo chuing aon-sreath-càchaidh.
- Làmh-làmh tèaraint-ghur-dheth: tha `BlockFile` a' roinneadh `Rc<OwnedFd>` air an tuairisgear; ma thèid a chaolachadh san àm ri teachd, bidh obrachaidhean-ann-an-sruth fhathast a' cumail an tuairisgair, 's e an tùsair mu dheireadh a dh'fhosglaidh e gu dearbh.
- Suidhichidh na buffair ris an niùclas a bha iad a' buntainn ris; aig an t-seusan no aig an cur-dheth, thugaibh [hio_slab](https://docs.rs/hio_slab) an dìonadair-ath-aonaidh a' sgaoileadh; cuiridh an àrdachd air an cur air falbh ri taobh an slot, is sgaoilidh e an-còmhnaidh air an niùclas a chruthaich e.
- Coinneal-fidhle aon-ghnàth: toira `FsBlockHost` an lùb-chùl-earr is a' phuc-diasg a-mach; cusaireas e cusaireachd ginealach anns an `op` mòd gus fosgail/leugh/sgrìobh/sync/alloc/advise/stat, obrachaidhean-earrachd, leugh-sgrìobh hash, lobhadh-rainn-bhithe, is obrachaidhean-ceangail.
- Ciall-sgrìobhadh-cur-ris: dh'fhalbh sgrìobhadh-hash aig làmh-làmh-cur-ris tro `writev`, chan eil `O_APPEND` air a chall air XNU le `pwritev`, is chan eil an t-earradh oifse a' còmhdach susbaint a bha ann mu thràth.
- Co-chruinne diofairean platform: chumaidh diofairean Linux is Darwin airson `sync`, `alloc`, `advise`, `O_DIRECT`/`F_NOCACHE` is m. ann an geàdan-`cfg` `hio_posix`; 's e earrachadh is beatha-shìde nan làmh-làmh a th' aig a' phacad seo.

## Geatan-riatan

| Ainm-riatan | Fosgailte le chèile | Comas-ùr |
| ---------- | -------- | -------------------------------------------------------------- |
| Riatan aon-fhalach aig àm-sa | Gun fhios | `FsPool`, `FsOp`, `FsFuture`, `FsOutcome`, `BlockFile`, `FsBlockHost` |

Chan eil mòd sam bith air a dhearbhadh air spèarraidhean neo-Unix, faodaidh am crate fhathast a bhith air a chleachdadh gu h-àbhaisteach, a' dèanamh sgrùdadh tuiteam air an t-àite-obra gu lèir.

## Cruth-faidhliche

- `src/lib.rs`: earrachd mòduilean is geata-platform.
- `src/pool.rs`: puc-diasg tòisichte-mois, dà fhàinne SPSC, cur-a-steach, cur-dheth, ath-ghabhail is an snàithlean-obrach.
- `src/file.rs`: làmh-làmh `BlockFile` le tuairisgear co-roinnte thar-chur-dheth.
- `src/op.rs`: `FsBlockHost`, cusaireachd-obrachaidh ginealach `FsDriver`/`FsExtDriver`, agus na macros `fs_driver_impl!` / `fs_ext_driver_impl!` airson seusan-cùl-earr.

## Cleachdadh is Eadar-aghaidh

```rust
use hio_fsblock::FsPool;
use hio_trait::{IoResult, RemoteWake};

/// Làmh-làmh-diosgala as lugha: aig an dèidh do phuc-diasg an obair a chrìochnachadh, cleachdaidh e seo gus an lùb-thachartais a dhìog.
#[derive(Clone)]
struct Wake;

impl RemoteWake for Wake {
  fn wake(&self) -> IoResult<()> {
    Ok(())
  }
}

fn main() -> IoResult<()> {
  // Tha an dearbhadh a' tòiseachadh an snàithlean-obrach; cuiridh gach obair-fidhle an dè chun dà fhàinne SPSC.
  let pool = FsPool::start(Wake, "hio-fsblock-demo")?;
  assert_eq!(pool.in_flight_cnt(), 0);
  assert!(!pool.has_dirty_reclaim());
  Ok(())
}
```

### Puc-diasg

Tòisichidh `FsPool::start` an aon-snaithlean-obrach, faodaidh `start_with_hook` iarraidh seòrsa-ruidhigidh no ceangal-niùclas nuair a thòisicheas e; thigair `submit` is `submit_batch` `FsFuture`, 's e cur-dheth a th' ann ma chuirear air falbh an future. Nochdaidh `in_flight_cnt`, `live_slot_cnt`, `skipped_cancel_cnt` is `worker_qos` stàit-obrachaidh, ath-ghabhadh `reclaim_idle` slotan-falamh.

### Làmh-làmh-fidhle

Pacaichidh `BlockFile::from_owned_fd` an tuairisgear, thigair gach obair-ann-an-sruth aig `cloned_fd` aon `Rc<OwnedFd>`, thugaibh `detach_fd` an tuairisgear air falbh mus tèid a dhùnadh; dearbhaich `belongs_to` a bheil an làmh-làmh a' buntainn ri an tiobaid an-dràsta.

### Obrachaidhean tiobaid

Toira `FsBlockHost` an lùb-chùl-earr is a' phuc-diasg a-mach; cuiridh feartan ginealach `hio_fsblock::op` leithid `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_stat`, `fs_read_dir` iarraidhean chun a' phuc, is seusa iad air ais an `FsDriver`/`FsExtDriver` cusaireachd slàn.

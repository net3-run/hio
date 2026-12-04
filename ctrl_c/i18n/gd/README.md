# hio_ctrl_c

Mar as trice, chan urrainn eadar-aghaidhean teirm, cearcallan cluiche, no prògramaichean render `.await` a dhèanamh ann an meadhan frèam; nuair a gheibh an pròiseas `Ctrl+C`, thèid e air a chur às gu dìreach ann an meadhan a' chur a-mach, agus chan eil ùine aig stàit an teirm a bhith air a aiseachadh.

Bidh `hio_ctrl_c` a' stàladh clàraiche comharra aon-ùine airson a' runtime [hio](https://crates.io/crates/hio), a' cur `Ctrl+C` (agus `SIGTERM` air Unix) ann an latch gun mhaca faodaidh a bhith air a cho-roinn eadar chearnaig; bithidh an còd gnothaich a' poileadh gu deidheadach aig deireadh gach frèam.

Chan eil gèabhail an t-comhair ach a' mollyadh nuair a thig e; chan eil e a' gabhail an iarrtadh fàgail: às dèidh an t-comharra a lorg, bheir an t-ghairmiche an co-dhùnadh aiseag an teirm, sàbhaladh adhartais, no fàgail dhìreach.

## A' cleachdadh

Faodaidh tu faicinn còd seallaidh ann an [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Ordugh-runn: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Feur air Ctrl+C is aithris toraidh
//!
//! cargo run -p hio_ctrl_c --example watch

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
```

Feumaidh `watch()` a bhith a' ruith taobh a-staigh runtime hio; ma thilleas `false` e, 's e sin nach eil runtime an-dràsta, agus cha tèid giùlan àbhaisteach an t-siostaim obrachaidh atharrachadh.

### A' poileadh ann an cearcall frèam

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Dèan frèam a phlòdadh, an uair sin dhearbhainn an d' fhuair tu geàrr-bhrist
    if sig.hit() {
      break;
    }
  }
}
```

Chan eil `hit()` ach a' leughadh aon-uair acquire; chan eil e a' sgeulachd, chan eil e a' cleachdadh maca; faodaidh tu gach frèam a gairm sa shlighe-teas.

### Fiosrachadh eadar-chearnaig

Thilleas `flag()` `hio::signal::ShutdownFlag` bunasach; tha cosgais clòin aon àireamh-chunntais, faodaidh tu a thoirt do chearnaig eile no snàithlean-bloc airson poileadh.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Toir am flag do chearnaig eile a dh'fheumas fios fàgail
  while !flag.hit() {
    // ...
  }
}
```

### Glanadh aon-ùinn mus fàg

Bidh `watch_with` a' gairm a' chrìochnais nuair a gheibh thu an toiseach comharra; freagarrach airson aiseag an teirm, slàthadh no clò-bhualadh staitistig; chan eil comharran ath-aithris a' toirt air a-rithist.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Aiseag an teirm, sàbhaladh adhartais
  }));
  // Prìomh chearcall
}
```

Ma tha feum air `SIGTERM` Unix a chlàradh aig an aon àm, cleachd `watch_shutdown` no `watch_shutdown_with`.

## Eadar-aghaidh

### CtrlC

Latch faodaidh a bhith air a chluanachd agus puing-tòiseachaidh clàraich.

- `CtrlC::new()`: Cruthaich latch saor, nach stàlaich e làmhalaiche comharra.
- `watch()`: Stàlaich clàraiche `Ctrl+C` air an runtime hio an-dràsta, tilleadh an d' chaidh e stèidheadh gu soirbheachail.
- `watch_shutdown()`: Clàraidh `SIGTERM` Unix a bharrachd; air Windows chan eil e a' clàradh ach `Ctrl+C`.
- `hit()`: Am bheil an bratach air a shuidheachadh le comharra no iarrtas làimhe.
- `set()`: Suidheachadh làimhe; faodar a chleachdadh airson deuchainn, earragan goidhichte no stòran falbha eile a chur air adhart.
- `flag()`: Còpan den `ShutdownFlag` fo-bhunaiteach, airson cridhean eile a pholladh.

Le gach gairm `watch` / `watch_shutdown`, bidh e a' stàladh tasg clàraich neo-eisimeach; tha an tasg a' buntainn ris an runtime an-dràsta, agus bidh e a' cumail fad beatha an runtime.

### watch_with is watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Stàlaich clàraiche air an runtime an-dràsta, agus dèan `on_signal` aon-ùinn nuair a gheibh thu an toiseach comharra. Bidh a' chrìoch a' ruith sa tasg comhair; chan urrainn a bhith a' stad; ma tha glanadh asynach riatanach, bho sianal a dhèanamh an tasg gnothaich.

Ma thilleas `false` e, 's e sin nach eil runtime hio an-dràsta, chan eil an clàraiche stèidhichte.

## Buidheann ri hio::signal

Tha a' latch a' cleachdadh `hio::signal::ShutdownFlag` dìreach; chan eil dàrna seata sianalan no maccan:

- Tha `CtrlC` còmhla tana thairis air `ShutdownFlag`, a' lorg tiogaire an runtime an-dràsta nuair a bhios e a' coimhead.
- Tha a' cùl-taobh comhair, toirt air falbh dà-chuairteadh, agus dhèanamh eadar-chearnaig air a thoith le `hio::signal`; chan eil an crate seo a' clàradh stàit chruinneach sam bith.
- A' toirt taic do Unix is Windows; bidh targaid eile a' cruthachadh mearachd-aig-ùine-a' cur an sgrìobh.

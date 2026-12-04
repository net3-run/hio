# hio_ctrl_c

Ní féidir le comhéadain teirminéil, lúba cluiche ná rindreálaithe `.await` a dhéanamh i lár fráma de ghnáth; nuair a fhaigheann próiseas `Ctrl+C`, maraítear go díreach é i lár an aschuir, agus ní bhíonn deis ann staid an teirminéil a athbhunú.

Suiteálann `hio_ctrl_c` éisteoir comhartha aonuaire do rith-am [hio](https://crates.io/crates/hio), agus taifeadann sé `Ctrl+C` (chomh maith le `SIGTERM` Unix) i laiste saor ó ghlasáil is féidir a roinnt idir croíthe; ní gá don chód gnó ach póiliú gníomhach a dhéanamh tar éis gach fráma.

Ní dhéanann comhartha a idircheapadh ach fóirceannadh a chur siar, agus ní dhéantar dearmad ar an iarratas ar scor: nuair a bhraitear comhartha, cinneann an cód glaonna an teirminéal a athbhunú, dul chun cinn a shábháil nó scor go díreach.

## Úsáid

Tá an cód taispeána le feiceáil in [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs).

Ordú le rith: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Fan ar Ctrl+C agus tuairiscigh an toradh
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

Ní mór `watch()` a rith laistigh de rith-am hio; má fhilleann sé `false`, ciallaíonn sé nach bhfuil aon rith-am ann faoi láthair, agus fanann iompar réamhshocraithe an chórais oibriúcháin gan athrú.

### Póiliú i lúb frámaí

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Tarraing fráma, ansin seiceáil ar tháinig idirbhriseadh
    if sig.hit() {
      break;
    }
  }
}
```

Ní dhéanann `hit()` ach léamh acquire amháin, gan leithdháileadh ná glasáil, agus is féidir é a ghlaoch ar an gcosán te in aghaidh gach fráma.

### Fógraíocht idir croíthe

Filleann `flag()` an `hio::signal::ShutdownFlag` bunúsach; is é costas a chlónála ná oibriú comhairimh tagartha amháin, agus is féidir é a thabhairt do chroíthe forghníomhaithe eile nó do snáitheanna blocálacha le póiliú a dhéanamh.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Tabhair flag do chroíthe eile a gcaithfidh siad a bheith ar an eolas faoi scor
  while !flag.hit() {
    // ...
  }
}
```

### Glanadh a dhéanamh uair amháin roimh scor

Cuirfidh `watch_with` an dúnadh i bhfeidhm nuair a gheofar an chéad chomhartha, rud atá oiriúnach chun an teirminéal a athbhunú, maoláin a shruthlú chuig an diosca nó staitisticí a phriontáil; ní spreagfaidh comharthaí ina dhiaidh sin arís é.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Athbhunaigh an teirminéal, sábháil dul chun cinn
  }));
  // Príomhlúb
}
```

Má theastaíonn uait éisteacht le Unix `SIGTERM` freisin, úsáid `watch_shutdown` nó `watch_shutdown_with` ina ionad.

## Comhéadan

### CtrlC

Laiste is féidir a chlónáil agus pointí iontrála éisteachta.

- `CtrlC::new()`: Cruthaíonn sé laiste díomhaoin, gan láimhseálaí comhartha a shuiteáil.
- `watch()`: Suiteálann sé éisteoir `Ctrl+C` sa rith-am hio reatha, agus filleann sé luach a thugann le fios ar éirigh leis an tsuiteáil.
- `watch_shutdown()`: Éisteann sé le Unix `SIGTERM` freisin; ar Windows, ní éisteann sé ach le `Ctrl+C`.
- `hit()`: Tugann sé le fios an bhfuil an laiste socraithe ag comhartha nó ag iarratas láimhe.
- `set()`: Socraíonn sé an laiste de láimh; is féidir é a úsáid le haghaidh tástálacha, eochracha saincheaptha nó foinsí scor eile a chur ar aghaidh.
- `flag()`: Clónaíonn sé an `ShutdownFlag` bunúsach le póiliú ag croíthe eile.

Suiteálann gach glao ar `watch` / `watch_shutdown` tasc éisteachta neamhspleách; is leis an rith-am reatha an tasc, agus fanann sé ann ar feadh shaolré an rith-ama.

### watch_with agus watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Suiteálann siad éisteoir sa rith-am reatha agus ritheann siad `on_signal` uair amháin nuair a gheofar an chéad chomhartha. Ritheann an dúnadh sa tasc comhartha, agus ní féidir leis blocáil a dhéanamh; má tá glanadh asincrónach de dhíth, ba cheart tasc an fheidhmchláir a dhúiseacht trí chainéal.

Má fhilleann `false`, ciallaíonn sé nach bhfuil rith-am hio ann faoi láthair agus nár suiteáladh an t-éisteoir.

## An caidreamh le hio::signal

Athúsáideann an laiste `hio::signal::ShutdownFlag` go díreach, gan dara chainéal ná glas:

- Níl i `CtrlC` ach fillteán tanaí ar `ShutdownFlag`, agus is é a chúram tiománaí an rith-ama reatha a aimsiú nuair a ghlaoitear `watch`.
- Soláthraíonn `hio::signal` cúltaca na gcomharthaí, an dídúbailt agus an dúiseacht idir croíthe; ní chláraíonn an crate seo aon staid dhomhanda.
- Tacaítear le Unix agus Windows; beidh earráid tiomsaithe ann do spriocanna eile.

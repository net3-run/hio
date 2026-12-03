[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Leabharlann hio chun comharthaí próisis a chianú ar thrasphléana, chun athláimh teasa agus chun stopála ghráamhara.

Ar an leibhéal bonnleibhe, cuirtear an gcóimheas comharthaí aonchumais ar fáil amach trí `hio_trait::SignalDriver`. Os cionn sin, foighlidíonn `hio_signal` difríochtaí pleáin, agus soláthraíonn sé: sruthanna ilchomhartha buana, fanacht neamhsiontrach aonair, sruth rialaithe seirbhísí aonchumais `Control`, comharthaí athláimh agus stopála traslíne gan srianta, agus éisteoirí aisghairp atá armaithe go sionchróneach.

Ar leibhéal an chóimheas, is dhá sheachrán comharthaí frithpháirteacha iad athláimh agus stopáil: úsáidtear `SIGHUP` chun athláimh ar Unix, agus úsáidtear teagmhas díbhliantacháin na consolá chun stopála ar Windows. Mar sin, ní dhéanfadh próiseas creacháin díbhliantú a mheasc le hathláimh teasa, ná glaochán a mheasc le stopáil.

Nuair a ghlaochtaítear `watch_with`, `ShutdownFlag::watch` nó `ReloadFlag::watch`, déanfar clárú láithreantóirí comharthaí an chórais oibriúcháin go sionchróneach sula sroichtear an aisghairp. Má shroicheann comhartha díreach i ndiaidh an aisghairp, cuimseoidh an tairiseach é sa chúla lámhshocáin, agus ní chaillfear sa fuinneog roimh chéad seideal na seirbhísí neamhsiontracha.

## Pointeanna Deighnithe

- Nialas compalú coinníollach pleáin: níl aon `#[cfg]` sa phacáiste; scríobhtar gach rud go aonchumtha chun `SignalDriver` agus `SignalSet`.
- Fanacht leanúnach gan comhartha a chailleadh: coinníonn `Signal` na comharthaí sruthaithe go leanúnach ar feadh a mbeatha; tagann imeachtaí a shroicheann idir dhá `recv` ar ais láithreach san athrú eile.
- Sruth rialaithe aonchumais: glacann `Control` comharthaí athláimh agus stopála le chéile le haon `recv`, agus déantar iad a pharasálú mar `ControlEvent` de réir an chineál; nuair a bhíonn an comhartha céanna sa dhá sheachrán ag an am céanna, déantar athláimh leis.
- Ciontú traslíne gan srianta: úsáideann `ShutdownFlag` staid adamhach aonbhite chun stopáil agus an `SignalKind` a chur in aithne, agus úsáideann `ReloadFlag` gine ardaithe mhuiníneach chun ligean do mhúnlaí iolracha cuidiú ar leith a choinneáil chun athláimh a sheiceáil.
- Gníomhú sionchróneach chun rith chomhdhéanta a chosc: osclaítear an tairiseach éisteachta níos luaithe ná an tseirbhís a bhreabhadh; má níl an múnla reatha ar thosú le rithitheoir `hio_exec`, scaoiltear an lámhshocáin láithreach agus aisghairpeáiltear `SignalError::NoRuntime`.

## Leagan Amach Comhaid

| Comhad              | Ábhar                                                                               |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Achoimre ar leibhéal an phacáiste agus eascair shím poiblí.                                                                 |
| `src/error.rs`      | Sainmhíniú earráide `SignalError` agus trasfhoirmiú `io::Error`.                                                         |
| `src/signal.rs`     | Sruth comharthaí buan `Signal`, fanacht neamhsiontrach aonair agus sruth rialaithe aonchumais `Control`.                |
| `src/flag.rs`       | Comhartha stopála `ShutdownFlag`, gine athláimh `ReloadFlag`, cosantóir seirbhís `SignalWatch` agus éisteoir aisghairp. |
| `examples/watch.rs` | Taispeántas ar an sruth rialaithe aonchumais, ar chiontú gine athláimh agus ar chomharthaí stopála, rince ar chúlra samhaltaithe. |

## Úsáid agus Eanair

```rust
//! Ríonfar an sruth rialaithe seirbhísí aonchumais ar chúlra samhaltaithe cinéiteach: cuimsíonn an t-[`Control`] amháin imeachtaí athláimh agus stopála,
//! rianóidh [`ReloadFlag`] gine athláimh traslíne, agus claonfaidh [`ShutdownFlag`] comharthaí stopála.

use std::{
  io,
  rc::Rc,
  thread,
  time::{Duration, Instant},
};

use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_signal::{Control, ControlEvent, ReloadFlag, ShutdownFlag};
use hio_trait::{DriverCfg, SignalKind, SignalSet};

/// Uarach ama don mhúnla chiontú a fhanacht le comhartha athláimh.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Is staid adamhach roinnte iad an dá chomhartha; is féidir leis na múnlaí oibre gine athláimh a chiontú le cuidiú ar leith, agus coinneoidh an rithitheoir
  // an lámhshocáin éisteachta; léigh an gine tosaigh sula tosaítear an mhúnla, chun an chéad athláimh a sheachaint nuair a thosaíonn múnla go mall.
  let start_epoch = reload.epoch();
  let probe = reload.clone();
  let poller = thread::spawn(move || {
    let mut seen = start_epoch;
    let start = Instant::now();
    while !probe.changed(&mut seen) {
      if start.elapsed() > POLL_TIMEOUT {
        return None;
      }
      thread::sleep(Duration::from_millis(1));
    }
    Some(seen)
  });

  // Dealaíonn an lámhshocáin rialaithe amháin an dá chineál comhartha ag an am céanna: ar athláimh, lean ar a thur; ar stopáil, scoir.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Déanfar clárú comharthaí go sionchróneach sula mbíonn an chéad `await`; má shroicheann comhartha díreach i ndiaidh an aisghairp, cuimseoidh an tairiseach é agus ní chaillfear.
  let reload_watch = exec.block_on(async {
    reload
      .watch(Rc::clone(&driver))
      .expect("the mock backend delivers reload signals")
  });
  let shutdown_watch = exec.block_on(async {
    shutdown
      .watch_shutdown_all(Rc::clone(&driver))
      .expect("the mock backend delivers shutdown signals")
  });

  // Cuirtear comharthaí isteach ceann ar cheann agus rithítear an rithitheoir idir dhá chur, chun a chinntiú go mbraitear gach seoladh ar a leithéid.
  let mut event_li = Vec::with_capacity(3);
  for kind in [
    SignalKind::Hangup,
    SignalKind::Hangup,
    SignalKind::Terminate,
  ] {
    driver.inject_signal(kind);
    let event = exec.block_on(async { ctrl.recv().await.expect("a control event arrives") });
    event_li.push(event);
    exec.ctx().drive_until_idle();
  }
  ctrl.close().expect("the control watch releases its kinds");
  let seen = poller.join().expect("the polling thread does not panic");

  assert_eq!(
    event_li.as_slice(),
    [
      ControlEvent::Reload,
      ControlEvent::Reload,
      ControlEvent::Shutdown(SignalKind::Terminate),
    ],
    "the control handle separates reloads from the shutdown kind"
  );
  assert_eq!(reload.epoch(), 2, "every reload advanced the generation");
  assert!(seen.is_some(), "the polling thread observed a reload");
  assert_eq!(
    shutdown.kind(),
    Some(SignalKind::Terminate),
    "the shutdown latch records the stopping kind"
  );

  println!(
    "watch: events {:?}, epoch {}, polled {:?}, shutdown {:?}, armed {:?}",
    event_li,
    reload.epoch(),
    seen,
    shutdown.kind(),
    driver.signal_armed_set(),
  );

  reload_watch.abort();
  shutdown_watch.abort();
  exec.ctx().drive_until_idle();
  assert_eq!(
    driver.signal_armed_set(),
    SignalSet::EMPTY,
    "aborting every watch releases its kinds"
  );
  Ok(())
}
```

Ríonfar an taispeántas ar chúlra samhaltaithe cinéiteach, agus bíonn an t-ascriviú mar `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. Is é `polled` an gine a fheiceann an mhúnla chiontú; caithfidh sí fánacht níos faide sula bhfeictear an dara hathláimh, mar sin d'fhéadfadh sé a bheith ina `Some(1)` nó ina `Some(2)`.

## Eanair

### Sruth comharthaí buan

Cuirtear `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` agus `close` ar fáil ag `Signal<D>`.

- Déanann `open` seiceáil dhocht nach bhfuil an seachrán folamh agus go dtacaíonn an tairiseach reatha le gach comhartha; seachas sin, aisghairpeálfar `SignalError::EmptySet` nó `SignalError::Unsupported` de réir a chéile.
- Déanann `open_supported` comhpháirt a lorg idir an seachrán iartha agus cumas an tairisigh; nuair atá an comhpháirt folamh, aisghairpeálfar `SignalError::Unsupported`; freagróidh `shutdown` le `SignalSet::TERM`, `shutdown_all` le `SignalSet::SHUTDOWN`, agus `reload` le `SignalSet::RELOAD`.

### Fanacht neamhsiontrach aonair

Gníomhóidh `ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` agus `reload` an lámhshocáin le linn aon `await` amháin, agus scaolfaidh sí ar aisghairp nó ar chéadú. Déanann `wait_any` seiceáil dhocht ar an seachrán ionchúisimh, agus scaghadhfaidh na feidhmeanna aonchúsa eile go huathoibríoch chuig fo-éifeacht a thacaíonn an pleáin reatha le.

### Sruth rialaithe seirbhísí aonchumais

Cuireann `Control<D>` seachrán athláimh agus seachrán stopála le chéile sa lámhshocáin éisteachta céanna.

- Úsáideann `open` an chomhcheangal réamhshocraithe: `SignalSet::SHUTDOWN` chun stopála, `SignalSet::RELOAD` chun athláimh.
- Glacann `with_set` dhá sheachrán custaim; má tá an t-éifeacht folamh, aisghairpeálfar `SignalError::EmptySet`; má níl aon cheann de na comharthaí in áirit ag an tairiseach, aisghairpeálfar `SignalError::Unsupported`.
- Aisghairpeann `set` an seachrán comharthaí a ghníomhófar i ndáirí.
- Fanann `recv` don chéad imeacht eile, agus aisghairpeann sé `ControlEvent::Reload` nó `ControlEvent::Shutdown(SignalKind)`. Nuair a bhíonn comhpháirt ag na seachránna, déantar an comhartha sin mar `Reload`; mar sin, ba cheart do sheachránna custaim a bheith frithpháirteach, seachain sin caithfear comharthaí stopála a dhíghrádú go hathláimh.
- Ní mór a bheith ag aon `recv` amháin sa lámhshocáin céanna ar an am céanna; cláraíonn an cóimheas rithiúil aníos ceann amháin gach lámhshocáin.
- Scaoileann `close` an lámhshocáin éisteachta.

### Comharthaí stopála agus athláimh traslíne

Cuirtear `new`, `hit`, `kind`, `set`, `set_kind`, `reset` ar fáil ag `ShutdownFlag`, in éineáil le `watch`, `watch_ctrl_c`, `watch_shutdown` agus `watch_shutdown_all` atá ceangailte leis an rithitheoir reatha.

Is comhaireamh gine ardaithe mhuiníneach é `ReloadFlag`, a chuireann `new`, `epoch`, `trigger`, `changed`, `watch` agus `watch_set` ar fáil. Nuair a dhíreann an gine ar aghaidh, nuashocraíonn `changed(&mut seen)` an cuidiú agus aisghairpeann sé `true`; is féidir le múnlaí iolracha cuidiú ar leith a choinneáil chun an chéad athláimh chéanna a sheiceáil go neamhspleách, agus nuair a shroicheann il-athláimh idir dhá chiontú, cuimsítear iad mar aon bhreathnú, ach ní chaillfear luach na gine.

Aisghairpeann `watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` agus `watch_control_with` `SignalWatch`. Glaochfaidh `watch_control_with` aisghairp de réir `ControlEvent`, coibhéiseach le `Control` a oscaltar go sionchróneach agus imeachtaí a chur síos ceann ar cheann. Ag díghlasáil `SignalWatch`, scarann sé an tseirbhís agus coinníonn an t-éisteacht éifeachtach; is féidir freisin `cancel`, `abort` nó `is_finished` a ghlaóil chun an cosaint a bhriseadh agus staid a sheiceáil go gníomhach.

### Earráidí

Aithníonn `SignalError` ceithre staid: `Io` a fhorbraíonn earráidí an chórais bonnleibhe go trédhearcach, `EmptySet` a léiríonn seachrán comharthaí folamh, `Unsupported` a léiríonn nach dtacaíonn an tairiseach leis an gcomhartha iartha, agus `NoRuntime` a léiríonn nach bhfuil an mhúnla reatha isteach in comhthéacs rithiúil `hio_exec`, agus déanann sé `From<SignalError> for io::Error` a chur i bhfeidhm.

[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Leabharlann thar-àrd-ùrlar aig hio airson èisteachd ri comharran pròiseas, ath-luchdachadh teth agus dùnadh sìobhalta.

Tha siostaman-obrachaidh eadar-dhealaichte aig bun ìre a’ solar cunntradh comharra aonaichte don taobh a-muigh tro `hio_trait::SignalDriver`. Air a bhonn sin, tha `hio_signal` a’ falach eadar-dhealachaidhean nan àrd-ùrlaran, a’ solar sruthan maireannach ioma-chomharra, feitheamh neo-shioncronaichte aon-turas, sruth smachd seirbheis aonaichte `Control`, brataichean ath-luchdachaidh is dùnaidh thar snàithlean gun ghlasan, agus èisteachd gharmean-air-ais air a h-armachadh gu sioncronaichte.

Tha ath-luchdachadh agus dùnadh nan dà sheata chomharran a tha a’ toirt a-mach a chèile aig ìre a’ chunntraidh: cleachdaidh Unix `SIGHUP` airson ath-luchdachadh, agus cleachdaidh Windows tachartas dùnaidh a’ chonsail airson dùnadh. Mar sin, cha dèan pròiseas daemon meas ceàrr air dùnadh uinneige mar ath-luchdachadh teth, no air crochadh suas mar dhùnadh.

Coileanaidh gairmean air `watch_with`, `ShutdownFlag::watch` no `ReloadFlag::watch` clàradh làimhseachair chomharran an t-siostaim-obrachaidh gu sioncronaichte mus till iad. Fiù ma thig comharra sa bhad an dèidh tilleadh, cuiridh an ceann-cùl e ann an ciù an làimhseachain, agus cha tèid a chall san uinneig-ama mus tèid an gnìomh neo-shioncronaichte a chur air bhog a’ chiad turas.

## Prìomh phuingean dealbhaidh

- Gun chompaileadh cumhachail àrd-ùrlair sam bith: chan eil `#[cfg]` taobh a-staigh a’ phacaid, agus tha gach còd air a sgrìobhadh gu h-aonaichte airson `SignalDriver` agus `SignalSet`.
- Gun chall comharran le feitheamh leantainneach: cumaidh `Signal` na comharran air an deach fo-sgrìobhadh glaiste fad a bheatha, agus tillidh tachartasan a thig eadar dà `recv` sa bhad nuair a thèid feitheamh a-rithist.
- Sruth smachd aonaichte: gabhaidh `Control` ri comharran ath-luchdachaidh is dùnaidh còmhla le aon `recv`, gan sgrùdadh mar `ControlEvent` a rèir seòrsa a’ chomharra; ma tha an aon chomharra anns an dà sheata, thèid a làimhseachadh mar ath-luchdachadh.
- Poileadh gun ghlasan thar snàithlean: cleachdaidh `ShutdownFlag` staid atamach aon-bhaidht gus clàradh a bheil dùnadh air tachairt agus an `SignalKind` sònraichte, agus bheir `ReloadFlag`, le ginealach a’ meudachadh gu monotonach, comas do iomadh snàithlean an cùrsaichean fhèin a chumail airson ath-luchdachadh a sgrùdadh.
- Armachadh sioncronaichte gus casg a chur air rèisean: thèid èisteachd a’ cheann-chùil fhosgladh mus tèid an gnìomh a ghintinn; mura bheil an t-snàithlean làithreach a’ ruith ruithiche `hio_exec`, saoraidh e an làimhseachan sa bhad agus tillidh e `SignalError::NoRuntime`.

## Eagrachadh nam faidhlean

| Faidhle | Susbaint |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs` | Sealladh coitcheann air ìre a’ phacaid agus às-mhalairt shamhlaidhean poblach. |
| `src/error.rs` | Mìneachaidhean mearachd `SignalError` agus tionndadh gu `io::Error`. |
| `src/signal.rs` | Sruth comharran maireannach `Signal`, feitheamh neo-shioncronaichte aon-turas agus sruth smachd aonaichte `Control`. |
| `src/flag.rs` | Bratach dùnaidh `ShutdownFlag`, ginealach ath-luchdachaidh `ReloadFlag`, neach-dìon gnìomh `SignalWatch` agus èisteachd gharmean-air-ais. |
| `examples/watch.rs` | Taisbeanadh a’ ruith sruth smachd aonaichte, poileadh ghinealaichean ath-luchdachaidh agus bratach dùnaidh air ceann-cùl samhlachail. |

## Cleachdadh agus eadar-aghaidhean

```rust
//! Ruith sruth smachd seirbheis aonaichte air ceann-cùl samhlachail cinnteach: cleachd aon làimhseachan [`Control`] gus tachartasan ath-luchdachaidh is dùnaidh a sgaoileadh,
//! Cleachd [`ReloadFlag`] gus ginealaichean ath-luchdachaidh a leantainn thar snàithlean, agus [`ShutdownFlag`] gus comharran dùnaidh a chlàradh.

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

/// Crìoch àirde an ùine-mu-thràth nuair a bhios an snàithlean poileadh a’ feitheamh ri comharra ath-luchdachaidh.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Is staid atamach co-roinnte a th’ anns an dà bhrataich, agus faodaidh snàithlean-obrach cùrsaichean neo-eisimeileach a chleachdadh gus ginealaichean ath-luchdachaidh a phoileadh, fhad ’s a chumas an ruithiche
  // an làimhseachan èisteachd; leugh a’ chiad ghinealach mus tòisich thu an snàithlean, air eagal gun caill thu a’ chiad ath-luchdachadh ma thòisicheas an snàithlean anmoch.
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

  // Làimhsichidh aon làimhseachan smachd an dà sheòrsa comharra aig an aon àm: leanaidh e air ruith nuair a gheibh e ath-luchdachadh, agus fàgaidh e nuair a gheibh e dùnadh.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Thèid clàradh nan comharran a choileanadh gu sioncronaichte mus tèid a’ chiad await, agus cuiridh an ceann-cùl comharran a thig sa bhad an dèidh tilleadh ann an ciù, gun chall.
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

  // Cuir a-steach na comharran fear aig an àm agus ruith an t-ruithiche eadar gach dà chur-a-steach, gus dèanamh cinnteach gun tèid gach lìbhrigeadh a mhothachadh leth fa leth.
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

Tha an taisbeanadh a’ ruith air ceann-cùl samhlachail cinnteach, le toradh coltach ri `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. Is e `polled` an ginealach a mhothaich an snàithlean poileadh; feumar feitheamh nas fhaide gus an dàrna ath-luchdachadh fhaicinn, agus mar sin faodaidh e a bhith `Some(1)` no `Some(2)`.

## Eadar-aghaidhean

### Sruth comharran maireannach

Tha `Signal<D>` a’ solar `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` agus `close`.

- Dèanaidh `open` dearbhadh teann gu bheil an seata neo-fhalamh agus gu bheil taic aig a’ cheann-chùl làithreach do gach comharra; air neo tillidh e `SignalError::EmptySet` no `SignalError::Unsupported`, mar a fhreagras.
- Gheibh `open_supported` co-roinn eadar an seata air iarrtas agus comasan a’ cheann-chùil; ma tha a’ cho-roinn falamh, tillidh e `SignalError::Unsupported`; freagraidh `shutdown` do `SignalSet::TERM`, `shutdown_all` do `SignalSet::SHUTDOWN`, agus `reload` do `SignalSet::RELOAD`.

### Feitheamh neo-shioncronaichte aon-turas

Armichidh `ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` agus `reload` làimhseachan fad aon `await` agus saoraidh iad e nuair a thilleas iad no nuair a thèid an cur dheth. Nì `wait_any` dearbhadh teann air seata an in-chuir, agus criathraidh na gnìomhan goireis eile gu fèin-ghluasadach chun an fho-sheata air a bheil taic air an àrd-ùrlar làithreach.

### Sruth smachd seirbheis aonaichte

Cuiridh `Control<D>` seata ath-luchdachaidh agus seata dùnaidh còmhla ann an aon làimhseachan èisteachd.

- Cleachdaidh `open` an co-mheasgachadh bunaiteach: `SignalSet::SHUTDOWN` airson dùnadh, agus `SignalSet::RELOAD` airson ath-luchdachadh.
- Gabhaidh `with_set` ri dà sheata gnàthaichte; ma tha an aonadh falamh, tillidh e `SignalError::EmptySet`, agus mura bheil taic aig a’ cheann-chùl do gin dhiubh, tillidh e `SignalError::Unsupported`.
- Tillidh `set` an seata chomharran a chaidh armachadh gu fìrinneach.
- Fuirichidh `recv` ris an ath tachartas, agus tillidh e `ControlEvent::Reload` no `ControlEvent::Shutdown(SignalKind)`. Ma tha co-roinn aig na seataichean, thèid an comharra sin a làimhseachadh mar `Reload`, agus mar sin bu chòir do sheataichean gnàthaichte a bhith gun cho-roinn; air neo thèid comharra dùnaidh a lùghdachadh gu ath-luchdachadh.
- Cha bu chòir ach aon `recv` a bhith a’ ruith air an aon làimhseachan aig an aon àm; chan chlàraich cunntradh an draibheir ach aon dùiseadair airson gach làimhseachain.
- Saoraidh `close` an làimhseachan èisteachd.

### Brataichean dùnaidh is ath-luchdachaidh thar snàithlean

Tha `ShutdownFlag` a’ solar `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, a bharrachd air `watch`, `watch_ctrl_c`, `watch_shutdown` agus `watch_shutdown_all`, a tha ceangailte ris an ruithiche làithreach.

Is àireamhaiche ginealach monotonach a th’ ann an `ReloadFlag`, a’ solar `new`, `epoch`, `trigger`, `changed`, `watch` agus `watch_set`. Nuair a dh’fhalbhas an ginealach air adhart, ùraichidh `changed(&mut seen)` an cùrsair agus tillidh e `true`; le cùrsair aig gach snàithlean, faodaidh iomadh snàithlean an aon ath-luchdachadh a mhothachadh gu neo-eisimeileach. Thèid iomadh ath-luchdachadh a thig eadar dà phoileadh a cho-aonachadh gu aon mhothachadh, ach cha tèid luachan nan ginealach a chall.

Tillidh `watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` agus `watch_control_with` `SignalWatch`. Nì `watch_control_with` gairmean-air-ais a rèir `ControlEvent`, co-ionann ri `Control` fhosgladh gu sioncronaichte agus gach tachartas a chuir air adhart an uairsin. Nuair a thèid `SignalWatch` a sgrios, sgaraidh e an gnìomh agus cumaidh e an èisteachd beò; faodar cuideachd `cancel`, `abort` no `is_finished` a ghairm gus a dì-armachadh agus a staid a rannsachadh gu gnìomhach.

### Mearachdan

Tha `SignalError` a’ dèanamh eadar-dhealachadh eadar ceithir seòrsaichean staid: cuiridh `Io` mearachdan siostaim bun ìre air adhart gun atharrachadh, tha `EmptySet` a’ ciallachadh seata comharran falamh, tha `Unsupported` a’ ciallachadh nach eil taic aig a’ cheann-chùl don chomharra air iarrtas, agus tha `NoRuntime` a’ ciallachadh nach eil an t-snàithlean làithreach air a dhol a-steach do cho-theacsa ruith `hio_exec`; cuiridh e cuideachd `From<SignalError> for io::Error` an gnìomh.

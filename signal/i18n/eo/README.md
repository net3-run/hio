[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Transplatforma proceza signala aŭskultado, varmreŝarĝo kaj gracia ĉesigo por hio.

Malsamaj operaciumoj sube provizas unuigitan signalan kontrakton per `hio_trait::SignalDriver`. Super tio `hio_signal` maskas platformajn diferencojn kaj provizas daŭran plur-signalan fluon, unufojan asinkronan atendon, unuigitan servan kontrol-fluon `Control`, inter-fadan senŝlosan reŝarĝan kaj ĉesigan flagon, kaj sinkrone armigitan kallbackan aŭskultadon.

Reŝarĝo kaj ĉesigo je la kontrakta nivelo estas du reciproke ekskluzivaj signalaj aroj: Unix uzas `SIGHUP` por reŝarĝo, kaj Windows uzas konsolan ferman eventon por ĉesigo. Gardist-procezoj do ne misinterpretas ferman fenestron kiel varmreŝarĝon, nek penden kiel ĉesigon.

Voki `watch_with`, `ShutdownFlag::watch` aŭ `ReloadFlag::watch` sinkrone kompletigas la OS-signalan traktoran registron antaŭ la reveno. Signalo kiu atingas tuj post la reveno ankaŭ estas metita en la prenil-ordon de la fono, do ĝi ne perdiĝos en la fenestra periodo antaŭ la unua disponigo de la asinkrona tasko.

## Dezajnaj punktoj

- Nula platforma kondiĉa kompilo: la pako ne enhavas `#[cfg]` kaj estas unue orientita al `SignalDriver` kaj `SignalSet`.
- Kontinua atendo ne perdas signalojn: `Signal` daŭre tenas la abonentajn signalojn dum sia vivociklo, kaj eventoj atingintaj en la interpaŝoj inter du `recv`-oj retpoveliĝos tuj en la sekva atendo.
- Unuigita kontrol-fluo: `Control` uzas unu `recv` por samtempe ricevi reŝarĝajn kaj ĉesigajn signalojn kaj ilin analizi laŭ signala kategorio al `ControlEvent`; kiam la sama signalo falas en ambaŭ arojn, ĝi traktiĝas kiel reŝarĝo.
- Inter-fada senŝlosa enketado: `ShutdownFlag` uzas unubitan atomian staton por registri ĉu ĉesigis kaj la specan `SignalKind`, dum `ReloadFlag` uzas monotone kreskantajn generaciojn por ke pluraj fadoj ĉiu havu kursoron por kontroli reŝarĝojn.
- Sinkrona armado kontraŭ konkuraj kondiĉoj: la fona aŭskultado malfermiĝas antaŭ la taska naskiĝo; se la nuna fado ne ekzekutas la `hio_exec`-ekzekuteron, la prenilo tuj eldoniĝas kaj `SignalError::NoRuntime` revenas.

## Dosierstrukturo

| Dosiero             | Inho                                                                                 |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Paka nivela resumo kaj publikaj simboloj eksportitaj.                                 |
| `src/error.rs`      | Erara difino de `SignalError` kaj transformo al `io::Error`.                          |
| `src/signal.rs`     | Daŭra signal-fluo `Signal`, unufoja asinkrona atendo kaj unuigita kontrol-fluo `Control`. |
| `src/flag.rs`       | Ĉesiga flago `ShutdownFlag`, reŝarĝa generacio `ReloadFlag`, taska gardo `SignalWatch` kaj kallbacka aŭskultado. |
| `examples/watch.rs` | Demstro pri unuigita kontrol-fluo, reŝarĝa generacia enketado kaj ĉesiga flago sur simulita fono. |

## Uzado kaj interfaco

```rust
//! Ruli unuigitan servan kontrol-fluon sur determinisma simulita fono: per unu [`Control`] prenilo distribui reŝarĝajn kaj ĉesigajn eventojn,
//! uzi [`ReloadFlag`] por inter-fade sekvi reŝarĝajn generaciojn, kaj [`ShutdownFlag`] por registri ĉesigajn signalojn.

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

/// Tempa limo por la enketanta fado atendi reŝarĝan signalon.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Ambaŭ flagoj estas dividita atomia stato; laborfadoj povas uzi sendependajn kursorojn por enketi reŝarĝajn generaciojn, kaj la ekzekutero plu tenas
  // la aŭskultan prenilon; antaŭ la fada lanĉo legi la komencan generacion por eviti perdi la unuan reŝarĝon se fado komencas malfrue.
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

  // Unu kontrola prenilo samtempe traktas du signaltipojn: je reŝarĝo daŭri, je ĉesigo eliri.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // La signala registaro sinkrone kompletas antaŭ la unua await; signaloj atingintaj tuj post la reveno estas ordigitaj de la fono kaj ne perdiĝas.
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

  // Enmeti signalojn unu post la alia kaj movi la ekzekuteran inter la enmetoj, por ke ĉiu livero estu individue observata.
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

La demstro funkcias sur determinisma simulita fono kaj eldonas simile: `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` estas la generacio observita de la enketanta fado; la duan reŝarĝon oni vidas nur post pli longa atendo, do ĝi povas esti `Some(1)` aŭ `Some(2)`.

## Interfaco

### Daŭra signal-fluo

`Signal<D>` provizas `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` kaj `close`.

- `open` strikte verifikas ke la aro ne estas vaka kaj ke ĉiuj signaloj estas subtenataj de la aktuala fono, alie ĝi revenas `SignalError::EmptySet` aŭ `SignalError::Unsupported` respektive.
- `open_supported` kalkulas la intersekcon inter la petita aro kaj la fona kapableco; se la intersekco estas vaka, ĝi revenas `SignalError::Unsupported`. `shutdown` korespondas al `SignalSet::TERM`, `shutdown_all` al `SignalSet::SHUTDOWN`, kaj `reload` al `SignalSet::RELOAD`.

### Unufoja asinkrona atendo

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` kaj `reload` armias la prenilon dum unuopa `await` kaj eldonas ĝin je reveno aŭ nuligo. `wait_any` strikte verifikas la enmetan arojn, dum la ceteraj praktikaj funkcioj aŭtomate filtradas al la subtenata subaro de la aktuala platformo.

### Unuigita serva kontrol-fluo

`Control<D>` kombinas reŝarĝan aro kaj ĉesigan aro en sama aŭskulta prenilo.

- `open` uzas la implicitan kombinaĵon: `SignalSet::SHUTDOWN` por ĉesigo, `SignalSet::RELOAD` por reŝarĝo.
- `with_set` akceptas du proprajn arojn; se la uniono estas vaka, ĝi revenas `SignalError::EmptySet`, kaj se la fono ne subtenas iun, ĝi revenas `SignalError::Unsupported`.
- `set` revenas la reale armigitan signalan aro.
- `recv` atendas la sekvantan eventon kaj revenas `ControlEvent::Reload` aŭ `ControlEvent::Shutdown(SignalKind)`. Kiam aroj havas intersekcon, tiu signalo traktiĝas kiel `Reload`; do propraj aroj devus resti nesimetrikaj, alie ĉesigaj signaloj malaltigus al reŝarĝo.
- Samprenilo samtempe devus havi nur unu `recv` en-vojo; la mova kontrakto registras nur unu vekaĵon por ĉiu prenilo.
- `close` eldonas la aŭskultan prenilon.

### Inter-fada ĉesigo kaj reŝarĝa flagoj

`ShutdownFlag` provizas `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, kaj la al la aktuala ekzekutero ligitajn `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all`.

`ReloadFlag` estas monotona generacia kontilo kaj provizas `new`, `epoch`, `trigger`, `changed`, `watch` kaj `watch_set`. `changed(&mut seen)` ĝisdatigas la kursoron kaj revenas `true` kiam la generacio kreskas; pluraj fadoj kiuj ĉiu havas kursoron povas sendepende observi la saman reŝarĝon, multoblaj reŝarĝoj inter du enketadoj kunfandiĝas al unu observo, sed la generacia valoro ne perdiĝas.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` kaj `watch_control_with` revenas `SignalWatch`. `watch_control_with` kallbackas laŭ `ControlEvent`, ekvivalente al sinkrone malfermi `Control` kaj poste forvardi eventon post evento. `SignalWatch` apartigas la taskon kaj tenas la aŭskulton validan je detruiĝo; oni ankaŭ povas voki `cancel`, `abort` aŭ `is_finished` por aktive malarmii kaj demandi la staton.

### Eraroj

`SignalError` distingas kvar statojn: `Io` travide transdonas subajn sistemajn erarojn, `EmptySet` indikas vakan signalan aro, `Unsupported` indikas ke la fono ne subtenas la petitan signalon, kaj `NoRuntime` indikas ke la nuna fado ne eniris la `hio_exec`-ekzekutan kontekston; ĝi ankaŭ implementas `From<SignalError> for io::Error`.

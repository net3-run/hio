[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Knjižnica za krosplatformno poslušanje procesnih signalov, vroče ponovno nalaganje in elegantni izklop v hio.

Spodnje ravni različnih operacijskih sistemov prek `hio_trait::SignalDriver` ponujajo združeno pogodbo signalov. Nad tem `hio_signal` skriva platforne razlike in omogoča trajni tok več signalov, enkratno asinhrono čakanje, združeno tokovito `Control` za upravljanje storitve, zastavice za ponovno nalaganje in izklop brez blokade med nitmi ter sinhrono oboroženo povratno nadzorovanje.

Ponovno nalaganje in izklop na ravni pogodbe predstavljata dve medsebojno izključni množici signalov: na Unixu se za ponovno nalaganje uporablja `SIGHUP`, na Windowsu pa za izklop dogodek zapiranja konzole. Demon zato ne bo napačno razumel zapiranja okna kot vročega ponovnega nalaganja niti prekinila kot izklopa.

Klic `watch_with`, `ShutdownFlag::watch` ali `ReloadFlag::watch` pred vračanjem sinhrono dokonča registracijo obdelovalcev signalov operacijskega sistema. Signal, ki prispe takoj po vračanju, ga bo zadnji konec razvrstil v vrsto ročaja in ne bo izgubljen v oknu pred prvim razporejanjem asinhronih nalog.

## Ključne oblikovne točke

- Brez pogojnega prevajanja po platformi: paket ne vsebuje `#[cfg]`, vse je enotno napisano za `SignalDriver` in `SignalSet`.
- Nenehno čakanje ne izgublja signalov: `Signal` v celotnem življenjskem ciklu neprekinjeno zadrži naročene signale; dogodki, ki pridejo med dvema klicema `recv`, se takoj vrnejo pri naslednjem čakanju.
- Združena tokovita: `Control` z enim samim klicom `recv` hkrati prejme signale za ponovno nalaganje in izklop ter jih po vrsti signala razčleni v `ControlEvent`; če isti signal pade v obe množici, se obravnava kot ponovno nalaganje.
- Mednitno klicanje brez blokade: `ShutdownFlag` z eno-bajtnim atomskim stanjem zabeleži, ali je izklop in specifičen `SignalKind`; `ReloadFlag` z monotono naraščajočo generacijo omogoča, da več niti vsaka vzdržuje svoj kazalnik za preverjanje ponovnega nalaganja.
- Sinhrono oboroževanje proti tekmi: odpiranje nadzora na zadnjem koncu se zgodi pred odvzorovanjem naloge; če trenutna nit ne poganja izvajalca `hio_exec`, se ročaj takoj sprosti in vrne `SignalError::NoRuntime`.

## Razporeditev datotek

| Datoteka            | Vsebina                                                                             |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Pregled paketa in izvoz javnih simbolov.                                            |
| `src/error.rs`      | Definicija napake `SignalError` in pretvorba v `io::Error`.                         |
| `src/signal.rs`     | Trajni tok signalov `Signal`, enkratno asinhrono čakanje in združena tokovita `Control`. |
| `src/flag.rs`       | Zastavica za izklop `ShutdownFlag`, generacija ponovnega nalaganja `ReloadFlag`, varovnik naloge `SignalWatch` in povratni nadzor. |
| `examples/watch.rs` | Demonstracija združene tokovite, klicanja generacij ponovnega nalaganja in zastavice za izklop na simuliranem zadnjem koncu. |

## Uporaba in vmesnik

```rust
//! Poganja združeno tokovito storitve na determinističnem simuliranem zadnjem koncu: z ročajem [`Control`] razpoli dogodke za ponovno nalaganje in izklop,
//! z [`ReloadFlag`] sledi generacijam ponovnega nalaganja med niti, z [`ShutdownFlag`] zabeleži signale za izklop.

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

/// Časovna omejitev za čakanje kličoče niti na signale za ponovno nalaganje.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Obe zastavici sta skupno atomsko stanje, delavne niti lahko z neodvisnimi kazalniki kličeta generacije
  // ponovnega nalaganja, izvajalec pa nadaljuje z ročaji za poslušanje; pred zagonom niti preberite začetno generacijo, da pri poznem zagonu ne spregledate prvega ponovnega nalaganja.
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

  // En sam nadzorni ročaj hkrati obravnava dve vrsti signalov: ob signalu za ponovno nalaganje nadaljuje delovanje, ob signalu za izklop pa konča.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Registracija signalov se sinhrono dokonča pred prvim await; signali, ki prispejo takoj po vračanju, jih bo zadnji konec razvrstil v vrsto in ne bodo izgubljeni.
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

  // Signal za signalom vbrizgujte in med dvema vbrizgama poganjajte izvajalca, da vsak posredovanje posebej opazujete.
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

Demonstracija se poganja na determinističnem simuliranem zadnjem koncu, izpis pa ima obliko `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` je generacija, ki jo opazi kličoča nit; ker se druga generacija ponovnega nalaganja opazi šele po daljšem čakanju, je lahko `Some(1)` ali `Some(2)`.

## Vmesnik

### Trajni tok signalov

`Signal<D>` omogoča `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` in `close`.

- `open` strogo preveri, da množica ni prazna in da so vsi signali podprti s trenutnim zadnjim koncem; sicer vrne oziroma `SignalError::EmptySet` ali `SignalError::Unsupported`.
- `open_supported` izračuna presek zahtevane množice in zmožnosti zadnjega konca; če je presek prazen, vrne `SignalError::Unsupported`; `shutdown` ustreza `SignalSet::TERM`, `shutdown_all` ustreza `SignalSet::SHUTDOWN`, `reload` pa ustreza `SignalSet::RELOAD`.

### Enkratno asinhrono čakanje

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` in `reload` med enim samim `await` oborožijo ročaj ter ga sprostijo ob vračanju ali preklicu. `wait_any` strogo preveri vhodno množico, ostale pomožne funkcije pa samodejno filtrirajo na podprto podskupino za trenutno platformo.

### Združena tokovita storitve

`Control<D>` združi eno množico za ponovno nalaganje in eno množico za izklop v isti nadzorni ročaj.

- `open` uporabi privzeto kombinacijo: `SignalSet::SHUTDOWN` za izklop, `SignalSet::RELOAD` za ponovno nalaganje.
- `with_set` sprejme dve uporabniško določeni množici; če je unija prazna, vrne `SignalError::EmptySet`, če pa zadnji konec ne podpira nobenega, vrne `SignalError::Unsupported`.
- `set` vrne dejansko oboroženo množico signalov.
- `recv` čaka na naslednji dogodek in vrne `ControlEvent::Reload` ali `ControlEvent::Shutdown(SignalKind)`. Če množici imata presek, se signal obravnava kot `Reload`; zato naj uporabniške množice ostajata medsebojno izključni, sicer se signal za izklop zniža na ponovno nalaganje.
- Isti ročaj naj ima hkrati le en `recv` v teku, saj pogonska pogodba za vsak ročaj registrira le en prebudnik.
- `close` sprosti nadzorni ročaj.

### Mednitne zastavice za izklop in ponovno nalaganje

`ShutdownFlag` omogoča `new`, `hit`, `kind`, `set`, `set_kind`, `reset` ter povezane z trenutnim izvajalcem `watch`, `watch_ctrl_c`, `watch_shutdown` in `watch_shutdown_all`.

`ReloadFlag` je monoton številec generacij in omogoča `new`, `epoch`, `trigger`, `changed`, `watch` in `watch_set`. `changed(&mut seen)` ob napredovanju generacije posodobi kazalnik in vrne `true`; več niti, ki vsaka drži svoj kazalnik, lahko neodvisno opazujejo istega ponovnega nalaganja, večkratno ponovno nalaganje med dvema klicanjima se združi v eno opazovanje, vrednost generacije pa se ne izgubi.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` in `watch_control_with` vrnejo `SignalWatch`. `watch_control_with` povzroči povratni klic po `ControlEvent`, kar je ekvivalentno sinhronemu odpiranju `Control` in napredujočem posredovanju dogodkov. Ob uničenju `SignalWatch` se naloga loči in nadzor ostane aktiven; preklopi so na voljo tudi prek `cancel`, `abort` ali `is_finished` za aktivno razorožitev in poizvedbo o stanju.

### Napake

`SignalError` loči štiri vrste stanja: `Io` prosojno napreduje spodnje sistemske napake, `EmptySet` označuje prazno množico signalov, `Unsupported` označuje, da zadnji konec ne podpira zahtevanih signalov, `NoRuntime` pa označuje, da trenutna nit ni v izvajalskem kontekstu `hio_exec`; implementirano je tudi `From<SignalError> for io::Error`.

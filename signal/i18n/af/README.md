[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

hio se platform-onafhanklike prosessignaal-waak, hot-reload en grasieuse afsluitingsbibliotek.

Verskillende onderliggende besturingstelsels bied via `hio_trait::SignalDriver` 'n geunifiseerde signaal-kontrakt. Daardeur verskaf `hio_signal` beskerming teen platformverskille en bied permanente multi-signaalistroom, eenmalige asinkrone wag, geunifiseerde dienstekontrolevloei `Control`, kruis-draad vragtevrye herlaai- en afsluitingsvlagte, sowel as sinkroon geaktiveerde terugroep-ontvangers.

Herlaai en afsluiting is op kontrakvlak twee mekaar uitsluitende signaalmengtes: Unix gebruik `SIGHUP` vir herlaai, Windows gebruik 'n konsol-sluitemeeste vir afsluiting. Daemons mis daardeur nie 'n sluitvenster as hot-reload nie, en nie 'n ontkoppel as afsluiting nie.

'n Oor `watch_with`, `ShutdownFlag::watch` of `ReloadFlag::watch` word die besturingstelsel se signaalverwerker-registrasie sinkroon voltooi voordat teruggegaan word. 'n Signaal wat onmiddellik na die terugkeer aankom, word deur die agterkant in die handvatkoe geplaas en verloor nie in die venster voor die asinkrone taak se eerste skedulering nie.

## Ontwerppunte

- Nul platform-voorwaardelike kompilasie: geen `#[cfg]` in die pakket nie, gelykmatig geskryf vir `SignalDriver` en `SignalSet`.
- Aanhoudende wag sonder signaalverlies: `Signal` latches aangekondigde signale deur sy lewensduur; gebeure wat tussen twee `recv`-oproepe aankom, word onmiddellik by die volgende wag teruggegee.
- Geunifiseerde kontrolevloei: `Control` ontvang herlaai- en afsluitingssignale met 'n enkele `recv` en ontbind dit na `ControlEvent` volgens signaalkategorie; wanneer dieselfde signaal in beide mengtes val, word dit as herlaai hanteer.
- Kruis-draad vragtevrye polling: `ShutdownFlag` gebruik 'n enkel-byt atoomstatus om afsluiting en die spesifieke `SignalKind` te registreer; `ReloadFlag` gebruik monotoon toenemende epokse sodat verskeie draade elkeen 'n kursor onderhou om herlaai te poll.
- Sinkroon geaktiveer teen rasis: die agterkant-luister word voor taakafleiding geopen; as die huidige draad nie die `hio_exec`-uitvoerder uitvoer nie, word die handvat onmiddellik vrygestel en `SignalError::NoRuntime` teruggegee.

## Lêsoplegsing

| Lês                | Inhoud                                                                              |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Pakkvlak-opsomming en publieke simbooleksport.                                      |
| `src/error.rs`      | `SignalError`-foutedefinisie en `io::Error`-konversie.                             |
| `src/signal.rs`     | Permanente signaalistroom `Signal`, eenmalige asinkrone wag en geunifiseerde kontrolevloei `Control`. |
| `src/flag.rs`       | Afsluitingsvlag `ShutdownFlag`, herlaaiepoke `ReloadFlag`, taakwagter `SignalWatch` en terugroep-ontvanger. |
| `examples/watch.rs` | 'n Demoeskorting van geunifiseerde kontrolevloei, herlaaiepoke-polling en afsluitingsvlagte op 'n gesimuleerde agterkant. |

## Gebruik en koppelvlak

```rust
//! Loop 'n geunifiseerde dienstekontrolevloei op 'n deterministiese gesimuleerde agterkant: versprei herlaai- en afsluitinggebeure met 'n enkele [`Control`]-handvat,
//! bespore kruis-draad herlaaiepoke met [`ReloadFlag`], registreer afsluitingssignale met [`ShutdownFlag`].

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

/// Tiedop vir die polling-draad se wag op 'n herlaaibeskikking.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Beide vlagte is gedeelde atoomstatus; werksdraade kan onafhanklike kursore gebruik om herlaaiepoke te poll,
  // terwyl die uitvoerder die luisterhandvat hou; lees die eerste epok voor die draad begin om die eerste herlaai nie te mis nie.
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

  //'n Enkele kontrolevloei-handvat hanteer twee tipes signale gelyktydig: herlaai word aanhou, afsluiting stop.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Signaalregistrasie word sinkroon voltooi voor die eerste `await`; onmiddellik na terugkeer aankomende signale word deur die agterkant gekoes en nie verloor nie.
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

  // Signale een vir een invoer en tussen invoerings die uitvoerder dryf, sodat elke lewering individueel waargeneem word.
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

Die demoeskorting word op 'n deterministiese gesimuleerde agterkant uitgevoer, met uitgang soos `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` is die epok wat die polling-draad waargeneem het; langer wag sal die tweede herlaai wys, dus kan dit `Some(1)` of `Some(2)` wees.

## Koppelvlak

### Permanente signaalistroom

`Signal<D>` bied `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` en `close`.

- `open` valideer streng dat die mengte nie leeg is en dat alle signale deur die huidige agterkant ondersteun word; anders word onderskeidelik `SignalError::EmptySet` of `SignalError::Unsupported` teruggegee.
- `open_supported` bereken die oorsnee tussen die versoeke mengte en die agterkant se vermoë; as die oorsnee leeg is, word `SignalError::Unsupported` teruggegee. `shutdown` kom oor `SignalSet::TERM`, `shutdown_all` kom oor `SignalSet::SHUTDOWN`, `reload` kom oor `SignalSet::RELOAD`.

### Eenmalige asinkrone wag

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` en `reload` aktiveer die handvat gedurende 'n enkele `await` en stel dit by terugkeer of kansellering vry. `wait_any` valideer streng die ingaande mengte; die res van die makliker funksies filter outomaties na die op-platform-ondersteunde deel.

### Geunifiseerde dienstekontrolevloei

`Control<D>` kombineer 'n herlaaimengte en 'n afsluitingsmengte in dieselfde luisterhandvat.

- `open` gebruik die verstek-kombinasie: `SignalSet::SHUTDOWN` vir afsluiting, `SignalSet::RELOAD` vir herlaai.
- `with_set` aanvaar twee selfgekleurde mengtes; as die vereniging leeg is, word `SignalError::EmptySet` teruggegee, en as die agterkant geen ondersteun nie, `SignalError::Unsupported`.
- `set` gee die werklik geaktiveerde signaalmengte terug.
- `recv` wag vir die volgende gebeurtenis en gee `ControlEvent::Reload` of `ControlEvent::Shutdown(SignalKind)` terug. As die mengtes 'n oorsnee het, word daardie signaal as `Reload` hanteer; selfgekleurde mengtes behoort dus nie oorsnee te hê nie, anders word afsluitingssignale gedempe na herlaai.
- Slegs een `recv` op een handvat gelyktydig; die kontrak dreg per handvat net een wekker.
- `close` stel die luisterhandvat vry.

### Kruis-draad afsluiting- en herlaaivlagte

`ShutdownFlag` bied `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, sowel as `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` gekoppel aan die huidige uitvoerder.

`ReloadFlag` is 'n monotoon toenemende epokteller, bied `new`, `epoch`, `trigger`, `changed`, `watch` en `watch_set`. `changed(&mut seen)` werk die kursor by epok-vordering by en gee `true` terug; verskeie draade hou elkeen 'n kursor om onafhanklik dieselfde herlaai te waarnem, en meerderige herlaai tussen twee polling-gebeure word saamgevoeg tot een waarneming, maar die epokwaarde word nie verloor nie.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` en `watch_control_with` gee `SignalWatch` terug. `watch_control_with` roep die terugroep na `ControlEvent`, ekwivalent aan sinkroon `Control` oopmaak en per-gebeure deurvoer. `SignalWatch` skei die taak by afkapping en behou die luister aktief; `cancel`, `abort` of `is_finished` kan ook gebruik word vir aktiewe ontmanteling en statuskwessing.

### Foute

`SignalError` onderskei vier toestande: `Io` spoor deurspoel lae stelselfoute, `EmptySet` dui op 'n leë signaalmengte, `Unsupported` dui op agterkant-ondersteuning van die versoeke signale, `NoRuntime` dui op die huidige draad is nie in `hio_exec`-uitvoerkonteks nie; en implementeer `From<SignalError> for io::Error`.

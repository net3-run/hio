[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

hio multiplatformu processu signālu uztveršanas, karās atjaunošanas un maigas apturēšanas bibliotēka.

Apakšslānī dažādas operātsistēmas caur `hio_trait::SignalDriver` sniedz vienotu signālu līgumu. Uz tā `hio_signal` slēpj platformu atšķirības un piedāvā noturīgas daudzu signālu plūsmas, vienkārtēju asinhrono gaidīšanu, vienotu pakalpojuma vadības plūsmu `Control`, starpdiegu bezbloķēšanas karās atjaunošanas un apturēšanas zīmītes, kā arī sinhroni aktivizētu atpakaļsauces monitorēšanu.

Līguma slānī karā atjaunošana un apturēšana ir vienkārši divas savstarpēji izslēdjošas signālu kolās: Unix izmanto `SIGHUP` karai atjaunošanai, Windows izmanto konsoles slēgšanas notikumu apturēšanai. Tāpēc vārgs process nesāk kļūdaini interpretēt loga slēgšanu par karu atjaunošanu, arī pārraušanu par apturēšanu.

Izsaukot `watch_with`, `ShutdownFlag::watch` vai `ReloadFlag::watch`, operātsistēmas signālu apstrādātāja reģistrācija tiek sinhroni pabeigta pirms atgriešanas. Ja signāls sasniedz tūlīt pēc atgriešanas, aizmugurējais slānis to ierindo roktura rindā, un tas netiek zaudēts loga periodā pirms asinhrona uzdevuma pirmo plānošanu.

## Dizaina galvenie punkti

- Nulle platformu nosacītās kompilācijas: pakā nav `#[cfg]`, kods ir vienoti rakstīts pret `SignalDriver` un `SignalSet`.
- Nepārtraukta gaidīšana bez signālu zudumiem: `Signal` savā dzīves ciklā pastāvīgi notur abonētos signālus; notikumi, kas ienāk starp divām `recv` saucieniem, tūlīt atgriežas nākamajā gaidīšanas reizē.
- Vienota vadības plūsma: `Control` ar vienu `recv` vienlaikus saņem karās atjaunošanas un apturēšanas signālus, izvērtējot tos pēc signāla kategorijas kā `ControlEvent`; ja viens signāls ietilpst abās kolās, to apstrādā kā karu atjaunošanu.
- Starpdielu bezbloķēšanas apkate: `ShutdownFlag` ar vienas ieraksta atomāru stāvokli reģistrē, vai ir notikusi apturēšana un konkrētais `SignalKind`; `ReloadFlag` izmanto monotonu paaudžu skaitītāju, lai vairākas diegi katrs uzturētu kursoru karās atjaunošanas pārbaudei.
- Sinhrona aktivizēšana pret sacensībām: aizmugurējā monitora atvēršana notiek pirms uzdevuma izveides; ja pašreizējā diegā nav darbojošs `hio_exec` izpildītājs, rokturis tiek tūlīt atbrīvots un atgriezts `SignalError::NoRuntime`.

## Failu izkārtojums

| Fails               | Saturs                                                                              |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Pakas līmeņa kopsavilkums un publisko simbolu eksports.                            |
| `src/error.rs`      | `SignalError` kļūdu definīcija un `io::Error` pārvēršana.                          |
| `src/signal.rs`     | Noturīga signālu plūsma `Signal`, vienkārta asinhrona gaidīšana un vienota vadības plūsma `Control`. |
| `src/flag.rs`       | Apturēšanas zīmītis `ShutdownFlag`, karās atjaunošanas paaudze `ReloadFlag`, uzdevuma sargs `SignalWatch` un atpakaļsauces monitorēšana. |
| `examples/watch.rs` | Demonstrācija par vienotas vadības plūsmas, karās atjaunošanas paaudžu apskates un apturēšanas zīmīša darbināšanu uz simulācijas aizmugures. |

## Lietošana un interfeiss

```rust
//! Vienota pakalpojuma vadības plūsmas darbināšana uz deterministiska simulācijas aizmugures: ar vienu [`Control`] rokturi izplatīt karās atjaunošanas un apturēšanas notikumus,
//! ar [`ReloadFlag`] starpdiegu karās atjaunošanas paaudžu sekos, ar [`ShutdownFlag`] apturēšanas signālu reģistrēšanu.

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

/// Apkates diega karās atjaunošanas signāla gaidīšanas laika limits.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Abi zīmītes ir kopīgs atomārs stāvoklis; darba diegi var izmantot neatkarīgus kursorus karās atjaunošanas paaudžu apskatei, izpildītājs turpina turēt
  // monitora rokturi; pirms diega palaišanas saskaties sākotnējo paaudzes vērtību, lai izvairītos no pirmās karās atjaunošanas nemanīšanas, ja diegs tiek palists vēlāk.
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

  // Viens vadības rokturis vienlaikus apstrādā divu veidu signālus: saņemot karu atjaunošanu turpina darboties, saņemot apturēšanu iziet.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Signālu reģistrācija tiek sinhroni pabeigta pirms pirmā `await`; signāli, kas sasniedz tūlīt pēc atgriešanas, tiek aizmugurē rindojam un netiek zaudēti.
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

  // Signālus ievieto pa vienam un starp divām ievietojumiem dzen izpildītāju, nodrošinot, ka katru piegādi novēro atsevišķi.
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

Demonstrācija darbojas uz deterministiska simulācijas aizmugures, izvadītā sākumā `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` ir apskates diega novērotā paaudzes vērtība; ilgāka gaidīšana parādīs otro karu atjaunošanu, tāpēc var būt `Some(1)` vai `Some(2)`.

## Interfeiss

### Noturīga signālu plūsma

`Signal<D>` piedāvā `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` un `close`.

- `open` stingri pārbauda, ka kopa nav tukša un visi signāli tiek atbalstīti pašreizējā aizmugurē, citādi atbilstoši atgriež `SignalError::EmptySet` vai `SignalError::Unsupported`.
- `open_supported` aprēķina pieprasītās kopas un aizmugures spēju krustošanos; ja krustošanās ir tukša, atgriež `SignalError::Unsupported`; `shutdown` atbilst `SignalSet::TERM`, `shutdown_all` atbilst `SignalSet::SHUTDOWN`, `reload` atbilst `SignalSet::RELOAD`.

### Vienkārtēja asinhronā gaidīšana

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` un `reload` viena `await` laikā aktivizē rokturi un atbrīvo to atgriežoties vai atceļot. `wait_any` stingri pārbauda ievadkolu, pārējie ērtības funkcionāli automātiski filtrē uz pašreizējās platformas atbalstīto apakškolu.

### Vienota pakalpojuma vadības plūsma

`Control<D>` apvieno vienu karās atjaunošanas kolu un vienu apturēšanas kolu vienā monitora rokturī.

- `open` izmanto noklusējuma kombināciju: `SignalSet::SHUTDOWN` apturēšanai, `SignalSet::RELOAD` karai atjaunošanai.
- `with_set` pieņem divas pielāgotas kolās; ja apvienotā kopa ir tukša, atgriež `SignalError::EmptySet`, ja aizmugure neatbalsta nevienu, atgriež `SignalError::Unsupported`.
- `set` atgriež faktiski aktivizēto signālu kolu.
- `recv` gaida nākamo notikumu un atgriež `ControlEvent::Reload` vai `ControlEvent::Shutdown(SignalKind)`. Ja kolām ir kopīga daļa, šis signāls tiek apstrādāts kā `Reload`; tāpēc pielāgotajām kolām jābūt savstarpēji izslēdjošām, citādi apturēšanas signāls tiks pazemots par karu atjaunošanu.
- Vienam rokturim vienlaikus jābūt tikai vienam `recv` ceļā; vadības līgums katrai rokturim reģistrē tikai vienu modinātāju.
- `close` atbrīvo monitora rokturi.

### Starpdiegu apturēšanas un karās atjaunošanas zīmītes

`ShutdownFlag` piedāvā `new`, `hit`, `kind`, `set`, `set_kind`, `reset`, kā arī ar pašreizējo izpildītāju saistītus `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all`.

`ReloadFlag` ir monotons paaudžu skaitītājs, kas piedāvā `new`, `epoch`, `trigger`, `changed`, `watch` un `watch_set`. `changed(&mut seen)` pārietot paaudzi, atjauno kursoru un atgriež `true`; vairākas diegi, katrs ar savu kursoru, var neatkarīgi novērot to pašu karu atjaunošanu, savukārt starp divām apskatēm ienākušās vairākas karas atjaunošanas tiek apvienotas vienā novērojumā, bet paaudzes vērtība netiek zaudēta.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` un `watch_control_with` atgriež `SignalWatch`. `watch_control_with` izsauc atpakaļsauces pēc `ControlEvent`, kas ir ekvivalenti sinhronam `Control` atvēršanai un notikumu pa vienam pārsūtīšanai. `SignalWatch` destrukcijā atdala uzdevumu un saglabā monitorēšanu derīgu; var izsaukt `cancel`, `abort` vai `is_finished`, lai aktīvi noņemtu monitorēšanu vai vaicātu par stāvokli.

### Kļūdas

`SignalError` izšķir četras stāvokļu kategorijas: `Io` caurlaidīgi pārsūta apakšslāņa sistēmas kļūdas, `EmptySet` apzīmē tukšu signālu kolu, `Unsupported` apzīmē, ka aizmugure neatbalsta pieprasītos signālus, `NoRuntime` apzīmē, ka pašreizējais diegs nav iekļuvis `hio_exec` izpildes kontekstā, un tiek īstenots `From<SignalError> for io::Error`.

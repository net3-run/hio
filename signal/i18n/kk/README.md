[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

hio платформалар арасындағы процесс сигналдарын бақылау, ыстық қайта жүктеу мен жұмыссыз тоқтау кітапханасы.

Төменгі деңгейде әртүрлі ОС `hio_trait::SignalDriver` арқылы сыртқа бірыңғай сигнал келісімін ұсынады. Оның үстіне `hio_signal` платформалар арасындағы айырмашылықтарды жасырып, тұрақты көп сигнал ағынын, бір реттік асинхрон күтуді, бірыңғай қызмет бақылау ағынын `Control`, тізбектер арасындағы қалтасыз қайта жүктеу мен тоқтау белгілерін және синхронды қаруланған кері байланыс бақылауын ұсынады.

Қайта жүктеу мен тоқтау келісім деңгейінде екі өзара қайшы сигнал жиыны: Unix `SIGHUP` арқылы қайта жүктеуді, Windows консоль жабу оқиғасын тоқтау ретінде пайдаланады. Дәл осылай демондар жаю терезесін ыстық қайта жүктеу деп қате анықтамайды, ілмек үзілуді де тоқтау деп қате анықтамайды.

`watch_with`, `ShutdownFlag::watch` немесе `ReloadFlag::watch` шақырған кезде ОС сигнал өңдегішінің тіркелуі қайтарудан бұрын синхронды түрде аяқталады. Сигнал қайтарудан кейін бірден жетсе, ол да артқы жағы арқылы сөйлеу сәуіне кезекке қойылып, асинхрон тапсырманың бірінші жоспарлануы алдындағы терезеде жоғалмайды.

## Жобалау негіздері

- Платформаға тәуелді жинақтау нөл: пакетте `#[cfg]` жоқ, бірдей түрде `SignalDriver` және `SignalSet` бағытымен жазылған.
- Үздіксіз күтуде сигнал жоғалмайды: `Signal` өмірлік циклда жазылған сигналдарды үздіксіз сақтайды, екі `recv` арасында келген оқиғалар келесі күтуде бірден қайтарылады.
- Бірыңғай бақылау ағыны: `Control` бір `recv` арқылы қайта жүктеу мен тоқтау сигналдарын бір мезгілде қабылдайды, сигнал түрі бойынша `ControlEvent` ретінде талданады; бір сигнал екі жиынға да түссе, қайта жүктеу ретінде өңделеді.
- Тізбектер арасында қалтасыз сұрыптау: `ShutdownFlag` бір байттық атомдық күймен тоқтау фактісі мен нақты `SignalKind`-ті жазып, `ReloadFlag` монотон арта отан ұрпақтарын пайдаланып, бірнеше тізбектер тәуелсіз жедел белгіні қайта жүктеуді тексеру үшін сақтайды.
- Синхронды қарулану арқылы жарыстық жағдайлардан қорғау: артқы жағындағы бақылау тапсырманы тудыруға дейін ашылады; егер ағымдағы тізбекте `hio_exec` іске қосқыш іспеп тұрмаса, сөйлеу бірден босатылып, `SignalError::NoRuntime` қайтарылады.

## Файлдар құрылымы

| Файл                | Мазмұны                                                                             |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Пакет деңгейіндегі қорытынды және ашық символдарды экспорттау.                       |
| `src/error.rs`      | `SignalError` қатесін анықтау және `io::Error`-ге айналдыру.                        |
| `src/signal.rs`     | Тұрақты сигнал ағыны `Signal`, бір реттік асинхрон күту және бірыңғай бақылау ағыны `Control`. |
| `src/flag.rs`       | Тоқтау белгісі `ShutdownFlag`, қайта жүктеу ұрпағы `ReloadFlag`, тапсырма орайы `SignalWatch` және кері байланыс бақылауы. |
| `examples/watch.rs` | Симуляциялық артқы жақта бірыңғай бақылау ағынын, қайта жүктеу ұрпағын сұрыптау мен тоқтау белгісін іске қосу демо. |

## Қолдану және интерфейс

```rust
// ! Анықталған симуляциялық артқы жақта бірыңғай қызмет бақылау ағынын іске қосу: бір [`Control`] сөйлеу арқылы қайта жүктеу мен тоқтау оқиғаларын бөлу,
// ! [`ReloadFlag`] арқылы тізбектер арасында қайта жүктеу ұрпағын бақылау, [`ShutdownFlag`] арқылы тоқтау сигналдарын жазу.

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

/// Сұрыптау тізбегінің қайта жүктеу сигналын күту уақытының шекті мөлшері.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Екі белгі де ортақ атомдық күй, жұмыс тізбегі тәуелсіз жедел белгі арқылы қайта жүктеу ұрпағын сұрыптауы мүмкін, іске қосқыш әлі де
  // бақылау сөйлеуін ұстайды; тізбекті іске қосар алдында бастапқы ұрпақты оқу, тізбек кеш іске қосылғанда бірінші қайта жүктеуді жібермеу үшін.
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

  // Бір бақылау сөйлеуі екі түрлі сигналды бір мезгілде өңдейді: қайта жүктеу келсе жалғастырады, тоқтау келсе шығады.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Сигналдар тіркелуі алғашқы await-тан бұрын синхронды түрде аяқталады, қайтарудан кейін бірден келген сигналдар артқы жағы арқылы кезекке қойылып жоғалмайды.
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

  // Сигналдарды біреуін біреуді енгізіп, екі енгізу арасында іске қосқышты айналдырады, әр жеткізуді жеке бақылау үшін.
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

Демо анықталған симуляциялық артқы жақта іске қосылады, шығу нәтижесі `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)` түрінде болады. `polled` — сұрыптау тізбегі байқаған ұрпақ, ұзағырақ күтсе екінші қайта жүктеуді көреді, сондықтан `Some(1)` немесе `Some(2)` болуы мүмкін.

## Интерфейс

### Тұрақты сигнал ағыны

`Signal<D>` `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` және `close` ұсынады.

- `open` жиынның бос емес екенін және барлық сигналдар ағымдағы артқы жақпен қолдаулатындығын қатаң тексереді, соның орнына `SignalError::EmptySet` немесе `SignalError::Unsupported` қайтарады.
- `open_supported` сұраныс жиыны мен артқы жақ мүмкіндіктерін қиылыстырады, қиылыс бос болса `SignalError::Unsupported` қайтарады; `shutdown` → `SignalSet::TERM`, `shutdown_all` → `SignalSet::SHUTDOWN`, `reload` → `SignalSet::RELOAD`.

### Бір реттік асинхрон күту

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` және `reload` бір `await` кезінде сөйлеуді қаруландырып, қайтару немесе тыйым салу кезінде босатады. `wait_any` кіріс жиынын қатаң тексереді, қалған ыңғайлы функциялар ағымдағы платформада қолдаулатын жиынтығын автоматты түрде бөліп шығарады.

### Бірыңғай қызмет бақылау ағыны

`Control<D>` қайта жүктеу жиыны мен тоқтау жиынын бір бақылау сөйлеуіне біріктіреді.

- `open` әдепкі комбинацияны пайдаланады: `SignalSet::SHUTDOWN` — тоқтау, `SignalSet::RELOAD` — қайта жүктеу.
- `with_set` қолданылушы екі жиынды қабылдайды; бірігу бос болса `SignalError::EmptySet` қайтарады, артқы жақ ешқайсысын қолдамауы мүмкін болса `SignalError::Unsupported` қайтарады.
- `set` нақты қаруланған сигнал жиынын қайтарады.
- `recv` келесі оқиғаны күтіп, `ControlEvent::Reload` немесе `ControlEvent::Shutdown(SignalKind)` қайтарады. Жиындарда қиылыс болса, ол сигнал `Reload` ретінде өңделеді, сондықтан қолданылушы жиындар өзара қиылыспайтын болуы керек, әйтпесе тоқтау сигналы қайта жүктеуге төмендетіледі.
- Бір сөйлеу бір мезгілде тек бір `recv`-ті жүрісте ұстауы керек, іске қосқыш келісімі әр сөйлеуге бір ғана оянытқыш тіркейді.
- `close` бақылау сөйлеуін босатады.

### Тізбектер арасындағы тоқтау мен қайта жүктеу белгілері

`ShutdownFlag` `new`, `hit`, `kind`, `set`, `set_kind`, `reset` және ағымдағы іске қосқышты байланыстыратын `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all` ұсынады.

`ReloadFlag` — монотон ұрпақ санаушы, `new`, `epoch`, `trigger`, `changed`, `watch` және `watch_set` ұсынады. `changed(&mut seen)` ұрпақ алға жылғанда жедел белгіні жаңартып `true` қайтарады; бірнеше тізбектер жедел белгіні өздері ұстап, бір қайта жүктеуді тәуелсіз бақылауы мүмкін, екі сұрыптау арасында келген бірнеше қайта жүктеу бір бақылауға біріктіріледі, бірақ ұрпақ мәні жоғалмайды.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` және `watch_control_with` `SignalWatch` қайтарады. `watch_control_with` `ControlEvent` бойынша кері байланыс қабылдайды, бұл синхронды түрде `Control` ашып, оқиғаларды біреу-біреу тәрбиелеуіне тең. `SignalWatch` құрылған кезде тапсырманы ажыратып, бақылауды белсенді ұстайды, `cancel`, `abort` немесе `is_finished` арқылы белсенді түрде қорғауды тартып алу және күйді сұрау да мүмкін.

### Қателер

`SignalError` төрт түрлі күйді бөледі: `Io` төменгі деңгей жүйесі қатесін мөлдір тәрбиелейді, `EmptySet` бос сигнал жиынын білдіреді, `Unsupported` артқы жақ сұралған сигналды қолдамауын білдіреді, `NoRuntime` ағымдағы тізбек `hio_exec` іске қосқыш контекстіне кірмегенін білдіреді және `From<SignalError> for io::Error` іске асырады.

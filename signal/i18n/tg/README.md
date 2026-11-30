[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_signal

Китобхонаи бисёрплатформаии hio барои назорати сигналҳои раванд, боркунии гарм ва хомӯшшавии назок.

Системаҳои амалиётии гуногун арқои `hio_trait::SignalDriver` шартномаи ягонаи сигналро ба берун таъмин мекунанд. Дар болои ин `hio_signal` фарқиятҳои платфаро пинҳон карда, ҷараёни даимии бисёрсигнал, интизори ғайриҳамзамони якмаротиба, ҷараёни идоракунандаи ягонаи хидмат `Control`, нишондиҳандаҳои бидуни қалъаи байниравандии боркунӣ ва хомӯшшавӣ ва назорати дӯшт-падаро ҳамзамони тайёршударо таъмин мекунад.

Дар сатҳи шартнома боркунӣ ва хомӯшшавӣ ду маҷмӯи сигнали мустасеҳ мебошанд: Unix аз `SIGHUP` барои боркунӣ истифода мебарад, Windows аз рӯйдоди пӯшидани консол барои хомӯшшавӣ. Аз ин рӯ раванди муҳофиз панели пӯшиданро ба таъмади боркунии гарм намешносад, на қатъро ба хомӯшшавӣ.

Даъи `watch_with`, `ShutdownFlag::watch` ё `ReloadFlag::watch` пеш аз баргашд қайдкардани ҳушоркунандаи сигнали операциониро ҳамзамон иҷро мекунад. Агар сигнал баъди баргашд фавран расад, ӯ аз ҷониби backend ба навори handle ворид карда мешавад ва дар даврони ҳоҷи пеш аз аввалин назмрасонии вазифаи ғайриҳамзамон гум намешавад.

## Нуктаҳои асосии тарроҳӣ

- Компилятши шартии платформа барт: дар дохили китобхона `#[cfg]` нест, ҳама чиз муттаҳидан барои `SignalDriver` ва `SignalSet` навишта шудааст.
- Интизори пайдарпай сигналро гум намекунад: `Signal` дар давоми даврони зиндагии худ сигнали обунашударо қуфл нигоҳ медорад; рӯйдодҳое, ки дар фосилаи ду `recv` расидаанд, дар интизори оянда фавран бармегарданд.
- Ҷараёни идоракунандаи ягона: `Control` бо як `recv` ҳам боркунӣ ва ҳам хомӯшшавиро қабул карда, рӯйдодҳоро ба ҳисоби намуди сигнал ба `ControlEvent` тафсира менамояд; агар як сигнал ҳамзамон дар ду маҷмӯъ ҷойгир бошад, он ҳамчун боркунӣ мутолиа карда мешавад.
- Пурҷӯи бидуни қалъаи байниравандӣ: `ShutdownFlag` бо ҳолати атомии якбайт хомӯшшавӣ ва `SignalKind`-и дақиқро сабт мекунад, `ReloadFlag` бо насл-и афзояндаи монотоникӣ имкон медиҳад, ки чанд раванд ҳар кадом курсори худро барои ситоиши боркунӣ нигоҳ доранд.
- Тайёри ҳамзамонӣ барои пешгирии ширекат: кушодани назорати backend пеш аз таҳияи вазифа иҷро мешавад; агар раванди ҷорӣ дар иҷрогари `hio_exec` набошад, handle фавран озод карда шуда `SignalError::NoRuntime` бармегардад.

## Тарҳи файлҳо

| Файл                | Мундариҷа                                                                            |
| ------------------- | ----------------------------------------------------------------------------------- |
| `src/lib.rs`        | Таърифи китобхона ва содиркунии рамзҳои кушода.                                     |
| `src/error.rs`      | Таърифи хатои `SignalError` ва табдил ба `io::Error`.                               |
| `src/signal.rs`     | Ҷараёни даимии сигнал `Signal`, интизори ғайриҳамзамони якмаротиба ва ҷараёни идоракунандаи ягона `Control`. |
| `src/flag.rs`       | Нишондиҳандаи хомӯшшавӣ `ShutdownFlag`, насл-и боркунӣ `ReloadFlag`, муҳофизоти вазифа `SignalWatch` ва дӯшт-падар. |
| `examples/watch.rs` | Намоиши ҷараёни идоракунанда, пурҷӯи насл-и боркунӣ ва нишондиҳандаи хомӯшшавӣ дар backend-и симуллятсионӣ. |

## Истифода ва интерфейс

```rust
//! Ҷараёни идоракунандаи ягонаи хидматро дар backend-и симуллятсионии муайян иҷро мекунад: бо як handle-и [`Control`] рӯйдодҳои боркунӣ ва хомӯшшавиро паҳн мекунад,
//! бо [`ReloadFlag`] насл-и боркуниро байниравандӣ таҳиёр менамояд, бо [`ShutdownFlag`] сигнали хомӯшшавиро сабт мекунад.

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

/// Маҳдуди вақт барои интизории сигнали боркунӣ дар раванди пурҷӯ.
const POLL_TIMEOUT: Duration = Duration::from_secs(5);

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  let reload = ReloadFlag::new();
  let shutdown = ShutdownFlag::new();

  // Ҳарду нишондиҳанда ҳолати атомии иштирокӣ мебошанд; раванди корӣ метавонад бо курсори мустақил насл-и боркуниро пурҷӯ кунад,
  // иҷрогар бародар доштани handle-и назоратро давом медиҳад; пеш аз оғози раванд насл-и ибтидоиро хонед, то вақти дер оғозшудани раванд насл-и аввалинро гум накунед.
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

  // Як handle-и идоракунӣ ду намуди сигналро ҳамзамон кор мекунад: боркунӣ - давом кардан, хомӯшшавӣ - хомӯш кардан.
  let ctrl = exec.block_on(async {
    Control::open(Rc::clone(&driver)).expect("the mock backend delivers control signals")
  });
  assert_eq!(ctrl.set(), SignalSet::SHUTDOWN.union(SignalSet::RELOAD));

  // Қайдкардани сигнал пеш аз аввалин await ҳамзамон иҷро мешавад; сигналҳое, ки баъди баргашд фавран мерасанд, аз ҷониби backend ба навор мегузаранд ва гум намешаванд.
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

  // Сигналҳоро як-як ҷорӣ карда ва байни ду ҷорӣ иҷрогарро ҳаракат диҳед, то ки ҳар як расонидан алоҳида мушоҳида шавад.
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

Намоиш дар backend-и симуллятсионии муайян иҷро шуда, хуруҷи монанди `watch: events [Reload, Reload, Shutdown(Terminate)], epoch 2, polled Some(2), shutdown Some(Terminate), armed SignalSet(63)`. `polled` насл-ест, ки раванди пурҷӯ мушоҳида кардааст; интизорӣ то дуюмин боркунӣ дарозтар аст, бинобар ин `Some(1)` ё `Some(2)` мешавад.

## Интерфейс

### Ҷараёни даимии сигнал

`Signal<D>` `open`, `open_supported`, `ctrl_c`, `shutdown`, `shutdown_all`, `reload`, `set`, `recv` ва `close`-ро таъмин мекунад.

- `open` маҷмӯро шартан санҷед, ки холӣ набошад ва ҳамаи сигналҳо аз ҷониби backend-и ҷорӣ дастгирӣ шаванд; агар не - `SignalError::EmptySet` ё `SignalError::Unsupported` бармегардонад.
- `open_supported` маҷмӯи даъо ва қобилияти backend-ро ба мушторак менамояд; агар мушторак холӣ бошад, `SignalError::Unsupported` бармегардонад; `shutdown` ба `SignalSet::TERM`, `shutdown_all` ба `SignalSet::SHUTDOWN`, `reload` ба `SignalSet::RELOAD` мувофиқ аст.

### Интизори ғайриҳамзамони якмаротиба

`ctrl_c`, `wait`, `wait_any`, `shutdown`, `shutdown_all` ва `reload` дар давоми як `await` handle-ро тайёр карда ва дар баргашд ё бекоркунӣ озод мекунанд. `wait_any` маҷмӯи даъоро шартан санҷед; дигар функсияҳои осонӣ маҷмӯро худбахуд ба зермаҷмӯи дастгиршавандаи платформа филтр менамояд.

### Ҷараёни идоракунандаи ягонаи хидмат

`Control<D>` як маҷмӯи боркунӣ ва як маҷмӯи хомӯшшавиро дар як handle-и назорат муттаҳид мекунад.

- `open` аз мутобиқоти муқаррарӣ истифода мебарад: `SignalSet::SHUTDOWN` барои хомӯшшавӣ, `SignalSet::RELOAD` барои боркунӣ.
- `with_set` ду маҷмӯи мусаллаҳро қабул мекунад; агар ҷамъи иттисофӣ холӣ бошад `SignalError::EmptySet`, агар backend ҳеҷ кадомро дастгирӣ накунад `SignalError::Unsupported` бармегардонад.
- `set` маҷмӯи сигнали воқеан тайёршударо бармегардонад.
- `recv` рӯйдоди ояндаро интизорӣ карда `ControlEvent::Reload` ё `ControlEvent::Shutdown(SignalKind)` бармегардонад. Агар маҷмӯъҳо муштараке дошта бошанд, он сигнал ҳамчун `Reload` мутолиа мешавад; бинобар ин маҷмӯъҳои мусаллаҳ бояд ғайриамниҳӣ бошанд, нағайра сигналҳои хомӯшшавӣ ба боркунӣ паст мекунонд.
- Дар як handle бояд ҳамзамон танҳо як `recv` дар ҳолати фаъол бошад; шартномаи иҷрогар барои ҳар handle танҳо як бозбудандаро қайд мекунад.
- `close` handle-и назоратро озод мекунад.

### Нишондиҳандаҳои хомӯшшавӣ ва боркунии байниравандӣ

`ShutdownFlag` `new`, `hit`, `kind`, `set`, `set_kind`, `reset` ва `watch`, `watch_ctrl_c`, `watch_shutdown`, `watch_shutdown_all`-и ба иҷрогари ҷорӣ пайвастшударо таъмин мекунад.

`ReloadFlag` ҳисобкуни насл-и монотоникӣ аст ва `new`, `epoch`, `trigger`, `changed`, `watch` ва `watch_set`-ро таъмин мекунад. `changed(&mut seen)` вақти афзоиши насл курсорро навсозӣ ва `true` бармегардонад; чанд раванд ҳар кадом курсори худро нигоҳ дошта, як боркуниро алоҳида мушоҳида мекунанд; боркунии чандгона дар байни ду пурҷӯ ба як мушоҳида муттаҳид мешавад, вале қимати насл гум намешавад.

`watch_with`, `watch_ctrl_c_with`, `watch_shutdown_with`, `watch_shutdown_all_with`, `watch_reload_with` ва `watch_control_with` `SignalWatch` бармегардонанд. `watch_control_with` бо дӯшт-падар аз рӯи `ControlEvent` кор мекунад, ки баробар аст бо кушодани ҳамзамони `Control` ва паҳн кардани рӯйдодҳоро як-як. Вақти парокунии `SignalWatch` вазифаро ҷудо карда назоратро фаъол нигоҳ медорад; инчунин `cancel`, `abort` ё `is_finished`-ро барои бозгардонии ҳимоя ва ситоиши ҳолат даъ кардан мумкин аст.

### Хатоҳо

`SignalError` чор намуди ҳолатро фарқ мекунад: `Io` хатои зерини системаро шаффофан мегузаронад, `EmptySet` маҷмӯи халии сигналро ифода мекунад, `Unsupported` онро ифода мекунад, ки backend сигнали даъошударо дастгирӣ намекунад, `NoRuntime` онро ифода мекунад, ки раванди ҷорӣ дар контексти иҷрогари `hio_exec` нест; инчунин `From<SignalError> for io::Error`-ро амалӣ мекунад.

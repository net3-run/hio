[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio'нун бир чекиттик жайгаштыруу ядросу. Бир иш жүргүзүү системасы потогу бир аткаруу чекитин өз алдыңылап колдонот; тапшырмалар, даяр кезек, убакыт дөңгөлөгү жана блоктоочу pool бул потоко таандык; жайгаштыруунун ысык жолунда lock коюлбайт, атомдуу буйруктар жөнөтүлбөйт.

Ал жогорку катмарга үч нерсе сунат: тапшырма жаратып ойготуу, дедлайн боюнча тапшырма ойготуу, блоктоочу чакырыктарды чекит сырткы потокторго өткөрүү. Аяктоо окуяларын чакыруучунун драйвери жөнөтөт, ошондуктан ошол эле ядро чыныгы платформалык драйвердерде иштей алат, ошондой эле таза эс тутумдагы аныктырылган тесттик backend'tе да иштей алат.

## Негизги өзгөчөлүктөр

- Ээлегенге бийик сылык сантоо: 56 байттык тапшырма башы ээлеген потокодо капысым сан колдонот; чекит аралык клондолгон ойготкучтар гана алыскы санга өтөт; жергиликтүү ойготуу, клондоо жана бошотуу капысым окуу-жазуу болуп калат.
- Тапшырма сылыкты уялбайт: чекит контексти аркылуу жаралган тапшырмалар жөн эле таандык потогу менен контекст номерин жазат; жаралууда жана бошотууда бирдөн сылык сан азаят; кутугу чекит кайтарганды гана номер боюнча изделет.
- Нөл бөлүү даяр кезеги: 2 KB тыгыз ring биринчи деңгээл кэш'tе туруктуу жайгашат; ошондой эле акыркы ойготулган слот жана тапшырма башы талаптарын кайра колдонучу интрузивдүү өтүү чынжыры бар; ышкын кеткенден кийин кезек тыгыз ээлөөгө кайтып келет.
- Туруктуу убакыттагы таймер: төрт деңгээл 64 слоттуу bitmap убакыт дөңгөлөгү жалпы 4 KB ээлейт; кийинки дедлайн bitmap айламалоосу жана кычкыл эсептөө менен бир жолу чыгарылат, бош слоттор толугу менен өтүлүп кетет.
- Бош эс тутумду жыйноо: 1 Hz жыйноо hook цикл менен ийкемделет; слот таблицасы, буфер pool же драйвер бош физикалык эс тутумду кайтарып берүү үчүн муну колдоно алат, адис таймердик тапшырма талап кылбайт.
- Жай баштоочу блоктоочу pool: биринчи блоктоочу тапшырма гана иш жүргүзүүчү потокту жаратат, бош убакыт мөөнөтү өткөндөн кийин поток өзү чыгып кетет; блоктоочу жөндөмүн колдонбогон чекиттерде артыкча поток калбайт.
- Иреттүү жабуу: иштетүүчү мурун тамыр ойготкучту жабайт, андан кийин активдүү тапшырмаларды жокко чыгарат, убакыт дөңгөлөгүн тазалайт, иш жүргүзүүчү потокторду бириктирет, акырында драйверди бошотот; кечиккен ойготуулар жабылгыны белгиси гана таап калат.

## Файл жайгашуусу

| Файл                    | Мазмун                                                                                     |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Пакет деңгээлдеги коруу жана ачык интерфейс экспорттору.                                   |
| `src/task.rs`           | Тапшырма башы, ээлегенге бийик сылык сантоо, абал машинасы жана жомок тапшырма колдонуучу. |
| `src/waker.rs`          | Эки жолдуу ойготуу таблицасы, колдонулган ойготкучтар жана чекит аралык чекит кутусу.      |
| `src/queue.rs`          | Даяр ring, өтүү чынжыры, кызматташ бюджет жана чекит контексти.                            |
| `src/timer.rs`          | Убакыт дөңгөлөгү, уйку жана ашыкча мөөнөт примитивдери, цыклый таймер жана жыйноо hook.    |
| `src/blocking.rs`       | Керек болгондо жаратылып, бош убакта чыгып кетүүчү блоктоочу поток pool.                   |
| `src/exec.rs`           | Иштетүүчү цикл, системалык саат жана жабуу иретти.                                         |
| `src/join.rs`           | Тапшырма кошуу колдонуучусу жана жыйынтык кеңейтүү.                                        |
| `src/error.rs`          | Тапшырма кыймыл себептери.                                                                 |
| `examples/exec_loop.rs` | Толук демонстрация: тапшырма жаратуу, бериш, таймер, блоктоо жана жабууда тазалоо.         |

## Колдонуу жана интерфейс

```rust
//! Drives one `Executor` on the deterministic mock backend: spawns tasks,
//! yields cooperatively, waits on a sleep, an interval and a timeout, offloads
//! a blocking closure, arms the 1 Hz reclaim hook and shows that a background
//! task is cancelled when the executor drops.

use std::{cell::Cell, io, rc::Rc, time::Duration};

use hio_exec::{
  Executor, JoinResultExt, NS_PER_TICK, RECLAIM_INTERVAL_NS, interval, sleep, spawn_local, timeout,
  yield_now,
};
use hio_mock::MockDriver;
use hio_trait::{DriverCfg, ReclaimHook};

/// Counts the reclaim ticks it receives.
struct TickHook {
  /// Number of offered ticks.
  cnt: Rc<Cell<u32>>,
}

impl ReclaimHook for TickHook {
  fn on_reclaim(&self, _now_ns: u64) {
    self.cnt.set(self.cnt.get() + 1);
  }
}

/// Sets a flag when the future holding it is dropped.
struct DropProbe {
  /// Flag shared with the main thread.
  flag: Rc<Cell<bool>>,
}

impl Drop for DropProbe {
  fn drop(&mut self) {
    self.flag.set(true);
  }
}

/// Values collected by the demonstration.
struct Summary {
  /// Output of a spawned task, read through `JoinResultExt`.
  joined: u32,
  /// Output of a task spawned through the free entry point.
  nested: u32,
  /// Output of the offloaded blocking closure.
  offloaded: u32,
  /// Reclaim ticks received while the root future slept.
  tick: u32,
}

fn main() -> io::Result<()> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  let tick_cnt = Rc::new(Cell::new(0_u32));
  let _hook = exec.register_reclaim(Rc::new(TickHook {
    cnt: Rc::clone(&tick_cnt),
  }));
  let cleaned = Rc::new(Cell::new(false));

  let summary = exec.block_on(async {
    // A spawned task yields three times before it produces a value.
    let joined = exec.spawn(async {
      for _ in 0..3 {
        yield_now().await;
      }
      21_u32
    });
    // The free entry point targets the context entered on this thread.
    let nested = spawn_local(async {
      sleep(Duration::from_millis(2)).await;
      20_u32
    });
    // A blocking closure runs off core and reports back through the loop.
    let offloaded = exec.spawn_blocking(|| 4_u32);

    let joined_out = joined
      .await
      .unwrap_or_cancel()
      .expect("a spawned task yields its output");
    let nested_out = nested.await.expect("a local task yields its output");
    let offloaded_out = offloaded.await.expect("a blocking job yields its output");

    // One tick per period, served by the same 4 KB wheel.
    let mut ticker = interval(Duration::from_millis(1));
    let first = ticker.tick().await;
    let second = ticker.tick().await;
    assert_eq!(second - first, NS_PER_TICK, "one tick per period");

    // The inner sleep outlives the deadline, so the race expires first.
    let expired = timeout(Duration::from_millis(1), sleep(Duration::from_secs(5))).await;
    assert!(expired.is_err(), "the timeout must win the race");

    // A cancelled task reports the cancellation instead of a value.
    let cancelled = exec.spawn(async {
      sleep(Duration::from_secs(60)).await;
    });
    cancelled.cancel();
    assert!(cancelled.await.is_cancelled(), "the task was cancelled");

    // The 1 Hz hook fires once the simulated clock passes one interval.
    sleep(Duration::from_nanos(RECLAIM_INTERVAL_NS + 2 * NS_PER_TICK)).await;

    // A background task stays parked here; dropping the executor cancels it.
    // The probe is captured by the future, so an unpolled task still drops it.
    let probe = DropProbe {
      flag: Rc::clone(&cleaned),
    };
    exec.spawn(async move {
      let _probe = probe;
      sleep(Duration::from_secs(60)).await;
    });

    Summary {
      joined: joined_out,
      nested: nested_out,
      offloaded: offloaded_out,
      tick: tick_cnt.get(),
    }
  });

  drop(exec);
  assert!(cleaned.get(), "shutdown must drop the background task");
  assert!(summary.tick >= 1, "the reclaim hook must run at 1 Hz");
  println!(
    "exec: joined {}, nested {}, offloaded {}, reclaim tick {}",
    summary.joined, summary.nested, summary.offloaded, summary.tick,
  );
  Ok(())
}
```

Толук демонстрацияны `examples/exec_loop.rs` карашыңыз, аныктырылган тесттик backend'tе иштейт.

## Интерфейс

### Иштетүүчү

`Executor<D, C = SystemClock>` бир чекит контекстини бир драйвер менен байланыштырат.

- `new`, `with_driver_clock`, `with_clock`: тийин системалык саат, драйвердин өз сааты же каалаган саат менен курулат.
- `driver`, `ctx`, `local_wake`, `enter`: драйверди, чекит контекстини, цикл ойготуу колдонуучусун алуу же контекстке кируу.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: тапшырма жаратуу, блоктоочу closure жөнөтүү, pool жаратылганга чейин анын конфигурациясын коюу.
- `register_reclaim`, `unregister_reclaim`: 1 Hz жыйноо hook'торду кошуу/чыгаруу.
- `block_on`: түп futureдү жүргүзүү. Ар бир айламоодо алгач ядро аралык билеттерди тазалоо, убакыт дөңгөлөгүн жана жыйноо тембин алга сүйлөтүү, бир кооперативдик бюджетти аткаруу; бир ядролуу тез жол жергиликтүү кезекте, күтүлүүчү билеттерде же түп ойгондурууда жумуш калса кийинки айламоого түз өтөт, үчү тең бош болгондо гана күтөт. Таймер жок жана жөндөөчүдөгү `has_dirty_reclaim()` жалган болсо `None` берип чексиз токтоп, башка учурда эң жакын дедлайн боюнча чектелген күтүү кылат. Жергиликтүү бош кезекти текшерүү болгону узундук эсептөөчүсүн окуйт, даярдык дөңгөлөгүн скан кылбайт. Өз жүргүзгөн futureдүн ичинде кайра кирүү түз ката кетирет.
- `Clock` жана `LocalSpawn'ду иштетет; destroy белгисин жабуу, тапшырмаларды жокко чыгаруу, иш жүргүзүүчү потокторду бириктирүү жана драйверди бошотуу тыгыз ирет менен чыгарылат.

`SystemClock` `Instant'ты баштама кылып алат; окуулары монотон наносекунда, системалык уйку убактысын четке жылыт.

### Чекит контексти жана тапшырмалар

`CoreContext` даяр кезекти, активдүү тапшырма таблицасын, убакыт дөңгөлөгүн, чекит аралык чекит кутусун жана блоктоочу pool'ду сактайт.

- `new`, `with_now_ns`: нөлдөн же берилген окуудан жаратат.
- `enter`: context'ке кирип, guard destroy'ленгенче калат; `spawn` тапшырма жаратат.
- `drive_budget`, `drive_until_idle`, `drain_remote`: бир кызматташ бюджетти аткарат, бошко чейин иштетет, же алыскы чекиттерди гана иштейт.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: убакыт жолун илгерилетүү жана сурау.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` нөл бөлүү даяр кезеги болуп, `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` жана узундук сурап берет; `drive_budget` `DriveStat { polled, has_more }` кайтарат. Тыгыз формасын туруктуулар `L1_RING_CAP`, `LIFO_STREAK_MAX` жана `COOP_BUDGET` сүрөттөйт.

`spawn_local` жана `try_spawn_local` учурда кирген context'ке тапшырма жаратат; `yield_now` бир жолу беришип, кайра иреттөөнү FIFO жагына берет. `RawTask` жана `LocalWakeHandle` тапшырма деңгээлиндеги жайгаштыруу, жокко чыгаруу, ойготуу жана кошууну берет; `TaskSched` тапшырма алып жүргөн scheduler contract'и, `TaskHdr` тыгыз 56 байттык тапшырма башы, `current_owner_id` учурдагы потокогу ээ номерин кайтарат.

`JoinHandle<T>` `Future<Output = io::Result<T>>'ду иштетет, `is_finished`, `cancel`, `detach`жана`abort'ду`берет.`JoinResultExt`жыйынтык үстүнөн`exec_error`, `is_cancelled`, `is_panicked`жана`unwrap_or_cancel'ду` берет, жокко чыгаруу менен паниканы айырмалап иштетүүгө мүмкүндүк берет.

### Таймер

`TimerWheel` төрт деңгээл bitmap убакыт дөңгөлөгү; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` орнотуу, алуу, илгерилетүү жана сурап берүүнү камтыйт; `TOTAL_SLOT`, `WHEEL_SPAN` жана `NS_PER_TICK` анын тыгыз шкалаларын сүрөттөйт.

`sleep` жана `sleep_until` ички `TimerNode'ду` камтыган `Sleep'ти кайтарат, эс тутум бөлбөйт; `timeout`жана`timeout_at` `Timeout<F>'ти кайтарат, ашыкча мөөнөттө `Elapsed'ти` эскертет; `interval` `Interval'ди` кайтарат, `tick` цыклый менен илгерилетип, топтолгон кагыштарды өтүп жибереб. `Deadline` `Instant` же наносекундук окууну кабыл алат.

`register_reclaim`, `try_register_reclaim` жана `unregister_reclaim` context'ке кирген 1 Hz жыйноо hook'торду башкарат, цыклый `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` бир илгерилетүүдө өткөн узелдер санын жана аткарылган hook санын кабарлайт.

### Блоктоочу pool

`BlockingPool` биринчи `spawn` учурунда гана биринчи иш жүргүзүүчү потокту жаратат; `idle_timeout'дон` бош убакыт өткөн потоктор өз алдыңылап чыгып кетет.

- `new`, `with_wake`: цикл ойготуу булагы менен же жок жаратат.
- `spawn`: closure жөнөтүп `BlockingHandle<R>'ти` кайтарат.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: санагычтарды көрүү же pool'ду жабуу.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: түзмөлүк чек `DEFAULT_MAX_THREAD`, түзмөлүк бош убакыт `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` `Future<Output = io::Result<R>>'ду иштетет, `is_finished`, `cancel`жана`abort'ду` берет; колдонуучуну таштоо тапшырманы жокко чыгарат.
- `spawn_blocking` жана `try_spawn_blocking`: учурда кирген context'ке closure жөнөтөт.

### Чекит аралык ойготуу жана ката

`WakeDrainQueue` ээлеген потокогу чекит кутусу; `set_remote_wake` цикл ойготуу булагын орнотот; `WakeReturn` алыскы потокогу берилген producer колдонуучу; `WakerRef` колдонулуп сылык санты жогорулатпогон ойготкуч.

Ар бир чекит контекстинин кутусу ээлеген потокогу жана context номери менен шилт регистрде катталат; тапшырма чекит кайтарганды гана номер боюнча producer колдонуучуну алат. Куту жабылганда гана терс катталат; кечиккен чекиттер жөнөтүүчү жеринде бошотулуп калат.

`ExecError` тапшырма жокко чыгарууну, тапшырма паникасын, иштетүүчү жоктугун жана иштетүүчү жабылган айырмалайт; `std::io::Error`'го` айлантып болот.

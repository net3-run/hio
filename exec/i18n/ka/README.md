[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio-ის ერთბირთვიანი სკედულის ბირთვი. ერთი ოპერატიული სისტემის ძაფი ექსკლუზიურად ფლობს ერთ შესრულების ბირთვს; ამოცანები, მზადყოფნის რიგები, დროის ღორთები და ბლოკირების პულები ამ ძაფს ეკუთვნის; სკედულის ცხელი ბილიკი დაუბეჭდავია და ატომური ინსტრუქციის გამოგზავნაც არ ხდება.

ზემო სივრცეს სამი რამ უწვდის: ამოცანის შექმნა და გამოღვიძება, ამოცანის ვადის მიხედვით გამოღვიძება, და ბლოკირებული გამოძახების ბირთვგარეთა ძაფზე გადაცემა. დასრულების მოვლენები მომხმარე მხარის დრაივერით შედის, ამიტომ ერთი და იგივე ბირთვი მუშაობს როგორც რეალურ პლატფორმის დრაივერებზე, ისე სუფთა მეხსიერის დეტერმინისტული ტესტირების ბექენდზე.

## ძირითადი თავისებურებები

- მიდრეკილი მითითების დათვლა: 56 ბაისიანი ამოცანის სათაური მფლობელი ძაფისთვის ჩვეულებრივ დათვლას იყენებს; მხოლოდ ბირთვსაშუალო კლონირებული ვეიკერები მიდის დისტანციურ დათვაზე; ადგილობრივი გამოღვიძება, კლონირება და განთავისუფლება ჩვეულებრივი წაკითხვა-წერაა.
- ამოცანები მითითებას არ ინახავენ: ბირთვულ კონტექსტში გამოხაზული ამოცანები მხოლოდ მფლობელი ძაფსა და კონტექსტის ნომერს აჩენს, შექმნასა და განთავისუფლებაზე თითო მითითების დათვა მცირდება; ინბოქსი ციკის დაბრუნებისას ნომრით მონახულებას ასრულებს.
- ნულოვანი ალოკაციის მზადყოფნის რიგი: 2 KB-იანი ფიქსირებული რგოლი L1 კეშიში მუდმივად არის განთავსებული; ამასთან, აქვს ბოლოს გამოღვიძებული სლოტი და ამოცანის სათაურის ველების ხელმეორედ გამოყენებაზე დამფუძნებული ინტრუზიული გადაყვნის რგოლოვანი მასი; მკვეთრი ზრდის შემცირების შემდეგ რიგი მუდმივ დაკავებაზე ბრუნდება.
- მუდმივი დროის ტაიმერინგი: ოთხშრიანი 64-სლოტიანი ბიტური დიაგრამის დროის ღორთი საერთო 4 KB-ს იკავებს; შემდეგი ვადის განსაზღვრა ბიტური დიაგრამის რატაციასა და ბოლო ნულის დათვლაზე ერთ მოვლენაში ხდება; ცარიელი სლოტები ყველა გამოტოვებულია.
- ცარიელი მეხსიერის შეგროვება: 1 Hz-იანი შეგროვების ჰუკი ციკლთან ერთად უძრავენ; სლოტების ცხრილები, ბაფერის პულები ან დრაივერები ამ მექანიზმით ცარიელ ფიზიკურ მეხსირას სისტემას უბრუნებენ, სპეციალური ტაიმერის ამოცანა არ არის საჭირო.
- ლაზი-შეუშვები ბლოკირების პული: პირველი ბლოკირებული ამოცანა ქმნის სამუშაო ძაფს; ცარიელი დროის გასვლის შემდეგ ძაფი თვითონ გადის; ბლოკირების შესაძლებლობას არ გამოყენებულ ბირთვებზე ძაფის ნაშთი არ დარჩება.
- დალაგებული დახურვა: შესრულებელი ჯერ სრულ გამოღვიძებას იკეტს, შემდეგ აქტიური ამოცანების გაუქმებას, დროის ღორთის გაწმენდას და სამუშაო ძაფების შეერთებას, საბოლოოდ დრაივერის განთავისუფლებას; მოგვიანებული გამოღვიძებები მხოლოდ უკვე დახურულ სიგნალს ხვდება.

## ფაილების სტრუქტურა

| ფაილი                   | შინაარსი                                                                                            |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | პაკეტის დონის მიმოხილვა და საჯარო ინტერფეისის ექსპორტი.                                             |
| `src/task.rs`           | ამოცანის სათაური, მიდრეკილი მითითების დათვლა, სტატუს-მანქანა და საწყისი ამოცანის ხელმძღვანელი.      |
| `src/waker.rs`          | ორგზის გამოღვიძების ცხრილი, ხელშეკრულებული ვეიკერი და ბირთვსაშუალო ციკის ინბოქსი.                   |
| `src/queue.rs`          | მზადყოფნის რგოლი, გადაყვნის რგოლოვანი მასი, კოოპერაციული ბიუჯეტი და ბირთვული კონტექსტი.             |
| `src/timer.rs`          | დროის ღორთი, ძილისა და დროის გასვლის პრიმიტივები, პერიოდული ტაიმინგი და შეგროვების ჰუკი.            |
| `src/blocking.rs`       | საჭიროებისამებრ შექმნილი, ცარიელი დროში გამომავალი ბლოკირებული ძაფების პული.                        |
| `src/exec.rs`           | შესრულებლის ციკლი, სისტემის საათი და დახურვის წესრიგი.                                              |
| `src/join.rs`           | ამოცანის შეერთების ხელმძღვანელი და შედეგის გაფართოება.                                              |
| `src/error.rs`          | ამოცანის წარუმატებლობის მიზეზები.                                                                   |
| `examples/exec_loop.rs` | სრული დემონსტრაცია: ამოცანების გამოხატვა, ჩაბრუნება, ტაიმინგი, ბლოკირება და დახურვისას გასუფთავება. |

## გამოყენება და ინტერფეისი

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

სრული დემონსტრაცია იხილეთ `examples/exec_loop.rs`-ში, დეტერმინისტული ტესტირების ბექენდზე მუშაობისას.

## ინტერფეისი

### შესრულებელი

`Executor<D, C = SystemClock>` ერთ ბირთვულ კონტექსტს ერთ დრაივერს იკავშირებს.

- `new`, `with_driver_clock`, `with_clock`: შესაბამისად სისტემის საათით, დრაივერის საკუთარი საათით ან ნებისმიერი საათით აწყობს.
- `driver`, `ctx`, `local_wake`, `enter`: დრაივერის, ბირთვული კონტექსტის, ციკლის გამოღვიძების ხელმძღვანელის მომოსვლა ან კონტექსტში შესვლა.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: ამოცანის გამოხატვა, ბლოკირებული კლოზურის მიწოდება, პულის შექმნამდე მისი კონფიგურაციის დაყენება.
- `register_reclaim`, `unregister_reclaim`: 1 Hz-იანი შეგროვების ჰუკის დამატება ან ამოღება.
- `block_on`: აძრევს ძირეულ future-ს. ყოველ ციკლში ჯერ ასუფთავებს ბირთვთაშორისო ტალონებს, წინ აწევს დროის ბორბალსა და რეკლამაციის ტაქტს და ასრულებს კოოპერაციული ბიუჯეტის ერთ რაუნდს; ერთბირთვიანი სწრაფი გზა პირდაპირ გადადის შემდეგ ციკლზე, თუ ადგილობრივ რიგში, დაუმუშავებელ ტალონებში ან ძირეული გაღვიძების გამო კვლავ არის სამუშაო, და მხოლოდ მაშინ ელოდება, როცა სამივე ცარიელია. ტაიმერების არქონისას და როცა დრაივერის `has_dirty_reclaim()` მცდარს აბრუნებს, გადაეცემა `None` და ბლოკირება უსასრულოდ გრძელდება, წინააღმდეგ შემთხვევაში ლოდინი შეზღუდულია უახლოესი ვადის მიხედვით. ადგილობრივი რიგის ცარიელობის შემოწმებისას მხოლოდ სიგრძის მთვლელი იკითხება და მზადყოფნის რგოლი არ სკანირდება. იმ future-ში განმეორებით შესვლა, რომელსაც ის თავად აძრევს, პირდაპირ შეცდომას იწვევს.
- ხორხელად აქვს `Clock` და `LocalSpawn`; დესტრუქტორი ფიქსირებული წესრიგით იკეტს სიგნალებს, აგზავნის ამოცანებს, იერთებს სამუშაო ძაფებს და განთავისუფლებს დრაივერს.

`SystemClock` `Instant`-ს იყენებს საწყის წერტილად; მისი მაჩვენებლები მონოტონური ნანოწამებია, სისტემის ზიძამი დროს გათვალ以外的.

### ბირთვული კონტექსტი და ამოცანები

`CoreContext` იყენებს მზადყოფნის რიგს, აქტიური ამოცანების ცხრილს, დროის ღორთს, ბირთვსაშუალო ციკის ინბოქსს და ბლოკირების პულს.

- `new`, `with_now_ns`: ნულოვანიდან ან მოცემული მარკიდან შექმნა.
- `enter`: კონტექსტში შესვლა, სანამ მცველი დესტრუქტორი არ გააუქმებს; `spawn` ამოცანას გამოხატავს.
- `drive_budget`, `drive_until_idle`, `drain_remote`: ერთი კოოპერაციული ბიუჯეტის რანდის ჩატარება, სანამ ცარიელი გახდეს, ან მხოლოდ დისტანციური ციკების დამუშავება.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: დროის ხაზის გადატანა და მომთხოვნა.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` ნულოვანი ალოკაციის მზადყოფნის რიგია, რომელიც მიაწოდებს `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` და სიგრძის მოთხოვნას; `drive_budget` ბრუნავს `DriveStat { polled, has_more }`. ფიქსირებული ფორმა მუდმივებით `L1_RING_CAP`, `LIFO_STREAK_MAX` და `COOP_BUDGET`ა აღწერილი.

`spawn_local` და `try_spawn_local` მიმდამარცხ კონტექსტში ამოცანას გამოხატავს; `yield_now` ერთხელ ჩაბრუნავს და გადაჯამს FIFO-ს მხარეს ათავსებს. `RawTask` და `LocalWakeHandle` ამოცანის დონის სკედულას, გაუქმებას, გამოღვიძებას და შეერთებას სძლევს; `TaskSched` ამოცანასთან ერთად გადადებულ სკედულის ხელშეკრულებაა, `TaskHdr` ფიქსირებული 56 ბაისიანი ამოცანის სათაური, `current_owner_id` მიმდამარცხ ძაფის მფლობელის ნომერს ბრუნავს.

`JoinHandle<T>` ახორხელა `Future<Output = io::Result<T>>` და მიაწოდებს `is_finished`, `cancel`, `detach` და `abort`. `JoinResultExt` შედეგზე მიაწოდებს `exec_error`, `is_cancelled`, `is_panicked` და `unwrap_or_cancel`, რაც გაუქმებასა და პანურას ერთმანეთისგან განცალკევებით დამუშავებას საშუალებას აძლევს.

### ტაიმინგი

`TimerWheel` ოთხშრიანი ბიტური დიაგრამის დროის ღორთია; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` აფარებს დაყენებას, გაუქმებას, გადატანასა და მოთხოვნას; `TOTAL_SLOT`, `WHEEL_SPAN` და `NS_PER_TICK` მის ფიქსირებულ მასშტაბს აღწერს.

`sleep` და `sleep_until` ბრუნავს ჩაშენებული `TimerNode`-ის `Sleep`-ს, მეხსიერას არ ალოკირებს; `timeout` და `timeout_at` ბრუნავს `Timeout<F>`-ს, ვადის გასვლას `Elapsed`-ით ახდენს; `interval` ბრუნავს `Interval`-ს, `tick` პერიოდით გადააქვს და დაგროვილი ტაქს გამოტოვებს. `Deadline` იღებს `Instant`-ს ან ნანოწამებში მარკს.

`register_reclaim`, `try_register_reclaim` და `unregister_reclaim` კონტექსტში შესულ 1 Hz-იან შეგროვების ჰუკებს მართავს; ციკლი `RECLAIM_INTERVAL_NS`-ია; `TimerStat { fired, reclaimed }` ანახლებს ერთ გადატანაში გამაქვთვნილ ციფრებისა და ჩატარებულ ჰუკების რაოდენობას.

### ბლოკირების პული

`BlockingPool` პირველ სამუშაო ძაფს მხოლოდ პირველი `spawn`-ისას ქმნის; `idle_timeout`-ს აჭარბებელი ცარიელი ძაფი თვითონ გადის.

- `new`, `with_wake`: ციკლის გამოღვიძების წყარო გარეშე ან მასთან ერთად შექმნა.
- `spawn`: კლოზურის მიწოდება და `BlockingHandle<R>`-ის დაბრუნება.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: მარკების მოთხოვნა ან პულის დახურვა.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: ნაგულისხმები ზედა ზღვარი `DEFAULT_MAX_THREAD`, ნაგულისხმები ცარიელი დრო `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` ახორხელა `Future<Output = io::Result<R>>` და მიაწოდებს `is_finished`, `cancel` და `abort`; ხელმძღვანელის მიატოვება ამოცანას აგზავნის.
- `spawn_blocking` და `try_spawn_blocking`: მიმდამარცხ კონტექსტში კლოზურის მიწოდება.

### ბირთვსაშუალო გამოღვიძება და შეცდომები

`WakeDrainQueue` მფლობელი ძაფის მხარეს ციკის ინბოქსია; `set_remote_wake` ციკლის გამოღვიძების წყაროს აყენებს; `WakeReturn` დისტანციური ძაფისთვის მისიწოდებლის ხელმძღვანელია; `WakerRef` ხელშეკრულებული ვეიკერია, რომელიც დათვლას არ ზრდის.

ყოველი ბირთვული კონტექსტის ინბოქსი მფლობელი ძაფითა და კონტექსტის ნომრით ჩაწერილია დაფქმული რეგისტრში; ამოცანა ციკის დაბრუნებისას ნომრით მოითხოვს მისიწოდებლის ხელმძღვანელს. ინბოქსი მხოლოდ დახურვისას ანულებს; მოგვიანებული ციკი გაგზავნის მხარეს ადგილზევე განთავისუფლდება.

`ExecError` ამოცანის გაუქმებას, ამოცანის პანურას, შესრულებლის არარსებობას და შესრულებლის დახურვას არღვევს; კონვერტება `std::io::Error`-ში შესაძლებელია.

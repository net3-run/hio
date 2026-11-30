[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio — bir yadroli rejalashtirish yadrosi. Bitta operatsion tizim ipi bitta bajarish yadrosini yakka holda egallaydi; vazifalar, tayyor navbat, taymer g'ildiragi va bloklash hovuzi shu ipga tegishli, rejalashtirishning issiq yo'lida qulf ishlatilmaydi va atomar ko'rsatmalar ham yuborilmaydi.

U yuqori qatlamga uchta narsani taqdim etadi: vazifalarni yaratish va uyg'otish, vazifalarni belgilangan muddat bo'yicha uyg'otish, bloklovchi chaqiruvlarni yadrodan tashqari iplarga topshirish. Tugash hodisalari chaqiruvchi tomonning drayveri orqali kiritiladi, shuning uchun bir xil yadro ham real platforma drayverlarida, ham butunlay xotiradagi deterministik test backendida ishlay oladi.

## Asosiy xususiyatlar

- Biaslangan havola hisoblagichi: 56 baytli vazifa sarlavhasi ega ipda oddiy hisobdan foydalanadi, faqat yadrolararo klonlangan uyg'otgich masofaviy hisobga o'tadi; mahalliy uyg'otish, klonlash va bo'shatish oddiy o'qish/yozishdir.
- Vazifa havolani saqlamaydi: yadro konteksti orqali yaratilgan vazifa faqat tegishli ip va kontekst raqamini yozib qo'yadi, yaratishda ham, bo'shatishda ham havola hisobi bittaga kam bo'ladi; kiruvchi quti chipta qaytib kelgandagina raqam bo'yicha topadi.
- Allokatsiyasiz tayyor navbat: 2 KB qat'iy halqa birinchi darajali keshda doimiy turadi, yana yaqinda uyg'otilgan uyacha va vazifa sarlavhasi maydonlarini qayta ishlatadigan intruziv to'lib-toshish bog'langan ro'yxati mavjud; cho'qqi so'nggach, navbat qat'iy bandligiga qaytadi.
- Doimiy vaqtli taymer: to'rt darajali, 64 uyachali bit xaritali taymer g'ildiragi jami 4 KB egallaydi; keyingi muddat bit xaritasini aylantirish va oxirgi nollarni sanash orqali bir marta hisoblanadi, bo'sh uyachalar butunlay o'tkazib yuboriladi.
- Bo'sh xotirani qayta yig'ish: 1 Hz qayta yig'ish ilgagi sikl bilan birga ilgarilanadi; uyacha jadvali, bufer hovuzi yoki drayver bu orqali bo'sh jismoniy xotirani qaytarishi mumkin, maxsus taymer vazifasi kerak emas.
- Bloklash hovuzini kechiktirib ishga tushirish: birinchi bloklovchi vazifagina ishchi ip yaratadi, bo'sh turish muddati tugagach ip o'zi chiqadi, bloklash imkoniyatidan foydalanmagan yadrolarda ip qolmaydi.
- Tartibli yopish: ijrochi avval ildiz uyg'otishni yopadi, so'ng faol vazifalarni bekor qiladi, taymer g'ildiragini tozalaydi, ishchi iplarni kutib birlashtiradi va oxirida drayverni bo'shatadi; kechikkan uyg'otishlar faqat yopilgan signalga tushadi.

## Fayl tuzilishi

| Fayl                    | Mazmuni                                                                                         |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Paket darajasidagi umumiy tavsif va ommaviy interfeys eksporti.                                 |
| `src/task.rs`           | Vazifa sarlavhasi, biaslangan havola hisoblagichi, holat mashinasi va xom vazifa tutqichi.      |
| `src/waker.rs`          | Ikki yo'lli uyg'otish jadvali, qarzga olingan uyg'otgich va yadrolararo chipta kiruvchi qutisi. |
| `src/queue.rs`          | Tayyorlik halqasi, to'lib-toshish bog'langan ro'yxati, hamkorlik byudjeti va yadro konteksti.   |
| `src/timer.rs`          | Taymer g'ildiragi, uxlash va kutish vaqti primitivlari, davriy taymer va qayta yig'ish ilgagi.  |
| `src/blocking.rs`       | Talab bo'yicha yaratiladigan, bo'sh turganda chiqadigan bloklash iplari hovuzi.                 |
| `src/exec.rs`           | Ijrochi sikli, tizim soati va yopish tartibi.                                                   |
| `src/join.rs`           | Vazifa ulanish tutqichi va natija kengaytmasi.                                                  |
| `src/error.rs`          | Vazifa muvaffaqiyatsizligi sababi.                                                              |
| `examples/exec_loop.rs` | To'liq namoyish: vazifa yaratish, topshirish, taymer, bloklash va yopishda tozalash.            |

## Foydalanish va interfeys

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

To'liq namoyish `examples/exec_loop.rs` da, deterministik test backendida ishlaydi.

## Interfeys

### Ijrochi

`Executor<D, C = SystemClock>` bitta yadro kontekstini bitta drayver bilan bog'laydi.

- `new`, `with_driver_clock`, `with_clock`: mos ravishda tizim soati, drayverning o'z soati yoki ixtiyoriy soat bilan yaratadi.
- `driver`, `ctx`, `local_wake`, `enter`: drayverni, yadro kontekstini, sikl uyg'otish tutqichini qaytarib oladi yoki kontekstga kiradi.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: vazifa yaratadi, bloklovchi yopiq funksiyani topshiradi, hovuz yaratilishidan oldin uning konfiguratsiyasini o'rnatadi.
- `register_reclaim`, `unregister_reclaim`: 1 Hz qayta yig'ish ilgagini qo'shadi yoki o'chiradi.
- `block_on`: ildiz future'ni hayotga tushiradi. Har do'irada avval yadroaro chiptalarni tozalaydi, vaqt aylanmasi va qayta tiklash ritmini oldinga suradi, bir qo'shma byudjet bosqichini bajaradi; yakilli yadro tez yo'li lokal navbatta, kutilayotgan chiptalarda yoki ildiz uyg'onishda hali ish qolgan bo'lsa, bevosita keyingi doiraga o'tadi, faqat uchasi ham to'q bo'lganda kutadi. Vaqt belgilanmagan va haydovchining `has_dirty_reclaim()` yolg'iz bo'lsa, `None` uzatiladi va cheksiz bloklaydi; aks holda eng yaqin muddatgacha chegarador kutiladi. Lokal bo'sh navbat tekshiruvi faqat uzunlik hisobini o'qiydi, tayyor aylanmani tahlil qilmaydi. O'z haydovchi futuresi ichida qayta kirish to'g'ridan-to'g'ri xatolik beradi.
- `Clock` va `LocalSpawn` ni amalga oshiradi; destruktor qat'iy tartib bilan signallarni yopadi, vazifalarni bekor qiladi, ishchi iplarni kutib birlashtiradi va drayverni bo'shatadi.

`SystemClock` `Instant` ni boshlang'ich nuqta sifatida oladi; o'qishlar monoton nanosekundlarda bo'lib, tizim uyqusi vaqtini hisobga olmaydi.

### Yadro konteksti va vazifalar

`CoreContext` tayyor navbatni, faol vazifalar jadvalini, taymer g'ildiragini, yadrolararo chipta kiruvchi qutisini va bloklash hovuzini saqlaydi.

- `new`, `with_now_ns`: noldan yoki berilgan ko'rsatkichdan yaratadi.
- `enter`: qo'riqchi destruktorga qadar kontekstga kiradi; `spawn` vazifa yaratadi.
- `drive_budget`, `drive_until_idle`, `drain_remote`: bir tur hamkorlik byudjetini bajaradi, bo'sh holatgacha ishlaydi yoki faqat masofaviy chiptalarni qayta ishlaydi.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: vaqt chizig'ini ilgarilatish va so'rash.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` allokatsiyasiz tayyor navbat bo'lib, `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` va uzunlik so'rovini taqdim etadi; `drive_budget` `DriveStat { polled, has_more }` ni qaytaradi. Qat'iy shakl `L1_RING_CAP`, `LIFO_STREAK_MAX` va `COOP_BUDGET` konstantalari bilan tavsiflanadi.

`spawn_local` va `try_spawn_local` joriy kirilgan kontekstga vazifalarni yaratadi, `yield_now` bir marta topshiradi va qayta tartiblashni FIFO oxiriga beradi. `RawTask` va `LocalWakeHandle` vazifa darajasidagi rejalashtirish, bekor qilish, uyg'otish va ulanishni ta'minlaydi; `TaskSched` vazifa olib yuruvchi rejalashtiruvchi shartnomasi, `TaskHdr` qat'iy 56 baytli vazifa sarlavhasi, `current_owner_id` joriy ipning ega raqamini qaytaradi.

`JoinHandle<T>` `Future<Output = io::Result<T>>` ni amalga oshiradi, `is_finished`, `cancel`, `detach` va `abort` ni taqdim etadi. `JoinResultExt` natijada `exec_error`, `is_cancelled`, `is_panicked` va `unwrap_or_cancel` ni taqdim etadi, bekor qilish va panika holatlarini ajratib ishlash imkonini beradi.

### Taymer

`TimerWheel` to'rt darajali bit xaritali taymer g'ildiragi; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` o'rnatish, bekor qilish, ilgarilatish va so'rashni qamrab oladi; `TOTAL_SLOT`, `WHEEL_SPAN` va `NS_PER_TICK` uning qat'iy taktini tavsiflaydi.

`sleep` va `sleep_until` ichiga `TimerNode` joylashtirilgan `Sleep` ni qaytaradi, xotira ajratmaydi; `timeout` va `timeout_at` `Timeout<F>` ni qaytaradi, vaqt tugashi `Elapsed` ni xabar qiladi; `interval` `Interval` ni qaytaradi, `tick` davr bo'yicha ilgarilaydi va to'planib qolgan taktlarni o'tkazib yuboradi. `Deadline` `Instant` yoki nanosekund ko'rsatkichini qabul qiladi.

`register_reclaim`, `try_register_reclaim` va `unregister_reclaim` kontekstga kiruvchi 1 Hz qayta yig'ish ilgagini boshqaradi, davri `RECLAIM_INTERVAL_NS`; `TimerStat { fired, reclaimed }` bir ilgarilatishda ishga tushgan tugunlar va bajarilgan ilgaklar sonini xabar qiladi.

### Bloklash hovuzi

`BlockingPool` birinchi `spawn` paytida birinchi ishchi ipni yaratadi, `idle_timeout` dan ortiq bo'sh turgan iplar o'zi chiqadi.

- `new`, `with_wake`: sikl uyg'otish manbasisiz yoki u bilan yaratadi.
- `spawn`: yopiq funksiyani topshiradi va `BlockingHandle<R>` qaytaradi.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: hisoblarni kuzatadi yoki hovuzni yopadi.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: standart yuqori chegara `DEFAULT_MAX_THREAD`, standart bo'sh turish `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` `Future<Output = io::Result<R>>` ni amalga oshiradi, `is_finished`, `cancel` va `abort` ni taqdim etadi, tutqichni tashlab yuborish vazifani bekor qiladi.
- `spawn_blocking` va `try_spawn_blocking`: yopiq funksiyani joriy kirilgan kontekstga topshiradi.

### Yadrolararo uyg'otish va xatolar

`WakeDrainQueue` ega ip tomonidagi chipta kiruvchi qutisi, `set_remote_wake` sikl uyg'otish manbasini o'rnatadi; `WakeReturn` masofaviy ipga beriladigan ishlab chiqaruvchi tutqich; `WakerRef` qarzga olingan va hisobni oshirmaydigan uyg'otgich.

Har bir yadro kontekstining kiruvchi qutisi ega ip va kontekst raqami bo'yicha shardlangan reyestrda ro'yxatga olinadi, vazifa chiptani qaytargandagina raqam bo'yicha ishlab chiqaruvchi tutqichni oladi. Kiruvchi quti faqat yopilganda ro'yxatdan chiqariladi, kechikkan chiptalarni yuboruvchi o'z joyida bo'shatadi.

`ExecError` vazifa bekor qilinishini, vazifa panikasini, ijrochi yo'qligini va ijrochi yopilganini ajratadi hamda `std::io::Error` ga aylantirilishi mumkin.

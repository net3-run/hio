[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio-nun tək-ərdə planlaşdırma kernelidir. Bir əməliyyat sistemi iş parçacığı bir icra ərdini özünə alır; vəzifələr, hazırlıq növbəsi, zaman təkəri və bloklama hövüzü həmin iş parçacığına məxsusdur; planlaşdırmanın isti yolu qıfllanmır və atomik əmrlər verilmir.

O yuxarı qata üç xidmət təqdim edir: vəzifə yaratmaq və oyatmaq, məhdudiyyət vaxtına görə vəzifəni oyatmaq, bloklanmış çağırışları nüvə xarici iş parçacığına ötmək. Tamamlanma hadisələri çağıran tərəfin sürücüsü tərəfindən göndərilir, ona görə də eyni kernel həm həqiqi platforma sürücüləri üzərində, həm də saf yaddaşda deterministik test arx planında işləyə bilər.

## Əsas xüsusiyyətlər

- Yerdəllənmiş istinad sayğacı: 56 bayt vəzifə başlığı malik iş parçacığında adi sayğacdan istifadə edir; yalnız nüvələr arası klonlanmış oyatıcılar uzaq sayğacdan keçir, lokal oyatma, klonlama və azad etmə adi oxuma-yazmadır.
- Vəzifələr istinad saxlamır: nüvə kontekstindən törədilmiş vəzifələr yalnız mənsub olduqları iş parçacığını və kontekst nömrəsini qeyd edir; yaradılma və azad etmə istinad sayğacını bir dəfə azaldır; poçt qutusu bilet geri axanda nömrəyə görə axtarılır.
- Sıfır ayırmalı hazırlıq növbəsi: 2 KB sabit halqa birincili yaddaşda daimi saxlanılır; əlavə olaraq son oyatma yeri və vəzifə başlığı sahələrini təkrar istifadə edən invaziv taşma zənciri var, zirvə keçdikdən sonra növbə sabit işğala qayıtır.
- Sabit zaman zamanlama: dörd səviyyəli 64 yer bit xəritə zaman təkəri ümumi 4 KB tutur, növbəti məhdudiyyət vaxtı bit xəritəsinin fırlanması və sonlu sıfır sayı ilə bir dəfədə təyin olunur, boş yerlər tamamilə keçirilir.
- Boş yaddaşın geri qaytarılması: 1 Hz geri qaytarma qancığı dövr ilə irəliləyir; yer cədvəli, bufer hövüzü və ya sürücü bunun vasitəsilə boş fiziki yaddaşı qaytara bilər, ayrıca zamanlama vəzifəsi tələb olunmur.
- Tənecəli başlanğıc bloklama hövüzü: yalnız birinci bloklanmış vəzifə iş iş parçacığı yaradır, boş gözləmə sona çatdıqda iş parçacığı öz-özlüyündə çıxır, bloklama qabiliyyətindən istifadə etməyən nüvələrdə qalıq iş parçacığı qalmır.
- Sıralı bağlanma: icracı əvvəlcə kök oyatmanı bağlayır, sonra aktiv vəzifələri ləğv edir, zaman təkərini təmizləyir, iş iş parçacıklarını birləşdirir, sonda isə sürücünü azad edir; gecikmiş oyatmalar yalnız bağlanmış siqnalı hədəfləyir.

## Fayl düzülüşü

| Fayl                    | Məzmun                                                                                   |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Paket səviyyəsində xülasə və ictimai interfeys ixracı.                                   |
| `src/task.rs`           | Vəzifə başlığı, yerdəllənmiş istinad sayğacı, vəziyyət maşını və xam vəzifə sapı.        |
| `src/waker.rs`          | Cəng yollu oyatma cədvəli, ödənişli oyatıcı və nüvələr arası bilet poçt qutusu.          |
| `src/queue.rs`          | Hazırlıq halqası, taşma zənciri, əməkdaşlıq büdcəsi və nüvə konteksti.                   |
| `src/timer.rs`          | Zaman təkəri, yuxu və vaxt keçmə primitivləri, dövrü zamanlama və geri qaytarma qancığı. |
| `src/blocking.rs`       | Tələbə görə yaradılan, boş dövrdə çıxan bloklama iş parçacığı hövüzü.                    |
| `src/exec.rs`           | İcraçı dövrü, sistem saatı və bağlanma ardıcıllığı.                                      |
| `src/join.rs`           | Vəzifə birləşmə sapı və nəticə genişlənməsi.                                             |
| `src/error.rs`          | Vəzifə uğursuzluğu səbəbləri.                                                            |
| `examples/exec_loop.rs` | Tam nümayiş: törədilmiş vəzifə, imtina, zamanlama, bloklama və bağlanma zamanı təmizlik. |

## İstifadə və interfeys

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

Tam nümayiş üçün `examples/exec_loop.rs` faylına baxın, deterministik test arx planında işlədir.

## Interfeys

### İcraçı

`Executor<D, C = SystemClock>` bir nüvə kontekstini bir sürücü ilə bağlayır.

- `new`, `with_driver_clock`, `with_clock`: sırasıyla sistem saatı, sürücünün öz saatı və ya istənilən saat ilə qurmaq.
- `driver`, `ctx`, `local_wake`, `enter`: sürücünü, nüvə kontekstini, dövrü oyatma sapını almaq və ya kontekstə daxil olmaq.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: vəzifə törətmək, bloklanmış fənləri təqdim etmək, hövüz yaratılmazdan əvvəl onun konfiqurasiyasını qurmaq.
- `register_reclaim`, `unregister_reclaim`: 1 Hz geri qaytarma qancığını əlavə və silmək.
- `block_on`: kök future-ni idarə edir. Hər turda əvvəl nüvələr arası tiketlər təmizlənir, zaman təkəri və geri qaytarma ritmi irəlilədilir, bir əməkdaşlıq büdcəsi turu icra olunur; tək nüvə sürətli yolu yerli növbədə, gözləyən tiketlərdə və ya kök ayıltmada iş qaldıqda birbaşa növbəti tura keçir, yalnız üçü birdən boş olduqda gözləməyə keçir. Təyinat olmadıqda və sürücünün `has_dirty_reclaim()` funksiyası yalan qayıtdıqda `None` ötürülərək sonsuz bloklayır, əks halda ən yaxın son müddətə qədər məhdud gözləyir. Yerli boş növbə yoxlaması yalnız uzunluq sayğını oxuyur, hazıq halqasını skan etmir. Öz idarə etdiyi future daxilində yenidən girmə birbaşa xəta verir.
- `Clock` və `LocalSpawn` tədbiq olunur; məhv etmə sabit ardıcıllıqla siqnalı bağlayır, vəzifələri ləğv edir, iş iş parçacıklarını birləşdirir və sürücünü azad edir.

`SystemClock` `Instant`-ı təməl götürür, oxunma təkartımlı nanosaydır və sistem yuxu vaxtını istisna edir.

### Nüvə konteksti və vəzifələr

`CoreContext` hazırlıq növbəsini, aktiv vəzifə cədvəlini, zaman təkərini, nüvələr arası bilet poçt qutusunu və bloklama hövüzünü saxlayır.

- `new`, `with_now_ns`: sıfırdan və ya verilmiş oxunmadan yaratmaq.
- `enter`: qoruyucu məhv olana qədər kontekstə daxil olmaq; `spawn` vəzifə törətmək.
- `drive_budget`, `drive_until_idle`, `drain_remote`: bir əməkdaşlıq büdcəsi icra etmək, boş qədər işlətmək və ya yalnız uzaq biletləri emal etmək.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: zaman xəttini irəli salmaq və sorğulamaq.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue` sıfır ayırmalı hazırlıq növbəsidir; `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` və uzunluq sorğusu təqdim edir; `drive_budget` `DriveStat { polled, has_more }` qaytarır. Sabit forma sabitlər `L1_RING_CAP`, `LIFO_STREAK_MAX` və `COOP_BUDGET` ilə təsvir olunur.

`spawn_local` və `try_spawn_local` hazırda daxil olunan kontekstə vəzifə törədir, `yield_now` bir dəfə imtina edir və yenidən planlaşdırmanı FIFO tərəfinə ötürür. `RawTask` və `LocalWakeHandle` vəzifə səviyyəsində planlaşdırma, ləğv, oyatma və birləşmə təqdim edir; `TaskSched` vəzifənin daşıdığı planlaşdırıcı müqavidəsidir, `TaskHdr` sabit 56 bayt vəzifə başlığıdır, `current_owner_id` hazırda iş parçacığının malik nömrəsini qaytarır.

`JoinHandle<T>` `Future<Output = io::Result<T>>` tədbiq edir; `is_finished`, `cancel`, `detach` və `abort` təqdim edir. `JoinResultExt` nəticə üzərində `exec_error`, `is_cancelled`, `is_panicked` və `unwrap_or_cancel` təqdim edir, ləğv və panikanı fərqli şəkildə işlətməyə imkan verir.

### Zamanlama

`TimerWheel` dörd səviyyəli bit xəritə zaman təkəri olmaqla; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` quraşdırma, geri alma, irəli salma və sorğuları əhatə edir; `TOTAL_SLOT`, `WHEEL_SPAN` və `NS_PER_TICK` onun sabit qaliblərini təsvir edir.

`sleep` və `sleep_until` daxili `TimerNode` daşıyan `Sleep` qaytarır, yaddaş ayırmır; `timeout` və `timeout_at` `Timeout<F>` qaytarır, vaxt keçmədə `Elapsed` hesabat verir; `interval` `Interval` qaytarır, `tick` dövrə görə irəliləyir və toplanmış addımları keçirir. `Deadline` `Instant` və ya nanosay oxunmasını qəbul edir.

`register_reclaim`, `try_register_reclaim` və `unregister_reclaim` kontekstə daxil olan 1 Hz geri qaytarma qancığını idarə edir, dövr `RECLAIM_INTERVAL_NS`-dir; `TimerStat { fired, reclaimed }` bir irəli salmada təxirə düşən nöqtə sayını və icra olunan qancıq sayını hesabat verir.

### Bloklama hövüzü

`BlockingPool` yalnız birinci `spawn`-da birinci iş iş parçacığını yaradır; `idle_timeout`-dan çox boş qalan iş parçacığı öz-özlüyündə çıxır.

- `new`, `with_wake`: dövrü oyatma mənbəsi olmadan və ya onunla yaratmaq.
- `spawn`: fənləri təqdim edib `BlockingHandle<R>` qaytarmaq.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: sayğı müşahidə etmək və ya hövüzü bağlamaq.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: suyu səviyyə `DEFAULT_MAX_THREAD`, suyu boş `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle` `Future<Output = io::Result<R>>` tədbiq edir; `is_finished`, `cancel` və `abort` təqdim edir; sap atıldıqda vəzifə ləğv olunur.
- `spawn_blocking` və `try_spawn_blocking`: hazırda daxil olunan kontekstə fənləri təqdim etmək.

### Nüvələr arası oyatma və xətalar

`WakeDrainQueue` malik iş parçacığı tərəfindəki bilet poçt qutusudur; `set_remote_wake` dövrü oyatma mənbəsini quraşdırır; `WakeReturn` uzaq iş parçacığına ötürülən istehsalçı sapıdır; `WakerRef` ödənişli və sayğacı artırmayan oyatıcıdır.

Hər nüvə kontekstinin poçt qutusu malik iş parçacığı və kontekst nömrəsi ilə parçalı qeydiyyatda qeydə alınır; vəzifə biletini qaytaranda nömrəyə görə istehsalçı sapı alınır. Poçt qutusu bağlandıqda qeydiyyatdan çıxarılır; gecikmiş biletləri göndərən tərəf yerində azad edir.

`ExecError` vəzifənin ləğvini, vəzifə panikasını, icracının olmamasını və icracının bağlanmasını fərqləndirir və `std::io::Error`-ə çevrilə bilər.

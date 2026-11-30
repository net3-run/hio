[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_exec

hio'nun tek çekirdekli zamanlama çekirdeği. Bir işletim sistemi thread'i bir yürütme çekirdeğini tek başına işgal eder; görevler, hazır kuyruğu, zaman çarkı ve bloklu havuz bu thread'e aittir. Zamanlama sıcak yolunda kilit kullanılmaz ve atomik talimat yayılmaz.

Üst katmana üç şey sağlar: görev oluşturma ve uyandırma, son kullanım tarihine göre görev uyandırma ve bloklayan çağrıları çekirdek dışı thread'lere devretme. Tamamlanma olayları çağıran tarafın sürücüsü tarafından iletilir; bu sayede aynı çekirdek hem gerçek platform sürücülerinde hem de saf bellek tabanlı deterministik test arka uçlarında çalışabilir.

## Çekirdek Özellikler

- Önyargılı referans sayacı: 56 baytlık görev başlığı sahip thread tarafından sıradan sayaçla kullanılır; yalnızca çekirdekler arası klonlanmış uyandırıcılar uzak sayaca yönlendirilir. Yerel uyandırma, klonlama ve serbest bırakma sıradan okuma/yazma işlemleridir.
- Görev referans tutmaz: çekirdek bağlamından türetilen görev yalnızca ait olduğu thread ve bağlam numarasını kaydeder; oluşturma ve serbest bırakma aşamalarında referans sayacı birer kez azaltılır. Gelen kutusu ancak bilet geri döndüğünde numara ile aranır.
- Sıfır ayırmalı hazır kuyruk: 2 KB'lık sabit halka birinci seviye önbellekte kalıcıdır; ayrıca son uyandırma yuvası ve görev başlığı alanlarını yeniden kullanan invaziv taşma bağlı listesi bulunur. Zirve geçtikten sonra kuyruk sabit boyuta döner.
- Sabit süreli zamanlama: dört seviyeli 64 yuva bit haritası zaman çarkı toplam 4 KB kaplar; bir sonraki son kullanım tarihi bit haritası döndürme ve sonda sıfır sayımıyla bir seferde hesaplanır, boş yuvaların tümü atlanır.
- Boş bellek geri kazanımı: 1 Hz'lik geri kazanım kancası döngüyle birlikte ilerletilir; yuva tablosu, tampon havuzu veya sürücü bu kanca sayesinde boş fiziksel belleği iade edebilir, ayrı bir zamanlanmış göreve gerek yoktur.
- Tembel başlatmalı bloklu havuz: yalnızca ilk bloklayan görev çalışma thread'i oluşturur; boşta zaman aşımına uğrayan thread'ler kendi kendine çıkar. Bloklu kapasite kullanılmamış çekirdeklerde thread artığı kalmaz.
- Düzenli kapatma: Yürütücü önce kök uyandırmayı kapatır, ardından aktif görevleri iptal eder, zaman çarkını boşaltır, çalışma thread'lerini birleştirir ve son olarak sürücüyü serbest bırakır. Geç gelen uyandırmalar yalnızca kapatılmış sinyale düşer.

## Dosya Düzeni

| Dosya                   | İçerik                                                                                  |
| ----------------------- | -------------------------------------------------- |
| `src/lib.rs`            | Paket düzeyi genel bakış ve genel arayüz dışa aktarımı.                                 |
| `src/task.rs`           | Görev başlığı, önyargılı referans sayacı, durum makinesi ve ham görev tutamacı.         |
| `src/waker.rs`          | Çift yollu uyandırma tablosu, ödünç uyandırıcı ve çekirdekler arası bilet gelen kutusu. |
| `src/queue.rs`          | Hazır halka, taşma bağlı listesi, işbirlikçi bütçe ve çekirdek bağlamı.                 |
| `src/timer.rs`          | Zaman çarkı, uyku ve zaman aşımı ilkelere, döngüsel zamanlama ve geri kazanım kancası.  |
| `src/blocking.rs`       | İhtiyaca göre oluşturulan, boşta çıkışı olan bloklu thread havuzu.                      |
| `src/exec.rs`           | Yürütücü döngüsü, sistem saati ve kapatma sırası.                                       |
| `src/join.rs`           | Görev birleştirme tutamacı ve sonuç genişletmesi.                                       |
| `src/error.rs`          | Görev başarısızlık nedenleri.                                                           |
| `examples/exec_loop.rs` | Tam demo: görev türetme, devretme, zamanlama, bloklu işlemler ve kapatmada temizlik.    |

## Kullanım ve Arayüz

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

Tam demo `examples/exec_loop.rs` dosyasındadır; deterministik test arka ucunda çalışır.

## Arayüz

### Yürütücü

`Executor<D, C = SystemClock>`, bir çekirdek bağlamını bir sürücüyle birlikte bağlar.

- `new`, `with_driver_clock`, `with_clock`: sırasıyla sistem saati, sürücünün kendi saati veya herhangi bir saatle oluşturulur.
- `driver`, `ctx`, `local_wake`, `enter`: sürücü, çekirdek bağlamı, döngü uyandırma tutamacı geri alınır veya bağlama girilir.
- `spawn`, `spawn_blocking`, `set_blocking_cfg`: görev türetme, bloklu kapatma fonksiyonu gönderme ve havuz oluşturulmadan önce yapılandırmasını ayarlama.
- `register_reclaim`, `unregister_reclaim`: 1 Hz geri kazanım kancası ekler veya kaldırır.
- `block_on`: Kök future'ü ilerletir. Her turda önce çekirler arası biletleri boşaltır, zaman tekerleğini ve geri dönüşüm ritmini ileri taşır, bir tur işbirlikçi bütçe yürütür; tek çekirdek hızlı yol, yerel kuyrukta, bekleyen biletlerde veya kök uyanmalarında hâlâ iş varsa doğrudan bir sonraki tura geçer, yalnızca üçünün de boş olması durumunda bekler. Zamanlayıcı yoksa ve sürücünün `has_dirty_reclaim()` değeri sahte ise `None` geçirilerek sınırsız blokaj, aksi hâlde en yakın bitiş süresine göre sınırlı bekleme yapılır. Yerel boş kuyruk kontrolü yalnızca uzunluk sayacını okur, hazır halkayı taramaz. Kendi sürdüğü future içinde yeniden giriş doğrudan hata verir.
- `Clock` ve `LocalSpawn` uygular; bozunma işlemi sabit sırada sinyali kapatır, görevleri iptal eder, çalışma thread'lerini birleştirir ve sürücüyü serbest bırakır.

`SystemClock`, `Instant`'ı başlangıç noktası olarak kullanır; okumalar monoton nanosaniye cinsindendir ve sistem uykusu süresini dışlar.

### Çekirdek Bağlamı ve Görevler

`CoreContext`, hazır kuyruğu, aktif görev tablosu, zaman çarkı, çekirdekler arası bilet gelen kutusu ve bloklu havuzu tutar.

- `new`, `with_now_ns`: sıfırdan veya verilmiş okumayla oluşturur.
- `enter`: gardiyan bozunana kadar bağlama girer; `spawn` görev türetir.
- `drive_budget`, `drive_until_idle`, `drain_remote`: bir tur işbirlikçi bütçe çalıştırır, boşta kalana kadar sürer veya yalnızca uzak biletleri işler.
- `advance_time`, `now_ns`, `next_deadline_ns`, `next_wakeup_ns`, `set_clock_anchor`: zaman çizelgesini ilerletir ve sorgular.
- `register_reclaim`, `unregister_reclaim`, `set_remote_wake`, `set_blocking_cfg`, `spawn_blocking`, `blocking_worker_cnt`, `has_blocking_pool`, `has_active`, `ready`, `wake_sink`, `shutdown_active`.

`ReadyQueue`, sıfır ayırmalı hazır kuyruktur; `push_fifo`, `push_lifo`, `pop_fifo`, `pop`, `clear` ve uzunluk sorgusu sağlar; `drive_budget`, `DriveStat { polled, has_more }` döndürür. Sabit şekil, `L1_RING_CAP`, `LIFO_STREAK_MAX` ve `COOP_BUDGET` sabitleriyle tanımlanır.

`spawn_local` ve `try_spawn_local`, geçerli bağlama görev türetir; `yield_now` bir kez devreder ve yeniden sıralamayı FIFO ucuna bırakır. `RawTask` ve `LocalWakeHandle`, görev düzeyinde zamanlama, iptal, uyandırma ve birleştirme sağlar; `TaskSched`, görevin taşıdığı zamanlayıcı sözleşmesidir, `TaskHdr` sabit 56 baytlık görev başlığıdır, `current_owner_id` mevcut thread'in sahip numarasını döndürür.

`JoinHandle<T>`, `Future<Output = io::Result<T>>` uygular; `is_finished`, `cancel`, `detach` ve `abort` sağlar. `JoinResultExt`, sonuç üzerinde `exec_error`, `is_cancelled`, `is_panicked` ve `unwrap_or_cancel` sunarak iptal ile paniğin ayrıştırılmasına olanak tanır.

### Zamanlama

`TimerWheel`, dört seviyeli bit haritası zaman çarkıdır; `new`, `arm`, `disarm`, `advance_into`, `clear`, `next_expiration`, `next_deadline_ns` montaj, geri alma, ilerletme ve sorgulama işlemlerini kapsar; `TOTAL_SLOT`, `WHEEL_SPAN` ve `NS_PER_TICK` sabit ölçekteki kademesini tanımlar.

`sleep` ve `sleep_until`, gömülü `TimerNode` içeren `Sleep` döndürür, bellek ayırmaz; `timeout` ve `timeout_at`, `Timeout<F>` döndürür, zaman aşımında `Elapsed` raporlar; `interval`, `Interval` döndürür, `tick` periyodik olarak ilerler ve birikmiş atımları atlar. `Deadline`, `Instant` veya nanosaniye okuması kabul eder.

`register_reclaim`, `try_register_reclaim` ve `unregister_reclaim`, bağlama giren 1 Hz geri kazanım kancalarını yönetir; periyot `RECLAIM_INTERVAL_NS`'dir. `TimerStat { fired, reclaimed }`, bir ilerletmede tetiklenen düğüm sayısı ve çalıştırılan kanca sayısını raporlar.

### Bloklu Havuz

`BlockingPool`, ilk `spawn`'da birinci çalışma thread'ini oluşturur; boşta `idle_timeout` kadar bekleyen thread'ler kendi kendine çıkar.

- `new`, `with_wake`: uyandırma kaynağı olmadan veya uyandırma kaynağıyla birlikte oluşturur.
- `spawn`: kapatma fonksiyonu gönderir ve `BlockingHandle<R>` döndürür.
- `worker_cnt`, `idle_cnt`, `pending_cnt`, `shutdown`: sayacı gözlemleyin veya havuzu kapatın.
- `BlockingCfg { max_thread, idle_timeout, stack_size }`: varsayılan üst sınır `DEFAULT_MAX_THREAD`, varsayılan boşta bekleme `DEFAULT_IDLE_TIMEOUT`.
- `BlockingHandle`, `Future<Output = io::Result<R>>` uygular; `is_finished`, `cancel` ve `abort` sağlar, tutamacı atmak görevi iptal eder.
- `spawn_blocking` ve `try_spawn_blocking`: geçerli bağlama kapatma fonksiyonu gönderir.

### Çekirdekler Arası Uyandırma ve Hatalar

`WakeDrainQueue`, sahip thread tarafındaki bilet gelen kutusudur; `set_remote_wake` döngü uyandırma kaynağını yükler; `WakeReturn`, uzak thread'e verilen üretici tutamacıdır; `WakerRef`, ödünç alınan ve sayacı artırmayan uyandırıcıdır.

Her çekirdek bağlamının gelen kutusu, sahip thread ve bağlam numarasıyla dilim kayıt defterinde kaydedilir; görev, bilet geri döndüğünde numara ile üretici tutamacını alır. Gelen kutusu yalnızca kapatıldığında kayıttan düşer; geç gelen biletleri gönderen taraf yerinde serbest bırakır.

`ExecError`, görev iptali, görev panik, yürütücü eksikliği ve yürütücü kapatılmış durumlarını ayırt eder ve `std::io::Error`'a dönüştürülebilir.

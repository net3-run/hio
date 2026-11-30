[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

hio çalışma zamanının çekirler arası iletişim katmanı; paylaşılan bellek çok çekirdekli ve iş parçacığına bağlı çalışma zamanı için tasarlanmıştır. Her çekirdek çifti için yönlü tek üretici tek tüketici (SPSC) kanalı, her çekirdek için dış üreticilerin eşzamanlı yazabileceği bir gelen kutusu sürdürür ve çekirler arası uyandırmayı üç durumlu uyku kenarıyla koordine eder.

Kanal ve gelen kutuları üzerinde iki alt sistem sunar: `SockDispatcher`, dinleme tarafında alınan henüz bağlanmamış soketleri yük dağıtımına göre çekirdeklere dağıtır; `SpawnHub`, çekirdek başına gelen kutusu oluşturup worker ile client olarak böler, `SpawnClient::spawn_on` `!Send` future'ü belirtilen çekirdekte çalıştırılmak üzere teslim eder. Her iki yol da yalnızca sahipliği devreder, görev durumu paylaşmaz.

## Temel Özellikler

- Tembel atanmış yönlü SPSC matrisi: `MeshSpscMatrix::new(core_cnt, ring_cap)` yalnızca `core_cnt²` adet `CachePad<LazySpscRing<T>>` başlığı ayırır, slot dizileri ilk yazımda ayrılır. İletişim kurulmamış yönlü çiftler ve kullanılmamış çaprazal elemanlar slot belleği işgal etmez. `CachePad`, x86_64 ve aarch64 üzerinde 128 bayt hizalıdır; komşu yönlü çiftler arasında önbellek satırı çakışması olmaz. Matris `!Sync`'tür, `split` çekirdek başına benzersiz bir `CoreEndpoint` çıkarır; uçlar `Send` ama `!Sync`'tir, böylece her halka yalnızca tek üretici ve tek tüketici iş parçacığıyla çalışması garanti edilir.
- İsraflı MPSC gelen kutusu: `MpscInbox<T>`, her değer için bir `#[repr(C)]` zarf ayrır; bağlantı düğümü sıfır. alanda bulunur, bu nedenle bir sıraya alma işlemi yalnızca bir kutulama ayırma ve bir bekleme-olmayan `swap` demektir. Sıraya alma önce bekleyen sayacı artırıp ardından bağlantıyı yayımlar; uyku kenarındaki yeniden sorgulama bağlantı halindeki elemanı kaçırmez; tüketici tarafındaki `try_pop`, `PopRes::Busy` ile karşılaştığında geri çekilme (backoff) kullanır, boşda döngüye girmemez. Üretici `MpscPush<'_, T>` üzerinden yazar; gelen kutusu kendisi `!Sync` kalır, tek tüketici kısıtı geçerlidir.
- Üç durumlu uyku kenarı uyandırma: `CoreWakeGate<R>`, `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED` üç durumuyla tarafları koordine eder. Üretici önce mesajı yayımlar, `light_barrier` çalıştırıp durumu okur; yalnızca `CORE_SLEEPING -> CORE_NOTIFIED` bu dar kenar geçişinde `RemoteWake` çağrılarak çekirdeğe girilir. Tüketici `prepare_sleep` ile önce uyku durumuna geçer, `heavy_barrier` çalıştırır, ardından kuyruğu yeniden sorgular; yalnızca gerçekten iş yoksa askıya alınmaya izin verilir; askıdan dönüşte `finish_sleep` çağrılır. `WakeMatrix<R>`, her çekirdek için bağımsız bir önbellek satırı hizalı kapı saklar; `new` ile bağımsız durum kurabilir, `new_with_state` ile yürütücünün `CoreState`'ını paylaşabilir.
- `!Send` future'ü uzaktan çalıştırma: `SpawnClient::spawn_on` kısıtları `F: AsyncFnOnce() -> T + Send + 'static` ve `T: Send + 'static`'tir; kapatma ortamı ve çıktısı işlerler arası taşınmalı, kapatmanın hedef çekirdekte oluşturduğu future `!Send` olabilir ve `Rc`, `Cell`, `RefCell` tutabilir. Hedef çekirdek, iş parçacığı `CoreContext`'e girdikten sonra kapatmayı çalıştırır ve future'ü `try_spawn_local` ile zamanlar; panic yakalanıp `MeshError::TaskPanicked`'a dönüştürülür. Sonuç, `RemoteJoinHandle<T>` üzerinden döner; bu sap tek değerli atomik slot temelindedir ve özgün çekirdekte, üçüncü çekirdekte ya da dış yürütücüde beklenebilir; sapı atmak yalnızca beklemeden vazgeçer, görevi iptal etmez.
- Soket dağıtımı: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)`, çekirdek sayısı, halka kapasitesi, uyandırma matrisi ve seçim politikasını sabitler; `split`, çekirdek başına bir `SockCorePort`, paylaşılan `Arc<CoreLoadTable>` ve `Arc<WakeMatrix<R>>` döndürür. `CoreLoadTable`, çekirdek başına önbellek satırı hizalı bir `AtomicU32` içerir; `SelectPolicy::PowerOfTwo` yalnızca iki gevşek okuma yapıp hedefi sabit sürede seçer, `RoundRobin` porta özel imleç kullanır, `LeastLoaded` doğrusal tarama yapar. Her dağıtımda önce `OwnedConnGuard::acquire` hedef yük slotunu kaplar; halka dolu, iptal ya da kapatma durumunda zarfın yıkımıyla otomatik geri alınır. Hedef çekirdek, `try_recv_from` veya `drain_inbox` ile `AdoptedSock<S>` alır; soket canlıyken yük sayacı korunur, koruyucu bırakıldığında o çekirdeğin sayacı bir azaltılır, başka bağlantı yoksa sıfırlanır.

## Modül Yapısı

- `src/lib.rs`: Modül bildirimleri, crate kök yeniden dışa aktarma, crate düzeyi belgelendirme ve genel lint kısıtları.
- `src/error.rs`: `MeshError` başarısız dalları ve `Result<T>` takma adı.
- `src/spsc.rs`: `MeshSpscMatrix` ve çekirdek başına uç `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` ve üretici sapı `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` üç durumlu kenarı ve `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` ve tek değerli geri bildirim slotu.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ve `SelectPolicy`.
- `examples/spawn_dispatch.rs`: `!Send` future'ü uzaktan çalıştırma ve çekirdek başına soket dağıtımının tam örneği.

## Kullanım Örneği

Aşağıdaki tam çalıştırılabilir örnek, `examples/spawn_dispatch.rs` dosyasına karşılık gelir:

```rust
//! Run a `!Send` future on a worker core and dispatch sockets across mesh cores.

use std::{
  cell::Cell,
  error::Error,
  future::Future,
  io,
  net::SocketAddr,
  pin::pin,
  rc::Rc,
  sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc::{Receiver, Sender, channel},
  },
  task::{Context, Poll, Wake, Waker},
  thread,
};

use hio_exec::CoreContext;
use hio_mesh::{RemoteJoinHandle, SelectPolicy, SockDispatcher, SpawnHub, SpawnWorker, WakeMatrix};
use hio_trait::RemoteWake;

/// Worker core that receives the remote spawn.
const SPAWN_CORE: usize = 0;

/// Sockets handed to the dispatcher.
const CONN_CNT: usize = 16;

/// Cores covered by the dispatcher.
const CORE_CNT: usize = 3;

/// Ring capacity: every dispatched socket fits without a queue-full rollback.
const RING_CAP: usize = CONN_CNT;

/// Jobs and tasks drained per worker turn.
const BUDGET: usize = 32;

/// Mock linear socket: not `Copy`, so dispatch moves it like a real descriptor.
struct MockUnboundSock {
  /// Unique identifier standing in for a file descriptor.
  fd_id: usize,
}

/// Deterministic peer address derived from the socket identifier.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Wake handle backed by an unbounded channel.
///
/// A wake sent between the sleep recheck and the park stays queued, so the
/// worker never blocks on a notification that already happened.
#[derive(Clone)]
struct ParkWake {
  /// Signals the parked worker.
  tx: Sender<()>,
}

impl ParkWake {
  /// Creates a handle together with the receiver owned by the worker.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Creates a handle for a core that never parks.
  fn detached() -> Self {
    Self::new().0
  }
}

impl RemoteWake for ParkWake {
  fn wake(&self) -> io::Result<()> {
    let _ = self.tx.send(());
    Ok(())
  }
}

/// Local task waker that unparks the awaiting thread.
struct ThreadWake {
  /// Thread blocked in `block_on`.
  thread: thread::Thread,
}

impl Wake for ThreadWake {
  fn wake(self: Arc<Self>) {
    self.thread.unpark();
  }

  fn wake_by_ref(self: &Arc<Self>) {
    self.thread.unpark();
  }
}

/// Drives `fut` on the calling thread until it completes.
fn block_on<F: Future>(fut: F) -> F::Output {
  let waker = Waker::from(Arc::new(ThreadWake {
    thread: thread::current(),
  }));
  let mut cx = Context::from_waker(&waker);
  let mut fut = pin!(fut);
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
    thread::park();
  }
}

/// Drains spawn jobs and local tasks for one core until `stop` is set.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` runs queued jobs, then rechecks the inbox and local queue
    // under the sleep gate's full barrier before arming the park.
    let may_park = worker
      .run_step(BUDGET, || !ctx.ready().borrow().is_empty())
      .expect("run step");
    ctx.drive_budget(BUDGET);
    if may_park {
      if ctx.ready().borrow().is_empty() {
        let _ = park_rx.recv();
      }
      worker.finish_sleep().expect("finish sleep");
    }
  }
}

/// Runs a `!Send` future on `SPAWN_CORE` and awaits its result.
fn spawn_demo() -> Result<(), Box<dyn Error>> {
  let (park, park_rx) = ParkWake::new();
  let wake = WakeMatrix::new(vec![park.clone()])?;
  let (worker_li, client) = SpawnHub::new(wake).split();
  let worker = worker_li.into_iter().next().expect("one worker");
  let stop = Arc::new(AtomicBool::new(false));
  let worker_stop = Arc::clone(&stop);
  let join = thread::spawn(move || run_core(worker, park_rx, worker_stop));

  let caller = thread::current().id();
  let handle: RemoteJoinHandle<u32> = client.spawn_on(SPAWN_CORE, async move || {
    // The two `Rc<Cell>` locals make the future `!Send`; both are created and
    // used on the worker core, never on the calling thread.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Releasing the parked worker lets its loop observe the stop flag.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Dispatches mock sockets with power-of-two choices and checks load release.
fn dispatch_demo() -> Result<(), Box<dyn Error>> {
  let remote_li: Vec<ParkWake> = (0..CORE_CNT).map(|_| ParkWake::detached()).collect();
  let wake = WakeMatrix::new(remote_li)?;
  let dispatcher = SockDispatcher::<MockUnboundSock, ParkWake>::new(
    CORE_CNT,
    RING_CAP,
    wake,
    SelectPolicy::PowerOfTwo,
  )?;
  let (mut port_li, load_table, _wake) = dispatcher.split();

  // Core 0 plays the acceptor: every socket is placed by the power-of-two
  // policy and moved through the directed ring of its target core.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Every port drains the sockets addressed to its own core.
  let mut held_li = Vec::with_capacity(CONN_CNT);
  for port in &mut port_li {
    let core = port.core_id();
    let before = held_li.len();
    port.drain_inbox(&mut held_li, usize::MAX);
    for adopted in &held_li[before..] {
      assert_eq!(adopted.core(), core, "a socket landed on the wrong core");
      assert_eq!(adopted.peer_addr, addr_for(adopted.sock.fd_id));
    }
  }
  assert_eq!(held_li.len(), CONN_CNT);
  assert_eq!(load_table.total(), CONN_CNT as u64);

  // Dropping the adopted sockets releases every guard and zeroes the table.
  drop(held_li);
  assert_eq!(load_table.total(), 0);
  Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
  spawn_demo()?;
  dispatch_demo()?;
  Ok(())
}
```

## Tasarım Arka Planı

Çekirler arası iletişim için iki yaygın yaklaşım vardır: küresel bir kuyruk paylaşmak ya da her çekirdek çifti için bağımsız kanal kurmak. Ortak kuyruk küresel senkronizasyon gerektirir; çekirdek arttıkça çakışma ağırlaşır. Bağımsız kanallar çakışmayı tek çekirdek çiftiyle sınırlar, ancak `core_cnt²` halka için slot belleği gerçek iletişim hacminin çok ötesine geçebilir. `hio_mesh`, bağımsız kanallara ait kilit-basma (lock-free) özelliğini korurken slot ayırmasını ilk yazıma erteler: sabit maliyet yalnızca `core_cnt²` halka başlığı ve `core_cnt` uyandırma kapısıdır; değişken maliyet aktif yönlü çiftlerle birlikte artar. Boşta çekirdek çiftleri ne slot ayırır ne de önbellek satırı çakışması yaratır.

Uyku kenarı tasarımı, taraflar arasındaki maliyet asimetrisine yönelik yapılmıştır. Üretici, her mesajda yalnızca bir kez `light_barrier` çalıştırıp bir kez durumu okur; çalışıyor ya da bildirilmiş hedefte sistem çağrısı tetiklenmez; tüketici, her askıya almada yalnızca bir kez `heavy_barrier` çalıştırır ve uyku durumuna geçtikten sonra kuyruk yeniden sorgulamayı kullanarak kayıp uyandırma penceresini kapatır. Yalnızca gerçekten `CORE_SLEEPING -> CORE_NOTIFIED` geçişini gerçekleştiren mesaj arka plan uyandırmayı çağırır; böylece yüksek akış yolları kullanıcı alanında kalır, yalnızca boşta yol çekirdek maliyeti öder. Kapılar çekirdek başına bağımsız önbellek satırına yerleştirilir; bir üreticinin bildirimi komşu çekirdeklerin uyku durumunu geçersiz kılmaz.

Soket yerleştirme, ikili rastgele seçim kullanır: her seferinde yalnızca iki çekirdeğin gevşek sayaçları okunur ve daha hafif olanı seçilir; küresel kilit gerekmez, tüm çekirdeklerin atomik anlık görüntüsü de gerekmez. `CoreLoadTable` sayaçları birbirinden bağımsızdır; seçim sonucu yalnızca yerleştirme ipucudur, senkronizasyon noktası değildir. Gerçek doğruluk `OwnedConnGuard` tarafından garanti edilir; halka dolu, iptal ya da kapatma durumunda zarfın yıkımıyla tam olarak bir kaplama geri alınır. Seçici durumu porta bağlı olarak kendi çekirdeğinde kalır; `PowerOfTwo` ve `RoundRobin` sabit süredir, `LeastLoaded` doğrusal taramadır.

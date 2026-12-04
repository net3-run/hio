# hio_mesh

hio çalışma zamanı için çekirler arası iletişim katmanı; ortak bellek çok çekirdekli ve iş parçacığına bağlı çalışma zamanlarına yöneliktir. Her çekirdek çifti için yönlü tek üretici tek tüketici bir kanal, her çekirdek için harici üreticilerin eşzamanlı yazma yapabildiği bir gelen kutusu ve çekirler arası uyandırmayı koordine eden bir uyku kenarı sürdürür

Kanallar ve gelen kutuları üzerinde üç alt sistem sunar: `SockDispatcher` dinleme tarafında alınan bağlı olmayan soketleri yüke göre çekirdekler arasında dağıtır; `SpawnHub` çekirdek bazında gelen kutusu oluşturur ve worker ile client'a böler, `SpawnClient::spawn_on` bir `!Send` future'ı belirtilen çekirdekte çalıştırmak için iletir; `Sharded<T>` her çekirdek için ayrı bir iş parçacığında bir `!Send` hizmet örneği tutar ve çekirler arası çağrı girişi sağlar. Tüm bu yollar yalnızca sahiplik aktarımı yapar, görev durumu paylaşmaz

## Temel Özellikler

- Tembel atanmış yönlü SPSC matrisi: `MeshSpscMatrix::new(core_cnt, ring_cap)` yalnızca `core_cnt²` adet `CachePad<LazySpscRing<T>>` başlığı ayırır, slot dizileri ilk yazımda ayrılır. İletişim kurulmamış yönlü çiftler ve kullanılmamış çaprazal elemanlar slot belleği işgal etmez. `CachePad`, x86_64 ve aarch64 üzerinde 128 bayt hizalıdır; komşu yönlü çiftler arasında önbellek satırı çakışması olmaz. Matris `!Sync`'tür, `split` çekirdek başına benzersiz bir `CoreEndpoint` çıkarır; uçlar `Send` ama `!Sync`'tir, böylece her halka yalnızca tek üretici ve tek tüketici iş parçacığıyla çalışması garanti edilir.
- Bloklara ayrılmış kutulu olmayan MPSC gelen kutusu: `MpscInbox<T>` değerleri doğrudan `hio_queue::MpscSeg<T>` ile tutar, ilk enfilere alma öncesinde bellek ayırmaz, kararlı trafik 64 slotluk bloklarda yeniden kullanılır ve iki yedek blok saklanır, artık her mesaj için kutulama yapılmaz. Enfilere alma önce `pending_cnt.fetch_add(1, Release)` çağırır, ardından değeri yazar; uyku kenarındaki yeniden denetim yayımlanmakta olan öğeyi kaçırma ihtimalını ortadan kaldırır; `try_pop` öğeyi aldıktan sonra `fetch_sub(1, AcqRel)` yapar, yer ayrılmış ancak yayınlanmamış öğeyle karşılaşınca boş döngü yerine geri çekilir, `trim_spare` yedek blokları iade edebilir. Üretici `MpscPush<'_, T>` üzerinden yazar, gelen kutusunun kendisi `!Sync` olarak kalır ve tek tüketici kısıtı geçerlidir
- Uyku kenarı uyandırma: `CoreWakeGate<R>` `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED` dört durumuyla tarafları koordine eder, durum makinesi `hio_queue::SleepGate`'i yeniden kullanır ve çalıştırıcı ile diğer hio bileşenleriyle aynı Dekker kenarını kapatır. Üretici önce mesajı yayımlar, `light_barrier` çalıştırıp durumu okur; yalnızca `CORE_SLEEPING -> CORE_PENDING` bu dar kenar `RemoteWake` çağrısı yapıp çekirdeğe girer, arka uç kabul ettikten sonra `CORE_NOTIFIED` konur. `CORE_PENDING` durumuna takılan üretici bu devralmanın tamamlanmasını bekler, ulaşılmamış devralmayı bildirilmiş saymaz; uyandırma başarısız olursa kenar `CORE_SLEEPING` durumuna geri döner, sonraki üretici (veya çağırıcı yeniden denemesi) uyandırmayı yeniden başlatır. Tüketici `prepare_sleep` önce uyku durumuna geçer (bu işlem tüm işlem yazma tamponlarını yeniler), ardından kuyruğu yeniden denetler, gerçekten iş yoksa askıya alınmasına izin verir; askıdan döndükten sonra `finish_sleep` çağrılır. `WakeMatrix<R>` her çekirdek için bağımsız bir önbellek satırı hizalı kapı saklar, `new` ile bağımsız olarak kurulabilir veya `new_with_state` ile çalıştırıcının `CoreState`'ini paylaşabilir
- Uzak `!Send` future çalıştırma: `SpawnClient::spawn_on` kısıtlamaları `F: AsyncFnOnce() -> T + Send + 'static` ve `T: Send + 'static`'tır, kapanım ortamı ve çıktı iş parçacıkları arasında geçmeli, kapanımın hedef çekirdekte oluşturduğu future `!Send` olabilir, `Rc`, `Cell`, `RefCell` tutabilir. Hedef çekirdek, iş parçacığı `CoreContext`'e girdikten sonra kapanımı çalıştırır ve future'ı `try_spawn_local` ile zamanlar; panic yakalanır ve `MeshError::TaskPanicked`'a dönüştürülür. Sonuç `RemoteJoinHandle<T>` ile döndürülür, bu tutamaç `hio_queue::Oneshot` kilitlenmemiş tek değer kanalına dayanır, hedef çekirdek sonucu yayımlarken kilit kullanmaz; sonuç orijinal çekirdekte, üçüncü bir çekirdekte veya harici bir çalıştırıcıda beklenebilir; tutamaç atıldığında yalnızca bekleme sona erer, görev iptal edilmez
- Simetrik dilim kap: `Sharded<T>` her çekirdek için ayrı bir iş parçacığında bir `!Send` hizmet örneği oluşturur, `invoke_on` / `invoke_on_all` / `map_reduce` çekirler arası çağrı yapar ve sonuçları toplar, `stop` önce görevleri boşaltır sonra kademeli olarak geri alır. `invoke_on` yalnızca tek bir uyandırma gönderir: görev enfilere alındıktan sonra dilimin kendi kök uyandırıcısı hedef Future'ı işaretleyip döngüyü aynı anda uykur; dilim döngüsü ile durma sinyali aynı kilitlenmemiş uyandırma yuvasını paylaşır, eski uyandırıcı değiştirildiğinde eski kutu emeklilik bağlantılı listeye asılır, yuva çözümlenince serbest bırakılır. `start_with_arg` çekirdek bazlı parametre kabul eder, `start_with_enter` sürücü kurulduktan sonra çalıştırma iş parçacığının yaşamı boyunca kalıcı bir giriş bekçisi kurar, `init` ve tüm çağrıları kapsar; `start_with_enter_tick` dilim çalıştırıcısının çağıran çalışma zamanının zamanlayıcı tikini kullanmasını sağlar
- Soket dağıtımı: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` çekirdek sayısı, halka kapasitesi, uyandırma matrisi ve seçim politikasını sabitler, `split` her çekirdek için bir `SockCorePort`, paylaşılan `Arc<CoreLoadTable>` ve `Arc<WakeMatrix<R>>` döndürür. `CoreLoadTable` her çekirdek için önbellek satırı hizalı bir `AtomicU32` tutar; `SelectPolicy::PowerOfTwo` yalnızca iki gevşek okuma yapıp sabit sürede hedefi seçer, `RoundRobin` port özel imleç kullanır, `LeastLoaded` doğrusal tarama yapar; rastgele kaynak `fastrand::Rng`'dir, tohum çağırıcı tarafından verilir. Her dağıtımda önce `OwnedConnGuard::acquire` hedef yük yuvasını işgal eder, halka dolu, iptal veya kapalıyken zarfın çözümlenmesiyle otomatik geri alınır. Hedef çekirdek `try_recv_from` veya `drain_inbox` ile `AdoptedSock<S>` alır, soket hayattayken yük sayacı korunur, koruyucu serbest bırakıldığında o çekirdek sayacı bir azaltılır, başka bağlantı yoksa sıfıra düşer

## Dosya Düzeni

- `src/lib.rs`: Modül bildirimleri, crate kök yeniden dışa aktarma, crate düzeyi belgelendirme ve genel lint kısıtları.
- `src/error.rs`: `MeshError` başarısız dalları ve `Result<T>` takma adı.
- `src/spsc.rs`: `MeshSpscMatrix` ve çekirdek başına uç `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` ve üretici sapı `MpscPush`.
- `src/wake.rs`: `CoreWakeGate` dört durum kenarı ve `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` ve `hio_queue::Oneshot` tabanlı `RemoteJoinHandle`.
- `src/sharded.rs`: `Sharded<T>` simetrik dilim kap, iki aşamalı başlatma ve giriş bekçisi yaşam döngüsü.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` ve `SelectPolicy`.
- `examples/spawn_dispatch.rs`: `!Send` future'ü uzaktan çalıştırma ve çekirdek başına soket dağıtımının tam örneği.

## Kullanım ve Arayüz

Aşağıdaki tam çalıştırılabilir örnek, `examples/spawn_dispatch.rs` dosyasına karşılık gelir:

```rust
//! Çalışan çekirdekte `!Send` future çalıştır ve mesh çekirdekleri arasında soket dağıt.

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

/// Uzaktan türetilmiş çalışan çekirdeği kabul eder.
const SPAWN_CORE: usize = 0;

/// Dağıtıcıya teslim edilen soket sayısı.
const CONN_CNT: usize = 16;

/// Dağıtıcının kapsadığı çekirdek sayısı.
const CORE_CNT: usize = 3;

/// Halka kapasitesi: her dağıtılan soket sığabilir, kuyruk dolması nedeniyle geri alma olmaz.
const RING_CAP: usize = CONN_CNT;

/// Her turda çalışan iş parçacığının işlediği iş ve görev bütçesi.
const BUDGET: usize = 32;

/// Doğrusal soketi taklit et: `Copy` değil, bu yüzden dağıtım sırasında gerçek tanımlayıcılar gibi taşınır.
struct MockUnboundSock {
  /// Dosya tanımlayıcısı yerine benzersiz kimlik.
  fd_id: usize,
}

/// Soket kimliğinden türetilmiş deterministik karşı taraf adresi.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Sınırsız kanala dayanan uyandırma tutamaçı.
///
/// Uyku yeniden denetimi ile askı arasında gönderilen uyandırmalar kuyrukta kalır, bu yüzden
/// çalışan iş parçacığı zaten gerçekleşmiş bir bildirime takılmaz.
#[derive(Clone)]
struct ParkWake {
  /// Askıdaki çalışan iş parçacığını uykur.
  tx: Sender<()>,
}

impl ParkWake {
  /// Çalışan iş parçacığının tuttuğu alıcı tarafı ve karşı tutamaç oluşturur.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Asla askıya almayan çekirdekler için tutamaç oluşturur.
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

/// Bekleyen iş parçacığını askıdan kurtaran yerel görev uyandırıcısı.
struct ThreadWake {
  /// `block_on` içinde takılan iş parçacığı.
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

/// Çağıran iş parçacığında `fut`'u tamamlanana kadar sürer.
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

/// Tek bir çekirdek için türetilmiş işleri ve yerel görevleri `stop` kurulana kadar boşaltır.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` önce kuyruktaki işleri çalıştırır, sonra uyku kapısının tüm bariyeri altında
    // gelen kutusunu ve yerel kuyruğu yeniden denetler, ardından askıya almayı izin verir.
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

/// `SPAWN_CORE` üzerinde `!Send` future çalıştır ve sonucu bekle.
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
    // İki `Rc<Cell>` yerel değişken bu future'ı `!Send` yapar; ikisi de yalnızca
    // çalışan çekirdekte oluşturulur ve kullanılır, asla çağıran iş parçacığında değil.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Askıdaki çalışan iş parçacığını bırak, döngüsünün durma bayrağını görmesini sağla.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// İkinci dereceden rastgele seçimle taklit soket dağıt ve yük serbest bırakmayı denetle.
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

  // Çekirdek 0 kabul edici rolünde: her soket ikinci dereceden rastgele
  // politikayla seçilir ve hedef çekirdeğin yönlü halkası üzerinden taşınır.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Her port kendi çekirdeğine gelen soketleri boşaltır.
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

  // Kabul edilen soketleri atarak tüm koruyucuları serbest bırakır ve yük tablosunu sıfırlar.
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

Çekirler arası iletişimde yaygın iki yaklaşım vardır: küresel bir kuyruk paylaşmak veya her çekirdek çifti için bağımsız bir kanal oluşturmak. Küresel kuyruk küresel eşitleme gerektirir, çekirdek arttıkça rekabet ağırlaşır; bağımsız kanallar rekabeti tek çekirdek çifti arasında sınırlar, ancak `core_cnt²` halkanın slot belleği gerçek iletişim hacminden çok daha fazla olabilir. `hio_mesh` bağımsız kanalların kilitlenmemiş doğasını korur, aynı zamanda slot ayırımını ilk yazmaya erteler: sabit maliyet yalnızca `core_cnt²` halka başlığı ve `core_cnt` uyandırma kapısıdır, gerçek maliyet etkin yönlü çiftlerle artar. Boşta çekirdek çiftleri ne slot ayırır ne de önbellek satırı rekabeti yaratır

Uyku kenarı tasarımı taraflar arasındaki maliyet asimetrisine yöneliktir. Üretici her mesajda yalnızca bir `light_barrier` ve bir durum okuma yapar; `CORE_RUNNING` veya `CORE_NOTIFIED` hedefleri sistem çağrısı tetiklemez; tüketici her askıda yalnızca bir `heavy_barrier` çalıştırır ve uyku durumuna geçişten sonraki kuyruk yeniden denetimi ile kayıp uyandırma penceresini kapatır. Yalnızca `CORE_SLEEPING` durumundan `CORE_PENDING`'e devralan üretici arka uç uyandırmayı çağırır, arka uç kabul ettikten sonra `CORE_NOTIFIED` yayımlar; başarısız olursa `CORE_SLEEPING`'e geri döner, sonraki üreticilerin bildirimleri bu uyandırmayı yeniden başlatır. `CORE_PENDING` durumundaki devam eden devralmaya takılan üretici tamamlanana kadar bekler, böylece «devralınmış ama asla ulaştırılmamış» durum bildirilmiş sayılan bir kenar oluşmaz. Kapılar çekirdek bazında bağımsız önbellek satırında doldurulur, bir üreticinin bildirimi komşu çekirdeklerin uyku durumunu geçersiz kılmaz

Soket yerleştirme, ikili rastgele seçim kullanır: her seferinde yalnızca iki çekirdeğin gevşek sayaçları okunur ve daha hafif olanı seçilir; küresel kilit gerekmez, tüm çekirdeklerin atomik anlık görüntüsü de gerekmez. `CoreLoadTable` sayaçları birbirinden bağımsızdır; seçim sonucu yalnızca yerleştirme ipucudur, senkronizasyon noktası değildir. Gerçek doğruluk `OwnedConnGuard` tarafından garanti edilir; halka dolu, iptal ya da kapatma durumunda zarfın yıkımıyla tam olarak bir kaplama geri alınır. Seçici durumu porta bağlı olarak kendi çekirdeğinde kalır; `PowerOfTwo` ve `RoundRobin` sabit süredir, `LeastLoaded` doğrusal taramadır.

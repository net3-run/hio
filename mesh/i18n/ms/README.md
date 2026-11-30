[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Lapisan komunikasi rentas teras untuk runtime hio, menyasarkan berbilang teras memori kongsi dan runtime dengan pengikatan thread. Ia mengekalkan satu saluran berarah pengeluar tunggal pengguna tunggal untuk setiap pasangan teras, satu peti masuk untuk setiap teras yang boleh ditulis secara serentak oleh pengeluar luar, dan menyelaraskan kejutan rentas teras dengan pinggir tidur tiga keadaan.

Dua subsistem disediakan di atas saluran dan peti masuk: `SockDispatcher` mengagihkan soket belum terikat yang diterima di sisi pendengar ke setiap teras mengikut beban; `SpawnHub` membina peti masuk mengikut teras dan memecahkannya kepada worker dan client, manakala `SpawnClient::spawn_on` menghantar future `!Send` ke teras yang ditentukan untuk dilaksanakan. Kedua-dua laluan hanya memindahkan pemilikan dan tidak berkongsi keadaan tugas.

## Ciri-ciri utama

- Matriks SPSC berarah dengan peruntukan malas: `MeshSpscMatrix::new(core_cnt, ring_cap)` hanya memperuntukkan `core_cnt²` pengepala `CachePad<LazySpscRing<T>>`, manakala array slot hanya diperuntukkan pada penulisan pertama. Pasangan berarah yang tidak berkomunikasi dan pepenjuru yang tidak digunakan tidak menggunakan memori slot. `CachePad` dijajarkan pada 128 bait di x86_64 dan aarch64, supaya pasangan berarah yang bersebelahan tidak bersaing untuk baris cache yang sama. Matriks ini ialah `!Sync`, dan `split` mengeluarkan `CoreEndpoint` yang unik bagi setiap teras; titik hujung ialah `Send` tetapi `!Sync`, yang menjamin setiap gelung hanya mempunyai satu thread pengeluar dan satu thread pengguna.
- Peti masuk MPSC intrusif: `MpscInbox<T>` memperuntukkan satu sampul `#[repr(C)]` untuk setiap nilai, dengan nod pautan terletak pada medan sifar, jadi satu operasi masuk baris gilir hanya memerlukan satu peruntukan boxing dan satu `swap` bebas menunggu. Semasa masuk baris gilir, kiraan belum selesai dinaikkan dahulu sebelum pautan diterbitkan, supaya semakan semula pada pinggir tidur tidak terlepas elemen yang sedang dipautkan; apabila `try_pop` di sisi pengguna menemui `PopRes::Busy`, ia menggunakan backoff dan tidak berpusing kosong. Pengeluar menulis melalui `MpscPush<'_, T>`, peti masuk itu sendiri kekal `!Sync`, dan kekangan pengguna tunggal terpelihara.
- Kejutan pinggir tidur tiga keadaan: `CoreWakeGate<R>` menyelaraskan kedua-dua belah dengan tiga keadaan iaitu `CORE_RUNNING`, `CORE_SLEEPING` dan `CORE_NOTIFIED`. Pengeluar menerbitkan mesej dahulu, kemudian membaca keadaan selepas melaksanakan `light_barrier`; hanya pinggir sempit `CORE_SLEEPING -> CORE_NOTIFIED` akan memanggil `RemoteWake` untuk memasuki kernel. `prepare_sleep` pengguna memasuki keadaan tidur dahulu, melaksanakan `heavy_barrier`, kemudian menyemak semula baris gilir, dan hanya membenarkan penggantungan jika benar-benar tiada kerja; `finish_sleep` dipanggil selepas penggantungan kembali. `WakeMatrix<R>` menyimpan satu get bebas yang dijajarkan ke baris cache untuk setiap teras; ia boleh membina keadaan secara berasingan dengan `new`, atau berkongsi `CoreState` pelaksana dengan `new_with_state`.
- Pelaksanaan jauh future `!Send`: kekangan `SpawnClient::spawn_on` ialah `F: AsyncFnOnce() -> T + Send + 'static` dan `T: Send + 'static`; persekitaran closure dan output perlu merentasi thread, manakala future yang dibina oleh closure di dalam teras sasaran boleh menjadi `!Send` dan boleh memegang `Rc`, `Cell` serta `RefCell`. Teras sasaran melaksanakan closure selepas thread memasuki `CoreContext`, dan menjadualkan future dengan `try_spawn_local`; panic ditangkap dan ditukar kepada `MeshError::TaskPanicked`. Hasil dikembalikan melalui `RemoteJoinHandle<T>`, handle yang berasaskan slot atom bernilai tunggal dan boleh ditunggu di teras asal, teras ketiga atau pelaksana luar; menggugurkan handle hanya melepaskan penantian dan tidak membatalkan tugas.
- Pengagihan soket: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` menetapkan bilangan teras, kapasiti gelung, matriks kejutan dan dasar pemilihan, manakala `split` memberikan satu `SockCorePort` untuk setiap teras serta `Arc<CoreLoadTable>` dan `Arc<WakeMatrix<R>>` yang dikongsi. `CoreLoadTable` mempunyai satu `AtomicU32` yang dijajarkan ke baris cache untuk setiap teras; `SelectPolicy::PowerOfTwo` hanya melakukan dua bacaan longgar dan memilih sasaran dalam masa malar, `RoundRobin` menggunakan kursor peribadi port, dan `LeastLoaded` melakukan imbasan linear. Setiap pengagihan bermula dengan `OwnedConnGuard::acquire` menduduki slot beban sasaran, dan pendudukan itu dirollback secara automatik semasa pemusnahan sampul apabila gelung penuh, dibatalkan atau ditutup. Teras sasaran mendapatkan `AdoptedSock<S>` melalui `try_recv_from` atau `drain_inbox`; kiraan beban kekal sepanjang hayat soket, dan selepas pengawal dilepaskan, kiraan teras tersebut ditolak satu serta kembali ke sifar apabila tiada sambungan lain.

## Struktur modul

- `src/lib.rs`: deklarasi modul, eksport semula akar crate, dokumentasi peringkat crate dan kekangan lint global.
- `src/error.rs`: cabang kegagalan `MeshError` dan alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` dan titik hujung setiap teras `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` dan handle pengeluar `MpscPush`.
- `src/wake.rs`: pinggir tiga keadaan `CoreWakeGate` dan `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` dan slot pemulangan nilai tunggal.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` dan `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demonstrasi lengkap pelaksanaan jauh future `!Send` dan pengagihan soket mengikut teras.

## Contoh penggunaan

Contoh lengkap yang boleh dijalankan berikut sepadan dengan `examples/spawn_dispatch.rs`:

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

## Latar belakang reka bentuk

Terdapat dua pendekatan biasa untuk komunikasi rentas teras: berkongsi satu baris gilir global, atau membina saluran berasingan untuk setiap pasangan teras. Baris gilir kongsi memerlukan penyegerakan global, dan semakin banyak teras, semakin teruk persaingan; saluran berasingan mengehadkan persaingan kepada sepasang teras, tetapi memori slot untuk `core_cnt²` gelung mungkin jauh melebihi jumlah komunikasi sebenar. `hio_mesh` mengekalkan sifat bebas kunci saluran berasingan, sambil menangguhkan peruntukan slot sehingga penulisan pertama: kos tetap hanya `core_cnt²` pengepala gelung dan `core_cnt` get kejutan, manakala kos sebenar berkembang mengikut pasangan berarah aktif. Pasangan teras yang tidak aktif tidak memperuntukkan slot mahupun menghasilkan persaingan baris cache.

Reka bentuk pinggir tidur menangani kos yang tidak simetri antara kedua-dua belah. Pengeluar hanya melaksanakan satu `light_barrier` dan satu bacaan keadaan bagi setiap mesej, dan sasaran yang sedang berjalan atau telah diberitahu tidak mencetuskan panggilan sistem; pengguna hanya melaksanakan satu `heavy_barrier` bagi setiap penggantungan, serta menutup tetingkap kehilangan kejutan dengan semakan semula baris gilir selepas memasuki keadaan tidur. Hanya mesej yang benar-benar merentasi `CORE_SLEEPING -> CORE_NOTIFIED` akan memanggil kejutan backend, jadi laluan throughput tinggi kekal di ruang pengguna dan hanya laluan tidak aktif menanggung kos kernel. Get mengisi baris cache secara berasingan mengikut teras, supaya pemberitahuan daripada satu pengeluar tidak akan menyebabkan keadaan tidur teras bersebelahan menjadi tidak sah.

Penempatan soket menggunakan pemilihan rawak dua pilihan: setiap kali hanya kiraan longgar dua teras dibaca dan yang lebih ringan dipilih, tanpa memerlukan kunci global mahupun snapshot atom semua teras. Pembilang `CoreLoadTable` masing-masing bebas, dan hasil pemilihan hanya petunjuk penempatan bukan titik penyegerakan; ketepatan sebenar dijamin oleh `OwnedConnGuard`, dengan gelung penuh, pembatalan dan penutupan semuanya melakukan rollback ke atas pendudukan tepat sekali semasa pemusnahan sampul. Keadaan pemilih kekal bersama port pada teras tempatan; `PowerOfTwo` dan `RoundRobin` berlangsung dalam masa malar, manakala `LeastLoaded` ialah imbasan linear.

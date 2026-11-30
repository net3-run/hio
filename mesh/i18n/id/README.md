[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_mesh

Lapisan komunikasi lintas-core untuk runtime hio, ditujukan untuk runtime multi-core berbasis shared memory dan thread binding. Ia memelihara satu kanal directed single-producer single-consumer untuk setiap pasangan core, satu inbox untuk setiap core yang dapat ditulis secara konkuren oleh produsen eksternal, dan mengoordinasikan wake lintas-core melalui tiga-state sleep edge.

Di atas kanal dan inbox, menyediakan dua subsistem: `SockDispatcher` mendistribusikan socket yang belum terikat yang diterima di sisi listener ke masing-masing core berdasarkan beban; `SpawnHub` membuat inbox per core dan membaginya menjadi worker dan client, `SpawnClient::spawn_on` mengirim `!Send` future ke core yang dituju untuk dieksekusi. Kedua jalur hanya meneruskan ownership, tidak berbagi state tugas.

## Fitur Inti

- Matriks SPSC directed dengan alokasi lazy: `MeshSpscMatrix::new(core_cnt, ring_cap)` hanya mengalokasikan `core_cnt²` header `CachePad<LazySpscRing<T>>`, array slot baru dialokasikan saat penulisan pertama. Pasangan directed yang tidak berkomunikasi dan diagonal yang tidak terpakai tidak memakan memori slot. `CachePad` selaras 128 byte di x86_64 dan aarch64, pasangan directed yang bersebelahan tidak saling bersaing pada cache line. Matriks bersifat `!Sync`, `split` memotong `CoreEndpoint` unik per core; endpoint bersifat `Send` tetapi `!Sync`, menjamin setiap ring hanya memiliki satu thread produsen dan satu thread konsumen.
- Inbox MPSC intrusive: `MpscInbox<T>` mengalokasikan satu amplop `#[repr(C)]` untuk setiap nilai, node link berada di field nol, sehingga satu kali enqueue hanya satu kali boxing allocation dan satu kali `swap` tanpa tunggu. Enqueue terlebih dahulu increment pending count lalu mempublikasikan link, recheck pada sleep edge tidak akan melewatkan elemen yang sedang di-link; sisi konsumen `try_pop` menggunakan backoff saat menemui `PopRes::Busy`, tidak busy-wait. Produsen menulis melalui `MpscPush<'_, T>`, inbox itu sendiri tetap `!Sync`, constraint single-consumer terpenuhi.
- Wake tiga-state sleep edge: `CoreWakeGate<R>` mengoordinasikan kedua sisi melalui tiga state `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_NOTIFIED`. Produsen terlebih dahulu mempublikasikan pesan, mengeksekusi `light_barrier` lalu membaca state; hanya edge sempit `CORE_SLEEPING -> CORE_NOTIFIED` yang memanggil `RemoteWake` ke kernel. Konsumen `prepare_sleep` terlebih dahulu masuk state tidur, mengeksekusi `heavy_barrier`, lalu recheck antrean, hanya jika benar-benar tidak ada kerja baru diizinkan untuk suspend; setelah kembali dari suspend memanggil `finish_sleep`. `WakeMatrix<R>` menyimpan satu gate selaras cache line independen per core, dapat dibangun state independen dengan `new`, atau berbagi `CoreState` executor dengan `new_with_state`.
- Eksekusi remote `!Send` future: constraint `SpawnClient::spawn_on` adalah `F: AsyncFnOnce() -> T + Send + 'static` dan `T: Send + 'static`, lingkungan closure dan output perlu lintas thread, future yang dibangun oleh closure di dalam core target boleh `!Send`, dapat memegang `Rc`, `Cell`, `RefCell`. Core target mengeksekusi closure setelah thread masuk `CoreContext`, dan menjadwalkan future dengan `try_spawn_local`; panic ditangkap dan dikonversi menjadi `MeshError::TaskPanicked`. Hasil dikembalikan melalui `RemoteJoinHandle<T>`, handle ini berbasis slot atomik single-value, dapat diwait di core asal, core ketiga, atau executor eksternal; membuang handle hanya membatalkan wait, tidak membatalkan tugas.
- Distribusi socket: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` mengunci jumlah core, kapasitas ring, wake matrix, dan strategi seleksi, `split` memberikan satu `SockCorePort` per core, `Arc<CoreLoadTable>` bersama, dan `Arc<WakeMatrix<R>>`. `CoreLoadTable` menyimpan satu `AtomicU32` selaras cache line per core; `SelectPolicy::PowerOfTwo` hanya melakukan dua baca relaxed dan memilih target dalam waktu konstan, `RoundRobin` menggunakan kursor privat port, `LeastLoaded` melakukan pemindaian linier. Setiap distribusi pertama kali oleh `OwnedConnGuard::acquire` menduduki slot beban target, saat ring penuh, cancel, atau tutup akan otomatis rollback saat amplop di-drop. Core target mengambil `AdoptedSock<S>` melalui `try_recv_from` atau `drain_inbox`, selama socket hidup, penghitung beban dipertahankan, saat guard dibebaskan, penghitung core tersebut dikurangi satu, kembali ke nol jika tidak ada koneksi lain.

## Struktur Modul

- `src/lib.rs`: deklarasi modul, re-ekspor root crate, dokumentasi level crate dan constraint lint global.
- `src/error.rs`: setiap cabang kegagalan `MeshError` dan alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` dan endpoint per core `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` dan handle produsen `MpscPush`.
- `src/wake.rs`: tiga-state edge `CoreWakeGate` dan `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, `RemoteJoinHandle` dan slot pengembalian single-value.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` dan `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demo lengkap eksekusi remote `!Send` future dan distribusi socket per core.

## Contoh Penggunaan

Berikut contoh lengkap yang dapat dieksekusi sesuai `examples/spawn_dispatch.rs`:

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

## Latar Belakang Desain

Komunikasi lintas-core memiliki dua pendekatan umum: berbagi satu antrean global, atau membangun kanal independen untuk setiap pasangan core. Antrean global memerlukan sinkronisasi global, semakin banyak core semakin berat kontensinya; kanal independen membatasi kontensi di antara sepasang core, tetapi memori slot untuk `core_cnt²` ring mungkin jauh melebihi volume komunikasi aktual. `hio_mesh` mempertahankan sifat lock-free kanal independen, sekaligus menunda alokasi slot hingga penulisan pertama: biaya tetap hanya `core_cnt²` header ring dan `core_cnt` wake gate, biaya aktual bertambah seiring pasangan directed yang aktif. Pasangan core idle tidak hanya tidak mengalokasikan slot, tetapi juga tidak menghasilkan kontensi cache line.

Desain sleep edge ditujukan untuk asimetri biaya di kedua sisi. Produsen pada setiap pesan hanya mengeksekusi satu `light_barrier` dan satu baca state, target yang sedang berjalan atau sudah dinotifikasi tidak memicu system call; konsumen setiap suspend hanya mengeksekusi satu `heavy_barrier`, dan recheck antrean setelah masuk state tidur menutup jendela lost wake. Hanya pesan yang benar-benar melewati `CORE_SLEEPING -> CORE_NOTIFIED` yang memanggil wake backend, sehingga jalur throughput tinggi tetap di user space, jalur idle yang membayar biaya kernel. Gate di-padded cache line independen per core, notifikasi satu produsen tidak akan menginvalidasi state tidur core yang bersebelahan.

Penempatan socket menggunakan seleksi acak kedua: setiap kali hanya membaca dua penghitung relaxed dua core dan memilih yang lebih ringan, tidak memerlukan lock global, tidak memerlukan snapshot atomik semua core. Penghitung di `CoreLoadTable` masing-masing independen, hasil seleksi hanya sebagai hint penempatan bukan titik sinkronisasi; kebenaran sebenarnya dijamin oleh `OwnedConnGuard`, ring penuh, cancel, dan tutup akan rollback tepat satu kali okupasi saat amplop di-drop. State selector tetap di core lokal bersama port, `PowerOfTwo` dan `RoundRobin` berwaktu konstan, `LeastLoaded` berupa pemindaian linier.

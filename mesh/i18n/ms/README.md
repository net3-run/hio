# hio_mesh

Lapisan komunikasi rentas teras bagi runtime hio, khusus untuk runtime multi-teras berkongsi memori dan terikat benang. Ia mengekalkan satu saluran berarah satu pengeluar satu pengguna bagi setiap pasangan teras, satu peti masuk bagi setiap teras yang boleh ditulis secara serentak oleh pengeluar luar, serta menggunakan tepi tidur untuk menyelaraskan pembahangupan rentas teras.

Menyediakan tiga subistem di atas saluran dan peti masuk: `SockDispatcher` mempersebar soket tak terikat yang diterima di sisi pendengar kepada setiap teras mengikut beban; `SpawnHub` membina peti masuk mengikut teras dan memecahkan kepada worker dan client, `SpawnClient::spawn_on` menghantar future `!Send` ke teras tertentu untuk dieksekusi; `Sharded<T>` memegang satu instansi perkhimatan `!Send` bagi setiap teras di benang khusus, dan menyediakan laluan panggilan rentas teras. Semua laluan ini hanya mengalihkan pemilikan, tiada perkongsian keadaan tugas.

## Ciri-ciri utama

- Matriks SPSC berarah dengan peruntukan malas: `MeshSpscMatrix::new(core_cnt, ring_cap)` hanya memperuntukkan `core_cnt²` pengepala `CachePad<LazySpscRing<T>>`, manakala array slot hanya diperuntukkan pada penulisan pertama. Pasangan berarah yang tidak berkomunikasi dan pepenjuru yang tidak digunakan tidak menggunakan memori slot. `CachePad` dijajarkan pada 128 bait di x86_64 dan aarch64, supaya pasangan berarah yang bersebelahan tidak bersaing untuk baris cache yang sama. Matriks ini ialah `!Sync`, dan `split` mengeluarkan `CoreEndpoint` yang unik bagi setiap teras; titik hujung ialah `Send` tetapi `!Sync`, yang menjamin setiap gelung hanya mempunyai satu thread pengeluar dan satu thread pengguna.
- Peti masuk MPSC bersegmen tanpa peti: `MpscInbox<T>` menyimpan nilai terus melalui `hio_queue::MpscSeg<T>`, tiada alokasi sebelum penyusunan pertama, aliran stabil dieduplikasi blok 64 slot dengan dua blok simpanan dikekalkan, tiada lagi pembungkusan bagi setiap mesej. Penyusunan dahulu `pending_cnt.fetch_add(1, Release)` kemudian tulis nilai; semak semula tepi tidur tidak akan terlepas elemen yang sedang diterbitkan; `try_pop` selepas mengambil `fetch_sub(1, AcqRel)`, apabila berjumpa elemen telah ditempati tetapi belum diterbitkan, ia berundur bukannya berputar hampa, `trim_spare` boleh mengembalikan blok simpanan. Pengeluar menulis melalui `MpscPush<'_, T>`, peti masuk sendiri kekal `!Sync`, kekangan satu pengguna dikekalkan.
- Pembahangupan tepi tidur: `CoreWakeGate<R>` menyelaraskan kedua-dua belah dengan empat keadaan `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; mesin keadaan mengulang guna `hio_queue::SleepGate`, menutup tepi Dekker yang sama dengan penjalan dan komponen hio lain. Pengeluar dahulu terbitkan mesej, laksanakan `light_barrier` kemudian baca keadaan; hanya tepi sempit `CORE_SLEEPING -> CORE_PENDING` memanggil `RemoteWake` masuk ke teras dalaman, baru tetapkan `CORE_NOTIFIED` selepas backend menerima. Pengeluar yang berlanggar dengan `CORE_PENDING` menunggu pengesahan ini ditetapkan, tidak akan menganggap pengesanan belum dihantar sebagai telah diberitahu; kegagalan bahangupan akan memulihkan tepi kepada `CORE_SLEEPING`, pengeluar seterusnya (atau percubaan semula pihak pemanggil) akan memulakan bahangupan semula. Pengguna `prepare_sleep` dahulu masuk keadaan tidur (operasi ini termasuk penulisan semula penapis tulis seluruh proses), kemudian semak semula giliran, hanya jika benar-benar tiada kerja baru dibenarkan menggantung; selepas menggantung kembali, panggil `finish_sleep`. `WakeMatrix<R>` menyimpan satu gerbang selaras baris kekangan yang berasingan bagi setiap teras, boleh bina keadaan secara bebas melalui `new`, atau kongsi `CoreState` penjalan melalui `new_with_state`.
- Pelaksanaan jarak jauh future `!Send`: kekangan `SpawnClient::spawn_on` ialah `F: AsyncFnOnce() -> T + Send + 'static` dan `T: Send + 'static`, persekitaran closure dan output perlu lintas benang, future yang dibina di dalam closure pada teras sasaran boleh menjadi `!Send`, boleh memegang `Rc`, `Cell`, `RefCell`. Teras sasaran laksanakan closure setelah benang masuk ke `CoreContext`, dan jadualkan future melalui `try_spawn_local`; panic ditangkap dan ditukar kepada `MeshError::TaskPanicked`. Hasil dikembalikan melalui `RemoteJoinHandle<T>`, pendayung ini berdasarkan saluran nilai tunggal bebas kunci `hio_queue::Oneshot`, teras sasaran menerbitkan hasil tanpa mengunci, boleh menunggu di teras asal, teras ketiga, atau penjalan luar; membuang pendayung hanya membebasan tungguan, tidak membatalkan tugas.
- Wad pemecahan simetrik: `Sharded<T>` membina satu instansi perkhimatan `!Send` bagi setiap teras di benang khusus, `invoke_on` / `invoke_on_all` / `map_reduce` memanggil rentas teras dan menghimpunkan hasil, `stop` dahulu mengosongkan tugas kemudian mengambil balik satu per satu. `invoke_on` hanya menghantar satu bahangupan: selepas tugas disusun, penggerak akar penebal itu sendiri menandakan Sasaran Future dan membangunkan kitaran pada masa yang sama; kitaran penebal dan isyarat berhenti berkongsi slot bahangupan bebas kunci yang sama, apabila menggantikan penggerak lama hanya gantung peti lama kepada senarai persaraan, tunggu slot dibina semula sebelum dibebaskan. `start_with_arg` menerima parameter bagi setiap teras, `start_with_enter` memasang penjaga masuk yang hidup sehingga keluar bersama benang kerja selepas pemandu dibina, meliputi `init` dan semua panggilan; `start_with_enter_tick` membolehkan penjalan penebal meneruskan detak penentu masa runtime pihak pemanggil.
- Pemecahan soket: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` menetapkan bilangan teras, kapasiti gelung, matriks bahangupan dan dasar pemilihan, `split` memberikan satu `SockCorePort` bagi setiap teras, `Arc<CoreLoadTable>` dan `Arc<WakeMatrix<R>>` yang dikongsi. `CoreLoadTable` mempunyai satu `AtomicU32` selaras baris kekangan bagi setiap teras; `SelectPolicy::PowerOfTwo` hanya melakukan dua bacaan kemas dan memilih sasaran dalam masa malar, `RoundRobin` menggunakan kursor peribadi port, `LeastLoaded` imbasan linear; sumber rawak ialah `fastrand::Rng`, benih diberikan oleh pihak pemanggil. Setiap pemecahan dahulu diduduki oleh `OwnedConnGuard::acquire` pada slot beban sasaran, gelung penuh, pembatalan atau penutupan akan digulung balik secara automatik apabila sampul dibina semula. Teras sasaran memperoleh `AdoptedSock<S>` melalui `try_recv_from` atau `drain_inbox`, kiraan beban dikekalkan semasa soket hidup, penjaga dibebaskan akan mengurangkan kiraan teras itu sebanyak satu, sifar apabila tiada sambungan lain.

## Susun atur fail

- `src/lib.rs`: deklarasi modul, eksport semula akar crate, dokumentasi peringkat crate dan kekangan lint global.
- `src/error.rs`: cabang kegagalan `MeshError` dan alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` dan titik hujung setiap teras `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` dan handle pengeluar `MpscPush`.
- `src/wake.rs`: tepi empat keadaan `CoreWakeGate` dan `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker` dan `RemoteJoinHandle` berdasarkan `hio_queue::Oneshot`.
- `src/sharded.rs`: wad pemecahan simetrik `Sharded<T>`, permulaan dua fasa dan kitaran hidup penjaga masuk.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` dan `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demonstrasi lengkap pelaksanaan jauh future `!Send` dan pengagihan soket mengikut teras.

## Penggunaan dan antaramuka

Contoh lengkap yang boleh dijalankan berikut sepadan dengan `examples/spawn_dispatch.rs`:

```rust
//! Jalankan future `!Send` pada teras kerja, dan sebarkan soket antara teras dalam mesh.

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

/// Teras kerja yang menerima turunan jarak jauh.
const SPAWN_CORE: usize = 0;

/// Bilangan soket yang diserahkan kepada penyebar.
const CONN_CNT: usize = 16;

/// Bilangan teras yang dicover oleh penyebar.
const CORE_CNT: usize = 3;

/// Kapasiti gelung: setiap soket yang disebarkan boleh ditampung, tiada gulung balik kerana giliran penuh.
const RING_CAP: usize = CONN_CNT;

/// Bajet kerja dan tugas yang diproses oleh benang kerja setiap pusingan.
const BUDGET: usize = 32;

/// Soket linear simulasi: bukan `Copy`, jadi dipindahkan seperti penerang sebenar semasa disebarkan.
struct MockUnboundSock {
  /// Pengecam unik sebagai pengganti penerang fail.
  fd_id: usize,
}

/// Alamat rakan lawan deterministik yang diterbitkan daripada pengecam soket.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Pendayung bangun disokong oleh saluran tanpa sempadan.
///
/// Bangunan yang dikeluarkan antara semak semula tidur dan gantung akan kekal dalam giliran, maka
/// benang kerja tidak akan tersekat pada notifikasi yang telah berlaku.
#[derive(Clone)]
struct ParkWake {
  /// Bangunkan benang kerja yang telah digantung.
  tx: Sender<()>,
}

impl ParkWake {
  /// Cipta hujung penerima yang dipegang oleh benang kerja dan pendayung yang sepadan.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Cipta pendayung untuk teras yang tidak pernah digantung.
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

/// Penggerak bangun tugas tempatan yang membebasan benang yang menunggu.
struct ThreadWake {
  /// Benang yang tersekat dalam `block_on`.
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

/// Jalankan `fut` pada benang pemanggil sehingga selesai.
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

/// Kosongkan kerja turunan dan tugas tempatan untuk satu teras, sehingga `stop` ditetapkan.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` laksanakan kerja berbaris dahulu, kemudian di bawah penghalang penuh gerbang tidur
    // semak semula peti masuk dan giliran tempatan, baru dibenarkan untuk menggantung.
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

/// Jalankan future `!Send` pada `SPAWN_CORE` dan tunggu hasilnya.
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
    // Dua pemboleh ubah setempat `Rc<Cell>` menjadikan future ini `!Send`; kedua-duanya hanya
    // dicipta dan digunakan di teras kerja, tidak sekali-kali di benang pemanggil.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Bebaskan benang kerja yang digantung, kitarannya akan memerhati tanda berhenti.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Sebarkan soket simulasi dengan pilihan rawak dua kali, dan semak pelepasan beban.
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

  // Teras 0 berkhidmat sebagai penerima: setiap soket dipilih oleh rawak dua kali
  // strategikan, dan dipindahkan melalui gelung berarah teras sasaran.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Setiap port mengosongkan soket yang dihantar ke terasnya sendiri.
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

  // Buang soket yang diterima, bebaskan semua penjaga, dan sifar-kan jadual beban.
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

Komunikasi rentas teras mempunyai dua amalan biasa: berkongsi satu giliran global, atau membina saluran berasingan bagi setiap pasangan teras. Giliran global memerlukan penyegerakan global, semakin banyak teras semakin berat perebutan; saluran berasingan mengehadkan perebutan antara sepasang teras, tetapi memori slot bagi `core_cnt²` gelung mungkin jauh melebihi trafik komunikasi sebenar. `hio_mesh` mengekalkan sifat bebas kunci saluran berasingan, pada masa yang sama melambatkan alokasi slot ke penulisan pertama: kos tetap hanyalah `core_cnt²` kepala gelung dan `core_cnt` gerbang bahangupan, kos sebenar meningkat mengikut pasangan berarah aktif. Pasangan teras menganggur tidak mengaloikasi slot dan tidak menghasilkan perebutan baris kekangan.

Reka bentuk tepi tidur ditargetkan kepada ketidaksimetrian kos kedua-dua belah. Pengeluar bagi setiap mesej hanya laksanakan sekali `light_barrier` dan sekali bacaan keadaan, sasaran `CORE_RUNNING` atau `CORE_NOTIFIED` tidak mencetuskan panggilan sistem; pengguna setiap gantung hanya laksanakan sekali `heavy_barrier`, dan menggunakan semak semula giliran setelah masuk keadaan tidur untuk menutup tingkap kehilangan bahangupan。Hanya pengeluar yang mengesan daripada `CORE_SLEEPING` kepada `CORE_PENDING` yang memanggil bahangupan backend, terbitkan `CORE_NOTIFIED` selepas backend menerima; kegagalan akan memulihkan kepada `CORE_SLEEPING`, notifikasi pengeluar seterusnya akan memulakan bahangupan semula. Pengeluar yang berlanggar dengan pengesanan dalam peralihan `CORE_PENDING` akan menunggu ia ditetapkan sebelum membuat keputusan, maka tiada tepi「telah dikesan tetapi tidak pernah dihantar」yang dianggap telah diberitahu. Gerbang diisi baris kekangan secara berasingan mengikut teras, notifikasi satu pengeluar tidak akan membuat keadaan tidur teras bersebelahan tidak sah。

Penempatan soket menggunakan pemilihan rawak dua pilihan: setiap kali hanya kiraan longgar dua teras dibaca dan yang lebih ringan dipilih, tanpa memerlukan kunci global mahupun snapshot atom semua teras. Pembilang `CoreLoadTable` masing-masing bebas, dan hasil pemilihan hanya petunjuk penempatan bukan titik penyegerakan; ketepatan sebenar dijamin oleh `OwnedConnGuard`, dengan gelung penuh, pembatalan dan penutupan semuanya melakukan rollback ke atas pendudukan tepat sekali semasa pemusnahan sampul. Keadaan pemilih kekal bersama port pada teras tempatan; `PowerOfTwo` dan `RoundRobin` berlangsung dalam masa malar, manakala `LeastLoaded` ialah imbasan linear.

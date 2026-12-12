# hio_mesh

Lapisan komunikasi lintas-core runtime hio, ditujukan untuk runtime multi-core berbasis memori bersama dan terikat thread. Ia memelihara satu saluran satu-pengirim-satu-penerima berarah untuk setiap pasang core, memelihara satu inbox per core yang dapat ditulis konkuren oleh pengirim eksternal, dan menggunakan tepi tidur untuk mengoordinasikan pembangunkan lintas-core.

Di atas saluran dan inbox, menyediakan tiga subsistem: `SockDispatcher` mendistribusikan socket belum terikat dari sisi listener ke setiap core berdasarkan beban; `SpawnHub` membangun inbox per core dan memisahkannya menjadi worker dan client, `SpawnClient::spawn_on` mengirim `!Send` future ke core tertentu untuk dieksekusi; `Sharded<T>` memelihara satu instans layanan `!Send` di thread khusus untuk setiap core dan menyediakan entri titik pemanggilan lintas-core. Semua jalur ini hanya meneruskan kepemilikan, tidak membagikan status task.

## Fitur Inti

- Matriks SPSC directed dengan alokasi lazy: `MeshSpscMatrix::new(core_cnt, ring_cap)` hanya mengalokasikan `core_cnt²` header `CachePad<LazySpscRing<T>>`, array slot baru dialokasikan saat penulisan pertama. Pasangan directed yang tidak berkomunikasi dan diagonal yang tidak terpakai tidak memakan memori slot. `CachePad` selaras 128 byte di x86_64 dan aarch64, pasangan directed yang bersebelahan tidak saling bersaing pada cache line. Matriks bersifat `!Sync`, `split` memotong `CoreEndpoint` unik per core; endpoint bersifat `Send` tetapi `!Sync`, menjamin setiap ring hanya memiliki satu thread produsen dan satu thread konsumen.
- Inbox MPSC tanpa kotak bersegmen: `MpscInbox<T>` menyimpan nilai langsung di `hio_queue::MpscSeg<T>`, tidak mengalokasikan apa pun sebelum enqueue pertama; pada lalu-lintas stabil, slot didaur ulang dalam blok 64 slot dan dua blok cadangan dipertahankan, sehingga tidak perlu membungkus setiap pesan dalam kotak. Enqueue terlebih dahulu `pending_cnt.fetch_add(1, Release)` lalu menulis nilai; ulang-pemeriksaan tepi tidur tidak akan melewatkan elemen yang sedang dipublikasikan; `try_pop` setelah mengambil nilai melakukan `fetch_sub(1, AcqRel)`, dan saat bertemu elemen yang sudah diklaim tetapi belum dipublikasikan, ia melakukan backoff alih-alih busy-wait; `trim_spare` dapat mengembalikan blok cadangan. Pengirim menulis melalui `MpscPush<'_, T>`, inbox itu sendiri tetap `!Sync`, dan kendala satu-penerima terjaga.
- Pembangunkan tepi tidur: `CoreWakeGate<R>` mengoordinasikan kedua sisi dengan empat status `CORE_RUNNING`, `CORE_SLEEPING`, `CORE_PENDING`, `CORE_NOTIFIED`; mesin status menggunakan ulang `hio_queue::SleepGate`, selaras dengan eksekutor dan komponen hio lainnya membentuk satu tepi Dekker yang sama. Pengirim mempublikasikan pesan terlebih dahulu, setelah `light_barrier` membaca status; hanya tepi sempit `CORE_SLEEPING -> CORE_PENDING` yang memanggil `RemoteWake` untuk masuk ke kernel, dan `CORE_NOTIFIED` hanya diset setelah backend menerima. Pengirim yang menemui `CORE_PENDING` menunggu klaim ini selesai, tidak menganggap klaim yang belum tersampaikan sebagai sudah diberitahu; jika pembangunkan gagal, tepi dikembalikan ke `CORE_SLEEPING`, dan pengirim berikutnya (atau pemanggil yang mengulang) akan menginisiasi pembangunkan ulang. Konsumen `prepare_sleep` terlebih dahulu masuk ke status tidur (operasi ini secara bawaan menyegarkan buffer tulis seluruh proses), lalu ulang-periksa antrean; hanya jika benar-benar tidak ada kerja yang baru diizinkan untuk tidur; setelah kembali dari tidur, panggil `finish_sleep`. `WakeMatrix<R>` menyimpan satu gate berlawanan cache-line per core, dapat dibuat independen dengan `new`, atau berbagi `CoreState` eksekutor dengan `new_with_state`.
- Pelaksanaan `!Send` future jarak jauh: batasan `SpawnClient::spawn_on` adalah `F: AsyncFnOnce() -> T + Send + 'static` dan `T: Send + 'static`; lingkungan closure dan output perlu lintas-thread, future yang dibangun oleh closure di target core dapat bersifat `!Send`, dapat memiliki `Rc`, `Cell`, `RefCell`. Target core mengeksekusi closure setelah thread memasuki `CoreContext`, dan menjadwalkan future dengan `try_spawn_local`; panic ditangkap dan dikonversi menjadi `MeshError::TaskPanicked`. Hasil dikembalikan melalui `RemoteJoinHandle<T>`; handle ini berbasis `hio_queue::Oneshot` saluran univalu tanpa kunci, target core tidak mengunci saat mempublikasikan hasil, dapat ditunggu di core asal, core ketiga, atau eksekutor eksternal; membuang handle hanya membatalkan penungguan, tidak membatalkan task.
- Kontainer shard simetris: `Sharded<T>` membangun satu instans layanan `!Send` di thread khusus untuk setiap core; `invoke_on` / `invoke_on_all` / `map_reduce` memanggil lintas-core dan menghimpun hasil; `stop` pertama menguras task lalu mereclaim satu per satu. `invoke_on` hanya mengirim satu pembangunkan: setelah task masuk antrean, wakener akar shard itu sendiri sekaligus menandai target Future dan membangunkan loop; loop shard dan sinyal stop berbagi satu slot wakener tanpa kunci yang sama; saat mengganti wakener lama, kotak lama hanya digantung ke rantai daftar pensiun, dilepas setelah slot didekonstruksi. `start_with_arg` menerima argumen per core; `start_with_enter` memasang enter-guard yang hidup bersama thread kerja hingga keluar setelah driver dibangun, mencakup `init` dan seluruh pemanggilan; `start_with_enter_tick` memungkinkan eksekutor shard mengikuti tick timer runtime pemanggil.
- Dispatch socket: `SockDispatcher::new(core_cnt, ring_cap, wake, policy)` menetapkan jumlah core, kapasitas ring, matriks wakener, dan strategi pemilihan; `split` memberikan satu `SockCorePort` per core, `Arc<CoreLoadTable>` bersama, dan `Arc<WakeMatrix<R>>`. `CoreLoadTable` berisi satu `AtomicU32` berlawanan cache-line per core; `SelectPolicy::PowerOfTwo` hanya melakukan dua baca longgar dan memilih target dalam waktu konstan; `RoundRobin` menggunakan kursor privat per port; `LeastLoaded` memindai secara linier; sumber acak menggunakan `fastrand::Rng`, seed diberikan oleh pemanggil. Setiap dispatch terlebih dahulu `OwnedConnGuard::acquire` mengklaim slot beban target; saat ring penuh, dibatalkan, atau ditutup, otomatis rollback seiring dekonstruksi amplop. Target core mendapatkan `AdoptedSock<S>` melalui `try_recv_from` atau `drain_inbox`; selama socket hidup, penghitungan beban dipertahankan; setelah guard dilepas, hitungan core dikurangi satu; jika tidak ada koneksi lain, kembali ke nol.

## Tata letak berkas

- `src/lib.rs`: deklarasi modul, re-ekspor root crate, dokumentasi level crate dan constraint lint global.
- `src/error.rs`: setiap cabang kegagalan `MeshError` dan alias `Result<T>`.
- `src/spsc.rs`: `MeshSpscMatrix` dan endpoint per core `CoreEndpoint`.
- `src/mpsc.rs`: `MpscInbox` dan handle produsen `MpscPush`.
- `src/wake.rs`: tepi tidur empat-status `CoreWakeGate` dan `WakeMatrix`.
- `src/spawn.rs`: `SpawnHub`, `SpawnClient`, `SpawnWorker`, dan `RemoteJoinHandle` berbasis `hio_queue::Oneshot`.
- `src/sharded.rs`: kontainer shard simetris `Sharded<T>`, peluncuran dua-fase, dan siklus hidup enter-guard.
- `src/dispatch.rs`: `SockDispatcher`, `SockCorePort`, `SockDispatchSplit`, `SockEnvelope`, `AdoptedSock`, `CoreLoadTable`, `OwnedConnGuard`, `CoreSelector` dan `SelectPolicy`.
- `examples/spawn_dispatch.rs`: demo lengkap eksekusi remote `!Send` future dan distribusi socket per core.

## Penggunaan dan antarmuka

Berikut contoh lengkap yang dapat dieksekusi sesuai `examples/spawn_dispatch.rs`:

```rust
//! Menjalankan `!Send` future di worker core, dan mendistribusikan socket antar core mesh.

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

/// Menerima worker core yang diturunkan secara remote.
const SPAWN_CORE: usize = 0;

/// Jumlah socket yang diserahkan ke dispatcher.
const CONN_CNT: usize = 16;

/// Jumlah core yang dicakup oleh dispatcher.
const CORE_CNT: usize = 3;

/// Kapasitas ring: cukup menampung setiap socket yang didistribusikan, tidak akan rollback karena antrean penuh.
const RING_CAP: usize = CONN_CNT;

/// Anggaran job dan task yang diproses worker thread per putaran.
const BUDGET: usize = 32;

/// Socket linear simulasi: bukan `Copy`, sehingga saat didistribusikan dipindahkan seperti deskriptor asli.
struct MockUnboundSock {
  /// Identitas unik pengganti file descriptor.
  fd_id: usize,
}

/// Alamat peer deterministik yang diturunkan dari identifikasi socket.
fn addr_for(fd_id: usize) -> SocketAddr {
  SocketAddr::from(([127, 0, 0, 1], (fd_id % 60_000 + 1) as u16))
}

/// Handle pembangunkan yang didukung saluran tanpa batas.
///
/// Pembangunkan yang dikirim antara ulang-pemeriksaan tidur dan sleep akan tetap berada di antrean, sehingga
/// worker thread tidak akan blocking pada notifikasi yang sudah terjadi.
#[derive(Clone)]
struct ParkWake {
  /// Membangunkan worker thread yang sedang sleep.
  tx: Sender<()>,
}

impl ParkWake {
  /// Membuat receiver yang dipegang worker thread beserta handle-nya.
  fn new() -> (Self, Receiver<()>) {
    let (tx, rx) = channel();
    (Self { tx }, rx)
  }

  /// Membuat handle untuk core yang tidak pernah sleep.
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

/// Wakener task lokal yang membangunkan thread yang sedang menunggu.
struct ThreadWake {
  /// Thread yang blocking di `block_on`.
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

/// Menggerakkan `fut` di thread pemanggil hingga selesai.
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

/// Menguras job turunan dan task lokal untuk satu core hingga `stop` diset.
fn run_core(worker: SpawnWorker<ParkWake>, park_rx: Receiver<()>, stop: Arc<AtomicBool>) {
  let ctx = CoreContext::new();
  let _enter = ctx.enter();
  while !stop.load(Ordering::Acquire) {
    // `run_step` terlebih dahulu menjalankan job yang mengantre, lalu di bawah barrier penuh gate tidur
    // ulang-periksa inbox dan antrean lokal, baru setelah itu diizinkan untuk sleep.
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

/// Menjalankan `!Send` future di `SPAWN_CORE` dan menunggu hasilnya.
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
    // Dua variabel lokal `Rc<Cell>` membuat future ini menjadi `!Send`; keduanya hanya
    // dibuat dan digunakan di worker core, tidak pernah di thread pemanggil.
    let base = Rc::new(Cell::new(1u32));
    let step = Rc::new(Cell::new(41u32));
    assert_ne!(thread::current().id(), caller);
    base.set(base.get() + step.get());
    base.get()
  })?;
  assert_eq!(block_on(handle), Ok(42));

  // Membangunkan worker thread yang sedang sleep agar loop-nya dapat mengamati flag stop.
  stop.store(true, Ordering::Release);
  park.wake()?;
  join.join().expect("worker thread");
  Ok(())
}

/// Mendistribusikan socket simulasi dengan pemilihan acak power-of-two, dan memeriksa pelepasan beban.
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

  // Core 0 bertindak sebagai acceptor: setiap socket dipilih oleh acak
  // power-of-two, lalu dipindahkan melalui ring berarah target core.
  let acceptor = port_li.first_mut().expect("core 0");
  for fd_id in 0..CONN_CNT {
    let target = acceptor.dispatch(MockUnboundSock { fd_id }, addr_for(fd_id))?;
    assert!(target < CORE_CNT, "target {target} outside the mesh");
  }

  // Setiap port menguras socket yang dituju ke core-nya.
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

  // Membuang socket yang diterima, membebaskan semua guard, dan mengatur ulang tabel beban ke nol.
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

Komunikasi lintas-core memiliki dua pendekatan umum: berbagi satu antrean global, atau membangun saluran independen untuk setiap pasang core. Antrean global membutuhkan sinkronisasi global; semakin banyak core, semakin berat contention-nya; saluran independen membatasi contention pada satu pasang core, tetapi memori slot untuk `core_cnt²` ring bisa jauh melebihi volume komunikasi aktual. `hio_mesh` mempertahankan sifat tanpa kunci saluran independen, sekaligus menunda alokasi slot hingga penulisan pertama: biaya tetap hanya `core_cnt²` kepala ring dan `core_cnt` gate pembangunkan; biaya aktual tumbuh seiring pasangan terarah yang aktif. Pasangan core yang idle tidak mengalokasikan slot dan tidak menimbulkan contention cache line.

Desain tepi tidur ditujukan untuk asimetri biaya di kedua sisi. Pengirim hanya mengeksekusi satu `light_barrier` dan satu baca status per pesan; target `CORE_RUNNING` atau `CORE_NOTIFIED` tidak memicu system call; konsumen hanya mengeksekusi satu `heavy_barrier` per sleep, dan menutup jendela lost-wake dengan ulang-periksa antrean setelah masuk ke status tidur. Hanya pengirim yang mengklaim dari `CORE_SLEEPING` ke `CORE_PENDING` yang memanggil pembangunkan backend, dan `CORE_NOTIFIED` baru dipublikasikan setelah backend menerima; jika gagal, kembali ke `CORE_SLEEPING`, dan notifikasi pengirim berikutnya akan menginisiasi pembangunkan ulang. Pengirim yang menemui klaim `CORE_PENDING` yang sedang dalam perjalanan akan menunggu hingga selesai sebelum memutuskan, sehingga tidak akan ada tepi di mana klaim yang sudah dibuat tapi belum tersampaikan dianggap sudah diberitahu. Gate di-pad per cache-line secara independen per core, sehingga notifikasi satu pengirim tidak akan menginvalikan status tidur core tetangga.

Penempatan socket menggunakan seleksi acak kedua: setiap kali hanya membaca dua penghitung relaxed dua core dan memilih yang lebih ringan, tidak memerlukan lock global, tidak memerlukan snapshot atomik semua core. Penghitung di `CoreLoadTable` masing-masing independen, hasil seleksi hanya sebagai hint penempatan bukan titik sinkronisasi; kebenaran sebenarnya dijamin oleh `OwnedConnGuard`, ring penuh, cancel, dan tutup akan rollback tepat satu kali okupasi saat amplop di-drop. State selector tetap di core lokal bersama port, `PowerOfTwo` dan `RoundRobin` berwaktu konstan, `LeastLoaded` berupa pemindaian linier.

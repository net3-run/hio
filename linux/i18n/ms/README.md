[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_linux

Backend Linux bagi masa jalan hio, dilaksanakan terus berasaskan antara muka kernel mentah `io_uring`, menyediakan pengesanan topologi, pengaktifan hibrid, slot fail tetap, TCP, TLS kernel, pemprosesan kelompok UDP dan agregasi segmen, soket domain Unix serta primitif fail tak segerak kepada gelung pelaksanaan satu teras.

Permintaan kernel berasaskan penyempurnaan memegang penimbal dan status deskriptor sehingga dikembalikan, manakala thread sistem biasa tidak tergolong dalam mana-mana gelung. `hio_linux` memakukan instans gelung, slot dalam transit dan kolam penimbal pada satu teras pekerja, dengan hanya pemegang pengaktifan `LinuxWake` dikongsi merentas thread; pengaktifan mengutamakan bendera terjaga atom yang dikongsi, dan teras pekerja dalam proses yang sama boleh menyerahkan peristiwa penyempurnaan terus melalui gelung mesej.

## Ciri Teras

- Antara muka kernel tanpa pembungkus: entri giliran penyerahan, entri giliran penyempurnaan dan pengepala gelung kongsi dipetakan bait demi bait mengikut ABI kernel, disahkan melalui penetapan saiz dan ofset semasa penyusunan, tanpa melalui pustaka pembungkus pihak ketiga.
- Rundingan ciri berperingkat: pengawalan gelung mengundurkan bendera yang mencetuskan `EINVAL` mengikut tahap sokongan versi kernel, manakala pengesanan kod operasi dan pendaftaran deskriptor gelung diaktifkan sedaya upaya serta kembali ke laluan generik apabila tidak disokong.
- Pengaktifan hibrid rentas teras: `LinuxWake` memegang bendera terjaga, `eventfd` dan deskriptor gelung sasaran; tiada panggilan sistem dicetuskan apabila teras sasaran tidak tidur, penghantaran tanpa pemegang `IORING_OP_MSG_RING` diutamakan merentas teras pekerja, manakala thread biasa kembali menggunakan `eventfd`.
- Pembatalan tak segerak dan pengambilan semula sumber yatim: apabila `OpFuture` digugurkan dalam keadaan dalam transit, pemilikan penimbal dipindahkan kepada konteks slot dan pembatalan tak segerak dimasukkan ke dalam giliran; penimbal, blok pinjaman gelung penimbal atau deskriptor yang baharu diterima hanya dibebaskan selepas kernel akhirnya mengembalikannya.
- Satu hantaran tunggu: penjejakan kebangkitan dan hantaran terkumpul masuk ke teras bersama satu `submit_and_wait(1, ...)` yang sama; pusingan tunggu tidak lagi menanggung satu panggilan sistem tambahan untuk hantaran.
- Kitar semula buffer sementara: pembukaan laluan pendek dan penghuraian-pengumpulan kecil berkongsi `ScratchPool` dalam pendorong; buffer laluan dan jadual `iovec` dikitar semula mengikut pusingan, dan dikutip secara berperingkat mengikut had simpanan apabila kosong.
- Cari slot tunggal: acara siap menggunakan satu `get_checked_mut` untuk pada masa sama mengesahkan generasi dan memperoleh slot; acara siap yang telah dibebaskan atau tamat tempoh terus dibuang, tiada pencarian jadual berulang.
- Pemusnahan selaras: `LinuxFile` dan `LinuxSock` berkongsi teras tunggal `Rc<OwnedFd>`; operasi dalam talian masing-masing memegang salinan; `Drop` melalui `file_drop` / `sock_drop` lalai membebaskan dengan selamat pembatalan pada benang pemanggil, tidak menteroka tugasan.
- Pemulihan kongsi bersyarat: `has_dirty_reclaim` hanya ditetapkan benar apabila halaman boleh pulih muncul dalam slab, hook pemulihan didaftarkan, atau buffer terkumpul melebihi had simpanan; gelung idle boleh memblok tanpa terhingga tanpa berputar.
- Potongan ciri ortogon: `net`, `tcp`, `udp`, `uds`, `fs` dan `ktls` masing-masing dikawal secara bebas semasa penyusunan; sasaran bukan Linux masih boleh disusun seperti biasa, dengan hanya `LinuxError` dieksport.

## Pengawalan Ciri

| Nama ciri         | Turut mengaktifkan                    | Keupayaan baharu                                                                                                                                         |
| ---------- | ------------------ | ------------------------------------------------------------------------------------ |
| Ciri lalai kosong | Tiada                                 | `LinuxPlatform`, `LinuxDriver`, `LinuxWake`, `LinuxTopo`, `LinuxClock`, `LinuxError`                                                                     |
| `net`             | Tiada                                 | Jadual slot fail tetap jarang, `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf`                                                             |
| `tcp`             | `net`                                 | Pelaksanaan `TcpDriver`, penerimaan paket terurus gelung penimbal (termasuk pengisian semula `ENOBUFS`) dan pemundaran penulisan sifar salinan `SEND_ZC` |
| `ktls`            | Tiada (perlu mengaktifkan `tcp` juga) | Pemasangan kunci `SOL_TLS` / `TCP_ULP` dan `AsKtlsFd`                                                                                                    |
| `udp`             | `net`                                 | Pelaksanaan `UdpDriver`, penghantaran/penerimaan kelompok 64 paket, agregasi segmentasi GSO/GRO dan laluan pantas ledakan tak menyekat                   |
| `uds`             | `net`                                 | Pelaksanaan `UdsDriver`, serta penubuhan sambungan dan penghantaran/penerimaan tak segerak bagi soket laluan dan abstrak `AF_UNIX`                       |
| `fs`              | Tiada                                 | `LinuxFile`, baca/tulis berkedudukan `FsDriver`, `O_DIRECT`, `fsync`/`fdatasync`, praperuntukan dan pengurusan direktori                                 |

Apabila `fs` dan `tcp` diaktifkan serentak, `LinuxDriver` turut melaksanakan `SendFileDriver`, menggunakan kolam paip untuk menyiapkan pemindahan sifar salinan daripada fail ke soket melalui `splice`.

## Susun Atur Fail

- `src/lib.rs`: organisasi modul, pengawalan ciri dan eksport awam akar crate.
- `src/error.rs`: `LinuxError` dan penukarannya kepada `io::Error`.
- `src/topo.rs`: penghuraian topologi `LinuxTopo` (mematuhi kuota cgroup/cpuset) dan `LinuxClock`.
- `src/uring/abi.rs`: struktur kernel, pemalar, `op_code` dan pembungkus panggilan sistem bagi `io_uring`.
- `src/uring/ring.rs`: pemetaan memori gelung serta pendahuluan kursor penyerahan dan penyempurnaan.
- `src/uring/mod.rs`: pelaksanaan gelung peristiwa `LinuxPlatform` dan `LinuxDriver`.
- `src/wake.rs`: pelaksanaan `LinuxWake` bagi bendera terjaga atom, `eventfd` dan pengaktifan gelung mesej.
- `src/cancel.rs`: `UringOp`, mesin keadaan pembatalan dan pengambilan semula `OpFuture`, serta primitif tamat masa.
- `src/net.rs`: slot fail tetap jarang, `LinuxSock`, `UnboundSock`, `LinuxBufPool` dan `NetDriver`.
- `src/bufring.rs`: gelung penimbal berdaftar kernel `PbufRing` dan kitar semula slot.
- `src/tcp.rs`: `TcpDriver`, penghantaran/penerimaan bervektor dan penubuhan sambungan `MSG_FASTOPEN`.
- `src/tcp_zc.rs`: penerimaan paket terurus, pemulihan kendiri `ENOBUFS` gelung penimbal dan penghantaran sifar salinan `SEND_ZC`.
- `src/ktls.rs`: struktur kunci `SOL_TLS` dan `install_ktls_key`.
- `src/udp.rs`: `UdpDriver`, pengekodan/penyahkodan mesej kawalan GSO/GRO dan pemundaran automatik pada kernel yang tidak menyokongnya.
- `src/uds.rs`: `UdsDriver` dan pengambilan semula deskriptor yang diterima daripada sambungan yatim.
- `src/fs.rs`: set lengkap primitif fail, direktori dan penyegerakan tak segerak bagi `LinuxFile` dan `FsDriver`.
- `src/splice.rs`: pengurusan paip berasaskan kolam dan `SendFileDriver`.
- `examples/wake_cancel.rs`: demonstrasi pengaktifan merentas thread, operasi kosong tak segerak dan pemulangan penimbal apabila tamat masa.

## Penggunaan dan Antara Muka

Contoh lengkap yang boleh dijalankan berikut sepadan dengan `examples/wake_cancel.rs`:

```rust
//! Hybrid wake, async no-op and buffer-returning timeout on one Linux loop.

#[cfg(target_os = "linux")]
use std::io;

#[cfg(target_os = "linux")]
mod imp {
  use std::{
    future::Future,
    io,
    pin::pin,
    task::{Context, Poll, Waker},
    thread,
    time::Duration,
  };

  use hio_linux::LinuxPlatform;
  use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

  /// Runs the demonstration.
  pub fn run() -> io::Result<()> {
    let (driver, wake) = LinuxPlatform::new_driver(&DriverCfg::new())?;

    // A plain operating-system thread owns no ring, so it raises the counter.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // The async no-op resolves through the same loop.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // The timeout keeps the buffer alive and hands it back on expiry.
    let mut timeout = pin!(driver.timeout_with_buf(Duration::from_millis(5), vec![0u8; 4]));
    let (res, buf) = loop {
      if let Poll::Ready(pair) = timeout.as_mut().poll(&mut cx) {
        break pair;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    };
    res?;
    assert_eq!(buf.len(), 4);
    Ok(())
  }
}

#[cfg(target_os = "linux")]
fn main() -> io::Result<()> {
  imp::run()
}

#[cfg(not(target_os = "linux"))]
fn main() {}
```

### Pemacu Asas dan Pengaktifan Rentas Teras

- `LinuxPlatform` melaksanakan `Platform`, dan mencipta `Rc<LinuxDriver>` yang terikat pada thread semasa serta `LinuxWake` yang boleh dipindahkan merentas thread melalui `new_driver`.
- `LinuxDriver` melaksanakan `IoDriver` (`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`), dan menyediakan `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` serta kaedah pemerhatian status (`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`).
- `LinuxWake` melaksanakan `RemoteWake`; `wake` digunakan oleh thread biasa, manakala `wake_from_core` mengutamakan penghantaran terus melalui gelung mesej apabila thread pemanggil memegang pemacu.
- `op_code` mendedahkan pemalar kod operasi `io_uring` yang digunakan oleh prob dalaman.

### Pengesanan Topologi dan Jam

- `LinuxTopo` melaksanakan `Topology`, membaca CPU sistem, nod NUMA, kumpulan hiperthread dan sekatan cpuset/cgroup, serta menyediakan pengikatan afiniti teras.
- `LinuxClock` melaksanakan `Clock`, dengan `mono_now_ns` mengembalikan cap masa nanosaat monoton.
- `platform::IS_NATIVE` menunjukkan sama ada binaan semasa menyasarkan platform Linux.

### Soket Generik dan Jadual Fail Tetap

Ciri `net` perlu diaktifkan.

- `UnboundSock` membungkus deskriptor soket asas yang belum terikat pada gelung `io_uring` tertentu (melaksanakan `AsRawFd` dan `AsFd`, dengan `domain` / `sock_type` untuk menyemak famili protokol dan jenis), dan boleh dipindahkan ke teras sasaran melalui `sock_adopt`.
- `LinuxSock` memasang indeks slot fail tetap pilihan (`fixed_idx`, `raw_fd`, `detach_fd`, `domain`, `sock_type`), dan semasa pemusnahan mengikut pemilikan, slot didaftarbatal serta deskriptor ditutup secara automatik.
- `LinuxBufPool` dan `LinuxManagedBuf` menyediakan penimbal penerimaan yang diuruskan mengikut arena halaman; pendaftaran gelung penimbal kernel disokong (`pbuf_active`, `enobuf_cnt`, `alloc`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`, `buf_cap`, `buf_len`).
- `LinuxDriver` melaksanakan `NetDriver` (`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, `sock_drop` lalai), dan menyediakan pemerhatian jadual fail tetap serta antaramuka penjejakan (`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`, `submit_poll_sock`).

### Pengangkutan TCP dan Penyulitan Kernel

- Selepas ciri `tcp` diaktifkan, `LinuxDriver` melaksanakan `TcpDriver`, meliputi `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (menyokong penubuhan sambungan TFO), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` dan `tcp_shutdown`.
- Apabila `tcp` dan `ktls` diaktifkan serentak, `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, pemalar `TLS_CIPHER_*` dan keluarga struktur `TlsCryptoInfo` dieksport; `LinuxSock` menyediakan pelaksanaan `AsKtlsFd` yang boleh digunakan untuk menyuntik kunci hantar dan terima ke dalam kernel.

### Pemprosesan Kelompok UDP dan Agregasi Segmen

Ciri `udp` perlu diaktifkan.

- `LinuxDriver` melaksanakan `UdpDriver`, merangkumi konfigurasi segerak (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), penghantaran/penerimaan satu paket dan berkelompok secara tak segerak (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) serta laluan pantas tak menyekat (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`).
- Had setiap kelompok ialah 64 datagram, manakala had muatan satu paket GSO ditetapkan mengikut famili protokol kepada 65507 bait bagi IPv4 / 65487 bait bagi IPv6 natif (`gso_max_seg` mengembalikan 1 jika prob gagal atau diturunkan); apabila kernel tidak menyokong `UDP_SEGMENT` atau melaporkan ralat kerana had dilebihi, penghantaran akan dipecahkan secara automatik atau dialihkan ke laluan `sendmmsg`.

### Soket Domain Unix

Ciri `uds` perlu diaktifkan.

- `LinuxDriver` melaksanakan `UdsDriver`, menyediakan `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` dan `uds_shutdown`, serta menyokong soket laluan dan ruang nama abstrak.

### Operasi Fail dan Penghantaran Sifar Salinan

- Apabila ciri `fs` diaktifkan, `LinuxFile` (dengan `raw_fd` dan `AsRawFd`) dieksport; `LinuxDriver` melaksanakan `FsDriver`, menyediakan pemeriksaan `direct_supported`, `file_open`, `file_read_at`, `file_write_at`, `file_sync` (`SyncMode::Data` dan `SyncMode::Barrier` melalui `IORING_FSYNC_DATASYNC`), `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` lalai, serta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- Apabila `fs` dan `tcp` diaktifkan serentak, `LinuxDriver` melaksanakan `SendFileDriver::send_file_raw`, menyimpan pasangan paip khusus teras dalam cache dan memindahkan julat fail secara tak segerak ke soket aliran melalui `splice`.

### Binaan Silang Bukan Linux

Bagi sasaran bukan Linux, jenis pemacu, rangkaian dan fail tidak dieksport; hanya `LinuxError` dan `From<LinuxError> for io::Error` dikekalkan, bagi memastikan ruang kerja peringkat atas dapat disusun dan diperiksa merentas platform dalam persekitaran seperti macOS dan Windows.

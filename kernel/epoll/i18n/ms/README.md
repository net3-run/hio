# hio_epoll

Backend jenis kesiapan Linux untuk runtime hio. Ia menampung kitaran peristiwa teras tunggal dengan pendaftar `epoll` tunggal, dan menyediakan rangsangan rentas thread, topologi dan jam, pengurusan kesiapan soket, TCP, UDP, soket domain Unix, operasi fail, pengawasan isyarat serta penghantaran `sendfile`.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) boleh menggunakan crate ini secara langsung, atau boleh jatuh kembali kepada crate ini dalam mod automatik apabila teras tidak menyokong `io_uring` (contohnya di bawah 5.1) atau kuasa kontena terhad. Kedua-duanya berkongsi set jenis awam dan kontrak pemacu [hio_trait](https://docs.rs/hio_trait) yang sama; protokol lapisan atas tidak perlu mengetahui backend sebenar yang digunakan.

`epoll` tidak dapat memacu fail konvensional; panggilan yang melibatkan cakera diserahkan kepada thread kolam cakera kongsi yang dimulakan mengikut keperluan, dan peristiwa siap digunakan kembali kitaran peristiwa melalui rangsangan.

## Ciri utama teras

- Kitaran peristiwa pendaftar tunggal: `epoll_create1` mencipta kitaran, `epoll_pwait2` mengumpul peristiwa siap dengan masa tamat nanodetik (teras lama jatuh kembali kepada `epoll_wait` pembundar ke atas milidetik), maksimum 128 peristiwa dalam satu pusingan, 32 slot disisihkan selepas kutipan keadaan kosong.
- Pemicu tepi: soket diregistrasi sekali dengan minat baca `EPOLLIN | EPOLLET | EPOLLRDHUP` semasa pengangkatan; tepi baca hanya melaporkan perubahan keadaan sebenar; `HIO_EPOLL_ET=0` boleh jatuh kembali kepada pemicu paras semasa pembinaan kitaran. `EPOLLOUT` kekal pada pemicu paras dan hanya dipasang apabila penulih berhenti, elak keadaan boleh tulis yang hampir sentiasa benar supaya kitaran boleh tidur. Setiap soket merekod pola minat yang didaftarkan teras, hanya hantar `EPOLL_CTL_MOD` apabila pola berubah; kegagalan pengubahsuian akan menghapuskan bit kesiapan kekangan dan menyerahkan ralat kepada penungguan seterusnya, tidak pernah dianggap siap digunakan.
- Gerbang kekangan kesiapan sisi baca: apabila bacaan sekali lebih pendek daripada keupayaan penimbal, soket dibuktikan telah dikosongkan, segera hapuskan `RD_READY` / `RD_ASSUMED`, penerimaan seterusnya berhenti di `epoll_pwait2`; apabila baca penuh tingkap, kekangan bit disimpan, teras pemicu tepi tidak akan melaporkan status boleh baca yang sama secara berulang, bit kekangan membolehkan penerimaan seterusnya terus masuk ke teras tanpa berhenti selama-lamanya. Hasil sifar (penutup separa lawan) juga mengekalkan bit kekangan, bacaan seterusnya terus kembali 0. Dokumentasi mod menyatakan invariant "kosong sehingga `EAGAIN` atau kekangan tingkap penuh" ini.
- Kekangan kesiapan dan pengesahan generasi: penyampul pemegang kongsi [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock` enjin, terus memiliki `Rc<SockReady>`, laluan panas membaca bit kekangan, tidak meminjam pemacu atau mencari meja; `SockReadyTable` mengesahkan generasi `ReadyKey` untuk setiap slot, peristiwa teras lewat tidak akan menjangkau slot yang telah dibebaskan atau digunakan semula.
- Pengasingan ralat penutup separa dan tamat tempoh: `EPOLLRDHUP` direkod sebagai `RD_EOF`, hanya menunjukkan lawan menutup sisi tulis, tidak merangsang penunggu tulis; apabila berhadapan `WouldBlock`, hapuskan bit kekangan dan `RD_ERR` tamat tempoh, ralat yang masih wujud akan dilaporkan oleh `EPOLLERR` seterusnya.
- Tanpa penghantaran isyarat: laluan `send` secara seragam membawa `MSG_NOSIGNAL`, reset lawan dikembalikan sebagai ralat, tidak menghasilkan `SIGPIPE`.
- Pengintipan sibuk soket: apabila `DriverCfg.net_busy_poll_us` bukan sifar, soket diangkat (termasuk `sock_from_std_tcp` / `sock_from_std_udp`) menetapkan `SO_BUSY_POLL` sekali, dan mengikut teras semasa thread panggilan menetapkan `SO_INCOMING_CPU`, supaya lapisan rangkaian mengekalkan interupsi lembut penerimaan soket ini di teras yang sama. Apabila teras tidak menyokong atau menolak mana-mana pilihan, hanya kekalkan laluan interupsi lalai, pengangkatan masih berjaya.
- Rangsangan rentas thread: `EpollWake` terdiri daripada `eventfd` dan `AwakeFlag` kongsi. Kitaran sasaran sedang berjalan hanya tetapkan bendera, tulis pengira hanya apabila kitaran sasaran hampir tidur; rangsangan selepas kitaran ditutup adalah operasi kosong.
- Pusingan bersih tanpa pinjaman: keadaan pengawasan isyarat dikekangan di `EpollDriver`, pusingan penuh skip pinjaman keadaan isyarat apabila tiada pengawasan; empat antrean pembebasan berlaten thread-tempatan semak kosong dahulu, pusingan kosong tidak melakukan penurunan rujukan lemah dan tidak mengambil pinjaman antrean.
- Pemulangan meja slot generasi: slot pengawasan direktori / proses / pendaftar mentah dan pengawasan pendakian diurus oleh `GenSlab` [hio_slab](https://docs.rs/hio_slab), penetapan indeks dan generasi O(1), peristiwa teras lewat tidak akan menjangkau slot yang telah dibebaskan atau digunakan semula.
- Pemulangan tapak kongsi: [hio_posix](https://docs.rs/hio_posix) menyediakan kolam thread fail dan pembantu soket, [hio_linux_sys](https://docs.rs/hio_linux_sys) menyediakan topologi, jam, enjin isyarat, pengimbasan direktori beramai-ramai, terbitan proses, memori kongsi, pengawasan fail dan pengintipan pendaftar mentah, kedua-dua backend Linux berkongsi satu set pelaksanaan.
- Salinan sifar dalam teras: apabila `fs` dan `tcp` dibuka serentak, laksanakan `SendFileDriver`, hantar selang fail ke soket aliran melalui `libc::sendfile`, maksimum 1 MiB setiap penghantaran, berhenti di kesiapan boleh tulis apabila penimbal penuh untuk penghantaran sambungan.
- Penghancuran selaras: `Drop` `EpollSock` membatalkan secara selamat di thread pemanggil untuk membatalkan minat, memulangkan slot, menutup pendaftar dan merangsang tugas berhenti; `EpollFile` berkongsi pendaftar melalui `Rc<OwnedFd>`, operasi sedang berjalan masing-masing memegang salinan, pemegang terakhir menutup. Lapisan atas terus membuang pemegang melalui `sock_drop` / `file_drop` lalai, pelepasan tidak melancarkan tugas.
- Potongan ciri ortogonal: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` masing-masing dikawal, memperkalkan primitif yang sepadu mengikut keperluan; sasaran bukan Linux masih boleh dikompilasi.

## Gerbang ciri

| Nama ciri     | Aktifkan serentak | Keupayaan baharu                                                                                                  |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| Ciri lalai kosong | Tiada       | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                   |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, keadaan sedia soket dan `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | implementasi `TcpDriver`, penerimaan dan penghantaran vektor, pakej penerimaan terurus blok sewa mengikut kelas saiz adaptif                                  |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | implementasi `UdpDriver`, penerimaan dan penghantaran batch 64 pakej, penerimaan dan penghantaran ECN serta penghantaran bersegmen                                          |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | implementasi `UdsDriver`, soket namespace abstrak dan laluan                                                 |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, enjin [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) yang dikongsi                              |
| `ktls`     | `hio_linux_sys/ktls` | Apabila `tcp` turut diaktifkan, `EpollSock` melaksanakan `AsKtlsFd`: `ktls_supported` melaporkan hasil peninjisauan, `install_ktls` memasang kunci penerimaan dan penghantaran melalui `install_ktls_stream` |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, pemegang isyarat ialah `LinuxSignal` dari hio_linux_sys                                  |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` dan `EpollShm`                                                                        |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` dan `proc_kill`                                                   |
| `tty`      | `hio_posix/tty` | `TtyDriver` dan `EpollRawGuard`                                                                     |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, penantauan direktori, tunggu keluar proses, tunggu penerang asal dan penantauan jadual gantungan `EpollMountWatch`            |

Apabila `fs` dan `tcp` dibuka serentak, `EpollDriver` melaksanakan `SendFileDriver` secara tambahan.

## Susun atur fail

- `src/lib.rs`: susunan mod, gerbang ciri dan eksport awam akar crate.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, gelung peristiwa `epoll`, keadaan sedia yang dikongsi `ReactorInner`, pengosongan bantuan dan barisan tangguh `hio_slab::DeferQueue` (perubahan kepentingan tulisan, pelepasan soket/pemantauan).
- `src/wake.rs`: `EpollWake` yang terdiri daripada `eventfd` dan `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, pelaksanaan `ReactorHost`, teruskan `NetDriver` / `NetStdDriver` ke enjin kongsi, serta gerbang kekangan kesiapan baca (`note_stream_read`).
- `src/tcp.rs`: teruskan `TcpDriver` dan penghantaran sebaran `MSG_NOSIGNAL` `StreamVecHost`.
- `src/udp.rs`: teruskan `UdpDriver` dan jatuh kembali paket demi paket `UdpBatchHost`.
- `src/uds.rs`: teruskan `UdsDriver`; laluan dan ruang nama abstrak dikodkan oleh enjin kongsi.
- `src/fs.rs`: pemegang `EpollFile` tidak lutsinar, pengikatan `FsBlockHost` dan teruskan `FsDriver`; operasi umum disediakan oleh `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, baca tulis sebaran berkumpul, kunci selang, pautan dan tandapan masa.
- `src/fs_bulk.rs`: menyerahkan pengimbasan direktori beramai-ramai dan maklumat kisi hio_linux_sys kepada kolam cakera untuk dilaksanakan.
- `src/signal.rs`: `SignalDriver`, sambungan daftar isyarat peringkat proses hio_linux_sys.
- `src/watch.rs`: `WatchDriver` dan meja slot token berasaskan `GenSlab`; pengawasan direktori, tamat proses dan penungguan pendaftar mentah.
- `src/mount.rs`: pengawasan meja pendakian `EpollMountWatch` dan meja slot penungguan berasaskan `GenSlab`.
- `src/proc.rs`: `ProcSpawnDriver`, pengikatan pelaksanaan terbitan proses hio_linux_sys.
- `src/shm.rs`: `ShmDriver` dan `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, memindahkan selang fail melalui `libc::sendfile`.
- `src/net_ext.rs`: penalaan soket `NetExtDriver` dan eksport pemegang asli.
- `src/uds_pass.rs`: penghantaran pelbagai pendaftar, `MAX_PASS_FD` dan pembantu hantar terima daripada enjin kongsi.
- `src/tty.rs`: mod mentah terminal dan baca tulis saiz.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` dan `epoll.rs` menutupi kawalan sedia, jadual slot dan barisan tangguh; ujian integrasi berada di direktori akar `tests/`.
- Topologi dan jam disediakan oleh hio_linux_sys, crate ini tidak mengeksport semula.

## Penggunaan dan antara muka

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // Thread lain boleh salin EpollWake kemudian panggil wake.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### Pemacu teras dan rangsangan rentas thread

- `EpollPlatform` melaksanakan `Platform`: `probe_topo` mengembalikan `LinuxTopo` hio_linux_sys, `new_driver` mencipta `Rc<EpollDriver>` terikat thread semasa dan `EpollWake` yang boleh disalin rentas thread. `EpollDriver::new` adalah privat, pembinaan secara seragam melalui pintu masuk ini.
- `EpollDriver` melaksanakan `IoDriver`: `flush_submit` (model kesiapan tiada antrean hantar, kembalikan bilangan penghantaran isyarat terkunci pusingan ini), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (kembalikan pendaftar `epoll`) dan `local_wake`.
- `EpollDriver::cfg()` mengembalikan `DriverCfg` semasa pembinaan; `register_aux_drain` mendaftarkan hook pembuangaan bantuan rujukan lemah; selepas `fs` dibuka, `fs_pool_started` dan `fs_pool` masing-masing melaporkan dan mula kolam cakera kitaran ini.
- `EpollWake` melaksanakan `RemoteWake`, `wake` boleh dipanggil di thread mana-mana. Pemegang dijana oleh `new_driver`, salinan berkongsi `eventfd` yang sama; panggilan selepas kitaran ditutup menjadi operasi kosong.
- `hio_posix::aux::AuxDrain::drain` mengembalikan bilangan item diproses pusingan ini. `submit_wait` membuang sumber berdaftar sekali sebelum tidur dan selepas kembali, item yang ditolak thread teras tidak perlu menunggu pemacu.

### Topologi dan jam

- `LinuxTopo` hio_linux_sys melaksanakan `Topology`, membaca CPU logik yang dibenarkan dan menyediakan `pin_current`, `pin_verify` untuk penguncian teras.
- `LinuxClock` hio_linux_sys melaksanakan `Clock`, `now_ns` membaca jam monotonik; `mono_now_ns` mengembalikan petak masa nanodetik jam yang sama.
- `platform::IS_NATIVE` menunjukkan sama ada pembinaan semasa bertujuan untuk platform Linux.

### Soket dan penimbal

Perlu membuka ciri `net`.

- `UnboundSock` membungkus pendaftar yang belum dipunyai kitaran tertentu, melaksanakan `AsRawFd` dan `AsFd`, boleh gunakan `domain`, `sock_type` untuk melihat keluarga protokol dan jenis, dan pindahkan mengikut nilai ke teras sasaran.
- `EpollSock` ialah soket yang telah diangkat oleh kitaran, menyediakan `raw_fd`, `domain`, `sock_type` dan `AsRawFd`. Jenis ini tidak boleh rentas thread; selepas ditutup `raw_fd` mengembalikan `-1`.
- `EpollBufPool` dan `EpollManagedBuf` masing-masing ialah alias jenis `ManagedBufPool` dan `ManagedBuf` dalam [hio_buf](https://docs.rs/hio_buf), berkongsi pelaksanaan yang sama dengan backend lain.
- `EpollDriver` melaksanakan `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` dan `sock_drop` lalai; juga melaksanakan `NetStdDriver`, menyediakan `sock_from_std_tcp` dan `sock_from_std_udp`.
- Pendaftar baharu secara seragam ditetapkan sebagai tidak serentak dan `FD_CLOEXEC`, dan gunakan `SockCfg` untuk terapkan pilihan seperti penggunaan semula alamat, penimbal hantar terima dan `IPV6_V6ONLY`.

### TCP dan penghantaran fail

Perlu membuka ciri `tcp`.

- `EpollDriver` melaksanakan `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` dan `tcp_shutdown`.
- `tcp_connect_with` pertama selesaikan sambungan biasa kemudian hantar paket pertama; sambungan asynchronous menggunakan kesiapan boleh tulis sebagai isyarat, dan gunakan `SO_ERROR` untuk membezakan berjaya dan ditolak.
- `tcp_recv_managed` hanya menerima kesiapan baca yang dihantar teras, sewa blok kolam mengikut kelas saiz adaptif 3-bit setiap soket (K1/K2/K4/K16/K64, awal K4): baca penuh keupayaan blok naik satu tahap, baca pendek berturut-turut turun satu tahap, `EAGAIN` kekalkan tahap. Laluan panas tidak lagi panggil `FIONREAD`, dan tidak lagi perlu `MSG_PEEK` untuk mengesahkan tepi usang; `FIONREAD` hanya kekal sebagai antara muka pertanyaan keupayaan awam `NetExtDriver::sock_fionread`.
- Penerimaan vektor menggunakan `readv`, penghantaran vektor menggunakan `sendmsg` dengan `MSG_NOSIGNAL`, sehingga 16 `iovec` diletakkan pada tumpukan, melebihi itu dipindahkan ke timbunan dan tertakluk `UIO_MAXIOV`. `tcp_send_zc` di `epoll` tiada laluan salinan sifar, sama dengan `tcp_send`.
- Apabila `fs` dan `tcp` dibuka serentak, `SendFileDriver::send_file_raw` memindahkan selang fail melalui `sendfile`; offset melebihi julat boleh diwakili `i64` akan memaparkan ralat, panjang dipotong mengikut selang boleh diwakili yang tinggal, permintaan panjang sifar terus kembali.
- Apabila `ktls` diaktifkan, implementasi `AsKtlsFd` pada `EpollSock` melaporkan hasil cache `probe_kernel_tls` melalui `ktls_supported`, `install_ktls` menolak pemegang bukan aliran sebelum memasang kunci penerimaan dan penghantaran melalui `install_ktls_stream`; apabila ciri ini tidak diaktifkan, `AsKtlsFd` adalah implementasi kosong dan bit keupayaan set kepada palsu.

### Pemindahan UDP

Perlu membuka ciri `udp`.

- `EpollDriver` melaksanakan `UdpDriver`: konfigurasi serentak `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; penerimaan dan penghantaran tidak serentak `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; laluan pantas tidak blok `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- Had batch tunggal ialah 64 paket. Hantar terima batch utamakan sekali `recvmmsg`, `sendmmsg` untuk selesaikan batch penuh, apabila teras tidak melaksanakannya jatuh kembali kepada `recvmsg`, `sendmsg` paket demi paket.
- `set_gro` menetapkan `UDP_GRO`; `gso_max_seg` dengan sekali percubaan menetapkan untuk mengesan sokongan `UDP_SEGMENT`, kembalikan had muatan mengikut keluarga alamat (IPv4 65507, IPv6 65487), kegagalan pengesan atau pengesetan semula kembalikan 1; `udp_send_gso` menggabungkan sehingga 64 segmen ke dalam sekali `sendmsg` dengan `UDP_SEGMENT`.
- Alamat tujuan soket tersambung divalidkan melalui lawan yang dikekangan oleh pengangkatan dan `udp_connect`, penghantaran batch tidak panggil `getpeername` batch demi batch; apabila alamat tujuan tidak sepadan masih ditolak sebagai `EISCONN`.

### Soket domain Unix

Perlu membuka ciri `uds`.

- `EpollDriver` melaksanakan `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` dan `uds_shutdown`, menyokong laluan fail sistem dan nama abstrak yang bait pertama NUL.
- `uds_bind` apabila berhadapan `EADDRINUSE` akan mengesan laluan dahulu; hanya butiran usang yang masih fail soket dan menolak sambungan yang akan dipadam dan cuba semula, perasu aktif dan fail biasa kekal apa adanya.

### Operasi fail

Perlu membuka ciri `fs`.

- `EpollFile` menyediakan `raw_fd`, `AsRawFd` dan `Debug`. Selepas ditutup `raw_fd` mengembalikan `-1`.
- `EpollDriver` melaksanakan `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` lalai, serta `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` menyokong `O_DIRECT` dan petua tutup simpanan; baca tulis kedudukan menggunakan `pread` dan `pwrite`, tidak bergerak kursor fail kongsi; `SyncMode::Data` dan `Barrier` `file_sync` melalui `fdatasync`, `Full` melalui `fsync`.
- `EpollDriver` melaksanakan `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` dan `fs_set_time`.

### Isyarat

Perlu membuka ciri `signal`.

- `EpollDriver` melaksanakan `SignalDriver`, `Cap::signal` ialah `POSIX_SUPPORTED`, dan menyediakan `signal_open`, `signal_next` dan `signal_close`; pemegang isyarat ialah `hio_linux_sys::signal::LinuxSignal`, berkongsi pendaftaran dan pemproses isyarat peringkat proses yang sama dengan backend `io_uring`.
- Keadaan pengawasan dikekangan pada pemacu, `signal_open` tetapkan benar, `signal_close` dan tutup kitaran kemaskan mengikut keadaan sebenar; pusingan tanpa pengawasan tidak mempinjam keadaan isyarat.

### Pembinaan rentas platform

Di sasaran bukan Linux, badan crate adalah kosong, pemacu, rangkaian, fail dan jenis isyarat tidak wujud. Ruang kerja lapisan atas boleh melengkapkan kompilasi dan semakan rentas platform di persekitaran macOS, Windows dan lain-lain.

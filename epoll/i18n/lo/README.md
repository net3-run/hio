# hio_epoll

ແຮ່ງານຍ້ອນແບບຝ່າງການ ສຳລັບ Linux ໃນ runtime ຂອງ hio. ມັນນຳໃຊ້ເຄື່ອງໝາຍ `epoll` ພຽງດຽວໜຶ່ງເພື່ອດູງຮັບວົງຈອນລາຍການແບບດຽວນິວເຄຼຍ, ໃຫ້ການປັກປ່ຽງຊີ້ຫຼັງຂ້າມແຮ່ງານ, ໂຄງສ້າງກັບໂມງ, ການບໍລິຫານຝ່າງການຂອງໂຊເຄັດ, TCP, UDP, ໂຊເຄັດ Unix ດົມ, ການເຮັດວຽກກັບໄຟລ໌, ການຟັງສັນຍານ ແລະ ການສົ່ງ `sendfile`.

[hio_linux](https://atomgit.com/net3/hio/blob/main/linux/i18n/zh/README.md) ສາມາດນຳໃຊ້ crate ນີ້ໂດຍກົງ, ຫຼືໃນໂໝດອັດຕະໂນມັດ ອາດແຈກກັບ crate ນີ້ໄດ້ເມື່ອ kernel ບໍ່ຮອງຮັບ `io_uring` (ເຊັ່ນ ຕ່ຳກວ່າ 5.1) ຫຼື ຫຼັກສິດຂອງ container ຖືກຈຳກັດ. ສອງຕົວໃຊ້ແບ່ງປັນປະເພດປະກາດທົ່ວໄປ ແລະ ສັນຍາສຳລັບແຮ່ງານຂອງ [hio_trait](https://docs.rs/hio_trait) ຊຶ່ງຕົກທຽບກັນ, ລະບົບ protocol ຂ້າງເທິບໍ່ຈຳເປັນຕ້ອງຮູ້ຈັກແຮ່ງານຍ້ອນຈິງ.

`epoll` ບໍ່ສາມາດນຳໃຊ້ກັບໄຟລ໌ທຳມະດາໄດ້, ການຮ້ອງຂໍທີ່ກ່ຽວຂ້ອງກັບແຖບຈະຖືກໂຄ່ງໃຫ້ແຮ່ງານໂຄງສ້າງແຖບຮ່ວມທີ່ເປີດໃຊ້ງານຕາມຄວາມຈຳເປັນ, ການເຈລະຈາສຳເລັດຈະກັບຄືນສູ່ວົງຈອນລາຍການຕາມການປັກປ່ຽງຊີ້ຫຼັງ.

## ຂໍ້ພິເສດຫຼັກ

- ວົງຈອນລາຍການດຽວເຄື່ອງໝາຍ: `epoll_create1` ເປີດວົງຈອນ, `epoll_pwait2` ດູດຮັບລາຍການທີ່ຝ່າງການດ້ວຍເວລາຖ້ວມປະລະພິດ nanosecond (kernel ໄຊ້ແກ່ຈະກັບຄືນໄປ `epoll_wait` ທີ່ຄິດແບບມູນກວ່າປະລະພິດ millisecond), ວົງຈອນດຽວຈັບໄດ້ຫຼາຍເຖິງ 128 ລາຍການ, ເມື່ອກັບຄືນແຖວ່ວ່າຈະເຫຼືອສູ່ 32 ຕຳແໜ່ງ.
- ແບບບ້ອນຂຶ້ນ: ເມື່ອດູດໂຊເຄັດ ຈະໄປສຽງ `EPOLLIN | EPOLLET | EPOLLRDHUP` ຄວາມສົນໃຈການອ່ານເທື່ອດຽວ, ປາກດ້ານອ່ານຂອງບ້ອນຂຶ້ນຈະລາຍງານພຽງການປ່ຽນແປງສະຖານະຕົວຈິງເທົ່ານັ້ນ; `HIO_EPOLL_ET=0` ສາມາດກັບຄືນໄປແບບປ່ຽນສະຖານະນິ້ງໃນເວລາເປີດວົງຈອນ. `EPOLLOUT` ຄຸ້ມຄອງແບບປ່ຽນສະຖານະນິ້ງ ແລະ ຖືກຕິດຕັ້ງພຽງເມື່ອຄົນຂຽນຖືກຫຼັງ, ເພື່ອຫຼຸດຜ່ອນສະຖານະຂຽນໄດ້ເກືອບຕົວຈິງໄວໆທີ່ເຮັດໃຫ້ວົງຈອນບໍ່ສາມາດພັກຜ່ອນໄດ້. ສຳລັບໂຊເຄັດແຕ່ລະຕົວ ຈະບັນທຶກແບບຄວາມສົນໃຈທີ່ kernel ຕີຕັ້ງໄວ້, ອັດຕາ `EPOLL_CTL_MOD` ພຽງເມື່ອແບບປ່ຽນ; ການແປງຂ້າດພ່ອນຈະລ້າງຊຸດເກັບທີ່ຝ່າງການ ແລະ ສົ່ງຂໍ້ຜິດພາດໄປໃຫ້ການຖ້ວມຄັ້ງຕໍ່ໄປ, ບໍ່ເຮັດໃຫ້ຮຽກສະເໝີວ່າຝ່າງການ.
- ປະຕາວັດ cache ແບບອ່ານຝ່າງການ: ເມື່ອອ່ານຄັ້ງດຽວໜ້າໜ້ອຍກວ່າຄວາມສູງແຖວ່ວ່າ ຈະສະແດງວ່າໂຊເຄັດຄົບຖ້ວນແລ້ວ, ລ້າງ `RD_READY` / `RD_ASSUMED` ທັນທີ, ການຮັບຄັ້ງຕໍ່ໄປຈະຖືກຫຼັງຢູ່ `epoll_pwait2`; ເມື່ອອ່ານເຕັມປ່ອງ ຈະຄ້າງ cache ໄວ້, kernel ແບບບ້ອນຂຶ້ນຈະບໍ່ລາຍງານສະຖານະອ່ານໄດ້ດຽວກັນຄືນໃໝ່, cache ໄວ້ເຮັດໃຫ້ການຮັບຄັ້ງຕໍ່ໄປເຂົ້າ kernel ໂດຍກົງໂດຍບໍ່ຖືກຫຼັງຕະຫຼອດ. ຜົນ 0 byte (ຟ້າທາງກົງກັນຂ້າມປິດເຄິ່ງ) ກໍຄ້າງ cache ໄວ້, ອ່ານຄັ້ງຕໍ່ໄປຈະສືບຕໍ່ກັບຄືນ 0 ຕົກທຽບ. ລາຍການກຳນົດຢູ່ໃນ module ເຮັດໃຫ້ເຫັນຄວາມບໍ່ປ່ຽນ "ຄົບຖ້ວນຈົນເຖິງ `EAGAIN` ຫຼື ຄ້າງເຕັມປ່ອງ" ນີ້ຢ່າງຊັດເຈນ.
- Cache ແບບຝ່າງການ ແລະ ການກວດສອບຮອບ: ສົ່ງຕາມໃນ shared engine ຂອງ [hio_reactor](https://atomgit.com/net3/hio/blob/main/reactor/src/lib.rs) `Sock`, ທຸງ `Rc<SockReady>` ໂດຍກົງ, ການອ່ານ hot path ຈະອ່ານ cache ໄວ້, ບໍ່ແນມ driver ຫຼື ກວດສອບຕາບ; `SockReadyTable` ຈະກວດສອບ `ReadyKey` ຮອບເພື່ອຕໍ່ແຕ່ລະຕຳແໜ່ງ, ລາຍການທີ່ມາໃຕ້ຈາກ kernel ຈະບໍ່ຕົກຢູ່ຕຳແໜ່ງທີ່ຫາຍໄປແລ້ວ ຫຼື ເອກະສານໃໝ່.
- ການປິດເຄິ່ງ ແລະ ການແຍກອາການຜ່າກຳນົດ: `EPOLLRDHUP` ລາຍເປັນ `RD_EOF`, ສະແດງພຽງວ່າຟ້າທາງກົງກັນຂ້າມປິດດ້ານຂຽນ, ບໍ່ປັກປ່ຽງຊີ້ຫຼັງຄົນຖ້ວມຂຽນ; ເມື່ອຕົກກັບ `WouldBlock` ຈະລ້າງ cache ໄວ້ ແລະ `RD_ERR` ທີ່ໝົດກຳນົດ, ອາການທີ່ຍັງມີຢູ່ຈະຖືກລາຍງານໂດຍ `EPOLLERR` ຄັ້ງຕໍ່ໄປ.
- ບໍ່ມີການສົ່ງສັນຍານ: ການສົ່ງ `send` ທັງໝົດນຳໃຊ້ `MSG_NOSIGNAL` ຕົກທຽບ, ເມື່ອຟ້າທາງກົງກັນຂ້າມ reset ຈະກັບຄືນເປັນຂໍ້ຜິດພາດ, ບໍ່ເກີດ `SIGPIPE`.
- ການກວດໂຊເຄັດແບບໝູນ: ເມື່ອ `DriverCfg.net_busy_poll_us` ບໍ່ເປັນ 0, ການດູດໂຊເຄັດ (ລວມ `sock_from_std_tcp` / `sock_from_std_udp`) ຈະຕັ້ງ `SO_BUSY_POLL` ເທື່ອດຽວ, ແລະ ຕັ້ງ `SO_INCOMING_CPU` ຕາມນິວເຄຼຍທີ່ແຮ່ງານຮ້ອງຂໍຢູ່ປັດຈຸບັນ, ເຮັດໃຫ້ network stack ຄ້າງ soft interrupt ຂອງການຮັບ package ຂອງໂຊເຄັດນັ້ນຢູ່ນິວເຄຼຍດຽວກັນ. ເມື່ອ kernel ບໍ່ຮອງຮັບ ຫຼື ຍຶ້ນອັດຕາດ້ານໃດ ຈະຄຸ້ມຄອງພຽງ route interrupt ທາງເດີມ, ການດູດຍັງສຳເລັດ.
- ການປັກປ່ຽງຊີ້ຫຼັງຂ້າມແຮ່ງານ: `EpollWake` ຕັ້ງໂດຍ `eventfd` ແລະ `AwakeFlag` ຮ່ວມ. ເມື່ວົງຈອນປາດສະໜາຍງານຢູ່ ຈະຕັ້ງໄວ້ພຽງໄວ້, ແຕ່ຈະຂຽນ counter ເມື່ອປາດຈະພັກຜ່ອນ; ການປັກປ່ຽງຊີ້ຫຼັງຫຼັງຈາກປິດວົງຈອນ ເປັນການບໍ່ເຮັດຫຍັງ.
- ວົງຈອນປະຖຳແບບບໍ່ແນມ: ສະຖານະການປ້ອງກັນສັນຍານຖືກຄ້າງໃນ `EpollDriver`, ຖ້າບໍ່ມີການຟັງ ວົງຈອນຈະກັດສະຖານະສັນຍານໄປທັງໝົດ; ເກັບຄິດ delay-release ທີ່ແຮ່ງານ 4 ແຖ່ນຈະກວດວ່າເປັນຫວ່າງກ່ອນ, ວົງຈອນຫວ່າງບໍ່ເຮັດ weak reference ຫຼຸດລົງ ຫຼື ແນມ queue.
- ການໃຊ້ຕຳແໜ່ງກັບຄືນເປັນຮອບ: ຕຳແໜ່ງການຟັງ directory / ລະດັບ / ເຄື່ອງໝາຍດັ້ງເດີມ ແລະ ການຟັງ mount ຖືກດູດ ໂດຍ `GenSlab` ຂອງ [hio_slab](https://docs.rs/hio_slab), ກວດສອບຕາມ index ແລະ ຮອບ O(1), ລາຍການທີ່ມາໃຕ້ຈາກ kernel ຈະບໍ່ຕົກຢູ່ຕຳແໜ່ງທີ່ຫາຍໄປແລ້ວ ຫຼື ເອກະສານໃໝ່.
- ການໃຊ້ເສັ້ມເຊື່ອມຮ່ວມ: [hio_posix](https://docs.rs/hio_posix) ໃຫ້ pool ແຮ່ງານໄຟລ໌ ແລະ ການຊ່ວຍໂຊເຄັດ, [hio_linux_sys](https://docs.rs/hio_linux_sys) ໃຫ້ topology, clock, ເຄື່ອງຈັກສັນຍານ, ການກວດ directory ເປັນກຸ່ມ, ການສ້າງລະດັບ, ຂໍ້ມູນຮ່ວມ, ການຟັງໄຟລ໌ ແລະ ການກວດເຄື່ອງໝາຍດັ້ງເດີມ, ແຮ່ງານຍ້ອນ Linux ສອງຕົວໃຊ້ແບ່ງປັນ code ດຽວກັນ.
- ໂຊເຄັດຊູນຂອງ kernel: ເມື່ອປິ່ນ `fs` ແລະ `tcp` ພ້ອມກັນ ຈະນຳໃຊ້ `SendFileDriver`, ຜ່ານ `libc::sendfile` ເພື່ອສົ່ງລະດັບໄຟລ໌ເຂົ້າໂຊເຄັດ stream, ຕໍ່ໜຶ່ງຫຼາຍເຖິງ 1 MiB, ເມື່ອ send buffer ຖ້ວນ ຈະຖືກຫຼັງຢູ່ສະຖານະຂຽນໄດ້ ແລ້ວສືບຕໍ່ສົ່ງ.
- ການທ້າຍແບບຖືກຈ່າຍ: `Drop` ຂອງ `EpollSock` ໃນແຮ່ງານທີ່ຮ້ອງຂໍ ຈະຍົກລີດສະຫຼັບຫຼາຍ, ກັບຄືນຕຳແໜ່ງ, ປິດເຄື່ອງໝາຍ ແລະ ປັກປ່ຽງຊີ້ຫຼັງລະດັບທີ່ຖືກຫຼັງ; `EpollFile` ໃຊ້ `Rc<OwnedFd>` ໃນຮ່ວມເຄື່ອງໝາຍ, ການເຮັດວຽກທີ່ກຳລັງເກີດຂຶ້ນແຕ່ລະຕົວທຸ່ງ clone, ຄົນສຸດທ້າຍຈະປິດ. ລະດັບເທິນຳໃຊ້ `sock_drop` / `file_drop` ທາງເດີມ ເພື່ອຖິ້ມຫຼັກໂດຍກົງ, ການຫາຍໄປບໍ່ຈັດສົ່ງເຮັດວຽກ.
- ການຕັດດາບຳລຸດລັກສະນະ: `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` ແຕ່ລະ feature ມີ gate ໂດຍແຍກ, ສະຫລັບໃຊ້ primitive ທີ່ເຊັນເໝາະຕາມຕ້ອງການ; ຕົວເປົ້າທີ່ບໍ່ແມ່ນ Linux ຍັງສາມາດ compile ໄດ້.

## ການກັດຄ້າຍລັກສະນະ

| ຊື່ລັກສະນະ | ເປີດຕາມ | ສາມາດໃຊ້ໄດ້ໃໝ່                                                                                          |
| ---------- | -------- | --------------------------------------------------------------------------------------------------------- |
| ລັກສະນະໄວ້ຕົ້ນ | ບໍ່ມີ | `EpollPlatform`, `EpollDriver`, `EpollWake`                                                |
| `net`      | `hio_posix/net`, `hio_reactor/net`, `hio_buf` | `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, ສະຖານະ readiness ຂອງ socket ແລະ `NetDriver` / `NetStdDriver` |
| `tcp`      | `net`, `hio_posix/tcp`, `hio_reactor/tcp` | ການ real ໃນ `TcpDriver`, vector recv/send, ການ managed recv ທີ່ adaptive size class ແລະ block ອີງຕາມຂະໜາດ |
| `udp`      | `net`, `hio_posix/udp`, `hio_reactor/udp` | ການ real ໃນ `UdpDriver`, batch recv/send 64 packages, ECN recv/send ແລະ segmented send |
| `uds`      | `net`, `hio_posix/uds`, `hio_reactor/uds` | ການ real ໃນ `UdsDriver`, ຊາກທາງ ແລະ abstract namespace socket |
| `fs`       | `hio_posix/fs`, `hio_linux_sys/fs`, `hio_fsblock` | `EpollFile`, `FsDriver`, `FsExtDriver`, ປຽບ [hio_fsblock](https://atomgit.com/net3/hio/blob/main/fsblock/src/lib.rs) engine |
| `ktls`     | `hio_linux_sys/ktls` | ບໍ່ກວ່າກຳເນີຕັ້ງ `tcp`, `EpollSock` real ໃນ `AsKtlsFd`: `ktls_supported` ສະແດງຜົນ probe, `install_ktls` ຜ່ານ `install_ktls_stream` ຕັ້ງ recv/send keys |
| `signal`   | `hio_posix/signal`, `hio_linux_sys/signal` | `SignalDriver`, signal handle ເປັນ `LinuxSignal` ຂອງ hio_linux_sys |
| `shm`      | `hio_linux_sys/shm` | `ShmDriver` ແລະ `EpollShm` |
| `proc`     | `hio_linux_sys/proc` | `ProcSpawnDriver`, `proc_spawn` ແລະ `proc_kill` |
| `tty`      | `hio_posix/tty` | `TtyDriver` ແລະ `EpollRawGuard` |
| `watch`    | `hio_linux_sys/watch` | `WatchDriver`, directory watch, process exit wait, raw descriptor wait ແລະ mount table watch `EpollMountWatch` |

ເມື່ອປິ່ນ `fs` ແລະ `tcp` ພ້ອມກັນ, `EpollDriver` ຈະນຳໃຊ້ `SendFileDriver` ເພີ່ມເຕີມ.

## ໂຄງສ້າງໄຟລ໌

- `src/lib.rs`: ການຈັດໂຄງ module, ການກັດຄ້າຍລັກສະນະ ແລະ ການອອກແບບ export ທົ່ວໄປຂອງ crate ດ້ານເທິ.
- `src/epoll/`: `EpollPlatform`, `EpollDriver`, `epoll` event loop, ປຽບ readiness state `ReactorInner`, ຊ່ວຍ drain ແລະ `hio_slab::DeferQueue` defer queue (write interest change, socket/listen release).
- `src/wake.rs`: `EpollWake` ທີ່ຕັ້ງໂດຍ `eventfd` ແລະ `AwakeFlag`.
- `src/net.rs`: `UnboundSock`, `EpollSock`, `EpollBufPool`, `EpollManagedBuf`, ການນຳໃຊ້ `ReactorHost`, ການໂຄ່ງ `NetDriver` / `NetStdDriver` ໄປ shared engine, ແລະ ການກັດ cache ແບບອ່ານຝ່າງການ (`note_stream_read`).
- `src/tcp.rs`: ການໂຄ່ງ `TcpDriver` ແລະ ການສົ່ງ scatter ຂອງ `StreamVecHost` ດ້ວຍ `MSG_NOSIGNAL`.
- `src/udp.rs`: ການໂຄ່ງ `UdpDriver` ແລະ ການກັບຄືນແບບແຄ້ລະແຄ້ຂອງ `UdpBatchHost`.
- `src/uds.rs`: ການໂຄ່ງ `UdsDriver`; path ແລະ abstract namespace ຖືກ code ໂດຍ shared engine.
- `src/fs.rs`: ຫຼັກ `EpollFile` ແບບ opaque, ການຈັບ `FsBlockHost` ແລະ ການໂຄ່ງ `FsDriver`; ການເຮັດວຽກທົ່ວໄປຖືກໃຫ້ໂດຍ `hio_fsblock::op`.
- `src/fs_ext.rs`: `FsExtDriver`, ອ່ານຂຽນ scatter-gather, ລັກ range, ສື່ຍຶ້ງ ແລະ ລັກສະ ໄວ້ເວລາ.
- `src/fs_bulk.rs`: ໂຄ່ງການກວດ directory ເປັນກຸ່ມ ແລະ ການຖາມຂໍ້ມູນ volume ຂອງ hio_linux_sys ໄປໃຫ້ disk pool ເຮັດວຽກ.
- `src/signal.rs`: `SignalDriver`, ເຊື່ອມຕໍ່ signal registry ແບບລະດັບຂອງ hio_linux_sys.
- `src/watch.rs`: `WatchDriver` ແລະ ຕາບຕຳແໜ່ງ token ທີ່ເອີ້ນຈາກ `GenSlab`; ການຖ້ວມ directory, ການສິ້ນສຸດລະດັບ ແລະ ການຖ້ວມເຄື່ອງໝາຍດັ້ງເດີມ.
- `src/mount.rs`: ການຟັງຕາບ mount `EpollMountWatch` ແລະ ຕາບຕຳແໜ່ງຖ້ວມທີ່ເອີ້ນຈາກ `GenSlab`.
- `src/proc.rs`: `ProcSpawnDriver`, ຈັບກັບການນຳໃຊ້ process spawn ຂອງ hio_linux_sys.
- `src/shm.rs`: `ShmDriver` ແລະ `EpollShm`.
- `src/splice.rs`: `SendFileDriver`, ຜ່ານ `libc::sendfile` ເພື່ອຍ້າຍລະດັບໄຟລ໌.
- `src/net_ext.rs`: ການປັບໂຕໂຊເຄັດ ແລະ ການອອກແບບ native handle ຂອງ `NetExtDriver`.
- `src/uds_pass.rs`: ການສົ່ງເຄື່ອງໝາຍຫຼາຍຕົວ, `MAX_PASS_FD` ແລະ ການຊ່ວຍສົ່ງຮັບມາຈາກ shared engine.
- `src/tty.rs`: ໂໝດ raw ຂອງ terminal ແລະ ການອ່ານຂຽນຂະໜາດ.
- `tests/unit/`: `net.rs`, `mount.rs`, `watch.rs` ແລະ `epoll.rs` ກວມ readiness gating, slot table ແລະ defer queue; ແທດຕະການລວມຢູ່ `tests/` root directory.
- ໂທໂປໂລຊີ ແລະ ໂມງ ຖືກ hio_linux_sys ຈັດສ່ວນໃຫ້, crate ນີ້ບໍ່ນຳອອກຊ້ຳ.

## ການນຳໃຊ້ ແລະ ເກນຕີ

```rust
use std::time::Duration;

use hio_epoll::EpollPlatform;
use hio_trait::{DriverCfg, IoDriver, Platform, RemoteWake};

fn run() -> std::io::Result<()> {
  let (driver, wake) = EpollPlatform::new_driver(&DriverCfg::new())?;
  // ແຮ່ງານອື່ນສາມາດ clone `EpollWake` ແລ້ວສັ່ງ `wake` ໄດ້.
  wake.wake()?;
  driver.submit_wait(Some(Duration::from_millis(1)))?;
  Ok(())
}
```

### ແຮ່ງານພື້ນຖານ ແລະ ການປັກປ່ຽງຊີ້ຫຼັງຂ້າມແຮ່ງານ

- `EpollPlatform` ນຳໃຊ້ `Platform`: `probe_topo` ກັບຄືນ `LinuxTopo` ຂອງ hio_linux_sys, `new_driver` ສ້າງ `Rc<EpollDriver>` ທີ່ຈັບກັບແຮ່ງານປັດຈຸບັນ ແລະ `EpollWake` ທີ່ clone ຂ້າມແຮ່ງານໄດ້. `EpollDriver::new` ເປັນ private, ການສ້າງໃຊ້ເສັ້ນທາງດຽວ.
- `EpollDriver` ນຳໃຊ້ `IoDriver`: `flush_submit` (ແບບຝ່າງການບໍ່ມີ commit queue, ກັບຄືນຈຳນວນການສົ່ງສັນຍານທີ່ລັກໄວ້ໃນວົງຈອນນີ້), `submit_wait`, `reclaim_idle`, `has_dirty_reclaim`, `raw_poll_handle` (ກັບຄືນເຄື່ອງໝາຍ `epoll`) ແລະ `local_wake`.
- `EpollDriver::cfg()` ກັບຄືນ `DriverCfg` ທີ່ໃຊ້ໃນເວລາສ້າງ; `register_aux_drain` ລົງທະບຽນ hook ຄົບຖ້ວນແບບຊ່ວຍຊຶ່ງໃຊ້ weak reference; ເມື່ອປິ່ນ `fs` ແລ້ວ, `fs_pool_started` ລາຍງານສະຖານະ ແລະ `fs_pool` ເປີດ pool ແຖບຂອງວົງຈອນນີ້ແຍກກັນ.
- `EpollWake` ນຳໃຊ້ `RemoteWake`, `wake` ສາມາດສັ່ງໄດ້ໃນແຮ່ງານໃດກໍໄດ້. ຫຼັກຖືກສ້າງໂດຍ `new_driver`, clone ຮ່ວມ `eventfd` ດຽວກັນ; ຫຼັງຈາກປິດວົງຈອນ ການສັ່ງຈະບໍ່ເຮັດຫຍັງ.
- `hio_posix::aux::AuxDrain::drain` ກັບຄືນຈຳນວນຂໍ້ມູນທີ່ປະຕິບັດໃນວົງຈອນນີ້. `submit_wait` ຈະຄົບຖ້ວນແຫຼ່ງທີ່ລົງທະບຽນໄວ້ ຫ່າງໜ້າພັກ ແລະ ຫຼັງກັບຄືນແຕ່ລະຄັ້ງ, ຂໍ້ມູນທີ່ແຮ່ງານຫຼັກສົ່ງເຂົ້າບໍ່ຈຳເປັນຕ້ອງຖ້ວມ timer.

### Topology ແລະ ໂມງ

- `LinuxTopo` ຂອງ hio_linux_sys ນຳໃຊ້ `Topology`, ອ່ານ logical CPU ທີ່ອະນຸຍາດໃຊ້ ແລະ ໃຫ້ `pin_current`, `pin_verify` ສຳລັບປຸງນິວເຄຼຍ.
- `LinuxClock` ຂອງ hio_linux_sys ນຳໃຊ້ `Clock`, `now_ns` ອ່ານໂມງແບບ monotonic; `mono_now_ns` ກັບຄືນ timestamp ເປັນ nanosecond ຂອງໂມງດຽວກັນ.
- `platform::IS_NATIVE` ລາຍໃຫ້ເຫັນວ່າ build ປັດຈຸບັນຖີ່ສູ່ platform Linux ຫຼືບໍ່.

### ໂຊເຄັດ ແລະ buffer

ຕ້ອງປິ່ນລັກສະນະ `net`.

- `UnboundSock` ປຽບເຄື່ອງໝາຍທີ່ຍັງບໍ່ໄດ້ຖືກຮອງເອົາຢູ່ໃນວົງຈອນໃດ, ນຳໃຊ້ `AsRawFd` ແລະ `AsFd`, ສາມາດໃຊ້ `domain`, `sock_type` ກວດສອບ protocol family ແລະ ປະເພດ, ແລະ ຍ້າຍຕາມຄ່າໄປນິວເຄຼຍປາດສະໜາຍ.
- `EpollSock` ເປັນໂຊເຄັດທີ່ຖືກວົງຈອນຮອງເອົາແລ້ວ, ໃຫ້ `raw_fd`, `domain`, `sock_type` ແລະ `AsRawFd`. ປະເພດນີ້ບໍ່ສາມາດຂ້າມແຮ່ງານໄດ້; ຫຼັງຈາກປິດ `raw_fd` ກັບຄືນ `-1`.
- `EpollBufPool` ແລະ `EpollManagedBuf` ເປັນ type alias ຂອງ `ManagedBufPool` ແລະ `ManagedBuf` ໃນ [hio_buf](https://docs.rs/hio_buf) ແຍກກັນ, ໃຊ້ແບ່ງປັນກັບແຮ່ງານຍ້ອນອື່ນໆ.
- `EpollDriver` ນຳໃຊ້ `NetDriver`: `sock_open`, `sock_adopt`, `buf_pool_new`, `sock_close` ແລະ `sock_drop` ທາງເດີມ; ຍັງນຳໃຊ້ `NetStdDriver` ອີກ, ໃຫ້ `sock_from_std_tcp` ແລະ `sock_from_std_udp`.
- ເຄື່ອງໝາຍໃໝ່ຕັ້ງ non-blocking ແລະ `FD_CLOEXEC` ເທົ່າທຸກໆຕົວ, ແລະ ໃຊ້ `SockCfg` ຕັ້ງ address reuse, send/receive buffer ແລະ `IPV6_V6ONLY` ເລີ່ງ.

### TCP ແລະ ການສົ່ງໄຟລ໌

ຕ້ອງປິ່ນລັກສະນະ `tcp`.

- `EpollDriver` ນຳໃຊ້ `TcpDriver`: `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with`, `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ແລະ `tcp_shutdown`.
- `tcp_connect_with` ສ້າງຕໍ່ເຊື່ອມປົກກະຕິກ່ອນ ແລ້ວຈຶ່ງສົ່ງໄອເຟອື່ນ; ການສ້າງຕໍ່ເຊື່ອມແບບ async ໃຊ້ສະຖານະຂຽນໄດ້ເປັນສັນຍານ, ແລະ ໃຊ້ `SO_ERROR` ຕັດສິນລະຫວ່າງສຳເລັດ ກັບ ຍຶ້ນ.
- `tcp_recv_managed` ຮັບສະຖານະອ່ານໄດ້ທີ່ kernel ສົ່ງມາເທົ່ານັ້ນ, ຄັ່ງ block ຈາກ pool ຕາມປະເພດຂະໜາດປັບຕົວ 3 bit ຕໍ່ໂຊເຄັດ (K1/K2/K4/K16/K64, ເລີ່ມ K4): ອ່ານເຕັມ block ກໍປັບຂຶ້ນໜຶ່ງ, ອ່ານສັ້ນຕໍ່ເນື່ອງກໍປັບລົງໜຶ່ງ, `EAGAIN` ຄ້າງອັນດັງເກົ່າ. Hot path ບໍ່ເອີ້ງ `FIONREAD` ອີກ, ບໍ່ຕ້ອງ `MSG_PEEK` ກວດສອບບ້ອນຂຶ້ນເກົ່າ; `FIONREAD` ສື່ແຄ້ງຢູ່ເປັນ interface ຄວາມສາມາດທົ່ວໄປຂອງ `NetExtDriver::sock_fionread` ເທົ່ານັ້ນ.
- ການຮັບ vector ໃຊ້ `readv`, ການສົ່ງ vector ໃຊ້ `sendmsg` ທີ່ມີ `MSG_NOSIGNAL`, `iovec` ຕໍ່ໃນເກນ 16 ຊ່ວງໄວ້ stack, ກວ່າ 16 ຊ່ວງຍ້າຍໄປ heap ແລະ ຖືກຈຳກັດດ້ວຍ `UIO_MAXIOV`. `tcp_send_zc` ໃນ `epoll` ບໍ່ມີ zero-copy path, ເທົ່າກັບ `tcp_send`.
- ເມື່ອປິ່ນ `fs` ແລະ `tcp` ພ້ອມກັນ, `SendFileDriver::send_file_raw` ໃຊ້ `sendfile` ຍ້າຍລະດັບໄຟລ໌; ຖ້າ offset ກວ່າເຂດທີ່ `i64` ສາມາດສະແດງໄດ້ ຈະລາຍຂໍ້ຜິດພາດ, ຂະໜາດຈະຕັດຕາມເຂດທີ່ຍັງສາມາດສະແດງໄດ້, ຂໍ້ມູນເຕີ່ 0 ຈະກັບຄືນທັນທີ.
- ບໍ່ກວ່າກຳເນີຕັ້ງ `ktls`, ການ real ໃນ `AsKtlsFd` ຂອງ `EpollSock` ໃຊ້ `ktls_supported` ສະແດງ cached result ຂອງ `probe_kernel_tls`, `install_ktls` ຜ່ານ `install_ktls_stream` ລ້າງ non-stream handle ແລ້ວ install recv/send keys; ບໍ່ກຳເນີຕັ້ງ feature ນີ້ `AsKtlsFd` ເປັນ empty impl, capability bit ເປັນ false.

### ການສົ່ງ UDP

ຕ້ອງປິ່ນລັກສະນະ `udp`.

- `EpollDriver` real ໃນ `UdpDriver`: sync config `udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`, `set_ttl`, `dont_frag_ok`; async recv/send `udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`; non-blocking fast path `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`.
- ຈຳກັດ batch ດຽວສູງສຸດ 64 datagram. ສົ່ງຮັບ batch ເມື່ອມີກໍໃຊ້ `recvmmsg`, `sendmmsg` ດຽວສຳເລັດທັງ batch, ເມື່ອ kernel ບໍ່ມີ ຈະກັບຄືນໄປ `recvmsg`, `sendmsg` ແຄ້ລະແຄ້.
- `set_gro` ຕັ້ງ `UDP_GRO`; `gso_max_seg` ໃຊ້ການຕັ້ງຄ່າລາກລັງຄັ້ງດຽວເພື່ອກວດ `UDP_SEGMENT` support, ກັບຄືນ payload ຈຳກັດຕາມ address family (IPv4 65507, IPv6 65487), ຖ້າລາກລັງຂ້າດພ່ອນ ຫຼື reset ຂ້າດພ່ອນ ຈະກັບຄືນ 1; `udp_send_gso` ລວມຈຳນວນສ່ວນຫຼາຍເຖິງ 64 ເຂົ້າ `sendmsg` ທີ່ມີ `UDP_SEGMENT` ດຽວ.
- ໂຊເຄັດທີ່ເຊື່ອມຕໍ່ແລ້ວ ຈະກວດສອບ destination ຕາມ peer ທີ່ cache ຈາກການຮອງເອົາ ແລະ `udp_connect`, ການສົ່ງ batch ບໍ່ຕ້ອງເອີ້ງ `getpeername` ທຸກ batch; ຖ້າ destination ບໍ່ກົງກັນ ຈະຍຶ້ນດ້ວຍ `EISCONN`.

### ໂຊເຄັດ Unix ດົມ

ຕ້ອງປິ່ນລັກສະນະ `uds`.

- `EpollDriver` ນຳໃຊ້ `UdsDriver`: `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ແລະ `uds_shutdown`, ຮອງຮັບ path ຂອງ filesystem ແລະ ຊື່ abstract ທີ່ byte ທີ່ໜຶ່ງເປັນ NUL.
- `uds_bind` ກໍຕົກກັບ `EADDRINUSE` ຈະກວດ path ກ່ອນ; ພຽງແຕ່ entry ເກົ່າທີ່ຍັງເປັນໂຊເຄັດໄຟລ໌ ແລະ ຍຶ້ນການເຊື່ອມຕໍ່ ຈະຖືກລຶບແລ້ວລອງໃໝ່, ຜູ້ຟັງທີ່ກຳລັງເຮັດວຽກ ແລະ ໄຟລ໌ທຳມະດາ ຈະຄ້າງໄວ້ດັ່ງເດີມ.

### ການເຮັດວຽກກັບໄຟລ໌

ຕ້ອງປິ່ນລັກສະນະ `fs`.

- `EpollFile` ໃຫ້ `raw_fd`, `AsRawFd` ແລະ `Debug`. ຫຼັງຈາກປິດ `raw_fd` ກັບຄືນ `-1`.
- `EpollDriver` ນຳໃຊ້ `FsDriver`: `file_open`, `file_read_at`, `file_write_at`, `file_sync`, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, `file_drop` ທາງເດີມ, ແລະ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- `file_open` ຮອງຮັບ `O_DIRECT` ແລະ hint ປິດ cache; ອ່ານຂຽນແບບກຳໄພໃຊ້ `pread` ແລະ `pwrite`, ບໍ່ຍ້າຍ file cursor ຮ່ວມ; `file_sync` ຂອງ `SyncMode::Data` ແລະ `Barrier` ໃຊ້ `fdatasync`, `Full` ໃຊ້ `fsync`.
- `EpollDriver` ນຳໃຊ້ `FsExtDriver`: `file_from_raw`, `file_readv_at`, `file_writev_at`, `file_try_lock_range`, `file_unlock_range`, `fs_read_link`, `fs_symlink`, `fs_hard_link` ແລະ `fs_set_time`.

### ສັນຍານ

ຕ້ອງປິ່ນລັກສະນະ `signal`.

- `EpollDriver` ນຳໃຊ້ `SignalDriver`, `Cap::signal` ເປັນ `POSIX_SUPPORTED`, ແລະ ໃຫ້ `signal_open`, `signal_next` ແລະ `signal_close`; ຫຼັກສັນຍານຄື `hio_linux_sys::signal::LinuxSignal`, ແບ່ງປັນ registration ແລະ handler ສັນຍານລະດັບ process ດຽວກັບແຮ່ງານຍ້ອນ `io_uring`.
- ສະຖານະການປ້ອງກັນຖືກ cache ໃນ driver, `signal_open` ຕັ້ງ true, `signal_close` ແລະ ການປິດວົງຈອນ ຈະ update ຕາມສະຖານະຈິງ; ວົງຈອນທີ່ບໍ່ມີການຟັງບໍ່ແນມສະຖານະສັນຍານ.

### ການບໍລິກິ່ມຂ້າມ platform

target ທີ່ບໍ່ແມ່ນ Linux ເອກະສານແຕ່ງຂອງ crate ເປັນຫວ່າງ, ປະເພດ driver, network, ໄຟລ໌ ແລະ ສັນຍານບໍ່ມີ. ການຈັດ workspace ລະດັບເທິ ຈຶ່ງສາມາດບໍລິກິ່ມ ແລະ ກວດສອບຂ້າມ platform ໄດ້ໃນ macOS, Windows ແລະ ເສັ້ນທາງອື່ນໆ.

# hio_linux

ຕັ້ງແດນຮຽ່ນ Linux ຂອງ hio runtime, ໃຫ້ທັງ `io_uring` ລູບປະຕິບັດການແບບສຳເຣັດການ ແລະ `epoll` ລູບປະຕິບັດການແບບພ້ອມ, ນຳໃຫ້ແກ່ລູບປະຕິບັດການ core ດຽວ: ການກວດຈັບ topology, ການຕັບຕື້ນລ່າງຖ້ຽວ, ສະໝອງໄຟລ໌ແປດໂຕ, TCP, ເຄີແນວ TLS, ການປະມຸນ UDP ແລະ ການເອກະພາບ segment, Unix domain socket ແລະ ອະນຸພັນ file ບໍ່ກຳນົດເວລາ.

ຜົນຜະລິດໜຶ່ງຈະເລືອກຕັ້ງແດນຮຽ່ນອັດຕະໂນມັດຕາມສະພາບແວດລ້ອມ runtime: ເຄີແນວໃໝ່ໃຊ້ `io_uring`, ເຄີແນວເກົ່າ ຫຼື ຮ່າງ container ຈຳກັດຈະກັບຄືນໃຊ້ `epoll`. ລູບທັງສອງແບບແບ່ງໃຊ້ຊຸດ type ທາງເງື່ອນດຽວກັນ, `LinuxDriver` ແລະ ຕົວແທນແຕ່ລະຕົ້ນແມ່ນ enum ຂອງຕັ້ງແດນຮຽ່ນທາງ compile-time, ຊັ້ນ protocol ບໍ່ຕ້ອງຮູ້ຈິງການຈັດການ.

ຄວາມຕ້ອງການຂອງ kernel ແບບສຳເຣັດການ ຈະຄັບໄວ້ buffer ແລະ ສະພາບຂອງເຄື່ອງສະແດງ ຈົນກ່ວາກັບຄືນ, ອັນຖ້ຽວລະບົບທຳມະດາກໍບໍ່ຢູ່ໃນ ring ເທື່ອ. `hio_linux` ເຊື່ອມ ring instance, ສະໝອງທີ່ຢູ່ໃນການ ແລະ buffer pool ເຂົ້າກັບ core worker ດຽວ, ແບ່ງໃຊ້ພຽງຕົວແທນການຕັບຕື້ນ `LinuxWake` ລ່າງຖ້ຽວ; ການຕັບຕື້ນໃຊ້ shared atomic flag ລ້າງກ່ອນ, core worker ໃນກຳປັບດຽວກັນສາມາດຮັບເຫດການສຳເຣັດຜ່ານ message ring ໄດ້ໂດຍກົງ.

## ຄຸນສົມບັດຫຼັກ

- ການປັບຕົວອັດຕະໂນມັດຕັ້ງແດນຮຽ່ນສອງຢ່າງ: `LinuxBackend` ປັບແຍກ auto, ແກ້ງ `io_uring` ແລະ ແກ້ງ `epoll`; ຮູບແບບ auto ຈະເກັບຜົນການກວດຈັບໃນ cache ສາມສະພາບຂອງກຳປັບ (ບໍ່ຮູ້, ໃຊ້ໄດ້, ບໍ່ໃຊ້ໄດ້). ເມື່ອບໍ່ຮູ້ ຈະກວດ `io_uring_disabled` ກ່ອນ ແລ້ວຈຶ່ງສ້າງ ring ຈິງ, ສຳເຣັດລົງໄວ້ໃຊ້ໄດ້, ຖືກຮ້າຍລົງໄວ້ບໍ່ໃຊ້ໄດ້; ເມື່ອໃຊ້ໄດ້ ຈະສ້າງ ring ໂດຍກົງ, ຖ້າຖືກ disable ໃນ runtime ຈະປັບລົງໄວ້ບໍ່ໃຊ້ໄດ້; ຖ້າບໍ່ໃຊ້ໄດ້ ຈະໃຊ້ `epoll` ໂດຍກົງ. ການຂາດຫາຍຊັບພະຍາກອນຊົ່ວຄາວພຽງກັບຄືນ, ບໍ່ປ່ຽນ cache.
- ລົ້ມເຫລວແມ່ນກັບຄືນ: ເມື່ອ `io_uring_setup` ກັບຄືນ `ENOSYS`, `EPERM`, `EACCES` ຫຼື `EINVAL` ຈະລົງໄວ້ບໍ່ໃຊ້ໄດ້ຖາວອນ ແລະ ປ່ຽນໃຊ້ `epoll`; ລະບົບທີ່ `io_uring_disabled=2` ບໍ່ກວດ. ຄວາມຜິດອື່ນນອກຈາກການຂາດຫາຍຊົ່ວຄາວ ຈະສົ່ງຂຶ້ນແບບເດືອດ ແລະ ບໍ່ເກັບໃນ cache.
- ຕົວແທນຫາຕັ້ງແດນຮຽ່ນແຕກຕ່າງກັນ ແຈ້ງຄວາມຜິດທັນທີ: ນຳ socket ຫຼື file ຂອງ loop `epoll` ໄປໃຫ້ driver `io_uring` ຈະໄດ້ຮັບ `InvalidInput`, ບໍ່ແຕກຕົວສະແດງທີ່ບໍ່ແມ່ນຂອງ loop ນັ້ນ.
- ບໍ່ໃຊ້ wrapper ຂອງ kernel interface: submission queue entry, completion queue entry ແລະ shared ring head ສະທ້ອນຕາມ kernel ABI ທຸກ byte, ກວດສອບຜ່ານ compile-time size ແລະ offset assertions, ບໍ່ຜ່ານ library ຈາກພາກສາມ
- ການປຽບປະສັງຄຸນສົມບັດແບບເລືອດເຊິ່ງ: ການ init ring ຈະ fallback flag `EINVAL` ຕາມ version ຂອງ kernel, opcode probe ແລະ ring descriptor registration ທຸກຂໍ້ຈະ enable ເມື່ອສາມາດໄດ້ ແລະ ກັບກ່ອນໄປ generic path ເມື່ອບໍ່ມີ
- ການຕື່ນຂ້າມ core ແບບປະສົມ: `LinuxWake` ຮັບ clear flag, `eventfd` ແລະ target ring descriptor; ເມື່ອ target core ບໍ່ແມ່ນ idle ຈະບໍ່ trigger system call, ຂ້າມ worker core ຈະໃຊ້ `IORING_OP_MSG_RING` zero-handle delivery ກ່ອນ, thread ທົ່ວໄປຈະ fallback `eventfd`
- ການຍົກເລີກ async ແລະ ການກວກແກ້ orphan: `OpFuture` ເມື່ອຖືກ drop ໃນ in-flight state ຈະ hand over buffer ownership ໄປຫາ slot context ແລະ queue async cancel, ເມື່ອ kernel delay-return ຈຶ່ງ release buffer, buffer ring borrowed block ຫຼື new receive descriptor
- ສົມທົບ-ລໍຖ້າຮອບດຽວ: ການຕັ້ງສະຖານະເຕືອນ ແລະ ການສົ່ງເຂົ້າສະໜາມຊົ່ວ່າງ ເຂົ້າສູ່ kernel ຮ່ວມກັນຜ່ານ `submit_and_wait(1, ...)` ດຽວກັນ, ຮອບລໍຖ້າບໍ່ຕ້ອງຈ່າຍ syscall ເພີ່ມອີກຄັ້ງສຳລັບການສົ່ງເຂົ້າ.
- ໃຊ້ຄືນ buffer ຊົ່ວ່າງ: ການເປີດ path ສັ້ນ ແລະ scatter-gather ບໍລິມາດນ້ອຍ ໃຊ້ຮ່ວມ `ScratchPool` ໃນ driver, path buffer ແລະ ຕາຕະລາງ `iovec` ຖືກໃຊ້ຄືນຕາມທຸກຮອບ, ເວລາໄດ້ວ ຈະຖືກລະລາຍຢ່າງເປັນຂັ້ນຕອນຕາມຂີດຈຳກັດເກັບຮັກສາ.
- ຄົ້ນຫາ slot ຄັ້ງດຽວ: ເຫດການສຳເລັດໃຊ້ `get_checked_mut` ຄັ້ງດຽວ ກວດສອບ generation ແລະ ເອີ້ນ slot ຕົ້ນຕໍ່, ເຫດການທີ່ຖືກລະລາຍ ຫຼື ຜ່າສະໄໝ ຈະຖືກຖ່າຍບໍ່ມີການຄົ້ນຫາຕາຕະລາງຊ້ຳ.
- ທຳລາຍໂດຍປະສານ: `LinuxFile` ແລະ `LinuxSock` ໃຊ້ຮ່ວມ `Rc<OwnedFd>` ໜ່ວຍດຽວ, ຂໍ້ມູນ in-flight ແຕ່ລະອັນຖື clone; `Drop` ແລ່ນຜ່ານ `file_drop` / `sock_drop` ທຳມະດາ ແລ້ວລະລາຍຢ່າງປອດໄພໃນ thread ທີ່ເອີ້ນ ໂດຍບໍ່ຕ້ອງແຈ້ງເພີ່ມໜ້າທີ່.
- ລະລາຍ idle ທີ່ມີເງື່ອນໄຂ: `has_dirty_reclaim` ຈະຖືກຕັ້ງເປັນ true ອີກທາງແດນໃດໜຶ່ງ: slab ມີໜ້າທີ່ທີ່ສາມາດລະລາຍໄດ້, ມີ reclaim hook ທີ່ຖືກຈັດທະນາ, ຫຼື buffer ຊົ່ວ່າງເກີນຂີດຈຳກັດເກັບຮັກສາ, ດັ່ງນັ້ນ loop ໄດ້ວ ສາມາດ block ຖາວອນໂດຍບໍ່ຕ້ອງ spin.
- ແຜ່ນ feature ແຍກອອກ: `uring`, `poll` ແລະ `net`, `tcp`, `udp`, `uds`, `fs`, `ktls`, `signal`, `shm`, `proc`, `tty`, `watch` ແຕ່ລະຕົ້ນ compilation ແຍກອອກເປັນເອກະລາດ; ລຸກເປົ້າທີ່ບໍ່ແມ່ນ Linux ຈະ compile ຂາຍ library ທຸ້ງ, ເຮັດໃຫ້ workspace ຊັ້ນເທິສາມາດສຳເຣັດການກວດສອບຫຼາຍ platform ໄດ້.
- ການກວດຈັບ hardware ແລະ ສະພາບແວດລ້ອມ: ໂມດູນ `tune` ຄ່ອນອ່ານ `topology/core_type` ແລະ `cpu_capacity` ເພື່ອປັບແຍກ core Perf/Eff (ເມື່ອໄຟລ໌ບໍ່ມີ ຫຼື ຄ່າບໍ່ຮູ້ ຈະເບິ່ງວ່າເປັນ Perf ທຸກຕົ້ນ), ຕາມ ancestor chain ຂອງ `cpu.max` ຂອງ cgroup v2 ຂອງກຳປັບນີ້ (ຫຼື `cpu.cfs_quota_us` ຕາມ mount `cpu,cpuacct` ຂອງ v1) ເພື່ອປັບແຍກ CPU quota, ແລະ ຕາມລະດັບ ACPI platform ຫຼື ສະພາບແບັດເຕີ ເພື່ອປັບແຍກ low-power mode; `profile_env` ຈະປະກອບຜົນເປັນ `ProfileEnv`. `probe_eff_cpu_li` ຈະໃຫ້ລາຍຊື່ effective core ໃນການກວດຈັບດຽວກັນ, `confine_eff_cpu` ຈະຈຳກັດ blocking worker ໃສ່ສະໜຸກນັ້ນ, `bind_local_numa` ຈະຕັ້ງ `MPOL_PREFERRED` ສຳລັບ NUMA node ຂອງ core ທຳອິດທີ່ອະນຸມັດ, ໜ້າທີ່ມີ topology ຢູ່ແລ້ວຈະປ່ຽນໃຊ້ `bind_local_numa_node` ບອກ node ໂດຍກົງ; ເມື່ອ kernel ບໍ່ຮອງຮັບ, ໃຫ້ສິນທານບໍ່ພຽງ ຫຼື node ຕ່າງອອກຈະກັບຄືນ `false` ໂດຍບໍ່ລົ້ມເຫລວ.
- ອະນຸພັນ Linux ທົ່ວໄປ: topology, ໂມງ, signal engine, ການ scan directory ເປັນ batch, ການ spawn ກຳປັບ, shared memory, ການລາຍເຖິງ file ແລະ kernel TLS ເຮັດດ້ວຍໃນ [hio_linux_sys](https://docs.rs/hio_linux_sys) ຈຸດໃຕ້, crate ນີ້ພຽງຈຶ່ງຈຳກັດ contract ແລະ ຂຶ້ນໃໝ່ export.

## Feature gate

| ຊື່ feature   | ຕາມເປີດອັດຕະໂນມັດ              | ຄວາມສາມາດໃໝ່                                                                                       |
| -------- | --------------------- | ---------------------------------------------------------------------------------------------- |
| feature ເດີມ | `uring`, `poll`       | ເລືອກຕັ້ງແດນຮຽ່ນໄດ້ສອງຢ່າງ                                                                                   |
| `uring`  | ບໍ່ມີ                    | ລູບປະຕິບັດການແບບສຳເຣັດການຂອງ `io_uring`, raw ring opcode `op_code`                                                  |
| `poll`   | `hio_epoll`           | ລູບປະຕິບັດການແບບພ້ອມຂອງ `epoll`                                                                             |
| `net`    | ບໍ່ມີ                    | `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` ທີ່ຕັ້ງແດນຮຽ່ນທັງສອງແບ່ງໃຊ້; ຕາບ້ານ fixed file slot ຂອງ `io_uring` |
| `tcp`    | `net`                 | `TcpDriver`; ການມືດ buffer ring ຂອງ `io_uring` (ລວມ `ENOBUFS` ກັບຄືນ) ແລະ `SEND_ZC`, ການມືດແບບພ້ອມຂອງ `epoll`   |
| `ktls`   | ບໍ່ມີ                    | ການຕັ້ງ key ຂອງ `SOL_TLS` / `TCP_ULP`; ຖ້າເປີດ `tcp` ດ້ວຍກັນ `LinuxSock` ຈະເຮັດ `AsKtlsFd`                      |
| `udp`    | `net`                 | `UdpDriver`, ການມືດ 64 ພາກເປັນ batch ແລະ fast path ທັນໄວ non-blocking burst; `io_uring` ອີກມີ GSO/GRO ເອກະພາບ segment                   |
| `uds`    | `net`                 | `UdsDriver` ສຳເຣັດ, `AF_UNIX` ຫາງ ແລະ abstract socket ສ້າງເຊື່ອມກັນ ແລະ ມືດ-ຮັບ ບໍ່ກຳນົດເວລາ                                       |
| `fs`     | ບໍ່ມີ                    | `LinuxFile`, `FsDriver` ອ່ານ-ຂຽນຕາມຈຸດ, `O_DIRECT`, `fsync`/`fdatasync`, ຕັ້ງບ່ອນໜ້າ ແລະ ຈັດການ directory            |
| `signal` | ບໍ່ມີ                    | `SignalDriver`, `LinuxSignal`; ຕັ້ງແດນຮຽ່ນທັງສອງແບ່ງໃຊ້ `sigaction` handler ແລະ ສະໝອງ wake descriptor                   |
| `shm`    | ບໍ່ມີ                    | `ShmDriver` ແລະ `LinuxShm`                                                                      |
| `proc`   | ບໍ່ມີ                    | `ProcSpawnDriver`, `proc_spawn` ແລະ `proc_kill`                                                  |
| `tty`    | ບໍ່ມີ                    | `TtyDriver` ແລະ `LinuxRawGuard`                                                                 |
| `watch`  | ບໍ່ມີ                    | `WatchDriver`, ການລາຍເຖິງ directory, ຄາດຫວັງການສິ້ນສຸດຂອງກຳປັບ ແລະ ຄາດຫວັງ raw descriptor                                           |

ຕ້ອງມີ `uring` ຫຼື `poll` ໂດຍໜ້ອຍໜຶ່ງ, ສັ້ນນີ້ Linux target ຈະ compile ວັນ. ເມື່ອເປີດ `fs` ແລະ `tcp` ດ້ວຍກັນ, `LinuxDriver` ຈະເຮັດ `SendFileDriver` ເພີ່ມ: `io_uring` ໃຊ້ pipe pool ຜ່ານ `splice`, `epoll` ໃຊ້ `sendfile`.

## ແຜນທີ່ file

crate ນີ້ປັດໄວ້ພຽງການເລືອກຕັ້ງແດນຮຽ່ນ ແລະ ຊັ້ນ portable handle, ການສ້າງລູບປະຕິບັດການທັງສອງແບບຢູ່ໃນ backend crate ຂອງແຕ່ລະຕົ້ນ.

- `src/lib.rs`: module organization, feature gate ແລະ public exports ຂອງ crate root
- `src/tune.rs`: ແບບ core P/E ແລະ ລາຍຊື່ effective core, cgroup CPU quota, ສະພາບ low-power ແລະ ການກວດຈັບ NUMA local binding.
- `src/select/mod.rs`: ການເລືອກ `LinuxBackend`, ການກວດຈັບຄັ້ງດຽວ, ການ forward contract ຂອງ `LinuxDriver` / `LinuxWake` / `LinuxPlatform` ແລະ enum ຂອງຕົວແທນແຕ່ລະຕົ້ນ.
- `src/select/net.rs`: `UnboundSock`, `LinuxSock`, `LinuxBufPool`, `LinuxManagedBuf` ທີ່ຕັ້ງແດນຮຽ່ນທັງສອງແບ່ງໃຊ້, ແລະ ການຕັ້ງ key ຂອງ `AsKtlsFd` ຕາມ `LinuxSock`.
- `src/select/tcp.rs`, `udp.rs`, `uds.rs`, `fs.rs`, `ext.rs`, `mount.rs`: ສົ່ງໂອນ driver contract ແຕ່ລະຕົ້ນຕາມຕັ້ງແດນຮຽ່ນປັດຈຸບັນໄປຫາ `io_uring` ຫຼື `epoll`.
- topology, ໂມງ, signal engine, ການ scan directory ເປັນ batch, ການ spawn ກຳປັບ, shared memory, ການລາຍເຖິງ file ແລະ kernel TLS ເຮັດດ້ວຍ hio_linux_sys, crate root ເກີນ re-export ທີ່ `LinuxTopo`, `LinuxClock`, `mono_now_ns`, `LinuxSignal`, `LinuxShm`, `LinuxDirWatch` ແລະ interface ຂອງ kTLS.
- `io_uring` ການສ້າງແບບສຳເຣັດການ (kernel ABI, ring, cancellation, wake, socket, buffer ring ແລະ file primitives) ຢູ່ໃນ [hio_uring](https://docs.rs/hio_uring).
- `epoll` ການສ້າງແບບພ້ອມ ຢູ່ໃນ [hio_epoll](https://docs.rs/hio_epoll).
- `examples/wake_cancel.rs`: cross-thread wake, async nop ແລະ timeout buffer return demonstration

## ການໃຊ້ ແລະ interface

ຕົວຢ່າງແບບ full-runnable ຕາມນີ້ກ່ຽວກັບ `examples/wake_cancel.rs`:

```rust
//! ການຕັບຕື້ນປະສົມ, ອະນຸພັນ async no-op ແລະ ການຄາດຫວັງ buffer ກັບຄືນ ຢູ່ເທິງ Linux event loop ດຽວ.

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

  use hio_linux::{LinuxBackend, LinuxDriver};
  use hio_trait::{DriverCfg, IoDriver, RemoteWake};

  /// ການ run demo.
  pub fn run() -> io::Result<()> {
    // ອະນຸພັນ raw no-op ແລະ ສະໝອງ timeout ມີພຽງໃນຕັ້ງແດນຮຽ່ນແບບສຳເຣັດການ.
    let (driver, wake) = LinuxDriver::with_backend(&DriverCfg::new(), LinuxBackend::IoUring)?;

    // ອັນຖ້ຽວລະບົບທຳມະດາບໍ່ຄຸ້ມ ring, ດັ່ງນັ້ນໄດ້ພຽງເພີ່ມ event count ໄດ້.
    let sender = thread::spawn(move || {
      thread::sleep(Duration::from_millis(1));
      wake.wake()
    });
    driver.submit_wait(None)?;
    sender.join().expect("sender thread panicked")?;

    let mut cx = Context::from_waker(Waker::noop());

    // ອະນຸພັນ no-op ສຳເຣັດຜ່ານ loop ດຽວກັນ.
    let mut nop = pin!(driver.nop());
    loop {
      if let Poll::Ready(res) = nop.as_mut().poll(&mut cx) {
        res?;
        break;
      }
      driver.submit_wait(Some(Duration::from_millis(5)))?;
    }

    // ການ timeout ຈະຮັກສາ buffer ໃຫ້ມີຊີວິດ, ເວລາສຸດຈະກັບຄືນແບບເດືອດ.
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

### ການເລືອກຕັ້ງແດນຮຽ່ນ

- `LinuxBackend::Auto` ເດີມຈະກວດຈັບອັດຕະໂນມັດ: ຕົວແປງໝວດ `HIO_LINUX_BACKEND` ລ້າງກ່ອນ, ດັ່ງນັ້ນອ່ານ `/proc/sys/kernel/io_uring_disabled`, ສຸດທ້າຍໃຊ້ `io_uring_setup` ຈິງຄັ້ງໜຶ່ງຢືນຢັນ; ring ທີ່ສ້າງສຳເຣັດຈະໃຊ້ໄດ້ທັນທີ, ບໍ່ສ້າງ ring ກວດຈັບເພີ່ມ.
- `HIO_LINUX_BACKEND` ຮັບ `auto`, `uring`, `io_uring`, `epoll` ແລະ `poll`, ຄ່າອື່ນກັບຄືນ `InvalidInput`.
- `LinuxDriver::with_backend` ສາມາດແກ້ງຕັ້ງແດນຮຽ່ນໂດຍກົງໄດ້; ຖ້າຮ້ອງຂໍຕັ້ງແດນຮຽ່ນທີ່ບໍ່ໄດ້ compile ເຂົ້າມາ ຈະກັບຄືນ `Unsupported`.
- `LinuxDriver::backend` ກັບຄືນ `IoUring` ຫຼື `Epoll` ທີ່ໃຊ້ຈິງ.
- `LinuxPlatform::new_driver` ເທົ່າກັບ `LinuxDriver::new`, ໃຊ້ mode auto.

### ການຕໍ່ driver ຫຼັກ ແລະ cross-core wake

- `LinuxPlatform` implement `Platform`, ໃຊ້ `new_driver` ສ້າງ `Rc<LinuxDriver>` ທີ່ bind ກັບ thread ທີ່ກຳລັງໃຊ້ ແລະ `LinuxWake` ທີ່ສາມາດ pass ຂ້າມ thread
- `LinuxDriver` ເຮັດ `IoDriver`（`submit_wait`, `flush_submit`, `reclaim_idle`, `has_dirty_reclaim`, `local_wake`）, ແລະ ໃຫ້ `nop`, `timeout_with_buf`, `submit_nop`, `submit_poll_in`, `take_slot_res` ແລະ ວິທີ observe ສະຖິດິ（`setup_flag`, `feat_flag`, `supports_op`, `ring_registered`, `no_iowait`, `live_slot_cnt`, `live_page_cnt`, `msg_wake_cnt`, `event_wake_cnt`）. ຕັ້ງແດນຮຽ່ນ `epoll` ບໍ່ມີ raw ring slot, ວິທີ observe ເຫົ່ານີ້ກັບຄືນສູນ ຫຼື `false`, ວິທີ submit ກັບຄືນ `Unsupported`.
- `LinuxWake` ເຮັດ `RemoteWake`, `wake` ໃຫ້ຖ້ຽວທຳມະດາໃຊ້, `wake_from_core` ເມື່ອຖ້ຽວ caller ເກັບ driver ື້ນ ແລະ ສອງຂາງແມ່ນ `io_uring` ທັງໆ ຈະເລືອກໃຊ້ message ring ຊຳລະໂດຍກົງກ່ອນ, ສັ້ນນີ້ກັບໄປໃຊ້ `eventfd`.
- `op_code` ອອກສ່ວນ `io_uring` opcode constants ທີ່ internal probe ໃຊ້

### Topology probing ແລະ clock

- `LinuxTopo` implement `Topology`, ຕົກລົງ system CPU, NUMA nodes, SMT groups ແລະ cpuset/cgroup limits ແລະ ປະກອບ core affinity binding
- `LinuxClock` implement `Clock`, `mono_now_ns` ຄືນ monotonic nanosecond timestamp
- `platform::IS_NATIVE` ສະແດງວ່າ build ນີ້ target ເປັນ Linux platform ຫຼືບໍ່

### General socket ແລະ fixed file table

ຕ້ອງ enable `net` feature

- `UnboundSock` ຄຸ້ມ raw socket descriptor ທີ່ຍັງບໍ່ bind ເຂົ້າກັບ event loop ດີເລີ່ງ (ເຮັດ `AsRawFd` ແລະ `AsFd`, `domain` / `sock_type` ເບິ່ງ protocol family ແລະ ຕົວ), ສາມາດຍ້າມໄປ target core ໄດ້ຜ່ານ `sock_adopt`.
- `LinuxSock` ສ້າງຈາກ variant ຂອງ `io_uring` ຫຼື `epoll`, ໃຫ້ `raw_fd`, `domain`, `sock_type` ແລະ `detach_fd`; variant ຂອງ `io_uring` ອີກມີ fixed file slot index `fixed_idx`, ຕາມ ownership drop ຈະ auto-unregister ສະໝອງ ແລະ ຕັ້ງຕົວສະແດງ.
- `LinuxBufPool` ແລະ `LinuxManagedBuf` ໃຫ້ການຈັດການ receive buffer ຕາມ page arena, observe `buf_cap`, `buf_len`, `live_buf_cnt`, `live_arena_cnt`, `mapped_byte_cnt`; variant ຂອງ `io_uring` ອີກມີ `pbuf_active`, `enobuf_cnt` ແລະ `alloc` ໂດຍກົງ, variant ຂອງ `epoll` ໃຊ້ kernel byte hint ຕາມຕ້ອງການ.
- ຕັ້ງແດນຮຽ່ນທັງສອງຂອງ `LinuxDriver` ເຮັດ `NetDriver`（`sock_open`, `sock_adopt`, `sock_from_std_tcp`, `sock_from_std_udp`, `buf_pool_new`, `sock_close`, ເດີມ `sock_drop`）; ການ observe ຕາບ້ານ fixed file（`fixed_fd_cap`, `fixed_fd_live_cnt`, `fixed_fd_active`）ຕາມ `epoll` ຈະກັບຄືນສູນ.

### TCP transfer ແລະ kernel crypto

- ເມື່ອ enable `tcp` feature, `LinuxDriver` ຈະ implement `TcpDriver`, ລວມ `tcp_bind`, `tcp_listen`, `tcp_local_addr`, `tcp_peer_addr`, `tcp_set_nodelay`, `tcp_accept_unbound`, `tcp_connect`, `tcp_connect_with` (support TFO connect), `tcp_recv`, `tcp_recv_managed`, `tcp_recv_vec`, `tcp_send`, `tcp_send_zc`, `tcp_send_vec` ແລະ `tcp_shutdown`
- ເມື່ອ enable `tcp` ແລະ `ktls` ພ້ອມກັນ, ອອກສ່ວນ `install_ktls_key`, `SOL_TLS`, `TCP_ULP`, `TLS_TX`/`TLS_RX`, `TLS_1_2_VERSION`/`TLS_1_3_VERSION`, `TLS_CIPHER_*` constants ແລະ `TlsCryptoInfo` struct series, `LinuxSock` ສາມາດໃຊ້ `AsKtlsFd` ເພື່ອ inject send/recv keys ໄປໃນ kernel

### UDP batching ແລະ segment aggregation

ຕ້ອງ enable `udp` feature

- `LinuxDriver` implement `UdpDriver`, ລວມ sync configuration (`udp_bind`, `udp_connect`, `udp_local_addr`, `set_gro`, `gso_max_seg`, `set_tos_ecn`), async single-packet ແລະ batch send/recv (`udp_recv_from`, `udp_send_to`, `udp_recv_batch`, `udp_send_batch`, `udp_send_gso`) ແລະ non-blocking fast paths (`try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, `try_send_gso`)
- Single-batch cap ເປັນ 64 datagrams, GSO single-packet payload cap ປະກອບຕາມ protocol family: IPv4 65507 bytes / native IPv6 65487 bytes (`gso_max_seg` probe ທີ່ລົ້ມເຫຼວ ຫຼື fallback ຈະຄືນ 1); ເມື່ອ kernel ບໍ່ support `UDP_SEGMENT` ຫຼື overflow error ຈະ auto-split ຫຼື switch ໄປ `sendmmsg` path

### Unix domain socket

ຕ້ອງ enable `uds` feature

- `LinuxDriver` implement `UdsDriver`, ປະກອບ `uds_bind`, `uds_listen`, `uds_accept_unbound`, `uds_connect`, `uds_recv`, `uds_send` ແລະ `uds_shutdown`, support path ແລະ abstract namespace sockets

### File operations ແລະ zero-copy send

- ເມື່ອເປີດ feature `fs` ຈະ export `LinuxFile`（`raw_fd` ແລະ `AsRawFd`）, `LinuxDriver` ເຮັດ `FsDriver`, `Cap::direct_io` ເປັນ true, `file_open`, `file_read_at`, `file_write_at`, `file_sync`（ຕາມ `io_uring` ໃຊ້ `SyncMode::Data` ແລະ `SyncMode::Barrier` ໄປ `IORING_FSYNC_DATASYNC`, ຕາມ `epoll` ໃຊ້ `fdatasync` ຕາມກັນ, `SyncMode::Full` ໄປ `fsync`）, `file_set_len`, `file_alloc`, `file_advise`, `file_stat`, `file_close`, ເດີມ `file_drop`, ແລະ `fs_stat`, `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename`, `fs_sync_dir`, `fs_read_dir`.
- ເມື່ອເປີດ `fs` ແລະ `tcp` ດ້ວຍກັນ, `LinuxDriver` ເຮັດ `SendFileDriver::send_file_raw`: `io_uring` ຈະ cache pipe ສອງຝ່ຢູ່ໃນ core ແລະ ໃຊ້ `splice` ຍ້າມ file range ໄປຫາ streaming socket ໂດຍ async, `epoll` ປ່ຽນໃຊ້ `sendfile(2)` ສຳເຣັດການສົ່ງ zero-copy ດຽວກັນ.
- `io_uring` ຮອງຮັບ fixed buffer: `register_buf_li` ໃຊ້ `IoSliceRaw` list ນຳໃສ່ `IORING_REGISTER_BUFFERS`, `file_read_fixed_at` ແລະ `file_write_fixed_at` ໃຊ້ slot index ໄປ `READ_FIXED` / `WRITE_FIXED`, ປັດ overhead ຂອງ lock page ໃນທຸກຄັ້ງທີ່ສົ່ງ; `unregister_buf_li` ຕັ້ງບໍ່ໃຊ້, ເວລາ driver ສິ້ນສຸດ ກໍ auto-unregister ກ່ອນຈະ close ring.
- `register_buf_li` ເປັນວິທີ `unsafe`: ເວລາ register ທີ່ address ແລະ ວັດຊາ buffer ຕ້ອງຍັງມີປະສິດທິພາບ, ບໍ່ໄດ້ຖືກ free ຫຼື ຈັດໃໝ່. ຕັ້ງແດນຮຽ່ນ `epoll` ບໍ່ມີ fixed buffer table, register ກັບຄືນ `Unsupported`, unregister ເປັນ no-op.

### Non-Linux cross-build

ຕາມ target ທີ່ບໍ່ແມ່ນ Linux ຈະບໍ່ export driver, network ແລະ file type, crate body ທຸ້ງ, ເຮັດໃຫ້ workspace ຊັ້ນເທິສາມາດ compile ແລະ ກວດສອບຫຼາຍ platform ໄດ້ໃນ macOS, Windows ແລະ ອື່ນໆ.

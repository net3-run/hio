# hio_posix

ພື້ນຖານ POSIX ຮ່ວມຂອງ hio runtime, ຫ້ອມຊຸດອະໄພສາມາດ Unix ນິຍົມທີ່ backend ຂອງ Linux ແລະ macOS ສ່ວນປະດິດກັນ: ການ retry system call, socket address ແລະ options, Unix domain socket, ການກ້າວ file system ແລະ signal mapping. ການກວດຫາ topology, signal engine, ການສວນ directory ເປັນ batch, ການສ້າງ process ແລະ ການລະງັບ file ສະໜອງໂດຍ [hio_linux_sys](https://docs.rs/hio_linux_sys), ສ່ວນ portable ຂອງ shared memory mapping ແລະ subprocess environment encoding ວາງຢູ່ທີ່ນີ້; blocking file pool ແລະ file contract ສາມາດທົ່ວໄປສະໜອງໂດຍ [hio_fsblock](https://docs.rs/hio_fsblock).

readiness loop ຂອງ backend ສອງຕົວຂອງ system ແຕກຕ່າງກັນ, ແຕ່ system call ລະດັບລຸ່ມຕ່ຳກ່ຽວກັນເກືອບເທົ່າກັນ. ໃສ່ code ເຫຼົ່ານີ້ຢູ່ບ່ອນດຽວ, backend ຮັກສາໄວ້ແຕ່ completion mechanism ຂອງຕົນເອງເທົ່ານັ້ນ, ຄວາມແຕກຕ່າງດ້ານ kernel adaptation ຖືກສະແດງຮ່ວມກັນດ້ວຍ `cfg` branch.

## ຂໍ້ສະເພາະໃຫຍ່

- encode socket address ເທື່ອດຽວ: `SockAddrBuf` ຮອງຮັບທັງ fixed-length address ຂອງ Linux ແລະ `sin_len` prefix ຂອງ Darwin, bind, connect, accept ແລະ name lookup ໃຊ້ຮ່ວມກັນ.
- ຕັດ Unix domain socket ສາມຊິ້ນ: `SockAddrUn`, `bind_fd`, `reclaim_stale` ລໍາບາດກັບ file path, Linux abstract namespace ແລະ ການກວດຫາ socket ທີ່ຍັງເຫຼືອ.
- ລໍາບາດກັບ signal mapping ຮ່ວມກັນ: ການແປ POSIX signal number ກັບ `SignalKind` ຮັກສາໄວ້ແຕ່ຊິ້ນດຽວ. `sigaction` handler ຂອງ Linux, wakeup descriptor slot ແລະ process-level registry ຖືກສະໜາມໂດຍ hio_linux_sys; macOS `kqueue` ຮັກສາ installation ແລະ delivery mechanism ຂອງຕົນເອງໄວ້.
- shared memory ທີ່ portable: `PosixShm` ລໍາບາດກັບ `MAP_SHARED` mapping, ການກວດສອບບໍລິມາດ backing object, ການກໍາລັງແຍກ descriptor ແລະ ການປ່ອຍ, ວິທີການສ້າງຍັງສະໜອງໂດຍ backend ແຕ່ລະຕົວ.
- ພື້ນຖານ subprocess: `encode_env_pair` / `build_envp` ວິທີການ encode environment ຫ່າມໃນ fork ຫື່ນ `posix_spawn`, `proc_kill` ລໍາບາດກັບ ແລະ ເຕີມ standard signal ຮ່ວມກັນ.
- ເປັນ registry ຂອງ weak hook: `AuxList` ໃຊ້ `WeakHookList` ຈາກ [hio_slab](https://docs.rs/hio_slab) ດ້ວຍການໄວ້ drain hook, ແຕ່ລະ cycle ຫັນ hook ທີ່ຍັງຖືກໃຊ້ຢູ່ເປັນ `Rc` ແລະ ແລ່ນໄປໃຫ້ caller; callback ຫັນຫຼັງຈາກ borrow ສິ້ນສຸດ, ສາມາດເຂົ້າໄປໃນ loop ທີ່ reentrant, hook ທີ່ສະລາບໄປແລ້ວຖືກຕັດຫັດໃນ drain ດຽວກັນ.

## Feature gate

| ຈື່ອ feature       | ຕັ້ງໄວ້ຕິດ | ອະໄພສາມາດສ່ວນເພີ່ມ                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| feature ຍີ່ນບໍ່ມີ   | ບໍ່ມີ       | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | ບໍ່ມີ       | `SockAddrBuf`, `sock_name`, ອັກສອນ integer socket options, ການຕັ້ງ non-blocking, ວິທີການ l່ວຍ listen ແລະ `sock_fionread` ທີ່ຊັດເຈນ |
| `tcp`        | `net`    | `iov_dst` ແລະ `class_for_hint`                                              |
| `udp`        | `net`    | ອັກສອນການຮັບ datagram traffic class                                                     |
| `uds`        | `net`    | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                      |
| `fs`         | ບໍ່ມີ       | ວິທີການ POSIX open/sync/preallocate/advise/range lock/link                                |
| `signal`     | ບໍ່ມີ       | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                            |
| `shm`        | ບໍ່ມີ       | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`             |
| `proc`       | ບໍ່ມີ       | `encode_env_pair`, `build_envp`, `proc_kill`                               |

ເປົ້າໝາຍທີ່ບໍ່ແມ່ນ Unix ບໍ່ compile ເອກະລານໂມດູນໃດ, crate ຍັງສາມາດ build ໄດ້ປົກກະຕິ, ເຮັດໃຫ້ການກວດສອບ slice ຂອງ workspace ທັງໝົດງ່າຍຂຶ້ນ.

## ລາຍການ file layout

- `src/lib.rs`: ການຈັດໂມດູນ ແລະ feature gate.
- `src/err.rs`: ການກັບຄືນ error, ການ retry signal interruption ແລະ ການສ້າງ invalid parameter.
- `src/aux.rs`: ເປັນ registry ຂອງ auxiliary completion hook `AuxList` (ລະດັບລຸ່ມຕ່ຳແມ່ນ `hio_slab::WeakHookList`) ແລະ ການກູ້ຄືນ wakeup list.
- `src/guard.rs`: ວິທີການ raw descriptor helper `check_raw_fd` ແລະ `set_cloexec`.
- `src/net.rs`: socket address, ການຊື່ name lookup, ອັກສອນ integer options ແລະ ລະດັບຂະໜາດ send/receive.
- `src/uds.rs`: Unix domain socket address, ວິທີການ open, ວິທີການ bind ແລະ ການກູ້ຄືນ file ທີ່ຍັງເຫຼືອ.
- `src/fs.rs`: ວິທີການ POSIX file ແລະ directory system call.
- `src/signal.rs`: ການແປ POSIX signal number ແລະ signal kind, ໃຫ້ backend ແຕ່ລະຕົວ ແລະ hio_linux_sys ໃຊ້ຮ່ວມກັນ.
- `src/shm.rs`: `MAP_SHARED` mapping ແລະ ການກໍາລັງແຍກ shared memory descriptor.
- `src/proc.rs`: subprocess environment encoding ແລະ signal delivery.

## ວິທີໃຊ້ ແລະ interface

ຕົວຢ່າງຕໍ່ໄປຕ້ອງ enable `net` feature:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // encode IPv4 ແລະ IPv6 address ເທື່ອດຽວ, bind, connect, accept ໃຊ້ buffer ດຽວກັນ.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // ເມື່ອ system call ຖືກ signal interrupt, ຈະ retry, ອຸດຕະຮຸນອື່ນກັບຄືນແບບປົກກະຕິ.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // ຕັກຖາດ closed descriptor, ກະຈ່ອນບໍ່ໃຫ້ -1 ເຂົ້າກັບ kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socket address

`SockAddrBuf` ຮອງຮັບທັງ fixed-length address ຂອງ Linux ແລະ `sin_len` prefix ຂອງ Darwin, `from_addr`, `as_ptr`, `addr_len` ແລະ `to_addr` ເອີ້ນໃຊ້ໄດ້ກັບ bind, connect, accept ແລະ name lookup.

### System call retry

`retry_eintr` ຈະ run closure ຕີ່ໄປເມື່ອກັບຄືນ `EINTR`, `retry_eintr_size` ຕັ້ງແລ້ບ system call ທີ່ກັບຄືນ `isize`; ອຸດຕະຮຸນອື່ນກັບຄືນເປັນ `IoError` ແນບ, `interrupted` ແລະ `would_block` ໃຊ້ແຍກ retry ແລະ readiness.

### Descriptor helper

`check_raw_fd` ຕັກຖາດ closed ເລື່ອນກ່ອນຈະຂາຍໃຫ້ kernel, `set_cloexec` ຕັ້ງ flag ໃຫ້ descriptor ການ close ຈະ release ຕາມ.

### Weak hook registry

`AuxList` ໃຊ້ `Weak<dyn AuxDrain>` ປະກອບຊື່ drain hook, `register` ເພີ່ມເຂົ້າໄປ, `reclaim_idle` ຕັດຫັດໂປງທີ່ສະລາບໄປຕາມ capacity, `has_idle_capacity` ໃຫ້ event loop ກວດເບິ່ງວ່າຕ້ອງ drain ຫຼືບໍ່.

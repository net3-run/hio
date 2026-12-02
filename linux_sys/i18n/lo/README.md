# hio_linux_sys

ຖານປະຕິບັດລະດັບ kernel ຢ່າງເສຍດາຂອງ Linux ສຳລັບ runtime hio, ຖືກໃຊ້ຮ່ວມລະຫວ່າງສ່ວນຫຼັງ `io_uring` ປະເພດ completion ແລະສ່ວນຫຼັງ `epoll` ປະເພດ readiness: ການສຳຫຼວດ topology, ເວລາ monotonic, TLS ໃນ kernel, ການສະກັດ directory ຢ່າງຫຼວງຫຼາຍ, ການສ້າງ process, ວາງເນື້ອຫາຫຼາຍທີ່ບໍ່ມີຊື່, ເຄື່ອງສັນຍານ, ແລະການຍຸດຖືໄຟລ໌ ແລະ process ທີ່ອີງໃສ່ `inotify` ແລະ `pidfd`

ເຄື່ອງຈັບ completion ຂອງສ່ວນຫຼັງ Linux ສອງແບບແຕກຕ່າງກັນ, ແຕ່ syscalls ທີ່ຢູ່ລຸ່ມຝ່າງເກືອບດຽວກັນ. ການນຳປະຕິບັດເຫຼົ່ານີ້ມາເກັບໄວ້ບ່ຽງດຽວ, ສ່ວນຫຼັງເຫຼືອຢູ່ແຄວະ loop ການເກີດ ແລະການຈັບຕົວ contract, ການແຕກຕ່າງຂອງ kernel ຖືກນຳສະເໜີຜ່ານ `cfg` ແລະ feature gates

## ຄຸນສົມບັດຫຼັກ

- ສຳຫຼວດ topology ຄັ້ງດຽວຄົບ: `probe_cpu_li` ສະກັດແບ່ງ kernel ຕີລາງ affinity mask ແລະ sysfs properties, ການຈຳກັດ container cpuset ແລະ `taskset` ເກີດຜົນທຳມະດາ; ການວິເຄາະ large/small cores, NUMA nodes ແລະ SMT same-core groups ເຮັດຮ່ວມກັນ, `LinuxTopo` ແລະ `LinuxClock` ຕັ້ງໄວ້ດຽວໂດຍກົງກັບ `Topology` ແລະ `Clock`
- ການແຍກ bind core ແລະເວລາ: `pin_current` ຕັ້ງ affinity mask ແລະ memory policy, `confine_current` ຈຳກັດ thread ໃສ່ກຸ່ມ CPU ເພດກັບມີ elasticity ໃນ scheduling, `pin_verify` ກວດກາວ່າ thread ທີ່ເກີດຢູ່ມີ bind ເຂົ້າ target CPU ພໍ່ມັນ, `mono_now_ns` ສະກັດ nanoseconds ຈາກ `CLOCK_MONOTONIC`
- ເນື້ອຫາ TLS ໃນ kernel ແມ່ນ mapping ABI ຂອງ kernel ຈົນຄົບ: `TlsCryptoInfo` ແລະ record key structures ສາມແບບຕັ້ງຄ່າ layout ຕາມ `linux/tls.h` ເປັນ byte-by-byte, size, alignment ແລະ offset ຖືກກວດກາໂດຍ compile-time assertions, key bytes ຖືກກຳຈັດ zero ເມື່ອ destructor ດ້ວຍ volatile write. `probe_kernel_tls` ເກັບ cache ຜົນການສຳຫຼວດຄັ້ງດຽວໃນ process; ເມື່ອ install key ສຳເລັດ, ແພະຍາຊະບັນຫາ enable `TLS_TX_ZEROCOPY_RO` (5.19+) ແລະ `TLS_RX_EXPECT_NO_PAD` (6.0+), kernel ເກີດ reject ບໍ່ພົ້ນ installation
- ເຄື່ອງສັນຍານລະດັບ process: `sigaction` handler ເພີ່ມ generation counter ທີ່ບໍ່ມີ lock ແລະຂຽນເຂົ້າ wake-up descriptor ທີ່ໄດ້ແຈງໄວ້; `LinuxSignalState` lock delivery ເຂົ້າ pending bit ຕາມ generation, installation `0 -> 1` ແລະ restoration `1 -> 0` ເຊື່ອມໂຍດ process handling ສ່ວນດຽວ
- ການສະກັດ directory ຄັ້ງດຽວ: `read_dir_bulk` loop `getdents64` ເທົ່າ directory descriptor ຕົວດຽວ, ແຕ່ລະ entry ໃຊ້ `statx` ເທົ່າ descriptor ດຽວກັນ ເພື່ອສຳເລັດ metadata, kernel ເກີດ fallback `fstatat`; `volume_info` ແກ້ `statfs` ແລະ `FS_IOC_GETFLAGS` ເພື່ອກວດ space ແລະ case folding
- ການສ້າງ process ທີ່ບໍ່ມີ race: path search, environment merging, argument encoding, inherited descriptor validation ແລະ stdio wiring ເປັນແນວໄປຕໍ່ `fork`; child process ເຮັດແຕ່ async-signal-safe syscalls, `execve` ຄາຍແຈ້ງ error ຜ່ານ close-on-exec error pipe ແລະ reap child process
- ວາງເນື້ອຫາຫຼາຍທີ່ບໍ່ມີຊື່ (sealed anonymous shared memory): `shm_create` ໃຊ້ `memfd_create` ສ້າງ ແລະ seal ດ້ວຍ `F_SEAL_SHRINK`, ປ້ອງກັນ `/dev/shm` naming conflict ແລະ crash residue; `shm_from_raw` ກວດ descriptor validity ກ່ອນ take ownership
- ການຍຸດຖືດ້ວຍ descriptor ຕົວດຽວ: `LinuxDirWatch` ກູ້ non-blocking `inotify` descriptor ຕົວດຽວ ແລະ kernel watch identifier ຕົວດຽວ, event names ຖືກ parse ຕາມ raw bytes; `open_pidfd` ແລະ `reap_pidfd` wait child process exit ດ້ວຍ `pidfd`, kernel ເກີດ fallback `waitpid`

## ການດຳເນີນ feature gates

| ຊື່ feature | ສ້າງໃຊ້ເພີ່ມ | ຄວາມສາມາດໃໝ່ |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| ສູນ feature ເປົ່າໂດຍຄາຍ | ບໍ່ມີ | `LinuxSysError`, `topo` ເມັດ (topology, bind core, monotonic clock) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls` | ບໍ່ມີ | Feature ເປົ່າ; `SOL_TLS`, `TCP_ULP`, `TLS_*` constants, record key structures ແລະ `install_ktls_key` ຖືກ compile ນຳເລົ່າໃນ Linux |
| `proc` | ບໍ່ມີ | `proc_spawn`, `proc_kill` |
| `shm` | ບໍ່ມີ | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal` | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` ແລະ `POSIX_SUPPORTED` ທີ່ re-export |
| `watch` | ບໍ່ມີ | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

ເປົ້າທີ່ບໍ່ແມ່ນ Linux compile ແຕ່ເມັດ error ແລະ `LinuxSysError` ເທົ່ານັ້ນ, ເມັດອື່ນໆໄດ້ຖືກ exclude ທຸກຂ້າງໂດຍ `cfg`, crate ຍັງ build ໄດ້ປົກກະຕິ, ເຮັດໃຫ້ slice checks ທົ່ວ workspace ເຮັງງ່າຍ

## ງາໜາການຈັດໄວ້ files

- `src/lib.rs`: ການຈັດໄວ້ modules ແລະ feature gates
- `src/error.rs`: `LinuxSysError` ແລະການປ່ຽນເປັນ `IoError`
- `src/topo.rs`: affinity mask, sysfs large/small core ແລະ NUMA parsing, bind core, `parse_cpu_list`, current CPU, `LinuxTopo`, `LinuxClock` ແລະ `mono_now_ns`
- `src/eventfd.rs`: ການສ້າງ ແລະ drain wake-up counter ທີ່ສ່ວນຫຼັງ Linux ສອງແບບໃຊ້ຮ່ວມ
- `src/volume.rs`: volume block geometry ແລະ case folding detection, ໃຊ້ຮ່ວມລະຫວ່າງ bulk directory scan ແລະ mount snapshot
- `src/ktls.rs`: kernel TLS constants, record key structures, `probe_kernel_tls` ແລະ `install_ktls_key` (compile ນຳເລົ່າໃນ Linux, feature `ktls` ຖືກປັບໄວ້ເປົ່າເພື່ອຮັກສາ dependency graph orthogonality)
- `src/signal.rs`: `sigaction` handler, wake-up descriptor slots, process-level registry ແລະ signal handles (feature `signal`)
- `src/fs_bulk.rs`: `getdents64` bulk scan ແລະ `statx` metadata (feature `fs`)
- `src/proc.rs`: race-free `fork`/`execve` spawning, descriptor whitelist ແລະ signal delivery (feature `proc`)
- `src/shm.rs`: `memfd` sealed shared memory allocation, import ແລະ mapping (feature `shm`)
- `src/watch.rs`: ການຕິດຕາມໄດເຣັກຕອຣີດ້ວຍ `inotify`, ການລໍຖ້າການອອກຂອງໂປຣເຊສດ້ວຍ `pidfd` ແລະ ມາສກ໌ການໂພລລິງຕົວລະບຸດິບ (ຄຸນສົມບັດ `watch`); `drive_dir_watch`, `wait_proc_exit` ແລະ `wait_raw_fd` ລວບລວມຄວາມແຕກຕ່າງຂອງຂະບວນການລໍຖ້າທີ່ຍັງເຫຼືອພຽງແຕ່ໃນສອງແບັກເອັນຂອງ Linux.
- `src/mount.rs`: `/proc/self/mountinfo` snapshot, sorted diffing ແລະ mount watching (feature `watch`)

## ການໃຊ້ ແລະ ການຕີຕາ interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // ຄຳຕອບແຕ່ logical cores ທີ່ kernel affinity mask ຕະຫຼອດໂຕຢ່າງໃຊ້ໄດ້, container cpuset ແລະ taskset ເກີດຜົນທຳມະດາ
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Bind thread ທີ່ເກີດຢູ່, ແລ້ວ verify ພໍ່ມັນ
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotonic nanosecond clock, origin ສະໄຫຼ, ສະມັ່ນໄດ້ແຕ່ກັບ readings ຈາກ clock ຕົວດຽວກັນ
  let _now = mono_now_ns();
  Ok(())
}
```

### Topology ແລະ ເວລາ

`probe_cpu_li` ຄຳຕອບ logical cores ທີ່ໄດ້ຢ່າງໃຊ້ໄດ້; `LinuxTopo` ແລະ `LinuxClock` ຕັ້ງໄວ້ `Topology` ແລະ `Clock` ຕາມລຳດັບ. `pin_current` bind thread, `confine_current` ຈຳກັດ thread ໃສ່ກຸ່ມ cores ເພດກັບມີ scheduling elasticity, `pin_verify` verify ພໍ່ມັນ

### TLS ໃນ kernel

`TlsCryptoInfo` ແລະ receive/send record keys ຕັ້ງ layout ຕາມ `linux/tls.h`, `probe_kernel_tls` cache ຜົນການສຳຫຼວດຄັ້ງດຽວ, `install_ktls_key` install keys ຕົວ socket

### ການຍຸດຖື directory ແລະ process

`LinuxDirWatch::open` ສ້າງ `inotify` watching, `drain_event_li` parse events ຕາມ raw bytes; `open_pidfd` ແລະ `reap_pidfd` wait child process exit, kernel ເກີດ fallback `waitpid`

### ວາງເນື້ອຫາຫຼາຍ

`shm_create` ໃຊ້ `memfd_create` ສ້າງ ແລະ seal ດ້ວຍ `F_SEAL_SHRINK`, `shm_from_raw` ກວດ descriptor validity ກ່ອນ take over

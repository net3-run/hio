# hio_linux_sys

ຖານປະຕິບັດລະດັບ kernel ຢ່າງເສຍດາຂອງ Linux ສຳລັບ runtime hio, ຖືກໃຊ້ຮ່ວມລະຫວ່າງສ່ວນຫຼັງ `io_uring` ປະເພດ completion ແລະສ່ວນຫຼັງ `epoll` ປະເພດ readiness: ການສຳຫຼວດ topology, ເວລາ monotonic, TLS ໃນ kernel, ການສະກັດ directory ຢ່າງຫຼວງຫຼາຍ, ການສ້າງ process, ວາງເນື້ອຫາຫຼາຍທີ່ບໍ່ມີຊື່, ເຄື່ອງສັນຍານ, ແລະການຍຸດຖືໄຟລ໌ ແລະ process ທີ່ອີງໃສ່ `inotify` ແລະ `pidfd`

ເຄື່ອງຈັບ completion ຂອງສ່ວນຫຼັງ Linux ສອງແບບແຕກຕ່າງກັນ, ແຕ່ syscalls ທີ່ຢູ່ລຸ່ມຝ່າງເກືອບດຽວກັນ. ການນຳປະຕິບັດເຫຼົ່ານີ້ມາເກັບໄວ້ບ່ຽງດຽວ, ສ່ວນຫຼັງເຫຼືອຢູ່ແຄວະ loop ການເກີດ ແລະການຈັບຕົວ contract, ການແຕກຕ່າງຂອງ kernel ຖືກນຳສະເໜີຜ່ານ `cfg` ແລະ feature gates

## ຄຸນສົມບັດຫຼັກ

- ສຳຫຼວດ topology ຄັ້ງດຽວຄົບ: `probe_cpu_li` ສະກັດແບ່ງ kernel ຕີລາງ affinity mask ແລະ sysfs properties, ການຈຳກັດ container cpuset ແລະ `taskset` ເກີດຜົນທຳມະດາ; ການວິເຄາະ large/small cores, NUMA nodes ແລະ SMT same-core groups ເຮັດຮ່ວມກັນ, `LinuxTopo` ແລະ `LinuxClock` ຕັ້ງໄວ້ດຽວໂດຍກົງກັບ `Topology` ແລະ `Clock`
- ການແຍກ bind core ແລະເວລາ: `pin_current` ຕັ້ງ affinity mask ແລະ memory policy, `confine_current` ຈຳກັດ thread ໃສ່ກຸ່ມ CPU ເພດກັບມີ elasticity ໃນ scheduling, `pin_verify` ກວດກາວ່າ thread ທີ່ເກີດຢູ່ມີ bind ເຂົ້າ target CPU ພໍ່ມັນ, `mono_now_ns` ສະກັດ nanoseconds ຈາກ `CLOCK_MONOTONIC`
- ເຄີເນລ TLS ຈັດວາງຄືກັນກັບ ABI ຂອງເຄີເນລ: `TlsCryptoInfo` ແລະໂຄງສ້າງກະແຈບັນທຶກສາມຊະນິດຖືກຈັດລຽງທີລະໄບຕ໌ຕາມ `linux/tls.h`, ຂະໜາດ, ການຈັດຂະໜານ ແລະ ຄ່າອໍເຊັດຖືກກວດສອບດ້ວຍການຢືນຢັນເວລາ compile; ໄບຕ໌ຂອງກະແຈຖືກຂຽນເປັນສູນດ້ວຍ volatile ເມື່ອຖືກທຳລາຍ. `probe_kernel_tls` ແຄຊ້ຜົນການກວດສອບໜຶ່ງຄັ້ງພາຍໃນ process; `install_ktls_stream` ປະຕິເສດ handle ທີ່ບໍ່ແມ່ນ stream ແລ້ວສົ່ງຕໍ່ໃຫ້ `install_ktls_key`, ຫຼັງສຳເລັດພະຍາຍາມເປີດ `TLS_TX_ZEROCOPY` (ເຄີເນລ `TLS_TX_ZEROCOPY_RO`, 5.19+) ແລະ `TLS_RX_EXPECT_NO_PAD` (6.0+), ການປະຕິເສດຂອງເຄີເນລເກົ່າບໍ່ສົ່ງຜົນຕໍ່ການຕິດຕັ້ງ.
- ເຄື່ອງສັນຍານລະດັບ process: `sigaction` handler ເພີ່ມ generation counter ທີ່ບໍ່ມີ lock ແລະຂຽນເຂົ້າ wake-up descriptor ທີ່ໄດ້ແຈງໄວ້; `LinuxSignalState` lock delivery ເຂົ້າ pending bit ຕາມ generation, installation `0 -> 1` ແລະ restoration `1 -> 0` ເຊື່ອມໂຍດ process handling ສ່ວນດຽວ
- ການສະແກນໄດເຣັກຕໍຣີແບບຜ່ານດຽວ: `read_dir_bulk` ວົນຊ້ຳ `getdents64` ເທິງ file descriptor ຂອງໄດເຣັກຕໍຣີໜຶ່ງ, ແຕ່ລະລາຍການໃຊ້ `statx` ເທິງ descriptor ດຽວກັນເພື່ອເຕີມ metadata, ເຄີເນລເກົ່າຈະຖອຍໄປໃຊ້ `fstatat`; ບັຟເຟີແບບເປັນຊຸດຖືກໃຊ້ຄືນແບບ thread-local, ຈັດສັນ ແລະ ເຂີຍເປັນສູນພຽງຄັ້ງທຳອິດ. `volume_info` ກຳນົດພື້ນທີ່ ແລະ ການພັບຕົວພິມນ້ອຍ-ໃຫຍ່ດ້ວຍ `statfs` ແລະ `FS_IOC_GETFLAGS`.
- ການສ້າງ process ທີ່ບໍ່ມີ race: path search, environment merging, argument encoding, inherited descriptor validation ແລະ stdio wiring ເປັນແນວໄປຕໍ່ `fork`; child process ເຮັດແຕ່ async-signal-safe syscalls, `execve` ຄາຍແຈ້ງ error ຜ່ານ close-on-exec error pipe ແລະ reap child process
- ວາງເນື້ອຫາຫຼາຍທີ່ບໍ່ມີຊື່ (sealed anonymous shared memory): `shm_create` ໃຊ້ `memfd_create` ສ້າງ ແລະ seal ດ້ວຍ `F_SEAL_SHRINK`, ປ້ອງກັນ `/dev/shm` naming conflict ແລະ crash residue; `shm_from_raw` ກວດ descriptor validity ກ່ອນ take ownership
- ການເຝົ້າຟັງດ້ວຍ descriptor ດຽວ: `LinuxDirWatch` ຖືພຽງ descriptor `inotify` ທີ່ບໍ່ບລັອກ ແລະ ໝາຍ watch ຂອງເຄີເນລໜຶ່ງອັນ, ຊື່ event ຖືກແຍກຕາມໄບຕ໌ດິບ; `open_pidfd` ແລະ `reap_pidfd` ໃຊ້ `pidfd` ລໍຖ້າໃຫ້ process ລູກອອກ, ເຄີເນລເກົ່າຈະຖອຍໄປໃຊ້ `waitpid`. ເມື່ອການລໍຖ້າຖືກຍົກເລີກ ຈະລຶບ waker ຂອງຕົນເອງ, ສິດການ poll ແບບ leader ຈະມອບໃຫ້ສະເພາະຜູ້ລໍຖ້າທີ່ຍັງມີຊີວິດຢູ່.

## ການດຳເນີນ feature gates

| ຊື່ feature | ສ້າງໃຊ້ເພີ່ມ | ຄວາມສາມາດໃໝ່ |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| ຄຸນສົມບັດຫວ່າງເລີ່ມຕົ້ນ | ບໍ່ມີ              | `eventfd` (`new_event_fd` / `signal_event_fd` / `drain_event_fd`) ແລະໂມດູນ `topo` (ໂທໂປໂລຈີ, ການຜູກ CPU, `parse_cpu_list`, ນາລິກາ monotonic) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls`    | ບໍ່ມີ               | ໂມດູນ `ktls`: ຄ່າຄົງທີ່ `SOL_TLS`, `TCP_ULP`, `TLS_*`, ໂຄງສ້າງກະແຈບັນທຶກ, `probe_kernel_tls`, `install_ktls_stream` ແລະ `install_ktls_key` |
| `proc`    | `hio_posix/proc` | `proc_spawn`, `close_via_proc`                                                     |
| `shm`     | `hio_posix/shm`  | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal`, `hio_slab`, `parking_lot` | `LinuxSignal`, `LinuxSignalState` ແລະ `POSIX_SUPPORTED` ທີ່ຖືກ re-export                    |
| `watch`   | `hio_posix`, `ihash` | `LinuxDirWatch`, `LinuxMountWatch`, `MountInfoEntry`, `parse_mountinfo`, `snapshot_mount_li`, `diff_mount_li`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready`, `drive_dir_watch`, `wait_proc_exit`, `wait_raw_fd` |

ເປົ້າໝາຍທີ່ບໍ່ແມ່ນ Linux ຈະບໍ່ compile ໂມດູນໃດໆ, crate ຍັງສ້າງໄດ້ປົກກະຕິ, ສະດວກຕໍ່ການກວດສອບແບບ slice ທົ່ວ workspace.

## ງາໜາການຈັດໄວ້ files

- `src/lib.rs`: ການຈັດໄວ້ modules ແລະ feature gates
- `src/topo.rs`: affinity mask, ການແຍກ sysfs big.LITTLE ແລະ NUMA, ການຜູກ CPU, `parse_cpu_list` ແບບຜ່ານດຽວທີ່ບໍ່ຈັດສັນ, CPU ປັດຈຸບັນ, `LinuxTopo`, `LinuxClock` ແລະ `mono_now_ns`.
- `src/eventfd.rs`: ການສ້າງ ແລະ drain wake-up counter ທີ່ສ່ວນຫຼັງ Linux ສອງແບບໃຊ້ຮ່ວມ
- `src/volume.rs`: volume block geometry ແລະ case folding detection, ໃຊ້ຮ່ວມລະຫວ່າງ bulk directory scan ແລະ mount snapshot
- `src/ktls.rs`: ຄ່າຄົງທີ່ TLS ຂອງເຄີເນລ, ໂຄງສ້າງກະແຈບັນທຶກ, `probe_kernel_tls`, `install_ktls_stream` ແລະ `install_ktls_key` (feature `ktls`).
- `src/signal.rs`: `sigaction` handler, wake-up descriptor slots, process-level registry ແລະ signal handles (feature `signal`)
- `src/fs_bulk.rs`: `getdents64` bulk scan ແລະ `statx` metadata (feature `fs`)
- `src/proc.rs`: race-free `fork`/`execve` spawning, descriptor whitelist ແລະ signal delivery (feature `proc`)
- `src/shm.rs`: `memfd` sealed shared memory allocation, import ແລະ mapping (feature `shm`)
- `src/watch.rs`: ການຕິດຕາມໄດເຣັກຕອຣີດ້ວຍ `inotify`, ການລໍຖ້າການອອກຂອງໂປຣເຊສດ້ວຍ `pidfd` ແລະ ມາສກ໌ການໂພລລິງຕົວລະບຸດິບ (ຄຸນສົມບັດ `watch`); `drive_dir_watch`, `wait_proc_exit` ແລະ `wait_raw_fd` ລວບລວມຄວາມແຕກຕ່າງຂອງຂະບວນການລໍຖ້າທີ່ຍັງເຫຼືອພຽງແຕ່ໃນສອງແບັກເອັນຂອງ Linux.
- `src/mount.rs`: snapshot ຂອງ `/proc/self/mountinfo`, ການທຽບຄວາມແຕກຕ່າງແບບຮຽງລຳດັບ ແລະ ການເຝົ້າຟັງການ mount ດ້ວຍ `LinuxMountWatch` (feature `watch`).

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

`TlsCryptoInfo` ແລະກະແຈບັນທຶກຝັ່ງສົ່ງ-ຮັບຖືກຈັດວາງຕາມ `linux/tls.h`, `probe_kernel_tls` ແຄຊ້ຜົນການກວດສອບໜຶ່ງຄັ້ງ, `install_ktls_stream` ກວດສອບ handle ແບບ stream ກ່ອນ, ແລ້ວ `install_ktls_key` ຈຶ່ງຕິດຕັ້ງກະແຈເທິງ socket.

### ການຍຸດຖື directory ແລະ process

`LinuxDirWatch::open` ສ້າງ `inotify` watching, `drain_event_li` parse events ຕາມ raw bytes; `open_pidfd` ແລະ `reap_pidfd` wait child process exit, kernel ເກີດ fallback `waitpid`

### ວາງເນື້ອຫາຫຼາຍ

`shm_create` ໃຊ້ `memfd_create` ສ້າງ ແລະ seal ດ້ວຍ `F_SEAL_SHRINK`, `shm_from_raw` ກວດ descriptor validity ກ່ອນ take over

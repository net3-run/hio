# hio_linux_sys

พื้นฐาน system primitive เฉพาะ Linux ของ hio runtime ซึ่ง backend แบบ completion ของ `io_uring` และ backend แบบ readiness ของ `epoll` ใช้ร่วมกัน: การตรวจจับ topology, นาฬิกา monotonic, kernel TLS, การสแกนไดเรกทอรีแบบ batch, การ spawn process, shared memory แบบ anonymous, signal engine และการ monitor file/process ที่อาศัย `inotify` กับ `pidfd`。

backend Linux ทั้งสองฝั่งมีกลไก completion ต่างกัน แต่ syscall ฐานเกือบจะเหมือนกัน การรวบรวม primitive เหล่านี้ไว้จุดเดียวทำให้ backend เหลือแค่ event loop กับการ bind contract ส่วนความแตกต่างระหว่าง kernel ให้ `cfg` และ feature gate เป็นผู้แสดง。

## ลักษณะหลัก

- อ่าน topology ครั้งเดียว: `probe_cpu_li` อ่านแค่ affinity mask กับ sysfs attribute ที่ kernel รายงาน ทำให้ข้อจำกัดของ container cpuset และ `taskset` มีผลโดยอัตโนมัติ; กลุ่ม big.LITTLE, NUMA node และ SMT sibling ถูก parse ครบ, `LinuxTopo` กับ `LinuxClock` implement `Topology` กับ `Clock` โดยตรง。
- แยก CPU pinning กับ clock: `pin_current` ตั้ง affinity mask กับ memory policy, `confine_current` จำกัด thread ไว้กับกลุ่ม CPU โดยยังรักษาความยืดหยุ่นในการ schedule, `pin_verify` ตรวจว่า thread ปัจจุบัน绑อยู่เฉพาะ CPU เป้าหมายหรือไม่, `mono_now_ns` อ่าน `CLOCK_MONOTONIC` เป็นนาโนวินาที。
- kernel TLS map ตรงกับ kernel ABI: `TlsCryptoInfo` กับ struct record key ทั้งสาม layout ตาม `linux/tls.h` ทีละ byte ขนาด alignment และ offset ตรวจด้วย compile-time assert, key bytes ถูกล้างด้วย volatile write ตอน destruct。`probe_kernel_tls` cache ผล probe ครั้งเดียวต่อ process; หลังติดตั้ง key สำเร็จจะพยายามเปิด `TLS_TX_ZEROCOPY_RO`（5.19+）กับ `TLS_RX_EXPECT_NO_PAD`（6.0+）kernel เก่า reject ก็ไม่กระทบการติดตั้ง。
- signal engine ระดับ process: handler ของ `sigaction` แค่เพิ่ม generation counter แบบ lock-free แล้วเขียนลง wake descriptor ที่ลงทะเบียนแล้ว; `LinuxSignalState` latch การส่งตาม generation ลง pending bits การติดตั้ง `0 -> 1` กับการ restore `1 -> 0` ใช้ process disposal ชุดเดียวกัน
- สแกนไดเรกทอรี一趟เดียว: `read_dir_bulk` loop `getdents64` บน directory descriptor เดียว แต่ละ entry เติม metadata ด้วย `statx` บน descriptor เดียวกัน, kernel เก่า fallback เป็น `fstatat`; `volume_info` ตรวจพื้นที่กับ case-folding ด้วย `statfs` และ `FS_IOC_GETFLAGS`
- spawn process โดยไม่เกิด race: path search, env merge, arg encoding, inherited descriptor validation และการต่อ stdio ทำเสร็จก่อน `fork` ทั้งหมด; กระบวนการลูกใช้แค่ syscall ที่ async-signal-safe, ถ้า `execve` ล้มเหลวจะส่งกลับผ่าน error pipe แบบ close-on-exec แล้ว reap กระบวนการลูก
- shared memory แบบ anonymous ที่ seal: `shm_create` จัดสรรด้วย `memfd_create` แล้ว seal ด้วย `F_SEAL_SHRINK` เพื่อหลีกเลี่ยงชื่อซ้ำใน `/dev/shm` กับเศษเหลือหลัง crash; `shm_from_raw` ตรวจ validity ของ descriptor ก่อนรับ ownership
- monitor ด้วย descriptor เดียว: `LinuxDirWatch` ถือแค่ inotify descriptor แบบ non-blocking ตัวเดียวพร้อม kernel watch ID ตัวเดียว, event name parse จาก raw bytes; `open_pidfd` กับ `reap_pidfd` รอ child terminate ผ่าน `pidfd`, kernel เก่า fallback เป็น `waitpid`

## Feature Gate

| ชื่อ feature | เปิดพร้อม         | ความสามารถใหม่                                                                                       |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Feature ว่างเริ่มต้น | ไม่มี              | `LinuxSysError`, module `topo`（topology, CPU pinning, นาฬิกา monotonic）                                            |
| `fs`      | `hio_posix/fs`   | `read_dir_bulk`, `volume_info`                                                                  |
| `ktls`    | ไม่มี               | Feature ว่าง; `SOL_TLS`, `TCP_ULP`, ค่าคงที่ `TLS_*`, struct record key และ `install_ktls_key` compile เสมอบน Linux |
| `proc`    | ไม่มี               | `proc_spawn`, `proc_kill`                                                                       |
| `shm`     | ไม่มี               | `LinuxShm`, `shm_create`, `unsafe shm_from_raw`                                                 |
| `signal`  | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState` และ `POSIX_SUPPORTED` ที่ re-export                                |
| `watch`   | ไม่มี               | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Target ที่ไม่ใช่ Linux จะ compile แค่ error module กับ `LinuxSysError` ส่วน module อื่นถูก `cfg` exclude ทั้งหมด crate ยัง build ปกติ ทำให้ง่ายต่อการ slice check ทั้ง workspace

## โครงสร้างไฟล์

- `src/lib.rs`: การจัด module และ feature gate
- `src/error.rs`: `LinuxSysError` และการแปลงเป็น `IoError`
- `src/topo.rs`: affinity mask, การ parse sysfs big.LITTLE กับ NUMA, CPU pinning, `parse_cpu_list`, CPU ปัจจุบัน, `LinuxTopo`, `LinuxClock` และ `mono_now_ns`
- `src/eventfd.rs`: การสร้างและ drain wake counter ที่ backend Linux ทั้งสองใช้ร่วมกัน
- `src/volume.rs`: block geometry ของ volume และการ probe case-folding ใช้ร่วมกันระหว่าง batch directory scan กับ mount snapshot
- `src/ktls.rs`: ค่าคงที่ kernel TLS, struct record key, `probe_kernel_tls` และ `install_ktls_key`（compile เสมอบน Linux, feature `ktls` ว่าง以保持 dependency graph orthogonality）
- `src/signal.rs`: `sigaction` handler, wake descriptor slot, registry ระดับ process และ signal handle（feature `signal`）
- `src/fs_bulk.rs`: batch scan ด้วย `getdents64` และ metadata แบบ `statx`（feature `fs`）
- `src/proc.rs`: spawn `fork`/`execve` แบบ race-free, descriptor whitelist และ signal delivery（feature `proc`）
- `src/shm.rs`: การจัดสรร, import และ mapping shared memory แบบ `memfd` ที่ seal（feature `shm`）
- `src/watch.rs`: การเฝ้าดูไดเรกทอรีด้วย `inotify`, การรอให้โปรเซสสิ้นสุดด้วย `pidfd` และมาสก์การ poll ของ raw descriptor (ฟีเจอร์ `watch`); `drive_dir_watch`, `wait_proc_exit` และ `wait_raw_fd` รวบรวมความแตกต่างของโฟลว์การรอที่ยังเหลืออยู่เพียงอย่างเดียวระหว่างแบ็กเอนด์ Linux ทั้งสอง
- `src/mount.rs`: snapshot `/proc/self/mountinfo`, sorted diff และ mount watch（feature `watch`）

## การใช้งานและ interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // คืนค่าเฉพาะ logical core ที่ kernel affinity mask อนุญาต; container cpuset กับ taskset มีผลโดยธรรมชาติ
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Bind thread ปัจจุบัน แล้วอ่านกลับเพื่อ verify
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // นาฬิกา monotonic ระดับนาโนวินาที, origin เป็นค่าใดก็ได้, เปรียบเทียบได้เฉพาะกับอ่านจากนาฬิกาเดียวกัน
  let _now = mono_now_ns();
  Ok(())
}
```

### Topology และ Clock

`probe_cpu_li` คืนค่า logical core ที่อนุญาต; `LinuxTopo` กับ `LinuxClock` implement `Topology` กับ `Clock` ตามลำดับ。`pin_current` bind thread, `confine_current` จำกัด thread ไว้กับกลุ่ม core โดยยังรักษาความยืดหยุ่นในการ schedule, `pin_verify` อ่านกลับเพื่อ verify

### Kernel TLS

`TlsCryptoInfo` กับ record key TX/RX layout ตาม `linux/tls.h`, `probe_kernel_tls` cache ผล probe ครั้งเดียว, `install_ktls_key` ติดตั้ง key บน socket

### การ monitor ไดเรกทอรีและ process

`LinuxDirWatch::open` สร้าง inotify watch, `drain_event_li` parse event จาก raw bytes; `open_pidfd` กับ `reap_pidfd` รอ child terminate, kernel เก่า fallback เป็น `waitpid`

### Shared Memory

`shm_create` จัดสรรด้วย `memfd_create` แล้ว seal ด้วย `F_SEAL_SHRINK`, `shm_from_raw` ตรวจ validity ของ descriptor ก่อนรับ

# hio_bare

แบ็กเอนด์ระดับ bare-metal และ unikernel ของ hio โดยใช้ `BarePlatHook` ซึ่งกำหนดจากโค้ดระดับบอร์ดมาแทนที่การเรียกฟังก์ชันของระบบปฏิบัติการ: นาฬิกาโมโนโทนิก `sevl`/`wfe` สำหรับพักสั้น `wfi` สำหรับหลับยาว และ interrupt ระหว่างแกน รวมถึงวงแหวนคอมพลีชันสองวงสำหรับอุปกรณ์บล็อคและการ์ดเครือข่าย ความสามารถด้านโดเมนอย่างการแจงนับโวลุ่ม การเฝ้าระวังการเมาท์ หน่วยความจำร่วม การแยกส่วนงาน คอนโซล และสัญญาณ ถูกเชื่อมต่อผ่านฮุคโดเมนแบบปลั๊กกิ้งได้ โดยไม่ต้องยัดอุปกรณ์ทั้งหมดเข้าอินเทอร์เฟซเดียวกัน

ไดรเวอร์พึ่งพาเฉพาะ `core` และ `alloc` เท่านั้น สามารถคอมไพล์ได้ทันทีบน `target_os = "none"` การ submit ยังคงควบคุมโดย event loop thread: runtime ดึง descriptor ออกจาก submit queue แล้วสั่ง hardware เมื่ออุปกรณ์เสร็จ จะเติม `BareDoneItem` กลับลง completion ring ของ hook hook ทำเฉพาะงานฝั่ง interrupt ที่ไม่มีการ allocate และไม่ถือ blocking lock Domain hook ทำงานแบบ synchronous บน owner core อาจถือบอร์ดเลเวล lock เป็นระยะสั้น แต่ห้าม block หรือ sleep

## ลักษณะสำคัญ

- Submit ring สองวงและ completion ring สองวง: คำขอบล็อกและเครือข่ายเข้าคิวแยกกัน โค้ดระดับบอร์ดดึง descriptor ตาม queue ฝั่ง interrupt เติมการสำเร็จตาม slot key
- Slot table เติบโตตามความต้องการ: เมื่อเริ่มทำงาน ไดรเวอร์ไม่จอง slot ล่วงหน้า ความจุขยายเป็นหน้า (page) ตามการเขียนครั้งแรกจนถึงเพดาน `sq_cap` ที่อยู่ของ slot คงที่ตลอดวงจรชีวิตของ descriptor
- Generation token กันการ reuse: เมื่อ slot ถูกปล่อย จะเพิ่ม generation เลข เมื่อ task ถูกยกเลิก การสำเร็จที่ล่าช้าเนื่องจาก generation ไม่ตรงกันจะถูกนับเป็น stale completion จะไม่ไปชนกับ slot ที่ถูก reuse
- การปลุกที่ไม่สูญหาย: หมายเลขการปลุกและจำนวนการเสร็จสิ้นถูกอัดรวมใน `AtomicU64` ใช้ CAS ครั้งเดียวเพื่ออ้างสิทธิ์การแจ้งเตือนและเลื่อนรุ่น; ตรวจสอบใน critical section เดียวกันก่อนนอน การรอสั้นใช้ `sevl`/`wfe` ส่วนการรอยาวใช้ `wfi` พร้อมอินเทอร์รัปต์ระหว่างคอร์。
- Feature แยกอิสระ: `fs`, `net`, `watch`, `shm`, `proc`, `tty`, `signal` แยกจากกันทั้งหมด ปิดเป็นค่าเริ่มต้น สามารถคอมไบล์เป็นชุดผสมใดก็ได้ลง `aarch64-unknown-none` และ `x86_64-unknown-none`
- ฮุคโดเมนแบบถอดเปลี่ยนได้: `BareBlkVolumeHook`, `BareShmHook`, `BareProcHook`, `BareConsoleHook`, `BareSignalHook` ติดตั้งผ่าน `BareDriver::set_*_hook` เมื่อไม่มีการติดตั้งฮุค ความสามารถที่เกี่ยวข้องจะคืนค่า `Unsupported` และ `cap()` จะปิดความสามารถนั้นตามไปด้วย.
- ตรวจสอบ ownership ของ handle: Handle ของ mount watch และ signal watch ระบุ owner อยู่ ถ้าส่งไปใช้กับไดรเวอร์อื่นจะคืน `InvalidInput` ป้องกันการไปยุ่งกับ slot ที่ไม่เกี่ยวข้อง
- ไม่พึ่งพาไลบรารีมาตรฐาน: ข้อผิดพลาดภายในไดรเวอร์ใช้การเขียน `Display` ด้วยมือแล้วแปลงเป็น `hio_trait::IoError` โดยรักษาโค้ดสถานะดั้งเดิมของอุปกรณ์ไว้; ฮุคโดเมนคืนค่า `IoResult` โดยตรง และอินเทอร์เฟซสาธารณะไม่เปิดเผย enum ข้อผิดพลาดภายใน

## การควบคุมฟีเจอร์

| ชื่อฟีเจอร์   | เปิดตามด้วย     | ความสามารถที่เพิ่ม                                                                 |
| -------- | ------------ | ------------------------------------------------------------------------ |
| ค่าเริ่มต้นว่าง   | ไม่มี           | `BareDriver`、`BarePlatform`、`BareQueue`、`BareSubmitItem`、`BareDoneItem`、`BarePlatHook`、`BareNullHook`、`BareTopo`、`BareWake`、`slot_leak_cnt` |
| `net`    | `hio_slab`   | `NetDriver`、`BareSock`、`BareUnboundSock`、`BareBufPool`                  |
| `fs`     | `hio_slab`   | `FsDriver`、`BareFile`、`FsBulkDirDriver` และ `BareBlkVolumeHook`          |
| `watch`  | `hio_slab`   | `WatchDriver`、`MountWatchDriver`、`BareDirWatch`、`BareMountWatch`、`BareRawHandle` |
| `shm`    | ไม่มี           | `ShmDriver`、`BareShmRegion`、`BareShmHook` และค่าคงที่การจัดแนว                    |
| `proc`   | ไม่มี           | `ProcSpawnDriver`、`BareProcHook`                                         |
| `tty`    | `hio_slab`   | `TtyDriver`、`BareRawGuard`、`BareTtyEvent`                               |
| `signal` | `hio_slab`   | `SignalDriver`、`BareSignal`、`BareSignalHook`                            |

`hio_slab` ถูกนำเข้าเฉพาะในสไลซ์ที่ต้องการตารางสล็อตที่เรียกคืนได้; `shm` และ `proc` อาศัยฮุกเฉพาะโดเมนทั้งหมด และไม่ดึง dependency นี้เข้ามา。

## โครงสร้างไฟล์

| ไฟล์                     | เนื้อหา                                                             |
| ------------------------ | -------------------------------------------------------------------- |
| `src/lib.rs`             | module export และ interface สาธารณะ                               |
| `src/hook.rs`            | `BarePlatHook`, `BareDoneItem` และ `BareNullHook` ที่ portable        |
| `src/driver/`            | `BareDriver`、`BarePlatform`、`BareTopo`、`BareWake`、คิวดีสคริปเตอร์และตารางสล็อตที่ขยายตามความต้องการ。 |
| `src/future.rs`          | Task ออปเรชันที่รอการสำเร็จ: state, ผลแบบความยาวคงที่, read buffer และ write buffer |
| `src/error.rs`           | การจัดหมวด internal error และการ decode completion status          |
| `src/event_queue.rs`     | Event queue ที่ mount, directory และ console ใช้ร่วมกัน              |
| `src/op.rs`              | Opcode ของ descriptor, option bits และ completion flag bits         |
| `src/fs.rs`              | implementation ของ `FsDriver` และ `BareFile`                        |
| `src/fs_bulk.rs`         | implementation ของ `FsBulkDirDriver`: bulk directory และ volume info |
| `src/net.rs`             | implementation ของ `NetDriver`, `BareSock`, `BareUnboundSock` และ `BareBufPool` |
| `src/watch.rs`           | implementation ของ `WatchDriver`, `BareDirWatch` และ directory event queue |
| `src/mount.rs`           | implementation ของ `MountWatchDriver`, `BareMountWatch` และ hot-plug event queue |
| `src/shm.rs`             | implementation ของ `ShmDriver` และ `BareShmRegion`                  |
| `src/proc.rs`            | implementation ของ `ProcSpawnDriver` และการ query exit status       |
| `src/tty.rs`             | implementation ของ `TtyDriver`, `BareRawGuard` และ console event queue |
| `src/signal.rs`          | implementation ของ `SignalDriver`, `BareSignal` และ signal bitmap delivery |
| `tests/bare_sim.rs`      | Simulation แบบ deterministic: completion injection, inter-core interrupt, timeout และ cancellation |
| `tests/bare_ext_sim.rs`  | Simulation ของ domain hook: volume enumeration, mount, shared page, task, console และ signal |

## การใช้งานและ interface

โค้ดระดับบอร์ด implement hook ก่อน แล้วจึงส่ง driver ไปให้ event loop thread:

```rust
use core::hint::spin_loop;

use hio_bare::{BareDoneItem, BareDriver, BarePlatHook, BareSubmitItem};
use hio_trait::{CoreId, DriverCfg, IoDriver};

// โครงของบอร์ด hook: แต่ละ method อ่านหรือสั่ง hardware ที่สอดคล้อง
struct BoardHook;

impl BarePlatHook for BoardHook {
  fn now_ns(&self) -> u64 {
    0 // อ่าน timer ระดับบอร์ด
  }

  fn short_wait_sevl_wfe(&self) {
    spin_loop() // sevl; wfe
  }

  fn short_wake_sev(&self) {
    // กระตุ้น sev
  }

  fn long_sleep_wfi(&self, _core: CoreId, _until_ns: Option<u64>) {
    spin_loop() // ตรวจสอบ wake-up token ใหม่ แล้ว wfi หรือ hlt
  }

  fn ipi_wake(&self, _core: CoreId) {
    // กระตุ้น inter-core interrupt
  }

  fn reap_blk_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // ย้าย blk completion ที่ค้างไป out_li
  }

  fn reap_net_done_li(&self, _out_li: &mut [BareDoneItem]) -> usize {
    0 // ย้าย network completion ที่ค้างไป out_li
  }
}

fn start() -> hio_trait::IoResult<()> {
  let (driver, _wake) = BareDriver::new_on(&DriverCfg::new(), BoardHook, CoreId(0))?;
  let mut item_li = [BareSubmitItem::EMPTY; 32];

  // Event loop thread ระบาย descriptor ที่ staged ก่อน แล้วใช้สั่ง device จากนั้นรอ completion หรือ cross-core wake
  let _ = driver.flush_submit()?;
  let n = driver.drain_blk_submit_li(&mut item_li);
  if n > 0 {
    // ใช้ item_li[..n] สั่ง blk device
  }
  let _ = driver.submit_wait(Some(core::time::Duration::ZERO))?;
  Ok(())
}
```

`BareDriver::with_shared_hook` รับ `Arc<dyn BarePlatHook>` โค้ดระดับบอร์ดสามารถเก็บ handle ของ hook เดียวกันไว้สำหรับ interrupt injection ขณะ event loop thread ยังถือ `Rc<BareDriver>` อยู่

### ไดรเวอร์

- `new` / `new_on`: สร้าง driver และ wake handle ตาม `DriverCfg` จำนวน logical processor ค่าเริ่มต้นเป็นศูนย์
- `with_shared_hook`: สร้าง driver ด้วย shared hook เพื่อให้ง่ายต่อการเก็บ entry point ของ interrupt ฝั่งบอร์ด
- `now_ns`: อ่านนาฬิกา monotonous ระดับบอร์ด ตอบโจทย์ `Clock` พร้อมกัน
- `flush_submit`: ย้าย descriptor ที่ staged ไป submit queue ที่พร้อมรับ; เมื่อ `submit_all` เป็น false จะย้ายไม่เกิน 32 รายการต่อครั้ง
- `drain_blk_submit_li` / `drain_net_submit_li`: ดึง descriptor ออกตามประเภทอุปกรณ์ คืนจำนวนรายการที่เขียน
- `submit_wait`: submit ก่อน แล้ว drain completion ring ทั้งสองวง; เมื่อไม่มี completion จะเข้า short wait หรือ `wfi` ตาม timeout หากถูก inter-core interrupt กระตุ้นจะคืนศูนย์
- `live_slot_cnt` / `stale_cnt` / `orphan_cnt` / `stage_cnt` / `submit_cnt`: จำนวนสล็อตที่อยู่ระหว่างดำเนินการ、การเสร็จสิ้นที่ล้าสมัย、ออร์แฟนที่ถูกปล่อยโดยการเสร็จสิ้นหลังการยกเลิก、ดีสคริปเตอร์ที่พักไว้ และดีสคริปเตอร์ที่รอการดึง。
- `local_wake`: คืน `BareWake` ที่ชี้มาที่ event loop นี้
- `BareQueue` แยกคิวการส่งสำหรับอุปกรณ์บล็อกและเครือข่าย; `slot_leak_cnt` รายงานสล็อตที่ยังไม่ถูกคืนเมื่อ driver ถูกทำลาย เพื่อให้การทดสอบระดับบอร์ดตรวจสอบการรั่วไหล。

### แพลตฟอร์มและโทโพโลยี

- `BarePlatform<H>` implement `Platform`: `probe_topo` คืน single-core `BareTopo`, `new_driver` สร้าง hook ด้วย `H::default()`; บอร์ดที่ต้องการ runtime parameter ใช้ `BareDriver::new_on` โดยตรง
- `BareTopo::new` (และ `Default`) สร้างโทโพโลยีสมรรถนะแบบเอกพันธ์แกนเดียว, `with_cpu_li` รับตารางโปรเซสเซอร์ที่มากับบอร์ด; `pin_current` บันทึกแกนปัจจุบัน, `pin_verify` ตรวจสอบบันทึก。
- `BareWake` implement `RemoteWake`: `wake` เพิ่ม wake token แล้วกระตุ้น inter-core interrupt, `wake_from_core` ใช้ `sev` แทนเมื่อ core ที่มาจากคือ owner core

### ระบบไฟล์

เมื่อเปิด feature `fs` จะ implement `FsDriver` ประเภท handle คือ `BareFile` และ `Cap::direct_io` เป็นจริง

- open, read, write, sync, truncate, preallocate, access hint และ close ทั้งหมดใช้ blk submit queue buffer และ path task ถือไว้จนกว่าจะเสร็จ
- `file_stat` และ `fs_stat` คัดลอก `FileStat` ที่อุปกรณ์เขียนกลับออกจาก slot result buffer; result buffer คงที่ 128 bytes
- `fs_mkdir`, `fs_mkdir_all`, `fs_unlink`, `fs_rmdir`, `fs_rename` และ `fs_sync_dir` เติมกลับเพียง status
- `fs_read_dir` คืน `Unsupported`: directory record มีชื่อไฟล์ความยาวแปรผัน descriptor ABI ความยาวคงที่แสดงไม่ได้ บอร์ดต้องกำหนด record format ของตนเอง

### เครือข่าย

เมื่อเปิด feature `net` จะ implement `NetDriver`

- `sock_open` จัดสรร socket number แล้วส่ง control descriptor เข้า network submit queue option bits ดูที่ module `op`; `sock_adopt` แปลง handle ที่ยังไม่ได้ bind เป็น `BareSock` ที่ event loop ถืออยู่
- `buf_pool_new` คืน `BareBufPool` บันทึกจำนวน chunk และจำนวน bytes ต่อ chunk; เมื่อจำนวน chunk หรือ bytes ต่อ chunk เป็นศูนย์จะปฏิเสธ `ManagedBuf` คือ `Vec<u8>`
- `sock_close` ใช้ network completion ring เมื่อเสร็จคืน handle กลับ

### การติดตาม

เมื่อเปิด feature `watch` จะ implement `WatchDriver`

- `dir_watch_open` บันทึก path และ filter bits ปฏิเสธ filter ว่าง; เมื่อ event loop thread ได้รับ directory change บอร์ดเรียก `inject_dir_event` driver latch เหตุการณ์และ wake task ที่เกี่ยวข้อง
- เมื่อ watch handle ถูก drop จะล้างเหตุการณ์และ waiter ของตัวเอง แม้ไม่ได้เรียก `dir_watch_close` แสดงออกก็ไม่งอกค้าง
- `dir_watch_next` ดึงเหตุการณ์ทั้งหมดของ watch นั้นออกในครั้งเดียว; เมื่อ task ถูกยกเลิก จะล้างเฉพาะ waiter ไม่งอกเหตุการณ์ค้าง
- `dir_watch_close` เป็น idempotent เหตุการณ์หลังปิดถูกทิ้ง การรอต่อจากนั้นคืน `Closed`
- `proc_wait_exit` และ `raw_fd_wait` ใช้ completion ring ของเครือข่าย โดยถอดรหัสสถานะการออกและแฟล็กพร้อมใช้งานตามลำดับ; handle สำหรับเฝ้าดู descriptor ดิบคือ `BareRawHandle` หากเปิดใช้ `proc` พร้อมกับติดตั้ง hook, `proc_wait_exit` จะถาม `BareProcHook::wait_exit` ก่อน และเมื่อ hook คืนค่า `Unsupported` จะถอยกลับไปใช้ completion ring。

### Domain Hook

hook เฉพาะโดเมนทั้งหมดถูกเก็บไว้ใน driver ในรูป `&'static dyn` และติดตั้งด้วย `set_*_hook` hook ที่ยังไม่ถูกติดตั้งทำให้การเรียกที่เกี่ยวข้องคืนค่า `Unsupported` โดย `IoDriver::cap()` จะล้างบิตที่เกี่ยวข้อง; ค่าคงที่ `CAP` ยังสะท้อนฟีเจอร์ตอนคอมไพล์ `BareNullHook` เป็น implementation ว่างทั้งหมดของ hook แพลตฟอร์ม สำหรับการทดสอบและการบูตระดับบอร์ดที่ยังไม่ต่อฮาร์ดแวร์。

- `BareBlkVolumeHook` (`fs`/`watch`): `read_dir_bulk` และ `volume_info` รองรับ `FsBulkDirDriver`; `mount_list` ให้ snapshot เริ่มต้นสำหรับการติดตาม mount; directory record ถูกผลิตจาก read-only volume layer ระดับบอร์ดโดยตรง ไม่ผ่าน block descriptor
- `MountWatchDriver`（`watch`）：`mount_watch_open` เมื่อเปิดครั้งแรกจะใช้ hook เพื่อ seed snapshot; บอร์ดใช้ `inject_mount_event` รายงานการ hot-plug, driver จะอัปเดต snapshot และปลุกงานที่รออยู่ เมื่อ backlog ของ listener รายใดเกิน 8 รายการ จะยุบเป็น `Overflow` รายการเดียว ผู้เรียกใช้ควรอ่าน `mount_list` ใหม่ handle ระบุ owner อยู่ หากส่งต่อให้ driver อื่นจะคืนค่า `InvalidInput`
- `BareShmHook` (`shm`): `shm_alloc` คืนฐานที่แมปโดยตรงและ handle ทางกายภาพจากพูลหน้าทางกายภาพที่สงวนไว้; driver ตรวจสอบการจัดแนวและความยาว, `BareShmRegion` คืนโควตาผ่าน `shm_free` เมื่อถูกทำลาย ค่าเริ่มต้นการจัดแนว 4 KiB (`BARE_SHM_ALIGN`), `shm_create_aligned` รองรับถึง 16 KiB (`BARE_SHM_ALIGN_MAX`); `shm_from_raw` รับช่วงพื้นที่ที่ถูกโอนมาแล้วผ่าน `shm_adopt` โดยค่าเริ่มต้นคืน `Unsupported`。
- `BareProcHook` (`proc`): `spawn` คืน pid พร้อม pipe handle ของ std streams, `signal` ส่ง `ProcSignal`, `wait_exit` รายงาน `ProcExitStatus`; `proc_wait_status` เปิด query exit status
- `BareConsoleHook` (`tty`): `info` คืน `TtyInfo`, `set_raw` คืนสถานะ raw ก่อนการสลับ; `BareRawGuard` จะคืนสถานะนั้นอย่างแม่นยำเมื่อถูกทำลาย และซ้อนกันได้อย่างปลอดภัย บอร์ดใช้ `inject_tty_event` เพื่อรายงานการกดปุ่ม、ปุ่มยกเลิก หรือการเปลี่ยนขนาดหน้าต่าง, `tty_next_event` ปลุกงานที่รออยู่; ขีดจำกัดต่อเหตุการณ์คือ `BARE_TTY_EVENT_MAX`, ชนิดเหตุการณ์คือ `BareTtyEvent` / `BareTtyEventKind`。
- `BareSignalHook` (`signal`): ISR ทำเพียง set atomic bitmap, `take_pending` drain บน loop core; driver latch แต่ละสัญญาณลง watch ที่ request ไว้แล้ว wake task สัญญาณซ้ำจะถูก merge; `inject_signal`/`inject_signal_set` ให้ event loop thread ส่งตรง; watch handle ตรวจสอบ owner เช่นกัน handle จากภายนอกคืน `InvalidInput`

## Descriptor ABI

`BareSubmitItem` เป็น descriptor 12 field แบบ `#[repr(C)]` (รวม explicit pad field `_pad`) `slot_key` เป็นศูนย์หมายถึงทำ control-only ไม่ reclaim completion; module `op` ให้ opcode เสถียร:

- file op 1 ถึง 16, network op 32 และ 33, watch op 48 และ 49
- `flag` รองรับ open options, sync level, access hint หรือ readiness direction; `handle` คือ handle ของไฟล์, socket, watch หรือ proc; `off` กับ `arg0`, `arg1` รองรับ offset และ scalar เพิ่ม; `addr` กับ `len` ระบุ input, `out_addr` กับ `out_len` ระบุ output ความยาวคงที่

`BareDoneItem` เป็น record 16 bytes แบบ `#[repr(C)]`: `slot_key` ชี้กลับ slot, `res` คือจำนวน bytes, handle หรือ status ติดลบ, `flag` คือ readiness หรือ exit flag; status ติดลบ map ไป `IoError` รักษาค่า code ดิบไว้


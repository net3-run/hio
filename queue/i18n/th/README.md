# hio_queue

คิวแบบ lock-free สำหรับรันไทม์ของ hio และคอมโพเนนต์ shared memory ข้ามโปรเซส โดยมี ring แบบจำกัดขนาด การส่งมอบที่มีความจุ 1 คิวแบบแบ่งส่วนที่ไม่จำกัดขนาด ลิงก์ลิสต์แบบ intrusive ตลอดจน ring และ slab แบบแบ่งหน้าบนการแมป shared memory ส่วนฝั่งการปลุกมีแฟล็กสามสถานะ backoff ที่รับรู้โทโพโลยี การรอตามแอดเดรสภายในโปรเซส และไดรเวอร์ futex กับ wait-on-address สำหรับการทำงานข้ามโปรเซส

คิวใช้เฉพาะ atomic operation และ system call ของแพลตฟอร์ม โดยไม่ถือ global lock ring คิวแบบสล็อตเดียว และคิวแบบแบ่งส่วนภายในโปรเซสล้วนรวมเข้าสู่อินเทอร์เฟซ `RawQueue` ทำให้ selector และตรรกะการรอไม่จำเป็นต้องแยกชนิดคิวที่เฉพาะเจาะจง

## การประเมินประสิทธิภาพ

${ ./bench.md }

## คุณสมบัติหลัก

- การแยก cache line: `CachePad` จัดแนวตาม cache line ของสถาปัตยกรรมเป้าหมาย (128 ไบต์สำหรับ x86_64, aarch64, arm64ec และ powerpc64) โดย cursor ของผู้ผลิตและผู้บริโภคอยู่คนละ cache line เพื่อหลีกเลี่ยง false sharing
- ring แบบจำกัดขนาด: อาร์เรย์สล็อตของ `SpscRing`, `MpscRing` และ `MpmcRing` จัดวางตามความจุเชิงตรรกะ โดย ticket จะข้ามตำแหน่งท้ายที่ไม่ได้ใช้ในแต่ละรอบ และผู้ผลิตไม่อ่าน cursor ของผู้บริโภคใน fast path `SpscRing` และ `LazySpscRing` รองรับการ push และ pop เป็นชุด ส่วน `MpscRing` รองรับการ pop เป็นชุด โดย `LazySpscRing` จะไม่จัดสรรหน่วยความจำสำหรับสล็อตก่อนการเขียนครั้งแรก
- การส่งมอบแบบสล็อตเดียว: `OneSpsc` ใช้สล็อตเดียวกับคำสถานะแบบ atomic ส่วน `OneMpsc` และ `OneMpmc` ใช้สองสล็อตกับ ticket โดยมีความจุเชิงตรรกะคงที่ที่ 1 จัดเก็บข้อมูลแบบ inline และไม่จัดสรรหน่วยความจำฮีป
- คิวแบบแบ่งส่วน: `SpscSeg`, `MpscSeg` และ `MpmcSeg` มีความจุไม่จำกัด บล็อกของ SPSC และ MPSC มี 128 สล็อต ส่วนบล็อกของ MPMC มี 63 สล็อต บล็อกที่อ่านหมดแล้วจะเข้าสู่พูลบล็อกสำรอง ทำให้ในสถานะคงตัวไม่ต้องเรียก allocator ซ้ำ ๆ แต่ละสล็อตของ MPMC มีสถานะ `WRITE`, `READ` และ `DESTROY` โดยผู้อ่านคนสุดท้ายจะคืนบล็อกทั้งบล็อก ผู้ผลิตใช้ CAS เพื่อยึด ticket ผู้ผลิตที่ได้สล็อตสุดท้ายที่ใช้ได้จะติดตั้งบล็อกถัดไปก่อนเขียนค่า และผู้บริโภคจะนำเฉพาะสล็อตที่เผยแพร่แล้วออก ผู้ผลิตที่ทำงานช้าจึงไม่ข้ามบล็อกที่ถูกคืนไปแล้วขณะค้นหาบล็อก สำหรับ MPMC แบบไม่จำกัดขนาดยังมี `MpmcShardSeg` ที่แยกเลนตามเธรดผู้ผลิต โดยมีเลน `MpmcSeg` อิสระ 16 เลน แต่ละเลนคงโปรโตคอลการคืนบล็อกไว้ครบถ้วน ผู้ผลิตและผู้บริโภคจึงไม่ต้องแย่งชิง cache line ของ ticket เส้นเดียวกันอีกต่อไป และผู้บริโภคจะสแกนเฉพาะเลนที่เคยใช้ตามบิตแมป `used` เลนแบบ sharded จะติดตั้งเมื่อจำเป็น แต่ละเลนแคชบล็อกสำรองเพียง 1 / 2 บล็อก ช่องว่างของ `MpscShardSeg` / `MpmcShardSeg` ใช้ประมาณ 1.2 KB / 0.9 KB (เพย์โหลด `u64`) ส่วน `SegFifo` แบบเลนเดียวใช้ประมาณ 2.0 KB / 1.4 KB เลนที่ไม่ได้ใช้จะไม่จัดสรรบล็อกข้อความ ส่วนเลนที่ใช้งานแต่ละเลนจะจัดสรรโครงเลนและบล็อกแรกเมื่อส่งครั้งแรกเท่านั้น (สำหรับ `u64` โครงเลนมี 512 ไบต์ และบล็อกมี 2072 / 1024 ไบต์)
- MPSC แบบ intrusive: `IntrusiveMpsc` ฝัง `MpscNode` ไว้ในออบเจ็กต์ทางธุรกิจ การ enqueue ใช้ `swap` เพียงครั้งเดียว การ dequeue คืนค่า `PopRes::Item`, `PopRes::Empty` หรือ `PopRes::Busy` ส่วน `drain_batch` ประมวลผลโหนดเป็นชุด
- แฟล็กการปลุก: `AwakeFlag` ดูแลสามสถานะ ได้แก่ `IDLE`, `NOTIFIED` และ `AWAKE` `mark_notified` จะคืนค่าทันทีเมื่อเป้าหมายตื่นอยู่แล้ว หากพบว่าการปลุกของผู้อื่นยังอยู่ระหว่างดำเนินการ จะรอให้การยึดสิทธิ์เสร็จสิ้นก่อน หากการยึดสิทธิ์ถูกเพิกถอน จะยึดสิทธิ์ใหม่และเรียก system call ส่วน `reset_to_idle` จะคืนค่าการปลุกที่แข่งขันกับการเข้าสู่โหมดสลีป เพื่อป้องกัน lost wakeup
- เกตสลีปแบบรวมศูนย์: `SleepGate` รวมสถานะควบคุมเกต การเติม cache line และการจับคู่ `light_barrier` / `heavy_barrier` ไว้ในที่เดียว เพื่อให้ selector, แกนรันไทม์ และ UI loop ใช้ร่วมกัน สถานะได้แก่ `IDLE`, `ARMED`, `PENDING` และ `SIGNALED` หลังยึดสิทธิ์จะอยู่ที่ `PENDING` ก่อน จะตั้งเป็น `SIGNALED` เมื่อปลุกสำเร็จเท่านั้น และหากล้มเหลวจะกลับไปที่ `ARMED` ดังนั้น ฝั่งที่เห็นการยึดสิทธิ์ซึ่งยังอยู่ระหว่างดำเนินการจะรอให้เสร็จสิ้น แทนที่จะถือว่าการปลุกที่ยังไม่ส่งถึงเป็นการแจ้งเตือนแล้ว `AwakeFlag` จะเพิกถอนบิต `NOTIFIED` เมื่อการปลุกล้มเหลว การลองใหม่จึงไม่ถูกขัดขวางด้วยเครื่องหมายจากครั้งก่อนของตนเอง
- การส่งมอบแบบครั้งเดียว: `oneshot` ใช้ `fetch_or` เพียงครั้งเดียวเพื่อเผยแพร่ค่าและการปลุก ฝั่งรับสามารถอ่านเพียงครั้งเดียวเพื่อนำค่าออกไป โดยรองรับการบล็อก การทำงานแบบ async การหมดเวลา และการยกเลิก
- backoff และ parking: `Backoff` และ `BackoffCfg` ดำเนินการตามงบสองระดับ ได้แก่ spin และ yield โดยค่าเริ่มต้นเลือกตามสถาปัตยกรรมและจำนวน CPU ที่ใช้ได้ ส่วน `set_cfg` สามารถเขียนทับการกำหนดค่าแบบ global ได้ โมดูล `park` มี `wait`, `wait_timeout`, `wake_one` และ `wake_all` ภายในโปรเซส รวมถึง `Doorbell` ที่จับคู่กับแบริเออร์แบบไม่สมมาตร
- อินเทอร์เฟซคิวระดับดิบ: `RawQueue` รวมการ push, pop และการสอบถามความยาวกับความจุไว้ด้วยกัน `RawSelectQueue` ใช้ `try_select` เพื่อรับ token และใช้ `read_token` เพื่อย้าย element โดยการใช้งาน MPMC จะยึดสล็อตในขั้นตอน select
- ลายนิ้วมือเลย์เอาต์ของส่วนหัว shared memory คำนวณด้วย FNV-1a ที่ implement ไว้ภายใน โดย ring และ slab แบบ shared ไม่ใช้ไลบรารีแฮช ส่วน `ihash` ใช้เฉพาะกับแคชตารางรอของ named semaphore บน Windows
- การรอข้ามโปรเซส: `OsSharedPark` implement `SharedPark` ของ [hio_trait](https://atomgit.com/net3/hio/blob/main/trait/src/shm.rs) โดย macOS ใช้ `os_sync_wait_on_address` ส่วน Linux ใช้ `FUTEX_WAIT_BITSET` ร่วมกับดีดไลน์จากนาฬิกา monotonic `ShmParkTable` และ `ShmParkCtx` วางตารางนับจำนวนผู้รอไว้ใน shared mapping และแปลงเป็นออฟเซ็ตตาม base address ของ mapping
- ring และ slab แบบ shared memory: `ShmSpscRing` และ `ShmMpscRing` แทนพอยน์เตอร์ภายในด้วย byte offset ที่สัมพันธ์กับ base address ของ mapping จึงสามารถ attach ที่ virtual address ต่างกันในโปรเซสต่าง ๆ ได้ ส่วน `ShmPagedSlab` ใช้หน้าขนาดคงที่ บิตแมป และ seqlock แบบมี generation เพื่อให้อ่าน snapshot ได้

## การควบคุมด้วย feature

| ชื่อ feature | เปิดตามมา | ความสามารถที่เพิ่มขึ้น |
| --------- | --------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| `default` | `std`, `shm` | เปิดสองรายการด้านล่างพร้อมกัน |
| `std` | `hio_trait/std`, `thiserror?/std`, `libc`, `ihash` (เฉพาะ Windows) | การรอตามแอดเดรสภายในโปรเซสและ doorbell (`park`, `Doorbell`, `OsSharedPark`), การส่งมอบแบบครั้งเดียว `Oneshot`, การแปลง `ShmError` เป็น `std::io::Error` และการตรวจหาการกำหนดค่า backoff ตามจำนวน CPU ส่วนตารางรอของ named semaphore สำหรับเป้าหมาย Windows ใช้ `ihash` |
| `shm` | เพิ่มการใช้ `thiserror` | `ShmSpscRing`, `ShmMpscRing`, `ShmPagedSlab`, `ShmHandle`, `ShmError`, `ShmSlabHdr` และค่าคงที่ `TAG_LIVE` / `TAG_RETIRED` / `GEN_MAX` |

เมื่อปิด `std` (`--no-default-features`) ทั้งแพ็กเกจจะคอมไพล์ด้วย `#![no_std]` + `alloc` โดย ring ภายในโปรเซส คิวแบบสล็อตเดียว คิวแบบแบ่งส่วน MPSC แบบ intrusive, `Backoff`, `AwakeFlag` และ `ShmParkTable`/`ShmParkCtx` ยังใช้งานได้ ขั้นตอน yield ของ backoff จะลดรูปเป็น `core::hint::spin_loop()` และแบริเออร์จะใช้ `fence` ของฮาร์ดแวร์โดยตรง ส่วน `park`, `Doorbell`, `OsSharedPark` และการแปลงเป็น `std::io::Error` จะถูกนำออก หากปิด `shm` เพิ่มเติม จะนำ ring แบบ shared memory, slab แบบ shared memory, `ShmError` และ dependency `thiserror` ออกด้วย ขณะนั้น dependency tree จะไม่มี `std`, `libc` และ `windows-sys`

## โครงสร้างไฟล์

เฉพาะ implementation ที่ภายนอกอ้างอิงตาม path เท่านั้นที่คง `pub mod` ไว้ (`backoff`, `barrier`, `park`, `spin_stats`) โมดูลอื่นเป็น private และรายการสาธารณะทั้งหมดจะส่งออกแบบแบนจาก crate root

- `src/lib.rs`: การประกาศโมดูล การควบคุมด้วย feature และการส่งออกสาธารณะ
- `src/raw.rs`: trait `RawQueue` และ `RawSelectQueue`
- `src/pad.rs`: wrapper `CachePad` สำหรับจัดแนว cache line
- `src/lap.rs`: การคำนวณ ticket และการแมปตำแหน่งสล็อตของ ring แบบจำกัดขนาด
- `src/spsc_ring.rs`: ring SPSC แบบจำกัดขนาดและตัวแปรแบบจัดสรร lazy
- `src/mpsc_ring.rs`: ring MPSC แบบจำกัดขนาด
- `src/mpmc_ring.rs`: ring MPMC แบบจำกัดขนาด
- `src/one.rs`: คิว SPSC, MPSC และ MPMC ที่มีความจุ 1
- `src/seg_spsc.rs`: คิว SPSC แบบแบ่งส่วนที่ไม่จำกัดขนาด
- `src/seg_mpsc.rs`: คิว MPSC แบบแบ่งส่วนที่ไม่จำกัดขนาด ใช้ห่วงโซ่ ticket เพียงชุดเดียว และเป็น FIFO ระดับ global ข้ามผู้ผลิต
- `src/seg_shard.rs`: กลไกเลนที่คิวแบบแยกเลนของ MPSC และ MPMC ใช้ร่วมกัน ได้แก่ แคชเลนตามเธรด ตารางติดตั้งแบบ lazy ขนาด 16 สล็อต การแข่งขันในการติดตั้งครั้งแรก การคืนบล็อกสำรอง การสแกนบิตแมป และการทำลาย (feature `std`)
- `src/seg_mpsc_shard.rs`: ตัวแปรของ MPSC แบบไม่จำกัดขนาดที่แยกเลนตามเธรดผู้ผลิต มีเลน `MpscSeg` อิสระ 16 เลน เป็น FIFO ภายในเธรดเดียวกัน แต่ไม่เรียงลำดับข้ามเธรด (feature `std`)
- `src/seg_mpmc.rs`: คิว MPMC แบบแบ่งส่วนที่ไม่จำกัดขนาด ใช้ห่วงโซ่ ticket เพียงชุดเดียว และเป็น FIFO ระดับ global ข้ามผู้ผลิต
- `src/seg_mpmc_shard.rs`: ตัวแปรของ MPMC แบบไม่จำกัดขนาดที่แยกเลนตามเธรดผู้ผลิต มีเลน `MpmcSeg` อิสระ 16 เลน และผู้บริโภคสแกนทุกเลน เป็น FIFO ภายในเธรดเดียวกัน แต่ไม่เรียงลำดับข้ามเธรด (feature `std`)
- `src/intrusive.rs`: คิวและโหนด MPSC แบบ intrusive
- `src/awake.rs`: แฟล็กการปลุกแบบสามสถานะ
- `src/sleep_gate.rs`: เกตสลีป `SleepGate` รวมถึงสถานะ `PENDING` สำหรับการยึดสิทธิ์ที่ยังอยู่ระหว่างดำเนินการ
- `src/oneshot.rs`: การส่งมอบค่าเดียวแบบครั้งเดียวด้วย `OneshotTx`, `OneshotRx` และ `oneshot` (feature `std`)
- `src/backoff.rs`: backoff แบบ spin และ yield
- `src/park.rs`: การรอตามแอดเดรส การปลุก และ doorbell ภายในโปรเซส (feature `std`)
- `src/barrier.rs`: memory barrier ที่ขอบเขตการปลุก `light_barrier` / `heavy_barrier` เป็นคู่แบบไม่สมมาตร (เมื่อ Linux ลงทะเบียน `membarrier` แบบ expedited แล้ว hot path จะไม่มี hardware fence ส่วน Windows ใช้ `compiler_fence` + `FlushProcessWriteBuffers` ใน cold path) `sc_fence` เป็น hardware fence เพียงตัวเดียวสำหรับโปรโตคอล SC แบบสมมาตร ส่วน `light_barrier_free` รายงานว่าครึ่ง light ของโปรโตคอลแบบไม่สมมาตรบนเครื่องนั้นไม่ต้องใช้ hardware fence หรือไม่ (ผู้เรียกใช้ข้อมูลนี้เพื่อเลือกฝั่งระหว่างโปรโตคอลทั้งสอง)
- `src/park_shared.rs`: ไดรเวอร์ `SharedPark` ข้ามโปรเซส (feature `std`) และตารางรอแบบ shared ที่ใช้ได้โดยไม่มี `std`
- `src/shm_ring.rs`: ring SPSC และ MPSC แบบ shared memory (feature `shm`)
- `src/shm_slab.rs`: slab แบบแบ่งหน้าบน shared memory (feature `shm`)
- `src/error.rs`: `ShmError` (feature `shm`)

## การใช้งานและอินเทอร์เฟซ

ring คิวแบบสล็อตเดียว และคิวแบบแบ่งส่วนภายในโปรเซสล้วน implement `hio_queue::RawQueue` หลัง import trait แล้วให้ใช้ `try_push` และ `try_pop` `LazySpscRing` implement เฉพาะ `RawQueue` ส่วน ring แบบจำกัดขนาด คิวแบบสล็อตเดียว และคิวแบบแบ่งส่วนที่เหลือ implement `RawSelectQueue` ด้วย เพื่อให้ selector ดึงข้อมูลแบบสองขั้นตอนได้

### ring แบบจำกัดขนาด

```rust
use hio_queue::{RawQueue, SpscRing};

let ring = SpscRing::new(64);
ring.try_push(1_u32).unwrap();
assert_eq!(ring.try_pop(), Some(1));

let mut src = vec![2_u32, 3];
assert_eq!(ring.push_batch(&mut src), 2);
```

`SpscRing::new(cap)`, `LazySpscRing::new(cap)`, `MpscRing::new(cap)` และ `MpmcRing::new(cap)` สร้างคิวที่มีความจุเชิงตรรกะเป็น `cap`

`SpscRing` และ `LazySpscRing` มี `push_batch` และ `pop_batch` ส่วน `MpscRing` มี `pop_batch` `LazySpscRing` จะไม่จัดสรรอาร์เรย์สล็อตก่อนการเขียนครั้งแรก และ `is_allocated` ใช้รายงานสถานะดังกล่าว

`MpscRing` และ `MpmcRing` เผยแพร่ element ด้วย slot stamp แบบ `Release` ร่วมกับแบริเออร์แบบไม่สมมาตร (ฝั่งผู้ผลิตใช้ light barrier ฝั่งที่ park ใช้ heavy barrier) และจับคู่กับการตรวจหาคิวว่างของ selector ส่วนฝั่งผู้บริโภคของ `MpscRing` เขียนเฉพาะ cached word ของตนเอง และไม่ทำ CAS

### การส่งมอบแบบสล็อตเดียวและคิวแบบแบ่งส่วน

```rust
use hio_queue::{OneSpsc, RawQueue, SpscSeg};

let one = OneSpsc::new();
one.try_push(1_u32).unwrap();

let seg = SpscSeg::new();
seg.push(2_u32);
assert_eq!(seg.try_pop(), Some(2));
```

`OneSpsc::new()`, `OneMpsc::new()` และ `OneMpmc::new()` ไม่รับความจุ โดยมีความจุเชิงตรรกะคงที่ที่ 1 และฝังสถานะกับสล็อตไว้ใน struct แบบ inline

`SpscSeg::new()`, `MpscSeg::new()` และ `MpmcSeg::new()` สร้างคิวแบบไม่จำกัดขนาด `push` ไม่คืนค่าความล้มเหลว ส่วน `trim_spare` ปล่อยบล็อกในพูลสำรองและคืนจำนวนบล็อก คิวทั้งสามชนิดมีบล็อกสำรอง 1, 8 และ 4 บล็อกตามลำดับ

### คิวแบบ intrusive

```rust
use core::ptr::NonNull;
use hio_queue::{IntrusiveMpsc, MpscNode, PopRes};

let queue = IntrusiveMpsc::new();
let mut node = MpscNode::new();
// SAFETY: node ต้องมีเจ้าของเพียงรายเดียว และแอดเดรสต้องยังใช้ได้จนกว่าจะ dequeue
unsafe { queue.push(NonNull::from(&mut node)) };
match unsafe { queue.try_pop() } {
  PopRes::Item(_) => {}
  PopRes::Empty => {}
  PopRes::Busy => {}
}
```

`IntrusiveMpsc::new` จัดสรร stub node หนึ่งโหนดบนฮีป `push` เชื่อมโหนดด้วย `swap` เพียงครั้งเดียว `try_pop` คืน `PopRes::Busy` เมื่อผู้ผลิตยังเชื่อมโหนดไม่เสร็จ ส่วน `drain_batch(limit, on_item)` จะ spin เมื่อพบ `Busy` และคืนจำนวนหลัง dequeue เป็นชุดภายใต้ข้อจำกัดที่มีผู้บริโภคเพียงรายเดียว

### การปลุก backoff และ parking

```rust
use hio_queue::{AwakeFlag, Backoff, BackoffCfg};

let flag = AwakeFlag::new();
// ฝั่งผู้ส่ง: คืน true เมื่อเป้าหมายตื่นอยู่แล้ว โดยไม่ต้องเรียก system call หากการปลุกที่อยู่ระหว่างดำเนินการยังไม่เสร็จสิ้น ให้เรียก system call ด้วยตนเอง
let already_awake = flag.mark_notified();
// ลูปของเป้าหมาย: เผยแพร่ IDLE และคืนค่าว่ามีการปลุกที่แข่งขันอยู่หรือไม่
let raced = flag.reset_to_idle();
assert!(already_awake);
assert!(raced);

let mut backoff = Backoff::with_cfg(BackoffCfg::new(6, 10));
backoff.spin();
backoff.snooze();
```

`new` ของ `AwakeFlag` คืนสถานะ `AWAKE` `set_awake` ล้างการแจ้งเตือนที่ค้างอยู่ และ `reset_to_idle` เผยแพร่ `IDLE` ก่อนเข้าสู่โหมดสลีป `mark_notified` บันทึกการปลุกและรายงานว่าครั้งนี้ต้องใช้ system call หรือไม่ หากเป้าหมายตื่นอยู่จะคืนค่าจริง หากมีเพียงบิต `NOTIFIED` แสดงว่าการเรียกของผู้ส่งอีกรายยังอยู่ระหว่างดำเนินการ จึง spin แบบจำกัดรอบและ yield เพื่อรอให้เสร็จสิ้นก่อน หากเป้าหมายเปลี่ยนเป็น `AWAKE` จะถือว่าส่งถึงแล้ว แต่หากการยึดสิทธิ์ถูกเพิกถอน จะยึดสิทธิ์ใหม่และคืนค่าเท็จ เพื่อให้ผู้เรียกเป็นฝ่ายเรียก system call

`BackoffCfg::new(spin_limit, yield_limit)` ระบุงบ `Backoff::new` ใช้การกำหนดค่า global ปัจจุบัน `with_cfg` ใช้การกำหนดค่าที่ระบุอย่างชัดเจน `with_profile` รับความลึกของ spin และ yield ที่ได้จาก `HardwareProfile` ส่วน `for_selector_wait` ใช้สำหรับการรอแบบบล็อกของ selector `spin`, `snooze` และ `yield_now` เดินลำดับการ backoff `is_done` รายงานว่างบหมดแล้ว และ `reset` เริ่มใหม่ `set_cfg` เขียนทับการกำหนดค่าระดับโปรเซส ส่วน `active_cfg` คืนการกำหนดค่าที่มีผลอยู่

`wait`, `wait_timeout`, `wake_one` และ `wake_all` ในโมดูล `hio_queue::park` ทำงานกับ `AtomicU32` ส่วน `Doorbell` มี `arm`, `ring`, `disarm`, `is_armed`, `wait_if_armed` และ `park_until`

### อินเทอร์เฟซคิวระดับดิบ

`RawQueue` นิยาม `Item` และ `IS_BOUNDED` พร้อมเมธอดต่อไปนี้:

- `unsafe try_push_ptr`: ย้าย element หนึ่งรายการจากพอยน์เตอร์ เมื่อสำเร็จ ownership จะโอนให้คิว
- `try_push`, `try_push_one`: push ตามค่า และคืนค่าเดิมเมื่อล้มเหลว `try_push_one` ตรวจสอบเพียงครั้งเดียว หาก ring เต็มจะล้มเหลวทันที โดยไม่รัน grace spin สำหรับ ring เต็มของฝั่งส่งแบบบล็อก เพื่อให้การส่งแบบ async และ `try_send` กำหนดงบการลองใหม่ด้วยตนเอง
- `try_pop`, `try_pop_final`, `try_pop_cached`: นำ element ออก โดยสองเมธอดหลังใช้สำหรับตรวจสอบซ้ำในเส้นทางการรอและการเลือก
- `len`, `cap`, `is_empty`, `is_full`: สอบถามความยาวและความจุ โดย `cap` ของคิวแบบไม่จำกัดขนาดคืน `None`

`RawSelectQueue` เพิ่ม `Token` และ `CLAIM_ON_SELECT` พร้อมเมธอดต่อไปนี้:

- `try_select`: พยายามเลือก element ถัดไปที่อ่านได้และคืน token เมื่อ `CLAIM_ON_SELECT` เป็น true จะยึดสล็อตไว้พร้อมกัน
- `unsafe read_token`: ย้าย element ออกตาม token
- `unsafe drop_token`: ทิ้ง token ที่ยึดสล็อตไว้แต่ยังไม่ได้อ่าน ต้องเรียกเมื่อ `CLAIM_ON_SELECT` เป็น true

`CLAIM_ON_SELECT` ของ `MpmcRing`, `OneMpmc` และ `MpmcSeg` เป็น true ส่วน implementation อื่นเป็น false

`CachePad<T>` จัดแนวค่าตาม cache line สร้างด้วย `CachePad::new` และนำค่าภายในออกด้วย `into_inner`

### การรอข้ามโปรเซส

`OsSharedPark` implement `wait_u32`, `wake_one` และ `wake_all` ของ `hio_trait::SharedPark` macOS ค้นหา `os_sync_wait_on_address` ผ่าน `dlsym` Linux ใช้ `FUTEX_WAIT_BITSET` ร่วมกับดีดไลน์จากนาฬิกา monotonic ส่วน Miri ใช้ตารางภายในโปรเซส และระบบอื่นคืน `Unsupported`

`ShmParkTable<BUCKET>` เป็นตารางนับจำนวนผู้รอที่ส่วนหัวของพื้นที่ shared ประกอบด้วย `magic`, `region_hash` และ `wait_cnt_li` โดยเริ่มต้นด้วย `init_in_place(region_hash)` ใน word ของแต่ละ bucket 16 บิตบนเก็บ epoch ที่หมุนเวียน และ 16 บิตล่างเก็บจำนวนผู้รอของ epoch ปัจจุบัน `waiter_epoch` และ `waiter_count` อ่านสองครึ่งดังกล่าวตามลำดับ ส่วน `pack_waiter(epoch, cnt)` แพ็กตามเลย์เอาต์นี้ การรอข้ามโปรเซสบน Windows หมุนเวียน named semaphore 16 ตัวตาม `epoch & 15` แอดเดรสต่างกันใน bucket เดียวกันจึงไม่ขโมยการปลุกของกันและกัน

`ShmParkCtx { table, base_addr }` ผูกตารางรอเข้ากับ base address ของ mapping ในโปรเซสปัจจุบัน ส่วน `rel_offset` แปลงแอดเดรสของ atomic เป็นออฟเซ็ตภายใน mapping

### ring แบบ shared memory และโครงสร้างแบบแบ่งหน้า

```rust
use core::mem::MaybeUninit;
use hio_queue::ShmSpscRing;

#[repr(align(128))]
struct Buf([MaybeUninit<u8>; 4096]);

let mut buf = Buf([MaybeUninit::uninit(); 4096]);
let cap = 64;
assert!(ShmSpscRing::<u64>::required_byte_len(cap).unwrap() <= buf.0.len());
let ring = ShmSpscRing::<u64>::init_in_slice(&mut buf.0, cap).unwrap();
ring.try_push(1_u64).unwrap();
assert_eq!(ring.try_pop(), Some(1));
```

base address ของพื้นที่ shared สำหรับ `ShmSpscRing` และ `ShmMpscRing` ต้องจัดแนวอย่างน้อย 128 ไบต์ โดย `ShmRingHdr`, `ShmProducerLine` และ `ShmConsumerLine` อยู่ที่ออฟเซ็ต 0, 128 และ 256 ตามลำดับ ชนิด element ของ ring ทั้งสองและ `ShmPagedSlab` ต้องเป็น `Copy`

การสร้างและ attach:

- `required_byte_len(cap)` คืนจำนวนไบต์ที่แน่นอน
- `init_in_slice` เริ่มต้นภายใน slice ที่เขียนได้
- `unsafe init_raw` เริ่มต้นบนพอยน์เตอร์ดิบของ mapping
- `unsafe attach_raw` และ `unsafe attach_shm` attach กับ mapping ที่เริ่มต้นแล้ว โดย `attach_shm` รับ `hio_trait::ShmRegion`

`ShmSpscRing` มี `try_push`, `push_batch`, `try_pop`, `pop_batch`, `len`, `is_empty`, `is_full` และ `cap` ส่วน `ShmMpscRing` มี `try_push`, `try_pop`, `len`, `is_empty` และ `cap`

ring SPSC แยกสถานะของผู้ผลิตและผู้บริโภค เหมาะกับการใช้หนึ่ง ring ต่อ PID ของ worker process แต่ละตัว ring MPSC ถือว่าผู้ผลิตเชื่อถือกัน หากผู้ผลิตขัดข้องหลังยึด `tail` แต่ก่อนเผยแพร่ `slot.turn` ผู้บริโภคจะหยุดอยู่ที่สล็อตซึ่งยังไม่สมบูรณ์นั้น

`ShmPagedSlab` จัดสรรสล็อตในพื้นที่ที่แมปล่วงหน้าแบบคงที่ และมี `required_byte_len(page_cnt, slot_per_page)`, `init_in_slice`, `unsafe init_raw`, `unsafe attach_raw`, `capacity`, `alloc`, `update`, `free`, `try_read_snapshot` และ `for_each_live`

สถานะสล็อตกำกับด้วย `TAG_FREE`, `TAG_WRITING`, `TAG_LIVE` และ `TAG_RETIRED` เมื่อ generation ถึง `GEN_MAX` จะถูกปลดออกจากการใช้งานอย่างถาวร `ShmHandle` แพ็กหมายเลขหน้า หมายเลขสล็อต และ generation ไว้ด้วยกัน พร้อม `new`, `page_idx`, `slot_idx`, `r#gen`, `to_u64` และ `from_u64`

`ShmError` ประกอบด้วย `BadMagic`, `VersionMismatch`, `KindMismatch`, `LayoutMismatch`, `Unaligned`, `BufferTooSmall`, `InvalidCap` และ `SlabFull` ส่วน `ShmSlabHdr` และ `ShmSlabSlot` เป็นโครงสร้างส่วนหัวและสล็อตของ slab ที่ส่งออก

## รายละเอียดการประเมินประสิทธิภาพ

${ ./bench/detail.md }

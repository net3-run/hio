# hio_bench

ชุดทดสอบ benchmark ข้าม run-time สำหรับส่วนประกอบ hio กลุ่ม benchmark ทั้ง 14 กลุ่ม ได้แก่ `buf`, `slab`, `queue`, `spawn` (รวมถึงการปลุกข้ามคอร์ผ่าน grid และการ offload การบล็อก), `timer`, `sync`, `signal`, `chan`, `net`, `fs`, `req`, `tls`, `dns`, `mock` ได้เชื่อมต่อเข้ากับชุด实现的 hio ครบถ้วนแล้ว และทำการเปรียบเทียบบนเครื่องเดียวกันกับผลิตภัณฑ์คู่แข่ง

โฮสต์เป้าหมายทุกเครื่องทำงานแบบ native บนฮาร์ดแวร์จริง ไม่ใช้ emulator แบบ heterogenous: โฮสต์ที่มีความสามารถในการ compile จะ compile และ execute บนเครื่องตัวเอง ส่วนอุปกรณ์ที่รันอย่างเดียว (`build: false`) เช่น `6t` จะถูก cross-compile โดย build machine ที่ระบุใน `build.js` แล้วส่ง artifact ไปรันแบบ native บนเครื่องจริง ผลลัพธ์ถูกเก็บกลับเป็น JSON ตามรายโฮสต์ ตอน merge จะตรวจสอบ deterministic fingerprint และสุดท้าย render เป็นส่วน performance ในเอกสาร

${ ./bench/overview.md }

## ความยุติธรรมและ metadata

แต่ละแถวผลลัพธ์มาพร้อม `meta`: เวอร์ชันของไลบรารีที่ implement, feature ที่ compile, จำนวน thread ของ run-time, event reactor ชั้นล่าง (`io_uring` / `epoll` / `kqueue` / `iocp` / `hio_exec` / `none`), ใช้ Direct I/O หรือไม่, ใช้ SIMD หรือไม่, เหตุผลที่ skip และสรุป hardware tier ที่ hio run-time ใช้งานจริงคือ `meta.profile`

หาก Linux บนโฮสต์ไม่รองรับ `io_uring` (เช่น Linux 4.9 บน `6t`) ทุก scenario ของ `hio` จะ fallback ไปรันด้วย `epoll` แบบอัตโนมัติ ส่วน `compio` และ `monoio` จะถูก skip บนโฮสต์นั้น โดยไม่กระทบ fingerprint ของ Linux แถวที่ skip จะไม่ปลอมเป็น 0 ใน JSON ต้นทางจะมี `meta.skip_reason` ตารางรายละเอียดจะแสดงเฉพาะแถวที่ measure จริง แถวที่ skip ไม่เข้าร่วมการรวมผล ความผิดพลาดที่ปรากฏในระหว่าง runtime ก็สูญเสียแค่แถวเดียว: เมื่อ test case panic ใน thread วัดผล (เช่น kernel ปฏิเสธ socket) test framework จะ catch panic นั้น บันทึกแถวทั้งแถวเป็น skip พร้อมระบุเหตุผล แถวที่เหลือดำเนินการวัดต่อ การเก็บข้อมูลหลายโฮสต์จะไม่ถูก void เพราะปัญหาสภาพแวดล้อมจุดเดียว

แถว Direct I/O จะทดสอบเป้าหมายจริงในขั้นตอน register: directori ที่ `HIO_BENCH_DIRECT_DIR` ระบุจะมีสิทธิ์โดยอัตโนมัติและเป็น exclusive หากไม่ได้ตั้งค่า จะค้นหาตามลำดับคือ directori temp ของระบบ, `/var/tmp` และ directori ปัจจุบัน หาก `O_DIRECT` (Linux) / `F_NOCACHE` (macOS) / `FILE_FLAG_NO_BUFFERING` (Windows) ซึ่งหนึ่งล้มเหลว ให้ skip ทันที ห้าม fallback ไป page cache แบบเงียบแล้วยังติดป้าย `direct = true` `compio` บน Linux ระบุ field `reactor` เป็น `io_uring`

`meta.profile` บันทึกค่า effective จริงที่ `Runtime::profile()` และ `Runtime::cap()` รายงาน, `preset` บันทึก tier ที่ request แยกต่างหาก field รวม `preset` (`balanced` / `latency` / `throughput` / `low_memory`), `page_byte` และ `io_align`, `perf_cpu_cnt` / `eff_cpu_cnt`, `max_blocking`, `sq_cap`, `poll_mode` และ `poll_us`, `net_busy_poll_us`, `napi`, รวมถึง capability bits `cap_sqpoll` / `cap_iopoll` / `cap_napi` เคอร์เนลที่ปฏิเสธหรือ downgrade `SqPoll` / `IoPoll` / NAPI จะปรากฏเป็น `interrupt` และ `napi = false` หลัง fallback ไม่เขียนค่าที่ request เป็นข้อเท็จจริง

ภายในเครื่องเดียว คำนวณ speedup ในกลุ่มที่ `direct`, จำนวน thread, `preset`, `page_byte`, `poll_mode` / `poll_us`, `net_busy_poll_us`, `napi`, capability bit, `sq_cap` และ `max_blocking` เหมือนกันทั้งหมด ห้ามรวมแถว Direct I/O กับ page cache, แถว single-thread กับ multi-thread, หรือแถว hardware tier ที่ต่างกันไว้ในการ average ครั้งเดียวกัน

การรวมผลข้ามโฮสต์จะ merge ตาม intent key ที่ไม่ขึ้นกับโฮสต์ (scenario, `direct`, จำนวน thread, `preset`, นโยบาย polling, NAPI และ capability bit) โดย `page_byte`, `sq_cap`, `max_blocking` มีผลเฉพาะใน fairness key ของเครื่องนั้น ๆ; ดังนั้นแม้โฮสต์ต่าง ๆ จะมีขนาด page หรือความลึก ring ต่างกัน ก็ยังคงรวมเป็น geometric mean ได้เส้นเดียว โดยไม่ถูกแยกเป็นหลายกลุ่มที่ไม่สามารถบวกกันได้ แถวคู่แข่งที่ไม่มี `profile` จะใช้การ grouping ของแถว `hio` default ใน scenario เดียวกัน เพื่อให้กลุ่มควบคุมยังคงถูกต้อง; cache ประวัติที่ไม่ได้มี `meta` ใด ๆ เลยจะถูกแยกไปอยู่ในกลุ่ม legacy data แยกต่างหาก ไม่รวมคำนวณกับ tier ที่ measure จริง `reqwest` และ `hyper` แยกกันเป็นแถวอิสระ ไม่ merge เป็น high-level/low-level client ตัวเดียวกัน รายละเอียดต้นทางคงทุกแถวและ metadata ไว้ เพื่อให้ตรวจสอบตามเงื่อนไขได้ง่าย

### Hardware Tier และ NAPI Comparison

`net/tcp_echo_64b` นอกจากแถว `hio` default แล้ว ยัง register อีกสามแถว tier comparison ชัดเจนและหนึ่งแถว NAPI comparison โดยทุกแถวใช้ implementation suffix แยกต่างหาก ดังนั้น row ID และ row semantics ของ default row เดิมไม่เปลี่ยนแปลง และไม่เข้า default average:

- `hio-latency`: `.preset(ProfilePreset::Latency)` ย่อช่วง tick ของ time wheel และทighter งบ in-flight; preset ไม่ derive โหมด polling。
- `hio-throughput`: `.preset(ProfilePreset::Throughput)` เพิ่มความลึกของ ring และขยาย in-flight budget
- `hio-lowmem`: `.preset(ProfilePreset::LowMemory)` ลดความลึกของ ring และขีดจำกัดบนของ blocking pool
- `hio-napi`: อ่าน tier ของ run-time ที่ตรวจพบ ตั้ง `napi = true` และกำหนด budget busy-poll สำหรับ socket โดย driver จะ register NAPI ในตอน build จริง วัดผลเฉพาะบน Linux และ kernel ยอมรับ register (`Runtime::profile().napi` เป็น true) เท่านั้น; มิฉะนั้นแถวนี้จะบันทึกเหตุผลใน `meta.skip_reason` และจะไม่เข้าสู่ตารางรายละเอียด

แถว comparison ข้างต้นแสดงเคียงข้างแถว `hio` default ในตารางรายละเอียด; geometric mean ใน overview คำนวณเฉพาะแถว default ที่อยู่ในกลุ่มเดียวกับคู่แข่ง แถว tier และ NAPI ไม่ปนใน default average

Overview ให้ geometric mean speedup ratio ของทุก scenario และ category ที่เปรียบเทียบได้ก่อน จากนั้น enumerate แถว hio implementation ที่เร็วที่สุด, คู่แข่งที่最优 และ median time ของทั้งสองฝ่ายต่อ scenario ผลจากเครื่องเดียวจะระบุชื่อเครื่องที่วัดชัดเจน ไม่ปลอมเป็น multi-host summary

NAPI ปิดโดย default และ tier ที่ระบุชัดก็มีผลเฉพาะกับแถว对照เท่านั้น; `RuntimeBuilder::new()` โดย default ยังใช้ tier `Balanced` อยู่ การเพิ่มแถว对照ใหม่จะเปลี่ยน registry fingerprint ตอน merge ผลลัพธ์ต้อง re-run แบบเต็มบนทุกโฮสต์ตาม build เดียวกัน

## สถานการณ์ทดสอบ

- `buf`: allocate/deallocate (4 ระดับ 64B~1MB), clone handle, range view, write fill `hio_buf` เปรียบเทียบกับ `Vec` และ `bytes` การ allocate, fetch จาก pool, range view และการ clone handle ของ `bytes`/`hio_buf` ไม่ย้าย byte รายงานเฉพาะ operations ต่อวินาที; เฉพาะ whole-block copy ของ `Vec` และ write fill ที่รายงาน byte rate
- `slab`: register/unregister slot และการ lookup hot-key `hio_slab` dense `Slab` เปรียบเทียบกับ `slab` ที่ไม่ทำ generation check; `GenSlab` ที่มี generation และ `PagedSlab` paged เปรียบเทียบกับ `slotmap` ที่ทำ generation check เช่นกัน overhead ของ protection layer เองและค่าใช้จ่ายที่คู่แข่งจ่ายสำหรับ generation safety แยกให้เห็นชัด
- `queue`:往返แบบ single-thread,ข้ามคอร์แบบ single producer single consumer (SPSC) และ fan-out แบบ 4 producer 4 consumer (MPMC) `SpscRing`, `MpmcRing`, `OneSpsc` ความจุ 1024 เทียบกับ `ArrayQueue` ของ `crossbeam-queue`, ring แบบ SPSC ยังเทียบเพิ่มกับ `rtrb`; แบบ unbounded segmented `SpscSeg`, `MpmcSeg` เทียบกับ `SegQueue` สถานะข้ามคอร์ใช้ batch 65536 message, วัดเวลาแบบ fixed batch, ค่าเวลาต่อครั้งและ tail latency ในตารางคือเวลาของ batch นั้น, throughput แปลงเป็น messages ต่อวินาทีแล้ว batch ข้ามคอร์ส่งงานเข้า resident worker pool เท่านั้น ไม่สร้าง thread ใหม่
- `spawn`:สร้างและ join task ว่าง, yield 往返, batch spawn 64 task, remote wake ข้ามคอร์ผ่าน grid, offload แบบ blocking เดี่ยวและ 64 concurrent `hio_exec` เทียบกับ `tokio` (ทั้ง single-thread และ multi-thread), `smol`, `compio`, บน Linux มี `monoio` เพิ่ม; `spawn/remote_wake` ใช้ `hio_mesh::Sharded` ส่งแบบ round-robin ระหว่าง 4 resident shard; `spawn/blocking_round` และ `spawn/blocking_batch64` ใช้ `hio_exec::spawn_blocking` เทียบกับ `tokio::task::spawn_blocking` ทั้งสองฝั่งคง default blocking pool width ของ run-time (hio default ceiling 16, tokio default 512) แถว `tokio` multi-thread ใช้ `tokio::spawn` ส่ง batch task ไป work-stealing worker thread จริง ไม่ใช่ spin ใน `LocalSet`
- `timer`: cancel หลัง sleep ถูกประกอบ, batch หมดอายุแบบ concurrency ระดับพัน, fast path timeout สำหรับ request ที่ ready แล้ว สถานะ virtual clock (`timer/fire_batch_virtual`, hio และ tokio ที่ pause เวลา) กับสถานะ real wall-clock (`timer/fire_batch`, run-time อื่น) ใช้ scenario ID ต่างกัน รายงานจะไม่เอาสองแบบของ clock มาเทียบ在一次; จำนวน batch ของ `Work::Op` (batch × จำนวน concurrent) ในแต่ละสถานะคงที่เท่ากันทุก run-time
- `sync`: mutex แบบไม่ contention, read-write lock shared read และ exclusive write, semaphore, oneshot, bounded mpsc, notification ping-pong `hio_sync` และ `tokio::sync` แต่ละตัวคู่กับ runtime ของตัวเอง เพื่อเปรียบเทียบ same-stack
- `signal`: ทุก round ส่ง signal ไปยังตัวเองและรอจน arrival วัด kernel delivery path รวม runtime wakeup path `hio_signal` ใช้ `SIGUSR1`, `tokio::signal` ใช้ `SIGUSR2` handler สองชุด共存ใน process เดียวกันได้; register scenario นี้เฉพาะ Unix เท่านั้น
- `chan`: blocking matrix เต็มรูปแบบกับ async matrix บน stack เดียวกัน
  - Blocking matrix: ความจุ 1, bounded 100, unbounded, ครอบคลุม `spsc`, `mpsc` (1/2/4/8/16 producer) และ `mpmc` (2/4/8/16 symmetric fan-out) นอกจากนี้มี `select` (round-robin/random/biased), weighted multiplexing (`multiplex`), wait group และ async `oneshot`
  - คู่แข่ง: `std`, `crossbeam-channel`, `flume`, `crossfire`, `kanal`, `async-channel`; `hio_chan` 接入ครบทุกตัว producer/consumer ของ blocking batch เป็นส่วนหนึ่งของ process-level worker pool ที่ resident ใน batch ส่งเฉพาะ task เท่านั้น
  - Async matrix `chan/rt_*`: `rt_spsc_b100`, `rt_mpsc4_b100`, `rt_mpmc4_b100`, `rt_select4_rr`, `rt_select4_typed_rr`, `rt_multiplex4`, `rt_oneshot`, `rt_spsc_local_b100`, `rt_mpsc4_local_b100` พร้อมแถว park สำหรับความจุ 1 คือ `rt_spsc_park`, `rt_mpsc4_park` และแถว对照แบบ forced asymmetric `rt_spsc_park_asym`, `rt_mpsc4_park_asym` (ชื่อ implement `hio-chan-asym`), แถว throughput แบบ forced SC对照 `rt_spsc_b100_sc`, `rt_mpsc4_b100_sc` (ชื่อ implement `hio-chan-sc`)
  - กฎการเลือกฝั่ง: เมื่อความจุ `<= 256` `bounded_async` จะใช้ SC แบบสมมาตรโดยค่าเริ่มต้น ส่วนการเปรียบเทียบ `_asym` ในบรรทัดที่ค้างอยู่จะบังคับอีกฝั่งหนึ่ง; `./tool/benchGuard.js` ใช้อัตราส่วนมัธยฐานสองกลุ่มเพื่อกำหนดเกณฑ์ถดถอย `rt_select4_typed_rr` กับ `rt_select4_rr` ใช้โปรโตคอลและพารามิเตอร์เดียวกัน เพียงเปลี่ยนตัวเลือกเป็น `TypedSelect` (shell ประเภทเดียวกันของ `Select`) เพื่อยืนยันว่า shell ประเภทไม่ทำให้เกิด overhead เพิ่ม; `rt_*_local_b100` ใช้ endpoint ฝั่ง local แบบ `!Send` และลงทะเบียนเฉพาะบน `HioCore` แบบ thread เดียว
  - เกณฑ์คู่แข่ง: async endpoint ของ `hio_chan` รันบน `hio_exec`, `select` ใช้ `SelectMode::Rr`, `multiplex` ใช้ `Multiplex` พร้อม 4 ring แยก, `oneshot` ใช้ implement เดิม; spsc/mpsc ของ `tokio` ใช้ `tokio::sync::mpsc`, `rt_select4_rr` กับ `rt_multiplex4` ใช้ `tokio::select!` บน 4 channel แยกโดยหมุนจุดเริ่มต้น (cancel-safe ไม่หล่น message), `rt_oneshot` ใช้ `tokio::sync::oneshot`, `rt_mpmc4_b100` skip เพราะ mpsc receiver ไม่ clone ได้; `async-channel`, `kanal` และ `crossfire` ไม่มี native 4-way async select/multiplex แถว correspond ใช้ `select` แบบจริงที่ suspend อย่าง fair, `rt_oneshot` ให้ sender task แยกไปกระตุ้น receiver ให้ suspend, oneshot ของ `async-channel`/`kanal` ใช้ `bounded(1)` จำลอง single handoff
- `net`: สถานะ TCP loopback, UDP และ Unix domain
  - สถานะ: 64B echo, 64 concurrent connection echo, 4KiB L4 proxy, 64KiB pipe stream, connection establishment rate, UDP ping-pong, 64-packet UDP batch, `net/udp_managed_64` (เทียบ managed pooled receive กับ caller-buffered receive บน loopback server ตัวเดียวกัน), Unix domain echo และ 4-core echo grid
  - คู่แข่ง: `std::net`, `tokio`, `smol`, `compio` (Linux มี `monoio` เพิ่ม) และ `hio_tcp`/`hio_udp`/`hio_uds`
  - โมเดล single-thread: single-connection echo, L4 proxy, UDP ping-pong, 64-packet UDP batch, connection establishment rate (`net/tcp_echo_64b`, `net/tcp_proxy_4k`, `net/udp_pingpong`, `net/udp_batch_64`, `net/tcp_conn_rate`) และ pipe stream สองเส้น (`net/tcp_pipe_64k`, `net/uds_echo_64k`) ให้ client กับ server task แช่ run-time thread เดียวกัน สอดคล้องกับ peer model ของ `tokio`/`smol`/`compio` เพื่อไม่ให้ scheduler latency จากการปลุกข้าม thread มาปนในค่า transport cost hio แถว `net/udp_batch_64` ใช้ 1 thread เท่านั้น ทั้งสองฝั่งใช้ non-blocking batched receive ประกอบกับ yield เพื่อ advance ไม่เข้าสู่ driver park
  - โมเดล two-thread: 64-connection echo (`net/tcp_echo_multi_64`) และแถว managed/classic ของ `net/udp_managed_64` คงไว้ซึ่ง server thread แยกต่างหาก; hio แถวแรกใช้ 2 thread (client 1 + server 1), `std` ใช้ 1 thread ต่อ connection รวม 64 thread วัดเฉพาะ single-core async model ไม่ผสมคำนวณกับโมเดลที่จำนวน core เท่ากัน
  - โครงสร้างการ implement: `bench/src/case/net/scene.rs` ใช้ `NetRt` ซึ่งเป็น trait อะแดปเตอร์ เพื่อให้เขียนตัวฉากแต่ละฉากเพียงครั้งเดียว โดย `tokio`, `smol`, `std` และ `compio` (ใน Linux มี `monoio` เพิ่มเติม) implement เฉพาะชนิดและอะแดปเตอร์ด้านการรับส่งของตนเอง; `hio` คงการ implement แยกอิสระเนื่องจากมีเธรดเฉพาะและกริด โดยนำกลับมาใช้เฉพาะค่าคงที่และรีจิสทรี
  - รายละเอียดโปรโตคอล: การเชื่อมต่อ hio ถูกนำมาใช้ซ้ำข้ามแบตช์ ซ็อกเก็ต TCP ทั้งหมดเปิดใช้งาน `TCP_NODELAY` ใช้ `write_all` เขียนข้อมูลให้ครบทั้งหมด และตรวจสอบ EOF ด้วย `got == 0` แล้วล้างข้อมูลและปิดการเชื่อมต่อ
- `fs`: sequential read 64MiB (block 1MiB), random read 4KiB (hot page cache), sequential write 64MiB (block 1MiB), open/close ไฟล์, batched vector write 4×4KiB, เพิ่มฝั่ง hio: Direct random read 4KiB, Direct random write 4KiB และ Direct read ที่ queue depth สูง QD=16
  - คู่แข่ง: `std::fs`, `tokio::fs`, `smol::fs`, `compio::fs` และ `hio_fs` เทียบบนเครื่องเดียวกัน
  - Buffer และการ cleanup: buffer pre-allocate อยู่นอก timing loop และ reuse ข้าม batch, write target ทำ `truncate` อย่างชัดเจน ไฟล์ temp ถูก RAII ตัวคุ้มกันลบ: write target release พร้อม test case, shared data file ลบทั้งหมดเมื่อทั้งรอบรันจบ (รวม panic unwind) ในชื่อ scenario `1m`, `4k` หมายถึง block length; sequential read และ sequential write ย้าย 64MiB แต่ละตัว
- `req`: HTTP/1.1 และ HTTPS keep-alive connection reuse, 16 concurrent requests และ response body 64KiB
  - Client: `hio::req`, high-level async `reqwest` (`resp.bytes().await`) และ low-level `hyper 1.x`; server resident อยู่นอก timing batch, async client ไม่ fallback ไปใช้ blocking interface
  - ความยุติธรรม: `hyper` มี 2 แถวคือ tokio single-thread (`hyper-ct`) และ 4-worker multi-thread (`hyper-mt`) ใช้ loopback server ตัวเดียวกัน, HTTP/1.1 connection reuse แบบเดียวกัน, TLS provider เดียวกัน (rustls + ring) และปิด session ticket; `reqwest` กับ `hyper` ติดป้ายแยก ไม่ merge รายงาน wall-clock ต่อ request (`ns_med`) และ requests ต่อวินาที, แถว response body ใหญ่ใช้ throughput ต่อ byte
- `tls`: TLS 1.3 full handshake (`tls/handshake_full`), session resumption handshake (`tls/handshake_resume`), 4KiB echo, 16MiB one-way stream `hio_tls` รันบน `hio_tcp` เทียบกับ `tokio-rustls`; server ใช้ thread และ run-time แยก, กลุ่ม full handshake ปิด session ticket, กลุ่ม resumption ให้ server ออก ticket และ client reuse session storage เดียวกัน; echo กับ one-way stream สร้าง connection ใน batch แรกแล้ว reuse hot connection ข้าม batch ต่อไป วัดเวลาเฉพาะ transport ไม่ปน handshake ในทุก sample เปิด `TCP_NODELAY` ทุก socket
- `dns`: static record hit, loopback UDP full-path query, 64 concurrent same-name query และ pure codec micro-benchmark `hio_dns` เทียบกับ baseline `tokio` แบบ minimal: สถานะ hit ใช้ raw hash table เป็น lower bound, สถานะ query ปิด cache วัดเฉพาะ overhead ของ encode, send/receive และ decode จริง; `dns/singleflight_64` ตรวจว่า hio รวม 64 ผู้รอเป็น in-flight query เดียว baseline tokio จะส่ง 64 datagram `dns/codec_encode_query` กับ `dns/codec_decode_reply_a4` ใช้ชื่อเดียวกันและ message ที่ประกอบด้วย A record 4 แถวเดียวกัน เทียบ stack codec ของ `hio_dns` กับ `hickory-proto` 0.26 `hickory-resolver` จะ引入 async DNS stack ชุดที่สองที่มี cache/transport/single-flight default ต่างกันโดยสิ้นเชิง จึงยังไม่ได้接入
- `mock`: `hio_mock` full-chain echo regression และ chaos overhead multiplier, ไม่มีคู่แข่ง

## การเชื่อมต่อเข้ากับการประเมิน

trait คือจุดเชื่อมต่อ: สถานะ sync implement `SyncCase`, สถานะ async เขียนครั้งเดียวบน `Drive` adapter แล้ว instantiate ทุก run-time, ไลบรารี chan implement ตาม topology คือ `ChanLib` (blocking), `MpmcLib` (multi-consumer) หรือ `RtLib` ที่ใช้ร่วมกัน (async endpoint, blocking กับ `rt` matrix ใช้ flavour ชุดเดียว) คู่แข่งแยก trim ตาม feature `bench-ชื่อไลบรารี`, feature `bench` รวมทั้งหมด; `monoio` compile เฉพาะบน Linux ภายใต้ feature `bench-monoio` ไม่เข้าสู่ dependency graph ของ Darwin/Windows

การทำซ้ำเพื่อพัฒนาอย่างรวดเร็วบนเครื่องนี้:

```sh
cargo run --profile bench -p hio_bench --example bench -- --filter slab
cargo run --profile bench -p hio_bench --example bench -- --filter chan/mpsc8 --imp hio
cargo run --profile bench -p hio_bench --example bench -- --list
```

Binary ทดสอบใช้ compile profile `bench`: Cargo จะบังคับ `panic = "unwind"` สำหรับ target bench ส่วน profile `release` ใช้ `panic = "abort"`

`--filter` filter ตาม scenario name, `--imp` filter ตาม implementation name แบบ substring, ใช้ซ้อนได้ การ run implementation เดียวแยกสะดวกสำหรับใช้ร่วม `sample`, `profiling` `--exact` เปลี่ยนทั้งสองเป็น full string equality: บาง scenario name เป็น prefix ของ companion scenarios (`chan/rt_spsc_b100` กับ forced SC comparison `chan/rt_spsc_b100_sc`), substring filter จะเลือกสองแถวแน่นอน, process-level counting แยกไม่ได้เป็นแถว ต้องใช้ full string matching เพื่อเลือกแถวเดียว `--sec` ตั้ง target seconds ของ single timing sample, รับเฉพาะค่า 0.001 ถึง 1, ออกนอกขอบเขต error ออกทันที, ไม่ silently truncate; เมื่อไม่มี measurable test cases หลัง filter ก็ exit ด้วย non-zero code, และแนะนำให้ใช้ `--filter` กว้างขึ้น retry

ไฟล์รายงานที่ `--out` ระบุจะถูก rewrite ทุกครั้งที่ test case หนึ่งจบ หาก case ใดค้าง case ที่จบแล้วยังคงอยู่ในไฟล์ สามารถ merge กับผลที่ re-run ตามหมวดได้; เฉพาะ exit ปกติเท่านั้นที่แสดงว่าทั้งรอบสมบูรณ์ ตัวเก็บข้อมูลยังตัดสินว่าผล usable หรือไม่จาก exit code และ registry fingerprint

ประเมินผลและเรนเดอร์เอกสารแบบคลิกเดียว (รายการโฮสต์อยู่ใน array ที่ export ใน `~/.config/action/bench.js`; กรณีรัน `--local` เดี่ยวไม่จำเป็นต้องมี config นี้):

```sh
./bench/bench/bench.js                        # ทุกโฮสต์
./bench/bench/bench.js --local                # อัปเดตเฉพาะเครื่องนี้เท่านั้น (โดยค่าเริ่มต้นใช้ hostname)
./bench/bench/bench.js --local c1             # อัปเดตเฉพาะ cache ของเครื่อง c1 (หรือ --local --name c1)
./bench/bench/bench.js --host n1,sea          # รันใหม่เฉพาะโฮสต์ที่ระบุและรวม cache ที่มีอยู่ของโฮสต์อื่น
./bench/bench/bench.js --local c1 --offline   # --offline ใช้ร่วมกับโหมดใดก็ได้ ข้ามการ upload ขึ้น S3 และคงลิงก์ SVG ที่มีอยู่
./bench/bench/bench.js --render --offline     # รีเรนเดอร์กราฟและเอกสารจาก cache เท่านั้น
```

แต่ละโฮสต์ทำงานแยกกัน: หากโฮสต์ใดล้มเหลวจะไม่ส่งผลกระทบต่อโฮสต์อื่น และโฮสต์ที่ล้มเหลวจะไม่ใช้ผลลัพธ์เก่านำมา overwrite รายงานปัจจุบัน; การอัปเดตเฉพาะส่วน (`--local` / `--host`) จะคง cache ที่มีอยู่ของโฮสต์อื่นโดยค่าเริ่มต้นแล้วรวมผลสรุปหลังเรนเดอร์เสร็จ โฮสต์ Linux จะใช้ `glibc` แบบ native (`unknown-linux-gnu`) ในการ compile และ run การประเมินผลโดยค่าเริ่มต้น เพื่อหลีกเลี่ยงอิทธิพลของ allocator `musl` ต่อข้อมูล throughput หากมีโฮสต์ที่ล้มเหลว สคริปต์จะระบุสาเหตุการล้มเหลวหลังเรนเดอร์เสร็จแล้ว exit ด้วยโค้ดที่ไม่ใช่ศูนย์

## Process-level Evidence

`./tool/perfAudit.js` รวบรวม evidence ที่ steady-state median ตอบไม่ได้, output fixed ที่ `target/perf/<run_id>/<host>/`, ทำความสะอาด temp directory เมื่อ exit หรือรับ signal:

```sh
./tool/perfAudit.js hyperfine   # cold start: net/tcp_conn_rate และ fs/open_close
./tool/perfAudit.js asm --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js mca --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js strace --scene net/tcp_conn_rate --imp hio
```

`hyperfine` ใช้ `sync; echo 3 > /proc/sys/vm/drop_caches` เป็นคำสั่ง `--prepare` เป็นลำดับแรก หากเคอร์เนลปฏิเสธให้ fallback เป็น warmup ที่ยาวนานขึ้น; `asm` build artifact จาก `hio --bench audit_atomic` แล้วใช้ `objdump` extract machine code ของ symbol ที่ระบุ (เปลี่ยน target ได้ผ่าน `--package`/`--bench`/`--example`); `mca` ส่ง symbol เดียวกันให้ `llvm-mca` เพื่อ output ตาราง bottleneck; `strace` นับจำนวนครั้งที่เรียก system call ต่าง ๆ เช่น `epoll_wait`/`io_uring_enter`/`read`/`write`. `--runs` ตรวจสอบว่าต้องเป็นจำนวนเต็มบวก, `--warmup` ตรวจสอบว่าต้องเป็นจำนวนเต็มไม่ติดลบ, `--symbol` หลัง filter ด้วย comma แล้วต้องคง symbol ไว้อย่างน้อยหนึ่งตัว; เฉพาะ subcommand ที่ทำงานจริงเท่านั้นที่สร้าง output subdirectory ที่สอดคล้องกัน. เครื่องมือต้อง compile แบบ native บนเครื่องท้องถิ่น; host ระยะไกลยังไม่มี unified routing อยู่ตอนนี้ สามารถ SSH ไป execute สคริปต์นี้แบบ native บน target machine เองได้ (wrapper สำหรับ execution เช่น `tool/testRun.js` ยังไม่ได้นำเข้า `perfAudit.js`, จะเชื่อมต่อภายหลัง).

## Load-agnostic Per-unit Workload

`./tool/insBench.js` ใช้ `perf stat` นับว่า scenario หนึ่งทำงานกี่หน่วย, ไม่ใช่ measure ว่าจะใช้เวลากี่นาน: neighbor processes, turbo boost และ frequency cap จะดัน `ns_med` ไปหลายสิบเปอร์เซ็นต์ แต่ instruction count ไม่เปลี่ยน ดังนั้นใช้ tool นี้เพื่อ judge "การเปลี่ยนแปลงนั้นประหยัดจริงไหม", ใช้ `ns_med` เพื่อ judge "user รอนานเท่าไร"

```sh
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --repeat 3
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --base ./target/release/examples/bench
./tool/insBench.js --check
```

`perf stat` ครอบคลุมทั้งกระบวนการ benchmark: warm-up, calibration และ timing samples รันแถวเดียวกันทั้งหมด ดังนั้นเครื่องมือจะ reconstruct จำนวน units ที่กระบวนการ handle จริงจาก sampling structure ของ `hio_bench` (`iter`, `lat_iter`, `retry_cnt`) แล้วแปลงเป็น instructions ต่อ message (หรือต่อ byte, ต่อ op), cycles, branches, branch mispredictions และ L1 cache misses `--repeat` 取 median และให้ coefficient of variation ระหว่าง repeats; ภายใต้ build เดียวกันการวัดซ้ำของ instruction count มี variance น้อยมาก, ข้าม session จะ systematic bias เล็กน้อยเพราะสัดส่วน calibration staircase ต่างกัน `--base` ให้ baseline กับ binary ปัจจุบันวัดสลับเป็นรอบ ๆ ต้าน drift ได้ดีกว่าการรันแบบ sequential รอบเดียว

`--check` เรียกใช้การตรวจสอบตัวเองที่มีในตัว ทิศทาง: `TypedSelect` เป็นตัวห่อชนิดของ `Select` จำนวนคำสั่งต่อหน่วยของสองแถวควรตรงกันภายในค่าความคลาดเคลื่อนที่ยอมรับได้; หลังปรับเส้นทางการปลุกของซีเล็กเตอร์ให้เหมาะสม จำนวนคำสั่งและจำนวนรอบควรลดลงพร้อมกัน และควรเปลี่ยนแปลงไปในทิศทางเดียวกับ `ns_med`

Benchmark filter default เป็น substring matching, counting เป็น process-level, ดังนั้น measure ได้แถวเดียวต่อครั้ง: เมื่อ hit หลายแถว tool จะ auto switch เป็น `--exact` retry, error เฉพาะเมื่อ still ไม่สามารถเลือกได้, ไม่ใช่ให้ diluted wrong numbers เมื่อ `perf_event_paranoid` สูงเกินไป ก็ error ออก, ไม่ silently return 0

## ตัวชี้วัด

แต่ละรายการปรับเทียบจำนวนรอบซ้ำจนกว่าหนึ่งชุดจะเต็มหน้าต่างตัวอย่าง จากนั้นจับเวลา 15 ตัวอย่าง รายงานค่ามัธยฐาน ค่าเบี่ยงเบนสัมบูรณ์จากมัธยฐาน P05 P95 และดีเลย์ท้ายจาก P50 / P99 / P999 ที่ได้จากสำรวจปฏิบัติการเดี่ยว 128 ครั้งแยกต่างหาก เมื่อปฏิบัติการเดียวสั้นกว่าความละเอียดนาฬิกาของแพลตฟอร์ม การสำรวจจะจับเวลาบนปฏิบัติการในชุดครั้งละหลายครั้งอัตโนมัติแล้วคิดย้อนกลับ บันทึกเข้า `lat_iter` แบบรวมกลุ่ม เพื่อป้องกันไม่ให้ปฏิบัติการระดับนาโนวินาทีถูกควอนไทซ์เป็น 0 ในสถานการณ์ชุดคงที่ (เช่น สแกนไฟล์ทั้งไฟล์) ที่ไม่สามารถแยกปฏิบัติการเดี่ยวได้ ให้ใช้ค่าดีเลย์ท้ายบนของกลุ่มตัวอย่างทั้งชุดแทน และรักษาฟิลด์ให้ครบถ้วน (`lat_iter` มีค่าเป็น 0) อัตราการผลิตรายงานตามหน่วย `Work` : แถวไบต์ให้แบนด์วิดท์ แถวข้อความให้ msg/s แถวปฏิบัติการไม่แต่งอัตราไบต์ เมื่อค่าเบี่ยงเบนสัมบูรณ์ของตัวอย่างเกิน 10% ของมัธยฐาน หรือ P95 เกิน 1.5 เท่าของมัธยฐาน (การหยุดชะงักเป็นครั้งคราว) ทดสอบซ้ำได้สูงสุด 2 กลุ่ม แล้วเลือกกลุ่มที่ค่ากระจายต่ำกว่า บันทึกจำนวนครั้งทดสอบซ้ำไว้ในแถว เพื่อป้องกันไม่ให้การใช้งานชั่วขณะของเครื่องที่ใช้ร่วมกันทำให้องค์รวมคลาดเคลื่อน เมื่อมี hio implementation หลายตัวลงทะเบียนในสถานการณ์เดียวกัน องค์รวมจะเลือกอันที่เร็วที่สุดไปเปรียบกับคู่แข่งที่ดีที่สุด ความคืบหน้าส่งออกทาง stderr ส่วน stdout คงไว้เป็น JSON ล้วนสำหรับตัวรวบรวมอ่าน

สถานการณ์ช่องสื่อสารแบบบล็อกข้ามคอร์ อำนาจการจัดตารางเทรดอยู่ในมือระบบปฏิบัติการ กับการ build เดียวกันอาจลงตัวในสองรูปแบบการปลุกที่แตกต่างกันอย่างสม่ำเสมอ ค่ามัธยฐานต่อรอบจึงเปลี่ยนเป็นหลายเท่าตามไปด้วย ผลต่างไม่ถึง 2 เท่าไม่ควรตัดสินจากรอบเดียว ควรเก็บข้อมูลซ้ำหรือเพิ่มค่า `--sec` ก่อนแล้วค่อยเปรียบเทียบ

${ ./bench/detail.md }

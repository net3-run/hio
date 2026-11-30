# hio_bench

ชุดทดสอบเบนช์มาร์กข้ามรันไทม์ของคอมโพเนนต์ hio กลุ่ม `buf`, `slab`, `queue`, `spawn` (รวมการปลุกข้ามคอร์แบบ mesh และการ offload งานบล็อกกิ้ง), `timer`, `sync`, `signal`, `chan`, `net`, `fs`, `req`, `tls`, `dns`, `mock` ทั้ง 14 กลุ่มเบนช์มาร์กได้เชื่อมต่อเข้ากับอิมพลีเมชัน hio แล้ว เปรียบเทียบบนเครื่องเดียวกับคู่แข่ง

เครื่องเป้าหมายทุกเครื่องทำงานแบบ native บนฮาร์ดแวร์จริง ไม่ใช้ซิมูเลเตอร์แบบ heterogeneous แทน: เครื่องที่มีขีดความสามารถในการ compile จะ compile และ execute ที่เครื่องตนเอง ส่วนอุปกรณ์ pure execution (เช่น `6t`) ที่ระบุ `build: false` จะ cross-compile โดยเครื่อง build ที่ระบุใน `build.js` จากนั้นแจกจ่าย artifact ไปยังเครื่องจริงเพื่อ execute แบบ native ผลลัพธ์ถูกรวบรวมเป็น JSON ตามเครื่อง เมื่อ merge จะตรวจสอบ deterministic fingerprint สุดท้าย render เป็นบท performance ในเอกสาร

เครื่อง Linux ที่เคอร์เนลไม่รองรับ `io_uring` (เช่น `6t` บน Linux 4.9) สถานการณ์ `hio` ทุกอย่างจะทำงานผ่าน `epoll` fallback อัตโนมัติ; `compio` และ `monoio` จะถูก skip บนเครื่องนั้น ไม่กระทบ `parity` ของ Linux แถวที่ถูก skip จะไม่ปลอมเป็น 0 แต่จะติด `meta.skip_reason` ในผลลัพธ์ รายละเอียดในเอกสารแสดงว่า "ไม่適用" พร้อมเหตุผล ความล้มเหลวที่เปิดเผยในช่วง runtime ก็เสียหายแค่แถวเดียว: เมื่อ use case โยน error ในเธรดวัด (เช่น เคอร์เนลปฏิเสธ socket) เบนช์มาร์กเฟรมเวิร์กจะจับ panic นั้น บันทึกแถวทั้งหมดเป็น skip พร้อมเหตุผล แถวที่เหลือยังคงวัดต่อ การรวบรวมข้ามหลายเครื่องจะไม่ตกเป็นโมฆะเพียงเพราะปัญหาสภาพแวดล้อมที่จุดเดียว แถว Direct I/O จะวัดเป้าหมายจริงที่ directory ในช่วง register: directory ที่ `HIO_BENCH_DIRECT_DIR` ระบุมี priority และเป็น exclusive หากไม่ได้กำหนดจะ probe system temp directory, `/var/tmp` และ current directory ตามลำดับ; `O_DIRECT` (Linux) / `F_NOCACHE` (macOS) / `FILE_FLAG_NO_BUFFERING` (Windows) ผิดสำเร็จตัวใดตัวหนึ่งจะเป็น `reg.skip` ไม่เคย fallback เป็น page cache แบบเงียบๆ แล้วยังติดป้าย `direct = true` `compio` บน Linux reactor meta จะบันทึกเป็น `io_uring` ไม่ติดป้ายผิดเป็น `epoll` อีกต่อไป

## ความยุติธรรมและ metadata

แถวผลลัพธ์ทุกแถวมี `meta`: รุ่นของไลเบรารีอิมพลีเมชัน, compile features, จำนวนเธรดรันไทม์, reactor ชั้นล่าง (`io_uring` / `epoll` / `kqueue` / `iocp` / `hio_exec` / `none`), ว่ามี Direct I/O หรือไม่, ว่ามี SIMD หรือไม่, เหตุผล skip, และ summary ของ hardware tier ที่ hio runtime ใช้งานจริง `meta.profile`

`meta.profile` บันทึกค่า effective จริงที่ `Runtime::profile()` และ `Runtime::cap()` รายงาน, `preset` บันทึก tier ที่ request แยกต่างหาก field รวม `preset` (`balanced` / `latency` / `throughput` / `low_memory`), `page_byte` และ `io_align`, `perf_cpu_cnt` / `eff_cpu_cnt`, `max_blocking`, `sq_cap`, `poll_mode` และ `poll_us`, `net_busy_poll_us`, `napi`, รวมถึง capability bits `cap_sqpoll` / `cap_iopoll` / `cap_napi` เคอร์เนลที่ปฏิเสธหรือ downgrade `SqPoll` / `IoPoll` / NAPI จะปรากฏเป็น `interrupt` และ `napi = false` หลัง fallback ไม่เขียนค่าที่ request เป็นข้อเท็จจริง

ในเครื่องเดียว คำนวณ speedup ratio ภายในกลุ่มที่ `direct`, จำนวนเธรด, `preset`, `page_byte`, `poll_mode` / `poll_us`, `net_busy_poll_us`, `napi`, capability bits, `sq_cap` และ `max_blocking` ทั้งหมดเหมือนกัน ห้ามเอาแถว Direct I/O และ page cache, เธรดเดียวและหลายเธรด, หรือ hardware tier ต่างกันมาใส่ average เดียวกัน การสรุปข้ามเครื่อง merge ตาม intent key ที่ไม่ขึ้นกับเครื่อง (scenario, direct, จำนวนเธรด, preset, polling strategy, NAPI และ capability bits) `page_byte`, `sq_cap`, `max_blocking` มีผลเฉพาะใน fairness key ของเครื่องนั้น; ดังนั้นเครื่องที่ page size หรือ ring depth ต่างกันก็ยังสรุปเป็น geometric mean แถวเดียวได้ โดยไม่ถูกแยกเป็นกลุ่มที่ไม่บวกกันได้ คู่แข่งที่ไม่มี `profile` จะใช้ grouping ของแถว `hio` default ใน scenario เดียวกัน ทำให้ control group ยังคง valid; historical cache ที่ไม่มี `meta` เลยจะถูกจัดเข้ากลุ่ม old data แยกต่างหาก ไม่ปนกับ measured tier ใด `reqwest` และ `hyper` เป็นแถวแยก ไม่ merge เป็น high-level/low-level client เดียวกัน รายละเอียด raw เก็บแถวและ metadata ทั้งหมดไว้ เพื่อตรวจสอบตามเงื่อนไข

### Hardware Tier และ NAPI Comparison

`net/tcp_echo_64b` นอกจากแถว `hio` default แล้ว ยัง register อีกสามแถว tier comparison ชัดเจนและหนึ่งแถว NAPI comparison โดยทุกแถวใช้ implementation suffix แยกต่างหาก ดังนั้น row ID และ row semantics ของ default row เดิมไม่เปลี่ยนแปลง และไม่เข้า default average:

- `hio-latency`: `.preset(ProfilePreset::Latency)` ย่อช่วง tick ของ time wheel และทighter งบ in-flight; preset ไม่ derive โหมด polling。
- `hio-throughput`: `.preset(ProfilePreset::Throughput)` เพิ่มความลึกของ ring และขยาย in-flight budget
- `hio-lowmem`: `.preset(ProfilePreset::LowMemory)` ลดความลึกของ ring และขีดจำกัดบนของ blocking pool
- `hio-napi`: อ่าน tier จาก runtime probe, ตั้ง `napi = true` และให้ socket busy-poll budget โดย driver จะ register NAPI ในเวลา build จริง วัดเฉพาะบน Linux ที่เคอร์เนลยอมรับการ register (`Runtime::profile().napi` เป็น true) เท่านั้น; มิฉะนั้นแถวนั้นจะบันทึกเหตุผลผ่าน `meta.skip_reason` และแสดง "ไม่適用" ในรายละเอียด ไม่ทำให้รอบ assessment ทั้งหมดล้มเหลว

แถว comparison ข้างต้นแสดงเคียงข้างแถว `hio` default ในตารางรายละเอียด; geometric mean ใน overview คำนวณเฉพาะแถว default ที่อยู่ในกลุ่มเดียวกับคู่แข่ง แถว tier และ NAPI ไม่ปนใน default average

Overview ให้ geometric mean speedup ratio ของทุก scenario และ category ที่เปรียบเทียบได้ก่อน จากนั้น enumerate แถว hio implementation ที่เร็วที่สุด, คู่แข่งที่最优 และ median time ของทั้งสองฝ่ายต่อ scenario ผลจากเครื่องเดียวจะระบุชื่อเครื่องที่วัดชัดเจน ไม่ปลอมเป็น multi-host summary

NAPI ปิดโดย default, explicit tier กระทบเฉพาะแถว comparison เท่านั้น; default `RuntimeBuilder::new()` ยังคงใช้ tier `Balanced` row ID และ semantics ของ default row ไม่เปลี่ยนแปลง แถว comparison ใหม่จะเปลี่ยน registry fingerprint เมื่อ merge ผลลัพธ์ต้อง full re-run บนทุกเครื่องด้วย build เดียวกัน

${ ./bench/overview.md }

## สถานการณ์ทดสอบ

- `buf`: allocate/deallocate (4 ระดับ 64B~1MB), clone handle, range view, write fill `hio_buf` เปรียบเทียบกับ `Vec` และ `bytes` การ allocate, fetch จาก pool, range view และการ clone handle ของ `bytes`/`hio_buf` ไม่ย้าย byte รายงานเฉพาะ operations ต่อวินาที; เฉพาะ whole-block copy ของ `Vec` และ write fill ที่รายงาน byte rate
- `slab`: register/unregister slot และการ lookup hot-key `hio_slab` dense `Slab` เปรียบเทียบกับ `slab` ที่ไม่ทำ generation check; `GenSlab` ที่มี generation และ `PagedSlab` paged เปรียบเทียบกับ `slotmap` ที่ทำ generation check เช่นกัน overhead ของ protection layer เองและค่าใช้จ่ายที่คู่แข่งจ่ายสำหรับ generation safety แยกให้เห็นชัด
- `queue`: single-thread round-trip, cross-core single-producer single-consumer และ four-producer four-consumer fanout `SpscRing`, `MpmcRing`, `OneSpsc` capacity 1024 เปรียบเทียบกับ `ArrayQueue` ของ `crossbeam-queue`, single-producer single-consumer ring เปรียบเทียบกับ `rtrb` แยกต่างหาก; unbounded segmented `SpscSeg`, `MpmcSeg` เปรียบเทียบกับ `SegQueue`; cross-core scenario 65536 messages ต่อ batch วัดเวลาเป็น batch คงที่ ค่า single-call time และ tail latency ในตารางคือ batch time throughput แปลงเป็น messages ต่อวินาที cross-core batch ส่งงานเข้า resident worker pool เท่านั้น ไม่สร้างเธรดใหม่
- `spawn`: สร้างงานว่างและ join, yield round-trip, สร้างงาน batch 64, cross-core mesh remote wakeup, single และ 64-concurrent blocking offload `hio_exec` เปรียบเทียบกับ `tokio` (single-thread และ multi-thread), `smol`, `compio`, บน Linux มี `monoio` เพิ่ม; `spawn/remote_wake` ใช้ `hio_mesh::Sharded` round-robin ส่งงานระหว่างสี่ resident shard; `spawn/blocking_round` และ `spawn/blocking_batch64` ใช้ `hio_exec::spawn_blocking` เปรียบเทียบกับ `tokio::task::spawn_blocking` ทั้งสองฝั่งคง default blocking pool width ของ runtime ไว้ (hio default limit 16, tokio default 512) แถว multi-thread `tokio` ใช้ `tokio::spawn` ส่ง batch งานเข้า work-stealing worker threads จริง ไม่ใช่ spin บน `LocalSet`
- `timer`: sleep แล้ว cancel, batch expiry ของ concurrent sleeps ระดับพัน, timeout fast path ของ ready requests virtual clock scene (`timer/fire_batch_virtual`, hio และ tokio ที่ pause เวลา) และ real wall-clock scene (`timer/fire_batch`, runtimes อื่น) ใช้ scenario ID ต่างกัน รายงานจะไม่เอา clock สองแบบมา 비교 เดียวกัน; `Work::Op` batch count (batch × concurrency) ของแต่ละ scene คงที่ข้าม runtimes ทั้งหมด
- `sync`: mutex แบบไม่ contention, read-write lock shared read และ exclusive write, semaphore, oneshot, bounded mpsc, notification ping-pong `hio_sync` และ `tokio::sync` แต่ละตัวคู่กับ runtime ของตัวเอง เพื่อเปรียบเทียบ same-stack
- `signal`: ทุก round ส่ง signal ไปยังตัวเองและรอจน arrival วัด kernel delivery path รวม runtime wakeup path `hio_signal` ใช้ `SIGUSR1`, `tokio::signal` ใช้ `SIGUSR2` handler สองชุด共存ใน process เดียวกันได้; register scenario นี้เฉพาะ Unix เท่านั้น
- `chan`: blocking full matrix — capacity 1 (spsc) และ bound 100, unbounded × `spsc`, `mpsc` (1/2/4/8/16 producers), `mpmc` (2/4/8/16 symmetric fanout) พร้อม `select` (สามกลยุทธ์ polling/random/biased), weighted `multiplex`, ten-thousand guard wait group และ async oneshot; same-stack async comparison ทำงานบน tokio current thread คู่แข่งคือ `std`, `crossbeam-channel`, `flume`, `crossfire`, `kanal`, `async-channel` `hio_chan` ได้เชื่อมต่อแล้ว blocking batch producers/consumers เป็น resident process-level worker pool ใน batch ส่งงานเท่านั้น ไม่ `pthread_create` ต่อ round `chan/rt_*` มี same-stack async matrix เพิ่ม: `rt_spsc_b100`, `rt_mpsc4_b100`, `rt_mpmc4_b100`, `rt_select4_rr`, `rt_select4_typed_rr`, `rt_multiplex4`, `rt_oneshot`, `rt_spsc_local_b100`, `rt_mpsc4_local_b100`, park-dense `rt_spsc_park`, `rt_mpsc4_park` (capacity 1 ทุก message ต้อง park) และ forced asymmetric protocol comparison rows `rt_spsc_park_asym`, `rt_mpsc4_park_asym` (implementation name `hio-chan-asym`; ที่ capacity 1 `ASYNC_SC_MAX_BOUND` เลือก symmetric SC อยู่แล้ว comparison row ต้องบังคับอีกฝั่งเพื่อวัดราคา) และ throughput row's forced SC comparison `rt_spsc_b100_sc`, `rt_mpsc4_b100_sc` (implementation name ทั้งคู่ `hio-chan-sc`); จำนวน message, capacity และ producer/consumer topology สอดคล้องกับ blocking matrix row identity ของ blocking rows เดิมไม่เปลี่ยนแปลง `rt_select4_typed_rr` และ `rt_select4_rr` protocol และ parameters เดียวกัน เปลี่ยนเฉพาะ selector เป็น monomorphized `TypedSelect`; `rt_*_local_b100` ใช้ `!Send` local endpoint register เฉพาะ single-thread `HioCore`; park สองแถวและ throughput row's `_sc` comparison ร่วมกัน守住กฎ "small capacity ใช้ symmetric SC, large capacity และ unbounded ใช้ asymmetric" นี้ `./tool/benchGuard.js` ให้ regression threshold ที่ executable โดยใช้ median ratio ของสองค่า Competitor criteria: `hio_chan` async endpoints ทำงานบน `hio_exec`, `select` ใช้ `SelectMode::Rr`, `multiplex` ใช้ `Multiplex` ของสี่ independent ring, `oneshot` ใช้ native oneshot; `tokio` spsc/mpsc ใช้ `tokio::sync::mpsc`, `rt_select4_rr` และ `rt_multiplex4` เป็น `tokio::select!` ของสี่ independent channels ที่ rotate starting point (cancel-safe ไม่ drop message), `rt_oneshot` ใช้ `tokio::sync::oneshot`, `rt_mpmc4_b100` ถูก skip ด้วย `skip_reason` เพราะ mpsc receiver ไม่สามารถ clone ได้; `async-channel`, `kanal` และ `crossfire` ไม่มี native four-way async select/multiplex `rt_select4_rr`/`rt_multiplex4` ของพวกนั้นใช้สี่ independent bounded channels กับ fair `select` ที่ genuinely suspended (rotate starting point poll สี่ `recv` futures เมื่อทั้งสี่ not ready จะ register ทุก waker แล้ว return `Pending` ไม่ใช้ `try_recv` + `yield` แกล้ง blocking อีกต่อไป) `rt_oneshot` driven ด้วย independent send task ให้ receiver อย่างจริง; `async-channel`/`kanal` oneshot ใช้ `bounded(1)` จำลอง single handoff
- `net`: echo 64B, echo พร้อมกัน 64 connection, L4 proxy 4KiB, pipe stream 64KiB, อัตราการสร้าง connection, UDP ping-pong, UDP batch 64 packets, `net/udp_managed_64` (เปรียบเทียบการรับข้อมูลแบบ managed pool กับแบบ caller buffer บน loopback server เดียวกัน), Unix domain echo และ echo mesh 4 core เปรียบเทียบใน scenario เดียวกันระหว่าง `std::net`, `tokio`, `smol`, `compio` (Linux มี `monoio` เพิ่มเติม) กับ `hio_tcp`/`hio_udp`/`hio_uds`; `hio` reuse connection ข้าม batch, socket TCP ทั้งหมดเปิด `TCP_NODELAY`, `write_all` เต็ม, ตรวจ EOF `got == 0` และ cleanup ตอน close Scenario ที่ต้อง wake up peer ทุก round-trip หรือทุกครั้งที่ buffer เต็ม (echo connection เดียว, L4 proxy 4KiB, UDP ping-pong, UDP batch 64 packets และอัตราการสร้าง connection คือ `net/tcp_echo_64b`, `net/tcp_proxy_4k`, `net/udp_pingpong`, `net/udp_batch_64`, `net/tcp_conn_rate`) และ pipe stream scene สองรายการ (`net/tcp_pipe_64k`, `net/uds_echo_64k`) ให้ task ฝั่ง client และ server ใช้ runtime thread เดียวกัน สอดคล้องกับโมเดลฝั่งตรงข้ามของ `tokio`/`smol`/`compio` เพื่อไม่ให้รวม scheduling latency จาก cross-thread wake-up เข้าในต้นทุนการส่งข้อมูล echo 64 connection (`net/tcp_echo_multi_64`) และสองแถว managed/classic ของ `net/udp_managed_64` ยังคงให้ server อยู่บน runtime thread แยก: ทุกครั้งที่ client wake up จะมี in-flight operations หลายสิบรายการ การ wake up หนึ่งครั้งจึงถูกกระจายไปทั่ว batch ทั้งชุด `hio` ของ `net/tcp_echo_multi_64` ใช้ 2 thread (client 1 + server 1), `std` ใช้ thread หนึ่งต่อ connection รวม 64 thread แถวนี้วัดโมเดล async 1 core เท่านั้น ไม่ผสมผลกับโมเดลจำนวน core เท่ากัน แถว multi/proxy/udp-batch ที่ `compio`/`monoio` ยังไม่ implement ให้ระบุ `skip_reason` ว่าไม่適用ชัดเจน。
- `fs`: 64MiB sequential read (1MiB blocks), 4KiB random read (hot page cache), 64MiB sequential write (1MiB blocks), open/close file, 4×4KiB batch vector write, เพิ่มเติม hio-side 4KiB Direct random read, 4KiB Direct random write และ QD=16 high queue depth Direct read `std::fs`, `tokio::fs`, `smol::fs`, `compio::fs` และ `hio_fs` เปรียบเทียบ same-machine; buffers pre-allocate นอก timing loop และ reuse ข้าม batch, write target explicitly `truncate` temp files ถูก delete โดย RAII guard: write target release กับ use case, shared data file delete ทุกตัวเมื่อจบรอบทั้งหมด (รวม panic unwinding) `1m`, `4k` ในชื่อ scenario หมายถึง block length; sequential read และ sequential write แต่ละตัวย้าย 64MiB
- `req`: HTTP/1.1 และ HTTPS Keep-Alive connection reuse, 16 concurrent requests และ 64KiB response body, server เป็น resident นอก timing batch และ async `reqwest`/`hyper` clients ไม่ fallback เป็น blocking API Clients คือ `hio::req`, high-level async `reqwest` (`resp.bytes().await`) และ low-level `hyper 1.x` `hyper` มีสองแถว: tokio current-thread (`hyper-ct`) และ 4-worker multi-thread (`hyper-mt`) ใช้ same loopback server, same HTTP/1.1 connection reuse, same TLS provider (rustls + ring) และ disable session ticket; `reqwest` และ `hyper` ระบุแยก ไม่ merge รายงาน per-request wall-clock time (`ns_med`) และ requests ต่อวินาที, large response body rows นับเป็น byte throughput
- `tls`: TLS 1.3 full handshake (`tls/handshake_full`), session resumption handshake (`tls/handshake_resume`), 4KiB echo, 16MiB one-way stream `hio_tls` ทำงานบน `hio_tcp` เปรียบเทียบกับ `tokio-rustls`; server ใช้ independent thread และ runtime, full handshake group disable session tickets, resumption group server issue tickets, client reuse same session storage; echo และ one-way stream reuse hot connections ข้าม batch หลัง batch แรก establish connections, วัดเฉพาะ transfer ไม่混 handshake เข้าทุก sample ทุก sockets enable `TCP_NODELAY`
- `dns`: static record hit, loopback UDP full-chain query, 64 concurrent same-name query และ pure codec micro-benchmark `hio_dns` เปรียบเทียบกับ minimal `tokio` baseline: hit scenario ใช้ bare hash table เป็น lower bound, query scenario ปิด cache วัดเฉพาะ encoding, send/receive และ decoding overhead จริง; `dns/singleflight_64` ยืนยันว่า hio merge 64 waiters เป็น single in-flight query, tokio baseline ส่ง 64 datagrams `dns/codec_encode_query` และ `dns/codec_decode_reply_a4` ใช้ same name และ same four A record messages, เปรียบเทียบ `hio_dns` stack codec กับ `hickory-proto` 0.25 `hickory-resolver` จะ introduce complete async DNS stack ชุดที่สองที่มี cache/transport/singleflight defaults ต่างกันมาก จึงยังไม่ได้เชื่อมต่อ
- `mock`: `hio_mock` full-chain echo regression และ chaos overhead multiplier, ไม่มีคู่แข่ง

## การเชื่อมต่อเข้ากับการประเมิน

trait เป็น integration surface: sync scenarios implement `SyncCase`, async scenarios เขียนครั้งเดียวบน `Drive` adapter, instantiate สำหรับทุก runtime, channel libraries implement `ChanLib` (blocking), `MpmcLib` (multi-consumer) หรือ shared `RtLib` (async endpoint, blocking และ `rt` matrix ใช้ shared flavour เดียว ไม่ maintain สอง份) คู่แข่ง trim แยกตาม `bench-库名` feature, `bench` feature รวมทั้งหมด; `monoio` compile เฉพาะ Linux `bench-monoio` feature, ไม่เข้า Darwin/Windows dependency graph

การทำซ้ำเพื่อพัฒนาอย่างรวดเร็วบนเครื่องนี้:

```sh
cargo run --profile bench -p hio_bench --example bench -- --filter slab
cargo run --profile bench -p hio_bench --example bench -- --filter chan/mpsc8 --imp hio
cargo run --profile bench -p hio_bench --example bench -- --list
```

ไบนารีทดสอบประสิทธิภาพใช้โปรไฟล์คอมไพล์ `bench`: ค่า `panic = "unwind"` ของโปรไฟล์นี้สอดคล้องกับไลบรารีมาตรฐานที่คอมไพล์ล่วงหน้า ส่วนโปรไฟล์ `release` ที่ใช้ `immediate-abort` จำเป็นต้อง rebuild `core`

`--filter` filter ตาม scenario name, `--imp` filter ตาม implementation name แบบ substring, ใช้ซ้อนได้ การ run implementation เดียวแยกสะดวกสำหรับใช้ร่วม `sample`, `profiling` `--exact` เปลี่ยนทั้งสองเป็น full string equality: บาง scenario name เป็น prefix ของ companion scenarios (`chan/rt_spsc_b100` กับ forced SC comparison `chan/rt_spsc_b100_sc`), substring filter จะเลือกสองแถวแน่นอน, process-level counting แยกไม่ได้เป็นแถว ต้องใช้ full string matching เพื่อเลือกแถวเดียว `--sec` ตั้ง target seconds ของ single timing sample, รับเฉพาะค่า 0.001 ถึง 1, ออกนอกขอบเขต error ออกทันที, ไม่ silently truncate; เมื่อไม่มี measurable test cases หลัง filter ก็ exit ด้วย non-zero code, และแนะนำให้ใช้ `--filter` กว้างขึ้น retry

Report file ที่ `--out` ระบุจะถูก rewrite ทุกครั้งเมื่อ finish use case หนึ่ง เมื่อ use case ตัวเดียว hang, use cases ที่เสร็จแล้วยังคงอยู่ในไฟล์, สามารถ merge กับผล category re-run; เฉพาะ exit ปกติเท่านั้นที่หมายถึง full round, collector ยัง judge result usability ด้วย exit code และ registry fingerprint

Multi-host real-machine evaluation (host list อยู่ใน export array ของ `~/.config/action/bench.js`):

```sh
bunx rs.bench            # โฮสต์ทั้งหมด
bunx rs.bench -H local   # เฉพาะเครื่องนี้
```

การประเมินและเรนเดอร์เอกสารด้วยคำสั่งเดียว (รวมการตรวจสอบฟิงเกอร์พรินต์ การอัปโหลด SVG และการเรนเดอร์ซ้ำแบบออฟไลน์):

```sh
./bench/bench/bench.js                 # ทุกเครื่อง
./bench/bench/bench.js --local         # เฉพาะเครื่องนี้
./bench/bench/bench.js --host n1,sea   # เครื่องที่ระบุ
./bench/bench/bench.js --render --offline
```

แต่ละ host รันอิสระ: host ใดล้มเหลวไม่กระทบ host อื่น, host ที่ล้มเหลวจะไม่แสดงผลเก่าในรายงาน; สคริปต์จะไล่รายชื่อสาเหตุการล้มเหลวหลัง render เสร็จแล้ว exit ด้วย code ต่างจากศูนย์

## Process-level Evidence

`./tool/perfAudit.js` รวบรวม evidence ที่ steady-state median ตอบไม่ได้, output fixed ที่ `target/perf/<run_id>/<host>/`, ทำความสะอาด temp directory เมื่อ exit หรือรับ signal:

```sh
./tool/perfAudit.js hyperfine   # cold start: net/tcp_conn_rate และ fs/open_close
./tool/perfAudit.js asm --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js mca --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js strace --scene net/tcp_conn_rate --imp hio
```

`hyperfine` เลือกใช้ `sync; echo 3 > /proc/sys/vm/drop_caches` เป็น `--prepare`, เมื่อเคอร์เนลปฏิเสธจะ degrade เป็น longer warmup; `asm` build `hio --bench audit_atomic` artifact แล้วใช้ `objdump` extract machine code ของ specified symbols (ใช้ `--package/--bench/--example` เปลี่ยน target ได้); `mca` ส่ง same symbol ให้ `llvm-mca` ออก bottleneck table; `strace` นับ system call counts ของ `epoll_wait`/`io_uring_enter`/`read`/`write` ฯลฯ `--runs` validate เป็น positive integer, `--warmup` validate เป็น non-negative integer, `--symbol` comma-filtered ต้องเหลืออย่างน้อยหนึ่ง symbol; เฉพาะ subcommands ที่ run จริงเท่านั้นที่สร้าง corresponding output subdirectories เครื่องมือต้องการ local native compilation; remote hosts ปัจจุบันยังไม่มี unified routing, สามารถ run script นี้แบบ native บน target machine ผ่าน SSH ได้เอง (`tool/testRun.js` etc run wrappers ยังไม่ได้ integrate กับ `perfAudit.js`, จะต่อภายหลัง)

## Load-agnostic Per-unit Workload

`./tool/insBench.js` ใช้ `perf stat` นับว่า scenario หนึ่งทำงานกี่หน่วย, ไม่ใช่ measure ว่าจะใช้เวลากี่นาน: neighbor processes, turbo boost และ frequency cap จะดัน `ns_med` ไปหลายสิบเปอร์เซ็นต์ แต่ instruction count ไม่เปลี่ยน ดังนั้นใช้ tool นี้เพื่อ judge "การเปลี่ยนแปลงนั้นประหยัดจริงไหม", ใช้ `ns_med` เพื่อ judge "user รอนานเท่าไร"

```sh
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --repeat 3
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --base ./target/release/examples/bench
./tool/insBench.js --check
```

`perf stat` ครอบคลุม whole benchmark process: warmup, calibration และ timing samples ล้วน run เดียวกัน ดังนั้น tool reconstruct actual units ที่ process ประมวลผลตาม sampling structure ของ `hio_bench` (`iter`, `lat_iter`, `retry_cnt`), จากนั้นแปลงเป็น instruction count, cycle count, branch count, branch misprediction และ L1 miss ต่อ message (หรือต่อ byte, ต่อ operation) `--repeat` take median และให้ inter-repeat coefficient of variation: instruction count variation ภายใน build เดียวปกติต่ำกว่า 1%, cross-session จาก calibration ladder proportion ต่างกัน อาจมี systematic deviation ประมาณ 2% `--base` ให้ baseline และ current binary วัดสลับกันต่อ round, ต้าน drift ได้ดีกว่า single-round sequential run

`--check` รัน built-in self-validation ทิศทาง: monomorphic `TypedSelect` ต้องทำงานน้อยกว่า heterogeneous `Select` (local 409.7 เทียบ 452.0 instructions/message, ratio 0.907) ผลประโยชน์ที่ทราบ: ก่อนและหลัง selector wakeup fix, สอง binaries สลับกันสามรอบ, instruction count ลดจาก 541–553 เป็น 458–462 (−16.6%), cycle count −19.0%, same direction กับ `ns_med` −23%; same build repeat coefficient of variation 0.02%–1.1%

Benchmark filter default เป็น substring matching, counting เป็น process-level, ดังนั้น measure ได้แถวเดียวต่อครั้ง: เมื่อ hit หลายแถว tool จะ auto switch เป็น `--exact` retry, error เฉพาะเมื่อ still ไม่สามารถเลือกได้, ไม่ใช่ให้ diluted wrong numbers เมื่อ `perf_event_paranoid` สูงเกินไป ก็ error ออก, ไม่ silently return 0

## ตัวชี้วัด

แต่ละรายการปรับเทียบจำนวนรอบซ้ำจนกว่าหนึ่งชุดจะเต็มหน้าต่างตัวอย่าง จากนั้นจับเวลา 15 ตัวอย่าง รายงานค่ามัธยฐาน ค่าเบี่ยงเบนสัมบูรณ์จากมัธยฐาน P05 P95 และดีเลย์ท้ายจาก P50 / P99 / P999 ที่ได้จากสำรวจปฏิบัติการเดี่ยว 128 ครั้งแยกต่างหาก เมื่อปฏิบัติการเดียวสั้นกว่าความละเอียดนาฬิกาของแพลตฟอร์ม การสำรวจจะจับเวลาบนปฏิบัติการในชุดครั้งละหลายครั้งอัตโนมัติแล้วคิดย้อนกลับ บันทึกเข้า `lat_iter` แบบรวมกลุ่ม เพื่อป้องกันไม่ให้ปฏิบัติการระดับนาโนวินาทีถูกควอนไทซ์เป็น 0 ในสถานการณ์ชุดคงที่ (เช่น สแกนไฟล์ทั้งไฟล์) ที่ไม่สามารถแยกปฏิบัติการเดี่ยวได้ ให้ใช้ค่าดีเลย์ท้ายบนของกลุ่มตัวอย่างทั้งชุดแทน และรักษาฟิลด์ให้ครบถ้วน (`lat_iter` มีค่าเป็น 0) อัตราการผลิตรายงานตามหน่วย `Work` : แถวไบต์ให้แบนด์วิดท์ แถวข้อความให้ msg/s แถวปฏิบัติการไม่แต่งอัตราไบต์ เมื่อค่าเบี่ยงเบนสัมบูรณ์ของตัวอย่างเกิน 10% ของมัธยฐาน หรือ P95 เกิน 1.5 เท่าของมัธยฐาน (การหยุดชะงักเป็นครั้งคราว) ทดสอบซ้ำได้สูงสุด 2 กลุ่ม แล้วเลือกกลุ่มที่ค่ากระจายต่ำกว่า บันทึกจำนวนครั้งทดสอบซ้ำไว้ในแถว เพื่อป้องกันไม่ให้การใช้งานชั่วขณะของเครื่องที่ใช้ร่วมกันทำให้องค์รวมคลาดเคลื่อน เมื่อมี hio implementation หลายตัวลงทะเบียนในสถานการณ์เดียวกัน องค์รวมจะเลือกอันที่เร็วที่สุดไปเปรียบกับคู่แข่งที่ดีที่สุด ความคืบหน้าส่งออกทาง stderr ส่วน stdout คงไว้เป็น JSON ล้วนสำหรับตัวรวบรวมอ่าน

สถานการณ์ช่องสื่อสารแบบบล็อกข้ามคอร์ อำนาจการจัดตารางเทรดอยู่ในมือระบบปฏิบัติการ กับการ build เดียวกันอาจลงตัวในสองรูปแบบการปลุกที่แตกต่างกันอย่างสม่ำเสมอ ค่ามัธยฐานต่อรอบจึงเปลี่ยนเป็นหลายเท่าตามไปด้วย ผลต่างไม่ถึง 2 เท่าไม่ควรตัดสินจากรอบเดียว ควรเก็บข้อมูลซ้ำหรือเพิ่มค่า `--sec` ก่อนแล้วค่อยเปรียบเทียบ

${ ./bench/detail.md }

# hio_bench

ຮຸ່ນ benchmark ປະຕິບັດງານຂ້າມ runtime ຂອງ hio. ກຸ່ມ benchmark 14 ກຸ່ມ — `buf`, `slab`, `queue`, `spawn` (ລວມການ wake ຕ້ອງ core mesh ແລະ blocking offload), `timer`, `sync`, `signal`, `chan`, `net`, `fs`, `req`, `tls`, `dns`, `mock` — ທັງໝົດແລ້ວເຊື່ອມ hio ແລ້ວ, ປຽບທຽບກັບຜູ້ສ່ວນຂອງແຂ່ງຂັນຢູ່ເຮືອກວມດຽວກັນ.

ເຮືອກວມ target ທຸກໜ່ວຍ ຈະດັ່ງງານເປັນທາງທ້ອງຖິ່ນເທິ hardware ຈິງ, ບໍ່ໃຊ້ simulator ຊະນິດຕ່າງກັນແທນ: ເຮືອກວມທີ່ມີຄວາມສາມາດ compile ຈະ compile ແລະ ປັບແປ່ກຳເນີດຢູ່ເຮືອກວມເອງ, ເຄື່ອນທີ່ pure-runtime ທີ່ມີ `build: false` (ເຊັ່ນ `6t`) ຈະຖືກ cross-compile ໂດຍ build machine ທີ່ `build.js` ກຳນົດ, ຜະລິດຕະພັນຈະແຈກສູ່ເຮືອກວມຈິງແລ້ວປັບແປ່ກຳເນີດເປັນທາງທ້ອງຖິ່ນ. ຜົນຈະຖືກເຊກກັບແຕ່ລະເຮືອກວມເປັນ JSON, ເມື່ອລວມກັນຈະຢ່າງໃຈ deterministic fingerprint, ສຸດທ້າຍຈະແຈກສູ່ເປັນໂຄງສ້າງປະຕິບັດງານໃນເອກະສານ.

ເຮືອກວມ Linux ຖ້າ kernel ບໍ່ຮອງຮັບ `io_uring` (ເຊັ່ນ Linux 4.9 ຂອງ `6t`), ສະເໜີ hio ທຸກລາຍການຈະດັ່ງງານຜ່າ `epoll` fallback ທີ່ເອັດຕະໂນມັດ; `compio` ແລະ `monoio` ຈະ skip ທີ່ເຮືອກວມນີ້, ບໍ່ສຽງໃສ່ `parity` ຂອງ Linux. ລາຍການທີ່ skip ຈະບໍ່ຖືກແຈກສູ່ເປັນ 0, ແຕ່ຈະແທ້ໂຕມາດ້ວຍ `meta.skip_reason` ໃນຜົນ, ລັບງານເອກະສານຈະສະແດງເປັນ "ບໍ່ເຊື່ອມຮວມ" ແລະ ໃຫ້ສາເຫດ. ບັນຫາທີ່ສະແດງຜ່ານຂະນະປັບແປ່ກຳເນີດກໍ່ຈະສູນເສຍພຽງ 1 ລາຍການ: ເມື່ອ test case ຕັ້ງ panic ໃນ thread ວັດແທກ (ເຊັ່ນ kernel ຍ້າກ socket), ຮຸ່ນ benchmark ຈະ capture panic ດັ່ງກ່າວ, ລູກທະບຮົບແທ້ລາຍການເປັນ skip ແລະ ຂຽນສາເຫດ, ລາຍການອື່ນຈະວັດແທກຕໍ່, ການຊອກເອົາຜົນຫຼາຍເຮືອກວມຈະບໍ່ລົດເຫມົ່ງຍ້ອນບັນຫາໜຶ່ງສ່ວນ. ລາຍການ Direct I/O ຈະວັດແທກຕາມໜ້າຈິ່ງ target ໃນຂັ້ນ register: ໜ້າຈິ່ງທີ່ `HIO_BENCH_DIRECT_DIR` ກຳນົດຈະຖືກໃຊ້ລ່ວງຂ້າງຕົ້ນແລະເອກະສານດຽວ, ຖ້າບໍ່ຕັ້ງຈະສອດເບິ່ງ system temp dir, `/var/tmp` ແລະ ໜ້າຈິ່ງປັດຈຸບັນຕາມລໍ່; ຖ້າ `O_DIRECT` (Linux) / `F_NOCACHE` (macOS) / `FILE_FLAG_NO_BUFFERING` (Windows) ຊ້າຍໃດໜຶ່ງ fail ຈະ `reg.skip`, ບໍ່ເຄີຍຖອຍເພດເຂົ້າ page cache ແລ້ວຍັງຕັ້ງໜ້າ `direct = true`. Linux reactor meta ຂອງ `compio` ຈະຖືກບັນທຶກເປັນ `io_uring`, ບໍ່ເຄີຍຕັ້ງໜ້າຜິດເປັນ `epoll` ອີກ.

## ຄວາມທ້ຽມທ່າ ແລະ metadata

ລາຍການຜົນທຸກລາຍການຈະແທ້ໂຕມາດ້ວຍ `meta`: ເວີ້ນຂອງ library ການຈັດການ, compile features, ຈຳນວນ thread ຂອງ runtime, reactor ລຸ່ມລ່ວງ (`io_uring` / `epoll` / `kqueue` / `iocp` / `hio_exec` / `none`), ວ່າມີ Direct I/O ຫຼືບໍ່, ວ່າມີ SIMD ຫຼືບໍ່, ສາເຫດ skip, ແລະ ສະຫຼຸບ hardware tier ທີ່ hio runtime ສະທ້ອຍໃຊ້ຈິງ `meta.profile`.

`meta.profile` ບັນທຶກຄ່າທີ່ສະທ້ອຍໃຊ້ຈິງທີ່ `Runtime::profile()` ແລະ `Runtime::cap()` ສະແດງ, `preset` ຈະບັນທຶກ tier ທີ່ຖືກຮ້ອງຫາສະເພາະ. ຕົວເລກລວມມັດ `preset` (`balanced` / `latency` / `throughput` / `low_memory`), `page_byte` ແລະ `io_align`, `perf_cpu_cnt` / `eff_cpu_cnt`, `max_blocking`, `sq_cap`, `poll_mode` ແລະ `poll_us`, `net_busy_poll_us`, `napi`, ແລະ capability bits `cap_sqpoll` / `cap_iopoll` / `cap_napi`. `SqPoll` / `IoPoll` / NAPI ທີ່ kernel ຍ້າກ ຫຼື ຫຼຸດລະດັບ ຈະສະແດງຜ່າ tier ທີ່ເຊື່ອມຮວມ ແລະ `napi = false`, ຈະບໍ່ຕັ້ງຄ່າທີ່ຮ້ອງຫາເປັນຄ່າຈິງ.

ໃນເຮືອກວມດຽວກັນຈະຄຳນວນ speedup ນິດພາຍໃນກຸ່ມທີ່ `direct`, ຈຳນວນ thread, `preset`, `page_byte`, `poll_mode` / `poll_us`, `net_busy_poll_us`, `napi`, capability bits, `sq_cap` ແລະ `max_blocking` ທັງໝົດເທົ່າກັນກ່ອນ, ຫ້າມນຳ Direct I/O ແລະ page cache, ງ່າງ thread ດຽວ ແລະ ຫຼາຍ thread, ຫຼື hardware tier ຕ່າງກັນ ເຂົ້າລວມຄຳນວນດຽວກັນ. ເມື່ອລວມຫຼາຍເຮືອກວມຈະ merge ຕາມ intent key ທີ່ບໍ່ກ່ຽວກັບເຮືອກວມ (scene, direct, ຈຳນວນ thread, preset, ນິດ poll, NAPI ແລະ capability bits), `page_byte`, `sq_cap`, `max_blocking` ສະທ້ອຍໃຊ້ພາຍໃນ fairness key ຂອງເຮືອກວມເອງ; ດັ່ງນັ້ນເຮືອກວມທີ່ຕ່າງ page size ຫຼື ring depth ກັນກໍ່ຈະເຮັດ geometric mean ໃດໜຶ່ງໄດ້, ບໍ່ຖືກແບ່ງເປັນຫຼາຍກຸ່ມທີ່ບໍ່ສາມາດລວມກັນໄດ້. ລາຍການຂອງຜູ້ສ່ວນທີ່ບໍ່ມີ `profile` ຈະຖືກຈັດຢູ່ໃນກຸ່ມດຽວກັບລາຍການ hio ເອັດຕະໂນມັດຂອງ scene ດຽວ, ເພື່ອໃຫ້ control group ຍັງສະທ້ອຍ; ຂໍ້ມູນ cache ທີ່ບໍ່ມີ `meta` ແທ້ໂຕຈະຖືກຈັດເປັນກຸ່ມຂໍ້ມູນເກີນດຽວ, ບໍ່ລວມກັບ tier ໃດໆ. `reqwest` ແລະ `hyper` ຈະແຕກຕ່າງກັນແທ້ໂຕ, ບໍ່ລວມເປັນ high-level/low-level client ດຽວກັນ. ລັບງານເອກະສານຈະຮັກສາລາຍການທັງໝົດ ແລະ metadata, ເພື່ອໃຫ້ກວດກາຕາມເງື່ອນໄຂໄດ້ງ່າຍ.

### Hardware tier ແລະ NAPI ຕົວປຽບ

`net/tcp_echo_64b` ນອກຈາກລາຍການ hio ເອັດຕະໂນມັດແລ້ວ, ຍັງ register ຕື່ມ 3 tier ຕົວປຽບຕົກແທ້ ແລະ 1 ຕົວປຽບ NAPI, ທັງໝົດໃຊ້ suffix ຂອງການຈັດການແຕກຕ່າງກັນ, ດັ່ງນັ້ນ ID ຂອງລາຍການເອັດຕະໂນມັດ ແລະ ຄວາມໝາຍຂອງລາຍການ ບໍ່ປ່ຽນ, ແລະ ບໍ່ຈະເຂົ້າໄປໃນການລວມເອັດຕະໂນມັດ:

- `hio-latency`: `.preset(ProfilePreset::Latency)`, ຫຼຸດຫວ່າງຂອງ time wheel ແລະ ແຕະ in-flight budget; preset ບໍ່ຢ່າງຈາກ poll mode.
- `hio-throughput`: `.preset(ProfilePreset::Throughput)`, ຕື້ມ ring depth ແລະ ກ້າວໃຊ້ງ່າງ.
- `hio-lowmem`: `.preset(ProfilePreset::LowMemory)`, ຫຼຸດ ring depth ແລະ blocking pool ceiling.
- `hio-napi`: ວາງ tier ຂອງ runtime ທີ່ probe, ຕັ້ງ `napi = true` ແລະ ໃຫ້ socket busy-poll budget, ໂດຍ driver ຈະ register NAPI ໃນເວລາ build. ວັດແທກພຽງແຕ່ Linux ແລະ kernel ຮັບ register (`Runtime::profile().napi` ເປັນ true); ຖ້າບໍ່ ລາຍການນີ້ຈະບັນທຶກສາເຫດໃນ `meta.skip_reason` ແລະ ສະແດງເປັນ "ບໍ່ເຊື່ອມຮວມ" ໃນລັບງານ, ຈະບໍ່ໃຫ້ທຸກຮອບການວັດແທກ fail.

ລາຍການປຽບຂ້າງເທິງຈະສະແດງຢູ່ລັບງານຂ້າງລາຍການ hio ເອັດຕະໂນມັດ; ຂໍ້ມູນລວມ geometric mean ຈະຄຳນວນພຽງແຕ່ລາຍການເອັດຕະໂນມັດທີ່ຢູ່ໃນກຸ່ມດຽວກັບຜູ້ສ່ວນ, tier ແລະ NAPI ບໍ່ຈະຖືກແປກເຂົ້າ.

ຂໍ້ມູນລວມຈະໃຫ້ geometric mean speedup ຂອງ scene ແລະ ກຸ່ມທັງໝົດທີ່ປຽບທຽບໄດ້ກ່ອນ, ຕໍ່ໄປຈະລາຍລາຍການແຕ່ລະ scene ຂອງ hio ທີ່ໄວສຸດ, ຜູ້ສ່ວນດີສຸດ ແລະ ເວລາ median ຂອງທັງສອງ. ຜົນຈາກເຮືອກວມໜຶ່ງເທົ່ານັ້ນຈະບັນທຶກຊື່ເຮືອກວມທີ່ວັດແທກໄວ້, ບໍ່ເຮັດໃຫ້ເບິ່ງຄືເປັນຫຼາຍເຮືອກວມ.

NAPI ເອັດຕະໂນມັດປິດ, tier ທີ່ຕັ້ງແທ້ກໍ່ສະທ້ອຍໃຊ້ພໍ່ລາຍການປຽບພຽງ; ເອັດຕະໂນມັດ `RuntimeBuilder::new()` ຍັງໃຊ້ tier `Balanced`, ID ແລະ ຄວາມໝາຍຂອງລາຍການເອັດຕະໂນມັດບໍ່ປ່ຽນ. ລາຍການປຽບທີ່ເພີ່ມຈະປ່ຽນ registry fingerprint, ເມື່ອລວມຜົນຕ້ອງໃຫ້ທຸກເຮືອກວມວັດແທກທັງໝົດໃໝ່ຂາມ build ດຽວກັນ.

${ ./bench/overview.md }

## ແຜ່ນກ່າວ

- `buf`: ແຕ່ງແລະຫຼຸດ (4 tier 64B～1MB), handle clone, range view, ຂຽນໃສ່ buffer. `hio_buf` ປຽບທຽບກັບ `Vec` ແລະ `bytes`. ການແຕ່ງ, ເອົາ pool, range view ແລະ handle clone ຂອງ `bytes`/`hio_buf` ບໍ່ຍ້າຍ byte, ສະແດງພຽງ ops/s; ມີພຽງ `Vec` bulk copy ແລະ ຂຽນໃສ່ buffer ທີ່ສະແດງ byte rate.
- `slab`: slot register ແລະ unregister ແລະ hot key lookup. `hio_slab` dense `Slab` ປຽບທຽບກັບ `slab` ທີ່ບໍ່ມີ generation check; `GenSlab` ທີ່ມີ generation ແລະ `PagedSlab` ວາງ page ຈະປຽບທຽບກັບ `slotmap` ທີ່ກວດ generation ເທົ່າກັນ, overhead ຂອງ protection layer ເອງ ແລະ overhead ທີ່ຜູ້ສ່ວນຕ້ອງຊຳລະເພື່ອ generation safety ຈະເຫັນໄດ້ແຕ່ກະ.
- `queue`: ຕາບທາງ single-thread, SPSC ຕ້ອງ core ແລະ 4P4C fan-out. `SpscRing`, `MpmcRing`, `OneSpsc` ທີ່ມີ capacity 1024 ປຽບທຽບກັບ `ArrayQueue` ຂອງ `crossbeam-queue`, SPSC ring ຍັງປຽບທຽບກັບ `rtrb`; unbounded segmented `SpscSeg`, `MpmcSeg` ປຽບທຽບກັບ `SegQueue`; ສະເໜີຕ້ອງ core ມີ 65536 ຂໍ້ຄວາມຕໍ່ batch, ວັດແທກຕາມ batch ທີ່ກຳນົດ, ເວລາ per-op ແລະ tail latency ໃນຕາະແມ່ນເວລາຂອງ batch ດຽວ, throughput ຖືກຄຳນວນເປັນ msgs/s. ຕ້ອງ core batch ຈະໂດຍງານ work pool ທີ່ປະຈຳພຽງ, ບໍ່ build thread ໃໝ່.
- `spawn`: ຕັ້ງ idle task ແລະ join, yield round-trip, 64 task batch, cross-core mesh remote wake, single ແລະ 64 concurrent blocking offload. `hio_exec` ປຽບທຽບກັບ `tokio` (single-thread ແລະ multi-thread), `smol`, `compio`, ຢູ່ Linux ມີ `monoio` ຕື່ມ; `spawn/remote_wake` ໂດຍ `hio_mesh::Sharded` ໃສ່ 4 shard ທີ່ປະຈຳ; `spawn/blocking_round` ແລະ `spawn/blocking_batch64` ໂດຍ `hio_exec::spawn_blocking` ປຽບທຽບກັບ `tokio::task::spawn_blocking`, ທັງສອງເບ້ນຮັກສາ default blocking pool width ຂອງ runtime (hio default limit 16, tokio default 512). ລາຍການ multi-thread `tokio` ໂດຍ `tokio::spawn` ໃສ່ batch task ໄປ work-stealing worker thread ຈິງ, ບໍ່ໂດຍງານ `LocalSet` ສະເພາະ.
- `timer`: sleep assemble ແລ້ວ cancel, 1000 concurrent sleep batch fire, timeout fast path ຂອງ ready request. Virtual clock scene (`timer/fire_batch_virtual`, hio ແລະ tokio ທີ່ pause ເວລາ) ແລະ real wall clock scene (`timer/fire_batch`, runtime ອື່ນ) ໃຊ້ scene ID ຕ່າງກັນ, ສະເພີ້ວຈະບໍ່ນຳ clock ທັງສອງເຂົ້າປຽບທຽບດຽວ; `Work::Op` batch count (batch × concurrent) ຂອງແຕ່ລະ scene ຈະຮັກສາໃຫ້ເທົ່າກັນໃນ runtime ທັງໝົດ.
- `sync`: uncontended mutex, rwlock shared read ແລະ exclusive write, semaphore, oneshot, bounded mpsc, notification ping-pong. `hio_sync` ແລະ `tokio::sync` ຈະປຽບທຽບໃນ same-stack runtime ຂອງມັນເອງ.
- `signal`: ແຕ່ລະຮອບຈະ send signal ໃຫ້ຕົນເອງ 1 ຄັ້ງ ແລະ ຢາກກະຈັດ, ວັດແທກ kernel delivery ແລະ runtime wake path. `hio_signal` ໃຊ້ `SIGUSR1`, `tokio::signal` ໃຊ້ `SIGUSR2`, ສອງ handler ສາມາດຢູ່ດຽວກັນໃນ process ເດືອ; ທຳມະສິດ Unix ຈະ register scene ນີ້.
- `chan`: blocking full matrix — capacity 1 (spsc) ແລະ bound 100, unbounded × `spsc`, `mpsc` (1/2/4/8/16 producer), `mpmc` (2/4/8/16 symmetric fan-out), ແຕ່ງ `select` (3 strategy: round-robin/random/biased), weighted `multiplex`, 10000 guard wait group ແລະ async oneshot; same-stack async ປຽບທຽບໄດ້ຖືກດັ່ງງານໃນ current thread ຂອງ tokio. ຜູ້ສ່ວນແມ່ນ `std`, `crossbeam-channel`, `flume`, `crossfire`, `kanal`, `async-channel`, `hio_chan` ຖືກໃສ່ແລ້ວ. blocking batch ເວລາ producer/consumer ຈະຢູ່ process-level work pool ທີ່ປະຈຳ, ໃນ batch ຈະໂດຍງານພຽງ, ບໍ່ `pthread_create` ໃໝ່ ທຸກຮອບ. `chan/rt_*` ມີ same-stack async matrix ຕື່ມ: `rt_spsc_b100`, `rt_mpsc4_b100`, `rt_mpmc4_b100`, `rt_select4_rr`, `rt_select4_typed_rr`, `rt_multiplex4`, `rt_oneshot`, `rt_spsc_local_b100`, `rt_mpsc4_local_b100`, ຕຳແໜ່ງ park ທີ່ໜາ `rt_spsc_park`, `rt_mpsc4_park` (capacity 1, ທຸກ message ຕ້ອງ park) ແລະ ລາຍການປຽບຂອງ forced asymmetric protocol `rt_spsc_park_asym`, `rt_mpsc4_park_asym` (ຊື່ການຈັດການ `hio-chan-asym`; capacity 1 ເອີ້ນແນວ `ASYNC_SC_MAX_BOUND` ເອັດຕະໂນມັດເລີ່ງ symmetric SC ຈາກໆ, ລາຍການປຽບຕ້ອງ force ອື່ນໜຶ່ງ ຈຶ່ງຈະລະບົບໄດ້), ແລະ ລາຍການປຽບ forced SC ຂອງ throughput `rt_spsc_b100_sc`, `rt_mpsc4_b100_sc` (ຊື່ການຈັດການແມ່້ນ `hio-chan-sc` ທັງສອງ); ຈຳນວ
- `net`: 64B echo, 64-connection concurrent echo, 4KiB L4 proxy, 64KiB pipe stream, connection establishment rate, UDP ping-pong, 64-packet UDP batch, `net/udp_managed_64` (managed pooled receive vs. classic caller-buffer receive on the same loopback server), Unix domain echo ແລະ four-core echo mesh. `std::net`, `tokio`, `smol`, `compio` (Linux ມີ `monoio` ຕື່ມ) ແລະ `hio_tcp`/`hio_udp`/`hio_uds` ປຽບທຽບໃນ scene ດຽວກັນ; `hio` ຈະຮັບຮອງ connection ຂ້າມ batch, ທຸກ TCP socket ຕັ້ງ `TCP_NODELAY`, ນຳໃຊ້ `write_all` ທັງໝົດ, EOF `got == 0` check ແລະ close cleanup. Scene ທີ່ທຸກ round-trip ຫຼື ທຸກ flush socket buffer ຕ້ອງ wake ພາກສ່ວນກົງກັນຂ້າມ (single-connection echo, 4KiB L4 proxy, UDP ping-pong, 64-packet UDP batch ແລະ connection establishment rate, ເຊັ່ນ `net/tcp_echo_64b`, `net/tcp_proxy_4k`, `net/udp_pingpong`, `net/udp_batch_64`, `net/tcp_conn_rate`) ແລະ pipe stream ສອງ scene (`net/tcp_pipe_64k`, `net/uds_echo_64k`) ຈະໃຫ້ client ແລະ server task ກຳໄປ runtime thread ດຽວກັນ, ສະເໝີກັບ peer model ຂອງ `tokio`/`smol`/`compio`, ເພື່ອບໍ່ໃຫ້ cross-thread wake scheduling latency ຖືກນຳເຂົ້າໄປໃນ transmission cost. 64-connection echo (`net/tcp_echo_multi_64`) ແລະ managed/classic ສອງລາຍການຂອງ `net/udp_managed_64` ຍັງໃຫ້ server ຢູ່ independent runtime thread ທີ່ປະຈຳ: client ທຸກຄັ້ງ wake ມີ in-flight ops ໜຶ່ງຮ້ອຍ, ຄັ້ງ wake ດຽວແລ້ວຖືກແຈກລະຫວ່າງ batch ທັງໝົດ. ລາຍການ `hio` ຂອງ `net/tcp_echo_multi_64` ໃຊ້ 2 thread (client 1 + server 1), ລາຍການ `std` ໃຊ້ 1 thread ຕໍ່ connection ລວມ 64 thread, ລາຍການນີ້ວັດພຽງ single-core async model, ບໍ່ລວມກັບ same-core-count model. ລາຍການ multi/proxy/udp-batch ທີ່ `compio`/`monoio` ບໍ່ຈັດການ ຈະບັນທຶກເປັນ ບໍ່ເຊື່ອມຮວມ ເປັນເອກະສານດ້ວຍ `skip_reason`.
- `fs`: ວົດດວງຊ້າຍ 64MiB (block 1MiB), ວົດສຸ່ມ 4KiB (page cache ຮ້ອນ), ຂຽນຊ້າຍ 64MiB (block 1MiB), ເປີດ/ປິດໄຟລ໌, ຂຽນ vector ບາດຊ 4×4KiB, ຕື່ມເບວ hio ທາງ 4KiB Direct ວົດສຸ່ມ, 4KiB Direct ຂຽນສຸ່ມ ແລະ QD=16 Direct ວົດ queue depth ສູງ. ປຽບທຽບ `std::fs`, `tokio::fs`, `smol::fs`, `compio::fs` ແລະ `hio_fs` ໃນເຮືອກວມດຽວກັນ; buffer ຖືກ pre-allocate ນອກ timing loop ແລະ ຮັບຮອງໃຊ້ຊ້າຍຂ້າມ batch, ຕາມໜ້າຈິ່ງຂຽນ ເຮັດ `truncate` ແຈ້ງເປັນເອກະສານ. ໄຟລ໌ໄວ້ຖືກລຶບໂດຍ RAII guard: ຕາມໜ້າຈິ່ງຂຽນ release ອາຈົບ test case, ໄຟລ໌ຂໍ້ມູນຮ່ວມລຶບທັງໝົດເມື່ອ round ປັບແປ່ກຳເນີດຮອບຈົບ (ລວມ panic unwind). `1m`, `4k` ໃນ scene ນຳໝາຍ block length; ວົດຊ້າຍ ແລະ ຂຽນຊ້າຍ ທຸກຜ່ານ 64MiB.
- `req`: HTTP/1.1 ແລະ HTTPS Keep-Alive connection reuse, 16 concurrent request ແລະ response body 64KiB, server ຢູ່ນອກ timing batch ເປັນປະຈຳ ແລະ async `reqwest`/`hyper` client ບໍ່ fallback ໄປ blocking API. Client ແຕກຕ່າງກັນ: `hio::req`, high-level async `reqwest` (`resp.bytes().await`) ແລະ low-level `hyper 1.x`. `hyper` ມີ 2 ລາຍການ: tokio current-thread (`hyper-ct`) ແລະ 4 worker multi-thread (`hyper-mt`), ໃຊ້ loopback server ດຽວກັບ `hio`/`reqwest`, ດຽວ HTTP/1.1 connection reuse, ດຽວ TLS provider (rustls + ring) ແລະ ປິດ session ticket; `reqwest` ແລະ `hyper` ແຍກກັນ ບໍ່ລວມເປັນຮຸ່ມດຽວ. ສະເພີ້ວ wall-clock ຕໍ່ request (`ns_med`) ແລະ req/s, ລາຍການ response ໃຫ້ ວັດແທກ byte throughput.
- `tls`: TLS 1.3 full handshake (`tls/handshake_full`), session resume handshake (`tls/handshake_resume`), 4KiB echo, 16MiB unidirectional stream. `hio_tls` ຖືກດັ່ງງານເທິ `hio_tcp` ປຽບທຽບ `tokio-rustls`; server ໃຊ້ thread ແລະ runtime ແຍກກັນ, full handshake group ປິດ session ticket, resume group ໂດຍ server ໃຫ້ ticket, client ຮັບຮອງ session store ດຽວກັນ; echo ແລະ unidirectional stream ເກັບ connection ໃນ batch ທຳອິດ ແລ້ວ reuse ຂ້າມ batch, ວັດພຽງ transmission, ບໍ່ນຳ handshake ເຂົ້າໃນທຸກ sample. ທຸກ socket ຕັ້ງ `TCP_NODELAY`.
- `dns`: ເກັບ static record, loopback UDP full-path query, 64 concurrent ດຽວ name query ແລະ pure codec micro-bench. `hio_dns` ປຽບທຽບ minimal `tokio` baseline: hit scene ໃຊ້ bare hash table ເປັນ lower bound, query scene ປິດ cache, ວັດພຽງ encode, I/O ແລະ decode ທີ່ຈິງ; `dns/singleflight_64` ຢ່າງໃຈ hio ຮວມ 64 waiters ເປັນ in-flight query ໜຶ່ງຄັ້ງ, tokio baseline ສູ່ 64 datagram. `dns/codec_encode_query` ແລະ `dns/codec_decode_reply_a4` ໃຊ້ name ດຽວ ແລະ 4 A-record message ດຽວກັນ, ປຽບທຽບ `hio_dns` stack encode/decode ກັບ `hickory-proto` 0.25. `hickory-resolver` ຈະນຳເຂົ້າ async DNS stack ທີ່ 2 ທີ່ cache/transport/singleflight default ຕ່າງໆກັນ, ດັ່ງນັ້ນຍັງບໍ່ເຊື່ອມ.
- `mock`: `hio_mock` full-path echo regression ແລະ chaos overhead multiplier, ບໍ່ມີຜູ້ສ່ວນແຂ່ງຂັນ.

## ເຊື່ອມຕໍ່ benchmark

trait ແມ່ນຕົວເຊື່ອມ: sync scene ຈັດການ `SyncCase`, async scene ຂຽນໃນ `Drive` adapter ໜຶ່ງຄັ້ງ, ທັງ runtime ຖືກ instantiate, channel library ຈັດການຕາມ topology `ChanLib` (blocking), `MpmcLib` (multi-consumer) ຫຼື `RtLib` ທີ່ແບ່ງໃຊ້ (async endpoint, blocking ແລະ `rt` matrix ໃຊ້ flavour ດຽວກັນ, ບໍ່ຮັກສາ 2 ສ່ວນອີກ). ຜູ້ສ່ວນແຍກຕາມ `bench-ຊື່ library` feature ແຍກກັນ, `bench` feature ລວມທັງໝົດ; `monoio` ຖືກ compile ພຽງໃນ Linux `bench-monoio` feature, ບໍ່ເຂົ້າ Darwin/Windows dependency graph.

ຮີບໄວໃນຄອມພິວເຕີນີ້:

```sh
cargo run --profile bench -p hio_bench --example bench -- --filter slab
cargo run --profile bench -p hio_bench --example bench -- --filter chan/mpsc8 --imp hio
cargo run --profile bench -p hio_bench --example bench -- --list
```

ໄຟລ໌ binary ປະເມີນໃຊ້ profile `bench` ຄ່ອມພິມ: `panic = "unwind"` ຂອງມັນກົງກັບຫຼັງເກນມາດຕະຖານທີ່ຄ່ອມພິມລ່ວງກ່ອນ, ໂດຍທີ່ `immediate-abort` ຂອງ profile `release` ຕ້ອງສ້າງ `core` ໃໝ່.

`--filter` ຕັດຕາມ scene ນຳ ໂດຍ substring, `--imp` ຕັດຕາມ implementation ນຳ ໂດຍ substring, ສາມາດ overlay ດ້ວຍກັນ. ລະໜາຍ implementation ໜຶ່ງດຽວ ໃຫ້ເຄື່ອນໄຫວກັບ `sample`, `perf` ອາໄວຊະນິດໄດ້ງ່າຍ. `--exact` ປ່ຽນທັງສອງເປັນ exact match: ນຳ scene ໜຶ່ງຄື prefix ຂອງ scene ທີ່ຢູ່ຂ້າງຄ້າງ (`chan/rt_spsc_b100` ແລະ ລາຍການປຽບ forced SC ຂອງມັນ `chan/rt_spsc_b100_sc`), substring filter ຈະຕັດທັງສອງລາຍການສະເໝີ, ແຕ່ process-level count ບໍ່ສາມາດແຍກລົງລາຍການໄດ້, ຕ້ອງໃຊ້ exact match ເພື່ອຕັດພຽງ 1 ລາຍການ. `--sec` ກຳນົດ target seconds ຂອງ timing sample ໜຶ່ງ, ຮັບພຽງຄ່າລະຫວ່າງ 0.001 ຫາ 1, ນອກເຂດ error ແລະ exit ຕະຫຼອດ, ບໍ່ truncate ບິນ; ເມື່ອ filter ແລ້ວບໍ່ມີ test case ທີ່ວັດແທກໄດ້ ກໍ່ exit ດ້ວຍ non-zero code ເຊັ່ນກັນ, ແລະ ຕາມ hint ໃຫ້ປ່ຽນໃຊ້ `--filter` ທີ່ກວ້າງກວ່າ retry.

`--out` ກຳນົດ report file ທີ່ຈະຖືກຢ່າງໃໝ່ຫຼັງຈາກ test case ທຸກລາຍການຖືກປະຕິບັດ, ຖ້າ test case ໜຶ່ງ hang, test case ທີ່ຖືກປະຕິບັດແລ້ວຍັງຖືກຮັກສາໃນ file, ສາມາດ merge ກັບຜົນທີ່ໄດ້ຈາກ rerun ຕາມ category; ມີພຽງ exit ທີ່ປົກກະຕິຈະຄຳໝາຍວ່າ round ທີ່ສຳເລັດ, collector ຍັງໃຊ້ exit code ແລະ registry fingerprint ເພື່ອກຳນົດວ່າຜົນສາມາດໃຊ້ໄດ້.

ການວັດແທກຫຼາຍເຮືອກວມເທິງ hardware ຈິງ (ລາຍການເຮືອກວມຢູ່ໃນ export array ຂອງ `~/.config/action/bench.js`):

```sh
bunx rs.bench            # ທຸກຄອມພິວເຕີ
bunx rs.bench -H local   # ຄອມພິວເຕີນີ້ເທົ່ານັ້ນ
```

One-click benchmark ແລະ render ເອກະສານ (ລວມ fingerprint validation, SVG upload, offline re-render):

```sh
./bench/bench/bench.js                 # ທຸກເຮືອກວມ
./bench/bench/bench.js --local         # ເຮືອກວມເຈົ້າເອງ
./bench/bench/bench.js --host n1,sea   # ເຮືອກວມທີ່ກຳນົດ
./bench/bench/bench.js --render --offline
```

ແຕ່ລະຊຸມເຮັດວຽກແຍກກັນ: ການຜິດພາດໃນຊຸມໜຶ່ງບໍ່ກະທຳຕໍ່ຊຸມອື່ນ, ຊຸມທີ່ຜິດພາດຈະບໍ່ເກີດຂຶ້ນໃນລາຍງານຢູ່ເທິງຜົນບັງຄັບເກົ່າ; ສັບຊິ້ງລັດຈັດໄດ້ລາຍການປາດພ້າຍ ແລະ ຕັ້ງພະຍຸດຜິດເປັນຄ່າບໍ່ຫຼູ່ສູນ.

## ພິສັດລະດັບ process

`./tool/perfAudit.js` ເຊກກູ້ພິສັດທີ່ steady-state median ຕອບບໍ່ໄດ້, output ຕັ້ງທີ່ `target/perf/<run_id>/<host>/`, ເມື່ອ exit ຫຼື ຮັບ signal ຈະ clear ໜ້າຈິ່ງຕື່ມໄວ້:

```sh
./tool/perfAudit.js hyperfine   # ເລີ່ມຕົ້ນເຢັນ: net/tcp_conn_rate ແລະ fs/open_close
./tool/perfAudit.js asm --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js mca --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js strace --scene net/tcp_conn_rate --imp hio
```

`hyperfine` ລ່ວງໃຊ້ `sync; echo 3 > /proc/sys/vm/drop_caches` ເປັນ `--prepare`, ຖ້າ kernel ຍ້າກ ຈະຫຼຸດເປັນ warmup ທີ່ຍາວກວ່າ; `asm` ຈະ build ຜະລິດຕະພັນ `hio --bench audit_atomic` ແລ້ວໃຊ້ `objdump` ຕັດ machine code ຂອງ symbol ທີ່ກຳນົດ (ສາມາດໃຊ້ `--package/--bench/--example` ປ່ຽນ target); `mca` ນຳ symbol ດຽວກັນໄປໃຫ້ `llvm-mca` ອອກ bottleneck table; `strace` ນັບ syscall ເຊັ່ນ `epoll_wait`/`io_uring_enter`/`read`/`write`. `--runs` ຢ່າງໃຈ positive integer, `--warmup` ຢ່າງໃຈ non-negative integer, `--symbol` ຕັດແຍກຄວາມໜຶ່ງສ່ວນຫຼັງຈາກນັ້ນຕ້ອງມີຢ່າງໜ້ອຍ 1 symbol; ມີພຽງ subcommand ທີ່ໄດ້ execute ຈິງຈະສ້າງ output subdirectory ທີ່ກ່ຽວຂ້ອມ. ເຄື່ອງມືຕ້ອງ compile ເປັນທາງທ້ອງຖິ່ນ; remote host ຍັງບໍ່ມີ unified routing, ສາມາດໃຊ້ SSH ປັບແປ່ກຳເນີດ script ນີ້ເປັນທາງທ້ອງຖິ່ນເທິ target machine ເອງ (execution wrapper ເຊັ່ນ `tool/testRun.js` ຍັງບໍ່ເຊື່ອມກັບ `perfAudit.js`, ຈະເຊື່ອມຕໍ່ໃນອາຈົບ).

## ວຽກງານຕໍ່ໜຶ່ງໜ່ວຍ ທີ່ບໍ່ກ່ຽວຂ້ອມກັບ load

`./tool/insBench.js` ໃຊ້ `perf stat` ນັບວ່າ scene ໜຶ່ງເຮັດວຽກເທົ່າໃດ, ບໍ່ແມ່ນວັດວ່າມັນໃຊ້ເວລາເທົ່າໃດ: ງ່າງ process ໃກ້ຂ້າງ, turbo boost ແລະ frequency cap ຈະເຮັດໃຫ້ `ns_med` ປ່ຽນປັດຊ້າຍຊ້າ, ແຕ່ instruction count ບໍ່ປ່ຽນ. ດັ່ງນັ້ນເວລາຕັດສິນວ່າ "ການປ່ຽນແປງນີ້ຫຼຸດອັດຕາໂຕຈິງບໍ່" ໃຊ້ມັນ, ເວລາຕັດສິນວ່າ "ຜູ້ໃຊ້ຕ້ອງໄດ້ເທົ່າໃດ" ກ່ອນໃຊ້ `ns_med`.

```sh
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --repeat 3
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --base ./target/release/examples/bench
./tool/insBench.js --check
```

`perf stat` ປົກກອບ benchmark process ທັງໝົດ: warmup, calibration ແລະ timing sample ທັງໝົດຢູ່ໃນລາຍການດຽວກັນ, ດັ່ງນັ້ນເຄື່ອງມືຈະສ້າງ sample structure ຂອງ `hio_bench` (`iter`, `lat_iter`, `retry_cnt`) ທີ່ process ເຮັດຈິງ, ຫຼັງຈາກນັ້ນ convert ເປັນ instruction count, cycle count, branch count, branch misprediction ແລະ L1 miss ຕໍ່ message (ຫຼື ຕໍ່ byte, ຕໍ່ op). `--repeat` ນຳ median ແລະ ໃຫ້ coefficient of variation ລະຫວ່າງ repeat: ໃນ build ດຽວກັນ instruction count ສະຫຼຸບປະມານບໍ່ເກີນ 1%, ຂ້າມ session ຍ້ອນ calibration ramp ຕ່າງກັນ ອາດມີ systematic bias ປະມານ 2%. `--base` ໃຫ້ baseline ແລະ current binary ວັດແທກລະດັບແຕ່ລະ round ແຍກກັນ, ທ້າທາຍ drift ຫຼາຍກວ່າ single-round sequential run.

`--check` ຕັ້ງໄປຈັດການກວດສອບຕົວເອງພາຍໃນ. ທິດທາງ: `TypedSelect` ແບບດຽວຕ້ອງເຮັດໜ້າທີ່ໜ້ອຍກວ່າ `Select` ແບບປະສົມ (ເຄື່ອງທ້ອງຄ້ຳ 409.7 ຕໍ່ 452.0 ຕົວແມ່ນທາງ/ຂໍ້ເຄາະໄປ, ສັດສ່ວນ 0.907). ຜົນໄດ້ຮັບທີ່ຮູ້ກັນແລ້ວ: ກ່ອນ-ຫຼັງການແກ້ໄຂການຕັ້ງຕົວຂອງ selector, binary ສອງຕົ້ນສະຫມໍ່ສະເໝີກັນ 3 ຮອບ, ຈຳນວນ instructions 541–553 ຫຼຸດລົງເຫຼືອ 458–462 (−16.6%), ຈຳນວນ cycles −19.0%, ໄປທາງດຽວກັບ −23% ຂອງ `ns_med`; ສຳນຶກຄວາມແປປ່ວນ ໃນການເຮັດຊ້ຳກັບ build ດຽວກັນ 0.02%–1.1%.

ການກຳກັດຂອງ benchmark ໂດຍເດືອນເປັນ substring matching, ການນັບແມ່ນຂອງ process ທັງໝົດ, ດັ່ງນັ້ນຄັ້ງໜຶ່ງວັດໄດ້ແບບໜຶ່ງເທົ່ານັ້ນ: ເມື່ອພົບຫຼາຍແບບພ້ອມກັນ ເຄື່ອງມືຈະອັດຕະໂນມັດປ່ຽນໃຊ້ `--exact` ເຮັດໃໝ່, ຖ້າຍັງເລືອກບໍ່ໄດ້ຈຶ່ງເປັນຂໍ້ຜິດ, ບໍ່ແມ່ນໃຫ້ໂຕເລກຜິດທີ່ຖືກຫຼຸດລົງ. ເມື່ອ `perf_event_paranoid` ສູງເກີນໄປ ກໍເປັນຂໍ້ຜິດອອກ ບໍ່ກັບຄືນ 0 ໃນແນວບຸ່ນ.

## ໝາດຕາໜ່ວຍ

ແຕ່ລະຂໍ້ມູນກ່ອນທັງໝົດຈະ calibrate ຈຳນວນ iterations ຈົນກະທັ້ງ batch ໃບບ sampling window, ຈາກນັ້ນວັດເວລາ 15 ຕົວຢ່າງ, ສະເໜີ median, MAD, P05, P95, ແລະ tail latency ຈາກການກວດ 128 ຄັ້ງ single-operation ແບບແຍກ P50 / P99 / P999; ເມື່ອ single operation ສັ້ນກວ່າ clock granularity ຂອງ platform, ການກວດຈະອັດຕະໂນມັດວັດເວລາໃນ batch ຈຳນວນ operations ແລ້ວຮັບໄປ, ນັບ batch ເຂົ້າ `lat_iter`, ເພື່ອຫຼີກເວັ້ນ operations ແບບ nanosecond ຖືກ quantize ເປັນ 0. ສະຖານະ fixed batch (ເຊັ່ນ scan ໄຟລ໌ເຕັມ) ບໍ່ສາມາດແຍກ single operation, ດັ່ງນັ້ນໃຊ້ upper tail ຂອງ batch ທັງໝົດແທນ ແລະ ຮັກສາ fields ໃຫ້ຄົບ (`lat_iter` ເປັນ 0). throughput ອອກໃນຫນ່ວຍ `Work`: ແບບ bytes ໃຫ້ bandwidth, ແບບ messages ໃຫ້ msg/s, ແບບ operations ບໍ່ລັອກ byte rate. ເມື່ອ absolute deviation ຂອງ sample ຜ່ານ median 10%, ຫຼື P95 ຜ່ານ median 1.5 ຄັ້ບ (stall ແບບບາງຄັ້ງ), ກຳນວນວັດໃໝ່ເຫຼືອ 2 ຮຸ່ນ ແລະ ເລືອກຮຸ່ນທີ່ dispersion ນ້ອຍກວ່າ, ຈຳນວນຄັ້ງຮຽນລາຍການລາຍຕາມແບບ, ເພື່ອຫຼີກເວັ້ນ transient occupancy ຂອງ shared machine ໃສ່ summary. ເມື່ອ scenario ດຽວມີ hio implementations ຫຼາຍກວ່າໜຶ່ງ, summary ເລືອກໄວສຸດໜຶ່ງຕໍ່ສົມທຽບກັບ competitor ແບບດີສຸດ. ຂໍ້ໜັກໄປ stderr, stdout ຮັກສາເປັນ JSON ປາບໃຫ້ collector ຕົດຕາ.

ໃນ scenario cross-core blocking channel, ການ thread scheduling ຢູ່ໃນມື OS, build ດຽວກັນອາດລົງໃນ wake-up mode ທ່າງກັນສອງແບບໄດ້, median ຂອງຮອບດຽວ ຜັນປ່ຽນໄປເປັນເທົ່າກັນ. ຄວາມແຕກຕ່າງຍ່ອງ 2 ຄັ້ບ ບໍ່ຄວນຕັດສິນໂດຍຮອບດຽວ, ຕ້ອງກຳນວນວັດໃໝ່ ຫຼື ເພີ່ມ `--sec` ກ່ອນທຽບ.

${ ./bench/detail.md }

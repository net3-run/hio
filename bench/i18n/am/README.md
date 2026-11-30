# hio_bench

hio ኮምፖነንቱ ፍርግር-ራንታይም ቤንችማርክ ግምገማ ፓኬጅ። `buf`፣ `slab`፣ `queue`፣ `spawn` (ክፍል-ኮር mesh ማነሽ እና blocking ማስተላለፊያ ጋር)፣ `timer`፣ `sync`፣ `signal`፣ `chan`፣ `net`፣ `fs`፣ `req`፣ `tls`፣ `dns`፣ `mock` — ጠቅላላ 14 ቤንችማርክ ቡድኖች ሁሉ t hio implementation ለገቡ፣ ከውድኞች በተመሳሳይ ማሽን ላይ ተነጻጸፈዋል።

ለእያንዳንዱ ዓላማ ማሽን በእውነተኛ ሃርድዌር ላይ በመሬት ላይ ይሥራል፣ heterogeneous simulator ተካባቢ አይሆንም፡ compilation ኃይል ያለው ማሽን በእርግዛው ማውጭቶ ይሥጠቃል፤ `build: false` የሆኑ execution-only devices (ለምሳሌ `6t`) በ `build.js` የተመደበው build machine በcross-compilation ይሥራሉ፣ ውጤቱ ወደ እውነተኛ ማሽን ሲገኝ በመሬት ላይ ይሥራል። ውጤቶች በማሽን ይመለሳሳል ሆኖ JSON ሆነው ይከፋፈላሉ፣ ሲዋሃዱ deterministic fingerprint ይገመግማል፣ በመጨረሻም ወደ ሰነድ ውስጥ ያለውን performance ክፍል ይፈጥራል።

Linux ማሽን ኒውክሌር ሲፐርት `io_uring` ካልሆነ (ለምሳሌ `6t` ላይ ያለው Linux 4.9)፣ ሁሉም `hio` scenes በራስ-ሞከር `epoll` fallback በኩራት ይሥሩ፤ `compio` እና `monoio` በዚህ ማሽን ላይ ይተዋሉ፣ ግን Linux ላይ ያለውን `parity` አይጎዱም። የተተወት መስመር 0 ሆኖ ጥቁል አይሆንም፤ ውጤት ውስጥ `meta.skip_reason` በኩራት ይሆናል፣ ሰነድ ዝርዝርም "ማይተገበር" በማለት ምክንያቱን ያሳያል። በ runtime ጊዜ ያገኙ ዓገቢያዎች እንዲሁ አንድ መስመር ብቻ ያጣሉ፡ test case በ measurement thread ውስጥ ሲያፍስስ (ለምሳሌ ኒውክሌር socket ከገፋ)፣ benchmark framework ይህን panic ይቀንጣል፣ ሙሉ መስመሩን skip ሲሆኖ ምክንያቱን በግልጽ ያዝጋል፣ ሌሎቹ መስመሮች ግን እንደጸኑ ይቀጥላሉ፣ ብዙ-ማሽን collection አንድ environment issue ለአንድ መስመር ሙሉ ታጣጣ። Direct I/O መስመሮች በ registration ወቅት target directory በትክክል ይሳሙ፡ `HIO_BENCH_DIRECT_DIR` የተመደበው directory ቅድሚያ አለው እና ባዶ ይሆናል፣ ከተመደቡ ከሆነ system temporary directory፣ `/var/tmp` እና current directory በቅደም ትርጉም ይፈትሳሉ፤ `O_DIRECT` (Linux) / `F_NOCACHE` (macOS) / `FILE_FLAG_NO_BUFFERING` (Windows) ማንኛውም ከጨረሰ `reg.skip` ይሆናል፣ በጥቁል ወደ page cache ተመልሶ `direct = true` ተብሎ አይሆንም። `compio` ላይ ያለው Linux reactor meta `io_uring` ተብሎ ይቀመጣል፣ `epoll` ተብሎ በሽግፈታ አይቀመጥም።

## ፍጹምነት እና metadata

ሁሉም ውጤት መስመሮች `meta` ጋር ይመጣሉ፡ implementation library version፣ compilation features፣ runtime thread count፣ lower-level reactor (`io_uring` / `epoll` / `kqueue` / `iocp` / `hio_exec` / `none`)፣ Direct I/O ወይም ካልሆነ፣ SIMD ወይም ካልሆነ፣ የተቀረጸ ምክንያት፣ እና `hio` runtime ላይ በእውነቱ የተቆጠበ hardware profile summary `meta.profile`።

`meta.profile` በ `Runtime::profile()` እና `Runtime::cap()` የተጠቀሱ እውነተኛ ዋጋዎችን ያስመዝናል፣ `preset` ደግሞ የተጠየቀውን profile ያስመዝናል። Fields: `preset` (`balanced` / `latency` / `throughput` / `low_memory`)፣ `page_byte` እና `io_align`፣ `perf_cpu_cnt` / `eff_cpu_cnt`፣ `max_blocking`፣ `sq_cap`፣ `poll_mode` እና `poll_us`፣ `net_busy_poll_us`፣ `napi`፣ እና capability bits `cap_sqpoll` / `cap_iopoll` / `cap_napi`። ኒውክሌር ካገፋ ወይም ያወሰደ `SqPoll` / `IoPoll` / NAPI በ fallback ውስጥ `interrupt` እና `napi = false` ይታያሉ፣ የተጠየቀውን ዋጋ እውነት ተብሎ አይጻፍም።

በራስ-ማሽን ውስጥ ይሁዉ `direct`፣ thread count፣ `preset`፣ `page_byte`፣ `poll_mode` / `poll_us`፣ `net_busy_poll_us`፣ `napi`፣ capability bits፣ `sq_cap` እና `max_blocking` ሁሉም በተመሳሳይ ያሉትን groups ውስጥ speedup ratio ይሰላል፣ Direct I/O ከ page cache ጋር፣ single-thread ከ multi-thread ጋር፣ ወይም የተለያዩ hardware profiles ከአንድ ስታቲስቲካል አማካይ ውስጥ በማጨመር ገደብ። Cross-host aggregation ደግሳ host-agnostic intent keys (scene, direct, thread count, preset, polling strategy, NAPI and capability bits) በኩራት ይዋሃዳል፣ `page_byte`፣ `sq_cap`፣ `max_blocking` በራስ-ማሽን fairness keys ውስጥ ብቻ ይሠራሉ፤ ስለዚህ የተለያዩ hosts ከተለያዩ page size ወይም ring depth ጋር አንድ geometric mean ይሰላሉ፣ ወደ ያልተገናኙ ቡድኖች አይቀስፉም። `profile` የሌላቸው competitor rows በተመሳሳይ scene ውስጥ ያለው default `hio` row grouping ይከተላሉ፣ ንጽጽር ቡድኖች ወደፊት እንዲሰራ ለማድረግ፤ ሙሉ በሙሉ `meta` የሌላቸው historical cache ወደ old data group ብቻ ይከፋፈላሉ፣ ከምንም measured profile ጋር አይዋሃዱም። `reqwest` እና `hyper` እያንዳንዳቸው በብቻቸው row ይሆናሉ፣ በአንድ high-level/low-level client ወደ አንድ አይቀስጡም። Raw details ሁሉንም rows እና metadata ይጠብቃል፣ በቅድመ-ሁኔታ ማረጋገጫ ለማድረግ ምስጢራዊ ይሆናል።

### Hardware profiles እና NAPI comparison

`net/tcp_echo_64b` default `hio` row ካልተባለ በፀረፍ 3 explicit profile comparisons እና 1 NAPI comparison ይመዘናል፣ ሁሉም independent implementation suffix ይጠቀማሉ፣ ስለዚህ ያሉ default row ID እና row semantics ሳይቀየሩ፣ ወደ default average አይገቡም፡

- `hio-latency`：`.preset(ProfilePreset::Latency)`，የጊዜ ክብ ቅጥብን ያጭልና in-flight budgetን ያጠቃልላል；ጥቅሉ polling modeን አያጣምርም。
- `hio-throughput`፡ `.preset(ProfilePreset::Throughput)`፣ ring depth ከፍ ሲል in-flight budget ያግምታል።
- `hio-lowmem`፡ `.preset(ProfilePreset::LowMemory)`፣ ring depth እና blocking pool limit ይጥፋል።
- `hio-napi`፡ runtime ውስጥ profile ይገኛል፣ `napi = true` ሲሆኖ socket busy-poll budget ይሰጣል፣ driver በእውነተኛ build ወቅት NAPI ይመዘናል። Linux ብቻ እና ኒውክሌር registration ሲቀበል (`Runtime::profile().napi` ከሆነ) ብቻ ይሳሳል፤ ካልሆነ ይህ row `meta.skip_reason` በኩራት ምክንያቱን ያዘጋል እና details ውስጥ "ማይተገበር" ይታያል፣ ሙሉው benchmark run አይጠፋም።

የላይቹ comparison rows default `hio` row ጋር በዝርዝር ቻርት ላይ በጥቅጥፋት ይታያሉ። Overview geometric mean competitor-identical group ውስጥ default rows ብቻ ይቆጠራል፣ profile እና NAPI rows ወደ default average አይገቡም።

Overview ሁሉንም comparable scenes እና categories geometric mean speedup ratio ይሰጣል፣ ከዚያም በscene-ቅደም ትርጉም በፍጥነት ከፍተኛ hio implementation፣ ከፍተኛ competitor እና ሁለቱም median latency ያሳያል። አንድ ማሽን ብቻ ውጤቶች ያሉት በትክክል የተሳሳሉ ማሽን ያሳያሉ፣ multi-host aggregation ሆኖ ጥቁል አይሆንም።

NAPI በdefault ያጥፋል፣ explicit profile comparison rows ብቻ ይመረጣል፤ default `RuntimeBuilder::new()` `Balanced` profile ይከተላል፣ default row ID እና semantics አይቀየሩም። አዲስ comparison rows registry fingerprint ይቀይራሉ፣ ውጤቶች ሲዋሃዱ ሁሉም hosts ለተመሳሳይ build ሙሉ በጭራሽ መሳሳት አለባቸው።

${ ./bench/overview.md }

## ሁኔታዎች

- `buf`፡ allocation/deallocation (64B ~ 1MB, 4 sizes)፣ handle clone፣ range view፣ write fill። `hio_buf` ከ `Vec` እና `bytes` ጋር ይነጻጸራል። Allocation፣ pool retrieval፣ range view እና `bytes`/`hio_buf` handle clone bytes አይተላለፉም፣ በሰከንድ operations ብቻ ይሰጣሉ፤ `Vec` full copy እና write fill ብቻ byte throughput ይሰጣሉ።
- `slab`፡ slot registration/deregistration እና hot-key lookup። `hio_slab` dense `Slab` ከgeneration check የሌውልዋት `slab` ጋር ይነጻጸራል፤ generation-ጋር `GenSlab` እና page-based `PagedSlab` ደግሳ ተመሳሳይ generation check ያላቸው `slotmap` ጋር ይነጻጸራሉ፣ protection layer overhead እና competitor generation safety cost ሁለቱም በተናጠል ይታያሉ።
- `queue`፡ single-thread round-trip፣ cross-core single-producer-single-consumer እና 4-producer-4-consumer fanout። Capacity 1024 `SpscRing`፣ `MpmcRing`፣ `OneSpsc` ከ `crossbeam-queue` `ArrayQueue` ጋር፣ SPSC ring ሌላም `rtrb` ጋር፤ unbounded segmented `SpscSeg`፣ `MpmcSeg` ከ `SegQueue` ጋር፤ cross-core scene በbatch 65536 messages፣ fixed batch timing፣ table ላይ single-pass latency እና tail latency በbatch latency ናቸው፣ throughput ወደ per-second message count ተለውጧል። Cross-core batch ሙሉ በሙሉ resident worker pool ወደ task submission ብቻ ይሠራል፣ threads አይገነባም።
- `spawn`፡ empty task spawn & join፣ yield round-trip፣ 64-task batch spawn፣ cross-core mesh remote wake-up፣ single እና 64-concurrent blocking offload። `hio_exec` ከ `tokio` (single-thread እና multi-thread)፣ `smol`፣ `compio` ጋር፣ Linux ላይ ተጨማሪ `monoio`፤ `spawn/remote_wake` በ `hio_mesh::Sharded` በ4 resident shards በrotation ይላካል፤ `spawn/blocking_round` እና `spawn/blocking_batch64` በ `hio_exec::spawn_blocking` ከ `tokio::task::spawn_blocking` ጋር፣ ሁለቱም runtime default blocking pool width ይጠብቃሉ (hio default limit 16, tokio default 512)። Multi-thread `tokio` row በ `tokio::spawn` batch tasks በእውነት work-stealing worker threads ላይ ይላካል፣ በ `LocalSet` ውስጥ idle spin አይሥራም።
- `timer`፡ sleep assembly cancel፣ 1000-concurrent sleep batch expiry፣ ready request timeout fast path። Virtual clock scene (`timer/fire_batch_virtual`፣ hio እና paused-time tokio) እና real wall-clock scene (`timer/fire_batch`፣ ሌሎቹ runtimes) የተለያዩ scene IDs ይጠቀማሉ፣ report ሁለቱን clock types በአንድ comparison ውስጥ አይጨምርም፤ እያንዳንዱ scene `Work::Op` batch count (batch × concurrency) በሁሉም runtimes ላይ ተመሳሳይ ይቆያል።
- `sync`፡ uncontended mutex፣ read-write lock shared read እና exclusive write፣ semaphore፣ oneshot፣ bounded mpsc፣ notification ping-pong። `hio_sync` እና `tokio::sync` እያንዳንዳቸው ገና own runtime stack ይነጻጸራሉ።
- `signal`፡ በእያንዳንዱ round ራሱን signal ላኪ ወደ arrival መጠባበቅ፣ kernel delivery + runtime wake-up path መሳሳት። `hio_signal` `SIGUSR1` ይጠቀማል፣ `tokio::signal` `SIGUSR2` ይጠቀማል፣ የተለያዩ handler functions በአንድ process ውስጥ በአንድነት ሊሠሩ ይችላሉ፤ Unix ብቻ scene ይመዘናል።
- `chan`፡ blocking full matrix — capacity 1 (spsc) እና bounded 100፣ unbounded × `spsc`፣ `mpsc` (1/2/4/8/16 producers)፣ `mpmc` (2/4/8/16 symmetric fanout)፣ `select` (polling/random/biased 3 strategies)፣ weighted `multiplex`፣ 10K guard wait group እና async oneshot፤ same-stack async comparison በ tokio current-thread ላይ ይሥራል። Competitors: `std`፣ `crossbeam-channel`፣ `flume`፣ `crossfire`፣ `kanal`፣ `async-channel`፣ `hio_chan` ገብቷል። Blocking batch producers/consumers ሙሉ በሙሉ process-level worker pool ላይ ጉዝ፣ batch ውስጥ task submission ብቻ፣ በእያንዳንዱ round `pthread_create` አይገኝም። `chan/rt_*` same-stack async matrix: `rt_spsc_b100`፣ `rt_mpsc4_b100`፣ `rt_mpmc4_b100`፣ `rt_select4_rr`፣ `rt_select4_typed_rr`፣ `rt_multiplex4`፣ `rt_oneshot`፣ `rt_spsc_local_b100`፣ `rt_mpsc4_local_b100`፣ park-dense `rt_spsc_park`፣ `rt_mpsc4_park` (capacity 1, every message must park) እና asymmetric protocol forced comparison rows `rt_spsc_park_asym`፣ `rt_mpsc4_park_asym` (implementation name `hio-chan-asym`; capacity 1 ውስጥ `ASYNC_SC_MAX_BOUND` በመጀመሪያ symmetric SC ይምረጣል፣ comparison row ሌላውን ኩርቻ ግዢ አለበት)፣ እና throughput row forced SC comparison `rt_spsc_b100_sc`፣ `rt_mpsc4_b100_sc` (implementation name ሁለቱም `hio-chan-sc`)፤ message count, capacity, producer/consumer topology blocking matrix ጋር ተመሳሳይ፣ ያሉ blocking row identity አይቀየርም። `rt_select4_typed_rr` እና `rt_select4_rr` ተመሳሳይ protocol እና parameters፣ selector ብቻ single-type `TypedSelect` ወደ ወርጭል፤ `rt_*_local_b100` `!Send` local endpoints ይጠቀማሉ፣ single-thread `HioCore` ላይ ብቻ ይመዘናሉ፤ park 2 rows እና throughput row `_sc` comparison "small capacity → symmetric SC, large capacity/unbounded → asymmetric" edge selection ruleን በአንድነት ይጠብቃሉ፣ `./tool/benchGuard.js` በሁለቱን median ratio በexecutable regression threshold ይሰጣል። Competitor protocol: `hio_chan` async endpoints በ `hio_exec` ላይ ይሥራሉ፣ `select` `SelectMode::Rr`፣ `multiplex` 4 independent ring `Multiplex`፣ `oneshot` native oneshot ይጠቀማል፤ `tokio` spsc/mpsc `tokio::sync::mpsc`፣ `rt_select4_rr` እና `rt_multiplex4` 4 independent channels ላይ rotating start-point `tokio::select!` (cancel-safe, no message loss)፣ `rt_oneshot` `tokio::sync::oneshot`፣ `rt_mpmc4_b100` mpsc receiver non-cloneable ስለሆነ `skip_reason` ጋር skip ይሆናል፤ `async-channel`፣ `kanal` እና `crossfire` native 4-way async select/multiplex የላቸውም፣ `rt_select4_rr`/`rt_multiplex4` 4 independent bounded channels ላይ truly pending fair `select` ይጠቀማሉ (rotating 4 `recv` futures፣ ሁሉም not ready ሲሆኑ all wakers ይመዘናሉ እና `Pending` ይመልሳል፣ `try_recv` + `yield` በfake blocking ተካባቢ አይሆንም)፣ `rt_oneshot` በindependent sender task receiver truly pending ይሆናል፤ `async-channel`/`kanal` oneshot `bounded(1)` በsingle handoff ይገለጻል።
- `net`：64B echo、64-ግጥሚያ concurrent echo、4KiB layer-4 proxy、64KiB pipe stream、የግጥሚያ መፈጠን ርግበት、UDP ping-pong、64-packet UDP batch、`net/udp_managed_64`（በተመሳሳይ loopback server ላይ managed pooled receive ከ classic caller-buffered receive ጋር ምረጣ）、Unix domain echo እና 4-core echo mesh。`std::net`、`tokio`、`smol`、`compio`（Linux ተጨማሪ `monoio` አለ）እና `hio_tcp`/`hio_udp`/`hio_uds` በተመሳሳይ scenario ምረጣ；`hio` ግጥሚያዎች በ batch መካከል ይደጋገማሉ，ሁሉም TCP socket `TCP_NODELAY` ያብራሉ、full `write_all`、EOF `got == 0` ክህ ምርግና close cleanup。የround-trip አንድ ጊዜ ወይም የ socket buffer flush አንድ ጊዜ peerን ማጉላት የሚፈልጉ scenarioዎች（single-connection echo、4KiB layer-4 proxy、UDP ping-pong、64-packet UDP batch እና የግጥሚያ መፈጠን ርግበት，ማለት `net/tcp_echo_64b`、`net/tcp_proxy_4k`、`net/udp_pingpong`、`net/udp_batch_64`、`net/tcp_conn_rate`）እና pipe stream scene ክልሰ（`net/tcp_pipe_64k`、`net/uds_echo_64k`）client እና server tasks አንድ runtime thread ይጋራሉ，ከ `tokio`/`smol`/`compio` peer model ጋር ተስማሚ，cross-thread wakeup scheduling latency ከ transfer cost ውጪ ለማድረግ。64-ግጥሚያ echo（`net/tcp_echo_multi_64`）እና `net/udp_managed_64` managed/classic ክልሰ መስመሮች serverን በdedicated runtime thread ላይ ይቆያሉ：client እያንዳንዱ wakeup ዕሜት በሰፊ in-flight operationsን ያመጣል，አንድ wakeup በbatch ሙሉ ይስተካል。`net/tcp_echo_multi_64` ለ `hio` 2 thread（client 1 + server 1），ለ `std` በእያንዳንዱ ግጥሚያ thread አንድ፣ ሙሉ 64 thread，ይህ መስመር single-core async modelን ብቻ ይለካል，ከተመሳሳይ core count model ጋር አይደገፍም。`compio`/`monoio` multi/proxy/udp-batch መስመሮችን አልተገኙም，`skip_reason` በትክክል N/A ተዘግቶ ይቆያል。
- `fs`፡ 64MiB sequential read (1MiB blocks)፣ 4KiB random read (hot page cache)፣ 64MiB sequential write (1MiB blocks)፣ open/close files፣ 4×4KiB batch vector write፣ እና hio-side 4KiB Direct random read፣ 4KiB Direct random write እና QD=16 high-queue-depth Direct read። `std::fs`፣ `tokio::fs`፣ `smol::fs`፣ `compio::fs` እና `hio_fs` በተመሳሳይ ማሽን ይነጻጸራሉ፤ buffers በtiming loop ውጭ ሲፍጠሩ በbatch-ጠቀማይ ከባዶ ይጠቀማሉ፣ write target explicit `truncate`። Temporary files RAII guard ጋር ይሳራሉ፡ write target በtest case release ጊዜ፣ shared data file በሙሉ run አጸዋ (panic unwind ጋር) ባዶ ይሳራል። Scene name ውስጥ `1m`፣ `4k` block length ያሳያሉ፤ sequential read እና write እያንዳንዳቸው 64MiB ይጓዛሉ።
- `req`፡ HTTP/1.1 እና HTTPS Keep-Alive connection reuse፣ 16 concurrent requests እና 64KiB response body፣ server በtiming batch ውጭ ጉዝ እና async `reqwest`/`hyper` clients blocking API ውድቅ አያደርጉም። Clients: `hio::req`፣ high-level async `reqwest` (`resp.bytes().await`) እና low-level `hyper 1.x`። `hyper` tokio current-thread (`hyper-ct`) እና 4-worker multi-thread (`hyper-mt`) 2 rows አሉት፣ `hio`/`reqwest` ጋር ተመሳሳይ loopback server፣ ተመሳሳይ HTTP/1.1 connection reuse፣ ተመሳሳይ TLS provider (rustls + ring) እና session ticket ውድቅ ይጠቀማሉ፤ `reqwest` እና `hyper` ልዩ ልዩ ናሙዳዎች ናቸው፣ አይዋሃዱም። Report per-request wall-clock time (`ns_med`) እና per-second request count ይሰጣል፣ large response body rows በ byte throughput ይቆጠራሉ።
- `tls`፡ TLS 1.3 full handshake (`tls/handshake_full`)፣ session resume handshake (`tls/handshake_resume`)፣ 4KiB echo፣ 16MiB unidirectional stream። `hio_tls` በ `hio_tcp` ላይ ከ `tokio-rustls` ጋር ይነጻጸራል፤ server ከindependent thread እና runtime ጋር፣ full handshake group session ticket ይቆጣል፣ resume group server ticket ሰጥቶ client ገና own session store ይጠቀማል፤ echo እና unidirectional stream በfirst batch connection establishment ከኋላ በbatch-ጠቀማይ hot connections ይጠቀማሉ፣ timing transfer ብቻ፣ handshake ከእያንዳንዱ sample ውስጥ አይጨመርም። ሁሉም sockets `TCP_NODELAY` ይጠቀማሉ።
- `dns`፡ static record hit፣ loopback UDP full-path query፣ 64 concurrent same-name query እና pure codec micro-benchmark። `hio_dns` ከminimal `tokio` baseline ጋር ይነጻጸራል፡ hit scene bare hash table ማዕከላዊ ይጠቀማል፣ query scene cache ውድቅ ሲሥራ encoding, I/O, decoding ተግባራዊ overhead ብቻ ይሳሳል፤ `dns/singleflight_64` hio 64 waiters ከin-flight query አንድ ወደ ወርጭ፣ tokio baseline 64 datagrams ይላካል። `dns/codec_encode_query` እና `dns/codec_decode_reply_a4` ተመሳሳይ name እና ተመሳሳይ 4 A-record messages ጋር `hio_dns` stack codec ከ `hickory-proto` 0.25 ጋር ይነጻጸራል። `hickory-resolver` ሁለተኛ cache/transport/single-flight ንድፈ-ፈጥሯዊ የሚለያዩ full async DNS stack ያመጣል፣ ስለዚህ ገና አልገባም።
- `mock`፡ `hio_mock` full-path echo regression እና chaos overhead ratio፣ competitors የሉም።

## የውህደት መገምገሚያ

trait integration interface ነው፡ sync scenes `SyncCase` ይፈጽማሉ፣ async scenes `Drive` adapter ላይ አንድ ጊዜ ጽፈው all runtime instances ይፈጽማሉ፣ channel libraries በtopology `ChanLib` (blocking)፣ `MpmcLib` (multi-consumer) ወይም shared `RtLib` (async endpoints, blocking እና `rt` matrix ሙሉ own flavor፣ two copies አይጠብቅም) ይፈጽማሉ። Competitors በ `bench-library-name` feature ለተናጠል trimming፣ `bench` feature ሁሉንም ይጠብቃል፤ `monoio` Linux ላይ `bench-monoio` feature ብቻ ይገባል፣ Darwin/Windows dependency graph ውስጥ አይገባም።

በዚህ ማሽን ላይ ፈጣን ድግግሞሽ፦

```sh
cargo run --profile bench -p hio_bench --example bench -- --filter slab
cargo run --profile bench -p hio_bench --example bench -- --filter chan/mpsc8 --imp hio
cargo run --profile bench -p hio_bench --example bench -- --list
```

የግምገማ ፒነሪ ፋይል `bench` ማህደብ ፕሮፋይል ይጠቀማል፡ `panic = "unwind"` ከቅድመ-ማህደብ መደበኛ ላይብረሪ ጋር አንስ ሆኖ፣ `release` ፕሮፋይል `immediate-abort` ደግሞ `core` እንደገና መፍጠር ይጠይቃል።

`--filter` በscene name፣ `--imp` በimplementation name substring filtering፣ stackable። Single implementation ለ `sample`፣ `perf` profiling ጋር ቀላል ግንዛቤ። `--exact` ሁለቱን full-string equality ወደ: some scene names companion scene prefix (`chan/rt_spsc_b100` እና asymmetric SC forced `chan/rt_spsc_b100_sc`)፣ substring filtering በእርግጥ 2 rows ይምረጣል፣ process-level count ለrow split አይችልም፣ full-string match ብቻ single row ማግኘት ይችላል። `--sec` single timing sample target seconds ይገልጻል፣ 0.001 ወደ 1 ብቻ ይቀበላል፣ out-of-range direct error exit፣ silent truncation አይሆንም፤ filtering ከገና testable cases ወደ zero ከጠፋ non-zero exit code እና wider `--filter` retry hint ይሰጣል።

`--out` የተመደበው report file በእያንዳንዱ completed test case ከኋላ ግድ ጽሁፍ ይሏል፣ single test case hang ሲሆን completed cases ሁሉም በfile ውስጥ ይቆያሉ፣ category re-run results ጋር ሊዋሃዱ ይችላሉ፤ normal exit ብቻ full run completeness ይወክላል፣ collector ግን exit code እና registry fingerprint ጋር result usability ይገመግማል።

Multi-host real hardware benchmark (host list in `~/.config/action/bench.js` export array)፡

```sh
bunx rs.bench            # ሁሉም አስተናጋጆች
bunx rs.bench -H local   # የአካባቢው አስተናጋጅ ብቻ
```

በአንድ ጠቅታ መገምገምና ሰነድ መቅረጽ (የአሻራ ማረጋገጫ፣ የSVG መስቀል፣ ከመስመር ውጭ እንደገና መቅረጽን ጨምሮ)፦

```sh
./bench/bench/bench.js                 # ሁሉም hosts
./bench/bench/bench.js --local         # ራስ-ማሽን ብቻ
./bench/bench/bench.js --host n1,sea   # ገና hosts
./bench/bench/bench.js --render --offline
```

እያንዳንዱ ሆስት በራስ-ሰብሎ ይሰራል፡ አንዱ ዘገተ ከሆነ ሌሎቹን አይጎዳም፣ ዘገተ ያደረገው ሆስት ተሳፋፋ ውጤት በገምገማ ውስጥ አይገባም፤ ስክሪፕቱ ከማብራሪያ ማጠናቀቅ በኋላ ዘገተ ምክንያቶችን ይደርስ እና በዜሮ ያልሆነ ኮድ ይወጣል።

## Process-level evidence

`./tool/perfAudit.js` steady-state median ውጤቶች የሚመልሱትን evidence ይሰበስበል፣ output ወደ `target/perf/<run_id>/<host>/` fixed፣ exit ወይም signal ሲከተል temporary directory cleanup፡

```sh
./tool/perfAudit.js hyperfine   # Cold start: net/tcp_conn_rate እና fs/open_close
./tool/perfAudit.js asm --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js mca --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js strace --scene net/tcp_conn_rate --imp hio
```

`hyperfine` `sync; echo 3 > /proc/sys/vm/drop_caches` ሳ `--prepare` ቅድሚያ ይሰጣል፣ kernel ከገፋ longer warmup ወደ fallback፤ `asm` `hio --bench audit_atomic` build ሲያደርግ `objdump` ይሰጣል፣ specified symbols machine code extraction (`--package/--bench/--example` target ለመቀየር ይችላል)፤ `mca` ተመሳሳይ symbols `llvm-mca` ተላክቶ bottleneck table ይሰጣል፤ `strace` `epoll_wait`/`io_uring_enter`/`read`/`write` እና ሌሎች syscalls count ይሰብስበል። `--runs` positive integer፣ `--warmup` non-negative integer ይገምግማል፣ `--symbol` comma-filter ከኋላ ከገና symbol ወደ ቀርሶ at least one ይፈላል፤ actually-executed sub-commands ብቻ corresponding output sub-directory ይፈጥራሉ። Tool ከlocal native compilation ይጠይቃል፤ remote hosts ገና unified routing የላቸውም፣ ራስ-SSH በtarget machine native execution of this script በራስ ይችላሉ (`tool/testRun.js` ወዳጅ run wrappers `perfAudit.js` ገና አልተገናኙም፣ ምላቂ ይገናኛሉ)።

## Load-independent per-unit-work

`./tool/insBench.js` `perf stat` በ scene ክንዝ work ያገባል፣ ክንዝ time ይሳሳል፡ neighbor processes, turbo frequency እና frequency cap `ns_med` በ 20-30 percentage points push ይችላሉ፣ instruction count ግን አይቀይርም። ስለዚህ "change truly more efficient" ሲገመግም ይህን ይጠቀማል፣ "user how long wait" ሲገመግም `ns_med` ይጠቀማል።

```sh
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --repeat 3
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --base ./target/release/examples/bench
./tool/insBench.js --check
```

`perf stat` full benchmark process ይሸፍናል፡ warmup, calibration እና timing samples ገና own row run፣ ስለዚህ tool በ `hio_bench` sampling structure (`iter`፣ `lat_iter`፣ `retry_cnt`) actual process-processed unit count ይባቫል፣ ወደ per-message (or per-byte, per-operation) instruction count, cycle count, branch count, mispredictions እና L1 misses ተለውጧል። `--repeat` median ይቀዳሉ፣ run-to-run coefficient of variation ይሰጣል፡ same build instruction count variation በ 1% ውስጥ በተለምዶ፣ cross-session calibration ladder ratio difference በ ~2% systematic bias ይችላል። `--base` baseline እና current binary alternating round measurement፣ single-run sequential ላይ drift resistance ከፍ ያለ።

`--check` built-in self-verification ስራ። Direction: single-type `TypedSelect` heterogeneous `Select` ከባዶ work አለበት (local 409.7 vs 452.0 instructions/message, ratio 0.907)። Known gains: selector wake-up fix ሁለቱን binaries interleaved 3 rounds፣ instruction count 541–553 ወደ 458–462 (−16.6%)፣ cycle count −19.0%፣ `ns_med` −23% ጋር same direction፤ same-build repeat coefficient of variation 0.02%–1.1%።

Benchmark filter default substring matching፣ count process-level ስለሆነ single row ሳሳት ብቻ፡ multi-row hit ሲከሰት tool automatic `--exact` retry ይገባል፣ still no match error፣ diluted wrong numbers አይሰጥም። `perf_event_paranoid` ከፍ ያለ ሲሆን እንዲሁ error exit፣ silent 0 return አይሆንም።

## መለኪያዎች

እያንዳንዱ ንብርብር ጀምሮ ድጋሚ ውጤት ቁጥርን እስከ አንድ ቡድን የመለኪያ ጥለላን ሙሉት ድረስ ያስተካክላል፣ ከዚያም አራት-አሦት ናሙሳትን በጊዜ ይለካል፤ መካከለኛ፣ መካከለኛ ፍጹም ልዩነት፣ P05፣ P95ን ያቀርባል፣ እንዲሁም ከነጠሎ 128 ጥብቅ አወልድ ፈተና የተገኙ P50 / P99 / P999 ድንበራዊ ጅምሮችን። አንድ ጥብቅ አወልድ ከፕላቶ ሰዓት አሃዝ ያነሰ ከሆነ፣ ፈተናው በቡድን ውስጥ ምንጮችን በጭሮ ይለካና ወደ አንድ አወልድ ይቀይራል፤ ቡድን ማዕቀፍ በ `lat_iter` ይቀደፋል፣ ናኖሰኮንድ ደረጃ ድርጊቶች ወደ 0 ተቆጣጣሪ ሆኖ መቀመጡን ይከለክላል። ቋሚ ቡድን ሁኔታ (ለምሳሌ ሙሉ ፋይል ምርመራ) ንጽጽፍ አወልድን ማከፋፈል ስለማይቻል፣ የሙሉ ቡድን ናሙሳት ላይ ያለውን ወሰን ይጠቀማል እና ሜዶቹን ሙሉ ያደርጋል (`lat_iter` 0)። ንቅርኳሽ በ `Work` አሃዞች ይሰጣል፡ ጂባይት ሥርዓቶች ብፍንዳን ይሰጣሉ፣ መልእክት ሥርዓቶች msg/s ይሰጣሉ፣ ድርጊት ሥርዓቶች ጂባይት ፍጥነትን አይወሰዱም። የናሙሳት ፍጹም ልዩነት ከመካከለኛ 10% ከሚብል፣ ወይም P95 ከመካከለኛ 1.5 እጥፍ (ሚቸፈፈ ግባታ) ከሚብል፣ በጣም ሁለት ቡድኖች ድጋሚ ይለካሉና ትንሽ ትርጓሜ ያለው ቡድን ይመረጣል፤ ድጋሚ ግምት ቁጥር በሥርዓት ይመዝገባል፣ ሙላት መሣሪያ ጊዜያዊ ማስታገብያ ስለማይበኝ። አንድ ሁኔታ ለብዙ hio ስሪቶች ከተመዘገበ፣ ስሌት ውጤት ቀጣይነቱ ከፍተኛውን ከተሻለ ጠረፍ አይነት ጋር ያነጻጸራል። አስቀዳሚነት ወደ ደካማ ፈጸማ ይሄዳል፣ ጠንካራ ፈጸማ ጥራት ያለው JSON ለሰብሪያ ማንቆቅሮ መጻጸር ይጸንባል።

ተለያየ አኒ ማዕከል የሚያገናወዙ መዋጫ ሚናዎች ሁኔታ ጆሮ አስተዳደር ሃላፊነት በአገልጋይ ሥርዓት የተወሰደ ነው፣ አንድ ስሪት በሁለት ግልጽ የሚለያዩ የማስገባት ሁኔታዎች ውስጥ በረግታ ሊቀመጥ ይችላል፣ አንድ ዙር መካከለኛ ይሁን በጭማሪ ይለዋወጣል። ከ 2 እጥፍ ያነሰ ልዩነት በአንድ ዙር ውጤት ላይ ማወሰን አይመሰገንም፣ ድጋሚ ሰብሪያ ገብቶ ወይም `--sec`ን ቀስቶ ከዚያ ያነጻጸሩ።

${ ./bench/detail.md }

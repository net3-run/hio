# hio_bench

hio කොටස්වල cross-runtime benchmark suite එක। `buf`, `slab`, `queue`, `spawn` (cross-core grid wakeup සහ blocking offload ඇතුළත්), `timer`, `sync`, `signal`, `chan`, `net`, `fs`, `req`, `tls`, `dns`, `mock` benchmark කණ්ඩායම් 14 hio implementation එකට සම්බන්ධ කර ඇත; තරගපැරීන් සමඟ එකම යන්ත්‍රයේ සසඳයි。

target host සෑම එකක්ම සැබෑ hardware මත native run කරයි; heterogeneous simulator භාවිතා නොකරයි: compilation capability ඇති host එකක local compile + execute; `build: false` pure runtime devices (උදා: `6t`) `build.js` designated build machine මත cross-compile කර, artifacts real machines වෙත distribute කර native execute කරයි。Results host අනුව JSON ලෙස collect කරනු ලැබේ; merge විට deterministic fingerprint verify කරනු ලැබේ; final එය document හි performance section ලෙස render කරනු ලැබේ。

${ ./bench/overview.md }

## සමානතාව සහ මෙටාදත්ත

result row සෑම එකකම `meta` ඇත: implementation library version, compilation features, runtime thread count, underlying event reactor (`io_uring` / `epoll` / `kqueue` / `iocp` / `hio_exec` / `none`), Direct I/O ඇත/නැත, SIMD ඇත/නැත, skip reason, සහ `hio` runtime actually effective hardware tier summary `meta.profile`。

Linux host kernel `io_uring` support නොකළ විට (උදා: `6t` හි Linux 4.9), `hio` scenarios සියල්ල automatic `epoll` fallback හරහා run; `compio` සහ `monoio` එම host මත skip වේ, Linux fingerprint ට බලපෑමක් නොවේ。Skipped rows 0 ලෙස display නොකරයි; original JSON හි `meta.skip_reason` ඇත; detail table real measured rows පමණක් list කරයි, skipped rows summary වලට ඇතුළත් නොවේ。Runtime expose වන faults එක row පමණක් lose: measurement thread වල case error throw (උදා: kernel socket refuse) විට, benchmark framework එය catch කර row skip ලෙස record කර reason specify කරයි, remaining rows complete measurement; multi-host collection environment issue එකකින් invalidate නොවේ。

Direct I/O rows registration period target directory actual test කරයි: `HIO_BENCH_DIRECT_DIR` designated directory priority + exclusive; unset විට system temp directory, `/var/tmp` සහ current directory අනුපිළිවෙළෙන් probe; `O_DIRECT` (Linux) / `F_NOCACHE` (macOS) / `FILE_FLAG_NO_BUFFERING` (Windows) මොහු වලින් එකක් fail වූ විට skip, absolutely silent fallback to page cache while marking `direct = true` නොකරයි。`compio` on Linux `reactor` field `io_uring` ලෙස record කරයි。

`meta.profile` හි `Runtime::profile()` සහ `Runtime::cap()` විසින් වාර්තා කරන සැබෑවක් ලෙස ව්‍යාප්ත අගයන් සටහන් කර ඇත; `preset` ඉල්ලන අන්දම වෙනම සටහන් කරයි. ක්ෂේත්‍ර: `preset` (`balanced` / `latency` / `throughput` / `low_memory`), `page_byte` සහ `io_align`, `perf_cpu_cnt` / `eff_cpu_cnt`, `max_blocking`, `sq_cap`, `poll_mode` සහ `poll_us`, `net_busy_poll_us`, `napi`, සහ හැකියාව අංක `cap_sqpoll` / `cap_iopoll` / `cap_napi`. ඛණ්ඩිකාලය ප්‍රතික්ෂේප හෝ අඩු කළ `SqPoll` / `IoPoll` / NAPI පහරැවුමෙන් පසු `interrupt` සහ `napi = false` ලෙස පෙනේ; ඉල්ලන අගයන් සත්‍ය ලෙස ලියා නොමැත.

Single machine මත first `direct`, thread count, `preset`, `page_byte`, `poll_mode` / `poll_us`, `net_busy_poll_us`, `napi`, capability bits, `sq_cap` සහ `max_blocking` all identical groupings වල within speedup ratio compute; Direct I/O vs page cache, single-thread vs multi-thread, different hardware tier rows same average put නොකරයි。

Cross-host summary machine-independent intent keys (scenario, `direct`, thread count, `preset`, polling strategy, NAPI සහ capability bits) වලින් merge; `page_byte`, `sq_cap`, `max_blocking` local fairness keys වල only effective; therefore different hosts page size or ring depth වෙනස් වුවද summary one geometric mean ලෙස produce, separate non-additive groups වලට split නොවේ。`profile` නොමැති competitor rows same scenario default `hio` row grouping follow, control group still valid; completely no `meta` historical cache separate old data group ලෙස assign, real measured tier සමඟ mix නොකරයි。`reqwest` සහ `hyper` each independent row, single high/low-level client ලෙස merge නොකරයි。Original detail all rows + metadata retain, conditional re-verification facilitate。

### ඛණ්ඩ අන්දම් සහ NAPI සංසන්දනය

`net/tcp_echo_64b` දෙපළ `hio` රේඛාවෙන් වෙනම, දක්ෂණ අන්දම සංසන්දන තුනක් සහ NAPI සංසන්දනය එකක් තවත් ලියාපදිංචි කර ඇත; සියල්ලම ස්වායත්ත ක්‍රියාත්මක-කිරීම ඉවසුරු භාවිතා කරන අතර, පවතින දෙපළ රේඛා ID සහ රේඛා අර්ථ නිර්වචනය වෙනස් නොවන අතර, දෙපළ මධ්‍යමයකට ඇතුළත් නොවේ:

- `hio-latency`：`.preset(ProfilePreset::Latency)`，කාල රථ tick ප්‍රමාණය සෙම්පොඩි කර in-flight budget එක තද කරයි; preset එක polling mode එක derive කරන්නේ නැත.
- `hio-throughput`: `.preset(ProfilePreset::Throughput)`, වළලු ගැඹුර වැඩි කිරීම සහ ගමනින්-ඉවසිලි බාජ්මට් විශාල කිරීම.
- `hio-lowmem`: `.preset(ProfilePreset::LowMemory)`, වළලු ගැඹුර සහ අවහිර ඉවසිලි උපරිම අඩු කිරීම.
- `hio-napi`: runtime tier probe කර, `napi = true` set කර socket busy-poll budget assign, driver actual build time NAPI register කරයි。Linux only සහ kernel register accept (`Runtime::profile().napi` true) විට measure; otherwise row `meta.skip_reason` reason record කර, detail table ට enter නොකරයි。

ඉහත සංසන්දන රේඛා දෙපළ `hio` රේඛාව සමඟ පිට-පිට විස්තර වගුපුවේ පෙනේ; දළ විශ්ලේෂණයේ ඝාතක මධ්‍යමය තරඹකරුවන් සමාන කණ්ඩායමේ දෙපළ රේඛා පමණක් ගණන් කරන අතර, අන්දම සහ NAPI රේඛා දෙපළ මධ්‍යමයකට මිශ්‍ර නොවේ.

දළ විශ්ලේෂණය මුලින්ම සියලු සංසන්දනය-හැකි තත්ත්වයන් සහ වර්ගීකරණ හි ඝාතක මධ්‍යම වේග-වර්ධන අනුපාතය ලබා දෙන අතර, සෑම තත්ත්වයකටම ඉක්මන්ම hio ක්‍රියාත්මක කිරීම, හොඳම තරඹකරු සහ දෙපාක්ෂික මධ්‍යාත්මක කාලය ලැයිස්තු කරයි. හමුපුදුම එකක් පමණක් ඇති ප්‍රතිඵලය මිනුම් හමුපුදුම සෘජුවම සටහන් කරන අතර, බහු-හමුපුදුම එකතුවක් ලෙස අභිමත නොකරයි.

NAPI default off, explicit tier only control row apply; default `RuntimeBuilder::new()` still `Balanced` tier වලින් go。New control rows registry fingerprint change, merge results all hosts same build full re-run අවශ්‍යයි。

## සන්දර්භ

- `buf`: අලවනය/විමෝචනය (64B–1MB අන්දම් 4), හැන්ඩල් පිටපත්, පරාස දර්ශනය, ලිඛිත පිරවීම. `hio_buf` `Vec` සහ `bytes` සමඟ සංසන්දනය. අලවනය, ඉවසිලි-ගතකිරීම, පරාස දර්ශනය සහ `bytes`/`hio_buf` හැන්ඩල් පිටපත් අකුරු ගෙන යන අතර, තත්පරයකට ක්‍රියා ගණන පමණක් වාර්තා කරයි; `Vec` හි සම්පූර්ණ-කොටස් පිටපත් සහ ලිඛිත පිරවීම පමණක් අකුරු වේගය වාර්තා කරයි.
- `slab`: පැති ලියාපදිංචි/ඉවත් කිරීම සහ උණුසුම්-මූලිකය විසිලේෂණය. `hio_slab` හි ඝන `Slab` පරපුර පරීක්ෂාව නොමැති `slab` සමඟ සංසන්දනය; පරපුර ඇති `GenSlab` සහ පිටපත්-පදනම් `PagedSlab` පරපුර පරීක්ෂාව එකම කරන `slotmap` සමඟ වෙනම සංසන්දනය; ආරක්ෂණ ස්ථරයේ පමුණුවීම සහ තරඹකරු පරපුර ආරක්ෂණය සඳහා ගෙවන මිල වෙනම පෙනේ.
- `queue`: single-thread round-trip, cross-core single-producer single-consumer සහ four-producer four-consumer fan-out。Capacity 1024 `SpscRing`, `MpmcRing`, `OneSpsc` vs `crossbeam-queue` `ArrayQueue`; single-producer single-consumer ring additionally `rtrb` vs; unbounded segmented `SpscSeg`, `MpmcSeg` vs `SegQueue`。Cross-core scenario per batch 65536 messages, fixed batch timing; table single latency + tail latency that batch latency, throughput per-second messages ලෙස convert。Cross-core batch resident worker pool tasks only deliver, thread rebuild නොකරයි。
- `spawn`: empty task generate + join, yield round-trip, 64 task batch generate, cross-core grid remote wakeup, single + 64 concurrent blocking offload。`hio_exec` vs `tokio` (single-thread + multi-thread), `smol`, `compio`; Linux එතරහට `monoio`; `spawn/remote_wake` `hio_mesh::Sharded` four resident sharded inter rotation deliver; `spawn/blocking_round` සහ `spawn/blocking_batch64` `hio_exec::spawn_blocking` vs `tokio::task::spawn_blocking`, both sides runtime default blocking pool width retain (hio default limit 16, tokio default 512)।Multi-thread `tokio` row `tokio::spawn` batch tasks work-stealing worker threads real deliver, `LocalSet` වල spin නොකරයි。
- `timer`: sleep assemble + cancel, thousand-level concurrent sleep batch expiry, ready request timeout fast path。Virtual clock scenario (`timer/fire_batch_virtual`, hio + paused time tokio) vs real wall-clock scenario (`timer/fire_batch`, remaining runtimes) different scenario ID; report two clock types same comparison නොකරයි; each scenario `Work::Op` batch count (batch × concurrency) all runtimes maintain consistent。
- `sync`: සංශෝෂණ-රහිත ප්‍රති-කර්ම මුහුදු, කියැවීම/ලිඛිත මුහුදු ඉතා-කියැවීම සහ ඒකාය-ලිඛිත, සංඥා-මාත්‍රා, oneshot, සීමා-ගත mpsc, දැනුම් දීම ping-pong. `hio_sync` සහ `tokio::sync` එක එක රනවේලා ස්ථර සමඟ සංසන්දනය.
- `signal`: සෑම වටයකම තමාට සංඥාවක් යවා ලැබීම බලා, ඛණ්ඩිකාල යවීම + රනවේලා ධාවනය මාර්ගය මිනුම් කරයි. `hio_signal` `SIGUSR1` භාවිතා කරයි, `tokio::signal` `SIGUSR2` භාවිතා කරයි, සංඥා-කර්මකරු සෙට් දෙක එකම ක්‍රියාවලිය තුළ එකට පවතී; Unix පමණි එම තත්ත්වය ලියාපදිංචි කරනේ.
- `chan`: blocking full matrix + same-stack async matrix।
  - Blocking matrix: capacity 1, bounded 100, unbounded; `spsc`, `mpsc` (1/2/4/8/16 producers) සහ `mpmc` (2/4/8/16 symmetric fan-out) cover; additionally `select` (polling/random/biased), weighted multiplex (`multiplex`), wait group + async `oneshot`।
  - Competitors: `std`, `crossbeam-channel`, `flume`, `crossfire`, `kanal`, `async-channel`; `hio_chan` all connected।Blocking batch producer/consumer resident process-level worker pool; batch within tasks only deliver।
  - Async matrix `chan/rt_*`: `rt_spsc_b100`, `rt_mpsc4_b100`, `rt_mpmc4_b100`, `rt_select4_rr`, `rt_select4_typed_rr`, `rt_multiplex4`, `rt_oneshot`, `rt_spsc_local_b100`, `rt_mpsc4_local_b100`; capacity 1 park rows `rt_spsc_park`, `rt_mpsc4_park` + forced asymmetric control rows `rt_spsc_park_asym`, `rt_mpsc4_park_asym` (implementation name `hio-chan-asym`); throughput rows forced SC control `rt_spsc_b100_sc`, `rt_mpsc4_b100_sc` (implementation name `hio-chan-sc`)।
  - පැත තෝරාගැනීමේ නීති: ධාරිතාව `<= 256` වන විට `bounded_async` පෙරනිමිව සමමිතික SC මගින් යයි; අල්ලා තබන පේළියේ `_asym` සංසන්දනය අනෙක් පැත සිහින කරයි; `./tool/benchGuard.js` දෙකේ මධ්‍යක අනුපාත වලින් ප්‍රතිචක්‍ර සීමාව සකසයි. `rt_select4_typed_rr` සහ `rt_select4_rr` එකම ප්‍රොටොකෝලය සහ එකම පරාමිති අනුගමනය කරයි, තෝරුම්කරු `TypedSelect` (`Select` හි සමාන-වර්ග ආකාරික කවචය) වෙත මාරු කිරීම පමණි, ආකාරික කවචය අමතර වියදමක් ගෙන නොමැති බව තහවුරු කිරීම සඳහා; `rt_*_local_b100` `!Send` ප්‍රාදේශීය අවසන්-ඉවුදු භාවිතා කරයි, එක-ඊතල `HioCore` මත පමණක් ලියාපදිංචි වේ.
  - Competitor scope: `hio_chan` async endpoints `hio_exec` on run; `select` `SelectMode::Rr`; `multiplex` four independent ring `Multiplex`; `oneshot` native implementation; `tokio` spsc/mpsc `tokio::sync::mpsc`; `rt_select4_rr` + `rt_multiplex4` all four independent channels rotation start point `tokio::select!` (cancel-safe, no message loss); `rt_oneshot` `tokio::sync::oneshot`; `rt_mpmc4_b100` mpsc receiver non-clone නිසා skip; `async-channel`, `kanal`, `crossfire` native four-way async select/multiplex no; corresponding rows real-suspend fair `select`; `rt_oneshot` independent send task drive receiver suspend; `async-channel`/`kanal` oneshot `bounded(1)` single transfer simulate।
- `net`: loopback TCP, UDP + Unix domain scenarios।
  - Scenarios: 64B echo, 64-connection concurrent echo, 4KiB 4-layer proxy, 64KiB pipe stream, connection establishment rate, UDP ping-pong, 64-packet UDP batch, `net/udp_managed_64` (same loopback server managed pool receive vs classic caller buffer receive compare), Unix domain echo + 4-core echo grid।
  - Competitors: `std::net`, `tokio`, `smol`, `compio` (Linux additional `monoio`) + `hio_tcp`/`hio_udp`/`hio_uds`।
  - Single-thread model: single-connection echo, 4-layer proxy, UDP ping-pong, 64-packet UDP batch, connection establishment rate (`net/tcp_echo_64b`, `net/tcp_proxy_4k`, `net/udp_pingpong`, `net/udp_batch_64`, `net/tcp_conn_rate`) + two pipe streams (`net/tcp_pipe_64k`, `net/uds_echo_64k`) client + server tasks same runtime thread share; `tokio`/`smol`/`compio` peer model match; cross-thread wakeup scheduling latency transfer cost into නොකරයි।`net/udp_batch_64` hio row thread 1 only; both ends non-blocking batch receive + yield advance; driver park enter නොකරයි।
  - Dual-thread model: 64-connection echo (`net/tcp_echo_multi_64`) + `net/udp_managed_64` managed/classic two rows independent server thread retain; former hio row threads 2 (client 1 + server 1); `std` row per-connection one thread total 64 threads; single-core async model only measure; same-core-count model mix නොකරයි।
  - ක්‍රියාත්මක ව්‍යුහය: `bench/src/case/net/scene.rs` `NetRt` අදාප්ටර් trait භාවිතා කර සෑම දර්ශන සිරුරක්ම වරක් පමණක් ලියයි; `tokio`, `smol`, `std`, `compio` (Linux සඳහා අමතරව `monoio`) එකින් එක ප්‍රභේද සහ ලැයිඤ්ඤා/යොදවුම් අදාප්ටර් පමණක් ක්‍රියාත්මක කරයි; `hio` විෂේෂ දාම සහ ජාලය නිසා ස්වාධීන ක්‍රියාත්මකයක් තබා ගනී, නියත සහ ලියාපදිංචි වේදිකාවන් පමණක් ප්‍රති භාවිතා කරයි.
  - ප්‍රෝටෝකෝල විස්තර: hio සම්බන්ධතා සමූහ අතරේ ප්‍රති භාවිතය, TCP සැක්ට් සියල්ල සඳහා `TCP_NODELAY` ඉදිරිපත් කරයි, සම්පූර්ණ `write_all`, EOF `got == 0` නිරීක්ෂණයෙන් පරීක්ෂා කර සවි ආවර්තනය කරයි.
- `fs`: 64MiB sequential read (1MiB block), 4KiB random read (hot page cache), 64MiB sequential write (1MiB block), open/close file, 4×4KiB batch vector write; additionally hio side 4KiB Direct random read, 4KiB Direct random write + QD=16 high queue depth Direct read।
  - Competitors: `std::fs`, `tokio::fs`, `smol::fs`, `compio::fs` + `hio_fs` same-machine compare।
  - Buffer + cleanup: buffers timing loop outside pre-allocate + cross-batch reuse; write target explicit `truncate`।Temp files RAII guard delete: write target case release මැද delete; shared data files entire round end (including panic unwind) unified delete।Scenario names `1m`, `4k` block length refer; sequential read + write each 64MiB transfer।
- `req`: HTTP/1.1 + HTTPS connection reuse, 16 concurrent requests + 64KiB response body।
  - Client: `hio::req`, high-level async `reqwest` (`resp.bytes().await`) + low-level `hyper 1.x`; server timing batch outside resident; async clients blocking interface fallback නොකරයි।
  - Fairness: `hyper` tokio single-thread (`hyper-ct`) + 4-worker multi-thread (`hyper-mt`) two rows; `hio`/`reqwest` same loopback server, same HTTP/1.1 connection reuse, same TLS provider (rustls + ring) + session ticket disable; `reqwest` + `hyper` separate marking, merge නොකරයි।Report per-request wall-clock latency (`ns_med`) + requests per second; large response body rows byte throughput statistics।
- `tls`: TLS 1.3 full handshake (`tls/handshake_full`), session resumption handshake (`tls/handshake_resume`), 4KiB echo, 16MiB unidirectional stream।`hio_tls` `hio_tcp` on run vs `tokio-rustls`; server independent thread + runtime; full handshake group session ticket disable; resumption group server ticket issue + client same session store reuse; echo + unidirectional stream first batch connection establish + cross-batch hot connection reuse; only transfer timing; handshake per-sample mix නොකරයි।All sockets `TCP_NODELAY` enable।
- `dns`: static record hit, loopback UDP full-chain query, 64-concurrent same-name query + pure codec micro-benchmark।`hio_dns` minimal `tokio` baseline vs: hit scenario raw hash table lower bound; query scenario cache off, encode + send/receive + decode real overhead only; `dns/singleflight_64` hio 64 waiters single in-flight query merge verify, tokio baseline 64 datagrams send।`dns/codec_encode_query` + `dns/codec_decode_reply_a4` same name + same 4-A-record message; `hio_dns` stack codec vs `hickory-proto` 0.26।`hickory-resolver` second cache/transport/single-flight default completely different full async DNS stack introduce; therefore still not connected।
- `mock`: `hio_mock` සම්පූර්ණ-මාර්ග පිටු-පසු ප්‍රති-පරීක්ෂණ සහ අවිද්‍යුත් පමුණුවීම ගුණාංකය, තරඹකරු නොමැත.

## Benchmark සම්බන්ධය

trait is connection surface: sync scenarios `SyncCase` implement; async scenarios `Drive` adapter write once, all runtimes instantiate; channel library topology `ChanLib` (blocking), `MpmcLib` (multi-consumer) or shared `RtLib` (async endpoints, blocking + `rt` matrix same flavour) implement।Competitors `bench-library` feature separate trim; `bench` feature all include; `monoio` Linux only `bench-monoio` feature compile; Darwin/Windows dependency graph enter නොකරයි।

Local rapid iteration:

```sh
cargo run --profile bench -p hio_bench --example bench -- --filter slab
cargo run --profile bench -p hio_bench --example bench -- --filter chan/mpsc8 --imp hio
cargo run --profile bench -p hio_bench --example bench -- --list
```

Benchmark binary `bench` compilation tier: Cargo bench target `panic = "unwind"` forced; `release` tier `panic = "abort"`।

`--filter` තත්ත්ව නාමය අනුව, `--imp` ක්‍රියාත්මක නාමය අනුව අර්ධ-අතුර පෙරහැරීම, එකතු කළ හැක. ක්‍රියාත්මකකරු එකක් තනිවම ධාවනය කර `sample`, `perf` විශ්ලේෂණය සමඟ එක්කර ගැනීමට පහසුයි. `--exact` දෙකම සම්පූර්ණ-අතුර සමානතාවයට වෙනස් කරයි: තත්ත්ව නාමයන් කිහිපයක් සහල් තත්ත්වයේ පෙර-කොටසයි (`chan/rt_spsc_b100` සහ එහි අභියෝජිත SC සංසන්දනය `chan/rt_spsc_b100_sc`), අර්ධ-අතුර පෙරහැරීම අවස්ථාගතව රේඛා දෙකම එකවර තෝරයි, ක්‍රියාවලි-ස්ථරය ගණනය රේඛාවට බෙදීම නොහැක, සම්පූර්ණ-අතුර ගැළපුම මගින් රේඛාවක් තනිවම තෝරා ගත යුතුයි. `--sec` තනි කාල-නමුනාදානයක අරමුණු තත්පර සැකසයි, 0.001 සහ 1 අතර අගයන් පමණි පිළිගන්නේ, සීමාව ඉක්මවූ විට සෘජුව දෝෂ පිටවීම, නිහඬ කපාදැමීම නොකරයි; පෙරහැරීම පසු මිනිය හැකි අවස්ථා කිසිවක් නොමැති විට ද ශුන්‍ය-නොවන කේතයෙන් පිටවේ, දැනුම් දීම අනුව වර්ධිත `--filter` නැවත උත්සාහය කරයි.

`--out` designated report file each case complete මැද rewrite once; single case hang විට completed cases file retain; category re-run results merge; only normal exit full round complete; collector still exit code + registry fingerprint result usable verify।

එක-ක්ලික් මිනුම සහ දේවල් ලේඛන ප්‍රතිරූපණය (මාස්ටර ලැයිස්තුව `~/.config/action/bench.js` හි අපනයන වේචකයේ ඇත; `--local` පමණක් දියුණු කිරීමේදී එය අවශ්‍ය නොවේ):

```sh
./bench/bench/bench.js                        # සියලුම මාස්ටර
./bench/bench/bench.js --local                # ක්ෂේම මාස්ටරට පමණි (මූලික hostname ලබා ගනී)
./bench/bench/bench.js --local c1             # c1 නම් ක්ෂේම මාස්ටරේ කැශය පමණි (හෝ --local --name c1)
./bench/bench/bench.js --host n1,sea          # සඟවා ඇති මාස්ටර පමණි නැවත දියුණු කර අනිත් මාස්ටරේ පවතින කැශ් එතු කරයි
./bench/bench/bench.js --local c1 --offline   # --offline ඕනෑම මෝඩයක් සමඟ භාවිතා කළ හැක, S3 උඩුගත කිරීම අමතක කරයි සහ පවතින SVG සම්බන්ධක එහා ගනී
./bench/bench/bench.js --render --offline     # කැශ් පමණින් නැවත ප්‍රස්තාර සහ දේවල් ලේඛන ප්‍රතිරූපණය කරයි
```

සෑම මාස්ටරක් ස්වාධීනව ක්‍රියා කරයි: එකක් අසාර්ථක වීම අනිත් මාස්ටරට බලපෑමක් නොකරයි, අසාර්ථක වූ මාස්ටර පැරණි ප්‍රතිඵල වලින් වර්තමාන වාර්තාව නොමිනුනේ; ක්ෂේම යාවත්කරණය (`--local` / `--host`) පෙරනිමිව අනිත් මාස්ටරේ පවතින කැශ් එතු කර ප්‍රතිරූපණය අවසන් වූ පසු එතු කිරීම සිදු කරයි. Linux මාස්ටර පෙරනිමිව නිවර්තන `glibc` (`unknown-linux-gnu`) සමඟ සංයෝජනය කර මිනුම දියුණු කරයි, `musl` ව්‍යාප්තිකර්තේ මාන දත්ත මත බලපෑම වළක්වා. අසාර්ථක මාස්ටර පවතින ප්‍රමාණයක් තිබේ නම්, ව්‍යාපෘතිය ප්‍රතිරූපණය අවසන් වූ පසු අසාර්ථක හේතු ලැයිස්තුගත කර අ-ශුන්‍ය නිව්තාරක කෝඩ් එකෙන් අවසන් වේ.

## ක්‍රියාවලි-ස්ථර ආධාර

`./tool/perfAudit.js` ස්ථායී-තත්ත්ව මධ්‍යාත්මක පිළිතුරු නොදෙන ආධාර ලබා ගනී, ප්‍රත්‍යා නියමිත ලෙස `target/perf/<run_id>/<host>/` වෙත යවයි, පිටවීම හෝ සංඥාවක් ලැබුණු විට තාවකාලික ලියනය පිරිසිදු කරයි:

```sh
./tool/perfAudit.js hyperfine   # සිටි-ආරම්භය: net/tcp_conn_rate සහ fs/open_close
./tool/perfAudit.js asm --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js mca --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js strace --scene net/tcp_conn_rate --imp hio
```

`hyperfine` විශේෂයෙන් `sync; echo 3 > /proc/sys/vm/drop_caches` ට `--prepare` ලෙස ප්‍රථම වාසිය දෙයි; කෝර් එක විරෝධතාව දැක්වූ විට දිගු උෂ්මකරණයකට පහත බැසේ; `asm` `hio --bench audit_atomic` නිෂ්පාදනය ගොඩනගා, `objdump` මගින් නියෝජිත සංකේතවල මෙවලම් කේතය ඉවත් කරයි (`--package`/`--bench`/`--example` භාවිතයෙන් ඉලක්කය වෙනස් කළ හැක); `mca` එම සංකේතය `llvm-mca` ට පිරිදෙන බෝටලනෙක්ක වගුවක් ප්‍රතිදානය කරයි; `strace` `epoll_wait`/`io_uring_enter`/`read`/`write` වැනි පද්ධති ආදාන සංඛ්‍යාව ගණනය කරයි. `--runs` ධන පූර්ණ සංඛ්‍යාවක් ලෙස, `--warmup` අපූර්ණ පූර්ණ සංඛ්‍යාවක් ලෙස පරීක්ෂා කරනු ලැබේ; `--symbol` කුරුලු පෙරහලෙන් පසු අවම වශයෙන් එක් සංකේතයක් රැකිය යුතුය; සැබවින්ම ධාවනය වන උප විධිය මිස අදාළ නික්මුම් උප මැෆටිතුවන් නිර්මාණය කරයි. මෙවලම දේශීය මූලික ගොඩනැගීම අවශ්‍ය කරයි; දුරස් ආයතන වර්තමානයේ එකඟ මාර්ගයක් නොමැති අතර, SSH මගින් ඉලක්ක ආයතනයේ දේශීයව මෙම ස්ක්‍රිප්ට් ධාවනය කළ හැක (`tool/testRun.js` වැනි ධාවන අවලෝකනයන් `perfAudit.js` ට තවමත් සම්බන්ධ නොවේ, පසුව සම්බන්ධ කෙරෙනු ඇත).

## භාර-වෙන් ඒකක-කාර්යයකට

`./tool/insBench.js` `perf stat` මගින් තත්ත්වයක් කොපමණ කාර්යය සිදු කරයිද ගණනය කරයි, කොපමණ කාලය ගත වී ඇතද මිනුම් නොකරයි: අසල්‍යාමී ක්‍රියාවලි, turbo සංඛ්‍යාතය සහ සංඛ්‍යාත උපරිම `ns_med` කිහිප දේශක ප්‍රතිශත වෙනම් දක්වා ඔරලා, නියම-ගණන නොවෙනස්. එබැවින් "වෙනස් සැබවින්ම වඩා ඉරිත ද" නිර්ණය කිරීමේදී ඒක භාවිතා කරයි, "භාවිතකරු කොතරම් බලා ඉන්නේ ද" නිර්ණය කිරීමේදී `ns_med` භාවිතා කරයි.

```sh
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --repeat 3
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --base ./target/release/examples/bench
./tool/insBench.js --check
```

`perf stat` entire benchmark process cover: warmup, calibration + timing samples same row run; therefore tool `hio_bench` sampling structure (`iter`, `lat_iter`, `retry_cnt`) process actual processed unit count reconstruct; then per-message (or per-byte, per-operation) instruction count, cycle count, branch count, branch mispredict + L1 miss convert।`--repeat` median + repeat coefficient of variation; same build instruction count repeat measurement variation small; cross-session calibration staircase ratio difference slight systematic deviation।`--base` baseline + current binary alternating round measurement; single round sequential execution vs drift resistant।

`--check` ගොනු කළ ස්වයං පරීක්ෂාව ධාවනය කරයි. දිශාව: `TypedSelect` යනු `Select` හි ප්‍රභේද ආවරණයකි; එකින් එක මානයක ආදේශ ගණන සාධාරණත්වය තුළ සමාන විය යුතුය; චෝදනාකරු අවදි කිරීමේ මාර්ගය ඉමාද්දිය කළ පසු, ආදේශ ගණන සහ චක්ර ගණන එකම ආකාරයෙන් අඩු විය යුතුය, සහ `ns_med` වෙනස්වීම් දිශාව සමඟ.

මූලික-පරීක්ෂණ පෙරහැරීම දෙපළ අර්ධ-අතුර ගැළපුම, ගණනය සම්පූර්ණ-ක්‍රියාවලිය බැවින්, වරයකට රේඛාවක් පමණි මිනිය හැක: බහු-රේඛා ගැටුමකදී මෙවලම ස්වයංක්‍රීයව `--exact` වෙනස් කර නැවත උත්සාහය කරයි, තවම තෝරාගත නොහැකි නම් දෝෂයක් පෙන්වයි, විසුරුවා දැමූ වැරදි සංඛ්‍යා ලබා දීම නොකරයි. `perf_event_paranoid` අධික විට ද දෝෂ සමඟ පිටවේ, නිහඬව 0 පරතරම් නොකරයි.

## Metrics

එක් එක් ප්‍රවේෂය ඒකකයක් සම්පූර්ණ කළ හොත්තේ දක්වා ඡේදනා සංඛ්‍යාව ඡේදනා කර, ඉන්පසු ඉනිග 15 ක් විනිමය කර, මධ්‍යමය, මධ්‍යම පරිනත මාපාංගය, P05, P95 සහ විමුක්තව 128 ක් තනි සාධන පරිමාණයෙන් ලද P50 / P99 / P999 අග්‍රාන්ත විලම්බය වාර්තා කරයි; තනි සාධනය මූලික ආරංචික කණ්ඩායම් සංයුතියට වඩා කෙටි නම්, පරිමාණයක් ඒකකයක් විනිමය කර ඊට පසු ගණනය කර, සමූහයක් ලෙස `lat_iter` හි ඉදිරිපත් කරයි — නැනෝ තත්පර මට්ටමේ සාධන 0 ලෙස ආරංචික වී නොවනු ලෙස. නිරිඛිණ සමූහ තත්ත්ව (සම්පූර්ණ ගොනු පිළිගැනීම් වැනි) තනි සාධන වෙන් කළ නොහැකි බැවින්, ඒකකයේ ඉහළ අග්‍රාන්තය වෙනුවට භාවිතා කර ක්ෂේත්‍ර සම්පූර්ණව තබා ගනී (`lat_iter` 0). ධාවනය `Work` ඒකකයෙන් නිකුත් කරයි: බයිට රැය බව්ඨාවේ ධාවනය, ලිපි රැය msg/s, ක්‍රියා රැය බයිට වේගය ව්‍යාජ නොකරයි. සාම්පලයේ පරිනත මාපාංග මධ්‍යමයෙන් 10% ඉක්මවා, හෝ P95 මධ්‍යමයෙන් 1.5 ගුණයක් ඉක්මවා (ඉවහල් පරීක්ෂා) නම්, උපරිමයෙන් සමූහ දෙකක් නැවත මිනී සහ විසිරීම අඩු සමූහය තෝරා ගනී; නැවත මිනී සංඛ්‍යාව රැය සමඟ වාර්තා කර, බෙදාගනු ලබන යන්ත්‍රයේ තාවකාලික භාවිතය ඒකාබද්ධය අවදි වී නොවනු ලෙස කරයි. එකම තත්ත්වයකට hio ක්‍රමවේදයක් වඩා හැඳුන්වා දී ඇත්නම්, ඒකාබද්ධය වර්ධිතම එක තෝරා ගනී සහ ඉහළම ප්‍රතිදාව සමඟ සංසන්දනය කරයි. ප්‍රයත්තය සම්මත දෝෂයෙන් ගමන් කර, සම්මත ප්‍රතිදාව පිරිසිදු JSON ලෙස තබා ගනී එකතුවකට කියවීම සඳහා.

ප්‍රතිසමාන අවහිර සංචාලක තත්ත්වයේ තිරිගු කාර්ය සටහන් බලය ව්‍යවස්ථා ආරංචිකයේ ඇත; එකම ඉදිකිරීම නිර්විරෝධයෙන් අද්‍යාපන රටා දෙකකින් එකකට මාරු විය හැකි අතර, එක පුරවල් මධ්‍යමය ඒ අනුව ගුණාන්තයක් වෙනස් වේ. 2 ගුණයට අඩු වෙනසක් එක පුරවලින් නිගමනය කර ගත යුතු නොවේ; නැවත එකතු කර හෝ `--sec` වැඩි කළ පසු සංසන්දනය කරයි.

${ ./bench/detail.md }

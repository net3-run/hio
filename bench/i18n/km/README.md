# hio_bench

ឯកសារវាយតម្លៃបង្គោលឆ្លងអនុវត្តន៍របស់មូលដ្ឋាន hio។ ក្រុមបង្គោល 14 ក្រុម រួមទាំង `buf`、`slab`、`queue`、`spawn`（រួមការក្តើង mesh ឆ្លងកណ្ដាល និងការដកយកការបិទ）、`timer`、`sync`、`signal`、`chan`、`net`、`fs`、`req`、`tls`、`dns`、`mock` ទាំងអស់បានភ្ជាប់ទៅការអនុវត្ត hio រួចហើយ និងប្រៀបធៀបជាមួយផ្នែកប្រកួតប្រជែងលើម៉ាស៊ីនដូចគ្នា។

ម៉ាស៊ីនគោលដៅនីមួយៗដំណើរការជាដើមបង់លើឧបករណ៍ពិត មិនប្រើ emulator ប្រភេទពហុស្ថានភាពជំនួសទេ៖ ម៉ាស៊ីនដែលមានសមត្ថភាព compile នឹង compile និង execute លើម៉ាស៊ីនដូចគ្នា ចំណែកឯឧបករណ៍ execute បុរាណ `build: false`（ដូចជា `6t`）ត្រូវបាន cross-compile ដោយម៉ាស៊ីន build ដែល `build.js` បានប្រកាស ហើយលទ្ធផលត្រូវបានដឹកជញ្ជូនទៅម៉ាស៊ីនពិតមុនពេល execute ជាដើមបង់។ លទ្ធផលត្រូវបានប្រមូលផ្តុំជារបៀប JSON តាមម៉ាស៊ីន នៅពេលបញ្ចូលគ្នានឹងផ្ទៀងផ្ទាត់ fingerprint ថេរ ហើយចុងក្រោយបង់ច្បាប់ជាផ្នែកប្រសិទ្ធភាពក្នុងឯកសារ។

ម៉ាស៊ីន Linux ដែល kernel មិន support `io_uring`（ដូចជា Linux 4.9 នៃ `6t`） គ្រប់ឆាក `hio` ទាំងអស់នឹងដំណើរការតាមរយៈ `epoll` fallback ដោយស្វ័យប្រវត្តិ; `compio` និង `monoio` នឹង skip លើម៉ាស៊ីននេះ មិនប៉ះពាល់ដល់ `parity` នៃ Linux ទេ។ ជួរដែល skip មិន fake ជា 0 ទេ ប៉ុន្តែនឹងមាន `meta.skip_reason` នៅក្នុងលទ្ធផល ជាមួយបង្ហាញ "មិនអនុវត្ត" ក្នុងឯកសារ និងកំណត់មូលហេតុ។ ការពិបាកដែលបង្ហាញតែពេល runtime ក៏ប៉ះពាល់តែមួយជួរដែរ៖ នៅពេល test case បាញ់ error នៅក្នុង thread វាស់ (ដូចជា kernel reject socket) ក្នុងនោះ benchmark 框架នឹង capture panic នេះ តំណាងជួរទាំងមូលជា skip ហើយសរសេរមូលហេតុ ជួរផ្សេងៗបន្តវាស់បន្ត ការប្រមូលផ្តុំច្រើនម៉ាស៊ីនមិន cancel ដោយសារបញ្ហាបរិស្ថានកែហួរមួយទេ។ ជួរ Direct I/O នឹងវាស់មើល directory គោលដៅពិតប្រាកដក្នុងដំណាក់កាល register៖ directory ដែល `HIO_BENCH_DIRECT_DIR` បានប្រកាសមានអាទិភាព និងប្រើដាច់ខាត នៅពេលមិនបានកំណត់ នឹង explore ជាលំដាប់ system temp directory、`/var/tmp` និង directory បច្ចុប្បន្ន; ប្រសិនបើ `O_DIRECT`（Linux）/`F_NOCACHE`（macOS）/`FILE_FLAG_NO_BUFFERING`（Windows）មួយណាបរាជ័យ នឹង `reg.skip` មិន fallback ជាបិទដល់ page cache ហើយនៅតែ mark `direct = true` នោះទេ។ reactor meta នៃ `compio` លើ Linux ត្រូវបានកត់ត្រួតជា `io_uring` មិន mislabel ជា `epoll` ទៀតទេ។

## ភាពសុដី និង metadata

ជួរលទ្ធផលនីមួយៗមាន `meta`：version នៃស្លាយអនុវត្ត លក្ខណៈ compile ចំនួន thread នៅពេល runtime reactor ក្រោម（`io_uring` / `epoll` / `kqueue` / `iocp` / `hio_exec` / `none`） មាន Direct I/O ឬទេ មាន SIMD ឬទេ មូលហេតុ skip ហើយ summary កម្រិតឧបករណ៍ពិតប្រាកដដែល `hio` runtime បានអនុវត្ត `meta.profile`។

`meta.profile` កត់ត្រួតតម្លៃដែល `Runtime::profile()` និង `Runtime::cap()` បានរាយការណ៍ជាតម្លៃពិតប្រាកដ `preset` កត់តម្លៃដែលបានស្នើមួយដោយផ្ទាត់។ វាលរួមមាន `preset`（`balanced` / `latency` / `throughput` / `low_memory`）、`page_byte` និង `io_align`、`perf_cpu_cnt` / `eff_cpu_cnt`、`max_blocking`、`sq_cap`、`poll_mode` និង `poll_us`、`net_busy_poll_us`、`napi` ព្រមទាំង capability bit `cap_sqpoll` / `cap_iopoll` / `cap_napi`។ `SqPoll` / `IoPoll` / NAPI ដែល kernel reject ឬ downshift នឹងបង្ហាញជា `interrupt` ក្រោយ fallback និង `napi = false` មិនសរសេរតម្លៃដែលបានស្នើជាតម្លៃពិតទេ។

ក្នុងម៉ាស៊ីនតែមួយ គណនា speedup ក្នុងក្រុមដែល `direct`、ចំនួន thread、`preset`、`page_byte`、`poll_mode` / `poll_us`、`net_busy_poll_us`、`napi`、capability bit、`sq_cap` និង `max_blocking` ទាំងអស់ដូចគ្នា ហាមដាក់ជួរ Direct I/O ជាមួយ page cache ជួរ single-thread ជាមួយ multi-thread ឬជួរកម្រិតឧបករណ៍មិនដូចគ្នា ទៅក្នុង average ដូចគ្នា។ ការបង្រួបបង្រួមឆ្លងម៉ាស៊ីន បញ្ចូលតាម intent key ដែលមិនអាស្រ័យលើម៉ាស៊ីន（ឆាក、direct、ចំនួន thread、preset、យុត្តាវិធី polling、NAPI និង capability bit） `page_byte`、`sq_cap`、`max_blocking` មានអេក្យូណិចតែក្នុង fairness key របស់ម៉ាស៊ីនដំ; ដូច្នេះម៉ាស៊ីនខុសគ្នាដែលមាន page size ឬ ring depth ខុសគ្នាក៏បង្រួបបង្រួមជា geometric average មួយបាន មិន split ជាច្រើនក្រុមដែលមិនបូកចូលគ្នាទេ។ ជួរផ្នែកប្រកួតប្រជែងដែលគ្មាន `profile` ប្រើក្រុមដូចជួរ `hio` មលដៅនៃឆាកដូចគ្នា ដើម្បីធានាថាក្រុមប្រៀបធៀបនៅតែលុះក្លាច; cache បុរាណដែលគ្មាន `meta` ទាំងស្រុង ដាក់ជាក្រុម data ចាស់ដាច់ដោយឡែក មិន mix ជាមួយកម្រិតវាស់ពិតណាមួយទេ។ `reqwest` និង `hyper` ម្នាក់មួយជួរដាច់ដោយឡែក មិនបញ្ចូលជា high-level / low-level client តែមួយ។ រូបភាពលម្អិតដើមរក្សាជួរទាំងអស់ និង metadata ដើម្បងាយស្រួលប្តូរផ្ទៀងផ្ទាត់តាមលក្ខខណ្ឌ។

### កម្រិតឧបករណ៍ និងការប្រៀបធៀប NAPI

`net/tcp_echo_64b` ក្រៅពីជួរ `hio` មលដៅ បាន register ជួរប្រៀបធៀបកម្រិតបង្អួច 3 ជួរ និងជួរប្រៀបធៀប NAPI 1 ជួរ ទាំងអស់ប្រើ suffix អនុវត្តដាច់ដោយឡែក ដូច្នេះ ID និងសេម៉ង្ចិកជួរមលដៅដែលមានស្រាប់មិនប្តូរ ហើយមិនចូលទៅក្នុង average មលដៅដែរ៖

- `hio-latency`៖ `.preset(ProfilePreset::Latency)` បង្វាក់ time wheel tick ហើយបង្រួប budget in-flight; preset មិន derive polling mode ទេ។
- `hio-throughput`៖ `.preset(ProfilePreset::Throughput)` បង្កើន ring depth ហើយពង្រីក budget in-flight។
- `hio-lowmem`៖ `.preset(ProfilePreset::LowMemory)` បង្រួប ring depth និង ceiling នៃ blocking pool។
- `hio-napi`៖ អានកម្រិត runtime ដែលបាន probe ដាក់ `napi = true` ហើយកំណត់ budget socket busy-poll ដោយ driver register NAPI នៅពេល build ពិតប្រាកដ។ វាស់តែនៅ Linux ហើយ kernel ទទួល register（`Runtime::profile().napi` ជា true）; មិនដូច្នេ ជួរនោះនឹងកត់មូលហេតុតាម `meta.skip_reason` ហើយបង្ហាញ "មិនអនុវត្ត" ក្នុងលម្អិត មិនឱ្យវិនិច្ច័យពេញវង់បរាជ័យទេ។

ជួរប្រៀបធៀបខាងលើបង្ហាញស្របជួរ `hio` មលដៅក្នុងតារាងលម្អិត; geometric average នៃ overview រាប់តែជួរមលដៅដែលក្នុងក្រុមដូចផ្នែកប្រកួតប្រជែង ជួរកម្រិត និង NAPI មិន mix ទៅក្នុង average មលដៅទេ។

overview បង្ហាញ geometric average speedup នៃឆាក និង category ដែលអាចប្រៀបធៀបជាមុនសិន រួចរាយជួរជានិច្ចឆាកអនុវត្ត hio លឿនបំផុត ផ្នែកប្រកួតប្រជែងល្អបំផុត និង median ពេលវេលាទាំងពីរភាគី។ លទ្ធផលតែម៉ាស៊ីនតែមួយនឹងបង្ហាញម៉ាស៊ីនដែលបានវាស់ដោយផ្ទាល់ មិន fake ជាសំណុំឆ្លងម៉ាស៊ីនទេ។

NAPI បិទដោយលំនាំដើម កម្រិតបង្អួចក៏មានអេក្យូតែលើជួរប្រៀបធៀប; `RuntimeBuilder::new()` លំនាំដើមនៅតែដើរកម្រិត `Balanced` ID និងសេម៉ង្ចិកជួរមលដៅមិនប្តូរ។ ជួរប្រៀបធៀបថ្មីនឹងប្តូរ registry fingerprint ពេលបញ្ចូលលទ្ធផល ត្រូវ rerun ពេញលេញលើម៉ាស៊ីនទាំងអស់តាម build ដូចគ្នា។

${ ./bench/overview.md }

## ករណី

- `buf`៖ allocate / release（4 កម្រិត 64B ដល់ 1MB） clone handle view ចន្លោះ និង write fill។ `hio_buf` ប្រៀបធៀបជាមួយ `Vec` និង `bytes`។ ការ allocate、fetch pool、view ចន្លោះ និង clone handle នៃ `bytes`/`hio_buf` មិន copy byte ទេ គ្រាន់តែរាយ ops/s; តែ `Vec` ទាំង block copy និង write fill ប៉ុណ្ណោះដែលរាយ byte rate។
- `slab`៖ register / unregister កន្លែង និង search key ក្តៅ។ ឯកសារ `Slab` dense នៃ `hio_slab` ប្រៀបធៀបជាមួយ `slab` គ្មាន generation check; `GenSlab` មាន generation និង `PagedSlab` ប្រភេទ page ប្រៀបធៀបជាមួយ `slotmap` ដែល check generation ដូចគ្នា overhead របស់ស្រទាប់ shield ខ្លួន និងតម្លៃដែលផ្នែកប្រកួតប្រជែងបង់សម្រាប់ safety របស់ generation មើលឃើញដាច់ដោយឡែក។
- `queue`៖ round-trip single-thread、cross-core 1 producer 1 consumer និង 4 producer 4 consumer fan-out។ `SpscRing`、`MpmcRing`、`OneSpsc` capacity 1024 ប្រៀបធៀបជាមួយ `ArrayQueue` នៃ `crossbeam-queue` ring 1P1C ប្រៀបធៀបជាមួយ `rtrb` បន្ថែម; `SpscSeg`、`MpmcSeg` ប្រភេទ segment គ្មានព្រំដែន ប្រៀបធៀបជាមួយ `SegQueue`; ឆាក cross-core រាល់ batch 65536 ព័ត៌មាន វាស់តាម batch ថេរ ពេលវេលាមួយដង និង tail latency ក្នុងតារាងគឺជាពេលវេលានៃ batch នោះ throughput បាន convert ជា msg/s រួចហើយ។ ឆាក cross-core តែ dispatch តំណែងទៅ worker pool ធម្មតា មិន create thread ឡើងវិញទេ។
- `spawn`៖ បង្កើត និង join តំណែងទទេ、yield round-trip、បង្កើត batch 64 តំណែង、cross-core mesh ការក្តើងឆ្ងាយ、blocking offload ម្តង និង 64 concurrent។ `hio_exec` ប្រៀបធៀបជាមួយ `tokio`（single-thread និង multi-thread）、`smol`、`compio` លើ Linux មាន `monoio` បន្ថែម; `spawn/remote_wake` ដោយ `hio_mesh::Sharded` រក្សាបរិយាបាលរវាង shard 4 ដែលធម្មតា; `spawn/blocking_round` និង `spawn/blocking_batch64` ដោយ `hio_exec::spawn_blocking` ប្រៀបធៀបជាមួយ `tokio::task::spawn_blocking` ទាំងពីរទិសរក្សា blocking pool width លំនាំដើមនៃ runtime（hio លំនាំដើម ceiling 16 tokio លំនាំដើម 512）។ ជួរ multi-thread `tokio` ប្រើ `tokio::spawn` ដើម្បី dispatch batch តំណែងពិតប្រាកដទៅ worker thread របស់ work-stealing មិន spin លើ `LocalSet` ទេ។
- `timer`៖ បន្ទាប់ពី setup sleep រួច cancel、batch fire នៃ concurrent sleep កម្រិតរាប់ពាន់、timeout fast path នៃ request ដែល ready រួចហើយ។ Scene virtual clock（`timer/fire_batch_virtual` hio និង tokio ដែល pause time）និង scene ពេលវេលាពិត（`timer/fire_batch` runtime ផ្សេងៗទៀត）ប្រើ scene ID ខុសគ្នា របាយការណ៍មិនដាក់ clock ទាំងពីរក្នុងការប្រៀបធៀបដូចគ្នាទេ; `Work::Op` batch count នៃឆាកនីមួយៗ（batch × concurrency）រក្សាដូចគ្នានៅក្នុង runtime ទាំងអស់។
- `sync`៖ mutex គ្មាន contention、read-write lock shared read និង exclusive write、semaphore、oneshot、bounded mpsc、notify ping-pong។ `hio_sync` និង `tokio::sync` រៀបរាយ runtime ផ្ទាល់ខ្លួនប្រៀបធៀប same stack។
- `signal`៖ រាល់ round ផ្ញើ signal មួយដងទៅខ្លួនឯង ហើយរង់ចាំការដឹកជញ្ជូន វាស់ kernel delivery បូក runtime wake path។ `hio_signal` ប្រើ `SIGUSR1`、`tokio::signal` ប្រើ `SIGUSR2` handler ទាំងពីរអាចសុវត្ថិក្នុង process ដូចគ្នា; តែ Unix ទើប register ឆាកនេះ។
- `chan`៖ ម៉ាទ្រីស blocking ពេញលេញ——capacity 1（spsc）ព្រមទាំង bounded 100、unbounded × `spsc`、`mpsc`（1/2/4/8/16 producer）、`mpmc`（2/4/8/16 symmetric fan-out）បូក `select`（3 យុត្តាវិធី round-robin / random / biased）、`multiplex` មាន weight、guard រាប់ម៉ឺន wait group និង async oneshot; ការប្រៀបធៀប same stack async ដំណើរការលើ current thread នៃ tokio។ ផ្នែកប្រកួតប្រជែងជា `std`、`crossbeam-channel`、`flume`、`crossfire`、`kanal`、`async-channel` `hio_chan` បានភ្ជាប់រួចហើយ។ ក្រុម producer/consumer នៃ batch blocking ធម្មតានៅ process-level worker pool ក្នុង batch តែ dispatch តំណែង មិន `pthread_create` រាល់ round ទៀតទេ។ `chan/rt_*` មាន matriks async same stack បន្ថែម៖ `rt_spsc_b100`、`rt_mpsc4_b100`、`rt_mpmc4_b100`、`rt_select4_rr`、`rt_select4_typed_rr`、`rt_multiplex4`、`rt_oneshot`、`rt_spsc_local_b100`、`rt_mpsc4_local_b100`、park ដង់ស៊ី `rt_spsc_park`、`rt_mpsc4_park`（capacity 1 រាល់ message ត្រូវ park）ព្រមទាំងជួរប្រៀបធៀបដែល force asymmetric protocol `rt_spsc_park_asym`、`rt_mpsc4_park_asym`（ឈ្មោះអនុវត្ត `hio-chan-asym` capacity 1 ក្រោម `ASYNC_SC_MAX_BOUND` ដើមកំណើតជ្រើស symmetric SC ជួរប្រៀបធៀបត្រូវ force ទិសផ្សេងទៀតទើបវាស់បាន）ព្រមទាំងជួរប្រៀបធៀប force SC នៃ throughput `rt_spsc_b100_sc`、`rt_mpsc4_b100_sc`（ឈ្មោះអនុវត្តគឺ `hio-chan-sc` ទាំងពីរ）; ចំនួន message、capacity និង producer/consumer topology ស្រដៀង matriks blocking អត្តសញ្ញាណជួរប blocking ដដែលមិនប្តូរ។ `rt_select4_typed_rr` និង `rt_select4_rr` មាន protocol និង parameter ដូចគ្នា តែប្តូរ selector ទៅ single-type `TypedSelect`; `rt_*_local_b100` ប្រើ `!Send` local endpoint register តែលើ single-thread `HioCore`; ជួរ park ទាំងពីរ និងជួរប្រៀបធៀប `_sc` នៃ throughput រួមគ្នារក្សាប្រព័ន្ធ "capacity តូច ដើរ symmetric SC capacity ធំ និង unbounded ដើរ asymmetric" ដែលជ្រើសរើស `./tool/benchGuard.js` ប្រើ median ratio នៃទាំងពីរ ដើម្បីផ្តល់ regression ព្រំដែលអាច execute បាន។ កាតាឡុកផ្នែកប្រកួតប្រជែង៖ async endpoint នៃ `hio_chan` ដំណើរការលើ `hio_exec` `select` ប្រើ `SelectMode::Rr` `multiplex` ប្រើ `Multiplex` 4 ring ដាច់ដោយឡែក `oneshot` ប្រើ oneshot ដើម; spsc/mpsc នៃ `tokio` ប្រើ `tokio::sync::mpsc` `rt_select4_rr` និង `rt_multiplex4` គឺជាការប្តូរ rotation ចាប់ផ្តើមលើ 4 channel ដាច់ដោយឡែក របស់ `tokio::select!`（cancellation-safe មិនបាត់ message）`rt_oneshot` ប្រើ `tokio::sync::oneshot` `rt_mpmc4_b100` skip ដោយ `skip_reason` ព្រោះ mpsc receiver មិន clone បានទេ; `async-channel`、`kanal` និង `crossfire` គ្មាន 4-way async select/multiplex ដើម `rt_select4_rr`/`rt_multiplex4` របស់វាប្រើ 4 channel bounded ដាច់ដោយឡែក ជា fair `select` ពិតប្រាកដដែល suspend（rotation ចាប់ផ្តើម វិចត្រា 4 `recv` future ពេល 4 ទិសមិន ready ទេ register waker ទាំងអស់ ហើយ return `Pending` មិនប្រើ `try_recv` + `yield` fake blocking ទៀតទេ）`rt_oneshot` ដោយ send task ដាច់ដោយឡែក ដើរឱ្យ receiver suspend ពិត; oneshot នៃ `async-channel`/`kanal` ប្រើ `bounded(1)` ម៉ូក single handoff។
- `net`៖ 64B echo、64 កoneksi concurrent echo、4KiB L4 proxy、64KiB បំណាត់ pipe、rate បង្កើត koneksi、UDP ping-pong、UDP 64 កញ្ចប់ wholesale、`net/udp_managed_64`（ការប្រៀបធៀបរវាង managed pool receive និង classic caller buffer receive លើ loopback server ដូចគ្នា）echo Unix domain និង 4-core echo mesh។ `std::net`、`tokio`、`smol`、`compio`（Linux មាន `monoio` បន្ថែម）និង `hio_tcp`/`hio_udp`/`hio_uds` ប្រៀបធៀបលើឆាកដូចគ្នា; `hio` រក្សាទុក connection ឆ្លង batch ទាំង socket TCP បើក `TCP_NODELAY`、`write_all` ពេញលេញ、EOF `got == 0` check និង close cleanup។ ឆាកដែលរាល់ round-trip ម្តង ឬរាល់ flush socket buffer ម្តងត្រូវ wake ខាងដទៃ（single-connection echo、4KiB L4 proxy、UDP ping-pong、UDP 64 កញ្ចប់ wholesale និង rate បង្កើត koneksi គឺ `net/tcp_echo_64b`、`net/tcp_proxy_4k`、`net/udp_pingpong`、`net/udp_batch_64`、`net/tcp_conn_rate`）ព្រមទាំង pipe stream scene 2 ជួរ（`net/tcp_pipe_64k`、`net/uds_echo_64k`）ឱ្យ client និង server task ចែករំលែក thread runtime ដូចគ្នា ស្រដៀង peer model នៃ `tokio`/`smol`/`compio` ដើម្បីកុំដាក់ cross-thread wake scheduling latency ចូលក្នុង cost បញ្ជូន។ 64-connection echo（`net/tcp_echo_multi_64`）និងជួរ managed/classic នៃ `net/udp_managed_64` នៅតែរក្សា server លើ thread runtime ឯករាជ្យដាច់ដោយឡែក៖ រាល់ wake ម្តងនៃ client មាន in-flight ops សរឺចិត្ត មួយ wake បាន amortize ទាំង batch។ `net/tcp_echo_multi_64` ឥរិយាបថ `hio` ជា 2 thread（client 1 + server 1）`std` ជា 1 thread ក្នុងមួយ connection ទាំងមូល 64 thread ជួរនេះវាស់ single-core async model តែមួយ មិន mix ជាមួយ same-core-count model ទេ។ ជួរ multi/proxy/udp-batch ដែល `compio`/`monoio` មិន implement កត់ជា "មិនអនុវត្ត" ដោយច្បាស់លាស់តាម `skip_reason`។
- `fs`៖ 64MiB អានលំបង់（1MiB block）、4KiB random អាន（page cache ក្តៅ）、64MiB រសៀលលំបង់（1MiB block）、open/close ឯកសារ、4×4KiB batch vector រសៀល បូក hio side 4KiB Direct random អាន、4KiB Direct random រសៀល និង QD=16 កម្រិត queue ខ្ពស់ Direct អាន។ `std::fs`、`tokio::fs`、`smol::fs`、`compio::fs` និង `hio_fs` ប្រៀបធៀបលើម៉ាស៊ីនដូចគ្នា; buffer pre-allocate ក្រៅ timing loop ហើយ reuse ឆ្លង batch គោលដៅរសៀល explicit `truncate`។ ឯកសារ temp ត្រូវបាន RAII 守衛 លុប៖ គោលដៅរសៀល release ជាមួយ test case ឯកសារ data ចែករំលែកលុបរួមនៅចុង run ពេញលេញ（រួម panic unwind）។ `1m`、`4k` នៅក្នុងឈ្មោះឆាក មានន័យជា block length; អានលំបង់ និងរសៀលលំបង់ រាល់មួយ 64MiB។
- `req`៖ HTTP/1.1 និង HTTPS Keep-Alive connection reuse、16 concurrent request និង 64KiB response body server ធម្មតាក្រៅ timing batch និង async client `reqwest`/`hyper` មិន fallback ទៅ blocking API។ Client រៀងៗជា `hio::req`、high-level async `reqwest`（`resp.bytes().await`）និង low-level `hyper 1.x`។ `hyper` មាន 2 ជួរ tokio current-thread（`hyper-ct`）និង 4 worker multi-thread（`hyper-mt`）ប្រើ loopback server ដូចគ្នា HTTP/1.1 connection reuse ដូចគ្នា និង TLS provider ដូចគ្នាជាមួយ `hio`/`reqwest`（rustls + ring）ហើយ disable session ticket; `reqwest` និង `hyper` mark ដាច់ដោយឡែក មិន merge គ្នា។ របាយការណ៍ wall-clock ពេលវេលា per request（`ns_med`）និង request/s ជួរ response body ធំ រាប់តាម byte throughput។
- `tls`៖ TLS 1.3 ពេញលេញ handshake（`tls/handshake_full`）、session resume handshake（`tls/handshake_resume`）、4KiB echo、16MiB one-way stream។ `hio_tls` ដំណើរការលើ `hio_tcp` ប្រៀបធៀបជាមួយ `tokio-rustls`; server ប្រើ thread ឯករាជ្យ និង runtime ដាច់ដោយឡែក ក្រុម handshake ពេញលេញ disable session ticket ក្រុម resume ដោយ server issue ticket client reuse session store ដូចគ្នា; echo និង one-way stream បន្ទាប់ពី connection ដំបូង build រួច ប្រើ hot connection ឆ្លង batch វាស់តែ ផ្ទាល់ មិនដាក់ handshake ចូលក្នុង រាល់ sample ទៀតទេ។ ទាំងស socket បើក `TCP_NODELAY`។
- `dns`៖ static record ប្រហោច、loopback UDP ពេញលំខ្សែ query、64 concurrent query ឈ្មោះដូចគ្នា និង micro-bench ពេញលេញ codec។ `hio_dns` ប្រៀបធៀបជាមួយ `tokio` baseline ខ្លះ៖ ឆាកប្រហោចប្រើ raw hash table ជា lower bound ឆាក query បិទ cache វាស់តែ overhead ពិត នៃ encode、send/receive និង decode; `dns/singleflight_64` ផ្ទៀងផ្ទាត់ hio merge 64 waiter ទៅ in-flight query មួយដង baseline tokio វាផ្ញើ 64 datagram វិញ។ `dns/codec_encode_query` និង `dns/codec_decode_reply_a4` ប្រើ ឈ្មោះ ដូចគ្នា និង 4 A record ដូចគ្នា ប្រៀបធៀប stack codec នៃ `hio_dns` ជាមួយ `hickory-proto` 0.25។ `hickory-resolver` នឹង introduce ឯកសារ async DNS stack ទីពីរ ដែលមាន cache/transport/single-flight default ខុសគ្នាទាំងស្រុង ដូច្នេះនៅតែមិនភ្ជាប់ទេ។
- `mock`៖ `hio_mock` ពេញលំខ្សែ echo regression និង chaos overhead multiplier គ្មានផ្នែកប្រកួតប្រជែង។

## ភ្ជាប់សាកល្បង

trait ជា interface ភ្ជាប់៖ ឆាកសំរាប implement `SyncCase` ឆាក async ដំណើរការលើ `Drive` adapter ម្តង ឯង instantiate លើ runtime ទាំងអស់ ឯកសារ channel ប្រើ topology implement `ChanLib`（blocking）、`MpmcLib`（multi-consumer）ឬ shared `RtLib`（async endpoint blocking និង `rt` matriks ចែករំលែក flavour មួយ មិន maintain 2 ច្បាប់ទៀតទេ）។ ផ្នែកប្រកួតប្រជែង裁剪តាម feature `bench-ឈ្មោះឯកសារ` ដាច់ដោយឡែក feature `bench` រួមបញ្ចូលទាំងអស់; `monoio` តែ compile នៅក្រោម feature `bench-monoio` នៃ Linux មិនចូល dependency graph នៃ Darwin/Windows ទេ។

អកទ្ធម័រលឿនលើម៉ាស៊ីនគឺ:

```sh
cargo run --profile bench -p hio_bench --example bench -- --filter slab
cargo run --profile bench -p hio_bench --example bench -- --filter chan/mpsc8 --imp hio
cargo run --profile bench -p hio_bench --example bench -- --list
```

ប័រកម្មវិធីវាយតម្លៃប្រើបង់ប្រាស់ `bench` កម្រិតកំប្លង: `panic = "unwind"` របស់វាសមគរទៅនឹងស្តាន់ដារឡីប្រមូលកម្មវិធីស្តាទិក, ប៉ុន្តែ `immediate-abort` នៃកម្រិត `release` ត្រូវការសាងសង់ឡើងវិញ `core`។

`--filter` តាមឈ្មោះឆាក `--imp` តាមឈ្មោះអនុវត្ត ធ្វើ substring filter អាច stack គ្នា។ ដំណើរការអនុវត្តមួយដាច់ដោយឡែក ងាយស្រួល combine ជាមួយ `sample`、`perf` វិភាគ។ `--exact` ប្តូរទាំងពីរជា exact string match៖ ឈ្មោះឆាកមួយចំនួនជា prefix នៃឆាកដៃគូ（`chan/rt_spsc_b100` និងជួរប្រៀបធៀប force SC `chan/rt_spsc_b100_sc`）substring filter ត្រូវ select 2 ជួរ ដដែល ហើយ process-level counter មិន split ទៅជួរបាន មែនចំណាយ exact match ទើប select មួយជួរបាន។ `--sec` កំណត់ target seconds នៃ timing sample មួយ ទទួលតែ 0.001 ដល់ 1 ឆ្នេរ ត្រូវ error exit មិន silent truncate; ពេល filter រួចមិនមាន test case ដែលវាស់បាន ក៏ exit ដោយ non-zero code ដដែល ហើយបង្ហាញឱ្យប្រើ `--filter` ទូលំទូលាយជាងនេះ ព្យាយាមវិញ។

ឯកសារ report ដែល `--out` បានប្រកាស ទាញ rewrite ម្តងរាល់ពេល test case មួយចប់ ពេល test case មួយ hang test case ដែលរួចរាល់នៅតែនៅក្នុងឯកសារ អាច merge ជាមួយលទ្ធផល rerun តាម category; តែ exit ធម្មតា ទើបតំណាងថា round ពេញលេញ ដូច្នេះ collector នៅតែប្រើ exit code និង registry fingerprint ដើម្បីកំណត់ថាលទ្ធផលអាចប្រើបានឬទេ។

វាយតម្លៃ multi-host លើឧបករណ៍ពិត（បញ្ជីម៉ាស៊ីននៅក្នុង export array នៃ `~/.config/action/bench.js`）៖

```sh
bunx rs.bench            # ម៉ាស៊ីនទាំងអស់
bunx rs.bench -H local   # ម៉ាស៊ីនគឺតែ
```

ការសាកល្បងមួយ click និងការ render ឯកសារ (រួមមាន fingerprint ពិនិត្យ, SVG upload, offline re-render):

```sh
./bench/bench/bench.js                 # ម៉ាស៊ីនទាំងអស់
./bench/bench/bench.js --local         # តែម៉ាស៊ីនបច្ចុប្បន្ន
./bench/bench/bench.js --host n1,sea   # ប្រកាសម៉ាស៊ីន
./bench/bench/bench.js --render --offline
```

ម៉ាស៊ីន រៀងៗខ្លួន ដំណើរការ ដាច់ដោយឡែក៖ ម៉ាស៊ីន មួយ ដួល មិន ប៉ះពាល់ ម៉ាស៊ីន ផ្សេង ម៉ាស៊ីន ដួល មិន ប្រើ លទ្ធផល ចាស់ រាប់ ក្នុង របាយការណ៍។ កម្មវិធី រាយឈ្មោះ មូលហេតុ ដួល រួច ចាកចេញ ជាមួយ non-zero exit code។

## ភស្តុតាងកម្រិត process

`./tool/perfAudit.js` ប្រមូលភស្តុតាងដែល steady-state median មិនអាចឆ្លើយបាន រាយការណ៍固定ទៅ `target/perf/<run_id>/<host>/` ពេល exit ឬ receive signal ក៏ clean temp directory៖

```sh
./tool/perfAudit.js hyperfine   # ចាប់ផ្តើមត្រជាក់៖ net/tcp_conn_rate  និង fs/open_close
./tool/perfAudit.js asm --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js mca --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js strace --scene net/tcp_conn_rate --imp hio
```

`hyperfine` មានអាទិភាពប្រើ `sync; echo 3 > /proc/sys/vm/drop_caches` ជា `--prepare` ពេល kernel reject ក៏ downgrade ជា warm-up វែងជាង; `asm` build លទ្ធផល `hio --bench audit_atomic` រួចប្រើ `objdump` ដក machine code នៃ symbol ដែលបានប្រកាស（អាចប្រើ `--package/--bench/--example` ប្តូរ goal）; `mca` យក symbol ដូចគ្នា ផ្តល់ទៅ `llvm-mca` បង្ហាញ bottleneck table; `strace` រាប់ system call `epoll_wait`/`io_uring_enter`/`read`/`write` ជាដើម។ `--runs` ផ្ទៀងផ្ទាត់ជា positive integer `--warmup` ផ្ទៀងផ្ទាត់ជា non-negative integer `--symbol` បន្ទាប់ពី comma filter ត្រូវរក្សា symbol យ៉ាងហោចណាស់មួយ; តែ subcommand ដែល actual ដំណើរការទើប create output subdirectory ដែលត្រូវគ្នា។ ឧបករណ៍នេះតម្រូវ native compile លើម៉ាស៊ីនបច្ចុប្បន្ន; remote host ទាន់មិនមាន unified routing ទេ អាច execute script នេះ native លើ target machine តាមរយៈ SSH ដាច់ដោយឡែក（`tool/testRun.js` និង wrapper ដំណើរការផ្សេងៗមិនទាន់ភ្ជាប់ទៅ `perfAudit.js` អនាគតនឹងភ្ជាប់បន្ថែម）។

## ការងារក្នុងមួយឯកតា មិនអាស្រ័យលើ workload

`./tool/insBench.js` ប្រើ `perf stat` រាប់ថា ឆាកមួយនីមួយៗធ្វើការងារច្រើនដ្រឺម មិនមែនវាស់ថាវាចំណាយពេលច្រើនទេ៖ ដៃគូ process、turbo frequency និង frequency ceiling នឹង push `ns_med` រាប់សន់ percentage points ចំណែក instruction count នៅរឹង។ ដូច្នេះពេលកំណត់ថា "ការផ្លាស់ប្តូរត្រូវបានសន្សំសំចៃជាងមុនជាមុន" ប្រើវា ពេលកំណត់ថា "អ្នកប្រើរង់ចាំយ៉ាងណាស់" ទើបប្រើ `ns_med`។

```sh
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --repeat 3
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --base ./target/release/examples/bench
./tool/insBench.js --check
```

`perf stat` រង្វាញ benchmark process ទាំងមូល៖ warm-up、calibration និង timing sample ទាំងអស់ដើរជួរដូចគ្នា ដូច្នេះឧបករណ៍ build តាម sampling structure នៃ `hio_bench`（`iter`、`lat_iter`、`retry_cnt`）ដើម្បីសាងសង់ចំនួនឯកតាដែល process បាន handle ពិត រួច convert ជា instruction count（ឬ per byte、per op） cycles、branch count、branch mispredict និង L1 miss។ `--repeat` យក median ហើយផ្តល់ coefficient of variation រវាង repetitions៖ នៅក្នុង build ដូចគ្នា variation នៃ instruction count ជាធម្មតាមិនហួស 1% ចំណែក cross-session ដោយសារ calibration step ratio ខុសគ្នា អាចមាន systematic bias ប្រហែល 2%។ `--base` ឱ្យ baseline និង binary បច្ចុប្បន្ន measure វិលជុំរាល់ round ធន់ drift ជាង single-round sequential run។

`--check` ដំណើរការការផ្ទៀងផ្ទាត់ខ្លួន។ ទិសដៅ៖ `TypedSelect` ម៉ូណូស្តាត ត្រូវតែធ្វើការតិចជាង `Select` ពហុម៉ូដ (លើម៉ាស៊ីននេះ 409.7 ធៀប 452.0 ព្រឺម/សារ, ផលធៀប 0.907)។ ចំណេញដែលបានស្គាល់៖ មុននិងក្រោយការជួសជុលការរំឮក selector, binary ទាំងពីរត្រូវបានវាស់រួញគ្នា 3 វដ្ត, ចំនួនព្រឺមធ្លាក់ពី 541–553 ចុះសព្វដោយ 458–462 (−16.6%), ចំនួនស៊ីកល −19.0%, ដូចទិសដៅ −23% នៃ `ns_med`; មេគុណវ៉ារ្យ៉ាស្យុងនៃការធ្វើឡើងវិញនៅលើ build ដូចគ្នា 0.02%–1.1%។

ការម្ចៀររបស់ benchmark តាមលក្ខណៈលំនាំដើមជា substring matching, ការរាប់វិញគ្របដណ្តប់ whole-process, ដូច្នេះមួយពេលអាចវាស់បានតែមួយជួរ៖ ពេលប៉ះជួរច្រើនគ្រួសេត tool នឹងប្តូរទៅ `--exact` ដោយស្វ័យប្រវត្តិ, បើនៅត្រូវបានជ្រើសរើសមិនចុះទើប report error, មិនមែនឱ្យចំនួនដែល dilute មិនត្រឹមត្រូវ។ នៅពេល `perf_event_paranoid` ខ្ពស់ពេកក៏ report error ហើយ exit, មិនមានសំឡេងត្រឡប់ 0 ទេ។

## ប៉ារ៉ាម៉ែត្រ

ជួរនីមួយៗសង្កត់ចំនួនវដ្តសិន រហូតដល់ batch មួយសម្រាល sampling window, បន្ទាប់វាស់ពេល 15 គំរូ, រាយការណ៍ median, absolute median deviation, P05, P95, ក៏ well tail latency P50 / P99 / P999 ពី probe single-op 128 ដង; នៅពេល single-op ខ្លីជាង clock granularity នៃ platform, probe នឹងវាស់ពេល batch មួយចំនួន ops រួចបម្លែង, កត់ត្រូវ batch នៅ `lat_iter`, ដើម្បីកុំឱ្យ ops កម្រិត nanosecond ត្រូវបាន quantize ទៅ 0។ ករណី fixed-batch (ដូច whole-file scan) មិនអាច split single-op បាន, ដូច្នេះប្រើ upper tail នៃ batch sample សិន ហើយ hold fields ពេញលេញ (`lat_iter` ជា 0)។ Throughput ត្រូវបាន output ជាឯកតា `Work`: ជួរ bytes ផ្តល់ bandwidth, ជួរ messages ផ្តល់ msg/s, ជួរ operations មិន fake អត្រា bytes ទេ។ នៅពេល absolute deviation នៃ sample លើស 10% នៃ median, ឬ P95 លើស 1.5 ដង median (sporadic stall), វាស់ឡើងវិញត្រឹម 2 ក្រុម ហើយយកក្រុមដែលមាន dispersion តិចជាង, ចំនួនការវាស់ឡើងវិញត្រូវបានកត់ត្រូវ per row, ដើម្បីកុំឱ្យការចង់ប្រើម៉ាស៊ីន shared ខ្លីៗ អាច pollute summary។ ករណីមាន hio implementations ច្រើនក្នុង scenario ដូចគ្នា, summary យកដែលរហ័សបំផុត ដើម្បីប្រៀបធៀបជាមួយ competitor ល្អបំផុត។ Progress ចេញតាម stderr, stdout រក្សាជា pure JSON សម្រាប់ collector អាន។

នៅករណី cross-core blocking channel, សិទ្ធិ thread scheduling នៅក្នុងដៃ operating system, build ដូចគ្នាអាចស្ថិតស្ថេរនៅក្នុង wakeup pattern ខុសគ្នាពីរ, median មួយវដ្តក៏ផ្លាស់ប្តូរជាដង់។ សមាមាត្រមិនដល់ 2 ដងមិនគួរសន្និដ្ឋានពីមួយវដ្ត, ត្រូវវាស់ឡើងវិញ ឬ raise `--sec` រួចប្រៀបធៀប។

${ ./bench/detail.md }

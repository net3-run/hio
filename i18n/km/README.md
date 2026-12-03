# hio

រុនទីមកអាសុង ម៉ែម៉ូរីទាប មួយធានីក្នុងមួយខ្សែសរសេរកូដ ឆ្លងតាមផ្លាតកម្មវិធី ដែលបានរចនាឡើងសម្រាប់ម៉ាស៊ីនរក្សាទុកទិន្នន័យ និងការដឹកជញ្ជូនបណ្តាញច្រើនផ្លូវ។

ខ្សែសរសេរកូដដំណើរការនីមួយៗ ដំណើរការឯករាជ្យពង្រាយព្រឹត្តិករណីផ្ទាល់ខ្លួន និងអាងរក្សាទុកម៉ែម៉ូរី ផ្លូវក្តៅលុបបំបាត់សកម្មភាពអាតូមិក និងការប្រជែងលោក ហើយស្វ័យប្រវត្តិបញ្ជើញម៉ែម៉ូរីរូបរាងសរីរាង្គទទេទៅប្រព័ន្ធរដ្ឋប្រាកបប្រាស់ បន្ទាប់ពីកំពូលអត្រាចម្លើងច្រើនថយចុះ។

## ការវាយតម្លៃផលិតភាព

ប្រមូលផលដើមបទលើឧបករណ៍ពិត 11 គ្រឿង ប្រៀបធៀបលើឧបករណ៍ដូចគ្នាជាមួយ `tokio` `smol` `compio` `monoio` និងវេស្ដារី channel queue និង buffer bytes ផ្សេងៗ គ្របដណ្តប់លើ Linux (x86_64, aarch64) macOS និង Windows សរុបមាន 103 ករណីអាចប្រៀបធៀប។ មធ្យមធរណីមាត្រនៃអត្រាព្រលានចម្រើនសម្រាប់គ្រប់ករណីគឺ ×1.4 (ធៀបជាង 1 មានន័យថា hio លឿនជាង)៖

| ផ្លាតហ្វរម | ចំនួនម៉ាស៊ីន | មធ្យមធរណីមាត្រផលធៀបល្បឿន |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

សម្ព័ន្ធសម្របសម្រួលមូលដ្ឋាន（×6.6），ការបកស្រាយឈ្មោះតំបន់（×4.4），ម៉ោងកំណត់（×3.8），សញ្ញា（×3）និងការបង្កកិច្ចការ（×2.6）លេញមុខ ផ្លូវទំនាប បណ្តាញ និងអតិថិជនក្តីសុំ បានសមកម្រិតមូលដ្ឋាន（×1） គឺតែតារាងកន្សែង（×0.7）នៅខ្ចះខាន ចំណុចពង្រឹងបានកំណត់នៅ [issue](https://atomgit.com/net3/hio/tree/main/issue/todo)។ សរុបតាមប្រភេទ ការប្រៀបធៀបតាមស្ថានភាពនីមួយៗ និងលម្អិតតាមម៉ាស៊ីន សូមមើល [របាយការណ៍វាយតម្លៃ](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md)។

## លក្ខណៈសំខាន់

- ការរៀបចំមួយស្កូរ៖ ក្បាលទំហាន់មានការរាប់តម្រង់ 56 បាយត, ម្លិះត្រៀមខ្លួនថេរ 2 KB ដ៏សម្របសម្រួលជាមួយលីសខ្វើលចូលជិត, កង់ពេលវេលាប្រឡាក់ផែនរូប 4 KB, អង្គរចង់មួយស្កូរក្រោម 64 KB, ផ្លូវក្តៅគ្មានបញ្ញាអតូមិក។
- ការចេញទឹកកម្ចង្គទំព័ររូបវន្តដោយប្រយុត៖ តារាងកន្លែងជម្រើសអង្គុយសង្វាក់ពីរស្រទាប់សម្រាប់ទំព័រតូច 4 KB រួមជាមួយរូបមន្តវិភាគសូន្យ `PagedGenSlab` គាំទ្រព្រំក្រោមជំនាន់មុខវិទ្យាល្មាណូតូនិចដើម្បីការពារមិនឱ្យច្លាងខុស អាងព្រំទ្រង់តុល្យភាពទំព័រ 5 កម្រិតប្រកាសម្នើវិញម៉េចអូទ័ររូបវន្តដោយស្វ័យប្រវត្តិតាមកម្រិតទឹករំកិល រួមជាមួយ crate ឯករាជ `hio_idle` នៅលើ Linux 20,000 តំណភ្ជាប់ TCP ទទួលទុកមានការប្រើប្រាស់ផ្ទាំងទ្រប្រចាំតំណភ្ជាប់គ្រាន់តែ 15 បៃ (ផ្ទាំងទ្រសរុប 311.2 KiB មើលលម្អិត [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) និង [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem))។
- ដំណើរការកម្មវិធីបើក native សម្រាប់គ្រប់មូលដ្ឋាន៖ Linux ប្រើ `io_uring` ជាលំនាំដើមនៅ kernel ទំនើប (5.1+) រក្សា kernel offload, ហើយត្រឡប់ទៅ `epoll` ដោយស្វ័យប្រវត្តិក្នុង kernel ចាស់ ឬកុងទឺណែរមានកម្រិត; អាចកំណត់តាម `RuntimeBuilder::backend` / `Backend` ឬ `HIO_LINUX_BACKEND`, ហើយស្វែងរក backend ពិតជាក់ស្តែងតាម `Runtime::backend()`; macOS តម្រូវឱ្យសមស្របនឹងកម្រិតសេវា core ធំ/តូច និង tips អំពី byte ព្រឹត្តិការណ៍; Windows រួមបញ្ចូល 0-byte liveness probe និង ring I/O មិនប្រើ thread។ មូលដ្ឋាននីមួយៗបែងចែកជា package ដាច់ដោយខ្លួនឯង ហើយ compile ដាច់ដោយខ្លួនឯង។
- ការតម្រូវឱ្យសមស្របតាមមូលដ្ឋាន៖ នៅពេល build រកឃើញ low power, cgroup CPU quota និង NUMA local node, ប្តូរទៅប្រើ interrupt wait ដោយស្វ័យប្រវត្តិ, ជៀសវាង kernel polling thread ហើយបែងចែក ring queue នៅ local node; blocking thread ត្រូវបានបង្វាក់ចុះតាមមូលដ្ឋាន (macOS background service level, Windows EcoQoS, Linux កំណត់ទៅ energy-efficient core set), អាច override ដោយ `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`។
- កាក់ពិសេសតាមលក់ស៊ី៖ មូលដ្ឋានបណ្តាញ, ការផ្ទេរទិន្នន័យរលូត, ឯកសារទិន្នន័យ, សុកេតដែនក្នុង, អាន-សរសេរឯកសារ, បំបែកឈ្មោះដែន, ការផ្ទេរអ៊ែនក្រៀង និងការស្នើសុំអត្ថបទ ដកចេញពីគ្នា, បើកពិសេសតាមតម្រូវការ, ម៉ូឌុលមិនបើកមិនមានការខ្ពស់កំបង់។
- ការជួលម្ចាស់កម្មវិធីសុទ្ធនាម៖ គ្រាដទាំងអស់ផ្អែកលើការជួលម្ចាស់កម្មវិធី និងគំរូគ្មានចម្លងទំព័រសម្រគម, កម្លាំងអ៊ែនក្រៀងប្រើការប្រែសម្រួលឥតគិតថ្លៃគ្មានរងកម្មវិធីពីរ និងគាំទ្រដកចេញពីក្រណាត, ម៉ាស៊ីនស្នើសុំប្រើគន្លឹះស្ថានីសម្តើង និងការស្កេនវិចង្គត់ទំទង់កម្រិតពាក្យ។

## រចនាសាមញ្ញម៉ូឌុលស្តុកស្តា

គម្រោងរួមបញ្ចូលសមាជិក workspace 33 គូ៖ crate ខ្លឹមសារ 30 ចែករៀងគ្នាជា 7 ក្រុម គឺកិច្ចសន្យា គោល មូលដ្ឋាន POSIX មុខខាងក្រោយ ការរៀបចំ វិសាល និងផ្ទាំងមុខ បន្ទាប់ពីនោះជាកម្មវិធីវិភាគឆ្លងរ៉ាណាយម `hio_bench` ស្តង់ដារប្រៀបធៀប memory ទទួលទុកឯករាជ `hio_bench_mem` និងកញ្ចប់ឧបករណ៍ Ctrl+C `hio_ctrl_c`។

1. ក្រទមន្ទាត់៖ `hio_trait` (protocol បំបែក buffer, តុបតាំង hardware, រំលើក cross-core និង orthogonal driver trait)។
2. ក្រមូលដ្ឋាន៖ `hio_slab` (intrusive linked list និង micro page slot table), `hio_buf` (raw pointer បំបែក, non-atomic slice buffer, 5 កម្រិត memory pool និង general-purpose stream combinator), `hio_queue` (cross-process lock-free shared memory ring, sequence lock slot table និង address wait synchronization)។
3. ក្រាម POSIX មូលដ្ឋាន៖ `hio_posix` (ក្របខ័ណ្ឌ POSIX ដែល backend Linux និង macOS ចែករំលែក) `hio_linux_sys` (ឯកតានិទ្ធិប្រព័ន្ធដែល event loop Linux ទាំងពីរចែករំលែក) `hio_fsblock` (file engine បណ្តាប់ បង្កើត file driver forwarding ដោយ `fs_driver_impl!`) `hio_reactor` (readiness engine ដែល event loop POSIX ទាំងពីរចែករំលែក បង្កើត socket driver forwarding ដោយ `tcp_driver_impl!` `udp_driver_impl!` `net_driver_impl!` និង `uds_driver_impl!`)។
4. ក្រាមខាងក្រោយ៖ `hio_uring` (តភ្ជាប់ `io_uring` ring ដោយផ្ទាល់ ឥតក្របខ័ណ្ឌ multi-shot waiter ចែករំលែក state machine `multishot`) `hio_linux` (auto-adaptation `io_uring` និង `epoll`) `hio_epoll` `hio_mac` `hio_win` backend សាកល្បង chaos ដាក់ជាក់លាក់ខាង memory `hio_mock` និង bare-metal backend `hio_bare`។ Socket និង file driver នៃ `hio_epoll` និង `hio_mac` ត្រូវបានបង្កើតដោយ macro នៃក្រាមមូលដ្ឋាន រក្សាតែ event loop public handle និង platform system call។
5. ក្រស្ថិតិទិស័យ៖ `hio_exec` (single-core event loop និង lazy-start blocking pool), `hio_sync` (stack-inline zero-heap-allocation synchronization primitive), `hio_mesh` (lazy-allocation cross-core channel mesh តាមតម្រូវការ), `hio_chan` (blocking និង asynchronous lock-free channel)។
6. ជាន់វិសាល៖ `hio_signal` `hio_net` `hio_tcp` `hio_idle` `hio_udp` `hio_uds` `hio_fs` `hio_dns` `hio_tls` និង `hio_req`។
7. ជាន់ផ្ទាំងមុខ៖ `hio_macro` (ម៉ាក្រូប្រតិកម្មស្តង់ដារស្វ័យប្រវត្តិរូប គ្មានសារពើពន) និងផ្ទាំងមុខប្រមូលផ្តុំស្តាទិកកម្រិតខាងលើ `hio` (ឈ្មោះកញ្ចប់ និងឈ្មោះវិទ្យុសិរភាពគឺ `hio` ប្រាហ្មណ៍ការរួមបញ្ចូល និងប្រព្រួលបញ្ចូលប្រគូរសម្គាល់ជាមួយ `#[doc(hidden)]` លក្ខណៈ `idle-poll` រក្សាទុកតែនៅជាន់ផ្ទាំងមុខនេះប៉ុណ្ណោះ)។
8. ស្រទាប់អាដាប់ទ័រ៖ `hio_ctrl_c` (ឡាត់សម្រាប់ការស្ទង់សួរ `Ctrl+C` នៅពីលើ facade ដែលអាស្រ័យលើលក្ខណៈពិសេស `signal` របស់ `hio`)។
9. កម្មវិធីវិភាគ៖ `hio_bench` (ស្តង់ដារសមត្ថភាពឆ្លងរ៉ាណាយម) និង `hio_bench_mem` (ចម្បតិភាព memory តំណភ្ជាប់ទទួលទុកក្នុងដំណើរការបែងចែក)។

## ការប្រើប្រាស់ និងឯកសារ

ការបំបែកភារកិច្ច និងការវិវត្តន៍រចនាសម្ព័ន្ធ សូមមើល [issue](https://atomgit.com/net3/hio/tree/main/issue)។ ឈ្មោះប្រអប់នៃប្រអប់门面 គឺជា `hio` ហើយឈ្មោះ library គឺជា `hio`។

Facade ដោយព្រឹត្តបើកតែ `macro` ។ ឧទាហរណ៍ single-core ខាងក្រោមត្រូវបើក `req` feature (ដោយស្របទៅ `tcp`  `dns`  `tls`  `fs`) ឧទាហរណ៍ multi-core ត្រូវបើក `tcp` ។

ឧទាហរណ៍ដំណើរការអប្បបរមាមួយខ្សែសរសេរកូដ៖

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // បង្កើត client ហើយដាក់ HTTPS request អាន response body ពេញលេញ
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### បន្ថែមឯកសារថ្មី

មមាមប្រាស់ facade `hio::tcp` បានបន្ថែមមមាមប្រាស់សម្រួលក្នុងដើមនៃ core បច្ចុប្បន្ន ដើម្បីកុំត្រូវបង្កើត `NetCore` ដោយដៃ៖

```rust
#[hio::main]
async fn main() -> std::io::Result<()> {
    let listener = hio::tcp::listen("127.0.0.1:8080")?;
    let stream = hio::tcp::connect_host("example.com", 443).await?;
    // ...
    drop((listener, stream));
    Ok(())
}
```

- `listen` / `listen_reused`៖ បំពង់អាសយយុតា listen នៅ core runtime បច្ចុប្បន្ន, អង្គភាពទីពីរបើកការប្រើប្រាស់វិញអាសយយុតា។
- `connect`៖ ភ្ជាប់អាសយយុតាចំនួន។
- `connect_host`៖ ភ្ជាប់ផ្ទាល់ IP ឡីតេរ៉ាល់; ឈ្មោះ domain បកស្រាយ A/AAAA បែងចែក ហើយ race មិនត្រូវគ្នាសម្រាប់រាល់អាសយយុតា, ប្រភេទមិនល្អឬអាសយយុតាងាប់បាត់បង់តែផ្នែកតូចមួយនៃ RTT មួយ។
- `hio::dns::current_resolver` / `try_current_resolver`៖ ទទួលបាន resolver ក្នុង thread នៃ core បច្ចុប្បន្ន។

ផ្នែក buffer និង ឯកសារ បានបន្ថែមមមាមប្រាស់ 2 ថ្មី៖

- `hio::buf::ReadRentExt::append(buf)`៖ អានចូលផ្ទាល់ក្នុងតម្ថកម្រាស់ដែលនៅសល់នៃ `Vec` ហើយពង្រីកប្រវែង, ពេលតម្ថកម្រាស់ទទេស្មើ 0 ត្រឡប់ `Ok(0)`, មិនបង្កើតការចែកចាយកណ្ដាល។
- `AsyncWriteAtRent::write_at(&self, buf, off)`៖ write ត្រឹមត្រូវប្តូរទៅ receiver រួម, backend ប្រកាសតាម offset ច្បាស់លាស, write ច្រើននៃ interval មិនដាក់បង្វ្ញអាចនៅក្នុងសំណង់ពេលតែមួយ។

`Ctrl+C` / `SIGTERM` ការស្កាត់មើល crate ឯករាជ្យ [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c)។

ឧទាហរណ៍ស្តាប់ឆ្លុះចម្រាស ច្រើនខ្សែសរសេរកូដ (គ្មានការខ្ពស់ក្របដ្យូងឆ្លងខ្សែសរសេរកូដ)៖

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // bind និង reuse listen address
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // រៀបចម្អលដោយ managed window ហើយ zero-copy សរសេរត្រឡប់ដូចដើម
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```

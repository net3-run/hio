# hio

រុនទីមកអាសុង ម៉ែម៉ូរីទាប មួយធានីក្នុងមួយខ្សែសរសេរកូដ ឆ្លងតាមផ្លាតកម្មវិធី ដែលបានរចនាឡើងសម្រាប់ម៉ាស៊ីនរក្សាទុកទិន្នន័យ និងការដឹកជញ្ជូនបណ្តាញច្រើនផ្លូវ។

ខ្សែសរសេរកូដដំណើរការនីមួយៗ ដំណើរការឯករាជ្យពង្រាយព្រឹត្តិករណីផ្ទាល់ខ្លួន និងអាងរក្សាទុកម៉ែម៉ូរី ផ្លូវក្តៅលុបបំបាត់សកម្មភាពអាតូមិក និងការប្រជែងលោក ហើយស្វ័យប្រវត្តិបញ្ជើញម៉ែម៉ូរីរូបរាងសរីរាង្គទទេទៅប្រព័ន្ធរដ្ឋប្រាកបប្រាស់ បន្ទាប់ពីកំពូលអត្រាចម្លើងច្រើនថយចុះ។

## លក្ខណៈសំខាន់

- ការរៀបចំមួយស្កូរ៖ ក្បាលទំហាន់មានការរាប់តម្រង់ 56 បាយត, ម្លិះត្រៀមខ្លួនថេរ 2 KB ដ៏សម្របសម្រួលជាមួយលីសខ្វើលចូលជិត, កង់ពេលវេលាប្រឡាក់ផែនរូប 4 KB, អង្គរចង់មួយស្កូរក្រោម 64 KB, ផ្លូវក្តៅគ្មានបញ្ញាអតូមិក។
- ការរើសរំលោបម៉ែម៉ូរីរូបរាងសរីរាង្គអេឡាសទិក៖ តារាងទ្រង់ម៉ែម៉ូរីមីក្រូ 4 KB ស្រទាប់ពីរ គ្រប់គ្រងជាមួយមាតិកាពេលវេលាតិចតួចបំផុតដើម្បីការពារករណីគ្រោះថ្នាក់, អាងរក្សាទុកទំព័រផ្ទុកសមាមាត្រ 5 កម្រិត ស្វ័យប្រវត្តិបញ្ជើញម៉ែម៉ូរីរូបរាងសរីរាង្គតាមទឹកក្តៅរលើង-ចុះ, ម៉ែម៉ូរីរូបរាងសរីរាង្គសម្រាប់ភ្ជាប់ទំនាក់ទំនងទទេ 100,000 ម៉ែម៉ូរីទាបជាង 13 MB។
- ដំណើរការកម្មវិធីបើក native សម្រាប់គ្រប់មូលដ្ឋាន៖ Linux ប្រើ `io_uring` ជាលំនាំដើមនៅ kernel ទំនើប (5.1+) រក្សា kernel offload, ហើយត្រឡប់ទៅ `epoll` ដោយស្វ័យប្រវត្តិក្នុង kernel ចាស់ ឬកុងទឺណែរមានកម្រិត; អាចកំណត់តាម `RuntimeBuilder::backend` / `Backend` ឬ `HIO_LINUX_BACKEND`, ហើយស្វែងរក backend ពិតជាក់ស្តែងតាម `Runtime::backend()`; macOS តម្រូវឱ្យសមស្របនឹងកម្រិតសេវា core ធំ/តូច និង tips អំពី byte ព្រឹត្តិការណ៍; Windows រួមបញ្ចូល 0-byte liveness probe និង ring I/O មិនប្រើ thread។ មូលដ្ឋាននីមួយៗបែងចែកជា package ដាច់ដោយខ្លួនឯង ហើយ compile ដាច់ដោយខ្លួនឯង។
- ការតម្រូវឱ្យសមស្របតាមមូលដ្ឋាន៖ នៅពេល build រកឃើញ low power, cgroup CPU quota និង NUMA local node, ប្តូរទៅប្រើ interrupt wait ដោយស្វ័យប្រវត្តិ, ជៀសវាង kernel polling thread ហើយបែងចែក ring queue នៅ local node; blocking thread ត្រូវបានបង្វាក់ចុះតាមមូលដ្ឋាន (macOS background service level, Windows EcoQoS, Linux កំណត់ទៅ energy-efficient core set), អាច override ដោយ `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`។
- កាក់ពិសេសតាមលក់ស៊ី៖ មូលដ្ឋានបណ្តាញ, ការផ្ទេរទិន្នន័យរលូត, ឯកសារទិន្នន័យ, សុកេតដែនក្នុង, អាន-សរសេរឯកសារ, បំបែកឈ្មោះដែន, ការផ្ទេរអ៊ែនក្រៀង និងការស្នើសុំអត្ថបទ ដកចេញពីគ្នា, បើកពិសេសតាមតម្រូវការ, ម៉ូឌុលមិនបើកមិនមានការខ្ពស់កំបង់។
- ការជួលម្ចាស់កម្មវិធីសុទ្ធនាម៖ គ្រាដទាំងអស់ផ្អែកលើការជួលម្ចាស់កម្មវិធី និងគំរូគ្មានចម្លងទំព័រសម្រគម, កម្លាំងអ៊ែនក្រៀងប្រើការប្រែសម្រួលឥតគិតថ្លៃគ្មានរងកម្មវិធីពីរ និងគាំទ្រដកចេញពីក្រណាត, ម៉ាស៊ីនស្នើសុំប្រើគន្លឹះស្ថានីសម្តើង និងការស្កេនវិចង្គត់ទំទង់កម្រិតពាក្យ។

## ការវាយតម្លៃផលិតភាព

ប្រៀបធៀបក្នុងម៉ាស៊ីនដូចគ្នា ជាមួយ `tokio`, `smol`, `compio`, `monoio` និងឈុតផ្លូវ, ជួរ និង byte buffer ផ្សេងៗ លើម៉ាស៊ីនពិត 11 គ្រឿង, បែរចាំ Linux (x86_64, aarch64), macOS និង Windows, ទាំងស្រុង 100 ស្ថានភាពអាចប្រៀបធៀប។

មាឌមធ្យមរាស្សីអត្រាបង្កើនល្បឿន ប្រៀបធៀបជាមួយប្រឌិតល្អបំផុត (ច្រើនជាង 1 មានន័យថា hio លឿនជាង)៖

| ទ្វារ | ចំនួនម៉ាស៊ីន | អត្រាបង្កើនល្បឿន |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

រដ្ឋប្បវេណិធ្វើត្រឹម, បំបែកឈ្មោះឌូម៉ែន, សញ្ញា, កន្សោងពេលវេលា និងការបង្កើតទំហាន់ លឿនជាងច្រើន; ការឆ្លើយតបត្រឡប់តាមបណ្តាញ packet រត់ និងក្តារ slot នៅតែខកខ្ចាន, ភាពខុសគ្នានិងការកែលម្អកត់ត្រង់នៅ [issue](https://atomgit.com/net3/hio/tree/main/issue/todo)។ សរុបតាមចំណុច, ប្រៀបធៀបម្នាក់ម្នង និងព័ត៌មានម៉ាស៊ីននីមួយៗ មើល [របាយការណ៍វាយតម្លៃ](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md)។

## រចនាសាមញ្ញម៉ូឌុលស្តុកស្តា

វិស័យការងាររួមមាន workspace member ចំនួន 31៖ ក្រ 6 ជាន់ ជាមួយក្រ POSIX មូលដ្ឋាន សរុប 30 core crate, ពង្រីកដោយបន្ថែម cross-runtime វាយតម្លៃ suite `hio_bench`។

1. ក្រទមន្ទាត់៖ `hio_trait` (protocol បំបែក buffer, តុបតាំង hardware, រំលើក cross-core និង orthogonal driver trait)។
2. ក្រមូលដ្ឋាន៖ `hio_slab` (intrusive linked list និង micro page slot table), `hio_buf` (raw pointer បំបែក, non-atomic slice buffer, 5 កម្រិត memory pool និង general-purpose stream combinator), `hio_queue` (cross-process lock-free shared memory ring, sequence lock slot table និង address wait synchronization)។
3. ក្រ POSIX មូលដ្ឋាន៖ `hio_posix` (POSIX wrapper រួមគ្នារវាង backend Linux និង macOS), `hio_linux_sys` (system primitive រួមគ្នារវាង event loop 2 របស់ Linux), `hio_fsblock` (blocking file engine), `hio_reactor` (ready engine រួមគ្នារវាង POSIX event loop 2)។
4. ក្រ backend៖ `hio_uring` (zero-wrapper ភ្ជាប់ `io_uring` ring ដោយផ្ទាល់), `hio_linux` (`io_uring` និង `epoll` តម្រូវឱ្យសមស្របដោយស្វ័យប្រវត្តិ), `hio_epoll`, `hio_mac`, `hio_win`, កម្មវិធីបើកសាកល្បង chaos ជាក់លាក់ pure-memory `hio_mock` និង bare-metal backend `hio_bare`។
5. ក្រស្ថិតិទិស័យ៖ `hio_exec` (single-core event loop និង lazy-start blocking pool), `hio_sync` (stack-inline zero-heap-allocation synchronization primitive), `hio_mesh` (lazy-allocation cross-core channel mesh តាមតម្រូវការ), `hio_chan` (blocking និង asynchronous lock-free channel)។
6. ក្រដែន៖ `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` និង `hio_req`។
7. ក្រ façade៖ `hio_macro` (pure std library zero-dependency procedural macro) និង top-level static assembly façade `hio`។
8. វាយតម្លៃ suite៖ `hio_bench` (cross-runtime benchmark វាយតម្លៃ)។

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

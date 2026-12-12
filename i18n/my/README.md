# hio

ပလက်ဖောင်းအားလုံးတွင် သုံးနိုင်သော၊ core တစ်ခုလျှင် thread တစ်ခုတည်း၊ memory နည်းလွှာ async runtime ဖြစ်ပြီး storage engine နှင့် multi-path network transport အတွက် အထူးဒီဇင်နယ်ထားသည်။

execution core တစ်ခုစီသည် private event loop နှင့် memory pool ကို အသီးသီး run လုပ်ပြီး hot path တွင် atomic operation နှင့် lock contention ကို ပယ်ဖျက်ကာ high concurrency peak ပြီးသွားချင်း OS သို့ idle physical memory ကို auto return ပြန်လွှတ်သည်။

## စွမ်းဆောင်ရည် benchmark

Physical machine ၁၁ ခုအပေါ် native compile လုပ်ပြီး `tokio`၊ `smol`၊ `compio`၊ `monoio` နှင့် channel၊ queue၊ byte buffer library များနဲ့ တူညီသော machine ပေါ်မှာ compare လုပ်ထားပါတယ်။ Linux (x86_64၊ aarch64)၊ macOS နှင့် Windows ကို ဖြည့်အားထုတ်ပြီး စုစုပေါင်း compare လုပ်နိုင်တဲ့ scenario ၁၀၃ ခု ရှိပါတယ်။ Scenario အားလုံး၏ geometric mean speedup ratio မှာ ×1.4 (၁ ထက်ကြီးရင် hio ပိုမြန်တာ) ဖြစ်ပါတယ်။

| Platform | Host အရေအတွက် | Geometric mean speedup |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

တစ်ပြိုင်နက် လုပ်ဆောင်မှု ရှေ့နောက် တိုက်ဆိုင်မဲ့ (×6.6)၊ domain name resolution (×4.4)၊ timer (×3.8)၊ signal (×3) နှင့် task spawning (×2.6) တို့ ဦးဆောင်နေပြီး၊ channel၊ network နှင့် request client သည် baseline (×1) နှင့် ညီမျှသွားပြီ၊ slot table (×0.7) သာမည်ဆဲ နောက်ကျနေသည်၊ တိုးတက်မှုများကို [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) တွင် မှတ်တမ်းတင်ထားသည်။ အမျိုးအစား ပေါင်းစပ်၊ အခန်းကဏ္ဍအလိုက် နှိုင်းယှဉ်ချက်နှင့် တစ်စီစီ ရှိအသေးစိတ် တွေကို [စမ်းသပ်မှု အစီရင်ခံစာ](https://atomgit.com/net3/hio/blob/main/bench/suite/bench/i18n/zh/README.md) တွင် ကြည့်နိုင်သည်။

## အဓိကအင်္ဂါရုများ

- တစ်ကောရ် scheduling: 56-byte offset counting task header, 2 KB fixed ready ring နှင့် intrusive overflow linked list, 4 KB bitmap hierarchical timer wheel; တစ်ကောရ် resident memory 64 KB မျော်ကွာသည်၊ hot path တွင် atomic instruction လုံးဝမပါ။
- ရုပ်ပိုင်းဆိုင်ရာ စာမျက်နှာ အီလတ်စတစ် ပြန်လည်သုံးသပ်ခြင်း: 4 KB အသေးစား စာမျက်နှာ အဆင့်နှစ်ဆင့် bitmap slot table နှင့် zero-discriminant `PagedGenSlab` မှတစ်ဆင့် တစ်လမ်းစွဲ generation lower bound ဖြင့် မှားယွင်းတိုက်ဆိုင်မှု ကာကွယ်ခြင်း၊ အဆင့်ငါး page-aligned buffer pool သည် sliding water mark အရ ရုပ်ပိုင်းဆိုင်ရာ memory ကို အလိုအလျောက် ပြန်လည်သုံးသပ်သည်; `hio_tcp` ၏ `idle` module နှင့် ပေါင်းစပ်သုံးလျှင် Linux တွင် 20,000 idle TCP connections တစ်ခုစီတွင် heap သုံးစွဲမှု 15 bytes သာရှိသည် (heap memory စုစုပေါင်း 311.2 KiB၊ [hio_tcp::idle](https://atomgit.com/net3/hio/blob/main/network/tcp/src/idle.rs) နှင့် [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) ကို ကြည့်ပါ)။
- platform အားလုံး native driver: Linux သည် modern kernel (5.1+) တွင် default အဖြစ် `io_uring` ကို အသုံးပြုပြီး kernel offload ကို ထိန်းသိမ်းထားသည်၊ old kernel သို့မဟုတ် restricted container တွင် `epoll` သို့ အလိုအလျောက် fallback လုပ်သည်၊ `RuntimeBuilder::backend` / `Backend` သို့မဟုတ် `HIO_LINUX_BACKEND` ဖင့် specify လုပ်နိုင်ပြီး၊ `Runtime::backend()` ဖင့် actual backend ကို query လုပ်နိုင်သည်။ macOS သည် big.LITTLE core service level နှင့် event byte hint ကို adapt လုပ်ထားပြီး၊ Windows သည် zero-byte liveness probe နှင့် threadless I/O ring ကို integrate လုပ်ထားသည်။ Platform တစ်ခုချင်းစီကို independent package ဖင့် isolated compile လုပ်သည်။
- Platform အလိုအလျောက် tune လုပ်ခြင်း: build လုပ်သည့်အခါ low-power၊ cgroup CPU quota နှင့် NUMA local node ကို detect လုပ်ပြီး၊ အလိုအလျောက် interrupt wait သို့ ပြောင်းသုံး၊ kernel polling thread မဖြစ်ပေါ်အောင် ကာကွယ်ပြီး local node တွင် ring queue ကို allocate လုပ်သည်။ Blocking thread ကို platform အလိုက် degrade လုပ်သည် (macOS background service level၊ Windows EcoQoS၊ Linux efficiency core set သို့ limit)၊ `HIO_LOW_POWER`၊ `HIO_CGROUP_CPU_QUOTA`၊ `HIO_NO_NUMA_LOCAL` ဖင့် override လုပ်နိုင်သည်။
- Orthogonal capability slice - network foundation၊ streaming transport၊ datagram၊ local domain socket၊ file I/O၊ DNS resolution၊ encrypted transport၊ HTTP request တို့ ခြားလွဲထားပြီး demand အလိုက် feature activate လုပ်ကာ module activate မထားလျှင် compile cost မရှိ။
- Pure ownership borrowing - full-stack ownership borrowing + managed window zero-copy model၊ encrypted stream သည် double buffer မသုံးဘဲ in-place encryption/decryption + kernel offloading support၊ request engine သည် inline site key + word-width vector scanning သုံး။

## ပိုင်းခြားထားသော ပက်ကေ့ဂျ်ဖွဲ့စည်းပုံ

Workspace သည် dependency direction အရ အလွှာခွဲထားသည်: contract၊ foundation၊ POSIX base၊ backend၊ scheduling၊ domain နှင့် protocol၊ application၊ facade၊ ထို့ပြင် cross-runtime benchmark suite။ အလွှာတိုင်း အောက်က အလွှာကိုသာ dependency ရှိပြီး၊ နှစ်သက်သူတစ်ဦတစ်ဦ သီးခြား publish လုပ်နိုင်သည်။

1. Contract layer: `hio_trait` (buffer decomposition protocol၊ hardware topology၊ cross-core wakeup နှင့် orthogonal driver traits)။
2. Foundation layer: `hio_slab` (intrusive linked list နှင့် micro-page slot table)၊ `hio_buf` (raw pointer decomposition၊ non-atomic slice buffer၊ five-tier memory pool နှင့် generic stream combinator)၊ `hio_queue` (cross-process lock-free shared memory ring၊ sequence lock slot table နှင့် address wait synchronization)။
3. POSIX အခြေခံအရည်: `hio_posix` (Linux နှင့် macOS backend များ ချိတ်ဆက်သုံးသော POSIX wrapper), `hio_linux_sys` (Linux event loop နှစ်ခု ချိတ်ဆက်သုံးသော system primitive များ), `hio_fsblock` (blocking file engine၊ `fs_driver_impl!` ဖြင့် file driver forwarding ကို ဖန်တီးပေးသည်), `hio_reactor` (POSIX event loop နှစ်ခု ချိတ်ဆက်သုံးသော readiness engine၊ `tcp_driver_impl!`၊ `udp_driver_impl!`၊ `net_driver_impl!` နှင့် `uds_driver_impl!` ဖြင့် socket driver forwarding ကို ဖန်တီးပေးသည်)။
4. Backend အရည်: `hio_uring` (wrapper မပါဘဲ `io_uring` ring ကို တိုက်ရိုက်ချိတ်ဆက်သည်၊ multi-shot waiter များက `multishot` state machine ကို ချိတ်ဆက်သုံးသည်), `hio_linux` (`io_uring` နှင့် `epoll` ကို အလိုအလျောက် ချိန်ညှိပေးသည်), `hio_epoll`, `hio_mac`, `hio_win`, pure-memory deterministic chaos test backend `hio_mock` နှင့် bare-metal backend `hio_bare`။ `hio_epoll` နှင့် `hio_mac` ၏ socket နှင့် file driver များကို အခြေခံအရည် macro များဖြင့် ဖန်တီးပေးပြီး၊ event loop၊ public handle များနှင့် platform system call များသာ ချန်ထားသည်။
5. Scheduling layer: `hio_exec` (single-core event loop နှင့် lazy-start blocking pool)၊ `hio_sync` (stack inline zero-heap-allocation sync primitives)၊ `hio_mesh` (on-demand lazy-allocated cross-core channel mesh)၊ `hio_chan` (blocking နှင့် async lock-free channel)။
6. နယ်ပယ်နှင့် ပရိုတိုကောအလွှာ: `hio_signal`၊ `hio_net`၊ `hio_tcp`၊ `hio_udp`၊ `hio_uds`၊ `hio_fs`၊ `hio_dns`၊ `hio_tls` နှင့် `hio_req`၊ client နှင့် server တွင် အတူအသုံးပြုသော `hio_http_base` (HTTP/1.1၊ HTTP/2 နှင့် HTTP/3 တွင် အတူအသုံးပြုသော field grammar၊ Huffman နှင့် prefix integer)၊ `hio_h2` (HPACK၊ RFC 9113 frame encode/decode နှင့် single-core generation broadcast gate) နှင့် `hio_http1` (SIMD control byte scanning၊ RFC 9110 token table၊ field line splitting၊ pre-read window နှင့် chunked decoding)။
7. Application layer: `hio_srv` (HTTP/1.1, HTTP/2 နှင့် HTTP/3 server)၊ `hio_srv_mw` (generic HTTP middleware: trusted client IP, CORS, request body size limit နှင့် request duration)၊ `hio_restart` (zero-downtime listen handoff နှင့် eBPF traffic splitting)၊ `hio_quic` (QUIC transport)၊ `hio_quic_dcid` (QUIC DCID layout, userspace stack နှင့် eBPF restart routing တို့အကြား shared)၊ `hio_h3` (HTTP/3 နှင့် QPACK)၊ `hio_api_core` (single-core icode RPC kernel)၊ `hio_api_cookie` (device Cookie middleware နှင့် extractor)၊ `hio_api_captcha` (captcha retry credential extractor)၊ `hio_api_gen` (zero-macro API scan နှင့် code generation)၊ `hio_cert` (single-core dynamic cert cache) နှင့် `hio_cert_trait` (cert loading contract)။
8. Facade layer: `hio_macro` (pure stdlib zero-dependency procedural macro) နှင့် top-level static assembly facade `hio` (package name နှင့် library name အားလုံး `hio`၊ internal tuning နှင့် wiring symbols တွေကို `#[doc(hidden)]` ဖြင့် အပိတ်အပေါက် ပြုလုပ်ထားသည်)။
9. Evaluation suite: `hio_bench` (cross-runtime performance benchmark) နှင့် `hio_bench_mem` (isolated process idle connection memory proof)။

## အသုံးပြုမှုနှင့် interface

အလုပ်ခွဲခြင်းနှင့် architecture evolution အတွက် [issue](https://atomgit.com/net3/hio/tree/main/issue) ကိုကြည့်ပါ။ Gateway package ၏ package name မှာ `hio` ဖြစ်ပြီး library name မှာ `hio` ဖြစ်ပါတယ်။

Facade default တွင် `macro`၊ `epoll`၊ `uring` တွေကို ဖွင့်ထားသည်; အောက်ပါ single-core example အတွက် `req` feature (implicit တွင် `tcp`၊ `dns`၊ `tls`၊ `fs` တွေလည်း ပါဝင်သည်) ကို ဖွင့်ရမည်၊ multi-core example အတွက် `tcp` ကို ဖွင့်ရမည်။

facade တွင် `hio::slab` general-purpose slot table၊ `hio::http` wire-format grammar နှင့် encode/decode၊ `hio::mock` deterministic test backend တို့ကိုလည်း ထုတ်ဖော်ပေးထားသဖြင့်၊ protocol implementation နှင့် test များကို lower-level package များနှင့် တိုက်ရိုက်ချိတ်ဆက်စရာမလိုဘဲ တိုက်ရိုက်ပြန်အသုံးပြုနိုင်သည်။

ကိုရ် တစ်ခုတည်းသော minimal execution example:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // client ကို ဖန်တီးပြီး HTTPS request ကို ပို့ကာ complete response body ကို ဖတ်မည်
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### အလွယ်ကူသော interface

`hio::tcp` facade တွင် current core ပေါ်မူတည်သော လိုက်လက် functions များ ထပ်မံထည့်သွင်းထားပြီး၊ `NetCore` ကို လက်ဖြင့် သဖန်သားရန် မလိုတော့ပါ:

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

- `listen` / `listen_reused` - current runtime core တွင် listen address ကို bind လုပ်ရန်၊ `listen_reused` သည် address reuse ကို ဖွင့်ထားသည်။
- `connect` - numeric address သို့ connect လုပ်ရန်။
- `connect_host` (`dns` feature လိုအပ်): IP literal တွေကို တိုက်ရိုက် ချိတ်ဆက်သည်; domain name တွေကို A/AAAA interleaved resolve လုပ်ပြီး တစ်ခုချင်းစီကို staggered timing ဖြင့် race သုံးစွဲသည်၊ မကောင်းသော family သို့မဟုတ် သေနေသော address တစ်ခုတည်းအတွက် RTT တစ်ခု၏ အပိုင်းအစသာ နေ့ကြောင်းပါသည်။
- `hio::current_resolver` / `hio::try_current_resolver`: current core တွင် thread-local resolver ကို ရယူသည်။

Buffer နှင့် file-side အလွယ်ကူသော interface များ:

- `hio::buf::ReadRentExt::append(buf)` - `Vec` ၏ remaining capacity တွင် တိုက်ရိုက် ဖတ်သွင်းပြီး length ကို ချဲ့ထွင်ကာ၊ remaining capacity သည် zero ဖြစ်သည့်အခါ `Ok(0)` ပြန်သွင်းပြီး၊ intermediate allocation မထွက်စေပါ။
- `AsyncWriteAtRent::write_at(&self, buf, off)` - positioned write ကို shared receiver အဖြစ် ပြောင်းလဲထားပြီး၊ backend သည် explicit offset ဖြင့် submit လုပ်ကာ၊ disjoint intervals များ၏ writes များသည် တစ်ပြိုင်နက် in-flight ဖြစ်နိုင်သည်။

Multi-core symmetric listening example (cross-core queue cost မရှိ) -

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    use hio::buf::AsyncWriteRent;
    // listening address ကို bind လုပ်ပြီး reuse လုပ်မည်
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |mut stream, _peer| {
            // managed window ဖြင့် accept လုပ်ပြီး ပထမဖြစ်သွေးအတိုင်း ပြန်ရေးသိမ်းသည် (`write` သည် payload size အရ zero-copy ကို self-adapt လုပ်သည်)
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```

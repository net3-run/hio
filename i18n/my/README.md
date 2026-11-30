# hio

ပလက်ဖောင်းအားလုံးတွင် သုံးနိုင်သော၊ core တစ်ခုလျှင် thread တစ်ခုတည်း၊ memory နည်းလွှာ async runtime ဖြစ်ပြီး storage engine နှင့် multi-path network transport အတွက် အထူးဒီဇင်နယ်ထားသည်။

execution core တစ်ခုစီသည် private event loop နှင့် memory pool ကို အသီးသီး run လုပ်ပြီး hot path တွင် atomic operation နှင့် lock contention ကို ပယ်ဖျက်ကာ high concurrency peak ပြီးသွားချင်း OS သို့ idle physical memory ကို auto return ပြန်လွှတ်သည်။

## အဓိကအင်္ဂါရုများ

- တစ်ကောရ် scheduling: 56-byte offset counting task header, 2 KB fixed ready ring နှင့် intrusive overflow linked list, 4 KB bitmap hierarchical timer wheel; တစ်ကောရ် resident memory 64 KB မျော်ကွာသည်၊ hot path တွင် atomic instruction လုံးဝမပါ။
- Physical page elastic reclamation - 4 KB micro-page two-level bitmap slot table + monotonically increasing generation lower bound (false hit ကို တားဆီး)၊ five-tier page-aligned buffer pool နှင့် sliding watermark အသုံးပြု auto return physical memory၊ 100,000 idle connection အတွက် user-space memory 13 MB မတော်မူ။
- platform အားလုံး native driver: Linux သည် modern kernel (5.1+) တွင် default အဖြစ် `io_uring` ကို အသုံးပြုပြီး kernel offload ကို ထိန်းသိမ်းထားသည်၊ old kernel သို့မဟုတ် restricted container တွင် `epoll` သို့ အလိုအလျောက် fallback လုပ်သည်၊ `RuntimeBuilder::backend` / `Backend` သို့မဟုတ် `HIO_LINUX_BACKEND` ဖင့် specify လုပ်နိုင်ပြီး၊ `Runtime::backend()` ဖင့် actual backend ကို query လုပ်နိုင်သည်။ macOS သည် big.LITTLE core service level နှင့် event byte hint ကို adapt လုပ်ထားပြီး၊ Windows သည် zero-byte liveness probe နှင့် threadless I/O ring ကို integrate လုပ်ထားသည်။ Platform တစ်ခုချင်းစီကို independent package ဖင့် isolated compile လုပ်သည်။
- Platform အလိုအလျောက် tune လုပ်ခြင်း: build လုပ်သည့်အခါ low-power၊ cgroup CPU quota နှင့် NUMA local node ကို detect လုပ်ပြီး၊ အလိုအလျောက် interrupt wait သို့ ပြောင်းသုံး၊ kernel polling thread မဖြစ်ပေါ်အောင် ကာကွယ်ပြီး local node တွင် ring queue ကို allocate လုပ်သည်။ Blocking thread ကို platform အလိုက် degrade လုပ်သည် (macOS background service level၊ Windows EcoQoS၊ Linux efficiency core set သို့ limit)၊ `HIO_LOW_POWER`၊ `HIO_CGROUP_CPU_QUOTA`၊ `HIO_NO_NUMA_LOCAL` ဖင့် override လုပ်နိုင်သည်။
- Orthogonal capability slice - network foundation၊ streaming transport၊ datagram၊ local domain socket၊ file I/O၊ DNS resolution၊ encrypted transport၊ HTTP request တို့ ခြားလွဲထားပြီး demand အလိုက် feature activate လုပ်ကာ module activate မထားလျှင် compile cost မရှိ။
- Pure ownership borrowing - full-stack ownership borrowing + managed window zero-copy model၊ encrypted stream သည် double buffer မသုံးဘဲ in-place encryption/decryption + kernel offloading support၊ request engine သည် inline site key + word-width vector scanning သုံး။

## စွမ်းဆောင်ရည် benchmark

`tokio`, `smol`, `compio`, `monoio` နှင့် channel, queue, byte buffer library များကို physical machine ၁၁ ခုပေါ်တွင် comparison ပြုလုပ်ပြီး၊ Linux (x86_64, aarch64), macOS နှင့် Windows ကို coverage ပေးပြီး၊ comparison ချဉ်းကပ်နိုင်သော scenario စုစုပေါင်း ၁၀၀ ပါဝင်သည်။

Best competitor နှင့် geometric mean speedup ratio (၁ ထက်ကြီးလျှင် hio ပိုမြန်သည်):

| Platform | Hosts | Speedup ratio |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Synchronization primitive, DNS resolution, signal, timer နှင့် task spawning တွင် မျော်ကွာစွာ ရှည်လျားသည်; network small packet echo နှင့် slot table များတွင် နောက်ကျနေဆဲဖြစ်ပြီး၊ ကွာဟချက်နှင့် improvement item များကို [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) တွင် record ပထားသည်။ Category summary, scenario-wise comparison နှင့် machine-wise detail တွင်း [benchmark report](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md) တွင် ဖတ်နိုင်သည်။

## Layered package structure

Project တွင် workspace member 31 ခု ပါဝင်သည်။ Six layers နှင့် POSIX foundation layer ပေါင်း core crate 30 ခု ရှိပြီး၊ cross-runtime benchmark suite `hio_bench` ပါ။

1. Contract layer: `hio_trait` (buffer decomposition protocol၊ hardware topology၊ cross-core wakeup နှင့် orthogonal driver traits)။
2. Foundation layer: `hio_slab` (intrusive linked list နှင့် micro-page slot table)၊ `hio_buf` (raw pointer decomposition၊ non-atomic slice buffer၊ five-tier memory pool နှင့် generic stream combinator)၊ `hio_queue` (cross-process lock-free shared memory ring၊ sequence lock slot table နှင့် address wait synchronization)။
3. POSIX foundation layer: `hio_posix` (Linux နှင့် macOS backend ကို share လုပ်သော POSIX wrapper)၊ `hio_linux_sys` (Linux event loop 2 ခု share လုပ်သော system primitives)၊ `hio_fsblock` (blocking file engine)၊ `hio_reactor` (POSIX event loop 2 ခု share လုပ်သော ready engine)။
4. Backend layer: `hio_uring` (zero-wrapper direct `io_uring` ring)၊ `hio_linux` (`io_uring` နှင့် `epoll` auto adapt)၊ `hio_epoll`၊ `hio_mac`၊ `hio_win`၊ pure memory deterministic chaos test backend `hio_mock` နှင့် bare-metal backend `hio_bare`။
5. Scheduling layer: `hio_exec` (single-core event loop နှင့် lazy-start blocking pool)၊ `hio_sync` (stack inline zero-heap-allocation sync primitives)၊ `hio_mesh` (on-demand lazy-allocated cross-core channel mesh)၊ `hio_chan` (blocking နှင့် async lock-free channel)။
6. Domain layer: `hio_signal`၊ `hio_net`၊ `hio_tcp`၊ `hio_udp`၊ `hio_uds`၊ `hio_fs`၊ `hio_dns`၊ `hio_tls` နှင့် `hio_req`။
7. Facade layer: `hio_macro` (pure stdlib zero-dependency procedural macro) နှင့် top-level static assembly facade `hio`။
8. Benchmark suite: `hio_bench` (cross-runtime benchmark)။

## Usage and Interface

Task splitting နှင့် architecture evolution ကို [issue](https://atomgit.com/net3/hio/tree/main/issue) တွင် ကြည့်နိုင်သည်။ Entry package ၏ package name သည် `hio_runtime` ဖြစ်ပြီး၊ library name သည် `hio` ဖြစ်သည်။

facade သည် default တွင် `macro` သာ enable ထားသည်။ အောက်ပါ single-core example အတွက် `req` feature ကို enable လုပ်ရမည် (implicit ဖြင့် `tcp`၊ `dns`၊ `tls`၊ `fs` ကို တွဲပါဝင်သည်)၊ multi-core example အတွက် `tcp` ကို enable လုပ်ရမည်။

Single-core minimal runtime example -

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

Multi-core symmetric listening example (cross-core queue cost မရှိ) -

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // listening address ကို bind လုပ်ပြီး reuse လုပ်မည်
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // managed window သို့ receive လုပ်ပြီး zero-copy ဖြင့် as-is writeback လုပ်မည်
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```

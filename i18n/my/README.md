# hio

ပလက်ဖောင်းအားလုံးတွင် သုံးနိုင်သော၊ core တစ်ခုလျှင် thread တစ်ခုတည်း၊ memory နည်းလွှာ async runtime ဖြစ်ပြီး storage engine နှင့် multi-path network transport အတွက် အထူးဒီဇင်နယ်ထားသည်။

execution core တစ်ခုစီသည် private event loop နှင့် memory pool ကို အသီးသီး run လုပ်ပြီး hot path တွင် atomic operation နှင့် lock contention ကို ပယ်ဖျက်ကာ high concurrency peak ပြီးသွားချင်း OS သို့ idle physical memory ကို auto return ပြန်လွှတ်သည်။

## စွမ်းဆောင်ရည် benchmark

စစ်စစ် ကွန်ပျူတာ ၁၁ လုံးဖြင့် native compile လုပ်ပြီး `tokio`၊ `smol`၊ `compio`၊ `monoio` နှင့် channel, queue, byte buffer မြစ်ကြောင်းအမျိုးမျိုးများကို တစ်လုံးတည်းပေါ်တွင် နှိုင်းယှဉ်ထားပြီး Linux (x86_64, aarch64), macOS နှင့် Windows ကို လွှမ်းခြုံကာ နှိုင်းယှဉ်နိုင်သော စင် ၁၀၃ ခု ပါဝင်ပါသည်။ စင်အားလုံး၏ geometric mean speedup သည် ×1.3 ဖြစ်ပါသည် (၁ ထက်ကြီးလျှင် hio ပိုမြန်သည်)။

| Platform | Host အရေအတွက် | Geometric mean speedup |
|---|---:|---:|
| Linux x86_64 | 5 | 1.1 |
| Linux aarch64 | 2 | 1.3 |
| macOS aarch64 | 2 | 1.6 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Synchronization primitives (×6.6), DNS resolution (×4.4), timers (×3.5), signals (×3) နှင့် task spawning (×2.7) တွင် ရှေ့ရောက်နေသည်။ Channels (×0.8), network small-packet echo နှင့် slot table (×0.6) တွင် နောက်လိုက်နေသေးပြီး၊ မြှင့်တင်ရမည့် အချက်များကို [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) တွင် ဖော်ပြထားပါသည်။ အမျိုးအစားအလိုက် စုစည်းချက်၊ စင်တစ်ခုချင်း နှိုင်းယှဉ်ချက်နှင့် ကွန်ပျူတာတစ်လုံးချင်း အသေးစိတ်ကို [benchmark report](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md) တွင် ကြည့်နိုင်ပါသည်။

## အဓိကအင်္ဂါရုများ

- တစ်ကောရ် scheduling: 56-byte offset counting task header, 2 KB fixed ready ring နှင့် intrusive overflow linked list, 4 KB bitmap hierarchical timer wheel; တစ်ကောရ် resident memory 64 KB မျော်ကွာသည်၊ hot path တွင် atomic instruction လုံးဝမပါ။
- Physical page elastic reclamation - 4 KB micro-page two-level bitmap slot table + monotonically increasing generation lower bound (false hit ကို တားဆီး)၊ five-tier page-aligned buffer pool နှင့် sliding watermark အသုံးပြု auto return physical memory၊ 100,000 idle connection အတွက် user-space memory 13 MB မတော်မူ။
- platform အားလုံး native driver: Linux သည် modern kernel (5.1+) တွင် default အဖြစ် `io_uring` ကို အသုံးပြုပြီး kernel offload ကို ထိန်းသိမ်းထားသည်၊ old kernel သို့မဟုတ် restricted container တွင် `epoll` သို့ အလိုအလျောက် fallback လုပ်သည်၊ `RuntimeBuilder::backend` / `Backend` သို့မဟုတ် `HIO_LINUX_BACKEND` ဖင့် specify လုပ်နိုင်ပြီး၊ `Runtime::backend()` ဖင့် actual backend ကို query လုပ်နိုင်သည်။ macOS သည် big.LITTLE core service level နှင့် event byte hint ကို adapt လုပ်ထားပြီး၊ Windows သည် zero-byte liveness probe နှင့် threadless I/O ring ကို integrate လုပ်ထားသည်။ Platform တစ်ခုချင်းစီကို independent package ဖင့် isolated compile လုပ်သည်။
- Platform အလိုအလျောက် tune လုပ်ခြင်း: build လုပ်သည့်အခါ low-power၊ cgroup CPU quota နှင့် NUMA local node ကို detect လုပ်ပြီး၊ အလိုအလျောက် interrupt wait သို့ ပြောင်းသုံး၊ kernel polling thread မဖြစ်ပေါ်အောင် ကာကွယ်ပြီး local node တွင် ring queue ကို allocate လုပ်သည်။ Blocking thread ကို platform အလိုက် degrade လုပ်သည် (macOS background service level၊ Windows EcoQoS၊ Linux efficiency core set သို့ limit)၊ `HIO_LOW_POWER`၊ `HIO_CGROUP_CPU_QUOTA`၊ `HIO_NO_NUMA_LOCAL` ဖင့် override လုပ်နိုင်သည်။
- Orthogonal capability slice - network foundation၊ streaming transport၊ datagram၊ local domain socket၊ file I/O၊ DNS resolution၊ encrypted transport၊ HTTP request တို့ ခြားလွဲထားပြီး demand အလိုက် feature activate လုပ်ကာ module activate မထားလျှင် compile cost မရှိ။
- Pure ownership borrowing - full-stack ownership borrowing + managed window zero-copy model၊ encrypted stream သည် double buffer မသုံးဘဲ in-place encryption/decryption + kernel offloading support၊ request engine သည် inline site key + word-width vector scanning သုံး။

## Layered package structure

ပရောဂျက်တွင် workspace မှာဝါ ၃၂ ခု ပါဝင်သည် - core crate ၃၀ ခုကို contract, base, POSIX foundation, backend, dispatch, domain နှင့် facade ဆို ၇ အုပ်စုတွင် ခွဲထားပြီး၊ cross-runtime benchmark suite `hio_bench` နှင့် Ctrl+C adapter package `hio_ctrl_c` တို့လည်း ပါဝင်သည်။

1. Contract layer: `hio_trait` (buffer decomposition protocol၊ hardware topology၊ cross-core wakeup နှင့် orthogonal driver traits)။
2. Foundation layer: `hio_slab` (intrusive linked list နှင့် micro-page slot table)၊ `hio_buf` (raw pointer decomposition၊ non-atomic slice buffer၊ five-tier memory pool နှင့် generic stream combinator)၊ `hio_queue` (cross-process lock-free shared memory ring၊ sequence lock slot table နှင့် address wait synchronization)။
3. POSIX base layer - `hio_posix` (Linux နှင့် macOS backend နှစ်ခုတို့ မျှဝေအသုံးပြုသော POSIX wrapper), `hio_linux_sys` (Linux event loop နှစ်ခု မျှဝေအသုံးပြုသော system primitives), `hio_fsblock` (blocking file engine၊ `fs_driver_impl!` ဖြင့် file driver forwarding ပေါင်းဖန်သည်), `hio_reactor` (POSIX event loop နှစ်ခု မျှဝေအသုံးပြုသော readiness engine၊ `tcp_driver_impl!`၊
4. Backend layer - `hio_uring` (zero-wrapper direct connection to `io_uring` ring, multi-shot waiters share the `multishot` state machine), `hio_linux` (auto-adaptation between `io_uring` and `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, pure in-memory deterministic chaos test backend `hio_mock` and bare-metal backend `hio_bare`. Socket and file drivers in `hio_epoll` and `hio_mac` are generated by base-layer macros; only the event loop, public handles, and platform syscalls are retained.
5. Scheduling layer: `hio_exec` (single-core event loop နှင့် lazy-start blocking pool)၊ `hio_sync` (stack inline zero-heap-allocation sync primitives)၊ `hio_mesh` (on-demand lazy-allocated cross-core channel mesh)၊ `hio_chan` (blocking နှင့် async lock-free channel)။
6. Domain layer: `hio_signal`၊ `hio_net`၊ `hio_tcp`၊ `hio_udp`၊ `hio_uds`၊ `hio_fs`၊ `hio_dns`၊ `hio_tls` နှင့် `hio_req`။
7. Facade layer - `hio_macro` (pure stdlib, zero-dependency procedural macros) and top-level static assembly facade `hio` (both package name and library name are `hio`; internal tuning and wiring symbols are enclosed with `#[doc(hidden)]`).
8. Benchmark suite: `hio_bench` (cross-runtime benchmark)။

## Usage and Interface

အလုပ်ခွဲခြင်းနှင့် architecture evolution အတွက် [issue](https://atomgit.com/net3/hio/tree/main/issue) ကိုကြည့်ပါ။ Gateway package ၏ package name မှာ `hio` ဖြစ်ပြီး library name မှာ `hio` ဖြစ်ပါတယ်။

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

### နာတဝေါက်နှင့် buffer အတွက် လိုက်လက်အသုံးပြုရန် interfaces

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
- `connect_host` - IP literal ဖြင့် တိုက်ရိုက် connect လုပ်ရန်။ Domain name များကို A/AAAA interleave ဖြင့် resolve လုပ်ပြီး၊ address တစ်ခုစီအတွက် staggered race ပြုလုပ်ကာ၊ bad family သို့မဟုတ် dead address သည် RTT တစ်ခု၏ အနည်းငယ်သာ ဆုံးရှုံးစေမည်။
- `hio::dns::current_resolver` / `try_current_resolver` - current core ၏ thread-local resolver ကို ရယူရန်။

Buffer နှင့် file ပိုင်းတွင် interface ၂ ခု ထပ်မံထည့်သွင်းထားသည်:

- `hio::buf::ReadRentExt::append(buf)` - `Vec` ၏ remaining capacity တွင် တိုက်ရိုက် ဖတ်သွင်းပြီး length ကို ချဲ့ထွင်ကာ၊ remaining capacity သည် zero ဖြစ်သည့်အခါ `Ok(0)` ပြန်သွင်းပြီး၊ intermediate allocation မထွက်စေပါ။
- `AsyncWriteAtRent::write_at(&self, buf, off)` - positioned write ကို shared receiver အဖြစ် ပြောင်းလဲထားပြီး၊ backend သည် explicit offset ဖြင့် submit လုပ်ကာ၊ disjoint intervals များ၏ writes များသည် တစ်ပြိုင်နက် in-flight ဖြစ်နိုင်သည်။

`Ctrl+C` / `SIGTERM` polling အတွက် standalone crate [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) ကို ကြည့်ပါ။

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

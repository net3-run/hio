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

Sync အခြေခံလုပ်ငန်းများ (×6.6)၊ Domain ဖေါ်ရှုခြင်း (×4.4)၊ အချိန်ခေတ် (×3.8)၊ Signal (×3) နှင့် လုပ်ငန်းစဉ် ဖွဲ့စည်းခြင်း (×2.6) တို့သည် အခြေခံနယ်ထက် ကျော်လွန်နေပြီး၊ Channel၊ ကွန်ရက် နှင့် အမူခံ ကလိုင်န့်တို့မှာ အခြေခံနယ် (×1) နှင့် ညီမျှလာပါပြီ။ ဆော့ဒ် ဇယား (×0.7) သက်သက်သာ ကျန်ရပ်နေသေးပါသည်။ အဆင့်မြှင့်တင်ရမည့် အပိုင်းများကို [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) တွင် မှတ်တမ်းတင်ထားပါသည်။ မျိုးစွယ် အစုလိုက်၊ နည်းလမ်းတစ်ခုချင်း နှိုင်းယှဉ်ခြင်း နှင့် စက်တစ်စီးတစ်စီး အသေးစိတ်ကို [စစ်ဆေးခြင်း မှတ်တမ်း](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md) တွင် ပါရှိပါသည်။

## အဓိကအင်္ဂါရုများ

- တစ်ကောရ် scheduling: 56-byte offset counting task header, 2 KB fixed ready ring နှင့် intrusive overflow linked list, 4 KB bitmap hierarchical timer wheel; တစ်ကောရ် resident memory 64 KB မျော်ကွာသည်၊ hot path တွင် atomic instruction လုံးဝမပါ။
- ရိုဘစ် page အသက်ပြန်လည်ရရှိမှု: 4 KB micro-page နှစ်ထပ် bitmap slot table နှင့် zero-discriminant `PagedGenSlab` ကို monotonic generation lower bound ဖြင့် false hit ကိုကာကွယ်ရန်တွဲဖက်အသုံးပြုပြီး၊ page-aligned buffer pool ငါးအဆင့်သည် sliding water level ဖြင့်ရိုဘစ် memory ကိုအလိုအလျောက်ပြန်လည်ရရှိစေသည်; independent crate `hio_idle` နှင့်တွဲဖက်ပြီး၊ Linux ပေါ်တွင် idle TCP connections ၂၀,၀၀၀ တစ်ခုချင်းလုံးအတွက် heap usage သည် ၁၅ bytes သာ (total heap memory 311.2 KiB၊ အသေးစိတ် [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) နှင့် [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) ကြည့်ရှုပါ)။
- platform အားလုံး native driver: Linux သည် modern kernel (5.1+) တွင် default အဖြစ် `io_uring` ကို အသုံးပြုပြီး kernel offload ကို ထိန်းသိမ်းထားသည်၊ old kernel သို့မဟုတ် restricted container တွင် `epoll` သို့ အလိုအလျောက် fallback လုပ်သည်၊ `RuntimeBuilder::backend` / `Backend` သို့မဟုတ် `HIO_LINUX_BACKEND` ဖင့် specify လုပ်နိုင်ပြီး၊ `Runtime::backend()` ဖင့် actual backend ကို query လုပ်နိုင်သည်။ macOS သည် big.LITTLE core service level နှင့် event byte hint ကို adapt လုပ်ထားပြီး၊ Windows သည် zero-byte liveness probe နှင့် threadless I/O ring ကို integrate လုပ်ထားသည်။ Platform တစ်ခုချင်းစီကို independent package ဖင့် isolated compile လုပ်သည်။
- Platform အလိုအလျောက် tune လုပ်ခြင်း: build လုပ်သည့်အခါ low-power၊ cgroup CPU quota နှင့် NUMA local node ကို detect လုပ်ပြီး၊ အလိုအလျောက် interrupt wait သို့ ပြောင်းသုံး၊ kernel polling thread မဖြစ်ပေါ်အောင် ကာကွယ်ပြီး local node တွင် ring queue ကို allocate လုပ်သည်။ Blocking thread ကို platform အလိုက် degrade လုပ်သည် (macOS background service level၊ Windows EcoQoS၊ Linux efficiency core set သို့ limit)၊ `HIO_LOW_POWER`၊ `HIO_CGROUP_CPU_QUOTA`၊ `HIO_NO_NUMA_LOCAL` ဖင့် override လုပ်နိုင်သည်။
- Orthogonal capability slice - network foundation၊ streaming transport၊ datagram၊ local domain socket၊ file I/O၊ DNS resolution၊ encrypted transport၊ HTTP request တို့ ခြားလွဲထားပြီး demand အလိုက် feature activate လုပ်ကာ module activate မထားလျှင် compile cost မရှိ။
- Pure ownership borrowing - full-stack ownership borrowing + managed window zero-copy model၊ encrypted stream သည် double buffer မသုံးဘဲ in-place encryption/decryption + kernel offloading support၊ request engine သည် inline site key + word-width vector scanning သုံး။

## ပိုင်းခြားထားသော ပက်ကေ့ဂျ်ဖွဲ့စည်းပုံ

project သည် workspace members ၃၃ ခုပါဝင်သည်: core crate ၃၀ ခုကို contract, base, POSIX foundation, backend, scheduling, domain နှင့် facade ဟူသော အုပ်စု ၇ ခုခွဲထားပြီး၊ cross-runtime evaluation suite `hio_bench`၊ independent idle memory comparison benchmark `hio_bench_mem` နှင့် Ctrl+C adapter package `hio_ctrl_c` တို့လည်းပါဝင်သည်။

1. Contract layer: `hio_trait` (buffer decomposition protocol၊ hardware topology၊ cross-core wakeup နှင့် orthogonal driver traits)။
2. Foundation layer: `hio_slab` (intrusive linked list နှင့် micro-page slot table)၊ `hio_buf` (raw pointer decomposition၊ non-atomic slice buffer၊ five-tier memory pool နှင့် generic stream combinator)၊ `hio_queue` (cross-process lock-free shared memory ring၊ sequence lock slot table နှင့် address wait synchronization)။
3. POSIX အခြေခံအရည်: `hio_posix` (Linux နှင့် macOS backend များ ချိတ်ဆက်သုံးသော POSIX wrapper), `hio_linux_sys` (Linux event loop နှစ်ခု ချိတ်ဆက်သုံးသော system primitive များ), `hio_fsblock` (blocking file engine၊ `fs_driver_impl!` ဖြင့် file driver forwarding ကို ဖန်တီးပေးသည်), `hio_reactor` (POSIX event loop နှစ်ခု ချိတ်ဆက်သုံးသော readiness engine၊ `tcp_driver_impl!`၊ `udp_driver_impl!`၊ `net_driver_impl!` နှင့် `uds_driver_impl!` ဖြင့် socket driver forwarding ကို ဖန်တီးပေးသည်)။
4. Backend အရည်: `hio_uring` (wrapper မပါဘဲ `io_uring` ring ကို တိုက်ရိုက်ချိတ်ဆက်သည်၊ multi-shot waiter များက `multishot` state machine ကို ချိတ်ဆက်သုံးသည်), `hio_linux` (`io_uring` နှင့် `epoll` ကို အလိုအလျောက် ချိန်ညှိပေးသည်), `hio_epoll`, `hio_mac`, `hio_win`, pure-memory deterministic chaos test backend `hio_mock` နှင့် bare-metal backend `hio_bare`။ `hio_epoll` နှင့် `hio_mac` ၏ socket နှင့် file driver များကို အခြေခံအရည် macro များဖြင့် ဖန်တီးပေးပြီး၊ event loop၊ public handle များနှင့် platform system call များသာ ချန်ထားသည်။
5. Scheduling layer: `hio_exec` (single-core event loop နှင့် lazy-start blocking pool)၊ `hio_sync` (stack inline zero-heap-allocation sync primitives)၊ `hio_mesh` (on-demand lazy-allocated cross-core channel mesh)၊ `hio_chan` (blocking နှင့် async lock-free channel)။
6. Domain layer: `hio_signal`၊ `hio_net`၊ `hio_tcp`၊ `hio_idle`၊ `hio_udp`၊ `hio_uds`၊ `hio_fs`၊ `hio_dns`၊ `hio_tls` နှင့် `hio_req`။
7. Facade layer: `hio_macro` (pure standard library zero-dependency procedural macro) နှင့် top-level static assembly facade `hio` (package name နှင့် library name နှစ်ခုလုံး `hio` ဖြစ်သည်၊ internal tuning နှင့် wiring symbols ကို `#[doc(hidden)]` ဖြင့်သိမ်းထားပြီး၊ `idle-poll` feature သည် facade layer ဤနေရာတွင်သာရရှိနိုင်သည်)။
8. အဒက်တာလွှာ：`hio_ctrl_c`（facade အပေါ်ရှိ `Ctrl+C` polling latch၊ `hio` ၏ `signal` အင်္ဂါရပ်ကို မှီခိုသည်）。
9. Evaluation suite: `hio_bench` (cross-runtime performance benchmark) နှင့် `hio_bench_mem` (isolated process idle connection memory proof)။

## အသုံးပြုမှုနှင့် interface

အလုပ်ခွဲခြင်းနှင့် architecture evolution အတွက် [issue](https://atomgit.com/net3/hio/tree/main/issue) ကိုကြည့်ပါ။ Gateway package ၏ package name မှာ `hio` ဖြစ်ပြီး library name မှာ `hio` ဖြစ်ပါတယ်။

facade သည် default တွင် `macro` သာ enable ထားသည်။ အောက်ပါ single-core example အတွက် `req` feature ကို enable လုပ်ရမည် (implicit ဖြင့် `tcp`၊ `dns`၊ `tls`၊ `fs` ကို တွဲပါဝင်သည်)၊ multi-core example အတွက် `tcp` ကို enable လုပ်ရမည်။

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

### အသစ်ထည့်သွင်းလိုက်သော အပြန်အလှန်အပြည့်အစုံ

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

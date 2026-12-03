# hio

Cross-platform na per-core, single-threaded, low-memory na async runtime, na idisenyo para sa storage engine at multipath network transmission。

Bawat execution core ay nagpapatakbo ng sariling private event loop at memory pool; tinatanggal ng mga hot path ang mga atomic operation at lock contention, at awtomatikong ibinabalik ang mga idle na physical memory sa operating system pagkatapos lumipas ang high-concurrency peak。

## Pagsusuri ng Pagganap

11 na real na makina, native-compile, at ipinahambing sa parehong makina ang `tokio`, `smol`, `compio`, `monoio`, at iba pang mga channel, queue, at byte buffer library; saklaw ay Linux (x86_64, aarch64), macOS, at Windows, may 103 na maaaring ihambing na scenario. Ang geometric mean speedup ng lahat ng scenario ay ×1.4 (kung mas malaki kaysa sa 1, mas mabilis ang hio):

| Platform | Bilang ng makina | Geometric mean speedup |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

Mga primitive sa sinkronisasyon (×6.6), resolusyon ng domain name (×4.4), timer (×3.8), signal (×3), at pag-ugit ng task (×2.6) ang nangunguna; naabot na ng mga channel, network, at request client ang baseline (×1); nasa likod na lamang ang slot table (×0.7). Nakatala ang mga item ng pagpapabuti sa [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Maaaring makita ang buod ayon sa kategorya, comparison bawat scenario, at detalye bawat instance sa [report ng pagsusuri](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Pangunahing Katangian

- Isang-core na scheduling: 56-byte biased-count task header, 2-KB fixed ready ring na may intrusive overflow linked list, 4-KB bitmap hierarchical timing wheel; ang resident memory ng isang core ay mas mababa sa 64 KB, at walang atomic instruction sa hot path.
- Elastikong pag-kuha ng pisikal na pahina: ang 4 KB micro-page dual-layer bitmap slot table, kasama ang zero-discriminant `PagedGenSlab` na may monotonic generation lower bound upang maiwasan ang false hit, ay may lima-pangkat na page-aligned buffer pool na awtomatikong ibinubalik ang pisikal na memoria ayon sa sliding watermark; sa tulong ng independent crate `hio_idle`, ang 20,000 idle TCP connection sa Linux ay may 15 bytes na heap usage lamang bawat connection (311.2 KiB ang total heap memory, tingnan ng [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) at [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem)).
- Mga natibong drayber sa lahat ng platforma: Ang Linux sa modernong kernel (5.1+) ay gumagamit ng `io_uring` nang deprekot at pinapanatili ang kernel offload; sa lumang kernel o limitado na container, awtomatikong bumabalik sa `epoll`. Maaaring itukoy gamit ang `RuntimeBuilder::backend` / `Backend` o `HIO_LINUX_BACKEND`, at sanaysayin ang aktwal na backend gamit ang `Runtime::backend()`; ang macOS ay naaangkop sa mga antas ng serbisyo ng big/little core at mga hint ng event byte; ang Windows ay pinagsasama ang zero-byte probe at mga threadless na input/output ring. Bawat platforma ay hiwalay na pakete at naka-isolate sa pagko-compile.
- Awtomatikong pag-aangkop at pagsasaayos ayon sa platforma: Sa panahon ng pagbuo, nasusukdan ang low power mode, cgroup CPU quota, at NUMA local node; awtomatikong lumilipat sa interrupt-based waiting, inaalis ang kernel polling thread, at ina-allocate ang ring queue sa local node; ang mga blocking thread ay naibababa ayon sa platforma (macOS background service level, Windows EcoQoS, Linux limitado sa energy-efficient core set). Maaaring i-override gamit ang `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Orthogonal capability slicing：ang network foundation, streaming transfer, datagram, local domain socket, file I/O, DNS resolution, encrypted transport, at hypertext request ay lahat naka-decouple mula sa isa't isa；ang mga feature ay naaayon sa pangangailangan；ang mga module na hindi na-enable ay zero compilation overhead。
- Pang-moto na ownership lease：ang buong stack ay nakabase sa ownership lease at managed window zero-copy model；ang encrypted stream ay gumagamit ng double-buffer-free in-place encryption/decryption na may kernel offload support；ang request engine ay gumagamit ng inline site key at word-width vector scanning。

## Layered Package Structure

Ang proyekto ay may 33 workspace member: 30 core crate na nakakategorya sa pitong grupo—contract, foundation, POSIX base, backend, scheduling, domain, at facade—kasama ang cross-runtime benchmark suite `hio_bench`, ang standalone idle memory comparison benchmark `hio_bench_mem`, at ang Ctrl+C adapter package `hio_ctrl_c`.

1. Antas ng kontrata: `hio_trait` (buffer decomposition protocol, hardware topology, cross-core wakeup at orthogonal driver traits).
2. Antas ng pundasyon: `hio_slab` (intrusive linked list at micro-page slot table), `hio_buf` (raw pointer decomposition, non-atomic slice buffer, lima-antasan na memory pool at generic stream combinator), `hio_queue` (cross-process lock-free shared memory ring, sequence-lock slot table at address-wait synchronization).
3. POSIX base layer: `hio_posix` (POSIX wrapper na ginagamit ng magkatabi ang Linux at macOS backend), `hio_linux_sys` (system primitive na ginagamit ng magkatabi ang dalawang Linux event loop), `hio_fsblock` (blocking file engine, gumagamit ng `fs_driver_impl!` para i-generate ang file driver forwarding), `hio_reactor` (readiness engine na ginagamit ng magkatabi ang dalawang POSIX event loop, gumagamit ng `tcp_driver_impl!`, `udp_driver_impl!`, `net_driver_impl!` at `uds_driver_impl!` para i-generate ang socket driver forwarding).
4. Backend layer: `hio_uring` (zero-wrapper, direktang konek sa `io_uring` ring; multi-shot waiter na ginagamit ng magkatabi ang `multishot` state machine), `hio_linux` (auto-adaptation ng `io_uring` at `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, pure-memory deterministic chaos test backend na `hio_mock` at bare-metal backend na `hio_bare`. Ang socket at file driver ng `hio_epoll` at `hio_mac` ay ginagawa ng base layer macros—natitira lamang ang event loop, public handle at platform system call.
5. Antas ng pag-schedule: `hio_exec` (single-core event loop at lazy-start blocking pool), `hio_sync` (stack-inlined zero-heap-allocation na synchronization primitive), `hio_mesh` (on-demand lazy-allocated na cross-core channel mesh), `hio_chan` (blocking at async na lock-free channel).
6. Domain layer: `hio_signal`, `hio_net`, `hio_tcp`, `hio_idle`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls`, at `hio_req`.
7. Facade layer: `hio_macro` (pure standard library, zero-dependency procedural macro) at ang top-level static assembly facade `hio` (ang package name at library name ay `hio` pareho, ang internal tuning at wiring symbols ay naka-encapsulate gamit ang `#[doc(hidden)]`, at ang `idle-poll` feature ay naka-retain lamang sa facade layer na ito).
8. Layer ng adaptasyon: `hio_ctrl_c` (ang polling latch ng `Ctrl+C` sa ibabaw ng facade, depende sa `signal` na feature ng `hio`).
9. Benchmark suite: `hio_bench` (cross-runtime performance benchmark) at `hio_bench_mem` (isolated process idle connection memory proof).

## Paggamit at Interface

Para sa paghahati-hati ng mga gawain at ebolusyon ng arkitektura, tingnan ang [issue](https://atomgit.com/net3/hio/tree/main/issue). Ang pangalan ng package ng facade ay `hio`, at ang pangalan ng library ay `hio`.

Ang facade ay naka-enable lamang ng `macro` sa default; ang single-core na halimbawang nasa ibaba ay nangangailangan ng `req` feature (nag-a-auto-pull ng `tcp`, `dns`, `tls`, `fs`), at ang multi-core na halimbawa ay nangangailangan ng `tcp`.

Minimal single-core execution halimbawa：

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Lumilikha ng client at nagpapatupad ng HTTPS request, bumabasa ng buong response body
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### Bagong Interfase

Idinagdag ng `hio::tcp` facade ang mga convenient function na batay sa kasalukuyang core, upang maiwasan ang manual na pagbuo ng `NetCore`:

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

- `listen` / `listen_reused`: ipinagbubuklod ang listening address sa kasalukuyang runtime core; pinapatupad ng huli ang address reuse.
- `connect`: kumonek sa numeric address.
- `connect_host`: direktang konek sa IP literal; ang domain name ay pinapa-resolve gamit ang A/AAAA interleaving at para sa bawat address, may staggered race — ang masamang family o dead address ay may kosyu lang ng bahagis ng isang RTT.
- `hio::dns::current_resolver` / `try_current_resolver`: kinukuha ang thread-local resolver ng kasalukuyang core.

Dalawang bagong interface ang idinagdag sa buffer at file side:

- `hio::buf::ReadRentExt::append(buf)`: diretso na binabasa sa natitirang capacity ng `Vec` at pinapalawak ang haba; kapang zero ang free capacity, ibinabalik ang `Ok(0)`, walang intermediate allocation.
- `AsyncWriteAtRent::write_at(&self, buf, off)`: ang positioned write ay ginawang shared receiver, inia-submit ng backend gamit ang explicit offset; ang mga write sa maraming disjoint intervals ay maaaring sabay na in-flight.

Tingnan ang standalone crate na [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) para sa `Ctrl+C` / `SIGTERM` polling.

Multi-core symmetric listening halimbawa（zero cross-core queue overhead）：

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Ibind at i-reuse ang listening address
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Tinatanggap sa managed window, sunod-ding zero-copy na ibabalik nang katulad
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```

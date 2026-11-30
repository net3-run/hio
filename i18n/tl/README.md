# hio

Cross-platform na per-core, single-threaded, low-memory na async runtime, na idisenyo para sa storage engine at multipath network transmission。

Bawat execution core ay nagpapatakbo ng sariling private event loop at memory pool; tinatanggal ng mga hot path ang mga atomic operation at lock contention, at awtomatikong ibinabalik ang mga idle na physical memory sa operating system pagkatapos lumipas ang high-concurrency peak。

## Pangunahing Katangian

- Isang-core na scheduling: 56-byte biased-count task header, 2-KB fixed ready ring na may intrusive overflow linked list, 4-KB bitmap hierarchical timing wheel; ang resident memory ng isang core ay mas mababa sa 64 KB, at walang atomic instruction sa hot path.
- Elastic physical page reclamation：4 KB micro-page dual-layer bitmap slot table na kasama ang monotonic generation lower bound para sa pag-iwas sa false hit；ang lima-antas na page-aligned buffer pool ay awtomatikong bumabalik ng physical memory base sa sliding water mark；ang user-mode memory para sa 100,000 idle connections ay nasa ilalim ng 13 MB。
- Mga natibong drayber sa lahat ng platforma: Ang Linux sa modernong kernel (5.1+) ay gumagamit ng `io_uring` nang deprekot at pinapanatili ang kernel offload; sa lumang kernel o limitado na container, awtomatikong bumabalik sa `epoll`. Maaaring itukoy gamit ang `RuntimeBuilder::backend` / `Backend` o `HIO_LINUX_BACKEND`, at sanaysayin ang aktwal na backend gamit ang `Runtime::backend()`; ang macOS ay naaangkop sa mga antas ng serbisyo ng big/little core at mga hint ng event byte; ang Windows ay pinagsasama ang zero-byte probe at mga threadless na input/output ring. Bawat platforma ay hiwalay na pakete at naka-isolate sa pagko-compile.
- Awtomatikong pag-aangkop at pagsasaayos ayon sa platforma: Sa panahon ng pagbuo, nasusukdan ang low power mode, cgroup CPU quota, at NUMA local node; awtomatikong lumilipat sa interrupt-based waiting, inaalis ang kernel polling thread, at ina-allocate ang ring queue sa local node; ang mga blocking thread ay naibababa ayon sa platforma (macOS background service level, Windows EcoQoS, Linux limitado sa energy-efficient core set). Maaaring i-override gamit ang `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, `HIO_NO_NUMA_LOCAL`.
- Orthogonal capability slicing：ang network foundation, streaming transfer, datagram, local domain socket, file I/O, DNS resolution, encrypted transport, at hypertext request ay lahat naka-decouple mula sa isa't isa；ang mga feature ay naaayon sa pangangailangan；ang mga module na hindi na-enable ay zero compilation overhead。
- Pang-moto na ownership lease：ang buong stack ay nakabase sa ownership lease at managed window zero-copy model；ang encrypted stream ay gumagamit ng double-buffer-free in-place encryption/decryption na may kernel offload support；ang request engine ay gumagamit ng inline site key at word-width vector scanning。

## Pagsusuri ng Pagganap

Ibinangkompara ang `tokio`, `smol`, `compio`, `monoio`, at iba pang library ng channel, queue, at byte buffer sa 11 na tunay na makina nang pare-pareho, na saklaw ang Linux (x86_64, aarch64), macOS, at Windows, na may kabuuang 100 na makumparalang eksena.

Geometric mean speedup ratio kumpara sa pinakamagaling na kompetidor (kung higit sa 1, nangmumungkahi na mas mabilis ang hio):

| Platform | Bilang ng host | Speedup ratio |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Ang synchronization primitive, domain name resolution, signal, timer, at task spawning ay malinaw na nasa unahan; ang network small-packet echo at slot table ay nasa likod pa, at nakatala sa [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) ang pagkaantig at mga item na dapat paibaguhin. Ang kategoryal na pagsasama, eksena-pagsusuri, at detalye ng bawat makina ay nakikita sa [report ng pagsusuri](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Layered Package Structure

Ang proyekto ay may 31 miyembro ng workspace: 30 sentral na crate sa anim na antas at POSIX foundation layer, kasama ang cross-runtime evaluation suite na `hio_bench`.

1. Antas ng kontrata: `hio_trait` (buffer decomposition protocol, hardware topology, cross-core wakeup at orthogonal driver traits).
2. Antas ng pundasyon: `hio_slab` (intrusive linked list at micro-page slot table), `hio_buf` (raw pointer decomposition, non-atomic slice buffer, lima-antasan na memory pool at generic stream combinator), `hio_queue` (cross-process lock-free shared memory ring, sequence-lock slot table at address-wait synchronization).
3. POSIX foundation layer: `hio_posix` (POSIX wrapper na ginagamit pangkasama ng Linux at macOS backend), `hio_linux_sys` (mga system primitive na ginagamit pangkasama ng dalawang Linux event loop), `hio_fsblock` (blocking file engine), `hio_reactor` (readiness engine na ginagamit pangkasama ng dalawang POSIX event loop).
4. Antas ng backend: `hio_uring` (zero-encapsulation na direkta koneksyon sa `io_uring` ring), `hio_linux` (auto-adaptation ng `io_uring` at `epoll`), `hio_epoll`, `hio_mac`, `hio_win`, pure-memory deterministic chaos test backend na `hio_mock` at bare-metal backend na `hio_bare`.
5. Antas ng pag-schedule: `hio_exec` (single-core event loop at lazy-start blocking pool), `hio_sync` (stack-inlined zero-heap-allocation na synchronization primitive), `hio_mesh` (on-demand lazy-allocated na cross-core channel mesh), `hio_chan` (blocking at async na lock-free channel).
6. Antas ng domain: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls` at `hio_req`.
7. Antas ng facade: `hio_macro` (pure standard library na zero-dependency procedural macro) at top-level na static assembly facade na `hio`.
8. Evaluation suite: `hio_bench` (cross-runtime na benchmark evaluation).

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

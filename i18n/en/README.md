# hio

A cross-platform, per-core single-threaded, low-memory asynchronous runtime, specifically designed for storage engines and multi-path network transport.

Each execution core independently runs a private event loop and memory pool, eliminates atomic operations and lock contention on the hot path, and automatically returns idle physical memory to the operating system after high-concurrency floods subside.

## Core Features

- Single-core scheduling: 56-byte biased-counting task header, 2 KB fixed-capacity ready ring with an intrusive overflow list, 4 KB bitmap-based hierarchical time wheel; single-core resident memory under 64 KB, zero atomic instructions on the hot path.
- Elastic physical page reclamation: a 4 KB micro-page dual-layer bitmap slot table combined with a monotonic generation lower bound to prevent false hits, a five-tier page-aligned buffer pool that automatically returns physical memory according to sliding watermarks, and user-space memory for 100,000 idle connections kept under 13 MB.
- Native full-platform drivers: On Linux, modern kernels (5.1+) default to `io_uring` with kernel offload, automatically falling back to `epoll` on older kernels or restricted containers; the backend can be specified via `RuntimeBuilder::backend` / `Backend` or `HIO_LINUX_BACKEND` and queried through `Runtime::backend()`. On macOS, it adapts to big/small core service levels and event byte hints; on Windows, it integrates zero-byte liveness probes with threadless I/O rings. Each platform is packaged in isolated compilation units.
- Platform-adaptive tuning: At build time, it detects low-power mode, cgroup CPU quota, and NUMA local nodes, automatically switching to interrupt-based waiting, avoiding kernel polling threads, and allocating ring queues on local nodes; blocking threads are downgraded per platform (macOS background service level, Windows EcoQoS, Linux pinned to energy-efficient core sets). Overridable via `HIO_LOW_POWER`, `HIO_CGROUP_CPU_QUOTA`, and `HIO_NO_NUMA_LOCAL`.
- Orthogonal capability slicing: the network foundation, streaming, datagrams, local domain sockets, file reading and writing, domain name resolution, encrypted transport, and hypertext requests are mutually decoupled, enabling features on demand with zero compilation overhead for disabled modules.
- Pure ownership leasing: the full stack is built on the ownership leasing and managed window zero-copy model, encrypted streams employ double-buffer-free in-place encryption and decryption with kernel offloading support, and the request engine utilizes inline site keys and word-width vector scanning.

## Performance Benchmark

Head-to-head comparisons against `tokio`, `smol`, `compio`, `monoio`, and various channel, queue, and byte-buffer libraries on 11 real machines, covering Linux (x86_64, aarch64), macOS, and Windows across 100 comparable scenarios.

Geometric-mean speedup relative to the best competitor (a value greater than 1 indicates hio is faster):

| Platform | Hosts | Speedup |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

Sync primitives, DNS resolution, signals, timers, and task spawning lead clearly; network small-packet echo and slot tables still trail — gaps and improvement items are tracked in [issue](https://atomgit.com/net3/hio/tree/main/issue/todo). Categorized summaries, per-scenario comparisons, and per-host breakdowns are in the [benchmark report](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md).

## Layered Package Structure

The workspace comprises 31 members: 30 core crates spanning six layers plus the POSIX foundation layer, and the cross-runtime benchmark suite `hio_bench`.

1. Contract layer: `hio_trait` (buffer decomposition protocol, hardware topology, cross-core wake-up, and orthogonal driver traits).
2. Foundation layer: `hio_slab` (intrusive linked lists and micro-page slot tables), `hio_buf` (raw pointer decomposition, non-atomic slice buffers, five-tier memory pools, and generic stream combinators), `hio_queue` (cross-process lock-free shared-memory rings, sequence-lock slot tables, and address-wait synchronization).
3. POSIX foundation layer: `hio_posix` (POSIX wrappers shared by Linux and macOS backends), `hio_linux_sys` (system primitives shared by both Linux event loops), `hio_fsblock` (blocking file engine), `hio_reactor` (readiness engine shared by both POSIX event loops).
4. Backend layer: `hio_uring` (zero-abstraction direct `io_uring` ring access), `hio_linux` (automatic `io_uring` / `epoll` adaptation), `hio_epoll`, `hio_mac`, `hio_win`, the pure in-memory deterministic chaos-test backend `hio_mock`, and the bare-metal backend `hio_bare`.
5. Scheduling layer: `hio_exec` (single-core event loop with lazy-start blocking pool), `hio_sync` (stack-inlined zero-heap-allocation synchronization primitives), `hio_mesh` (lazily allocated cross-core channel mesh on demand), `hio_chan` (blocking and async lock-free channels).
6. Domain layer: `hio_signal`, `hio_net`, `hio_tcp`, `hio_udp`, `hio_uds`, `hio_fs`, `hio_dns`, `hio_tls`, and `hio_req`.
7. Facade layer: `hio_macro` (pure-stdlib zero-dependency procedural macros) and the top-level static assembly facade `hio`.
8. Benchmark suite: `hio_bench` (cross-runtime benchmarking).

## Usage and Interfaces

See the [issue](https://atomgit.com/net3/hio/tree/main/issue) for task breakdown and architecture evolution. The facade package's package name is `hio`, and its library name is `hio`.

The facade enables only `macro` by default; the single-core example below requires the `req` feature (which implicitly enables `tcp`, `dns`, `tls`, and `fs`), while the multi-core example requires `tcp`.

Minimal single-core runtime example:

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Create a client and send an HTTPS request, then read the complete response body
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

Multi-core symmetric listening example (zero cross-core queue overhead):

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // Bind to and reuse the listening address
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // Receive into a managed window, then write the data back verbatim with zero-copy
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```

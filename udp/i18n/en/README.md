# hio_udp

hio's UDP layer. Built on the socket foundation in [hio_net](https://docs.rs/hio_net) and the datagram driver contract in [hio_trait](https://docs.rs/hio_trait), it provides port-pool binding, connected sockets, 64-packet batch I/O, segmentation and aggregation offload tuning, and a non-blocking fast path that avoids coroutine switching under hot bursts.

The datagram stack operates at two speeds. The async interface suspends the task and resumes it once the kernel makes progress; the `try_` series issues a single syscall and returns `None` immediately when the socket is empty. The same handle exposes both, so an event loop can fire off dozens of `try_` calls to drain the queue and only fall back to async wait when it is truly empty.

## Performance Benchmarking

See [hio_net](https://atomgit.com/net3/hio/blob/main/net/i18n/zh/README.md) for network performance benchmarking.

## Core Features

- Consecutive port pool: `UdpSock::bind_pool` binds a run of `cnt` consecutive ports. When port `P` is specified, it binds `P, P+1, …` in order; when the port is 0, it first binds a temporary port and then continues binding subsequent slots with the kernel-selected port, so ports within the pool always remain consecutive. If the port range is exhausted or any slot fails to bind, all previously bound sockets are released synchronously, leaving no descriptors behind.
- Handle takeover and pinning: `UdpSock::from_std` takes over an already-bound std socket directly without reopening the descriptor, preserving the port selected during the pinning phase and all kernel state as-is; `from_unbound` takes over a handle that has not yet been registered. `connect` pins the default peer, and `into_connected` yields a `ConnectedUdp` that holds the same underlying handle; it stores the peer address so subsequent I/O calls no longer need to pass an address.
- Single-syscall batch I/O: `UdpSendBatch` stores payload-and-destination pairs up to `BATCH_CAP` (64); `UdpRecvBatch` prepares a writable buffer and one metadata entry per slot. They implement the ownership contracts of `UdpBatch` and `UdpBatchMut` respectively, so the batch container can be safely returned while the kernel holds the payload. The returned count is the number of packets the kernel accepted, which may be less than the queue length; after `drain_front` strips the sent prefix the remaining portion can be resent. A batch send on an empty queue is rejected with `EmptyBatch` and never reaches the driver.
- Pooled receive slots: `UdpRecvBatch::from_net_pool` borrows blocks of the `SizeClass::K2` tier (2 KB, one Ethernet frame plus protocol headers) from the in-kernel `NetBufPool`; under steady-state bursts only pool blocks are recycled, with no further allocation. Each slot is zeroed once at fill time, so `try_recv_batch` can safely hand the full block capacity to the kernel.
- Managed receive: `UdpSock::recv_managed` dequeues a block from the in-kernel driver pool to receive one datagram, returning the source address, payload length, offload segment length, and ECN bits; the payload lives in the pool block, so the per-packet drop receive loop is zero-allocation. `io_uring` is filled by a persistent kernel multishot `recvmsg`; this path requires both `udp` and `tcp` to be enabled (the `recvm` module in `hio_uring` is gated by `tcp`). It falls back to the single-shot path when the kernel rejects this form, the pool block cannot fit "kernel header + address + control reservation", or the buffer ring consumes in increments; other backends default to single-shot as well.
- Offloading and Option Tuning: `set_gro` toggles receive-side coalescing, `gso_max_seg` reports the maximum payload per segment (1 indicates unsupported), `set_tos_ecn` sets the traffic-class byte carrying the ECN bits, `set_ttl` sets the IPv4 TTL or IPv6 hop limit, and `dont_frag_ok` reports whether the kernel has enabled don't-fragment on this socket. Unsupported platforms accept the request and preserve the original behavior; callers need not probe the platform.
- Non-blocking drain: `try_recv_from`, `try_send_to`, `try_recv_batch`, `try_send_batch`, and `try_send_gso` return `None` strictly only on `WouldBlock` or `EAGAIN`; all other results (including hard errors) are wrapped in `Some`, so an event loop will not mistake a hard error for "temporarily no data" and retry. `send_gso` and `try_send_gso` reject a zero-length segment with `InvalidSegSize` and return the buffer; a single `try_send_gso` covers at most `BATCH_CAP` segments, and longer buffers are resumed by the number of bytes returned.
- Zero-capacity receive: `recv_from`, `recv_meta_from`, `try_recv_from`, batch receive `recv_batch`, `try_recv_batch`, `try_recv_slice_batch`, and driver-level scatter receive `udp_recv_vec_from` all reject with `InvalidInput` when writable capacity is 0, without dispatching a syscall. A zero-length receive is not a no-op — the kernel would consume a datagram yet report a length of 0. Rejecting upfront preserves the datagram in the queue for the next regular receive. Batch receive only validates in-use slots; if any slot is zero, the entire batch is rejected and no partial datagrams are consumed.

## File Layout

- `src/lib.rs`: module declarations and flat re-exports at the crate root.
- `src/error.rs`: Failure variants of `UdpError` — `Net`, `Io`, `ZeroPoolCnt`, `InvalidSegSize`, `EmptyBatch`, `BatchFull`, `PortOverflow` — the `Result` alias, and conversion to `std::io::Error`.
- `src/batch.rs`: `BATCH_CAP`, `UdpSendBatch`, `UdpRecvBatch`, and the two batch ownership implementations.
- `src/sock/mod.rs`: `UdpSock` construction, port pool, address, tuning, and single-packet I/O.
- `src/sock/batch_io.rs`: Batch I/O, GSO/GRO, and non-blocking `try_` paths; the three GSO entry points share segment-length and destination-address validation.
- `src/sock/connected.rs`: `ConnectedUdp` fixed-peer wrapper.
- `examples/udp_batch.rs`: a complete demo of 64-packet batch send, batch drain, and segmented send.

## Usage & API

The following complete, runnable example corresponds to `examples/udp_batch.rs`:

```rust
//! Send a batch of datagrams in a single batch syscall and drain replies via the non-blocking path.
//!
//! The flow runs on the deterministic in-memory backend, so behavior is consistent across all platforms.

use std::{error::Error, net::Ipv4Addr, rc::Rc};

use hio_buf::{PooledBuf, SizeClass};
use hio_exec::Executor;
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_trait::{DriverCfg, IoBufMut};
use hio_udp::{BATCH_CAP, UdpRecvBatch, UdpSendBatch, UdpSock};

/// Number of datagrams carried in one burst.
const PKT_CNT: usize = BATCH_CAP;

/// Payload length of a single datagram.
const PKT_LEN: usize = 64;

/// Per-segment payload size for aggregated send.
const SEG_LEN: u16 = 256;

/// Total bytes carried by an aggregated send, spread across multiple segments.
const GSO_LEN: usize = SEG_LEN as usize * 4;

/// Rent a 2 KB pool block and fill it with `len` bytes of `seq`.
fn payload_block(core: &NetCore<MockDriver>, seq: u8, len: usize) -> PooledBuf {
  let mut buf = core.pool().alloc_class(SizeClass::K2);
  for slot in &mut buf.as_uninit()[..len] {
    slot.write(seq);
  }
  // SAFETY: The loop above initializes exactly the first `len` bytes and never exceeds the block capacity.
  unsafe { buf.set_len(len) };
  buf
}

fn main() -> Result<(), Box<dyn Error>> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  // Both sockets bind to an ephemeral loopback port.
  let sender = UdpSock::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let receiver = UdpSock::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let peer = receiver.local_addr()?;

  exec.block_on(async move {
    // A batch rents one block from the in-kernel pool per datagram and queues them; the whole queue is issued in a single syscall.
    let mut batch = UdpSendBatch::new();
    for seq in 0..PKT_CNT {
      batch.push(payload_block(&core, seq as u8, PKT_LEN), peer)?;
    }
    let (res, _batch) = sender.send_batch(batch).await;
    assert_eq!(res?, PKT_CNT);

    // The receiver drains the entire burst with one batch receive, then reads the metadata published for each datagram.
    let mut burst = UdpRecvBatch::from_net_pool(core.pool(), BATCH_CAP);
    let cnt = receiver
      .try_recv_batch(&mut burst)
      .expect("a queued burst never waits")
      .expect("batched receive");
    assert_eq!(cnt, PKT_CNT);
    for idx in 0..cnt {
      let (payload, meta) = burst.pkt(idx).expect("published datagram");
      assert_eq!(payload.len(), meta.len);
      assert_eq!(meta.addr, sender.local_addr()?);
    }

    // Aggregated send splits a buffer into fixed segments; the receiver reports one metadata entry per datagram delivered by the kernel.
    let payload = payload_block(&core, 0xA5, GSO_LEN);
    let (res, _buf) = sender.send_gso(payload, peer, SEG_LEN).await;
    assert_eq!(res?, GSO_LEN);
    let mut got = 0;
    while got < GSO_LEN {
      match receiver.try_recv_batch(&mut burst) {
        Some(Ok(seg_cnt)) => {
          for idx in 0..seg_cnt {
            let (part, _meta) = burst.pkt(idx).expect("published datagram");
            got += part.len();
          }
        }
        Some(Err(err)) => return Err(err.into()),
        None => break,
      }
    }
    assert_eq!(got, GSO_LEN);

    sender.close().await?;
    receiver.close().await?;
    println!("moved {PKT_CNT} datagrams in one batch and drained {got} segmented bytes");
    Ok::<_, Box<dyn Error>>(())
  })?;
  Ok(())
}
```

## Design Background

Throughput in multipath aggregation depends on two things: how many datagrams a single wakeup can carry and how many a single syscall can submit. Per-packet async I/O pays one state-machine wakeup per packet under hot bursts; the batch interface packs 64 datagrams into a single syscall. Combined with hardware segmentation (Linux GSO, Windows USO, macOS `sendmsg_x`) and receive coalescing (GRO/URO/`recvmsg_x`), bytes moved per wakeup multiply.

Batch containers are therefore designed around a fixed cap. `BATCH_CAP` is a compile-time constant; table lengths in both containers never exceed it, so burst size is constrained in exactly one place. The send batch stores payloads and destination addresses in two parallel tables, addressed by index with no cross-structure jumps; the receive batch pairs each slot with one metadata entry, bringing back source address, payload length, offload segment size, and ECN bits in a single call.

Receive slots come directly from the 2 KB tier of the in-kernel pool. A 1500-byte MTU plus protocol headers fits exactly into one block; pool blocks are recycled between bursts, so steady-state receive produces no heap allocations. Slots are zeroed at fill time, so the entire block capacity consists of initialized bytes, and non-blocking batch receive can hand a raw slice to the kernel without any uninitialized reads.

Non-blocking and async share the same set of handles; the difference is purely semantic. The `try_` series strictly upholds "only `WouldBlock`/`EAGAIN` yields `None`", so an event loop encountering a real error will not be misled into retrying; the async interface continues to handle suspension and resumption. Callers can drain first and then wait, reducing the number of wakeups to the same order as the number of bursts.

Handles are linear. `bind`, `bind_with_cfg`, `bind_pool`, `from_std`, and `from_unbound` yield the sole owner; `close` and `into_connected` consume the value by move. Drop routes through `sock_drop`, which releases synchronously on the calling thread with zero allocations; an explicit `close().await` instead awaits the driver's asynchronous close and returns any error. Neither path leaks a descriptor.

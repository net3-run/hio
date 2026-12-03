# hio_tcp

hio's TCP layer. On top of the socket foundation of [hio_net](https://docs.rs/hio_net), it provides linear socket builders, listeners, connected streams, and split halves, folding binding, connecting, receiving, and sending into a single-core event loop.

The API is ownership-driven: configuration methods consume and return the builder; `bind`, `listen`, and `connect` take handles by value; the two halves produced by a split share the same descriptor and close the connection when the last half is dropped. A socket is thus never registered twice, and no atomic counter or lock is needed between halves.

Closing follows two paths: an explicit `close().await` waits for the driver to finish and returns a close error; destruction releases the handle synchronously on the main thread via `sock_drop` with zero allocation, without blocking the event loop.

## Performance Benchmark

For network performance benchmarks, see [hio_net](https://atomgit.com/net3/hio/blob/main/net/i18n/zh/README.md).

## Core Features

- Punch-through reuse binding: `TcpSock` sets reuse options with `set_reuse_addr` and `set_reuse_port`; `bind` opens and binds the local address; `connect` connects directly on the already-bound handle, leaving the local port unchanged before and after. When unbound, `connect` opens a new handle per candidate address in sequence—each failed attempt is released synchronously before the next is tried. `connect_with` carries the first payload out with the handshake and returns the buffer on every failure path.
- Dual-mode listening: `TcpListener::bind_reused` enables both address and port reuse, so multiple cores can bind the same address and the kernel distributes new connections into their respective queues; `TcpListener::bind` enables only address reuse, letting a restarted server directly reclaim its original port. `accept_unbound` returns a handle that has not yet been registered, `accept` takes over on the current core, `serve` processes serially in place and a handler failure closes only its own connection, `serve_with` hands each handler failure to a callback, and `serve_concurrent` spawns one task on the current core per connection. With the `mesh` feature enabled, `serve_dispatch` hands unbound handles to `SockCorePort`, which the placement policy routes to the least-loaded worker core.
- Compact stream & managed receive: `TcpStream` holds no kernel buffers when idle — the handle, shared driver and pool owner, and an optional receive window all fit in under 128 bytes of state. `recv_managed` leases blocks from the driver pool; `AsyncReadManaged::fill_buf` and `consume` read directly on that block, and the window is returned once read empty. Implements `AsyncReadable` (`has_buffered_read` / `readable`), and provides `into_raw_sock`, `from_raw_sock`, and `RawSockParts` so that the upper-level `hio_idle` can zero-copy decompose and take over idle descriptors.
- On-demand zero-copy write: `AsyncWriteRent::write` always takes the regular send path; `write_zc` explicitly opts into zero-copy, handing off to the driver's zero-copy send once the payload reaches `SEND_ZC_THRESHOLD` (4096 bytes), while smaller payloads are still copied into the kernel to avoid paying the registration and completion-callback overhead for small frames.
- Zero-atomic dual-half full-duplex: `split` borrows out `ReadHalf` and `WriteHalf` with no allocation and no refcount increment; `into_split` hands out two owned halves, each holding a shared guard, so reads and writes can proceed concurrently — the handle is closed when the last half is dropped. `OwnedReadHalf::reunite` merges two halves of the same stream back into a `TcpStream` and carries along the unconsumed receive window; cross-stream pairing returns a `ReuniteError` carrying both halves. Both borrowed and owned halves implement `AsKtlsFd`, forwarding `ktls_supported`, `ktls_raw_fd`, and `install_ktls` to the shared handle.

## Feature Gates

| Feature       | Status      | Description                                                                                              |
| -------- | ------ | ------------------------------------------------------------------------------------------------------ |
| Default build | No features | Local bind, connect, listen, split, and send/receive, with no dependency on [hio_mesh](https://docs.rs/hio_mesh)                          |
| `mesh`   | Non-default | Adds `TcpListener::serve_dispatch` and introduces the [hio_mesh](https://docs.rs/hio_mesh) dependency |

## File layout

- `src/lib.rs`: module declarations and crate-root re-exports.
- `src/sock.rs`: the `TcpSock` builder and the bind/connect flow.
- `src/listener.rs`: `TcpListener` and the three accept loops; `DEFAULT_BACKLOG` and the shared accept loop come from `hio_net`.
- `src/stream.rs`: `TcpStream`, `SEND_ZC_THRESHOLD`, the managed receive window, and adaptive send.
- `src/split.rs`: `ReadHalf`, `WriteHalf`, `OwnedReadHalf`, `OwnedWriteHalf`; the shared guard and `ReuniteError` come from [hio_net](https://docs.rs/hio_net); the halves' `AsKtlsFd` implementation forwards offload queries to the underlying handle.
- `examples/tcp_echo.rs`: a full demo of reuse listening, punch-through binding, split-half echo, and managed reads.

## Usage and interface

The following fully runnable example corresponds to `examples/tcp_echo.rs`:

```rust
//! Echo one payload through a reused listener and a split full-duplex stream.
//!
//! The flow runs on a deterministic in-memory backend, so it behaves identically on all platforms.

use std::{error::Error, io, net::Ipv4Addr, rc::Rc};

use hio_buf::IoBufExt;
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_tcp::{OwnedReadHalf, OwnedWriteHalf, SEND_ZC_THRESHOLD, TcpListener, TcpSock};
use hio_trait::{AsyncReadManaged, AsyncReadRent, DriverCfg, IoError, IoResult, TcpDriver};

/// Send the entire initialized prefix through the shared write half.
///
/// A single send may accept only part of the payload, so the unsent tail is retried as a slice of the returned buffer.
async fn send<D: TcpDriver>(wr: &OwnedWriteHalf<D>, mut buf: Vec<u8>) -> IoResult<Vec<u8>> {
  let mut sent = 0;
  while sent < buf.len() {
    let (res, view) = wr.write_zc(buf.slice(sent..)).await;
    buf = view.into_inner();
    match res? {
      0 => return Err(IoError::from(io::Error::from(io::ErrorKind::WriteZero))),
      cnt => sent += cnt,
    }
  }
  Ok(buf)
}

/// Echo every received byte back through the shared half.
async fn echo<D: TcpDriver>(mut rd: &OwnedReadHalf<D>, wr: &OwnedWriteHalf<D>) -> IoResult<usize> {
  let mut total = 0;
  // The same buffer is reused across iterations; a single receive replaces its prefix.
  let mut buf = vec![0u8; SEND_ZC_THRESHOLD];
  loop {
    let (res, back) = rd.read(buf).await;
    let cnt = res?;
    buf = back;
    if cnt == 0 {
      return Ok(total);
    }
    total += cnt;
    // `write_zc` takes the zero-copy path at 4 KiB and above, and copies below that.
    buf = send(wr, buf).await?;
  }
}

fn main() -> Result<(), Box<dyn Error>> {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new())?;
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));

  // Address and port reuse let multiple cores bind the same listening address.
  let listener = TcpListener::bind_reused(core.clone(), (Ipv4Addr::LOCALHOST, 0))?;
  let addr = listener.local_addr()?;

  exec.block_on(async move {
    // The reuse flag lets the client choose its local port before connecting, so the bound address stays the same after the handshake.
    let bound = TcpSock::new_v4(core.clone())
      .set_reuse_addr(true)
      .set_reuse_port(true)
      .set_nodelay(true)
      .bind((Ipv4Addr::LOCALHOST, 0))?;
    let local = bound.local_addr()?;
    let client = bound.connect(addr).await?;

    let (server, peer) = listener.accept().await?;
    assert_eq!(peer, local);

    // The two server halves run on their own tasks: one direction reads, the other writes.
    let (rd, wr) = server.into_split();
    let echo_task = spawn_local(async move { echo(&rd, &wr).await });

    // The client writes in a separate task, while this task reads the echo.
    let (mut crd, cwr) = client.into_split();
    let payload = vec![b'e'; SEND_ZC_THRESHOLD];
    let writer = spawn_local(async move {
      let buf = send(&cwr, payload).await?;
      Ok::<_, IoError>((cwr, buf))
    });

    // The managed window reads the echo: fill, copy the bytes, then consume them.
    let mut got = Vec::with_capacity(SEND_ZC_THRESHOLD);
    while got.len() < SEND_ZC_THRESHOLD {
      let window = crd.fill_buf().await?;
      if window.is_empty() {
        return Err(IoError::from(io::Error::new(
          io::ErrorKind::UnexpectedEof,
          "echo ended before the payload came back",
        )));
      }
      let cnt = window.len().min(SEND_ZC_THRESHOLD - got.len());
      got.extend_from_slice(&window[..cnt]);
      crd.consume(cnt);
    }

    let (cwr, echoed) = writer.await??;
    assert_eq!(echoed, got);

    // Reuniting the halves restores a single stream, which is then explicitly closed.
    let stream = crd.reunite(cwr).expect("halves belong to the same stream");
    stream.close().await?;

    let total = echo_task.await??;
    assert_eq!(total, SEND_ZC_THRESHOLD);
    println!("echoed {total} bytes");

    // The same address stays reusable: the second live listener shares `addr`.
    let second = TcpListener::bind_reused(core, addr)?;
    assert_eq!(second.local_addr()?, addr);

    second.close().await?;
    listener.close().await?;
    Ok(())
  })?;
  Ok(())
}
```

## Design Rationale

A descriptor can be registered only once, and this constraint shapes the interface. `TcpSock`'s `bind` consumes and returns itself, and binding an already-bound value again returns `TcpError::AlreadyBound`; `listen` and `connect` take the handle by value, so the caller cannot keep using it after handing it over. The three steps needed for hole punching are codified as a reuse option, binding the local address, and connecting to the peer.

When multiple listener instances bind the same address, the kernel distributes new connections into separate queues — no cross-core data copy is involved. `accept_unbound` returns an unregistered handle, so the placement policy can see the target address before any core takes over; `serve_dispatch` hands the handle straight to a worker core, avoiding a round-trip of registering on the receiving core first and then migrating it.

The stream defers kernel buffers until they are actually needed. Managed receive uses a pool block to hold a single read and returns it immediately once the window is consumed; idle connections hold no blocks. Regular reads continue to borrow the caller's buffer. Zero-copy send requires memory registration and waiting for completion, so the fixed overhead is not worth it on small payloads—`write_zc` therefore switches between zero-copy and copy at `SEND_ZC_THRESHOLD`. `AsyncWriteRent::write` does not participate in this switch and always takes the regular send path.

Splitting happens only within a single core. The borrowed half holds no reference count; the owning half shares a guard via `Rc`, and the last half to drop releases it synchronously. Read and write directions are independent, but the readiness layer retains only one waiter per direction—two tasks cannot wait on the same direction simultaneously. The guard releases the handle synchronously on the calling thread via `sock_drop`: no task allocation, no executor dependency, no leak.

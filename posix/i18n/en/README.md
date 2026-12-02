# hio_posix

The shared POSIX foundation of the hio runtime, housing the plain Unix capabilities shared by the Linux and macOS backends: syscall retry, socket addresses and options, Unix domain sockets, filesystem calls, and signal mapping. Linux-specific topology probing, the signal engine, batch directory scanning, process spawning, and file watching are provided by [hio_linux_sys](https://docs.rs/hio_linux_sys); the portable portions of shared-memory mapping and child-process environment encoding live here. The blocking file pool and the generic file contract are provided by [hio_fsblock](https://docs.rs/hio_fsblock).

The two system backends differ in their readiness loops, but the underlying syscalls are nearly identical. Keeping this code in one place means each backend retains only its own completion mechanism, and kernel-adaptation differences are expressed centrally through `cfg` branches.

## Core Features

- One-time socket address encoding: `SockAddrBuf` supports both Linux fixed-length addresses and Darwin's `sin_len` prefix, shared across bind, connect, accept, and name lookup.
- Eliminate three copies of Unix domain socket code: `SockAddrUn`, `bind_fd`, and `reclaim_stale` uniformly handle file paths, Linux abstract namespace, and stale socket detection.
- Unified signal mapping: the conversion between POSIX signal numbers and `SignalKind` is maintained in a single place. Linux's `sigaction` handler, wakeup-descriptor slots, and process-level registry are carried by hio_linux_sys; macOS `kqueue` retains its own installation and propagation mechanism.
- Portable shared memory: `PosixShm` unifies `MAP_SHARED` mapping, backing-object length validation, descriptor adoption, and release; the creation method is still provided by each backend.
- Child-process foundation: `encode_env_pair` / `build_envp` complete environment encoding before fork or `posix_spawn`; `proc_kill` delivers standard signals uniformly.
- Weak hook registry: `AuxList` uses [hio_slab](https://docs.rs/hio_slab)'s `WeakHookList` to store drain hooks, upgrading live hooks to `Rc` each round and handing them to the caller; callbacks run after the borrow ends and are reentrant within the loop; dead hooks are pruned during the same drain pass.

## Feature Gates

| Feature       | Enables   | New Capabilities                                                          |
| ------------ | -------- | -------------------------------------------------------------------------- |
| Default empty features   | None       | `retry_eintr`, `AuxDrain`, `AuxList`, `check_raw_fd`, `set_cloexec`        |
| `net`        | none      | `SockAddrBuf`, `sock_name`, integer socket options, non-blocking configuration, listen helpers, and explicit `sock_fionread` |
| `tcp`        | `net`     | `iov_dst` and `class_for_hint`                                            |
| `udp`        | `net`     | Datagram traffic-class receive option                                       |
| `uds`        | `net`     | `SockAddrUn`, `open_unix`, `bind_fd`, `reclaim_stale`                    |
| `fs`         | none      | POSIX open/sync/preallocate/advise/range-lock/link helpers                |
| `signal`     | none      | `POSIX_SUPPORTED`, `kind_to_sig`, `sig_to_kind`                           |
| `shm`        | none      | `PosixShm`, `check_shm_len`, `map_shared_fd`, `shm_from_raw_fd`           |
| `proc`       | none      | `encode_env_pair`, `build_envp`, `proc_kill`                               |

Non-Unix targets compile no modules; the crate still builds cleanly, facilitating workspace-wide slice checks.

## File Layout

- `src/lib.rs`: Module organization and feature gating.
- `src/err.rs`: Error capture, signal-interruption retry, and invalid-argument construction.
- `src/aux.rs`: Auxiliary completion-hook registry `AuxList` (backed by `hio_slab::WeakHookList`) and wakeup-list reclamation.
- `src/guard.rs`: raw file descriptor helpers `check_raw_fd` and `set_cloexec`.
- `src/net.rs`: Socket addresses, name lookup, integer options, and send/receive size classification.
- `src/uds.rs`: Unix domain socket addresses, open, bind, and stale file reclamation.
- `src/fs.rs`: POSIX file and directory syscall helpers.
- `src/signal.rs`: Mapping between POSIX signal numbers and signal kinds, shared across backends and hio_linux_sys.
- `src/shm.rs`: `MAP_SHARED` mapping and shared-memory descriptor adoption.
- `src/proc.rs`: Child-process environment encoding and signal delivery.

## Usage and Interfaces

The following example requires the `net` feature to be enabled:

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // Encode IPv4 and IPv6 addresses in one pass; bind, connect, and accept share the same buffer.
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // Retry when a syscall is interrupted by a signal; return other errors as-is.
  assert_eq!(retry_eintr(|| 0)?, 0);

  // Reject closed descriptors to avoid handing -1 to the kernel.
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### Socket Addresses

`SockAddrBuf` accommodates both Linux fixed-length addresses and Darwin's `sin_len` prefix; `from_addr`, `as_ptr`, `addr_len`, and `to_addr` cover bind, connect, accept, and name lookup.

### Syscall Retry

`retry_eintr` re-executes the closure when `EINTR` is returned; `retry_eintr_size` handles syscalls returning `isize`. Other errors are returned immediately as `IoError`; `interrupted` and `would_block` distinguish retry from readiness.

### File Descriptor Helpers

`check_raw_fd` rejects already-closed descriptors before they are handed to the kernel; `set_cloexec` marks descriptors as close-on-exec.

### Weak Hook Registry

`AuxList` registers drain hooks as `Weak<dyn AuxDrain>`; `register` adds entries, `reclaim_idle` prunes dead entries per capacity, and `has_idle_capacity` lets the event loop determine whether a drain is needed.

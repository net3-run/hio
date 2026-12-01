# hio_linux_sys

The Linux-specific system-primitive foundation for the hio runtime, shared by both the `io_uring` completion-based backend and the `epoll` readiness-based backend: topology probing, monotonic clock, kernel TLS, bulk directory scanning, process spawning, anonymous shared memory, signal engine, and file/process monitoring via `inotify` and `pidfd`.

The two Linux backends differ in completion mechanism, but the underlying system calls are nearly identical. Centralizing these primitives in one place lets backends keep only the event loop and contract binding, with kernel differences expressed through `cfg` and feature gates.

## Core Features

- One-pass topology read: `probe_cpu_li` only reads the affinity mask and sysfs attributes reported by the kernel, so container cpuset and `taskset` restrictions apply naturally; big/little cores, NUMA nodes, and SMT sibling groups are all resolved, and `LinuxTopo` and `LinuxClock` directly implement `Topology` and `Clock`.
- Pinning and clock are separated: `pin_current` sets the affinity mask and memory policy, `confine_current` restricts a thread to a set of CPUs while preserving scheduling flexibility, `pin_verify` re-checks that the current thread is bound only to the target CPU, and `mono_now_ns` reads nanoseconds from `CLOCK_MONOTONIC`.
- Kernel TLS maps the kernel ABI verbatim: `TlsCryptoInfo` and the three record-key structs follow the byte layout in `linux/tls.h`; sizes, alignment, and offsets are verified by compile-time assertions, and key bytes are zeroed via a volatile write on drop. `probe_kernel_tls` caches a one-shot probe result per process; after a successful key install it best-effort enables `TLS_TX_ZEROCOPY_RO` (5.19+) and `TLS_RX_EXPECT_NO_PAD` (6.0+), and rejection on older kernels does not block installation.
- Process-level signal engine: the `sigaction` handler only increments a lock-free generation counter and writes to a registered wakeup descriptor; `LinuxSignalState` latches deliveries into a pending bitmask per generation, and the `0 -> 1` install with `1 -> 0` restore share a single process disposition.
- Single-pass directory scan: `read_dir_bulk` loops `getdents64` on a single directory descriptor, filling metadata for each entry via `statx` on the same descriptor, with `fstatat` fallback on older kernels; `volume_info` uses `statfs` and `FS_IOC_GETFLAGS` to determine capacity and case-folding.
- Race-free process spawning: path search, environment merge, argument encoding, inherited-descriptor validation, and stdio wiring are all completed before `fork`; the child only makes async-signal-safe system calls, and an `execve` failure is reported through a close-on-exec error pipe before the child is reaped.
- Sealed anonymous shared memory: `shm_create` allocates via `memfd_create` and seals with `F_SEAL_SHRINK`, avoiding `/dev/shm` naming conflicts and crash residue; `shm_from_raw` probes descriptor validity before taking ownership.
- Single-descriptor watch: `LinuxDirWatch` holds only one non-blocking `inotify` descriptor and one kernel watch ID, with event names parsed as raw bytes; `open_pidfd` and `reap_pidfd` wait for child exit via `pidfd`, falling back to `waitpid` on older kernels.

## Feature Gates

| Feature | Implies | New Capabilities |
| --------- | ---------------- | ---------------------------------------------------------------------------------------------- |
| Default (empty) | None | `LinuxSysError`, `topo` module (topology, pinning, monotonic clock) |
| `fs` | `hio_posix/fs` | `read_dir_bulk`, `volume_info` |
| `ktls` | None | Empty feature; `SOL_TLS`, `TCP_ULP`, `TLS_*` constants, record-key structs, and `install_ktls_key` are always compiled on Linux |
| `proc` | None | `proc_spawn`, `proc_kill` |
| `shm` | None | `LinuxShm`, `shm_create`, `unsafe shm_from_raw` |
| `signal` | `hio_posix/signal` | `LinuxSignal`, `LinuxSignalState`, and re-exported `POSIX_SUPPORTED` |
| `watch` | None | `LinuxDirWatch`, `open_pidfd`, `reap_pidfd`, `try_reap_pid`, `raw_poll_mask`, `decode_poll_ready` |

Non-Linux targets compile only the error module and `LinuxSysError`; all other modules are excluded by `cfg`, so the crate still builds cleanly, enabling workspace-wide slice checks.

## File Layout

- `src/lib.rs`: module organization and feature gating.
- `src/error.rs`: `LinuxSysError` and conversion to `IoError`.
- `src/topo.rs`: affinity mask, sysfs big/little and NUMA parsing, pinning, `parse_cpu_list`, current CPU, `LinuxTopo`, `LinuxClock`, and `mono_now_ns`.
- `src/eventfd.rs`: wakeup-counter creation and drain shared by both Linux backends.
- `src/volume.rs`: volume block geometry and case-folding detection, shared by bulk directory scan and mount snapshot.
- `src/ktls.rs`: kernel TLS constants, record-key structs, `probe_kernel_tls`, and `install_ktls_key` (always compiled on Linux; the `ktls` feature stays empty to keep the dependency graph orthogonal).
- `src/signal.rs`: `sigaction` handler, wakeup-descriptor slots, process-level registry, and signal handle (`signal` feature).
- `src/fs_bulk.rs`: `getdents64` bulk scan and `statx` metadata (`fs` feature).
- `src/proc.rs`: race-free `fork`/`execve` spawning, descriptor whitelist, and signal delivery (`proc` feature).
- `src/shm.rs`: `memfd` sealed shared memory allocation, import, and mapping (`shm` feature).
- `src/watch.rs`: `inotify` directory watching, `pidfd`-based process exit waiting, and raw file descriptor polling masks (the `watch` feature); `drive_dir_watch`, `wait_proc_exit`, and `wait_raw_fd` consolidate the only remaining waiting-flow differences between the two Linux backends.
- `src/mount.rs`: `/proc/self/mountinfo` snapshot, sorted diff, and mount watching (`watch` feature).

## Usage & Interface

```rust
use hio_linux_sys::topo::{mono_now_ns, pin_current, pin_verify, probe_cpu_li};

fn main() -> hio_trait::IoResult<()> {
  // Returns only the logical cores permitted by the kernel affinity mask; container cpuset and taskset apply naturally.
  let cpu_li = probe_cpu_li()?;
  println!("allowed cpu count: {}", cpu_li.len());

  // Pin the current thread, then read back to verify.
  if let Some(cpu) = cpu_li.first() {
    pin_current(cpu)?;
    assert!(pin_verify(cpu.id));
  }

  // Monotonic nanosecond clock; origin is arbitrary, only comparable to readings from the same clock.
  let _now = mono_now_ns();
  Ok(())
}
```

### Topology & Clock

`probe_cpu_li` returns the permitted logical cores; `LinuxTopo` and `LinuxClock` implement `Topology` and `Clock` respectively. `pin_current` pins a thread, `confine_current` restricts a thread to a set of cores while preserving scheduling flexibility, and `pin_verify` reads back to verify.

### Kernel TLS

`TlsCryptoInfo` and the TX/RX record keys follow the `linux/tls.h` layout; `probe_kernel_tls` caches a one-shot probe result, and `install_ktls_key` installs the key on a socket.

### Directory & Process Watching

`LinuxDirWatch::open` creates the `inotify` watch; `drain_event_li` parses events as raw bytes; `open_pidfd` and `reap_pidfd` wait for child exit, falling back to `waitpid` on older kernels.

### Shared Memory

`shm_create` allocates via `memfd_create` and seals with `F_SEAL_SHRINK`; `shm_from_raw` validates the descriptor before taking ownership.

[![crates.io](https://img.shields.io/crates/v/hio_ctrl_c.svg)](https://crates.io/crates/hio_ctrl_c) [![docs.rs](https://img.shields.io/docsrs/hio_ctrl_c)](https://docs.rs/crate/hio_ctrl_c) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/ctrl_c/i18n/en/README.md) [![简体中文](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/ctrl_c/i18n/zh/README.md)

# hio_ctrl_c

Terminal UIs, game loops, or renderers typically cannot `.await` mid-frame; when the process receives `Ctrl+C`, it is killed outright mid-output, leaving no time to restore terminal state.

`hio_ctrl_c` installs a one-shot signal listener for the [hio](https://crates.io/crates/hio) runtime, recording `Ctrl+C` (and `SIGTERM` on Unix) into a lock-free latch shareable across cores; application code simply polls it at the end of each frame.

Intercepting the signal only defers the termination point; it does not swallow the exit request: once detected, the caller decides whether to restore the terminal, save progress, or exit directly.

- [Usage](#usage)
  - [Polling in a Frame Loop](#polling-in-a-frame-loop)
  - [Cross-Core Notification](#cross-core-notification)
  - [One-Shot Cleanup Before Exit](#one-shot-cleanup-before-exit)
- [API](#api)
  - [CtrlC](#ctrlc)
  - [watch_with and watch_shutdown_with](#watch_with-and-watch_shutdown_with)
- [Relationship to hio::signal](#relationship-to-hiosignal)

## Usage

See [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs) for a demo.

Run command: `cargo run -p hio_ctrl_c --example watch`

```rust
//! Wait for Ctrl+C and report the result
//!
//! cargo run -p hio_ctrl_c --example watch

use std::time::Duration;

use hio::time::sleep;
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch(), "requires a running hio runtime");

  println!("Press Ctrl+C to exit");
  while !sig.hit() {
    sleep(Duration::from_millis(100)).await;
  }
  println!("Interrupted");
}
```

`watch()` must run inside an hio runtime; it returns `false` when no runtime is present, in which case the OS default behavior is preserved.

### Polling in a Frame Loop

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // Render a frame, then check for an interrupt
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` performs a single acquire read with no allocation or locking, making it safe to call every frame on a hot path.

### Cross-Core Notification

`flag()` returns the underlying `hio::signal::ShutdownFlag`; cloning costs a single reference-count increment and can be handed to other execution cores or blocking threads for polling.

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // Hand the flag to other cores that need to observe shutdown
  while !flag.hit() {
    // ...
  }
}
```

### One-Shot Cleanup Before Exit

`watch_with` invokes the closure on the first signal, ideal for restoring the terminal, flushing disk, or printing statistics; repeated signals do not re-trigger it.

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // Restore the terminal and save progress
  }));
  // Main loop
}
```

To also listen for Unix `SIGTERM`, use `watch_shutdown` or `watch_shutdown_with` instead.

## API

### CtrlC

A cloneable latch and listener entry point.

- `CtrlC::new()`: creates an idle latch without installing a signal handler.
- `watch()`: installs a `Ctrl+C` listener in the current hio runtime; returns whether installation succeeded.
- `watch_shutdown()`: additionally listens for Unix `SIGTERM`; on Windows only `Ctrl+C` is listened for.
- `hit()`: whether the latch has been set by a signal or a manual request.
- `set()`: manually sets the latch; useful for testing, custom key bindings, or forwarding other exit sources.
- `flag()`: clones the underlying `ShutdownFlag` for polling by other cores.

Each call to `watch` / `watch_shutdown` installs an independent listener task owned by the current runtime, which persists for the runtime's lifetime.

### watch_with and watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

Installs a listener in the current runtime and runs `on_signal` once on the first signal. The closure runs inside the signal task and must not block; for asynchronous cleanup, wake the business task via a channel instead.

A return of `false` indicates no hio runtime is present and the listener was not installed.

## Relationship to hio::signal

The latch directly reuses `hio::signal::ShutdownFlag`; there is no second channel or lock:

- `CtrlC` is merely a thin wrapper around `ShutdownFlag`, responsible for locating the current runtime driver when `watch` is called.
- The signal backend, deduplication, and cross-core wake-up are provided by `hio::signal`; this crate registers no global state.
- Unix and Windows are supported; other targets produce a compile-time error.


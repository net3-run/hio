# hio_ctrl_c

终端界面、游戏循环或渲染程序通常无法在帧中间 `.await`，进程收到 `Ctrl+C` 时会在输出中途被直接杀死，终端状态来不及恢复。

`hio_ctrl_c` 为 [hio](https://crates.io/crates/hio) 运行时安装一次性信号监听，把 `Ctrl+C`（以及 Unix 的 `SIGTERM`）记录到可跨核共享的无锁闩锁中，业务代码在每帧结束后主动轮询即可。

拦截信号只推迟终止时机，不会吞掉退出请求：检测到信号后由调用方决定恢复终端、保存进度或直接退出。

## 使用

演示代码见 [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs)。

运行命令：`cargo run -p hio_ctrl_c --example watch`

```rust
//! 等待 Ctrl+C 并报告结果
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

`watch()` 必须运行在 hio 运行时内，返回 `false` 表示当前没有运行时，此时操作系统默认行为保持不变。

### 在帧循环中轮询

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // 绘制一帧，然后检查是否收到中断
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` 只做一次 acquire 读取，不分配、不加锁，可在热路径每帧调用。

### 跨核通知

`flag()` 返回底层 `hio::signal::ShutdownFlag`，克隆成本是一次引用计数，可交给其他执行核心或阻塞线程轮询。

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // 把 flag 交给需要感知退出的其他核心
  while !flag.hit() {
    // ...
  }
}
```

### 退出前执行一次清理

`watch_with` 在首次收到信号时调用闭包，适合恢复终端、刷盘或打印统计；重复信号不会再次触发。

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // 恢复终端、保存进度
  }));
  // 主循环
}
```

需要同时监听 Unix `SIGTERM` 时改用 `watch_shutdown` 或 `watch_shutdown_with`。

## 接口

### CtrlC

可克隆的闩锁与监听入口。

- `CtrlC::new()`：创建空闲闩锁，不安装信号处理器。
- `watch()`：在当前 hio 运行时安装 `Ctrl+C` 监听，返回是否安装成功。
- `watch_shutdown()`：额外监听 Unix `SIGTERM`，Windows 上只监听 `Ctrl+C`。
- `hit()`：闩锁是否已被信号或手动请求置位。
- `set()`：手动置位，可用于测试、自定义按键或转发其他退出源。
- `flag()`：克隆底层 `ShutdownFlag`，供其他核心轮询。

每次调用 `watch` / `watch_shutdown` 都会安装独立的监听任务，任务归属当前运行时，并在运行时生命周期内保持。

### watch_with 与 watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

在当前运行时安装监听，并在首次收到信号时执行一次 `on_signal`。闭包在信号任务中运行，不能阻塞；需要异步清理时应通过通道唤醒业务任务。

返回 `false` 表示当前没有 hio 运行时，监听未安装。

## 与 hio::signal 的关系

闩锁直接复用 `hio::signal::ShutdownFlag`，没有第二套通道或锁：

- `CtrlC` 只是对 `ShutdownFlag` 的薄封装，负责在 `watch` 时找到当前运行时驱动。
- 信号后端、去重与跨核唤醒由 `hio::signal` 提供；本 crate 不注册任何全局状态。
- 支持 Unix 与 Windows；其他目标在编译期报错。

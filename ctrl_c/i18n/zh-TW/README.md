# hio_ctrl_c

終端介面、遊戲迴圈或渲染程式通常無法在幀中間 `.await`，行程收到 `Ctrl+C` 時會在輸出中途被直接終止，終端狀態來不及恢復。

`hio_ctrl_c` 為 [hio](https://crates.io/crates/hio) 執行階段安裝一次性信號監聽，將 `Ctrl+C`（以及 Unix 的 `SIGTERM`）記錄到可跨核心共享的無鎖闩鎖中，業務程式碼在每幀結束後主動輪詢即可。

攔截信號只遞延結束時機，不會吞掉結束請求：偵測到信號後由呼叫端決定恢復終端、儲存進度或直接離開。

## 使用

示範程式碼見 [`watch.rs`](https://atomgit.com/net3/hio/blob/main/ctrl_c/examples/watch.rs)。

執行指令：`cargo run -p hio_ctrl_c --example watch`

```rust
//! 等待 Ctrl+C 並回報結果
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

`watch()` 必須在 hio 執行階段內執行，回傳 `false` 表示目前沒有執行階段，此時作業系統預設行為保持不變。

### 在幀迴圈中輪詢

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  loop {
    // 繪製一幀，然後檢查是否收到中斷
    if sig.hit() {
      break;
    }
  }
}
```

`hit()` 只做一次 acquire 讀取，不分配、不加鎖，可在熱路徑每幀呼叫。

### 跨核心通知

`flag()` 回傳底層 `hio::signal::ShutdownFlag`，複製成本是一次引用計數，可交給其他執行核心或阻塞執行緒輪詢。

```rust
use hio_ctrl_c::CtrlC;

#[hio::main]
async fn main() {
  let sig = CtrlC::new();
  assert!(sig.watch());
  let flag = sig.flag();
  // 把 flag 交給需要感知結束的其他核心
  while !flag.hit() {
    // ...
  }
}
```

### 結束前執行一次清理

`watch_with` 在首次收到信號時呼叫閉包，適合恢復終端、寫入磁碟或輸出統計；重複信號不會再次觸發。

```rust
use hio_ctrl_c::watch_with;

#[hio::main]
async fn main() {
  assert!(watch_with(|| {
    // 恢復終端、儲存進度
  }));
  // 主迴圈
}
```

需要同時監聽 Unix `SIGTERM` 時改用 `watch_shutdown` 或 `watch_shutdown_with`。

## 介面

### CtrlC

可複製的闩鎖與監聽入口。

- `CtrlC::new()`：建立待機闩鎖，不安裝信號處理器。
- `watch()`：在目前 hio 執行階段安裝 `Ctrl+C` 監聽，回傳是否安裝成功。
- `watch_shutdown()`：額外監聽 Unix `SIGTERM`，Windows 上只監聽 `Ctrl+C`。
- `hit()`：闩鎖是否已被信號或手動請求設定。
- `set()`：手動設定，可用於測試、自訂按鍵或轉發其他結束來源。
- `flag()`：複製底層 `ShutdownFlag`，供其他核心輪詢。

每次呼叫 `watch` / `watch_shutdown` 都會安裝獨立的監聽工作，工作屬於目前執行階段，並在執行階段生命週期內保持。

### watch_with 與 watch_shutdown_with

`pub fn watch_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

`pub fn watch_shutdown_with<F>(on_signal: F) -> bool where F: FnOnce() + 'static`

在目前執行階段安裝監聽，並在首次收到信號時執行一次 `on_signal`。閉包在信號工作中執行，不能阻塞；需要非同步清理時應透過管道喚起業務工作。

回傳 `false` 表示目前沒有 hio 執行階段，監聽未安裝。

## 與 hio::signal 的關係

闩鎖直接重用 `hio::signal::ShutdownFlag`，沒有第二套管道或鎖：

- `CtrlC` 只是對 `ShutdownFlag` 的薄封裝，負責在 `watch` 時找到目前執行階段驅動。
- 信號後端、去重與跨核心喚起由 `hio::signal` 提供；本 crate 不註冊任何全域狀態。
- 支援 Unix 與 Windows；其他目標在編譯期報錯。

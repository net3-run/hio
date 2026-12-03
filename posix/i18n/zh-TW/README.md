# hio_posix

hio 執行時的 POSIX 公共底座，收納 Linux 與 macOS 後端共享的普通 Unix 能力：系統呼叫重試、套接字地址與選項、Unix 域套接字、檔案系統呼叫與訊號映射。Linux 專屬的拓撲偵測、訊號引擎、批次目錄掃描、程序衍生與檔案監聽由 [hio_linux_sys](https://docs.rs/hio_linux_sys) 提供，共享記憶體映射與子程序環境編碼的可移植部分留在這裡；阻塞檔案池與通用檔案契約由 [hio_fsblock](https://docs.rs/hio_fsblock) 提供。

兩個系統後端的就緒迴圈不同，但底層系統呼叫幾乎一致。把這些程式碼放在一處，後端只保留各自的完成機制，核心適配的差異由 `cfg` 分支集中表達。

## 核心特點

- 一次編碼套接字地址：`SockAddrBuf` 同時支援 Linux 的定長地址與 Darwin 的 `sin_len` 前綴，bind、connect、accept 與名稱查詢共用。
- 消除三份 Unix 域套接字副本：`SockAddrUn`、`bind_fd`、`reclaim_stale` 統一處理檔案路徑、Linux 抽象命名空間與殘留套接字偵測。
- 統一訊號映射：POSIX 訊號編號與 `SignalKind` 的轉換只維護一份。Linux 的 `sigaction` 處理器、喚醒描述符槽位與程序級註冊表由 hio_linux_sys 承載；macOS `kqueue` 保留自己的安裝與傳遞機制。
- 可移植共享記憶體：`PosixShm` 統一 `MAP_SHARED` 映射、備份物件長度校驗、描述符收編與釋放，建立方式仍由各後端提供。
- 子程序底座：`encode_env_pair` / `build_envp` 在 fork 或 `posix_spawn` 前完成環境編碼，`proc_kill` 統一投遞標準訊號。
- 弱鉤子註冊表：`AuxList` 用 [hio_slab](https://docs.rs/hio_slab) 的 `WeakHookList` 存放排空鉤子，每輪把存活鉤子升級成 `Rc` 交給呼叫方；回撥在借用結束後執行、可重入迴圈，已死鉤子隨同一次排空剪除。

## 特性門控

| 特性名       | 連帶開啟 | 新增能力                                                                   |
| ------------ | -------- | -------------------------------------------------------------------------- |
| 預設空特性   | 無       | `retry_eintr`、`AuxDrain`、`AuxList`、`check_raw_fd`、`set_cloexec`        |
| `net`        | 無       | `SockAddrBuf`、`sock_name`、整數套接字選項、非阻塞設定、監聽輔助與顯式 `sock_fionread` |
| `tcp`        | `net`    | `iov_dst` 與 `class_for_hint`                                              |
| `udp`        | `net`    | 資料報流量類別接收選項                                                     |
| `uds`        | `net`    | `SockAddrUn`、`open_unix`、`bind_fd`、`reclaim_stale`                      |
| `fs`         | 無       | POSIX 開啟/同步/預先分配/建議/範圍鎖/連結輔助                                |
| `signal`     | 無       | `POSIX_SUPPORTED`、`kind_to_sig`、`sig_to_kind`                            |
| `shm`        | 無       | `PosixShm`、`check_shm_len`、`map_shared_fd`、`shm_from_raw_fd`             |
| `proc`       | 無       | `encode_env_pair`、`build_envp`、`proc_kill`                               |

非 Unix 目標不編譯任何模組，crate 仍可正常建置，便於全工作區切片檢查。

## 檔案佈局

- `src/lib.rs`：模組組織與特性門控。
- `src/err.rs`：錯誤捕獲、訊號中斷重試與無效參數構造。
- `src/aux.rs`：輔助完成鉤子註冊表 `AuxList`（底層為 `hio_slab::WeakHookList`）與喚醒清單回收。
- `src/guard.rs`：原始描述符輔助 `check_raw_fd` 與 `set_cloexec`。
- `src/net.rs`：套接字地址、名稱查詢、整數選項與收發尺寸分級。
- `src/uds.rs`：Unix 域套接字地址、開啟、綁定與殘留檔案回收。
- `src/fs.rs`：POSIX 檔案與目錄系統呼叫輔助。
- `src/signal.rs`：POSIX 訊號編號與訊號種類映射，供各後端與 hio_linux_sys 共用。
- `src/shm.rs`：`MAP_SHARED` 映射與共享記憶體描述符收編。
- `src/proc.rs`：子程序環境編碼與訊號投遞。

## 使用與介面

以下範例需開啟 `net` 特性：

```rust
use std::net::{Ipv4Addr, SocketAddr};

use hio_posix::err::retry_eintr;
use hio_posix::guard::check_raw_fd;
use hio_posix::net::SockAddrBuf;

fn main() -> hio_trait::IoResult<()> {
  // 一次編碼 IPv4 與 IPv6 地址，bind、connect、accept 共用同一緩衝。
  let want = SocketAddr::from((Ipv4Addr::LOCALHOST, 8080));
  let sa = SockAddrBuf::from_addr(want);
  assert_eq!(sa.to_addr()?, want);

  // 系統呼叫被訊號中斷時重試，其他錯誤原樣返回。
  assert_eq!(retry_eintr(|| 0)?, 0);

  // 拒絕已關閉的描述符，避免把 -1 交給核心。
  assert!(check_raw_fd(-1).is_err());
  Ok(())
}
```

### 套接字地址

`SockAddrBuf` 同時容納 Linux 的定長地址與 Darwin 的 `sin_len` 前綴，`from_addr`、`as_ptr`、`addr_len` 與 `to_addr` 涵蓋 bind、connect、accept 與名稱查詢。

### 系統呼叫重試

`retry_eintr` 在返回 `EINTR` 時重跑閉包，`retry_eintr_size` 處理返回 `isize` 的系統呼叫；其他錯誤立即以 `IoError` 返回，`interrupted` 與 `would_block` 用於區分重試與就緒。

### 描述符輔助

`check_raw_fd` 在交給核心前拒絕已關閉的描述符，`set_cloexec` 把描述符標記為關閉即釋放。

### 弱鉤子註冊表

`AuxList` 用 `Weak<dyn AuxDrain>` 登記排空鉤子，`register` 加入，`reclaim_idle` 按容量剪除已死項，`has_idle_capacity` 供事件迴圈判斷是否需要排空。

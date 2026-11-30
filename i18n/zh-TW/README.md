# hio

跨平台每核單執行緒低記憶體非同步執行時，專為儲存引擎與多路徑網路傳輸而設計。

每條執行核心獨立執行私有事件迴圈與記憶體池，熱路徑消除原子操作與鎖競爭，並在高併發洪峰退去後自動向作業系統歸還閒置實體記憶體。

## 核心特點

- 單核調度：56 位元組偏置計數任務頭、2 KB 固定就緒環配合侵入式溢位連結串列、4 KB 位圖分層時間輪，單核常駐記憶體低於 64 KB，熱路徑零原子指令。
- 實體頁彈性回收：4 KB 微頁雙層位圖槽位表配合單調世代下界防誤命中，五檔頁對齊緩衝池按滑動水位自動歸還實體記憶體，十萬閒置連線使用者態記憶體低於 13 MB。
- 原生全平台驅動：Linux 在現代內核（5.1+）預設使用 `io_uring` 並保留內核卸載，在舊內核或受限容器中自動回退到 `epoll`，可用 `RuntimeBuilder::backend` / `Backend` 或 `HIO_LINUX_BACKEND` 指定，並經 `Runtime::backend()` 查詢實際後端；macOS 適配大小核服務等級與事件位元組提示；Windows 融合零位元組探活與無線程輸入輸出環。各平台獨立分包隔離編譯。
- 平台自適應調優：構建時探測低功耗、cgroup CPU 配額與 NUMA 本地節點，自動改用中斷等待、避免內核輪詢線程並在本地節點分配環形佇列；阻塞線程按平台降級（macOS 背景服務等級、Windows EcoQoS、Linux 限制到能效核集合），可用 `HIO_LOW_POWER`、`HIO_CGROUP_CPU_QUOTA`、`HIO_NO_NUMA_LOCAL` 覆蓋。
- 能力正交切片：網路底座、串流傳輸、資料報、本機域套接字、檔案讀寫、域名解析、加密傳輸與超文字請求彼此解耦，按需開啟特性，未啟用模組零編譯開銷。
- 純粹所有權租借：全棧基於所有權租借與託管視窗零複製模型，加密串流採用無雙緩衝原地加解密且支援核心卸載，請求引擎使用內聯站點金鑰與詞寬向量掃描。

## 效能評測

與 `tokio`、`smol`、`compio`、`monoio` 及各類通道、佇列、位元組緩衝函式庫在 11 台真機上同機對比，涵蓋 Linux（x86_64、aarch64）、macOS 與 Windows，共 100 個可比對場景。

相對最佳競品的幾何平均加速比（大於 1 表示 hio 更快）：

| 平台 | 主機數 | 加速比 |
|---|---:|---:|
| Linux x86_64 | 6 | 1.1 |
| Linux aarch64 | 2 | 1.2 |
| macOS aarch64 | 1 | 1.4 |
| Windows x86_64 | 1 | 1.6 |
| Windows aarch64 | 1 | 1.5 |

同步原語、網域解析、訊號、計時器與任務派生領先明顯；網路小包迴聲與槽位表仍落後，差距與改進項目記錄在 [issue](https://atomgit.com/net3/hio/tree/main/issue/todo)。分類匯總、逐場景對比與分機明細見 [評測報告](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md)。

## 分層套件結構

工程包含 31 個工作區成員：六層與 POSIX 基礎層共 30 個核心 crate，另有跨執行時評測套件 `hio_bench`。

1. 契約層：`hio_trait`（緩衝拆解協議、硬體拓撲、跨核心喚醒與正交驅動特徵）。
2. 底座層：`hio_slab`（侵入式鏈表與微頁槽位表）、`hio_buf`（裸指針拆解、非原子切片緩衝、五檔記憶體池與通用流組合子）、`hio_queue`（跨進程無鎖共享記憶體環、序列鎖槽位表與地址等待同步）。
3. POSIX 基礎層：`hio_posix`（Linux 與 macOS 後端共享的 POSIX 封裝）、`hio_linux_sys`（兩個 Linux 事件循環共享的系統原語）、`hio_fsblock`（阻塞檔案引擎）、`hio_reactor`（兩個 POSIX 事件循環共用的就緒引擎）。
4. 後端層：`hio_uring`（零封裝直連 `io_uring` 環）、`hio_linux`（`io_uring` 與 `epoll` 自動適配）、`hio_epoll`、`hio_mac`、`hio_win`、純記憶體確定性混沌測試後端 `hio_mock` 與裸機後端 `hio_bare`。
5. 調度層：`hio_exec`（單核心事件循環與懶啟動阻塞池）、`hio_sync`（棧內聯零堆分配同步原語）、`hio_mesh`（按需懶分配跨核心通道格柵）、`hio_chan`（阻塞與非同步無鎖通道）。
6. 領域層：`hio_signal`、`hio_net`、`hio_tcp`、`hio_udp`、`hio_uds`、`hio_fs`、`hio_dns`、`hio_tls` 與 `hio_req`。
7. 門面層：`hio_macro`（純標準庫零依賴過程宏）與頂層靜態裝配門面 `hio`。
8. 評測套件：`hio_bench`（跨執行時基準評測）。

## 使用與介面

任務拆分與架構演進見 [issue](https://atomgit.com/net3/hio/tree/main/issue)。門面包的套件名是 `hio_runtime`，函式庫名稱是 `hio`。

門面預設只啟用 `macro`；下面的單核心示例需開啟 `req` 特性（隱式帶入 `tcp`、`dns`、`tls`、`fs`），多核心示例需開啟 `tcp`。

單核極簡執行範例：

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // 建立客戶端並發起 HTTPS 請求，讀取完整回應主體
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

多核對稱監聽範例（零跨核心佇列開銷）：

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // 綁定並重用監聽位址
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // 託管窗口接收，再零複製原樣回寫
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```

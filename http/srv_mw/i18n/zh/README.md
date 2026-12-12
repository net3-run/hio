[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![简体中文](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv) 的通用 HTTP 中间件：可信客户端 IP、CORS、请求体大小限制与请求耗时日志。

中间件只读取请求头、连接对端与请求属性，不认识 RPC 分帧、设备 Cookie 与验证码，因此普通服务端应用与 RPC 内核可以共用同一套层。

## 特性

- `RealIp` 依次从 `CF-Connecting-IP`、`X-Real-IP`、`X-Forwarded-For` 末项解析客户端地址，支持 `ip:port` 与 `[ipv6]:port`。只有显式开启信任时才读取代理头；单值头必须恰好出现一次并整值解析，重复或含逗号即被拒绝。按上述顺序第一个存在的头独占解析，没有候选头或它不可解析时回落到连接对端。需要单独解析头时调用 `RealIp::parse_head`。
- `set_real_ip` 把已解析的 `IpAddr` 写入请求属性，`real_ip_of` / `real_ip_of_attr` 读取并回落到对端。`Ip` 把地址包装成请求值。
- `Cors` 以 `204` 应答带 `Access-Control-Request-Method` 的预检 `OPTIONS` 并公布允许的方法与请求头，普通 `OPTIONS` 照常进入路由；`Cors::new` 默认允许任意来源且不带凭据，响应因此携带 `*` 且没有凭据字段，凭据由 `with_credential(true)` 显式开启，此后通配策略会回显请求来源而不是 `*`。依赖请求来源的策略即使请求不带来源也始终发送 `Vary: Origin`。重复的 `Origin` 会被拒绝：既不参与预检，也不回显。`CorsOrigin` 支持任意来源、回显来源与固定列表。默认请求头只允许 `content-type`，其他头通过 `allow_header` 显式追加。
- `BodyLimit` 在声明长度或已收请求体超过限制时以 `413` 拒绝。
- `TraceLog` 通过 `log` 在 `hio_srv_mw::trace` 目标上记录方法、路径、状态、对端与耗时。目标未开启 `Info` 时不测量任何东西。

## 使用

```rust
use hio::rt::current_net_core;
use hio_srv::{Router, Server};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

fn main() -> hio::IoResult<()> {
  let rt = hio::Runtime::new()?;
  rt.block_on(async {
    let app = Router::new()
      .get("/", || async { "hello" })
      .layer(RealIp::new().trusted())
      // 带凭据的来源与验证码头需要显式放行
      .layer(
        Cors::new()
          .with_origin(CorsOrigin::Echo)
          .with_credential(true)
          .allow_header("c"),
      )
      .layer(BodyLimit::new(1024 * 1024))
      .layer(TraceLog::new());
    Server::on(current_net_core(), "127.0.0.1:8080")?
      .serve(app)
      .await
  })
}
```

这些层也可以直接挂到 `hio_srv` 的路由器上。

`Ip` 通过提取器接入 RPC 内核：

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## 接口

- `RealIp`：`new`、`trusted`、`with_trusted`、`parse_head`，实现 `Layer`。
- `set_real_ip`、`real_ip_of`、`real_ip_of_attr`：类型化写入与读取函数；属性键为内部常量，只能存入 `IpAddr`。
- `Ip`：`get`，以及公开的地址字段；实现 `hio_api_core::Extract`，业务函数以 `Ext<Ip>` 接收。
- `Cors` 与 `CorsOrigin`：`new`、`with_origin`、`allow_method`、`allow_header`、`with_credential`、`with_max_age`。
- `BodyLimit`：`new`。
- `TraceLog`：`new`。

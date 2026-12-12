# hio_api_core

基于 hio 单核运行时与 [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) 的流式批处理 RPC 内核，构建在 [hio_srv](https://atomgit.com/net3/hio/tree/main/srv) 之上。

单次 PUT 请求携带一批 icode 编码的调用。服务端在接受连接的核上并发执行全部子调用，并按完成顺序把结果写入显式分帧的响应流；单个调用也可以持续推送数据。批次中包含写响应头的调用时，响应头会等到最后一个写头调用结束再统一发出。

## 核心特点

- 请求体为 `CallLi`，并行列表分别给出调用序号、函数编号与 icode 编码的入参，解码时校验长度一致、调用序号非 0 且不重复、批次数量与字节上限；超限的请求体在列式解码分配内存之前就被拒绝。
- 响应流在 HTTP 分块体内使用显式分帧 `[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]`，调用序号从 1 开始，0 保留给批次级协议错误；解析不依赖传输层切包边界；变长整数采用紧凑 LEB128，超出整数宽度或使用冗余字节的非最小编码都按协议错误拒绝。
- 分帧解析直接借用响应缓冲，不复制载荷，调用方可以按到达顺序逐帧读取；解码失败时不移动调用方的游标。
- 状态码覆盖成功、流式条目、流结束、业务错误、验证码、未登录、无权限、限流、函数不存在、入参错误、批次超限、内部错误与中间件错误。
- 错误模型区分框架状态与强类型业务错误；业务错误可用 `?` 自动转换，状态码可裸返回或携带编码后的载荷，提取器返回的状态也能转换进任意业务错误类型。
- 同一批次的并发子调用共享请求上下文。自定义提取器按类型缓存，多个子调用同时提取同一类型时只执行一次 `from_ctx`，其余等待并复用结果；失败同样复用，提取任务被取消时等待者收到错误而不是一直挂起。
- `Ctx::attr` 暴露中间件挂载的请求属性，外部 `Extract` 实现据此读取属性，内核无需认识任何业务字段。设备 Cookie、验证码与可信客户端 IP 分别在 [hio_api_cookie](https://atomgit.com/net3/hio/tree/main/api/cookie)、[hio_api_captcha](https://atomgit.com/net3/hio/tree/main/api/captcha) 与 [hio_srv_mw](https://atomgit.com/net3/hio/tree/main/srv_mw)。
- 写头屏障按编译期签名标记：批次不含写头调用时立即发出响应头；包含写头调用时先并发执行全部子调用，普通调用的结果帧暂存，最后一个写头调用结束时合并响应头并一次性放出。屏障由调用发送器的 `Drop` 结算，写头调用 panic 或被取消时仍能放出响应头。
- 调用在终止帧之后关闭，后续重复发送被忽略。
- 服务端流式接口通过 `StreamTx` 持续发送条目；客户端断开导致底层通道关闭时，发送立即返回错误，业务任务可以退出。
- 全部状态使用 `Rc`、`Cell` 与 `RefCell`，不引入跨核锁、原子操作或装箱 future。

## 使用

以下示例对应 `examples/rpc.rs`。

```rust
use core::str::from_utf8;
use std::rc::Rc;

use hio::rt::{Runtime, current_net_core};
use hio_api_core::{Ctx, Extract, FrameTx, Result, RpcHandler, RpcService, SetCookie, State};
use hio_srv::{Router, Server};

// 演示分发器
struct Api;

impl RpcHandler for Api {
  fn writes_head(&self, func_id: u32) -> bool {
    func_id == 2
  }

  async fn call(
    &self,
    ctx: Rc<Ctx>,
    func_id: u32,
    _call_id: u32,
    arg: Vec<u8>,
    tx: FrameTx,
  ) {
    match func_id {
      1 => {
        let _ = tx.reply(echo(&arg)).await;
      }
      2 => {
        SetCookie::new(Rc::clone(&ctx)).set_max("sid", "token");
        let _ = tx.ok(&"signed in").await;
      }
      3 => {
        let stream = tx.stream_tx::<u32>();
        for item in [1, 2, 3] {
          if stream.send(&item).await.is_err() {
            return;
          }
        }
        let _ = tx.reply_stream::<()>(Ok(())).await;
      }
      4 => {
        let _ = tx.reply(profile(&ctx).await).await;
      }
      _ => {
        let _ = tx.send_status(State::MissFunc).await;
      }
    }
  }
}

// 每批次提取一次登录用户
struct AuthUser {
  name: String,
}

impl Extract for AuthUser {
  async fn from_ctx(ctx: &Ctx) -> Result<Self> {
    let Some(name) = ctx.header("x-user") else {
      return Err(State::NeedSignin.into());
    };
    Ok(Self {
      name: name.to_owned(),
    })
  }
}

// 演示业务错误
#[derive(Debug, icode::Encode)]
enum BizErr {
  Locked,
}

// 业务函数：`?` 把提取器状态透传到 `Result<_, BizErr>`
async fn profile(ctx: &Ctx) -> Result<String, BizErr> {
  let user = ctx.extract::<AuthUser>().await?;
  if user.name.is_empty() {
    return Err(BizErr::Locked.into());
  }
  Ok(user.name.clone())
}

// 回显一个 UTF-8 参数
fn echo(arg: &[u8]) -> Result<String> {
  Ok(from_utf8(arg).unwrap_or_default().to_owned())
}

fn main() -> hio::IoResult<()> {
  let rt = Runtime::new()?;
  rt.block_on(async {
    let app = Router::new().put("/rpc", RpcService::new(Api));
    Server::on(current_net_core(), "127.0.0.1:8080")?
      .serve(app)
      .await
  })
}
```

`Extract::from_ctx` 返回 crate 的 `Result`，`Ctx::extract` 返回 `StatusErr`；两处转换让业务函数无论返回 `Result<T>` 还是 `Result<T, BizErr>` 都能直接用 `?` 透传。

## 接口

- `RpcHandler`：`writes_head` 与 `call`，由生成的代码实现每组函数的分发。
- `RpcService`：`new`、`with_cfg`、`with_batch_limit`；实现 `Handler`，直接挂到 `Router::put`，可继续叠加中间件层。
- `Ctx`：`peer`、`ip`、`attr`、`attr_li`、`method`、`method_str`、`version`、`path`、`target`、`query`、`head`、`header`、`body`、`extract`。
- `Extract` 与 `Ext`：自定义提取器契约与给业务函数的包装类型。
- `SetHeader`：追加响应头与覆盖状态码。`SetCookie`：追加 Cookie。
- `FrameTx`：`send_state`、`send_status`、`ok`、`reply`、`reply_stream`、`stream_tx`。
- `StreamTx`：`send`，发送 `StreamItem` 帧。
- `State`、`ApiErr`、`StatusErr`、`Result`：状态码、错误载体、提取器状态与结果别名。
- `Frame`、`FrameRef`、`FrameReader`、`FrameErr` 与 `decode_frame_li`：响应分帧编解码，其中 `FrameRef` 零拷贝借用源缓冲。
- `CallLi` 与 `RpcCfg`：请求批次与数量、长度、原始请求体上限。

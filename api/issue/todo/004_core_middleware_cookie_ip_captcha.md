# 004 hio_api_core 内置中间件与请求提取器

## 背景

在 `hio_api_core` 中补齐业务上线所需的标准化中间件与提取器：设备标识 Cookie `i`（及自动续期 `r`）、真实客户端 IP 解析、验证码重试头 `c` 解析、CORS 以及请求体限制与耗时日志。

## 对标参考

- `/Users/z/i18n/rs/set_cookie`（Cookie 合法性校验、400 天 `Max-Age`、`HttpOnly; Secure; Path=/; Partitioned`）
- `/Users/z/i18n/rs/x_real_ip`（`CF-Connecting-IP` → `X-Real-IP` → `X-Forwarded-For` 解析顺序）
- `/Users/z/i18n/host/hpc/rust/cookie_b`（16 字节随机设备 ID + `r` 自动续期机制）

## 设计规格

1. `CookieI` 设备标识中间件与 `DeviceId` / `SetCookie` 提取器：
   - 依赖或内联对齐 `set_cookie` 的字符校验与格式化规范（若通过 `cargo add` 引入 `/Users/z/i18n/rs/set_cookie` 或 crates.io 版本 `set_cookie`，确认许可证与无禁用类型冲突）。
   - 解析请求 `Cookie` 头中的 `i=<val>` 与 `r=`：
     - `i` 存在且经 base64url（无填充）解码长度恰好为 16 字节时，直接复用为 `DeviceId`；
     - 缺失或非法时，使用 `fastrand`（或 CSPRNG）生成 16 字节随机 token 编码为 base64url，并在响应头中下发 `i`（400 天 `Max-Age`、`HttpOnly; Secure; Path=/; Partitioned`）与短期续期标记 `r`（可配置，默认 11 天）。
     - 若 `i` 合法但 `r` 缺失/过期（`renew = true`），同样自动重新下发 `i` 与 `r`，保证活跃设备标识永不过期且不每次请求重复写响应头。
   - 支持三种 `Domain` 策略枚举配置：`AutoTld`（从请求 `Host` 提取主域，支持本地 `localhost`/IP 自动省略 `Domain`）、`Fixed(String)`、`HostOnly`。
   - 提供 `SetCookie` 写入句柄（绑定 `WritesHead` 标记）供业务接口下发自定义业务 Cookie（如 `sid`、`u`）。
2. `RealIp` 中间件与 `Ip` 提取器：
   - 对齐 `x_real_ip` 解析优先级：`CF-Connecting-IP` → `X-Real-IP` → `X-Forwarded-For` 首段（支持 `ip:port` 与 `[ipv6]:port`）。
   - 支持配置 `trusted_proxy: bool`（或可信代理 CIDR/开关）：未开启代理信任或代理头均未命中时，直接回退为底层 TCP 对端 `SocketAddr::ip()`。
   - `Ip` 作为框架内置提取器供业务函数直接声明使用。
3. `CaptchaToken` 提取器：
   - 解析重试请求的 HTTP 头 `c`（base64url 解码为字节切片/缓冲），供中间件或业务函数直接验证验证码凭证。
4. `Cors`、载荷限流与观测中间件：
   - `Cors` 中间件支持配置允许来源、放行 `PUT` 方法、放行自定义请求头（`c`、`content-type`）、`Access-Control-Allow-Credentials: true` 及 `OPTIONS` 预检直回 204。
   - 可选请求体字节上限拦截与单批/单调用耗时统计日志（使用 `log` crate 与 `std::time::Instant`，严禁 `println!`）。

## 验收标准

- `cargo +nightly fmt --all -- --check` 与 workspace 全特征 `clippy` 通过。
- `tests/` 集成测试覆盖：
  - `CookieI` 首次无 `i` 自动签发 `i` + `r`、携带合法 `i` + `r` 不写 `Set-Cookie`、仅带 `i` 无 `r` 自动续期、篡改非法 `i` 重新签发、三种 `Domain` 策略输出校验；
  - `RealIp` 在开启/关闭 `trusted_proxy` 下对 `CF-Connecting-IP` / `X-Real-IP` / `X-Forwarded-For` / 对端 IP 的完整解析；
  - `CaptchaToken` 解析 `c` 头以及 `Cors` `OPTIONS` 预检响应测试。
- `./test.sh -p hio_api_core` 通过。

## 标签

api, core, middleware, cookie, x_real_ip, captcha, cors

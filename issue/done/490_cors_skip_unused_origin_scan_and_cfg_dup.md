# 490 CorsSvc::call 在非 OPTIONS 默认通配策略下无效扫描 Origin 且保留冗余 Cors 配置副本
优先级: P2
批次: R13
前置依赖: 无

## 现象
- 位置：
  - `http/srv_mw/src/cors.rs:153-180`（`CorsSvc` 与 `Layer::wrap`）
  - `http/srv_mw/src/cors.rs:199-221`（`CorsSvc::call`）
  - `http/srv_mw/src/cors.rs:112-149`（`Cors::vary_origin`、`Cors::allow_origin`、`Cors::origin_fields`）
- 证据：
  - `CorsSvc::call` 在第 205-212 行对所有请求无条件调用 `ctx.head().header_all("origin")` 并读取两次 `origin_li.next()`，随后调用 `self.cfg.allow_origin(origin)`。但当策略为默认的 `Cors::new()`（即 `CorsOrigin::Any` 且 `credential == false`）且请求方法不是 `Method::Options` 时，`vary_origin()` 为 `false`，`allow_origin` 完全忽略 `origin` 参数并固定返回 `Some(Cow::Borrowed("*"))`。即使在 `#472` 利用 `known` 索引后，携带 `Origin` 请求头的非 `OPTIONS` 跨域请求仍会遍历 `Origin` 之后的所有字段再丢弃结果。
  - `CorsSvc` 在第 157 行持有一份完整的 `cfg: Cors` 克隆，并在第 174 行将 `method_li: Vec<String>`、`header_li: Vec<String>` 与 `max_age: u32` 一并克隆保存；然而预检响应在第 193-195 行只读取预拼接的 `method_str`、`header_str` 与 `max_age_str`，`cfg.method_li`、`cfg.header_li` 和 `cfg.max_age` 在 `wrap()` 之后从未再被读取。
- 影响：
  - 默认 `Cors::new()` 配置下每个非 `OPTIONS` 跨域请求都多一次无用的 `origin` 请求头遍历；
  - 每次 `Layer::wrap` 都会在 `CorsSvc` 中额外克隆并常驻两份 `Vec<String>` 堆分配。

## 目标
- 默认无凭据通配策略的非 `OPTIONS` 请求跳过 `origin` 头扫描且语义完全不变；`CorsSvc` 不再持有未使用的 `method_li`、`header_li` 与 `max_age`。

## 改法
- 在 `http/srv_mw/src/cors.rs` 中抽出私有结构体 `OriginPolicy { origin: CorsOrigin, credential: bool }`（承载 `vary_origin`、`allow_origin`、`origin_fields` 三个私有方法），`Cors` 改为内嵌 `policy: OriginPolicy` 并保持全部 `pub` 方法与构造语义不变；`CorsSvc` 仅保存 `policy: OriginPolicy` 与预拼接好的 `method_str`、`header_str`、`max_age_str`，不再保留 `Cors`。
- 在 `CorsSvc::call` 中先判断 `let is_options = ctx.method() == Method::Options;`，仅当 `is_options || self.policy.vary_origin()` 时调用 `ctx.head().header_all("origin")` 读取单值非空 `origin`；其余路径直接令 `origin = None`（直接命中 `CorsOrigin::Any` 分支返回 `Some(Cow::Borrowed("*"))`）。`OPTIONS` 仍保持原逻辑，继续校验单值非空 `Origin` 与 `Access-Control-Request-Method` 后再决定是否返回 `204` 预检。

## 验收
- 在 `http/srv_mw/tests/middleware.rs` 的 `cors_any_origin` 补充用例：验证 `Cors::new()` 在 `GET` 携带单个、重复或空 `Origin` 时仍返回 `Access-Control-Allow-Origin: *` 且无 `Vary`，同时在 `OPTIONS` 携带重复 `Origin` 与 `Access-Control-Request-Method` 时仍拒绝预检并透传到路由。
- 执行：
  - `cargo +nightly fmt --all -- --check`
  - `cargo +nightly clippy -p hio_srv_mw --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`
  - `./test.sh -p hio_srv_mw -p hio_srv`
  - `bun tool/sliceCheck.js`

标签: hio_srv_mw, cors, performance, allocation

## 甄别结论

核对成立：`CorsSvc::call` 无条件扫描 `origin`；`CorsSvc` 持有完整 `Cors` 副本但预检只用预拼接串。

## 完成情况

- `http/srv_mw/src/cors.rs`：抽出私有 `OriginPolicy { origin, credential }`，承载 `vary_origin`、`allow_origin`、`origin_fields`；`Cors` 内嵌 `policy` 字段，公开方法名、签名与默认值不变。
- `CorsSvc` 只保留 `policy` 与预拼接的 `method_str`、`header_str`、`max_age_str`，不再克隆整份 `Cors`，`method_li`、`header_li`、`max_age` 在 `wrap()` 后不再常驻。
- `CorsSvc::call` 先算 `is_options`，仅当 `is_options || policy.vary_origin()` 时扫描单值非空 `Origin`，否则直接 `origin = None` 命中通配 `*` 分支；预检仍需 `Origin` 与 `Access-Control-Request-Method`。
- `http/srv_mw/tests/middleware.rs::cors_any_origin` 补充用例：默认策略下 `GET` 携带单个、重复、空 `Origin` 均返回 `Access-Control-Allow-Origin: *` 且无 `Vary`；`OPTIONS` 携带重复 `Origin` 与 `Access-Control-Request-Method` 时不作为预检应答，透传到路由。
- 验证：`cargo test -p hio_srv_mw -p hio_srv --all-features` 通过；`cargo +nightly clippy -p hio_srv_mw --all-features --tests --all-targets -- -D warnings -W clippy::absolute_paths` 通过；`cargo +nightly fmt -p hio_srv_mw` 无差异。
- 按委派约定未执行 `./test.sh`、`bun tool/sliceCheck.js` 与全局 `fmt --all`。

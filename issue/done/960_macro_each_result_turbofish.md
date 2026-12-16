# 960 each 入口返回 Result::<T, E> 时吞掉后续核的错误
优先级: P1
批次: R14
前置依赖: 无

## 现象
- 位置：`macro/src/parse/item.rs:238-248`、`macro/src/parse/item.rs:463`、`macro/src/lib.rs:338-351`、`macro/src/lib.rs:368-370`、`macro/src/lib.rs:382-384`。
- 证据：合法类型路径 `std::result::Result::<(), &'static str>` 在泛型实参前含 `::`。分类器读取分隔符后将 `expect_ident` 设为真，接下来的 `<` 无法进入 `generic_end`，最终归入 `RetKind::Other`。展开代码只取第一项，跳过后续结果的 `?`。
- 实测：用 rustc 编译本仓过程宏和 `macro/tests/macro.rs` 的 `STUB_SRC`，以 `#[hio_macro::main(mode = "each", core_cnt = 2)]` 启动，核 0 返回 `Ok(())`，核 1 返回 `Err("second")`。上述签名返回 `Ok(())`，仅去掉泛型前的 `::` 即正确返回 `Err("second")`。
- 影响：多核入口或测试可能误报成功。#502 排除了元组、关联类型的误识别，此处是完整 Result 路径漏识别。anydb 的 `db/pg/net/tests/multicore.rs:322`、`db/pg/net/tests/multicore.rs:338` 使用普通 `io::Result<Pass>`，当前不触发。

## 目标
- 两种等价的 Result 路径拼写都传播任一核的首个错误，全部成功时返回第一核的值。

## 改法
- 在 `classify_ret` 读取路径分隔符时，若其后紧接 `<`，保留刚读取的类型段状态，复用已有 `generic_end` 与结尾检查。其他路径分隔符仍要求下一段标识符，保留 #502 对元组和关联类型的判定。

## 验收
- 在 `macro/tests/parse.rs:253` 与 `macro/tests/macro.rs:428` 对应测试中加入短路径、绝对路径、嵌套泛型及上述两核复现。确认 `Result::<T, E>::Assoc` 和元组仍归入 Other。
- 运行 `cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_macro -p hio --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`、`./test.sh -p hio_macro -p hio`、`bun tool/sliceCheck.js`、`bun tool/winCheck.js` 与 `./tool/consumerSmoke.sh --path`。

标签: macro, each, error

## 结论
- 路径分隔符后紧接 `<` 时，将泛型实参归于当前类型段。沿用泛型闭合与末尾检查，元组和关联类型仍不参与错误汇总。
- `cargo +nightly test -p hio_macro` 通过 10 项。两核编译运行测试修复前得到 `Ok(())`，修复后得到 `Err("second")`。验收所列格式检查、定向 clippy 与 `./test.sh -p hio_macro -p hio` 通过，组合测试通过 102 项。

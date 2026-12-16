# 141 入口宏漏诊使用绝对路径的重复属性

优先级: P2
批次: R14
前置依赖: 无

## 甄别结论
- 成立：`macro/src/parse/item.rs` 的 `entry_attr` 从索引 0 强制匹配 `Ident`，遇到绝对路径开头的 `::` 立即返回 `None`。
- 影响成立：`#[hio_macro::main]` 后叠加 `#[::hio_macro::test]` 时，第二个属性被当作普通属性附加到同步包装函数，第二次展开报“缺少 async”，而不是指向组合冲突。
- 对照成立：同文件的返回类型解析已用 `is_path_sep(&flat, 0)` 跳过前导 `::`，入口属性解析没有复用该判断。
- 修订：诊断文本要保留前导 `::`，否则用户看到的路径与源码不一致；定位仍取属性路径的首个 token。

## 目标
- 同一函数上的两个入口宏无论是否带前导双冒号，都在第二个属性处提示组合冲突。
- 普通 `#[test]` 与重命名 crate 的既有用例保持原语义。

## 改法
- `entry_attr` 在遍历前用 `is_path_sep(inner, 0)` 跳过可选的前导根路径分隔符，再按 `seg (:: seg)*` 解析。
- 记录是否跳过了前导 `::`，诊断路径按原样拼回前缀。
- 保持 `seg_li.len() < 2` 与尾段必须是 `test` / `main` 的判定。

## 验收
- 在 `macro/tests/macro.rs` 的编译失败用例中加入“main 后接绝对路径 test”和“test 后接带参数的绝对路径 main”，断言错误指向第二行第 3 列并包含完整冲突路径，不出现“缺少 async”的误导。
- 原有普通 `#[test]`、重命名 crate 与其他诊断用例保持通过。
- 运行 `./test.sh -p hio_macro -p hio`、`bun tool/sliceCheck.js`、`bun tool/winCheck.js`、`./tool/consumerSmoke.sh --path`。

标签: macro, diagnostic, path

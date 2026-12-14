# 961 each 返回原始标识符 r#Result 时仍忽略其他核的错误
优先级: P1
批次: R14
前置依赖: 无

## 现象
- 在 #960 之后，`macro/src/lib.rs:24` 保留标识符拼写，`macro/src/parse/item.rs:231,240,254` 把尾段与 Result 直接比较。合法的 `std::result::r#Result::<(), &'static str>` 不被识别。
- 使用独立两核消费者，0 号核成功、1 号核返回 Err("second")。原始标识符返回 Ok(())，普通拼写返回 Err("second")。#960 仅处理泛型前分隔符，这次是标识符本身的比较。

## 目标
- 两种等价拼写使用相同的各核错误传播规则。

## 改法
- 仅在返回类型分类时去掉末段标识符的原始前缀，保持输出词元和其他类型路径语义。

## 验收
- 针对原始标识符、普通拼写和元组执行真实两核宏展开测试、定向 clippy 及 `./test.sh -p hio_macro -p hio`。

标签: macro, each, error

## 结论
- 分类时只将标识符的原始前缀从比较视图剥离，原词元保持不变。独立两核消费者在修复前输出 raw=Ok(())，普通写法为 Err("second")。修复后真实宏展开同时断言两种写法返回 Err("second")，元组仍按普通值返回。
- 全仓格式检查、hio_macro 与 hio 定向 clippy 通过，`./test.sh -p hio_macro -p hio` 102 项通过。

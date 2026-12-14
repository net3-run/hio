# 121 证书失效操作遗漏默认作用域

优先级: P1
批次: R12
前置依赖: 无

## 甄别结论
- 成立：`crypto/cert/src/store.rs` 的 `State::lookup` 在精确与泛域名都未命中时回退到 `self.default`，默认条目可应答任意主机。
- 成立：`State::invalidate` 只移除精确、泛域名与负缓存，未清 `self.default`，因此失效后的下一次 `lookup` 仍命中旧默认证书，不进入回源。
- 成立：无 SNI 或 `CertScope::Default` 的写入落在 `self.default`。
- 更正：默认条目由所有主机共享，清空会同时使其他依赖它的主机重新解析。这是目标语义，需要在测试与文档中写明，而不是只影响单个主机。

## 目标
- 显式失效后，下一次解析不能命中失效前已缓存且可应答该主机的默认证书。
- TCP 与 QUIC 解析都重新回源，并复用同一份新条目。

## 改法
- 在 `State::invalidate` 中同步清空 `self.default`。
- 保留精确、泛域名与负缓存的现有清理。
- 不改变默认条目的淘汰队列语义。

## 验收
- 组合 `crypto/cert/tests/store.rs` 的默认条目与失效场景：无 SNI 加载默认条目后，按主机名失效，下一次该主机的 QUIC 解析使加载次数增加一次，TCP 随后复用新条目。
- 既有精确与泛域名失效测试保持通过。
- 运行 `./test.sh -p hio_cert -p hio_tls -p hio_quic` 与 `bun tool/sliceCheck.js`。

标签: hio_cert, cache, invalidate

# 940 CertStore 失效前启动的加载仍能回填已清空的证书与负缓存
优先级: P1
批次: R12
前置依赖: 无

## 现象
- `crypto/cert/src/store.rs:849-862,909-952,959-976` 的 TCP 与 QUIC 共享同一张在途表。加载者等待 CertLoader 时，invalidate 只清除已落入缓存的答案（`crypto/cert/src/store.rs:620-631`）。旧加载完成后仍可经 `crypto/cert/src/store.rs:978-993,1005-1039` 写入正缓存或负缓存，甚至过期证书的异步 remove 返回后也可再次写入负缓存。
- macOS arm64 本地路径消费者以首次 poll 返回 Pending 的加载器发起 TCP 解析，期间失效同一主机，再让旧请求以 Ok(None) 完成，随即 QUIC 解析同一主机。实测加载器累计只调用一次，后一次被旧负缓存挡住。正缓存由 `crypto/cert/src/store.rs:371-429,709-720` 按返回作用域写入，另一个同后缀主机的旧通配符结果和任意旧默认结果也能经 `crypto/cert/src/store.rs:231-245` 命中已失效主机。
- #121 处理已缓存的默认项，#480 处理槽位唤醒。本例中加载尚未写入缓存，单个加载者即可触发。动态更新后，后续握手可能继续使用旧证书或错误地认为没有证书。

## 目标
- invalidate 返回后，之前启动的加载不得再向缓存发布可回答该主机的旧结果。其他作用域的有效结果仍能缓存，等待者可正常重试。

## 改法
- 把 `crypto/cert/src/store.rs:178` 的在途值改成通知器与禁止回填的作用域位标记。失效时一次遍历受 max_inflight_load 限制的在途表，标记全部旧加载禁止写默认项，同有效后缀禁止写对应通配符项，同键禁止写精确项和负缓存。正项在确定 Site 后、修改缓存前检查标记，仍可把配置交给原请求。所有负项在最终写入点检查同键标记。沿用 FlightGuard 的移除和广播时机，重试时新加载从空标记开始。
- 连续失效不同主机时累积禁写位。以 `site_of` 的实际结果判定，包括空键落到默认项、无有效后缀的 Wildcard 落到精确项。被禁止回填时也不得执行 `crypto/cert/src/store.rs:380` 附近的负缓存删除。仅共享有效后缀的其他键仍可写入自身的精确项与负项。

## 验收
- 在 crypto/cert/tests/store.rs 手动挂起加载再失效，覆盖 Ok(None)、成功的精确项、同后缀主机返回的通配符、无 SNI 默认项和异步 remove。旧任务完成后新请求须重新加载，后续 TCP 与 QUIC 复用更新结果。无关的精确主机不重复加载，同键等待者和满槽等待者都能结束。
- 执行 `cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_cert -p hio_tls -p hio_quic --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths`、`./test.sh -p hio_cert -p hio_tls -p hio_quic`、`bun tool/sliceCheck.js`。

标签: hio_cert, cache, invalidate

## 结论
- 在途记录累积禁写范围，在正项确定实际作用域、负项即将写入时分别判断。已失效的加载仅向发起者交付结果，保留无关主机的缓存命中。
- 手动挂起加载及过期清理，覆盖精确、通配符、默认、缺失与错误结果，核对 TCP 与 QUIC 复用，以及同键和满槽等待者的重试。
- `cargo +nightly fmt --all -- --check`、`cargo +nightly clippy -p hio_cert --tests --all-targets --all-features -- -D warnings -W clippy::absolute_paths` 通过，`./test.sh -p hio_cert` 通过 46 项。

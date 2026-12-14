# 193 无关目录就绪会提前清除 Linux 轮询权交接记录
优先级: P0
批次: R3
前置依赖: #191

## 现象
- 位置：`kernel/linux/src/select/ext.rs:136-141` 经 `kernel/epoll/src/watch.rs:338-354` 或 `kernel/uring/src/watch.rs:97-106` 进入 `kernel/linux_sys/src/watch.rs:631-664`。#191 新增的交接记录在同文件 `589-594` 被任意就绪的 `wait_ready` 调用清空。
- 证据：同一 mux 上 A 持有轮询权，B、C、D 分别等待不同目录。A 一轮读到 A 与 D 的事件，D 的登记随入队被取走并唤醒（`kernel/linux_sys/src/watch.rs:146-149,436-448`）。A 取得自己的事件返回（657-660），释放轮询权，假设在 B、C 中选中 B，记录其 `(id, WaitId)` 并唤醒（169-196）。D 先恢复，因自己的队列非空而执行 `state.poll_offer = None`，随后在 642-645 行直接返回事件，未走 649 行的接管。此时在 B 恢复前取消它，231-233 行已无法识别交接对象，C 无人唤醒。
- 影响：C 的后续事件可以一直无人读取。#191 的原问题是取消时没有继续交接的逻辑，本次是新逻辑依赖的凭证被其他等待者提前清除。`kernel/linux_sys/tests/unit/watch_mux.rs:300-345` 在交接后直接取消接收者，未穿插 D 的就绪返回。
- 同根路径：公开的 `LinuxDirWatch::wait_ready` 在空队列且轮询权空闲时也会直接返回成功（573-613），调用方没有接管义务。即使只允许匹配令牌的调用者清空记录，已获交接者在收到排队事件后直接返回仍可能没有接管。这两条路径均须区分就绪和接管。

## 目标
- 只有真正取得轮询权才能消费交接记录。其他等待者就绪不干扰已有交接，选中者未接管就退出时仍可继续交接。

## 改法
- 在 `hio_linux_sys::watch` 中移除就绪分支对 `poll_offer` 的清除，只让 `try_claim_poller` 成功分支（353-361）消费记录。将内部等待逻辑改为由调用方持有 `WatchWaitGuard`，在 `drive_dir_watch` 中保持登记令牌至下一轮决定返回或接管，避免正常接管前析构导致额外唤醒。公开 `wait_ready` 保持原签名，返回时释放自己的 guard。未实际接管就退出时由现有令牌匹配的析构分支转交，禁止无关令牌更改记录。

## 验收
- 在 `kernel/linux_sys/tests/unit/watch_mux.rs` 添加上述 A、B、C、D 时序。用唤醒计数确定 B、C 中的选中者，先让 D 获取已排队事件并返回，断言交接记录未变。取消选中者后，另一等待者必须恰好被唤醒一次，能够接管并读到自身目录事件，不得靠手工重轮询未获唤醒的任务推动进度。
- 再覆盖空队列的无关 `wait_ready` 直接返回、选中者有排队事件直接返回、正常接管三条路径。前者保留原交接，第二种继续交接，正常接管不多唤醒。
- 本轮在 macOS 静态核对，待执行 `bun tool/sliceCheck.js` 和 `bun tool/testRun.js -H "$LINUX_HOST" -p hio_linux_sys -p hio_epoll -p hio_uring -p hio_linux --all-features`。

标签: linux, inotify, cancellation

## 甄别结论（2026-12-14）

- 成立：`wait_ready` 的 ready 分支无条件清除 `poll_offer`；无关目录因自己的队列非空而就绪时会提前消费交接凭证，选中者随后被取消便无人继续转交。
- 进一步：即便只有匹配令牌的等待者清空记录，已获交接者收到排队事件后直接返回、未接管轮询权时，也必须继续转交。
- 目标与改法采纳：只在 `try_claim_poller` 成功时消费交接记录；内部等待由调用方持有 `WatchWaitGuard`，把登记令牌保持到下一轮真正接管或返回；未接管就退出时按令牌匹配转交。补 A/B/C/D 时序测试。
- 待实现（lane linux_watch 续作）。

## 完成情况（2026-12-14）

- 实现：就绪分支不再清除 `poll_offer`；唯一消费点是 `try_claim_poller` 成功。`drive_dir_watch` 跨轮持有 `WatchWaitGuard`，直到真正接管或返回；公开 `wait_ready` 保持原签名，返回时释放自己的 guard。未接管退出且持有交接记录时，按 `(watch_id, WaitId)` 精确匹配并转交。
- 验证：新增 A/B/C/D 时序（无关目录先拿到已排队事件并返回，交接记录不变；取消选中者后另一等待者恰好被唤醒一次并可读到自身事件），以及空队列无关就绪、选中者有排队事件、正常接管不多唤醒三类用例；aarch64 Linux 实机通过。
- 提交：15314df。

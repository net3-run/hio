# 172 GenSlab 在析构 panic 后再次清表会重新发放旧键
优先级: P1
批次: R1
前置依赖: #171

## 现象
- #171 新增按槽重建世代的逻辑。`kernel/slab/src/gen_slab.rs:382-388` 的 reset 先计算下一代，待 drop_live 完成才保存。第 435-446 行在调用值的析构函数前只置 VACANT_BIT 并扣减计数。若析构 panic，局部的下一代记录随栈展开丢弃，已释放的槽仍携带原世代。
- `kernel/slab/tests/gen_slab.rs:314-332` 已有捕获 panic 并继续使用表的场景，但只在再次插入前检查旧键，且没有再次清表。沿用第 325-330 行，默认构造的首个键为 (0, 1)，见 `kernel/slab/src/gen_slab.rs:128-140,184-198,218-219`。
- 捕获后再次 reset 或丢弃 drain 迭代器，`kernel/slab/src/gen_slab.rs:325-336,382-388,403-414` 都由第 81-86 行的 rebuild_gen 将空槽视为已推进，原样保留世代 1。下一次 insert 优先读取该记录，首次重建就返回 (0, 1)。第 71-72、227-244、253-266 行的 get、get_mut 和 remove 都会接受旧键，允许读写或移除新值。
- 与 #171 的多槽小上限场景不同，此处只需一个槽、默认世代上限和可捕获的析构 panic。正常完成的 reset 不触发该路径。

## 目标
- reset 因析构 panic 中断后，已退出的每个活跃槽在随后清表并首次重建时都推进一次世代，未处理的活跃槽仍保留有效键。

## 改法
- 在 `GenSlab::drop_live` 中，针对活跃槽，在执行析构前按第 263 行 remove 的规则写入 `key::next_gen(entry.r#gen(), self.gen_max) | VACANT_BIT`。保留析构前扣减 live_cnt 的顺序。正常清表继续使用预计算的记录，捕获 panic 后再次清表则由 rebuild_gen 沿用已推进的空槽世代。

## 验收
- 在 `kernel/slab/tests/gen_slab.rs` 的 `reset_survives_a_panicking_destructor` 内保留现有断言，追加以下回归。修复前会在首次重建时重发旧键，修复后两条路径均应通过。

```rust
  for drain in [false, true] {
    let mut slab = GenSlab::new();
    let old = slab.insert(MaybePanic(true));
    assert!(catch_unwind(AssertUnwindSafe(|| slab.reset())).is_err());
    if drain {
      drop(slab.drain());
    } else {
      slab.reset();
    }
    let fresh = slab.insert(MaybePanic(false));
    assert_eq!((fresh.idx, fresh.r#gen), (old.idx, 2));
    assert!(slab.get(old).is_none());
    assert!(slab.get_mut(old).is_none());
    assert!(slab.remove(old).is_none());
    assert!(slab.get(fresh).is_some());
  }
```

- 另以第二个活跃槽触发 panic，检查前面已释放的槽与触发槽均推进一代，后续未处理的槽在下一次清表前仍可访问。
- 执行 `./test.sh -p hio_slab --test gen_slab reset_survives_a_panicking_destructor`、`./test.sh -p hio_trait -p hio_slab -p hio_buf -p hio_mac`、`bun tool/miriTest.js -p hio_slab`、`bun tool/sliceCheck.js`。

标签: slab, generation, unwind

## 甄别结论（2026-12-14）

- 成立：`reset` 先算好按索引的下一代记录，`drop_live` 在值析构前只置 VACANT 并扣减计数；析构 panic 后局部记录随展开丢弃，已退出槽仍带原世代。随后再次 `reset`/`drain` 时，空槽被视作“已推进”而保留原世代，首次重建会重发旧键。
- 与 #171 的小上限场景不同，这里默认世代上限、单槽、可捕获析构 panic 即可复现。
- 目标与改法采纳：在 `drop_live` 中，活跃槽析构前先写入 `next_gen(gen, gen_max) | VACANT_BIT`；正常路径仍用预计算记录。
- 待实现（lane slab_gen 续作）。

## 完成情况（2026-12-14）

- 实现：`drop_live` 在调用每个活跃值的析构前写入 `next_gen(gen, gen_max) | VACANT_BIT`，并保留“先扣 live_cnt”的顺序；正常 `reset` 仍使用预计算的按索引记录。析构 panic 后再次清表，已退出槽沿用已推进的世代，不会重发旧键。
- 验证：新增 reset/drain 两条 panic 回归，以及“第二个活跃槽触发 panic、其后未处理槽仍可访问”的用例；hio_slab 271 项测试通过。
- 提交：b1f8f25。

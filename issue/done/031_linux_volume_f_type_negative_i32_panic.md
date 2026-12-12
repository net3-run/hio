# 031: `hio_linux_sys` 32 位 glibc 上 `statfs.f_type` 走非负计数器转换导致 panic，F2FS/EXT4 魔数符号扩展失配

优先级: P1
批次: R3
前置依赖: 无

## 结论（HEAD `e265829` 复核）

有效。`kernel/linux_sys/src/volume.rs:48-76` 的 `IntoU64` 同时服务
`statfs` 的计数器字段与文件系统魔数，`i32` / `i64` 实现用
`u64::try_from(self).expect("statfs counters are non-negative")`。
`volume_info_of`（`volume.rs:117-125`）把 `st.f_type` 也交给该转换。

32 位 glibc 上 `libc::__fsword_t = i32`
（`libc-0.2.191/src/unix/linux_like/linux/gnu/b32/mod.rs:15`），
`statfs::f_type` 因而是 `i32`；而常见魔数最高位为 1，作为 `i32` 是负数：

- `BTRFS_SUPER_MAGIC = 0x9123_683E`
- `F2FS_SUPER_MAGIC = 0xF2F5_2010`
- `CIFS_MAGIC_NUMBER = 0xFF53_4D42`
- `SMB2_MAGIC_NUMBER = 0xFE53_4D42`
- `BPF_FS_MAGIC = 0xCAFE_4A11`

libc 在 32 位把 `F2FS_SUPER_MAGIC` 定义为
`c_long = u32_cast_long(0xf2f52010)`（`linux_like/mod.rs:1543`），即
负值；`volume.rs:121-125` 的 `F2FS_SUPER_MAGIC as u64` 会符号扩展为
`0xFFFF_FFFF_F2F5_2010`，而修复后的零扩展魔数是
`0x0000_0000_F2F5_2010`，永远不相等。`EXT4_SUPER_MAGIC` 与
`MSDOS_SUPER_MAGIC` 虽为正数，也应按同一规则处理，避免依赖 ABI。

## 影响

- 32 位 Linux（`i686`、`armv7` 等 glibc 目标）只要挂载了 `btrfs`、
  `f2fs`、`cifs`、`smb2`、`bpffs` 等任一 bit 31 置位的文件系统，
  `volume_info_of` 即 panic；`mount_list`、`mount_watch_next` 与批量
  目录扫描都会走到这里。
- 32 位 Linux 上 F2FS 大小写折叠探测因符号扩展失配恒为 `false`。
- 64 位 glibc 与 musl 下魔数为非负，问题不显现，因此普通测试矩阵
  容易漏掉。

## 修复方案

把"魔法位模式"与"非负计数器"两种转换分开：

1. 在 `volume.rs` 新增 `MagicU64` trait：
   - `u32` -> `u64::from(self)`
   - `u64` -> `self`
   - `i32` -> `u64::from(self as u32)`（同宽零扩展，保留位模式）
   - `i64` -> `self as u64`
   同时覆盖 glibc 的 `c_long`（i32/i64）与 musl 的 `c_uint`（u32）。
2. `let magic = st.f_type.magic_u64();`，不再经过
   `IntoU64::try_from().expect()`。
3. `MSDOS_SUPER_MAGIC`、`EXT4_SUPER_MAGIC`、`F2FS_SUPER_MAGIC` 改用
   `.magic_u64()`，删除 `as u64`。
4. 把 ext4/f2fs 判定抽成 `fn casefold_magic(magic: u64) -> bool`，供
   `volume_info_of` 与单测共用。
5. 新增 `kernel/linux_sys/tests/unit/volume.rs`（由 `src/volume.rs` 以
   `#[cfg(test)] #[path = "../tests/unit/volume.rs"] mod test;` 引入），
   覆盖：
   - `0xF2F5_2010_u32 as i32`、`0xFF53_4D42_u32 as i32`、
     `0x9123_683E_u32 as i32` 的 `magic_u64()` 等于对应 `u32` 零扩展值；
   - `casefold_magic(0xF2F5_2010)` 为真、普通魔数为假；
   - `F2FS_SUPER_MAGIC.magic_u64()` 等于 `0xF2F5_2010`（32 位下直接
     覆盖符号扩展回归）。

不改变公开 API，不改 `IntoU64` 对计数器字段的语义。

## 验收标准

1. `cargo fmt -p hio_linux_sys` 通过。
2. `cargo check -p hio_linux_sys --target x86_64-unknown-linux-gnu
   --all-features --tests` 与 `--target i686-unknown-linux-gnu
   --all-features --tests` 均通过；后者同时验证 32 位 `f_type` 的
   类型分支能被编译。
3. 两个目标的 `cargo clippy` 无警告。
4. 说明测试限制：本机为 macOS，Linux 单测只能交叉编译，需在 Linux
   CI 实际运行；32 位 glibc 的 panic 与 F2FS 匹配以类型证据与单测
   断言共同确认。

## 修复记录

- `kernel/linux_sys/src/volume.rs` 新增 `MagicU64`（`u32`/`u64`/`i32`/`i64`），
  `i32` 以 `u64::from(self as u32)` 同宽零扩展保留位模式；`statfs.f_type`
  与 `MSDOS_SUPER_MAGIC`/`EXT4_SUPER_MAGIC`/`F2FS_SUPER_MAGIC` 统一走该
  trait，不再经过非负计数器转换；ext4/f2fs 判定抽出 `casefold_magic`。
- 新增 `kernel/linux_sys/tests/unit/volume.rs`，由 `src/volume.rs` 的
  `#[cfg(test)] #[path = "../tests/unit/volume.rs"] mod test;` 引入，覆盖
  负 `i32` 魔数零扩展、`casefold_magic` 判定与 `F2FS_SUPER_MAGIC` 常量。
- 验证：`cargo check` 与 `cargo clippy` 的 x86_64 Linux
  `--all-features --tests` 与 i686 Linux `--all-features --tests` 均通过；
  同时修正了 32 位下 `stat.st_ino` / `st_mtime_nsec` 宽度不一致的既有
  编译错误（`hio_posix::fs::widen` 改为公开并供批量扫描使用）。本机为
  macOS，Linux 单测只能交叉编译，实际运行需依赖 Linux CI。

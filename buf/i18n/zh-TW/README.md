[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio 執行時的緩衝區基礎層，為單核事件循環提供對齊儲存、緊湊視圖、非原子本機屬主、頁對齊頁塊池，以及免裝箱的讀寫組合器。

完成型讀寫調用核心持有緩衝區期間，使用者態不能留下獨佔指標，回傳後緩衝區還要原樣交回。`hio_buf` 把這些約束固化成型別：位址在生命週期內穩定，所有權整體交出再重建，失敗或取消都不洩漏分配。

## 核心特點

- 交接不留別名：令牌持有整塊屬主，核心使用期間沒有懸空參照。
- 位址穩定：內聯負載在交給核心前提升到共享塊，移走令牌不會讓指標失效。
- 緊湊視圖：偏移用 `u32` 保存，重複切分不再分配。
- 非原子計數：單核內用普通整數維護屬主數，省掉原子指令。
- 池化零複製：凍結只移交所有權，區塊在最後一個視圖釋放時歸還。
- 閒置回收：按活躍高水位決定解除映射還是就地丟棄常駐頁。
- 失敗不丟緩衝區：組合器把錯誤與緩衝區一起交回。
- 可選 `bytes`：提供 `Bytes` 與 `BytesMut` 的包裝。

## 檔案配置

- `src/lib.rs`：模組匯出，全部公開型別從 crate 根匯入。
- `src/error.rs`：`BufError` 與到 `io::Error` 的轉換。
- `src/sys.rs`：私有系統調用，大頁提示、頁塊映射與釋放、常駐頁丟棄。
- `src/raw.rs`：`IoPair`，以及可選 `bytes` 依賴下的 `ByteBuf` 與 `ByteBufMut`。
- `src/aligned.rs`：`ALIGN_4K` 與 `AlignedBuf`。
- `src/slice.rs`：`Slice` 與讀寫兩側的切分擴充特徵 `IoBufExt`、`IoBufMutExt`。
- `src/local.rs`：`LocalBuf`、`LocalBufMut` 與令牌 `LocalRaw`、`LocalMutRaw`。
- `src/pool.rs`：`BufPool`、`PoolCfg`、`PooledBuf`、`PooledRaw`、`SizeClass` 與 `CLASS_CNT`。
- `src/comb.rs`：四個組合器特徵，以及 `copy_managed` 與 `copy_managed_pooled`。
- `examples/buf_basic.rs`：完整可執行示範。

## 使用與介面

```rust
//! Walks the core of `hio_buf`: aligned storage and compact views, non-atomic
//! local owners, a page-aligned arena pool, and the rental stream combinators,
//! all driven by a tiny single-file executor over fragmented mock transports.

use std::{
  future::Future,
  io::{self, Error, ErrorKind},
  pin::pin,
  ptr::copy_nonoverlapping,
  slice::from_raw_parts,
  task::{Context, Poll, Waker},
};

use hio_buf::{
  ALIGN_4K, AlignedBuf, BufPool, IoBufExt, IoBufMutExt, IoPair, LocalBuf, LocalBufMut, PoolCfg,
  PooledBuf, ReadRentExt, SizeClass, WriteRentExt, copy_managed_pooled,
};
use hio_trait::{
  AsyncReadManaged, AsyncReadRent, AsyncWriteRent, BufResult, IoBuf, IoBufMut, IoSliceRaw,
  IoVecBuf, IoVecBufMut, SetLen,
};

/// Drives `fut` to completion on the current thread.
///
/// Every mock transport below finishes without waiting for a wake-up, so one
/// busy loop is enough.
fn block_on<F: Future>(fut: F) -> F::Output {
  let mut fut = pin!(fut);
  let mut cx = Context::from_waker(Waker::noop());
  loop {
    if let Poll::Ready(out) = fut.as_mut().poll(&mut cx) {
      return out;
    }
  }
}

/// Fragmented source: one `read` hands out at most `frag` bytes.
struct FragRead {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragRead {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadRent for FragRead {
  async fn read<B: IoBufMut>(&mut self, mut buf: B) -> BufResult<usize, B> {
    let take = (self.payload.len() - self.pos)
      .min(self.frag)
      .min(buf.buf_cap());
    let head = buf.as_uninit().as_mut_ptr().cast::<u8>();
    // SAFETY: `take` readable bytes start at `pos` inside the payload, and the
    // destination holds `buf_cap()` writable bytes.
    unsafe { copy_nonoverlapping(self.payload[self.pos..].as_ptr(), head, take) };
    // SAFETY: the copy above initialized exactly the first `take` bytes.
    unsafe { SetLen::set_len(&mut buf, take) };
    self.pos += take;
    (Ok(take), buf)
  }

  async fn read_vec<B: IoVecBufMut>(&mut self, buf: B) -> BufResult<usize, B> {
    (
      Err(Error::new(ErrorKind::Unsupported, "read_vec unused")),
      buf,
    )
  }
}

/// Fragmented sink: one `write` accepts at most `frag` bytes.
struct FragSink {
  out: Vec<u8>,
  frag: usize,
}

impl FragSink {
  fn new(frag: usize) -> Self {
    Self {
      out: Vec::new(),
      frag,
    }
  }
}

impl AsyncWriteRent for FragSink {
  async fn write<B: IoBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let take = buf.buf_len().min(self.frag);
    self.out.extend_from_slice(&buf.as_init()[..take]);
    (Ok(take), buf)
  }

  async fn write_vec<B: IoVecBuf>(&mut self, buf: B) -> BufResult<usize, B> {
    let mut table = [IoSliceRaw::EMPTY; 2];
    let (raw, cnt) = buf.into_raw_vec(&mut table);
    let mut left = self.frag;
    let mut done = 0;
    for entry in &table[..cnt] {
      if left == 0 {
        break;
      }
      let take = entry.len.min(left);
      if take == 0 {
        continue;
      }
      // SAFETY: the split wrote one live entry per owned buffer, and `take`
      // stays inside that readable span.
      let part = unsafe { from_raw_parts(entry.ptr, take) };
      self.out.extend_from_slice(part);
      done += take;
      left -= take;
    }
    // SAFETY: `raw` is the one un-restored token of this call.
    (Ok(done), unsafe { B::from_raw(raw) })
  }

  async fn flush(&mut self) -> io::Result<()> {
    Ok(())
  }

  async fn shutdown(&mut self) -> io::Result<()> {
    Ok(())
  }
}

/// Managed source: `fill_buf` lends a window of at most `frag` bytes.
struct FragReader {
  payload: &'static [u8],
  pos: usize,
  frag: usize,
}

impl FragReader {
  fn new(payload: &'static [u8], frag: usize) -> Self {
    Self {
      payload,
      pos: 0,
      frag,
    }
  }
}

impl AsyncReadManaged for FragReader {
  async fn fill_buf(&mut self) -> io::Result<&[u8]> {
    let end = (self.pos + self.frag).min(self.payload.len());
    Ok(&self.payload[self.pos..end])
  }

  fn consume(&mut self, amt: usize) {
    self.pos += amt;
  }
}

fn main() {
  // Aligned storage and compact views. `slice_mut` opens a writable window,
  // `read_exact` fills it, `into_inner` returns the owner, and `slice` then
  // reads the initialized prefix without a second allocation.
  let aligned = AlignedBuf::with_cap(ALIGN_4K);
  assert_eq!(aligned.as_ptr() as usize % ALIGN_4K, 0);
  let mut stream = FragRead::new(b"aligned slice demo", 4);
  let win = aligned.slice_mut(0..8);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let aligned = win.into_inner();
  assert_eq!(aligned.as_slice(), b"aligned ");

  // Two owned buffers become one scatter/gather vector for a single call.
  let head = aligned.slice(..7);
  let tail = LocalBuf::from_static(b" demo");
  let pair = IoPair::new(head, tail);
  let mut sink = FragSink::new(4);
  let (res, pair) = block_on(sink.write_vec_all(pair));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), b"aligned demo");
  let (head, tail) = pair.into_inner();
  assert_eq!(head.as_init(), b"aligned");
  assert_eq!(tail.as_slice(), b" demo");

  // Local owners. A frozen prefix and the frozen tail share one allocation,
  // slicing costs no copy, and the block is recovered once it is the sole
  // owner.
  let mut local = LocalBufMut::with_cap(64);
  local.put_slice(b"hello world");
  let head = local.split_to_frozen(5);
  let tail = local.freeze();
  assert_eq!(head.as_slice(), b"hello");
  assert_eq!(LocalBuf::slice(&tail, 1..).as_slice(), b"world");

  let mut seed = LocalBufMut::with_cap(64);
  seed.put_slice(b"reuse me: this payload outlives the inline slot");
  let frozen = seed.freeze();
  let view = LocalBuf::slice(&frozen, ..4);
  let frozen = frozen.try_into_mut().unwrap_err();
  drop(view);
  let mut again = frozen.try_into_mut().unwrap();
  again.clear();
  again.put_slice(b"rewritten");
  assert_eq!(again.as_slice(), b"rewritten");

  // Arena pool. One block of the smallest fitting class is filled by a
  // fragmented read and frozen without copying; the block returns when the
  // frozen view drops, and the idle arena is unmapped on the next trim.
  let pool = BufPool::with_cfg(PoolCfg::new().with_idle_tick_min(1));
  let block: PooledBuf = pool.alloc_for(2048).expect("a 2 KB block fits");
  assert_eq!(block.class(), SizeClass::K2);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  let mut stream = FragRead::new(b"pooled block", 3);
  let win = block.slice_mut(0..12);
  let (res, win) = block_on(stream.read_exact(win));
  res.unwrap();
  let block = win.into_inner();
  let frozen = block.freeze();
  assert_eq!(frozen.as_slice(), b"pooled block");
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 1);
  drop(frozen);
  assert_eq!(pool.live_block_cnt(SizeClass::K2), 0);
  let reclaimed = pool.trim_idle_rss(1);
  assert_eq!(reclaimed, 1);
  assert_eq!(pool.live_arena_cnt(SizeClass::K2), 0);
  println!("pool reclaimed {reclaimed} idle arena");

  // Rental combinators. `read_exact` fills a fragmented source, `write_all`
  // drains a fragmented sink, and `copy_managed_pooled` moves a managed
  // reader's windows through one pooled block.
  let payload = b"fragmented rental transport";
  let mut src = FragRead::new(payload, 3);
  let (res, out) = block_on(src.read_exact(LocalBufMut::with_cap(payload.len())));
  res.unwrap();
  assert_eq!(out.as_slice(), payload);

  let mut sink = FragSink::new(4);
  let (res, back) = block_on(sink.write_all(out.freeze()));
  res.unwrap();
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(back.as_slice(), payload);

  let mut reader = FragReader::new(payload, 5);
  let mut sink = FragSink::new(4);
  let pool = BufPool::new();
  let total = block_on(copy_managed_pooled(&mut reader, &mut sink, &pool)).unwrap();
  assert_eq!(total, payload.len() as u64);
  assert_eq!(sink.out.as_slice(), payload);
  assert_eq!(pool.live_block_cnt(SizeClass::K1), 0);
  println!("copied {total} byte through a pooled block");
}
```

完整可執行示範見 [examples/buf_basic.rs](../../examples/buf_basic.rs)。

## 介面

### 對齊儲存

`AlignedBuf` 的起始位址按 `ALIGN_4K`（4096 位元組）對齊，結構體佔 24 位元組，供直接讀寫使用；它獨佔整塊分配，可以跨執行緒移動，但不會共享可寫位元組。

- `try_with_cap` / `with_cap`：分配 `cap` 位元組，可見長度為零；配置無法表示時前者回傳 `BufError::CapOverflow`，後者直接恐慌。
- `with_zeroed`：分配 `cap` 位元組並零初始化，可見長度等於容量。
- `from_slice`：分配並複製 `src`，可見長度等於切片長度。
- `cap` / `len` / `is_empty`：容量、可見長度與判空。
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`：首位元組位址與可見前綴。
- `clear` / `truncate` / `set_len`：隱藏全部位元組、截斷、調整可見長度；`set_len` 為 `unsafe`，超出容量時截到容量。
- `hint_hugepage`：請求核心以大頁支撐該分配，`false` 表示不支援、被拒絕或沒有位元組可提示。

空值使用位址為 `ALIGN_4K` 的懸空指標，零長度切片仍然合法；`Deref`、`AsRef` 與 `AsMut` 都指向可見前綴。`IoBuf` 令牌是位址、容量與長度，`IoBufMut` 另把整段容量交給核心。

### 緊湊視圖

`Slice<B>` 在底層緩衝區之上保存 `start..end`，兩個偏移壓成 `u32`，`Slice<Vec<u8>>` 恰好 32 位元組，再次切分不分配。

- `Slice::new` / `new_mut`：分別按已初始化前綴與可寫容量檢查範圍；越界回傳 `BufError::SliceOutOfBound`，末端偏移放不進 `u32` 時回傳 `CapOverflow`。
- `into_inner` / `as_inner` / `as_inner_mut`：取回或借用屬主，後兩者會跳出視圖。
- `start` / `end` / `range`：視圖在底層緩衝區中的絕對偏移。
- `sub_slice` / `sub_slice_mut` / `flatten`：繼續切分，或把兩層視圖合併成一層。
- `IoBufExt::try_slice` / `slice`：為每個唯讀緩衝區切出視圖，`slice` 越界時恐慌。
- `IoBufMutExt::try_slice_mut` / `slice_mut`：為每個可寫緩衝區切出可寫視圖。

`Slice` 實作 `IoBuf`、`IoBufMut` 與 `SetLen`：拆解時把底層位址前移到可見起點，令牌持有整塊分配，還原時按令牌重建同一視圖。

### 雙段向量

`IoPair<A, B>` 是兩個緩衝區的二元組，欄位公開，一次調用即可提交兩段。

- `new` / `into_inner`：包裝與取回兩個屬主。
- `IoVecBuf`：`vec_len` 恆為 2，`total_len` 為兩個已初始化長度之和，`into_raw_vec` 至多寫兩個表項。
- `IoVecBufMut`：`total_cap` 為兩個容量之和，`into_raw_mut_vec` 至多寫兩個可寫表項，`set_vec_len` 先填滿第一段再分配第二段。

拆解第一個緩衝區後先由守衛持有令牌，第二個拆解恐慌時守衛把第一個還原，既不洩漏也不重複釋放。

### 本機屬主

`LocalBuf` 與 `LocalBufMut` 只屬於一個核，參照計數放在 `Cell<u32>` 中，型別標記為既不 `Send` 也不 `Sync`。

`LocalBuf` 有三種儲存方式：不超過 23 位元組（`INLINE_CAP`）的負載放在值內；靜態負載借用 `&'static [u8]`；更大的負載放入共享塊。共享塊有兩種頭：普通塊把 16 位元組 `RcShared` 與負載放在同一分配裡，分離頭 `DetachedShared` 單獨分配，指向一塊精確大小的裸塊。只有 `LocalBuf` 實作 `Clone`：內聯負載逐位元組複製，靜態負載共享，共享塊加一。

- `new` / `from_static`：空值不分配，靜態負載不複製。
- `copy_from_slice`：把負載複製進內嵌值或普通共享塊。
- `from_vec`：不超過 `INLINE_CAP` 的負載複製內嵌；更大的負載直接接管 `Vec` 的堆分配，不複製也不重新分配；空向量按普通複製處理並自行釋放。
- `len` / `is_empty` / `as_slice`：可見位元組。
- `slice`：內聯負載複製成新的內聯值；靜態與共享塊零複製共享，共享塊先加一再前移指標。
- `split_to` / `split_off`：在指定位置把可見位元組一分為二，共享塊只加參照並移動指標，內聯負載就地複製。
- `try_into_mut`：僅當負載是普通共享塊或分離頭塊且 `ref_cnt == 1` 時成功；內嵌、靜態、仍有其他屬主，以及池化塊都原樣回傳。分離頭塊會同時脫離頭部，按原始基址與容量恢復為無頭可寫緩衝。成功時 `len > 0` 從 `ptr` 到塊尾都可寫，`len == 0` 直接回收前綴。

`LocalBuf` 的 `IoBuf::into_raw` 把非空內聯負載先提升到共享塊，移走令牌不會讓交給核心的位址失效；空內聯回傳長度為零的懸空位址。令牌 `LocalRaw` 完整持有原值，`from_raw` 直接取回。

`LocalBufMut` 沒有內嵌路徑，也不實作 `Clone`：`with_cap` 在 `cap > 0` 時直接分配恰好 `cap` 位元組的無頭裸塊，不加任何頭部，所以 4 KiB 請求正好命中分配器的 4 KiB 尺寸類；`cap == 0` 與 `new` 一樣不分配。獨享析構直接釋放裸塊。

- `len` / `cap` / `is_empty` / `remaining_mut`：可見長度、容量、判空與剩餘可寫。
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`：可見位元組的讀寫與長度調整，`set_len` 為 `unsafe`。
- `clear`：隱藏全部位元組，並在它是唯一屬主時把塊首空出的前綴算回容量；分離頭塊同時脫離頭部，恢復為無頭狀態。
- `reserve`：剩餘容量足夠時不分配；是唯一屬主且整塊夠用時把前綴搬回塊首並回收前綴；否則分配新的裸塊，容量取 `len + additional`、`GROW_MIN`（64）與舊容量兩倍三者的最大值，再複製前綴。
- `put_slice` / `put_u8`：先確保空間再追加。
- `split_to_frozen` / `freeze`：把前 `at` 位元組或整段凍結成唯讀 `LocalBuf`，與可變值共用同一塊且範圍不重疊；無頭塊首次共享時補上分離頭，`freeze` 對不超過 `INLINE_CAP` 的負載改為複製內嵌並釋放裸塊。

`LocalMutRaw` 是交給核心的令牌；`LocalBufMut` 的 `into_raw` 交出其可見前綴，`into_raw_mut` 交出整段容量。

### 頁塊池

`SizeClass` 是五檔區塊大小，`CLASS_CNT` 為 5。

- `K1` / `K2` / `K4` / `K16` / `K64`：`block_size` 分別為 1、2、4、16 與 64 KB。
- `block_per_arena`：前三檔每頁塊區 64 塊，`K16` 為 32 塊，`K64` 為 16 塊。
- `arena_byte_len`：區塊大小乘區塊數，總是 4KB 的整數倍。
- `for_size`：能容納該尺寸的最小檔位，零或超過 64 KB 回傳 `None`。

`PoolCfg` 描述回收策略，`new` 預設不保留頁塊區，連續兩個閒置節拍後才回收。

- `with_min_keep_arena` / `min_keep_arena`：每檔閒置時至少保留的頁塊區數量。
- `with_idle_tick_min` / `idle_tick_min`：連續閒置多少節拍後才允許回收。

`BufPool` 在單核內持有五檔頁塊區，每個頁塊區直接從核心映射，塊狀態壓進 `u64` 位圖：前 64 個頁塊區的可用位內嵌在桶上，更多的放進補充位圖。分配與歸還是內嵌熱路徑；歸還時只有頁塊區從全滿變為有空塊才寫可用位，其餘情況不碰位圖。桶狀態放在 `UnsafeCell` 中，每次操作只在同一呼叫內取一次獨佔借用並立即結束，既不會產生借用衝突，也不付 `RefCell` 的執行時檢查；`handle_cnt` 置於結構體首欄位，與 `Rc` 計數及首個桶的熱欄位共享首快取行，歸還路徑先讀它，再決定是否觸碰閒置狀態。

- `new` / `with_cfg` / `cfg`：建立池並讀取或設定策略。
- `alloc` / `alloc_for`：借出指定檔位或最小可容納尺寸的區塊，後者對零與超大尺寸回傳 `None`。
- `trim_idle_rss`：接收單調奈秒讀數，按整數指數加權移動平均估計高水位，解除閒置頁塊區映射或就地丟棄常駐頁，回傳回收數量。
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`：活躍區塊、映射頁塊區與映射位元組數。
- 複製只增加句柄計數；最後一個句柄釋放時，完全閒置的頁塊區立即解除映射，忙碌的頁塊區在最後一塊歸還時自行釋放。
- 實作 `ReclaimHook`，`on_reclaim` 轉發到 `trim_idle_rss`。

`PooledBuf` 是借出的可寫區塊，析構、凍結或令牌釋放都會把區塊還回頁塊區。

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`：可見長度、區塊大小、檔位與長度調整。
- `as_slice` / `as_mut_slice` / `set_len`：可見位元組與 `unsafe` 長度調整。
- `freeze`：把可見位元組凍結成 `LocalBuf`，頭部換成帶自訂釋放回呼的區塊頭；即使池句柄全部釋放，最後一個視圖析構時仍把區塊還回正確的頁塊區，空值直接歸還。
- 實作 `IoBuf`、`IoBufMut` 與 `SetLen`；令牌 `PooledRaw` 持有整塊。

### 組合器

`ReadRentExt`、`WriteRentExt`、`ReadAtRentExt` 與 `WriteAtRentExt` 為所有對應流自動實作，回傳原生 `impl Future`，不裝箱。

- `read_exact`：把 `0..buf_cap()` 填滿；首趟直接把緩衝區交給流、不套 `Slice`，填滿即回傳，只有部分讀或 `Interrupted` 才進入續傳迴圈；容量為零直接成功，超過 `u32::MAX` 在遞交前拒絕；源提前結束報 `UnexpectedEof`，流把緩衝區改小報 `InvalidData`。
- `write_all`：寫出整個已初始化前綴；首趟同樣直接遞交緩衝區，一次寫完即回傳；接收方一個位元組都不接受報 `WriteZero`。
- `write_vec_all`：按 `total_len` 寫完整個向量，部分寫入後由內部游標隱藏已接受位元組，下一輪從正確位置繼續。
- `read_exact_at`：以 `&self` 從 `off` 起連續定位讀取，偏移隨進度前移；偏移相加超出 `u64` 報 `BufError::OffsetOverflow`。
- `write_all_at`：以 `&mut self` 獨佔定位寫入，避免同一句柄上的寫入交錯。

各方法出錯時緩衝區隨錯誤一起回傳。

### 託管複製

`copy_managed` 與 `copy_managed_pooled` 把託管讀取器每次借出的視窗寫進寫出端，視窗先複製進暫存，再 `consume` 退役，然後才递交寫出，因此寫出不借用讀取器的環形緩衝。

- `copy_managed`：首輪分配固定 64 KB 的無頭 `LocalBufMut` 暫存，此後每輪 `clear` 後 `put_slice`。
- `copy_managed_pooled`：首輪按視窗尺寸從池中取最小可容納的區塊，視窗變大時最多升到 `K64`，超出所有檔位報 `InvalidInput`；暫存區塊來自池，失敗或取消時直接歸還。
- 兩者都回傳寫出端接受的位元組總數，計數超出 `u64` 報 `InvalidData`。

兩者的區別只在暫存來源：前者自建堆塊，後者重用池塊。

### 可選位元組句柄

啟用可選 `bytes` 依賴時，`ByteBuf` 包裝不可變的 `Bytes`，`ByteBufMut` 包裝 `BytesMut`，兩者都是 `#[repr(transparent)]`。

- `ByteBuf`：`new`、`into_inner`、`as_inner`，並與 `Bytes` 雙向轉換；實作 `IoBuf`，令牌就是 `Bytes`。
- `ByteBufMut`：`new`、`with_cap`、`into_inner`、`as_inner`、`as_inner_mut`、`freeze`；實作 `IoBuf`、`IoBufMut` 與 `SetLen`，可寫位址覆蓋整段容量。

### 錯誤

`BufError` 有 `CapOverflow { cap }`、`SliceOutOfBound { start, end, limit }` 與 `OffsetOverflow { off, delta }` 三個變體，轉換為 `io::Error` 時統一映射到 `InvalidInput`。

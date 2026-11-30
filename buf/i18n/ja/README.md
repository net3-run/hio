[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_buf

hio ランタイムのバッファ基盤レイヤー。シングルクォア・イベントループ向けに、アラインストレージ、コンパクトビュー、非アトミックなローカルオーナー、ページアライメントページブロックプール、およびボックス化しない読み書きコンビナを提供する。

完了型読み書き呼び出しでは、カーネルがバッファを保持している間、ユーザー空間で独占ポインタを残せない。返却後にはバッファをそのまま返還しなければならない。`hio_buf` はこれらの制約を型に固める：アドレスはライフサイクル内で安定し、所有権は一度全体で渡して再構築し、失敗やキャンセルでもアロケーションをリークしない。

## コア機能

- 引き継ぎに別名を残さない：トークンはブロック全体の所有権を保持し、カーネル使用期間にダングリング参照は生じない。
- アドレス安定：インラインペイロードはカーネルに渡す前に共有ブロックへ昇格し、トークンを移してもポインタが無効化されない。
- コンパクトビュー：オフセットを `u32` で保存し、繰り返し分割でもアロケーションしない。
- 非アトミックカウント：シングルクォア内で通常整数により所有権数を管理し、アトミック命令を省く。
- プール化ゼロコピー：フリーズは所有権の移動のみを行い、ブロックは最後のビューが解放された際に返還される。
- アイドルリカリー：アクティブ高水位に基づき、マッピング解除かリジーデントページのその場破棄かを決定。
- 失敗でバッファを失わない：コンビナがエラーとバッファを同時に返す。
- オプションの `bytes`：`Bytes` と `BytesMut` のラッパーを提供。

## ファイルレイアウト

- `src/lib.rs`：モジュールエクスポート。公開型はすべてクレートルートからインポート。
- `src/error.rs`：`BufError` と `io::Error` への変換。
- `src/sys.rs`：非公開システムコール。ラージページヒント、ページブロックのマッピングと解放、リジーデントページ破棄。
- `src/raw.rs`：`IoPair`、およびオプション `bytes` 依存下の `ByteBuf` と `ByteBufMut`。
- `src/aligned.rs`：`ALIGN_4K` と `AlignedBuf`。
- `src/slice.rs`：`Slice` と読み書き両面の分割拡張トレイト `IoBufExt`、`IoBufMutExt`。
- `src/local.rs`：`LocalBuf`、`LocalBufMut` とトークン `LocalRaw`、`LocalMutRaw`。
- `src/pool.rs`：`BufPool`、`PoolCfg`、`PooledBuf`、`PooledRaw`、`SizeClass` と `CLASS_CNT`。
- `src/comb.rs`：4つのコンビナトレイト、および `copy_managed` と `copy_managed_pooled`。
- `examples/buf_basic.rs`：完全に実行可能なデモ。

## 使用とインターフェース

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

完全に実行可能なデモは [examples/buf_basic.rs](../../examples/buf_basic.rs) を参照。

## インターフェース

### アラインストレージ

`AlignedBuf` の先頭アドレスは `ALIGN_4K`（4096 バイト）にアライメントされ、構造体は 24 バイトを占有し、直接の読み書きに使用可能。ブロック全体のアロケーションを排他的に保持し、スレッド間で移動可能だが、書き込み可能バイトを共有しない。

- `try_with_cap` / `with_cap`：`cap` バイトをアロケートし、可視長はゼロ。レイアウトで表現できない場合、前者は `BufError::CapOverflow` を返し、後者はパニック。
- `with_zeroed`：`cap` バイトをアロケートしてゼロ初期化し、可視長はキャパシティに等しい。
- `from_slice`：`src` をアロケートしてコピーし、可視長はスライスの長さに等しい。
- `cap` / `len` / `is_empty`：キャパシティ、可視長、空判定。
- `as_ptr` / `as_mut_ptr` / `as_slice` / `as_mut_slice`：先頭バイトアドレスと可視プレフィックス。
- `clear` / `truncate` / `set_len`：全バイトを非可視化、切り詰め、可視長の調整。`set_len` は `unsafe` で、キャパシティ超過時はキャパシティまで切り詰める。
- `hint_hugepage`：カーネルにこのアロケーションをラージページでサポートするよう要求。`false` は非対応、拒否、またはヒント対象バイトなし。

空値は `ALIGN_4K` アドレスのダンギングポインタを使用し、長ゼロスライスは依然として合法。`Deref`、`AsRef`、`AsMut` はすべて可視プレフィックスを指す。`IoBuf` トークンはアドレス・キャパシティ・長さ、`IoBufMut` はさらに全キャパシティをカーネルに渡す。

### コンパクトビュー

`Slice<B>` は基盤バッファ上に `start..end` を保存し、2つのオフセットを `u32` に圧縮。`Slice<Vec<u8>>` はちょうど 32 バイトで、再分割時もアロケーションしない。

- `Slice::new` / `new_mut`：それぞれ初期化済みプレフィックスと書き込み可能キャパシティで範囲を検証。範囲外は `BufError::SliceOutOfBound`、末尾オフセットが `u32` に収まらない場合は `CapOverflow`。
- `into_inner` / `as_inner` / `as_inner_mut`：オーナーの取得または借用。後者はビューから抜け出す。
- `start` / `end` / `range`：基盤バッファ内での絶対オフセット。
- `sub_slice` / `sub_slice_mut` / `flatten`：分割の継続、または2層ビューの1層への結合。
- `IoBufExt::try_slice` / `slice`：各読み出し専用バッファからビューを切り出す。`slice` は範囲外でパニック。
- `IoBufMutExt::try_slice_mut` / `slice_mut`：各書き込み可能バッファから書き込み可能ビューを切り出す。

`Slice` は `IoBuf`、`IoBufMut`、`SetLen` を実装：デコンポジション時に基盤アドレスを可視起点へ前方移動し、トークンはブロック全体を保持、復元時にトークンで同一ビューを再構築。

### 2段ベクトル

`IoPair<A, B>` は2つのバッファのペアで、フィールドは公開されており、1回の呼び出しで2段を提出可能。

- `new` / `into_inner`：2つのオーナーのラップと取得。
- `IoVecBuf`：`vec_len` は常に 2、`total_len` は2つの初期化長の和、`into_raw_vec` は最大2エントリを記述。
- `IoVecBufMut`：`total_cap` は2つのキャパシティの和、`into_raw_mut_vec` は最大2つの書き込み可能エントリを記述、`set_vec_len` は先段を埋めた後に次段をアロケート。

最初のバッファをデコンポーズした後にガードがトークンを保持し、2番目のデコンポーズでパニック時はガードが1番目を復元し、リークも二重解放も起きない。

### ローカルオーナー

`LocalBuf` と `LocalBufMut` は1つのコアにのみ属し、参照カウントは `Cell<u32>` に保持、型は `Send` でも `Sync` でもない。

`LocalBuf` には3つの格納方式がある。23バイト以下（`INLINE_CAP`）のペイロードは値内にインライン格納され、静的ペイロードは `&'static [u8]` を借用し、それより大きいペイロードは共有ブロックに格納される。共有ブロックには2種類のヘッドがある。通常のブロックは16バイトの `RcShared` とペイロードを同一の割り当てに置き、分離ヘッドの `DetachedShared` は独立に割り当てられ、正確なサイズの生ブロックを指す。`Clone` を実装するのは `LocalBuf` のみで、インラインペイロードはバイト単位で複製され、静的ペイロードは共有され、共有ブロックは参照カウントが1増える。

- `new` / `from_static`：空値はアロケーションせず、静的ペイロードはコピーしない。
- `copy_from_slice`：ペイロードをインライン値または通常の共有ブロックにコピーする。
- `from_vec`：`INLINE_CAP` 以下のペイロードはインラインにコピーし、それより大きいペイロードは `Vec` のヒープ割り当てをそのまま引き継ぐ（コピーも再割り当てもしない）。空のベクトルは通常の複製として扱われ、自前で解放される。
- `len` / `is_empty` / `as_slice`：可視バイト。
- `slice`：インラインペイロードは新しいインライン値へコピー。静的・共有ブロックはゼロコピーで共有、共有ブロックは先にインクリメントしてポインタを前方移動。
- `split_to` / `split_off`：指定位置で可視バイトを2分割。共有ブロックは参照のみインクリメントしてポインタを移動、インラインペイロードはその場でコピー。
- `try_into_mut`：ペイロードが通常の共有ブロックまたは分離ヘッドブロックで、かつ `ref_cnt == 1` の場合のみ成功する。インライン、静的、他の所有者がまだ存在する場合、およびプール化ブロックはすべてそのまま返される。分離ヘッドブロックはヘッドとの分離も同時に実施され、元のベースアドレスと容量に基づいてヘッドなしの書き込み可能バッファに復元される。成功時、`len > 0` なら `ptr` からブロック末尾までが書き込み可能になり、`len == 0` ならプレフィックスを直接回収する。

`LocalBuf` の `IoBuf::into_raw` は非空インラインペイロードを先に共有ブロックへ昇格し、トークンを移してもカーネルに渡すアドレスが無効化されない。空インラインは長ゼロのダンギングアドレスを返す。トークン `LocalRaw` は元の値を完全に保持し、`from_raw` で直接取得。

`LocalBufMut` にはインライン経路がなく、`Clone` も実装していない。`with_cap` は `cap > 0` のとき正確に `cap` バイトのヘッドなし生ブロックを割り当て、いかなるヘッドも付加しないため、4 KiB の要求は割り当て側の 4 KiB サイズクラスにちょうどヒットする。`cap == 0` は `new` と同様に割り当てを行わない。排他所有時の破棄では生ブロックを直接解放する。

- `len` / `cap` / `is_empty` / `remaining_mut`：可視長、キャパシティ、空判定、残り書き込み可能。
- `as_slice` / `as_mut_slice` / `truncate` / `set_len`：可視バイトの読み書きと長調整。`set_len` は `unsafe`。
- `clear`：すべてのバイトを非表示にし、唯一の所有者である場合はブロック先頭で空いたプレフィックスを容量に戻す。分離ヘッドブロックはヘッドとの分離も同時に実施され、ヘッドなし状態に復元される。
- `reserve`：残容量が十分なら割り当てを行わない。唯一の所有者でありブロック全体が足りる場合はプレフィックスをブロック先頭へ戻して回収する。それ以外の場合は新しい生ブロックを割り当て、容量を `len + additional`、`GROW_MIN`（64）、旧容量の2倍の3者の最大値とし、プレフィックスを複製する。
- `put_slice` / `put_u8`：先に空間を確保してから追記。
- `split_to_frozen` / `freeze`：先頭の `at` バイトまたは全体をリードオンリの `LocalBuf` に凍結し、可変値と同一ブロックを共有するが範囲は重複しない。ヘッドなしブロックが初めて共有される際に分離ヘッドを補い、`freeze` では `INLINE_CAP` 以下のペイロードはインライン複製に切り替えて生ブロックを解放する。

`LocalMutRaw` はカーネルに渡すトークン。`LocalBufMut` の `into_raw` は可視プレフィックスを渡し、`into_raw_mut` は全キャパシティを渡す。

### ページブロックプール

`SizeClass` は5段階のブロックサイズ、`CLASS_CNT` は 5。

- `K1` / `K2` / `K4` / `K16` / `K64`：`block_size` はそれぞれ 1、2、4、16、64 KB。
- `block_per_arena`：上3段はページブロックエリアあたり 64 ブロック、`K16` は 32、`K64` は 16。
- `arena_byte_len`：ブロックサイズ×ブロック数。常に 4KB の整数倍。
- `for_size`：そのサイズを収める最小クラス。ゼロまたは 64 KB 超は `None` を返す。

`PoolCfg` はリカリー策略を記述。`new` はデフォルトでページブロックエリアを保持せず、連続2ティックのアイドル後にリカリー。

- `with_min_keep_arena` / `min_keep_arena`：各クラスでアイドル時に最低保持するページブロックエリア数。
- `with_idle_tick_min` / `idle_tick_min`：連続何ティックのアイドル後にリカリーを許可するか。

`BufPool` は単一コア内で5段階のページブロックエリアを保持し、各ページブロックエリアはカーネルから直接マップされ、ブロック状態は `u64` ビットマップに圧縮される。先頭64個のページブロックエリアの利用可能ビットはバケットにインラインで保持され、それ以上は補助ビットマップに格納される。割り当てと返却はインラインのホットパスであり、返却時はページブロックエリアがフル状態から空きがある状態に遷移した場合のみ利用可能ビットを書き込み、それ以外のケースではビットマップを操作しない。バケットの状態は `UnsafeCell` に保持され、各操作は同一呼び出し内で1回だけ排他的借用を取得して即座に終了するため、借用の衝突も発生せず `RefCell` のランタイムチェックのコストもかからない。`handle_cnt` は構造体の先頭フィールドに置かれ、`Rc` のカウントと先頭バケットのホットフィールドとで先頭キャッシュラインを共有し、返却パスではまずこれを読み、その後で空き状態の操作を行うかを判断する。

- `new` / `with_cfg` / `cfg`：プールの作成と策略の読み書き。
- `alloc` / `alloc_for`：指定クラスまたは最小収容サイズのブロックを借用。後者はゼロと超大サイズに `None` を返す。
- `trim_idle_rss`：単調ナノ秒読み込みを受け取り、整数指数加重移動平均で高水位を推定、アイドルページブロックエリアのマッピング解除またはリジーデントページのその場破棄を実行、回収数を返す。
- `live_block_cnt` / `live_arena_cnt` / `total_arena_cnt` / `mapped_byte_cnt`：アクティブブロック数、マッピング済みページブロックエリア数、マッピングバイト数。
- クローンはハンドルカウントのみインクリメント。最後のハンドル解放時に、完全アイドルのページブロックエリアは即座にマッピング解除、アクティブなページブロックエリアは最後のブロック返還時に自動解放。
- `ReclaimHook` を実装し、`on_reclaim` は `trim_idle_rss` にフォワード。

`PooledBuf` は借用中の書き込み可能ブロック。デストラクタ、フリーズ、トークン解放のいずれでもブロックをページブロックエリアに返還。

- `len` / `cap` / `class` / `is_empty` / `clear` / `truncate`：可視長、ブロックサイズ、クラス、長調整。
- `as_slice` / `as_mut_slice` / `set_len`：可視バイトと `unsafe` 長調整。
- `freeze`：可視バイトを `LocalBuf` にフリーズ。ヘッダをカスタム解放コールバック付きブロックヘッダへ置換。プールハンドルが全解放されても、最後のビュー破棄時に正しいページブロックエリアへ返還。空値は直接返還。
- `IoBuf`、`IoBufMut`、`SetLen` を実装。トークン `PooledRaw` はブロック全体を保持。

### コンビナ

`ReadRentExt`、`WriteRentExt`、`ReadAtRentExt`、`WriteAtRentExt` は対応する全ストリームに自動実装され、ネイティブ `impl Future` を返し、ボックス化しない。

- `read_exact`：`0..buf_cap()` を埋める。第1回はバッファを `Slice` で巻かずに直接ストリームに渡すので、埋まれば即座に返り、部分読み取りまたは `Interrupted` の場合にのみ継続ループに入る。容量が0ならそのまま成功し、`u32::MAX` を超える場合は渡し前に拒否する。ソースが途中で終了すれば `UnexpectedEof` を返し、ストリームがバッファを縮めれば `InvalidData` を返す。
- `write_all`：初期化済みのプレフィックス全体を書き出す。第1回も同様にバッファを直接渡し、一度で書き切れば即座に返る。受信側が1バイトも受け取らない場合は `WriteZero` を返す。
- `write_vec_all`：`total_len` でベクトル全体を書き出し、部分書き込み後は内部カーソルで受入済みバイトを隠蔽し、次のラウンドで正しい位置から継続。
- `read_exact_at`：`&self` で `off` から連続位置指定読み出し、オフセットは進捗に従い前方移動。オフセット加算が `u64` を超過すると `BufError::OffsetOverflow`。
- `write_all_at`：`&mut self` で排他的位置指定書き出し、同一ハンドル上の書き込み交差を回避。

各メソッドのエラー時、バッファはエラーと共に取り戻される。

### マネージドコピー

`copy_managed` と `copy_managed_pooled` はマネージドリーダーが毎回借用するウィンドウを書き出し端へ書き込む。ウィンドウは先にステージへコピーし、`consume` で退役、それから書き出しを提出するため、書き出しはリーダーのリングバッファを借用しない。

- `copy_managed`：第1回は固定64 KBのヘッドなし `LocalBufMut` を割り当てて一時保持し、以降は各回 `clear` の後に `put_slice` を実行する。
- `copy_managed_pooled`：初回はウィンドウサイズに応じた最小収容ブロックをプールから取得。ウィンドウ拡大時に最大 `K64` まで昇格、全クラス超過は `InvalidInput`。ステージブロックはプール由来で、失敗やキャンセル時は直接返還。
- 両者は書き出し端が受入したバイト総数を返し、カウントが `u64` を超過すると `InvalidData`。

両者の違いはステージの取得元のみ：前者はヒープブロック自建、後者はプールブロック再利用。

### オプションバイトハンドル

オプション `bytes` 依存を有効にした場合、`ByteBuf` は不変 `Bytes` をラップ、`ByteBufMut` は `BytesMut` をラップ。両者は `#[repr(transparent)]`。

- `ByteBuf`：`new`、`into_inner`、`as_inner`、`Bytes` と的双向変換。`IoBuf` を実装し、トークンは `Bytes` 自体。
- `ByteBufMut`：`new`、`with_cap`、`into_inner`、`as_inner`、`as_inner_mut`、`freeze`。`IoBuf`、`IoBufMut`、`SetLen` を実装し、書き込み可能アドレスは全キャパシティをカバー。

### エラー

`BufError` は `CapOverflow { cap }`、`SliceOutOfBound { start, end, limit }`、`OffsetOverflow { off, delta }` の3変体。`io::Error` への変換は一律 `InvalidInput` にマッピング。

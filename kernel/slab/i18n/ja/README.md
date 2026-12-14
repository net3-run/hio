[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_slab

hioランタイムの低メモリ基盤レイヤーで、シングルコアのイベントループに、侵入型待機チェーン、ページ管理のインフライトスロット、ディスクリプタのレディ状態をキャッシュするテーブルという3つの構造を提供する。

完了型システムコールは、復帰するまでバッファとプラットフォーム構造体を保持し続けるが、タスクは先にキャンセルされる可能性がある。さらにスケジューラーは、ウェイカーをFIFO順にドレインし、カーネルが一度しか報告しないエッジイベントをユーザー側に保持する必要がある。3つの構造はいずれも単一コアにのみ属し、スレッド間で共有されない。

## 主な特徴

- 侵入型待機チェーン：`LinkNode` は16バイトで、前後のポインターと固定オフセットによって位置を特定する。リストは要素を所有せず、`DrainGuard` はセンチネルを使ってリエントラントセーフなFIFOドレインを実現し、コールバックはセンチネルの後ろに要素を追加し続けられる。
- インフライトスロット：`InFlightSlot` はちょうど64バイトで、`SlotCtx` はオフセット0に位置するため、プラットフォームのオーバーレイ構造体はスロットアドレスをそのままカーネルに渡せる。
- オーファンペイロード：キャンセル時には、サイズ24バイト以下、アライメント8バイト以下のペイロードをインライン格納し、それ以外をボックス化する。いずれも完了が到達した時点でのみ解放され、デストラクションも所有コア上で行われる。
- ページ化スラブ：各ページは4KBで64個のスロットを収容し、2段の `u64` ビットマップで `trailing_zeros` を1回ずつ使用して、空きページと空きスロットを見つける。
- 適応型回収：`PagedSlab::reclaim_idle` は整数EWMAでアクティブスロット数を推定し、マスクの全ビットがセットされたページのみを解放する。
- ABA防止：回収ページの最大世代によって単調増加する `gen_floor` を引き上げ、新しいページはより大きな世代から開始するため、遅れて到着した完了通知が再利用スロットに一致することはない。
- レディキャッシュ：`ReadySlot` は48バイト以内で、`ReadyMask`、読み取り可能バイト数、読み取り側と書き込み側のウェイカーを保持する。セグメント回収にも、スロットがすべて空であることが必要となる。
- 1回の比較による有効性判定：スロットは世代をそのまま64ビットワードの下位32ビットに格納し、最上位ビットを空きフラグとして予約する。`GEN_MAX` を超えるキーは事前に拒否され、1回の比較で有効かどうかを判定できる。空きスロット、退役スロット、空のディレクトリエントリはいずれのキーにも一致せず、遅延イベントや偽造キーは侵入できない。
- 最近使用スロットのキャッシュ：直近に払い出しまたは解放されたスロットを、アドレスとキーとともにテーブル内に保持する。このスロットの登録と登録解除ではディレクトリを読まず、ビットマップにも触れない。接続を閉じる際にヒットするのは、接続受付時にウォームアップしたキャッシュラインそのものである。
- 外部依存なし：標準ライブラリと `hio_trait` のレイアウトアサーションのみを使用し、ロック、アトミック、コア間共有型は導入しない。
- コンパイル時レイアウト：主要な構造体は、`assert_size!` と `assert_align!` によってバイトサイズとアライメントが固定される。

## ファイル構成

- `src/lib.rs`：モジュールのエクスポート。公開型はすべてクレートルートからインポートする。
- `src/list.rs`：`LinkNode`、`IntrusiveList`、`DrainGuard`。
- `src/slot.rs`：64バイトの `InFlightSlot`、世代キー、オーファンペイロードのコンテキスト。
- `src/paged.rs`：4KBページ、2段ビットマップ、ページ単位の回収。
- `src/ready.rs`：48バイト以内のレディスロット、セグメントディレクトリ、レディキャッシュ。
- `examples/slab_basic.rs`：そのまま実行できる完全なデモ。

## 使用方法とインターフェース

```rust
//! Exercises the three building blocks of `hio_slab`: an intrusive waiter
//! chain, a paged in-flight slab and an edge-triggered readiness table.

use std::{
  cell::{Cell, RefCell},
  mem::offset_of,
  pin::{Pin, pin},
  ptr::NonNull,
  rc::Rc,
  task::{Context, Poll, Waker},
};

use hio_slab::{
  CompleteAction, DrainGuard, InFlightSlot, IntrusiveList, LinkNode, LinkTarget, PagedSlab,
  READY_PER_SEG, ReadyMask, ReadyTable, SLOT_PER_PAGE, SlotState,
};

/// Payload larger than the 24-byte inline orphan cap and `!Send` through `Rc`.
struct OrphanFrame {
  tag: u64,
  pad: [u8; 24],
  dropped: Rc<Cell<bool>>,
}

impl OrphanFrame {
  fn new(dropped: Rc<Cell<bool>>) -> Self {
    Self {
      tag: 7,
      pad: [0; 24],
      dropped,
    }
  }
}

impl Drop for OrphanFrame {
  fn drop(&mut self) {
    self.dropped.set(self.tag == 7 && self.pad[0] == 0);
  }
}

/// One waiter embedding a link node at a fixed offset.
struct Waiter {
  node: LinkNode,
  id: u32,
}

impl Waiter {
  fn new(id: u32) -> Self {
    Self {
      node: LinkNode::new(),
      id,
    }
  }
}

// SAFETY: `node` keeps this byte offset for the whole life of a `Waiter`, and
// every linked waiter is held in a pinned `Box`, so it never moves.
unsafe impl LinkTarget for Waiter {
  const NODE_OFFSET: usize = offset_of!(Waiter, node);
}

fn main() {
  // Intrusive chain: pinned waiters push at the tail, the guard drains them in
  // FIFO order, and its drop unlinks the sentinel.
  let waiter_li: Vec<Pin<Box<Waiter>>> = (0..3).map(|id| Box::pin(Waiter::new(id))).collect();
  let list = RefCell::new(IntrusiveList::new());
  for waiter in &waiter_li {
    let target = NonNull::from(waiter.as_ref().get_ref());
    // SAFETY: the boxed waiter stays pinned for the whole drain and is linked
    // into this chain only once.
    unsafe { list.borrow_mut().push_back(target) };
  }
  let mut sentinel = pin!(LinkNode::new());
  // SAFETY: the sentinel is pinned for the guard lifetime, starts unlinked, and
  // the list is never borrowed while the guard drops.
  let mut guard = unsafe { DrainGuard::new(&list, sentinel.as_mut()) };
  let mut order_li = Vec::new();
  while let Some(target) = guard.pop_next() {
    // SAFETY: the popped waiter is still owned by `waiter_li`, which outlives the
    // loop and keeps it pinned.
    let waiter = unsafe { target.as_ref() };
    order_li.push(waiter.id);
  }
  drop(guard);
  assert_eq!(order_li, [0_u32, 1, 2]);
  assert!(list.borrow().is_empty());
  println!("drained waiter order: {order_li:?}");

  // In-flight slot: the standalone slot shows `arm`; the paged slab hands out a
  // generation-guarded key and reclaims a fully free page.
  let mut arm_slot = InFlightSlot::new(0);
  arm_slot.arm(7, 3);
  assert_eq!(arm_slot.state(), SlotState::Submitted);
  assert_eq!(arm_slot.kind(), 7);
  assert_eq!(arm_slot.aux(), 3);

  let waker = Waker::noop();
  let mut slab = PagedSlab::new();
  let key = slab.alloc(9, 1);
  if let Some(slot) = slab.get_checked_mut(key) {
    slot.register_waker(waker);
    assert!(matches!(
      slot.complete(42, 0, false),
      CompleteAction::Wake(_)
    ));
    assert_eq!(slot.take_result(), Some((42, 0)));
  }
  assert!(slab.free(key));
  println!("slab slot: idx={} gen={}", key.idx, key.r#gen);

  // A dropped future hands over a payload larger than the inline buffer. The
  // slot boxes it and releases it only when the kernel completion arrives.
  let orphan_dropped = Rc::new(Cell::new(false));
  let key = slab.alloc(2, 0);
  if let Some(slot) = slab.get_checked_mut(key) {
    let orphan = OrphanFrame::new(orphan_dropped.clone());
    assert!(!slot.abandon(orphan));
    assert!(!orphan_dropped.get());
    assert!(slot.has_orphan_ctx());
    assert!(matches!(
      slot.complete(0, 0, false),
      CompleteAction::ReleaseSlot
    ));
  }
  assert!(orphan_dropped.get());
  assert!(slab.free(key));
  println!("orphan release deferred to completion");

  let mut key_li = Vec::new();
  for _ in 0..=SLOT_PER_PAGE {
    key_li.push(slab.alloc(3, 0));
  }
  assert_eq!(slab.live_page_cnt(), 2);
  for key in key_li {
    assert!(slab.free(key));
  }
  assert_eq!(slab.live_slot_cnt(), 0);
  let reclaimed = slab.reclaim_idle(1_000_000_000);
  assert_eq!(reclaimed, 1);
  assert_eq!(slab.live_page_cnt(), 1);
  assert_eq!(slab.alloc_byte_cnt(), 4096);
  let key = slab.alloc(5, 0);
  assert!(key.r#gen >= 2);
  assert!(slab.free(key));
  println!(
    "slab reclaimed {reclaimed} page, gen floor raised to {}",
    slab.gen_floor(),
  );

  // Readiness table: an edge-triggered backend reports readiness once, so the
  // slot caches the mask and the readable byte hint until the caller clears it.
  let mut ready = ReadyTable::new();
  let key = ready.register();
  let mut cx = Context::from_waker(waker);
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  let (rd_waker, wr_waker) = ready.mark_ready(key, ReadyMask::READ, Some(256));
  assert!(rd_waker.is_some());
  assert!(wr_waker.is_none());
  assert_eq!(ready.take_rd_hint(key), Some(256));
  assert_eq!(ready.peek_rd_hint(key), Some(0));
  assert!(matches!(
    ready.poll_read(key, &mut cx),
    Poll::Ready(Some(mask)) if mask.has(ReadyMask::READ)
  ));
  assert!(ready.clear_ready(key, ReadyMask::READ));
  assert!(matches!(ready.poll_read(key, &mut cx), Poll::Pending));
  assert!(ready.unregister(key));
  assert_eq!(ready.take_rd_hint(key), None);
  println!("readiness key retired cleanly");

  let mut key_li = Vec::new();
  for _ in 0..=READY_PER_SEG {
    key_li.push(ready.register());
  }
  assert_eq!(ready.live_seg_cnt(), 2);
  for key in key_li {
    assert!(ready.unregister(key));
  }
  assert_eq!(ready.reclaim_idle(), 1);
  assert_eq!(ready.live_seg_cnt(), 1);
  println!("ready segments live: {}", ready.live_seg_cnt());
}
```

完全なデモについては、[examples/slab_basic.rs](../../examples/slab_basic.rs)を参照。

## インターフェース

### 侵入型リスト

`LinkTarget` は、埋め込まれた `LinkNode` のバイトオフセット `NODE_OFFSET` を指定する。値はいったんリストにリンクしたら固定アドレスを維持しなければならず、デモでは `Box` とピン留めを組み合わせてこれを実現している。

`IntrusiveList<T>` は要素を所有せず、ノードポインターの書き換えのみを行う。

- `new` / `is_empty`：空のリストを作成し、空かどうかを判定する。
- `push_back` / `push_front`：末尾または先頭にリンクする。呼び出し側は、対象が固定されていて他のリストにリンクされていないことを保証する。
- `peek_front` / `peek_back`：リストから外さずに、先頭または末尾の対象を読み取る。
- `pop_front` / `pop_back`：リストから外して対象を返す。
- `remove`：指定した対象を定数時間で切り離す。リストに入っていない場合は `false` を返す。
- `detach_all`：定数時間でリスト全体を取り出し、元のリストを空にする。
- `push_sentinel` / `pop_before_sentinel` / `remove_sentinel`：センチネルはリスト末尾で今回のドレイン範囲の境界を示し、センチネルより前の要素のみを取り出す。

`DrainGuard::new` はリスト末尾にセンチネルを付け、`pop_next` はセンチネルより前の要素を順に返す。ガードのデストラクト時にセンチネルを外す。ドレイン中のコールバックは `push_back` または `remove` のみを実行でき、新しい要素はセンチネルの後ろに置かれるため、今回のドレインが延長されることはない。

### インフライトスロット

`SlotState` には、`Free`、`Submitted`、`Waiting`、`PendingNotif`、`Completed`、`Orphan`、`OrphanNotif` がある。

`InFlightSlot` は64バイトに固定され、状態とオーファンフラグは同じ1バイトにパックされる。

- `new`：指定した世代の空きスロットを作成する。
- `arm`：スロットを空き状態から `Submitted` に遷移させ、操作タイプと補助フラグを記録する。
- `register_waker` / `complete` / `complete_notif`：ウェイカーの登録と完了の適用を行う。2段階操作はまず `PendingNotif` に入り、第2段階が完了してからウェイクアップする。
- `take_result`：完了後に結果コードと完了フラグを取り出す。
- `abandon`：タスク破棄時にペイロードを移譲する。サイズ24バイト以下、アライメント8バイト以下のペイロードはインライン格納し、それ以外はボックス化する。完了が到達した時点で初めてデストラクトされ、`true` の戻り値はスロットを即時解放可能であることを示す。
- `abandon_keep_ctx`：カーネルがコンテキストのオーバーレイ構造体を依然として保持している場合は、状態のみを変更し、ペイロードには書き込まない。
- `reset_free`：スロットをクリアして世代を進める。世代を使い果たした場合は、再利用不可であることを報告する。
- `state` / `kind` / `aux` / `has_orphan_ctx` / `r#gen`：状態、フラグ、世代を読み取る。
- `ctx_raw_ptr` / `raw_ctx_ptr`：コンテキストの生アドレスを取得する。`gen_raw` / `is_free_raw` は、参照を形成せずに世代と空き状態を読み取る。

`SlotCtx` は32バイトの共用体で、オフセット0がスロットアドレスと重なる。

- `empty` / `is_inline`：空のコンテキストを作成し、ペイロードをインライン格納できるかを判定する。
- `raw_ptr`：プラットフォームに渡す32バイトの生ビュー。
- `store_orphan` / `drop_orphan`：オーファンペイロードを書き込んでデストラクタを設定するか、所有コア上で解放する。

`SlotKey` は `idx` と `r#gen` で構成され、`encode` / `decode` は64ビットワードとキーを相互変換する。`CompleteAction` には、`None`、`Wake`、`ReleaseSlot` がある。

### ページ化スラブ

`PagedSlab` は4KBページで64個のインフライトスロットを管理する。`SLOT_PER_PAGE` は1ページ当たりのスロット数、`Page` はページレイアウト型であり、コンパイル時にサイズ4096バイト、アライメント4096であることがアサートされる。

- `new` / `with_min_keep_page`：テーブルを作成し、最低限保持するページ数を設定する。
- `alloc` / `free`：アーム済みスロットを割り当ててキーを返すか、キーを指定して解放する。世代を使い果たしたスロットは退役し、空きビットマップには戻らない。
- `get_ptr_checked` / `get_checked` / `get_checked_mut`：キーから生ポインター、共有ビュー、または独占ビューを取得する。失効したキーでは `None` を返す。
- `reclaim_idle`：単調増加するナノ秒クロックを受け取り、EWMAの目標に従って完全に空のページを解放し、そのページ数を返す。
- `live_slot_cnt` / `live_page_cnt` / `alloc_byte_cnt` / `gen_floor`：アクティブスロット数、アクティブページ数、割り当てバイト数、新規ページの世代開始点。

### レディテーブル

`ReadyTable` は64スロットのセグメントでディスクリプタ状態を保持し、`READY_PER_SEG` は1セグメント当たりのスロット数である。

- `new` / `with_min_keep_seg`：テーブルを作成し、最低限保持するセグメント数を設定する。
- `register` / `unregister`：ディスクリプタを登録して `ReadyKey` を返すか、キーで登録解除して世代を進める。直近に解放されたスロットを優先的に払い出し、それ以外では最も小さいインデックスの空きスロットを使用する。
- `mark_ready`：レディビットと読み取り可能バイト数のヒントをマージし、読み取り側と書き込み側でウェイクアップされたウェイカーを返す。
- `take_rd_hint` / `peek_rd_hint`：読み取り可能バイト数のヒントを取り出すか読み取る。失効したキーでは `None` を返す。
- `poll_read` / `poll_write`：レディ済みならキャッシュ済みマスクを返し、そうでなければ現在のウェイカーを登録して `Pending` を返す。失効したキーでは `Ready(None)` を返す。
- `clear_ready`：指定したレディビットを削除する。読み取り可能を示すビットをクリアする際は、バイト数ヒントも同時に破棄する。
- `reclaim_idle`：完全に空のセグメントを解放してセグメント数を返す。退役スロットを含むセグメントは保持する。
- `get_ptr_checked` / `live_cnt` / `live_seg_cnt` / `alloc_byte_cnt` / `gen_floor`：生ポインターとアクティブ状態の統計。

`ReadyMask` は（`u8` に格納される）閉じた4ビットの集合で、`EMPTY`、`READ`、`WRITE`、`EOF`、`ERR` は固定ビットである。`from_raw` は未知のビットを破棄し、`raw`、`is_empty`、`has`、`has_any`、`union`、`without` はビット演算を提供する。また、`BitOr`、`BitOrAssign`、`BitAnd` も実装する。

`ReadyKey` は `idx` と `r#gen` で構成され、`encode` / `decode` は64ビットワードとキーを相互変換する。世代は `GEN_MAX`（2³¹ − 1）を超えず、上限に達したスロットは退役後、再び払い出されない。`ReadySlot` は `new`、`r#gen`、`rd_hint`、`ready_mask` を提供する。

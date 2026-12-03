# hio

ストレージエンジンとマルチパスネットワーク転送向けに設計された、コア単位のシングルスレッドで動作するクロスプラットフォームの低メモリ非同期ランタイム。

各実行コアが専用のイベントループとメモリプールを独立して動作させ、ホットパスではアトミック操作とロック競合を排除します。また、高同時実行のピークが過ぎると、空き物理メモリを自動的にOSへ返却します。

## パフォーマンス評価

11台の実機でネイティブコンパイルし、`tokio`、`smol`、`compio`、`monoio` 及び各種チャネル、キュー、バイトバッファライブラリと同一マシンで比較。Linux（x86_64、aarch64）、macOS、Windows をカバーし、比較可能なシナリオは計 103 件。全シナリオの幾何平均速度比は ×1.4（1 以上は hio が高速であることを示す）：

| プラットフォーム | ホスト数 | 幾何平均加速比 |
|---|---:|---:|
| Linux x86_64 | 5 | 1.3 |
| Linux aarch64 | 2 | 1.4 |
| macOS aarch64 | 2 | 1.7 |
| Windows x86_64 | 1 | 1.7 |
| Windows aarch64 | 1 | 1.6 |

同期プリミティブ（×6.6）、ドメイン名解決（×4.4）、タイマー（×3.8）、シグナル（×3）およびタスク派生（×2.6）がリードしており、チャネル、ネットワーク、リクエストクライアントはベンチマークに追いついた（×1）。スロットテーブル（×0.7）のみ依然として遅れており、改善事項は [issue](https://atomgit.com/net3/hio/tree/main/issue/todo) に記録されている。カテゴリ別集計、シーン別比較、機種別詳細は [評価レポート](https://atomgit.com/net3/hio/blob/main/bench/i18n/zh/README.md) を参照。

## 主な特長

- 単一コアスケジューリング：56 バイトのバイアス付きカウントタスクヘッダ、2 KB の固定レディリングと侵入型オーバーフローリスト、4 KB のビットマップ階層タイマホイール。単一コアのリサイディングメモリは 64 KB 未満、ホットパスではアトミック命令を一切使用しない。
- 物理ページの弾力的なリサイクル：4 KB マイクロページ二層ビットマップスロットテーブルとゼロ識別式 `PagedGenSlab` を組み合わせ、単調世代下限により誤ヒットを防止する。5 段階ページ整列バッファプールはスライディングウォーターマークに基づき物理メモリを自動的に返却する。独立クレート `hio_idle` と組み合わせた Linux 上では、20,000 本のアイドル TCP 接続の 1 接続あたりのヒープ使用量がわずか 15 バイト（合計ヒープメモリ 311.2 KiB、詳細は [hio_idle](https://atomgit.com/net3/hio/blob/main/idle/i18n/zh/README.md) および [hio_bench_mem](https://atomgit.com/net3/hio/tree/main/bench_mem) を参照）。
- ネイティブ全プラットフォーム対応ドライバ：Linux は現代的カーネル（5.1+）でデフォルトとして `io_uring` を使用しカーネルのオフロードを維持、旧カーネルや制限付きコンテナでは自動的に `epoll` にフォールバック。`RuntimeBuilder::backend` / `Backend` または `HIO_LINUX_BACKEND` で指定でき、`Runtime::backend()` で実際のバックエンドを照会可能。macOS は大小コアのサービスレベルとイベントバイトヒントに対応、Windows はゼロバイトの死活確認とスレッドレスな I/O リングを統合。各プラットフォームは独立したパッケージでコンパイルを分離。
- プラットフォーム適応型チューニング：ビルド時に低電力モード、cgroup の CPU クォータ、NUMA ローカルノードを検出し、自動的に割り込み待機へ切替え、カーネルポーリングスレッドを回避しローカルノードでリングキューを割り当て。ブロッキングスレッドはプラットフォームごとに降格（macOS はバックグラウンドサービスレベル、Windows は EcoQoS、Linux は省電力コア集合に制限）、`HIO_LOW_POWER`、`HIO_CGROUP_CPU_QUOTA`、`HIO_NO_NUMA_LOCAL` でオーバーライド可能。
- 機能の直交スライシング：ネットワーク基盤、ストリーム転送、データグラム、ローカルドメインソケット、ファイル入出力、ドメイン名解決、暗号化転送、ハイパーテキストリクエストを相互に分離。必要に応じて機能を有効化でき、無効化されたモジュールのコンパイルオーバーヘッドはゼロです。
- 純粋な所有権の借用：スタック全体が所有権の借用とマネージドウィンドウに基づくゼロコピーモデルを採用し、暗号化ストリームでは二重バッファリングなしのインプレース暗号化・復号とカーネルオフロードに対応、リクエストエンジンではインラインサイトキーとワード幅のベクトルスキャンを使用します。

## 階層化されたパッケージ構成

本プロジェクトには 33 のワークスペースメンバーが含まれる：30 のコアクレートは契約、基盤、POSIX ベース、バックエンド、スケジューリング、ドメイン、ファサードの 7 グループに分類され、さらにランタイム横断評価スイート `hio_bench`、独立したアイドルメモリ比較ベンチマーク `hio_bench_mem`、および Ctrl+C 適応パッケージ `hio_ctrl_c` を含む。

1. 契約層：`hio_trait`（バッファ分解プロトコル、ハードウェアトポロジー、クロスコアウェイクアップおよび直交ドライバ特性）。
2. 基盤層：`hio_slab`（侵入型リンクリストと微小ページスロットテーブル）、`hio_buf`（生ポインタ分解、非原子スライスバッファ、5 段階メモリプールと汎用ストリームコンビネータ）、`hio_queue`（クロスプロセスロックフリー共有メモリリング、シーケンスロックスロットテーブルとアドレス待機同期）。
3. POSIX 基盤層：`hio_posix`（Linux と macOS のバックエンドで共有される POSIX ラッパー）、`hio_linux_sys`（2 つの Linux イベントループで共有されるシステム原語）、`hio_fsblock`（ブロッキングファイルエンジン、`fs_driver_impl!` によりファイルドライバフォワードを生成）、`hio_reactor`（2 つの POSIX イベントループで共用されるレディエンジン、`tcp_driver_impl!`、`udp_driver_impl!`、`net_driver_impl!`、`uds_driver_impl!` によりソケットドライバフォワードを生成）。
4. バックエンド層：`hio_uring`（ラッパーなしで `io_uring` リングに直接接続、マルチショットウェーターが `multishot` ステートマシンを共有）、`hio_linux`（`io_uring` と `epoll` の自動アダプテーション）、`hio_epoll`、`hio_mac`、`hio_win`、メモリ専用の確定的カオステストバックエンド `hio_mock`、ベアメタルバックエンド `hio_bare`。`hio_epoll` と `hio_mac` のソケット・ファイルドライバは基盤層のマクロで生成され、イベントループ、公開ハンドル、プラットフォームシステムコールのみを保持する。
5. スケジューラ層：`hio_exec`（シングルコアイベントループと遅延起動ブロッキングプール）、`hio_sync`（スタックインラインのゼロヒープ割り当て同期プリミティブ）、`hio_mesh`（オンデマンド遅延割り当てクロスコアチャネルメッシュ）、`hio_chan`（ブロッキングおよび非同期ロックフリーチャネル）。
6. ドメイン層：`hio_signal`、`hio_net`、`hio_tcp`、`hio_idle`、`hio_udp`、`hio_uds`、`hio_fs`、`hio_dns`、`hio_tls`、`hio_req`。
7. ファサード層：`hio_macro`（標準ライブラリのみでゼロ依存のプロセスマクロ）およびトップレベルの静的アセンブリファサード `hio`（パッケージ名とライブラリ名はともに `hio`、内部チューニングおよび配線シンボルは `#[doc(hidden)]` で隠蔽し、`idle-poll` 特性はこのファサード層にのみ保持される）。
8. アダプター層：`hio_ctrl_c`（ファサードの上位にある `Ctrl+C` ポーリングラッチで、`hio` の `signal` フィーチャーに依存）。
9. 評価スイート：`hio_bench`（ランタイム横断の性能ベンチマーク）および `hio_bench_mem`（隔離プロセスにおけるアイドル接続メモリの検証）。

## 使用方法とインターフェイス

タスクの分割とアーキテクチャの変遷については、[issue](https://atomgit.com/net3/hio/tree/main/issue) を参照してください。ファサードパッケージのパッケージ名は `hio`、ライブラリ名は `hio` です。

ファサードではデフォルトで `macro` のみが有効です。以下のシングルコア例では `req` フィーチャーを有効にする必要があり（`tcp`、`dns`、`tls`、`fs` が暗黙的に導入されます）、マルチコア例では `tcp` を有効にする必要があります。

シングルコアでの最小実行例：

```rust
#[hio::main]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // クライアントを作成して HTTPS リクエストを送信し、レスポンスボディ全体を読み取る
    let client = hio::req::Client::new(std::rc::Rc::clone(ctx.driver()))?;
    let body = client.get("https://example.com").send().await?.into_buf().await?;
    println!("received {} bytes", body.len());
    Ok(())
}
```

### 新規インターフェース

`hio::tcp` ファサードに、現在のコアに基づく利便関数を追加し、`NetCore` の手動作成が不要になりました：

```rust
#[hio::main]
async fn main() -> std::io::Result<()> {
    let listener = hio::tcp::listen("127.0.0.1:8080")?;
    let stream = hio::tcp::connect_host("example.com", 443).await?;
    // ...
    drop((listener, stream));
    Ok(())
}
```

- `listen` / `listen_reused`：現在のランタイムコア上でリッスンアドレスをバインドします。後者はアドレス再利用を有効にします。
- `connect`：数値アドレスに接続します。
- `connect_host`：IPリテラルは直接接続；ドメイン名はA/AAAAをインターリーブして解決し、各アドレスについて時間差で競走させます。不正ファミリーや無効アドレスによる損失は1RTTの一部程度にとどまります。
- `hio::dns::current_resolver` / `try_current_resolver`：現在のコアのスレッドローカルなresolverを取得します。

バッファおよびファイル側で2つのインターフェースが追加されました：

- `hio::buf::ReadRentExt::append(buf)`：`Vec` の残容量に直接読み込み、長さを拡張します。空き容量が0の場合は `Ok(0)` を返し、中間アロケーションを発生させません。
- `AsyncWriteAtRent::write_at(&self, buf, off)`：位置付き書き込みが共有レシーバに変わり、バックエンドは明示オフセットで送信します。複数の重複しない区間への書き込みを同時にインフライトにできます。

`Ctrl+C` / `SIGTERM` のポーリングは独立crate [hio_ctrl_c](https://crates.io/crates/hio_ctrl_c) を参照してください。

マルチコア対称リスニングの例（コア間キューのオーバーヘッドゼロ）：

```rust
#[hio::main(core_cnt = 4, mode = "each")]
async fn main(ctx: hio::CoreCtx) -> std::io::Result<()> {
    // リッスンアドレスをバインドして再利用する
    let core = hio::net::NetCore::new(std::rc::Rc::clone(ctx.driver()));
    let listener = hio::tcp::TcpListener::bind_reused(core, "0.0.0.0:8080")?;
    listener
        .serve(async |stream, _peer| {
            // マネージドウィンドウで受信し、ゼロコピーでそのまま書き戻す
            let buf = stream.recv_managed().await?;
            let (res, _) = stream.write_zc(buf).await;
            res.map(|_| ())
        })
        .await?;
    Ok(())
}
```

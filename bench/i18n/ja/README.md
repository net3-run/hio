# hio_bench

hio コンポーネントのランタイム横断ベンチマーク評価スイート。`buf`、`slab`、`queue`、`spawn`（クロスコア mesh 起動とブロッキングオフロードを含む）、`timer`、`sync`、`signal`、`chan`、`net`、`fs`、`req`、`tls`、`dns`、`mock` の計 14 基準グループがすべて hio 実装に接続済みであり、競合製品と同機で比較

各ターゲットホストは実ハードウェア上でネイティブに実行し、異種シミュレータの代用は行わない：コンパイル能力を持つホストはローカルでコンパイル・実行し、`build: false` の純粋な実行デバイス（`6t` 等）は `build.js` が指定するビルドマシンでクロスコンパイルし、成果物を実機に配送後ネイティブ実行する。結果はホストごとに JSON で回収し、マージ時に決定性フィンガープリントを検証し、最終的にドキュメントの性能章としてレンダリングする

Linux ホストのカーネルが `io_uring` をサポートしない場合（例：`6t` の Linux 4.9）、すべての `hio` シーンは自動 `epoll` フォールバックで実行される。`compio` と `monoio` は当該ホストでスキップされ、Linux の `parity` には影響しない。スキップされた行は 0 に偽装せず、結果に `meta.skip_reason` を付与し、ドキュメント明細では「適用外」と原因を併記する。実行時に初めて露呈する障害も同様に 1 行だけの損失にとどめる：ケースが計測スレッド内で例外を送出した場合（例：カーネルがソケットを拒否）、評価フレームワークはその panic を捕捉し、該当行全体をスキップとして原因を明記する。残りの行は計測を続け、マルチホスト収集が 1 か所の環境問題で無効になることはない。Direct I/O 行は登録時にターゲットディレクトリを実測する：`HIO_BENCH_DIRECT_DIR` で指定したディレクトリが優先かつ排他的に使用され、未設定時はシステム一時ディレクトリ、`/var/tmp`、カレントディレクトリの順に探査する。`O_DIRECT`（Linux）/`F_NOCACHE`（macOS）/`FILE_FLAG_NO_BUFFERING`（Windows）のいずれかが失敗した時点で `reg.skip` となり、ページキャッシュへサイレントにフォールバックして `direct = true` を維持することは絶対にない。`compio` の Linux リアクタの meta は `io_uring` として記録され、`epoll` と誤表記することはなくなった

## 公平性とメタデータ

各行の結果には `meta` が付随する：実装ライブラリのバージョン、コンパイル特性、ランタイムスレッド数、下位リアクタ（`io_uring` / `epoll` / `kqueue` / `iocp` / `hio_exec` / `none`）、Direct I/O の有無、SIMD の有無、スキップ理由、および `hio` ランタイムで実際に有効化されたハードウェアプロファイルのサマリー `meta.profile`

`meta.profile` は `Runtime::profile()` と `Runtime::cap()` が報告する実際に有効化された値を記録し、`preset` は要求プロファイルを別途記録する。フィールドには `preset`（`balanced` / `latency` / `throughput` / `low_memory`）、`page_byte` と `io_align`、`perf_cpu_cnt` / `eff_cpu_cnt`、`max_blocking`、`sq_cap`、`poll_mode` と `poll_us`、`net_busy_poll_us`、`napi`、および能力ビット `cap_sqpoll` / `cap_iopoll` / `cap_napi` が含まれる。カーネルに拒否またはダウングレードされた `SqPoll` / `IoPoll` / NAPI は、フォールバック後の `interrupt` と `napi = false` として現れ、要求値を事実として記述することはない

単一ホスト内ではまず `direct`、スレッド数、`preset`、`page_byte`、`poll_mode` / `poll_us`、`net_busy_poll_us`、`napi`、能力ビット、`sq_cap` と `max_blocking` がすべて同一のグループ内でスピードアップ比を計算し、Direct I/O とページキャッシュ、スレッド数 1 とマルチスレッド、あるいは異なるハードウェアプロファイルの行を同一の平均に含めることを禁止する。ホスト間アグリゲーションではホストに依存しない意図キー（シーン、direct、スレッド数、preset、ポーリング戦略、NAPI と能力ビット）でマージし、`page_byte`、`sq_cap`、`max_blocking` はローカル公平性キーでのみ有効；したがってページサイズやリング深度がホスト間で異なっていても 1 条の幾何平均に集約でき、互いに加法できない複数グループに分裂しない。`profile` がない競合製品の行は同じシーンのデフォルト `hio` 行のグループに従い、対照群の成立を保証する。`meta` を一切持たない履歴キャッシュは旧データ群にのみ分類し、いかなる実測プロファイルとも混合計算しない。`reqwest` と `hyper` はそれぞれ独立した行として扱われ、同一の高位/低位クライアントに統合しない。生明細は全行とメタデータを保持し、条件付きの再検証に備える

### ハードウェアプロファイルと NAPI 対照

`net/tcp_echo_64b` はデフォルト `hio` 行のほか、明示的なプロファイル対照 3 行と NAPI 対照 1 行を追加登録する。いずれも独立した実装サフィックスを使用するため、既存のデフォルト行 ID と行の意味は不変であり、デフォルト平均にも含まらない：

- `hio-latency`：`.preset(ProfilePreset::Latency)`、タイムホイールのティック間隔を短縮しインフライト予算を引き締める；プリセットはポーリングモードを派生しない。
- `hio-throughput`：`.preset(ProfilePreset::Throughput)`、リング深度を拡大しインフライトバジェットを拡張
- `hio-lowmem`：`.preset(ProfilePreset::LowMemory)`、リング深度とブロッキングプール上限を縮小
- `hio-napi`：探査ランタイムのプロファイルを読み取り、`napi = true` を設定しソケット busy-poll バジェットを指定する。ドライバが実際のビルド時に NAPI を登録する。Linux 上でカーネルが登録を受容した場合（`Runtime::profile().napi` が true）のみ計測；それ以外は該当行に `meta.skip_reason` を記し明細で「適用外」と表示し、ラウンド全体の評価を失敗にしない

上記の対照行はデフォルト `hio` 行と並べて明細表に表示される。概要の幾何平均は競合製品と同グループのデフォルト行のみを算出対象とし、プロファイル行と NAPI 行はデフォルト平均に混入しない

概要ではまず比較可能な全シーン・カテゴリの幾何平均スピードアップ比を提示し、その後シーンごとに最速の hio 実装、最良の競合製品、双方の中央値所要時間を列挙する。ホスト 1 台の結果のみである場合は計測対象ホストを明示し、マルチホスト集計と偽装しない

NAPI はデフォルトで無効、明示的なプロファイルも対照行にのみ作用する。デフォルトの `RuntimeBuilder::new()` は依然 `Balanced` プロファイルを経由し、デフォルト行の ID と意味は不変。新規対照行の追加はレジストリフィンガープリントを変更するため、結果のマージ時には全ホストで同一ビルドによる全量再実行が必須

${ ./bench/overview.md }

## シナリオ

- `buf`：アロケーション・フリース（64B～1MB の 4 段階）、ハンドルクローン、区間ビュー、ライト充填。`hio_buf` を `Vec` と `bytes` と比較。アロケーション、プール取得、区間ビュー、`bytes`/`hio_buf` のハンドルクローンはバイトを移動せず、秒間操作数のみ報告；`Vec` のブロック全体コピーとライト充填のみバイトレートで報告
- `slab`：スロットの登録・解除とホットキー検索。`hio_slab` の dense `Slab` をジェネレーション検証なしの `slab` と比較；ジェネレーション付きの `GenSlab` とページ型の `PagedSlab` は、同様に世代検証を行う `slotmap` と対照し、保護層自体のオーバーヘッドと競合製品がジェネレーションセーフティのために支払うコストをそれぞれ個別に確認可能
- `queue`：スレッド 1 往復、クロスコア SPSC（単一プロデューサー単一コンシューマー）と 4 プロデューサー 4 コンシューマーのファンアウト。容量 1024 の `SpscRing`、`MpmcRing`、`OneSpsc` を `crossbeam-queue` の `ArrayQueue` と比較、SPSC リングは `rtrb` との対照も追加；無界セグメント型の `SpscSeg`、`MpmcSeg` を `SegQueue` と比較；クロスコアシーンは 1 バッチあたり 65536 メッセージ、固定バッチで計時し、表の 1 回所要時間とテールレイテンシはバッチ単位の所要時間で、スループットは秒間メッセージ数に換算済み。クロスコアバッチは常駐ワーカープールへタスクをディスパッチするのみで、スレッドの再構築は行わない
- `spawn`：空タスク生成と合体、イールドラウンドトリップ、64 タスク一括生成、クロスコア mesh リモート起動、単発と 64 並行のブロッキングオフロード。`hio_exec` を `tokio`（スレッド 1 とマルチスレッド）、`smol`、`compio`、Linux 上では `monoio` と比較；`spawn/remote_wake` は `hio_mesh::Sharded` が 4 個の常駐 shard 間でラウンドロビン配信；`spawn/blocking_round` と `spawn/blocking_batch64` は `hio_exec::spawn_blocking` を `tokio::task::spawn_blocking` と比較、双方ともランタイムデフォルトのブロッキングプール幅を維持（hio デフォルト上限 16、tokio デフォルト 512）。マルチスレッド `tokio` 行は `tokio::spawn` により一括タスクを真正にワークスチーリングワーカースレッドへディスパッチし、`LocalSet` 上で空転しない
- `timer`：睡眠アセンブリ後のキャンセル、千並行の睡眠バッチ期限到来、リクエスト済みリクエストのタイムアウト高速パス。仮想クロックシーン（`timer/fire_batch_virtual`、hio と時間停止の tokio）と実ウォールクロックシーン（`timer/fire_batch`、その他のランタイム）は異なるシーン ID を使用し、レポートは 2 種類のクロックを同一比較に含めない；各シーンの `Work::Op` バッチカウント（バッチ数 × 並行数）は全ランタイムで統一
- `sync`：競合なし Mutex、RW ロックの共有リードと専有ライト、セマフォー、oneshot、有界 mpsc、通知ピンポン。`hio_sync` と `tokio::sync` はそれぞれ自身のランタイムで同スタック比較
- `signal`：ラウンドごとに自身へ 1 回シグナルを送信し到達を待ち、カーネルディスパッチ＋ランタイム起動パスを計測。`hio_signal` は `SIGUSR1`、`tokio::signal` は `SIGUSR2` を使用し、2 套のハンドラが同一プロセスで共存可能；Unix のみで当該シーンを登録
- `chan`：ブロッキング全マトリクス——容量 1（spsc）および界 100・無界 × `spsc`、`mpsc`（1/2/4/8/16 プロデューサー）、`mpmc`（2/4/8/16 対称ファンアウト）、加えて `select`（ラウンドロビン/ランダム/バイアスの 3 戦略）、重み付き `multiplex`、万ガード待機グループと非同期 oneshot；同スタックの非同期比較は tokio カレントスレッド上で実行。競合は `std`、`crossbeam-channel`、`flume`、`crossfire`、`kanal`、`async-channel`、`hio_chan` は接続済み。ブロッキングバッチのプロデューサー/コンシューマーはプロセスレベルのワーカープールに常駐し、バッチ内はタスクのディスパッチのみで、ラウンドごとに `pthread_create` しない。`chan/rt_*` には同スタック非同期マトリクスがある：`rt_spsc_b100`、`rt_mpsc4_b100`、`rt_mpmc4_b100`、`rt_select4_rr`、`rt_select4_typed_rr`、`rt_multiplex4`、`rt_oneshot`、`rt_spsc_local_b100`、`rt_mpsc4_local_b100`、park 密集の `rt_spsc_park`、`rt_mpsc4_park`（容量 1、メッセージごとに必ず park）および非対称プロトコル強制の対照行 `rt_spsc_park_asym`、`rt_mpsc4_park_asym`（実装名 `hio-chan-asym`；容量 1 では `ASYNC_SC_MAX_BOUND` が元々対称 SC を選ぶため、対照行は対向側を強制して初めてコストを計測可能）、およびスループット行の SC 強制対照 `rt_spsc_b100_sc`、`rt_mpsc4_b100_sc`（実装名はいずれも `hio-chan-sc`）；メッセージ数・容量・プロデューサー/コンシューマートポロジーはブロッキングマトリクスと一致し、既存のブロッキング行の ID は不変。`rt_select4_typed_rr` と `rt_select4_rr` は同プロトコル同パラメータで、セレクタを単型 `TypedSelect` に置換するのみ；`rt_*_local_b100` は `!Send` ローカルエンドポイントを使用し、スレッド 1 の `HioCore` にのみ登録；park 2 行とスループット行の `_sc` 対照は「小容量は対称 SC、大容量・無界は非対称」という選定ルールを共同で守り、`./tool/benchGuard.js` が両者の中央値比から実行可能なリグレッション閾値を提供。競合の口径：`hio_chan` の非同期エンドポイントは `hio_exec` 上で動作、`select` は `SelectMode::Rr`、`multiplex` は独立 ring 4 本の `Multiplex`、`oneshot` はネイティブ oneshot；`tokio` の spsc/mpsc は `tokio::sync::mpsc` を使用、`rt_select4_rr` と `rt_multiplex4` は独立 channel 4 本で起点ラウンドロビンの `tokio::select!`（キャンセルセーフ，メッセージ喪失なし）、`rt_oneshot` は `tokio::sync::oneshot`、`rt_mpmc4_b100` は mpsc 受信端がクローン不可のため `skip_reason` 付きでスキップ；`async-channel`、`kanal`、`crossfire` はネイティブの 4 路非同期 select/multiplex を持たず、その `rt_select4_rr`/`rt_multiplex4` は独立有界 channel 4 本上で真正にサスペンドする公平 `select`（回転起点で 4 つの `recv` future をポーリングし、4 路とも未 ready の場合は全 waker を登録して `Pending` を返す。`try_recv` + `yield` による擬装ブロッキングは不使用）、`rt_oneshot` は独立送信タスクが受信端の真のサスペンドを駆動；`async-channel`/`kanal` の oneshot は `bounded(1)` で 1 回手渡しを模擬
- `net`：64B エコー、64 接続並行エコー、4KiB L4 プロキシ、64KiB パイプストリーム、接続確立レート、UDP ピンポン、64 パケット UDP バッチ、`net/udp_managed_64`（同一ループバックサーバー上で管理型プール化受信と従来の呼び出し側バッファ受信の比較）、Unix ドメインエコーと 4 コアエコーメッシュ。`std::net`、`tokio`、`smol`、`compio`（Linux では `monoio` も）と `hio_tcp`/`hio_udp`/`hio_uds` の同一シナリオ比較；`hio` は接続をバッチ間で再利用し、全 TCP ソケットに `TCP_NODELAY` を有効化、全量 `write_all`、EOF `got == 0` チェックとクローズ時クリーンアップ。1 往復ごと、またはソケットバッファが 1 回フラッシュされるごとに相手側を 1 回ウェイクアップする必要があるシナリオ（単一接続エコー、4KiB L4 プロキシ、UDP ピンポン、64 パケット UDP バッチ、接続確立レート、すなわち `net/tcp_echo_64b`、`net/tcp_proxy_4k`、`net/udp_pingpong`、`net/udp_batch_64`、`net/tcp_conn_rate`）および 2 つのパイプストリーム scene（`net/tcp_pipe_64k`、`net/uds_echo_64k`）ではクライアントとサーバーのタスクが同一ランタイムスレッドを共有し、`tokio`/`smol`/`compio` の相手側モデルと一致させ、スレッド間ウェイクアップのスケジューリング遅延を転送コストに含めない。64 接続エコー（`net/tcp_echo_multi_64`）と `net/udp_managed_64` の管理型/従来の 2 行は、依然としてサーバーを独立ランタイムスレッドに常駐させる：クライアントの各ウェイクアップに数十件のインフライト操作が含まれ、1 回のウェイクアップがバッチ全体に償却されるため。`net/tcp_echo_multi_64` の `hio` は 2 スレッド（クライアント 1 + サーバー 1）、`std` は接続ごとに 1 スレッドで合計 64 スレッド、この行はシングルクォア非同期モデルのみを測定し、同一コア数モデルとの混算はしない。`compio`/`monoio` で未実装の multi/proxy/udp-batch 行は `skip_reason` で明確に N/A として記録。
- `fs`：64MiB シークレイド（1MiB ブロック）、4KiB ランダムリード（ホットページキャッシュ）、64MiB シーークライト（1MiB ブロック）、ファイル開閉、4×4KiB バッチベクトルライト、加えて hio 側の 4KiB Direct ランダムリード、4KiB Direct ランダムライト、QD=16 高キュー深度 Direct リード。`std::fs`、`tokio::fs`、`smol::fs`、`compio::fs` と `hio_fs` を同機で比較；バッファは計時ループ外で事前アロケーションしバッチ間復用、ライト先は明示 `truncate`。一時ファイルは RAII ガードで削除：ライト先はケース解放時に、共有データファイルはラウンド全体終了時（panic 展開含む）に一括削除。シーン名の `1m`、`4k` はブロック長を指す；シークレイド・シーークライトはいずれも 64MiB 転送
- `req`：HTTP/1.1 と HTTPS の Keep-Alive 接続再利用、16 並行リクエストと 64KiB レスポンスボディ、サーバは計時バッチ外で常駐し非同期 `reqwest`/`hyper` クライアントはブロッキング API へフォールバックしない。クライアントは `hio::req`、高位非同期 `reqwest`（`resp.bytes().await`）、低位 `hyper 1.x`。`hyper` は tokio カレントスレッド（`hyper-ct`）と 4 ワーカーマルチスレッド（`hyper-mt`）の 2 行あり、`hio`/`reqwest` と同一ループバックサーバ・同一 HTTP/1.1 接続再利用・同一 TLS プロバイダ（rustls + ring）を使用しセッションチケットを無効化；`reqwest` と `hyper` は個別にマークし統合しない。レポートはリクエストごとのウォールクロック所要（`ns_med`）と秒間リクエスト数を示し、大レスポンスボディ行はバイトスループットで集計
- `tls`：TLS 1.3 完全ハンドシェイク（`tls/handshake_full`）、セッション復帰ハンドシェイク（`tls/handshake_resume`）、4KiB エコー、16MiB 一方向ストリーム。`hio_tls` は `hio_tcp` 上で動作し `tokio-rustls` と比較；サーバは独立スレッドとランタイムを使用、完全ハンドシェイク群はセッションチケットを無効化、復帰群はサーバがチケットを発行しクライアントは同一セッションストアを復用；エコーと一方向ストリームは初バッチで接続確立後バッチ間ホット接続を復用し、転送のみ計時でハンドシェイクを各サンプルに含めない。全ソケットで `TCP_NODELAY` 有効
- `dns`：静的レコードヒット、ループバック UDP 全リンククエリ、64 並行同名クエリと純エンコード/デコードマイクロボench。`hio_dns` を極簡 `tokio` ベースラインと比較：ヒットシーンは素のハッシュテーブルを下位境界とし、クエリシーンはキャッシュ無効化でエンコード・送受信・デコードの実コストのみ計測；`dns/singleflight_64` は hio が 64 のウェイトを 1 回のインフライトクエリに統合することを検証、tokio ベースラインは 64 データグラムを送出。`dns/codec_encode_query` と `dns/codec_decode_reply_a4` は同一ホスト名と同一 4 件 A レコードのパケットを使用し、`hio_dns` のスタック上エンコード/デコードと `hickory-proto` 0.25 を比較。`hickory-resolver` はキャッシュ/トランスポート/シングルフライトのデフォルト値が完全に異なる 2 套目の完全非同期 DNS スタックを導入するため、依然接続しない
- `mock`：`hio_mock` 全リンクエコーリグレッションとカオスオーバーヘッド倍率、競合製品なし

## 評価への接続

trait が接続インターフェース：同期シーンは `SyncCase` を実装、非同期シーンは `Drive` アダプタに 1 度だけ実装し全ランタイムでインスタンス化、チャネルライブラリはトポロジーごとに `ChanLib`（ブロッキング）、`MpmcLib`（マルチコンシューマ）または共用 `RtLib`（非同期エンドポイント、ブロッキングと `rt` マトリクスで同一 flavour を共用し 2 副本のメンテナンスを廃止）を実装。競合製品は `bench-ライブラリ名` フィーチャで個別にトリミングし、`bench` フィーチャにはすべて含まれる；`monoio` は Linux の `bench-monoio` フィーチャでのみコンパイルされ、Darwin/Windows の依存グラフには含めない

ローカル高速イテレーション：

```sh
cargo run --profile bench -p hio_bench --example bench -- --filter slab
cargo run --profile bench -p hio_bench --example bench -- --filter chan/mpsc8 --imp hio
cargo run --profile bench -p hio_bench --example bench -- --list
```

ベンチマークバイナリは `bench` プロファイルでビルド：`panic = "unwind"` が事前コンパイル済み標準ライブラリと一致する一方、`release` プロファイルの `immediate-abort` では `core` の再ビルドが必要。

`--filter` はシーン名、`--imp` は実装名で部分文字列フィルタ、重ね掛け可能。実装を単独実行すると `sample`・`perf` プロファイリングとの組み合わせが容易。`--exact` で両者を全文字列一致に変更：シーン名が兄弟シーンの接頭辞である場合があり（`chan/rt_spsc_b100` とその SC 強制対照 `chan/rt_spsc_b100_sc`）、部分文字列フィルタでは必ず 2 行が同時に選択され、プロセスレベルのカウントを行単位に分解できないため、全文字列一致で単独行を選択するしかない。`--sec` は 1 サンプルの目標秒数を設定、0.001～1 の範囲のみ許容、範囲外はエラー終了でサイレント切り詰めしない；フィルタ後に対象ケースが 0 件の場合も非ゼロ exit code で終了し、より広い `--filter` を使用して再試行する旨を出力

`--out` で指定するレポートファイルはケース 1 件完了ごとに再書き込みされ、1 ケースがハングしても既完了ケースはファイルに残り、カテゴリ別再実行結果とマージ可能；正常終了のみがラウンド完全を意味し、コレクタは依然 exit code とレジストリフィンガープリントで結果の有効性を判定

マルチホスト実機評価（ホストリストは `~/.config/action/bench.js` のエクスポート配列）：

```sh
bunx rs.bench            # 全ホスト
bunx rs.bench -H local   # ローカルのみ
```

ワンクリック評価と文書レンダリング（フィンガープリント検証、SVG アップロード、オフライン再レンダリングを含む）：

```sh
./bench/bench/bench.js                 # 全ホスト
./bench/bench/bench.js --local         # ローカルホストのみ
./bench/bench/bench.js --host n1,sea   # ホスト指定
./bench/bench/bench.js --render --offline
```

各ホストは独立して実行：1台の失敗は他のホストに影響せず、失敗したホストは古い結果でレポートに表示されない；スクリプトはレンダリング完了後に失敗原因を列挙し、非ゼロの終了コードで終了する。

## プロセスレベル証拠

`./tool/perfAudit.js` は定常状態の中央値では回答できない証拠を収集し、出力を `target/perf/<run_id>/<host>/` に固定、終了またはシグナル受信時に一時ディレクトリをクリーンアップ：

```sh
./tool/perfAudit.js hyperfine   # コールドスタート：net/tcp_conn_rate と fs/open_close
./tool/perfAudit.js asm --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js mca --symbol bench::main --package hio_bench --example bench
./tool/perfAudit.js strace --scene net/tcp_conn_rate --imp hio
```

`hyperfine` は `sync; echo 3 > /proc/sys/vm/drop_caches` を `--prepare` として優先使用し、カーネルが拒否した場合はより長いウォームアップにダウングレード；`asm` は `hio --bench audit_atomic` の成果物をビルド後 `objdump` で指定シンボルのマシンコードを抽出（`--package/--bench/--example` で対象を変更可能）；`mca` は同一シンボルを `llvm-mca` に渡してボトルネック表を出力；`strace` で `epoll_wait`/`io_uring_enter`/`read`/`write` 等のシステムコール回数を統計。`--runs` は正整数、`--warmup` は非負整数を検証し、`--symbol` のカンマ区切りフィルタ後には少なくとも 1 シンボルを残すこと；実際に実行したサブコマンドのみ対応出力サブディレクトリを作成。ツールはローカルネイティブコンパイルを前提；リモートホストへの統一路由は未実装で、SSH 経由で対象機上ネイティブ実行可能（`tool/testRun.js` 等の実行ラッパは `perfAudit.js` へ未接続、後続で対応予定）

## 負荷非依存の単位作業量

`./tool/insBench.js` は `perf stat` でシーンがどれだけ作業したかを数え、どれだけ時間を要したかを量るわけではない：隣接プロセス、ターボブースト、クロック上限は `ns_med` を数十 % 押し上げるが、命令数は不変。したがって「変更が本当に省けているか」の判定には本ツールを使用し、「ユーザーがどれくらい待つか」の判定は `ns_med` で

```sh
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --repeat 3
./tool/insBench.js --scene chan/rt_select4_rr --imp hio-chan --base ./target/release/examples/bench
./tool/insBench.js --check
```

`perf stat` はベンチマークプロセス全体をカバー：ウォームアップ、キャリブレーション、計時サンプルが同一行を実行するため、ツールは `hio_bench` のサンプリング構造（`iter`、`lat_iter`、`retry_cnt`）に基づきプロセスが実際に処理した単位数を再構築し、メッセージあたり（またはバイトあたり・操作あたり）の命令数・サイクル数・分岐数・分岐ミスペディクト・L1 ミスに換算。`--repeat` は中央値を取り、反復間の変動係数を出力：同一ビルド内で命令数の変動は通常 1% 以内、セッション跨ぎではキャリブレーション階段の割合差により約 2% の系統的偏差あり得る。`--base` はベースラインと現行バイナリをラウンドごとに交互計測し、単ラウンド順序実行よりドリフト耐性が高い

`--check` で組み込み自己検証を実行。方向性：単型 `TypedSelect` は異種 `Select` より少ない作業量を必ず満たすこと（ローカル 409.7 対 452.0 命令/メッセージ、比 0.907）。既知の收益：セレクタ起動修正の前後バイナリを交互に 3 ラウンド実行、命令数 541–553 から 458–462 に低下（−16.6%）、サイクル数 −19.0%、`ns_med` の −23% と同方向；同一ビルド反復の変動係数 0.02%–1.1%

ベンチマークのフィルタはデフォルトで部分文字列マッチ、カウントはプロセス全体のため、1 回で測定できるのは 1 行のみ：複数行にヒットした場合はツールが自動的に `--exact` に切替えて再試行し、それでも 1 行に絞れない場合のみエラーを出力し、希釈された不正カウントを返さない。`perf_event_paranoid` が過大な場合も同様にエラー終了し、サイレントに 0 を返さない

## 指標

各エントリはまず、一バッチでサンプルウィンドウを満たすまで反復回数をキャリブレーションし、その後15サンプルを計時して、中央値、中央絶対偏差、P05、P95、および単独128回の単一操作プローブから得た P50 / P99 / P999 のテールレイテンシを報告する。単一操作がプラットフォームのクロック粒度より短い場合、プローブは自動的にバッチ内で複数回まとめて計時して換算し、バッチ単位で `lat_iter` に記録することで、ナノ秒級の操作が0に量子化されるのを防ぐ。固定バッチシナリオ（ファイル全体スキャンなど）では単一操作に分割できないため、バッチ全体サンプルの上端テールで代用し、フィールドを完全に維持する（`lat_iter` は0）。スループットは `Work` 単位で出力する：バイト行は帯域幅を、メッセージ行は msg/s を、オペレーション行はバイト速度を捏造しない。サンプルの絶対偏差が中央値の10%を超過するか、P95 が中央値の1.5倍を超過した場合（偶発的なストール）は、最大2組まで再測定し分散の小さい組を採用する。再測定回数は各行に記録し、共有マシンの一時的な占有がサマリーを汚染するのを防ぐ。同一シナリオに複数の hio 実装が登録されている場合、サマリーは其中最も速い1つを採用して最良の競合と比較する。進捗は標準エラーに出力し、標準出力は収集器が読取れるよう純粋な JSON を維持する。

クロスコアブロッキングチャネルシナリオのスレッドスケジューリング権限はOS側にあり、同一ビルドでも安定して2つの異なるウェイクアップモードに落ち得るため、1ラウンドの中央値はそれに伴って倍単位で変動する。2倍未満の差では1ラウンドでの断定は不適切であり、繰り返し収集するか `--sec` を高めてから比較すること。

${ ./bench/detail.md }

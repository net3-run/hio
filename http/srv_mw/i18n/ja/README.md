[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![簡体字中国語](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

[hio_srv](https://atomgit.com/net3/hio/tree/main/srv) の汎用 HTTP ミドルウェア：信頼できるクライアント IP、CORS、リクエストボディサイズ制限、リクエスト処理時間ログ。

ミドルウェアはリクエストヘッダー、接続元、リクエスト属性のみを読み込み、RPC のフレーム分割、デバイス Cookie、認証コードは認識しません。そのため、通常のサーバーサイドアプリケーションと RPC カーネルで同じレイヤーを共有できます。

## 機能

- `RealIp` は `CF-Connecting-IP`、`X-Real-IP`、`X-Forwarded-For` の順に、各ヘッダーの最終項目からクライアントアドレスを解析します。`ip:port` と `[ipv6]:port` をサポートします。明示的に信頼設定を有効にした場合のみプロキシヘッダーを読み込みます。単一値のヘッダーは正確に 1 回出現し、値全体を解析できる必要があります。重複やカンマが含まれる場合は拒否されます。上記の順序で最初に存在するヘッダーのみが解析対象となり、候補となるヘッダーがないか解析できない場合は接続元にフォールバックします。ヘッダーを単独で解析する場合は `RealIp::parse_head` を呼び出します。
- `set_real_ip` は解析済みの `IpAddr` をリクエスト属性に書き込み、`real_ip_of` / `real_ip_of_attr` はそれを読み取り接続元にフォールバックします。`Ip` はアドレスをリクエスト値としてラップします。
- `Cors` は `Access-Control-Request-Method` を含むプリフライトの `OPTIONS` に `204` で応答し、許可されるメソッドとリクエストヘッダーを公開します。通常の `OPTIONS` はそのままルーティングに入ります。`Cors::new` はデフォルトで任意のオリジンを許可し資格情報を付与しないため、レスポンスには `*` が付与され資格情報フィールドは含まれません。資格情報は `with_credential(true)` で明示的に有効にします。有効にするとワイルドカード設定は `*` の代わりにリクエストのオリジンをエコーバックします。リクエストのオリジンに依存するポリシーは、リクエストにオリジンが含まれていなくても常に `Vary: Origin` を送信します。重複した `Origin` は拒否され、プリフライトにもエコーバックにも使用されません。`CorsOrigin` は任意のオリジン、オリジンのエコーバック、固定リストをサポートします。デフォルトのリクエストヘッダーは `content-type` のみを許可し、その他のヘッダーは `allow_header` で明示的に追加します。
- `BodyLimit` は宣言された長さまたは受信済みのリクエストボディが制限を超えた場合に `413` で拒否します。
- `TraceLog` は `log` を介して `hio_srv_mw::trace` ターゲットにメソッド、パス、ステータス、接続元、処理時間を記録します。ターゲットで `Info` が有効になっていない場合は何も測定しません。

## 使用

```rust
use hio::rt::current_net_core;
use hio_srv::{Router, Server};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

fn main() -> hio::IoResult<()> {
  let rt = hio::Runtime::new()?;
  rt.block_on(async {
    let app = Router::new()
      .get("/", || async { "hello" })
      .layer(RealIp::new().trusted())
      // 資格情報付きのオリジンと認証コードヘッダーは明示的に許可する必要があります
      .layer(
        Cors::new()
          .with_origin(CorsOrigin::Echo)
          .with_credential(true)
          .allow_header("c"),
      )
      .layer(BodyLimit::new(1024 * 1024))
      .layer(TraceLog::new());
    Server::on(current_net_core(), "127.0.0.1:8080")?
      .serve(app)
      .await
  })
}
```

これらのレイヤーは `hio_srv` のルーターに直接適用することもできます。

`Ip` はエクストラクタを介して RPC カーネルに接続されます。

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## インターフェース

- `RealIp`：`new`、`trusted`、`with_trusted`、`parse_head`。`Layer` を実装。
- `set_real_ip`、`real_ip_of`、`real_ip_of_attr`：型付きの書き込み・読み込み関数。属性キーは内部定数で、`IpAddr` のみを格納できます。
- `Ip`：`get` と公開されているアドレスフィールド。`hio_api_core::Extract` を実装し、業務関数は `Ext<Ip>` で受け取ります。
- `Cors` と `CorsOrigin`：`new`、`with_origin`、`allow_method`、`allow_header`、`with_credential`、`with_max_age`。
- `BodyLimit`：`new`。
- `TraceLog`：`new`。

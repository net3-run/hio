[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Englisch](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Vereinfachtes Chinesisch](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

Das universelle HTTP-Middleware für [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): vertrauenswürdige Client-IP, CORS, Begrenzung der Request-Body-Größe und Protokollierung der Request-Dauer.

Das Middleware liest lediglich Request-Header, den Verbindungspeer und Request-Attribute. Es kennt weder RPC-Framing noch Geräte-Cookies oder CAPTCHAs, sodass herkömmliche Serveranwendungen und der RPC-Kernel dieselbe Schichtengemeinschaft nutzen können.

## Funktionen

- `RealIp` leitet die Client-Adresse nacheinander aus `CF-Connecting-IP`, `X-Real-IP` und dem letzten Eintrag von `X-Forwarded-For` ab und unterstützt `ip:port` sowie `[ipv6]:port`. Proxy-Header werden nur gelesen, wenn das Vertrauen explizit aktiviert ist; ein Einzelwert-Header muss genau einmal auftreten und vollständig geparst werden – bei Duplikaten oder Kommas wird er abgelehnt. Der erste vorhandene Header in der genannten Reihenfolge wird exklusiv geparst; fehlt ein Kandidaten-Header oder ist er nicht verarbeitbar, wird auf den Verbindungspeer zurückgegriffen. Zur separaten Analyse eines Headers `RealIp::parse_head` aufrufen.
- `set_real_ip` schreibt die bereits geparste `IpAddr` in die Request-Attribute; `real_ip_of` / `real_ip_of_attr` lesen den Wert und greifen bei Fehlen auf den Peer zurück. `Ip` kapselt die Adresse als Request-Wert.
- `Cors` beantwortet Preflight-`OPTIONS` mit `Access-Control-Request-Method` per `204` und gibt die zulässigen Methoden und Header bekannt; gewöhnliche `OPTIONS` durchlaufen die Routing-Schicht wie üblich. `Cors::new` erlaubt standardmäßig jeden Origin ohne Anmeldeinformationen; die Antwort trägt daher `*` und kein Credential-Feld. Anmeldeinformationen werden durch `with_credential(true)` explizit aktiviert – danach spiegelt die Wildcard-Strategie den angeforderten Origin wider, statt `*`. Strategien, die den Origin berücksichtigen, senden stets `Vary: Origin`, auch wenn die Anfrage keinen Origin enthält. Duplizierte `Origin`-Werte werden abgelehnt: weder am Preflight beteiligt noch zurückgespiegelt. `CorsOrigin` unterstützt beliebige Origin, widergespiegelten Origin und eine feste Liste. Standardmäßig ist nur `content-type` als Request-Header erlaubt; weitere Header werden über `allow_header` explizit ergänzt.
- `BodyLimit` lehnt mit `413` ab, wenn die deklarierte Länge oder der bereits empfangene Request-Body das Limit überschreitet.
- `TraceLog` protokolliert über `log` am Ziel `hio_srv_mw::trace` Methode, Pfad, Status, Peer und Dauer. Ist am Ziel `Info` nicht aktiviert, wird nichts gemessen.

## Verwendung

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
      // Origin mit Anmeldeinformationen sowie CAPTCHA-Header müssen explizit freigegeben werden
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

Diese Schichten lassen sich auch direkt an den Router von `hio_srv` anhängen.

`Ip` wird über einen Extractor in den RPC-Kernel eingebunden:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Schnittstellen

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; implementiert `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: typisierte Schreib- und Lesefunktionen; der Attributschlüssel ist eine interne Konstante und kann ausschließlich `IpAddr` speichern.
- `Ip`: `get` sowie öffentliche Adressfelder; implementiert `hio_api_core::Extract`. Geschäftsfunktionen empfangen den Wert als `Ext<Ip>`.
- `Cors` und `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.

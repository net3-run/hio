[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Angielski](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Chiński uproszczony](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

Uniwersalne middleware HTTP dla [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): zaufane adresy IP klientów, CORS, ograniczenie rozmiaru treści żądania oraz logowanie czasu obsługi.

Middleware odczytuje wyłącznie nagłówki żądania, adres sąsiada połączenia oraz atrybuty żądania; nie rozpoznaje fragmentacji RPC, plików cookie urządzeń ani kodów weryfikacyjnych, dzięki czemu zwykłe aplikacje serwerowe i jądro RPC mogą współdzielić ten sam zestaw warstw.

## Funkcje

- `RealIp` kolejno analizuje adres klienta z `CF-Connecting-IP`, `X-Real-IP` oraz ostatniego elementu `X-Forwarded-For`, obsługując formaty `ip:port` i `[ipv6]:port`. Nagłówki proxy są odczytywane tylko po jawnym włączeniu zaufania; nagłówek o pojedynczej wartości musi wystąpić dokładnie raz i zostać przeanalizowany jako całość — powtórzenia lub przecinki powodują odrzucenie. Pierwszy istniejący nagłówek w podanej kolejności jest analizowany jako jedyny; gdy żaden nagłówek nie jest dostępny lub nie można go przeanalizować, jako zapasowe źródło stosowany jest adres sąsiada połączenia. Do niezależnej analizy nagłówka należy wywołać `RealIp::parse_head`.
- `set_real_ip` zapisuje przeanalizowany `IpAddr` w atrybutach żądania, natomiast `real_ip_of` / `real_ip_of_attr` odczytują go z fallbackiem na adres sąsiada. `Ip` opakowuje adres w wartość żądania.
- `Cors` odpowiada kodem `204` na wstępne żądania `OPTIONS` zawierające `Access-Control-Request-Method`, ujawniając dozwolone metody i nagłówki; zwykłe żądania `OPTIONS` są normalnie przekazywane do routingu. `Cors::new` domyślnie zezwala na dowolne źródła bez uwierzytelnienia, dlatego odpowiedź zawiera `*` i nie zawiera pól uwierzytelniających. Uwierzytelnienie należy jawnie włączyć za pomocą `with_credential(true)`; od tego momentu strategia wieloznaczności odzwierciedla źródło żądania zamiast `*`. Strategie oparte na źródle żądania zawsze wysyłają `Vary: Origin`, nawet gdy żądanie nie zawiera źródła. Powtórzone nagłówki `Origin` są odrzucane: nie biorą udziału we wstępnej weryfikacji ani nie są odzwierciedlane. `CorsOrigin` obsługuje dowolne źródła, odzwierciedlanie źródła oraz stałe listy. Domyślnie dozwolony jest wyłącznie nagłówek `content-type`; pozostałe nagłówki należy jawnie dodać za pomocą `allow_header`.
- `BodyLimit` odrzuca żądanie kodem `413`, gdy zadeklarowana długość lub zebrana treść żądania przekracza limit.
- `TraceLog` rejestruje metodę, ścieżkę, status, adres sąsiada i czas obsługi w docelowym punkcie `hio_srv_mw::trace` za pomocą `log`. Jeśli w docelowym punkcie nie włączono poziomu `Info`, nic nie jest mierzone.

## Użycie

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
      // Źródła z uwierzytelnieniem oraz nagłówki kodów weryfikacyjnych wymagają jawnego zezwolenia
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

Te warstwy można również bezpośrednio podłączyć do routera `hio_srv`.

`Ip` integruje się z jądrem RPC za pomocą ekstraktora:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Interfejsy

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`; implementuje `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: funkcje typowanego zapisu i odczytu; klucz atrybutu jest stałą wewnętrzną i może przechowywać wyłącznie `IpAddr`.
- `Ip`: `get` oraz publiczne pole adresu; implementuje `hio_api_core::Extract`, a funkcje biznesowe odbierają go jako `Ext<Ip>`.
- `Cors` i `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.

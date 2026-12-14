[![crates.io](https://img.shields.io/crates/v/hio_srv_mw.svg)](https://crates.io/crates/hio_srv_mw) [![docs.rs](https://img.shields.io/docsrs/hio_srv_mw)](https://docs.rs/crate/hio_srv_mw) [![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![Αγγλικά](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/README.md) [![Κινεζικά (απλουστευμένα)](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/http/srv_mw/i18n/zh/README.md)

# hio_srv_mw

Κοινό διαμεσολαβητικό HTTP για το [hio_srv](https://atomgit.com/net3/hio/tree/main/srv): αξιόπιστη IP πελάτη, CORS, όριο μεγέθους σώματος αιτήματος και καταγραφή χρόνου εκτέλεσης.

Το διαμεσολαβητικό διαβάζει μόνο κεφαλίδες αιτήματος, το απομακρυσμένο άκρο σύνδεσης και χαρακτηριστικά αιτήματος· δεν αναγνωρίζει διαμερίσεις RPC, cookie συσκευής ούτε κωδικούς επαλήθευσης, οπότε οι συμβατικές εφαρμογές διακομιστή και ο πυρήνας RPC μπορούν να μοιράζονται το ίδιο σετ επιπέδων.

## Χαρακτηριστικά

- Το `RealIp` αναλύει διαδοχικά τη διεύθυνση πελάτη από `CF-Connecting-IP`, `X-Real-IP` και το τελευταίο στοιχείο του `X-Forwarded-For`, υποστηρίζοντας `ip:port` και `[ipv6]:port`. Οι κεφαλίδες διαμεσολαβητή διαβάζονται μόνο όταν η εμπιστοσύνη ενεργοποιείται ρητά· μονοτιμικές κεφαλίδες πρέπει να εμφανίζονται ακριβώς μία φορά και να αναλύονται ως ολόκληρη τιμή, επανάληψη ή κόμμα οδηγούν σε απόρριψη. Η πρώτη κεφαλίδα που υπάρχει κατά τη σειρά αποκτά αποκλειστικότητα ανάλυσης· αν δεν υπάρχει υποψήφια ή δεν αναλύεται, υποχωρεί στο απομακρυσμένο άκρο. Για ξεχωριστή ανάλυση κεφαλίδας καλείτε το `RealIp::parse_head`.
- Το `set_real_ip` γράφει την αναλυμένη `IpAddr` στα χαρακτηριστικά αιτήματος, τα `real_ip_of` / `real_ip_of_attr` την διαβάζουν και υποχωρούν στο απομακρυσμένο άκρο. Το `Ip` συσκευάζει τη διεύθυνση ως τιμή αιτήματος.
- Το `Cors` απαντά με `204` στα προκαταρκτικά `OPTIONS` που φέρουν το `Access-Control-Request-Method` και ανακοινώνει τις επιτρεπόμενες μεθόδους και κεφαλίδες· τα συνηθισμένα `OPTIONS` προχωρούν κανονικά στη διαδρομή. Το `Cors::new` επιτρέπει προεπιλεγμένα οποιαδήποτε προέλευση χωρίς διαπιστευτήρια, οπότε η απάντηση φέρει το `*` και δεν περιλαμβάνει πεδία διαπιστευτηρίων· τα διαπιστευτήρια ενεργοποιούνται ρητά με το `with_credential(true)`, οπότε η στρατηγική γενικού χαρακτήρα ανταποδίδει τότε την προέλευση του αιτήματος αντί για το `*`. Οι στρατηγικές που εξαρτώνται από την προέλευση στέλνουν πάντοτε `Vary: Origin`, ακόμα και αν το αίτημα δεν φέρει προέλευση. Επαναλαμβανόμενες τιμές `Origin` απορρίπτονται: ούτε συμμετέχουν στο προκαταρκτικό έλεγχο ούτε ανταποδίδονται. Το `CorsOrigin` υποστηρίζει οποιαδήποτε προέλευση, ανταπόδοση προέλευσης και σταθερή λίστα. Προεπιλεγμένα επιτρέπεται μόνο η κεφαλίδα `content-type`· άλλες κεφαλίδες προστίθενται ρητά μέσω του `allow_header`.
- Το `BodyLimit` απορρίπτει με `413` όταν το δηλωμένο μήκος ή το ήδη παραληφθέν σώμα υπερβαίνει το όριο.
- Το `TraceLog` καταγράφει μέσω του `log` στον στόχο `hio_srv_mw::trace` τη μέθοδο, τη διαδρομή, την κατάσταση, το απομακρυσμένο άκρο και τον χρόνο εκτέλεσης. Αν ο στόχος δεν έχει ενεργοποιήσει το `Info`, δεν μετρά τίποτα.

## Χρήση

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
      // Οι προέλευσεις με διαπιστευτήρια και οι κεφαλίδες κωδικών επαλήθευσης απαιτούν ρητή άδεια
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

Αυτά τα επίπεδα μπορούν επίσης να συνδεθούν απευθείας στον δρομολογητή του `hio_srv`.

Το `Ip` συνδέεται στον πυρήνα RPC μέσω ανασύρτη:

```rust
use hio_api_core::{Ext, Result};

pub async fn who(ip: Ext<hio_srv_mw::Ip>) -> Result<String> {
  Ok(ip.get().to_string())
}
```

## Διασύνδεση

- `RealIp`: `new`, `trusted`, `with_trusted`, `parse_head`, υλοποιεί το `Layer`.
- `set_real_ip`, `real_ip_of`, `real_ip_of_attr`: συναρτήσεις γραφής και ανάγνωσης με τύπο· το κλειδί χαρακτηριστικού είναι εσωτερική σταθερά και δέχεται μόνο `IpAddr`.
- `Ip`: `get`, καθώς και δημόσιο πεδίο διεύθυνσης· υλοποιεί το `hio_api_core::Extract`, οι συναρτήσεις εφαρμογής το λαμβάνουν ως `Ext<Ip>`.
- `Cors` και `CorsOrigin`: `new`, `with_origin`, `allow_method`, `allow_header`, `with_credential`, `with_max_age`.
- `BodyLimit`: `new`.
- `TraceLog`: `new`.

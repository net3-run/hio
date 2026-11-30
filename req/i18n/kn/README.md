[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio ನಲ್ಲಿನ ಧ್ಯೇಯಸ್ಥಳೀಯ HTTP ಗ್ರಾಹಕ.

ಇದು URL ಮತ್ತು ಸಂಪರ್ಕ ಪೂಲ್, HTTP/1.1 ಸಂದೇಶಗಳು, HTTP/2 ಬಹು-ಮಾರ್ಗ, HPACK, DNS, TLS ಹಾಗೂ JSON ಅನ್ನು ಒಂದೇ ಪದರದಲ್ಲಿ ಆವರಿಸುತ್ತದೆ, ಆದರೆ ಪ್ರತಿ ಘಟಕ ಪರಸ್ಪರ ಸ್ವತಂತ್ರ: ಪ್ರತಿ ಸಂಪರ್ಕ ಒಂದೇ ನ್ಯೂಸ್‌ಗೆ ಸೇರುತ್ತದೆ, ಸ್ಥಿತಿಯನ್ನು `Rc`, `RefCell`, `Cell` ನಿರ್ವಹಿಸುತ್ತವೆ, ಉಷ್ಣ ಮಾರ್ಗದಲ್ಲಿ ತಾಲುಗಳು ಮತ್ತು ಪರಮಾಣು ಕಾರ್ಯಗಳಿಲ್ಲ.

ಮೇಲಿನ ಪದರ ಸಾಮಾನ್ಯ ಗ್ರಾಹಕದಂತೆ `get`, `post` ಮತ್ತು `.await` ಬರೆಯಬಹುದು; ಕೆಳಪದರದಲ್ಲಿ ಏಕ-ನ್ಯೂಸ್ ಸಂಪರ್ಕ ಪೂಲ್ ಮತ್ತು ಬಹು-ಮಾರ್ಗ ಸಂಪರ್ಕಗಳನ್ನು ಪುನರ್ಬಳಕೆ ಮಾಡಲಾಗುತ್ತದೆ; ಮಧ್ಯವರ್ತಕಗಳನ್ನು Rust 2024ನಿ `AsyncFn` ಮೂಲಕ ಸಂಯೋಜಿಸಲಾಗುತ್ತದೆ, ಇಡೀ ಸರಪಳಿ ಕಂಪೈಲ್-ಸಮಯದಲ್ಲಿ ಏಕರೂಪಗೊಳಿಸಲಾಗುತ್ತದೆ, `Box<dyn ...>` ಉತ್ಪತ್ತಿಯಾಗುವುದಿಲ್ಲ.

## ಮುಖ್ಯ ಲಕ್ಷಣಗಳು

- ಏಕ-ನ್ಯೂಸ್ ತಾಲು-ರಹಿತ: ಸಂಪರ್ಕ ಪೂಲ್, ಸ್ಟ್ರೀಮ್ ಕೋಷ್ಟಕ, ಹರಿವು ವಿಂಡೋ — ಎಲ್ಲವೂ ಧ್ಯೇಯ ಸ್ವಾಮ್ಯತೆಯ ಆಧಾರದ ಮೇಲೆ ಮಾಡೆಲ್ ಮಾಡಲ್ಪಟ್ಟಿವೆ, ನ್ಯೂಸ್‌ಗಳ ನಡುವೆ ಹಂಚಿಕೊಳ್ಳಲಾಗುವುದಿಲ್ಲ.
- ಸಂಪರ್ಕ ಪುನರ್ಬಳಕೆ: HTTP/1.1 ನಿರ್ಬಳಕೆ ಸಂಪರ್ಕಗಳನ್ನು ಸೈಟ್‌ನ ಆಧಾರದ ಮೇಲೆ ಸಂಗ್ರಹಿಸಲಾಗುತ್ತದೆ; `keep-alive` ಪ್ರತಿಕ್ರಿಯೆ ಖಾಲಿಯಾದ ನಂತರ ಸ್ವಯಂ ಪೂಲಿಗೆ ಮರಳುತ್ತದೆ; HTTP/2 ಸಂಪರ್ಕಗಳು ಸೈಟ್‌ನ ಆಧಾರದ ಮೇಲೆ ನಿರಂತರವಾಗಿ ಇದ್ದು ಪುನರ್ಬಳಕೆಯಾಗುತ್ತವೆ.
- ಪ್ರೋಟೋಕಾಲ್ ಸ್ವಯಂ ಸರಿಹೊಂದುವಿಕೆ: TLS `AlpnPolicy` ಅನುಸರಿಸಿ `h2` ಮತ್ತು `http/1.1` ಅನ್ನು ನೀಡುತ್ತದೆ; ಕೈಗಾಟದ ನಂತರ `alpn_protocol` ಆಧಾರದ ಮೇಲೆ ಬಹು-ಮಾರ್ಗ ಅಥವಾ ಸಂದೇಶ ಸಂಪರ್ಕ ಆಯ್ಕೆ ಮಾಡಲಾಗುತ್ತದೆ; ಸ್ಪಷ್ಟ ಪಠ್ಯದಲ್ಲಿ HTTP/2 ಪೂರ್ವಜ್ಞಾನವನ್ನು ನೇರವಾಗಿ ಬಳಸಬಹುದು.
- ಶೂನ್ಯ-ನಕಲ ಅಪ್‌ಲೋಡ್: `.body_file(file, offset, len)` ಸ್ಪಷ್ಟ ಪಠ್ಯ ಅಥವಾ ಕರ್ನಲ್-ಅನ್‌ಲೋಡ್ ಮಾಡಲಾದ ಸಂಪರ್ಕಗಳಲ್ಲಿ `send_file` ಮೂಲಕ ಚಲಿಸುತ್ತದೆ; ಯೂಸರ್-ಸ್ಟೇಟ್ TLS ಮೇಲೆ ಸ್ವಯಂcripted ಅಸಾಬ್ಬಾಹಿಸಿತ ಓದು-ಬರಹಕ್ಕೆ ಮರಳುತ್ತದೆ, ಎಂದಿಗೂ ನಮೂದಿಕೆ ರಕ್ಷನೆಯನ್ನು ಬಿಳಿಸುವುದಿಲ್ಲ.
- ಶೂನ್ಯ-ನಕಲ ಸ್ವೀಕರಣ: HTTP/2ರ `chunk_managed` ಪೂಲ್ ಮಾಡಲಾದ ಫ್ರೇಮ್ ಬ್ಲಾಕ್‌ಗಳನ್ನು ನೇರವಾಗಿ ಹಿಂತಿರುತ್ತದೆ; HTTP/1.1 ಸಂಪರ್ಕದಿಂದ ಓದುವ ವಿಂಡೋದ ನಕಲವನ್ನು ತಕ್ಷಣವೇ ಪೂಲಿಗೆ ಮರಳಿಸುತ್ತದೆ.
- ಏಕರೂಪಕರಣ ಮಧ್ಯವರ್ತಕ: `AsyncFn`, `Next`, `pipe` ಮತ್ತು `Middleware` ಶೂನ್ಯ-ಬಾಕ್ಸಿಂಗ್ ಪೈಪ್‌ಲೈನ್ ರಚಿಸುತ್ತವೆ; ಪುನರಾವರ್ತನೆ, ಸಮಯ-ಮಿತಿ ಮತ್ತು ಆಧಿಕೃತ ಮುಖ್ಯಭಾಗಗಳು ಕಂಪೈಲ್-ಸಮಯದಲ್ಲಿ ಇನ್‌ಲೈನ್ ಆಗುತ್ತವೆ.
- ಕಠಿಣ ಸಂದೇಶ ರಕ್ಷಣೆ: ವಿರೋಧಾಭಾಸದ `Content-Length`, `Transfer-Encoding` ಮತ್ತು `Content-Length` ಒಟ್ಟಿಗಿರುವುದು, obs-fold ಇತ್ಯಾದಿ ಪ್ರಾರ್ಥನೆ-ದುಷ್ಕರ್ಮ ಸಂಭವಗಳು — ಎಲ್ಲವನ್ನೂ ತಿರಸ್ಕರಿಸಲಾಗುತ್ತದೆ.
- ಆಯ್ಕೆ JSON: `json` ಗುಣಲಕ್ಷಣ ಸಕ್ರಿಯಗೊಳಿಸಿದಾಗ ಮಾತ್ರ `sonic-rs` ಪರಿಚಯಿಸಲಾಗುತ್ತದೆ; ಡೀಫಾಲ್ಟ್ ನಿರ್ಮಾಣದಲ್ಲಿ JSON ಅವಲಂಬನೆ ಇಲ್ಲ.

## ತ್ವರಿತ ಆರಂಭ

ಕೆಳಗಿನ ಉದಾಹರಣೆ `examples/req_basic.rs` ಗೆ ಅನುರೂಪ; ಸ್ಥಿರ ಸಿಮ್ಯುಲೇಶನ್ ಹಿಂಭಾಗದಲ್ಲಿ ಕೀಪ್-ಆಲ್ವ್ ಸರ್ವರ್‌ನನ್ನು ಪ್ರಾರಂಭಿಸಿ, ಪುನರಾವರ್ತನೆ ಮಧ್ಯವರ್ತಕ, ಆಧಿಕೃತ ಮುಖ್ಯಭಾಗ ಮಧ್ಯವರ್ತಕ, ಧ್ಯೇಯಸ್ಥಳೀಯ `get`/`post` ಮತ್ತು `into_buf` ಅನ್ನು ಕ್ರಮವಾಗಿ ಪ್ರದರ್ಶಿಸಲಾಗಿದೆ.

```rust
//! ಸ್ಥಿರ ಸಿಮ್ಯುಲೇಶನ್ ಹಿಂಭಾಗದ ಮೇಲೆ ನಡೆಯುವ HTTP/1.1 ಪ್ರದರ್ಶನ.
//!
//! ಕಾರ್ಯಕ್ರಮವು ಮೊದಲು ಪ್ರಕ್ರಿಯೆಯ ಒಳಗೆ ಕೀಪ್-ಆಲ್ವ್ ಸರ್ವರ್ ಪ್ರಾರಂಭಿಸುತ್ತದೆ; ಮೊದಲ ಪ್ರತಿಕ್ರಿಯೆಯನ್ನು ಉದ್ದೇಶಪೂರ್ವಕವಾಗಿ ಕಡಿತಗೊಳಿಸಿ ಪುನರಾವರ್ತನೆ ಮಧ್ಯವರ್ತಕಕ್ಕೆ ಕಾರ್ಯದ ಅವಕಾಶ ಕೊಡುತ್ತದೆ,
//! ನಂತರ ಪ್ರತ್ಯೇಕವಾಗಿ ಪ್ರಕಾರ-ಸಹಿತ ಗ್ರಾಹಕ ಮತ್ತು ಧ್ಯೇಯಸ್ಥಳೀಯ ಸುಲಭ ಕಾರ್ಯಗಳ ಮೂಲಕ ಪ್ರಾರ್ಥನೆಗಳನ್ನು ಕಳುಹಿಸುತ್ತದೆ.
//! ಇಡೀ ಪ್ರಕ್ರಿಯೆಯಲ್ಲಿ ನಿಜವಾದ ಸಾಕೆಟ್‌ಗಳನ್ನು ಸ್ಪರ್ಶಿಸುವುದಿಲ್ಲ; ಆದ್ದರಿಂದ ಯಾವುದೇ ಪ್ಲಾಟ್‌ಫಾರ್ಮ್‌ನಲ್ಲಿ ತಕ್ಷಣ ಪೂರ್ಣಗೊಳಿಸಬಹುದು.

use std::{
  cell::Cell,
  io::{Error as IoError, ErrorKind, Result as IoResult},
  net::Ipv4Addr,
  rc::Rc,
  time::Duration,
};

use hio_buf::{LocalBuf, LocalBufMut, WriteRentExt};
use hio_exec::{Executor, spawn_local};
use hio_mock::MockDriver;
use hio_net::NetCore;
use hio_req::{
  ClientBuilder, RetryCfg, bearer_auth_mid, get, header_mid, install_default_client, post,
  retry_mid,
};
use hio_tcp::TcpListener;
use hio_trait::{AsyncReadRent, AsyncWriteRent, Clock, DriverCfg};

/// ಪ್ರದರ್ಶನ ಸರ್ವರ್ ಒಂದೇ ಬಾರಿ ಓದುವ ಗರಿಷ್ಠ ಬೈಟ್‌ಗಳ ಸಂಖ್ಯೆ.
const READ_CHUNK: usize = 4096;

/// ಸಂಪರ್ಕ ಸಾಮಾನ್ಯವಾದ ನಂತರ ಸರ್ವರ್ ಹಿಂತಿರುಗಿಸುವ ಪ್ರತಿಕ್ರಿಯೆ ಉದರ.
const BODY: &[u8] = b"hello from hio_req";

fn main() {
  let (driver, _wake) = MockDriver::new(&DriverCfg::new()).expect("mock driver");
  let core = NetCore::new(Rc::clone(&driver));
  let exec = Executor::with_driver_clock(Rc::clone(&driver));
  exec.block_on(async move {
    let listener = TcpListener::bind(core.clone(), (Ipv4Addr::LOCALHOST, 0)).expect("bind");
    let addr = listener.local_addr().expect("listener address");
    let first = Rc::new(Cell::new(true));
    let _server = spawn_local(async move {
      loop {
        let Ok((stream, _peer)) = listener.accept().await else {
          return;
        };
        let flag = Rc::clone(&first);
        drop(spawn_local(serve(stream, flag)));
      }
    });

    let clock: Rc<dyn Clock> = Rc::clone(&driver) as Rc<dyn Clock>;
    let client = ClientBuilder::new(Rc::clone(&driver))
      .with_clock(clock)
      .build()
      .expect("client");
    let url = format!("http://127.0.0.1:{}/demo", addr.port());

    // ಮೊದಲ ಪ್ರಾರ್ಥನೆ ಕಡಿತಗೊಳಿಸಲಾದ ಪ್ರತಿಕ್ರಿಯೆಗೆ ಅಡ್ಡ ಹಾಕುತ್ತದೆ; ಪುನರಾವರ್ತನೆ ಮಧ್ಯವರ್ತಕ ಮತ್ತೊಂದು ಸಂಪರ್ಕ ತೆರೆದು ಯಶಸ್ವಿಯಾಗುತ್ತದೆ.
    let resp = client
      .get(url.clone())
      .send_with(retry_mid(
        RetryCfg::new().with_delay(Duration::from_millis(1)),
      ))
      .await
      .expect("retried request");
    println!("retry status: {}", resp.status());
    let body = resp.into_buf().await.expect("retry body");
    println!("retry body: {}", String::from_utf8_lossy(body.as_slice()));

    // ಮುಖ್ಯಭಾಗ ಮಧ್ಯವರ್ತಕ ಸಾಮಾನ್ಯ ಪ್ರಾರ್ಥನೆಗೆ ಒಂದು ಕ್ಷೇತ್ರವನ್ನು ಚುಚ್ಚುತ್ತದೆ.
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // ಸುಲಭ ಮಾರ್ಗ ಧ್ಯೇಯಸ್ಥಳೀಯ ಡೀಫಾಲ್ಟ್ ಗ್ರಾಹಕವನ್ನು ಬಳಸುತ್ತದೆ.
    install_default_client(client);
    let body = get(url.clone())
      .header("x-demo", "convenience")
      .send()
      .await
      .expect("default get")
      .into_buf()
      .expect("default body");
    println!("default get: {}", String::from_utf8_lossy(body.as_slice()));

    let body = post(url)
      .body_buf(b"payload".as_slice())
      .send()
      .await
      .expect("default post")
      .into_buf()
      .expect("default post body");
    println!("default post: {}", String::from_utf8_lossy(body.as_slice()));

    // ಮಧ್ಯವರ್ತಕ ನಿರ್ಮಾತಾ ಕಾರ್ಯಕೇಂದ್ರಗಳೇ ಸಾಮಾನ್ಯ ಮೌಲ್ಯಗಳು; ಈ ಸಾಲು ಗ್ರಾಹಕವನ್ನು ಹೊಂದಿಸದೆಯೂ ಮುಖ್ಯಭಾಗ ಸಹಾಯಕ ಮೌಲ್ಯ ನಿರ್ಮಿಸಬಹುದೆಂದು ಮಾತ್ರ ಪ್ರದರ್ಶಿಸುತ್ತದೆ.
    let _mid = header_mid("x-example", "value");
  });
}

/// ಹೆಚ್ಚಿನ ಬೈಟ್‌ಗಳನ್ನು ಓದು `buf` ಗೆ ಬರೆಯುತ್ತದೆ; ಇನ್‌ಪುಟ್ ಮುಗಿದಾಗ `false` ಹಿಂತಿರುತ್ತದೆ.
async fn fill<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> bool {
  let chunk = LocalBufMut::with_cap(READ_CHUNK);
  let (res, chunk) = stream.read(chunk).await;
  match res {
    Ok(0) => false,
    Ok(cnt) => {
      buf.extend_from_slice(&chunk.as_slice()[..cnt]);
      true
    }
    Err(_) => false,
  }
}

/// ಒಂದು ಪ್ರಾರ್ಥನೆ ಮುಖ್ಯಭಾಗವನ್ನು ಓದಿ ಅದರ ಉದ್ದ ಹಿಂತಿರುತ್ತದೆ.
async fn read_head<S: AsyncReadRent>(stream: &mut S, buf: &mut Vec<u8>) -> IoResult<usize> {
  loop {
    if let Some(pos) = buf.windows(4).position(|win| win == b"\r\n\r\n") {
      return Ok(pos + 4);
    }
    if !fill(stream, buf).await {
      return Err(IoError::from(ErrorKind::UnexpectedEof));
    }
  }
}

/// ಕೀಪ್-ಆಲ್ವ್ ಪ್ರಾರ್ಥನೆಗಳಿಗೆ ಸೇವೆ ನೀಡುತ್ತದೆ; ಮೊದಲ ಪ್ರತಿಕ್ರಿಯೆ ಉದ್ದೇಶಪೂರ್ವಕವಾಗಿ ಕಡಿತಗೊಳಿಸಲಾಗಿದೆ.
async fn serve<S: AsyncReadRent + AsyncWriteRent>(mut stream: S, first: Rc<Cell<bool>>) {
  let mut buf = Vec::new();
  loop {
    let Ok(head_end) = read_head(&mut stream, &mut buf).await else {
      return;
    };
    buf.drain(..head_end);
    if first.replace(false) {
      let _ = stream
        .write_all(LocalBuf::from_static(b"HTTP/1.1 200 OK\r\nContent-Len"))
        .await;
      return;
    }
    let mut out = format!(
      "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nX-Demo: yes\r\n\r\n",
      BODY.len()
    )
    .into_bytes();
    out.extend_from_slice(BODY);
    if stream
      .write_all(LocalBuf::copy_from_slice(&out))
      .await
      .0
      .is_err()
    {
      return;
    }
    let _ = stream.flush().await;
  }
}
```

## ಗುಣಲಕ್ಷಣ ಟೂಗ್ಲುಗಳು

ಡೀಫಾಲ್ಟ್‌ನಲ್ಲಿ ಯಾವುದೇ ಆಯ್ಕೆ ಅಂಶ-ಅವಲಂಬನೆ ಸಕ್ರಿಯಗೊಳಿಸಲ್ಪಟ್ಟಿಲ್ಲ.

- `json`: `sonic-rs` ಕೋಡ್/ಡಿಕೋಡ್ ಸಕ್ರಿಯಗೊಳಿಸಿ, `.json_body()`, `Response::json()` ಮತ್ತು `DefaultResponse::json()` ಸೇರಿಸಲಾಗುತ್ತದೆ.
- `tls`: `hio_tls` ಮತ್ತು `rustls` ಸಕ್ರಿಯಗೊಳಿಸಿ, HTTPS, ALPN ಸರಿಹೊಂದುವಿಕೆ ಮತ್ತು `ClientBuilder::with_tls_cfg` ಸೇರಿಸಲಾಗುತ್ತದೆ.
- `ktls`: `tls` ಮೇಲೆ TLS ನಮೂದಿಕೆ ಪದರವನ್ನು Linux ಕರ್ನಲ್‌ಗೆ ವರ್ಗಾಯಿಸುತ್ತದೆ; ಕೈಗಾಟದ ನಂತರ ಸಂಪರ್ಕಗಳು ಯೂಸರ್-ಸ್ಟೇಟ್ TLS ಸ್ಥಿತಿಯನ್ನು ಅಕ್ರಮಿಸುವುದಿಲ್ಲ; ಕರ್ನಲ್‌ನಲ್ಲಿ `tls` ಮಾಡ್ಯುಲ್ ಲೋಡ್ ಆಗದಿದ್ದರೆ ಸ್ವಯಂcripted ಯೂಸರ್-ಸ್ಟೇಟ್‌ಗೆ ಮರಳುತ್ತದೆ.

`Cargo.toml` ನ ಅಂಶ ಕ್ಷೇತ್ರಗಳಲ್ಲಿ ಅಗತ್ಯ ಪ್ರಕಾರ ತೆರೆಯಿರಿ; ಉದಾಹರಣೆಗೆ JSON ಮತ್ತು TLS ಎರಡನ್ನೂ ಒಟ್ಟಿಗೆ ಸಕ್ರಿಯಗೊಳಿಸಲು: `features = ["json", "tls"]`.

## ಗ್ರಾಹಕ

`ClientBuilder::new(driver)` ಒಂದು ಡ್ರೈವರ್‌ನನ್ನು ಸ್ವೀಕರಿಸುತ್ತದೆ; ನಿರ್ಮಾಣದ ನಂತರ ಕ್ಲೋನ್ ಮಾಡಬಹುದಾದ `Client` ಸಿಗುತ್ತದೆ. ಕ್ಲೋನಿಂಗ್ ಒಮ್ಮೆ ಮಾತ್ರ ಉಲ್ಲೇಖ ಎಣಿಕೆಯನ್ನು ಹೆಚ್ಚಿಸುತ್ತದೆ; ಎಲ್ಲಾ ಹೊಳೆಗಳು ಸಂಪರ್ಕ ಪೂಲ್, ಪರಸ್ಪರ್ಕ ಮತ್ತು TLS ಸಂರಚನೆಯನ್ನು ಹಂಚಿಕೊಳ್ಳುತ್ತವೆ.

ಸಾಮಾನ್ಯ ಸಂರಚನೆಗಳು:

- `with_timeout(Duration)`: ಇಡೀ ಪ್ರಾರ್ಥನೆಯ ಡೀಫಾಲ್ಟ್ ಮಿತಿ; `.timeout()` ಪ್ರಾರ್ಥನೆ-ಪ್ರಾರ್ಥನೆ ಆಧಾರದ ಮೇಲೆ ಓವರ್‌ರೈಡ್ ಮಾಡಬಹುದು.
- `with_pool_cfg(PoolCfg)`: ಪ್ರತಿ ಸೈಟ್‌ಗೆ ಮತ್ತು ಒಟ್ಟಿಗೆ ನಿರ್ಬಳಕೆ ಸಂಪರ್ಕ ಗರಿಷ್ಠ ಮಿತಿ, ನಿರ್ಬಳಕೆ ಜೀವಿತ ಕಾಲ.
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` ಅಥವಾ `H2PriorKnowledge`.
- `with_default_header(name, value)`: ಪ್ರಾರ್ಥನೆಗೆ ಆ ಕ್ಷೇತ್ರ ಕಾಣದಿದ್ದರೆ ಚುಚ್ಚುತ್ತದೆ.
- `with_max_redirect(u32)`: ಡೀಫಾಲ್ಟ್ 5; 0 ಗೆ ಹೊಂದಿಸಿದರೆ ರೀಡೈರೆಕ್ಟ್‌ಗಳನ್ನು ಅನುಸರಿಸುವುದಿಲ್ಲ.
- `with_resolver(Resolver)`: ಡೀಫಾಲ್ಟ್ DNS ಪರಸ್ಪರ್ಕವನ್ನು ಬದಲಾಯಿಸುತ್ತದೆ.
- `with_clock(Rc<dyn Clock>)`: ನಿರ್ಬಳಕೆ ಟೈಮ್‌ಸ್ಟ್ಯಾಂಪ್‌ಗೆ ಬಳಸುವ ಘಡಿಯನ್ನು ಬದಲಾಯಿಸುತ್ತದೆ; ಸ್ಥಿರ ಪರೀಕ್ಷೆಗಳಲ್ಲಿ ಸಿಮ್ಯುಲೇಶನ್ ಡ್ರೈವರ್ ತಲುಪಿಸಲಾಗುತ್ತದೆ.
- `with_tls_cfg(ClientConfig)`: ಕರೆಯುವವರ ನಿರ್ಮಿಸಿದ rustls ಸಂರಚನೆಯನ್ನು ಬಳಸುತ್ತದೆ; ನಿರ್ಮಾಣ ಸಮಯದಲ್ಲಿ `alpn_protocols` ಓವರ್‌ರೈಡ್ ಮಾಡಿ ಟ್ರಾಫಿಕ್ ಕೀ ಸ್ವರೂಪ ಸಕ್ರಿಯಗೊಳಿಸಲಾಗುತ್ತದೆ.
- `with_root_cert(der)`: ಡೀಫಾಲ್ಟ್ ಸಂರಚನೆಗೆ ಒಂದು DER ವಿಶ್ವಾಸ-ಆಧಾರವನ್ನು ಸೇರಿಸುತ್ತದೆ.

ಡೀಫಾಲ್ಟ್ TLS ಸಂರಚನೆಯ ಮೂಲ ಪೂರ್ಟ್ ಸಂಪೂರ್ಣ ಖಾಲಿ; HTTPS ಗೆ ಸ್ಪಷ್ಟವಾಗಿ ವಿಶ್ವಾಸ-ಆಧಾರ ಅಥವಾ ಪೂರ್ಣ ಸಂರಚನೆ ನೀಡಬೇಕು, ಇಲ್ಲದಿದ್ದರೆ ಸರ್ವರ್ ಪೂರ್ಟ್ ಪರಿಶೀಲನೆ ಸಾಧ್ಯವಿಲ್ಲ ಎಂದು ಕೈಗಾಟ ವಿಫಲವಾಗುತ್ತದೆ.

```rust
// system_root_li() ಪ್ಲಾಟ್‌ಫಾರ್ಮ್ ಪೂರ್ಟ್ ಗುಬ್ಬಿಯನ್ನು ಓದಿ, CertificateDer ಪಟ್ಟಿ ಹಿಂತಿರುತ್ತದೆ.
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// .with_root_cert(der) ಮಾತ್ರ ಕರೆಯಿರಿ ಏಕ-ವಿಶ್ವಾಸ-ಆಧಾರವನ್ನು ಸೇರಿಸಬಹುದು.
let client = hio_req::ClientBuilder::new(driver.clone())
  .with_timeout(std::time::Duration::from_secs(30))
  .with_tls_cfg(tls_cfg)
  .build()?;

let resp = client
  .post("https://example.com/api")
  .header("accept", "application/json")
  .body_buf(b"payload".as_slice())
  .send()
  .await?;
```

`Client` `get`, `post`, `put`, `delete`, `head` ಮತ್ತು `request(method, url)` ಅನ್ನು ನೀಡುತ್ತದೆ. `RequestBuilder` ನ ಕಾರ್ಯಗಳು ಎಲ್ಲಾ ಶ್ರೇಣಿ-ಸುರುಳಿಯ:

- `header(name, value)`: ಕ್ಷೇತ್ರವನ್ನು ಸೇರಿಸುತ್ತದೆ; ಹೆಸರು ಏಕರೂಪವಾಗಿ ಕೆಳ ಅಕ್ಷರಗಳಿಗೆ ಪರಿವರ್ತಿಸಲಾಗುತ್ತದೆ.
- `body_buf(impl IoBuf)`: ಕಂಡುಬರುವ ಮುನುಡಿಗಳನ್ನು ಒಳ-ಉದರಕ್ಕೆ ನಕಲ ಮಾಡುತ್ತದೆ.
- `body_local(LocalBuf)`: ಒಳ ಉದರವನ್ನು ನೇರವಾಗಿ ಹಸ್ತಾಂತರಿಸುತ್ತದೆ; ನಕಲ ಮಾಡುವುದಿಲ್ಲ.
- `body_file(file, offset, len)`: ಫೈಲ್ ಪ್ರದೇಶವನ್ನು ಪ್ರಾರ್ಥನೆ ಉದರವಾಗಿ ಬಳಸುತ್ತದೆ.
- `timeout(Duration)`: ಈ ಪ್ರಾರ್ಥನೆಯ ಮಿತಿಯನ್ನು ಓವರ್‌ರೈಡ್ ಮಾಡುತ್ತದೆ.
- `json_body(&T)`: JSON ಉದರಕ್ಕೆ ಸರಮಾಪನಗೊಳಿಸಿ ಕಂಟೆಂಟ್ ಪ್ರಕಾರ ಕೊಡುತ್ತದೆ.
- `send()`: ಡೀಫಾಲ್ಟ್ ಪೈಪ್ ಮೂಲಕ ಕಳುಹಿಸುತ್ತದೆ.
- `send_with(mid)`: `Client::execute` ಹೊರಗೆ ಮತ್ತೊಂದು ಮಧ್ಯವರ್ತಕ ಪದರವನ್ನು ಸುತ್ತಿಕೊಳ್ಳುತ್ತದೆ.
- `into_request()`: URL ಮಾತ್ರ ಪರಸ್ಪರ್ಕಿಸಿ `Request` ಹಿಂತಿರುತ್ತದೆ; ಸ್ವಯಂcripted ಸೇವಾ ಸಂಯೋಜನೆಗೆ ಸುಲಭ.

`Response` ಈ ಕೆಳಗಿನವನ್ನು ತೋರಿಸುತ್ತದೆ:

- `status()`: `StatusCode`; `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` ಮತ್ತು `is_informational()` ಸಹಿತ.
- `header(name)`: ಹೆಸರಿನ ಆಧಾರದ ಮೇಲೆ ಮೊದಲ ಕ್ಷೇತ್ರವನ್ನು ಹುಡುಕುತ್ತದೆ; ಅಕ್ಷರ-ಗಾತ್ರ ನಿರೋಡ್.
- `header_li()`: ರೇ-ಅನುಕ್ರಮದಲ್ಲಿ ಎಲ್ಲಾ ಕ್ಷೇತ್ರ ನೋಟಗಳನ್ನು ಹಿಂತಿರುತ್ತದೆ.
- `chunk_managed()`: ಮುಂದಿನ `LocalBuf` ಛೇದವನ್ನು ಹಿಂತಿರುತ್ತದೆ; ಮುಗಿದಾಗ `None` ಹಿಂತಿರುತ್ತದೆ.
- `into_buf()`: ಅವಶಿಷ್ಠ ಪ್ರತಿಕ್ರಿಯೆ ಉದರವನ್ನು ಒಂದು `LocalBuf` ಗೆ ಒಗುರಿಸುತ್ತದೆ.
- `json::<T>()`: ಅವಶಿಷ್ಠ ಪ್ರತಿಕ್ರಿಯೆ ಉದರವನ್ನು JSON ಮೂಲಕ ಮರುಘಟಿಸುತ್ತದೆ.

ಪ್ರಾರ್ಥನೆ ಉದರ ಮತ್ತು ಸ್ಥಿತಿ-ಕೋಡ್ ಪ್ರಕಾರಗಳು ಕ್ರಮವಾಗಿ `Body`, `Method`, `StatusCode` ಮತ್ತು `HeaderPair`; `Method::custom` RFC 9110ನ ಟೋಕನ್ ವ್ಯುತ್ಪತ್ತಿಯ ಪ್ರಕಾರ ಕಸ್ಟಮ್ ವಿಧಾನಗಳನ್ನು ಪರಿಶೀಲಿಸುತ್ತದೆ.

## ಮಧ್ಯವರ್ತಕ

ಮಧ್ಯವರ್ತಕಗಳು `AsyncFn` ಆಧಾರದ ಮೇಲೆ: ಸೇವೆ ಯಾವುದೇ `AsyncFn(Request) -> Result<Response>`; ಮಧ್ಯವರ್ತಕ `AsyncFn(Request, Next<&S>) -> Result<Response>`. `pipe` ಇವೆರಡನ್ನು ಸಂಯೋಜಿಸುತ್ತದೆ; `Middleware` ಸಂಯೋಜಿತ ಫಲಿತಾಂಶವನ್ನು ಮತ್ತೆ ಪ್ಯಾಕಿಂಗ್ ಮಾಡುತ್ತದೆ; ಇಡೀ ಸರಪಳಿಯಲ್ಲಿ ಡೈನಾಮಿಕ್ ವಿತರಣೆ ಇಲ್ಲ.

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

ಸಂರಚನೆ ಒಳಗಡೆ ಇಡಲು ಬೇಕಾದ ಮಧ್ಯವರ್ತಕಗಳಿಗೆ `Mid` ಫಲಕಿಸಲಾಗುತ್ತದೆ: ಅದರ `run` ವಿಧಾನ ಒಳ ಸೇವೆಯನ್ನು ಜೆನರಿಕ್ ನ್ಯಾಡಾ ಮೌಲ್ಯವಾಗಿ ಒಪ್ಪಿಕೊಳ್ಳುತ್ತದೆ; ಆದ್ದರಿಂದ ಸಹಾಯಕ ಕಾರ್ಯಗಳು ನಿರ್ದಿಷ್ಟ ಸೇವಾ ಪ್ರಕಾರವನ್ನು ಹೆಸರಿಸಬೇಕಾಗಿಲ್ಲ, ಇನ್ನೂ ಸಂಪೂರ್ಣವಾಗಿ ಏಕರೂಪಗೊಳಿಸಲ್ಪಟ್ಟಿರುತ್ತದೆ.

- `retry_mid(RetryCfg)`: ಶಕ್ತಿ-ಸಮಾನ ವಿಧಾನಗಳನ್ನು ಮಾತ್ರ ಮರುಪರೀಕ್ಷಿಸುತ್ತದೆ; ಡೀಫಾಲ್ಟ್ ಎರಡು ಬಾರಿ ಮರುಪರೀಕ್ಷೆ. `RetryCfg` `with_max_retry`, `with_delay`, `with_backoff` ಮತ್ತು `with_retry_if` ಅನ್ನು ಬೆಂಬಲಿಸುತ್ತದೆ; ಒಳನಿರ್ಮಿತ ನಿರ್ಣಯಗಳು `UnexpectedEof`, ಸಂಪರ್ಕ ಮರುಹೊಡೆತ, ಲೈನ್ ಪಂಚ್ ಮತ್ತು ಸಮಯ-ಮಿತಿಯನ್ನು ಆವರಿಸುತ್ತವೆ. ಪ್ರತಿಕ್ರಿಯೆ ಉದರ ಮರು-ಪ್ರಸಾರಿಸಲಾಗದ ಪ್ರಾರ್ಥನೆಗಳು (ತೆರೆದ ಫೈಲ್ ಇತ್ಯಾದಿ) ಮರುಪರೀಕ್ಷಿಸಲ್ಪಡುವುದಿಲ್ಲ.
- `timeout_mid(Duration)`: ಏಕ-ಪ್ರಯತ್ನ ಮಿತಿ; ಸಮಯ-ಮಿತಿ ಹಾದ್ದರಲ್ಲಿ `ReqError::Timeout` ಹಿಂತಿರುತ್ತದೆ.
- `header_mid(name, value)`: ಆ ಕ್ಷೇತ್ರ ಕಾಣದಿದ್ದರೆ ಚುಚ್ಚುತ್ತದೆ.
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` ಚುಚ್ಚುತ್ತದೆ.

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` ಆರಂಭಿಕ `AsyncFn` ಮಧ್ಯವರ್ತಕಗಳನ್ನು ಸಂಪರ್ಕಿಸುತ್ತದೆ; `Middleware::with_mid` `Mid` ನಿರ್ಮಾತಾಕಾರಗಳನ್ನು ಸಂಪರ್ಕಿಸುತ್ತದೆ; ಎರಡೂ ಪರಸ್ಪರ ಶ್ರೇಣಿ-ಸಂಯೋಜನೆಯಾಗಬಹುದು.

## ಧ್ಯೇಯಸ್ಥಳೀಯ ಡೀಫಾಲ್ಟ್ ಗ್ರಾಹಕ

`install_default_client(client)` ಒಂದು ನಿರ್ದಿಷ್ಟ ಗ್ರಾಹಕವನ್ನು ಪ್ರಸ್ತುತ ಧ್ಯೇಯಕ್ಕೆ ಏರ್ಪಾಡು ಮಾಡುತ್ತದೆ; `clear_default_client()` ಅಳಿಸುತ್ತದೆ. ನಂತರ ನೇರವಾಗಿ ಮುಕ್ತ ಕಾರ್ಯಗಳನ್ನು ಕರೆಯಬಹುದು; ಗ್ರಾಹಕವನ್ನು ಸ್ಪಷ್ಟವಾಗಿ ಹೊಂದಿಸಬೇಕಾಗಿಲ್ಲ:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

ಮುಕ್ತ ಕಾರ್ಯಗಳು `get`, `post`, `put`, `delete`, `head` ಮತ್ತು `request(method, url)` ಒಳಗೊಂಡಿವೆ; ಇವು `DefaultRequestBuilder` ಹಿಂತಿರುತ್ತವೆ, ಕಳುಹಿಸಿದ ನಂತರ `DefaultResponse` ಸಿಗುತ್ತದೆ. ಡೀಫಾಲ್ಟ್ ಸ್ಥಾನ `thread_local! { LazyCell<RefCell<Option<...>>> }` ದಲ್ಲಿ ಸಂರಕ್ಷಿಸಲಾಗಿದೆ; ಬಳಸದಿದ್ದಾಗ ಬಂಡವಾಳ ವಿನಿಯೋಗ ಮಾಡುವುದಿಲ್ಲ.

ಈ ಸುಲಭ ಮಾರ್ಗ ನಿರ್ದಿಷ್ಟ ಡ್ರೈವರ್ ಪ್ರಕಾರವನ್ನು ಮುಚ್ಚಬೇಕಾಗಿದೆ; ಆದ್ದರಿಂದ ಪ್ರತಿ ಕರತನದಲ್ಲಿ ಒಂದು ಸ್ಥಳೀಯ ಪೂತ್‌ಚರ್‌ನನ್ನು ಬಾಕ್ಸ್ ಮಾಡಲಾಗುತ್ತದೆ; ಪ್ರಕಾರ-ಸಹಿತ `Client` ಮತ್ತು ಇಡೀ ಮಧ್ಯವರ್ತಕ ಪೈಪ್‌ಲೈನ್ ಶೂನ್ಯ-ಬಾಕ್ಸಿಂಗ್‌ನಲ್ಲಿ ಉಳಿಯುತ್ತದೆ. ಗ್ರಾಹಕ ಏರ್ಪಾಡಿಲ್ಲದಿದ್ದರೆ ಕಳುಹಿಸುವುದು `ReqError::NoDefaultClient` ಹಿಂತಿರುತ್ತದೆ.

## ಸಂಪರ್ಕ ಪುನರ್ಬಳಕೆ ಮತ್ತು ಪ್ರೋಟೋಕಾಲ್ ಸರಿಹೊಂದುವಿಕೆ

HTTP/1.1 ಸಂಪರ್ಕಗಳನ್ನು ಸೈಟ್‌ನ ಆಧಾರದ ಮೇಲೆ `ConnPool` ಗೆ ಇರಿಸಲಾಗುತ್ತದೆ. ಪ್ರತಿಕ್ರಿಯೆ ಉದರ ಸಂಪೂರ್ಣವಾಗಿ ಖಾಲಿಯಾಗಿ `keep-alive` ಮಾನ್ಯವಾಗಿದ್ದಾಗ, ಲೀಜ್ `mark_reusable` ಮೂಲಕ ಪೂಲಿಗೆ ಮರಳುತ್ತದೆ; ಮುಲಾತ ಸ್ಥಳಾಂತರ, ಪ್ರೋಟೋಕಾಲ್ ದೋಷ ಅಥವಾ ಸಮಯ-ಮಿತಿ ಸಂಪರ್ಕಗಳನ್ನು ನೇರವಾಗಿ ಮುಚ್ಚಲಾಗುತ್ತದೆ. ಚಾಲಕದ 1 Hz ಪುನರ್ಸ್ಥಾಪನೆ ಹೂಕ್ ಅಗತ್ಯ ನಿರ್ಬಳಕೆ ಸಂಪರ್ಕಗಳನ್ನು ತಿಳಿಸುತ್ತದೆ; `Client::idle_conn_cnt()`, `idle_site_cnt()` ಮೂಲಕ ಪೂಲ್ ಸ್ಥಿತಿಯನ್ನು ಗಮನಿಸಬಹುದು.

HTTP/2 ಸಂಪರ್ಕಗಳನ್ನು ಸೈಟ್‌ನ ಆಧಾರದ ಮೇಲೆ ಏಕ-ನ್ಯೂಸ್ ಮ್ಯಾಪ್‌ನಲ್ಲಿ ಸಂರಕ್ಷಿಸಲಾಗುತ್ತದೆ; ಒಂದೇ ಸಂಪರ್ಕದ ಮೇಲೆ ಹಲವು ಪ್ರಾರ್ಥನೆಗಳು ಪ್ರತ್ಯೇಕ `H2Stream`ಗಳನ್ನು ಹೊಂದಿರುತ್ತವೆ. ಸಂಪರ್ಕ `GOAWAY` ಸ್ವೀಕರಿಸಿದಾಗ, ಸಾಗಣೆ ವಿಫಲವಾದಾಗ ಅಥವಾ ಮುಚ್ಚಿದಾಗ, ಮುಂದಿನ ಹುಡುಕಾಟ ಅದನ್ನು ತೆಗೆದುಹಾಕಿ ಅಗತ್ಯ ಪ್ರಕಾರ ಹೊಸದನ್ನು ಮಾಡುತ್ತದೆ; ಮ್ಯಾಪ್‌ನಲ್ಲಿ ಸೈಟ್ ಮಿತಿ ಇರುತ್ತದೆ, ಅದನ್ನು ದಾಟಿದಾಗ ಮೊದಲು ಕಾರ್ಯಶೀಲತೆ ಇಲ್ಲದ ಸಂಪರ್ಕಗಳನ್ನು ತೆಗೆದುಹಾಕಲಾಗುತ್ತದೆ.

ಪ್ರೋಟೋಕಾಲ್ ಆಯ್ಕೆ ಮಾಡುವಾಗ:

- ಸ್ಪಷ್ಟ ಪಠ್ಯ + `H2PriorKnowledge`: `TcpStream` ಅನ್ನು ನೇರವಾಗಿ ವಿಭಜಿಸಿ, HTTP/2 ಪೂರ್ವಜ್ಞಾನ ಕಳುಹಿಸುತ್ತದೆ.
- ಸ್ಪಷ್ಟ ಪಠ್ಯ + ಇತರೆ ನೀತಿಗಳು: HTTP/1.1 ಬಳಸುತ್ತದೆ.
- TLS: ಕೈಗಾಟದ ನಂತರ ALPN ಓದುತ್ತದೆ; `h2` ಸರಿಹೊಂದಿದ್ದರೆ TLS ಫ್ಲೋವ್‌ನನ್ನು ವಿಭಜಿಸಿ HTTP/2‌ಗೆ ಪ್ರವೇಶಿಸುತ್ತದೆ; ಇಲ್ಲದಿದ್ದರೆ HTTP/1.1 ಬಳಸುತ್ತದೆ.

URL ಅಂತ್ಯಸ್ಥಾನ IPv4 ಅಥವಾ IPv6 ಪಠ್ಯ ರೂಪದಲ್ಲಿರುವಾಗ ನೇರ ಸಂಪರ್ಕ ಮಾಡಿ, DNS ಪ್ರಶ್ನೆಗಳನ್ನು ಮಾಡುವುದಿಲ್ಲ; ಇತರೆ ಅಂತ್ಯಸ್ಥಾನಗಳನ್ನು RFC 8305 ನ ಹ್ಯಾಪ್‌ಐ ಆಯ್ಬಾಲ್ಸ್ v2 ಪ್ರಕಾರ ನಿರ್ವಹಿಸಲಾಗುತ್ತದೆ: AAAA ಮತ್ತು A ಅನ್ನು ಸಮಾಂತರವಾಗಿ ಪ್ರಶ್ನೆ ಮಾಡಿ, ಕುಟುಂಬಗಳಂತೆ ಬದಲಾಯಿಸಿ ಜೋಡಿಸಲಾಗುತ್ತದೆ, ಪ್ರತಿ 250 ಮಿಲಿಸೆಕೆಂಡ್‌ನಲ್ಲಿ ಮುಂದಿನ ಸಂಪರ್ಕ ಪ್ರಾರಂಭಿಸಲಾಗುತ್ತದೆ; ಮೊದಲ ಯಶಸ್ಸು ಉಳಿದ ಪ್ರಯತ್ನಗಳನ್ನು ರದ್ದುಗೊಳಿಸುತ್ತದೆ. ಒಂದು ಕುಟುಂಬದ ಪ್ರಶ್ನೆ ವಿಫಲವಾದರೆ ಅಥವಾ ಖಾಲಿಯಾದರೆ ಇನ್ನೊಂದು ಕುಟುಂಬವನ್ನು ಹಿಡಿವುದಿಲ್ಲ.

ರೀಡೈರೆಕ್ಟ್‌ಗಳು ಡೀಫಾಲ್ಟ್‌ನಲ್ಲಿ ಗರಿಷ್ಠ 5 ಹೆಜ್ಜೆಗಳನ್ನು ಬೆಂಬಲಿಸುತ್ತವೆ; 301, 302, 303, 307, 308 ಬೆಂಬಲಿತ. 303 ಮತ್ತು 301/302 ಶಕ್ತಿ-ಸಮಾನವಲ್ಲದ ಪ್ರಾರ್ಥನೆಗಳು `GET` ಆಗಿ ಪರಿವರ್ತಿಸಲ್ಪಡುತ್ತವೆ ಮತ್ತು ಪ್ರಾರ್ಥನೆ ಉದರವನ್ನು ತಿರಸ್ಕರಿಸಲ್ಪಡುತ್ತದೆ; ಅದೇ ಸಮಯದಲ್ಲಿ ಆ ಪ್ರಾರ್ಥನೆ ಉದರವನ್ನು ವಿವರಿಸುವ ಕ್ಷೇತ್ರಗಳನ್ನು ತೆಗೆದುಹಾಕಲಾಗುತ್ತದೆ; 307/308 ವಿಧಾನ ಮತ್ತು ಮರು-ಪ್ರಸಾರಿಸಬಹುದಾದ ಪ್ರಾರ್ಥನೆ ಉದರವನ್ನು ಇಡುತ್ತದೆ; ಮರು-ಪ್ರಸಾರಿಸಲಾಗದಿದ್ದರೆ ಪ್ರತಿಕ್ರಿಯೆಯನ್ನು ಬದಲಿಸದೆ ಹಿಂತಿರುತ್ತದೆ. ಸಾಪೇಕ `Location` ಅನ್ನು RFC 3986 ಪ್ರಕಾರ ಒಗ್ಗೂಡಿಸಲಾಗುತ್ತದೆ; `#fragment` ಮಾತ್ರ ಛೇದ-ಸುಳಿವುಗಳಲ್ಲಿ ಪ್ರಸ್ತುತ ಪಥ ಮತ್ತು ಪ್ರಶ್ನಾ ಸರಣಿ ಉಳಿಯುತ್ತದೆ; ಮೂಲ-ಹೊರಗೆ ಜಿಗಿತಗಳು `authorization`, `cookie`, `proxy-authorization` ಮತ್ತು ಹಳೆ `host` ಕ್ಷೇತ್ರಗಳನ್ನು ತೆಗೆದುಹಾಕುತ್ತವೆ. ಹೆಜ್ಜೆಗಳು ಮುಗಿದಾಗ `ReqError::TooManyRedirect` ಹಿಂತಿರುತ್ತದೆ; `with_max_redirect` 0 ಗೆ ಹೊಂದಿಸಿದರೆ ರೀಡೈರೆಕ್ಟ್‌ಗಳನ್ನು ಅನುಸರಿಸುವುದಿಲ್ಲ, ನೇರವಾಗಿ `3xx` ಪ್ರತಿಕ್ರಿಯೆ ಹಿಂತಿರುತ್ತದೆ.

## ಮಾಡ್ಯುಲ್ ರಚನೆ

- `src/client.rs`: ಗ್ರಾಹಕ, ನಿರ್ಮಾಪಕ, ಪ್ರಾರ್ಥನೆ ಮತ್ತು ಪ್ರತಿಕ್ರಿಯೆ, ಡೀಫಾಲ್ಟ್ ಗ್ರಾಹಕ ಮತ್ತು ಪ್ರೋಟೋಕಾಲ್ ವಿತರಣೆ.
- `src/mid.rs`: `AsyncFn` ಮಧ್ಯವರ್ತಕ, `Next`, `pipe`, `Middleware` ಮತ್ತು ಪುನರಾವರ್ತನೆ, ಸಮಯ-ಮಿತಿ, ಮುಖ್ಯಭಾಗ ಚುಚ್ಚುಗೆ.
- `src/auth.rs`: URL ಪರಸ್ಪರ್ಕ ಮತ್ತು 24 ಬೈಟ್ ಇನ್‌ಲೈನ್ ಅಧಿಕಾರ.
- `src/pool.rs`: ಸೈಟ್ ಮತ್ತು ಒಟ್ಟು ನಿಯಂತ್ರಣದ ನಿರ್ಬಳಕೆ ಸಂಪರ್ಕ ಪೂಲ್ ಮತ್ತು ಪುನರ್ಸ್ಥಾಪನೆ ಹೂಕ್‌ಗಳು.
- `src/h1.rs`: HTTP/1.1 ಸಂದೇಶ ಸ್ಕ್ಯಾನ್, ಮುಖ್ಯಭಾಗ ಪರಸ್ಪರ್ಕ, ಚಂಕ್ ಡಿಕೋಡಿಂಗ್ ಮತ್ತು ಪ್ರಾರ್ಥನೆ ಕೋಡಿಂಗ್.
- `src/hpack.rs`: RFC 7541 ಸ್ಥಿರ ಕೋಷ್ಟಕ, ಪ್ರಮಾಣಿತ Huffman ಕೋಡ್/ಡಿಕೋಡ್ ಮತ್ತು 4 KB ಡೈನಾಮಿಕ್ ಕೋಷ್ಟಕ.
- `src/h2.rs`: RFC 9113 ಫ್ರೇಮ್ ಕೋಡ್/ಡಿಕೋಡ್, ದ್ವಿ-ಮುಖ ಹರಿವು ನಿಯಂತ್ರಣ, ಸ್ಟ್ರೀಮ್ ಸ್ಥಿತಿ ಯಂತ್ರ ಮತ್ತು ಸಂಪರ್ಕ ಪ್ರವೇಶ ಬಿಂದು.
- `src/error.rs`: ಏಕೀಕೃತ `ReqError`; ಅವಲಂಬನೆ ದೋಷಗಳು ಪಾರ್ಸ್ವಾದ್ಯವಾಗಿ ಮುಂಗಡಿಸಲ್ಪಡುತ್ತವೆ.
- `tests/client.rs`: HTTP/1.1, HTTP/2, ಫೈಲ್ ಅಪ್‌ಲೋಡ್, ರೀಡೈರೆಕ್ಟ್, JSON, ಮಧ್ಯವರ್ತಕ, ಡೀಫಾಲ್ಟ್ ಗ್ರಾಹಕ ಮತ್ತು TLS ಎಂಡ್-ಟು-ಎಂಡ್ ಪರೀಕ್ಷಾ-ಕೇಸ್‌ಗಳು.
- `tests/h2.rs`: HPACK ಕೋಡ್/ಡಿಕೋಡ್, ಫ್ರೇಮ್ ಸ್ಥಿತಿ ಯಂತ್ರ, ಹರಿವು ನಿಯಂತ್ರಣ, ರದ್ದತಿ ಮತ್ತು ಎಚ್ಚರಿಕೆ ರೀಗ್ರೆಷನ್ ಪರೀಕ್ಷಾ-ಕೇಸ್‌ಗಳು.
- `tests/miri_mem.rs`: ರದ್ದತಿ, ಅರ್ಧ-ಪ್ಯಾಕ್ ಮರುಪರೀಕ್ಷೆ, ನೂರು-ಸ್ಟ್ರೀಮ್ ರದ್ದತಿ, ಪುನರ್ಸ್ಥಾಪನೆ ಶೂನ್ಯ-ಗಮನ ಮತ್ತು ಸಾವಿರ-ಸಂಪರ್ಕ ಸಾಂದ್ರತೆ ಔದಿತಿ.

## ಪರೀಕ್ಷೆಗಳು

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` ನ ಸಿಮ್ಯುಲೇಶನ್ ಭಾಗ Miri ನ ಟ್ರೀ ಬೋರ್‌ಸು ಮತ್ತು ಕಠಿಣ ಮೂಲ ಪರಿಶೀಲನೆಯಲ್ಲಿ ನಡೆಯುತ್ತದೆ; ನಿಜವಾದ ಲೂಪ್‌ಬ್ಯಾಕ್ ಭಾಗ Linux ಮತ್ತು macOS ಮೇಲೆ ಸಾವಿರ ಕೀಪ್-ಆಲ್ವ್ ಸಂಪರ್ಕಗಳನ್ನು ಸ್ಥಾಪಿಸಿ, `ktls_cnt`, `user_tls_size`, `rss_delta_kb` ಮತ್ತು `kb_per_conn` ಪ್ರದರ್ಶಿಸುತ್ತದೆ, ಮತ್ತು ವರಣಾಂಕ ಸಂಖ್ಯೆ ಪ್ರಾರಂಭದ ಅಂಚಿಗೆ ಹಿಂತಿರುತ್ತದೆಯೆ ಪರಿಶೀಲಿಸುತ್ತದೆ. Linux ನಲ್ಲಿ `ktls` ಸಕ್ರಿಯವಾಗಿದ್ದು ಕರ್ನಲ್ `tls` ಮಾಡ್ಯುಲ್ ಲೋಡ್ ಆಗಿದ್ದರೆ, `ktls_cnt` 1000 ಆಗಿರಬೇಕು ಮತ್ತು `user_tls_size` 0 ಆಗಿರಬೇಕು; ಇಲ್ಲದಿದ್ದರೆ ಯೂಸರ್-ಸ್ಟೇಟ್ TLS‌ಗೆ ಮರಳಿ, ಪ್ರತಿ ಸಂಪರ್ಕ 2 KB ಕಿಳಿ ನಿಧಾನ ಅಕ್ರಮಿಸುತ್ತದೆ.

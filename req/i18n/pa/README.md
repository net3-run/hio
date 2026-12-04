[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

# hio_req

hio ਦਾ ਥ੍ਰੈਡ-ਲੋਕਲ HTTP ਕਲਾਇੰਟ।

ਇਹ URL ਅਤੇ ਕਨੈਕਸ਼ਨ ਪੂਲ, HTTP/1.1 ਖਬਰਾਂ, HTTP/2 ਮਲਟੀਪਲੈਕਸਿੰਗ, HPACK, DNS, TLS ਅਤੇ JSON ਨੂੰ ਇੱਕੋ ਪਰਸਤ ਵਿੱਚ ਰੱਖਦਾ ਹੈ, ਪਰ ਹਰ ਹਿੱਸਾ ਇੱਕ ਦੂਜੇ ਤੋਂ ਸੁਤੰਤਰ ਹੈ: ਹਰ ਕਨੈਕਸ਼ਨ ਸਿਰਫ਼ ਇੱਕ ਕੋਰ ਨਾਲ ਯੋਜਿਤ ਹੈ, ਸਟੇਟ `Rc`, `RefCell`, `Cell` ਦੁਆਰਾ ਪ੍ਰਬੰਧਿਤ ਹੈ, ਹਾਟ ਪਾਥ ਵਿੱਚ ਕੋਈ ਲਾਕ ਜਾਂ ਆਟਮਿਕ ਓਪਰੇਸ਼ਨ ਨਹੀਂ ਹੈ।

ਉੱਪਰਲੇ ਪੱਥਰ 'ਤੇ ਆਮ ਕਲਾਇੰਟਾਂ ਵਾਂਗ `get`, `post` ਅਤੇ `.await` ਲਿਖਿਆ ਜਾ ਸਕਦਾ ਹੈ, ਟਾਹਿਰੇ 'ਤੇ ਅਜੇ ਵੀ ਸਿੰਗਲ-ਕੋਰ ਕਨੈਕਸ਼ਨ ਪੂਲ ਅਤੇ ਮਲਟੀਪਲੈਕਸਡ ਕਨੈਕਸ਼ਨਾਂ ਦਾ ਰੀਅੁਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ; ਮਿਡਲਵੇਅਰ Rust 2024 ਦੇ `AsyncFn` ਦੁਆਰਾ ਜੋੜੇ ਜਾਂਦੇ ਹਨ, ਪੂਰੀ ਚੈਨ ਕੰਪਾਈਲ-ਟਾਈਮ 'ਤੇ ਮੋਨੋਮੋਰਫ਼ਾਈਜ਼ ਹੁੰਦੀ ਹੈ, `Box<dyn ...>` ਨਹੀਂ ਬਣਾਈ ਜਾਂਦੀ।

## ਮੁੱਖ ਵਿਸ਼ੇਸ਼ਤਾਵਾਂ

- ਸਿੰਗਲ-ਕੋਰ ਲਾਕ-ਫ੍ਰੀ: ਕਨੈਕਸ਼ਨ ਪੂਲ, ਸਟ੍ਰੀਮ ਟੇਬਲ, ਫਲੋ ਵੰਡ — ਸਾਰੇ ਥ੍ਰੈਡ-ਆਊਨਰਸ਼ਿਪ ਅਨੁਸਾਰ ਮਾਡਲ ਕੀਤੇ ਜਾਂਦੇ ਹਨ, ਕੋਰਾਂ ਵਿਚਕਾਰ ਸਾਂਧੇ ਨਹੀਂ ਕੀਤੇ ਜਾਂਦੇ।
- ਕਨੈਕਸ਼ਨ ਰੀਅੁਸ: HTTP/1.1 ਆਈਡਲ ਕਨੈਕਸ਼ਨ ਸਾਈਟ ਅਨੁਸਾਰ ਰੀਸਾਈਕਲ ਹੁੰਦੇ ਹਨ, `keep-alive` ਰਿਸਪਾਂਸ ਖਾਲੀ ਹੋਣ ਤੋਰ ਬਾਅਦ ਆਪ-ਆਪ ਅਨੁਸਾਰ ਪੂਲ ਵਿੱਚ ਵਾਪਸ ਜਾਂਦੇ ਹਨ; HTTP/2 ਕਨੈਕਸ਼ਨ ਸਾਈਟ ਅਨੁਸਾਰ ਰਹਿੰਦੇ ਹਨ ਅਤੇ ਰੀਅੁਸ ਹੁੰਦੇ ਹਨ।
- ਪ੍ਰੋਟੋਕੋਲ ਆਟੋ-ਨਗੋਸ਼ੇਸ਼ਨ: TLS `AlpnPolicy` ਅਨੁਸਾਰ `h2` ਅਤੇ `http/1.1` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ, ਹੈਂਡਸ਼ੇਕ ਤੋਰ ਬਾਅਦ `alpn_protocol` ਅਨੁਸਾਰ ਮਲਟੀਪਲੈਕਸਡ ਜਾਂ ਮੇਸੇਜ ਕਨੈਕਸ਼ਨ ਚੁਣੇ ਜਾਂਦੇ ਹਨ; ਪਲੇਨਟੈਕਸਟ ਸਿੱਧਾ HTTP/2 ਪ੍ਰਾਇਅਰ-ਕਨੋਲੈਂਡਜ਼ ਦੀ ਵਰਤੋਂ ਕਰ ਸਕਦਾ ਹੈ।
- ਜ਼ੀਰੋ-ਕਾਪੀ ਆਪਲੋਡ: `.body_file(file, offset, len)` ਪਲੇਨਟੈਕਸਟ ਜਾਂ ਕਰਨਲ-ਆਫਲੋਡ ਕਨੈਕਸ਼ਨਾਂ 'ਤੇ `send_file` ਰਾਹੀਂ ਚਲਦਾ ਹੈ; ਯੂਜ਼ਰ-ਸਪੇਸ TLS 'ਤੇ ਆਪ-ਆਪ ਅਨੁਸਾਰ ਐਨਕ੍ਰਿਪਟਿਡ ਰਿਡ/ਰਾਈਟ 'ਤੇ ਵਾਪਸ ਆਉਂਦਾ ਹੈ, ਕਦੇ ਵੀ ਰਿਕਾਰਡ ਪ੍ਰੋਟੈਕਸ਼ਨ ਨੂੰ ਛੱਡ ਨਹੀਂ ਜਾਂਦਾ।
- ਜ਼ੀਰੋ-ਕਾਪੀ ਰਿਸਿਥ: HTTP/2 ਦਾ `chunk_managed` ਸਿੱਧਾ ਪੂਲਡ ਫਰੇਮ ਚੰਕਸ ਵਾਪਸ ਕਰਦਾ ਹੈ; HTTP/1.1 ਕਨੈਕਸ਼ਨ ਤੋਰ ਰਿਡ ਵਿੰਡੋ ਦੀ ਇੱਕ ਕਾਪੀ ਕਰਕੇ ਫਿਰ ਜ਼ਾਤ ਵਾਪਸ ਕਰਦਾ ਹੈ।
- ਮੋਨੋਮੋਰਫ਼ਾਈਜ਼ਡ ਮਿਡਲਵੇਅਰ: `AsyncFn`, `Next`, `pipe` ਅਤੇ `Middleware` ਜ਼ੀਰੋ-ਬਾਕਸਿੰਗ ਪਾਈਪਲਾਈਨ ਬਣਾਉਂਦੇ ਹਨ, ਰੀਤਰਾਈ, ਟਾਈਮਆਊਟ ਅਤੇ ਔਥੈਂਟੀਕੇਸ਼ਨ ਹੈੱਡਰ ਕੰਪਾਈਲ-ਟਾਈਮ 'ਤੇ ਇਨਲਾਈਨ ਹੁੰਦੇ ਹਨ।
- ਸਖ਼ਤ ਮੇਸੇਜ ਪ੍ਰੋਟੈਕਸ਼ਨ: ਟੱਕਰ 'ਚ `Content-Length`, `Transfer-Encoding` ਅਤੇ `Content-Length` ਦਾ ਸੰਯੁਕਤ ਹੋਣਾ, obs-fold ਆਦਿ ਰਿਕੁੈਸਟ-ਸਮਿਗਲਿੰਗ ਖਤਰੇ ਸਾਰੇ ਰੱਦ ਕੀਤੇ ਜਾਂਦੇ ਹਨ।
- ਆਪਸ਼ਨਲ JSON: ਸਿਰਫ਼ `json` ਫੀਚਰ ਐਨੇਬਲ ਕਰਨ 'ਤੇ `sonic-rs` ਸ਼ਾਮਲ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, ਡਿਫ਼ੋਲਟ ਬਿਲਡ ਵਿੱਚ JSON ਡਿਪੈਂਡੰਸੀ ਨਹੀਂ ਹੈ।

## ਤੇਜ਼ੀ ਨਾਲ ਸ਼ੁਰੂ

ਹੇਠਾਂ ਦਿੱਤਾ ਉਦਾਹਰਨ `examples/req_basic.rs` ਨਾਲ ਮੇਲ ਖਾਂਦਾ ਹੈ, ਇੱਕ ਡਿਟਰਮਿਨਿਸਟਿਕ ਸਿਮੂਲੇਟਿਡ ਬੈਕਏਂਡ 'ਤੇ ਕੀਪ-ਅਲਾਈਵ ਸਰਵਰ ਸਟਾਰਟ ਕਰਦਾ ਹੈ, ਕ੍ਰਮਵਾਰ ਰੀਤਰਾਈ ਮਿਡਲਵੇਅਰ, ਔਥੈਂਟੀਕੇਸ਼ਨ ਹੈੱਡਰ ਮਿਡਲਵੇਅਰ, ਥ੍ਰੈਡ-ਲੋਕਲ `get`/`post` ਅਤੇ `into_buf` ਦਾ ਪ੍ਰਦਰਸ਼ਨ ਕਰਦਾ ਹੈ।

```rust
//! ਡਿਟਰਮਿਨਿਸਟਿਕ ਸਿਮੂਲੇਟਿਡ ਬੈਕਏਂਡ 'ਤੇ ਚੱਲਣ ਵਾਲਾ HTTP/1.1 ਡੈਮੋ।
//!
//! ਪ੍ਰੋਗਰਾਮ ਪਹਿਲਾਂ ਪ੍ਰੋਸੈਸ-ਅੰਦਰ ਕੀਪ-ਅਲਾਈਵ ਸਰਵਰ ਸਟਾਰਟ ਕਰਦਾ ਹੈ, ਜਾਣ-ਬੁਝ ਕੇ ਪਹਿਲੇ ਰਿਸਪਾਂਸ ਨੂੰ ਕੱਟਣਾ ਹੈ ਤਾਂ ਜੋ ਰੀਤਰਾਈ ਮਿਡਲਵੇਅਰ ਕੰਮ ਦੇਵੇ,
//! ਫਿਰ ਕ੍ਰਮਵਾਰ ਟਾਈਪਿਡ ਕਲਾਇੰਟ ਅਤੇ ਥ੍ਰੈਡ-ਲੋਕਲ ਕੰਵੀਨੀਊਂਸ ਫੰਕਸ਼ਨ ਰਾਹੀਂ ਰਿਕੁੈਸਟ ਪੈਦਾ ਕਰਦਾ ਹੈ।
//! ਪੂਰੇ ਕੰਮ ਵਿੱਚ ਸੱਚੇ ਸਾਕੇਟ 'ਤੇ ਛੂਹ ਨਹੀਂ ਛੁਹਦੀ, ਇਸਲਈ ਕਿਸੇ ਵੀ ਪਲੇਟਫਾਰਮ 'ਤੇ ਤੁਰੰਤ ਚੱਲ ਸਕਦਾ ਹੈ।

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

/// ਡੈਮੋ ਸਰਵਰ ਦੇ ਇੱਕ ਰਿਡ ਵਿੱਚ ਅਧਿਕਤਮ ਬਾਈਟ ਗਿਣਤੀ।
const READ_CHUNK: usize = 4096;

/// ਕਨੈਕਸ਼ਨ ਠੀਕ ਹੋਣ ਬਾਅਦ ਸਰਵਰ ਦੁਆਰਾ ਵਾਪਸ ਕੀਤਾ ਰਿਸਪਾਂਸ ਬਾਡੀ।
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

    // ਪਹਿਲਾ ਰਿਕੁੈਸਟ ਕੱਟੇ ਗਏ ਰਿਸਪਾਂਸ ਨਾਲ ਮੁੱਖੋ ਮੁੱਖ ਹੁੰਦਾ ਹੈ, ਰੀਤਰਾਈ ਮਿਡਲਵੇਅਰ ਨਵੀਂ ਕਨੈਕਸ਼ਨ ਖੋਲ੍ਹ ਕੇ ਸਫ਼ਲ ਹੁੰਦਾ ਹੈ।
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

    // ਹੈੱਡਰ ਮਿਡਲਵੇਅਰ ਸਧਾਰਨ ਰਿਕੁੈਸਟ ਵਿੱਚ ਇੱਕ ਫੀਲਡ ਯੈਕਟ ਕਰਦਾ ਹੈ।
    let resp = client
      .get(url.clone())
      .send_with(bearer_auth_mid("demo-token"))
      .await
      .expect("header middleware");
    let body = resp.into_buf().await.expect("header body");
    println!("header body: {}", String::from_utf8_lossy(body.as_slice()));

    // ਕੰਵੀਨੀਊਂਸ ਪਾਥ ਥ੍ਰੈਡ-ਲੋਕਲ ਡਿਫ਼ੋਲਟ ਕਲਾਇੰਟ ਦੀ ਵਰਤੋਂ ਕਰਦਾ ਹੈ।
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

    // ਮਿਡਲਵੇਅਰ ਕੰਸਟ੍ਰਕਟਰ ਸਿਰਫ਼ ਇੱਕ ਆਮ ਵੇਲਿਊ ਹੈ; ਇਹ ਲਾਈਨ ਸਿਰਫ਼ ਇਹ ਦਿਖਾਉਂਦੀ ਹੈ ਕਿ ਕਲਾਇੰਟ ਹੋਲਡ ਕੀਤੇ ਬਿਨਾਂ ਵੀ ਹੈੱਡਰ ਹੇਲਪਰ ਵੇਲਿਊ ਬਣਾਈ ਜਾ ਸਕਦੀ ਹੈ।
    let _mid = header_mid("x-example", "value");
  });
}

/// ਫਿਰ ਤੋਰ ਬਾਕੀ ਬਾਈਟ ਰਿਡ ਕਰਕੇ `buf` ਵਿੱਚ ਲਿਖਦਾ ਹੈ, ਇਨਪੁਟ ਖਤਮ ਹੋਣ 'ਤੇ `false` ਵਾਪਸ ਕਰਦਾ ਹੈ।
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

/// ਇੱਕ ਰਿਕੁੈਸਟ ਹੈੱਡਰ ਰਿਡ ਕਰਦਾ ਹੈ ਅਤੇ ਉਸਦੀ ਲੰਬਾਈ ਵਾਪਸ ਕਰਦਾ ਹੈ।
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

/// ਕੀਪ-ਅਲਾਈਵ ਰਿਕੁੈਸਟ ਸਰਵਿਸ ਕਰਦਾ ਹੈ; ਪਹਿਲਾ ਰਿਸਪਾਂਸ ਜਾਣ-ਬੁਝ ਕੇ ਕੱਟਿਆ ਹੋਇਆ ਹੈ।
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

## ਫੀਚਰ ਸਵਿੱਚ

ਡਿਫ਼ੋਲਟ 'ਤੇ ਕੋਈ ਵੀ ਆਪਸ਼ਨਲ ਡਿਪੈਂਡੰਸੀ ਐਨੇਬਲ ਨਹੀਂ ਹੁੰਦੀ।

- `json`: `sonic-rs` ਐਨਕੋਡ/ਡੀਕੋਡ ਐਨੇਬਲ ਕਰਦਾ ਹੈ, `.json_body()`, `Response::json()` ਅਤੇ `DefaultResponse::json()` ਸ਼ਾਮਲ ਕਰਦਾ ਹੈ।
- `tls`: `hio_tls` ਅਤੇ `rustls` ਐਨੇਬਲ ਕਰਦਾ ਹੈ, HTTPS, ALPN ਨਗੋਸ਼ੇਸ਼ਨ ਅਤੇ `ClientBuilder::with_tls_cfg` ਸ਼ਾਮਲ ਕਰਦਾ ਹੈ।
- `ktls`: `tls` 'ਤੇ ਟਾਹਿਰੇ TLS ਰਿਕਾਰਡ ਲੈਅ Linux ਕਰਨਲ 'ਤੇ ਛੱਡਦਾ ਹੈ, ਹੈਂਡਸ਼ੇਕ ਤੋਰ ਬਾਅਦ ਕਨੈਕਸ਼ਨ ਯੂਜ਼ਰ-ਸਪੇਸ TLS ਸਟੇਟ ਨਹੀਂ ਚੱਕਦਾ; ਜੇ ਕਰਨਲ ਵਿੱਚ `tls` ਮਾਡਿਊਲ ਲੋਡ ਨਹੀਂ ਹੈ ਤਾਂ ਆਪ-ਆਪ ਅਨੁਸਾਰ ਯੂਜ਼ਰ-ਸਪੇਸ 'ਤੇ ਵਾਪਸ ਆਉਂਦਾ ਹੈ।

`Cargo.toml` ਦੀਆਂ ਡਿਪੈਂਡੰਸੀਜ਼ ਵਿੱਚ ਜਿਵੇਂ ਚਾਹੀਓ ਖੋਲ੍ਹੋ, ਜਿਵੇਂ JSON ਅਤੇ TLS ਦੋਵੇਂ ਇੱਕਸਾਰ ਐਨੇਬਲ ਕਰਨ ਲਈ: `features = ["json", "tls"]`।

## ਕਲਾਇੰਟ

`ClientBuilder::new(driver)` ਇੱਕ ਡ੍ਰਾਈਵਰ ਐਕਸੀਪਟ ਕਰਦਾ ਹੈ, ਬਿਲਡ ਤੋਰ ਬਾਅਦ ਕਲੋਨੇਬਲ `Client` ਮਿਲਦਾ ਹੈ। ਕਲੋਨ ਸਿਰਫ਼ ਇੱਕ ਵਾਰ ਰਿਫ਼ਰੈਂਸ ਕਾਊਂਟ ਵਧਾਉਂਦਾ ਹੈ, ਸਾਰੇ ਹੇਂਡਲ ਕਨੈਕਸ਼ਨ ਪੂਲ, ਪਰਸਰ ਅਤੇ TLS ਕਨਫ਼ਿਗ ਸਾਂਧੇ ਕਰਦੇ ਹਨ।

ਆਮ ਕਨਫ਼ਿਗਰੇਸ਼ਨ:

- `with_timeout(Duration)`: ਪੂਰੇ ਰਿਕੁੈਸਟ ਲਈ ਡਿਫ਼ੋਲਟ ਟਾਈਮਲਾਇਮਿਟ, `.timeout()` ਰਿਕੁੈਸਟ-ਅਨੁਸਾਰ ਓਵਰਰਾਈਡ ਕਰ ਸਕਦਾ ਹੈ।
- `with_pool_cfg(PoolCfg)`: ਹਰ ਸਾਈਟ ਅਤੇ ਗਲੋਬਲ ਆਈਡਲ ਕਨੈਕਸ਼ਨ ਦੀ ਸੀਮਾ, ਆਈਡਲ ਲਾਈਫਟਾਈਮ।
- `with_alpn(AlpnPolicy)`: `Http1Only`, `Auto` ਜਾਂ `H2PriorKnowledge`।
- `with_default_header(name, value)`: ਜੇ ਰਿਕੁੈਸਟ ਵਿੱਚ ਇਹ ਫੀਲਡ ਮਿਸ਼ਰ ਹੈ ਤਾਂ ਇੱਕ ਕਰਦਾ ਹੈ।
- `with_max_redirect(u32)`: ਡਿਫ਼ੋਲਟ 5; 0 'ਤੇ ਸੈਟ ਕਰਨ 'ਤੇ ਰੀਡਾਇਰੈਕਟ ਫੋਲੋ ਨਹੀਂ ਕੀਤਾ ਜਾਂਦਾ।
- `with_resolver(Resolver)`: ਡਿਫ਼ੋਲਟ DNS ਰਿਜ਼ੋਲਵਰ ਨੂੰ ਬਦਲਦਾ ਹੈ।
- `with_clock(Rc<dyn Clock>)`: ਆਈਡਲ ਟਾਈਮਸਟੈਂਪ ਲਈ ਵਰਤੀ ਗਈ ਘੜੀ ਨੂੰ ਬਦਲਦਾ ਹੈ, ਡਿਟਰਮਿਨਿਸਟਿਕ ਟੈਸਟਾਂ ਵਿੱਚ ਸਿਮੂਲੇਟਿਡ ਡ੍ਰਾਈਵਰ ਪਾਇਆ ਜਾਂਦਾ ਹੈ।
- `with_tls_cfg(ClientConfig)`: ਕਾਲਰ ਦੁਆਰਾ ਬਣਾਈ rustls ਕਨਫ਼ਿਗ ਦੀ ਵਰਤੋਂ ਕਰਦਾ ਹੈ; ਬਿਲਡ 'ਤੇ ਅਜੇ ਵੀ `alpn_protocols` ਓਵਰਰਾਈਡ ਕੀਤਾ ਜਾਂਦਾ ਹੈ ਅਤੇ ਫਲੋ ਕੀ ਐਕਸਟ੍ਰੈਕਸ਼ਨ ਆਨ ਕੀਤੀ ਜਾਂਦੀ ਹੈ।
- `with_root_cert(der)`: ਡਿਫ਼ੋਲਟ ਕਨਫ਼ਿਗ ਵਿੱਚ ਇੱਕ DER ਟਰੱਸਟ ਐਂਚ ਜੋੜਦਾ ਹੈ।

ਡਿਫ਼ੋਲਟ TLS ਕਨਫ਼ਿਗ ਦਾ ਰੂਟ ਸਰਟੀਫਿਕੇਟ ਸੈੱਟ ਖਾਲੀ ਹੈ, HTTPS ਲਈ ਟਰੱਸਟ ਐਂਚ ਜਾਂ ਪੂਰੀ ਕਨਫ਼ਿਗ ਸਪਸ਼ਟ ਤੌਰ 'ਤੇ ਦੇਣੀ ਪਵੇਗੀ, ਨਹੀਂ ਤਾਂ ਸਰਵਰ ਸਰਟੀਫਿਕੇਟ ਵੈਰੀਫਾਈ ਨਹੀਂ ਹੋ ਸਕਣ ਕਾਰਨ ਹੈਂਡਸ਼ੇਕ ਫੇਲ੍ਹ ਹੋਵੇਗਾ।

```rust
// system_root_li() ਪਲੇਟਫਾਰਮ ਸਰਟੀਫਿਕੇਟ ਸਟੋਰ ਪੜ੍ਹਦਾ ਹੈ, CertificateDer ਲਿਸਟ ਵਾਪਸ ਕਰਦਾ ਹੈ।
let mut root_li = rustls::RootCertStore::empty();
for der in system_root_li() {
  root_li.add(der)?;
}
let tls_cfg = rustls::ClientConfig::builder()
  .with_root_certificates(root_li)
  .with_no_client_auth();

// ਸਿਰਫ਼ .with_root_cert(der) ਵੀ ਕਾਲ ਕਰਕੇ ਇੱਕ ਟਰੱਸਟ ਐਂਚ ਜੋੜਿਆ ਜਾ ਸਕਦਾ ਹੈ।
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

`Client` `get`, `post`, `put`, `delete`, `head` ਅਤੇ `request(method, url)` ਪ੍ਰਦਾਨ ਕਰਦਾ ਹੈ। `RequestBuilder` ਦੇ ਸਾਰੇ ਮੈਥਡ ਚੇਨਿਡ ਹਨ:

- `header(name, value)`: ਫੀਲਡ ਜੋੜਦਾ ਹੈ, ਨਾਮ ਆਟੋਮੈਟਿਕ ਤੌਰ 'ਤੇ ਲੋਅਰਕੇਸ ਵਿੱਚ ਬਦਲਿਆ ਜਾਂਦਾ ਹੈ।
- `body_buf(impl IoBuf)`: ਡਿਸਪਲੇਅਸਿਬਲ ਪ੍ਰੀਫਿਕਸ ਦੀ ਇੱਕ ਕਾਪੀ ਮੈਮੋਰੀ ਬਾਡੀ ਵਜੋਂ ਬਣਾਉਂਦਾ ਹੈ।
- `body_local(LocalBuf)`: ਸਿੱਧਾ ਮੈਮੋਰੀ ਬਾਡੀ ਟ੍ਰਾਂਸਫ਼ਰ ਕਰਦਾ ਹੈ, ਕਾਪੀ ਨਹੀਂ ਕਰਦਾ।
- `body_file(file, offset, len)`: ਫਾਈਲ ਰੇਂਜ ਨੂੰ ਰਿਕੁੈਸਟ ਬਾਡੀ ਵਜੋਂ ਵਰਤਦਾ ਹੈ।
- `timeout(Duration)`: ਇਸ ਰਿਕੁੈਸਟ ਦਾ ਟਾਈਮਲਾਇਮਿਟ ਓਵਰਰਾਈਡ ਕਰਦਾ ਹੈ।
- `json_body(&T)`: JSON ਬਾਡੀ ਵਿੱਚ ਸੀਰੀਅਲਾਈਜ਼ ਕਰਦਾ ਹੈ ਅਤੇ ਕਾਂਟੈਂਟ ਟਾਈਪ ਸੈੱਟ ਕਰਦਾ ਹੈ।
- `send()`: ਡਿਫ਼ੋਲਟ ਪਾਈਪਲਾਈਨ ਰਾਹੀਂ ਭੇਜਦਾ ਹੈ।
- `send_with(mid)`: `Client::execute` ਦੇ ਬਾਹਰ ਇੱਕ ਹੋਰ ਮਿਡਲਵੇਅਰ ਪਰਸਤ ਲਾਪ੍ਤਾ ਕਰਦਾ ਹੈ।
- `into_request()`: ਸਿਰਫ਼ URL ਪਰਸ ਕਰਕੇ `Request` ਵਾਪਸ ਕਰਦਾ ਹੈ, ਸਟੂਮ ਸਰਵਿਸ ਕੰਪੋਜ਼ਿਸ਼ਨ ਲਈ ਸਹੂਲਤ ਦਿੰਦਾ ਹੈ।

`Response` ਇੰਝ ਪੇਸ਼ ਕਰਦਾ ਹੈ:

- `status()`: `StatusCode`, `is_success()`, `is_redirection()`, `is_client_error()`, `is_server_error()` ਅਤੇ `is_informational()` ਨਾਲ।
- `header(name)`: ਨਾਮ ਅਨੁਸਾਰ ਪਹਿਲੀ ਫੀਲਡ ਲੱਭਦਾ ਹੈ, ਕੇਸ-ਅਨਸੈਂਸਿਟਿਵ।
- `header_li()`: ਲਾਈਨ-ਆਰਡਰ ਵਿੱਚ ਸਾਰੀਆਂ ਫੀਲਡਾਂ ਦਾ ਵਿਊ ਵਾਪਸ ਕਰਦਾ ਹੈ।
- `chunk_managed()`: ਅਗਲਾ `LocalBuf` ਚੰਕ ਵਾਪਸ ਕਰਦਾ ਹੈ, ਖਤਮ ਹੋਣ 'ਤੇ `None`।
- `into_buf()`: ਬਾਕੀ ਰਿਸਪਾਂਸ ਬਾਡੀ ਨੂੰ ਇੱਕ `LocalBuf` ਵਿੱਚ ਜੋੜਦਾ ਹੈ।
- `json::<T>()`: ਬਾਕੀ ਰਿਸਪਾਂਸ ਬਾਡੀ ਨੂੰ JSON ਵਿੱਚ ਡੀਕੋਡ ਕਰਦਾ ਹੈ।

ਰਿਕੁੈਸਟ ਬਾਡੀ ਅਤੇ ਸਟੇਟਸ ਕੋਡ ਟਾਈਪ ਕਿਤਾਬੀ `Body`, `Method`, `StatusCode` ਅਤੇ `HeaderPair` ਹਨ; `Method::custom` RFC 9110 ਦੇ ਟੋਕਨ ਸਿੰਟੈਕਸ ਅਨੁਸਾਰ ਸਟੂਮ ਮੈਥਡ ਵੈਰੀਫਾਈ ਕਰਦਾ ਹੈ।

## ਮਿਡਲਵੇਅਰ

ਮਿਡਲਵੇਅਰ `AsyncFn` 'ਤੇ ਅਧਾਰਿਤ ਹੈ: ਸਰਵਿਸ ਕਿਸੇ ਵੀ `AsyncFn(Request) -> Result<Response>` ਹੋ ਸਕਦੀ ਹੈ, ਮਿਡਲਵੇਅਰ `AsyncFn(Request, Next<&S>) -> Result<Response>` ਹੈ। `pipe` ਦੋਵਾਂ ਨੂੰ ਜੋੜਦਾ ਹੈ, `Middleware` ਜੋੜੇ ਨਤਿਜ਼ੇ ਨੂੰ ਅੱਗੇ ਵਰੈਪ ਕਰਦਾ ਹੈ, ਪੂਰੀ ਚੈਨ ਵਿੱਚ ਕੋਈ ਡਾਇਨਾਮਿਕ ਡਿਸਪੈਚਿੰਗ ਨਹੀਂ ਹੈ।

```rust
use hio_req::{Next, pipe};

let service = async |req| client.execute(req).await;
let stack = pipe(service, async |req, next: Next<_>| {
  let resp = next.run(req).await?;
  Ok(resp)
});
let resp = stack(request).await?;
```

ਕਨਫ਼ਿਗ ਸੇਵ ਕਰਨ ਵਾਲੇ ਮਿਡਲਵੇਅਰ `Mid` ਨਾਲ ਲਾਗੂ ਹੁੰਦੇ ਹਨ: ਇਸਦਾ `run` ਮੈਥਡ ਅੰਦਰੂਨੀ ਸਰਵਿਸ ਨੂੰ ਜੇਨੈਰਿਕ ਪੈਰਾਮੀਟਰ ਵਜੋਂ ਲੈਂਦਾ ਹੈ, ਇਸਲਈ ਹੇਲਪਰ ਫੰਕਸ਼ਨਾਂ ਨੂੰ ਖਾਸ ਸਰਵਿਸ ਟਾਈਪ ਦਾ ਨਾਮ ਨਹੀਂ ਲਿਖਣਾ ਪੈਂਦਾ, ਫਿਰ ਵੀ ਪੂਰੀ ਤਰ੍ਹਾਂ ਮੋਨੋਮੋਰਫ਼ਾਈਜ਼ਡ ਰਹਿੰਦਾ ਹੈ।

- `retry_mid(RetryCfg)`: ਸਿਰਫ਼ ਆਈਡੀਓਟੈਂਟ ਮੈਥਡ ਦਾ ਰੀਤਰਾਈ ਕਰਦਾ ਹੈ; ਡਿਫ਼ੋਲਟ ਦੋ ਵਾਰ ਰੀਤਰਾਈ। `RetryCfg` `with_max_retry`, `with_delay`, `with_backoff` ਅਤੇ `with_retry_if` ਸਮਰੱਥ ਕਰਦਾ ਹੈ, ਬੁਲਟ-ਇਨ ਜੁਜ਼ਮੈਂਟ `UnexpectedEof`, ਕਨੈਕਸ਼ਨ ਰੀਸੈਟ, ਬ੍ਰੋਕਨ ਪਾਈਪ ਅਤੇ ਟਾਈਮਆਊਟ ਨੂੰ ਧਾੜ੍ਹੀਂਦਾ ਹੈ। ਜੋ ਰਿਸਪਾਂਸ ਬਾਡੀ ਰੀਪਲੇਬਲ ਨਹੀਂ ਹੁੰਦੀ (ਜਿਵੇਂ ਖੋਲ੍ਹੇ ਹੋਏ ਫਾਈਲ) ਉਸ ਰਿਕੁੈਸਟ ਦਾ ਰੀਤਰਾਈ ਨਹੀਂ ਕੀਤਾ ਜਾਂਦਾ।
- `timeout_mid(Duration)`: ਇੱਕ ਟ੍ਰਾਈ ਲਈ ਟਾਈਮਲਾਇਮਿਟ, ਟਾਈਮਆਊਟ 'ਤੇ `ReqError::Timeout` ਵਾਪਸ ਕਰਦਾ ਹੈ।
- `header_mid(name, value)`: ਜੇ ਫੀਲਡ ਮਿਸ਼ਰ ਹੈ ਤਾਂ ਇੱਕ ਕਰਦਾ ਹੈ।
- `bearer_auth_mid(token)`: `authorization: Bearer <token>` ਇੱਕ ਕਰਦਾ ਹੈ।

```rust
let resp = client
  .get("http://example.com/data")
  .send_with(retry_mid(RetryCfg::new().with_delay(Duration::from_millis(20))))
  .await?;
```

`Middleware::with` ਅਸਲ `AsyncFn` ਮਿਡਲਵੇਅਰ ਨੂੰ ਜੋੜਦਾ ਹੈ, `Middleware::with_mid` `Mid` ਕੰਸਟ੍ਰਕਟਰ ਨੂੰ ਜੋੜਦਾ ਹੈ, ਦੋਵੇਂ ਬਦਲ-ਬਦਲ ਕੇ ਚੇਨ ਕਰ ਸਕਦੇ ਹਨ।

## ਥ੍ਰੈਡ-ਲੋਕਲ ਡਿਫ਼ੋਲਟ ਕਲਾਇੰਟ

`install_default_client(client)` ਕੁਦਰਤੀ ਕਲਾਇੰਟ ਨੂੰ ਮੌਜੂਦਾ ਥ੍ਰੈਡ 'ਤੇ ਇੰਸਟਾਲ ਕਰਦਾ ਹੈ, `clear_default_client()` ਹਟਾਉਂਦਾ ਹੈ। ਇਸ ਤੋਰ ਬਾਅਦ ਫ੍ਰੀ ਫੰਕਸ਼ਨਾਂ ਦਾ ਸਿੱਧਾ ਕਾਲ ਕੀਤਾ ਜਾ ਸਕਦਾ ਹੈ, ਕਲਾਇੰਟ ਖੁੱਲ੍ਹ ਕੇ ਹੋਲਡ ਕਰਨ ਦੀ ਲੋੜ ਨਹੀਂ:

```rust
use hio_req::{get, post, install_default_client};

install_default_client(client);
let body = get("http://127.0.0.1:8080/").send().await?.into_buf()?;
let resp = post("http://127.0.0.1:8080/echo")
  .body_buf(b"hello".as_slice())
  .send()
  .await?;
```

ਫ੍ਰੀ ਫੰਕਸ਼ਨਾਂ ਵਿੱਚ `get`, `post`, `put`, `delete`, `head` ਅਤੇ `request(method, url)` ਸ਼ਾਮਲ ਹਨ, ਇਹ `DefaultRequestBuilder` ਵਾਪਸ ਕਰਦੀਆਂ ਹਨ, ਭੇਜਣ ਤੋਰ ਬਾਅਦ `DefaultResponse` ਮਿਲਦਾ ਹੈ। ਡਿਫ਼ੋਲਟ ਸਲਾਟ `thread_local! { LazyCell<RefCell<Option<...>>> }` ਵਿੱਚ ਸੰਭਾਲੀ ਗਈ ਹੈ, ਵਰਤੋਂ ਨਹੀਂ ਕੀਤੀ ਜਾਂਦੀ ਤਾਂ ਅਲੋਕੇਸ਼ਨ ਨਹੀਂ ਹੁੰਦੀ।

ਇਹ ਕੰਵੀਨੀਊਂਸ ਪਾਥ ਖਾਸ ਡ੍ਰਾਈਵਰ ਟਾਈਪ ਨੂੰ ਈਰੇਜ਼ ਕਰਨਾ ਚਾਹੀਦਾ ਹੈ, ਇਸਲਈ ਹਰ ਕਾਲ 'ਤੇ ਇੱਕ ਲੋਕਲ ਫਿਊਚਰ ਬਾਕਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ; ਟਾਈਪਿਡ `Client` ਅਤੇ ਪੂਰਾ ਮਿਡਲਵੇਅਰ ਪਾਈਪਲਾਈਨ ਜ਼ੀਰੋ-ਬਾਕਸਿੰਗ ਰਹਿੰਦਾ ਹੈ। ਕਲਾਇੰਟ ਇੰਸਟਾਲ ਨਹੀਂ ਕੀਤਾ ਜਾਂਦਾ ਤਾਂ ਭੇਜਣ 'ਤੇ `ReqError::NoDefaultClient` ਵਾਪਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।

## ਕਨੈਕਸ਼ਨ ਰੀਅੁਸ ਅਤੇ ਪ੍ਰੋਟੋਕੋਲ ਨਗੋਸ਼ੇਸ਼ਨ

HTTP/1.1 ਕਨੈਕਸ਼ਨ ਸਾਈਟ ਅਨੁਸਾਰ `ConnPool` ਵਿੱਚ ਰੱਖੇ ਜਾਂਦੇ ਹਨ। ਜੇ ਰਿਸਪਾਂਸ ਬਾਡੀ ਪੂਰੀ ਤਰ੍ਹਾਂ ਖਾਲੀ ਹੋ ਗਈ ਹੈ ਅਤੇ `keep-alive` ਸਹੀ ਹੈ, ਤਾਂ ਲੀਜ਼ `mark_reusable` ਨਾਲ ਪੂਲ ਵਿੱਚ ਵਾਪਸ ਜਾਂਦੀ ਹੈ; ਜੋ ਕਨੈਕਸ਼ਨ ਜਾਣ-ਬੁਝ ਕੇ ਛੱਡੇ ਗਏ ਹਨ, ਪ੍ਰੋਟੋਕੋਲ ਗਲਤੀ ਜਾਂ ਟਾਈਮਆਊਟ ਹੋਣ 'ਤੇ ਸਿੱਧੇ ਬੰਦ ਹੁੰਦੇ ਹਨ। ਐਕਜ਼ੀਕਿਊਟਰ 'ਤੇ 1 Hz ਰੀਸਾਈਕਲ ਹੁੱਕ ਪੁਰਾਣੇ ਆਈਡਲ ਕਨੈਕਸ਼ਨ ਸਾਫ਼ ਕਰਦਾ ਹੈ, `Client::idle_conn_cnt()`, `idle_site_cnt()` ਨਾਲ ਪੂਲ ਸਟੇਟ ਦੇਖੀ ਜਾ ਸਕਦੀ ਹੈ।

HTTP/2 ਕਨੈਕਸ਼ਨ ਸਾਈਟ ਅਨੁਸਾਰ ਸਿੰਗਲ-ਕੋਰ ਮੈਪ ਵਿੱਚ ਸੰਭਾਲੇ ਜਾਂਦੇ ਹਨ, ਇੱਕੋ ਕਨੈਕਸ਼ਨ 'ਤੇ ਕਈ ਰਿਕੁੈਸਟ ਆਪ-ਆਪ ਦੇ ਅਲੱਗ-ਥਲੱਗ `H2Stream` ਰੱਖਦੇ ਹਨ। ਜੇ ਕਨੈਕਸ਼ਨ ਨੂੰ `GOAWAY` ਮਿਲਦਾ ਹੈ, ਟ੍ਰਾਂਸਫ਼ਰ ਫੇਲ੍ਹ ਹੁੰਦਾ ਹੈ ਜਾਂ ਬੰਦ ਹੁੰਦਾ ਹੈ, ਤਾਂ ਅਗਲੀ ਲੱਭਣ 'ਤੇ ਉਹ ਹਟਾਇਆ ਜਾਂਦਾ ਹੈ ਅਤੇ ਜ਼ਰੂਰਤ ਅਨੁਸਾਰ ਨਵਾਂ ਬਣਾਇਆ ਜਾਂਦਾ ਹੈ; ਮੈਪ ਵਿੱਚ ਸਾਈਟ ਲਿਮਿਟ ਸੈੱਟ ਹੈ, ਹਾਨੇ 'ਤੇ ਪਹਿਲਾਂ ਅਣਉਪਯੋਗ ਕਨੈਕਸ਼ਨ ਹਟਾਏ ਜਾਂਦੇ ਹਨ।

ਪ੍ਰੋਟੋਕੋਲ ਚੁਣਦੇ ਸਮੇਂ:

- ਪਲੇਨਟੈਕਸਟ + `H2PriorKnowledge`: ਸਿੱਧਾ `TcpStream` ਵੰਡਿਆ ਜਾਂਦਾ ਹੈ, HTTP/2 ਪ੍ਰਾਇਅਰ-ਕਨੋਲੈਂਡਜ਼ ਭੇਜਿਆ ਜਾਂਦਾ ਹੈ।
- ਪਲੇਨਟੈਕਸਟ + ਹੋਰ ਸਟ੍ਰੈਟਜੀ: HTTP/1.1 ਦੀ ਵਰਤੋਂ ਕੀਤੀ ਜਾਂਦੀ ਹੈ।
- TLS: ਹੈਂਡਸ਼ੇਕ ਤੋਰ ਬਾਅਦ ALPN ਪੜ੍ਹਿਆ ਜਾਂਦਾ ਹੈ; ਜੇ `h2` ਨਗੋਸ਼ੇਸ਼ ਕੀਤਾ ਗਿਆ ਹੈ ਤਾਂ TLS ਸਟ੍ਰੀਮ ਵੰਡ ਕੇ HTTP/2 ਵਿੱਚ ਦਾਖ਼ਲ ਹੁੰਦਾ ਹੈ, ਨਹੀਂ ਤਾਂ HTTP/1.1 ਵਰਤਿਆ ਜਾਂਦਾ ਹੈ।

ਜੇ URL ਦਾ ਹੋਸਟ IPv4 ਜਾਂ IPv6 ਲਿਟੇਰਲ ਹੈ ਤਾਂ ਸਿੱਧਾ ਕਨੈਕਟ ਕੀਤਾ ਜਾਂਦਾ ਹੈ, DNS ਕੁਛੜੀ ਨਹੀਂ ਕੀਤੀ ਜਾਂਦੀ; ਹੋਰ ਹੋਸਟਾਂ ਲਈ RFC 8305 ਦੇ ਹੈਪੀ ਐਬਲਸ v2 ਅਨੁਸਾਰ: AAAA ਅਤੇ A ਦੀ ਪੁੰਜ ਕੁਛੜੀ, ਫੈਮਿਲੀ-ਅਨੁਸਾਰ ਇੰਟਰਲੀਵਿਡ ਸॉਰਟ, ਹਰ 250 ਮਿਲੀਸਿਕੰਟ ਬਾਅਦ ਅਗਲੀ ਕਨੈਕਸ਼ਨ ਸ਼ੁਰੂ ਕੀਤੀ ਜਾਂਦੀ ਹੈ, ਪਹਿਲੀ ਸਫ਼ਲ ਕਨੈਕਸ਼ਨ ਜਿੱਤਦੀ ਹੈ ਅਤੇ ਬਾਕੀ ਚੇਤਨਾਂ ਰੱਦ ਕੀਤੀਆਂ ਜਾਂਦੀਆਂ ਹਨ। ਕਿਸੇ ਵੀ ਫੈਮਿਲੀ ਦੀ ਕੁਛੜੀ ਫੇਲ੍ਹ ਜਾਂ ਖਾਲੀ ਹੋਣਾ ਦੂਜੀ ਫੈਮਿਲੀ ਨੂੰ ਰੋਕਦਾ ਨਹੀਂ।

ਰੀਡਾਇਰੈਕਟ ਡਿਫ਼ੋਲਟ ਅਧਿਕਤਮ 5 ਹਓਪ, 301, 302, 303, 307, 308 ਦੇ ਸਮਰੱਥਨ ਨਾਲ। 303 ਅਤੇ 301/302 ਦਾ ਗੈਰ-ਆਈਡੀਓਟੈਂਟ ਰਿਕੁੈਸਟ `GET` ਵਿੱਚ ਬਦਲ ਜਾਂਦਾ ਹੈ ਅਤੇ ਰਿਕੁੈਸਟ ਬਾਡੀ ਛੱਡ ਦਿੱਤੀ ਜਾਂਦੀ ਹੈ, ਇਸ ਲਈ ਰਿਕੁੈਸਟ ਬਾਡੀ ਦੱਸਣ ਵਾਲੇ ਫੀਲਡ ਹਟਾਏ ਜਾਂਦੇ ਹਨ; 307/308 ਮੈਥਡ ਅਤੇ ਰੀਪਲੇਬਲ ਰਿਕੁੈਸਟ ਬਾਡੀ ਬਰਕਰਾਰ ਰੱਖਦੇ ਹਨ, ਰੀਪਲੇ ਨਹੀਂ ਹੋ ਸਕਿਆ ਤਾਂ ਰਿਸਪਾਂਸ ਜਿਵੇਂ ਹੈ ਉਹੀ ਵਾਪਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ। ਰਿਲੇਟਿਵ `Location` RFC 3986 ਅਨੁਸਾਰ ਜੋੜਿਆ ਜਾਂਦਾ ਹੈ, `#fragment` ਵਰਗੇ ਸਿਰਫ਼ ਫਰੈਗਮੈਂਟ ਰਿਫ਼ਰੈਂਸ ਮੌਜੂਦਾ ਪਾਥ ਅਤੇ ਕੁਛੜੀ ਸਟ੍ਰਿੰਗ ਬਰਕਰਾਰ ਰੱਖਦੇ ਹਨ, ਕ੍ਰਾਸ-ਸੋਰਸ ਹਓਪ 'ਤੇ `authorization`, `cookie`, `proxy-authorization` ਅਤੇ ਪੁਰਾਣਾ `host` ਫੀਲਡ ਹਟਾਏ ਜਾਂਦੇ ਹਨ। ਹਓਪ ਖਤਮ ਹੋਣ 'ਤੇ `ReqError::TooManyRedirect` ਵਾਪਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ; `with_max_redirect` ਨੂੰ 0 'ਤੇ ਸੈਟ ਕਰਨ 'ਤੇ ਫੋਲੋ ਨਹੀਂ ਕੀਤਾ ਜਾਂਦਾ, ਸਿੱਧਾ `3xx` ਰਿਸਪਾਂਸ ਵਾਪਸ ਕੀਤਾ ਜਾਂਦਾ ਹੈ।

## ਮਾਡਿਊਲ ਬਣਾਵਟ

- `src/client.rs`: ਕਲਾਇੰਟ, ਬਿਲਡਰ, ਰਿਕੁੈਸਟ ਅਤੇ ਰਿਸਪਾਂਸ, ਡਿਫ਼ੋਲਟ ਕਲਾਇੰਟ ਅਤੇ ਪ੍ਰੋਟੋਕੋਲ ਡਿਸਪੈਚ।
- `src/mid.rs`: `AsyncFn` ਮਿਡਲਵੇਅਰ, `Next`, `pipe`, `Middleware` ਅਤੇ ਰੀਤਰਾਈ, ਟਾਈਮਆਊਟ, ਹੈੱਡਰ ਇੰਜੈਕਸ਼ਨ।
- `src/auth.rs`: URL ਪਰਸਿੰਗ ਅਤੇ 24 ਬਾਈਟ ਇਨਲਾਈਨ ਔਥਾਰਿਟੀ।
- `src/pool.rs`: ਸਾਈਟ ਅਤੇ ਕੁਲ ਆਧਾਰ 'ਤੇ ਨਿਯੰਤ੍ਰਿਤ ਆਈਡਲ ਕਨੈਕਸ਼ਨ ਪੂਲ ਅਤੇ ਰੀਸਾਈਕਲ ਹੁੱਕ।
- `src/h1.rs`: HTTP/1.1 ਮੇਸੇਜ ਸਕੈਨਿੰਗ, ਹੈੱਡਰ ਪਰਸਿੰਗ, ਚੰਕਡ ਡੀਕੋਡਿੰਗ ਅਤੇ ਰਿਕੁੈਸਟ ਐਨਕੋਡਿੰਗ।
- `src/hpack.rs`: RFC 7541 ਸਟੈਟਿਕ ਟੇਬਲ, ਸਟੈਂਡਰਡ Huffman ਐਨਕੋਡ/ਡੀਕੋਡ ਅਤੇ 4 KB ਡਾਇਨਾਮਿਕ ਟੇਬਲ।
- `src/h2.rs`: RFC 9113 ਫਰੇਮ ਐਨਕੋਡ/ਡੀਕੋਡ, ਦੋ-ਦਿਸ਼ਾ ਫਲੋ ਕੰਟਰੋਲ, ਸਟ੍ਰੀਮ ਸਟੇਟ ਮੈਸ਼ੀਨ ਅਤੇ ਕਨੈਕਸ਼ਨ ਇੰਟ੍ਰੀ।
- `src/error.rs`: ਇੱਕਜੋਟੀ `ReqError`, ਡਿਪੈਂਡੰਸੀ ਗਲਤੀਆਂ ਸਪਸ਼ਟ ਤੌਰ 'ਤੇ ਫਾਰਵਾਰਡ ਕੀਤੀਆਂ ਜਾਂਦੀਆਂ ਹਨ।
- `tests/client.rs`: HTTP/1.1, HTTP/2, ਫਾਈਲ ਆਪਲੋਡ, ਰੀਡਾਇਰੈਕਟ, JSON, ਮਿਡਲਵੇਅਰ, ਡਿਫ਼ੋਲਟ ਕਲਾਇੰਟ ਅਤੇ TLS ਈਂਡ-ਟੂ-ਈਂਡ ਕੇਸ।
- `tests/h2.rs`: HPACK ਐਨਕੋਡ/ਡੀਕੋਡ, ਫਰੇਮ ਸਟੇਟ ਮੈਸ਼ੀਨ, ਫਲੋ ਕੰਟਰੋਲ, ਕੈਂਸਲ ਅਤੇ ਵੇਕਅੱਪ ਰਿਗ੍ਰੈਸ਼ਨ ਕੇਸ।
- `tests/miri_mem.rs`: ਕੈਂਸਲ, ਅੱਧੀ-ਪੈਕੇਟ ਰੀਤਰਾਈ, ਸੱਟ੍ਰੀ ਕੈਂਸਲ, ਰੀਸਾਈਕਲ ਜ਼ੀਰੋ ਅਤੇ ਹਜ਼ਾਰ ਕਨੈਕਸ਼ਨ ਡੈਨਸਿਟੀ ਆਡਿਟ।

## ਟੈਸਟ

```sh
./test.sh
cargo nextest run -p hio_req --all-features
./tool/miriTest.js -p hio_req
```

`tests/miri_mem.rs` ਦੀ ਸਿਮੂਲੇਸ਼ਨ ਹਿੱਸੀ Miri ਦੇ ਟ੍ਰੀ ਬੋਰੋਜ਼ ਅਤੇ ਸਖ਼ਤ ਸੋਰਸ ਚੈੱਕ ਅਧੀਨ ਚੱਲਦੀ ਹੈ; ਅਸਲ ਲੂਪਬੈਕ ਹਿੱਸੀ Linux ਅਤੇ macOS 'ਤੇ ਹਜ਼ਾਰ ਕੀਪ-ਅਲਾਈਵ ਕਨੈਕਸ਼ਨ ਬਣਾਉਂਦੀ ਹੈ, `ktls_cnt`, `user_tls_size`, `rss_delta_kb` ਅਤੇ `kb_per_conn` ਪ੍ਰਿੰਟ ਕਰਦੀ ਹੈ, ਅਤੇ ਵੈਰੀਫਾਈ ਕਰਦੀ ਹੈ ਕਿ ਡਿਸਕ੍ਰਿਪਟਰ ਗਿਣਤੀ ਸ਼ੁਰੂਆਤੀ ਪੜਾਅ 'ਤੇ ਵਾਪਸ ਆਈ ਹੈ। Linux 'ਤੇ `ktls` ਐਨੇਬਲ ਹੈ ਅਤੇ ਕਰਨਲ ਵਿੱਚ `tls` ਮਾਡਿਊਲ ਲੋਡ ਹੈ ਤਾਂ `ktls_cnt` 1000 ਹੋਣਾ ਚਾਹੀਦਾ ਹੈ, `user_tls_size` 0 ਹੋਣਾ ਚਾਹੀਦਾ ਹੈ; ਨਹੀਂ ਤਾਂ ਯੂਜ਼ਰ-ਸਪੇਸ TLS 'ਤੇ ਵਾਪਸ ਆਉਂਦਾ ਹੈ, ਪ੍ਰਤੀ-ਕਨੈਕਸ਼ਨ ਆਕਾਈਲਪਤੀ 2 KB ਤੋਂ ਘੱਟ ਹੈ।

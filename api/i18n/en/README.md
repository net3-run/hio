# hio_api

A unified HTTP (HTTP/1.1, HTTP/2, HTTP/3), dynamic certificate caching, and streaming batch-processing framework built on the hio thread-local async runtime and [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) columnar binary codec.

All RPC requests use PUT uniformly; inputs, outputs, and business errors are all encoded with icode. A single request supports multiplexed concurrent invocations and server-side streaming push, and an incremental enum and browser-side calling module are auto-generated via pure convention-based, zero-macro scanning.

## Design Goals

- Unified multi-protocol server: HTTP/1.1 is provided by default, while TLS, HTTP/2 (fully in-house QUIC), and HTTP/3 are enabled on demand via features, exposing a consistent routing and streaming response abstraction.
- Thread-local lock-free architecture: Inherits hio's per-core exclusive event-loop model; hot paths introduce no cross-core locks, atomic operations, or dynamic-dispatch boxing, and the middleware chain is monomorphized at compile time.
- Grouped batch processing and multiplexed streaming: Supports mounting independent middleware on routes. Concurrent calls to the same route are packed into a single PUT; the server executes them concurrently and writes back in completion order via explicit frame-delimited streaming, while also supporting continuous server-side pushes for a single call.
- Write-head barrier mechanism: the code generator scans interface signatures at compile time for SetCookie or SetHeader and generates RpcHandler::writes_head. The server defers flushing response headers until all write-head calls complete, then merges the headers and resumes streaming output.
- Single-core lock-free dynamic certificate cache: loads on demand by SNI and coalesces concurrent requests, supports wildcard sharing and expiry callbacks. The same cache instance emits TCP and QUIC server configurations respectively based on ALPN.
- Pure-convention, zero-macro code generation: Uses Rust syntax parsing to scan the convention directory and public async functions, incrementally maintaining a function enumeration with never-reused IDs and a dispatcher, and generates on-demand tree-shakable JS modules and full type declarations aligned with [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js).
- Seamless automatic batching and CAPTCHA retry: The browser runtime auto-batches microtasks per route; server-side streaming calls are sent independently and support cancellation. When a CAPTCHA status code is triggered, popups are not merged—each call is retried individually with credentials returned via request headers.
- Zero-interruption restart and graceful shutdown: integrates a ShutdownFlag signal for draining, and provides a zero-packet-loss hot-restart flow on Linux in coordination with systemd, covering TCP migration and kernel-level QUIC routing based on DCID encoding.

## Module Layout

The api directory only retains the upper-level RPC suite:

- api/core (hio_api_core): The icode-based streaming batch-processing kernel, defining explicit response framing, State status codes, Ctx request context and property access, per-batch extractor caching, the RpcHandler::writes_head write-head barrier, and StreamTx.
- api/cookie (hio_api_cookie): Device Cookie middleware and DeviceId extractor; a single i Cookie carries a fixed-length identifier and issue date.
- api/captcha (hio_api_captcha): Captcha retry credential extractor, decoding the unpadded base64url in the c header.
- api/gen (hio_api_gen / hio-api-gen): a Rust syntax scanning and code-generation CLI tool that parses arguments via clap_args and produces an incrementally stable Func enum, a server-side dispatcher, frontend codec modules, and type declarations.
- api/js: the browser-side runtime _.js, providing a microtask-based auto-coalescing batch queue, streaming frame parsing, independent captcha retry, and status-code hooks.

## Backend Ergonomics

### Pure-Convention, Zero-Macro Interface Definition

Following the directory conventions of [hpc](https://github.com/i18n-site/hpc), public submodules under the root are scanned and correspond to route groups; public async functions within a submodule are exposed directly as interfaces without requiring procedural-macro annotations on business functions.

For example, the directory mapping is as follows:

- The pub mod pub_api in api/mod.rs is exposed as the routing module gen::pub_api
- pub async fn signin in api/auth.rs is exposed as an interface under that group.

Parameters are automatically classified by type during syntax parsing:

- Framework primitives and handles, including &Ctx, SetCookie, SetHeader, and StreamTx, are not included in the frontend parameter list.
- Extractors are uniformly declared via Ext, e.g. Ext(user): Ext<AuthUser>; business types use full paths, e.g. Ext<hio_srv_mw::Ip>, Ext<hio_api_cookie::DeviceId>, automatically extracted by the server-side context.
- All remaining parameters are mapped to front-end call arguments in declaration order, with the entire payload transmitted as icode.

Example business function:

```rust
use hio_api_core::{Ext, Result, SetCookie, State, StreamTx};
use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct User {
  pub id: u64,
  pub name: String,
}

#[derive(Encode, Decode)]
pub enum SigninErr {
  BadPassword,
  Locked,
}

// Unary call: omit the second generic parameter when no custom error type is needed.
pub async fn info(id: u64) -> Result<User> {
  Ok(User {
    id,
    name: "demo".into(),
  })
}

// Custom extractors and strongly-typed business errors.
pub async fn profile(
  user: Ext<AuthUser>,
  ip: Ext<hio_srv_mw::Ip>,
) -> Result<User, SigninErr> {
  let _ = ip;
  Ok(User {
    id: user.id,
    name: user.name,
  })
}

// Write-head interface: marked as true in the generated writes_head when the signature includes SetCookie or SetHeader
pub async fn signin(
  device: Ext<hio_api_cookie::DeviceId>,
  token: Ext<hio_api_captcha::CaptchaToken>,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  let _ = device;
  if token.as_ref().is_none() {
    // Returns a CAPTCHA status code with an optional challenge payload.
    return Err(State::Captcha.with(&gen_challenge().await?));
  }
  if pwd.len() < 6 {
    // Business errors are automatically converted to strongly-typed error frames via ?.
    Err(SigninErr::BadPassword)?;
  }
  cookie.set_max("sid", "token_val");
  Ok(User { id: 1, name: mail })
}

// Server-side streaming push: continuously emit entries via StreamTx.
pub async fn complete(
  tx: StreamTx<String>,
  prompt: String,
) -> Result<()> {
  for token in run_infer(&prompt) {
    // When the client disconnects, send returns an error; exit immediately and release the upstream task.
    if tx.send(&token).await.is_err() {
      break;
    }
  }
  Ok(())
}
```

### Extractors and Intra-Batch Caching

Concurrent calls in the same batch share the request context Ctx. Once a custom extractor implements Extract, it is cached by TypeId in the thread-local context within that batch, preventing multiple concurrent sub-calls from redundantly querying login state or the database.

```rust
use hio_api_core::{Ctx, Extract, Result, State};

pub struct AuthUser {
  pub id: u64,
  pub name: String,
}

impl Extract for AuthUser {
  async fn from_ctx(ctx: &Ctx) -> Result<Self> {
    let device = ctx.extract::<hio_api_cookie::DeviceId>().await?;
    let Some(user) = load_session(device.bin()).await? else {
      // Abort the current sub-call directly with a framework status code.
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Write-Header Barrier and Concurrent Execution

HTTP response headers must be sent before the first body chunk; otherwise the server can no longer emit Set-Cookie.

The code generator produces RpcHandler::writes_head(&self, func_id: u32) -> bool based on business function signatures; the server switches output mode depending on whether the batch contains write-head calls:

- For a normal batch without write-head interfaces, the outermost middleware flushes HTTP response headers immediately after writing them; sub-invocations execute concurrently and write frames back in completion order.
- When the batch contains write-head interfaces, all sub-invocations still launch concurrently, but flushing HTTP response headers is deferred until every write-head call completes; frames from earlier-finished normal calls are staged in a memory buffer. When the last write-head call finishes or exits early, the response headers are merged and sent immediately, the buffer is drained, and direct streaming output resumes.

### Routing, Middleware, and Startup

Routing uses chain-based generic assembly, supporting coexistence of plain HTTP routes and grouped batch-processing routes; all routes and middleware are monomorphized at compile time with no dynamic dispatch overhead. Layers wrap from inner to outer in registration order; later-registered layers sit on the outer side and receive requests first.

```rust
use hio::srv::Server;
use hio_api_captcha::CAPTCHA_HEADER;
use hio_api_cookie::CookieI;
use hio_srv::{Response, Router};
use hio_srv_mw::{BodyLimit, Cors, CorsOrigin, RealIp, TraceLog};

#[path = "gen/mod.rs"]
mod r#gen;

pub async fn run() -> hio::IoResult<()> {
  // Public group: mount the device-identifier Cookie middleware
  let pub_route = Router::new()
    .put("/pub", r#gen::pub_api::service())
    .layer(CookieI::new());

  // Auth group: optionally attach independent middleware before merging into the main route
  let auth_route = Router::new()
    .put("/auth", r#gen::auth_api::service())
    .layer(CookieI::new());

  let app = Router::new()
    // Regular HTTP route.
    .get("/health", || async { Response::ok("ok") })
    .merge(pub_route)
    .merge(auth_route)
    // Shared outer middleware.
    .layer(RealIp::new().trusted())
    .layer(
      Cors::new()
        .with_origin(CorsOrigin::Fixed(vec!["https://example.com".to_owned()]))
        // Cross-origin device cookies require credentials to be explicitly enabled
        .with_credential(true)
        // The captcha retry header requires explicit allowlisting
        .allow_header(CAPTCHA_HEADER),
    )
    .layer(BodyLimit::new(1024 * 1024))
    .layer(TraceLog::new());

  Server::bind("0.0.0.0:443")?
    .with_tls(tls_cfg)
    .with_ctrl_c()
    .serve(app)
    .await
}
```

The underlying hio_srv::Server provides driver-explicit entry points Server::on(core, addr) and Server::with_listener(listener); when the h3 feature is enabled, with_alt_svc and serve_h3(app, h3_cfg) allow serving HTTP/1.1, HTTP/2, and HTTP/3 on the same port simultaneously, sharing the same routing, middleware, and shutdown flag.

### Middleware and Request Utilities

Distilled from [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) and [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip) into thread-local middleware and extractors. Device Cookies are provided by `hio_api_cookie`, general-purpose HTTP middleware by `hio_srv_mw`, and captcha credentials by `hio_api_captcha`:

- CookieI: uses a single i cookie whose value is a sixteen-byte device identifier plus a fixed four-character issue date; when missing or malformed, random bytes are generated and delivered base64url-encoded, with attributes HttpOnly, Secure, Path=/, Partitioned, and a maximum four-hundred-day expiry.
- Auto-renewal: when the issue date exceeds the default ~12-day renewal interval or falls in the future, the same i is re-issued with an updated issue date; no response header is written for requests within the interval. Edge proxies use the first 22 characters as a stable routing key.
- Domain policy: defaults to CookieDomain::AUTO_TLD, which extracts the trailing public-suffix label from the request Host (adjustable via with_tld_level); CookieDomain::fixed for a specified fixed domain and CookieDomain::HOST_ONLY to scope to the current Host are also supported.
- RealIp: proxy headers are not trusted by default; after calling .trusted(), the client's real address is resolved in the priority order CF-Connecting-IP, X-Real-IP, X-Forwarded-For, falling back to the peer connection address when no header matches or trust is not enabled.
- CaptchaToken: reads the base64url captcha credential from the retry header c and injects it into the context for API verification.
- Cors: supports CorsOrigin::Any, CorsOrigin::Echo, and CorsOrigin::Fixed; automatically intercepts OPTIONS preflight requests and returns 204; by default only content-type is allowed, and the captcha header is appended via allow_header(hio_api_captcha::CAPTCHA_HEADER).
- BodyLimit: validates the request body byte-length limit at the middleware stage and returns 413 Payload Too Large when exceeded.
- TraceLog: when the corresponding Info log target is enabled, records each request's method, path, status code, peer address, and microsecond duration.

## Wire Protocol and Status Codes

### Request and Response Framing

The request method is fixed to PUT; the body is a single icode-encoded CallLi:

- id_li: a list of call sequence numbers; sequence numbers are unique within the same batch.
- func_li: List of function enum ordinals
- arg_li: List of icode-encoded byte payloads for the corresponding arguments

The response returns HTTP 200, using explicit length-based framing within HTTP/1.1 Transfer-Encoding: chunked or the DATA stream of HTTP/2 and HTTP/3; parsing is independent of transport-layer segmentation boundaries:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Within the same batch, different call_ids are written back in actual completion order; a server-side streaming endpoint emits multiple consecutive StreamItem frames for the same call_id, followed by a StreamEnd or error frame. When call_id is 0, it indicates a batch-level framing error such as decode failure, count overflow, or size limit exceeded.

### Status Code Definitions

The underlying representation uses u8 for individual call status; the framework reserves the following semantics:

- Ok: Unary call succeeded; payload is the icode bytes of the return value
- StreamItem: Single streaming data item; payload is the icode bytes of the item type
- StreamEnd: Streaming completed normally; payload is empty
- Err: Business-layer error returned; payload is the icode bytes of the endpoint error type
- Captcha: Human verification required; payload is optional captcha challenge data
- NeedSignin: Not signed in or session expired
- NoPermission: Insufficient permissions
- RateLimit: Rate limit triggered
- MissFunc: Function ordinal not found or has been decommissioned
- ArgsInvalid: failure to decode the request body, input arguments, or the captcha request header.
- BatchLimit: Call count or payload size per batch exceeded the limit
- Internal: Unexpected internal server error
- MiddlewareErr: Middleware rejected or failed to execute

### Captcha Retry Mechanism

When multiple concurrent sub-calls trigger Captcha simultaneously, the frontend does not merge the captcha prompts; instead, it independently invokes the user-registered async captcha function for each call_id, then re-sends a single PUT request carrying the base64url credential in HTTP request header `c` directly to the server.

## Code Generation and Incremental Evolution

### Scanning and CLI Arguments

The CLI tool parses arguments via clap_args and scans public modules and functions under a specified source directory:

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

- Positional argument: path to the Rust API source directory (containing mod.rs or lib.rs).
- --rs: Output directory for generated Rust enums, route bindings, and the dispatcher
- --js: Output directory for generated frontend codecs, endpoint functions, and type declarations
- --runtime: Import path for the frontend runtime in generated code; defaults to ./_.js
- --icode-pkg: the import package name for the icode base runtime in generated code; defaults to @i18n.site/icode.
- --bigint-type: maps a specified type alias to BigInt codec (u64n or i64n); supports comma-separated values or repeated flags.

### Incrementally Stable Enums and Argument Struct Generation

Each scan first reads the existing generated files and aligns numbering by function full name; new functions receive the next sequential number, deleted functions retain their number as a comment placeholder that is never reused, and a restored function of the same name continues to use its original number, ensuring protocol compatibility across versions during gray releases and hot restarts:

```rust
// DON'T EDIT , GEN BY hio_api_gen

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Func {
  PubInfo = 1,
  // PubLegacy = 2,
  AuthSignin = 3,
  AuthComplete = 4,
}
```

For business function arguments (excluding framework parameters), the following rules apply automatically:

- Zero business arguments: send an empty payload directly; no struct is generated.
- A single business argument that is already a custom struct: reuse that struct directly.
- Single scalar, container, or enum input parameters, as well as multi-parameter functions, automatically synthesize a hidden input struct in the generated file to carry icode metadata trailing annotations, making it easy to append optional parameters at the tail later without breaking old-client compatibility.
- If a business function accepts arguments as &str or &[u8], the generated argument struct automatically carries lifetime parameters and borrows from the request buffer with zero-copy decoding; trailing consecutive Option parameters are automatically annotated with icode default-value markers.

### Type Reachability Tracking and Validation

The scanner starts from the root interface types exposed by each route and traces downward through arguments, return values, StreamTx items, and business errors to track custom structs, enums, and type aliases referenced across modules and the workspace:

- Only types actually reachable from the interface are generated; internal private data structures are not exposed to the frontend.
- Generic structs are monomorphized per interface type arguments; type aliases are transparently resolved.
- Field-level skip and const default attributes are synchronized; if a default value contains a complex expression that cannot be evaluated on the static side, a scan-time error is reported.
- For integer types requiring full sixty-four-bit precision, --bigint-type maps a specified alias to BigInt codec to avoid precision loss from browser double-precision floats.
- If a reachable custom type lacks the icode Encode or Decode derive, the scan phase reports an error with the exact file path.

### JS Artifact Structure and Comment Pass-through

Following the static compilation style of [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), frontend code generation is implemented in pure Rust with no dependency on a host Node or Bun runtime:

- Structs and tuples retain their compact positional-array representation; at compile time, repeatedly used native combinators are extracted into shared _e.js and _d.js; same-wire-signature types are automatically re-exported for reuse, enabling tree-shaking by the bundler on demand.
- A field-index constant object is generated in sync with each struct, supporting both array destructuring and name-based field access via index constants, with zero object-wrapping overhead.
- Payload-less enums generate named integer constant objects; payload-carrying enums generate discriminated tuple unions; business error enums and structs are automatically bound to the error decoder of the corresponding call.
- Each interface file imports the basic invocation primitives from ./_.js, automatically binding the function ID, input encoder, output decoder, and error decoder.
- It also synchronously generates complete .d.ts declaration files, using TypeScript named tuples to preserve all field names, field-index constant types, and enum variant definitions.
- Extracts doc comments from Rust source and automatically passes them through to functions, parameters, structs, fields, and enum variants in the generated .js and .d.ts files.

## Frontend ergonomics

### Runtime configuration

The frontend runtime ./_.js exports State, StatusError, and the following environment configuration hooks:

```js
import { onStatus, setBase, setBatchCfg, setCaptcha, State } from './_.js'

// Set the API base address or route prefix
setBase('/api')

// Optional: adjust the batch limit (default: up to 64 items and 256 KiB per batch).
setBatchCfg({ maxLen: 64, maxBytes: 256 * 1024 })

// Register asynchronous CAPTCHA popup logic; each trigger invokes it separately without merging
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Register a global status-code hook; the return value can be used to unsubscribe.
const off = onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Business calls and automatic batching

Generated frontend functions behave identically to regular async functions; the runtime maintains a pending queue per route and supports passing signal and headers via an optional trailing parameter:

```js
import { info, profile, User } from './pub.js'
import { complete, signin, SigninErr } from './auth.js'

// Calls to the same route within the same event loop are automatically merged into a single PUT via microtasks
const [user, userProfile] = await Promise.all([
  info(1),
  profile(),
])
// Fields can be accessed via destructuring or struct-index constants, with no additional wrapper objects
const [uid, name] = user
console.log(uid, name, user[User.name])

// Strongly typed business errors are automatically decoded and then thrown
try {
  await signin('a@example.com', '123')
} catch (err) {
  if (err === SigninErr.BadPassword) {
    console.log('Incorrect password')
  }
}

// Server-side streaming pushes return an AsyncIterable and support active cancellation via AbortSignal
const ac = new AbortController()
for await (const chunk of complete('Hello', { signal: ac.signal })) {
  processChunk(chunk)
}
```

Batching and direct-send rules:

- Unary calls on the same route are enqueued, and a microtask is scheduled on the first item to flush the queue in bulk; when the queue item count or encoded byte count reaches the limit, the batch is sent immediately.
- Retry calls carrying the captcha header c, oversized payloads exceeding the single-batch byte threshold, and server-side streaming calls automatically bypass the batch queue and issue independent PUT requests, preventing a frontend cancellation of a streaming request from inadvertently cutting short short calls in the same batch.

## Dynamic Certificate Cache

For multi-domain TLS and QUIC scenarios, provides a certificate-loading contract and a single-core lock-free cache:

- Decoupled storage adaptation: hio_cert_trait::CertLoader does not require a Send bound, so the underlying layer can directly hold a thread-local connection pool; load accepts an optional SNI (returns CertScope::Default when SNI is absent) and supports Exact and Wildcard scopes.
- Concurrent coalescing and eviction: hio_cert::CertStore is shared via a per-core Rc; concurrent cold loads for the same domain are coalesced into a single upstream fetch with timeout control; supports S3-FIFO and LRU eviction policies, negative caching for empty results and errors, and background periodic cleanup.
- Expiry-safe removal: when an expired certificate is detected, an ExpiredCert containing the leaf certificate's SHA-256 fingerprint is passed to CertLoader::remove, preventing accidental deletion of a newly issued certificate under concurrent renewal.
- Cross-protocol reuse: the same CertStore generates and caches TCP and QUIC server configurations via resolve_tcp and resolve_quic according to the configured ALPN lists, and implements the SniResolve interface for direct integration with the TLS handshake.

## Graceful shutdown and zero-interruption restarts

### Shutdown signals and connection draining

The server monitors interrupt and termination signals via hio_signal::ShutdownFlag (Server::with_shutdown_flag or the façade Server::with_ctrl_c):

- Upon receiving the signal, immediately stop accepting new connections, wake up and close idle long-lived connections; simultaneously send GOAWAY frames to active HTTP/2 and HTTP/3 connections to notify clients to migrate.
- Wait for in-flight requests and active streams to complete naturally within the drain_timeout window, then gracefully reclaim remaining connections and terminate the process on timeout.

### Linux Hot Restart and systemd Integration

Targeting a Linux per-core independent event-loop architecture, hio_restart and hio_quic_dcid work together to achieve zero-packet-loss hot restart:

- Kernel-level traffic splitting and TCP migration: each worker core listens on the port via SO_REUSEPORT; on Linux, KernelRouter creates a shared map and attaches a BpfProg (BPF_PROG_TYPE_SK_REUSEPORT). Once the new instance is ready, the active_gen generation is switched to route new connections to the new process, while net.ipv4.tcp_migrate_req migrates handshake connections not yet retrieved by accept.
- DCID-based QUIC routing: the QUIC server encodes the magic version, generation number, and worker core ID into the destination connection identifier DcidRoute. During the upgrade window, the eBPF program routes long-header handshake packets to the new generation and short-header data packets carrying the old generation back to the corresponding core of the old process, which cooperates by issuing HTTP/3 GOAWAY to guide client migration.
- systemd coordination flow: the service unit uses Type=notify mode; SdNotify reports Ready, Reloading, and Stopping states to systemd, and hands off the BPF map file descriptor via a Unix domain socket before notifying the old instance to drain.
- Development machine and restricted environment fallback: on macOS or in environments lacking CAP_BPF / CAP_NET_ADMIN privileges, the system automatically degrades to handing off the listening file descriptor via a Unix domain socket SCM_RIGHTS (handoff_listener) and completes connection draining in conjunction with GOAWAY.

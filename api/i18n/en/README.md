# hio_api

A unified HTTP and streaming batch-processing API framework built on the hio thread-local asynchronous runtime and the [icode](https://atomgit.com/i18n-site/rs/tree/main/icode) columnar binary codec.

All requests uniformly use PUT; inputs, outputs, and business errors are all icode-encoded. A single request supports multiplexed concurrent calls and server-side streaming pushes, and automatically generates incremental enumerations and browser-side call modules through pure-convention, zero-macro scanning.

## Design Goals

- Unified multi-protocol server: HTTP/1.1 is provided by default; HTTP/2 and fully in-house QUIC / HTTP/3 are enabled on demand via features, exposing a consistent routing and streaming-response abstraction.
- Thread-local lock-free architecture: Inherits hio's per-core exclusive event-loop model; hot paths introduce no cross-core locks, atomic operations, or dynamic-dispatch boxing, and the middleware chain is monomorphized at compile time.
- Grouped batch processing and multiplexed streaming: Supports mounting independent middleware on routes. Concurrent calls to the same route are packed into a single PUT; the server executes them concurrently and writes back in completion order via explicit frame-delimited streaming, while also supporting continuous server-side pushes for a single call.
- Compile-time write-header barrier: Interfaces that modify response headers are marked via a feature; the server executes same-batch calls concurrently while deferring header emission, then flushes headers uniformly once all write-header calls are ready and resumes streaming output.
- Pure-convention, zero-macro code generation: Uses Rust syntax parsing to scan the convention directory and public async functions, incrementally maintaining a function enumeration with never-reused IDs and a dispatcher, and generates on-demand tree-shakable JS modules and full type declarations aligned with [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js).
- Seamless automatic batching and CAPTCHA retry: The browser runtime auto-batches microtasks per route; server-side streaming calls are sent independently and support cancellation. When a CAPTCHA status code is triggered, popups are not merged—each call is retried individually with credentials returned via request headers.
- Zero-interruption restart and graceful shutdown: Integrates Ctrl+C and signal-based drain; on Linux, provides a zero-packet-loss hot-restart workflow in coordination with systemctl, covering TCP migration and Cloudflare-style QUIC connection-ID kernel routing.

## Module Layout

The entire workspace is consolidated under the api directory, split into independent packages by responsibility:

- api/srv: The unified HTTP server engine, with built-in HTTP/1.1 zero-copy parsing, chunked streaming, generic routing and middleware stacks, graceful shutdown, and a Linux hot-restart engine; h2 and h3 are enabled via features.
- api/quic: A fully in-house QUIC protocol stack built purely on hio, combining per-core UDP GSO/GRO, TLS 1.3 handshake, congestion control, and generation-plus-core-number connection-ID encoding.
- api/h3: A fully in-house HTTP/3 and QPACK codec implementation built on hio, providing streaming frame I/O and GOAWAY drain capability.
- api/core: The icode-based streaming batch-processing kernel, defining explicit response framing, status codes, request context, extractor caches, write-header barrier, and built-in middleware.
- api/gen: A Rust syntax-scanning and code-generation CLI tool that parses arguments via clap_args, producing incremental function enumerations, server-side dispatch glue, front-end codec modules, and type definitions.
- api/js: The browser-side runtime template ./_.js, providing an automatic batching queue, streaming frame parser, CAPTCHA callback registration, and status-code hooks.

## Backend Ergonomics

### Pure-Convention, Zero-Macro Interface Definition

Following the directory conventions of [hpc](https://github.com/i18n-site/hpc), public submodules under the root are scanned and correspond to route groups; public async functions within a submodule are exposed directly as interfaces without requiring procedural-macro annotations on business functions.

For example, the directory mapping is as follows:

- pub mod user in api/mod.rs is mounted to the default or a specified route group.
- pub async fn signin in api/auth.rs is exposed as an interface under that group.

Parameters are automatically classified by type during syntax parsing:

- Framework-built-in extractors and handles—including &Ctx, Ip, DeviceId, SetCookie, SetHeader, and StreamTx—are excluded from the front-end parameter list.
- User-defined extractors are uniformly declared via an Ext wrapper, e.g. Ext(user): Ext<AuthUser>, and are likewise extracted automatically from the server context.
- All remaining parameters are mapped to front-end call arguments in declaration order, with the entire payload transmitted as icode.

Example business function:

```rust
use hio_api_core::{DeviceId, Ext, Ip, Result, SetCookie, State, StreamTx};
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
  Ext(user): Ext<AuthUser>,
  ip: Ip,
) -> Result<User, SigninErr> {
  let _ = ip;
  Ok(User {
    id: user.id,
    name: user.name,
  })
}

// Write-header interface: interfaces whose signature includes SetCookie or SetHeader are marked WritesHead at compile time.
pub async fn signin(
  device: DeviceId,
  cookie: SetCookie,
  mail: String,
  pwd: String,
) -> Result<User, SigninErr> {
  if !device.captcha_ok() {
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
use hio_api_core::{Ctx, DeviceId, Extract, Result, State};

pub struct AuthUser {
  pub id: u64,
  pub name: String,
}

impl Extract for AuthUser {
  async fn from_ctx(ctx: &Ctx) -> Result<Self> {
    let device = ctx.extract::<DeviceId>().await?;
    let Some(user) = load_session(device.id()).await? else {
      // Abort the current sub-call directly with a framework status code.
      return Err(State::NeedSignin.into());
    };
    Ok(user)
  }
}
```

### Write-Header Barrier and Concurrent Execution

HTTP response headers must be sent before the first body chunk; otherwise the server can no longer emit Set-Cookie.

The framework records at compile time, via the WritesHead feature, whether each generated service writes headers:

- For a batch with no write-header interfaces, the outer middleware flushes HTTP response headers immediately after writing them; sub-calls execute concurrently and frames are written back with zero latency in completion order.
- For a batch containing write-header interfaces, all sub-calls still start concurrently, but HTTP response headers are deferred until every write-header interface has finished. Frames from regular calls that complete early are buffered in memory; when the last write-header interface completes, response headers are merged and flushed immediately, then the buffer is drained and pass-through streaming resumes.

### Routing, Middleware, and Startup

Routes use an axum-style chained assembly, supporting coexistence of regular HTTP routes and grouped batch-processing routes; all routes and middleware are composed generically with no dynamic-dispatch overhead.

```rust
use hio_api_core::{Cors, CookieI, RealIp};
use hio_api_srv::{Response, Router, Server};

mod gen;

pub async fn run() -> hio::IoResult<()> {
  let app = Router::new()
    // Regular HTTP route.
    .get("/health", || async { Response::ok("ok") })
    // Public group: automatically issues and renews the device-identifier cookie i.
    .route(
      "/pub",
      gen::pub_api::service().layer(CookieI::auto_tld()),
    )
    // Auth group: mounts independent rate-limiting and login-verification middleware.
    .route(
      "/auth",
      gen::auth_api::service()
        .layer(RateLimit::per_ip(60))
        .layer(CookieI::auto_tld()),
    )
    // Shared outer middleware.
    .layer(RealIp::trusted())
    .layer(Cors::allow_origins(["https://example.com"]));

  Server::bind("0.0.0.0:443")
    .with_tls(tls_cfg)
    .with_graceful_restart(restart_cfg)
    .serve(app)
    .await
}
```

### Built-in Middleware and Request Utilities

Referring to [set_cookie](https://atomgit.com/i18n-site/rs/tree/main/set_cookie) and [x_real_ip](https://atomgit.com/i18n-site/rs/tree/main/x_real_ip), these are distilled into thread-local middleware and extractors:

- CookieI: Parses `i` from the request Cookie header as a device identifier; when missing or invalid, generates random bytes, encodes them as base64url, and sets the cookie with attributes HttpOnly, Secure, Path=/, Partitioned, and a maximum validity of 400 days.
- Auto-renewal: Works in conjunction with a short-lived auxiliary cookie `r`; when a request carries a valid `i` but `r` has expired or is missing, both `i` and `r` are automatically re-issued, ensuring long-term validity of active device identifiers while avoiding redundant response-header writes on every request.
- Domain policy: Configurable as a fixed domain, auto-extracted from the request Host to the registrable domain, or left empty to scope to the current Host only.
- RealIp: Resolves the client's real address in priority order of CF-Connecting-IP, X-Real-IP, and X-Forwarded-For; falls back to the connection peer address when no header matches or proxy trust is not enabled.
- CaptchaToken: Reads the base64url captcha credential from the retry request header `c` and injects it into the context for verification by the endpoint or gateway middleware.

## Wire Protocol and Status Codes

### Request and Response Framing

The request method is fixed to PUT; the body is a single icode-encoded CallLi:

- id_li: List of call sequence numbers, monotonically increasing within the current batch
- func_li: List of function enum ordinals
- arg_li: List of icode-encoded byte payloads for the corresponding arguments

The response returns HTTP 200. Within HTTP/1.1 Transfer-Encoding: chunked or HTTP/2 / HTTP/3 DATA streams, explicit length framing is used; parsing is entirely independent of transport-layer segment boundaries:

```text
[uvarint call_id][u8 state][uvarint payload_len][payload_bytes]
```

Within the same batch, different call_ids are written back in actual completion order (out of sequence); a server-side streaming endpoint emits multiple consecutive StreamItem frames for the same call_id, followed by a StreamEnd or error frame.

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
- ArgsInvalid: icode decoding of the request body or arguments failed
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

- Positional argument: Path to the Rust API source directory
- --rs: Output directory for generated Rust enums, route bindings, and the dispatcher
- --js: Output directory for generated frontend codecs, endpoint functions, and type declarations
- --runtime: Import path for the frontend runtime in generated code; defaults to ./_.js
- --icode-pkg: Package name for the icode base runtime imported in generated code

### Incrementally Stable Enums and Argument Struct Generation

Each scan first reads the existing generated files and aligns numbering by fully-qualified function name; new functions receive the next available ordinal, while removed functions retain their ordinal as a commented-out placeholder that is never reused, ensuring protocol compatibility across versions during canary releases and hot restarts:

```rust
// DON'T EDIT , GEN BY hio_api_gen

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
- A single scalar, container, or enum argument, or a multi-argument function: a hidden argument struct is synthesized in the generated file, inherently carrying icode metadata trailers, so that optional parameters can later be appended at the tail without breaking backward compatibility with older clients.
- If a business function accepts arguments as &str or &[u8], the generated argument struct automatically carries lifetime parameters and borrows from the request buffer with zero-copy decoding; trailing consecutive Option parameters are automatically annotated with icode default-value markers.

### Type Reachability Tracking and Validation

The scanner starts from the root interface types exposed by each route and traces downward through arguments, return values, StreamTx items, and business errors to track custom structs, enums, and type aliases referenced across modules and the workspace:

- Only types actually reachable from the interface are generated; internal private data structures are not exposed to the frontend.
- Generic structs are monomorphized per interface type arguments; type aliases are transparently resolved.
- Field-level skip and const default attributes are synchronized; if a default value contains a complex expression that cannot be evaluated on the static side, a scan-time error is reported.
- For 64-bit integers exceeding 53-bit precision, a conventional alias mapping to BigInt codecs is supported to avoid browser precision loss.
- If a reachable custom type lacks the icode Encode or Decode derive, the scan phase reports an error with the exact file path.

### JS Artifact Structure and Comment Pass-through

Following the static compilation style of [icode.js](https://atomgit.com/i18n-site/rs/tree/main/icode.js), frontend code generation is implemented in pure Rust with no dependency on a host Node or Bun runtime:

- Structs and tuples retain their compact positional-array representation; at compile time, repeatedly used native combinators are extracted into shared _e.js and _d.js; same-wire-signature types are automatically re-exported for reuse, enabling tree-shaking by the bundler on demand.
- A field-index constant object is generated in sync with each struct, supporting both array destructuring and name-based field access via index constants, with zero object-wrapping overhead.
- Payload-less enums generate named integer constant objects; payload-carrying enums generate discriminated tuple unions; business error enums and structs are automatically bound to the error decoder of the corresponding call.
- Each interface file imports the basic invocation primitives from ./_.js, automatically binding the function ID, input encoder, output decoder, and error decoder.
- It also synchronously generates complete .d.ts declaration files, using TypeScript named tuples to preserve all field names, field-index constant types, and enum variant definitions.
- It fully extracts documentation comments from the Rust source code and automatically propagates them to the corresponding functions, parameters, structs, fields, and enum variants in the generated .js and .d.ts files.

## Frontend ergonomics

### Runtime configuration

The frontend runtime ./_.js exports environment configuration and hooks:

```js
import { onStatus, setBase, setCaptcha, State } from './_.js'

// Set the API base address or route prefix
setBase('/api')

// Register asynchronous CAPTCHA popup logic; each trigger invokes it separately without merging
setCaptcha(async (challenge) => {
  const token = await openCaptchaModal(challenge)
  return token
})

// Register a global status-code hook, such as redirecting to the login page or showing a rate-limit prompt
onStatus(State.NeedSignin, () => {
  location.href = '/login'
})
```

### Business calls and automatic batching

The generated frontend functions are fully consistent with ordinary asynchronous functions. At runtime, they maintain a pending queue per route, inspired by Redis auto-pipeline:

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

- Unary calls to the same route are queued, and a microtask is scheduled to flush them all when the first entry is added, with zero additional waiting latency; when the number of queue entries or the encoded byte count reaches its upper limit, they are sent immediately ahead of schedule.
- Retry calls carrying the CAPTCHA request header c, oversized payloads exceeding the single-batch size threshold, and server-side streaming calls automatically bypass the batching queue and initiate separate PUT requests, preventing short calls in the same batch from being inadvertently terminated when the frontend cancels a streaming request.

## Graceful shutdown and zero-interruption restarts

### Shutdown signals and connection draining

The server listens for interrupt and termination signals via hio_ctrl_c and hio_signal:

- Upon receiving a signal, it immediately stops accepting new connections and sends GOAWAY frames to active HTTP/2 and HTTP/3 connections to notify clients to migrate.
- It waits for in-flight requests and active streams to complete naturally within the timeout window, then orderly reclaims any remaining connections and exits the process.

### Linux hot restarts with systemctl

For a multi-core Linux architecture with an independent event loop per core, smooth upgrades are achieved with zero packet loss and zero user-space forwarding by sharing kernel-level routing state:

- Per-core port reuse for listening: each worker thread independently binds a listening socket using SO_REUSEPORT; combined with the kernel's tcp_migrate_req parameter, when the old listening socket is closed, three-way handshake connections not yet dequeued from the kernel queue are automatically migrated to the new process's socket.
- Unified eBPF traffic steering: the same BPF_PROG_TYPE_SK_REUSEPORT program is attached to the socket group, and an atomically updated generation switch toggles ownership between the old and new processes; all newly established connections go to the new process, avoiding contention between the old and new processes during the upgrade window.
- Cloudflare-style QUIC connection routing: the QUIC server encodes the current generation number and worker-core number into the destination connection identifier (DCID); during an upgrade, the eBPF program delivers all new handshake packets to the new process, precisely routes remaining short-header packets carrying the old generation number back to the corresponding core in the old process, and the old process issues an HTTP/3 GOAWAY to guide clients through a smooth migration.
- systemd collaboration flow: the service unit uses Type=notify, and the process reports READY=1, RELOADING=1, and STOPPING=1 to systemd via a notification socket; ExecReload starts a new instance and hands over the shared mmap table file descriptors through a Unix-domain socket, and after the new instance is ready and switches generations, it sends a draining signal to the old instance.
- Fallback for development machines and restricted environments: on macOS or in containers lacking BPF permissions, the system automatically falls back to handing over the listening file descriptor via Unix-domain socket SCM_RIGHTS, and completes connection draining in combination with GOAWAY.

## Phased roadmap

- Benchmarking and research: pull mature industry implementations of HTTP, routing, QUIC, and HTTP/3 as references to determine parsing boundaries, interoperability test suites, and benchmark baselines.
- HTTP/1.1 server and hot restarts: complete generic routing, the middleware stack, chunked streaming sends, Ctrl+C shutdown, and the Linux zero-interruption hot-restart engine.
- Streaming batch processing and built-in middleware: implement explicit icode framing, the WritesHead write barrier, StreamTx, CookieI, RealIp, and the CAPTCHA extractor.
- Code generation and frontend runtime: complete pure-convention, macro-free scanning, incremental enums, icode.js-style output generation, and the automatic-batching browser runtime, and get the full-chain tests passing.
- HTTP/2 server: reuse and extend the underlying H2 encoding/decoding capabilities, and complete server-side multiplexed streaming responses and GOAWAY draining.
- Fully in-house QUIC and HTTP/3: based on per-core UDP batch sending/receiving and TLS 1.3, complete fully in-house QUIC and HTTP/3, enable DCID-based kernel hot restarts, and complete interoperability testing and stress testing.

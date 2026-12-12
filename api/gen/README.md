[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/api/gen/README.md) [![简体中文](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/api/gen/i18n/zh/README.md)

# hio_api_gen

Zero-macro scanner and code generator for the hio API stack.

It reads a conventional Rust API directory, resolves every wire type reachable from public async functions, and writes a stable Rust dispatcher plus browser modules whose icode bytes match the server exactly.

- [Install](#install)
- [Usage](#usage)
- [Scan Convention](#scan-convention)
- [Stable Function Ids](#stable-function-ids)
- [Argument Wrapping](#argument-wrapping)
- [Type Reachability](#type-reachability)
- [JS Output](#js-output)
- [Limits](#limits)

## Install

```sh
cargo install --path api/gen
```

## Usage

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

Parameters:

- `<api_dir>`: directory holding `mod.rs` or `lib.rs`; every public submodule is one route group.
- `--rs`: output directory of `func.rs`, `mod.rs` and one dispatcher per route.
- `--js`: output directory of the codecs, constants and `.d.ts` declarations.
- `--runtime`: import path of the frontend runtime, `./_.js` by default.
- `--icode-pkg`: package name or source path of the frontend icode runtime, `@i18n.site/icode` by default.
- `--bigint-type`: type alias names that must map to the `u64n` or `i64n` BigInt codecs; repeat the flag or separate names with commas.

## Scan Convention

A route is a public module directly under `api_dir`. Every public `async fn` inside it is an API; its parameter order is the wire order. Public modules nested below a route stay in that route's group.

Framework arguments are removed from the frontend signature:

- `&Ctx`.
- `SetCookie` and `SetHeader`, which also mark the function as one that writes response headers.
- `Ext<T>`, extracted from the request context and passed as `Ext(Rc<T>)`.
- `StreamTx<T>`, which makes the function a server-streaming call whose item type is `T`.

Every other argument is a business argument. A function returns `hio_api_core::Result<T>` or `hio_api_core::Result<T, E>`; a streaming function returns `hio_api_core::Result<()>` or `hio_api_core::Result<(), E>`. A wire-level `Result<T, E>` argument or stream item keeps both type arguments and renders as `core::result::Result`.

Generated paths must be ASCII. They are compared after ASCII case folding, against the built-in files and each other, before anything is written; a non-ASCII path or a collision aborts the run.

## Stable Function Ids

The generator reads the previous `Func` enum before writing. Existing variants keep their ids, retired variants stay as `// Variant = Id,` comments, and new variants continue after the highest id ever used. An id is never reused for a different function, so a rolling upgrade keeps old clients compatible. Ids come only from `func.rs` in the output directory; if it is missing while other generated files remain, unreadable or cannot be parsed, generation aborts instead of renumbering. Deleting the whole output directory is the explicit way to renumber every function.

## Argument Wrapping

Business arguments are decoded in one place:

- No business argument: the request payload is empty.
- One business argument that is a struct: the struct is decoded directly.
- One scalar, container, tuple or enum, or two or more arguments: a hidden `#[derive(icode::Decode)] struct __<Route><Fn>Args` is generated.
- `&str` keeps its borrow, so the wrapper gains a lifetime; `&[u8]` is stored as `Vec<u8>` and borrowed again at the call.
- Consecutive trailing `Option<T>` arguments get `#[icode(default)]`, so an older client may omit them.

Each route also gets a `Service` implementing `RpcHandler` and a `service()` constructor for `Router::put`.

## Type Reachability

The scanner follows arguments, success values, stream items and business errors through `mod`, `use` and `pub use`, including path dependencies of the surrounding workspace. Only reachable types are emitted.

- Generic structs and enums are monomorphized per concrete argument list.
- `type` aliases are expanded; `--bigint-type` aliases bypass the alias file and use a BigInt codec.
- Field-level `#[icode(skip)]`, `#[icode(default)]` and literal `#[icode(default = ...)]` are copied into the schema; a bare `#[icode(default)]` is derived only from a statically reproducible `Default::default()`.
- Container and field `#[icode(...)]` attributes are parsed strictly; unknown attributes and `default = ...` on a container are rejected.
- A hand-written `Default`, an enum without exactly one `#[default]`, a `Result` field, a default that is not a literal, a field after a default without its own default, or a reachable type missing `Encode` or `Decode` fails the run with the source path and line.

## JS Output

The frontend output mirrors `icode.js`:

- Repeated composite expressions move into `_e.js` and `_d.js` as `/*#__PURE__*/` helpers; identical wire signatures in one namespace re-export the first codec.
- Every named type gets `<Name>E.js` and `<Name>D.js`.
- Struct field indexes are exported as `export const Name = { field: 0 }`; enums export their variant numbers the same way.
- Every route gets `<route>.js`, importing `req` and `stream` from `--runtime` and binding function ids, argument encoders, result decoders and error decoders.
- `ty.d.ts` declares named tuples for structs, readonly index constants, enum unions and payload variants.
- `///` comments travel to the JS and `.d.ts` output as JSDoc.

## Limits

- `HashMap` and `HashSet` have no icode codec; use `BTreeMap` and `BTreeSet`.
- Recursive type graphs are rejected because the generated JS codecs cannot express cycles.
- A `&[u8]` argument is decoded as `Vec<u8>` and borrowed again at the call, because icode has no borrowed byte-slice decoder.
- `Cow` is supported only with `str`; an explicit lifetime must be `'_`, so `'static` and named lifetimes are rejected. Mutable references are rejected.
- API items, struct fields and enum variants may not be gated by `cfg` or `cfg_attr`; the generator cannot evaluate target features and rejects them with the source location.

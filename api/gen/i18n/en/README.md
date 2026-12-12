[![license](https://img.shields.io/badge/license-MulanPSL--2.0-blue.svg)](https://license.coscl.org.cn/MulanPSL2)

[![English](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/en.svg)](https://atomgit.com/net3/hio/blob/main/api/gen/README.md) [![Simplified Chinese](https://fastly.jsdelivr.net/npm/@i18n.site/svg@2.2.2/zh.svg)](https://atomgit.com/net3/hio/blob/main/api/gen/i18n/zh/README.md)

# hio_api_gen

A zero-macro scanning and code generation tool for the hio API stack.

It reads Rust source code from a conventional directory, resolves all wire-format types reachable from public async functions, and outputs a stable Rust dispatcher along with browser encode/decode modules that are byte-compatible with Rust icode.

## Installation

```sh
cargo install --path api/gen
```

## Usage

```sh
hio-api-gen src/api --rs src/gen --js web/src/api
```

Parameters:

- `<api_dir>`: The directory containing `mod.rs` or `lib.rs`; each public sub-module under it maps to a route group.
- `--rs`: Output directory for `func.rs`, `mod.rs`, and per-route dispatcher files.
- `--js`: Output directory for encode/decode modules, constants, and `.d.ts` declarations.
- `--runtime`: Import path for the frontend runtime, default `./_.js`.
- `--icode-pkg`: Package name or source path for the frontend icode runtime, default `@i18n.site/icode`.
- `--bigint-type`: Type aliases to map to `u64n` or `i64n` BigInt encode/decode; may be passed repeatedly or comma-separated.

## Scanning Conventions

Routes are public sub-modules under `api_dir`; each public `async fn` within a module is an interface, and parameter order defines wire-format order. Nested public modules under a route remain in that route group.

Framework parameters are excluded from frontend signatures:

- `&Ctx`.
- `SetCookie` and `SetHeader`—if either appears, the interface is marked as writing response headers.
- `Ext<T>`—extracted from the request context and passed in as `Ext(Rc<T>)`.
- `StreamTx<T>`—marks the interface as a server-side streaming call; the entry type is `T`.

All other parameters are business input parameters. The function returns `hio_api_core::Result<T>` or `hio_api_core::Result<T, E>`; streaming functions return `hio_api_core::Result<()>` or `hio_api_core::Result<(), E>`. Wire-level `Result<T, E>` input parameters or stream elements must explicitly specify both type parameters and are rendered as `core::result::Result`.

Paths of generated artifacts must be ASCII. After ASCII case folding, paths are checked for duplicates against built-in files and against each other; non-ASCII paths or conflicts abort before any files are written.

## Stable function numbering

Before generation, the previous `Func` enum is read. Existing variants keep their numbers; deleted variants are retained as `// Variant = Id,` comments; new variants continue after the highest historical number. Numbers are never reassigned to other functions, so old clients remain compatible during canary upgrades. Numbers come only from `func.rs` in the output directory: if it is missing while other generated files are still present, unreadable, or unparsable, generation fails outright instead of renumbering; deleting the entire output directory is the explicit way to renumber.

## Input parameter wrapping

Business input parameters are decoded uniformly at a single point:

- No business input parameters: the request payload is empty.
- The sole business input is a struct: the struct is decoded directly.
- The sole business input is a scalar, container, tuple, or enum, or there are multiple inputs: a hidden `#[derive(icode::Decode)] struct __<Route><Fn>Args` is generated.
- `&str` borrows are preserved, so the wrapper struct carries a lifetime; `&[u8]` is stored as `Vec<u8>` and re-borrowed at call time.
- Trailing consecutive `Option<T>` fields automatically get `#[icode(default)]`, so older clients can omit them.

Each route also generates a `Service` implementing `RpcHandler` and a `service()` constructor for use with `Router::put`.

## Type reachability

The scanner traces `mod`, `use`, and `pub use` along input parameters, return values, streaming entries, and business errors, covering path dependencies within the workspace, and generates only truly reachable types.

- Generic structs and enums are monomorphized based on their concrete type arguments.
- `type` aliases are automatically expanded; aliases specified via `--bigint-type` do not generate files and use BigInt codec directly.
- Field-level `#[icode(skip)]`, `#[icode(default)]`, and literal `#[icode(default = ...)]` are synced into the schema; a bare `#[icode(default)]` is derived only from a `Default::default()` that can be statically reproduced.
- Both container-level and field-level `#[icode(...)]` are strictly parsed; unknown attributes and `default = ...` always produce errors.
- Generation fails with the source file and line number when a `Default` impl is hand-written, an enum is missing `#[default]` or has multiple, a `Result` field is present, the default value is not a literal, a field without an explicit default follows a default field, or a reachable type lacks `Encode`/`Decode` derives.

## Frontend artifacts

Frontend artifacts mirror `icode.js`:

- Repeated compound expressions are extracted into `_e.js` and `_d.js`, marked with `/*#__PURE__*/`; types with identical wire formats within the same namespace re-export the first codec directly.
- Each named type generates `<Name>E.js` and `<Name>D.js`.
- Struct field indices are exported as `export const Name = { field: 0 }`; enum variant numbers are exported similarly.
- Each route generates `<route>.js`, importing `req` and `stream` from `--runtime`, and binding the function number, input encoder, result decoder, and error decoder.
- `ty.d.ts` declares struct named tuples, read-only index constants, enum unions, and payload-carrying variants.
- `///` doc comments are carried through to JS and `.d.ts`, converted to JSDoc.

## Limitations

- `HashMap` and `HashSet` have no icode codec; use `BTreeMap` and `BTreeSet` instead.
- Recursive types are rejected because the generated JS codec cannot express cycles.
- `&[u8]` inputs are decoded as `Vec<u8>` in the wrapper struct and re-borrowed at call time, because icode has no decoder for borrowed byte slices.
- `Cow` supports `str` only; explicit lifetimes allow only `'_`, while `'static` and named lifetimes are rejected; mutable borrow inputs are not supported.
- `cfg` and `cfg_attr` cannot be used to gate API items, struct fields, or enum variants; the generator cannot evaluate the target feature on the command line and will report an error with the source code location.

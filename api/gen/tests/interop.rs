//! Byte-level interop between generated JS codecs and Rust `icode`.

mod common;

use std::{fs, path::Path};

use common::{ICODE_SRC, ProcOut, run_proc, temp_dir, write, write_pkg};
use hio_api_gen::{Config, generate};
use icode::{Decode, Encode};

/// Wire mirror of the generated `Item`.
#[derive(Debug, PartialEq, Encode, Decode, Default)]
struct Item {
  id: u32,
  name: String,
  tag_li: Vec<String>,
  #[icode(default = 8080)]
  port: u16,
  #[icode(skip)]
  cache: u64,
}

/// Old payload without the defaulted tail field.
#[derive(Debug, PartialEq, Encode)]
struct ItemV1 {
  id: u32,
  name: String,
  tag_li: Vec<String>,
}

/// Wire mirror of the generated `Kind`.
#[derive(Debug, PartialEq, Encode, Decode)]
enum Kind {
  Unit,
  Num(u32),
  Named { text: String, ok: bool },
}

/// Wire mirror of the generated `Wrap<T>`.
#[derive(Debug, PartialEq, Encode, Decode)]
struct Wrap<T> {
  item_li: Vec<T>,
  total: u32,
}

/// Wire mirror of the generated `__RouteKindArgs`.
#[derive(Debug, PartialEq, Decode)]
struct KindArgs {
  k: Kind,
  w: Wrap<Kind>,
}

/// Wire mirror of the generated `__RouteEchoArgs`.
#[derive(Debug, PartialEq, Decode)]
struct EchoArgs<'a> {
  body: Vec<u8>,
  tag: &'a str,
  #[icode(default)]
  tail: Option<u32>,
}

/// Old echo payload without the optional tail.
#[derive(Debug, PartialEq, Encode)]
struct EchoV1<'a> {
  body: Vec<u8>,
  tag: &'a str,
}

fn source() -> &'static str {
  r#"use icode::{Decode, Encode};

/// One item.
#[derive(Encode, Decode, Default)]
pub struct Item {
  /// Item id.
  pub id: u32,
  /// Item name.
  pub name: String,
  /// Item tags.
  pub tag_li: Vec<String>,
  /// Item port, added later.
  #[icode(default = 8080)]
  pub port: u16,
  /// Local-only cache.
  #[icode(skip)]
  pub cache: u64,
}

/// One kind.
#[derive(Encode, Decode)]
pub enum Kind {
  /// Nothing.
  Unit,
  /// One number.
  Num(u32),
  /// Named data.
  Named {
    /// Text body.
    text: String,
    /// Flag.
    ok: bool,
  },
}

/// Page of items.
#[derive(Encode, Decode)]
pub struct Wrap<T> {
  pub item_li: Vec<T>,
  pub total: u32,
}

pub async fn item(v: Item) -> hio_api_core::Result<Item> {
  Ok(v)
}

pub async fn kind(k: Kind, w: Wrap<Kind>) -> hio_api_core::Result<Wrap<Kind>> {
  let _ = k;
  Ok(w)
}

pub async fn echo(body: &[u8], tag: &str, tail: Option<u32>) -> hio_api_core::Result<()> {
  let _ = (body, tag, tail);
  Ok(())
}
"#
}

fn q(path: &Path) -> String {
  format!("\"{}\"", path.display())
}

/// Runs one generated bun script and returns its captured streams.
fn run_bun(script: &Path) -> ProcOut {
  run_proc(Path::new("bun"), &[script.display().to_string()], None)
}

#[test]
fn generated_js_matches_rust_icode_bytes() {
  if !Path::new(ICODE_SRC).is_dir() {
    return;
  }
  let tmp = temp_dir("interop");
  let root = &tmp.path;
  write_pkg(root, "interop_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(root, "src/api/route.rs", source());
  let mut cfg = Config::new(root.join("src/api"), root.join("out/rs"), root.join("js"));
  cfg.icode_pkg = ICODE_SRC.to_owned();
  generate(&cfg).expect("generate");

  let model = root.join("js/route");
  let item = Item {
    id: 7,
    name: "bob".to_owned(),
    tag_li: vec!["a".to_owned(), "b".to_owned()],
    port: 9000,
    cache: 42,
  };
  let kind = Kind::Named {
    text: "hey".to_owned(),
    ok: true,
  };
  let wrap = Wrap {
    item_li: vec![Kind::Unit, Kind::Num(5)],
    total: 2,
  };
  let v1 = ItemV1 {
    id: 7,
    name: "bob".to_owned(),
    tag_li: vec!["a".to_owned(), "b".to_owned()],
  };
  let echo_v1 = EchoV1 {
    body: vec![1, 2, 3],
    tag: "tag",
  };
  fs::write(root.join("rs_item.bin"), icode::encode(&item)).expect("write item");
  fs::write(root.join("rs_kind.bin"), icode::encode(&kind)).expect("write kind");
  fs::write(root.join("rs_wrap.bin"), icode::encode(&wrap)).expect("write wrap");
  fs::write(root.join("rs_item_v1.bin"), icode::encode(&v1)).expect("write v1");
  fs::write(root.join("rs_echo_v1.bin"), icode::encode(&echo_v1)).expect("write echo v1");

  let script = root.join("check.mjs");
  let js = |name: &str| q(&model.join(name));
  let text = format!(
    r#"import {{ readFileSync, writeFileSync }} from 'node:fs'
import ItemE from {item_e}
import ItemD from {item_d}
import KindE from {kind_e}
import KindD from {kind_d}
import WrapE from {wrap_e}
import WrapD from {wrap_d}
import {{ Item }} from {item_c}
import {{ Kind }} from {kind_c}
import KindArgsE from {args_e}
import KindArgsD from {args_d}
import EchoArgsD from {echo_d}
import EchoArgsE from {echo_e}

const read = (name) => new Uint8Array(readFileSync({root} + '/' + name))
const eq = (a, b) => Buffer.from(a).equals(Buffer.from(b))
const fail = (msg) => {{ throw new Error(msg) }}

if (Item.id !== 0 || Item.name !== 1 || Item.tag_li !== 2 || Item.port !== 3) fail('index constants')
if (Kind.Unit !== 0 || Kind.Num !== 1 || Kind.Named !== 2) fail('enum constants')

const item_bytes = read('rs_item.bin')
const item_val = ItemD(item_bytes)
if (item_val[0] !== 7 || item_val[1] !== 'bob' || item_val[2].join(',') !== 'a,b') fail('item decode')
if (item_val[3] !== 9000) fail('item port')
if (!eq(ItemE(item_val), item_bytes)) fail('item roundtrip')

const old_item = ItemD(read('rs_item_v1.bin'))
if (old_item[3] !== 8080) fail('item default port')

const kind_bytes = read('rs_kind.bin')
const kind_val = KindD(kind_bytes)
if (kind_val[0] !== 2 || kind_val[1] !== 'hey' || kind_val[2] !== true) fail('kind decode')
if (!eq(KindE(kind_val), kind_bytes)) fail('kind roundtrip')

const wrap_bytes = read('rs_wrap.bin')
const wrap_val = WrapD(wrap_bytes)
if (wrap_val[1] !== 2 || wrap_val[0][0][0] !== 0 || wrap_val[0][1][1] !== 5) fail('wrap decode')
if (!eq(WrapE(wrap_val), wrap_bytes)) fail('wrap roundtrip')

const args = KindArgsE([kind_val, wrap_val])
const args_back = KindArgsD(args)
if (args_back[0][0] !== 2 || args_back[1][1] !== 2) fail('args wrapper')

const echo_old = EchoArgsD(read('rs_echo_v1.bin'))
if (echo_old[0].length !== 3 || echo_old[1] !== 'tag' || echo_old[2] !== undefined) fail('echo default')

writeFileSync({root} + '/js_item.bin', ItemE([7, 'bob', ['a', 'b'], 9000]))
writeFileSync({root} + '/js_kind.bin', KindE([Kind.Named, 'hey', true]))
writeFileSync({root} + '/js_wrap.bin', WrapE([[ [0], [1, 5] ], 2]))
writeFileSync({root} + '/js_args.bin', KindArgsE([[Kind.Named, 'hey', true], [[ [0], [1, 5] ], 2]]))
writeFileSync({root} + '/js_echo.bin', EchoArgsE([new Uint8Array([1, 2, 3]), 'tag']))
writeFileSync({root} + '/ok.txt', 'ok')
"#,
    item_e = js("ItemE.js"),
    item_d = js("ItemD.js"),
    kind_e = js("KindE.js"),
    kind_d = js("KindD.js"),
    wrap_e = js("Wrap_KindE.js"),
    wrap_d = js("Wrap_KindD.js"),
    item_c = js("Item.js"),
    kind_c = js("Kind.js"),
    args_e = js("__RouteKindArgsE.js"),
    args_d = js("__RouteKindArgsD.js"),
    echo_d = js("__RouteEchoArgsD.js"),
    echo_e = js("__RouteEchoArgsE.js"),
    root = q(root),
  );
  write(root, "check.mjs", &text);
  run_bun(&script).ok("bun interop");
  assert!(root.join("ok.txt").is_file(), "bun did not reach the end");

  let js_item: Item =
    icode::decode(&fs::read(root.join("js_item.bin")).expect("js item")).expect("decode js item");
  assert_eq!(js_item.id, item.id);
  assert_eq!(js_item.name, item.name);
  assert_eq!(js_item.tag_li, item.tag_li);
  assert_eq!(js_item.port, item.port);
  assert_eq!(js_item.cache, 0, "skipped fields stay at their default");
  let js_kind: Kind =
    icode::decode(&fs::read(root.join("js_kind.bin")).expect("js kind")).expect("decode js kind");
  assert_eq!(js_kind, kind);
  let js_wrap: Wrap<Kind> =
    icode::decode(&fs::read(root.join("js_wrap.bin")).expect("js wrap")).expect("decode js wrap");
  assert_eq!(js_wrap, wrap);
  let js_args: KindArgs =
    icode::decode(&fs::read(root.join("js_args.bin")).expect("js args")).expect("decode js args");
  assert_eq!(js_args, KindArgs { k: kind, w: wrap });
  let echo_raw = fs::read(root.join("js_echo.bin")).expect("js echo");
  let js_echo: EchoArgs = icode::decode(&echo_raw).expect("decode js echo");
  assert_eq!(
    js_echo,
    EchoArgs {
      body: vec![1, 2, 3],
      tag: "tag",
      tail: None,
    }
  );

  let dts = fs::read_to_string(root.join("js/ty.d.ts")).expect("ty.d.ts");
  assert!(dts.contains("/** Item id. */ id: number"), "{dts}");
  assert!(dts.contains("/** One kind. */"), "{dts}");
  assert!(dts.contains("export const Item: { readonly id: 0"), "{dts}");
}

fn func_id(func_rs: &str, variant: &str) -> u32 {
  for line in func_rs.lines() {
    let line = line.trim();
    let Some(rest) = line.strip_prefix(variant) else {
      continue;
    };
    let Some(rest) = rest.strip_prefix(" = ") else {
      continue;
    };
    let Some(num) = rest.strip_suffix(',') else {
      continue;
    };
    return num.parse().unwrap_or(0);
  }
  0
}

#[test]
fn route_module_calls_the_runtime_with_the_generated_order() {
  if !Path::new(ICODE_SRC).is_dir() {
    return;
  }
  let tmp = temp_dir("routejs");
  let root = &tmp.path;
  write_pkg(root, "routejs_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};
use hio_api_core::{Result, StreamTx};

#[derive(Encode, Decode)]
pub struct User {
  pub id: u32,
}

#[derive(Encode, Decode)]
pub struct MyErr {
  pub code: u32,
}

pub async fn empty() -> Result<()> {
  Ok(())
}

pub async fn calc(a: u32, b: String) -> Result<u32> {
  let _ = b;
  Ok(a)
}

pub async fn one(u: User) -> Result<User> {
  Ok(u)
}

pub async fn fail() -> Result<(), MyErr> {
  Ok(())
}

pub async fn stream(_tx: StreamTx<String>, prompt: String) -> Result<(), MyErr> {
  let _ = prompt;
  Ok(())
}

pub async fn stream_unit(_tx: StreamTx<()>, prompt: String) -> Result<(), MyErr> {
  let _ = prompt;
  Ok(())
}
"#,
  );
  let mut cfg = Config::new(root.join("src/api"), root.join("out/rs"), root.join("js"));
  cfg.icode_pkg = ICODE_SRC.to_owned();
  cfg.runtime = "./mock_rt.js".to_owned();
  generate(&cfg).expect("generate");

  let func_rs = fs::read_to_string(root.join("out/rs/func.rs")).expect("func.rs");
  let id = |variant: &str| func_id(&func_rs, variant);
  write(root, "js/package.json", "{\"type\":\"module\"}\n");
  write(
    root,
    "js/mock_rt.js",
    r#"export const record_li = []

export const req = (route, funcId, argBytes, okDec, errDec, opts) => {
  record_li.push({ kind: 'req', route, funcId, argBytes, okDec, errDec, opts })
  return Promise.resolve()
}

export const stream = (route, funcId, argBytes, itemDec, errDec, opts) => {
  record_li.push({ kind: 'stream', route, funcId, argBytes, itemDec, errDec, opts })
  return (async function* () {})()
}
"#,
  );
  let script = root.join("js/check.mjs");
  write(
    root,
    "js/check.mjs",
    &format!(
      r#"import {{ readFileSync, writeFileSync }} from 'node:fs'
import {{ record_li }} from './mock_rt.js'
import {{ empty, calc, one, fail as fail_call, stream, stream_unit }} from './route.js'
import UserE from './route/UserE.js'
import CalcArgsE from './route/__RouteCalcArgsE.js'
import StreamArgsE from './route/__RouteStreamArgsE.js'
import StreamUnitArgsE from './route/__RouteStreamUnitArgsE.js'
import {{ unit }} from {unit_path}

const ID = {{ empty: {id_empty}, calc: {id_calc}, one: {id_one}, fail: {id_fail}, stream: {id_stream}, stream_unit: {id_stream_unit} }}
const eq = (a, b) => Buffer.from(a).equals(Buffer.from(b))
const fail = (msg) => {{ throw new Error(msg) }}
const opts = {{ signal: new AbortController().signal }}

await empty(opts)
await calc(1, 'x', opts)
await one([7], opts)
await fail_call(opts)
stream('p', opts)
stream_unit('p', opts)

const [r0, r1, r2, r3, r4, r5] = record_li
if (record_li.length !== 6) fail('call count ' + record_li.length)
if (r0.kind !== 'req' || r0.route !== 'route' || r0.funcId !== ID.empty) fail('empty route/id')
if (!(r0.argBytes instanceof Uint8Array) || r0.argBytes.length !== 0) fail('empty payload')
if (r0.okDec !== unit || r0.errDec !== unit || r0.opts !== opts) fail('empty decoders/opts')
if (r1.funcId !== ID.calc) fail('calc id')
if (!eq(r1.argBytes, CalcArgsE([1, 'x']))) fail('calc arg bytes')
if (typeof r1.okDec !== 'function' || r1.okDec === unit || r1.errDec !== unit) fail('calc decoders')
if (r1.opts !== opts) fail('calc opts')
if (r2.funcId !== ID.one) fail('one id')
if (!eq(r2.argBytes, UserE([7]))) fail('one arg bytes')
if (typeof r2.okDec !== 'function' || r2.errDec !== unit) fail('one decoders')
if (r3.funcId !== ID.fail || r3.okDec !== unit || typeof r3.errDec !== 'function') fail('fail decoders')
if (r3.argBytes.length !== 0) fail('fail payload')
if (r4.kind !== 'stream' || r4.funcId !== ID.stream) fail('stream route/id')
if (!eq(r4.argBytes, StreamArgsE(['p']))) fail('stream arg bytes')
if (typeof r4.itemDec !== 'function' || typeof r4.errDec !== 'function') fail('stream decoders')
if (r5.funcId !== ID.stream_unit || r5.itemDec !== unit || typeof r5.errDec !== 'function') fail('stream unit item')
writeFileSync({root} + '/done.txt', 'ok')
"#,
      unit_path = q(&Path::new(ICODE_SRC).join("decode.js")),
      id_empty = id("RouteEmpty"),
      id_calc = id("RouteCalc"),
      id_one = id("RouteOne"),
      id_fail = id("RouteFail"),
      id_stream = id("RouteStream"),
      id_stream_unit = id("RouteStreamUnit"),
      root = q(root),
    ),
  );
  run_bun(&script).ok("route module runtime contract");
  assert!(root.join("done.txt").is_file());
}

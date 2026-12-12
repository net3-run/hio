//! Edge cases of name resolution, defaults and output layout.

mod common;

use std::{
  env::{split_paths, var_os},
  fs,
  path::{Path, PathBuf},
};

use common::{ICODE_SRC, run_proc, temp_dir, write, write_pkg};
use hio_api_gen::{Config, generate};

fn read(root: &Path, rel: &str) -> String {
  fs::read_to_string(root.join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

fn config(root: &Path) -> Config {
  let mut cfg = Config::new(
    root.join("src/api"),
    root.join("out/rs"),
    root.join("out/js"),
  );
  cfg.icode_pkg = ICODE_SRC.to_owned();
  cfg
}

#[test]
fn hyphenated_workspace_crate_resolves() {
  let tmp = temp_dir("hyphen");
  let root = &tmp.path;
  write(
    root,
    "Cargo.toml",
    "[workspace]\nresolver = \"3\"\nmembers = [\"ty\", \"api\"]\n",
  );
  write(
    root,
    "ty/Cargo.toml",
    "[package]\nname = \"ws-ty\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
  );
  write(root, "ty/src/lib.rs", "pub mod model;\n");
  write(
    root,
    "ty/src/model.rs",
    "use icode::{Decode, Encode};\n\n#[derive(Encode, Decode)]\npub struct Shared {\n  pub id: u32,\n}\n",
  );
  write(
    root,
    "api/Cargo.toml",
    "[package]\nname = \"ws-api\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
  );
  write(root, "api/src/lib.rs", "pub mod api;\n");
  write(root, "api/src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "api/src/api/route.rs",
    "use ws_ty::model::Shared;\n\npub async fn get(v: Shared) -> hio_api_core::Result<Shared> {\n  Ok(v)\n}\n",
  );
  let mut cfg = Config::new(
    root.join("api/src/api"),
    root.join("api/out/rs"),
    root.join("api/out/js"),
  );
  cfg.icode_pkg = ICODE_SRC.to_owned();
  generate(&cfg).expect("hyphenated crate");
  assert!(root.join("api/out/js/ext/ws_ty/model/SharedE.js").is_file());
  let rs = read(root, "api/out/rs/route.rs");
  assert!(rs.contains("use ws_ty::model::Shared;"), "{rs}");
}

#[test]
fn private_mod_and_fn_are_not_route() {
  let tmp = temp_dir("private");
  let root = &tmp.path;
  write_pkg(root, "private_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\nmod internal;\n");
  write(
    root,
    "src/api/internal.rs",
    "pub async fn hidden() -> hio_api_core::Result<()> {\n  Ok(())\n}\n",
  );
  write(
    root,
    "src/api/route.rs",
    "pub async fn visible() -> hio_api_core::Result<()> {\n  Ok(())\n}\n\npub(crate) async fn also_hidden() -> hio_api_core::Result<()> {\n  Ok(())\n}\n",
  );
  let report = generate(&config(root)).expect("generate");
  assert_eq!(report.fn_cnt, 1);
  let func = read(root, "out/rs/func.rs");
  assert!(!func.contains("Hidden"), "{func}");
  assert!(func.contains("RouteVisible"), "{func}");
  assert!(!root.join("out/js/internal.js").exists());
}

#[test]
fn child_module_path_resolves_from_root() {
  let tmp = temp_dir("modpath");
  let root = &tmp.path;
  write_pkg(root, "modpath_demo", &[]);
  write(
    root,
    "src/api/mod.rs",
    "pub mod model;\n\npub async fn root_get(u: model::User) -> hio_api_core::Result<()> {\n  let _ = u;\n  Ok(())\n}\n",
  );
  write(
    root,
    "src/api/model.rs",
    "use icode::{Decode, Encode};\n\n#[derive(Encode, Decode)]\npub struct User {\n  pub id: u32,\n}\n",
  );
  let report = generate(&config(root)).expect("generate");
  assert_eq!(report.fn_cnt, 1);
  let rs = read(root, "out/rs/root.rs");
  assert!(rs.contains("use crate::api::model::User;"), "{rs}");
}

#[test]
fn recursive_type_is_rejected() {
  let tmp = temp_dir("cycle");
  let root = &tmp.path;
  write_pkg(root, "cycle_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct Node {
  pub v: u32,
  pub next: Option<Box<Node>>,
}

pub async fn get() -> hio_api_core::Result<Node> {
  todo!()
}
"#,
  );
  let err = generate(&config(root)).expect_err("cycle must fail");
  let text = err.to_string();
  assert!(text.contains("circular type reference"), "{text}");
  assert!(text.contains("route.rs:4:"), "{text}");
}

#[test]
fn route_named_type_conflicts_with_declaration() {
  let tmp = temp_dir("conflict");
  let root = &tmp.path;
  write_pkg(root, "conflict_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod ty;\n");
  write(
    root,
    "src/api/ty.rs",
    "pub async fn ping() -> hio_api_core::Result<u32> {\n  Ok(1)\n}\n",
  );
  let err = generate(&config(root)).expect_err("path conflict must fail");
  assert!(
    err.to_string().contains("generated output path conflict"),
    "{err}"
  );
}

/// Asserts that a rejected generation left neither output tree behind.
fn assert_no_output(root: &Path) {
  assert!(!root.join("out/rs").exists(), "no Rust output on failure");
  assert!(!root.join("out/js").exists(), "no JS output on failure");
}

/// Writes one route module holding a single `ping` function.
fn write_route(root: &Path, name: &str) {
  write(
    root,
    &format!("src/api/{name}.rs"),
    "pub async fn ping() -> hio_api_core::Result<u32> {\n  Ok(1)\n}\n",
  );
}

#[test]
fn route_file_colliding_by_case_is_rejected() {
  let tmp = temp_dir("casefold");
  let root = &tmp.path;
  write_pkg(root, "casefold_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod Func;\n");
  write_route(root, "Func");
  let err = generate(&config(root)).expect_err("case folding conflict must fail");
  let text = err.to_string();
  assert!(text.contains("generated output path conflict"), "{text}");
  assert!(text.contains("Func.rs"), "{text}");
  assert!(text.contains("func.rs"), "{text}");
  assert_no_output(root);
}

#[test]
fn route_named_mod_colliding_by_case_is_rejected() {
  let tmp = temp_dir("modfold");
  let root = &tmp.path;
  write_pkg(root, "modfold_demo", &[]);
  // The explicit `#[path]` keeps the module off the bare `Mod.rs` probe, which
  // case-folds into `mod.rs` on case-insensitive file systems.
  write(
    root,
    "src/api/mod.rs",
    "#[path = \"Mod/mod.rs\"]\npub mod Mod;\n",
  );
  write(
    root,
    "src/api/Mod/mod.rs",
    "pub async fn ping() -> hio_api_core::Result<u32> {\n  Ok(1)\n}\n",
  );
  let err = generate(&config(root)).expect_err("module folding conflict must fail");
  let text = err.to_string();
  assert!(text.contains("generated output path conflict"), "{text}");
  assert!(text.contains("Mod.rs"), "{text}");
  assert!(text.contains("mod.rs"), "{text}");
  assert_no_output(root);
}

#[test]
fn route_named_ty_colliding_by_case_is_rejected() {
  let tmp = temp_dir("tyfold");
  let root = &tmp.path;
  write_pkg(root, "tyfold_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod Ty;\n");
  write_route(root, "Ty");
  let err = generate(&config(root)).expect_err("declaration folding conflict must fail");
  let text = err.to_string();
  assert!(text.contains("generated output path conflict"), "{text}");
  assert!(text.contains("Ty.d.ts"), "{text}");
  assert!(text.contains("ty.d.ts"), "{text}");
  assert_no_output(root);
}

#[test]
fn route_name_colliding_with_root_type_is_rejected() {
  let tmp = temp_dir("roottype");
  let root = &tmp.path;
  write_pkg(root, "roottype_demo", &[]);
  write(
    root,
    "src/api/mod.rs",
    "use icode::{Decode, Encode};\n\npub mod demo;\n\n#[derive(Encode, Decode)]\npub struct Demo {\n  pub v: u32,\n}\n",
  );
  write(
    root,
    "src/api/demo.rs",
    "use super::Demo;\n\npub async fn ping(v: Demo) -> hio_api_core::Result<u32> {\n  Ok(v.v)\n}\n",
  );
  let err = generate(&config(root)).expect_err("type and route folding conflict must fail");
  let text = err.to_string();
  assert!(text.contains("generated output path conflict"), "{text}");
  assert!(text.contains("Demo.js"), "{text}");
  assert!(text.contains("demo.js"), "{text}");
  assert_no_output(root);
}

#[test]
fn non_ascii_output_path_is_rejected() {
  let tmp = temp_dir("nonascii");
  let root = &tmp.path;
  write_pkg(root, "nonascii_demo", &[]);
  // An inline module keeps the fixture itself writable on case-insensitive
  // hosts, where `Ä.rs` and `ä.rs` could not coexist.
  write(
    root,
    "src/api/mod.rs",
    "pub mod Ä {\n  pub async fn ping() -> hio_api_core::Result<u32> {\n    Ok(1)\n  }\n}\n",
  );
  let err = generate(&config(root)).expect_err("non-ASCII output path must fail");
  let text = err.to_string();
  assert!(text.contains("is not ASCII"), "{text}");
  assert!(text.contains("Ä.rs"), "{text}");
  assert_no_output(root);
}

#[test]
fn elided_cow_lifetime_borrows_from_the_request() {
  let tmp = temp_dir("cow_elided");
  let root = &tmp.path;
  write_pkg(root, "cow_elided_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use std::borrow::Cow;

pub async fn get(name: Cow<str>) -> hio_api_core::Result<String> {
  Ok(name.into_owned())
}
"#,
  );
  generate(&config(root)).expect("generate");
  let rs = read(root, "out/rs/route.rs");
  assert!(rs.contains("name: Cow<'a, str>"), "{rs}");
  assert!(rs.contains("struct __RouteGetArgs<'a>"), "{rs}");
}

#[test]
fn explicit_cow_lifetime_is_rejected() {
  let tmp = temp_dir("cow_lifetime");
  let root = &tmp.path;
  write_pkg(root, "cow_lifetime_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use std::borrow::Cow;

pub async fn get(name: Cow<'static, str>) -> hio_api_core::Result<()> {
  let _ = name;
  Ok(())
}
"#,
  );
  let err = generate(&config(root)).expect_err("explicit Cow lifetime must fail");
  let text = err.to_string();
  assert!(
    text.contains("`Cow` arguments are borrowed from the request"),
    "{text}"
  );
  assert!(text.contains("route.rs:3:"), "{text}");
  assert!(!root.join("out/rs").exists(), "no output on failure");
}

#[test]
fn fixed_array_default_uses_repeat() {
  let tmp = temp_dir("repeat");
  let root = &tmp.path;
  write_pkg(root, "repeat_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct Batch {
  #[icode(default)]
  pub a: [u8; 4],
}

pub async fn get() -> hio_api_core::Result<Batch> {
  todo!()
}
"#,
  );
  generate(&config(root)).expect("generate");
  let js = read(root, "out/js/route/BatchE.js");
  assert!(js.contains("Array.from({ length: 4 }, () => 0)"), "{js}");
}

#[test]
fn function_named_tx_is_aliased() {
  let tmp = temp_dir("shadow");
  let root = &tmp.path;
  write_pkg(root, "shadow_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    "pub async fn tx() -> hio_api_core::Result<()> {\n  Ok(())\n}\n",
  );
  generate(&config(root)).expect("generate");
  let rs = read(root, "out/rs/route.rs");
  assert!(rs.contains("use crate::api::route::tx as tx_2;"), "{rs}");
  assert!(rs.contains("tx_2().await"), "{rs}");
}

#[test]
fn enum_default_variant_is_used_in_js_default() {
  let tmp = temp_dir("enumdef");
  let root = &tmp.path;
  write_pkg(root, "enumdef_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode, Default)]
pub enum Mode {
  Off,
  #[default]
  Auto,
}

#[derive(Encode, Decode)]
pub struct S {
  #[icode(default)]
  pub mode: Mode,
}

pub async fn get() -> hio_api_core::Result<S> {
  todo!()
}
"#,
  );
  generate(&config(root)).expect("generate");
  let js = read(root, "out/js/route/SE.js");
  assert!(js.contains("def(Mode, 1)"), "{js}");
}

#[test]
fn mixed_enum_default_uses_the_tagged_array_shape() {
  let tmp = temp_dir("mixedenumdef");
  let root = &tmp.path;
  write_pkg(root, "mixedenumdef_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode, Default)]
pub enum E {
  #[default]
  A,
  B(u32),
}

#[derive(Encode, Decode)]
pub struct S {
  #[icode(default)]
  pub e: E,
}

pub async fn get() -> hio_api_core::Result<S> {
  todo!()
}
"#,
  );
  generate(&config(root)).expect("generate");
  let enc = read(root, "out/js/route/SE.js");
  assert!(enc.contains("() => [0])"), "{enc}");
  assert!(!enc.contains("() => 0)"), "{enc}");
  let dec = read(root, "out/js/route/SD.js");
  assert!(dec.contains("() => [0])"), "{dec}");
  assert!(!dec.contains("() => 0)"), "{dec}");
}

#[test]
fn bigint_array_default_keeps_suffix() {
  let tmp = temp_dir("bigdefault");
  let root = &tmp.path;
  write_pkg(root, "bigdefault_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

pub type Big = u64;

#[derive(Encode, Decode)]
pub struct B {
  #[icode(default = [1, 2])]
  pub a: [Big; 2],
}

pub async fn get() -> hio_api_core::Result<B> {
  todo!()
}
"#,
  );
  let mut cfg = config(root);
  cfg.bigint_type_li = vec!["Big".to_owned()];
  generate(&cfg).expect("generate");
  let js = read(root, "out/js/route/BE.js");
  assert!(js.contains("[1n, 2n]"), "{js}");
}

#[test]
fn generic_default_argument_is_used() {
  let tmp = temp_dir("genericdef");
  let root = &tmp.path;
  write_pkg(root, "genericdef_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct G<T = u32> {
  pub v: T,
}

pub async fn get(g: G) -> hio_api_core::Result<()> {
  let _ = g;
  Ok(())
}
"#,
  );
  generate(&config(root)).expect("generate");
  let js = read(root, "out/js/route/G_u32E.js");
  assert!(js.contains("u32"), "{js}");
}

#[test]
fn user_type_named_state_is_not_framework() {
  let tmp = temp_dir("nameshadow");
  let root = &tmp.path;
  write_pkg(root, "nameshadow_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct State {
  pub v: u32,
}

pub async fn get(s: State) -> hio_api_core::Result<()> {
  let _ = s;
  Ok(())
}
"#,
  );
  generate(&config(root)).expect("generate");
  let rs = read(root, "out/rs/route.rs");
  assert!(
    rs.contains("use crate::api::route::State as State_2;"),
    "{rs}"
  );
  assert!(rs.contains("icode::decode::<State_2>(&_arg)"), "{rs}");
  assert!(!rs.contains("extract::<State>"), "{rs}");
}

#[test]
fn framework_crate_path_wins_over_workspace_resolution() {
  let tmp = temp_dir("fwcrate");
  let root = &tmp.path;
  write(
    root,
    "Cargo.toml",
    "[workspace]\nresolver = \"3\"\nmembers = [\"core\", \"api\"]\n",
  );
  write(
    root,
    "core/Cargo.toml",
    "[package]\nname = \"hio_api_core\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
  );
  write(
    root,
    "core/src/lib.rs",
    "pub struct Ctx;\npub struct Ext<T>(pub T);\npub struct State;\n",
  );
  write(
    root,
    "api/Cargo.toml",
    "[package]\nname = \"api_user\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
  );
  write(root, "api/src/lib.rs", "pub mod api;\n");
  write(root, "api/src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "api/src/api/route.rs",
    r#"use hio_api_core::{Ctx, Ext};

#[derive(icode::Encode, icode::Decode)]
pub struct Auth {
  pub id: u32,
}

pub async fn get(_ctx: &Ctx, Ext(_auth): Ext<Auth>) -> hio_api_core::Result<()> {
  Ok(())
}
"#,
  );
  let mut cfg = Config::new(
    root.join("api/src/api"),
    root.join("api/out/rs"),
    root.join("api/out/js"),
  );
  cfg.icode_pkg = ICODE_SRC.to_owned();
  generate(&cfg).expect("framework crate");
  let rs = read(root, "api/out/rs/route.rs");
  assert!(rs.contains("extract::<Auth>()"), "{rs}");
  assert!(rs.contains("Ext(v1)"), "{rs}");
}

#[test]
fn named_enum_variant_uses_a_labeled_tag() {
  let tmp = temp_dir("tsenum");
  let root = &tmp.path;
  write_pkg(root, "tsenum_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub enum Kind {
  Unit,
  Num(u32),
  Named {
    /// Text body.
    text: String,
    /// Flag.
    ok: bool,
  },
}

pub async fn get() -> hio_api_core::Result<Kind> {
  todo!()
}
"#,
  );
  generate(&config(root)).expect("generate");
  let dts = read(root, "out/js/ty.d.ts");
  assert!(dts.contains("[tag: 2,"), "{dts}");
  assert!(dts.contains("text: string"), "{dts}");
  assert!(dts.contains("ok: boolean"), "{dts}");
  assert!(!dts.contains("[2, "), "{dts}");
}

#[test]
fn empty_enum_is_never() {
  let tmp = temp_dir("emptyenum");
  let root = &tmp.path;
  write_pkg(root, "emptyenum_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub enum Empty {}

pub async fn get() -> hio_api_core::Result<Empty> {
  todo!()
}
"#,
  );
  generate(&config(root)).expect("generate");
  let dts = read(root, "out/js/ty.d.ts");
  assert!(dts.contains("export type Empty = never"), "{dts}");
}

#[test]
fn function_and_type_name_conflict_is_aliased() {
  let tmp = temp_dir("tsconflict");
  let root = &tmp.path;
  write_pkg(root, "tsconflict_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[allow(non_camel_case_types)]
#[derive(Encode, Decode)]
pub struct echo {
  pub v: u32,
}

#[allow(non_snake_case)]
pub async fn echo(v: echo) -> hio_api_core::Result<echo> {
  Ok(v)
}
"#,
  );
  generate(&config(root)).expect("generate");
  let dts = read(root, "out/js/route.d.ts");
  assert!(
    dts.contains("import type { echo as _type_echo } from \"./ty.js\""),
    "{dts}"
  );
  assert!(dts.contains("export function echo(v: _type_echo,"), "{dts}");
  assert!(dts.contains("Promise<_type_echo>"), "{dts}");
}

#[test]
fn raw_identifier_is_normalized() {
  let tmp = temp_dir("rawident");
  let root = &tmp.path;
  write_pkg(root, "rawident_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct Raw {
  pub r#type: u32,
}

#[derive(Encode, Decode)]
pub enum RawKind {
  r#type,
  Other,
}

pub async fn get(_r: Raw) -> hio_api_core::Result<RawKind> {
  todo!()
}
"#,
  );
  generate(&config(root)).expect("generate");
  let dts = read(root, "out/js/ty.d.ts");
  assert!(dts.contains("readonly type: 0"), "{dts}");
  assert!(dts.contains("type: number"), "{dts}");
  assert!(!dts.contains("r#"), "{dts}");
  let raw_const = read(root, "out/js/route/Raw.js");
  assert!(raw_const.contains("type: 0"), "{raw_const}");
  assert!(!raw_const.contains("r#"), "{raw_const}");
  let kind_const = read(root, "out/js/route/RawKind.js");
  assert!(kind_const.contains("type: 0"), "{kind_const}");
  assert!(!kind_const.contains("r#"), "{kind_const}");
}

#[test]
fn repeat_and_char_default_is_emitted() {
  let tmp = temp_dir("repeatchar");
  let root = &tmp.path;
  write_pkg(root, "repeatchar_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct Batch {
  #[icode(default = [0; 4])]
  pub a: [u8; 4],
  #[icode(default = 'x')]
  pub c: char,
}

pub async fn get() -> hio_api_core::Result<Batch> {
  todo!()
}
"#,
  );
  generate(&config(root)).expect("generate");
  let js = read(root, "out/js/route/BatchE.js");
  assert!(js.contains("Array.from({ length: 4 }, () => 0)"), "{js}");
  assert!(js.contains("120"), "{js}");
}

#[test]
fn declarations_typecheck_when_tsc_is_available() {
  let tmp = temp_dir("tsc");
  let root = &tmp.path;
  write_pkg(root, "tsc_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};
use hio_api_core::StreamTx;

#[derive(Encode, Decode)]
pub enum Kind {
  Unit,
  Num(u32),
  Named {
    /// Text body.
    text: String,
    /// Flag.
    ok: bool,
  },
}

#[derive(Encode, Decode)]
pub enum Empty {}

#[derive(Encode, Decode)]
pub struct Raw {
  pub r#type: u32,
}

#[allow(non_camel_case_types)]
#[derive(Encode, Decode)]
pub struct echo {
  pub v: u32,
}

#[derive(Encode, Decode)]
pub struct MyErr {
  pub code: u32,
}

#[allow(non_snake_case)]
pub async fn echo(v: echo) -> hio_api_core::Result<echo> {
  Ok(v)
}

pub async fn kind() -> hio_api_core::Result<Kind> {
  todo!()
}

pub async fn empty() -> hio_api_core::Result<Empty> {
  todo!()
}

pub async fn raw(r: Raw) -> hio_api_core::Result<Raw> {
  Ok(r)
}

pub async fn ask(_tx: StreamTx<String>, prompt: String) -> hio_api_core::Result<(), MyErr> {
  let _ = prompt;
  Ok(())
}
"#,
  );
  generate(&config(root)).expect("generate");
  let Some(tsc) = find_in_path("tsc") else {
    return;
  };
  let js_dir = root.join("out/js");
  let arg_li = vec![
    "--noEmit".to_owned(),
    "--strict".to_owned(),
    "--target".to_owned(),
    "es2022".to_owned(),
    "--module".to_owned(),
    "esnext".to_owned(),
    "--moduleResolution".to_owned(),
    "bundler".to_owned(),
    "--lib".to_owned(),
    "es2022,dom".to_owned(),
    "ty.d.ts".to_owned(),
    "route.d.ts".to_owned(),
  ];
  run_proc(&tsc, &arg_li, Some(&js_dir)).ok("tsc declarations");
}

fn find_in_path(name: &str) -> Option<PathBuf> {
  for dir in split_paths(&var_os("PATH")?) {
    let path = dir.join(name);
    if path.is_file() {
      return Some(path);
    }
  }
  None
}

#[test]
fn unit_tail_variant_comma_precedes_the_newline() {
  let tmp = temp_dir("enutrail");
  let root = &tmp.path;
  write_pkg(root, "enutrail_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub enum E {
  A(u32),
  None,
}

pub async fn get() -> hio_api_core::Result<E> {
  todo!()
}
"#,
  );
  generate(&config(root)).expect("generate");
  let js = read(root, "out/js/route/EE.js");
  assert!(js.contains("/* 1 None */ ,\n])"), "{js}");
}

#[test]
fn manual_default_is_rejected() {
  let tmp = temp_dir("manualdefault");
  let root = &tmp.path;
  write_pkg(root, "manualdefault_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct Cfg {
  pub retry: u32,
}

impl Default for Cfg {
  fn default() -> Self {
    Self { retry: 3 }
  }
}

#[derive(Encode, Decode)]
pub struct Req {
  #[icode(default)]
  pub cfg: Cfg,
}

pub async fn get() -> hio_api_core::Result<Req> {
  todo!()
}
"#,
  );
  let err = generate(&config(root)).expect_err("manual Default must fail");
  let text = err.to_string();
  assert!(text.contains("does not derive `Default`"), "{text}");
  assert!(text.contains("route.rs:16:"), "{text}");
}

#[test]
fn enum_default_requires_exactly_one_variant() {
  let tmp = temp_dir("enumnodefault");
  let root = &tmp.path;
  write_pkg(root, "enumnodefault_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode, Default)]
pub enum Mode {
  Off,
  Auto,
}

#[derive(Encode, Decode)]
pub struct S {
  #[icode(default)]
  pub mode: Mode,
}

pub async fn get() -> hio_api_core::Result<S> {
  todo!()
}
"#,
  );
  let err = generate(&config(root)).expect_err("missing #[default] must fail");
  let text = err.to_string();
  assert!(text.contains("exactly one variant `#[default]`"), "{text}");
  assert!(text.contains("route.rs:11:"), "{text}");
}

#[test]
fn result_default_is_rejected() {
  let tmp = temp_dir("resultdefault");
  let root = &tmp.path;
  write_pkg(root, "resultdefault_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct S {
  #[icode(default)]
  pub v: Result<u32, u32>,
}

pub async fn get() -> hio_api_core::Result<S> {
  todo!()
}
"#,
  );
  let err = generate(&config(root)).expect_err("Result default must fail");
  let text = err.to_string();
  assert!(text.contains("`Result` has no `Default`"), "{text}");
  assert!(text.contains("route.rs:5:"), "{text}");
}

#[test]
fn inner_literal_default_is_not_part_of_std_default() {
  let tmp = temp_dir("innerliteral");
  let root = &tmp.path;
  write_pkg(root, "innerliteral_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode, Default)]
pub struct Cfg {
  #[icode(default = 5)]
  pub x: u32,
}

#[derive(Encode, Decode)]
pub struct Req {
  #[icode(default)]
  pub cfg: Cfg,
}

pub async fn get() -> hio_api_core::Result<Req> {
  todo!()
}
"#,
  );
  generate(&config(root)).expect("generate");
  let js = read(root, "out/js/route/ReqE.js");
  assert!(
    js.contains("defFn(Cfg, /*#__NO_SIDE_EFFECTS__*/ () => [0])"),
    "{js}"
  );
}

#[test]
fn alias_default_still_recurses_to_primitive() {
  let tmp = temp_dir("aliasdefault");
  let root = &tmp.path;
  write_pkg(root, "aliasdefault_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

pub type Id = u32;

#[derive(Encode, Decode)]
pub struct S {
  #[icode(default)]
  pub id: Id,
}

pub async fn get() -> hio_api_core::Result<S> {
  todo!()
}
"#,
  );
  generate(&config(root)).expect("generate");
  let js = read(root, "out/js/route/SE.js");
  assert!(js.contains("def(Id, 0)"), "{js}");
}

#[test]
fn alias_to_static_cow_is_rejected() {
  let tmp = temp_dir("aliascowstatic");
  let root = &tmp.path;
  write_pkg(root, "aliascowstatic_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"pub type Name = std::borrow::Cow<'static, str>;

pub async fn show(name: Name) -> hio_api_core::Result<u32> {
  Ok(name.len() as u32)
}
"#,
  );
  let err = generate(&config(root)).expect_err("static Cow alias must fail");
  let text = err.to_string();
  assert!(text.contains("argument `name`"), "{text}");
  assert!(text.contains("Cow"), "{text}");
  assert!(!root.join("out").exists(), "no file may be written");
}

#[test]
fn alias_to_static_reference_is_rejected() {
  let tmp = temp_dir("aliasstaticref");
  let root = &tmp.path;
  write_pkg(root, "aliasstaticref_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"pub type Name = &'static str;

pub async fn show(name: Name) -> hio_api_core::Result<u32> {
  Ok(name.len() as u32)
}
"#,
  );
  let err = generate(&config(root)).expect_err("static reference alias must fail");
  let text = err.to_string();
  assert!(text.contains("argument `name`"), "{text}");
  assert!(text.contains("explicit lifetime"), "{text}");
  assert!(!root.join("out").exists(), "no file may be written");
}

#[test]
fn long_alias_chain_expands() {
  let tmp = temp_dir("aliaschain");
  let root = &tmp.path;
  write_pkg(root, "aliaschain_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"pub type A0 = u32;
pub type A1 = A0;
pub type A2 = A1;
pub type A3 = A2;
pub type A4 = A3;
pub type A5 = A4;
pub type A6 = A5;
pub type A7 = A6;
pub type A8 = A7;
pub type A9 = A8;
pub type A10 = A9;
pub type A11 = A10;
pub type A12 = A11;

pub async fn show(a: A12) -> hio_api_core::Result<u32> {
  Ok(a)
}
"#,
  );
  generate(&config(root)).expect("generate");
  let rs = read(root, "out/rs/route.rs");
  assert!(rs.contains("a: u32,"), "{rs}");
}

#[test]
fn cyclic_alias_is_rejected() {
  let tmp = temp_dir("aliascycle");
  let root = &tmp.path;
  write_pkg(root, "aliascycle_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"pub type A = B;
pub type B = A;

pub async fn show(a: A) -> hio_api_core::Result<u32> {
  Ok(a)
}
"#,
  );
  let err = generate(&config(root)).expect_err("cyclic alias must fail");
  let text = err.to_string();
  assert!(text.contains("circular type alias"), "{text}");
}

#[test]
fn alias_to_str_accepts_a_borrowed_argument() {
  let tmp = temp_dir("aliasstr");
  let root = &tmp.path;
  write_pkg(root, "aliasstr_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"pub type Text = str;

pub async fn show(s: &Text) -> hio_api_core::Result<u32> {
  Ok(s.len() as u32)
}
"#,
  );
  generate(&config(root)).expect("generate");
  let rs = read(root, "out/rs/route.rs");
  assert!(rs.contains("struct __RouteShowArgs<'a>"), "{rs}");
  assert!(rs.contains("s: &'a str,"), "{rs}");
}

#[test]
fn alias_to_byte_slice_accepts_a_borrowed_argument() {
  let tmp = temp_dir("aliasbytes");
  let root = &tmp.path;
  write_pkg(root, "aliasbytes_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"pub type Bytes = [u8];

pub async fn take(b: &Bytes) -> hio_api_core::Result<u32> {
  Ok(b.len() as u32)
}
"#,
  );
  generate(&config(root)).expect("generate");
  let rs = read(root, "out/rs/route.rs");
  assert!(rs.contains("b: Vec<u8>,"), "{rs}");
  assert!(rs.contains("&a0.b"), "{rs}");
}

#[test]
fn misspelled_container_attribute_is_rejected() {
  let tmp = temp_dir("badcontainerattr");
  let root = &tmp.path;
  write_pkg(root, "badcontainerattr_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
#[icode(defualt)]
pub struct S {
  pub v: u32,
}

pub async fn get() -> hio_api_core::Result<S> {
  todo!()
}
"#,
  );
  let err = generate(&config(root)).expect_err("misspelled attribute must fail");
  let text = err.to_string();
  assert!(
    text.contains("expected `crate = ...` or `default`"),
    "{text}"
  );
  assert!(text.contains("route.rs:4:"), "{text}");
}

#[test]
fn container_default_with_value_is_rejected() {
  let tmp = temp_dir("containerdefaultvalue");
  let root = &tmp.path;
  write_pkg(root, "containerdefaultvalue_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
#[icode(default = 1)]
pub struct S {
  pub v: u32,
}

pub async fn get() -> hio_api_core::Result<S> {
  todo!()
}
"#,
  );
  let err = generate(&config(root)).expect_err("container default value must fail");
  assert!(
    err
      .to_string()
      .contains("expected `crate = ...` or `default`"),
    "{err}"
  );
}

#[test]
fn enum_container_default_is_rejected() {
  let tmp = temp_dir("enumcontainerdefault");
  let root = &tmp.path;
  write_pkg(root, "enumcontainerdefault_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode, Default)]
#[icode(default)]
pub enum Mode {
  #[default]
  Off,
}

pub async fn get() -> hio_api_core::Result<Mode> {
  todo!()
}
"#,
  );
  let err = generate(&config(root)).expect_err("enum container default must fail");
  let text = err.to_string();
  assert!(text.contains("only supported for structs"), "{text}");
  assert!(text.contains("route.rs:5:"), "{text}");
}

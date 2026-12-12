//! Scanner, schema and stable enum tests.

mod common;

use std::{fs, path::Path};

use common::{ICODE_SRC, temp_dir, write, write_pkg};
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

fn write_route_pkg(root: &Path) {
  write_pkg(root, "scan_demo", &[]);
  write(
    root,
    "src/api/mod.rs",
    "//! Demo API.\n\npub mod ty;\npub mod route;\n",
  );
  write(
    root,
    "src/api/ty.rs",
    r#"use icode::{Decode, Encode};

/// A signed-in user.
#[derive(Encode, Decode, Default)]
pub struct User {
  /// Numeric id.
  pub id: u64,
  /// Display name.
  pub name: String,
  /// Optional note.
  #[icode(default)]
  pub note: Option<String>,
}

/// Login errors.
#[derive(Encode, Decode)]
pub enum SigninErr {
  /// Wrong password.
  BadPassword,
  /// Account locked.
  Locked,
}

/// Big identifier.
pub type BigId = u64;

/// Same wire shape as `User`.
#[derive(Encode, Decode, Default)]
pub struct UserAlias {
  pub id: u64,
  pub name: String,
  #[icode(default)]
  pub note: Option<String>,
}
"#,
  );
  write(
    root,
    "src/api/route.rs",
    r#"//! Route docs.

use hio_api_core::{Result, SetCookie, SetHeader, StreamTx};

use std::collections::VecDeque;

use crate::api::ty::{BigId, SigninErr, User, UserAlias};

/// Reads one user.
pub async fn info(id: u64) -> Result<User> {
  let _ = id;
  todo!()
}

/// Puts one user.
pub async fn put(user: User) -> Result<User> {
  Ok(user)
}

/// Counts users.
pub async fn count(n: u32) -> Result<u32> {
  Ok(n)
}

/// Echoes bytes.
pub async fn echo(_h: SetHeader, body: &[u8], tag: &str, tail: Option<u32>) -> Result<()> {
  let _ = (body, tag, tail);
  Ok(())
}

/// Pings the server.
pub async fn ping() -> Result<u32> {
  Ok(1)
}

/// Streams an answer.
pub async fn ask(tx: StreamTx<String>, prompt: String) -> Result<()> {
  let _ = (tx, prompt);
  Ok(())
}

/// Signs in.
pub async fn signin(_cookie: SetCookie, mail: String) -> Result<User, SigninErr> {
  let _ = mail;
  todo!()
}

/// Reads a big id.
pub async fn big(id: BigId) -> Result<BigId> {
  Ok(id)
}

/// Reads an alias.
pub async fn alias(v: UserAlias) -> Result<UserAlias> {
  Ok(v)
}

/// Consumes containers.
pub async fn seq(q: VecDeque<u32>) -> Result<()> {
  let _ = q;
  Ok(())
}
"#,
  );
}

#[test]
fn generates_argument_shape_and_frontend_module() {
  let tmp = temp_dir("scan");
  let root = &tmp.path;
  write_route_pkg(root);
  let mut cfg = config(root);
  cfg.bigint_type_li = vec!["BigId".to_owned()];
  let report = generate(&cfg).expect("generate");
  assert_eq!(report.route_cnt, 1);
  assert_eq!(report.fn_cnt, 10);

  let rs = read(root, "out/rs/route.rs");
  assert!(rs.contains("struct __RouteCountArgs {\n  n: u32,"), "{rs}");
  assert!(rs.contains("struct __RouteEchoArgs<'a>"));
  assert!(rs.contains("body: Vec<u8>"), "{rs}");
  assert!(rs.contains("tag: &'a str"), "{rs}");
  assert!(
    rs.contains("#[icode(default)]\n  tail: Option<u32>,"),
    "{rs}"
  );
  assert!(rs.contains("use crate::api::ty::User;"), "{rs}");
  assert!(
    rs.contains("let a0 = match icode::decode::<User>(&_arg)"),
    "{rs}"
  );
  assert!(rs.contains("use crate::api::route::ping;"), "{rs}");
  assert!(rs.contains("ping().await"), "{rs}");
  assert!(!rs.contains("__RoutePing"), "{rs}");
  assert!(rs.contains("let v0 = tx.stream_tx::<String>();"), "{rs}");
  assert!(rs.contains("tx.reply_stream(result)"), "{rs}");
  assert!(rs.contains("SetHeader::new(Rc::clone(&_ctx))"), "{rs}");
  assert!(rs.contains("SetCookie::new(Rc::clone(&_ctx))"), "{rs}");
  let func = read(root, "out/rs/func.rs");
  assert!(func.starts_with("// DON'T EDIT , GEN BY hio_api_gen"));
  assert!(func.contains("RouteEcho ="), "{func}");

  let user_js = read(root, "out/js/ty/User.js");
  assert!(user_js.contains("export const User = {"), "{user_js}");
  assert!(user_js.contains("id: 0"), "{user_js}");
  assert!(user_js.contains("name: 1"), "{user_js}");
  assert!(user_js.contains("note: 2"), "{user_js}");
  let err_js = read(root, "out/js/ty/SigninErr.js");
  assert!(
    err_js.contains("BadPassword: 0") && err_js.contains("Locked: 1"),
    "{err_js}"
  );
  let user_d = read(root, "out/js/ty/UserD.js");
  assert!(user_d.contains("/* 0 id */ u64"), "{user_d}");
  assert!(user_d.contains("/* 1 name */ str"), "{user_d}");
  let alias_e = read(root, "out/js/ty/UserAliasE.js");
  assert!(
    alias_e.contains("export { default } from \"./UserE.js\""),
    "{alias_e}"
  );
  let alias_d = read(root, "out/js/ty/UserAliasD.js");
  assert!(
    alias_d.contains("export { default } from \"./UserD.js\""),
    "{alias_d}"
  );
  assert!(rs.contains("use std::collections::VecDeque;"), "{rs}");
  assert!(rs.contains("q: VecDeque<u32>"), "{rs}");
  let big_e = read(root, "out/js/route/__RouteBigArgsE.js");
  assert!(big_e.contains("u64n"), "{big_e}");
  let echo_e = read(root, "out/js/route/__RouteEchoArgsE.js");
  assert!(echo_e.contains("bytes"), "{echo_e}");
  assert!(echo_e.contains("def(opt(u32), undefined)"), "{echo_e}");

  let route_js = read(root, "out/js/route.js");
  assert!(
    route_js.contains("import { req, stream } from \"./_.js\""),
    "{route_js}"
  );
  assert!(route_js.contains("/** Route docs. */"), "{route_js}");
  assert!(route_js.contains("/** Reads one user. */"), "{route_js}");
  assert!(route_js.contains("req(\"route\","), "{route_js}");
  assert!(route_js.contains("stream(\"route\","), "{route_js}");
  let route_dts = read(root, "out/js/route.d.ts");
  assert!(
    route_dts.contains("export function info(id: number"),
    "{route_dts}"
  );
  assert!(route_dts.contains("tail?: number"), "{route_dts}");
  assert!(
    route_dts.contains("import type { ReqOpts } from \"./_.js\""),
    "{route_dts}"
  );
  assert!(route_dts.contains("opts?: ReqOpts"), "{route_dts}");
  assert!(!route_dts.contains("AbortSignal"), "{route_dts}");
  let ty_dts = read(root, "out/js/ty.d.ts");
  assert!(
    ty_dts.contains("export type User = [/** Numeric id. */ id: number"),
    "{ty_dts}"
  );
  assert!(
    ty_dts.contains("export const User: { readonly id: 0; readonly name: 1; readonly note: 2 }"),
    "{ty_dts}"
  );
  assert!(ty_dts.contains("export type SigninErr = 0 | 1"), "{ty_dts}");
}

#[test]
fn keeps_function_id_stable() {
  let tmp = temp_dir("incr");
  let root = &tmp.path;
  write_pkg(root, "incr_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use hio_api_core::Result;

pub async fn alpha() -> Result<u32> {
  Ok(1)
}

pub async fn beta() -> Result<u32> {
  Ok(2)
}
"#,
  );
  let cfg = config(root);
  generate(&cfg).expect("first");
  let first = read(root, "out/rs/func.rs");
  assert!(first.contains("RouteAlpha = 1"), "{first}");
  assert!(first.contains("RouteBeta = 2"), "{first}");

  // Remove `alpha`, add `gamma`.
  write(
    root,
    "src/api/route.rs",
    r#"use hio_api_core::Result;

pub async fn beta() -> Result<u32> {
  Ok(2)
}

pub async fn gamma() -> Result<u32> {
  Ok(3)
}
"#,
  );
  generate(&cfg).expect("second");
  let second = read(root, "out/rs/func.rs");
  assert!(second.contains("// RouteAlpha = 1,"), "{second}");
  assert!(second.contains("RouteBeta = 2,"), "{second}");
  assert!(second.contains("RouteGamma = 3,"), "{second}");

  // Re-adding `alpha` must reuse its retired id.
  write(
    root,
    "src/api/route.rs",
    r#"use hio_api_core::Result;

pub async fn alpha() -> Result<u32> {
  Ok(1)
}

pub async fn beta() -> Result<u32> {
  Ok(2)
}

pub async fn gamma() -> Result<u32> {
  Ok(3)
}
"#,
  );
  generate(&cfg).expect("third");
  let third = read(root, "out/rs/func.rs");
  assert!(third.contains("RouteAlpha = 1,"), "{third}");
  assert!(!third.contains("// RouteAlpha"), "{third}");
}

#[test]
fn resolves_workspace_type_and_monomorphizes_generic() {
  let tmp = temp_dir("ws");
  let root = &tmp.path;
  write(
    root,
    "Cargo.toml",
    "[workspace]\nresolver = \"3\"\nmembers = [\"ty\", \"api\"]\n",
  );
  write(
    root,
    "ty/Cargo.toml",
    "[package]\nname = \"ws_ty\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nicode = \"0.1.1\"\n",
  );
  write(root, "ty/src/lib.rs", "pub mod model;\n");
  write(
    root,
    "ty/src/model.rs",
    r#"use icode::{Decode, Encode};

/// Shared endpoint.
#[derive(Encode, Decode, Default)]
pub struct Shared {
  /// Endpoint id.
  pub id: u32,
  /// Endpoint port.
  #[icode(default = 8080)]
  pub port: u16,
  /// Local-only cache.
  #[icode(skip)]
  pub cache: u64,
}

/// Payload variants.
#[derive(Encode, Decode)]
pub enum Payload {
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
pub struct Generic<T> {
  pub item_li: Vec<T>,
  pub total: u32,
}
"#,
  );
  write(
    root,
    "api/Cargo.toml",
    "[package]\nname = \"ws_api\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nws_ty = { path = \"../ty\" }\n",
  );
  write(root, "api/src/lib.rs", "pub mod api;\n");
  write(root, "api/src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "api/src/api/route.rs",
    r#"use ws_ty::model::{Generic, Payload, Shared};

pub async fn shared(v: Shared) -> hio_api_core::Result<Shared> {
  Ok(v)
}

pub async fn payload(p: Payload, g: Generic<Payload>, n: Generic<u32>) -> hio_api_core::Result<()> {
  let _ = (p, g, n);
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
  generate(&cfg).expect("workspace generate");

  let shared_e = read(root, "api/out/js/ext/ws_ty/model/SharedE.js");
  assert!(shared_e.contains("def(u16, 8080)"), "{shared_e}");
  assert!(!shared_e.contains("cache"), "{shared_e}");
  assert!(Path::new(&root.join("api/out/js/ext/ws_ty/model/Generic_PayloadE.js")).is_file());
  assert!(Path::new(&root.join("api/out/js/ext/ws_ty/model/Generic_u32E.js")).is_file());
  let payload_e = read(root, "api/out/js/ext/ws_ty/model/PayloadE.js");
  assert!(payload_e.contains("enuVal(["), "{payload_e}");
  assert!(payload_e.contains("[str, bool]"), "{payload_e}");
  let rs = read(root, "api/out/rs/route.rs");
  assert!(rs.contains("use ws_ty::model::Generic;"), "{rs}");
  assert!(rs.contains("use ws_ty::model::Payload;"), "{rs}");
  assert!(rs.contains("g: Generic<Payload>"), "{rs}");
  let ty_dts = read(root, "api/out/js/ty.d.ts");
  assert!(
    ty_dts.contains("export type Shared = [/** Endpoint id. */ id: number"),
    "{ty_dts}"
  );
  assert!(!ty_dts.contains("cache"), "{ty_dts}");
}

#[test]
fn rejects_hash_map_type() {
  let tmp = temp_dir("hashmap");
  let root = &tmp.path;
  write_pkg(root, "hashmap_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    "pub async fn get(m: std::collections::HashMap<String, u32>) -> hio_api_core::Result<()> {\n  let _ = m;\n  Ok(())\n}\n",
  );
  let cfg = config(root);
  let err = generate(&cfg).expect_err("HashMap must be rejected");
  let text = err.to_string();
  assert!(text.contains("not supported by icode"), "{text}");
}

#[test]
fn reports_missing_derive_with_location() {
  let tmp = temp_dir("derive");
  let root = &tmp.path;
  write_pkg(root, "derive_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::Encode;

#[derive(Encode)]
pub struct Bad {
  pub id: u32,
}

pub async fn get() -> hio_api_core::Result<Bad> {
  todo!()
}
"#,
  );
  let cfg = config(root);
  let err = generate(&cfg).expect_err("missing Decode must fail");
  let text = err.to_string();
  assert!(text.contains("route.rs:4:"), "{text}");
  assert!(text.contains("missing `#[derive(Decode)]`"), "{text}");
}

#[test]
fn rejects_complex_default_with_location() {
  let tmp = temp_dir("default");
  let root = &tmp.path;
  write_pkg(root, "default_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct Bad {
  #[icode(default = some_call())]
  pub n: u32,
}

pub async fn get() -> hio_api_core::Result<Bad> {
  todo!()
}
"#,
  );
  let cfg = config(root);
  let err = generate(&cfg).expect_err("complex default must fail");
  let text = err.to_string();
  assert!(text.contains("route.rs:5:"), "{text}");
  assert!(text.contains("cannot be evaluated statically"), "{text}");
}

fn workspace_config(root: &Path) -> Config {
  let mut cfg = Config::new(
    root.join("api/src/api"),
    root.join("api/out/rs"),
    root.join("api/out/js"),
  );
  cfg.icode_pkg = ICODE_SRC.to_owned();
  cfg
}

#[test]
fn framework_result_with_two_args_keeps_business_error() {
  let tmp = temp_dir("fwresult");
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
    "pub enum ApiErr<E> {\n  Biz(E),\n  Status,\n}\n\npub type Result<T, E = ()> = core::result::Result<T, ApiErr<E>>;\n",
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
    r#"use hio_api_core::*;
use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct User {
  pub id: u32,
}

#[derive(Encode, Decode)]
pub struct MyErr {
  pub code: u32,
}

pub type ApiRet<T, E> = hio_api_core::Result<T, E>;

pub async fn glob_get(u: User) -> Result<User, MyErr> {
  Ok(u)
}

pub async fn get(u: User) -> hio_api_core::Result<User, MyErr> {
  Ok(u)
}

pub async fn put(u: User) -> ApiRet<User, MyErr> {
  Ok(u)
}
"#,
  );
  generate(&workspace_config(root)).expect("framework Result");
  let route_js = read(root, "api/out/js/route.js");
  assert!(route_js.contains("MyErrD"), "{route_js}");
  assert!(!route_js.contains("ApiErrD"), "{route_js}");
  let dts = read(root, "api/out/js/ty.d.ts");
  assert!(dts.contains("export type MyErr"), "{dts}");
  assert!(!dts.contains("export type ApiErr"), "{dts}");
}

#[test]
fn crate_path_outside_api_dir_resolves() {
  let tmp = temp_dir("crateout");
  let root = &tmp.path;
  write_pkg(root, "crateout_demo", &[]);
  write(
    root,
    "src/lib.rs",
    "pub mod api;\npub mod model;\npub mod ty;\n",
  );
  write(
    root,
    "src/ty.rs",
    "use icode::{Decode, Encode};\n\n#[derive(Encode, Decode)]\npub struct Inner {\n  pub decoy: String,\n}\n",
  );
  write(
    root,
    "src/model.rs",
    "use icode::{Decode, Encode};\n\n#[derive(Encode, Decode)]\npub struct User {\n  pub id: u32,\n  pub inner: crate::api::ty::Inner,\n}\n",
  );
  write(root, "src/api/mod.rs", "pub mod ty;\npub mod route;\n");
  write(
    root,
    "src/api/ty.rs",
    "use icode::{Decode, Encode};\n\n#[derive(Encode, Decode)]\npub struct Inner {\n  pub api: bool,\n}\n",
  );
  write(
    root,
    "src/api/route.rs",
    "use crate::model::User;\n\npub async fn get(u: User) -> hio_api_core::Result<User> {\n  Ok(u)\n}\n",
  );
  generate(&config(root)).expect("crate path outside api");
  let rs = read(root, "out/rs/route.rs");
  assert!(rs.contains("use crate::model::User;"), "{rs}");
  assert!(Path::new(&root.join("out/js/model/UserE.js")).is_file());
  let inner_js = read(root, "out/js/ty/InnerE.js");
  assert!(inner_js.contains("bool"), "{inner_js}");
  assert!(!inner_js.contains("decoy"), "{inner_js}");
}

#[test]
fn alias_default_and_definition_scope() {
  let tmp = temp_dir("aliasscope");
  let root = &tmp.path;
  write_pkg(root, "aliasscope_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod ty;\npub mod route;\n");
  write(
    root,
    "src/api/ty.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct User {
  pub id: u32,
}

#[derive(Encode, Decode)]
pub struct Err1 {
  pub code: u32,
}

pub type ApiRet<T, E = Err1> = hio_api_core::Result<T, E>;
pub type FixedRet<T> = hio_api_core::Result<T, Err1>;
"#,
  );
  write(
    root,
    "src/api/route.rs",
    r#"use crate::api::ty::{ApiRet, FixedRet, User};

pub async fn a(u: User) -> ApiRet<User> {
  let _ = u;
  todo!()
}

pub async fn b(u: User) -> FixedRet<User> {
  let _ = u;
  todo!()
}
"#,
  );
  generate(&config(root)).expect("alias default and definition scope");
  let route_js = read(root, "out/js/route.js");
  assert!(route_js.contains("Err1D"), "{route_js}");
  assert!(!route_js.contains("unitD"), "{route_js}");
  let ty_text = read(root, "out/js/ty.d.ts");
  assert!(ty_text.contains("export type Err1"), "{ty_text}");
}

#[test]
fn cyclic_use_is_rejected() {
  let tmp = temp_dir("usecycle");
  let root = &tmp.path;
  write_pkg(root, "usecycle_demo", &[]);
  write(
    root,
    "src/api/mod.rs",
    "pub mod a;\npub mod b;\npub mod route;\n",
  );
  write(root, "src/api/a.rs", "pub use crate::api::b::X;\n");
  write(root, "src/api/b.rs", "pub use crate::api::a::X;\n");
  write(
    root,
    "src/api/route.rs",
    "pub async fn get(_x: crate::api::a::X) -> hio_api_core::Result<()> {\n  Ok(())\n}\n",
  );
  let err = generate(&config(root)).expect_err("cyclic use must fail");
  assert!(err.to_string().contains("circular `use`"), "{err}");
}

#[test]
fn qualified_member_lookup_does_not_climb_parent() {
  let tmp = temp_dir("noparent");
  let root = &tmp.path;
  write_pkg(root, "noparent_demo", &[]);
  write(
    root,
    "src/api/mod.rs",
    "use icode::{Decode, Encode};\n\n#[derive(Encode, Decode)]\npub struct User {\n  pub id: u32,\n}\n\nmod empty {}\npub mod route;\n",
  );
  write(
    root,
    "src/api/route.rs",
    "pub async fn get(_u: crate::api::empty::User) -> hio_api_core::Result<()> {\n  Ok(())\n}\n",
  );
  let err = generate(&config(root)).expect_err("member lookup must not climb");
  assert!(err.to_string().contains("cannot resolve type"), "{err}");
}

#[test]
fn use_group_self_binds_the_parent_module() {
  let tmp = temp_dir("usegroup");
  let root = &tmp.path;
  write_pkg(root, "usegroup_demo", &[]);
  write(root, "src/lib.rs", "pub mod api;\npub mod model;\n");
  write(
    root,
    "src/model.rs",
    "use icode::{Decode, Encode};\n\n#[derive(Encode, Decode)]\npub struct User {\n  pub id: u32,\n}\n\n#[derive(Encode, Decode)]\npub struct Other {\n  pub id: u32,\n}\n",
  );
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use crate::model::{self, Other, User};

pub async fn get(_u: User, _o: Other, _m: model::Other) -> hio_api_core::Result<()> {
  Ok(())
}
"#,
  );
  generate(&config(root)).expect("use group self");
  let rs = read(root, "out/rs/route.rs");
  assert!(rs.contains("use crate::model::Other;"), "{rs}");
  assert!(rs.contains("use crate::model::User;"), "{rs}");
}

#[test]
fn renamed_framework_crate_alias_is_recognized() {
  let tmp = temp_dir("fwrename");
  let root = &tmp.path;
  write_pkg(root, "fwrename_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use hio_api_core as core;
use hio_api_core::Result as FwResult;

pub async fn get(_cookie: core::SetCookie) -> core::Result<u32> {
  Ok(1)
}

pub async fn value() -> FwResult<u32> {
  Ok(2)
}
"#,
  );
  generate(&config(root)).expect("renamed framework crate");
  let rs = read(root, "out/rs/route.rs");
  assert!(rs.contains("SetCookie::new(Rc::clone(&_ctx))"), "{rs}");
  assert!(rs.contains("route::value"), "{rs}");
}

#[test]
fn generic_default_argument_shares_instance() {
  let tmp = temp_dir("pairdedup");
  let root = &tmp.path;
  write_pkg(root, "pairdedup_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct Pair<A, B = String> {
  pub a: A,
  pub b: B,
}

pub async fn a(v: Pair<u32>) -> hio_api_core::Result<Pair<u32>> {
  Ok(v)
}

pub async fn b(v: Pair<u32, String>) -> hio_api_core::Result<Pair<u32, String>> {
  Ok(v)
}
"#,
  );
  generate(&config(root)).expect("default argument dedup");
  let js_dir = root.join("out/js/route");
  let pair_li = fs::read_dir(&js_dir)
    .expect("read js dir")
    .filter_map(Result::ok)
    .map(|entry| entry.file_name().to_string_lossy().into_owned())
    .filter(|name| name.starts_with("Pair_"))
    .collect::<Vec<_>>();
  assert!(
    pair_li.iter().any(|name| name == "Pair_u32_strE.js"),
    "{pair_li:?}"
  );
  assert!(
    !pair_li.iter().any(|name| name == "Pair_u32E.js"),
    "{pair_li:?}"
  );
}

#[test]
fn enum_variant_default_is_rejected() {
  let tmp = temp_dir("enumdefault");
  let root = &tmp.path;
  write_pkg(root, "enumdefault_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub enum Kind {
  Unit,
  Num(#[icode(default)] u32),
}

pub async fn get(_k: Kind) -> hio_api_core::Result<()> {
  Ok(())
}
"#,
  );
  let err = generate(&config(root)).expect_err("enum variant default must fail");
  assert!(
    err.to_string().contains("cannot use `#[icode(default)]`"),
    "{err}"
  );
}

#[test]
fn workspace_parse_error_is_propagated() {
  let tmp = temp_dir("badcrate");
  let root = &tmp.path;
  write(
    root,
    "Cargo.toml",
    "[workspace]\nresolver = \"3\"\nmembers = [\"bad_ty\", \"api\"]\n",
  );
  write(
    root,
    "bad_ty/Cargo.toml",
    "[package]\nname = \"bad_ty\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
  );
  write(root, "bad_ty/src/lib.rs", "pub struct Broken {\n");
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
    "pub async fn get(_v: bad_ty::Broken) -> hio_api_core::Result<()> {\n  Ok(())\n}\n",
  );
  let err = generate(&workspace_config(root)).expect_err("parse error must fail");
  let text = err.to_string();
  assert!(text.contains("bad_ty"), "{text}");
  assert!(text.contains("lib.rs"), "{text}");
}

#[test]
fn streaming_function_accepts_strong_error() {
  let tmp = temp_dir("streamerr");
  let root = &tmp.path;
  write_pkg(root, "streamerr_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};
use hio_api_core::StreamTx;

#[derive(Encode, Decode)]
pub struct MyErr {
  pub code: u32,
}

pub async fn ask(_tx: StreamTx<String>) -> hio_api_core::Result<(), MyErr> {
  Ok(())
}
"#,
  );
  generate(&config(root)).expect("streaming strong error");
  let route_js = read(root, "out/js/route.js");
  assert!(route_js.contains("stream(\"route\""), "{route_js}");
  assert!(route_js.contains("MyErrD"), "{route_js}");
}

#[test]
fn alias_argument_keeps_the_caller_scope() {
  let tmp = temp_dir("aliascaller");
  let root = &tmp.path;
  write_pkg(root, "aliascaller_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod ty;\npub mod route;\n");
  write(
    root,
    "src/api/ty.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct Local {
  pub decoy: String,
}

#[derive(Encode, Decode)]
pub struct Err1 {
  pub code: u32,
}

pub type ApiRet<T> = hio_api_core::Result<T, Err1>;
"#,
  );
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

use crate::api::ty::ApiRet;

#[derive(Encode, Decode)]
pub struct Local {
  pub id: u32,
}

pub async fn get(u: Local) -> ApiRet<Local> {
  Ok(u)
}
"#,
  );
  generate(&config(root)).expect("alias caller scope");
  let rs = read(root, "out/rs/route.rs");
  assert!(rs.contains("use crate::api::route::Local;"), "{rs}");
  let js = read(root, "out/js/route/LocalE.js");
  assert!(js.contains("/* 0 id */ u32"), "{js}");
  assert!(!js.contains("decoy"), "{js}");
}

#[test]
fn inline_module_child_file_uses_the_module_directory() {
  let tmp = temp_dir("inline");
  let root = &tmp.path;
  write_pkg(root, "inline_demo", &[]);
  write(
    root,
    "src/api/mod.rs",
    "pub mod outer {\n  pub mod route;\n}\n",
  );
  write(
    root,
    "src/api/outer/route.rs",
    "pub async fn get() -> hio_api_core::Result<u32> {\n  Ok(1)\n}\n",
  );
  let report = generate(&config(root)).expect("inline module");
  assert_eq!(report.fn_cnt, 1);
  assert!(Path::new(&root.join("out/rs/outer.rs")).is_file());
  assert!(Path::new(&root.join("out/js/outer.js")).is_file());
}

#[test]
fn super_walks_out_of_the_api_directory() {
  let tmp = temp_dir("super");
  let root = &tmp.path;
  write_pkg(root, "super_demo", &[]);
  write(root, "src/lib.rs", "pub mod api;\npub mod model;\n");
  write(
    root,
    "src/model.rs",
    "use icode::{Decode, Encode};\n\n#[derive(Encode, Decode)]\npub struct Outside {\n  pub id: u32,\n}\n",
  );
  write(root, "src/api/mod.rs", "pub mod ty;\npub mod route;\n");
  write(
    root,
    "src/api/ty.rs",
    "use icode::{Decode, Encode};\n\n#[derive(Encode, Decode)]\npub struct Inside {\n  pub id: u32,\n}\n",
  );
  write(
    root,
    "src/api/route.rs",
    r#"pub async fn get(
  _a: super::ty::Inside,
  _b: super::super::model::Outside,
) -> hio_api_core::Result<()> {
  Ok(())
}
"#,
  );
  generate(&config(root)).expect("super resolution");
  let rs = read(root, "out/rs/route.rs");
  assert!(rs.contains("use crate::api::ty::Inside;"), "{rs}");
  assert!(rs.contains("use crate::model::Outside;"), "{rs}");
}

#[test]
fn rejects_framework_result_argument() {
  let tmp = temp_dir("resultarg");
  let root = &tmp.path;
  write_pkg(root, "resultarg_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct MyErr {
  pub code: u32,
}

pub async fn get(
  _a: hio_api_core::Result<u32, MyErr>,
) -> hio_api_core::Result<()> {
  Ok(())
}
"#,
  );
  let err = generate(&config(root)).expect_err("framework Result argument must fail");
  let text = err.to_string();
  assert!(text.contains("argument `_a`"), "{text}");
  assert!(text.contains("not a wire type"), "{text}");
  assert!(text.contains("route.rs:8:"), "{text}");
  assert!(!root.join("out").exists(), "no file may be written");
}

#[test]
fn rejects_wire_result_return() {
  let tmp = temp_dir("wireret");
  let root = &tmp.path;
  write_pkg(root, "wireret_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct MyErr {
  pub code: u32,
}

pub async fn get() -> core::result::Result<u32, MyErr> {
  Ok(1)
}
"#,
  );
  let err = generate(&config(root)).expect_err("wire Result return must fail");
  let text = err.to_string();
  assert!(text.contains("hio_api_core::Result"), "{text}");
  assert!(
    text.contains("`core::result::Result` is a wire type"),
    "{text}"
  );
  assert!(text.contains("route.rs:8:"), "{text}");
  assert!(!root.join("out").exists(), "no file may be written");
}

#[test]
fn framework_result_alias_return_is_accepted() {
  let tmp = temp_dir("resultalias");
  let root = &tmp.path;
  write_pkg(root, "resultalias_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"pub type R<T> = hio_api_core::Result<T>;

pub async fn get() -> R<u32> {
  Ok(1)
}
"#,
  );
  generate(&config(root)).expect("framework Result alias return");
  let rs = read(root, "out/rs/route.rs");
  assert!(rs.contains("route::get"), "{rs}");
}

#[test]
fn explicit_reference_lifetime_is_rejected() {
  let tmp = temp_dir("lifetime");
  let root = &tmp.path;
  write_pkg(root, "lifetime_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    "pub async fn get(_s: &'static str) -> hio_api_core::Result<()> {\n  Ok(())\n}\n",
  );
  let err = generate(&config(root)).expect_err("explicit lifetime must fail");
  assert!(err.to_string().contains("lifetime"), "{err}");
}

#[test]
fn alias_default_can_reference_an_earlier_parameter() {
  let tmp = temp_dir("aliasdefaultref");
  let root = &tmp.path;
  write_pkg(root, "aliasdefaultref_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod ty;\npub mod route;\n");
  write(
    root,
    "src/api/ty.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct User {
  pub id: u32,
}

#[derive(Encode, Decode)]
pub struct MyErr<T> {
  pub value: T,
}

pub type Ret<T, E = MyErr<T>> = hio_api_core::Result<T, E>;
"#,
  );
  write(
    root,
    "src/api/route.rs",
    r#"use crate::api::ty::{Ret, User};

pub async fn get(u: User) -> Ret<User> {
  Ok(u)
}
"#,
  );
  generate(&config(root)).expect("alias default references T");
  let route_js = read(root, "out/js/route.js");
  assert!(route_js.contains("MyErr_UserD"), "{route_js}");
}

#[test]
fn raw_route_and_type_names_are_sanitized_for_files() {
  let tmp = temp_dir("rawroute");
  let root = &tmp.path;
  write_pkg(root, "rawroute_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod r#type;\n");
  write(
    root,
    "src/api/type.rs",
    r#"use icode::{Decode, Encode};

#[derive(Encode, Decode)]
pub struct r#type {
  pub v: u32,
}

pub async fn r#await(_v: r#type) -> hio_api_core::Result<()> {
  Ok(())
}
"#,
  );
  generate(&config(root)).expect("raw names");
  assert!(Path::new(&root.join("out/rs/type.rs")).is_file());
  assert!(Path::new(&root.join("out/js/type.js")).is_file());
  assert!(Path::new(&root.join("out/js/type/typeE.js")).is_file());
  let mod_rs = read(root, "out/rs/mod.rs");
  assert!(mod_rs.contains("pub mod r#type;"), "{mod_rs}");
  let route_js = read(root, "out/js/type.js");
  assert!(!route_js.contains('#'), "{route_js}");
  let func = read(root, "out/rs/func.rs");
  assert!(func.contains("TypeAwait ="), "{func}");
}

/// Writes a package whose `x` feature is enabled or disabled.
fn write_feature_pkg(root: &Path, name: &str, enabled: bool) {
  write(
    root,
    "Cargo.toml",
    &format!(
      "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[features]\ndefault = [{}]\nx = []\n\n[dependencies]\n",
      if enabled { "\"x\"" } else { "" }
    ),
  );
  write(root, "src/lib.rs", "pub mod api;\n");
}

#[test]
fn rejects_cfg_gated_function_in_both_feature_states() {
  for enabled in [false, true] {
    let tmp = temp_dir(if enabled { "cfgfn_on" } else { "cfgfn_off" });
    let root = &tmp.path;
    write_feature_pkg(root, "cfgfn_demo", enabled);
    write(root, "src/api/mod.rs", "pub mod route;\n");
    write(
      root,
      "src/api/route.rs",
      "use hio_api_core::Result;\n\n#[cfg(feature = \"x\")]\npub async fn gated() -> Result<()> {\n  Ok(())\n}\n",
    );
    let err = generate(&config(root)).expect_err("cfg-gated fn must fail");
    let text = err.to_string();
    assert!(text.contains("route.rs:4:"), "{text}");
    assert!(text.contains("API items cannot be cfg-gated"), "{text}");
  }
}

#[test]
fn rejects_cfg_gated_module_in_both_feature_states() {
  for enabled in [false, true] {
    let tmp = temp_dir(if enabled { "cfgmod_on" } else { "cfgmod_off" });
    let root = &tmp.path;
    write_feature_pkg(root, "cfgmod_demo", enabled);
    write(
      root,
      "src/api/mod.rs",
      "pub mod route;\n#[cfg(feature = \"x\")]\npub mod extra;\n",
    );
    write(
      root,
      "src/api/extra.rs",
      "pub async fn extra() -> hio_api_core::Result<()> {\n  Ok(())\n}\n",
    );
    write(
      root,
      "src/api/route.rs",
      "pub async fn ping() -> hio_api_core::Result<()> {\n  Ok(())\n}\n",
    );
    let err = generate(&config(root)).expect_err("cfg-gated module must fail");
    let text = err.to_string();
    assert!(text.contains("mod.rs:3:"), "{text}");
    assert!(text.contains("API items cannot be cfg-gated"), "{text}");
  }
}

#[test]
fn rejects_cfg_gated_public_types_in_both_feature_states() {
  for enabled in [false, true] {
    for (tag, item) in [
      (
        "struct",
        "#[cfg(feature = \"x\")]\npub struct Gated {\n  pub id: u32,\n}\n",
      ),
      (
        "enum",
        "#[cfg(feature = \"x\")]\npub enum Gated {\n  Off,\n}\n",
      ),
      ("type", "#[cfg(feature = \"x\")]\npub type Gated = u32;\n"),
    ] {
      let tmp = temp_dir(if enabled { "cfgtype_on" } else { "cfgtype_off" });
      let root = &tmp.path;
      write_feature_pkg(root, "cfgtype_demo", enabled);
      write(root, "src/api/mod.rs", "pub mod route;\n");
      write(
        root,
        "src/api/route.rs",
        &format!("{item}\npub async fn ping() -> hio_api_core::Result<()> {{\n  Ok(())\n}}\n"),
      );
      let err = generate(&config(root)).expect_err(&format!("cfg-gated pub {tag} must fail"));
      let text = err.to_string();
      assert!(text.contains("route.rs:2:"), "{text}");
      assert!(text.contains("API items cannot be cfg-gated"), "{text}");
    }
  }
}

#[test]
fn rejects_cfg_gated_struct_field_in_both_feature_states() {
  for enabled in [false, true] {
    let tmp = temp_dir(if enabled {
      "cfgfield_on"
    } else {
      "cfgfield_off"
    });
    let root = &tmp.path;
    write_feature_pkg(root, "cfgfield_demo", enabled);
    write(root, "src/api/mod.rs", "pub mod route;\n");
    write(
      root,
      "src/api/route.rs",
      "pub struct Gated {\n  #[cfg(feature = \"x\")]\n  pub id: u32,\n}\n\npub async fn ping() -> hio_api_core::Result<()> {\n  Ok(())\n}\n",
    );
    let err = generate(&config(root)).expect_err("cfg-gated struct field must fail");
    let text = err.to_string();
    assert!(text.contains("route.rs:2:"), "{text}");
    assert!(text.contains("API items cannot be cfg-gated"), "{text}");
  }
}

#[test]
fn rejects_cfg_gated_enum_variant_in_both_feature_states() {
  for enabled in [false, true] {
    let tmp = temp_dir(if enabled {
      "cfgvariant_on"
    } else {
      "cfgvariant_off"
    });
    let root = &tmp.path;
    write_feature_pkg(root, "cfgvariant_demo", enabled);
    write(root, "src/api/mod.rs", "pub mod route;\n");
    write(
      root,
      "src/api/route.rs",
      "pub enum Gated {\n  Off,\n  #[cfg(feature = \"x\")]\n  On,\n}\n\npub async fn ping() -> hio_api_core::Result<()> {\n  Ok(())\n}\n",
    );
    let err = generate(&config(root)).expect_err("cfg-gated enum variant must fail");
    let text = err.to_string();
    assert!(text.contains("route.rs:4:"), "{text}");
    assert!(text.contains("API items cannot be cfg-gated"), "{text}");
  }
}

#[test]
fn rejects_cfg_gated_variant_field_in_both_feature_states() {
  for enabled in [false, true] {
    let tmp = temp_dir(if enabled {
      "cfgvfield_on"
    } else {
      "cfgvfield_off"
    });
    let root = &tmp.path;
    write_feature_pkg(root, "cfgvfield_demo", enabled);
    write(root, "src/api/mod.rs", "pub mod route;\n");
    write(
      root,
      "src/api/route.rs",
      "pub enum Gated {\n  Named {\n    #[cfg(feature = \"x\")]\n    id: u32,\n  },\n}\n\npub async fn ping() -> hio_api_core::Result<()> {\n  Ok(())\n}\n",
    );
    let err = generate(&config(root)).expect_err("cfg-gated variant field must fail");
    let text = err.to_string();
    assert!(text.contains("route.rs:3:"), "{text}");
    assert!(text.contains("API items cannot be cfg-gated"), "{text}");
  }
}

#[test]
fn rejects_cfg_gated_private_type_referenced_by_api() {
  for enabled in [false, true] {
    let tmp = temp_dir(if enabled { "cfgpriv_on" } else { "cfgpriv_off" });
    let root = &tmp.path;
    write_feature_pkg(root, "cfgpriv_demo", enabled);
    write(root, "src/api/mod.rs", "pub mod route;\n");
    write(
      root,
      "src/api/route.rs",
      "#[cfg(feature = \"x\")]\nstruct Local {\n  id: u32,\n}\n\npub async fn ping(_p: Local) -> hio_api_core::Result<()> {\n  Ok(())\n}\n",
    );
    let err = generate(&config(root)).expect_err("cfg-gated private type must fail");
    let text = err.to_string();
    assert!(text.contains("route.rs:2:"), "{text}");
    assert!(text.contains("API items cannot be cfg-gated"), "{text}");
  }
}

#[test]
fn external_crate_cfg_fields_are_collected() {
  let tmp = temp_dir("cfgws");
  let root = &tmp.path;
  write(
    root,
    "Cargo.toml",
    "[workspace]\nresolver = \"3\"\nmembers = [\"ty\", \"api\"]\n",
  );
  write(
    root,
    "ty/Cargo.toml",
    "[package]\nname = \"ws_cfg_ty\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[features]\nx = []\n\n[dependencies]\nicode = \"0.1.1\"\n",
  );
  write(root, "ty/src/lib.rs", "pub mod model;\n");
  write(
    root,
    "ty/src/model.rs",
    "use icode::{Decode, Encode};\n\n#[derive(Encode, Decode)]\npub struct Shared {\n  pub id: u32,\n  #[cfg(feature = \"x\")]\n  pub gate: u32,\n}\n",
  );
  write(
    root,
    "api/Cargo.toml",
    "[package]\nname = \"ws_cfg_api\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nws_cfg_ty = { path = \"../ty\" }\n",
  );
  write(root, "api/src/lib.rs", "pub mod api;\n");
  write(root, "api/src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "api/src/api/route.rs",
    "use ws_cfg_ty::model::Shared;\n\npub async fn shared(v: Shared) -> hio_api_core::Result<Shared> {\n  Ok(v)\n}\n",
  );
  let mut cfg = Config::new(
    root.join("api/src/api"),
    root.join("api/out/rs"),
    root.join("api/out/js"),
  );
  cfg.icode_pkg = ICODE_SRC.to_owned();
  generate(&cfg).expect("external crate cfg field must be collected");
}

#[test]
fn module_file_cycle_is_rejected() {
  let tmp = temp_dir("modcycle");
  let root = &tmp.path;
  write_pkg(root, "modcycle_demo", &[]);
  write(
    root,
    "src/api/mod.rs",
    "#[path = \"mod.rs\"]\npub mod again;\n",
  );
  let err = generate(&config(root)).expect_err("module file cycle must fail");
  let text = err.to_string();
  assert!(text.contains("`again`"), "{text}");
  assert!(text.contains("circular"), "{text}");
  // The error points at the `mod` declaration that closes the cycle.
  assert!(text.contains("api/mod.rs:2:"), "{text}");
}

#[test]
fn child_syntax_error_is_located_once() {
  let tmp = temp_dir("childsyntax");
  let root = &tmp.path;
  write_pkg(root, "childsyntax_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod broken;\n");
  write(root, "src/api/broken.rs", "pub fn broken( {\n");
  let err = generate(&config(root)).expect_err("child syntax error must fail");
  let text = err.to_string();
  // The child file location appears exactly once and the parent is not
  // prepended by `locate`.
  assert!(text.contains("broken.rs:1:"), "{text}");
  assert!(!text.contains("mod.rs:"), "{text}");
  // Paths stay host-independent.
  assert!(!text.contains('\\'), "{text}");
}

#[test]
fn sibling_modules_may_share_one_file() {
  let tmp = temp_dir("modshared");
  let root = &tmp.path;
  write_pkg(root, "modshared_demo", &[]);
  write(
    root,
    "src/api/mod.rs",
    "#[path = \"shared.rs\"]\npub mod a;\n#[path = \"shared.rs\"]\npub mod b;\n",
  );
  write(
    root,
    "src/api/shared.rs",
    "pub async fn ping() -> hio_api_core::Result<u32> {\n  Ok(1)\n}\n",
  );
  let report = generate(&config(root)).expect("sibling modules may share one file");
  assert_eq!(report.fn_cnt, 2);
}

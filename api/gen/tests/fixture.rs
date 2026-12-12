//! Compiles and runs the generated Rust dispatcher inside a real crate.

mod common;

use std::{fs, path::Path};

use common::{run_proc, temp_dir, write, write_pkg};
use hio_api_gen::{Config, generate};

/// Reads one stable function id from the generated enum.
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

/// Renders one filesystem path for a TOML string.
///
/// `canonicalize` returns verbatim `\\?\` paths on Windows, whose backslashes
/// are invalid inside a TOML basic string; forward slashes are accepted by
/// Cargo on every platform.
fn toml_path(path: &Path) -> String {
  let raw = path.display().to_string();
  let body = raw
    .strip_prefix(r"\\?\UNC\")
    .map(|rest| format!(r"\\{rest}"))
    .or_else(|| raw.strip_prefix(r"\\?\").map(str::to_owned))
    .unwrap_or_else(|| raw.clone());
  body.replace('\\', "/")
}

#[test]
#[cfg_attr(not(unix), ignore = "child process tests require a Unix host")]
fn generated_dispatcher_compiles_and_runs() {
  let tmp = temp_dir("fixture");
  let root = &tmp.path;
  write_pkg(root, "fixture_api", &[]);
  let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
    .join("../..")
    .canonicalize()
    .expect("repo root");
  write(
    root,
    "Cargo.toml",
    &format!(
      "[package]\nname = \"fixture_api\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nhio_api_core = {{ path = \"{}\" }}\nicode = \"0.1.1\"\n",
      toml_path(&repo.join("api/core"))
    ),
  );
  write(root, "src/lib.rs", "pub mod api;\npub mod model;\n");
  write(
    root,
    "src/model.rs",
    r#"#[derive(icode::Encode, icode::Decode)]
pub struct User {
  pub id: u32,
}
"#,
  );
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"use std::borrow::Cow;

use crate::model::User;

#[derive(icode::Encode, icode::Decode)]
pub struct MyErr {
  pub code: u32,
}

pub async fn get(u: User) -> hio_api_core::Result<User, MyErr> {
  Ok(u)
}

pub async fn set(_cookie: hio_api_core::SetCookie, u: User) -> hio_api_core::Result<User> {
  Ok(u)
}

pub async fn cow(name: Cow<'_, str>) -> hio_api_core::Result<String> {
  Ok(name.into_owned())
}

pub async fn stream(
  _tx: hio_api_core::StreamTx<String>,
  prompt: String,
) -> hio_api_core::Result<(), MyErr> {
  let _ = prompt;
  Ok(())
}

pub async fn wire(ok: core::result::Result<u32, MyErr>) -> hio_api_core::Result<u32> {
  Ok(ok.unwrap_or(0))
}

pub async fn wire_stream(
  _tx: hio_api_core::StreamTx<core::result::Result<u32, MyErr>>,
) -> hio_api_core::Result<()> {
  Ok(())
}
"#,
  );
  let mut cfg = Config::new(root.join("src/api"), root.join("src/gen"), root.join("js"));
  cfg.icode_pkg = common::ICODE_SRC.to_owned();
  generate(&cfg).expect("generate");
  let route_rs = fs::read_to_string(root.join("src/gen/route.rs")).expect("route.rs");
  assert!(
    route_rs.contains("struct __RouteCowArgs<'a>"),
    "Cow wrapper must borrow the request: {route_rs}"
  );
  assert!(route_rs.contains("name: Cow<'a, str>"), "{route_rs}");
  assert!(
    route_rs.contains("use core::result::Result;"),
    "wire Result must import the core type: {route_rs}"
  );
  assert!(
    route_rs.contains("ok: Result<u32, MyErr>"),
    "wire Result argument must keep its core type: {route_rs}"
  );
  assert!(
    route_rs.contains("tx.stream_tx::<Result<u32, MyErr>>()"),
    "wire Result stream element must keep its core type: {route_rs}"
  );
  assert!(
    !route_rs.contains("hio_api_core::Result<u32, MyErr>"),
    "wire Result must not use the framework alias: {route_rs}"
  );
  let func_rs = fs::read_to_string(root.join("src/gen/func.rs")).expect("func.rs");
  let set_id = func_id(&func_rs, "RouteSet");
  assert!(set_id > 0, "missing RouteSet id");

  write(
    root,
    "src/lib.rs",
    &format!(
      r#"pub mod api;
pub mod model;

#[path = "gen/mod.rs"]
pub mod r#gen;

#[cfg(test)]
mod fixture_test {{
  use hio_api_core::{{RpcHandler, RpcService}};

  #[test]
  fn dispatch_surface() {{
    let handler = crate::r#gen::route::Service;
    let _service = RpcService::new(crate::r#gen::route::Service);
    assert!(!handler.writes_head(9999));
    assert!(handler.writes_head({set_id}));
  }}
}}
"#
    ),
  );

  let arg_li = vec![
    "test".to_owned(),
    "--no-run".to_owned(),
    "--message-format=json".to_owned(),
    "--offline".to_owned(),
    "--manifest-path".to_owned(),
    root.join("Cargo.toml").display().to_string(),
    "--target-dir".to_owned(),
    root.join("target").display().to_string(),
  ];
  let out = run_proc(Path::new("cargo"), &arg_li, Some(root)).ok("cargo build fixture");
  let bin = out
    .lines()
    .filter_map(|line| {
      let idx = line.find("\"executable\":\"")?;
      let rest = &line[idx + "\"executable\":\"".len()..];
      let end = rest.find('"')?;
      let path = &rest[..end];
      (!path.is_empty()).then(|| path.to_owned())
    })
    .next_back()
    .expect("cargo emitted no test executable");
  assert!(
    Path::new(&bin).is_file(),
    "missing fixture test binary: {bin}"
  );
  run_proc(Path::new(&bin), &[], Some(root)).ok("generated dispatcher");
}

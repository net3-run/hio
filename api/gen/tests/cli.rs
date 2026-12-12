//! Direct tests of the compiled `hio-api-gen` command line binary.

use hio_trait::ProcExitStatus;
mod common;

use std::{fs, path::Path};

use common::{ICODE_SRC, cli_bin, run_proc, temp_dir, write, write_pkg};

#[test]
#[cfg_attr(not(unix), ignore = "child process tests require a Unix host")]
fn cli_generates_both_sides_and_accepts_every_flag() {
  let tmp = temp_dir("cli");
  let root = &tmp.path;
  write_pkg(root, "cli_demo", &[]);
  write(root, "src/api/mod.rs", "pub mod route;\n");
  write(
    root,
    "src/api/route.rs",
    r#"pub type Big = u64;
pub type Other = i64;

pub async fn get(id: Big) -> hio_api_core::Result<Big> {
  Ok(id)
}

pub async fn put(id: Other) -> hio_api_core::Result<()> {
  let _ = id;
  Ok(())
}
"#,
  );
  let arg_li = vec![
    root.join("src/api").display().to_string(),
    "--rs".to_owned(),
    root.join("out/rs").display().to_string(),
    "--js".to_owned(),
    root.join("out/js").display().to_string(),
    "--runtime".to_owned(),
    "./rt.js".to_owned(),
    "--icode-pkg".to_owned(),
    ICODE_SRC.to_owned(),
    "--bigint-type".to_owned(),
    "Big,Other".to_owned(),
  ];
  let out = run_proc(&cli_bin(), &arg_li, Some(root)).ok("hio-api-gen");
  assert!(out.contains("generated 1 route(s), 2 function(s)"), "{out}");
  assert!(Path::new(&root.join("out/rs/func.rs")).is_file());
  assert!(Path::new(&root.join("out/rs/route.rs")).is_file());
  assert!(Path::new(&root.join("out/js/route.js")).is_file());
  let route_js = fs::read_to_string(root.join("out/js/route.js")).expect("route.js");
  assert!(route_js.contains("from \"./rt.js\""), "{route_js}");
  let route_dts = fs::read_to_string(root.join("out/js/route.d.ts")).expect("route.d.ts");
  assert!(
    route_dts.contains("import type { ReqOpts } from \"./rt.js\""),
    "{route_dts}"
  );
  assert!(route_dts.contains("opts?: ReqOpts"), "{route_dts}");
  let get_e =
    fs::read_to_string(root.join("out/js/route/__RouteGetArgsE.js")).expect("get args encoder");
  assert!(get_e.contains("u64n"), "{get_e}");
  let put_e =
    fs::read_to_string(root.join("out/js/route/__RoutePutArgsE.js")).expect("put args encoder");
  assert!(put_e.contains("i64n"), "{put_e}");
}

#[test]
#[cfg_attr(not(unix), ignore = "child process tests require a Unix host")]
fn cli_rejects_missing_required_flag() {
  let arg_li = vec!["only-a-path".to_owned()];
  let out = run_proc(&cli_bin(), &arg_li, None);
  assert!(
    !matches!(out.status, ProcExitStatus::Exited(0)),
    "missing flags must fail: {:?}",
    out.status
  );
}

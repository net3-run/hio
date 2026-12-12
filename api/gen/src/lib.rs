//! Zero-macro Rust API scanner and code generator.
//!
//! The scanner reads a conventional API directory, resolves every reachable
//! wire type and emits a stable Rust dispatcher plus browser codecs mirroring
//! `icode.js`.

mod err;
mod js;
mod model;
mod plan;
mod rustgen;
mod scan;
mod schema;
mod util;

use std::path::PathBuf;

use ihash::HashMap;

pub use self::err::{GenErr, GenResult};
use self::{plan::Plan, schema as schema_api};

/// Default frontend runtime import path.
pub const DEFAULT_RUNTIME: &str = "./_.js";
/// Default frontend icode package name.
pub const DEFAULT_ICODE_PKG: &str = "@i18n.site/icode";

/// Generator configuration.
#[derive(Debug, Clone)]
pub struct Config {
  /// Directory holding `mod.rs` or `lib.rs`.
  pub api_dir: PathBuf,
  /// Output directory of the Rust dispatcher.
  pub rs_dir: PathBuf,
  /// Output directory of the JS and declaration files.
  pub js_dir: PathBuf,
  /// Frontend runtime import path.
  pub runtime: String,
  /// Frontend `icode` package name or path.
  pub icode_pkg: String,
  /// Type alias names mapped to `u64n` or `i64n`.
  pub bigint_type_li: Vec<String>,
}

impl Config {
  /// Builds a configuration with the documented defaults.
  pub fn new(
    api_dir: impl Into<PathBuf>,
    rs_dir: impl Into<PathBuf>,
    js_dir: impl Into<PathBuf>,
  ) -> Self {
    Self {
      api_dir: api_dir.into(),
      rs_dir: rs_dir.into(),
      js_dir: js_dir.into(),
      runtime: DEFAULT_RUNTIME.to_owned(),
      icode_pkg: DEFAULT_ICODE_PKG.to_owned(),
      bigint_type_li: Vec::new(),
    }
  }
}

/// Scans the API directory and writes every generated file.
///
/// The whole output plan is built and checked before anything is written, so a
/// path conflict leaves no partial tree behind.
pub fn generate(cfg: &Config) -> GenResult<Report> {
  let scan = scan::Scan::load(&cfg.api_dir, &cfg.bigint_type_li)?;
  let mut ir = schema_api::ApiIr::build(scan)?;
  let func_li = rustgen::assign_func(&ir, &cfg.rs_dir)?;
  let id_map = func_li
    .iter()
    .map(|entry| (entry.variant.clone(), entry.id))
    .collect::<HashMap<_, _>>();
  let mut plan = Plan::default();
  rustgen::emit(&mut plan, &mut ir, &func_li)?;
  js::emit(&mut plan, &ir, cfg, &id_map)?;
  plan.write(&cfg.rs_dir, &cfg.js_dir)?;
  Ok(Report {
    route_cnt: ir.route_li.len(),
    fn_cnt: ir.route_li.iter().map(|r| r.fn_li.len()).sum(),
  })
}

/// Summary of one generation run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Report {
  /// Number of route groups.
  pub route_cnt: usize,
  /// Number of generated functions.
  pub fn_cnt: usize,
}

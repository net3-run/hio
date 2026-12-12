//! Command line entry of the API scanner and generator.

use std::{
  io::{Write, stderr, stdout},
  path::PathBuf,
  process::exit,
};

use clap_args::clap::{Arg, ArgAction, Command, value_parser};
use hio_api_gen::{Config, DEFAULT_ICODE_PKG, DEFAULT_RUNTIME, generate};

/// Builds the command line surface.
fn command(cmd: Command) -> Command {
  cmd
    .name("hio-api-gen")
    .about("Generate the Rust RPC dispatcher and browser icode codecs")
    .arg(
      Arg::new("api_dir")
        .required(true)
        .value_parser(value_parser!(PathBuf))
        .help("Rust API root directory holding mod.rs or lib.rs"),
    )
    .arg(
      Arg::new("rs")
        .long("rs")
        .required(true)
        .value_parser(value_parser!(PathBuf))
        .help("Output directory of the generated Rust files"),
    )
    .arg(
      Arg::new("js")
        .long("js")
        .required(true)
        .value_parser(value_parser!(PathBuf))
        .help("Output directory of the generated JS and declaration files"),
    )
    .arg(
      Arg::new("runtime")
        .long("runtime")
        .default_value(DEFAULT_RUNTIME)
        .help("Frontend runtime import path"),
    )
    .arg(
      Arg::new("icode_pkg")
        .long("icode-pkg")
        .default_value(DEFAULT_ICODE_PKG)
        .help("Frontend icode package name or source path"),
    )
    .arg(
      Arg::new("bigint_type")
        .long("bigint-type")
        .action(ArgAction::Append)
        .value_delimiter(',')
        .help("Type alias names mapped to u64n or i64n"),
    )
}

fn main() {
  let Some(arg_match) = clap_args::parse!(command) else {
    return;
  };
  let api_dir = arg_match
    .get_one::<PathBuf>("api_dir")
    .cloned()
    .expect("required by clap");
  let rs_dir = arg_match
    .get_one::<PathBuf>("rs")
    .cloned()
    .expect("required by clap");
  let js_dir = arg_match
    .get_one::<PathBuf>("js")
    .cloned()
    .expect("required by clap");
  let runtime = arg_match
    .get_one::<String>("runtime")
    .cloned()
    .expect("defaulted by clap");
  let icode_pkg = arg_match
    .get_one::<String>("icode_pkg")
    .cloned()
    .expect("defaulted by clap");
  let bigint_type_li = arg_match
    .get_many::<String>("bigint_type")
    .map(|value_li| value_li.cloned().collect::<Vec<_>>())
    .unwrap_or_default();
  let cfg = Config {
    api_dir,
    rs_dir,
    js_dir,
    runtime,
    icode_pkg,
    bigint_type_li,
  };
  match generate(&cfg) {
    Ok(report) => {
      let _ = writeln!(
        stdout().lock(),
        "generated {} route(s), {} function(s)",
        report.route_cnt,
        report.fn_cnt
      );
    }
    Err(err) => {
      let _ = writeln!(stderr().lock(), "hio-api-gen: {err}");
      exit(1);
    }
  }
}

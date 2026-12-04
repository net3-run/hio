//! Command line entry of the hio benchmark suite.
//!
//! Run without flags for a human readable table, or pass `--json` to print
//! the machine readable report on stdout for the multi-host collector.

#![expect(
  clippy::disallowed_macros,
  reason = "the benchmark example prints its report to stdout"
)]
use std::{env::args, fs::write};

use hio_bench::{Opt, Report, opt_parse, registry, run};

fn main() {
  let arg_li: Vec<String> = args().skip(1).collect();
  let opt = opt_parse(&arg_li);
  if opt.list {
    list(&opt);
    return;
  }
  let report = run(&opt);
  let json = opt
    .json
    .then(|| sonic_rs::to_string(&report).expect("serialize report"));
  if let Some(json) = &json {
    println!("{json}");
  }
  if !opt.out.is_empty() {
    let json = json.unwrap_or_else(|| sonic_rs::to_string(&report).expect("serialize report"));
    write(&opt.out, json).expect("write report");
  } else if !opt.json {
    table(&report);
  }
}

/// Prints one line per registered case.
fn list(opt: &Opt) {
  let reg = registry();
  for entry in reg.entry_li {
    if opt.keep(entry.scene, entry.imp) {
      println!("{}/{}", entry.scene, entry.imp);
    }
  }
}

/// Prints the human readable summary of a finished report.
fn table(report: &Report) {
  println!("parity {}", report.parity);
  println!(
    "host {} {} cpu {}",
    report.meta.os, report.meta.arch, report.meta.cpu
  );
  println!(
    "{:<28} {:<12} {:>12} {:>10} {:>10} {:>10} {:>14} {:>16}",
    "scene", "impl", "ns_med", "p50", "p99", "p999", "ops_s", "work/s"
  );
  for row in &report.row_li {
    // A message row reports messages per second, never a byte rate.
    let thr = match row.work {
      "byte" => format!(
        "{}/s",
        humansize::format_size(row.thr_s as u64, humansize::DECIMAL)
      ),
      "msg" => format!("{:.0}/s", row.thr_s),
      _ => "-".to_owned(),
    };
    println!(
      "{:<28} {:<12} {:>12.1} {:>10.1} {:>10.1} {:>10.1} {:>14.0} {:>16}",
      row.scene, row.imp, row.ns_med, row.ns_p50, row.ns_p99, row.ns_p999, row.ops_s, thr
    );
  }
}

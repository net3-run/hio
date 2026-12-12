//! Naming, path and text helpers shared by both emitters.

use std::{fs, io::Write, path::Path};

use fs::File;

use crate::err::{GenErr, GenResult};

/// First line of every generated file.
pub const HEADER: &str = "// DON'T EDIT , GEN BY hio_api_gen";

/// Words that cannot be a JavaScript binding name.
const RESERVED_LI: &[&str] = &[
  "await",
  "async",
  "break",
  "case",
  "catch",
  "class",
  "const",
  "continue",
  "debugger",
  "default",
  "delete",
  "do",
  "else",
  "enum",
  "export",
  "extends",
  "false",
  "finally",
  "for",
  "function",
  "if",
  "import",
  "in",
  "instanceof",
  "let",
  "new",
  "null",
  "of",
  "return",
  "static",
  "super",
  "switch",
  "this",
  "throw",
  "true",
  "try",
  "typeof",
  "var",
  "void",
  "while",
  "with",
  "yield",
];

/// Strips the `r#` prefix of a raw identifier.
pub fn unraw(name: &str) -> &str {
  name.strip_prefix("r#").unwrap_or(name)
}

/// Converts a snake or kebab name to PascalCase.
pub fn pascal(name: &str) -> String {
  let name = unraw(name);
  let mut out = String::new();
  let mut upper = true;
  for ch in name.chars() {
    if ch.is_ascii_alphanumeric() {
      if upper {
        out.push(ch.to_ascii_uppercase());
        upper = false;
      } else {
        out.push(ch);
      }
    } else {
      upper = true;
    }
  }
  if out.is_empty() {
    out.push('F');
  }
  if out.starts_with(|c: char| c.is_ascii_digit()) {
    out.insert(0, 'F');
  }
  out
}

/// Makes a valid non-reserved JavaScript identifier.
pub fn js_ident(name: &str) -> String {
  let name = unraw(name);
  let mut out: String = name
    .chars()
    .map(|ch| {
      if ch.is_ascii_alphanumeric() || ch == '_' || ch == '$' {
        ch
      } else {
        '_'
      }
    })
    .collect();
  if out.is_empty() {
    out.push_str("arg");
  }
  if out.starts_with(|c: char| c.is_ascii_digit()) {
    out.insert(0, '_');
  }
  if RESERVED_LI.contains(&out.as_str()) {
    out.insert_str(0, "arg_");
  }
  out
}

/// Escapes one string as a JavaScript literal.
pub fn js_str(text: &str) -> String {
  let mut out = String::with_capacity(text.len() + 2);
  out.push('"');
  for ch in text.chars() {
    match ch {
      '"' => out.push_str("\\\""),
      '\\' => out.push_str("\\\\"),
      '\n' => out.push_str("\\n"),
      '\r' => out.push_str("\\r"),
      '\t' => out.push_str("\\t"),
      ch if ch.is_control() => out.push_str(&format!("\\u{{{:x}}}", ch as u32)),
      ch => out.push(ch),
    }
  }
  out.push('"');
  out
}

/// Renders Rust doc comments as a JSDoc block, or the empty string.
pub fn js_doc(doc: &str, indent: &str) -> String {
  let line_li: Vec<String> = doc
    .lines()
    .map(str::trim)
    .filter(|line| !line.is_empty())
    .map(|line| line.replace("*/", "*\\/"))
    .collect();
  if line_li.is_empty() {
    return String::new();
  }
  if line_li.len() == 1 {
    return format!("{indent}/** {} */\n", line_li[0]);
  }
  let mut out = format!("{indent}/**\n");
  for line in line_li {
    out.push_str(&format!("{indent} * {line}\n"));
  }
  out.push_str(&format!("{indent} */\n"));
  out
}

/// Renders an inline JSDoc block used inside a tuple or object.
pub fn js_doc_inline(doc: &str) -> String {
  let line_li: Vec<String> = doc
    .lines()
    .map(str::trim)
    .filter(|line| !line.is_empty())
    .map(|line| line.replace("*/", "*\\/"))
    .collect();
  if line_li.is_empty() {
    return String::new();
  }
  format!("/** {} */ ", line_li.join(" "))
}

/// Computes a POSIX relative import path between two segment lists.
pub fn rel_import(from_dir_li: &[String], to_li: &[String]) -> String {
  let common = from_dir_li
    .iter()
    .zip(to_li.iter())
    .take_while(|(a, b)| a == b)
    .count();
  let mut out = String::new();
  for _ in common..from_dir_li.len() {
    out.push_str("../");
  }
  if out.is_empty() {
    out.push_str("./");
  }
  let tail = to_li[common..].join("/");
  out.push_str(&tail);
  out
}

/// Writes one generated file, creating its parent directory.
pub fn write_out(path: &Path, text: &str) -> GenResult<()> {
  if let Some(dir) = path.parent() {
    fs::create_dir_all(dir).map_err(|e| GenErr::path(dir, e))?;
  }
  let mut file = File::create(path).map_err(|e| GenErr::path(path, e))?;
  file
    .write_all(text.as_bytes())
    .map_err(|e| GenErr::path(path, e))?;
  Ok(())
}

/// Replaces characters that cannot appear in a file name.
pub fn file_seg(text: &str) -> String {
  let out: String = text
    .chars()
    .map(|ch| {
      if ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' {
        ch
      } else {
        '_'
      }
    })
    .collect();
  if out.is_empty() { "_".to_owned() } else { out }
}

/// Stable short hash of a text.
pub fn short_hash(text: &str) -> String {
  format!("{:08x}", ihash::hash32(text.as_bytes()))
}

//! Stable `Func` enum and Rust dispatcher generation.

use std::{fs, io::ErrorKind, path::Path};

use ihash::{HashMap, HashMapExt, HashSet, HashSetExt};
use syn::{Expr, GenericArgument, Item, Lit, PathArguments, Type};

use crate::{
  err::{GenErr, GenResult, path_text},
  model::FwKind,
  plan::Plan,
  schema::{ApiIr, ArgIr, ArgMode, FnApi, ImportSet, RouteApi, SchemaDb, is_byte_slice},
  util::{HEADER, unraw},
};

/// One entry of the generated stable function enum.
pub struct FuncEntry {
  /// Enum variant.
  pub variant: String,
  /// Wire id.
  pub id: u32,
  /// Whether the variant still exists.
  pub active: bool,
}

/// Assigns stable ids to every current function.
pub fn assign_func(ir: &ApiIr, rs_dir: &Path) -> GenResult<Vec<FuncEntry>> {
  let OldFunc {
    active: mut old_active,
    gone: mut old_gone,
    mut max_id,
  } = read_old(rs_dir)?;
  let mut variant_li = ir
    .route_li
    .iter()
    .flat_map(|r| r.fn_li.iter().map(|f| f.variant.clone()))
    .collect::<Vec<_>>();
  variant_li.sort();
  let mut out = Vec::with_capacity(variant_li.len() + old_active.len() + old_gone.len());
  for variant in variant_li {
    let id = if let Some(id) = old_active.remove(&variant) {
      id
    } else if let Some(id) = old_gone.remove(&variant) {
      id
    } else {
      max_id = max_id
        .checked_add(1)
        .ok_or_else(|| GenErr::new("function id overflow"))?;
      max_id
    };
    out.push(FuncEntry {
      variant,
      id,
      active: true,
    });
  }
  for (variant, id) in old_active {
    out.push(FuncEntry {
      variant,
      id,
      active: false,
    });
  }
  for (variant, id) in old_gone {
    out.push(FuncEntry {
      variant,
      id,
      active: false,
    });
  }
  out.sort_by(|a, b| a.id.cmp(&b.id).then_with(|| a.variant.cmp(&b.variant)));
  let mut seen = HashSet::new();
  for entry in &out {
    if !seen.insert(entry.id) {
      return Err(GenErr::new(format!(
        "duplicate function id {} in the existing generated enum",
        entry.id
      )));
    }
  }
  Ok(out)
}

/// Entries of the existing generated enum.
#[derive(Default)]
struct OldFunc {
  /// Active variants.
  active: HashMap<String, u32>,
  /// Commented variants.
  gone: HashMap<String, u32>,
  /// Highest id ever used.
  max_id: u32,
}

/// Reads the existing generated enum from `<rs_dir>/func.rs`.
///
/// The `--rs` directory is owned by the generator and `func.rs` is its only id
/// source. Missing, unreadable or malformed history is a hard error instead of a
/// silent renumbering: deleting the whole `--rs` directory is the explicit way
/// to renumber every function.
fn read_old(rs_dir: &Path) -> GenResult<OldFunc> {
  let func_path = rs_dir.join("func.rs");
  let text = match fs::read_to_string(&func_path) {
    Ok(text) => text,
    Err(err) if err.kind() == ErrorKind::NotFound => {
      if has_rs_file(rs_dir)? {
        return Err(GenErr::path(
          &func_path,
          format!(
            "missing while {} still holds generated `.rs` files; refusing to renumber, delete the whole output directory to renumber explicitly",
            path_text(rs_dir)
          ),
        ));
      }
      return Ok(OldFunc::default());
    }
    Err(err) => return Err(GenErr::path(&func_path, err)),
  };
  let ast =
    syn::parse_file(&text).map_err(|err| GenErr::at(&err, &func_path, err.span().start().line))?;
  let mut active = HashMap::new();
  let mut id_li = HashSet::new();
  let mut max_id = 0u32;
  let mut found = false;
  for item in ast.items {
    let Item::Enum(item_enum) = item else {
      continue;
    };
    if item_enum.ident != "Func" {
      continue;
    }
    let enum_line = item_enum.ident.span().start().line;
    if found {
      return Err(GenErr::at("duplicate `Func` enum", &func_path, enum_line));
    }
    found = true;
    for variant in item_enum.variants {
      let name = variant.ident.to_string();
      let line = variant.ident.span().start().line;
      let Some((_, expr)) = variant.discriminant else {
        return Err(GenErr::at(
          format!("function `{name}` must carry an explicit id"),
          &func_path,
          line,
        ));
      };
      let Expr::Lit(lit) = expr else {
        return Err(GenErr::at(
          format!("function `{name}` id must be an integer literal"),
          &func_path,
          line,
        ));
      };
      let Lit::Int(int) = lit.lit else {
        return Err(GenErr::at(
          format!("function `{name}` id must be an integer literal"),
          &func_path,
          line,
        ));
      };
      let id = int
        .base10_parse::<u32>()
        .map_err(|err| GenErr::at(format!("function `{name}` id: {err}"), &func_path, line))?;
      if id == 0 {
        return Err(GenErr::at(
          format!("function `{name}` id must be non-zero"),
          &func_path,
          line,
        ));
      }
      if active.contains_key(&name) {
        return Err(GenErr::at(
          format!("duplicate function `{name}`"),
          &func_path,
          line,
        ));
      }
      if !id_li.insert(id) {
        return Err(GenErr::at(
          format!("duplicate function id {id}"),
          &func_path,
          line,
        ));
      }
      max_id = max_id.max(id);
      active.insert(name, id);
    }
  }
  if !found {
    return Err(GenErr::at("missing `pub enum Func`", &func_path, 1));
  }
  // Retired variants are exactly the `// Name = Id,` comment lines left by the
  // emitter; every other comment shape means the file was tampered with.
  let mut gone = HashMap::new();
  for (idx, raw) in text.lines().enumerate() {
    let line_no = idx + 1;
    let line = raw.trim();
    if line.is_empty() || (idx == 0 && line == HEADER) {
      continue;
    }
    let Some(rest) = line.strip_prefix("//") else {
      continue;
    };
    let Some((name, value)) = rest.split_once('=') else {
      return Err(GenErr::at(
        format!("malformed retired function comment `{line}`"),
        &func_path,
        line_no,
      ));
    };
    let name = name.trim();
    let value = value.trim();
    let Some(value) = value.strip_suffix(',') else {
      return Err(GenErr::at(
        format!("retired function comment `{line}` must end with `,`"),
        &func_path,
        line_no,
      ));
    };
    if !is_ident(name) {
      return Err(GenErr::at(
        format!("retired function comment `{line}` has an invalid name"),
        &func_path,
        line_no,
      ));
    }
    let Ok(id) = value.trim().parse::<u32>() else {
      return Err(GenErr::at(
        format!("retired function comment `{line}` has an invalid id"),
        &func_path,
        line_no,
      ));
    };
    if id == 0 {
      return Err(GenErr::at(
        format!("retired function `{name}` id must be non-zero"),
        &func_path,
        line_no,
      ));
    }
    if gone.contains_key(name) {
      return Err(GenErr::at(
        format!("duplicate retired function `{name}`"),
        &func_path,
        line_no,
      ));
    }
    match active.get(name) {
      // A stale comment for a live id is dropped below.
      Some(&active_id) if active_id == id => {}
      Some(_) => {
        return Err(GenErr::at(
          format!("retired function `{name}` conflicts with a live id"),
          &func_path,
          line_no,
        ));
      }
      None => {
        if !id_li.insert(id) {
          return Err(GenErr::at(
            format!("duplicate function id {id}"),
            &func_path,
            line_no,
          ));
        }
      }
    }
    max_id = max_id.max(id);
    gone.insert(name.to_owned(), id);
  }
  for name in active.keys() {
    gone.remove(name);
  }
  Ok(OldFunc {
    active,
    gone,
    max_id,
  })
}

/// Whether `dir` directly holds any `.rs` file.
///
/// A missing directory means a first generation; every other read failure is an
/// error instead of an empty history.
fn has_rs_file(dir: &Path) -> GenResult<bool> {
  let entry_li = match fs::read_dir(dir) {
    Ok(entry_li) => entry_li,
    Err(err) if err.kind() == ErrorKind::NotFound => return Ok(false),
    Err(err) => return Err(GenErr::path(dir, err)),
  };
  for entry in entry_li {
    let entry = entry.map_err(|err| GenErr::path(dir, err))?;
    if entry.path().extension().is_some_and(|ext| ext == "rs") {
      return Ok(true);
    }
  }
  Ok(false)
}

/// Whether `name` is a plain Rust identifier.
fn is_ident(name: &str) -> bool {
  let mut char_li = name.chars();
  char_li
    .next()
    .is_some_and(|ch| ch.is_ascii_alphabetic() || ch == '_')
    && char_li.all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
}

/// Plans every Rust file; `func.rs` first and `mod.rs` last.
pub fn emit(plan: &mut Plan, ir: &mut ApiIr, func_li: &[FuncEntry]) -> GenResult<()> {
  let id_map = func_li
    .iter()
    .map(|entry| (entry.variant.clone(), entry.id))
    .collect::<HashMap<_, _>>();
  plan.rs("func.rs".to_owned(), func_rs(func_li))?;
  let mut mod_text = format!("{HEADER}\n\npub mod func;\n");
  let route_cnt = ir.route_li.len();
  for idx in 0..route_cnt {
    let route = &ir.route_li[idx];
    mod_text.push_str(&format!("pub mod {};\n", route.name));
    let text = route_rs(&mut ir.db, route, &id_map)?;
    plan.rs(format!("{}.rs", unraw(&route.name)), text)?;
  }
  plan.rs("mod.rs".to_owned(), mod_text)
}

/// Renders the stable enum file.
fn func_rs(func_li: &[FuncEntry]) -> String {
  let mut out = format!(
    "{HEADER}\n\n#[repr(u32)]\n#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\npub enum Func {{\n"
  );
  for entry in func_li {
    if entry.active {
      out.push_str(&format!("  {} = {},\n", entry.variant, entry.id));
    } else {
      out.push_str(&format!("  // {} = {},\n", entry.variant, entry.id));
    }
  }
  out.push_str("}\n");
  out
}

/// Renders one route dispatcher.
fn route_rs(
  db: &mut SchemaDb,
  route: &RouteApi,
  id_map: &HashMap<String, u32>,
) -> GenResult<String> {
  let mut import = ImportSet::new();
  for name in [
    "Service", "service", "_ctx", "func_id", "_call_id", "_arg", "tx", "a0", "result",
  ] {
    import.reserve(name);
  }
  let max_input = route
    .fn_li
    .iter()
    .map(|f| f.arg_li.len())
    .max()
    .unwrap_or(0);
  for idx in 0..max_input {
    import.reserve(&format!("v{idx}"));
  }
  let rc = import.add("std::rc::Rc");
  let ctx = import.add("hio_api_core::Ctx");
  let frame = import.add("hio_api_core::FrameTx");
  let handler = import.add("hio_api_core::RpcHandler");
  let service = import.add("hio_api_core::RpcService");
  let state = import.add("hio_api_core::State");

  let mut body = String::new();
  for f in &route.fn_li {
    if f.arg_mode == ArgMode::Struct {
      body.push_str(&arg_struct(db, f, &mut import)?);
      body.push('\n');
    }
  }
  body.push_str("/// Route dispatcher.\npub struct Service;\n\n");
  body.push_str(&format!("impl {handler} for Service {{\n"));
  body.push_str("  fn writes_head(&self, func_id: u32) -> bool {\n");
  let head_li = route
    .fn_li
    .iter()
    .filter(|f| f.writes_head)
    .map(|f| func_id(id_map, route, &f.variant))
    .collect::<GenResult<Vec<_>>>()?;
  if head_li.is_empty() {
    body.push_str("    let _ = func_id;\n    false\n");
  } else {
    let pat = head_li
      .iter()
      .map(u32::to_string)
      .collect::<Vec<_>>()
      .join(" | ");
    body.push_str(&format!("    matches!(func_id, {pat})\n"));
  }
  body.push_str("  }\n\n");
  body.push_str(&format!(
    "  async fn call(\n    &self,\n    _ctx: {rc}<{ctx}>,\n    func_id: u32,\n    _call_id: u32,\n    _arg: Vec<u8>,\n    tx: {frame},\n  ) {{\n"
  ));
  body.push_str("    match func_id {\n");
  for f in &route.fn_li {
    let id = func_id(id_map, route, &f.variant)?;
    body.push_str(&format!("      {id} => {{\n"));
    body.push_str(&fn_body(db, f, &mut import)?);
    body.push_str("      }\n");
  }
  body.push_str(&format!(
    "      _ => {{\n        let _ = tx.send_status({state}::MissFunc).await;\n      }}\n"
  ));
  body.push_str("    }\n  }\n}\n\n");
  body.push_str(&format!(
    "/// Builds the route service.\npub fn service() -> {service}<Service> {{\n  {service}::new(Service)\n}}\n"
  ));
  let mut out = format!("{HEADER}\n\n");
  for line in import.line_li() {
    out.push_str(&line);
    out.push('\n');
  }
  out.push('\n');
  out.push_str(&body);
  Ok(out)
}

/// Resolves the wire id of `variant`, which the function enum must contain.
pub(crate) fn func_id(
  id_map: &HashMap<String, u32>,
  route: &RouteApi,
  variant: &str,
) -> GenResult<u32> {
  id_map.get(variant).copied().ok_or_else(|| {
    GenErr::new(format!(
      "route `{}` references function `{variant}` missing from the generated enum",
      route.name
    ))
  })
}

/// Renders one generated argument wrapper.
fn arg_struct(db: &mut SchemaDb, f: &FnApi, import: &mut ImportSet) -> GenResult<String> {
  let mut field_text_li = Vec::new();
  let mut borrow = false;
  for arg in &f.arg_li {
    let ArgIr::Biz { ty, .. } = arg else {
      continue;
    };
    if needs_life(ty) {
      borrow = true;
    }
  }
  let life = if borrow { Some("'a") } else { None };
  for arg in &f.arg_li {
    let ArgIr::Biz {
      name, ty, optional, ..
    } = arg
    else {
      continue;
    };
    let ty = if is_byte_slice(ty) {
      "Vec<u8>".to_owned()
    } else {
      db.rust_type(f.mod_idx, ty, life, import)?
    };
    let attr = if *optional {
      "  #[icode(default)]\n"
    } else {
      ""
    };
    field_text_li.push(format!("{attr}  {name}: {ty},"));
  }
  let generic = if borrow { "<'a>" } else { "" };
  Ok(format!(
    "/// Generated argument wrapper.\n#[derive(icode::Decode)]\nstruct __{}Args{generic} {{\n{}\n}}\n",
    f.variant,
    field_text_li.join("\n")
  ))
}

/// Renders one match arm body.
fn fn_body(db: &mut SchemaDb, f: &FnApi, import: &mut ImportSet) -> GenResult<String> {
  let state = import.add("hio_api_core::State");
  let mut out = String::new();
  match f.arg_mode {
    ArgMode::Empty => {}
    ArgMode::Direct => {
      let ty = f
        .arg_li
        .iter()
        .find_map(|arg| match arg {
          ArgIr::Biz { ty, .. } => Some(ty),
          ArgIr::Fw { .. } => None,
        })
        .ok_or_else(|| GenErr::new("internal: direct argument is missing"))?;
      let ty = db.rust_type(f.mod_idx, ty, None, import)?;
      out.push_str(&format!(
        "        let a0 = match icode::decode::<{ty}>(&_arg) {{\n          Ok(v) => v,\n          Err(_) => {{\n            let _ = tx.send_status({state}::ArgsInvalid).await;\n            return;\n          }}\n        }};\n"
      ));
    }
    ArgMode::Struct => {
      out.push_str(&format!(
        "        let a0 = match icode::decode::<__{}Args>(&_arg) {{\n          Ok(v) => v,\n          Err(_) => {{\n            let _ = tx.send_status({state}::ArgsInvalid).await;\n            return;\n          }}\n        }};\n",
        f.variant
      ));
    }
  }
  let mut call_arg_li = Vec::new();
  for (pos, arg) in f.arg_li.iter().enumerate() {
    match arg {
      ArgIr::Biz { name, ty, .. } => {
        call_arg_li.push(match f.arg_mode {
          ArgMode::Direct => "a0".to_owned(),
          _ if is_byte_slice(ty) => format!("&a0.{name}"),
          _ => format!("a0.{name}"),
        });
      }
      ArgIr::Fw { kind, item_ty, .. } => {
        let var = format!("v{pos}");
        match kind {
          FwKind::Ctx => call_arg_li.push("&_ctx".to_owned()),
          FwKind::SetCookie => {
            let set_cookie = import.add("hio_api_core::SetCookie");
            let rc = import.add("std::rc::Rc");
            out.push_str(&format!(
              "        let {var} = {set_cookie}::new({rc}::clone(&_ctx));\n"
            ));
            call_arg_li.push(var);
          }
          FwKind::SetHeader => {
            let set_header = import.add("hio_api_core::SetHeader");
            let rc = import.add("std::rc::Rc");
            out.push_str(&format!(
              "        let {var} = {set_header}::new({rc}::clone(&_ctx));\n"
            ));
            call_arg_li.push(var);
          }
          FwKind::StreamTx => {
            let ty = match item_ty {
              Some(ty) => db.rust_type(f.mod_idx, ty, None, import)?,
              None => "()".to_owned(),
            };
            out.push_str(&format!("        let {var} = tx.stream_tx::<{ty}>();\n"));
            call_arg_li.push(var);
          }
          FwKind::Ext => {
            let item_ty = item_ty.as_ref().expect("Ext carries an extracted type");
            let ty = db.rust_type(f.mod_idx, item_ty, None, import)?;
            out.push_str(&format!(
              "        let {var} = match _ctx.extract::<{ty}>().await {{\n          Ok(v) => v,\n          Err(e) => {{\n            let _ = tx.send_state(e.0, e.1).await;\n            return;\n          }}\n        }};\n"
            ));
            let ext = import.add("hio_api_core::Ext");
            call_arg_li.push(format!("{ext}({var})"));
          }
          FwKind::State => {}
        }
      }
    }
  }
  let fn_path = fn_rust_path(db, f);
  let fn_alias = import.add(&fn_path);
  out.push_str(&format!(
    "        let result = {fn_alias}({}).await;\n",
    call_arg_li.join(", ")
  ));
  if f.item.is_some() {
    out.push_str("        let _ = tx.reply_stream(result).await;\n");
  } else {
    out.push_str("        let _ = tx.reply(result).await;\n");
  }
  Ok(out)
}

/// Absolute Rust path of one business function.
fn fn_rust_path(db: &SchemaDb, f: &FnApi) -> String {
  let mut seg_li = vec!["crate".to_owned()];
  seg_li.extend(db.scan.api_mod_li().iter().cloned());
  seg_li.extend(db.scan.module_li[f.mod_idx].path_li.iter().cloned());
  seg_li.push(f.name.clone());
  seg_li.join("::")
}

/// Whether the wrapper needs a lifetime parameter for this field.
fn needs_life(ty: &Type) -> bool {
  if is_byte_slice(ty) {
    return false;
  }
  has_life(ty)
}

/// Whether a type mentions a lifetime, so the wrapper needs one.
fn has_life(ty: &Type) -> bool {
  match ty {
    Type::Reference(_) => true,
    Type::Path(path) => {
      // `Cow` always borrows from the request even when the lifetime is elided.
      if path.path.segments.last().is_some_and(|s| s.ident == "Cow") {
        return true;
      }
      if let Some(last) = path.path.segments.last()
        && let PathArguments::AngleBracketed(args) = &last.arguments
        && args
          .args
          .iter()
          .any(|arg| matches!(arg, GenericArgument::Lifetime(_)))
      {
        return true;
      }
      path.path.segments.iter().any(|seg| match &seg.arguments {
        PathArguments::AngleBracketed(args) => args.args.iter().any(|arg| match arg {
          GenericArgument::Type(inner) => has_life(inner),
          _ => false,
        }),
        _ => false,
      })
    }
    Type::Slice(slice) => has_life(&slice.elem),
    Type::Array(array) => has_life(&array.elem),
    Type::Tuple(tuple) => tuple.elems.iter().any(has_life),
    Type::Paren(paren) => has_life(&paren.elem),
    Type::Group(group) => has_life(&group.elem),
    _ => false,
  }
}

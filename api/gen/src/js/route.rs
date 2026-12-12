//! Route call modules and their declaration files.

use ihash::{HashMap, HashMapExt, HashSet, HashSetExt};

use super::{codec::codec_path, ts::TsCtx};
use crate::{
  err::{GenErr, GenResult},
  rustgen::func_id,
  schema::{ApiIr, ArgIr, ArgMode, FnApi, RouteApi},
  util::{HEADER, js_doc, js_ident, js_str, unraw},
};

/// Business parameter names of one generated function.
fn biz_param_li(f: &FnApi) -> Vec<String> {
  let mut out = Vec::new();
  for arg in &f.arg_li {
    let ArgIr::Biz { name, .. } = arg else {
      continue;
    };
    let mut name = js_ident(name.as_str());
    if name == "opts" {
      name.push_str("_arg");
    }
    while out.contains(&name) {
      name.push('_');
    }
    out.push(name);
  }
  out
}

/// Emits the JS call module of one route.
pub(super) fn route_js(
  route: &RouteApi,
  ir: &ApiIr,
  func_map: &HashMap<String, u32>,
  cfg: &crate::Config,
) -> GenResult<String> {
  let mut used_local = HashSet::new();
  used_local.insert("opts".to_owned());
  for f in &route.fn_li {
    used_local.insert(js_ident(&f.name));
    for name in biz_param_li(f) {
      used_local.insert(name);
    }
  }
  let req_local = local_pick("req", &mut used_local);
  let stream_local = local_pick("stream", &mut used_local);
  let unit_local = local_pick("unitD", &mut used_local);
  let empty_local = local_pick("EMPTY", &mut used_local);
  let mut imp_li: Vec<String> = Vec::new();
  let mut name_map: HashMap<String, String> = HashMap::new();
  let mut unit_needed = false;
  let mut empty_needed = false;
  let mut use_req = false;
  let mut use_stream = false;

  for f in &route.fn_li {
    match f.arg_mode {
      ArgMode::Empty => empty_needed = true,
      ArgMode::Direct | ArgMode::Struct => {
        if let Some(inst) = f.arg_inst {
          codec_local(ir, inst, "E", &mut name_map, &mut used_local, &mut imp_li);
        }
      }
    }
    if f.item.is_some() {
      match f.item_inst {
        Some(inst) => {
          codec_local(ir, inst, "D", &mut name_map, &mut used_local, &mut imp_li);
        }
        None => unit_needed = true,
      }
      use_stream = true;
    } else {
      match f.ok_inst {
        Some(inst) => {
          codec_local(ir, inst, "D", &mut name_map, &mut used_local, &mut imp_li);
        }
        None => unit_needed = true,
      }
      use_req = true;
    }
    match f.err_inst {
      Some(inst) => {
        codec_local(ir, inst, "D", &mut name_map, &mut used_local, &mut imp_li);
      }
      None => unit_needed = true,
    }
  }
  imp_li.sort();
  imp_li.dedup();
  let mut out = format!("{HEADER}\n\n");
  if !route.doc.is_empty() {
    out.push_str(&js_doc(&route.doc, ""));
    out.push('\n');
  }
  match (use_req, use_stream) {
    (true, true) => out.push_str(&format!(
      "import {{ {} }} from {}\n",
      import_spec("req", &req_local, "stream", &stream_local),
      js_str(&cfg.runtime)
    )),
    (true, false) => out.push_str(&format!(
      "import {{ {} }} from {}\n",
      import_spec("req", &req_local, "", ""),
      js_str(&cfg.runtime)
    )),
    (false, true) => out.push_str(&format!(
      "import {{ {} }} from {}\n",
      import_spec("stream", &stream_local, "", ""),
      js_str(&cfg.runtime)
    )),
    (false, false) => {}
  }
  if unit_needed {
    out.push_str(&format!(
      "import {{ unit as {unit_local} }} from {}\n",
      js_str(&format!("{}/decode.js", cfg.icode_pkg))
    ));
  }
  for line in imp_li {
    out.push_str(&line);
    out.push('\n');
  }
  if empty_needed {
    out.push_str(&format!(
      "const {empty_local} = /*#__PURE__*/ new Uint8Array(0)\n"
    ));
  }
  out.push('\n');
  for f in &route.fn_li {
    out.push_str(&js_doc(&f.doc, ""));
    let param_li = biz_param_li(f);
    let mut all_param_li = param_li.clone();
    all_param_li.push("opts".to_owned());
    let arg_expr = match f.arg_mode {
      ArgMode::Empty => empty_local.clone(),
      ArgMode::Direct => {
        let inst = f
          .arg_inst
          .ok_or_else(|| codec_missing(route, f, "argument"))?;
        let local = name_map
          .get(&format!("inst{inst}E"))
          .cloned()
          .ok_or_else(|| codec_missing(route, f, "argument"))?;
        format!("{local}({})", param_li.first().cloned().unwrap_or_default())
      }
      ArgMode::Struct => {
        let inst = f
          .wrap_inst
          .ok_or_else(|| codec_missing(route, f, "struct"))?;
        let local = name_map
          .get(&format!("inst{inst}E"))
          .cloned()
          .ok_or_else(|| codec_missing(route, f, "struct"))?;
        format!("{local}([{}])", param_li.join(", "))
      }
    };
    let err_dec = match f.err_inst {
      Some(inst) => name_map
        .get(&format!("inst{inst}D"))
        .cloned()
        .ok_or_else(|| codec_missing(route, f, "error"))?,
      None => unit_local.clone(),
    };
    let func_id = func_id(func_map, route, &f.variant)?;
    if f.item.is_some() {
      let item_dec = match f.item_inst {
        Some(inst) => name_map
          .get(&format!("inst{inst}D"))
          .cloned()
          .ok_or_else(|| codec_missing(route, f, "item"))?,
        None => unit_local.clone(),
      };
      out.push_str(&format!(
        "export const {} = ({}) =>\n  {}({}, {func_id}, {arg_expr}, {item_dec}, {err_dec}, opts)\n\n",
        js_ident(&f.name),
        all_param_li.join(", "),
        stream_local,
        js_str(unraw(&route.name))
      ));
    } else {
      let ok_dec = match f.ok_inst {
        Some(inst) => name_map
          .get(&format!("inst{inst}D"))
          .cloned()
          .ok_or_else(|| codec_missing(route, f, "ok"))?,
        None => unit_local.clone(),
      };
      out.push_str(&format!(
        "export const {} = ({}) =>\n  {}({}, {func_id}, {arg_expr}, {ok_dec}, {err_dec}, opts)\n\n",
        js_ident(&f.name),
        all_param_li.join(", "),
        req_local,
        js_str(unraw(&route.name))
      ));
    }
  }
  Ok(out)
}

/// Error for a missing codec instance on one generated function.
fn codec_missing(route: &RouteApi, f: &FnApi, kind: &str) -> GenErr {
  GenErr::new(format!(
    "route `{}` function `{}` has no {kind} codec instance",
    route.name, f.name
  ))
}

/// Picks one module-local name that is not taken.
fn local_pick(base: &str, used: &mut HashSet<String>) -> String {
  let mut name = js_ident(base);
  while used.contains(&name) {
    name.push('_');
  }
  used.insert(name.clone());
  name
}

/// Formats one import specifier with an optional alias.
fn import_spec(name: &str, local: &str, name2: &str, local2: &str) -> String {
  let mut out = if name == local {
    name.to_owned()
  } else {
    format!("{name} as {local}")
  };
  if !name2.is_empty() {
    out.push_str(", ");
    if name2 == local2 {
      out.push_str(name2);
    } else {
      out.push_str(&format!("{name2} as {local2}"));
    }
  }
  out
}

/// Returns the local name and import path of one codec, adding the import once.
fn codec_local(
  ir: &ApiIr,
  inst: usize,
  kind: &str,
  name_map: &mut HashMap<String, String>,
  used_local: &mut HashSet<String>,
  imp_li: &mut Vec<String>,
) -> String {
  let key = format!("inst{inst}{kind}");
  if let Some(local) = name_map.get(&key) {
    return local.clone();
  }
  let base = format!("{}{kind}", ir.db.inst_li[inst].name);
  let local = local_pick(&base, used_local);
  imp_li.push(format!(
    "import {local} from {}",
    js_str(&codec_path(ir, inst, kind))
  ));
  name_map.insert(key, local.clone());
  local
}

/// Emits the declaration module of one route.
pub(super) fn route_dts(
  route: &RouteApi,
  ir: &ApiIr,
  name_map: &HashMap<usize, String>,
  cfg: &crate::Config,
) -> String {
  let fn_name_set = route
    .fn_li
    .iter()
    .map(|f| js_ident(&f.name))
    .collect::<HashSet<_>>();
  let empty_map = HashMap::new();
  let probe = TsCtx {
    ir,
    name_map,
    rename_map: &empty_map,
  };
  let mut dep_set = HashSet::new();
  for f in &route.fn_li {
    let _ = fn_signature(f, &probe, &mut dep_set, "ReqOpts");
  }
  let mut dep_li = dep_set.into_iter().collect::<Vec<_>>();
  dep_li.sort();
  // The runtime type must not collide with an exported function (or a
  // generated type imported below), so both sides are renamed consistently.
  let mut used_alias = fn_name_set.clone();
  let opts_local = local_pick("ReqOpts", &mut used_alias);
  let mut rename_map = HashMap::new();
  for dep in &dep_li {
    if !fn_name_set.contains(dep) && dep != &opts_local {
      continue;
    }
    let mut alias = format!("_type_{dep}");
    let mut idx = 2;
    while used_alias.contains(&alias) {
      alias = format!("_type_{dep}_{idx}");
      idx += 1;
    }
    used_alias.insert(alias.clone());
    rename_map.insert(dep.clone(), alias);
  }
  let ctx = TsCtx {
    ir,
    name_map,
    rename_map: &rename_map,
  };
  let mut fn_text_li = Vec::new();
  let mut final_dep_set = HashSet::new();
  for f in &route.fn_li {
    fn_text_li.push(fn_signature(f, &ctx, &mut final_dep_set, &opts_local));
  }
  let mut dep_li = final_dep_set.into_iter().collect::<Vec<_>>();
  dep_li.sort();
  let mut out = format!("{HEADER}\n\n");
  if !route.doc.is_empty() {
    out.push_str(&js_doc(&route.doc, ""));
    out.push('\n');
  }
  if !route.fn_li.is_empty() {
    let spec = if opts_local == "ReqOpts" {
      "ReqOpts".to_owned()
    } else {
      format!("ReqOpts as {opts_local}")
    };
    out.push_str(&format!(
      "import type {{ {spec} }} from {}\n\n",
      js_str(&cfg.runtime)
    ));
  }
  if !dep_li.is_empty() {
    let spec_li = dep_li
      .iter()
      .map(|dep| match rename_map.get(dep) {
        Some(alias) => format!("{dep} as {alias}"),
        None => dep.clone(),
      })
      .collect::<Vec<_>>();
    out.push_str(&format!(
      "import type {{ {} }} from \"./ty.js\"\n\n",
      spec_li.join(", ")
    ));
  }
  out.push_str(&fn_text_li.join("\n"));
  out
}

/// Renders one exported function signature.
fn fn_signature(
  f: &FnApi,
  ctx: &TsCtx<'_>,
  dep_set: &mut HashSet<String>,
  opts_local: &str,
) -> String {
  let name_li = biz_param_li(f);
  let mut name_idx = 0usize;
  let mut param_li = Vec::new();
  for arg in &f.arg_li {
    let ArgIr::Biz {
      schema, optional, ..
    } = arg
    else {
      continue;
    };
    let name = &name_li[name_idx];
    name_idx += 1;
    if *optional {
      let ty = ctx.optional_inner(schema, dep_set);
      param_li.push(format!("{name}?: {ty}"));
    } else {
      let ty = ctx.ty(schema, dep_set);
      param_li.push(format!("{name}: {ty}"));
    }
  }
  param_li.push(format!("opts?: {opts_local}"));
  let ret = if f.item.is_some() {
    let ty = f
      .item
      .as_ref()
      .map(|s| ctx.ty(s, dep_set))
      .unwrap_or_else(|| "void".to_owned());
    format!("AsyncIterable<{ty}>")
  } else {
    let ty = if f.ok_unit {
      "void".to_owned()
    } else {
      ctx.ty(&f.ok, dep_set)
    };
    format!("Promise<{ty}>")
  };
  format!(
    "{}export function {}({}): {ret}\n",
    js_doc(&f.doc, ""),
    js_ident(&f.name),
    param_li.join(", ")
  )
}

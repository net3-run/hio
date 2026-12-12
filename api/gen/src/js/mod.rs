//! JavaScript, declaration and frontend call generation.

mod codec;
mod node;
mod route;
mod ts;

use ihash::{HashMap, HashMapExt, HashSet};

use self::{
  codec::{EmitCtx, const_emit, shared_emit, type_emit},
  node::{node_of, shared_select, sub_count},
  route::{route_dts, route_js},
  ts::{ts_name_li, type_dts},
};
use crate::{
  err::{GenErr, GenResult},
  plan::Plan,
  schema::ApiIr,
  util::{HEADER, js_ident, js_str, rel_import, unraw},
};

/// Names reserved by the generated library.
const RESERVED_LI: &[&str] = &[
  "unit", "bool", "u8", "i8", "u16", "i16", "u32", "i32", "u64", "i64", "u64n", "i64n", "u128",
  "i128", "f32", "f64", "str", "bytes", "vec", "arr", "opt", "res", "map", "tuple", "struct",
  "enu", "enuVal", "def", "defFn", "default", "export", "import", "class", "enum", "return",
  "const", "let", "var", "function", "new", "for", "if", "else", "try", "catch", "await", "async",
  "null", "true", "false", "void", "this", "super", "with", "while", "do", "switch", "case",
  "break", "continue", "throw", "typeof", "delete", "in", "of",
];

/// Plans every JS and declaration file.
pub fn emit(
  plan: &mut Plan,
  ir: &ApiIr,
  cfg: &crate::Config,
  func_map: &HashMap<String, u32>,
) -> GenResult<()> {
  let db = &ir.db;
  let node_li = db
    .inst_li
    .iter()
    .map(|inst| {
      let node = inst.node.as_ref().ok_or_else(|| {
        GenErr::new(format!(
          "type `{}` has no built schema",
          inst.path_li.join("/")
        ))
      })?;
      Ok(node_of(db, node))
    })
    .collect::<GenResult<Vec<_>>>()?;
  let mut idx_li = (0..db.inst_li.len()).collect::<Vec<_>>();
  idx_li.sort_by(|&a, &b| {
    let ia = &db.inst_li[a];
    let ib = &db.inst_li[b];
    ia.path_li
      .cmp(&ib.path_li)
      .then_with(|| ia.name.cmp(&ib.name))
  });
  let mut alias_map: HashMap<String, usize> = HashMap::new();
  let mut alias_of: Vec<Option<usize>> = vec![None; db.inst_li.len()];
  let mut count_map = HashMap::new();
  let mut node_map = HashMap::new();
  for &idx in &idx_li {
    let inst = &db.inst_li[idx];
    let ns = format!("{}/{}", inst.path_li.join("/"), node_li[idx].key());
    match alias_map.get(&ns) {
      Some(&first) => alias_of[idx] = Some(first),
      None => {
        alias_map.insert(ns, idx);
        sub_count(&node_li[idx], &mut count_map, &mut node_map, true);
      }
    }
  }
  let mut used_set: HashSet<String> = RESERVED_LI.iter().map(|s| (*s).to_owned()).collect();
  let (shared_li, shared_map) = shared_select(&mut count_map, &node_map, &mut used_set);
  let name_map = ts_name_li(ir);
  let mut const_inst_li = Vec::new();
  if !shared_li.is_empty() {
    plan.js(
      vec!["_e.js".to_owned()],
      shared_emit("E", &shared_li, &cfg.icode_pkg),
    )?;
    plan.js(
      vec!["_d.js".to_owned()],
      shared_emit("D", &shared_li, &cfg.icode_pkg),
    )?;
  }
  let mut emit_ctx = EmitCtx {
    ir,
    node_li: &node_li,
    shared_map: &shared_map,
    used_set: &mut used_set,
    pkg: &cfg.icode_pkg,
  };
  for &idx in &idx_li {
    if let Some((seg_li, text)) = const_emit(idx, ir, &node_li) {
      plan.js(seg_li, text)?;
      const_inst_li.push(idx);
    }
    let alias = alias_of[idx].map(|first| {
      (
        db.inst_li[first].path_li.clone(),
        db.inst_li[first].name.clone(),
      )
    });
    for kind in ["E", "D"] {
      let (mut seg_li, text) = type_emit(kind, idx, alias.clone(), &mut emit_ctx);
      let file = seg_li.pop().ok_or_else(|| {
        GenErr::new(format!(
          "type `{}` has an empty output path",
          db.inst_li[idx].name
        ))
      })?;
      seg_li.push(format!("{file}.js"));
      plan.js(seg_li, text)?;
    }
  }
  plan.js(vec!["ty.d.ts".to_owned()], type_dts(ir, &name_map))?;
  let mut ty_js = format!("{HEADER}\n\n");
  let mut has_const = false;
  for idx in const_inst_li {
    let inst = &db.inst_li[idx];
    let ts_name = name_map
      .get(&idx)
      .cloned()
      .expect("every non-synthetic instance has a TS name");
    let mut target = inst.path_li.clone();
    target.push(inst.name.clone());
    let path = format!("{}.js", rel_import(&[], &target));
    let raw_name = js_ident(&inst.name);
    let spec = if raw_name == ts_name {
      raw_name
    } else {
      format!("{raw_name} as {ts_name}")
    };
    ty_js.push_str(&format!("export {{ {spec} }} from {};\n", js_str(&path)));
    has_const = true;
  }
  if has_const {
    plan.js(vec!["ty.js".to_owned()], ty_js)?;
  }
  for route in &ir.route_li {
    let name = unraw(&route.name);
    let js_text = route_js(route, ir, func_map, cfg)?;
    let dts_text = route_dts(route, ir, &name_map, cfg);
    plan.js(vec![format!("{name}.js")], js_text)?;
    plan.js(vec![format!("{name}.d.ts")], dts_text)?;
  }
  Ok(())
}

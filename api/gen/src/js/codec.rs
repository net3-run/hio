//! Rust-side codec import helpers and per-type JavaScript emitters.

use ihash::{HashMap, HashMapExt, HashSet, HashSetExt};

use super::node::{Node, Render, node_render, ref_bind_build};
use crate::{
  schema::ApiIr,
  util::{HEADER, js_doc_inline, js_ident, js_str, rel_import},
};

/// Builds one import line.
pub(super) fn import_line(name_set: &HashSet<String>, path: &str) -> String {
  let mut name_li = name_set.iter().cloned().collect::<Vec<_>>();
  name_li.sort();
  format!("import {{ {} }} from {}", name_li.join(", "), js_str(path))
}

/// Emits the shared helper module.
pub(super) fn shared_emit(kind: &str, shared_li: &[(String, Node)], pkg: &str) -> String {
  let mut codec_set = HashSet::new();
  let mut shared_set = HashSet::new();
  let mut decl_li = Vec::new();
  let mut emitted_map = HashMap::new();
  let empty_map = HashMap::new();
  for (name, node) in shared_li {
    let code = {
      let mut state = Render {
        codec_set: &mut codec_set,
        shared_set: &mut shared_set,
        ref_map: &empty_map,
        shared_map: &emitted_map,
      };
      node_render(node, &mut state, true, "  ")
    };
    emitted_map.insert(node.key(), name.clone());
    decl_li.push(format!("  {name} = /*#__PURE__*/ {code}"));
  }
  let mode_file = if kind == "E" {
    "encode.js"
  } else {
    "decode.js"
  };
  format!(
    "{HEADER}\n\n{}\n\nexport const\n{}\n",
    import_line(&codec_set, &format!("{pkg}/{mode_file}")),
    decl_li.join(",\n")
  )
}

/// State shared by every codec emission.
pub(super) struct EmitCtx<'a> {
  /// Whole API model.
  pub ir: &'a ApiIr,
  /// Rendered nodes.
  pub node_li: &'a [Node],
  /// Shared helper names.
  pub shared_map: &'a HashMap<String, String>,
  /// Import identifiers in use.
  pub used_set: &'a mut HashSet<String>,
  /// `icode` package path.
  pub pkg: &'a str,
}

/// Emits one codec file.
pub(super) fn type_emit(
  kind: &str,
  inst_idx: usize,
  alias: Option<(Vec<String>, String)>,
  ctx: &mut EmitCtx<'_>,
) -> (Vec<String>, String) {
  let db = &ctx.ir.db;
  let inst = &db.inst_li[inst_idx];
  let node = &ctx.node_li[inst_idx];
  let mut file_seg_li = inst.path_li.clone();
  file_seg_li.push(format!("{}{kind}", inst.name));
  if let Some((alias_dir_li, alias_name)) = alias {
    let mut target_li = alias_dir_li;
    target_li.push(format!("{alias_name}{kind}"));
    let rel = format!("{}.js", rel_import(&inst.path_li, &target_li));
    let note = match node {
      Node::Struct { field_li, .. } if field_li.iter().any(|f| f.name.is_some()) => {
        let line_li = field_li
          .iter()
          .enumerate()
          .map(|(idx, f)| format!("  {idx} {}", f.name.as_deref().unwrap_or("_")))
          .collect::<Vec<_>>();
        format!("/*\n{}\n*/\n", line_li.join("\n"))
      }
      _ => String::new(),
    };
    return (
      file_seg_li,
      format!(
        "{HEADER}\n\n{note}export {{ default }} from {}\n",
        js_str(&rel)
      ),
    );
  }
  let mut codec_set = HashSet::new();
  let mut shared_set = HashSet::new();
  let (ref_map, ref_entry_li) = ref_bind_build(db, node, ctx.used_set);
  let body = {
    let mut state = Render {
      codec_set: &mut codec_set,
      shared_set: &mut shared_set,
      ref_map: &ref_map,
      shared_map: ctx.shared_map,
    };
    node_render(node, &mut state, true, "")
  };
  let mut imp_li = Vec::new();
  if !codec_set.is_empty() {
    let mode_file = if kind == "E" {
      "encode.js"
    } else {
      "decode.js"
    };
    imp_li.push(import_line(
      &codec_set,
      &format!("{}/{}", ctx.pkg, mode_file),
    ));
  }
  if !shared_set.is_empty() {
    let mut target = Vec::new();
    target.push(if kind == "E" { "_e" } else { "_d" }.to_owned());
    let rel = format!("{}.js", rel_import(&inst.path_li, &target));
    imp_li.push(import_line(&shared_set, &rel));
  }
  for (id, ref_inst) in ref_entry_li {
    let ref_idx = db
      .inst_of_key(&ref_inst)
      .expect("every reference instance exists");
    let target = &db.inst_li[ref_idx];
    let mut target_li = target.path_li.clone();
    target_li.push(format!("{}{kind}", target.name));
    let rel = format!("{}.js", rel_import(&inst.path_li, &target_li));
    imp_li.push(format!("import {id} from {}", js_str(&rel)));
  }
  let pure = if matches!(node, Node::Prim(_) | Node::Ref { .. }) {
    ""
  } else {
    "/*#__PURE__*/ "
  };
  let text = format!(
    "{HEADER}\n\n{}\n\nexport default {pure}{body}\n",
    imp_li.join("\n")
  );
  (file_seg_li, text)
}

/// Emits the constants module of one type.
pub(super) fn const_emit(
  inst_idx: usize,
  ir: &ApiIr,
  node_li: &[Node],
) -> Option<(Vec<String>, String)> {
  let inst = &ir.db.inst_li[inst_idx];
  if inst.synthetic {
    return None;
  }
  let node = &node_li[inst_idx];
  let mut prop_li = Vec::new();
  match node {
    Node::Struct { field_li, .. } => {
      for (idx, field) in field_li.iter().enumerate() {
        if let Some(name) = &field.name {
          prop_li.push((js_doc_inline(&field.doc), js_ident(name), idx));
        }
      }
    }
    Node::Enum { var_li, .. } => {
      for (idx, var) in var_li.iter().enumerate() {
        if let Some(name) = &var.name {
          prop_li.push((js_doc_inline(&var.doc), js_ident(name), idx));
        }
      }
    }
    _ => {}
  }
  if prop_li.is_empty() {
    return None;
  }
  let mut file_seg_li = inst.path_li.clone();
  file_seg_li.push(format!("{}.js", inst.name));
  let body = prop_li
    .iter()
    .map(|(doc, name, idx)| format!("{doc}{name}: {idx}"))
    .collect::<Vec<_>>()
    .join(", ");
  Some((
    file_seg_li,
    format!(
      "{HEADER}\n\nexport const {} = {{ {body} }}\n",
      js_ident(&inst.name)
    ),
  ))
}

/// Relative import path of one instance codec.
pub(super) fn codec_path(ir: &ApiIr, inst_idx: usize, kind: &str) -> String {
  let inst = &ir.db.inst_li[inst_idx];
  let mut target = inst.path_li.clone();
  target.push(format!("{}{kind}", inst.name));
  format!("{}.js", rel_import(&[], &target))
}

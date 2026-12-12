//! TypeScript declaration and type rendering.

use ihash::{HashMap, HashMapExt, HashSet, HashSetExt};

use crate::{
  scan::{BOOL, BYTES, I128, STR, U64N, UNIT},
  schema::{ApiIr, FieldIr, Schema, VarIr},
  util::{HEADER, file_seg, js_doc, js_doc_inline, js_ident},
};

/// Type rendering context shared by every declaration file.
pub(super) struct TsCtx<'a> {
  /// Whole API model.
  pub ir: &'a ApiIr,
  /// Collision-free TypeScript names.
  pub name_map: &'a HashMap<usize, String>,
  /// Local aliases used when an exported function shadows an imported type.
  pub rename_map: &'a HashMap<String, String>,
}

impl TsCtx<'_> {
  /// Renders one schema as a TypeScript type.
  pub fn ty(&self, schema: &Schema, dep_set: &mut HashSet<String>) -> String {
    match schema {
      Schema::Prim(id) => match *id {
        UNIT => "void".to_owned(),
        BOOL => "boolean".to_owned(),
        STR => "string".to_owned(),
        BYTES => "Uint8Array".to_owned(),
        U64N..=I128 => "bigint".to_owned(),
        _ => "number".to_owned(),
      },
      Schema::Ref(key) => {
        let inst_idx = self
          .ir
          .db
          .inst_of_key(key)
          .expect("every schema reference exists");
        let name = self
          .name_map
          .get(&inst_idx)
          .cloned()
          .expect("every non-synthetic instance has a TS name");
        if !self.ir.db.inst_li[inst_idx].synthetic {
          dep_set.insert(name.clone());
        }
        self.rename_map.get(&name).cloned().unwrap_or(name)
      }
      Schema::Vec(inner) => format!("Array<{}>", self.ty(inner, dep_set)),
      Schema::Opt(inner) => format!("{} | undefined", self.ty(inner, dep_set)),
      Schema::Res(ok, err) => format!(
        "[0, {}] | [1, {}]",
        self.ty(ok, dep_set),
        self.ty(err, dep_set)
      ),
      Schema::Map(k, v) => format!("Array<[{}, {}]>", self.ty(k, dep_set), self.ty(v, dep_set)),
      Schema::Tuple(item_li) => {
        format!("[{}]", self.join_ty(item_li.iter(), dep_set))
      }
      Schema::Arr(inner, len) => {
        let item = self.ty(inner, dep_set);
        if *len <= 12 {
          let mut out = String::from("[");
          for idx in 0..*len {
            if idx > 0 {
              out.push_str(", ");
            }
            out.push_str(&item);
          }
          out.push(']');
          out
        } else {
          format!("Array<{item}>")
        }
      }
      Schema::Def(inner, _) => self.ty(inner, dep_set),
      Schema::Struct(field_li) => {
        format!("[{}]", self.field_li(field_li, dep_set).join(", "))
      }
      Schema::Enum(var_li) => self.enum_ty(var_li, dep_set),
    }
  }

  /// Type of one optional argument, without the redundant `undefined` union.
  pub fn optional_inner(&self, schema: &Schema, dep_set: &mut HashSet<String>) -> String {
    match schema {
      Schema::Def(inner, _) => self.optional_inner(inner, dep_set),
      Schema::Opt(inner) => self.ty(inner, dep_set),
      _ => self.ty(schema, dep_set),
    }
  }

  /// Field entries of one struct tuple, labeled only when every field is named.
  fn field_li(&self, field_li: &[FieldIr], dep_set: &mut HashSet<String>) -> Vec<String> {
    let labeled = field_li.iter().any(|f| f.name.is_some());
    field_li
      .iter()
      .enumerate()
      .map(|(idx, field)| {
        let ty = self.ty(&field.schema, dep_set);
        let doc = js_doc_inline(&field.doc);
        match &field.name {
          Some(name) => format!("{doc}{}: {ty}", js_ident(name)),
          None if labeled => format!("{doc}arg_{idx}: {ty}"),
          None => format!("{doc}{ty}"),
        }
      })
      .collect()
  }

  /// Union of every enum variant.
  fn enum_ty(&self, var_li: &[VarIr], dep_set: &mut HashSet<String>) -> String {
    if var_li.is_empty() {
      return "never".to_owned();
    }
    if var_li.iter().all(|v| v.field_li.is_empty()) {
      let mut out = String::new();
      for idx in 0..var_li.len() {
        if idx > 0 {
          out.push_str(" | ");
        }
        out.push_str(&idx.to_string());
      }
      return out;
    }
    let mut item_li = Vec::with_capacity(var_li.len());
    for (idx, var) in var_li.iter().enumerate() {
      let doc = js_doc_inline(&var.doc);
      if var.field_li.is_empty() {
        item_li.push(format!("{doc}[{idx}]"));
        continue;
      }
      let labeled = var.field_li.iter().any(|f| f.name.is_some());
      let tag = if labeled {
        format!("tag: {idx}")
      } else {
        idx.to_string()
      };
      let field_text = self.field_li(&var.field_li, dep_set).join(", ");
      item_li.push(format!("{doc}[{tag}, {field_text}]"));
    }
    item_li.join(" | ")
  }

  /// Joins several schema types.
  fn join_ty<'a>(
    &self,
    item_li: impl Iterator<Item = &'a Schema>,
    dep_set: &mut HashSet<String>,
  ) -> String {
    let mut out = String::new();
    for (idx, item) in item_li.enumerate() {
      if idx > 0 {
        out.push_str(", ");
      }
      out.push_str(&self.ty(item, dep_set));
    }
    out
  }
}

/// Assigns collision-free TypeScript names.
pub(super) fn ts_name_li(ir: &ApiIr) -> HashMap<usize, String> {
  let mut count_map = HashMap::new();
  for inst in &ir.db.inst_li {
    if inst.synthetic {
      continue;
    }
    *count_map.entry(js_ident(&inst.name)).or_insert(0usize) += 1;
  }
  let mut out = HashMap::new();
  let mut used = HashSet::new();
  for (idx, inst) in ir.db.inst_li.iter().enumerate() {
    if inst.synthetic {
      continue;
    }
    let simple = js_ident(&inst.name);
    let mut name = if count_map
      .get(&simple)
      .copied()
      .expect("every non-synthetic instance is counted")
      > 1
    {
      let prefix = inst
        .path_li
        .iter()
        .map(|s| file_seg(s))
        .collect::<Vec<_>>()
        .join("_");
      if prefix.is_empty() {
        simple
      } else {
        format!("{prefix}_{simple}")
      }
    } else {
      simple
    };
    if !used.insert(name.clone()) {
      name = format!("{name}_{}", file_seg(&inst.key));
      used.insert(name.clone());
    }
    out.insert(idx, name);
  }
  out
}

/// Emits the consolidated type declaration file.
pub(super) fn type_dts(ir: &ApiIr, name_map: &HashMap<usize, String>) -> String {
  let mut out = format!("{HEADER}\n\n");
  let mut idx_li = (0..ir.db.inst_li.len())
    .filter(|&idx| !ir.db.inst_li[idx].synthetic)
    .collect::<Vec<_>>();
  idx_li.sort_by(|&a, &b| {
    let ia = &ir.db.inst_li[a];
    let ib = &ir.db.inst_li[b];
    ia.path_li
      .cmp(&ib.path_li)
      .then_with(|| ia.name.cmp(&ib.name))
  });
  let empty_map = HashMap::new();
  let ctx = TsCtx {
    ir,
    name_map,
    rename_map: &empty_map,
  };
  for idx in idx_li {
    let inst = &ir.db.inst_li[idx];
    let name = name_map
      .get(&idx)
      .cloned()
      .expect("every non-synthetic instance has a TS name");
    let Some(schema) = inst.node.as_ref() else {
      continue;
    };
    out.push_str(&js_doc(&inst.doc, ""));
    match schema {
      Schema::Struct(field_li) => {
        let mut prop_li = Vec::new();
        for (field_idx, field) in field_li.iter().enumerate() {
          if let Some(field_name) = &field.name {
            prop_li.push(format!("readonly {}: {field_idx}", js_ident(field_name)));
          }
        }
        if !prop_li.is_empty() {
          out.push_str(&format!(
            "export const {name}: {{ {} }}\n",
            prop_li.join("; ")
          ));
        }
        let ty = ctx.ty(schema, &mut HashSet::new());
        out.push_str(&format!("export type {name} = {ty}\n"));
      }
      Schema::Enum(var_li) => {
        let mut prop_li = Vec::new();
        for (var_idx, var) in var_li.iter().enumerate() {
          prop_li.push(format!("readonly {}: {var_idx}", js_ident(&var.name)));
        }
        if !prop_li.is_empty() {
          out.push_str(&format!(
            "export const {name}: {{ {} }}\n",
            prop_li.join("; ")
          ));
        }
        let ty = ctx.ty(schema, &mut HashSet::new());
        out.push_str(&format!("export type {name} = {ty}\n"));
      }
      _ => {
        let ty = ctx.ty(schema, &mut HashSet::new());
        out.push_str(&format!("export type {name} = {ty}\n"));
      }
    }
    out.push('\n');
  }
  out
}

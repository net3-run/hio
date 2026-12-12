//! Node tree of one wire schema and its JavaScript codec rendering.

use ihash::{HashMap, HashMapExt, HashSet, HashSetExt};

use crate::{
  scan::{I128, U64N, UNIT},
  schema::{DefVal, FieldIr, Schema, SchemaDb, VarIr, enum_is_unit, prim_name},
  util::{js_ident, js_str},
};

/// One rendered schema node.
#[derive(Clone)]
pub(super) enum Node {
  Prim(u16),
  Ref {
    inst: String,
    key: String,
    slug: String,
  },
  Call {
    fn_id: &'static str,
    key: String,
    pure: bool,
    slug: String,
    child_li: Vec<Node>,
  },
  Arr {
    key: String,
    pure: bool,
    slug: String,
    inner: Box<Node>,
    len: usize,
  },
  Tuple {
    key: String,
    pure: bool,
    slug: String,
    child_li: Vec<Node>,
  },
  Def {
    fn_id: &'static str,
    key: String,
    pure: bool,
    slug: String,
    inner: Box<Node>,
    val: String,
    is_fn: bool,
  },
  Struct {
    key: String,
    pure: bool,
    slug: String,
    field_li: Vec<FieldNode>,
  },
  Enum {
    key: String,
    pure: bool,
    slug: String,
    var_li: Vec<VarNode>,
    is_unit: bool,
  },
}

/// One rendered struct field.
#[derive(Clone)]
pub(super) struct FieldNode {
  pub name: Option<String>,
  pub doc: String,
  pub node: Node,
}

/// One rendered enum variant.
#[derive(Clone)]
pub(super) struct VarNode {
  pub name: Option<String>,
  pub doc: String,
  pub node_li: Vec<Node>,
}

pub(super) type SharedLi = Vec<(String, Node)>;
pub(super) type SharedMap = HashMap<String, String>;
pub(super) type RefBind = (HashMap<String, String>, Vec<(String, String)>);

impl Node {
  /// Stable key.
  pub fn key(&self) -> String {
    match self {
      Self::Prim(id) => prim_name(*id).to_owned(),
      Self::Ref { key, .. }
      | Self::Call { key, .. }
      | Self::Arr { key, .. }
      | Self::Tuple { key, .. }
      | Self::Def { key, .. }
      | Self::Struct { key, .. }
      | Self::Enum { key, .. } => key.clone(),
    }
  }

  /// Whether the node is safe to hoist into a shared helper.
  pub fn pure(&self) -> bool {
    match self {
      Self::Prim(_) => true,
      Self::Ref { .. } => false,
      Self::Call { pure, .. }
      | Self::Arr { pure, .. }
      | Self::Tuple { pure, .. }
      | Self::Def { pure, .. }
      | Self::Struct { pure, .. }
      | Self::Enum { pure, .. } => *pure,
    }
  }

  /// Readable helper-name fragment.
  pub fn slug(&self) -> String {
    match self {
      Self::Prim(id) => prim_name(*id).to_owned(),
      Self::Ref { slug, .. }
      | Self::Call { slug, .. }
      | Self::Arr { slug, .. }
      | Self::Tuple { slug, .. }
      | Self::Def { slug, .. }
      | Self::Struct { slug, .. }
      | Self::Enum { slug, .. } => slug.clone(),
    }
  }

  /// Direct child nodes.
  pub fn child_li(&self) -> Vec<&Node> {
    match self {
      Self::Prim(_) | Self::Ref { .. } => Vec::new(),
      Self::Call { child_li, .. } | Self::Tuple { child_li, .. } => child_li.iter().collect(),
      Self::Arr { inner, .. } | Self::Def { inner, .. } => vec![inner],
      Self::Struct { field_li, .. } => field_li.iter().map(|f| &f.node).collect(),
      Self::Enum { var_li, .. } => var_li.iter().flat_map(|v| v.node_li.iter()).collect(),
    }
  }

  /// Whether this is a primitive node.
  pub fn is_prim(&self) -> bool {
    matches!(self, Self::Prim(_))
  }
}

/// Renders one schema into a node tree.
pub(super) fn node_of(db: &SchemaDb, schema: &Schema) -> Node {
  match schema {
    Schema::Prim(id) => Node::Prim(*id),
    Schema::Ref(key) => Node::Ref {
      inst: key.clone(),
      key: format!("@{key}"),
      slug: key.replace(['/', '<', '>', ',', '(', ')', '@', ' ', ':', ';'], "_"),
    },
    Schema::Vec(inner) => call_node("vec", vec![node_of(db, inner)]),
    Schema::Opt(inner) => call_node("opt", vec![node_of(db, inner)]),
    Schema::Res(ok, err) => call_node("res", vec![node_of(db, ok), node_of(db, err)]),
    Schema::Map(k, v) => call_node("map", vec![node_of(db, k), node_of(db, v)]),
    Schema::Tuple(item_li) => {
      let child_li = item_li.iter().map(|s| node_of(db, s)).collect::<Vec<_>>();
      let pure = child_li.iter().all(Node::pure);
      let mut key = String::from("tuple([");
      let mut slug = String::from("tuple");
      for (idx, child) in child_li.iter().enumerate() {
        if idx > 0 {
          key.push(',');
        }
        key.push_str(&child.key());
        slug.push_str(&cap(&child.slug()));
      }
      key.push_str("])");
      Node::Tuple {
        key,
        pure,
        slug,
        child_li,
      }
    }
    Schema::Arr(inner, len) => {
      let inner = node_of(db, inner);
      let pure = inner.pure();
      let key = format!("arr({},{len})", inner.key());
      let slug = format!("arr{}_{len}", cap(&inner.slug()));
      Node::Arr {
        key,
        pure,
        slug,
        inner: Box::new(inner),
        len: *len,
      }
    }
    Schema::Def(inner, val) => {
      let is_fn = matches!(
        val,
        DefVal::Arr(_) | DefVal::ByteList(_) | DefVal::Repeat(_, _)
      );
      let val = val_expr(val, inner);
      let inner = node_of(db, inner);
      let fn_id = if is_fn { "defFn" } else { "def" };
      let pure = inner.pure();
      let key = format!("{fn_id}({},{})", inner.key(), val);
      let val_slug: String = val
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .take(12)
        .collect();
      let slug = format!("{fn_id}{}_{val_slug}", cap(&inner.slug()));
      Node::Def {
        fn_id,
        key,
        pure,
        slug,
        inner: Box::new(inner),
        val,
        is_fn,
      }
    }
    Schema::Struct(field_li) => struct_node(db, field_li),
    Schema::Enum(var_li) => enum_node(db, var_li),
  }
}

/// Builds one combinator call node.
fn call_node(fn_id: &'static str, child_li: Vec<Node>) -> Node {
  let pure = child_li.iter().all(Node::pure);
  let mut key = String::with_capacity(16);
  let mut slug = String::from(fn_id);
  key.push_str(fn_id);
  key.push('(');
  for (idx, child) in child_li.iter().enumerate() {
    if idx > 0 {
      key.push(',');
    }
    key.push_str(&child.key());
    slug.push_str(&cap(&child.slug()));
  }
  key.push(')');
  Node::Call {
    fn_id,
    key,
    pure,
    slug,
    child_li,
  }
}

/// Builds one struct node.
fn struct_node(db: &SchemaDb, field_li: &[FieldIr]) -> Node {
  let field_li = field_li
    .iter()
    .map(|f| FieldNode {
      name: f.name.clone(),
      doc: f.doc.clone(),
      node: node_of(db, &f.schema),
    })
    .collect::<Vec<_>>();
  let pure = field_li.iter().all(|f| f.node.pure());
  let mut key = String::from("struct([");
  let mut slug = String::from("struct");
  for (idx, field) in field_li.iter().enumerate() {
    if idx > 0 {
      key.push(',');
    }
    key.push_str(&field.node.key());
    if idx < 3 {
      slug.push_str(&cap(&field.node.slug()));
    }
  }
  key.push_str("])");
  Node::Struct {
    key,
    pure,
    slug,
    field_li,
  }
}

/// Builds one enum node.
fn enum_node(db: &SchemaDb, var_li: &[VarIr]) -> Node {
  let is_unit = enum_is_unit(var_li);
  let var_li = var_li
    .iter()
    .map(|v| VarNode {
      name: Some(v.name.clone()),
      doc: v.doc.clone(),
      node_li: v.field_li.iter().map(|f| node_of(db, &f.schema)).collect(),
    })
    .collect::<Vec<_>>();
  let pure = var_li.iter().flat_map(|v| v.node_li.iter()).all(Node::pure);
  let key = if is_unit {
    format!("enu({})", var_li.len())
  } else {
    let mut key = String::from("enuVal([");
    for (var_idx, var) in var_li.iter().enumerate() {
      if var_idx > 0 {
        key.push(',');
      }
      if var.node_li.is_empty() {
        continue;
      }
      key.push('[');
      for (field_idx, node) in var.node_li.iter().enumerate() {
        if field_idx > 0 {
          key.push(',');
        }
        key.push_str(&node.key());
      }
      key.push(']');
    }
    key.push_str("])");
    key
  };
  Node::Enum {
    key,
    pure,
    slug: format!("enu_{}", var_li.len()),
    var_li,
    is_unit,
  }
}

/// A unit schema used when a default value has no matching element schema.
const UNIT_SCHEMA: Schema = Schema::Prim(UNIT);

/// Whether a schema encodes with the BigInt suffix.
fn is_big(schema: &Schema) -> bool {
  match schema {
    Schema::Prim(U64N..=I128) => true,
    Schema::Def(inner, _) => is_big(inner),
    _ => false,
  }
}

/// Schema of one element inside a default array.
fn elem_schema(schema: &Schema, idx: usize) -> &Schema {
  match schema {
    Schema::Arr(inner, _) | Schema::Vec(inner) | Schema::Opt(inner) => inner,
    Schema::Def(inner, _) => elem_schema(inner, idx),
    Schema::Tuple(item_li) => item_li.get(idx).unwrap_or(&UNIT_SCHEMA),
    Schema::Struct(field_li) => field_li.get(idx).map(|f| &f.schema).unwrap_or(&UNIT_SCHEMA),
    Schema::Map(k, v) => {
      if idx % 2 == 0 {
        k
      } else {
        v
      }
    }
    Schema::Res(ok, err) => match idx {
      0 => &UNIT_SCHEMA,
      1 => ok,
      _ => err,
    },
    Schema::Enum(var_li) => {
      if idx == 0 {
        return &UNIT_SCHEMA;
      }
      let var_idx = var_li.iter().position(|v| v.default).unwrap_or(0);
      var_li
        .get(var_idx)
        .and_then(|v| v.field_li.get(idx - 1))
        .map(|f| &f.schema)
        .unwrap_or(&UNIT_SCHEMA)
    }
    _ => schema,
  }
}

/// Renders one default value.
fn val_expr(val: &DefVal, schema: &Schema) -> String {
  match val {
    DefVal::Unit => "undefined".to_owned(),
    DefVal::Bool(v) => v.to_string(),
    DefVal::Num(v) => {
      if is_big(schema) {
        format!("{v}n")
      } else {
        v.clone()
      }
    }
    DefVal::Big(v) => format!("{v}n"),
    DefVal::Str(v) => js_str(v),
    DefVal::ByteList(v) => {
      let mut out = String::from("new Uint8Array([");
      for (idx, byte) in v.iter().enumerate() {
        if idx > 0 {
          out.push_str(", ");
        }
        out.push_str(&byte.to_string());
      }
      out.push_str("])");
      out
    }
    DefVal::Arr(item_li) => {
      let mut out = String::from("[");
      for (idx, item) in item_li.iter().enumerate() {
        if idx > 0 {
          out.push_str(", ");
        }
        out.push_str(&val_expr(item, elem_schema(schema, idx)));
      }
      out.push(']');
      out
    }
    DefVal::Repeat(v, len) => format!(
      "Array.from({{ length: {len} }}, () => {})",
      val_expr(v, elem_schema(schema, 0))
    ),
  }
}

/// Capitalizes the first character.
fn cap(text: &str) -> String {
  let mut chars = text.chars();
  match chars.next() {
    Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
    None => String::new(),
  }
}

/// Counts non-root pure nodes.
pub(super) fn sub_count(
  node: &Node,
  count_map: &mut HashMap<String, i32>,
  node_map: &mut HashMap<String, Node>,
  root: bool,
) {
  for child in node.child_li() {
    sub_count(child, count_map, node_map, false);
  }
  if !root && node.pure() && !node.is_prim() {
    let key = node.key();
    *count_map.entry(key.clone()).or_insert(0) += 1;
    node_map.entry(key).or_insert_with(|| node.clone());
  }
}

/// Subtracts the use count of every descendant.
fn desc_subtract(node: &Node, delta: i32, count_map: &mut HashMap<String, i32>) {
  for child in node.child_li() {
    if child.is_prim() {
      continue;
    }
    let key = child.key();
    if let Some(count) = count_map.get_mut(&key) {
      *count -= delta;
    }
    desc_subtract(child, delta, count_map);
  }
}

/// Picks repeated sub-expressions and names them.
pub(super) fn shared_select(
  count_map: &mut HashMap<String, i32>,
  node_map: &HashMap<String, Node>,
  used_set: &mut HashSet<String>,
) -> (SharedLi, SharedMap) {
  let mut cand_li = count_map
    .iter()
    .filter(|(_, count)| **count >= 2)
    .map(|(key, _)| key.clone())
    .collect::<Vec<_>>();
  cand_li.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
  let mut picked_li = Vec::new();
  for key in cand_li {
    let count = *count_map.get(&key).unwrap_or(&0);
    if count < 2 {
      continue;
    }
    let Some(node) = node_map.get(&key).cloned() else {
      continue;
    };
    picked_li.push((key.clone(), node.clone()));
    desc_subtract(&node, count - 1, count_map);
  }
  picked_li.sort_by(|(a, _), (b, _)| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
  let mut shared_li = Vec::with_capacity(picked_li.len());
  let mut shared_map = HashMap::new();
  for (key, node) in picked_li {
    let name = helper_name_pick(&node.slug(), used_set);
    shared_map.insert(key, name.clone());
    shared_li.push((name, node));
  }
  (shared_li, shared_map)
}

/// Picks a unique helper name.
fn helper_name_pick(slug: &str, used_set: &mut HashSet<String>) -> String {
  let mut base: String = slug
    .chars()
    .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
    .take(32)
    .collect();
  if base.is_empty() {
    base.push_str("sub");
  }
  if !base.starts_with(|c: char| c.is_ascii_lowercase()) {
    base.insert(0, 'c');
  }
  let mut name = base.clone();
  let mut idx = 2;
  while used_set.contains(&name) {
    name = format!("{base}_{idx}");
    idx += 1;
  }
  used_set.insert(name.clone());
  name
}

/// Mutable state of one render pass.
pub(super) struct Render<'a> {
  /// Combinators used by the file.
  pub codec_set: &'a mut HashSet<String>,
  /// Shared helpers used by the file.
  pub shared_set: &'a mut HashSet<String>,
  /// Reference import identifiers.
  pub ref_map: &'a HashMap<String, String>,
  /// Shared helper names.
  pub shared_map: &'a HashMap<String, String>,
}

/// Renders one node.
pub(super) fn node_render(
  node: &Node,
  state: &mut Render<'_>,
  inline: bool,
  top_indent: &str,
) -> String {
  if !inline && let Some(name) = state.shared_map.get(&node.key()) {
    state.shared_set.insert(name.clone());
    return name.clone();
  }
  match node {
    Node::Prim(id) => {
      let name = prim_name(*id).to_owned();
      state.codec_set.insert(name.clone());
      name
    }
    Node::Ref { inst, .. } => state
      .ref_map
      .get(inst)
      .cloned()
      .expect("every reference node is bound"),
    Node::Call {
      fn_id, child_li, ..
    } => {
      state.codec_set.insert((*fn_id).to_owned());
      let inner = child_li
        .iter()
        .map(|c| node_render(c, state, false, ""))
        .collect::<Vec<_>>()
        .join(", ");
      format!("{fn_id}({inner})")
    }
    Node::Arr { inner, len, .. } => {
      state.codec_set.insert("arr".to_owned());
      let inner = node_render(inner, state, false, "");
      format!("arr({inner}, {len})")
    }
    Node::Tuple { child_li, .. } => {
      state.codec_set.insert("tuple".to_owned());
      let inner = child_li
        .iter()
        .map(|c| node_render(c, state, false, ""))
        .collect::<Vec<_>>()
        .join(", ");
      format!("tuple([{inner}])")
    }
    Node::Def {
      fn_id,
      val,
      is_fn,
      inner,
      ..
    } => {
      state.codec_set.insert((*fn_id).to_owned());
      let inner = node_render(inner, state, false, "");
      if *is_fn {
        format!("{fn_id}({inner}, /*#__NO_SIDE_EFFECTS__*/ () => {val})")
      } else {
        format!("{fn_id}({inner}, {val})")
      }
    }
    Node::Struct { field_li, .. } => {
      state.codec_set.insert("struct".to_owned());
      if field_li.is_empty() {
        return "struct([])".to_owned();
      }
      let inner_indent = format!("{top_indent}  ");
      let line_li = field_li
        .iter()
        .enumerate()
        .map(|(idx, field)| {
          format!(
            "{inner_indent}{}{}",
            idx_comment(idx, field.name.as_deref()),
            node_render(&field.node, state, false, "")
          )
        })
        .collect::<Vec<_>>();
      format!("struct([\n{}\n{top_indent}])", line_li.join(",\n"))
    }
    Node::Enum {
      var_li, is_unit, ..
    } => {
      if *is_unit {
        state.codec_set.insert("enu".to_owned());
        return format!("enu({})", var_li.len());
      }
      state.codec_set.insert("enuVal".to_owned());
      let inner_indent = format!("{top_indent}  ");
      let line_li = var_li
        .iter()
        .enumerate()
        .map(|(idx, var)| {
          let comment = idx_comment(idx, var.name.as_deref());
          if var.node_li.is_empty() {
            format!("{inner_indent}{comment}")
          } else {
            let item_li = var
              .node_li
              .iter()
              .map(|n| node_render(n, state, false, ""))
              .collect::<Vec<_>>()
              .join(", ");
            format!("{inner_indent}{comment}[{item_li}]")
          }
        })
        .collect::<Vec<_>>();
      let trail = if var_li.last().is_some_and(|v| v.node_li.is_empty()) {
        ","
      } else {
        ""
      };
      format!("enuVal([\n{}{trail}\n{top_indent}])", line_li.join(",\n"))
    }
  }
}

/// Renders the `/* idx name */` prefix.
fn idx_comment(idx: usize, name: Option<&str>) -> String {
  match name {
    Some(name) => format!("/* {idx} {name} */ "),
    None => String::new(),
  }
}

/// Collects reference keys of one node.
fn ref_collect(node: &Node, out_set: &mut HashSet<String>) {
  if let Node::Ref { inst, .. } = node {
    out_set.insert(inst.clone());
  }
  for child in node.child_li() {
    ref_collect(child, out_set);
  }
}

/// Binds reference keys to import identifiers.
pub(super) fn ref_bind_build(
  db: &SchemaDb,
  node: &Node,
  used_set: &mut HashSet<String>,
) -> RefBind {
  let mut raw_ref_set = HashSet::new();
  ref_collect(node, &mut raw_ref_set);
  let mut taken = used_set.clone();
  let mut ref_map = HashMap::new();
  let mut ref_entry_li = Vec::new();
  let mut key_li = raw_ref_set.into_iter().collect::<Vec<_>>();
  key_li.sort();
  for inst in key_li {
    let raw_id = db
      .inst_of_key(&inst)
      .map(|idx| js_ident(&db.inst_li[idx].name))
      .expect("every reference instance exists");
    let id = if taken.contains(&raw_id)
      || !raw_id.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
    {
      let mut name = format!("_ref_{raw_id}");
      let mut idx = 2;
      while taken.contains(&name) {
        name = format!("_ref_{raw_id}_{idx}");
        idx += 1;
      }
      taken.insert(name.clone());
      name
    } else {
      taken.insert(raw_id.clone());
      raw_id
    };
    ref_map.insert(inst.clone(), id.clone());
    ref_entry_li.push((id, inst));
  }
  (ref_map, ref_entry_li)
}

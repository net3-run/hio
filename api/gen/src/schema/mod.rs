//! Type schema building, generic monomorphization and API reachability.

mod api;
mod build;
mod tyhelp;

use std::path::PathBuf;

use ihash::{HashMap, HashMapExt};
use syn::Type;

pub use self::{
  api::{ApiIr, ArgIr, ArgMode, FnApi, RouteApi},
  tyhelp::{is_byte_slice, prim_name},
};
use crate::{
  err::{GenErr, GenResult, locate},
  model::{DefBody, TyTarget},
  scan::Scan,
  util::{file_seg, pascal, short_hash, unraw},
};

/// Whether an enum has no variant fields, so its JS value is a bare tag.
pub fn enum_is_unit(var_li: &[VarIr]) -> bool {
  var_li.iter().all(|v| v.field_li.is_empty())
}

/// One literal default value of the JS schema.
#[derive(Clone, Debug)]
pub enum DefVal {
  /// `undefined`.
  Unit,
  /// Boolean literal.
  Bool(bool),
  /// Numeric literal without a unit.
  Num(String),
  /// BigInt literal without the trailing `n`.
  Big(String),
  /// String literal.
  Str(String),
  /// Byte array literal.
  ByteList(Vec<u8>),
  /// Array or tuple literal.
  Arr(Vec<DefVal>),
  /// Repeated value of a fixed array default.
  Repeat(Box<DefVal>, usize),
}

impl DefVal {
  /// Appends the key fragment to one buffer.
  fn write_key(&self, out: &mut String) {
    match self {
      Self::Unit => out.push('u'),
      Self::Bool(v) => {
        out.push('b');
        out.push_str(if *v { "true" } else { "false" });
      }
      Self::Num(v) | Self::Big(v) => {
        out.push('n');
        out.push_str(v);
      }
      Self::Str(v) => {
        out.push('s');
        out.push_str(v);
      }
      Self::ByteList(v) => {
        out.push('y');
        out.push_str(&format!("{v:?}"));
      }
      Self::Arr(item_li) => {
        out.push_str("a(");
        for (idx, item) in item_li.iter().enumerate() {
          if idx > 0 {
            out.push(',');
          }
          item.write_key(out);
        }
        out.push(')');
      }
      Self::Repeat(item, len) => {
        out.push_str("r(");
        item.write_key(out);
        out.push(',');
        out.push_str(&len.to_string());
        out.push(')');
      }
    }
  }
}

/// One field of a struct or variant.
#[derive(Clone, Debug)]
pub struct FieldIr {
  /// Field name, or `None` for a positional field.
  pub name: Option<String>,
  /// Field documentation.
  pub doc: String,
  /// Field schema.
  pub schema: Schema,
}

/// One enum variant.
#[derive(Clone, Debug)]
pub struct VarIr {
  /// Variant name.
  pub name: String,
  /// Variant documentation.
  pub doc: String,
  /// Variant fields.
  pub field_li: Vec<FieldIr>,
  /// Whether `#[default]` selects this variant.
  pub default: bool,
}

/// Wire schema of one type.
#[derive(Clone, Debug)]
pub enum Schema {
  /// Primitive schema id.
  Prim(u16),
  /// Reference to an instantiated named type.
  Ref(String),
  /// `Vec<T>`.
  Vec(Box<Schema>),
  /// `Option<T>`.
  Opt(Box<Schema>),
  /// `Result<T, E>`.
  Res(Box<Schema>, Box<Schema>),
  /// Map from key to value.
  Map(Box<Schema>, Box<Schema>),
  /// Tuple.
  Tuple(Vec<Schema>),
  /// Fixed array.
  Arr(Box<Schema>, usize),
  /// Value with a tail default.
  Def(Box<Schema>, DefVal),
  /// Struct.
  Struct(Vec<FieldIr>),
  /// Enum.
  Enum(Vec<VarIr>),
}

impl Schema {
  /// Stable key used for generic specialization and sharing.
  pub fn key(&self) -> String {
    let mut out = String::new();
    self.write_key(&mut out);
    out
  }

  /// Appends the stable key to one buffer.
  fn write_key(&self, out: &mut String) {
    match self {
      Self::Prim(id) => {
        out.push('p');
        out.push_str(&id.to_string());
      }
      Self::Ref(key) => {
        out.push('@');
        out.push_str(key);
      }
      Self::Vec(inner) => {
        out.push_str("v(");
        inner.write_key(out);
        out.push(')');
      }
      Self::Opt(inner) => {
        out.push_str("o(");
        inner.write_key(out);
        out.push(')');
      }
      Self::Res(ok, err) => {
        out.push_str("r(");
        ok.write_key(out);
        out.push(',');
        err.write_key(out);
        out.push(')');
      }
      Self::Map(key, val) => {
        out.push_str("m(");
        key.write_key(out);
        out.push(',');
        val.write_key(out);
        out.push(')');
      }
      Self::Tuple(item_li) => {
        out.push_str("t(");
        for (idx, item) in item_li.iter().enumerate() {
          if idx > 0 {
            out.push(',');
          }
          item.write_key(out);
        }
        out.push(')');
      }
      Self::Arr(inner, len) => {
        out.push_str("a(");
        inner.write_key(out);
        out.push(',');
        out.push_str(&len.to_string());
        out.push(')');
      }
      Self::Def(inner, val) => {
        out.push_str("d(");
        inner.write_key(out);
        out.push(',');
        val.write_key(out);
        out.push(')');
      }
      Self::Struct(field_li) => {
        out.push_str("s(");
        for (idx, field) in field_li.iter().enumerate() {
          if idx > 0 {
            out.push(',');
          }
          field.schema.write_key(out);
        }
        out.push(')');
      }
      Self::Enum(var_li) => {
        out.push_str("e(");
        for (var_idx, var) in var_li.iter().enumerate() {
          if var_idx > 0 {
            out.push(';');
          }
          for (field_idx, field) in var.field_li.iter().enumerate() {
            if field_idx > 0 {
              out.push(',');
            }
            field.schema.write_key(out);
          }
        }
        out.push(')');
      }
    }
  }

  /// Readable file-name fragment for generic arguments.
  fn slug(&self) -> String {
    match self {
      Self::Prim(id) => prim_name(*id).to_owned(),
      Self::Ref(key) => file_seg(
        key
          .rsplit('/')
          .next()
          .expect("a type key has a final segment"),
      ),
      Self::Vec(inner) => format!("Vec_{}", inner.slug()),
      Self::Opt(inner) => format!("Opt_{}", inner.slug()),
      Self::Res(ok, err) => format!("Res_{}_{}", ok.slug(), err.slug()),
      Self::Map(key, val) => format!("Map_{}_{}", key.slug(), val.slug()),
      Self::Tuple(_) | Self::Arr(..) | Self::Def(..) | Self::Struct(_) | Self::Enum(_) => {
        format!("T{}", short_hash(&self.key()))
      }
    }
  }
}

/// One instantiated named type.
pub struct Inst {
  /// Unique key.
  pub key: String,
  /// File-name stem.
  pub name: String,
  /// Module path used as output directory.
  pub path_li: Vec<String>,
  /// Documentation comment.
  pub doc: String,
  /// Built schema, empty while a recursive reference is being built.
  pub node: Option<Schema>,
  /// Whether the type only exists in generated code.
  pub synthetic: bool,
  /// Definition index of a user type.
  pub def_idx: Option<usize>,
  /// Concrete type arguments.
  pub arg_li: Vec<Schema>,
}

/// Collected `use` imports of one generated file.
pub struct ImportSet {
  /// Alias to imported path.
  alias_map: HashMap<String, String>,
  /// Alias and path pairs in insertion order.
  item_li: Vec<(String, String)>,
}

impl ImportSet {
  /// Creates an empty set.
  pub fn new() -> Self {
    Self {
      alias_map: HashMap::new(),
      item_li: Vec::new(),
    }
  }

  /// Reserves one local name so an import is aliased around it.
  pub fn reserve(&mut self, name: &str) {
    self.alias_map.entry(name.to_owned()).or_default();
  }

  /// Adds one absolute path and returns the local alias.
  pub fn add(&mut self, path: &str) -> String {
    let path = path.trim_start_matches("::");
    if !path.contains("::") {
      return path.to_owned();
    }
    let base = path.rsplit("::").next().unwrap_or(path).to_owned();
    let mut alias = base.clone();
    if matches!(alias.as_str(), "crate" | "self" | "super") {
      alias.insert_str(0, "__");
    }
    let mut idx = 2;
    loop {
      match self.alias_map.get(&alias) {
        None => break,
        Some(existing) if existing == path => return alias,
        Some(_) => {
          alias = format!("{base}_{idx}");
          idx += 1;
        }
      }
    }
    self.alias_map.insert(alias.clone(), path.to_owned());
    self.item_li.push((alias.clone(), path.to_owned()));
    alias
  }

  /// Renders sorted `use` lines.
  pub fn line_li(&self) -> Vec<String> {
    let mut item_li = self.item_li.clone();
    item_li.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    item_li
      .into_iter()
      .map(|(alias, path)| {
        if path.rsplit("::").next() == Some(alias.as_str()) {
          format!("use {path};")
        } else {
          format!("use {path} as {alias};")
        }
      })
      .collect()
  }
}

/// Definition metadata needed before the body is built.
struct DefMeta {
  path_li: Vec<String>,
  name: String,
  doc: String,
  mod_idx: usize,
  generic_li: Vec<String>,
  default_li: Vec<Option<Type>>,
  file: PathBuf,
  line: usize,
}

/// Schema database and instantiation engine.
pub struct SchemaDb {
  /// Parsed source tree.
  pub scan: Scan,
  /// Every instantiated type.
  pub inst_li: Vec<Inst>,
  /// Key to instance index.
  pub key_map: HashMap<String, usize>,
  /// File-name collision map: module path and name to key.
  name_map: HashMap<String, String>,
}

impl SchemaDb {
  /// Builds a database around the parsed source tree.
  pub fn new(scan: Scan) -> Self {
    Self {
      scan,
      inst_li: Vec::new(),
      key_map: HashMap::new(),
      name_map: HashMap::new(),
    }
  }

  /// Returns the instance index of one key.
  pub fn inst_of_key(&self, key: &str) -> Option<usize> {
    self.key_map.get(key).copied()
  }

  /// Instantiates one user type with concrete type arguments.
  pub fn instantiate(&mut self, def_idx: usize, arg_li: Vec<Schema>) -> GenResult<usize> {
    let meta = {
      let def = &self.scan.def_li[def_idx];
      DefMeta {
        path_li: def.path_li.clone(),
        name: def.name.clone(),
        doc: def.doc.clone(),
        mod_idx: def.mod_idx,
        generic_li: def.generic_li.clone(),
        default_li: def.default_li.clone(),
        file: def.file.clone(),
        line: def.line,
      }
    };
    let mut arg_li = arg_li;
    self.pad_default_arg(&meta, &mut arg_li)?;
    let key = inst_key(&meta.path_li, &meta.name, &arg_li);
    if let Some(&idx) = self.key_map.get(&key) {
      return Ok(idx);
    }
    let path_li = meta
      .path_li
      .iter()
      .map(|s| unraw(s).to_owned())
      .collect::<Vec<_>>();
    let name = self.inst_name(&path_li, unraw(&meta.name), &arg_li, &key);
    let idx = self.inst_li.len();
    self.key_map.insert(key.clone(), idx);
    self.inst_li.push(Inst {
      key,
      name,
      path_li,
      doc: meta.doc.clone(),
      node: None,
      synthetic: false,
      def_idx: Some(def_idx),
      arg_li,
    });
    self
      .build_def(idx)
      .map_err(|e| locate(e, &meta.file, meta.line))?;
    Ok(idx)
  }

  /// Fills missing type arguments from the definition defaults.
  fn pad_default_arg(&mut self, meta: &DefMeta, arg_li: &mut Vec<Schema>) -> GenResult<()> {
    if arg_li.len() >= meta.generic_li.len() {
      return Ok(());
    }
    let mut subst = HashMap::new();
    for (pos, param) in meta.generic_li.iter().enumerate() {
      if let Some(arg) = arg_li.get(pos) {
        subst.insert(param.clone(), arg.clone());
        continue;
      }
      let Some(default) = meta.default_li.get(pos).and_then(|d| d.as_ref()) else {
        return Err(GenErr::at(
          format!(
            "type `{}` needs {} type argument(s)",
            meta.name,
            meta.generic_li.len()
          ),
          &meta.file,
          meta.line,
        ));
      };
      let arg = self.schema_of_type(meta.mod_idx, default, &subst)?;
      subst.insert(param.clone(), arg.clone());
      arg_li.push(arg);
    }
    Ok(())
  }

  /// Registers one generated-only type.
  pub fn add_synth(
    &mut self,
    route: &str,
    fn_name: &str,
    suffix: &str,
    schema: Schema,
    doc: &str,
  ) -> usize {
    let key = format!("syn/{route}/{fn_name}/{suffix}");
    if let Some(&idx) = self.key_map.get(&key) {
      return idx;
    }
    let name = format!("__{}{}{}", pascal(route), pascal(fn_name), suffix);
    let idx = self.inst_li.len();
    self.key_map.insert(key.clone(), idx);
    self.inst_li.push(Inst {
      key,
      name,
      path_li: if route == "root" {
        Vec::new()
      } else {
        vec![unraw(route).to_owned()]
      },
      doc: doc.to_owned(),
      node: Some(schema),
      synthetic: true,
      def_idx: None,
      arg_li: Vec::new(),
    });
    idx
  }

  /// Whether an instance resolves to a struct, directly decodable as one argument.
  pub fn is_struct_like(&mut self, inst_idx: usize) -> bool {
    let Some(def_idx) = self.inst_li[inst_idx].def_idx else {
      return false;
    };
    let mut cur = def_idx;
    for _ in 0..8 {
      match &self.scan.def_li[cur].body {
        DefBody::Struct(_) => return true,
        DefBody::Alias(ty) => match alias_path(ty) {
          Some(seg_li) => {
            let mod_idx = self.scan.def_li[cur].mod_idx;
            match self.scan.resolve_path(mod_idx, &seg_li) {
              Ok(TyTarget::Def(next)) => cur = next,
              _ => return false,
            }
          }
          None => return false,
        },
        DefBody::Enum(_) => return false,
      }
    }
    false
  }

  /// Picks a unique instance name.
  fn inst_name(&mut self, path_li: &[String], base: &str, arg_li: &[Schema], key: &str) -> String {
    let name = if arg_li.is_empty() {
      base.to_owned()
    } else {
      let mut slug = arg_li
        .iter()
        .map(Schema::slug)
        .collect::<Vec<_>>()
        .join("_");
      if slug.len() > 36 {
        slug = short_hash(key);
      }
      format!("{base}_{slug}")
    };
    let map_key = format!("{}/{}", path_li.join("/"), name);
    match self.name_map.get(&map_key) {
      Some(other) if other != key => format!("{name}_{}", short_hash(key)),
      _ => {
        self.name_map.insert(map_key, key.to_owned());
        name
      }
    }
  }
}

/// Builds the instance key of a definition and its arguments.
fn inst_key(path_li: &[String], name: &str, arg_li: &[Schema]) -> String {
  let mut out = String::new();
  if !path_li.is_empty() {
    out.push_str(&path_li.join("/"));
    out.push('/');
  }
  out.push_str(name);
  if !arg_li.is_empty() {
    out.push('<');
    for (idx, arg) in arg_li.iter().enumerate() {
      if idx > 0 {
        out.push(',');
      }
      arg.write_key(&mut out);
    }
    out.push('>');
  }
  out
}

/// Splits an alias body into path segments.
fn alias_path(ty: &syn::Type) -> Option<Vec<String>> {
  let Type::Path(path) = ty else {
    return None;
  };
  Some(
    path
      .path
      .segments
      .iter()
      .map(|s| s.ident.to_string())
      .collect(),
  )
}

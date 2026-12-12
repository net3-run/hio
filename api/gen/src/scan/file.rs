//! Filesystem, attribute and type-name helpers of the scanner.

use std::{
  fs,
  path::{Path, PathBuf},
};

use ihash::{HashMap, HashMapExt};
use syn::{
  Attribute, Expr, Fields, Lit, Meta, Path as SynPath, ReturnType, Token, Type, Visibility,
  parse::Parser, punctuated::Punctuated, spanned::Spanned,
};

use crate::{
  err::{GenErr, GenResult},
  model::{DefMode, FieldDef, FwKind, TyTarget},
  util::unraw,
};

/// Schema id of `()`.
pub const UNIT: u16 = 0;
/// Schema id of `bool`.
pub const BOOL: u16 = 1;
/// Schema id of `u8`.
pub const U8: u16 = 2;
/// Schema id of `i8`.
pub const I8: u16 = 3;
/// Schema id of `u16`.
pub const U16: u16 = 4;
/// Schema id of `i16`.
pub const I16: u16 = 5;
/// Schema id of `u32`.
pub const U32: u16 = 6;
/// Schema id of `i32`.
pub const I32: u16 = 7;
/// Schema id of `u64`.
pub const U64: u16 = 8;
/// Schema id of `i64`.
pub const I64: u16 = 9;
/// Schema id of `u64n`.
pub const U64N: u16 = 10;
/// Schema id of `i64n`.
pub const I64N: u16 = 11;
/// Schema id of `u128`.
pub const U128: u16 = 12;
/// Schema id of `i128`.
pub const I128: u16 = 13;
/// Schema id of `f32`.
pub const F32: u16 = 14;
/// Schema id of `f64`.
pub const F64: u16 = 15;
/// Schema id of `String` and `&str`.
pub const STR: u16 = 16;
/// Schema id of `Vec<u8>` and `&[u8]`.
pub const BYTES: u16 = 17;

/// One definition item passed to the registry.
pub struct DefSrc<'a> {
  /// Item attributes.
  pub attr_li: &'a [Attribute],
  /// Item name.
  pub ident: &'a syn::Ident,
  /// Item generics.
  pub generic: &'a syn::Generics,
  /// Struct fields, when the item is a struct.
  pub field: Option<&'a Fields>,
  /// Enum variants, when the item is an enum.
  pub variant_li: Option<&'a Punctuated<syn::Variant, Token![,]>>,
  /// Defining file.
  pub file: &'a Path,
}

/// Finds `mod.rs` or `lib.rs` inside the API directory.
pub fn root_file(api_dir: &Path) -> GenResult<PathBuf> {
  for name in ["mod.rs", "lib.rs"] {
    let path = api_dir.join(name);
    if path.is_file() {
      return Ok(path);
    }
  }
  Err(GenErr::path(api_dir, "expected mod.rs or lib.rs"))
}

/// Finds the nearest package directory above `dir`.
pub fn find_package_dir(dir: &Path) -> GenResult<PathBuf> {
  for cur in dir.ancestors() {
    let manifest = cur.join("Cargo.toml");
    if !manifest.is_file() {
      continue;
    }
    let value = read_manifest(&manifest)?;
    if value.get("package").is_some() {
      return Ok(cur.to_path_buf());
    }
  }
  Err(GenErr::path(
    dir,
    "no package Cargo.toml above the API directory",
  ))
}

/// Builds the crate-name to package-directory map of the workspace.
pub fn workspace_map(api_dir: &Path) -> GenResult<HashMap<String, PathBuf>> {
  let mut out = HashMap::new();
  let own = find_package_dir(api_dir)?;
  if let Some(name) = package_name(&own.join("Cargo.toml"))? {
    let rust_name = name.replace('-', "_");
    if rust_name != name {
      out.insert(rust_name, own.clone());
    }
    out.insert(name, own);
  }
  let Some(root) = workspace_root(api_dir) else {
    return Ok(out);
  };
  let value = read_manifest(&root.join("Cargo.toml"))?;
  let Some(member_li) = value
    .get("workspace")
    .and_then(|w| w.get("members"))
    .and_then(|m| m.as_array())
  else {
    return Ok(out);
  };
  for member in member_li {
    let Some(member) = member.as_str() else {
      continue;
    };
    // Globs would require a directory walk; the workspace lists plain paths.
    if member.contains('*') {
      continue;
    }
    let dir = root.join(member);
    let manifest = dir.join("Cargo.toml");
    if !manifest.is_file() {
      continue;
    }
    if let Some(name) = package_name(&manifest)? {
      let rust_name = name.replace('-', "_");
      if rust_name != name {
        out.insert(rust_name, dir.clone());
      }
      out.insert(name, dir);
    }
  }
  Ok(out)
}

/// Reads and parses one manifest.
fn read_manifest(manifest: &Path) -> GenResult<toml::Value> {
  let text = fs::read_to_string(manifest).map_err(|e| GenErr::path(manifest, e))?;
  toml::from_str(&text).map_err(|e| GenErr::path(manifest, e))
}

/// Reads the package name of one manifest.
fn package_name(manifest: &Path) -> GenResult<Option<String>> {
  let value = read_manifest(manifest)?;
  Ok(
    value
      .get("package")
      .and_then(|p| p.get("name"))
      .and_then(|n| n.as_str())
      .map(str::to_owned),
  )
}

/// Finds the workspace root above `dir`.
fn workspace_root(dir: &Path) -> Option<PathBuf> {
  for cur in dir.ancestors() {
    let manifest = cur.join("Cargo.toml");
    let Ok(text) = fs::read_to_string(&manifest) else {
      continue;
    };
    let Ok(value) = toml::from_str::<toml::Value>(&text) else {
      continue;
    };
    if value.get("workspace").is_some() {
      return Some(cur.to_path_buf());
    }
  }
  None
}

/// Path of `dir` under `base`, split into components.
pub fn relative_seg(dir: &Path, base: &Path) -> Option<Vec<String>> {
  let rel = dir.strip_prefix(base).ok()?;
  Some(
    rel
      .components()
      .map(|c| c.as_os_str().to_string_lossy().into_owned())
      .filter(|s| !s.is_empty())
      .collect(),
  )
}

/// Module and `#[path]` directories of one source file.
///
/// A `mod.rs`, `lib.rs` or `main.rs` hosts its children in the same directory.
/// A named file such as `src/foo.rs` hosts children in `src/foo/`, while
/// `#[path]` stays relative to `src/`.
pub fn module_dir(file: &Path) -> (PathBuf, PathBuf) {
  let parent = file.parent().unwrap_or(file);
  match file.file_name().and_then(|s| s.to_str()) {
    Some("mod.rs" | "lib.rs" | "main.rs") => (parent.to_path_buf(), parent.to_path_buf()),
    _ => {
      let stem = file
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
      (parent.join(stem), parent.to_path_buf())
    }
  }
}

/// Resolves one `mod` declaration to its backing file.
pub fn module_file(
  mod_dir: &Path,
  path_dir: &Path,
  name: &str,
  attr_li: &[Attribute],
) -> GenResult<PathBuf> {
  if let Some(path) = path_attr(attr_li) {
    let file = path_dir.join(path);
    if file.is_file() {
      return Ok(file);
    }
  }
  let bare = unraw(name);
  let file = mod_dir.join(format!("{bare}.rs"));
  if file.is_file() {
    return Ok(file);
  }
  let dir_file = mod_dir.join(bare).join("mod.rs");
  if dir_file.is_file() {
    return Ok(dir_file);
  }
  Err(GenErr::at(
    format!("cannot find source file of module `{name}`"),
    mod_dir,
    1,
  ))
}

/// Reads `#[path = "..."]`.
fn path_attr(attr_li: &[Attribute]) -> Option<String> {
  for attr in attr_li {
    if !attr.path().is_ident("path") {
      continue;
    }
    if let Meta::NameValue(nv) = &attr.meta
      && let Expr::Lit(lit) = &nv.value
      && let Lit::Str(text) = &lit.lit
    {
      return Some(text.value());
    }
  }
  None
}

/// Collects doc comments into one string.
pub fn doc_of(attr_li: &[Attribute]) -> String {
  let mut line_li = Vec::new();
  for attr in attr_li {
    if !attr.path().is_ident("doc") {
      continue;
    }
    if let Meta::NameValue(nv) = &attr.meta
      && let Expr::Lit(lit) = &nv.value
      && let Lit::Str(text) = &lit.lit
    {
      let text = text.value();
      line_li.push(text.strip_prefix(' ').unwrap_or(&text).to_owned());
    }
  }
  line_li.join("\n")
}

/// Collects `#[derive(...)]` names.
pub fn derive_li(attr_li: &[Attribute]) -> Vec<String> {
  let mut out = Vec::new();
  let parser = Punctuated::<SynPath, Token![,]>::parse_terminated;
  for attr in attr_li {
    if !attr.path().is_ident("derive") {
      continue;
    }
    let Meta::List(list) = &attr.meta else {
      continue;
    };
    let Ok(path_li) = parser.parse2(list.tokens.clone()) else {
      continue;
    };
    for path in path_li {
      if let Some(last) = path.segments.last() {
        out.push(last.ident.to_string());
      }
    }
  }
  out
}

/// Parses the fields of a struct or variant.
pub fn field_def_li(field_li: &Fields, file: &Path) -> GenResult<Vec<FieldDef>> {
  let field_pair_li: Vec<(Option<String>, &syn::Field)> = match field_li {
    Fields::Named(named) => named
      .named
      .iter()
      .map(|f| (f.ident.as_ref().map(ToString::to_string), f))
      .collect(),
    Fields::Unnamed(unnamed) => unnamed.unnamed.iter().map(|f| (None, f)).collect(),
    Fields::Unit => Vec::new(),
  };
  let mut out = Vec::new();
  for (name, field) in field_pair_li {
    let mut skip = false;
    let mut default = DefMode::None;
    let mut default_expr = None;
    for attr in &field.attrs {
      if !attr.path().is_ident("icode") {
        continue;
      }
      attr
        .parse_nested_meta(|meta| {
          if meta.path.is_ident("skip") {
            skip = true;
            return Ok(());
          }
          if meta.path.is_ident("default") {
            if meta.input.peek(Token![=]) {
              let val: Expr = meta.value()?.parse()?;
              default_expr = Some(val);
            } else {
              default = DefMode::Std;
            }
            return Ok(());
          }
          Err(meta.error("expected `skip`, `default`, or `default = ...`"))
        })
        .map_err(|e| GenErr::at(e, file, span_line(attr.span())))?;
    }
    out.push(FieldDef {
      name,
      ty: field.ty.clone(),
      doc: doc_of(&field.attrs),
      skip,
      default,
      default_expr,
      line: span_line(field.span()),
    });
  }
  Ok(out)
}

/// Schema id of a primitive type name.
pub fn prim_id(name: &str) -> Option<u16> {
  Some(match name {
    "bool" => BOOL,
    "u8" => U8,
    "i8" => I8,
    "u16" => U16,
    "i16" => I16,
    "u32" => U32,
    "i32" => I32,
    "u64" | "usize" => U64,
    "i64" | "isize" => I64,
    "u128" => U128,
    "i128" => I128,
    "f32" => F32,
    "f64" => F64,
    "String" | "str" => STR,
    "char" => U32,
    "NonZeroU8" => U8,
    "NonZeroI8" => I8,
    "NonZeroU16" => U16,
    "NonZeroI16" => I16,
    "NonZeroU32" => U32,
    "NonZeroI32" => I32,
    "NonZeroU64" => U64,
    "NonZeroI64" => I64,
    "NonZeroU128" => U128,
    "NonZeroI128" => I128,
    "()" => UNIT,
    _ => return None,
  })
}

/// Builtin container target of a type name.
pub fn builtin_kind(name: &str) -> Option<TyTarget> {
  Some(match name {
    "Vec" | "VecDeque" | "BTreeSet" => TyTarget::Vec,
    "Option" => TyTarget::Option,
    "Result" => TyTarget::Result,
    "BTreeMap" => TyTarget::Map,
    "Box" | "Rc" | "Arc" => TyTarget::Deref,
    "Cow" => TyTarget::Cow,
    "PhantomData" => TyTarget::Phantom,
    "unit" => TyTarget::Prim(UNIT),
    _ => return None,
  })
}

/// Framework type target of a type name.
pub fn fw_kind(name: &str) -> Option<FwKind> {
  Some(match name {
    "Ctx" => FwKind::Ctx,
    "SetCookie" => FwKind::SetCookie,
    "SetHeader" => FwKind::SetHeader,
    "StreamTx" => FwKind::StreamTx,
    "Ext" => FwKind::Ext,
    "State" => FwKind::State,
    _ => return None,
  })
}

/// Whether an item carries a conditional-compilation attribute.
pub fn has_cfg(attr_li: &[Attribute]) -> bool {
  attr_li
    .iter()
    .any(|attr| attr.path().is_ident("cfg") || attr.path().is_ident("cfg_attr"))
}

/// Whether an item is public.
pub fn is_pub(vis: &Visibility) -> bool {
  matches!(vis, Visibility::Public(_))
}

/// Line of one span.
pub fn span_line(span: proc_macro2::Span) -> usize {
  span.start().line
}

/// Parameter pattern and type of one input.
pub fn pat_type(input: &syn::PatType) -> (&syn::Pat, &Type) {
  (&input.pat, &input.ty)
}

/// Declared return type.
pub fn ret_type(ret: &ReturnType) -> Option<&Type> {
  match ret {
    ReturnType::Default => None,
    ReturnType::Type(_, ty) => Some(ty),
  }
}

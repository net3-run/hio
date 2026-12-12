//! Parsed source model shared by the scanner and both emitters.

use std::path::PathBuf;

use syn::{Attribute, Expr, Type};

/// How a defaulted field recovers a missing value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefMode {
  /// No default.
  None,
  /// `#[icode(default)]`, uses `Default::default()`.
  Std,
}

/// One struct or enum field.
#[derive(Clone)]
pub struct FieldDef {
  /// Named field, or `None` for a tuple field.
  pub name: Option<String>,
  /// Declared type.
  pub ty: Type,
  /// Documentation comment.
  pub doc: String,
  /// `#[icode(skip)]`.
  pub skip: bool,
  /// `#[icode(default)]`.
  pub default: DefMode,
  /// Literal `#[icode(default = ...)]` value.
  pub default_expr: Option<Expr>,
  /// Source line of the field.
  pub line: usize,
}

/// One enum variant.
#[derive(Clone)]
pub struct VariantDef {
  /// Variant name.
  pub name: String,
  /// Variant fields in declaration order.
  pub field_li: Vec<FieldDef>,
  /// Documentation comment.
  pub doc: String,
  /// Whether `#[default]` selects this variant.
  pub default: bool,
}

/// Body of one reachable type definition.
#[derive(Clone)]
pub enum DefBody {
  /// A struct, named or positional.
  Struct(Vec<FieldDef>),
  /// An enum.
  Enum(Vec<VariantDef>),
  /// A `type` alias, expanded at use sites.
  Alias(Box<Type>),
}

/// One type definition found in the scanned source.
#[derive(Clone)]
pub struct Def {
  /// Name as written.
  pub name: String,
  /// Defining module index.
  pub mod_idx: usize,
  /// Canonical module path segments.
  pub path_li: Vec<String>,
  /// Defining file.
  pub file: PathBuf,
  /// Line of the item name.
  pub line: usize,
  /// Documentation comment.
  pub doc: String,
  /// Type parameter names.
  pub generic_li: Vec<String>,
  /// Type parameter defaults.
  pub default_li: Vec<Option<Type>>,
  /// Container attributes.
  pub attr_li: Vec<Attribute>,
  /// Names listed by `#[derive(...)]`.
  pub derive_li: Vec<String>,
  /// Body.
  pub body: DefBody,
}

/// One public async business function.
#[derive(Clone)]
pub struct FnDef {
  /// Function name.
  pub name: String,
  /// Defining module index.
  pub mod_idx: usize,
  /// Route group, the enclosing public module name.
  pub route: String,
  /// Full parameter list.
  pub input_li: Vec<syn::PatType>,
  /// Declared return type.
  pub ret: syn::ReturnType,
  /// Documentation comment.
  pub doc: String,
  /// Source file.
  pub file: PathBuf,
  /// Line of the function name.
  pub line: usize,
}

/// One `use` binding.
pub struct UseDecl {
  /// Local name.
  pub alias: String,
  /// Target path as written.
  pub path: Vec<String>,
}

/// One parsed module.
pub struct ModuleNode {
  /// Canonical module path segments.
  pub path_li: Vec<String>,
  /// Root module of the crate this module belongs to.
  pub crate_root: usize,
  /// Parent module.
  pub parent: Option<usize>,
  /// Source file.
  pub file: PathBuf,
  /// Documentation comment.
  pub doc: String,
  /// Types defined directly here.
  pub def_map: ihash::HashMap<String, usize>,
  /// Explicit imports.
  pub use_li: Vec<UseDecl>,
  /// Glob imports.
  pub glob_li: Vec<Vec<String>>,
  /// Direct child modules.
  pub mod_map: ihash::HashMap<String, usize>,
  /// Public async functions directly here.
  pub fn_li: Vec<usize>,
}

/// Framework argument kinds recognized in a business signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FwKind {
  /// `Ctx` or `&Ctx`.
  Ctx,
  /// `SetCookie`.
  SetCookie,
  /// `SetHeader`.
  SetHeader,
  /// `StreamTx<T>`.
  StreamTx,
  /// `Ext<T>`.
  Ext,
  /// `State`, used in expressions but never in a schema.
  State,
}

/// Resolved type target.
pub enum TyTarget {
  /// Wire primitive schema id.
  Prim(u16),
  /// `Vec<T>` and sequence-like containers.
  Vec,
  /// `Option<T>`.
  Option,
  /// Wire `Result<T, E>`.
  Result,
  /// Framework `hio_api_core::Result<T, E = ()>` return type.
  ApiResult,
  /// Map container.
  Map,
  /// Transparent wrapper such as `Box`, `Rc`, `Arc` or `&`.
  Deref,
  /// `Cow<str>` and `Cow<[u8]>`.
  Cow,
  /// `PhantomData<T>`, zero bytes.
  Phantom,
  /// User-defined type with its index.
  Def(usize),
  /// Framework type.
  Fw(FwKind),
  /// Named module instead of a type.
  Module(usize),
  /// Unknown or unsupported target.
  Unknown,
}

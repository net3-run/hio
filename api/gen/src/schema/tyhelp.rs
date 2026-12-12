//! Type-shape helpers shared by schema building and code generation.

use std::path::Path as FsPath;

use quote::ToTokens;
use syn::{Expr, GenericArgument, Lit, Path, PathArguments, Type, UnOp, spanned::Spanned};

use super::DefVal;
use crate::{
  err::{GenErr, GenResult},
  model::FwKind,
  scan::{prim_id, span_line},
};

/// Schema primitive name.
pub fn prim_name(id: u16) -> &'static str {
  const NAME_LI: [&str; 18] = [
    "unit", "bool", "u8", "i8", "u16", "i16", "u32", "i32", "u64", "i64", "u64n", "i64n", "u128",
    "i128", "f32", "f64", "str", "bytes",
  ];
  NAME_LI[usize::from(id)]
}

/// Type arguments of one path.
pub fn type_arg_li(path: &Path) -> Vec<&Type> {
  let Some(last) = path.segments.last() else {
    return Vec::new();
  };
  let PathArguments::AngleBracketed(args) = &last.arguments else {
    return Vec::new();
  };
  args
    .args
    .iter()
    .filter_map(|arg| match arg {
      GenericArgument::Type(ty) => Some(ty),
      _ => None,
    })
    .collect()
}

/// Type arguments of one type path.
pub fn type_arg_li_path(ty: &Type) -> Vec<&Type> {
  match ty {
    Type::Path(path) if path.qself.is_none() => type_arg_li(&path.path),
    _ => Vec::new(),
  }
}

/// Path segments of one type path.
pub fn type_seg_li(ty: &Type) -> Option<Vec<String>> {
  let Type::Path(path) = ty else {
    return None;
  };
  if path.qself.is_some() {
    return None;
  }
  Some(
    path
      .path
      .segments
      .iter()
      .map(|s| s.ident.to_string())
      .collect(),
  )
}

/// Whether a type is `str`.
pub fn is_str(ty: &Type) -> bool {
  matches!(ty, Type::Path(path) if path.qself.is_none() && path.path.is_ident("str"))
}

/// Whether a type is `u8`.
pub fn is_u8(ty: &Type) -> bool {
  matches!(ty, Type::Path(path) if path.qself.is_none() && path.path.is_ident("u8"))
}

/// Whether a type is `[u8]`.
pub fn is_u8_slice(ty: &Type) -> bool {
  matches!(ty, Type::Slice(slice) if is_u8(&slice.elem))
}

/// Whether a type is `&[u8]`.
pub fn is_byte_slice(ty: &Type) -> bool {
  matches!(ty, Type::Reference(reference) if is_u8_slice(&reference.elem))
}

/// Parses a fixed array length.
pub fn array_len(expr: &Expr) -> GenResult<usize> {
  let Expr::Lit(lit) = expr else {
    return Err(GenErr::new("array length must be an integer literal"));
  };
  let Lit::Int(int) = &lit.lit else {
    return Err(GenErr::new("array length must be an integer literal"));
  };
  int
    .base10_parse::<usize>()
    .map_err(|_| GenErr::new("array length is out of range"))
}

/// Returns the primitive id of a type alias body.
pub fn underlying_prim(ty: &Type) -> Option<u16> {
  let Type::Path(path) = ty else {
    return None;
  };
  prim_id(path.path.segments.last()?.ident.to_string().as_str())
}

/// Parses the container-level `#[icode(...)]` attributes.
///
/// Accepts `crate = ...` and a bare `default`, matching `icode_derive`.
pub fn container_default(attr_li: &[syn::Attribute], file: &FsPath) -> GenResult<bool> {
  let mut all = false;
  for attr in attr_li {
    if !attr.path().is_ident("icode") {
      continue;
    }
    attr
      .parse_nested_meta(|meta| {
        if meta.path.is_ident("default") && !meta.input.peek(syn::Token![=]) {
          all = true;
          return Ok(());
        }
        if meta.path.is_ident("crate") {
          let _: Path = meta.value()?.parse()?;
          return Ok(());
        }
        Err(meta.error("expected `crate = ...` or `default`"))
      })
      .map_err(|e| GenErr::at(e, file, span_line(attr.span())))?;
  }
  Ok(all)
}

/// Parses a literal `#[icode(default = ...)]` value.
pub fn literal_default(expr: &Expr) -> Result<DefVal, String> {
  match expr {
    Expr::Lit(lit) => match &lit.lit {
      Lit::Bool(v) => Ok(DefVal::Bool(v.value)),
      Lit::Int(v) => Ok(DefVal::Num(v.base10_digits().to_owned())),
      Lit::Float(v) => Ok(DefVal::Num(v.base10_digits().to_owned())),
      Lit::Str(v) => Ok(DefVal::Str(v.value())),
      Lit::ByteStr(v) => Ok(DefVal::ByteList(v.value())),
      Lit::Byte(v) => Ok(DefVal::Num(v.value().to_string())),
      Lit::Char(v) => Ok(DefVal::Num((v.value() as u32).to_string())),
      _ => Err("unsupported default literal".to_owned()),
    },
    Expr::Unary(unary) => {
      if !matches!(unary.op, UnOp::Neg(_)) {
        return Err("unsupported default expression".to_owned());
      }
      let Expr::Lit(lit) = &*unary.expr else {
        return Err("unsupported default expression".to_owned());
      };
      match &lit.lit {
        Lit::Int(v) => Ok(DefVal::Num(format!("-{}", v.base10_digits()))),
        Lit::Float(v) => Ok(DefVal::Num(format!("-{}", v.base10_digits()))),
        _ => Err("unsupported default expression".to_owned()),
      }
    }
    Expr::Array(array) => {
      let mut out = Vec::with_capacity(array.elems.len());
      for elem in &array.elems {
        out.push(literal_default(elem)?);
      }
      Ok(DefVal::Arr(out))
    }
    Expr::Repeat(repeat) => {
      let val = literal_default(&repeat.expr)?;
      let len = array_len(&repeat.len).map_err(|e| e.to_string())?;
      Ok(DefVal::Repeat(Box::new(val), len))
    }
    Expr::Tuple(tuple) => {
      let mut out = Vec::with_capacity(tuple.elems.len());
      for elem in &tuple.elems {
        out.push(literal_default(elem)?);
      }
      Ok(DefVal::Arr(out))
    }
    Expr::Paren(paren) => literal_default(&paren.expr),
    Expr::Group(group) => literal_default(&group.expr),
    Expr::Path(path) if path.path.is_ident("None") => Ok(DefVal::Unit),
    _ => Err(
      "default value must be a literal; complex expressions cannot be evaluated statically"
        .to_owned(),
    ),
  }
}

/// User-facing name of a framework kind.
pub fn fw_name(kind: FwKind) -> &'static str {
  match kind {
    FwKind::Ctx => "Ctx",
    FwKind::SetCookie => "SetCookie",
    FwKind::SetHeader => "SetHeader",
    FwKind::StreamTx => "StreamTx",
    FwKind::Ext => "Ext",
    FwKind::State => "State",
  }
}

/// Renders a primitive type path.
pub fn render_prim_path(seg_li: &[String]) -> String {
  let name = seg_li.last().expect("a type path has a segment").as_str();
  match name {
    "NonZeroU8" | "NonZeroI8" | "NonZeroU16" | "NonZeroI16" | "NonZeroU32" | "NonZeroI32"
    | "NonZeroU64" | "NonZeroI64" | "NonZeroU128" | "NonZeroI128" => {
      format!("::core::num::{name}")
    }
    _ => name.to_owned(),
  }
}

/// Joins rendered generic arguments.
pub fn join_arg(arg_li: &[String]) -> String {
  arg_li.join(", ")
}

/// Renders one path for an error message.
pub fn render_path(seg_li: &[String]) -> String {
  seg_li.join("::")
}

/// Renders one type as Rust tokens.
pub fn render_type(ty: &Type) -> String {
  ty.to_token_stream().to_string()
}

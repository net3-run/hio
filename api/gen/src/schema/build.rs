//! Schema conversion from Rust types and default-value computation.

use std::path::Path;

use ihash::{HashMap, HashMapExt, HashSet, HashSetExt};
use quote::ToTokens;
use syn::{GenericArgument, PathArguments, Type};

use super::{
  DefVal, FieldIr, ImportSet, Schema, SchemaDb, VarIr, enum_is_unit,
  tyhelp::{
    array_len, container_default, fw_name, is_str, is_u8, is_u8_slice, join_arg, literal_default,
    render_path, render_prim_path, render_type, type_arg_li, underlying_prim,
  },
};
use crate::{
  err::{GenErr, GenResult},
  model::{Def, DefBody, DefMode, FieldDef, TyTarget, VariantDef},
  scan::{BOOL, BYTES, I64, I64N, I128, STR, U8, U64, U64N, U128, UNIT},
};

impl SchemaDb {
  /// Builds the body of one user type instance.
  pub(super) fn build_def(&mut self, idx: usize) -> GenResult<()> {
    let def_idx = self.inst_li[idx]
      .def_idx
      .ok_or_else(|| GenErr::new("internal: missing definition index"))?;
    let arg_li = self.inst_li[idx].arg_li.clone();
    let def = self.scan.def_li[def_idx].clone();
    let mut subst = HashMap::new();
    for (pos, name) in def.generic_li.iter().enumerate() {
      let Some(arg) = arg_li.get(pos).cloned() else {
        return Err(GenErr::at(
          format!(
            "type `{}` needs {} type argument(s)",
            def.name,
            def.generic_li.len()
          ),
          &def.file,
          def.line,
        ));
      };
      subst.insert(name.clone(), arg);
    }
    if matches!(def.body, DefBody::Struct(_) | DefBody::Enum(_)) {
      let has_enc = def.derive_li.iter().any(|d| d == "Encode");
      let has_dec = def.derive_li.iter().any(|d| d == "Decode");
      if !has_enc || !has_dec {
        let missing = match (has_enc, has_dec) {
          (false, true) => "Encode",
          (true, false) => "Decode",
          _ => "Encode and Decode",
        };
        return Err(GenErr::at(
          format!(
            "type `{}` is reachable from an API but missing `#[derive({missing})]`",
            def.name
          ),
          &def.file,
          def.line,
        ));
      }
    }
    let schema = match def.body.clone() {
      DefBody::Alias(ty) => self.schema_of_type(def.mod_idx, &ty, &subst)?,
      DefBody::Struct(field_li) => {
        let all_default = container_default(&def.attr_li, &def.file)?;
        self.build_struct(def.mod_idx, &field_li, &subst, &def, all_default)?
      }
      DefBody::Enum(variant_li) => {
        if container_default(&def.attr_li, &def.file)? {
          return Err(GenErr::at(
            "#[icode(default)] on container is only supported for structs",
            &def.file,
            def.line,
          ));
        }
        let mut var_li = Vec::with_capacity(variant_li.len());
        for variant in &variant_li {
          var_li.push(self.build_variant(def.mod_idx, variant, &subst)?);
        }
        Schema::Enum(var_li)
      }
    };
    self.inst_li[idx].node = Some(schema);
    Ok(())
  }

  /// Builds one struct schema.
  fn build_struct(
    &mut self,
    mod_idx: usize,
    field_li: &[FieldDef],
    subst: &HashMap<String, Schema>,
    def: &Def,
    all_default: bool,
  ) -> GenResult<Schema> {
    let mut out = Vec::new();
    let mut seen_default = false;
    for field in field_li {
      if field.skip {
        continue;
      }
      let explicit = field.default != DefMode::None || field.default_expr.is_some();
      let has_default = explicit || all_default;
      if !has_default && seen_default {
        return Err(GenErr::at(
          format!(
            "field `{}` follows a defaulted field but is not marked `#[icode(default)]`",
            field.name.as_deref().unwrap_or("_")
          ),
          &def.file,
          field.line,
        ));
      }
      seen_default |= has_default;
      let mut schema = self.schema_of_type(mod_idx, &field.ty, subst)?;
      if all_default && !explicit {
        let val = self.std_default(&schema, (&def.file, field.line), 0)?;
        schema = Schema::Def(Box::new(schema), val);
      } else {
        schema = self.field_default(schema, field, def)?;
      }
      out.push(FieldIr {
        name: field.name.clone(),
        doc: field.doc.clone(),
        schema,
      });
    }
    Ok(Schema::Struct(out))
  }

  /// Builds one enum variant.
  fn build_variant(
    &mut self,
    mod_idx: usize,
    variant: &VariantDef,
    subst: &HashMap<String, Schema>,
  ) -> GenResult<VarIr> {
    let mut field_li = Vec::new();
    for field in &variant.field_li {
      if field.skip {
        continue;
      }
      // Variant defaults are rejected while scanning; no default applies here.
      let schema = self.schema_of_type(mod_idx, &field.ty, subst)?;
      field_li.push(FieldIr {
        name: field.name.clone(),
        doc: field.doc.clone(),
        schema,
      });
    }
    Ok(VarIr {
      name: variant.name.clone(),
      doc: variant.doc.clone(),
      field_li,
      default: variant.default,
    })
  }

  /// Applies `#[icode(default)]` or a literal default to one field.
  fn field_default(&mut self, schema: Schema, field: &FieldDef, def: &Def) -> GenResult<Schema> {
    if let Some(expr) = &field.default_expr {
      let val = literal_default(expr).map_err(|msg| {
        GenErr::at(
          format!("field `{}`: {msg}", field.name.as_deref().unwrap_or("_")),
          &def.file,
          field.line,
        )
      })?;
      return Ok(Schema::Def(Box::new(schema), val));
    }
    if field.default == DefMode::Std {
      let val = self.std_default(&schema, (&def.file, field.line), 0)?;
      return Ok(Schema::Def(Box::new(schema), val));
    }
    Ok(schema)
  }

  /// Computes the JS value of `Default::default()` for one schema.
  ///
  /// `loc` names the field that carries `#[icode(default)]`. A type whose
  /// `Default` cannot be reproduced statically is rejected instead of guessing.
  fn std_default(&self, schema: &Schema, loc: (&Path, usize), depth: usize) -> GenResult<DefVal> {
    if depth > 12 {
      return Err(GenErr::at(
        "default value recursion is too deep",
        loc.0,
        loc.1,
      ));
    }
    Ok(match schema {
      Schema::Prim(id) => match *id {
        UNIT => DefVal::Unit,
        BOOL => DefVal::Bool(false),
        STR => DefVal::Str(String::new()),
        BYTES => DefVal::ByteList(Vec::new()),
        U64N | I64N | U128 | I128 => DefVal::Big("0".to_owned()),
        _ => DefVal::Num("0".to_owned()),
      },
      Schema::Ref(key) => {
        let idx = self
          .key_map
          .get(key)
          .copied()
          .ok_or_else(|| GenErr::new(format!("unknown type reference `{key}`")))?;
        let node = self.inst_li[idx]
          .node
          .clone()
          .ok_or_else(|| GenErr::new(format!("type `{key}` is still building")))?;
        if matches!(node, Schema::Struct(_) | Schema::Enum(_)) && !self.derives_default(idx) {
          let name = key.rsplit('/').next().unwrap_or(key);
          return Err(GenErr::at(
            format!(
              "type `{name}` is used by a `#[icode(default)]` field but does not derive `Default`; add `#[derive(Default)]` or use `#[icode(default = ...)]`"
            ),
            loc.0,
            loc.1,
          ));
        }
        self.std_default(&node, loc, depth + 1)?
      }
      Schema::Vec(_) | Schema::Map(..) => DefVal::Arr(Vec::new()),
      Schema::Opt(_) => DefVal::Unit,
      Schema::Res(..) => {
        return Err(GenErr::at(
          "`Result` has no `Default`; use a literal default or `Option`",
          loc.0,
          loc.1,
        ));
      }
      Schema::Tuple(item_li) => {
        let mut out = Vec::with_capacity(item_li.len());
        for item in item_li {
          out.push(self.std_default(item, loc, depth + 1)?);
        }
        DefVal::Arr(out)
      }
      Schema::Arr(inner, len) => {
        let val = self.std_default(inner, loc, depth + 1)?;
        DefVal::Repeat(Box::new(val), *len)
      }
      // A field's literal default is not part of the enclosing `Default::default()`.
      Schema::Def(inner, _) => self.std_default(inner, loc, depth + 1)?,
      Schema::Struct(field_li) => {
        let mut out = Vec::with_capacity(field_li.len());
        for field in field_li {
          out.push(self.std_default(&field.schema, loc, depth + 1)?);
        }
        DefVal::Arr(out)
      }
      Schema::Enum(var_li) => {
        let mut def_li = var_li.iter().enumerate().filter(|(_, v)| v.default);
        let (Some((idx, _)), None) = (def_li.next(), def_li.next()) else {
          return Err(GenErr::at(
            "an enum used by a `#[icode(default)]` field must mark exactly one variant `#[default]`",
            loc.0,
            loc.1,
          ));
        };
        // `#[derive(Default)]` only accepts `#[default]` on a unit variant, so
        // the default variant has no fields; a mixed enum still uses the
        // tagged array shape shared with `js::node`.
        if enum_is_unit(var_li) {
          DefVal::Num(idx.to_string())
        } else {
          DefVal::Arr(vec![DefVal::Num(idx.to_string())])
        }
      }
    })
  }

  /// Whether one referenced instance derives `Default`.
  fn derives_default(&self, idx: usize) -> bool {
    let Some(def_idx) = self.inst_li[idx].def_idx else {
      return false;
    };
    self.scan.def_li[def_idx]
      .derive_li
      .iter()
      .any(|d| d == "Default")
  }

  /// Converts one Rust type to its wire schema.
  pub fn schema_of_type(
    &mut self,
    mod_idx: usize,
    ty: &Type,
    subst: &HashMap<String, Schema>,
  ) -> GenResult<Schema> {
    match ty {
      Type::Reference(reference) => {
        if is_str(&reference.elem) {
          return Ok(Schema::Prim(STR));
        }
        if is_u8_slice(&reference.elem) {
          return Ok(Schema::Prim(BYTES));
        }
        self.schema_of_type(mod_idx, &reference.elem, subst)
      }
      Type::Slice(slice) => {
        if is_u8(&slice.elem) {
          Ok(Schema::Prim(BYTES))
        } else {
          Ok(Schema::Vec(Box::new(self.schema_of_type(
            mod_idx,
            &slice.elem,
            subst,
          )?)))
        }
      }
      Type::Array(array) => {
        let len = array_len(&array.len)?;
        Ok(Schema::Arr(
          Box::new(self.schema_of_type(mod_idx, &array.elem, subst)?),
          len,
        ))
      }
      Type::Tuple(tuple) => {
        if tuple.elems.is_empty() {
          return Ok(Schema::Prim(UNIT));
        }
        let mut item_li = Vec::with_capacity(tuple.elems.len());
        for elem in &tuple.elems {
          item_li.push(self.schema_of_type(mod_idx, elem, subst)?);
        }
        Ok(Schema::Tuple(item_li))
      }
      Type::Paren(paren) => self.schema_of_type(mod_idx, &paren.elem, subst),
      Type::Group(group) => self.schema_of_type(mod_idx, &group.elem, subst),
      Type::Path(path) => {
        if path.qself.is_some() {
          return Err(GenErr::new("qualified self types are not supported"));
        }
        let seg_li = path
          .path
          .segments
          .iter()
          .map(|s| s.ident.to_string())
          .collect::<Vec<_>>();
        if seg_li.len() == 1
          && let Some(schema) = subst.get(&seg_li[0])
        {
          return Ok(schema.clone());
        }
        let target = self.scan.resolve_path(mod_idx, &seg_li)?;
        let arg_li = type_arg_li(&path.path);
        let last = seg_li.last().cloned().unwrap_or_default();
        match target {
          TyTarget::Prim(id) => Ok(Schema::Prim(self.prim_bigint(&last, id)?)),
          TyTarget::Def(def_idx) => {
            if self.scan.is_bigint(&self.scan.def_li[def_idx].name) {
              return self.bigint_alias(def_idx);
            }
            let mut schema_arg_li = Vec::with_capacity(arg_li.len());
            for arg in arg_li {
              schema_arg_li.push(self.schema_of_type(mod_idx, arg, subst)?);
            }
            let inst = self.instantiate(def_idx, schema_arg_li)?;
            Ok(Schema::Ref(self.inst_li[inst].key.clone()))
          }
          TyTarget::Vec => {
            let inner = self.one_arg(mod_idx, &arg_li, subst, "Vec")?;
            if matches!(inner, Schema::Prim(U8)) {
              Ok(Schema::Prim(BYTES))
            } else {
              Ok(Schema::Vec(Box::new(inner)))
            }
          }
          TyTarget::Option => Ok(Schema::Opt(Box::new(
            self.one_arg(mod_idx, &arg_li, subst, "Option")?,
          ))),
          TyTarget::Result => {
            if arg_li.len() != 2 {
              return Err(GenErr::new(
                "`core::result::Result` needs exactly two type arguments",
              ));
            }
            let ok = self.schema_of_type(mod_idx, arg_li[0], subst)?;
            let err = self.schema_of_type(mod_idx, arg_li[1], subst)?;
            Ok(Schema::Res(Box::new(ok), Box::new(err)))
          }
          TyTarget::ApiResult => Err(GenErr::new(
            "`hio_api_core::Result` is a function return type, not a wire type; use `core::result::Result<T, E>`",
          )),
          TyTarget::Map => {
            let (key, val) = self.two_arg(mod_idx, &arg_li, subst, "Map")?;
            Ok(Schema::Map(Box::new(key), Box::new(val)))
          }
          TyTarget::Deref => Ok(self.one_arg(mod_idx, &arg_li, subst, "Box")?),
          TyTarget::Cow => {
            let Some(arg) = arg_li.first() else {
              return Err(GenErr::new("Cow needs a type argument"));
            };
            if is_str(arg) {
              Ok(Schema::Prim(STR))
            } else if is_u8_slice(arg) {
              Ok(Schema::Prim(BYTES))
            } else {
              self.schema_of_type(mod_idx, arg, subst)
            }
          }
          TyTarget::Phantom => Ok(Schema::Prim(UNIT)),
          TyTarget::Fw(kind) => Err(GenErr::new(format!(
            "framework type `{}` is not allowed in a wire schema",
            fw_name(kind)
          ))),
          TyTarget::Module(_) | TyTarget::Unknown => {
            if matches!(last.as_str(), "HashMap" | "HashSet") {
              return Err(GenErr::new(format!(
                "`{last}` is not supported by icode; use `BTreeMap` or `BTreeSet`"
              )));
            }
            Err(GenErr::new(format!(
              "cannot resolve type `{}`",
              render_path(&seg_li)
            )))
          }
        }
      }
      _ => Err(GenErr::new(format!(
        "unsupported Rust type `{}`",
        render_type(ty)
      ))),
    }
  }

  /// Maps a `--bigint-type` alias to `u64n` or `i64n`.
  fn bigint_alias(&self, def_idx: usize) -> GenResult<Schema> {
    let def = &self.scan.def_li[def_idx];
    let DefBody::Alias(ty) = &def.body else {
      return Err(GenErr::at(
        format!("`--bigint-type {}` must name a type alias", def.name),
        &def.file,
        def.line,
      ));
    };
    let Some(id) = underlying_prim(ty) else {
      return Err(GenErr::at(
        format!("`--bigint-type {}` must alias `u64` or `i64`", def.name),
        &def.file,
        def.line,
      ));
    };
    match id {
      U64 => Ok(Schema::Prim(U64N)),
      I64 => Ok(Schema::Prim(I64N)),
      _ => Err(GenErr::at(
        format!("`--bigint-type {}` must alias `u64` or `i64`", def.name),
        &def.file,
        def.line,
      )),
    }
  }

  /// Applies the bigint mapping to a primitive name.
  fn prim_bigint(&self, name: &str, id: u16) -> GenResult<u16> {
    if !self.scan.is_bigint(name) {
      return Ok(id);
    }
    match id {
      U64 => Ok(U64N),
      I64 => Ok(I64N),
      _ => Err(GenErr::new(format!(
        "`--bigint-type {name}` must alias `u64` or `i64`"
      ))),
    }
  }

  /// Converts the first type argument.
  fn one_arg(
    &mut self,
    mod_idx: usize,
    arg_li: &[&Type],
    subst: &HashMap<String, Schema>,
    name: &str,
  ) -> GenResult<Schema> {
    let Some(arg) = arg_li.first() else {
      return Err(GenErr::new(format!("`{name}` needs a type argument")));
    };
    self.schema_of_type(mod_idx, arg, subst)
  }

  /// Converts the first two type arguments.
  fn two_arg(
    &mut self,
    mod_idx: usize,
    arg_li: &[&Type],
    subst: &HashMap<String, Schema>,
    name: &str,
  ) -> GenResult<(Schema, Schema)> {
    if arg_li.len() < 2 {
      return Err(GenErr::new(format!("`{name}` needs two type arguments")));
    }
    let a = self.schema_of_type(mod_idx, arg_li[0], subst)?;
    let b = self.schema_of_type(mod_idx, arg_li[1], subst)?;
    Ok((a, b))
  }

  /// Renders a Rust type as an absolute path usable from generated code.
  pub fn rust_type(
    &mut self,
    mod_idx: usize,
    ty: &Type,
    borrow: Option<&str>,
    import: &mut ImportSet,
  ) -> GenResult<String> {
    match ty {
      Type::Reference(reference) => {
        let life = match borrow {
          Some(life) => life.to_owned(),
          None => reference
            .lifetime
            .as_ref()
            .map(|l| format!("'{}", l.ident))
            .unwrap_or_default(),
        };
        let inner = self.rust_type(mod_idx, &reference.elem, borrow, import)?;
        Ok(format!("&{life} {inner}"))
      }
      Type::Slice(slice) => Ok(format!(
        "[{}]",
        self.rust_type(mod_idx, &slice.elem, borrow, import)?
      )),
      Type::Array(array) => Ok(format!(
        "[{}; {}]",
        self.rust_type(mod_idx, &array.elem, borrow, import)?,
        array.len.to_token_stream()
      )),
      Type::Tuple(tuple) => {
        let mut item_li = Vec::with_capacity(tuple.elems.len());
        for elem in &tuple.elems {
          item_li.push(self.rust_type(mod_idx, elem, borrow, import)?);
        }
        if item_li.len() == 1 {
          Ok(format!("({},)", item_li[0]))
        } else {
          Ok(format!("({})", item_li.join(", ")))
        }
      }
      Type::Paren(paren) => self.rust_type(mod_idx, &paren.elem, borrow, import),
      Type::Group(group) => self.rust_type(mod_idx, &group.elem, borrow, import),
      Type::Path(path) => {
        let seg_li = path
          .path
          .segments
          .iter()
          .map(|s| s.ident.to_string())
          .collect::<Vec<_>>();
        let target = self.scan.resolve_path(mod_idx, &seg_li)?;
        let arg_li = type_arg_li(&path.path);
        let mut rendered_arg_li = Vec::with_capacity(arg_li.len());
        for arg in &arg_li {
          rendered_arg_li.push(self.rust_type(mod_idx, arg, borrow, import)?);
        }
        let last = seg_li.last().cloned().unwrap_or_default();
        match target {
          TyTarget::Prim(_) => {
            let path = render_prim_path(&seg_li);
            Ok(import.add(&path))
          }
          TyTarget::Def(def_idx) => {
            let path = self.def_rust_path(def_idx);
            let alias = import.add(&path);
            if rendered_arg_li.is_empty() {
              Ok(alias)
            } else {
              Ok(format!("{alias}<{}>", rendered_arg_li.join(", ")))
            }
          }
          TyTarget::Vec => {
            let head = match last.as_str() {
              "VecDeque" => "::std::collections::VecDeque".to_owned(),
              "BTreeSet" => "::std::collections::BTreeSet".to_owned(),
              _ => "Vec".to_owned(),
            };
            let head = import.add(&head);
            Ok(format!("{head}<{}>", join_arg(&rendered_arg_li)))
          }
          TyTarget::Option => Ok(format!("Option<{}>", join_arg(&rendered_arg_li))),
          TyTarget::Result => {
            let result = import.add("::core::result::Result");
            Ok(format!("{result}<{}>", join_arg(&rendered_arg_li)))
          }
          TyTarget::ApiResult => {
            let result = import.add("hio_api_core::Result");
            Ok(format!("{result}<{}>", join_arg(&rendered_arg_li)))
          }
          TyTarget::Map => {
            let full = import.add("::std::collections::BTreeMap");
            Ok(format!("{full}<{}>", join_arg(&rendered_arg_li)))
          }
          TyTarget::Deref => {
            let full = match last.as_str() {
              "Rc" => "std::rc::Rc",
              "Arc" => "std::sync::Arc",
              _ => "std::boxed::Box",
            };
            let full = import.add(full);
            Ok(format!("{full}<{}>", join_arg(&rendered_arg_li)))
          }
          TyTarget::Cow => {
            let life = borrow.unwrap_or("'static");
            let inner = rendered_arg_li
              .first()
              .cloned()
              .unwrap_or_else(|| "str".to_owned());
            let cow = import.add("std::borrow::Cow");
            Ok(format!("{cow}<{life}, {inner}>"))
          }
          TyTarget::Phantom => {
            let phantom = import.add("core::marker::PhantomData");
            Ok(format!("{phantom}<{}>", join_arg(&rendered_arg_li)))
          }
          TyTarget::Fw(kind) => {
            let name = import.add(&format!("hio_api_core::{}", fw_name(kind)));
            if rendered_arg_li.is_empty() {
              Ok(name)
            } else {
              Ok(format!("{name}<{}>", rendered_arg_li.join(", ")))
            }
          }
          TyTarget::Module(_) | TyTarget::Unknown => Ok(seg_li.join("::")),
        }
      }
      _ => Ok(render_type(ty)),
    }
  }

  /// Absolute Rust path of one user type.
  pub fn def_rust_path(&self, def_idx: usize) -> String {
    let def = &self.scan.def_li[def_idx];
    let mut seg_li = Vec::new();
    if def.path_li.first().map(String::as_str) == Some("ext") {
      let crate_name = def
        .path_li
        .get(1)
        .expect("external paths start with the crate name")
        .replace('-', "_");
      seg_li.push(crate_name);
      seg_li.extend(def.path_li.iter().skip(2).cloned());
    } else {
      seg_li.push("crate".to_owned());
      if self.scan.module_li[def.mod_idx].crate_root == self.scan.root_idx {
        seg_li.extend(self.scan.api_mod_li().iter().cloned());
      }
      seg_li.extend(def.path_li.iter().cloned());
    }
    seg_li.push(def.name.clone());
    seg_li.join("::")
  }

  /// Expands every `type` alias in `ty` and qualifies the expanded paths.
  ///
  /// Alias bodies are resolved in their defining module, so the returned type
  /// is valid from any module. Alias argument counts are checked by the
  /// following `schema_of_type`; on a mismatch the path is returned unchanged.
  pub(super) fn expand_alias(&mut self, mod_idx: usize, ty: &Type) -> GenResult<Type> {
    self.expand_alias_inner(mod_idx, ty, &mut HashSet::new())
  }

  /// Expands aliases while `active` tracks the definitions being expanded.
  fn expand_alias_inner(
    &mut self,
    mod_idx: usize,
    ty: &Type,
    active: &mut HashSet<usize>,
  ) -> GenResult<Type> {
    Ok(match ty {
      Type::Reference(replacement) => {
        let mut out = replacement.clone();
        out.elem = Box::new(self.expand_alias_inner(mod_idx, &replacement.elem, active)?);
        Type::Reference(out)
      }
      Type::Slice(replacement) => {
        let mut out = replacement.clone();
        out.elem = Box::new(self.expand_alias_inner(mod_idx, &replacement.elem, active)?);
        Type::Slice(out)
      }
      Type::Array(replacement) => {
        let mut out = replacement.clone();
        out.elem = Box::new(self.expand_alias_inner(mod_idx, &replacement.elem, active)?);
        Type::Array(out)
      }
      Type::Tuple(replacement) => {
        let mut out = replacement.clone();
        for elem in &mut out.elems {
          *elem = self.expand_alias_inner(mod_idx, elem, active)?;
        }
        Type::Tuple(out)
      }
      Type::Paren(replacement) => {
        let mut out = replacement.clone();
        out.elem = Box::new(self.expand_alias_inner(mod_idx, &replacement.elem, active)?);
        Type::Paren(out)
      }
      Type::Group(replacement) => {
        let mut out = replacement.clone();
        out.elem = Box::new(self.expand_alias_inner(mod_idx, &replacement.elem, active)?);
        Type::Group(out)
      }
      Type::Path(path) => {
        if path.qself.is_none() {
          let seg_li = path
            .path
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect::<Vec<_>>();
          if let TyTarget::Def(def_idx) = self.scan.resolve_path(mod_idx, &seg_li)? {
            let def = self.scan.def_li[def_idx].clone();
            // A `--bigint-type` alias keeps its name so `schema_of_type` can
            // map it to the `u64n`/`i64n` wire id.
            if self.scan.is_bigint(&def.name) {
              return Ok(ty.clone());
            }
            let def_mod_idx = def.mod_idx;
            if let DefBody::Alias(body) = def.body {
              let arg_li = type_arg_li(&path.path);
              if arg_li.len() <= def.generic_li.len() {
                let mut subst = HashMap::new();
                for (pos, name) in def.generic_li.iter().enumerate() {
                  let arg = match arg_li.get(pos) {
                    Some(arg) => {
                      let mut arg = self.expand_alias_inner(mod_idx, arg, active)?;
                      self.qualify_path_mut(mod_idx, &mut arg)?;
                      arg
                    }
                    None => match def.default_li.get(pos).and_then(|d| d.as_ref()) {
                      Some(default) => {
                        let mut default = default.clone();
                        replace_type_param(&mut default, &subst);
                        default
                      }
                      // Reported by the caller's `schema_of_type`.
                      None => return Ok(ty.clone()),
                    },
                  };
                  subst.insert(name.clone(), arg);
                }
                if !active.insert(def_idx) {
                  return Err(GenErr::new(format!("circular type alias `{}`", def.name)));
                }
                let mut expanded = *body;
                replace_type_param(&mut expanded, &subst);
                self.qualify_path_mut(def_mod_idx, &mut expanded)?;
                let out = self.expand_alias_inner(def_mod_idx, &expanded, active)?;
                active.remove(&def_idx);
                return Ok(out);
              }
            }
          }
        }
        // Not an alias: expand nested type arguments in place.
        let mut out = path.clone();
        for seg in &mut out.path.segments {
          let PathArguments::AngleBracketed(args) = &mut seg.arguments else {
            continue;
          };
          for arg in &mut args.args {
            let GenericArgument::Type(inner) = arg else {
              continue;
            };
            *inner = self.expand_alias_inner(mod_idx, inner, active)?;
          }
        }
        Type::Path(out)
      }
      _ => ty.clone(),
    })
  }

  /// Recursively replaces resolved type paths with their absolute form.
  fn qualify_path_mut(&mut self, mod_idx: usize, ty: &mut Type) -> GenResult<()> {
    match ty {
      Type::Path(path) => {
        if path.qself.is_none() {
          for seg in &mut path.path.segments {
            if let PathArguments::AngleBracketed(args) = &mut seg.arguments {
              for arg in &mut args.args {
                if let GenericArgument::Type(inner) = arg {
                  self.qualify_path_mut(mod_idx, inner)?;
                }
              }
            }
          }
          let seg_li = path
            .path
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect::<Vec<_>>();
          let target = self.scan.resolve_path(mod_idx, &seg_li)?;
          let last = seg_li.last().map(String::as_str).unwrap_or("");
          let base = match target {
            TyTarget::Prim(_) => Some(render_prim_path(&seg_li)),
            TyTarget::Def(def_idx) => Some(self.def_rust_path(def_idx)),
            TyTarget::Vec => Some(
              match last {
                "VecDeque" => "::std::collections::VecDeque",
                "BTreeSet" => "::std::collections::BTreeSet",
                _ => "::alloc::vec::Vec",
              }
              .to_owned(),
            ),
            TyTarget::Option => Some("::core::option::Option".to_owned()),
            TyTarget::Result => Some("::core::result::Result".to_owned()),
            TyTarget::ApiResult => Some("hio_api_core::Result".to_owned()),
            TyTarget::Map => Some("::std::collections::BTreeMap".to_owned()),
            TyTarget::Deref => Some(
              match last {
                "Rc" => "::std::rc::Rc",
                "Arc" => "::std::sync::Arc",
                _ => "::alloc::boxed::Box",
              }
              .to_owned(),
            ),
            TyTarget::Cow => Some("::std::borrow::Cow".to_owned()),
            TyTarget::Phantom => Some("::core::marker::PhantomData".to_owned()),
            TyTarget::Fw(kind) => Some(format!("hio_api_core::{}", fw_name(kind))),
            TyTarget::Module(_) | TyTarget::Unknown => None,
          };
          if let Some(base) = base
            && let Ok(mut abs_path) = syn::parse_str::<syn::Path>(&base)
          {
            let arg_li = path.path.segments.last().map(|s| s.arguments.clone());
            if let (Some(arg_li), Some(abs_last)) = (arg_li, abs_path.segments.last_mut()) {
              abs_last.arguments = arg_li;
            }
            path.path = abs_path;
          }
        }
      }
      Type::Reference(reference) => self.qualify_path_mut(mod_idx, &mut reference.elem)?,
      Type::Slice(slice) => self.qualify_path_mut(mod_idx, &mut slice.elem)?,
      Type::Array(array) => self.qualify_path_mut(mod_idx, &mut array.elem)?,
      Type::Tuple(tuple) => {
        for elem in &mut tuple.elems {
          self.qualify_path_mut(mod_idx, elem)?;
        }
      }
      Type::Paren(paren) => self.qualify_path_mut(mod_idx, &mut paren.elem)?,
      Type::Group(group) => self.qualify_path_mut(mod_idx, &mut group.elem)?,
      _ => {}
    }
    Ok(())
  }
}

/// Replaces named type parameters in a type.
fn replace_type_param(ty: &mut Type, subst: &HashMap<String, Type>) {
  match ty {
    Type::Path(path) => {
      if path.qself.is_none() && path.path.segments.len() == 1 {
        let name = path.path.segments[0].ident.to_string();
        if let Some(replacement) = subst.get(&name) {
          *ty = replacement.clone();
          return;
        }
      }
      for seg in &mut path.path.segments {
        if let PathArguments::AngleBracketed(args) = &mut seg.arguments {
          for arg in &mut args.args {
            if let GenericArgument::Type(inner) = arg {
              replace_type_param(inner, subst);
            }
          }
        }
      }
    }
    Type::Reference(reference) => replace_type_param(&mut reference.elem, subst),
    Type::Slice(slice) => replace_type_param(&mut slice.elem, subst),
    Type::Array(array) => replace_type_param(&mut array.elem, subst),
    Type::Tuple(tuple) => {
      for elem in &mut tuple.elems {
        replace_type_param(elem, subst);
      }
    }
    Type::Paren(paren) => replace_type_param(&mut paren.elem, subst),
    Type::Group(group) => replace_type_param(&mut group.elem, subst),
    _ => {}
  }
}

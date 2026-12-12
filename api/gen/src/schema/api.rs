//! API function reachability, return parsing and cycle checks.

use std::path::PathBuf;

use ihash::{HashMap, HashMapExt};
use syn::{GenericArgument, Pat, PathArguments, Type};

use super::{
  DefVal, FieldIr, Schema, SchemaDb,
  tyhelp::{is_str, is_u8_slice, type_arg_li, type_arg_li_path, type_seg_li},
};
use crate::{
  err::{GenErr, GenResult, locate},
  model::{FnDef, FwKind, TyTarget},
  scan::{Scan, UNIT, pat_type, ret_type},
  util::pascal,
};

/// One API function argument.
#[derive(Clone)]
pub enum ArgIr {
  /// Framework argument, not exposed to the frontend.
  Fw {
    /// Argument kind.
    kind: FwKind,
    /// Generic item type of `Ext` or `StreamTx`.
    item_ty: Option<Type>,
  },
  /// Business argument.
  Biz {
    /// Parameter name.
    name: String,
    /// Declared Rust type.
    ty: Type,
    /// Wire schema, carrying `Def` for a trailing optional field.
    schema: Schema,
    /// Whether the frontend may omit this argument.
    optional: bool,
  },
}

/// How the business arguments reach the handler.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ArgMode {
  /// No business argument.
  Empty,
  /// One struct decoded directly.
  Direct,
  /// Generated `__Args` wrapper.
  Struct,
}

/// One API function.
#[derive(Clone)]
pub struct FnApi {
  /// Function name.
  pub name: String,
  /// Defining module index.
  pub mod_idx: usize,
  /// Stable enum variant name.
  pub variant: String,
  /// Documentation comment.
  pub doc: String,
  /// Source file.
  pub file: PathBuf,
  /// Source line.
  pub line: usize,
  /// Ordered arguments.
  pub arg_li: Vec<ArgIr>,
  /// Business argument shape.
  pub arg_mode: ArgMode,
  /// Whether the call may append response headers.
  pub writes_head: bool,
  /// Successful payload schema.
  pub ok: Schema,
  /// Whether the success payload is `()`.
  pub ok_unit: bool,
  /// Stream item schema of a streaming call.
  pub item: Option<Schema>,
  /// Instance index of the direct argument or generated wrapper.
  pub arg_inst: Option<usize>,
  /// Instance index of the success codec.
  pub ok_inst: Option<usize>,
  /// Instance index of the error codec.
  pub err_inst: Option<usize>,
  /// Instance index of the stream item codec.
  pub item_inst: Option<usize>,
  /// Instance index of the generated argument wrapper.
  pub wrap_inst: Option<usize>,
}

/// One route group.
#[derive(Clone)]
pub struct RouteApi {
  /// Route name.
  pub name: String,
  /// Route documentation.
  pub doc: String,
  /// Functions sorted by name.
  pub fn_li: Vec<FnApi>,
}

/// Whole generated API model.
pub struct ApiIr {
  /// Schema database.
  pub db: SchemaDb,
  /// Routes sorted by name.
  pub route_li: Vec<RouteApi>,
}

impl ApiIr {
  /// Builds the API model from the parsed source tree.
  pub fn build(scan: Scan) -> GenResult<Self> {
    let mut db = SchemaDb::new(scan);
    // One pass over `fn_li` groups function indices by route.
    let mut route_fn_map: HashMap<String, Vec<usize>> = HashMap::new();
    for (idx, f) in db.scan.fn_li.iter().enumerate() {
      route_fn_map.entry(f.route.clone()).or_default().push(idx);
    }
    // One pass over `module_li` maps top-level module names to their index.
    // Index-owned keys are needed so the map outlives the mutable borrow of
    // `db.scan` taken by `build_fn`.
    let mut route_mod_map: HashMap<String, usize> = HashMap::new();
    for (idx, m) in db.scan.module_li.iter().enumerate() {
      if let [name] = m.path_li.as_slice() {
        route_mod_map.entry(name.clone()).or_insert(idx);
      }
    }
    let mut route_name_li = route_fn_map.keys().cloned().collect::<Vec<_>>();
    route_name_li.sort();
    let mut route_li = Vec::with_capacity(route_name_li.len());
    for route in route_name_li {
      let mut fn_idx_li = route_fn_map
        .remove(route.as_str())
        .expect("route came from the map");
      fn_idx_li.sort_by(|&a, &b| db.scan.fn_li[a].name.cmp(&db.scan.fn_li[b].name));
      let mut fn_li = Vec::with_capacity(fn_idx_li.len());
      for idx in fn_idx_li {
        fn_li.push(build_fn(&mut db, idx)?);
      }
      let module_idx = if route == "root" {
        db.scan.root_idx
      } else {
        route_mod_map
          .get(route.as_str())
          .copied()
          .expect("every non-root route has a top-level module")
      };
      let doc = db.scan.module_li[module_idx].doc.clone();
      route_li.push(RouteApi {
        name: route,
        doc,
        fn_li,
      });
    }
    check_variant(&route_li)?;
    check_cycle(&db)?;
    Ok(Self { db, route_li })
  }
}

/// Builds one API function model.
fn build_fn(db: &mut SchemaDb, idx: usize) -> GenResult<FnApi> {
  let def = db.scan.fn_li[idx].clone();
  let mod_idx = def.mod_idx;
  let subst = HashMap::new();
  let mut arg_li = Vec::with_capacity(def.input_li.len());
  let mut writes_head = false;
  let mut item: Option<Schema> = None;
  for input in &def.input_li {
    let (pat, ty) = pat_type(input);
    if let Some(fw) = fw_arg(db, mod_idx, ty).map_err(|e| locate(e, &def.file, def.line))? {
      if matches!(fw.kind, FwKind::SetCookie | FwKind::SetHeader) {
        writes_head = true;
      }
      if let Some(schema) = &fw.item_schema
        && item.replace(schema.clone()).is_some()
      {
        return Err(GenErr::at(
          "a function can declare at most one `StreamTx`",
          &def.file,
          def.line,
        ));
      }
      arg_li.push(ArgIr::Fw {
        kind: fw.kind,
        item_ty: fw.item_ty,
      });
    } else {
      let Pat::Ident(ident) = pat else {
        return Err(GenErr::at(
          "business arguments must use a plain identifier pattern",
          &def.file,
          def.line,
        ));
      };
      let ty = db.expand_alias(mod_idx, ty).map_err(|e| {
        locate(
          e.context(format!("argument `{}`", ident.ident)),
          &def.file,
          def.line,
        )
      })?;
      check_biz_ty(&ty).map_err(|msg| {
        GenErr::at(
          format!("argument `{}`: {msg}", ident.ident),
          &def.file,
          def.line,
        )
      })?;
      let schema = db.schema_of_type(mod_idx, &ty, &subst).map_err(|e| {
        locate(
          e.context(format!("argument `{}`", ident.ident)),
          &def.file,
          def.line,
        )
      })?;
      arg_li.push(ArgIr::Biz {
        name: ident.ident.to_string(),
        ty,
        schema,
        optional: false,
      });
    }
  }
  let biz_pos_li = arg_li
    .iter()
    .enumerate()
    .filter(|(_, arg)| matches!(arg, ArgIr::Biz { .. }))
    .map(|(pos, _)| pos)
    .collect::<Vec<_>>();
  let mut tail_opt = 0usize;
  for &pos in biz_pos_li.iter().rev() {
    let ArgIr::Biz { schema, .. } = &arg_li[pos] else {
      continue;
    };
    if matches!(schema, Schema::Opt(_)) {
      tail_opt += 1;
    } else {
      break;
    }
  }
  let mut field_ir_li = Vec::with_capacity(biz_pos_li.len());
  for (bidx, &pos) in biz_pos_li.iter().enumerate() {
    let ArgIr::Biz {
      name,
      schema,
      optional,
      ..
    } = &mut arg_li[pos]
    else {
      continue;
    };
    *optional = bidx >= biz_pos_li.len() - tail_opt;
    if *optional {
      *schema = Schema::Def(Box::new(schema.clone()), DefVal::Unit);
    }
    field_ir_li.push(FieldIr {
      name: Some(name.clone()),
      doc: String::new(),
      schema: schema.clone(),
    });
  }
  let ret_info = parse_ret(db, mod_idx, &def)?;
  if item.is_some() && !ret_info.ok_unit {
    return Err(GenErr::at(
      "a streaming function must return `Result<()>` or `Result<(), E>`",
      &def.file,
      def.line,
    ));
  }
  let single_schema = if biz_pos_li.len() == 1 {
    arg_li.get(biz_pos_li[0]).and_then(|arg| match arg {
      ArgIr::Biz { schema, .. } => Some(schema.clone()),
      ArgIr::Fw { .. } => None,
    })
  } else {
    None
  };
  let arg_mode = if biz_pos_li.is_empty() {
    ArgMode::Empty
  } else if let Some(Schema::Ref(key)) = &single_schema {
    match db.inst_of_key(key) {
      Some(inst) if db.is_struct_like(inst) => ArgMode::Direct,
      _ => ArgMode::Struct,
    }
  } else {
    ArgMode::Struct
  };
  let (arg_inst, wrap_inst) = match arg_mode {
    ArgMode::Empty => (None, None),
    ArgMode::Direct => {
      let Some(Schema::Ref(key)) = &single_schema else {
        return Err(GenErr::at(
          "internal: direct argument is not a reference",
          &def.file,
          def.line,
        ));
      };
      let inst = db
        .inst_of_key(key)
        .ok_or_else(|| GenErr::new(format!("unknown type reference `{key}`")))?;
      (Some(inst), None)
    }
    ArgMode::Struct => {
      let inst = db.add_synth(
        &def.route,
        &def.name,
        "Args",
        Schema::Struct(field_ir_li),
        "",
      );
      (Some(inst), Some(inst))
    }
  };
  let ok_inst = codec_inst(
    db,
    &def.route,
    &def.name,
    "Ret",
    &ret_info.ok,
    ret_info.ok_unit,
  )?;
  let err_inst = codec_inst(
    db,
    &def.route,
    &def.name,
    "Err",
    &ret_info.err,
    ret_info.err_unit,
  )?;
  let item_inst = match &item {
    Some(schema) => codec_inst(
      db,
      &def.route,
      &def.name,
      "Item",
      schema,
      matches!(schema, Schema::Prim(UNIT)),
    )?,
    None => None,
  };
  Ok(FnApi {
    variant: format!("{}{}", pascal(&def.route), pascal(&def.name)),
    name: def.name,
    mod_idx: def.mod_idx,
    doc: def.doc,
    file: def.file,
    line: def.line,
    arg_li,
    arg_mode,
    writes_head,
    ok: ret_info.ok,
    ok_unit: ret_info.ok_unit,
    item,
    arg_inst,
    ok_inst,
    err_inst,
    item_inst,
    wrap_inst,
  })
}

/// Rejects borrowed or nested byte-slice shapes the wrapper cannot decode.
fn check_biz_ty(ty: &Type) -> Result<(), String> {
  check_cow(ty)?;
  if has_lifetime_arg(ty) {
    return Err(
      "explicit lifetime parameters in business argument types are not supported".to_owned(),
    );
  }
  match ty {
    Type::Reference(reference) => {
      if reference.mutability.is_some() {
        return Err("mutable references are not supported".to_owned());
      }
      if is_str(&reference.elem) || is_u8_slice(&reference.elem) {
        return Ok(());
      }
      Err("borrowed arguments must be `&str` or `&[u8]`; pass an owned value instead".to_owned())
    }
    _ if contains_byte_slice(ty) => Err(
      "`&[u8]` is only supported as a direct argument; use `Vec<u8>` inside containers".to_owned(),
    ),
    _ => Ok(()),
  }
}

/// Rejects `Cow<T>` for any `T` other than `str`, and any explicit lifetime
/// other than `'_`.
fn check_cow(ty: &Type) -> Result<(), String> {
  match ty {
    Type::Path(path) => {
      if let Some(last) = path.path.segments.last()
        && last.ident == "Cow"
      {
        let arg_li = type_arg_li(&path.path);
        if arg_li.len() != 1 || !is_str(arg_li[0]) {
          return Err("`Cow` is only supported with `str`".to_owned());
        }
        if let PathArguments::AngleBracketed(args) = &last.arguments
          && args
            .args
            .iter()
            .any(|arg| matches!(arg, GenericArgument::Lifetime(life) if life.ident != "_"))
        {
          return Err(
            "`Cow` arguments are borrowed from the request; use `Cow<str>` or `Cow<'_, str>`"
              .to_owned(),
          );
        }
      }
      for seg in &path.path.segments {
        if let PathArguments::AngleBracketed(args) = &seg.arguments {
          for arg in &args.args {
            if let GenericArgument::Type(inner) = arg {
              check_cow(inner)?;
            }
          }
        }
      }
      Ok(())
    }
    Type::Reference(reference) => check_cow(&reference.elem),
    Type::Slice(slice) => check_cow(&slice.elem),
    Type::Array(array) => check_cow(&array.elem),
    Type::Tuple(tuple) => {
      for elem in &tuple.elems {
        check_cow(elem)?;
      }
      Ok(())
    }
    Type::Paren(paren) => check_cow(&paren.elem),
    Type::Group(group) => check_cow(&group.elem),
    _ => Ok(()),
  }
}

/// Whether a non-`Cow` type carries an explicit lifetime argument.
fn has_lifetime_arg(ty: &Type) -> bool {
  match ty {
    Type::Path(path) => {
      if path.path.segments.last().is_some_and(|s| s.ident == "Cow") {
        return false;
      }
      for seg in &path.path.segments {
        if let PathArguments::AngleBracketed(args) = &seg.arguments {
          for arg in &args.args {
            match arg {
              GenericArgument::Lifetime(_) => return true,
              GenericArgument::Type(inner) if has_lifetime_arg(inner) => return true,
              _ => {}
            }
          }
        }
      }
      false
    }
    Type::Reference(reference) => reference.lifetime.is_some() || has_lifetime_arg(&reference.elem),
    Type::Slice(slice) => has_lifetime_arg(&slice.elem),
    Type::Array(array) => has_lifetime_arg(&array.elem),
    Type::Tuple(tuple) => tuple.elems.iter().any(has_lifetime_arg),
    Type::Paren(paren) => has_lifetime_arg(&paren.elem),
    Type::Group(group) => has_lifetime_arg(&group.elem),
    _ => false,
  }
}

/// Whether a byte slice appears anywhere inside the type.
fn contains_byte_slice(ty: &Type) -> bool {
  if is_u8_slice(ty) {
    return true;
  }
  match ty {
    Type::Reference(reference) => contains_byte_slice(&reference.elem),
    Type::Slice(slice) => contains_byte_slice(&slice.elem),
    Type::Array(array) => contains_byte_slice(&array.elem),
    Type::Tuple(tuple) => tuple.elems.iter().any(contains_byte_slice),
    Type::Paren(paren) => contains_byte_slice(&paren.elem),
    Type::Group(group) => contains_byte_slice(&group.elem),
    Type::Path(path) => path.path.segments.iter().any(|seg| match &seg.arguments {
      PathArguments::AngleBracketed(args) => args.args.iter().any(|arg| match arg {
        GenericArgument::Type(inner) => contains_byte_slice(inner),
        _ => false,
      }),
      _ => false,
    }),
    _ => false,
  }
}

/// Framework argument detected in a signature.
struct FwArg {
  /// Argument kind.
  kind: FwKind,
  /// Generic item type.
  item_ty: Option<Type>,
  /// Wire item schema.
  item_schema: Option<Schema>,
}

/// Classifies one parameter as a framework argument.
fn fw_arg(db: &mut SchemaDb, mod_idx: usize, ty: &Type) -> GenResult<Option<FwArg>> {
  if let Type::Reference(reference) = ty {
    if reference.mutability.is_some() {
      return Err(GenErr::new(
        "framework arguments cannot be mutable references",
      ));
    }
    if let Some(kind) = fw_path(db, mod_idx, &reference.elem)?
      && kind == FwKind::Ctx
    {
      return Ok(Some(FwArg {
        kind,
        item_ty: None,
        item_schema: None,
      }));
    }
    return Ok(None);
  }
  let Some(kind) = fw_path(db, mod_idx, ty)? else {
    return Ok(None);
  };
  if kind == FwKind::State {
    return Err(GenErr::new("`State` is not a valid function argument"));
  }
  if kind == FwKind::Ctx {
    return Err(GenErr::new("`Ctx` must be taken as `&Ctx`, not by value"));
  }
  let arg_li = type_arg_li_path(ty);
  let (item_ty, item_schema) = match kind {
    FwKind::StreamTx => {
      let Some(item_ty) = arg_li.first().map(|t| (*t).clone()) else {
        return Err(GenErr::new("`StreamTx` needs an item type"));
      };
      let schema = db.schema_of_type(mod_idx, &item_ty, &HashMap::new())?;
      (Some(item_ty), Some(schema))
    }
    FwKind::Ext => {
      let Some(item_ty) = arg_li.first().map(|t| (*t).clone()) else {
        return Err(GenErr::new("`Ext` needs an extracted type"));
      };
      (Some(item_ty), None)
    }
    _ => (None, None),
  };
  Ok(Some(FwArg {
    kind,
    item_ty,
    item_schema,
  }))
}

/// Framework kind of one path type.
fn fw_path(db: &mut SchemaDb, mod_idx: usize, ty: &Type) -> GenResult<Option<FwKind>> {
  let Some(seg_li) = type_seg_li(ty) else {
    return Ok(None);
  };
  Ok(match db.scan.resolve_path(mod_idx, &seg_li)? {
    TyTarget::Fw(kind) => Some(kind),
    _ => None,
  })
}

/// Return payload information.
struct RetInfo {
  /// Success payload.
  ok: Schema,
  /// Error payload.
  err: Schema,
  /// Whether the success payload is `()`.
  ok_unit: bool,
  /// Whether the error payload is `()`.
  err_unit: bool,
}

/// Parses a `Result<T[, E]>` return type.
fn parse_ret(db: &mut SchemaDb, mod_idx: usize, def: &FnDef) -> GenResult<RetInfo> {
  let Some(ty) = ret_type(&def.ret) else {
    return Err(GenErr::at(
      "a business function must return `Result<...>`",
      &def.file,
      def.line,
    ));
  };
  let ty = db
    .expand_alias(mod_idx, ty)
    .map_err(|e| locate(e, &def.file, def.line))?;
  let Some(seg_li) = type_seg_li(&ty) else {
    return Err(GenErr::at(
      "a business function must return `Result<...>`",
      &def.file,
      def.line,
    ));
  };
  let target = db
    .scan
    .resolve_path(mod_idx, &seg_li)
    .map_err(|e| locate(e, &def.file, def.line))?;
  let last = seg_li.last().cloned().unwrap_or_default();
  if !matches!(target, TyTarget::ApiResult) {
    let msg = match target {
      TyTarget::Result => {
        "return type must be `hio_api_core::Result<...>`; `core::result::Result` is a wire type"
          .to_owned()
      }
      _ => format!("return type must be `Result<...>`, found `{last}`"),
    };
    return Err(GenErr::at(msg, &def.file, def.line));
  }
  let arg_li = type_arg_li_path(&ty);
  if arg_li.is_empty() {
    return Err(GenErr::at(
      "`Result` needs a success type",
      &def.file,
      def.line,
    ));
  }
  let ok = db
    .schema_of_type(mod_idx, arg_li[0], &HashMap::new())
    .map_err(|e| locate(e.context("success type"), &def.file, def.line))?;
  let err = match arg_li.get(1) {
    Some(err_ty) => db
      .schema_of_type(mod_idx, err_ty, &HashMap::new())
      .map_err(|e| locate(e.context("error type"), &def.file, def.line))?,
    None => Schema::Prim(UNIT),
  };
  let ok_unit = matches!(ok, Schema::Prim(UNIT));
  let err_unit = matches!(err, Schema::Prim(UNIT));
  Ok(RetInfo {
    ok,
    err,
    ok_unit,
    err_unit,
  })
}

/// Creates or selects a codec instance for one root schema.
fn codec_inst(
  db: &mut SchemaDb,
  route: &str,
  fn_name: &str,
  suffix: &str,
  schema: &Schema,
  unit: bool,
) -> GenResult<Option<usize>> {
  if unit {
    return Ok(None);
  }
  if let Schema::Ref(key) = schema {
    return db
      .inst_of_key(key)
      .map(Some)
      .ok_or_else(|| GenErr::new(format!("unknown type reference `{key}`")));
  }
  Ok(Some(db.add_synth(
    route,
    fn_name,
    suffix,
    schema.clone(),
    "",
  )))
}

/// Rejects duplicate enum variant names.
fn check_variant(route_li: &[RouteApi]) -> GenResult<()> {
  let mut seen = HashMap::new();
  for route in route_li {
    for f in &route.fn_li {
      if let Some(old) = seen.insert(f.variant.clone(), f.name.clone()) {
        return Err(GenErr::at(
          format!(
            "functions `{old}` and `{}` map to the same enum variant `{}`",
            f.name, f.variant
          ),
          &f.file,
          f.line,
        ));
      }
    }
  }
  Ok(())
}

/// Rejects recursive type graphs, which the JS codecs cannot express.
fn check_cycle(db: &SchemaDb) -> GenResult<()> {
  let mut state = vec![0u8; db.inst_li.len()];
  for idx in 0..db.inst_li.len() {
    visit_inst(db, idx, &mut state)?;
  }
  Ok(())
}

/// Depth-first visit of one instance.
fn visit_inst(db: &SchemaDb, idx: usize, state: &mut [u8]) -> GenResult<()> {
  match state[idx] {
    2 => return Ok(()),
    1 => {
      let inst = &db.inst_li[idx];
      let message = format!(
        "circular type reference at `{}`; recursive types are not supported",
        inst.key
      );
      return Err(match inst.def_idx {
        Some(def_idx) => {
          let def = &db.scan.def_li[def_idx];
          GenErr::at(message, &def.file, def.line)
        }
        None => GenErr::new(message),
      });
    }
    _ => {}
  }
  state[idx] = 1;
  if let Some(node) = &db.inst_li[idx].node {
    for key in schema_ref_li(node) {
      if let Some(next) = db.inst_of_key(&key) {
        visit_inst(db, next, state)?;
      }
    }
  }
  state[idx] = 2;
  Ok(())
}

/// Collects reference keys of one schema.
fn schema_ref_li(schema: &Schema) -> Vec<String> {
  let mut out = Vec::new();
  collect_ref(schema, &mut out);
  out
}

/// Recursive reference collector.
fn collect_ref(schema: &Schema, out: &mut Vec<String>) {
  match schema {
    Schema::Prim(_) => {}
    Schema::Ref(key) => out.push(key.clone()),
    Schema::Vec(inner) | Schema::Opt(inner) | Schema::Arr(inner, _) => collect_ref(inner, out),
    Schema::Def(inner, _) => collect_ref(inner, out),
    Schema::Res(a, b) | Schema::Map(a, b) => {
      collect_ref(a, out);
      collect_ref(b, out);
    }
    Schema::Tuple(item_li) => {
      for item in item_li {
        collect_ref(item, out);
      }
    }
    Schema::Struct(field_li) => {
      for field in field_li {
        collect_ref(&field.schema, out);
      }
    }
    Schema::Enum(var_li) => {
      for var in var_li {
        for field in &var.field_li {
          collect_ref(&field.schema, out);
        }
      }
    }
  }
}

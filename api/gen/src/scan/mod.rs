//! Source tree loading, name resolution and type reachability.

mod file;
mod resolve;

use std::{
  fs,
  path::{Path, PathBuf},
};

use ihash::{HashMap, HashMapExt, HashSet, HashSetExt};
use syn::{Attribute, FnArg, Item, Safety, Type, UseTree, spanned::Spanned};

pub use self::file::{
  BOOL, BYTES, I64, I64N, I128, STR, U8, U64, U64N, U128, UNIT, doc_of, pat_type, prim_id,
  ret_type, span_line,
};
use self::file::{
  DefSrc, derive_li, field_def_li, find_package_dir, has_cfg, is_pub, module_dir, module_file,
  relative_seg, root_file, workspace_map,
};
use crate::{
  err::{GenErr, GenResult, locate, path_text},
  model::{Def, DefBody, DefMode, FnDef, ModuleNode, UseDecl, VariantDef},
};

/// Source directories shared by one module body collection.
struct SourceCtx<'a> {
  /// Source file being parsed.
  file: &'a Path,
  /// Directory of bare `mod` files.
  mod_dir: &'a Path,
  /// Directory of `#[path]` files.
  path_dir: &'a Path,
}

/// Rejects a cfg-gated item that would otherwise reach generated output.
fn reject_api_cfg(attr_li: &[Attribute], line: usize, file: &Path) -> GenResult<()> {
  if has_cfg(attr_li) {
    return Err(GenErr::at("API items cannot be cfg-gated", file, line));
  }
  Ok(())
}

/// Rejects cfg-gated fields of a struct or enum variant in the API directory.
fn reject_api_field_cfg(field_li: &syn::Fields, file: &Path) -> GenResult<()> {
  for field in field_li {
    reject_api_cfg(&field.attrs, span_line(field.span()), file)?;
  }
  Ok(())
}

/// Loaded source tree of the scanned crate and its reachable workspace crates.
pub struct Scan {
  /// All parsed modules.
  pub module_li: Vec<ModuleNode>,
  /// All parsed type definitions.
  pub def_li: Vec<Def>,
  /// All public async business functions.
  pub fn_li: Vec<FnDef>,
  /// Root module index of the scanned crate's API directory.
  pub root_idx: usize,
  /// Module path of `api_dir` relative to the package `src` directory.
  pub api_mod_li: Vec<String>,
  /// Package directory that owns `api_dir`.
  pub pkg_dir: PathBuf,
  /// Lazily loaded package crate root.
  pub pkg_root_idx: Option<usize>,
  /// Existing modules mounted under a lazily loaded root.
  mount_map: HashMap<Vec<String>, usize>,
  /// Workspace crate name to package directory.
  workspace_map: HashMap<String, PathBuf>,
  /// Root module of each loaded external crate.
  ext_root_map: HashMap<String, usize>,
  /// Type alias names mapped to big integers.
  bigint_set: HashSet<String>,
  /// Canonical paths of the files on the current collection chain.
  file_set: HashSet<PathBuf>,
}

impl Scan {
  /// Loads `api_dir` and resolves the workspace layout.
  pub fn load(api_dir: &Path, bigint_type_li: &[String]) -> GenResult<Self> {
    let api_dir = api_dir
      .canonicalize()
      .map_err(|e| GenErr::path(api_dir, e))?;
    let root_file = root_file(&api_dir)?;
    let pkg_dir = find_package_dir(&api_dir)?;
    let src_root = pkg_dir.join("src");
    let api_mod_li = relative_seg(&api_dir, &src_root).ok_or_else(|| {
      GenErr::path(
        &api_dir,
        format!(
          "is not inside the package source directory {}",
          path_text(&src_root)
        ),
      )
    })?;
    let workspace_map = workspace_map(&api_dir)?;
    let bigint_set = bigint_type_li
      .iter()
      .map(|name| name.trim().to_owned())
      .filter(|name| !name.is_empty())
      .collect();
    let mut scan = Self {
      module_li: Vec::new(),
      def_li: Vec::new(),
      fn_li: Vec::new(),
      root_idx: 0,
      api_mod_li,
      pkg_dir,
      pkg_root_idx: None,
      mount_map: HashMap::new(),
      workspace_map,
      ext_root_map: HashMap::new(),
      bigint_set,
      file_set: HashSet::new(),
    };
    let root_idx = scan.add_module(Vec::new(), None, root_file.clone(), String::new(), 0);
    scan.module_li[root_idx].crate_root = root_idx;
    scan.collect_file(&root_file, root_idx, true, true)?;
    scan.root_idx = root_idx;
    Ok(scan)
  }

  /// Whether `name` is configured to map to a BigInt wire type.
  pub fn is_bigint(&self, name: &str) -> bool {
    self.bigint_set.contains(name)
  }

  /// Module path of this scan relative to the package source root.
  pub fn api_mod_li(&self) -> &[String] {
    &self.api_mod_li
  }

  /// Adds one module node and returns its index.
  fn add_module(
    &mut self,
    path_li: Vec<String>,
    parent: Option<usize>,
    file: PathBuf,
    doc: String,
    crate_root: usize,
  ) -> usize {
    let idx = self.module_li.len();
    self.module_li.push(ModuleNode {
      path_li,
      crate_root,
      parent,
      file,
      doc,
      def_map: HashMap::new(),
      use_li: Vec::new(),
      glob_li: Vec::new(),
      mod_map: HashMap::new(),
      fn_li: Vec::new(),
    });
    idx
  }

  /// Parses one file and fills module `mod_idx`.
  ///
  /// A file already on the current collection chain means the module tree
  /// points back at itself, so the scan stops with an explicit error.
  fn collect_file(
    &mut self,
    file: &Path,
    mod_idx: usize,
    allow_fn: bool,
    in_api: bool,
  ) -> GenResult<()> {
    let real = file.canonicalize().map_err(|e| GenErr::path(file, e))?;
    if !self.file_set.insert(real.clone()) {
      let path_li = &self.module_li[mod_idx].path_li;
      let name = if path_li.is_empty() {
        "root".to_owned()
      } else {
        path_li.join("::")
      };
      // A sibling module may legitimately load the same file; only a file that
      // is still being collected closes a cycle.
      return Err(GenErr::new(format!(
        "module `{name}` resolves to `{}`, which is already being scanned; remove the circular `mod` or `#[path]` declaration",
        path_text(file)
      )));
    }
    let out = self.collect_file_body(file, mod_idx, allow_fn, in_api);
    self.file_set.remove(&real);
    out
  }

  /// Body of [`Self::collect_file`], which parses the file and collects items.
  fn collect_file_body(
    &mut self,
    file: &Path,
    mod_idx: usize,
    allow_fn: bool,
    in_api: bool,
  ) -> GenResult<()> {
    let text = fs::read_to_string(file).map_err(|e| GenErr::path(file, e))?;
    let ast = syn::parse_file(&text).map_err(|e| GenErr::at(&e, file, e.span().start().line))?;
    let inner_doc = doc_of(&ast.attrs);
    if !inner_doc.is_empty() {
      self.module_li[mod_idx].doc = inner_doc;
    }
    let item_li = ast.items;
    let (mod_dir, path_dir) = module_dir(file);
    let ctx = SourceCtx {
      file,
      mod_dir: &mod_dir,
      path_dir: &path_dir,
    };
    self.collect_item(&item_li, ctx, mod_idx, allow_fn, in_api)?;
    Ok(())
  }

  /// Collects items of one module body.
  fn collect_item(
    &mut self,
    item_li: &[Item],
    ctx: SourceCtx<'_>,
    mod_idx: usize,
    allow_fn: bool,
    in_api: bool,
  ) -> GenResult<()> {
    let file = ctx.file;
    for item in item_li {
      match item {
        Item::Use(u) => self.collect_use(&u.tree, &mut Vec::new(), mod_idx),
        Item::Struct(s) => {
          if in_api {
            reject_api_cfg(&s.attrs, span_line(s.ident.span()), file)?;
          }
          self.add_def(
            DefSrc {
              attr_li: &s.attrs,
              ident: &s.ident,
              generic: &s.generics,
              field: Some(&s.fields),
              variant_li: None,
              file,
            },
            mod_idx,
            in_api,
          )?;
        }
        Item::Enum(e) => {
          if in_api {
            reject_api_cfg(&e.attrs, span_line(e.ident.span()), file)?;
          }
          self.add_def(
            DefSrc {
              attr_li: &e.attrs,
              ident: &e.ident,
              generic: &e.generics,
              field: None,
              variant_li: Some(&e.variants),
              file,
            },
            mod_idx,
            in_api,
          )?;
        }
        Item::Type(t) => {
          if in_api {
            reject_api_cfg(&t.attrs, span_line(t.ident.span()), file)?;
          }
          let idx = self.add_def(
            DefSrc {
              attr_li: &t.attrs,
              ident: &t.ident,
              generic: &t.generics,
              field: None,
              variant_li: None,
              file,
            },
            mod_idx,
            in_api,
          )?;
          self.def_li[idx].body = DefBody::Alias(Box::new((*t.ty).clone()));
        }
        Item::Mod(m) => {
          if in_api {
            reject_api_cfg(&m.attrs, span_line(m.ident.span()), file)?;
          }
          let name = m.ident.to_string();
          let child_allow = allow_fn && is_pub(&m.vis);
          let path_li = {
            let mut path_li = self.module_li[mod_idx].path_li.clone();
            path_li.push(name.clone());
            path_li
          };
          if let Some(&mounted) = self.mount_map.get(&path_li) {
            if self.module_li[mounted].parent.is_none() {
              self.module_li[mounted].parent = Some(mod_idx);
            }
            self.module_li[mod_idx].mod_map.insert(name, mounted);
            continue;
          }
          let doc = doc_of(&m.attrs);
          let child_idx = match &m.content {
            Some((_, child_item_li)) => {
              let crate_root = self.module_li[mod_idx].crate_root;
              let idx =
                self.add_module(path_li, Some(mod_idx), file.to_path_buf(), doc, crate_root);
              let child_mod_dir = ctx.mod_dir.join(&name);
              let child_path_dir = ctx.path_dir.join(&name);
              let child_ctx = SourceCtx {
                file,
                mod_dir: &child_mod_dir,
                path_dir: &child_path_dir,
              };
              self.collect_item(child_item_li, child_ctx, idx, child_allow, in_api)?;
              idx
            }
            None => {
              let child_file = match module_file(ctx.mod_dir, ctx.path_dir, &name, &m.attrs) {
                Ok(child_file) => child_file,
                Err(err) => {
                  if has_cfg(&m.attrs) {
                    continue;
                  }
                  return Err(err);
                }
              };
              let crate_root = self.module_li[mod_idx].crate_root;
              let idx =
                self.add_module(path_li, Some(mod_idx), child_file.clone(), doc, crate_root);
              self
                .collect_file(&child_file, idx, child_allow, in_api)
                .map_err(|e| locate(e, file, span_line(m.ident.span())))?;
              idx
            }
          };
          self.module_li[mod_idx].mod_map.insert(name, child_idx);
        }
        Item::Fn(f) => {
          if f.sig.asyncness.is_none() || !allow_fn || !is_pub(&f.vis) {
            continue;
          }
          if in_api {
            reject_api_cfg(&f.attrs, span_line(f.sig.ident.span()), file)?;
          }
          if matches!(f.sig.safety, Safety::Unsafe(_)) {
            return Err(GenErr::at(
              "unsafe functions cannot be exposed as an API",
              file,
              span_line(f.sig.ident.span()),
            ));
          }
          let route = self.module_li[mod_idx]
            .path_li
            .first()
            .cloned()
            .unwrap_or_else(|| "root".to_owned());
          let line = span_line(f.sig.ident.span());
          let mut input_li = Vec::new();
          for input in &f.sig.inputs {
            if let FnArg::Typed(pat_ty) = input {
              input_li.push(pat_ty.clone());
            }
          }
          let idx = self.fn_li.len();
          self.fn_li.push(FnDef {
            name: f.sig.ident.to_string(),
            mod_idx,
            route,
            input_li,
            ret: f.sig.output.clone(),
            doc: doc_of(&f.attrs),
            file: file.to_path_buf(),
            line,
          });
          self.module_li[mod_idx].fn_li.push(idx);
        }
        _ => {}
      }
    }
    Ok(())
  }

  /// Registers one struct, enum or alias definition.
  fn add_def(&mut self, src: DefSrc<'_>, mod_idx: usize, in_api: bool) -> GenResult<usize> {
    let DefSrc {
      attr_li,
      ident,
      generic,
      field,
      variant_li,
      file,
    } = src;
    let generic_li = generic
      .type_params()
      .map(|p| p.ident.to_string())
      .collect::<Vec<_>>();
    let default_li = generic
      .type_params()
      .map(|p| p.default.as_ref().map(|(_, ty)| ty.clone()))
      .collect::<Vec<_>>();
    let body = if let Some(field_li) = field {
      if in_api {
        reject_api_field_cfg(field_li, file)?;
      }
      DefBody::Struct(field_def_li(field_li, file)?)
    } else if let Some(variant_li) = variant_li {
      let mut out = Vec::with_capacity(variant_li.len());
      for variant in variant_li {
        if in_api {
          reject_api_cfg(&variant.attrs, span_line(variant.ident.span()), file)?;
          reject_api_field_cfg(&variant.fields, file)?;
        }
        let field_li = field_def_li(&variant.fields, file)?;
        for field in &field_li {
          if !field.skip && (field.default != DefMode::None || field.default_expr.is_some()) {
            return Err(GenErr::at(
              format!(
                "enum variant field `{}` cannot use `#[icode(default)]`; icode ignores defaults on variants",
                field.name.as_deref().unwrap_or("_")
              ),
              file,
              field.line,
            ));
          }
        }
        out.push(VariantDef {
          name: variant.ident.to_string(),
          field_li,
          doc: doc_of(&variant.attrs),
          default: variant.attrs.iter().any(|a| a.path().is_ident("default")),
        });
      }
      DefBody::Enum(out)
    } else {
      DefBody::Alias(Box::new(Type::Verbatim(Default::default())))
    };
    let idx = self.def_li.len();
    let path_li = self.module_li[mod_idx].path_li.clone();
    self.def_li.push(Def {
      name: ident.to_string(),
      mod_idx,
      path_li,
      file: file.to_path_buf(),
      line: span_line(ident.span()),
      doc: doc_of(attr_li),
      generic_li,
      default_li,
      attr_li: attr_li.to_vec(),
      derive_li: derive_li(attr_li),
      body,
    });
    self.module_li[mod_idx]
      .def_map
      .insert(ident.to_string(), idx);
    Ok(idx)
  }

  /// Collects one `use` tree into explicit and glob bindings.
  fn collect_use(&mut self, tree: &UseTree, prefix: &mut Vec<String>, mod_idx: usize) {
    match tree {
      UseTree::Path(p) => {
        prefix.push(p.ident.to_string());
        self.collect_use(&p.tree, prefix, mod_idx);
        prefix.pop();
      }
      UseTree::Name(n) => {
        let name = n.ident.to_string();
        if name == "self" {
          // `use foo::{self, Bar}` binds `foo` itself, not a member named self.
          let Some(alias) = prefix.last().cloned() else {
            return;
          };
          self.module_li[mod_idx].use_li.push(UseDecl {
            alias,
            path: prefix.clone(),
          });
          return;
        }
        let mut path = prefix.clone();
        path.push(name.clone());
        self.module_li[mod_idx]
          .use_li
          .push(UseDecl { alias: name, path });
      }
      UseTree::Rename(r) => {
        let is_self = r.ident == "self";
        let path = if is_self {
          prefix.clone()
        } else {
          let mut path = prefix.clone();
          path.push(r.ident.to_string());
          path
        };
        self.module_li[mod_idx].use_li.push(UseDecl {
          alias: r.rename.to_string(),
          path,
        });
      }
      UseTree::Glob(_) => {
        self.module_li[mod_idx].glob_li.push(prefix.clone());
      }
      UseTree::Group(g) => {
        for child in &g.items {
          self.collect_use(child, prefix, mod_idx);
        }
      }
    }
  }

  /// Loads an external workspace crate on first reference.
  fn ensure_crate(&mut self, name: &str) -> GenResult<Option<usize>> {
    if let Some(&root) = self.ext_root_map.get(name) {
      return Ok(Some(root));
    }
    let Some(pkg_dir) = self.workspace_map.get(name).cloned() else {
      return Ok(None);
    };
    let Some(root_file) = [pkg_dir.join("src/lib.rs"), pkg_dir.join("src/main.rs")]
      .into_iter()
      .find(|p| p.is_file())
    else {
      return Ok(None);
    };
    let path_li = vec!["ext".to_owned(), name.to_owned()];
    let root = self.add_module(path_li, None, root_file.clone(), String::new(), 0);
    self.module_li[root].crate_root = root;
    self.ext_root_map.insert(name.to_owned(), root);
    if let Err(err) = self.collect_file(&root_file, root, false, false) {
      self.ext_root_map.remove(name);
      return Err(err);
    }
    Ok(Some(root))
  }

  /// Loads the package crate root on first reference and mounts the API tree.
  fn ensure_pkg_root(&mut self) -> GenResult<Option<usize>> {
    if let Some(idx) = self.pkg_root_idx {
      return Ok(Some(idx));
    }
    let Some(root_file) = [
      self.pkg_dir.join("src/lib.rs"),
      self.pkg_dir.join("src/main.rs"),
    ]
    .into_iter()
    .find(|p| p.is_file()) else {
      return Ok(None);
    };
    if root_file == self.module_li[self.root_idx].file {
      self.pkg_root_idx = Some(self.root_idx);
      return Ok(Some(self.root_idx));
    }
    let idx = self.add_module(Vec::new(), None, root_file.clone(), String::new(), 0);
    self.module_li[idx].crate_root = idx;
    if !self.api_mod_li.is_empty() {
      self
        .mount_map
        .insert(self.api_mod_li.clone(), self.root_idx);
    }
    self.pkg_root_idx = Some(idx);
    if let Err(err) = self.collect_file(&root_file, idx, false, false) {
      self.pkg_root_idx = None;
      self.mount_map.remove(&self.api_mod_li);
      return Err(err);
    }
    Ok(Some(idx))
  }
}

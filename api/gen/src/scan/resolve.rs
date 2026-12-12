//! Name resolution inside the scanned module tree.

use ihash::{HashSet, HashSetExt};

use super::{
  Scan,
  file::{builtin_kind, fw_kind, prim_id},
};
use crate::{
  err::{GenErr, GenResult},
  model::TyTarget,
};

/// Upper bound of one resolved path; alias chains stop growing here.
const MAX_PATH_SEG: usize = 64;

impl Scan {
  /// Resolves one type path in module `mod_idx`.
  pub fn resolve_path(&mut self, mod_idx: usize, seg_li: &[String]) -> GenResult<TyTarget> {
    self.resolve_path_in(mod_idx, seg_li, &mut HashSet::new())
  }

  /// Resolves one path with the shared cycle-detection stack.
  fn resolve_path_in(
    &mut self,
    mod_idx: usize,
    seg_li: &[String],
    visited: &mut HashSet<String>,
  ) -> GenResult<TyTarget> {
    if seg_li.is_empty() {
      return Ok(TyTarget::Unknown);
    }
    if seg_li.len() > MAX_PATH_SEG {
      return Err(GenErr::new(format!(
        "type path `{}` is too long; check `use` aliases",
        seg_li.join("::")
      )));
    }
    let key = format!("p{mod_idx}:{}", seg_li.join("::"));
    if !visited.insert(key.clone()) {
      return Err(GenErr::new(format!(
        "circular `use` declaration while resolving `{}`",
        seg_li.join("::")
      )));
    }
    let out = self.resolve_path_body(mod_idx, seg_li, visited);
    visited.remove(&key);
    out
  }

  /// Body of [`Self::resolve_path_in`] after cycle bookkeeping.
  fn resolve_path_body(
    &mut self,
    mod_idx: usize,
    seg_li: &[String],
    visited: &mut HashSet<String>,
  ) -> GenResult<TyTarget> {
    if seg_li.len() == 1 {
      let name = &seg_li[0];
      let resolved = self.resolve_name(mod_idx, name, visited)?;
      if !matches!(resolved, TyTarget::Unknown) {
        return Ok(resolved);
      }
      if let Some(prim) = prim_id(name) {
        return Ok(TyTarget::Prim(prim));
      }
      if let Some(target) = builtin_kind(name) {
        return Ok(target);
      }
      if let Some(kind) = fw_kind(name) {
        return Ok(TyTarget::Fw(kind));
      }
      // A bare crate name is a module, which makes `use crate_name::*` work.
      if let Some(root) = self.ensure_crate(name)? {
        return Ok(TyTarget::Module(root));
      }
      return Ok(TyTarget::Unknown);
    }
    let first = seg_li[0].as_str();
    match first {
      "crate" => {
        let root = self.module_li[mod_idx].crate_root;
        let rest = &seg_li[1..];
        if self.module_li[root].path_li.first().map(String::as_str) == Some("ext") {
          return self.resolve_in_module(root, rest, visited);
        }
        let api_mod_li = &self.api_mod_li;
        if rest.len() >= api_mod_li.len() && rest[..api_mod_li.len()] == api_mod_li[..] {
          // The API subtree always hangs off its own root, regardless of where
          // the referencing module lives.
          self.resolve_in_module(self.root_idx, &rest[api_mod_li.len()..], visited)
        } else {
          match self.ensure_pkg_root()? {
            Some(pkg_root) => self.resolve_in_module(pkg_root, rest, visited),
            None => Ok(TyTarget::Unknown),
          }
        }
      }
      "self" => self.resolve_in_module(mod_idx, &seg_li[1..], visited),
      "super" => {
        let mut base = mod_idx;
        let mut idx = 0;
        while idx < seg_li.len() && seg_li[idx] == "super" {
          let parent = match self.module_li[base].parent {
            Some(parent) => parent,
            None if base == self.root_idx => match self.ensure_pkg_root()? {
              Some(pkg_root) => pkg_root,
              None => return Ok(TyTarget::Unknown),
            },
            None => return Ok(TyTarget::Unknown),
          };
          base = parent;
          idx += 1;
        }
        self.resolve_in_module(base, &seg_li[idx..], visited)
      }
      _ => {
        // Local items and imports shadow both the parent scope and the prelude.
        let head = self.resolve_name(mod_idx, first, visited)?;
        if !matches!(head, TyTarget::Unknown) {
          return match head {
            TyTarget::Module(next) => self.resolve_in_module(next, &seg_li[1..], visited),
            _ => Ok(TyTarget::Unknown),
          };
        }
        // An alias may point at an external crate that is not loaded yet.
        if let Some(mut full) = self.use_alias_path(mod_idx, first)
          && !(full.len() == 1 && full[0] == first)
        {
          full.extend_from_slice(&seg_li[1..]);
          return self.resolve_path_in(mod_idx, &full, visited);
        }
        match first {
          "std" | "core" | "alloc" => self.resolve_std(&seg_li[1..]),
          "hio_api_core" => {
            let last = seg_li.last().map(String::as_str).unwrap_or("");
            if last == "Result" {
              return Ok(TyTarget::ApiResult);
            }
            if let Some(kind) = fw_kind(last) {
              return Ok(TyTarget::Fw(kind));
            }
            match self.ensure_crate("hio_api_core")? {
              Some(root) => self.resolve_in_module(root, &seg_li[1..], visited),
              None => Ok(TyTarget::Unknown),
            }
          }
          _ => match self.ensure_crate(first)? {
            Some(root) => self.resolve_in_module(root, &seg_li[1..], visited),
            None => Ok(TyTarget::Unknown),
          },
        }
      }
    }
  }

  /// Resolves a path under an already selected module without leaving it.
  fn resolve_in_module(
    &mut self,
    mut base: usize,
    seg_li: &[String],
    visited: &mut HashSet<String>,
  ) -> GenResult<TyTarget> {
    if seg_li.is_empty() {
      return Ok(TyTarget::Module(base));
    }
    let last = seg_li.len() - 1;
    for seg in &seg_li[..last] {
      let next = match self.module_li[base].mod_map.get(seg).copied() {
        Some(next) => next,
        None => match self.resolve_member(base, seg, visited)? {
          TyTarget::Module(next) => next,
          _ => return Ok(TyTarget::Unknown),
        },
      };
      base = next;
    }
    self.resolve_member(base, &seg_li[last], visited)
  }

  /// Resolves standard-library container paths.
  fn resolve_std(&self, seg_li: &[String]) -> GenResult<TyTarget> {
    let Some(last) = seg_li.last() else {
      return Ok(TyTarget::Unknown);
    };
    if let Some(prim) = prim_id(last) {
      return Ok(TyTarget::Prim(prim));
    }
    let target = builtin_kind(last).unwrap_or(TyTarget::Unknown);
    // Only `std::result::Result` is the wire `Result`, not `std::io::Result`.
    if matches!(target, TyTarget::Result)
      && seg_li
        .get(seg_li.len().saturating_sub(2))
        .map(String::as_str)
        != Some("result")
    {
      return Ok(TyTarget::Unknown);
    }
    Ok(target)
  }

  /// Resolves a bare name through the lexical scope, climbing parent modules.
  fn resolve_name(
    &mut self,
    mod_idx: usize,
    name: &str,
    visited: &mut HashSet<String>,
  ) -> GenResult<TyTarget> {
    let key = format!("n{mod_idx}:{name}");
    if !visited.insert(key.clone()) {
      return Ok(TyTarget::Unknown);
    }
    let out = self.resolve_name_body(mod_idx, name, visited);
    visited.remove(&key);
    out
  }

  /// Body of [`Self::resolve_name`] after cycle bookkeeping.
  fn resolve_name_body(
    &mut self,
    mod_idx: usize,
    name: &str,
    visited: &mut HashSet<String>,
  ) -> GenResult<TyTarget> {
    let resolved = self.resolve_member(mod_idx, name, visited)?;
    if !matches!(resolved, TyTarget::Unknown) {
      return Ok(resolved);
    }
    match self.module_li[mod_idx].parent {
      Some(parent) => self.resolve_name(parent, name, visited),
      None => Ok(TyTarget::Unknown),
    }
  }

  /// Resolves a name strictly inside one module, never climbing to its parent.
  fn resolve_member(
    &mut self,
    mod_idx: usize,
    name: &str,
    visited: &mut HashSet<String>,
  ) -> GenResult<TyTarget> {
    let key = format!("m{mod_idx}:{name}");
    if !visited.insert(key.clone()) {
      return Err(GenErr::new(format!(
        "circular `use` declaration while resolving `{name}`"
      )));
    }
    let out = self.resolve_member_body(mod_idx, name, visited);
    visited.remove(&key);
    out
  }

  /// Body of [`Self::resolve_member`] after cycle bookkeeping.
  fn resolve_member_body(
    &mut self,
    mod_idx: usize,
    name: &str,
    visited: &mut HashSet<String>,
  ) -> GenResult<TyTarget> {
    if let Some(&next) = self.module_li[mod_idx].mod_map.get(name) {
      return Ok(TyTarget::Module(next));
    }
    if let Some(&def) = self.module_li[mod_idx].def_map.get(name) {
      return Ok(self.map_result_def(TyTarget::Def(def)));
    }
    let use_path = self.module_li[mod_idx]
      .use_li
      .iter()
      .find(|u| u.alias == name)
      .map(|u| u.path.clone());
    if let Some(path) = use_path {
      return self.resolve_path_in(mod_idx, &path, visited);
    }
    let glob_li = self.module_li[mod_idx].glob_li.clone();
    for glob in glob_li {
      // `use X::*` does not bind the name `X` itself.
      if glob.len() == 1 && glob[0] == name {
        continue;
      }
      if let TyTarget::Module(next) = self.resolve_path_in(mod_idx, &glob, visited)? {
        let hit = self.resolve_member(next, name, visited)?;
        if !matches!(hit, TyTarget::Unknown) {
          return Ok(hit);
        }
      }
    }
    Ok(TyTarget::Unknown)
  }

  /// Recognizes the framework `Result` alias even when reached through a glob.
  fn map_result_def(&self, target: TyTarget) -> TyTarget {
    let TyTarget::Def(def_idx) = target else {
      return target;
    };
    let def = &self.def_li[def_idx];
    if def.name == "Result"
      && def.path_li.first().map(String::as_str) == Some("ext")
      && def.path_li.get(1).map(String::as_str) == Some("hio_api_core")
    {
      return TyTarget::ApiResult;
    }
    target
  }

  /// Explicit `use` target of one local name.
  fn use_alias_path(&self, mod_idx: usize, name: &str) -> Option<Vec<String>> {
    let mut cur = mod_idx;
    loop {
      if let Some(decl) = self.module_li[cur].use_li.iter().find(|u| u.alias == name) {
        return Some(decl.path.clone());
      }
      cur = self.module_li[cur].parent?;
    }
  }
}

//! Output plan that rejects colliding paths before the first byte is written.

use std::path::Path;

use ihash::HashMap;

use crate::{
  err::{GenErr, GenResult},
  util,
};

/// Output tree of one generated file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tree {
  /// Rust dispatcher tree.
  Rs,
  /// JavaScript and declaration tree.
  Js,
}

impl Tree {
  /// Prefix that keeps the two trees from colliding with each other.
  const fn tag(self) -> &'static str {
    match self {
      Self::Rs => "rs",
      Self::Js => "js",
    }
  }
}

/// One planned file.
struct PlanFile {
  /// Output tree.
  tree: Tree,
  /// Path segments below the tree root.
  seg_li: Vec<String>,
  /// File text.
  text: String,
}

/// Every generated file, deduplicated on its case-folded path.
///
/// Both trees are planned and checked in full before `write` touches the disk,
/// so a conflict never leaves a half written tree behind. File systems that
/// fold case would merge `Foo.rs` and `foo.rs`, hence the check is ASCII case
/// insensitive regardless of the host file system. Non-ASCII paths are
/// rejected because they fold differently across file systems (`ß` folds to
/// `ss` on APFS but not on NTFS), so only ASCII paths compare the same
/// everywhere.
#[derive(Default)]
pub struct Plan {
  /// Planned files in write order.
  file_li: Vec<PlanFile>,
  /// Folded path to the first original path.
  path_map: HashMap<String, String>,
}

impl Plan {
  /// Plans one Rust file.
  pub fn rs(&mut self, name: String, text: String) -> GenResult<()> {
    self.push(Tree::Rs, vec![name], text)
  }

  /// Plans one JavaScript or declaration file.
  pub fn js(&mut self, seg_li: Vec<String>, text: String) -> GenResult<()> {
    self.push(Tree::Js, seg_li, text)
  }

  /// Plans one file, rejecting any path that an ASCII case folding file system
  /// would merge with an already planned one.
  ///
  /// Non-ASCII paths are rejected up front because no folding rule in the
  /// standard library matches every host file system.
  fn push(&mut self, tree: Tree, seg_li: Vec<String>, text: String) -> GenResult<()> {
    let path = format!("{}/{}", tree.tag(), seg_li.join("/"));
    if !path.is_ascii() {
      return Err(GenErr::new(format!(
        "generated output path `{path}` is not ASCII; generated paths must be ASCII to fold consistently on every file system"
      )));
    }
    let key = path.to_ascii_lowercase();
    if let Some(first) = self.path_map.insert(key, path.clone()) {
      return Err(GenErr::new(format!(
        "generated output path conflict: `{first}` and `{path}` map to the same path on a case-insensitive filesystem"
      )));
    }
    self.file_li.push(PlanFile { tree, seg_li, text });
    Ok(())
  }

  /// Writes every planned file.
  pub fn write(&self, rs_dir: &Path, js_dir: &Path) -> GenResult<()> {
    for file in &self.file_li {
      let root = match file.tree {
        Tree::Rs => rs_dir,
        Tree::Js => js_dir,
      };
      let mut path = root.to_path_buf();
      path.extend(&file.seg_li);
      util::write_out(&path, &file.text)?;
    }
    Ok(())
  }
}

//! Intrusive link header and FIFO list shared by both node types.

use core::{
  mem::offset_of,
  ptr::{self, NonNull},
};

use super::{BlockNode, WaitNode};

/// Intrusive doubly-linked list header embedded at offset zero of every node
/// that joins a registry list.
///
/// Keeping one layout shared by async and blocking nodes lets [`LinkList`] walk
/// either node type through a single implementation.
#[repr(C)]
pub(crate) struct Link {
  pub(crate) prev: *mut Link,
  pub(crate) next: *mut Link,
  pub(crate) linked: bool,
}

impl Link {
  #[inline]
  pub(crate) const fn new() -> Self {
    Self {
      prev: ptr::null_mut(),
      next: ptr::null_mut(),
      linked: false,
    }
  }
}

// `LinkList` casts a node pointer to its intrusive `Link` header, so the header
// must sit at offset zero of every node type the list stores.
const _: () = assert!(offset_of!(WaitNode, link) == 0);
const _: () = assert!(offset_of!(BlockNode, link) == 0);

/// Doubly-linked FIFO of stack-pinned nodes.
///
/// Every operation is unsafe and requires the owning registry mutex: the nodes
/// live on caller stacks, so their addresses stay stable but their links are
/// only coherent while that one lock is held.
pub(crate) struct LinkList<N: LinkNode> {
  head: *mut N,
  tail: *mut N,
  len: usize,
}

impl<N: LinkNode> LinkList<N> {
  #[inline]
  pub(crate) const fn new() -> Self {
    Self {
      head: ptr::null_mut(),
      tail: ptr::null_mut(),
      len: 0,
    }
  }

  /// Whether the list holds no node.
  #[inline]
  pub(crate) fn is_empty(&self) -> bool {
    self.len == 0
  }

  /// Appends `node` at the FIFO tail.
  ///
  /// # Safety
  ///
  /// The caller holds the registry mutex, `node` is pinned, and it is not
  /// linked into any list.
  pub(crate) unsafe fn push_back(&mut self, node: *mut N) {
    // SAFETY: the caller holds the mutex and `node` is pinned.
    let link = unsafe { N::link(node) };
    // SAFETY: the caller guarantees `node` is unlinked and pinned.
    unsafe {
      debug_assert!(!(*link).linked);
      (*link).prev = self.tail.cast::<Link>();
      (*link).next = ptr::null_mut();
      (*link).linked = true;
      if self.tail.is_null() {
        self.head = node;
      } else {
        // SAFETY: `tail` is linked and pinned while the mutex is held.
        (*N::link(self.tail)).next = link;
      }
    }
    self.tail = node;
    self.len += 1;
  }

  /// Removes and returns the oldest node.
  ///
  /// # Safety
  ///
  /// The caller holds the registry mutex and every linked node is pinned.
  pub(crate) unsafe fn pop_front(&mut self) -> Option<NonNull<N>> {
    let head = NonNull::new(self.head)?;
    // SAFETY: `head` is linked and pinned under the mutex.
    unsafe {
      let link = N::link(head.as_ptr());
      let next = (*link).next.cast::<N>();
      (*link).prev = ptr::null_mut();
      (*link).next = ptr::null_mut();
      (*link).linked = false;
      self.head = next;
      if next.is_null() {
        self.tail = ptr::null_mut();
      } else {
        // SAFETY: `next` is linked and pinned under the mutex.
        (*N::link(next)).prev = ptr::null_mut();
      }
    }
    self.len -= 1;
    Some(head)
  }

  /// Unlinks `node`; returns `false` when it was not linked.
  ///
  /// # Safety
  ///
  /// The caller holds the registry mutex and `node` is pinned.
  pub(crate) unsafe fn unlink(&mut self, node: *mut N) -> bool {
    // SAFETY: the caller holds the mutex and `node` is pinned.
    let link = unsafe { N::link(node) };
    // SAFETY: the caller guarantees `node` is pinned.
    unsafe {
      if !(*link).linked {
        return false;
      }
      let prev = (*link).prev.cast::<N>();
      let next = (*link).next.cast::<N>();
      if prev.is_null() {
        self.head = next;
      } else {
        // SAFETY: `prev` is linked and pinned under the mutex.
        (*N::link(prev)).next = next.cast::<Link>();
      }
      if next.is_null() {
        self.tail = prev;
      } else {
        // SAFETY: `next` is linked and pinned under the mutex.
        (*N::link(next)).prev = prev.cast::<Link>();
      }
      (*link).prev = ptr::null_mut();
      (*link).next = ptr::null_mut();
      (*link).linked = false;
    }
    self.len -= 1;
    true
  }
}

/// Node type accepted by [`LinkList`].
pub(crate) trait LinkNode: Sized {
  /// Returns the intrusive header embedded at offset zero of `node`.
  ///
  /// # Safety
  ///
  /// `node` must point to a live node that is pinned until it leaves the list.
  unsafe fn link(node: *mut Self) -> *mut Link;
}

impl LinkNode for WaitNode {
  #[inline]
  unsafe fn link(node: *mut Self) -> *mut Link {
    // SAFETY: forwarded from the trait contract.
    unsafe { (*node).link.get() }
  }
}

impl LinkNode for BlockNode {
  #[inline]
  unsafe fn link(node: *mut Self) -> *mut Link {
    // SAFETY: forwarded from the trait contract.
    unsafe { (*node).link.get() }
  }
}

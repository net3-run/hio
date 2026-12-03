//! Live HTTP/2 connections of one client and their idle sweep.

use std::{
  cell::{Cell, RefCell},
  rc::Rc,
};

use hio_exec::{ReclaimId, WeakReclaim, try_register_reclaim, unregister_reclaim};
use hio_trait::{Clock, ReclaimHook};
use ihash::HashMap;

use super::{AlpnPolicy, Client, ClientCore, ReqDriver, conn::H2Sock};
use crate::{
  auth::{Scheme, SmolAuth},
  h2::H2Conn,
};

/// Multiplexed connections kept across distinct sites before eviction starts.
const H2_SITE_MAX: usize = 64;

/// One multiplexed connection and the tick it last became idle.
pub(super) struct H2Entry<D: ReqDriver> {
  /// Live multiplexed connection.
  conn: Rc<H2Conn<H2Sock<D>>>,
  /// Timestamp of the last tick that saw no active stream, or `0` while busy.
  idle_ns: Cell<u64>,
}

/// Live HTTP/2 connections of one client keyed by site.
pub(super) type H2Map<D> = RefCell<HashMap<SmolAuth, H2Entry<D>>>;

impl<D: ReqDriver, C: Clock + 'static> ClientCore<D, C> {
  /// Registers the 1 Hz sweep that retires idle HTTP/2 connections.
  ///
  /// The call is idempotent and needs an entered core context, so the request
  /// path repeats it cheaply until the first registration succeeds.
  pub(super) fn register_sweep(self: &Rc<Self>) {
    if self.sweep_id.get().is_some() {
      return;
    }
    let hook = Rc::new(H2Sweep {
      slot: WeakReclaim::new(self),
      id: Cell::new(None),
    });
    let dyn_hook: Rc<dyn ReclaimHook> = Rc::clone(&hook) as Rc<dyn ReclaimHook>;
    if let Ok(id) = try_register_reclaim(dyn_hook) {
      hook.id.set(Some(id));
      self.sweep_id.set(Some(id));
    }
  }

  /// Retires multiplexed connections that stayed idle past the pool timeout.
  ///
  /// A connection with an active stream stays; the first tick that sees it idle
  /// stamps the moment, so the timeout is measured from the end of the last
  /// exchange rather than from the last request.
  fn sweep_h2(&self, now_ns: u64) {
    let ttl_ns = self.h1_pool.cfg().idle_timeout_ns();
    let mut map = self.h2_map.borrow_mut();
    map.retain(|_, entry| {
      if !entry.conn.is_usable() {
        return false;
      }
      if entry.conn.active_cnt() != 0 {
        entry.idle_ns.set(0);
        return true;
      }
      let idle = entry.idle_ns.get();
      if idle == 0 {
        entry.idle_ns.set(now_ns.max(1));
        return true;
      }
      now_ns.saturating_sub(idle) < ttl_ns
    });
    // Drop the sites the sweep retired from the LRU as well.
    self
      .h2_lru
      .borrow_mut()
      .retain(|auth| map.contains_key(auth));
  }

  /// Moves `auth` to the most-recently-used end of the multiplexed LRU.
  fn h2_touch(&self, auth: &SmolAuth) {
    let mut lru = self.h2_lru.borrow_mut();
    if let Some(pos) = lru.iter().position(|cur| cur == auth) {
      lru.remove(pos);
    }
    lru.push_back(auth.clone());
  }

  /// Removes `auth` from the multiplexed LRU.
  fn h2_forget(&self, auth: &SmolAuth) {
    let mut lru = self.h2_lru.borrow_mut();
    if let Some(pos) = lru.iter().position(|cur| cur == auth) {
      lru.remove(pos);
    }
  }

  /// Pops the least-recently-used site that still has a live connection.
  fn h2_victim(&self, map: &HashMap<SmolAuth, H2Entry<D>>) -> Option<SmolAuth> {
    let mut lru = self.h2_lru.borrow_mut();
    while let Some(auth) = lru.pop_front() {
      if map.contains_key(&auth) {
        return Some(auth);
      }
    }
    None
  }
}

impl<D: ReqDriver, C: Clock + 'static> Client<D, C> {
  /// Whether HTTP/2 may serve `auth` under the configured policy.
  pub(super) fn h2_allowed(&self, auth: &SmolAuth) -> bool {
    match auth.scheme() {
      Scheme::Http => self.core.cfg.alpn == AlpnPolicy::H2PriorKnowledge,
      Scheme::Https => self.core.cfg.alpn != AlpnPolicy::Http1Only,
    }
  }

  /// Returns a usable multiplexed connection for `auth`.
  pub(super) fn h2_lookup(&self, auth: &SmolAuth) -> Option<Rc<H2Conn<H2Sock<D>>>> {
    let mut map = self.core.h2_map.borrow_mut();
    if let Some(entry) = map.get(auth)
      && entry.conn.is_usable()
    {
      entry.idle_ns.set(0);
      let conn = Rc::clone(&entry.conn);
      drop(map);
      self.core.h2_touch(auth);
      return Some(conn);
    }
    map.remove(auth);
    drop(map);
    self.core.h2_forget(auth);
    None
  }

  /// Records `conn` as the multiplexed connection of `auth`.
  ///
  /// The map is bounded: once it reaches [`H2_SITE_MAX`], unusable entries are
  /// dropped first and the least-recently-used live site is evicted if every
  /// entry is still healthy. A connection kept alive by an active stream stays
  /// open until that stream releases its handle.
  pub(super) fn h2_store(&self, auth: &SmolAuth, conn: Rc<H2Conn<H2Sock<D>>>) {
    let mut map = self.core.h2_map.borrow_mut();
    if map.len() >= H2_SITE_MAX {
      map.retain(|_, entry| entry.conn.is_usable());
    }
    while map.len() >= H2_SITE_MAX {
      let Some(victim) = self.core.h2_victim(&map) else {
        break;
      };
      map.remove(&victim);
    }
    map.insert(
      auth.clone(),
      H2Entry {
        conn,
        idle_ns: Cell::new(0),
      },
    );
    drop(map);
    self.core.h2_touch(auth);
  }
}

/// 1 Hz hook that retires the idle multiplexed connections of one client.
struct H2Sweep<D: ReqDriver, C: Clock + 'static> {
  /// Weak client target.
  slot: WeakReclaim<ClientCore<D, C>>,
  /// Handle of the registration, taken by the tick that finds the client gone.
  id: Cell<Option<ReclaimId>>,
}

impl<D: ReqDriver, C: Clock + 'static> ReclaimHook for H2Sweep<D, C> {
  fn on_reclaim(&self, now_ns: u64) {
    self.slot.on_reclaim(now_ns);
    if !self.slot.is_alive()
      && let Some(id) = self.id.take()
    {
      unregister_reclaim(id);
    }
  }

  #[inline]
  fn has_reclaim(&self) -> bool {
    self.slot.has_reclaim()
  }

  #[inline]
  fn is_alive(&self) -> bool {
    self.slot.is_alive()
  }
}

impl<D: ReqDriver, C: Clock + 'static> ReclaimHook for ClientCore<D, C> {
  fn on_reclaim(&self, now_ns: u64) {
    self.sweep_h2(now_ns);
  }
}

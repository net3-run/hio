//! Bounded TTL answer cache with a compact LRU and in-flight coalescing.
//!
//! A successful answer is copied into a fixed-capacity slot table. Slots are
//! reused from a free list, so a cache at its bound never grows; the least
//! recently used answer leaves first. Every entry carries an absolute expiry
//! reading of the clock the cache was built with, and the 1 Hz
//! [`ReclaimHook`] drains expired entries while the core is otherwise idle.
//!
//! Two callers that ask for the same `(name, type)` at the same time share one
//! network query. The first call becomes the leader, every later call waits on
//! the leader's [`Notify`] and reads the same `Rc` result.

use core::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};

use hio_exec::{ReclaimId, SystemClock, try_register_reclaim, unregister_reclaim};
use hio_sync::Notify;
use hio_trait::{Clock, ReclaimHook};
use ihash::{HashMap, HashMapExt};

use crate::{
  AddrList,
  codec::QType,
  conf::normalize_name_into,
  error::{DnsError, Result},
};

/// Slot index that names no entry.
const NIL: u32 = u32::MAX;
/// Nanoseconds in one second.
const NS_PER_SEC: u64 = 1_000_000_000;
/// Number of record types a host can cache at once.
const QTYPE_CNT: usize = 3;

/// Position of `qtype` in a per-host slot array.
const fn qtype_idx(qtype: QType) -> usize {
  match qtype {
    QType::A => 0,
    QType::Aaaa => 1,
    QType::Txt => 2,
  }
}

/// Identity of one cached or in-flight lookup.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct QueryKey {
  /// Normalized lower-case host name, shared with the cache index.
  host: Rc<str>,
  /// Record type of the lookup.
  qtype: QType,
}

impl QueryKey {
  /// Normalizes `host` and pairs it with `qtype`.
  ///
  /// # Errors
  ///
  /// Returns [`DnsError::InvalidName`] for an empty name, an empty label or an
  /// oversized name.
  pub fn new(host: &str, qtype: QType) -> Result<Self> {
    let norm = normalize_name_into(host).ok_or(DnsError::InvalidName)?;
    Ok(Self {
      host: Rc::from(norm.name.as_ref()),
      qtype,
    })
  }

  /// Pairs an already normalized host name with `qtype`.
  ///
  /// The resolver normalizes on the stack before it reaches this point, so the
  /// name copies once, straight into the shared `Rc`, and only when a network
  /// query is unavoidable.
  #[inline]
  pub(crate) fn from_normalized(host: &str, qtype: QType) -> Self {
    Self {
      host: Rc::from(host),
      qtype,
    }
  }

  /// Normalized host name.
  #[inline]
  pub fn host(&self) -> &str {
    &self.host
  }

  /// Record type of the lookup.
  #[inline]
  pub const fn qtype(&self) -> QType {
    self.qtype
  }
}

/// One answer held in the slot table.
struct CacheNode {
  /// Key the answer belongs to.
  key: QueryKey,
  /// Address records of the answer, shared with every reader of the entry.
  addr_li: Rc<AddrList>,
  /// Absolute clock reading after which the answer is stale.
  expire_ns: u64,
  /// Less recently used neighbour.
  prev: u32,
  /// More recently used neighbour.
  next: u32,
}

/// Mutable state of [`DnsCache`].
struct CacheInner {
  /// Slot table; vacated slots stay `None` until they are reused.
  node_li: Vec<Option<CacheNode>>,
  /// Slots currently free.
  vacant_li: Vec<u32>,
  /// Host name to the slot of each record type, [`NIL`] when absent.
  key_map: HashMap<Rc<str>, [u32; QTYPE_CNT]>,
  /// Most recently used slot.
  head: u32,
  /// Least recently used slot.
  tail: u32,
  /// Number of live entries.
  entry_cnt: usize,
  /// Hard bound on live entries.
  max_entry: usize,
  /// Smallest expiry reading of any live entry, so a sweep before it is a no-op.
  min_expire_ns: u64,
}

impl CacheInner {
  /// Creates an empty slot table.
  fn new(max_entry: usize) -> Self {
    Self {
      node_li: Vec::new(),
      vacant_li: Vec::new(),
      key_map: HashMap::new(),
      head: NIL,
      tail: NIL,
      entry_cnt: 0,
      max_entry,
      min_expire_ns: u64::MAX,
    }
  }

  /// Borrows slot `idx`, or `None` when the index names no live slot.
  fn node(&self, idx: u32) -> Option<&CacheNode> {
    self
      .node_li
      .get(usize::try_from(idx).ok()?)
      .and_then(Option::as_ref)
  }

  /// Mutably borrows slot `idx`, or `None` when the index names no live slot.
  fn node_mut(&mut self, idx: u32) -> Option<&mut CacheNode> {
    self
      .node_li
      .get_mut(usize::try_from(idx).ok()?)
      .and_then(Option::as_mut)
  }

  /// Unlinks slot `idx` from the LRU chain.
  fn detach(&mut self, idx: u32) {
    let Some(node) = self.node(idx) else {
      return;
    };
    let (prev, next) = (node.prev, node.next);
    if prev == NIL {
      self.head = next;
    } else if let Some(prev_node) = self.node_mut(prev) {
      prev_node.next = next;
    }
    if next == NIL {
      self.tail = prev;
    } else if let Some(next_node) = self.node_mut(next) {
      next_node.prev = prev;
    }
  }

  /// Links slot `idx` at the most recently used end.
  fn push_front(&mut self, idx: u32) {
    let head = self.head;
    let Some(node) = self.node_mut(idx) else {
      return;
    };
    node.prev = NIL;
    node.next = head;
    if head == NIL {
      self.tail = idx;
    } else if let Some(head_node) = self.node_mut(head) {
      head_node.prev = idx;
    }
    self.head = idx;
  }

  /// Removes slot `idx` from the table and returns its key.
  ///
  /// The host stays in `key_map` while its other record type is still cached,
  /// and leaves once both slots are empty, so a host never leaves an empty
  /// array behind.
  fn remove_slot(&mut self, idx: u32) -> Option<QueryKey> {
    self.node(idx)?;
    self.detach(idx);
    let index = usize::try_from(idx).ok()?;
    let node = self.node_li.get_mut(index)?.take()?;
    let host = node.key.host();
    let qidx = qtype_idx(node.key.qtype());
    let mut drop_key = false;
    if let Some(slot) = self.key_map.get_mut(host) {
      slot[qidx] = NIL;
      drop_key = slot.iter().all(|&slot_idx| slot_idx == NIL);
    }
    if drop_key {
      self.key_map.remove(host);
    }
    self.vacant_li.push(idx);
    self.entry_cnt = self.entry_cnt.saturating_sub(1);
    if self.entry_cnt == 0 {
      // An empty table has no expiry to wait for, so the next sweep returns
      // without walking the vacated slots.
      self.min_expire_ns = u64::MAX;
    }
    Some(node.key)
  }

  /// Looks `(host, qtype)` up, drops a stale answer and refreshes the LRU order.
  ///
  /// Borrowing the host as a `&str` keeps the cache-hit path free of the key
  /// allocation, an entry that is already at the head needs no relink, and the
  /// clock is only read once a live entry is known to exist.
  #[inline]
  fn get_str<C: Clock>(&mut self, host: &str, qtype: QType, clock: &C) -> Option<AddrList> {
    self
      .get_rc_str(host, qtype, clock)
      .map(|addr_li| addr_li.as_ref().clone())
  }

  /// Looks `(host, qtype)` up and shares the stored answer.
  ///
  /// The entry already owns the answer behind an `Rc`, so a resolver hit can
  /// hand that handle to its caller and copy the list only when the caller
  /// really needs an owned [`AddrList`].
  #[inline]
  fn get_rc_str<C: Clock>(&mut self, host: &str, qtype: QType, clock: &C) -> Option<Rc<AddrList>> {
    let idx = self.key_map.get(host)?[qtype_idx(qtype)];
    if idx == NIL {
      return None;
    }
    // The key lookup comes first, so a miss never reads the clock at all.
    let expired = self
      .node(idx)
      .is_none_or(|node| node.expire_ns <= clock.now_ns());
    if expired {
      self.remove_slot(idx);
      return None;
    }
    let addr_li = Rc::clone(&self.node(idx)?.addr_li);
    if self.head != idx {
      self.detach(idx);
      self.push_front(idx);
    }
    Some(addr_li)
  }

  /// Looks `key` up, drops a stale answer and refreshes the LRU order.
  #[inline]
  fn get<C: Clock>(&mut self, key: &QueryKey, clock: &C) -> Option<AddrList> {
    self.get_str(key.host(), key.qtype(), clock)
  }

  /// Inserts or refreshes `key` and evicts the least recently used entries.
  fn insert(&mut self, key: QueryKey, addr_li: Rc<AddrList>, expire_ns: u64) {
    if self.max_entry == 0 {
      return;
    }
    let qidx = qtype_idx(key.qtype());
    let existing = self.key_map.get(key.host()).map_or(NIL, |slot| slot[qidx]);
    if existing != NIL {
      if let Some(node) = self.node_mut(existing) {
        node.addr_li = addr_li;
        node.expire_ns = expire_ns;
      }
      if self.head != existing {
        self.detach(existing);
        self.push_front(existing);
      }
      self.min_expire_ns = self.min_expire_ns.min(expire_ns);
      return;
    }
    while self.entry_cnt >= self.max_entry && self.tail != NIL {
      let tail = self.tail;
      self.remove_slot(tail);
    }
    let idx = match self.vacant_li.pop() {
      Some(idx) => idx,
      None => u32::try_from(self.node_li.len()).unwrap_or(NIL),
    };
    if idx == NIL {
      return;
    }
    let slot = usize::try_from(idx).unwrap_or(usize::MAX);
    if slot > self.node_li.len() {
      return;
    }
    // The free list only holds slots that already exist, so placement below
    // cannot fail once the index is known to be in bounds.
    if let Some(host_slot) = self.key_map.get_mut(key.host()) {
      host_slot[qidx] = idx;
    } else {
      let mut host_slot = [NIL; QTYPE_CNT];
      host_slot[qidx] = idx;
      self.key_map.insert(Rc::clone(&key.host), host_slot);
    }
    let node = CacheNode {
      key,
      addr_li,
      expire_ns,
      prev: NIL,
      next: NIL,
    };
    if slot == self.node_li.len() {
      self.node_li.push(Some(node));
    } else {
      self.node_li[slot] = Some(node);
    }
    self.entry_cnt += 1;
    self.min_expire_ns = self.min_expire_ns.min(expire_ns);
    self.push_front(idx);
  }

  /// Drops every entry whose expiry reading passed.
  ///
  /// The cached minimum expiry skips the whole scan while no entry can be
  /// stale, which is the common case for a 1 Hz sweep over long TTLs.
  fn evict_expired(&mut self, now_ns: u64) -> usize {
    if now_ns < self.min_expire_ns {
      return 0;
    }
    let mut idx = 0usize;
    let mut cnt = 0usize;
    let mut min_expire_ns = u64::MAX;
    while idx < self.node_li.len() {
      let expire_ns = self.node_li[idx].as_ref().map(|node| node.expire_ns);
      match expire_ns {
        Some(expire_ns) if expire_ns <= now_ns => {
          self.remove_slot(u32::try_from(idx).unwrap_or(NIL));
          cnt += 1;
        }
        Some(expire_ns) => min_expire_ns = min_expire_ns.min(expire_ns),
        None => {}
      }
      idx += 1;
    }
    self.min_expire_ns = min_expire_ns;
    cnt
  }
}

/// Transport leg a coalesced lookup runs over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Leg {
  /// Datagram path.
  Udp,
  /// Stream retry taken after a truncated datagram.
  #[cfg(feature = "tcp")]
  Tcp,
}

/// Identity of one in-flight lookup.
///
/// The answer cache is keyed by [`QueryKey`] alone, but an in-flight query is
/// also bound to its transport: a stream retry must never wait on a datagram
/// leader that is about to report the same truncation.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct InflightKey {
  /// Answer key of the lookup.
  key: QueryKey,
  /// Transport leg of the lookup.
  leg: Leg,
}

/// Shared outcome of one in-flight query.
pub(crate) struct Inflight {
  /// Wakes every waiter once the leader stored the outcome or was abandoned.
  notify: Notify,
  /// Outcome of the leader, absent until it finishes. The address list stays
  /// behind an `Rc` and the error is `Copy`, so reading the outcome is cheap.
  out: RefCell<Option<Result<Rc<AddrList>>>>,
  /// Set when the leader vanished without an answer, which is not the same as a
  /// failed query: the waiters must join again instead of reporting an error.
  abandoned: Cell<bool>,
}

/// Why one wait on an [`Inflight`] slot ended.
pub(crate) enum WaitOutcome {
  /// The leader published an outcome, success or failure.
  Done(Result<AddrList>),
  /// The leader was cancelled before it queried, so every waiter has to retry.
  Abandoned,
}

impl Inflight {
  /// Creates an in-flight slot with no outcome yet.
  fn new() -> Self {
    Self {
      notify: Notify::new(),
      out: RefCell::new(None),
      abandoned: Cell::new(false),
    }
  }

  /// Waits for the leader and returns a private copy of its outcome.
  pub(crate) async fn wait(&self) -> WaitOutcome {
    loop {
      // A finished outcome clones cheaply: the list is `Rc`-shared and the
      // error is `Copy`.
      let out = self.out.borrow().clone();
      if let Some(out) = out {
        return WaitOutcome::Done(out.map(|addr_li| addr_li.as_ref().clone()));
      }
      // `abandon` stores no outcome, so the two flags never race: a slot is
      // either completed once or abandoned once.
      if self.abandoned.get() {
        return WaitOutcome::Abandoned;
      }
      self.notify.notified().await;
    }
  }
}

/// Which half of a coalesced lookup the caller owns.
pub(crate) enum JoinRole {
  /// Caller must run the query and complete the slot.
  Lead(Rc<Inflight>),
  /// Caller must wait for the leader.
  Wait(Rc<Inflight>),
}

/// Bounded TTL cache with in-flight coalescing.
pub struct DnsCache<C: Clock + 'static = SystemClock> {
  /// LRU and TTL state.
  inner: RefCell<CacheInner>,
  /// In-flight lookups keyed by answer key and transport leg.
  inflight_map: RefCell<HashMap<InflightKey, Rc<Inflight>>>,
  /// Clock shared with the resolver that inserts entries.
  clock: Rc<C>,
  /// Reclaim hook handle, present while the cache is registered.
  reclaim_id: Cell<Option<ReclaimId>>,
}

impl DnsCache<SystemClock> {
  /// Creates a cache of at most `max_entry` answers on the system clock.
  pub fn new(max_entry: usize) -> Rc<Self> {
    Self::with_clock(max_entry, Rc::new(SystemClock::new()))
  }
}

impl<C: Clock + 'static> DnsCache<C> {
  /// Creates a cache that reads `clock` for TTL bookkeeping.
  pub fn with_clock(max_entry: usize, clock: Rc<C>) -> Rc<Self> {
    let cache = Rc::new(Self {
      inner: RefCell::new(CacheInner::new(max_entry)),
      inflight_map: RefCell::new(HashMap::new()),
      clock,
      reclaim_id: Cell::new(None),
    });
    cache.enable_reclaim();
    cache
  }

  /// Registers the 1 Hz eviction hook when a core context is entered.
  ///
  /// The call is idempotent, so a resolver can repeat it on every lookup
  /// without paying more than one `Option` read.
  pub fn enable_reclaim(self: &Rc<Self>) {
    if self.reclaim_id.get().is_some() {
      return;
    }
    let hook: Rc<dyn ReclaimHook> = Rc::new(CacheHook {
      cache: Rc::downgrade(self),
    });
    if let Ok(id) = try_register_reclaim(hook) {
      self.reclaim_id.set(Some(id));
    }
  }

  /// Current clock reading used for TTL bookkeeping.
  #[inline]
  pub fn now_ns(&self) -> u64 {
    self.clock.now_ns()
  }

  /// Number of live entries.
  #[inline]
  pub fn len(&self) -> usize {
    self.inner.borrow().entry_cnt
  }

  /// Whether the cache holds no live entry.
  #[inline]
  pub fn is_empty(&self) -> bool {
    self.len() == 0
  }

  /// Stores `addr_li` under `key` for `ttl` seconds from the current reading.
  pub fn insert(&self, key: QueryKey, addr_li: AddrList, ttl: u32) {
    let ttl_ns = u64::from(ttl).saturating_mul(NS_PER_SEC);
    let expire_ns = self.now_ns().saturating_add(ttl_ns);
    self
      .inner
      .borrow_mut()
      .insert(key, Rc::new(addr_li), expire_ns);
  }

  /// Reads a normalized host name and shares the answer with the cache.
  ///
  /// The hot resolver path never copies the list itself: the cache and the
  /// caller hold the same `Rc`, and only a caller that needs an owned
  /// [`AddrList`] clones it.
  pub(crate) fn get_rc_str(&self, host: &str, qtype: QType) -> Option<Rc<AddrList>> {
    self
      .inner
      .borrow_mut()
      .get_rc_str(host, qtype, &*self.clock)
  }

  /// Reads `key`, refreshing its LRU position.
  pub fn get(&self, key: &QueryKey) -> Option<AddrList> {
    self.inner.borrow_mut().get(key, &*self.clock)
  }

  /// Drops every expired entry and reports how many left.
  pub fn evict_expired(&self) -> usize {
    let now_ns = self.now_ns();
    self.inner.borrow_mut().evict_expired(now_ns)
  }

  /// Joins the in-flight query for `(key, leg)`, or becomes its leader.
  pub(crate) fn join(&self, key: &QueryKey, leg: Leg) -> JoinRole {
    let inflight_key = InflightKey {
      key: key.clone(),
      leg,
    };
    let mut inflight_map = self.inflight_map.borrow_mut();
    if let Some(state) = inflight_map.get(&inflight_key) {
      return JoinRole::Wait(Rc::clone(state));
    }
    let state = Rc::new(Inflight::new());
    inflight_map.insert(inflight_key, Rc::clone(&state));
    JoinRole::Lead(state)
  }

  /// Publishes the leader outcome, caches a success and wakes every waiter.
  ///
  /// The address list travels behind one `Rc`: the cache and the in-flight
  /// slot share it, so completion deep-copies the answer neither for the cache
  /// nor a second time for the leader's own read-back.
  pub(crate) fn complete(
    &self,
    key: &QueryKey,
    leg: Leg,
    state: &Rc<Inflight>,
    out: Result<Rc<AddrList>>,
    ttl: u32,
  ) {
    if let Ok(addr_li) = &out
      && ttl > 0
    {
      let ttl_ns = u64::from(ttl).saturating_mul(NS_PER_SEC);
      let expire_ns = self.now_ns().saturating_add(ttl_ns);
      self
        .inner
        .borrow_mut()
        .insert(key.clone(), Rc::clone(addr_li), expire_ns);
    }
    self.remove_inflight(key, leg);
    *state.out.borrow_mut() = Some(out);
    state.notify.notify_waiter_li();
  }

  /// Releases the in-flight entry of `(key, leg)` without an outcome.
  ///
  /// The leader was cancelled by its own caller, so no answer failed and none
  /// arrived: the slot is marked abandoned and the entry leaves the table, which
  /// lets the next lookup of the same key lead the query itself. Reporting a
  /// timeout here would hand every waiter an error that no name server produced.
  pub(crate) fn abandon(&self, key: &QueryKey, leg: Leg, state: &Rc<Inflight>) {
    self.remove_inflight(key, leg);
    state.abandoned.set(true);
    state.notify.notify_waiter_li();
  }

  /// Drops the in-flight entry of `(key, leg)` from the table.
  fn remove_inflight(&self, key: &QueryKey, leg: Leg) {
    let removed = self.inflight_map.borrow_mut().remove(&InflightKey {
      key: key.clone(),
      leg,
    });
    // The `Rc` leaves the borrow before it drops, so a destructor may re-enter
    // the cache.
    drop(removed);
  }
}

/// Reclaim hook that does not keep the cache alive.
///
/// The executor registry stores a strong `Rc` of every hook, so a hook that
/// owned the cache would keep it alive forever and its `Drop` would never
/// unregister. The weak reference lets the cache leave once the last resolver
/// releases it, and a tick that finds it gone is a no-op.
struct CacheHook<C: Clock + 'static> {
  /// Cache this hook evicts, when it is still alive.
  cache: Weak<DnsCache<C>>,
}

impl<C: Clock + 'static> ReclaimHook for CacheHook<C> {
  fn on_reclaim(&self, _now_ns: u64) {
    if let Some(cache) = self.cache.upgrade() {
      cache.evict_expired();
    }
  }
}

impl<C: Clock + 'static> Drop for DnsCache<C> {
  fn drop(&mut self) {
    if let Some(id) = self.reclaim_id.take() {
      unregister_reclaim(id);
    }
  }
}

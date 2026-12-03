#![cfg_attr(not(feature = "std"), no_std)]
//! Low-memory slot and intrusive linked node base for hio.
//!
//! The crate compiles under `#![no_std]` with `alloc`; the optional `std`
//! feature only forwards to `hio_trait/std` and changes no layout or signature.

extern crate alloc;

mod defer;
mod gen_slab;
mod guard;
mod hook_list;
mod key;
mod list;
mod paged;
mod paged_gen;
mod ready_key;
mod signal;
mod slab;
mod slot;
mod waker;
mod weak_hook;

pub use defer::{DeferOwner, DeferQueue};
pub use gen_slab::GenSlab;
pub use guard::{
  BatchMutRawGuard, BatchRawGuard, BufRawGuard, RawGuard, VecMutRawGuard, VecRawGuard,
};
pub use hook_list::{HookDrainList, IDLE_CAP};
pub use list::{DrainGuard, IntrusiveList, LinkNode, LinkTarget};
pub use paged::{Page, PagedSlab, SLOT_PER_PAGE};
pub use paged_gen::{PAGE_SLOT_CNT, PagedGenSlab, SlabKey};
pub use ready_key::{GEN_MAX, READY_PER_SEG, ReadyKey};
pub use signal::{SignalPoll, SignalTable};
pub use slab::Slab;
pub use slot::{CompleteAction, IN_FLIGHT_GEN_MAX, InFlightSlot, SlotCtx, SlotKey, SlotState};
pub use waker::WakerSlot;
pub use weak_hook::WeakHookList;

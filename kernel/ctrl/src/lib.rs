//! Single-core `!Send` asynchronous control primitives for `hio`.
//!
//! Covers jittered exponential backoff, keyed sliding-window rate limiting,
//! monotonic deadline checks, and single-flight request coalescing without
//! atomic synchronization or cross-thread overhead.

mod backoff;
mod deadline;
mod flight;
mod rate;

pub use backoff::{
  AbortableBackoff, BackoffErr, BackoffResult, BackoffState, CAS_BACKOFF_BASE_US,
  CAS_BACKOFF_CAP_US, ExpBackoff, cas_backoff_dur, cas_backoff_wait,
};
pub use deadline::{DeadlineCheck, DeadlineElapsed, min_nonzero_3, min_nonzero_4, smaller_nonzero};
pub use flight::{FlightLead, SingleFlight};
pub use rate::WindowRateLimiter;

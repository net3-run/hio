//! Console geometry, raw-mode guard and interrupt-driven console events.
//!
//! The board reports a serial, framebuffer text grid or UEFI GOP console as a
//! [`TtyInfo`] snapshot. [`BareRawGuard`] switches the console to raw mode and
//! restores exactly the previous state on drop, so nested guards unwind without
//! leaving the console unbuffered.
//!
//! A key press, an abort key or a window resize is not an [`IoDriver`]
//! completion. The board forwards it through [`BareDriver::inject_tty_event`]
//! on the loop thread, and [`BareDriver::tty_next_event`] wakes the task waiting
//! on that console. At most [`BARE_TTY_EVENT_MAX`] events are latched per
//! console; a console that falls further behind loses its oldest event, so a
//! task that never drains cannot grow the queue without bound.

use alloc::vec::Vec;
use core::{
  future::Future,
  pin::Pin,
  task::{Context, Poll, Waker},
};

use hio_trait::{IoResult, TtyDriver, TtyInfo};

use crate::{driver::BareDriver, error::BareError, event_queue::EventQueue, hook::BareConsoleHook};

/// Events latched for one console before the oldest is dropped.
///
/// A console is drained by a task that may be busy with other work, so the
/// queue has to bound its memory while still holding a burst of key repeats.
pub const BARE_TTY_EVENT_MAX: usize = 64;

/// Class of one console event.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BareTtyEventKind {
  /// A key or byte arrived on the console.
  Input,
  /// The text grid changed its column or row count.
  Resize,
  /// The abort key sequence was pressed.
  Abort,
}

/// One console event latched by a driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BareTtyEvent {
  /// Console handle that produced the event.
  pub handle: u64,
  /// Event class.
  pub kind: BareTtyEventKind,
  /// Column count after the event, valid for [`BareTtyEventKind::Resize`].
  pub col: u16,
  /// Row count after the event, valid for [`BareTtyEventKind::Resize`].
  pub row: u16,
  /// Key code after the event, valid for [`BareTtyEventKind::Input`].
  pub key: u32,
}

/// Latched events and waiters of the consoles owned by one driver.
pub(crate) struct BareTtyState {
  event_q: EventQueue<BareTtyEvent>,
}

impl BareTtyState {
  pub(crate) fn new() -> Self {
    Self {
      event_q: EventQueue::new(),
    }
  }

  fn take_li(&mut self, handle: u64, out_li: &mut Vec<BareTtyEvent>) -> usize {
    self.event_q.drain(handle, out_li)
  }

  /// Latches one event, dropping the oldest event of the same console when the
  /// per-console bound is reached.
  fn push_event(&mut self, event: BareTtyEvent) -> Option<Waker> {
    self
      .event_q
      .push_drop_oldest(event.handle, event, BARE_TTY_EVENT_MAX)
      .0
  }

  fn take_waker(&mut self, handle: u64) -> Option<Waker> {
    self.event_q.take_waker(handle)
  }

  fn set_waker(&mut self, handle: u64, waker: &Waker) -> Option<Waker> {
    self.event_q.set_waker(handle, waker)
  }

  fn clear_waker(&mut self, handle: u64, own: &Waker) -> Option<Waker> {
    self.event_q.clear_waker(handle, own)
  }
}

/// Owned raw-mode guard that restores the previous console mode on drop.
///
/// A guard restores the mode captured when it was created, which for a nested
/// guard is the raw state of the enclosing one. Guards therefore must be
/// dropped in reverse order of creation (last in, first out): dropping an outer
/// guard before an inner one would restore a stale mode and leave the console
/// in a state nobody asked for.
pub struct BareRawGuard {
  handle: u64,
  prev_raw: bool,
  hook: &'static dyn BareConsoleHook,
}

impl Drop for BareRawGuard {
  fn drop(&mut self) {
    // A console that disappeared during the guard's life has nothing to
    // restore; the drop path cannot report that failure to anyone.
    let _ = self.hook.set_raw(self.handle, self.prev_raw);
  }
}

impl BareDriver {
  /// Latches one console event and wakes the task waiting on that console.
  ///
  /// The board calls this on the loop thread after its interrupt handler
  /// recorded the raw byte or new grid size.
  pub fn inject_tty_event(&self, event: BareTtyEvent) {
    let waker = self.tty_state().borrow_mut().push_event(event);
    if let Some(waker) = waker {
      waker.wake();
    }
  }

  fn poll_tty_event(
    &self,
    handle: u64,
    out_li: &mut Vec<BareTtyEvent>,
    waker: &Waker,
  ) -> Poll<IoResult<usize>> {
    if self.ext_hook().console.is_none() {
      return Poll::Ready(Err(BareError::Unsupported.into()));
    }
    let (poll, stale) = {
      let mut state = self.tty_state().borrow_mut();
      let n = state.take_li(handle, out_li);
      if n > 0 {
        (Poll::Ready(Ok(n)), state.take_waker(handle))
      } else {
        let stale = state.set_waker(handle, waker);
        (Poll::Pending, stale)
      }
    };
    drop(stale);
    poll
  }

  /// Waits for console events of `handle` and appends them into `out_li`.
  pub async fn tty_next_event(
    &self,
    handle: u64,
    out_li: &mut Vec<BareTtyEvent>,
  ) -> IoResult<usize> {
    BareTtyNext::new(self, handle, out_li).await
  }
}

/// Future returned by [`BareDriver::tty_next_event`].
struct BareTtyNext<'a> {
  driver: &'a BareDriver,
  handle: u64,
  out_li: &'a mut Vec<BareTtyEvent>,
  own: Option<Waker>,
}

impl<'a> BareTtyNext<'a> {
  fn new(driver: &'a BareDriver, handle: u64, out_li: &'a mut Vec<BareTtyEvent>) -> Self {
    Self {
      driver,
      handle,
      out_li,
      own: None,
    }
  }
}

impl Future for BareTtyNext<'_> {
  type Output = IoResult<usize>;

  fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
    let this = self.get_mut();
    let poll = this
      .driver
      .poll_tty_event(this.handle, this.out_li, cx.waker());
    if poll.is_pending() {
      this.own = Some(cx.waker().clone());
    } else {
      this.own = None;
    }
    poll
  }
}

impl Drop for BareTtyNext<'_> {
  fn drop(&mut self) {
    let Some(own) = self.own.take() else {
      return;
    };
    let stale = {
      let mut state = self.driver.tty_state().borrow_mut();
      state.clear_waker(self.handle, &own)
    };
    drop(stale);
  }
}

impl TtyDriver for BareDriver {
  type RawHandle = u64;
  type RawGuard = BareRawGuard;

  fn tty_info(&self, handle: Self::RawHandle) -> IoResult<TtyInfo> {
    let Some(hook) = self.ext_hook().console else {
      return Err(BareError::Unsupported.into());
    };
    hook.info(handle)
  }

  fn tty_set_raw(&self, handle: Self::RawHandle) -> IoResult<Self::RawGuard> {
    let Some(hook) = self.ext_hook().console else {
      return Err(BareError::Unsupported.into());
    };
    let prev_raw = hook.set_raw(handle, true)?;
    Ok(BareRawGuard {
      handle,
      prev_raw,
      hook,
    })
  }
}

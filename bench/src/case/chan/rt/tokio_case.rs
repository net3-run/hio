//! Tokio fan-in and oneshot cases.

#[cfg(feature = "bench-tokio")]
use ::tokio::select;
#[cfg(feature = "bench-tokio")]
use ::tokio::sync::mpsc::channel as tokio_channel;
#[cfg(feature = "bench-tokio")]
use ::tokio::sync::oneshot as tokio_oneshot;

use super::*;

/// Round-robin `tokio::select!` over four receivers.
///
/// The branch order rotates with the start slot, so a channel that is always
/// ready cannot starve the others. Tokio's `recv` is cancel safe, so the
/// dropped losing branches never consume a message.
#[cfg(feature = "bench-tokio")]
macro_rules! select_rr {
  ($slot:expr, $rx0:ident, $rx1:ident, $rx2:ident, $rx3:ident) => {
    match $slot {
      0 => select! {
        biased;
        Some(v) = $rx0.recv() => Some(v),
        Some(v) = $rx1.recv() => Some(v),
        Some(v) = $rx2.recv() => Some(v),
        Some(v) = $rx3.recv() => Some(v),
        else => None,
      },
      1 => select! {
        biased;
        Some(v) = $rx1.recv() => Some(v),
        Some(v) = $rx2.recv() => Some(v),
        Some(v) = $rx3.recv() => Some(v),
        Some(v) = $rx0.recv() => Some(v),
        else => None,
      },
      2 => select! {
        biased;
        Some(v) = $rx2.recv() => Some(v),
        Some(v) = $rx3.recv() => Some(v),
        Some(v) = $rx0.recv() => Some(v),
        Some(v) = $rx1.recv() => Some(v),
        else => None,
      },
      _ => select! {
        biased;
        Some(v) = $rx3.recv() => Some(v),
        Some(v) = $rx0.recv() => Some(v),
        Some(v) = $rx1.recv() => Some(v),
        Some(v) = $rx2.recv() => Some(v),
        else => None,
      },
    }
  };
}

/// Four independent `tokio::sync::mpsc` channels merged by `select!`.
#[cfg(feature = "bench-tokio")]
pub(super) struct TokioFanInCase(pub(super) TokioCt);

#[cfg(feature = "bench-tokio")]
impl SyncCase for TokioFanInCase {
  const NAME: &'static str = "tokio";
  fn run(&mut self, iter: u64) -> u64 {
    self.0.drive(async move {
      let (tx0, mut rx0) = tokio_channel::<u64>(BOUND);
      let (tx1, mut rx1) = tokio_channel::<u64>(BOUND);
      let (tx2, mut rx2) = tokio_channel::<u64>(BOUND);
      let (tx3, mut rx3) = tokio_channel::<u64>(BOUND);
      let tx_li = [tx0, tx1, tx2, tx3];
      let share = (iter / CH_CNT as u64).max(1);
      let total = share * CH_CNT as u64;
      let mut handle_li = Vec::with_capacity(CH_CNT);
      for (worker, tx) in tx_li.into_iter().enumerate() {
        handle_li.push(TokioCt::spawn(async move {
          for i in 0..share {
            tx.send(stamp(worker, i)).await.unwrap();
          }
        }));
      }
      let mut sum = 0_u64;
      let mut got = 0_u64;
      let mut slot = 0_usize;
      while got < total {
        let Some(v) = select_rr!(slot, rx0, rx1, rx2, rx3) else {
          break;
        };
        sum = sum.wrapping_add(v);
        got += 1;
        slot = (slot + 1) % CH_CNT;
      }
      for handle in handle_li {
        handle.await;
      }
      assert_eq!(got, total, "rt fan-in lost messages");
      assert_eq!(sum, stamped_sum(CH_CNT, share), "rt fan-in checksum drift");
      black_box(sum);
      total
    })
  }
}

/// `tokio::sync::oneshot` round trip on the current-thread runtime.
#[cfg(feature = "bench-tokio")]
pub(super) struct TokioOneshotCase(pub(super) TokioCt);

#[cfg(feature = "bench-tokio")]
impl SyncCase for TokioOneshotCase {
  const NAME: &'static str = "tokio";
  fn run(&mut self, iter: u64) -> u64 {
    self.0.drive(async move {
      let mut sum = 0_u64;
      for i in 0..iter {
        let (tx, rx) = tokio_oneshot::channel::<u64>();
        let send = TokioCt::spawn(async move {
          tx.send(i).unwrap();
        });
        sum = sum.wrapping_add(rx.await.unwrap());
        send.await;
      }
      assert_eq!(sum, stamped_sum(1, iter), "rt oneshot checksum drift");
      black_box(sum);
      iter
    })
  }
}

/// Emits one round-robin selector case over four async mpsc rings.
macro_rules! sel_case {
  ($(#[$attr:meta])* $ty:ident, $mk:expr, $closed:literal, $drift:literal) => {
    $(#[$attr])*
    #[cfg(feature = "bench-hiochan")]
    pub(super) struct $ty(pub(super) HioCore);

    #[cfg(feature = "bench-hiochan")]
    impl SyncCase for $ty {
      const NAME: &'static str = "hio-chan";
      fn run(&mut self, iter: u64) -> u64 {
        self.0.drive(async move {
          let mut tx_li = Vec::with_capacity(CH_CNT);
          let mut rx_li = Vec::with_capacity(CH_CNT);
          for _ in 0..CH_CNT {
            let (tx, rx) = hio_mpsc::bounded_async::<u64>(BOUND);
            tx_li.push(tx);
            rx_li.push(rx);
          }
          let mut sel = $mk;
          for (idx, rx) in rx_li.iter().enumerate() {
            assert_eq!(sel.add(rx), idx, "rt select slot order");
          }
          let share = (iter / CH_CNT as u64).max(1);
          let total = share * CH_CNT as u64;
          let mut handle_li = Vec::with_capacity(CH_CNT);
          for (worker, tx) in tx_li.into_iter().enumerate() {
            handle_li.push(HioCore::spawn(async move {
              for i in 0..share {
                tx.send(stamp(worker, i)).await.unwrap();
              }
            }));
          }
          let mut sum = 0_u64;
          for _ in 0..total {
            let tok = sel.select_async().await.expect($closed);
            let slot = tok.slot_idx();
            sum = sum.wrapping_add(tok.recv(&rx_li[slot]));
          }
          for handle in handle_li {
            handle.await;
          }
          assert_eq!(sum, stamped_sum(CH_CNT, share), $drift);
          black_box(sum);
          total
        })
      }
    }
  };
}

sel_case!(
  /// `hio_chan` heterogeneous round-robin selector over four async mpsc rings.
  ///
  /// This is the [`Select`] baseline. [`HioTypedSelectCase`] runs the identical
  /// topology on [`TypedSelect`], its type-pinned shell, so the pair shows the
  /// shell adds no runtime work.
  HioSelectCase,
  Select::new(SelectMode::Rr),
  "rt select closed",
  "rt select checksum drift"
);

sel_case!(
  /// `hio_chan` type-pinned `TypedSelect` shell over four async mpsc rings.
  ///
  /// Same load protocol, capacity and fairness as `chan/rt_select4_rr`; only the
  /// selector type differs. The scene has no rival library row, so the report
  /// lists it in the detail tables but leaves it out of the speedup summary,
  /// which only pairs a hio row with a rival row.
  HioTypedSelectCase,
  TypedSelect::new(),
  "rt typed select closed",
  "rt typed select checksum drift"
);

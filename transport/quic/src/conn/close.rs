//! Close, drain and timer state machine.

use super::*;

/// Longest close reason retained in memory and on the wire.
const CLOSE_REASON_MAX: usize = 256;

/// Clamps a lossy UTF-8 reason to [`CLOSE_REASON_MAX`] bytes on a char boundary.
fn bounded_reason(mut text: String) -> String {
  if text.len() <= CLOSE_REASON_MAX {
    return text;
  }
  let mut end = CLOSE_REASON_MAX;
  while !text.is_char_boundary(end) {
    end -= 1;
  }
  text.truncate(end);
  text
}

impl CloseInfo {
  /// CONNECTION_CLOSE frame carrying this close cause.
  fn frame(&self) -> Frame {
    Frame::ConnectionClose {
      app: self.app,
      code: self.code,
      frame_type: if self.app { None } else { Some(0) },
      reason: self.reason.clone(),
    }
  }
}

impl Conn {
  /// Starts a graceful close with an application error code.
  pub fn close_app(&mut self, code: u64, reason: &[u8], now: Instant) {
    if !self.is_open() {
      return;
    }
    self.enter_close(true, code, reason, now);
  }

  /// Starts a transport close.
  pub fn close_transport(&mut self, code: u64, reason: &[u8], now: Instant) {
    if !self.is_open() {
      return;
    }
    self.enter_close(false, code, reason, now);
  }

  /// Queues a close frame and starts the drain timer.
  pub(super) fn enter_close(&mut self, app: bool, code: u64, reason: &[u8], now: Instant) {
    self.state = State::Closing;
    let close = CloseInfo {
      app,
      code,
      reason: bounded_reason(String::from_utf8_lossy(reason).into_owned()),
      deadline: now + Duration::from_millis(self.cfg.drain_ms),
    };
    // Timers that only matter while data flows would otherwise keep waking the
    // endpoint throughout the drain window.
    self.ack_deadline = None;
    self.path.challenge = None;
    self.ctrl_li.push_back(close.frame());
    self.close = Some(close);
    // A reply is rate-limited until one interval after the initial close.
    self.close_reply_at = Some(now + CLOSE_REPLY_INTERVAL);
  }

  /// Enters `Draining` with a known close cause and disarms open-connection
  /// timers, so only the drain deadline can wake the endpoint.
  pub(crate) fn enter_drain(&mut self, app: bool, code: u64, reason: String, now: Instant) {
    self.state = State::Draining;
    self.close = Some(CloseInfo {
      app,
      code,
      reason: bounded_reason(reason),
      deadline: now + Duration::from_millis(self.cfg.drain_ms),
    });
    self.ack_deadline = None;
    self.path.challenge = None;
  }

  /// Deadline this connection must be polled at.
  pub fn next_deadline(&self, now: Instant) -> Option<Instant> {
    // A deadline only matters in the state that armed it. Recovery,
    // acknowledgement and path timers belong to an open connection; after a
    // close they would otherwise keep waking the loop at their minimum wait
    // until the drain window expires.
    let open = self.is_open();
    let mut best = if open {
      self.recovery.next_timeout(now, self.max_dgram as u64)
    } else {
      None
    };
    let idle = matches!(self.state, State::Established)
      .then_some(self.idle_deadline)
      .flatten();
    let handshake = matches!(self.state, State::Handshaking).then_some(self.handshake_deadline);
    // A stray `ack_deadline` left by a packet whose ACK-eliciting frames were
    // all dropped must not wake the endpoint; only an owed acknowledgement
    // counts.
    let ack = open
      .then_some(self.ack_deadline)
      .flatten()
      .filter(|_| self.ack_pending[SPACE_DATA]);
    for time in [
      ack,
      idle,
      handshake,
      self.close.as_ref().map(|close| close.deadline),
      self
        .path
        .challenge
        .as_ref()
        .filter(|_| open)
        .map(|(_, _, time)| *time + PATH_CHALLENGE_TIMEOUT),
      self
        .close_reply_at
        .filter(|_| matches!(self.state, State::Closing)),
    ]
    .into_iter()
    .flatten()
    {
      best = Some(best.map_or(time, |old| old.min(time)));
    }
    best
  }

  /// Runs timers, requeues lost frames and closes an idle connection.
  pub fn on_timeout(&mut self, now: Instant) {
    if matches!(self.state, State::Closed) {
      return;
    }
    if let Some(close) = &self.close
      && now >= close.deadline
    {
      self.state = State::Closed;
      return;
    }
    if matches!(self.state, State::Handshaking) && now >= self.handshake_deadline {
      self.close_transport(code::HANDSHAKE_TIMEOUT, b"handshake timeout", now);
      return;
    }
    if self.state == State::Established
      && self.idle_deadline.is_some_and(|deadline| now >= deadline)
    {
      self.close_transport(code::IDLE_TIMEOUT, b"idle timeout", now);
      return;
    }
    // A path challenge that was never answered must not keep arming a deadline
    // forever. Clear it and leave the old primary path in place.
    if let Some((_, _, sent)) = &self.path.challenge
      && now >= *sent + PATH_CHALLENGE_TIMEOUT
    {
      self.path.challenge = None;
    }
    if matches!(self.state, State::Closing) && self.close_reply_at.is_some_and(|until| now >= until)
    {
      // The reply cooldown elapsed; no packet is owed unless the peer sends
      // another one.
      self.close_reply_at = None;
    }
    if matches!(self.state, State::Closing | State::Draining) {
      return;
    }
    let loss = self.recovery.on_loss_timeout(now);
    let frame_li: Vec<(usize, Frame)> = loss
      .frame_li
      .into_iter()
      .filter_map(|(space, frame)| self.materialize(space, frame).map(|frame| (space, frame)))
      .collect();
    let queue = if loss.probe {
      &mut self.probe_li
    } else {
      &mut self.retry_li
    };
    for (space, frame) in frame_li {
      queue[space].push_back(frame);
    }
  }

  /// Answers a peer packet in the Closing state, at most once per interval.
  pub(super) fn reply_close(&mut self, now: Instant) {
    if self.close_reply_at.is_some_and(|until| now < until) {
      return;
    }
    self.queue_close_reply(now);
  }

  /// Queues one CONNECTION_CLOSE and starts a new reply cooldown.
  fn queue_close_reply(&mut self, now: Instant) {
    let Some(close) = &self.close else {
      return;
    };
    self.ctrl_li.push_back(close.frame());
    self.close_reply_at = Some(now + CLOSE_REPLY_INTERVAL);
  }
}

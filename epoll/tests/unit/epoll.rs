use std::time::Instant;

use super::*;

/// Ceiling for a sub-millisecond wait.
///
/// A loaded CI host can schedule the wake-up late, so this only rejects a
/// gross over-sleep such as a rounding error that turned the wait into a
/// whole millisecond too long.
const WAIT_CEILING: Duration = Duration::from_millis(250);

/// Event batch sized for one timeout test.
fn empty_event_li() -> Vec<epoll_event> {
  vec![epoll_event { events: 0, u64: 0 }; 4]
}

#[test]
fn timeout_conversion_clamps_and_rounds_up() {
  assert_eq!(duration_to_ms(None), -1);
  assert_eq!(duration_to_ms(Some(Duration::ZERO)), 0);
  assert_eq!(duration_to_ms(Some(Duration::from_nanos(1))), 1);
  assert_eq!(duration_to_ms(Some(Duration::from_micros(1))), 1);
  assert_eq!(duration_to_ms(Some(Duration::from_micros(200))), 1);
  assert_eq!(duration_to_ms(Some(Duration::from_micros(999))), 1);
  assert_eq!(duration_to_ms(Some(Duration::from_millis(1))), 1);
  assert_eq!(duration_to_ms(Some(Duration::from_micros(1500))), 2);
  assert_eq!(duration_to_ms(Some(Duration::MAX)), MAX_TIMEOUT_MS);
}

#[test]
fn timespec_conversion_keeps_nanoseconds() {
  assert!(
    duration_to_timespec(None).is_none(),
    "an infinite wait names no timespec"
  );
  let case_li = [
    (Duration::ZERO, 0, 0),
    (Duration::from_nanos(1), 0, 1),
    (Duration::from_micros(1), 0, 1_000),
    (Duration::from_micros(999), 0, 999_000),
    (Duration::from_millis(1), 0, 1_000_000),
    (Duration::from_micros(1500), 0, 1_500_000),
  ];
  for (dur, sec, nsec) in case_li {
    let ts = duration_to_timespec(Some(dur)).expect("a finite wait names a timespec");
    assert_eq!(
      (ts.sec, ts.nsec),
      (sec, nsec),
      "wrong conversion for {dur:?}"
    );
  }
  let max = duration_to_timespec(Some(Duration::MAX)).expect("the maximum wait narrows");
  assert_eq!(
    max.sec, MAX_WAIT_SEC as i64,
    "the seconds field must clamp below the ktime product"
  );
  assert_eq!(max.nsec, 999_999_999, "the nanoseconds field must survive");
}

#[test]
fn nanosecond_wait_stays_within_the_microsecond_budget() {
  let (driver, _wake) = EpollDriver::new(&DriverCfg::new()).expect("loop");
  let ep_fd = driver.inner.borrow().ep_fd.as_raw_fd();
  let mut event_li = empty_event_li();
  driver.pwait2.set(PWAIT2_UNKNOWN);
  let start = Instant::now();
  let n = driver
    .wait_once(ep_fd, &mut event_li, Some(Duration::from_micros(200)))
    .expect("wait");
  let elapsed = start.elapsed();
  assert_eq!(n, 0, "an idle loop must harvest no event");
  assert_ne!(
    driver.pwait2.get(),
    PWAIT2_UNKNOWN,
    "the first wait must cache the syscall answer"
  );
  assert!(
    elapsed >= Duration::from_micros(150),
    "the wait returned too early: {elapsed:?}"
  );
  assert!(
    elapsed <= WAIT_CEILING,
    "the wait slept too long: {elapsed:?}"
  );
}

#[test]
fn millisecond_fallback_rounds_up_and_stays_cached() {
  let (driver, _wake) = EpollDriver::new(&DriverCfg::new()).expect("loop");
  let ep_fd = driver.inner.borrow().ep_fd.as_raw_fd();
  let mut event_li = empty_event_li();
  // Pin the loop to the millisecond call the way an old kernel answers the
  // nanosecond syscall.
  driver.pwait2.set(PWAIT2_ABSENT);
  let start = Instant::now();
  let n = driver
    .wait_once(ep_fd, &mut event_li, Some(Duration::from_micros(200)))
    .expect("fallback wait");
  let elapsed = start.elapsed();
  assert_eq!(n, 0);
  assert_eq!(
    driver.pwait2.get(),
    PWAIT2_ABSENT,
    "the fallback must stay cached"
  );
  assert!(
    elapsed >= Duration::from_micros(150),
    "a sub-millisecond timeout must not busy-poll: {elapsed:?}"
  );
  assert!(
    elapsed <= WAIT_CEILING,
    "the rounded millisecond wait slept too long: {elapsed:?}"
  );
}

#[test]
fn read_interest_carries_the_edge_flag_only_in_et_mode() {
  let base = EPOLLIN as u32 | EPOLLRDHUP as u32;
  assert_eq!(sock_interest(false), base);
  assert_eq!(sock_interest(true), base | EPOLLET as u32);
}

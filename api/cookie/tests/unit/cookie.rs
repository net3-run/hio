//! Unit tests for the private cookie value and renewal helpers.

use super::{
  DEVICE_ID_B64_LEN, DeviceId, VALUE_B64_LEN, needs_renew, parse_cookie_value, renew_days,
};

#[test]
fn renewal_interval_rounds_up_to_days() {
  assert_eq!(renew_days(0), 0);
  assert_eq!(renew_days(1), 1);
  assert_eq!(renew_days(86_400), 1);
  assert_eq!(renew_days(86_401), 2);
  assert_eq!(renew_days(999_999), 12);
}

#[test]
fn cookie_value_roundtrips_fixed_layout() {
  let dev = DeviceId::from_flag([7; 16], false, false);
  let value = dev.cookie_value(20_000);
  assert_eq!(value.len(), VALUE_B64_LEN);
  let parsed = parse_cookie_value(&value).expect("valid value");
  assert_eq!(parsed.bin, [7; 16]);
  assert_eq!(parsed.issued, Some(20_000));

  let bare = parse_cookie_value(&value[..DEVICE_ID_B64_LEN]).expect("bare id");
  assert_eq!(bare.bin, [7; 16]);
  assert_eq!(bare.issued, None);

  let bad_day = format!("{}!!!!", &value[..DEVICE_ID_B64_LEN]);
  let parsed = parse_cookie_value(&bad_day).expect("id survives a bad day");
  assert_eq!(parsed.bin, [7; 16]);
  assert_eq!(parsed.issued, None);
  assert!(parse_cookie_value(&value[..VALUE_B64_LEN - 1]).is_none());
}

#[test]
fn renewal_triggers_on_age_or_future_skew() {
  assert!(needs_renew(None, 100, 10), "a bare value always renews");
  assert!(!needs_renew(Some(95), 100, 10), "a recent value is kept");
  assert!(needs_renew(Some(90), 100, 10), "an old value renews");
  assert!(
    !needs_renew(Some(110), 100, 10),
    "one interval ahead is kept"
  );
  assert!(needs_renew(Some(111), 100, 10), "further ahead renews");
  assert!(needs_renew(Some(100), 100, 0), "a zero interval renews");
}

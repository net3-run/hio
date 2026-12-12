//! Length dispatch of every known request field.

use super::{
  CONNECTION, CONTENT_LEN, COOKIE, EXPECT, HOST, KNOWN_FIELD_CNT, Known, ORIGIN, TRANSFER_ENCODING,
  known_field,
};

/// One known request field: wire name, slot and semantic class predicate.
struct KnownField {
  /// Wire name in lower case.
  name: &'static str,
  /// Slot the dispatch must return.
  slot: usize,
  /// Predicate matching the semantic class the dispatch must return.
  kind: fn(Known) -> bool,
}

/// Every known request field.
///
/// The table length is the slot count, so adding a known field without a row
/// fails to compile.
const KNOWN_FIELD_LI: [KnownField; KNOWN_FIELD_CNT] = [
  KnownField {
    name: "host",
    slot: HOST,
    kind: |kind| matches!(kind, Known::Host),
  },
  KnownField {
    name: "cookie",
    slot: COOKIE,
    kind: |kind| matches!(kind, Known::Other),
  },
  KnownField {
    name: "origin",
    slot: ORIGIN,
    kind: |kind| matches!(kind, Known::Other),
  },
  KnownField {
    name: "expect",
    slot: EXPECT,
    kind: |kind| matches!(kind, Known::Other),
  },
  KnownField {
    name: "connection",
    slot: CONNECTION,
    kind: |kind| matches!(kind, Known::Connection),
  },
  KnownField {
    name: "content-length",
    slot: CONTENT_LEN,
    kind: |kind| matches!(kind, Known::ContentLen),
  },
  KnownField {
    name: "transfer-encoding",
    slot: TRANSFER_ENCODING,
    kind: |kind| matches!(kind, Known::TransferEncoding),
  },
];

/// `name` with the first byte upper-cased and the rest left alone.
fn mixed_case(name: &str) -> String {
  let mut out = String::with_capacity(name.len());
  out.push_str(&name[..1].to_ascii_uppercase());
  out.push_str(&name[1..]);
  out
}

#[test]
fn known_field_maps_every_name_in_every_case() {
  let mut seen = [false; KNOWN_FIELD_CNT];
  for field in KNOWN_FIELD_LI {
    assert!(
      !seen[field.slot],
      "{} reuses slot {}",
      field.name, field.slot
    );
    seen[field.slot] = true;
    for variant in [
      field.name.to_owned(),
      field.name.to_ascii_uppercase(),
      mixed_case(field.name),
    ] {
      let Some((got, kind)) = known_field(variant.as_bytes()) else {
        panic!("{variant} is not dispatched");
      };
      assert_eq!(got, field.slot, "{variant} lands in the wrong slot");
      assert!((field.kind)(kind), "{variant} has the wrong class");
    }
  }
  assert!(seen.iter().all(|&hit| hit), "a known slot is unreachable");
}

#[test]
fn known_field_rejects_names_that_share_a_known_length() {
  for name in [
    "",
    "hosts",
    "cooki",
    "cookie!",
    "origin!",
    "expect!",
    "connexion",
    "content-lengt",
    "transfer-encodin",
  ] {
    assert!(known_field(name.as_bytes()).is_none(), "{name} matched");
  }
}

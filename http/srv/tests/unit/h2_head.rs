//! HTTP/2 request-head assembly: one ordered pass over pseudo and regular
//! fields.
//!
//! `build_request` hands the whole decoded block to `scan_pseudo`, so the
//! pseudo-header rules and the regular-field grammar and folding share a single
//! traversal. These tests pin the rejection reasons that traversal owns and the
//! synthetic head a legal request produces.

use hio_h2::hpack::HpackField;

use crate::{h1::RequestHead, h2::head::build_request};

/// Builds one HPACK field.
fn field(name: &str, val: &str) -> HpackField {
  HpackField {
    name: name.as_bytes().to_vec().into(),
    val: val.as_bytes().to_vec().into(),
  }
}

/// Assembles one header list through the HTTP/2 receive path.
fn build(pairs: &[(&str, &str)]) -> Option<RequestHead> {
  let field_li: Vec<HpackField> = pairs.iter().map(|&(name, val)| field(name, val)).collect();
  build_request(&field_li).map(|(head, _)| head)
}

#[test]
fn legal_request_folds_pseudo_and_regular_fields() {
  let head = build(&[
    (":method", "GET"),
    (":scheme", "https"),
    (":authority", "example.com"),
    (":path", "/"),
    ("x-test", "v"),
    ("content-length", "5"),
  ])
  .expect("legal head");
  assert_eq!(head.header("x-test"), Some("v"));
  assert_eq!(head.header("content-length"), Some("5"));
  assert_eq!(head.header("host"), Some("example.com"));
}

#[test]
fn pseudo_header_after_a_regular_field_is_rejected() {
  assert!(
    build(&[
      (":method", "GET"),
      (":scheme", "https"),
      (":path", "/"),
      ("x-test", "v"),
      (":authority", "example.com"),
    ])
    .is_none()
  );
}

#[test]
fn duplicate_and_unknown_pseudo_headers_are_rejected() {
  assert!(
    build(&[
      (":method", "GET"),
      (":method", "POST"),
      (":scheme", "https"),
      (":path", "/"),
      (":authority", "example.com"),
    ])
    .is_none()
  );
  assert!(
    build(&[
      (":method", "GET"),
      (":protocol", "websocket"),
      (":scheme", "https"),
      (":path", "/"),
      (":authority", "example.com"),
    ])
    .is_none()
  );
}

#[test]
fn duplicate_and_empty_folded_fields_are_rejected() {
  let base = [
    (":method", "GET"),
    (":scheme", "https"),
    (":path", "/"),
    ("content-length", "5"),
    ("host", "example.com"),
  ];
  for extra in [
    ("content-length", "6"),
    ("content-length", "5"),
    ("host", "example.com"),
    ("host", ""),
  ] {
    let mut pairs = base.to_vec();
    pairs.push(extra);
    assert!(build(&pairs).is_none(), "accepted {extra:?}");
  }
}

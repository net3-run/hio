//! Scaffold invariants for the workspace and the assembly facade.
//!
//! Every manifest is embedded with `include_str!`, so this binary is
//! self-contained: it needs neither the source tree nor a Cargo installation
//! on the machine that runs it. The feature graph cannot be observed through
//! `cfg!` under the default feature set, so it is asserted from the manifests.

use hio_trait::{assert_align, assert_size};

/// Workspace member directories fixed by the scaffold, in layer order.
const MEMBER_LI: [&str; 33] = [
  "trait",
  "slab",
  "buf",
  "queue",
  "posix",
  "linux_sys",
  "fsblock",
  "reactor",
  "uring",
  "linux",
  "epoll",
  "mac",
  "win",
  "mock",
  "bare",
  "exec",
  "sync",
  "mesh",
  "chan",
  "signal",
  "net",
  "tcp",
  "idle",
  "udp",
  "uds",
  "fs",
  "dns",
  "tls",
  "req",
  "macro",
  "hio",
  "bench",
  "bench_mem",
];

/// Root manifest declaring the workspace member list.
const MANIFEST_ROOT: &str = include_str!("../../Cargo.toml");
/// Assembly facade manifest exposing the feature graph.
const MANIFEST_HIO: &str = include_str!("../../hio/Cargo.toml");
/// Linux backend manifest that must keep kernel TLS network-free.
const MANIFEST_LINUX: &str = include_str!("../../linux/Cargo.toml");
/// Linux completion backend manifest that must keep kernel TLS network-free.
const MANIFEST_URING: &str = include_str!("../../uring/Cargo.toml");
/// Linux-only OS primitive manifest that must keep kernel TLS feature-free.
const MANIFEST_LINUX_SYS: &str = include_str!("../../linux_sys/Cargo.toml");
/// TLS manifest that must keep kernel TLS network-free.
const MANIFEST_TLS: &str = include_str!("../../tls/Cargo.toml");

/// Feature naming the userspace TLS stack.
const FEATURE_TLS: &str = "tls";
/// Feature naming the kernel TLS offload.
const FEATURE_KTLS: &str = "ktls";
/// Feature naming the optional idle-connection batch watch.
const FEATURE_IDLE_POLL: &str = "idle-poll";

/// Items the `tls` feature must forward without activating their package.
const TLS_FORWARD_LI: [&str; 4] = [
  "dep:hio_tls",
  "hio_tls/ktls",
  "hio_req?/tls",
  "hio_linux/ktls",
];
/// Items the `tls` feature must not activate.
const TLS_FORBID_LI: [&str; 4] = ["dep:hio_req", "dep:hio_tcp", "dep:hio_net", "hio_linux/tcp"];
/// Lower backend and protocol manifests that must never carry `idle-poll` feature gates.
const NO_IDLE_POLL_MANIFEST_LI: [(&str, &str); 10] = [
  ("hio_linux", MANIFEST_LINUX),
  ("hio_uring", MANIFEST_URING),
  ("hio_linux_sys", MANIFEST_LINUX_SYS),
  ("hio_epoll", include_str!("../../epoll/Cargo.toml")),
  ("hio_mac", include_str!("../../mac/Cargo.toml")),
  ("hio_win", include_str!("../../win/Cargo.toml")),
  ("hio_reactor", include_str!("../../reactor/Cargo.toml")),
  ("hio_mock", include_str!("../../mock/Cargo.toml")),
  ("hio_tcp", include_str!("../../tcp/Cargo.toml")),
  ("hio_tls", MANIFEST_TLS),
];

/// Member names yielded lazily from the workspace `members` array.
fn member_li(manifest: &str) -> impl Iterator<Item = &str> {
  manifest
    .lines()
    .skip_while(|line| !line.trim_start().starts_with("members"))
    .skip(1)
    .take_while(|line| line.trim() != "]")
    .filter(|line| !line.trim_start().starts_with('#'))
    .flat_map(|line| line.split(','))
    .map(str::trim)
    .filter(|item| !item.is_empty())
    .map(|item| item.trim_matches('"'))
}

/// Items of one feature collected from a single-line or multi-line `[features]` array.
fn feature_li<'a>(manifest: &'a str, feat: &str) -> Vec<&'a str> {
  let mut line_it = manifest
    .lines()
    .skip_while(|line| line.trim() != "[features]")
    .skip(1)
    .take_while(|line| !line.trim_start().starts_with('['));

  let Some(rest) = line_it.find_map(|line| {
    let raw = line.split('#').next().unwrap_or(line);
    let (key, value) = raw.split_once('=')?;
    (key.trim() == feat).then(|| value.trim())
  }) else {
    panic!("feature {feat} is missing");
  };

  let Some(head) = rest.strip_prefix('[') else {
    panic!("feature {feat} must start with '['");
  };

  let mut item_li = Vec::new();
  let mut closed = false;
  let mut cur = Some(head);

  while let Some(chunk) = cur {
    let chunk = chunk.split('#').next().unwrap_or(chunk).trim();
    let (slice, done) = match chunk.split_once(']') {
      Some((before, _)) => (before, true),
      None => (chunk, false),
    };
    for item in slice
      .split(',')
      .map(|entry| entry.trim().trim_matches('"'))
      .filter(|entry| !entry.is_empty())
    {
      item_li.push(item);
    }
    if done {
      closed = true;
      break;
    }
    cur = line_it.next();
  }

  assert!(closed, "feature {feat} array is unterminated");
  item_li
}

/// Whether one feature array contains `item` as a whole entry.
fn feature_has(manifest: &str, feat: &str, item: &str) -> bool {
  feature_li(manifest, feat)
    .into_iter()
    .any(|entry| entry == item)
}

/// Whether one feature array declares no entry.
fn feature_is_empty(manifest: &str, feat: &str) -> bool {
  feature_li(manifest, feat).is_empty()
}

#[test]
fn workspace_registers_every_package() {
  if let Some(member) = MEMBER_LI
    .iter()
    .find(|member| !member_li(MANIFEST_ROOT).any(|name| name == **member))
  {
    panic!("unregistered member: {member}");
  }
}

/// Enabling `tls` must forward to the optional layers without activating them.
#[test]
fn tls_forwards_weak_feature() {
  if let Some(feat) = TLS_FORWARD_LI
    .into_iter()
    .find(|feat| !feature_has(MANIFEST_HIO, FEATURE_TLS, feat))
  {
    panic!("tls is missing {feat}");
  }
  if let Some(feat) = TLS_FORBID_LI
    .into_iter()
    .find(|feat| feature_has(MANIFEST_HIO, FEATURE_TLS, feat))
  {
    panic!("tls must not activate {feat}");
  }
}

/// Kernel TLS stays independent of the TCP slice so `tls` alone pulls neither
/// `hio_tcp` nor `hio_net` into the build graph. The transport contract owns
/// the offload itself, so the TLS crate declares no platform dependency.
#[test]
fn ktls_stays_orthogonal_to_tcp() {
  assert!(
    feature_is_empty(MANIFEST_LINUX_SYS, FEATURE_KTLS),
    "hio_linux_sys/ktls must stay empty"
  );
  assert!(
    feature_is_empty(MANIFEST_TLS, FEATURE_KTLS),
    "hio_tls/ktls must stay a pure capability gate"
  );
  assert_eq!(
    feature_li(MANIFEST_LINUX, FEATURE_KTLS),
    vec!["hio_linux_sys/ktls"],
    "hio_linux/ktls must only forward to hio_linux_sys"
  );
  assert_eq!(
    feature_li(MANIFEST_URING, FEATURE_KTLS),
    vec!["hio_linux_sys/ktls"],
    "hio_uring/ktls must only forward to hio_linux_sys"
  );
}

/// Enabling `idle-poll` pulls `hio_idle` and `tcp` only in `hio`, while
/// lower backends and base transport features carry no `idle-poll` gate.
#[test]
fn idle_poll_stays_opt_in() {
  assert!(
    feature_has(MANIFEST_HIO, FEATURE_IDLE_POLL, "dep:hio_idle"),
    "idle-poll must depend on hio_idle"
  );
  assert!(
    feature_has(MANIFEST_HIO, FEATURE_IDLE_POLL, "tcp"),
    "idle-poll must enable tcp"
  );
  for (name, manifest) in NO_IDLE_POLL_MANIFEST_LI {
    assert!(
      !manifest.contains(FEATURE_IDLE_POLL),
      "{name} must not define or forward {FEATURE_IDLE_POLL}"
    );
  }
  assert!(
    !feature_has(MANIFEST_HIO, "net", FEATURE_IDLE_POLL),
    "hio/net must not enable idle-poll"
  );
  assert!(
    !feature_has(MANIFEST_HIO, "tcp", FEATURE_IDLE_POLL),
    "hio/tcp must not enable idle-poll"
  );
  assert!(
    feature_has(MANIFEST_HIO, "full", FEATURE_IDLE_POLL),
    "hio/full must include idle-poll"
  );
}

/// The layout macros must expand from a downstream crate: the expansion
/// resolves its helpers through `$crate`, and the macro names are callable
/// through a plain `use` import.
#[test]
fn layout_assert_macro_expands_cross_crate() {
  assert_size!(u64, 8);
  assert_size!(u32 <= 8);
  assert_align!(u32, 4);
}

//! Resolver configuration and the two text formats behind it.
//!
//! [`DnsCfg`] holds the upstream name server list, a static host table, the
//! per-attempt timeout and the retry count. The two parsers are pure so they can
//! be tested without touching the file system; [`load_system_cfg`] reads the
//! platform files and falls back to a loopback server so a sandbox always has a
//! deterministic configuration.

#[cfg(windows)]
use std::net::Ipv6Addr;
use std::{
  borrow::Cow,
  net::{IpAddr, Ipv4Addr, SocketAddr},
  time::Duration,
};
#[cfg(all(windows, not(miri)))]
use std::{env, ffi::OsString};
#[cfg(not(miri))]
use std::{fs, path::PathBuf};

use ihash::{HashMap, HashMapExt};

use crate::AddrList;

/// Port every plain DNS name server listens on.
const DNS_PORT: u16 = 53;
/// System name server configuration on every Unix platform.
#[cfg(all(not(windows), not(miri)))]
const RESOLV_CONF_PATH: &str = "/etc/resolv.conf";
/// Static host table on every Unix platform.
#[cfg(all(not(windows), not(miri)))]
const HOST_FILE_PATH: &str = "/etc/hosts";
/// Host table location below `%SystemRoot%` on Windows.
#[cfg(all(windows, not(miri)))]
const WINDOWS_HOSTS_REL: &str = r"System32\drivers\etc\hosts";
/// Windows system root used when the environment variable is absent.
#[cfg(all(windows, not(miri)))]
const WINDOWS_ROOT: &str = r"C:\Windows";
/// Name the built-in Windows host entry answers.
#[cfg(windows)]
const LOCAL_HOST_NAME: &str = "localhost";
/// Loopback server used when the platform file is absent.
pub const FALLBACK_NAMESERVER: SocketAddr =
  SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), DNS_PORT);
/// Default per-attempt receive timeout.
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(2);
/// Default number of retry rounds over the name server list.
pub const DEFAULT_ATTEMPT_CNT: u8 = 2;
/// Head start given to the `AAAA` query when `A` resolves first.
pub const AAAA_HEAD_START: Duration = Duration::from_millis(50);
/// Delay between two Happy Eyeballs connection attempts.
pub const CONNECT_DELAY: Duration = Duration::from_millis(250);
/// Default number of cached answers.
pub const DEFAULT_CACHE_ENTRY: usize = 256;
/// Longest host name accepted on the wire, in characters.
pub(crate) const MAX_HOST_LEN: usize = 253;

/// Resolver configuration.
#[derive(Debug, Clone)]
pub struct DnsCfg {
  /// Upstream name servers, tried in order for every retry round.
  pub nameserver_li: Vec<SocketAddr>,
  /// Static host table keyed by lower-case name.
  pub host_map: HashMap<String, AddrList>,
  /// Receive timeout of one UDP attempt.
  pub timeout: Duration,
  /// Retry rounds over [`Self::nameserver_li`]; zero is treated as one.
  pub attempt_cnt: u8,
}

impl DnsCfg {
  /// Creates a configuration pointed at the loopback fallback server.
  #[inline]
  pub fn new() -> Self {
    Self {
      nameserver_li: vec![FALLBACK_NAMESERVER],
      host_map: HashMap::new(),
      timeout: DEFAULT_TIMEOUT,
      attempt_cnt: DEFAULT_ATTEMPT_CNT,
    }
  }

  /// Replaces the name server list.
  #[inline]
  pub fn with_nameserver_li(mut self, nameserver_li: Vec<SocketAddr>) -> Self {
    self.nameserver_li = nameserver_li;
    self
  }

  /// Replaces the static host table.
  ///
  /// Every value that converts into an [`AddrList`] is accepted, so a table
  /// built as `HashMap<String, Vec<IpAddr>>` and one parsed by
  /// [`parse_host_file`] both fit without an intermediate copy.
  #[inline]
  pub fn with_host_map<M, L>(mut self, host_map: M) -> Self
  where
    M: IntoIterator<Item = (String, L)>,
    L: Into<AddrList>,
  {
    self.host_map = host_map
      .into_iter()
      .map(|(host, addr_li)| (host, addr_li.into()))
      .collect();
    self
  }

  /// Replaces the per-attempt timeout.
  #[inline]
  pub fn with_timeout(mut self, timeout: Duration) -> Self {
    self.timeout = timeout;
    self
  }

  /// Replaces the retry round count.
  #[inline]
  pub fn with_attempt_cnt(mut self, attempt_cnt: u8) -> Self {
    self.attempt_cnt = attempt_cnt;
    self
  }
}

impl Default for DnsCfg {
  #[inline]
  fn default() -> Self {
    Self::new()
  }
}

/// A normalized name plus the facts the next lookup step needs.
pub(crate) struct NormName<'a> {
  /// Trimmed, lower-case name without its trailing dot. Borrowed straight from
  /// the input unless folding was needed, then owned by the fold.
  pub(crate) name: Cow<'a, str>,
  /// Whether the name may be an IP literal: it starts with a digit or holds a
  /// colon. Detected during the same pass that validates the labels, so the
  /// resolver never rescans the bytes.
  pub(crate) literal: bool,
}

/// Trims a dotted name, removes one trailing dot and lower-cases it.
///
/// Returns `None` for an empty name, one longer than the wire limit, or one with
/// an empty label such as a second trailing dot.
///
/// A name without an upper-case ASCII byte is returned as a borrow of `host`;
/// only the rare folding path allocates a lower-cased copy, so a lookup of a
/// lower-case name never writes a buffer and never allocates.
pub(crate) fn normalize_name_into(host: &str) -> Option<NormName<'_>> {
  let name = host.trim();
  let name = name.strip_suffix('.').unwrap_or(name);
  if name.is_empty() || name.len() > MAX_HOST_LEN {
    return None;
  }
  // One pass rejects an empty label and records both the folding need and the
  // literal hint.
  let mut last_dot = true;
  let mut upper = false;
  let mut colon = false;
  for &byte in name.as_bytes() {
    if byte == b'.' {
      if last_dot {
        return None;
      }
      last_dot = true;
      continue;
    }
    last_dot = false;
    upper |= byte.is_ascii_uppercase();
    colon |= byte == b':';
  }
  if last_dot {
    return None;
  }
  let first_is_digit = name.as_bytes().first().is_some_and(u8::is_ascii_digit);
  let literal = first_is_digit || colon;
  if !upper {
    return Some(NormName {
      name: Cow::Borrowed(name),
      literal,
    });
  }
  Some(NormName {
    name: Cow::Owned(name.to_ascii_lowercase()),
    literal,
  })
}

/// Lower-cases a dotted name and removes one trailing dot.
///
/// Returns `None` for an empty name, one longer than the wire limit, or one with
/// an empty label such as a second trailing dot.
pub(crate) fn normalize_name(host: &str) -> Option<String> {
  normalize_name_into(host).map(|norm| norm.name.into_owned())
}

/// Parses the `nameserver` lines of a `resolv.conf` document.
///
/// Comments start with `#` or `;` and every other directive is ignored. A line
/// whose address does not parse is skipped instead of failing the whole file.
pub fn parse_resolv_conf(text: &str) -> Vec<SocketAddr> {
  let mut out = Vec::new();
  for line in text.lines() {
    let line = line.split(['#', ';']).next().unwrap_or("");
    let mut word_li = line.split_whitespace();
    if word_li.next() != Some("nameserver") {
      continue;
    }
    let Some(word) = word_li.next() else {
      continue;
    };
    let Ok(ip) = word.parse::<IpAddr>() else {
      continue;
    };
    let addr = SocketAddr::new(ip, DNS_PORT);
    if !out.contains(&addr) {
      out.push(addr);
    }
  }
  out
}

/// Parses an `/etc/hosts` document into a lower-case name table.
///
/// The first field is an address and every remaining field is a name that maps
/// to it. Comments start with `#`. A line is skipped when its address is not an
/// IP literal, so a malformed row never hides the rows after it.
pub fn parse_host_file(text: &str) -> HashMap<String, AddrList> {
  let mut map: HashMap<String, AddrList> = HashMap::new();
  for line in text.lines() {
    let line = line.split('#').next().unwrap_or("");
    let mut word_li = line.split_whitespace();
    let Some(ip_word) = word_li.next() else {
      continue;
    };
    let Ok(ip) = ip_word.parse::<IpAddr>() else {
      continue;
    };
    for name in word_li {
      let Some(key) = normalize_name(name) else {
        continue;
      };
      let addr_li = map.entry(key).or_default();
      if !addr_li.contains(&ip) {
        addr_li.push(ip);
      }
    }
  }
  map
}

/// Path of the platform host table.
///
/// Windows keeps the table under `%SystemRoot%\System32\drivers\etc\hosts`,
/// while every Unix platform uses `/etc/hosts`.
#[cfg(not(miri))]
fn host_file_path() -> PathBuf {
  #[cfg(windows)]
  {
    let root = env::var_os("SystemRoot")
      .filter(|root| !root.is_empty())
      .unwrap_or_else(|| OsString::from(WINDOWS_ROOT));
    PathBuf::from(root).join(WINDOWS_HOSTS_REL)
  }
  #[cfg(not(windows))]
  {
    PathBuf::from(HOST_FILE_PATH)
  }
}

/// Seeds the loopback entries a Windows system always resolves.
///
/// Windows has no `/etc/resolv.conf`, so a host table that is missing or empty
/// would otherwise leave `localhost` unresolvable on a fresh machine.
#[cfg(windows)]
fn seed_local_host(cfg: &mut DnsCfg) {
  let addr_li = cfg.host_map.entry(LOCAL_HOST_NAME.to_owned()).or_default();
  for ip in [
    IpAddr::V6(Ipv6Addr::LOCALHOST),
    IpAddr::V4(Ipv4Addr::LOCALHOST),
  ] {
    if !addr_li.contains(&ip) {
      addr_li.push(ip);
    }
  }
}

/// Loads the platform name server list and host table into `cfg`.
///
/// This is a cold-start call and performs synchronous file I/O, so it belongs
/// before the core loop starts rather than on a request path. A missing or
/// unreadable file is not an error: the resolver keeps the loopback fallback
/// server and an empty host table, which keeps sandboxed and Miri runs
/// deterministic.
///
/// Windows has no `resolv.conf`; the name server list therefore keeps whatever
/// the caller configured, or [`FALLBACK_NAMESERVER`], while the hosts file is
/// read from the system directory and `localhost` is always answered locally.
pub fn load_system_cfg(cfg: &mut DnsCfg) {
  #[cfg(all(not(windows), not(miri)))]
  if let Ok(text) = fs::read_to_string(RESOLV_CONF_PATH) {
    let nameserver_li = parse_resolv_conf(&text);
    if !nameserver_li.is_empty() {
      cfg.nameserver_li = nameserver_li;
    }
  }
  if cfg.nameserver_li.is_empty() {
    cfg.nameserver_li.push(FALLBACK_NAMESERVER);
  }
  #[cfg(not(miri))]
  if let Ok(text) = fs::read_to_string(host_file_path()) {
    cfg.host_map = parse_host_file(&text);
  }
  #[cfg(windows)]
  seed_local_host(cfg);
}

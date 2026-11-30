//! Datagram endpoints: bind, send, receive and coalescing.

use std::{io, net::SocketAddr};

use hio_trait::{IoResult, UdpPktMeta};

use super::*;
use crate::error::err;

impl MockNet {
  /// Binds a datagram endpoint to `addr`.
  pub(crate) fn udp_bind(&mut self, ep_id: u64, addr: SocketAddr) -> IoResult<()> {
    let domain = {
      let ep = self
        .ep_map
        .get(&ep_id)
        .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
      let EpKind::Udp(udp) = &ep.kind else {
        return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
      };
      if ep.domain != Domain::from_addr(addr) {
        return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
      }
      if udp.local_addr.is_some() {
        return Err(err(io::ErrorKind::AddrInUse, TXT_ADDR_IN_USE));
      }
      // A datagram endpoint keeps its bound address in its own state, so the
      // scan must read that field rather than the stream-level one.
      let taken = self.ep_map.values().any(|other| {
        let EpKind::Udp(other_udp) = &other.kind else {
          return false;
        };
        other_udp.local_addr == Some(addr) && !(ep.cfg.reuse_addr && other.cfg.reuse_addr)
      });
      if taken {
        return Err(err(io::ErrorKind::AddrInUse, TXT_ADDR_IN_USE));
      }
      ep.domain
    };
    let bound = if addr.port() == 0 {
      self.next_udp_addr(domain)
    } else {
      addr
    };
    if let Some(ep) = self.ep_map.get_mut(&ep_id)
      && let EpKind::Udp(udp) = &mut ep.kind
    {
      udp.local_addr = Some(bound);
    }
    Ok(())
  }

  /// Fixes the default destination of a datagram endpoint.
  pub(crate) fn udp_connect(&mut self, ep_id: u64, addr: SocketAddr) -> IoResult<()> {
    let ep = self
      .ep_map
      .get_mut(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    let EpKind::Udp(udp) = &mut ep.kind else {
      return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
    };
    udp.peer_addr = Some(addr);
    Ok(())
  }

  /// Destination a connected datagram endpoint sends to.
  pub(crate) fn udp_peer(&self, ep_id: u64) -> IoResult<SocketAddr> {
    let ep = self
      .ep_map
      .get(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    let EpKind::Udp(udp) = &ep.kind else {
      return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
    };
    udp
      .peer_addr
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_PIPE))
  }

  /// Local address of a datagram endpoint.
  pub(crate) fn udp_local_addr(&self, ep_id: u64) -> IoResult<SocketAddr> {
    let ep = self
      .ep_map
      .get(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    let EpKind::Udp(udp) = &ep.kind else {
      return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
    };
    udp
      .local_addr
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NOT_BOUND))
  }

  /// Selects datagram coalescing on receive.
  pub(crate) fn set_gro(&mut self, ep_id: u64, enabled: bool) -> IoResult<()> {
    let ep = self
      .ep_map
      .get_mut(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    let EpKind::Udp(udp) = &mut ep.kind else {
      return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
    };
    udp.gro = enabled;
    Ok(())
  }

  /// Largest coalesced segment payload of a datagram endpoint.
  pub(crate) fn gso_max_seg(&self, ep_id: u64) -> u16 {
    match self.ep_map.get(&ep_id).map(|ep| &ep.kind) {
      Some(EpKind::Udp(udp)) => udp.gso_max_seg,
      _ => 0,
    }
  }

  /// Reports whether Don't Fragment was configured on a datagram endpoint.
  pub(crate) fn dont_frag_ok(&self, ep_id: u64) -> bool {
    self
      .ep_map
      .get(&ep_id)
      .is_some_and(|ep| ep.ty == SockType::Dgram && ep.cfg.dont_frag)
  }

  /// Sets the traffic-class byte carrying ECN bits.
  pub(crate) fn set_tos_ecn(&mut self, ep_id: u64, tos: u8) -> IoResult<()> {
    let ep = self
      .ep_map
      .get_mut(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    let EpKind::Udp(udp) = &mut ep.kind else {
      return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
    };
    udp.tos_ecn = tos;
    Ok(())
  }

  /// Whether a datagram endpoint holds a queued datagram.
  pub(crate) fn udp_recv_ready(&self, ep_id: u64) -> bool {
    match self.ep_map.get(&ep_id).map(|ep| &ep.kind) {
      Some(EpKind::Udp(udp)) => !udp.rx_queue.is_empty(),
      _ => true,
    }
  }

  /// Sender address of a datagram endpoint, binding it on first use.
  fn udp_src_addr(&mut self, ep_id: u64) -> IoResult<SocketAddr> {
    let (domain, bound) = {
      let ep = self
        .ep_map
        .get(&ep_id)
        .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
      let EpKind::Udp(udp) = &ep.kind else {
        return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
      };
      (ep.domain, udp.local_addr)
    };
    match bound {
      Some(addr) => Ok(addr),
      None => {
        let addr = self.next_udp_addr(domain);
        if let Some(ep) = self.ep_map.get_mut(&ep_id)
          && let EpKind::Udp(udp) = &mut ep.kind
        {
          udp.local_addr = Some(addr);
        }
        Ok(addr)
      }
    }
  }

  /// Delivers one datagram to a matching bound endpoint, or drops it.
  ///
  /// Several endpoints can match an unspecified or loopback bind, so the
  /// smallest `ep_id` wins: hash-map iteration order must not decide which
  /// receive queue takes the datagram, or repeated runs would diverge.
  fn deliver(
    &mut self,
    src: SocketAddr,
    dst: SocketAddr,
    data: &[u8],
    gso_seg: u16,
    ecn: u8,
  ) -> IoResult<usize> {
    let target = self
      .ep_map
      .iter()
      .filter(|(_, ep)| match &ep.kind {
        EpKind::Udp(udp) => udp.local_addr.is_some_and(|local| addr_match(local, dst)),
        EpKind::Stream(_) => false,
      })
      .map(|(&id, _)| id)
      .min();
    if let Some(target) = target
      && let Some(ep) = self.ep_map.get_mut(&target)
      && let EpKind::Udp(udp) = &mut ep.kind
    {
      udp.rx_queue.push_back(MockDatagram {
        data: data.to_vec(),
        src,
        gso_seg,
        ecn,
      });
    }
    Ok(data.len())
  }

  /// Sends one datagram and reports the payload byte count.
  pub(crate) fn udp_send(
    &mut self,
    ep_id: u64,
    data: &[u8],
    addr: SocketAddr,
    gso_seg: u16,
  ) -> IoResult<usize> {
    let src = self.udp_src_addr(ep_id)?;
    let ecn = match self.ep_map.get(&ep_id).map(|ep| &ep.kind) {
      Some(EpKind::Udp(udp)) => udp.tos_ecn,
      _ => 0,
    };
    self.deliver(src, addr, data, gso_seg, ecn)
  }

  /// Sends a batch of datagrams and reports how many were accepted.
  pub(crate) fn udp_send_batch(
    &mut self,
    ep_id: u64,
    pkt_li: &[&[u8]],
    addr_li: &[SocketAddr],
  ) -> IoResult<usize> {
    if addr_li.is_empty() {
      return Ok(0);
    }
    let src = self.udp_src_addr(ep_id)?;
    let ecn = match self.ep_map.get(&ep_id).map(|ep| &ep.kind) {
      Some(EpKind::Udp(udp)) => udp.tos_ecn,
      _ => 0,
    };
    let mut cnt = 0;
    if addr_li.len() == 1 {
      let addr = addr_li[0];
      for pkt in pkt_li {
        self.deliver(src, addr, pkt, 0, ecn)?;
        cnt += 1;
      }
    } else {
      for (pkt, &addr) in pkt_li.iter().zip(addr_li) {
        self.deliver(src, addr, pkt, 0, ecn)?;
        cnt += 1;
      }
    }
    Ok(cnt)
  }

  /// Sends `data` split into consecutive segments of `seg_size` bytes.
  pub(crate) fn udp_send_gso(
    &mut self,
    ep_id: u64,
    data: &[u8],
    addr: SocketAddr,
    seg_size: u16,
  ) -> IoResult<usize> {
    let src = self.udp_src_addr(ep_id)?;
    let ecn = match self.ep_map.get(&ep_id).map(|ep| &ep.kind) {
      Some(EpKind::Udp(udp)) => udp.tos_ecn,
      _ => 0,
    };
    if seg_size == 0 {
      self.deliver(src, addr, data, 0, ecn)?;
      return Ok(data.len());
    }
    let mut total = 0;
    for seg in data.chunks(usize::from(seg_size)) {
      self.deliver(src, addr, seg, seg_size, ecn)?;
      total += seg.len();
    }
    Ok(total)
  }

  /// Receives one datagram into `dst` and reports its kernel metadata.
  pub(crate) fn udp_recv(&mut self, ep_id: u64, dst: &mut [u8]) -> IoResult<UdpPktMeta> {
    let ep = self
      .ep_map
      .get_mut(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    let EpKind::Udp(udp) = &mut ep.kind else {
      return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
    };
    let Some(dgram) = udp.rx_queue.pop_front() else {
      return Err(err(io::ErrorKind::WouldBlock, TXT_WOULD_BLOCK));
    };
    let n = dst.len().min(dgram.data.len());
    dst[..n].copy_from_slice(&dgram.data[..n]);
    Ok(UdpPktMeta {
      addr: dgram.src,
      len: n,
      gso_seg: dgram.gso_seg,
      ecn: dgram.ecn,
      truncated: dgram.data.len() > n,
    })
  }

  /// Receives one datagram scattered across `dst_li` and reports its metadata.
  pub(crate) fn udp_recv_vec(
    &mut self,
    ep_id: u64,
    dst_li: &mut [&mut [u8]],
  ) -> IoResult<UdpPktMeta> {
    let ep = self
      .ep_map
      .get_mut(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    let EpKind::Udp(udp) = &mut ep.kind else {
      return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
    };
    let Some(dgram) = udp.rx_queue.pop_front() else {
      return Err(err(io::ErrorKind::WouldBlock, TXT_WOULD_BLOCK));
    };
    let mut off = 0usize;
    for dst in dst_li {
      if off >= dgram.data.len() {
        break;
      }
      let take = dst.len().min(dgram.data.len() - off);
      dst[..take].copy_from_slice(&dgram.data[off..off + take]);
      off += take;
    }
    Ok(UdpPktMeta {
      addr: dgram.src,
      len: off,
      gso_seg: dgram.gso_seg,
      ecn: dgram.ecn,
      truncated: dgram.data.len() > off,
    })
  }

  /// Receives a batch of datagrams with their metadata.
  pub(crate) fn udp_recv_batch(
    &mut self,
    ep_id: u64,
    dst_li: &mut [&mut [u8]],
  ) -> IoResult<Vec<UdpPktMeta>> {
    let ep = self
      .ep_map
      .get_mut(&ep_id)
      .ok_or_else(|| err(io::ErrorKind::NotConnected, TXT_NO_EP))?;
    let EpKind::Udp(udp) = &mut ep.kind else {
      return Err(err(io::ErrorKind::InvalidInput, TXT_WRONG_TYPE));
    };
    if udp.rx_queue.is_empty() {
      return Err(err(io::ErrorKind::WouldBlock, TXT_WOULD_BLOCK));
    }
    let mut meta_li = Vec::with_capacity(dst_li.len().min(udp.rx_queue.len()));
    for dst in dst_li {
      let Some(dgram) = udp.rx_queue.pop_front() else {
        break;
      };
      let n = dst.len().min(dgram.data.len());
      dst[..n].copy_from_slice(&dgram.data[..n]);
      meta_li.push(UdpPktMeta {
        addr: dgram.src,
        len: n,
        gso_seg: dgram.gso_seg,
        ecn: dgram.ecn,
        truncated: dgram.data.len() > n,
      });
    }
    Ok(meta_li)
  }
}

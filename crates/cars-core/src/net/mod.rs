// SPDX-License-Identifier: GPL-3.0-only
// Original to cars; no DiPlay or ChairPlay source.

mod accept;
mod os;
mod scoped_address;

use std::net::{IpAddr, SocketAddr};

pub use accept::{accept_from, is_internal_air_play_peer};
pub use os::OsNetStack;
pub use scoped_address::ScopedAddress;

pub trait NetStack: Send + Sync {
    fn tcp_listen(&self, addr: SocketAddr) -> std::io::Result<Box<dyn TcpListen>>;
    fn tcp_connect(
        &self,
        local: Option<IpAddr>,
        remote: SocketAddr,
        timeout_millis: u64,
    ) -> std::io::Result<Box<dyn TcpConn>>;
    fn udp_bind(&self, addr: SocketAddr) -> std::io::Result<Box<dyn UdpSock>>;
}

pub trait TcpListen: Send + Sync {
    fn local_addr(&self) -> std::io::Result<SocketAddr>;
    /// Ok(None) on timeout. Fails once closed.
    fn accept(&self, timeout_millis: u64) -> std::io::Result<Option<Box<dyn TcpConn>>>;
    fn close(&self);
}

pub trait TcpConn: Send + Sync {
    /// Canonical: an IPv4-mapped IPv6 peer is reported as its IPv4 address.
    fn peer_addr(&self) -> std::io::Result<SocketAddr>;
    fn local_addr(&self) -> std::io::Result<SocketAddr>;
    /// Ok(0) is end of stream. A read timeout surfaces as ErrorKind::TimedOut.
    fn read(&self, buf: &mut [u8]) -> std::io::Result<usize>;
    fn write_all(&self, data: &[u8]) -> std::io::Result<()>;
    /// None or Some(0) blocks without a limit, as a Java soTimeout of 0 does.
    fn set_read_timeout_millis(&self, timeout_millis: Option<u64>) -> std::io::Result<()>;
    fn set_nodelay(&self, on: bool) -> std::io::Result<()>;
    fn set_keepalive(&self, on: bool) -> std::io::Result<()>;
    fn set_linger_zero(&self) -> std::io::Result<()>;
    /// Idempotent; unblocks pending reads and writes on other threads.
    fn shutdown(&self);
}

pub trait UdpSock: Send + Sync {
    fn local_addr(&self) -> std::io::Result<SocketAddr>;
    /// Ok(None) on timeout. Fails once closed.
    fn recv_from(&self, buf: &mut [u8], timeout_millis: u64) -> std::io::Result<Option<(usize, SocketAddr)>>;
    fn send_to(&self, data: &[u8], to: SocketAddr) -> std::io::Result<usize>;
    /// Returns the size the system actually applied.
    fn set_recv_buffer_bytes(&self, bytes: usize) -> std::io::Result<usize>;
    fn close(&self);
}

/// The address with any IPv4-mapped IPv6 form reduced to IPv4; an IPv6 scope id is kept.
pub fn canonical(addr: SocketAddr) -> SocketAddr {
    match addr {
        SocketAddr::V6(v6) => match v6.ip().to_ipv4_mapped() {
            Some(v4) => SocketAddr::new(IpAddr::V4(v4), v6.port()),
            None => addr,
        },
        SocketAddr::V4(_) => addr,
    }
}

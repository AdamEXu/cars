// SPDX-License-Identifier: GPL-3.0-only
// Derived from DiPlay (com/shilapi/xcertplay/airplay/AirPlaySession.kt).

use std::cell::RefCell;
use std::net::{IpAddr, Ipv6Addr, SocketAddr};
use std::sync::Arc;
use std::sync::atomic::Ordering;

use cars_core::bytes::{ascii_bytes, to_hex_string};
use cars_core::net::{TcpConn, TcpListen, accept_from};
use cars_crypto::hkdf_sha512;
use cars_plist::{Dict, Value, bplist, dict};
use parking_lot::ReentrantMutexGuard;

use super::{
    AirPlaySession, PLIST_CONTENT_TYPE, READ_CHUNK_BYTES, SessionHandle, delivery_text, headers_text, status,
    value_text,
};
use crate::AirPlayError;
use crate::control_cipher::ControlCipher;
use crate::rtsp::RtspMessage;

const EVENTS_SALT: &[u8] = b"Events-Salt";
const EVENTS_WRITE_KEY_INFO: &[u8] = b"Events-Write-Encryption-Key";
const EVENTS_READ_KEY_INFO: &[u8] = b"Events-Read-Encryption-Key";

/// Guarded by the session's event write lock. Never borrowed across a socket write or a callback, so a
/// failed write can close the session while the lock is held.
#[derive(Default)]
pub(super) struct EventState {
    pub(super) socket: Option<Arc<dyn TcpConn>>,
    pub(super) cipher: Option<ControlCipher>,
    pub(super) cseq: u32,
    pub(super) pending_night_mode: Option<bool>,
}

pub(super) type EventGuard<'a> = ReentrantMutexGuard<'a, RefCell<EventState>>;

impl AirPlaySession {
    pub(super) fn send_command_locked(&self, guard: &EventGuard<'_>, command: &Dict, extra_headers: &str) -> bool {
        let (socket, cseq) = {
            let mut state = guard.borrow_mut();
            let Some(socket) = state.socket.clone() else {
                return false;
            };
            if state.cipher.is_none() {
                return false;
            }
            state.cseq = state.cseq.wrapping_add(1);
            (socket, state.cseq)
        };
        let body = match bplist::encode(&Value::Dict(command.clone())) {
            Ok(body) => body,
            Err(error) => {
                tracing::warn!("airplay event command encode failed: {error}");
                return false;
            }
        };
        let head = format!(
            "POST /command RTSP/1.0\r\n{extra_headers}Content-Type: {PLIST_CONTENT_TYPE}\r\nContent-Length: {}\r\nCSeq: {cseq}\r\n\r\n",
            body.len()
        );
        self.trace(|| format!("airplay event tx headers={head} bodyHex={}", to_hex_string(&body)));
        let mut plaintext = ascii_bytes(&head);
        plaintext.extend_from_slice(&body);
        let encrypted = guard
            .borrow_mut()
            .cipher
            .as_mut()
            .map(|cipher| cipher.encrypt(&plaintext));
        let result = match encrypted {
            Some(bytes) => socket.write_all(&bytes),
            None => Err(std::io::Error::new(
                std::io::ErrorKind::NotConnected,
                "event cipher closed",
            )),
        };
        match result {
            Ok(()) => true,
            Err(error) => {
                tracing::warn!(
                    "airplay event command failed type={}: {error}",
                    command.get("type").map_or("null".to_owned(), value_text)
                );
                self.close();
                false
            }
        }
    }

    pub(super) fn send_pending_night_mode_locked(&self, guard: &EventGuard<'_>) -> bool {
        let Some(night) = guard.borrow().pending_night_mode else {
            return true;
        };
        let sent = self.send_command_locked(
            guard,
            &dict! { "type" => "setNightMode", "params" => dict! { "nightMode" => night } },
            "",
        );
        if sent {
            guard.borrow_mut().pending_night_mode = None;
        }
        sent
    }

    pub(super) fn open_event(&self) -> Result<u16, AirPlayError> {
        let server: Arc<dyn TcpListen> = Arc::from(
            self.net
                .tcp_listen(SocketAddr::new(IpAddr::V6(Ipv6Addr::UNSPECIFIED), 0))?,
        );
        let port = server.local_addr()?.port();
        *self.event_server.lock() = Some(server.clone());
        if let Some(session) = self.arc() {
            self.spawn("airplay-event-accept", move || session.accept_event(server));
        }
        Ok(port)
    }

    fn accept_event(self: Arc<Self>, server: Arc<dyn TcpListen>) {
        if let Err(error) = self.accept_and_read_event(server.as_ref())
            && !self.closed.load(Ordering::Acquire)
        {
            tracing::error!("airplay event accept failed: {error}");
            self.close();
        }
    }

    fn accept_and_read_event(self: &Arc<Self>, server: &dyn TcpListen) -> Result<(), AirPlayError> {
        let expected = self
            .peer_address
            .ok_or_else(|| AirPlayError::Io(std::io::Error::other("control peer unknown")))?;
        let socket = accept_from(server, expected, &self.closed, &|_| {
            self.debug_log("airplay event rejected sender outside the control session", true);
        })?;
        socket.set_linger_zero()?;
        socket.set_nodelay(true)?;
        let remote = socket
            .peer_addr()
            .map_or("null".to_owned(), |address| format!("/{address}"));
        self.debug_log(
            &format!("airplay event connection accepted from {remote} noDelay=true"),
            true,
        );
        let socket: Arc<dyn TcpConn> = Arc::from(socket);
        self.event.lock().borrow_mut().socket = Some(socket.clone());
        let Some(shared) = self.pairing.lock().verify.shared().copied() else {
            tracing::error!("airplay event rejected: pair-verify shared secret unavailable");
            socket.shutdown();
            self.close();
            return Ok(());
        };
        let write_key = hkdf_sha512(&shared, EVENTS_SALT, EVENTS_WRITE_KEY_INFO, 32);
        let read_key = hkdf_sha512(&shared, EVENTS_SALT, EVENTS_READ_KEY_INFO, 32);
        {
            let guard = self.event.lock();
            guard.borrow_mut().cipher = Some(ControlCipher::new(read_key, write_key));
            self.send_pending_night_mode_locked(&guard);
        }
        let video_delivery = self.video_playback_availability.set_event_ready(true);
        self.debug_log(
            &format!(
                "airplay video event ready availability={}",
                delivery_text(video_delivery)
            ),
            true,
        );
        self.reapply_cluster_content();
        self.run_event_read(&socket);
        Ok(())
    }

    fn run_event_read(&self, socket: &Arc<dyn TcpConn>) {
        let mut encrypted = Vec::new();
        let mut plaintext = Vec::new();
        let mut buffer = vec![0u8; READ_CHUNK_BYTES];
        'read: while !self.closed.load(Ordering::Acquire) {
            let count = match socket.read(&mut buffer) {
                Ok(0) => break,
                Ok(count) => count,
                Err(error) => {
                    if !self.closed.load(Ordering::Acquire) {
                        tracing::error!("airplay event read failed: {error}");
                    }
                    break;
                }
            };
            encrypted.extend_from_slice(&buffer[..count]);
            let decrypted = {
                let guard = self.event.lock();
                let mut state = guard.borrow_mut();
                let Some(cipher) = state.cipher.as_mut() else {
                    break;
                };
                cipher.decrypt(&encrypted)
            };
            let decrypted = match decrypted {
                Ok(decrypted) => decrypted,
                Err(error) => {
                    tracing::error!("airplay event decrypt failed encrypted={}: {error}", encrypted.len());
                    break;
                }
            };
            encrypted = decrypted.rest;
            plaintext.extend_from_slice(&decrypted.data);
            let parsed = match RtspMessage::parse_messages(&plaintext) {
                Ok(parsed) => parsed,
                Err(error) => {
                    if !self.closed.load(Ordering::Acquire) {
                        tracing::error!("airplay event read failed: {error}");
                    }
                    break;
                }
            };
            plaintext = parsed.rest;
            for message in parsed.messages {
                if message.method.starts_with("RTSP/") || message.method.starts_with("HTTP/") {
                    continue;
                }
                self.debug_log(
                    &format!(
                        "airplay event rx {} {} cseq={} body={}",
                        message.method,
                        message.path,
                        message.headers.get("cseq").unwrap_or("-"),
                        message.body.len()
                    ),
                    true,
                );
                let response = RtspMessage::build_response(&message, &status(200));
                self.trace(|| {
                    format!(
                        "airplay event rx headers={} bodyHex={}",
                        headers_text(&message.headers),
                        to_hex_string(&message.body)
                    )
                });
                self.trace(|| format!("airplay event tx wireHex={}", to_hex_string(&response)));
                let guard = self.event.lock();
                let bytes = guard
                    .borrow_mut()
                    .cipher
                    .as_mut()
                    .map(|cipher| cipher.encrypt(&response));
                let Some(bytes) = bytes else {
                    break 'read;
                };
                if let Err(error) = socket.write_all(&bytes) {
                    if !self.closed.load(Ordering::Acquire) {
                        tracing::error!("airplay event read failed: {error}");
                    }
                    break 'read;
                }
            }
        }
        self.debug_log("airplay event connection closed", true);
        self.video_playback_availability.set_event_ready(false);
        {
            let guard = self.event.lock();
            let mut state = guard.borrow_mut();
            if state
                .socket
                .as_ref()
                .is_some_and(|current| Arc::ptr_eq(current, socket))
            {
                state.socket = None;
            }
            state.cipher = None;
        }
        socket.shutdown();
        if !self.closed.load(Ordering::Acquire) {
            self.close();
        }
    }
}

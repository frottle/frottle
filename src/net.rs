//! TCP socket table used by the networking builtins.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::io::AsRawFd;

pub enum Socket {
    Listener(TcpListener),
    Stream(TcpStream),
}

pub struct NetState {
    next_id: i64,
    sockets: HashMap<i64, Socket>,
}

impl Default for NetState {
    fn default() -> Self {
        Self::new()
    }
}

impl NetState {
    pub fn new() -> Self {
        NetState {
            next_id: 1,
            sockets: HashMap::new(),
        }
    }

    fn insert(&mut self, socket: Socket) -> i64 {
        let id = self.next_id;
        self.next_id += 1;
        self.sockets.insert(id, socket);
        id
    }

    pub fn listen_on(&mut self, host: &str, port: i64) -> Result<i64, String> {
        if !(0..=65535).contains(&port) {
            return Err(format!("invalid port {}", port));
        }
        let listener = TcpListener::bind((host, port as u16))
            .map_err(|e| format!("tcpListenOn {}:{} failed: {}", host, port, e))?;
        Ok(self.insert(Socket::Listener(listener)))
    }

    pub fn accept(&mut self, id: i64) -> Result<i64, String> {
        let stream = {
            let listener = match self.sockets.get(&id) {
                Some(Socket::Listener(l)) => l,
                _ => return Err(format!("socket {} is not a listener", id)),
            };
            listener
                .accept()
                .map_err(|e| format!("tcpAccept on {} failed: {}", id, e))?
                .0
        };
        Ok(self.insert(Socket::Stream(stream)))
    }

    pub fn local_port(&self, id: i64) -> Result<i64, String> {
        match self.sockets.get(&id) {
            Some(Socket::Listener(l)) => l
                .local_addr()
                .map(|a| a.port() as i64)
                .map_err(|e| format!("tcpLocalPort on {} failed: {}", id, e)),
            Some(Socket::Stream(s)) => s
                .local_addr()
                .map(|a| a.port() as i64)
                .map_err(|e| format!("tcpLocalPort on {} failed: {}", id, e)),
            None => Err(format!("unknown socket {}", id)),
        }
    }

    pub fn connect(&mut self, host: &str, port: i64) -> Result<i64, String> {
        if !(0..=65535).contains(&port) {
            return Err(format!("invalid port {}", port));
        }
        let stream = TcpStream::connect((host, port as u16))
            .map_err(|e| format!("tcpConnect {}:{} failed: {}", host, port, e))?;
        Ok(self.insert(Socket::Stream(stream)))
    }

    pub fn read(&mut self, id: i64, max_bytes: i64) -> Result<String, String> {
        if max_bytes <= 0 {
            return Err("tcpRead maxBytes must be positive".to_string());
        }
        let stream = match self.sockets.get_mut(&id) {
            Some(Socket::Stream(s)) => s,
            _ => return Err(format!("socket {} is not a stream", id)),
        };
        let cap = (max_bytes as usize).min(1 << 20);
        let mut buf = vec![0u8; cap];
        let n = stream
            .read(&mut buf)
            .map_err(|e| format!("tcpRead on {} failed: {}", id, e))?;
        Ok(String::from_utf8_lossy(&buf[..n]).into_owned())
    }

    pub fn write(&mut self, id: i64, data: &str) -> Result<(), String> {
        let stream = match self.sockets.get_mut(&id) {
            Some(Socket::Stream(s)) => s,
            _ => return Err(format!("socket {} is not a stream", id)),
        };
        stream
            .write_all(data.as_bytes())
            .and_then(|_| stream.flush())
            .map_err(|e| format!("tcpWrite on {} failed: {}", id, e))
    }

    pub fn close(&mut self, id: i64) -> Result<(), String> {
        match self.sockets.remove(&id) {
            Some(_) => Ok(()),
            None => Err(format!("unknown socket {}", id)),
        }
    }

    pub fn set_zero_copy(&self, id: i64, enable: bool) -> Result<(), String> {
        match self.sockets.get(&id) {
            Some(Socket::Stream(s)) => crate::sys::set_socket_zero_copy(s.as_raw_fd(), enable)
                .map_err(|e| format!("tcpSetZeroCopy on {} failed: {}", id, e)),
            Some(Socket::Listener(_)) => Err(format!("socket {} is not a stream", id)),
            None => Err(format!("unknown socket {}", id)),
        }
    }
}

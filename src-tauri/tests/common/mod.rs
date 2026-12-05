//! A tiny HTTP server for tests: serves byte buffers by path, honours Range,
//! and can be told to cut a response short.
#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Default)]
pub struct State {
    /// path ("/a.bin") -> body
    pub files: HashMap<String, Vec<u8>>,
    /// answer Range requests with 206; otherwise always the whole body
    pub honor_range: bool,
    /// send only this many body bytes of the next response, then hang up
    pub cut_next_after: Option<usize>,
    /// every request seen: (path, Range header)
    pub requests: Vec<(String, Option<String>)>,
}

pub struct Server {
    pub url: String,
    pub state: Arc<Mutex<State>>,
}

impl Server {
    pub fn start() -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        let state = Arc::new(Mutex::new(State { honor_range: true, ..State::default() }));
        let shared = state.clone();
        thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut first = String::new();
                if reader.read_line(&mut first).is_err() {
                    continue;
                }
                let path = first.split_whitespace().nth(1).unwrap_or("/").to_string();
                let mut range = None;
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some(v) = line.to_ascii_lowercase().strip_prefix("range:") {
                        range = Some(v.trim().to_string());
                    }
                }
                let mut st = shared.lock().unwrap();
                st.requests.push((path.clone(), range.clone()));
                let Some(body) = st.files.get(&path).cloned() else {
                    let _ = stream.write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                    continue;
                };
                let start = range
                    .as_deref()
                    .filter(|_| st.honor_range)
                    .and_then(|r| r.strip_prefix("bytes="))
                    .and_then(|r| r.strip_suffix('-'))
                    .and_then(|n| n.parse::<usize>().ok());
                let cut = st.cut_next_after.take();
                drop(st);
                let (head, part) = match start {
                    Some(s) if s >= body.len() => (
                        format!(
                            "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{}\r\nContent-Length: 0\r\n",
                            body.len()
                        ),
                        &body[0..0],
                    ),
                    Some(s) => (
                        format!(
                            "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {}-{}/{}\r\nContent-Length: {}\r\n",
                            s,
                            body.len() - 1,
                            body.len(),
                            body.len() - s
                        ),
                        &body[s..],
                    ),
                    None => (
                        format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n", body.len()),
                        &body[..],
                    ),
                };
                let _ = stream.write_all(format!("{head}Connection: close\r\n\r\n").as_bytes());
                let send = cut.map_or(part, |n| &part[..n.min(part.len())]);
                let _ = stream.write_all(send);
            }
        });
        Server { url, state }
    }

    pub fn put(&self, path: &str, body: &[u8]) {
        self.state.lock().unwrap().files.insert(path.to_string(), body.to_vec());
    }

    pub fn requests(&self) -> Vec<(String, Option<String>)> {
        self.state.lock().unwrap().requests.clone()
    }
}

/// Bytes that don't compress and don't repeat: a stand-in for firmware.
pub fn noise(len: usize, seed: u64) -> Vec<u8> {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    (0..len)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect()
}

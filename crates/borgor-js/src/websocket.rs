use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::thread;

use base64::Engine as _;
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};
use url::Url;

#[derive(Debug, Clone)]
pub enum WsEvent {
    Open { id: u32 },
    Message { id: u32, text: String },
    Error { id: u32, message: String },
    Close { id: u32, code: u16, reason: String },
}

enum WsStream {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Read for WsStream {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self {
            WsStream::Plain(s) => s.read(buf),
            WsStream::Tls(s) => s.read(buf),
        }
    }
}

impl Write for WsStream {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        match self {
            WsStream::Plain(s) => s.write(buf),
            WsStream::Tls(s) => s.write(buf),
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        match self {
            WsStream::Plain(s) => s.flush(),
            WsStream::Tls(s) => s.flush(),
        }
    }
}

pub struct WsConnection {
    writer: Option<Arc<Mutex<WsStream>>>,
}

impl std::fmt::Debug for WsConnection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WsConnection").finish()
    }
}

impl WsConnection {
    pub fn connect(
        id: u32,
        url_str: &str,
        events: Arc<Mutex<VecDeque<WsEvent>>>,
    ) -> Result<Self, String> {
        let parsed = Url::parse(url_str).map_err(|e| format!("Invalid WebSocket URL: {e}"))?;
        let is_tls = match parsed.scheme() {
            "ws" => false,
            "wss" => true,
            other => return Err(format!("Unsupported WebSocket scheme: {other}")),
        };
        let host = parsed
            .host_str()
            .ok_or_else(|| "Missing WebSocket host".to_string())?
            .to_string();
        let port = parsed.port_or_known_default().unwrap_or(if is_tls { 443 } else { 80 });
        let addr = format!("{host}:{port}");
        let tcp = TcpStream::connect(&addr).map_err(|e| format!("WebSocket connect failed: {e}"))?;
        let _ = tcp.set_nodelay(true);

        let mut stream = if is_tls {
            let mut roots = RootCertStore::empty();
            let cert_res = rustls_native_certs::load_native_certs();
            for cert in cert_res.certs {
                let _ = roots.add(cert);
            }
            #[allow(deprecated)]
            let cfg = Arc::new(
                ClientConfig::builder()
                    .with_root_certificates(roots)
                    .with_no_client_auth(),
            );
            let sname = ServerName::try_from(host.clone())
                .map_err(|_| "Invalid TLS server name".to_string())?;
            let conn = ClientConnection::new(cfg, sname)
                .map_err(|e| format!("TLS setup failed: {e}"))?;
            WsStream::Tls(Box::new(StreamOwned::new(conn, tcp)))
        } else {
            WsStream::Plain(tcp)
        };

        let mut key_bytes = [0u8; 16];
        for (i, b) in key_bytes.iter_mut().enumerate() {
            *b = ((id.wrapping_mul(31) + i as u32 * 17 + 0x5A) & 0xFF) as u8;
        }
        let sec_key = base64::engine::general_purpose::STANDARD.encode(key_bytes);
        let path_q = match parsed.query() {
            Some(q) => format!("{}?{}", parsed.path(), q),
            None => parsed.path().to_string(),
        };
        let path_q = if path_q.is_empty() { "/".to_string() } else { path_q };
        let req = format!(
            "GET {path_q} HTTP/1.1\r\nHost: {host}:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {sec_key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
        );
        stream
            .write_all(req.as_bytes())
            .and_then(|_| stream.flush())
            .map_err(|e| format!("WebSocket handshake write error: {e}"))?;

        let mut hdr = Vec::with_capacity(512);
        let mut byte = [0u8; 1];
        while hdr.len() < 8192 {
            stream
                .read_exact(&mut byte)
                .map_err(|e| format!("WebSocket handshake read error: {e}"))?;
            hdr.push(byte[0]);
            if hdr.ends_with(b"\r\n\r\n") {
                break;
            }
        }
        let hdr_str = String::from_utf8_lossy(&hdr);
        if !hdr_str.contains("101") {
            return Err(format!(
                "WebSocket upgrade rejected: {}",
                hdr_str.lines().next().unwrap_or("")
            ));
        }
        let expected_accept = compute_accept_key(&sec_key);
        let accept_ok = hdr_str.lines().any(|line| {
            line.to_ascii_lowercase().starts_with("sec-websocket-accept:")
                && line.contains(&expected_accept)
        });
        if !accept_ok {
            return Err("Invalid Sec-WebSocket-Accept header".to_string());
        }

        if let Ok(mut q) = events.lock() {
            q.push_back(WsEvent::Open { id });
        }

        let is_plain = matches!(&stream, WsStream::Plain(_));
        if is_plain {
            if let WsStream::Plain(tcp_ref) = &stream
                && let Ok(reader_tcp) = tcp_ref.try_clone()
            {
                let ev_q = events.clone();
                thread::spawn(move || {
                    let mut rstream = WsStream::Plain(reader_tcp);
                    read_loop(id, &mut rstream, ev_q);
                });
            }
            return Ok(Self {
                writer: Some(Arc::new(Mutex::new(stream))),
            });
        }

        if let WsStream::Tls(ref mut tls_ref) = stream {
            let _ = tls_ref
                .sock
                .set_read_timeout(Some(std::time::Duration::from_millis(25)));
        }
        let shared = Arc::new(Mutex::new(stream));
        let reader_arc = shared.clone();
        let ev_q = events;
        thread::spawn(move || loop {
            let res = {
                let Ok(mut guard) = reader_arc.lock() else {
                    break;
                };
                read_frame(&mut guard)
            };
            match res {
                Ok((0x1, payload)) => {
                    let text = String::from_utf8_lossy(&payload).into_owned();
                    if let Ok(mut q) = ev_q.lock() {
                        q.push_back(WsEvent::Message { id, text });
                    }
                }
                Ok((0x8, payload)) => {
                    let code = if payload.len() >= 2 {
                        u16::from_be_bytes([payload[0], payload[1]])
                    } else {
                        1000
                    };
                    let reason = if payload.len() > 2 {
                        String::from_utf8_lossy(&payload[2..]).into_owned()
                    } else {
                        String::new()
                    };
                    if let Ok(mut q) = ev_q.lock() {
                        q.push_back(WsEvent::Close { id, code, reason });
                    }
                    break;
                }
                Ok((0x9, payload)) => {
                    if let Ok(mut guard) = reader_arc.lock() {
                        let _ = write_frame(&mut guard, 0x8A, &payload);
                    }
                }
                Ok(_) => {}
                Err(e) if e.contains("TimedOut") || e.contains("WouldBlock") || e.contains("timed out") => {
                    thread::sleep(std::time::Duration::from_millis(10));
                }
                Err(e) => {
                    if let Ok(mut q) = ev_q.lock() {
                        q.push_back(WsEvent::Error { id, message: e });
                    }
                    break;
                }
            }
        });

        Ok(Self {
            writer: Some(shared),
        })
    }

    pub fn send_text(&self, text: &str) -> Result<(), String> {
        let Some(ref arc) = self.writer else {
            return Err("WebSocket closed".to_string());
        };
        let mut guard = arc.lock().map_err(|_| "WebSocket lock error".to_string())?;
        write_frame(&mut guard, 0x81, text.as_bytes())
    }

    pub fn close(&mut self, code: u16, reason: &str) {
        if let Some(arc) = self.writer.take()
            && let Ok(mut guard) = arc.lock()
        {
            let mut payload = code.to_be_bytes().to_vec();
            payload.extend_from_slice(reason.as_bytes());
            let _ = write_frame(&mut guard, 0x88, &payload);
        }
    }
}

fn read_loop(id: u32, stream: &mut WsStream, events: Arc<Mutex<VecDeque<WsEvent>>>) {
    loop {
        match read_frame(stream) {
            Ok((opcode, payload)) => match opcode {
                0x1 => {
                    let text = String::from_utf8_lossy(&payload).into_owned();
                    if let Ok(mut q) = events.lock() {
                        q.push_back(WsEvent::Message { id, text });
                    }
                }
                0x8 => {
                    let code = if payload.len() >= 2 {
                        u16::from_be_bytes([payload[0], payload[1]])
                    } else {
                        1000
                    };
                    let reason = if payload.len() > 2 {
                        String::from_utf8_lossy(&payload[2..]).into_owned()
                    } else {
                        String::new()
                    };
                    if let Ok(mut q) = events.lock() {
                        q.push_back(WsEvent::Close { id, code, reason });
                    }
                    break;
                }
                0x9 => {
                    let _ = write_frame(stream, 0x8A, &payload);
                }
                _ => {}
            },
            Err(e) => {
                if let Ok(mut q) = events.lock() {
                    q.push_back(WsEvent::Error { id, message: e });
                }
                break;
            }
        }
    }
}

fn write_frame(stream: &mut WsStream, first_byte: u8, payload: &[u8]) -> Result<(), String> {
    let mut frame = Vec::with_capacity(10 + payload.len());
    frame.push(first_byte);
    let len = payload.len();
    if len < 126 {
        frame.push(0x80 | (len as u8));
    } else if len <= 65535 {
        frame.push(0x80 | 126);
        frame.extend_from_slice(&(len as u16).to_be_bytes());
    } else {
        frame.push(0x80 | 127);
        frame.extend_from_slice(&(len as u64).to_be_bytes());
    }
    let mask = [0x37u8, 0xFA, 0x21, 0x3D];
    frame.extend_from_slice(&mask);
    for (i, b) in payload.iter().enumerate() {
        frame.push(b ^ mask[i % 4]);
    }
    stream
        .write_all(&frame)
        .and_then(|_| stream.flush())
        .map_err(|e| format!("WebSocket write failed: {e}"))
}

fn read_frame(stream: &mut WsStream) -> Result<(u8, Vec<u8>), String> {
    let mut hdr = [0u8; 2];
    stream
        .read_exact(&mut hdr)
        .map_err(|e| format!("WebSocket read EOF: {e}"))?;
    let opcode = hdr[0] & 0x0F;
    let masked = (hdr[1] & 0x80) != 0;
    let mut len = (hdr[1] & 0x7F) as u64;
    if len == 126 {
        let mut ext = [0u8; 2];
        stream.read_exact(&mut ext).map_err(|e| e.to_string())?;
        len = u16::from_be_bytes(ext) as u64;
    } else if len == 127 {
        let mut ext = [0u8; 8];
        stream.read_exact(&mut ext).map_err(|e| e.to_string())?;
        len = u64::from_be_bytes(ext);
    }
    if len > 4 * 1024 * 1024 {
        return Err("WebSocket frame too large".to_string());
    }
    let mut mask = [0u8; 4];
    if masked {
        stream.read_exact(&mut mask).map_err(|e| e.to_string())?;
    }
    let mut payload = vec![0u8; len as usize];
    stream.read_exact(&mut payload).map_err(|e| e.to_string())?;
    if masked {
        for (i, b) in payload.iter_mut().enumerate() {
            *b ^= mask[i % 4];
        }
    }
    Ok((opcode, payload))
}

fn compute_accept_key(sec_key: &str) -> String {
    let mut input = sec_key.trim().as_bytes().to_vec();
    input.extend_from_slice(b"258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    let digest = sha1(&input);
    base64::engine::general_purpose::STANDARD.encode(digest)
}

fn sha1(data: &[u8]) -> [u8; 20] {
    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while (msg.len() % 64) != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut h0: u32 = 0x67452301;
    let mut h1: u32 = 0xEFCDAB89;
    let mut h2: u32 = 0x98BADCFE;
    let mut h3: u32 = 0x10325476;
    let mut h4: u32 = 0xC3D2E1F0;

    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 80];
        for (i, c) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*c);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h0, h1, h2, h3, h4);
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h0 = h0.wrapping_add(a);
        h1 = h1.wrapping_add(b);
        h2 = h2.wrapping_add(c);
        h3 = h3.wrapping_add(d);
        h4 = h4.wrapping_add(e);
    }

    let mut out = [0u8; 20];
    out[0..4].copy_from_slice(&h0.to_be_bytes());
    out[4..8].copy_from_slice(&h1.to_be_bytes());
    out[8..12].copy_from_slice(&h2.to_be_bytes());
    out[12..16].copy_from_slice(&h3.to_be_bytes());
    out[16..20].copy_from_slice(&h4.to_be_bytes());
    out
}

use crate::auth;
use anyhow::{anyhow, Result};
use rand::Rng;
use serde::Serialize;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

pub const DEFAULT_HTTP_PORT: u16 = 18765;
pub const DEFAULT_UDP_PORT: u16 = 18766;
pub const DISCOVER_MAGIC: &str = "EBUTYOU_PAIR_DISCOVER";
pub const REPLY_PREFIX: &str = "EBUTYOU_PAIR_HERE:";
pub const MAX_WRONG_ATTEMPTS: usize = 5;
const SESSION_TTL: Duration = Duration::from_secs(5 * 60);

#[derive(Debug, Clone, Serialize)]
pub struct PairingStatus {
    pub active: bool,
    pub pin: String,
    pub pin_formatted: String,
    pub port: u16,
    pub local_ips: Vec<String>,
    pub received: bool,
    pub message: String,
}

struct InnerSession {
    active: bool,
    pin: String,
    port: u16,
    received: bool,
    message: String,
    stop_flag: Arc<AtomicBool>,
}

#[derive(Clone)]
pub struct PairingManager {
    inner: Arc<Mutex<InnerSession>>,
}

impl Default for PairingManager {
    fn default() -> Self {
        Self::new()
    }
}

impl PairingManager {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(InnerSession {
                active: false,
                pin: String::new(),
                port: 0,
                received: false,
                message: String::new(),
                stop_flag: Arc::new(AtomicBool::new(true)),
            })),
        }
    }

    pub fn stop(&self) {
        if let Ok(mut st) = self.inner.lock() {
            st.stop_flag.store(true, Ordering::SeqCst);
            st.active = false;
        }
    }

    pub fn status(&self) -> PairingStatus {
        let Ok(st) = self.inner.lock() else {
            return PairingStatus {
                active: false,
                pin: String::new(),
                pin_formatted: String::new(),
                port: 0,
                local_ips: discover_local_ips(),
                received: false,
                message: String::new(),
            };
        };
        let pin_fmt = if st.pin.len() == 6 {
            format!("{} {}", &st.pin[0..3], &st.pin[3..6])
        } else {
            String::new()
        };
        PairingStatus {
            active: st.active,
            pin: st.pin.clone(),
            pin_formatted: pin_fmt,
            port: st.port,
            local_ips: discover_local_ips(),
            received: st.received,
            message: st.message.clone(),
        }
    }

    pub async fn start_receive<F>(&self, req_port: u16, udp_port: u16, on_cookie: F) -> Result<PairingStatus>
    where
        F: Fn(String) + Send + Sync + 'static,
    {
        self.stop();

        let listener = match TcpListener::bind(("0.0.0.0", req_port)).await {
            Ok(l) => l,
            Err(_) => TcpListener::bind(("0.0.0.0", 0)).await?,
        };
        let port = listener.local_addr()?.port();
        let pin = format!("{:06}", rand::thread_rng().gen_range(0..1_000_000u32));
        let stop_flag = Arc::new(AtomicBool::new(false));
        let attempts = Arc::new(AtomicUsize::new(0));
        let on_cookie = Arc::new(on_cookie);
        let started = Instant::now();

        {
            let mut st = self.inner.lock().map_err(|_| anyhow!("pairing lock"))?;
            st.active = true;
            st.pin = pin.clone();
            st.port = port;
            st.received = false;
            st.message = "Đang chờ máy kia gửi tài khoản...".to_string();
            st.stop_flag = stop_flag.clone();
        }

        // Optional UDP LAN discovery responder
        if udp_port > 0 {
            let stop_u = stop_flag.clone();
            std::thread::spawn(move || {
                let Ok(sock) = UdpSocket::bind(("0.0.0.0", udp_port)) else { return };
                let _ = sock.set_broadcast(true);
                let _ = sock.set_read_timeout(Some(Duration::from_millis(500)));
                let mut buf = [0u8; 256];
                while !stop_u.load(Ordering::SeqCst) {
                    if let Ok((n, src)) = sock.recv_from(&mut buf) {
                        if let Ok(msg) = std::str::from_utf8(&buf[..n]) {
                            if msg.trim() == DISCOVER_MAGIC {
                                let reply = format!("{REPLY_PREFIX}{port}");
                                let _ = sock.send_to(reply.as_bytes(), src);
                            }
                        }
                    }
                }
            });
        }

        let inner_arc = self.inner.clone();
        tokio::spawn(async move {
            while !stop_flag.load(Ordering::SeqCst) {
                if started.elapsed() > SESSION_TTL {
                    stop_flag.store(true, Ordering::SeqCst);
                    if let Ok(mut st) = inner_arc.lock() {
                        st.active = false;
                        st.message = "Mã 6 số đã hết hạn (5 phút).".to_string();
                    }
                    break;
                }
                match tokio::time::timeout(Duration::from_millis(500), listener.accept()).await {
                    Ok(Ok((stream, _))) => {
                        let pin_c = pin.clone();
                        let stop_c = stop_flag.clone();
                        let att_c = attempts.clone();
                        let cb_c = on_cookie.clone();
                        let in_c = inner_arc.clone();
                        tokio::spawn(async move {
                            handle_pair_conn(stream, port, &pin_c, stop_c, att_c, cb_c, in_c).await;
                        });
                    }
                    Ok(Err(_)) => break,
                    Err(_) => continue,
                }
            }
        });

        Ok(self.status())
    }
}

async fn handle_pair_conn<F>(
    mut stream: TcpStream,
    tcp_port: u16,
    expected_pin: &str,
    stop_flag: Arc<AtomicBool>,
    attempts: Arc<AtomicUsize>,
    on_cookie: Arc<F>,
    inner: Arc<Mutex<InnerSession>>,
) where
    F: Fn(String) + Send + Sync + 'static,
{
    let mut buf = vec![0u8; 64 * 1024];
    let n = match tokio::time::timeout(Duration::from_secs(5), stream.read(&mut buf)).await {
        Ok(Ok(v)) if v > 0 => v,
        _ => return,
    };
    let req_str = String::from_utf8_lossy(&buf[..n]).to_string();
    let Some((head, initial_body)) = req_str.split_once("\r\n\r\n") else { return };
    let first = head.lines().next().unwrap_or_default();
    let mut parts = first.split_whitespace();
    let method = parts.next().unwrap_or_default();
    let path = parts.next().unwrap_or_default();

    if method == "GET" && (path == "/" || path.starts_with("/?")) {
        let html = build_pairing_html();
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
            html.len()
        );
        let _ = stream.write_all(resp.as_bytes()).await;
        return;
    }

    if method == "GET" && path.starts_with("/api/pair/ping") {
        let json = format!(r#"{{"app":"EbutYouPair","port":{tcp_port}}}"#);
        let _ = write_json(&mut stream, 200, "OK", &json).await;
        return;
    }

    if method != "POST" || !path.starts_with("/api/pair") {
        let _ = write_json(&mut stream, 404, "Not Found", r#"{"ok":false,"error":"Not found"}"#).await;
        return;
    }

    let mut content_len = 0usize;
    for line in head.lines().skip(1) {
        if let Some((k, v)) = line.split_once(':') {
            if k.trim().eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().unwrap_or(0);
            }
        }
    }
    let mut body = initial_body.as_bytes().to_vec();
    while body.len() < content_len && body.len() < 512 * 1024 {
        let mut chunk = [0u8; 4096];
        match tokio::time::timeout(Duration::from_secs(3), stream.read(&mut chunk)).await {
            Ok(Ok(r)) if r > 0 => body.extend_from_slice(&chunk[..r]),
            _ => break,
        }
    }

    if attempts.load(Ordering::SeqCst) >= MAX_WRONG_ATTEMPTS {
        let _ = write_json(&mut stream, 429, "Too Many Requests", r#"{"ok":false,"error":"Đã khóa phiên do sai quá 5 lần."}"#).await;
        stop_flag.store(true, Ordering::SeqCst);
        return;
    }

    let Ok(j) = serde_json::from_slice::<serde_json::Value>(&body) else {
        let _ = write_json(&mut stream, 400, "Bad Request", r#"{"ok":false,"error":"JSON lỗi"}"#).await;
        return;
    };
    let given_pin: String = j
        .get("pin")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let raw_cookie = j.get("cookie").and_then(|v| v.as_str()).unwrap_or_default();

    if !constant_time_eq(expected_pin.as_bytes(), given_pin.as_bytes()) {
        let count = attempts.fetch_add(1, Ordering::SeqCst) + 1;
        if count >= MAX_WRONG_ATTEMPTS {
            let _ = write_json(&mut stream, 429, "Too Many Requests", r#"{"ok":false,"error":"Sai quá 5 lần. Phiên đã đóng."}"#).await;
            stop_flag.store(true, Ordering::SeqCst);
            if let Ok(mut st) = inner.lock() {
                st.active = false;
                st.message = "Sai mã quá 5 lần. Phiên ghép đôi đã đóng.".to_string();
            }
        } else {
            let left = MAX_WRONG_ATTEMPTS - count;
            let msg = format!(r#"{{"ok":false,"error":"Sai mã 6 số (còn {left} lần)"}}"#);
            let _ = write_json(&mut stream, 403, "Forbidden", &msg).await;
        }
        return;
    }

    let norm = auth::parse_cookie_input(raw_cookie);
    if !auth::has_valid_cookie(&norm) {
        let _ = write_json(&mut stream, 400, "Bad Request", r#"{"ok":false,"error":"Cookie thiếu SAPISID hoặc __Secure-3PAPISID"}"#).await;
        return;
    }

    // Store cookie BEFORE replying 200 OK
    on_cookie(norm);
    if let Ok(mut st) = inner.lock() {
        st.active = false;
        st.received = true;
        st.message = "Đã nhận tài khoản thành công!".to_string();
    }
    let _ = write_json(&mut stream, 200, "OK", r#"{"ok":true,"message":"Đã đăng nhập thành công!"}"#).await;
    stop_flag.store(true, Ordering::SeqCst);
}

pub async fn send_to_phone(
    client: &reqwest::Client,
    pin: &str,
    cookie: &str,
    optional_ip: &str,
) -> Result<String> {
    let clean_pin: String = pin.chars().filter(|c| !c.is_whitespace()).collect();
    if clean_pin.len() != 6 {
        return Err(anyhow!("Vui lòng nhập đủ 6 chữ số."));
    }
    let norm = auth::parse_cookie_input(cookie);
    if !auth::has_valid_cookie(&norm) {
        return Err(anyhow!("PC chưa có Cookie đăng nhập hợp lệ."));
    }

    let (host, port) = if !optional_ip.trim().is_empty() {
        (optional_ip.trim().to_string(), DEFAULT_HTTP_PORT)
    } else {
        let found = discover_receiver_lan(DEFAULT_UDP_PORT, DEFAULT_HTTP_PORT).await;
        found.ok_or_else(|| anyhow!("Không tìm thấy điện thoại qua Wi-Fi (đã thử UDP & quét cổng 18765). Hãy nhập IP hiển thị trên điện thoại."))?
    };

    let resp = client
        .post(format!("http://{host}:{port}/api/pair"))
        .json(&serde_json::json!({ "pin": clean_pin, "cookie": norm }))
        .timeout(Duration::from_secs(8))
        .send()
        .await?;
    let status = resp.status();
    let j: serde_json::Value = resp.json().await.unwrap_or_default();
    if status.is_success() && j.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
        Ok(j.get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("Đã gửi tài khoản sang điện thoại!")
            .to_string())
    } else {
        let err = j
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("Gửi thất bại");
        Err(anyhow!("{err}"))
    }
}

pub async fn discover_receiver_lan(udp_port: u16, http_port: u16) -> Option<(String, u16)> {
    // Tier 1: Multi-burst UDP broadcast to 255.255.255.255 + every local subnet directed broadcast
    if let Ok(Some(found)) = tokio::task::spawn_blocking(move || discover_phone_udp(udp_port)).await {
        return Some(found);
    }
    // Tier 2: Guaranteed parallel /24 TCP port probe + GET /api/pair/ping handshake
    discover_phone_tcp_scan(http_port).await
}

fn discover_phone_udp(udp_port: u16) -> Option<(String, u16)> {
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    let _ = sock.set_broadcast(true);
    let _ = sock.set_read_timeout(Some(Duration::from_millis(250)));
    let mut targets: Vec<String> = vec![format!("255.255.255.255:{udp_port}")];
    for ip_str in discover_local_ips() {
        if let Ok(v4) = ip_str.parse::<Ipv4Addr>() {
            let o = v4.octets();
            let sub = format!("{}.{}.{}.255:{udp_port}", o[0], o[1], o[2]);
            if !targets.contains(&sub) {
                targets.push(sub);
            }
        }
    }
    let started = Instant::now();
    let mut second_burst_sent = false;
    for t in &targets {
        let _ = sock.send_to(DISCOVER_MAGIC.as_bytes(), t);
    }
    let mut buf = [0u8; 256];
    while started.elapsed() < Duration::from_millis(1100) {
        if !second_burst_sent && started.elapsed() >= Duration::from_millis(320) {
            second_burst_sent = true;
            for t in &targets {
                let _ = sock.send_to(DISCOVER_MAGIC.as_bytes(), t);
            }
        }
        if let Ok((n, src)) = sock.recv_from(&mut buf) {
            if let Ok(msg) = std::str::from_utf8(&buf[..n]) {
                if let Some(port_str) = msg.trim().strip_prefix(REPLY_PREFIX) {
                    if let Ok(port) = port_str.trim().parse::<u16>() {
                        return Some((src.ip().to_string(), port));
                    }
                }
            }
        }
    }
    None
}

async fn discover_phone_tcp_scan(http_port: u16) -> Option<(String, u16)> {
    let mut prefixes: Vec<([u8; 3], u8)> = Vec::new();
    for ip_str in discover_local_ips() {
        if let Ok(v4) = ip_str.parse::<Ipv4Addr>() {
            let o = v4.octets();
            let is_private = o[0] == 10
                || (o[0] == 172 && (16..=31).contains(&o[1]))
                || (o[0] == 192 && o[1] == 168);
            if is_private && !prefixes.iter().any(|(p, _)| *p == [o[0], o[1], o[2]]) && prefixes.len() < 2 {
                prefixes.push(([o[0], o[1], o[2]], o[3]));
            }
        }
    }
    if prefixes.is_empty() {
        return None;
    }
    let sem = Arc::new(tokio::sync::Semaphore::new(64));
    let (tx, mut rx) = tokio::sync::mpsc::channel::<(String, u16)>(1);
    for (p, self_last) in prefixes {
        for last in 1u8..=254u8 {
            if last == self_last {
                continue;
            }
            let ip = Ipv4Addr::new(p[0], p[1], p[2], last);
            let sem_c = sem.clone();
            let tx_c = tx.clone();
            tokio::spawn(async move {
                let Ok(_permit) = sem_c.acquire().await else { return };
                if tx_c.is_closed() {
                    return;
                }
                let Ok(Ok(mut stream)) = tokio::time::timeout(
                    Duration::from_millis(380),
                    TcpStream::connect((ip, http_port)),
                )
                .await
                else {
                    return;
                };
                let req = b"GET /api/pair/ping HTTP/1.1\r\nHost: local\r\nConnection: close\r\n\r\n";
                if stream.write_all(req).await.is_err() {
                    return;
                }
                let mut buf = [0u8; 256];
                if let Ok(Ok(n)) = tokio::time::timeout(Duration::from_millis(450), stream.read(&mut buf)).await {
                    if n > 0 {
                        let txt = String::from_utf8_lossy(&buf[..n]);
                        if txt.contains("EbutYouPair") {
                            let _ = tx_c.send((ip.to_string(), http_port)).await;
                        }
                    }
                }
            });
        }
    }
    drop(tx);
    rx.recv().await
}

pub fn discover_local_ips() -> Vec<String> {
    // Zero-crate LAN IPv4 probe across common private/public targets (does not send any packet)
    let mut ips = Vec::new();
    for target in ["1.1.1.1:80", "192.168.1.1:80", "192.168.0.1:80", "10.0.0.1:80"] {
        if let Ok(sock) = UdpSocket::bind("0.0.0.0:0") {
            if sock.connect(target).is_ok() {
                if let Ok(addr) = sock.local_addr() {
                    if let IpAddr::V4(v4) = addr.ip() {
                        if !v4.is_loopback() && v4 != Ipv4Addr::UNSPECIFIED {
                            let s = v4.to_string();
                            if !ips.contains(&s) {
                                ips.push(s);
                            }
                        }
                    }
                }
            }
        }
    }
    ips
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

async fn write_json(stream: &mut TcpStream, code: u16, reason: &str, json: &str) -> std::io::Result<()> {
    let resp = format!(
        "HTTP/1.1 {code} {reason}\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{json}",
        json.len()
    );
    stream.write_all(resp.as_bytes()).await
}

fn build_pairing_html() -> &'static str {
    r#"<!doctype html><html lang='vi'><head><meta charset='utf-8'><meta name='viewport' content='width=device-width,initial-scale=1'><title>EbutYou PC — Ghép đôi mã 6 số</title><style>body{background:#0f0f0f;color:#f1f1f1;font-family:Segoe UI,sans-serif;margin:0;padding:24px;display:flex;justify-content:center}.card{max-width:460px;width:100%;background:#181818;border:1px solid #272727;border-radius:16px;padding:22px}h1{margin:0 0 6px;font-size:20px}.sub{color:#aaa;font-size:13px;margin:0 0 18px}label{display:block;font-size:13px;font-weight:600;margin:12px 0 6px}input[type=text],textarea{width:100%;box-sizing:border-box;background:#272727;color:#fff;border:1px solid #3a3a3a;border-radius:10px;padding:12px;font-size:15px}#pin{font-size:24px;letter-spacing:6px;text-align:center;font-weight:700}button{width:100%;margin-top:16px;background:#ff0033;color:#fff;border:0;border-radius:20px;padding:12px;font-size:15px;font-weight:700;cursor:pointer}#msg{margin-top:12px;font-size:13px;text-align:center}.ok{color:#2ecc71}.err{color:#ff6b81}</style></head><body><div class='card'><h1>EbutYou PC — Ghép đôi nhanh</h1><p class='sub'>Nhập mã 6 số trên PC &amp; chọn file cookies.txt hoặc dán Cookie.</p><label>Mã 6 số</label><input id='pin' type='text' maxlength='7' placeholder='123 456'><label>File cookies.txt</label><input id='file' type='file' accept='.txt'><label>Hoặc dán Cookie</label><textarea id='cookie' rows='4' placeholder='SAPISID=...; SID=...;'></textarea><button id='send'>Đăng nhập sang PC</button><div id='msg'></div></div><script>document.getElementById('file').onchange=e=>{const f=e.target.files[0];if(!f)return;const r=new FileReader();r.onload=()=>document.getElementById('cookie').value=r.result;r.readAsText(f)};document.getElementById('send').onclick=async()=>{const m=document.getElementById('msg');m.textContent='Đang gửi...';try{const res=await fetch('/api/pair',{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify({pin:document.getElementById('pin').value,cookie:document.getElementById('cookie').value})});const j=await res.json();m.className=j.ok?'ok':'err';m.textContent=j.message||j.error||'Lỗi'}catch(e){m.className='err';m.textContent=''+e}}</script></body></html>"#
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_pairing_server_pin_and_lockout() {
        let pm = PairingManager::new();
        let got = Arc::new(Mutex::new(String::new()));
        let got_c = got.clone();
        let st = pm
            .start_receive(0, 0, move |c| {
                if let Ok(mut g) = got_c.lock() {
                    *g = c;
                }
            })
            .await
            .unwrap();
        assert_eq!(st.pin.len(), 6);
        let client = reqwest::Client::new();
        let bad_pin = if st.pin == "000000" { "111111" } else { "000000" };
        let r_bad = client
            .post(format!("http://127.0.0.1:{}/api/pair", st.port))
            .json(&serde_json::json!({ "pin": bad_pin, "cookie": "SAPISID=abc" }))
            .send()
            .await
            .unwrap();
        assert_eq!(r_bad.status(), 403);

        let r_ok = client
            .post(format!("http://127.0.0.1:{}/api/pair", st.port))
            .json(&serde_json::json!({ "pin": st.pin_formatted, "cookie": "SAPISID=tok99; SID=s1" }))
            .send()
            .await
            .unwrap();
        assert_eq!(r_ok.status(), 200);
        assert!(got.lock().unwrap().contains("SAPISID=tok99"));

        // Lockout test
        let pm2 = PairingManager::new();
        let st2 = pm2.start_receive(0, 0, |_| {}).await.unwrap();
        let bp = if st2.pin == "999999" { "888888" } else { "999999" };
        for _ in 0..4 {
            let r = client
                .post(format!("http://127.0.0.1:{}/api/pair", st2.port))
                .json(&serde_json::json!({ "pin": bp, "cookie": "SAPISID=x" }))
                .send()
                .await
                .unwrap();
            assert_eq!(r.status(), 403);
        }
        let r5 = client
            .post(format!("http://127.0.0.1:{}/api/pair", st2.port))
            .json(&serde_json::json!({ "pin": bp, "cookie": "SAPISID=x" }))
            .send()
            .await
            .unwrap();
        assert_eq!(r5.status(), 429);
    }

    #[tokio::test]
    async fn test_pairing_ping_endpoint() {
        let pm = PairingManager::new();
        let st = pm.start_receive(0, 0, |_| {}).await.unwrap();
        let client = reqwest::Client::new();
        let r = client
            .get(format!("http://127.0.0.1:{}/api/pair/ping", st.port))
            .send()
            .await
            .unwrap();
        assert_eq!(r.status(), 200);
        let body = r.text().await.unwrap();
        assert!(body.contains("EbutYouPair"));
        assert!(body.contains(&st.port.to_string()));
        pm.stop();
    }
}

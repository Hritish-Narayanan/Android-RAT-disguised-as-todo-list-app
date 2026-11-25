// Minimal blocking HTTP/1.1 client over a plain TCP socket (libc).
// Supports GET and POST with a body. No TLS (C2 server is operator-run;
// TLS can be added in front with a reverse proxy if the internet link is untrusted).

use std::net::IpAddr;

struct Raw {
    fd: i32,
}

fn dns(host: &str) -> Result<(std::net::Ipv4Addr, u16), String> {
    // Use getaddrinfo via libc for proper resolution.
    unsafe {
        let c = std::ffi::CString::new(host).map_err(|e| e.to_string())?;
        let mut hints: libc::addrinfo = std::mem::zeroed();
        hints.ai_family = libc::AF_INET;
        hints.ai_socktype = libc::SOCK_STREAM;
        let mut res: *mut libc::addrinfo = std::ptr::null_mut();
        let rc = libc::getaddrinfo(c.as_ptr(), std::ptr::null(), &hints, &mut res);
        if rc != 0 || res.is_null() {
            return Err(format!("getaddrinfo {} failed", host));
        }
        let ai = &*res;
        if ai.ai_family == libc::AF_INET {
            let sa = ai.ai_addr as *const libc::sockaddr_in;
            let port = u16::from_be((*sa).sin_port);
            let mut ip = [0u8; 4];
            for i in 0..4 {
                ip[i] = *(*sa).sin_addr.s_addr.to_ne_bytes().get(i).unwrap();
            }
            libc::freeaddrinfo(res);
            Ok((std::net::Ipv4Addr::from(ip), port))
        } else {
            libc::freeaddrinfo(res);
            Err(format!("no A record for {}", host))
        }
    }
}

fn connect(host: &str, port: u16, timeout: u32) -> Result<Raw, String> {
    let ip = match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => v4,
        Ok(_) => return Err("ipv6 not supported".into()),
        Err(_) => dns(host).map(|(i, _)| i)?,
    };
    unsafe {
        let fd = libc::socket(libc::AF_INET, libc::SOCK_STREAM, 0);
        if fd < 0 {
            return Err(format!("socket: {}", std::io::Error::last_os_error()));
        }
        let tv: libc::timeval = libc::timeval {
            tv_sec: timeout as i64,
            tv_usec: 0,
        };
        let tsize = std::mem::size_of::<libc::timeval>();
        let _ = libc::setsockopt(fd, libc::SOL_SOCKET, libc::SO_RCVTIMEO, &tv as *const _ as *const _, tsize as u32);
        let _ = libc::setsockopt(fd, libc::SOL_SOCKET, libc::SO_SNDTIMEO, &tv as *const _ as *const _, tsize as u32);
        let addr: libc::sockaddr_in = sockaddr_in(ip, port);
        let rc = libc::connect(fd, &addr as *const _ as *const libc::sockaddr, std::mem::size_of::<libc::sockaddr_in>() as u32);
        if rc != 0 {
            let e = std::io::Error::last_os_error();
            libc::close(fd);
            return Err(format!("connect {}:{}", host, e));
        }
        Ok(Raw { fd })
    }
}

fn sockaddr_in(ip: std::net::Ipv4Addr, port: u16) -> libc::sockaddr_in {
    unsafe {
        let mut sa: libc::sockaddr_in = std::mem::zeroed();
        sa.sin_family = libc::AF_INET as _;
        sa.sin_port = port.to_be();
        let octets = ip.octets();
        sa.sin_addr.s_addr = u32::from_ne_bytes([octets[0], octets[1], octets[2], octets[3]]);
        sa
    }
}

impl Raw {
    fn read_line(&mut self) -> Result<Option<String>, String> {
        let mut buf = [0u8; 1];
        let mut line: Vec<u8> = Vec::new();
        loop {
            let n = unsafe { libc::recv(self.fd, buf.as_mut_ptr() as *mut _, 1, 0) };
            if n <= 0 {
                return Ok(Some(String::from_utf8_lossy(&line).into_owned()));
            }
            let c = buf[0];
            line.push(c);
            if c == b'\n' {
                return Ok(Some(String::from_utf8_lossy(&line).into_owned()));
            }
            if line.len() > 8192 {
                return Err("header line too long".into());
            }
        }
    }

    fn read_exact(&mut self, buf: &mut [u8]) -> Result<(), String> {
        let mut got = 0;
        while got < buf.len() {
            let n = unsafe { libc::recv(self.fd, buf[got..].as_mut_ptr() as *mut _, buf.len() - got, 0) };
            if n <= 0 {
                return Err("short read".into());
            }
            got += n as usize;
        }
        Ok(())
    }

    #[allow(dead_code)]
    fn read_body(&mut self, len: usize) -> Result<Vec<u8>, String> {
        let mut body = vec![0u8; len];
        let mut got = 0;
        while got < len {
            let n = unsafe { libc::recv(self.fd, body[got..].as_mut_ptr() as *mut _, len - got, 0) };
            if n <= 0 {
                return Err("short read body".into());
            }
            got += n as usize;
        }
        Ok(body)
    }
}

impl Drop for Raw {
    fn drop(&mut self) {
        unsafe { libc::close(self.fd); }
    }
}

pub struct Response {
    pub status: u16,
    pub body: String,
}

/// Perform an HTTP request. `path` like "/c2". `body` optional. `timeout_secs` bounds
/// both connect and read (use a large value for long-poll).
pub fn request(host: &str, port: u16, method: &str, path: &str, headers: &[(&str, &str)], body: Option<&str>, timeout_secs: u32) -> Result<Response, String> {
    let mut raw = connect(host, port, timeout_secs)?;
    let mut req = String::new();
    req.push_str(&format!("{} {} HTTP/1.1\r\n", method, path));
    req.push_str(&format!("Host: {}\r\n", host));
    let has_len = headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("content-length"));
    let has_conn = headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("connection"));
    if let Some(b) = body {
        if !has_len {
            req.push_str(&format!("Content-Length: {}\r\n", b.len()));
        }
    }
    for (k, v) in headers {
        req.push_str(&format!("{}: {}\r\n", k, v));
    }
    if !has_conn {
        req.push_str("Connection: close\r\n");
    }
    req.push_str("\r\n");
    if let Some(b) = body {
        req.push_str(b);
    }
    let bytes = req.into_bytes();
    let mut sent = 0;
    unsafe {
        while sent < bytes.len() {
            let n = libc::send(raw.fd, bytes[sent..].as_ptr() as *const _, bytes.len() - sent, libc::MSG_NOSIGNAL);
            if n <= 0 {
                return Err(format!("send failed: {}", std::io::Error::last_os_error()));
            }
            sent += n as usize;
        }
    }

    // Read status line
    let status_line = raw.read_line()?.ok_or("eof status")?;
    let status: u16 = status_line.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);

    let mut content_length: Option<usize> = None;
    let mut chunked = false;
    loop {
        let line = raw.read_line()?.ok_or("eof header")?;
        let t = line.trim_end();
        if t.is_empty() {
            break;
        }
        if let Some((k, v)) = t.split_once(':') {
            let k = k.trim().to_ascii_lowercase();
            let v = v.trim();
            if k == "content-length" {
                content_length = v.parse().ok();
            } else if k == "transfer-encoding" && v.contains("chunked") {
                chunked = true;
            }
        }
    }

    let body = if chunked {
        // read chunks
        let mut out = Vec::new();
        loop {
            let size_line = raw.read_line()?.ok_or("eof chunk")?;
            let size_str = size_line.trim().split(';').next().unwrap_or("").trim();
            let size = usize::from_str_radix(size_str, 16).unwrap_or(0);
            if size == 0 {
                let _ = raw.read_line();
                break;
            }
            let mut buf = vec![0u8; size];
            raw.read_exact(&mut buf)?;
            out.extend_from_slice(&buf);
            let _ = raw.read_line(); // trailing CRLF
        }
        String::from_utf8_lossy(&out).into_owned()
    } else {
        let len = content_length.unwrap_or(0);
        let mut buf = vec![0u8; len];
        if len > 0 {
            raw.read_exact(&mut buf)?;
        }
        String::from_utf8_lossy(&buf).into_owned()
    };

    Ok(Response { status, body })
}

/// Convenience POST of a JSON envelope.
pub fn post(host: &str, port: u16, path: &str, body: &str, headers: &[(&str, &str)], timeout_secs: u32) -> Result<Response, String> {
    request(host, port, "POST", path, headers, Some(body), timeout_secs)
}

/// Convenience GET.
pub fn get(host: &str, port: u16, path: &str, headers: &[(&str, &str)], timeout_secs: u32) -> Result<Response, String> {
    request(host, port, "GET", path, headers, None, timeout_secs)
}

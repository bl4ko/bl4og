use std::io::{self, BufRead, Write};
use std::time::Instant;

pub const MAX_HEAD: usize = 16 * 1024;
pub const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self'; img-src 'self' data:; font-src 'self'; connect-src 'self'; object-src 'none'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'; require-trusted-types-for 'script'";
pub const REFERRER_POLICY: &str = "no-referrer";
pub const PERMISSIONS_POLICY: &str = "camera=(), microphone=(), geolocation=()";

#[derive(Debug)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub query: String,
    pub headers: Vec<(String, String)>,
}

#[derive(Debug)]
pub enum ReadError {
    Closed,
    Bad,
    TooLarge,
    Timeout,
    Io,
}

impl From<io::Error> for ReadError {
    fn from(e: io::Error) -> Self {
        match e.kind() {
            io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut => ReadError::Timeout,
            _ => ReadError::Io,
        }
    }
}

pub fn read_head<R: BufRead>(r: &mut R, deadline: Instant) -> Result<Request, ReadError> {
    let mut head: Vec<u8> = Vec::with_capacity(1024);
    loop {
        if Instant::now() > deadline {
            return Err(ReadError::Timeout);
        }
        let buf = r.fill_buf()?;
        if buf.is_empty() {
            return Err(if head.is_empty() {
                ReadError::Closed
            } else {
                ReadError::Bad
            });
        }
        let old = head.len();
        let take = buf.len().min(MAX_HEAD + 4 - old);
        head.extend_from_slice(&buf[..take]);
        let from = old.saturating_sub(3);
        if let Some(pos) = head[from..].windows(4).position(|w| w == b"\r\n\r\n") {
            let end = from + pos + 4;
            r.consume(end - old);
            head.truncate(end - 4);
            return parse_head(&head);
        }
        r.consume(take);
        if head.len() > MAX_HEAD {
            return Err(ReadError::TooLarge);
        }
    }
}

fn parse_head(head: &[u8]) -> Result<Request, ReadError> {
    let text = std::str::from_utf8(head).map_err(|_| ReadError::Bad)?;
    let mut lines = text.split("\r\n");
    let mut first = lines.next().ok_or(ReadError::Bad)?.split(' ');
    let (Some(method), Some(target), Some(version), None) =
        (first.next(), first.next(), first.next(), first.next())
    else {
        return Err(ReadError::Bad);
    };
    if !version.starts_with("HTTP/1.") || !target.starts_with('/') || method.is_empty() {
        return Err(ReadError::Bad);
    }
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let mut headers = Vec::new();
    for line in lines {
        let (k, v) = line.split_once(':').ok_or(ReadError::Bad)?;
        if k.is_empty() || k.contains(' ') {
            return Err(ReadError::Bad);
        }
        headers.push((k.to_ascii_lowercase(), v.trim().to_string()));
    }
    Ok(Request {
        method: method.to_string(),
        path: path.to_string(),
        query: query.to_string(),
        headers,
    })
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    pub fn param(&self, name: &str) -> Option<String> {
        self.query
            .split('&')
            .filter(|pair| !pair.is_empty())
            .filter_map(|kv| kv.split_once('=').or(Some((kv, ""))))
            .find(|(k, _)| *k == name)
            .and_then(|(_, v)| percent_decode(&v.replace('+', " ")))
    }
}

pub fn percent_decode(input: &str) -> Option<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return None;
            }
            let hi = hex_val(bytes[i + 1])?;
            let lo = hex_val(bytes[i + 2])?;
            out.push((hi << 4) | lo);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

pub fn has_traversal(raw_path: &str) -> bool {
    if !raw_path.starts_with('/') {
        return true;
    }
    let lower = raw_path.to_ascii_lowercase();
    if lower.contains("..")
        || lower.contains('\\')
        || lower.contains('\0')
        || lower.contains("%2e")
        || lower.contains("%2f")
        || lower.contains("%5c")
        || lower.contains("%00")
        || raw_path.bytes().any(|b| b < 0x20 || b == 0x7f)
    {
        return true;
    }
    let Some(decoded) = percent_decode(raw_path) else {
        return true;
    };
    if decoded.contains('\\')
        || decoded.contains('\0')
        || decoded.bytes().any(|b| b < 0x20 || b == 0x7f)
    {
        return true;
    }
    for segment in decoded.split('/').skip(1) {
        if segment == "." || segment == ".." {
            return true;
        }
    }
    false
}

pub fn etag(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("\"{:x}-{:016x}\"", bytes.len(), hash)
}

pub fn if_none_match_matches(header: Option<&str>, current_etag: &str) -> bool {
    let Some(raw) = header else {
        return false;
    };
    let current = current_etag.strip_prefix("W/").unwrap_or(current_etag);
    raw.split(',').any(|candidate| {
        let trimmed = candidate.trim();
        trimmed == "*" || trimmed.strip_prefix("W/").unwrap_or(trimmed) == current
    })
}

pub struct Response {
    pub status: u16,
    pub headers: Vec<(&'static str, String)>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn new(status: u16, content_type: &str, body: Vec<u8>) -> Self {
        Self {
            status,
            headers: vec![("Content-Type", content_type.to_string())],
            body,
        }
    }

    pub fn empty(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Vec::new(),
        }
    }

    pub fn redirect(location: &str) -> Self {
        Self::empty(301)
            .with("Location", location)
            .with("Cache-Control", "public, max-age=3600")
    }

    pub fn with(mut self, key: &'static str, value: impl Into<String>) -> Self {
        self.headers.push((key, value.into()));
        self
    }
}

pub fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        301 => "Moved Permanently",
        304 => "Not Modified",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        _ => "Status",
    }
}

pub fn write_response<W: Write>(w: &mut W, resp: Response, head_only: bool) -> io::Result<()> {
    let mut head = format!("HTTP/1.1 {} {}\r\n", resp.status, reason(resp.status));
    head.push_str(&format!("Content-Security-Policy: {CSP}\r\n"));
    head.push_str(&format!("Referrer-Policy: {REFERRER_POLICY}\r\n"));
    head.push_str("X-Content-Type-Options: nosniff\r\n");
    head.push_str(&format!("Permissions-Policy: {PERMISSIONS_POLICY}\r\n"));

    for (k, v) in &resp.headers {
        if v.contains(['\r', '\n']) {
            continue;
        }
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    if resp.status != 304 {
        head.push_str(&format!("Content-Length: {}\r\n", resp.body.len()));
    }
    head.push_str("Connection: close\r\n\r\n");
    w.write_all(head.as_bytes())?;
    if !head_only && resp.status != 304 && !resp.body.is_empty() {
        w.write_all(&resp.body)?;
    }
    w.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use std::time::Duration;

    fn later() -> Instant {
        Instant::now() + Duration::from_secs(10)
    }

    #[test]
    fn parses_get_and_query_params() {
        let raw = "GET /?tag=git%20rebase HTTP/1.1\r\nHost: blog.bl4ko.com\r\nIf-None-Match: \"abc\"\r\n\r\n";
        let mut c = Cursor::new(raw.as_bytes());
        let req = read_head(&mut c, later()).unwrap();
        assert_eq!(req.method, "GET");
        assert_eq!(req.path, "/");
        assert_eq!(req.param("tag").as_deref(), Some("git rebase"));
        assert_eq!(req.header("if-none-match"), Some("\"abc\""));
    }

    #[test]
    fn rejects_traversal_paths() {
        for bad in [
            "/../etc/passwd",
            "/posts/..%2fsecret",
            "/posts/%2e%2e/secret",
            "/posts/%2E%2E/secret",
            "/posts/foo%2fbar",
            "/posts/foo%5cbar",
            "/posts/foo\\bar",
            "/posts/./foo",
            "/posts/foo%00.png",
        ] {
            assert!(has_traversal(bad), "expected traversal rejection for {bad}");
        }
        for good in [
            "/",
            "/posts/github-rebase-issue",
            "/posts/github-rebase-issue/",
            "/posts/github-rebase-issue/github-rebase-button.png",
            "/vendor/clanker-ui/clanker-ui-core.min.css",
            "/rss.xml",
        ] {
            assert!(!has_traversal(good), "unexpected rejection for {good}");
        }
    }

    #[test]
    fn matches_etags_strong_weak_and_wildcard() {
        let tag = etag(b"hello world");
        assert!(if_none_match_matches(Some(&tag), &tag));
        assert!(if_none_match_matches(Some(&format!("W/{tag}")), &tag));
        assert!(if_none_match_matches(Some("*"), &tag));
        assert!(if_none_match_matches(
            Some(&format!("\"other\", {tag}")),
            &tag
        ));
        assert!(!if_none_match_matches(Some("\"nope\""), &tag));
        assert!(!if_none_match_matches(None, &tag));
    }

    #[test]
    fn writes_security_headers_on_every_response() {
        let resp = Response::new(200, "text/html; charset=utf-8", b"ok".to_vec());
        let mut out = Vec::new();
        write_response(&mut out, resp, false).unwrap();
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains(&format!("Content-Security-Policy: {CSP}\r\n")));
        assert!(text.contains("Referrer-Policy: no-referrer\r\n"));
        assert!(text.contains("X-Content-Type-Options: nosniff\r\n"));
        assert!(text.contains("Permissions-Policy: camera=(), microphone=(), geolocation=()\r\n"));
        assert!(text.ends_with("\r\n\r\nok"));
    }
}

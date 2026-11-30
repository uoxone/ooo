//! HTTP request parsing with validation against malformed input.

use std::collections::HashMap;
use std::fmt;
use std::io::{self, BufRead, BufReader};
use std::net::TcpStream;

const MAX_HEADER_SIZE: usize = 64 * 1024;
const MAX_HEADERS: usize = 100;
const MAX_BODY_SIZE: usize = 10 * 1024 * 1024;
const MAX_URI_LEN: usize = 8192;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Get,
    Post,
    Head,
    Put,
    Delete,
    Options,
    Patch,
}

impl Method {
    pub fn parse(s: &str) -> Option<Method> {
        match s {
            "GET" => Some(Method::Get),
            "POST" => Some(Method::Post),
            "HEAD" => Some(Method::Head),
            "PUT" => Some(Method::Put),
            "DELETE" => Some(Method::Delete),
            "OPTIONS" => Some(Method::Options),
            "PATCH" => Some(Method::Patch),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Post => "POST",
            Method::Head => "HEAD",
            Method::Put => "PUT",
            Method::Delete => "DELETE",
            Method::Options => "OPTIONS",
            Method::Patch => "PATCH",
        }
    }
}

impl fmt::Display for Method {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone)]
pub struct Request {
    pub method: Method,
    pub path: String,
    pub query: String,
    pub version: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error {
    pub message: String,
    pub status: u16,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for Error {}

impl Request {
    pub fn from_stream(stream: &TcpStream) -> Result<Request, Error> {
        let mut reader = BufReader::new(stream);
        Self::from_reader(&mut reader)
    }

    pub fn from_reader<R: BufRead>(reader: &mut R) -> Result<Request, Error> {
        let mut request_line = String::new();
        read_limited_line(reader, &mut request_line, MAX_URI_LEN + 32)?;
        if request_line.is_empty() {
            return Err(Error {
                message: "empty request".into(),
                status: 400,
            });
        }

        let (method, target, version) = parse_request_line(&request_line)?;
        let (path, query) = split_target(target)?;

        let mut headers = HashMap::new();
        let mut header_bytes = 0usize;

        loop {
            let mut line = String::new();
            read_limited_line(reader, &mut line, MAX_HEADER_SIZE)?;
            if line.is_empty() {
                break;
            }
            header_bytes += line.len() + 2;
            if header_bytes > MAX_HEADER_SIZE {
                return Err(Error {
                    message: "headers too large".into(),
                    status: 431,
                });
            }
            if headers.len() >= MAX_HEADERS {
                return Err(Error {
                    message: "too many headers".into(),
                    status: 431,
                });
            }
            let (name, value) = parse_header(&line)?;
            headers.insert(name, value);
        }

        let body = read_body(reader, &headers)?;

        Ok(Request {
            method,
            path,
            query,
            version,
            headers,
            body,
        })
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(&name.to_ascii_lowercase()).map(|s| s.as_str())
    }
}

fn read_limited_line<R: BufRead>(
    reader: &mut R,
    buf: &mut String,
    max: usize,
) -> Result<(), Error> {
    buf.clear();
    let mut total = 0usize;
    loop {
        let mut byte = [0u8; 1];
        match io::Read::read(reader, &mut byte) {
            Ok(0) => break,
            Ok(_) => {
                total += 1;
                if total > max {
                    return Err(Error {
                        message: "line too long".into(),
                        status: 414,
                    });
                }
                if byte[0] == b'\n' {
                    break;
                }
                if byte[0] != b'\r' {
                    buf.push(byte[0] as char);
                }
            }
            Err(e) => {
                return Err(Error {
                    message: format!("read error: {}", e),
                    status: 400,
                });
            }
        }
    }
    Ok(())
}

fn parse_request_line(line: &str) -> Result<(Method, &str, String), Error> {
    let mut parts = line.split_whitespace();
    let method_s = parts.next().ok_or_else(|| Error {
        message: "missing method".into(),
        status: 400,
    })?;
    let target = parts.next().ok_or_else(|| Error {
        message: "missing request target".into(),
        status: 400,
    })?;
    let version = parts.next().ok_or_else(|| Error {
        message: "missing HTTP version".into(),
        status: 400,
    })?;
    if parts.next().is_some() {
        return Err(Error {
            message: "malformed request line".into(),
            status: 400,
        });
    }
    if !version.starts_with("HTTP/") {
        return Err(Error {
            message: "invalid HTTP version".into(),
            status: 400,
        });
    }
    let method = Method::parse(method_s).ok_or_else(|| Error {
        message: format!("unsupported method: {}", method_s),
        status: 405,
    })?;
    if target.len() > MAX_URI_LEN {
        return Err(Error {
            message: "URI too long".into(),
            status: 414,
        });
    }
    // Reject obvious control characters in the target
    if target.bytes().any(|b| b < 0x20 || b == 0x7f) {
        return Err(Error {
            message: "invalid characters in URI".into(),
            status: 400,
        });
    }
    Ok((method, target, version.to_string()))
}

fn split_target(target: &str) -> Result<(String, String), Error> {
    if target.starts_with('*') {
        return Ok((target.to_string(), String::new()));
    }
    // Absolute-form or origin-form; strip scheme/host if present
    let path_and_query = if let Some(rest) = target.strip_prefix("http://") {
        rest.find('/')
            .map(|i| &rest[i..])
            .unwrap_or("/")
    } else if let Some(rest) = target.strip_prefix("https://") {
        rest.find('/')
            .map(|i| &rest[i..])
            .unwrap_or("/")
    } else {
        target
    };

    if let Some(q) = path_and_query.find('?') {
        Ok((
            path_and_query[..q].to_string(),
            path_and_query[q + 1..].to_string(),
        ))
    } else {
        Ok((path_and_query.to_string(), String::new()))
    }
}

fn parse_header(line: &str) -> Result<(String, String), Error> {
    let colon = line.find(':').ok_or_else(|| Error {
        message: "malformed header".into(),
        status: 400,
    })?;
    let name = line[..colon].trim();
    let value = line[colon + 1..].trim();
    if name.is_empty() || name.bytes().any(|b| !(b.is_ascii_alphanumeric() || b == b'-')) {
        return Err(Error {
            message: "invalid header name".into(),
            status: 400,
        });
    }
    Ok((name.to_ascii_lowercase(), value.to_string()))
}

fn read_body<R: BufRead>(
    reader: &mut R,
    headers: &HashMap<String, String>,
) -> Result<Vec<u8>, Error> {
    let len = match headers.get("content-length") {
        Some(v) => v.parse::<usize>().map_err(|_| Error {
            message: "invalid Content-Length".into(),
            status: 400,
        })?,
        None => return Ok(Vec::new()),
    };
    if len > MAX_BODY_SIZE {
        return Err(Error {
            message: "body too large".into(),
            status: 413,
        });
    }
    let mut body = vec![0u8; len];
    io::Read::read_exact(reader, &mut body).map_err(|e| Error {
        message: format!("failed to read body: {}", e),
        status: 400,
    })?;
    Ok(body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn parse(raw: &str) -> Result<Request, Error> {
        let mut cursor = Cursor::new(raw.as_bytes());
        Request::from_reader(&mut cursor)
    }

    #[test]
    fn parse_get_request() {
        let req = parse("GET /hello?x=1 HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
        assert_eq!(req.method, Method::Get);
        assert_eq!(req.path, "/hello");
        assert_eq!(req.query, "x=1");
        assert_eq!(req.header("host"), Some("localhost"));
    }

    #[test]
    fn parse_post_with_body() {
        let raw = "POST /api HTTP/1.1\r\nHost: localhost\r\nContent-Length: 5\r\n\r\nhello";
        let req = parse(raw).unwrap();
        assert_eq!(req.method, Method::Post);
        assert_eq!(req.body, b"hello");
    }

    #[test]
    fn reject_malformed_request_line() {
        let err = parse("NOTAVALIDREQUEST\r\n\r\n").unwrap_err();
        assert_eq!(err.status, 400);
    }

    #[test]
    fn reject_bad_method() {
        let err = parse("TRACE / HTTP/1.1\r\nHost: x\r\n\r\n").unwrap_err();
        assert_eq!(err.status, 405);
    }

    #[test]
    fn reject_control_chars_in_uri() {
        let err = parse("GET /bad\x00path HTTP/1.1\r\nHost: x\r\n\r\n").unwrap_err();
        assert_eq!(err.status, 400);
    }
}

//! HTTP request parsing tests.

use std::io::Cursor;
use toko::http::{Method, Request};

fn parse(raw: &str) -> Result<Request, toko::http::RequestError> {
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

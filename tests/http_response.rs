//! HTTP response serialization tests.

use toko::http::Response;

#[test]
fn serialize_text_response() {
    let res = Response::text(200, "hello");
    let mut buf = Vec::new();
    res.write_to(&mut buf).unwrap();
    let s = String::from_utf8(buf).unwrap();
    assert!(s.starts_with("HTTP/1.1 200 OK\r\n"));
    assert!(s.contains("Content-Type: text/plain; charset=utf-8\r\n"));
    assert!(s.contains("Content-Length: 5\r\n"));
    assert!(s.contains("Server: Toko\r\n"));
    assert!(s.ends_with("\r\n\r\nhello"));
}

#[test]
fn not_found_status() {
    let res = Response::not_found();
    assert_eq!(res.status, 404);
}

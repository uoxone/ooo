//! Concurrent TCP HTTP server using one thread per connection.

use super::request::{Error as RequestError, Request};
use super::response::Response;
use std::io::Write;
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

pub type Handler = Arc<dyn Fn(Request) -> Response + Send + Sync + 'static>;

pub struct Server {
    addr: String,
    handler: Handler,
    running: Arc<AtomicBool>,
    active: Arc<AtomicUsize>,
}

impl Server {
    pub fn new(addr: impl Into<String>, handler: Handler) -> Self {
        Self {
            addr: addr.into(),
            handler,
            running: Arc::new(AtomicBool::new(false)),
            active: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn addr(&self) -> &str {
        &self.addr
    }

    /// Bind and serve until [`Server::stop`] is called or the listener fails.
    pub fn serve(&self) -> Result<(), std::io::Error> {
        let listener = TcpListener::bind(&self.addr)?;
        listener.set_nonblocking(false)?;
        self.running.store(true, Ordering::SeqCst);

        // Allow accept loop to wake periodically so stop() can take effect.
        listener.set_nonblocking(true)?;

        while self.running.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let handler = Arc::clone(&self.handler);
                    let active = Arc::clone(&self.active);
                    active.fetch_add(1, Ordering::SeqCst);
                    thread::spawn(move || {
                        handle_connection(stream, handler);
                        active.fetch_sub(1, Ordering::SeqCst);
                    });
                }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(5));
                }
                Err(e) => {
                    if self.running.load(Ordering::SeqCst) {
                        return Err(e);
                    }
                    break;
                }
            }
        }
        Ok(())
    }

    /// Serve in a background thread. Returns a handle to stop the server.
    pub fn spawn(self: &Arc<Self>) -> thread::JoinHandle<Result<(), std::io::Error>> {
        let server = Arc::clone(self);
        thread::spawn(move || server.serve())
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::SeqCst);
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    pub fn active_connections(&self) -> usize {
        self.active.load(Ordering::SeqCst)
    }
}

fn handle_connection(mut stream: TcpStream, handler: Handler) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));

    let response = match Request::from_stream(&stream) {
        Ok(req) => match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handler(req))) {
            Ok(res) => res,
            Err(_) => Response::internal_error(),
        },
        Err(RequestError { status, message }) => {
            if status >= 500 {
                Response::internal_error()
            } else {
                Response::text(status, message)
            }
        }
    };

    if let Err(e) = response.write_to(&mut stream) {
        // Client disconnect mid-response is normal under load / keep-alive close.
        match e.kind() {
            std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::ConnectionReset => {}
            _ => {
                let _ = writeln!(std::io::stderr(), "toko: write error: {}", e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn free_addr() -> String {
        // Bind to port 0 to get an ephemeral port, then release and reuse the number.
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        drop(listener);
        // Add uniqueness salt in case of race; still prefer the free port.
        let _ = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        format!("127.0.0.1:{}", port)
    }

    #[test]
    fn serve_get_and_stop() {
        let addr = free_addr();
        let handler: Handler = Arc::new(|req| {
            Response::text(200, format!("{} {}", req.method, req.path))
        });
        let server = Arc::new(Server::new(addr.clone(), handler));
        let handle = server.spawn();

        // Wait until listener is up
        let mut connected = false;
        for _ in 0..50 {
            if TcpStream::connect(&addr).is_ok() {
                connected = true;
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        assert!(connected, "server did not start");

        let mut stream = TcpStream::connect(&addr).unwrap();
        stream
            .write_all(b"GET /ping HTTP/1.1\r\nHost: localhost\r\n\r\n")
            .unwrap();
        let mut buf = Vec::new();
        stream.read_to_end(&mut buf).unwrap();
        let body = String::from_utf8_lossy(&buf);
        assert!(body.contains("200 OK"));
        assert!(body.contains("GET /ping"));

        server.stop();
        let _ = handle.join();
    }
}

//! Concurrent TCP HTTP server using one thread per connection.

use super::request::{Error as RequestError, Request};
use super::response::Response;
use std::io::{BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

const MAX_KEEP_ALIVE: usize = 128;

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
        self.addr.as_str()
    }

    /// Bind and serve until [`Server::stop`] is called or the listener fails.
    pub fn serve(&self) -> Result<(), std::io::Error> {
        let listener = TcpListener::bind(&self.addr)?;
        self.running.store(true, Ordering::SeqCst);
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

fn handle_connection(stream: TcpStream, handler: Handler) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_write_timeout(Some(Duration::from_secs(30)));
    let _ = stream.set_nodelay(true);

    let mut reader = BufReader::new(stream);
    let mut scratch = Vec::with_capacity(1024);

    for _ in 0..MAX_KEEP_ALIVE {
        let req = match Request::from_reader_buf(&mut reader, &mut scratch) {
            Ok(None) => break,
            Ok(Some(req)) => req,
            Err(RequestError { status, .. }) => {
                let mut res = super::error_page::html(status);
                res.set_connection(false);
                let _ = write_ignore_disconnect(reader.get_mut(), &res);
                break;
            }
        };

        let keep = req.keep_alive();
        let mut response =
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handler(req))) {
                Ok(res) => res,
                Err(_) => Response::internal_error(),
            };
        response.set_connection(keep);

        if write_ignore_disconnect(reader.get_mut(), &response).is_err() {
            break;
        }
        if !keep {
            break;
        }
    }
}

fn write_ignore_disconnect(stream: &mut TcpStream, response: &Response) -> Result<(), ()> {
    match response.write_to(stream) {
        Ok(()) => Ok(()),
        Err(e) => match e.kind() {
            std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::ConnectionReset => Err(()),
            _ => {
                let _ = writeln!(std::io::stderr(), "ooo: write error: {}", e);
                Err(())
            }
        },
    }
}

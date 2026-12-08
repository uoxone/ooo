//! HTTP/1.1 request parsing, response building, and TCP server.

pub mod error_page;
mod request;
mod response;
mod server;

pub use request::{Error as RequestError, Method, Request};
pub use response::Response;
pub use server::{Handler, Server};

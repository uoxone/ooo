//! Built-in error HTML (`error.html`) + optional `template/errors/{status}.html`.

use super::response::{reason_phrase, Response};
use crate::template::Engine;
use std::collections::HashMap;
use std::sync::OnceLock;

const BUILTIN: &str = include_str!("error.html");

fn builtin_engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| Engine::new("."))
}

fn ctx(status: u16, message: &str) -> HashMap<String, String> {
    let mut ctx = HashMap::new();
    ctx.insert("status".into(), status.to_string());
    ctx.insert("reason".into(), reason_phrase(status).to_string());
    ctx.insert("hint".into(), hint(status).into());
    ctx.insert("message".into(), message.into());
    ctx
}

/// Docs-themed built-in page from `src/http/error.html`.
pub fn default_html(status: u16) -> String {
    builtin_engine()
        .render_string(BUILTIN, &ctx(status, ""))
        .unwrap_or_else(|_| format!("{} {}", status, reason_phrase(status)))
}

fn hint(status: u16) -> &'static str {
    match status {
        400 => "The request could not be understood.",
        403 => "You do not have permission to access this path.",
        404 => "This path is not mapped in urls.yml.",
        405 => "This HTTP method is not allowed here.",
        413 => "The request body is too large.",
        414 => "The request URI is too long.",
        431 => "Request headers are too large.",
        500 => "Something went wrong while handling the request.",
        501 => "This feature is not implemented.",
        _ if status >= 500 => "A server error occurred.",
        _ if status >= 400 => "The request cannot be completed.",
        _ => "Unexpected response.",
    }
}

pub fn html(status: u16) -> Response {
    Response::html(status, default_html(status))
}

/// Prefer `template/errors/{status}.html`; else built-in `error.html`.
pub fn render(engine: &Engine, status: u16, message: &str) -> Response {
    let name = format!("errors/{}.html", status);
    let ctx = ctx(status, message);
    match engine.render(&name, &ctx) {
        Ok(body) => Response::html(status, body),
        Err(_) => html(status),
    }
}

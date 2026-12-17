//! OOO — high-performance full-stack web framework (zero external deps).

pub mod app;
pub mod cli;
pub mod config;
pub mod http;
pub mod i18n;
pub mod router;
pub mod static_files;
pub mod template;
pub mod view;
pub mod yaml;

pub use app::App;
pub use config::Config;
pub use http::{Method, Request, Response, Server};
pub use i18n::{Catalog, I18nConfig};
pub use router::Router;
pub use yaml::{parse as parse_yaml, Value};

//! View system: resolve a view name to a rendered HTML response.

use crate::config::{Config, Error as ConfigError};
use crate::http::error_page;
use crate::http::Response;
use crate::i18n::Catalog;
use crate::template::Engine;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug)]
pub struct ViewRenderer {
    config: Arc<Config>,
    engine: Engine,
}

impl ViewRenderer {
    pub fn new(config: Arc<Config>) -> Result<Self, ConfigError> {
        let catalog = Catalog::load(&config.i18n.dir, &config.i18n.default).map_err(|e| {
            ConfigError {
                message: e.message,
            }
        })?;
        let engine = Engine::new(config.template.dir.clone()).with_catalog(catalog);
        Ok(Self { config, engine })
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    pub fn catalog(&self) -> &Catalog {
        self.engine.catalog()
    }

    pub fn render(
        &self,
        view_name: &str,
        ctx: &HashMap<String, String>,
        locale: &str,
    ) -> Result<Response, Response> {
        let view = self.config.views.get(view_name).ok_or_else(|| {
            error_page::render(
                &self.engine,
                500,
                &format!("Unknown view: {}", view_name),
            )
        })?;

        match self.engine.render_in(&view.template, ctx, locale) {
            Ok(html) => Ok(Response::html(200, html)),
            Err(e) => Err(error_page::render(&self.engine, 500, &e.message)),
        }
    }

    pub fn render_default(&self, view_name: &str) -> Result<Response, Response> {
        self.render(
            view_name,
            &HashMap::new(),
            self.catalog().default_locale(),
        )
    }
}

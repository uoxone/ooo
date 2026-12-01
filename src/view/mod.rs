//! View system: resolve a view name to a rendered HTML response.

use crate::config::Config;
use crate::http::Response;
use crate::template::Engine;
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug)]
pub struct ViewRenderer {
    config: Arc<Config>,
    engine: Engine,
}

impl ViewRenderer {
    pub fn new(config: Arc<Config>) -> Self {
        let engine = Engine::new(config.template.dir.clone());
        Self { config, engine }
    }

    pub fn engine(&self) -> &Engine {
        &self.engine
    }

    pub fn render(
        &self,
        view_name: &str,
        ctx: &HashMap<String, String>,
    ) -> Result<Response, Response> {
        let view = self.config.views.get(view_name).ok_or_else(|| {
            Response::html(
                500,
                format!(
                    "<!DOCTYPE html><html><body><h1>500</h1><p>Unknown view: {}</p></body></html>",
                    view_name
                ),
            )
        })?;

        match self.engine.render(&view.template, ctx) {
            Ok(html) => Ok(Response::html(200, html)),
            Err(e) => Err(Response::html(
                500,
                format!(
                    "<!DOCTYPE html><html><body><h1>500 Internal Server Error</h1>\
                     <p>{}</p></body></html>",
                    crate::template::html_escape(&e.message)
                ),
            )),
        }
    }

    pub fn render_default(&self, view_name: &str) -> Result<Response, Response> {
        self.render(view_name, &HashMap::new())
    }
}

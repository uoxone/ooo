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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{RouteConfig, ServerConfig, StaticConfig, TemplateConfig, ViewConfig};
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn project() -> (PathBuf, Arc<Config>) {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("toko_view_{}", nanos));
        fs::create_dir_all(root.join("template")).unwrap();
        fs::write(
            root.join("template/home.html"),
            "<h1>Welcome {{ title }}</h1>",
        )
        .unwrap();

        let mut views = HashMap::new();
        views.insert(
            "home".into(),
            ViewConfig {
                template: "home.html".into(),
            },
        );

        let cfg = Arc::new(Config {
            root: root.clone(),
            server: ServerConfig {
                host: "127.0.0.1".into(),
                port: 8000,
            },
            static_files: StaticConfig {
                dir: root.join("public"),
                url: "/public/".into(),
            },
            template: TemplateConfig {
                dir: root.join("template"),
            },
            routes: vec![RouteConfig {
                path: "/".into(),
                view: "home".into(),
            }],
            views,
        });
        (root, cfg)
    }

    #[test]
    fn render_view_with_context() {
        let (root, cfg) = project();
        let views = ViewRenderer::new(cfg);
        let mut ctx = HashMap::new();
        ctx.insert("title".into(), "Toko".into());
        let res = views.render("home", &ctx).unwrap();
        assert_eq!(res.status, 200);
        assert_eq!(
            String::from_utf8_lossy(&res.body),
            "<h1>Welcome Toko</h1>"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn unknown_view_500() {
        let (root, cfg) = project();
        let views = ViewRenderer::new(cfg);
        let err = views.render_default("missing").unwrap_err();
        assert_eq!(err.status, 500);
        let _ = fs::remove_dir_all(&root);
    }
}

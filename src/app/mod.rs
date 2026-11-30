//! Application wiring: config + router + views + static files.

use crate::config::Config;
use crate::http::{Method, Request, Response, Server};
use crate::router::Router;
use crate::static_files::StaticServer;
use crate::view::ViewRenderer;
use std::collections::HashMap;
use std::sync::Arc;

pub struct App {
    pub config: Arc<Config>,
    pub router: Arc<Router>,
    pub views: Arc<ViewRenderer>,
    pub static_files: Arc<StaticServer>,
}

impl App {
    pub fn load(root: impl AsRef<std::path::Path>) -> Result<Arc<App>, crate::config::Error> {
        let config = Config::load(root)?;
        let router = Arc::new(Router::from_configs(&config.routes));
        let views = Arc::new(ViewRenderer::new(Arc::clone(&config)));
        let static_files = Arc::new(StaticServer::new(
            config.static_files.dir.clone(),
            config.static_files.url.clone(),
        ));
        Ok(Arc::new(App {
            config,
            router,
            views,
            static_files,
        }))
    }

    pub fn handle(&self, req: Request) -> Response {
        match req.method {
            Method::Get | Method::Head | Method::Post => {}
            _ => {
                return Response::text(405, "Method Not Allowed").header("Allow", "GET, HEAD, POST");
            }
        }

        if self.static_files.matches(&req.path) {
            return match self.static_files.serve(&req.path) {
                Ok(mut res) => {
                    if req.method == Method::Head {
                        clear_body(&mut res);
                    }
                    res
                }
                Err(e) => {
                    if e.status == 404 {
                        Response::not_found()
                    } else if e.status >= 500 {
                        Response::internal_error()
                    } else {
                        Response::text(e.status, e.message)
                    }
                }
            };
        }

        match self.router.resolve(&req.path) {
            Some(view_name) => {
                let ctx = build_context(&req);
                match self.views.render(view_name, &ctx) {
                    Ok(mut res) => {
                        if req.method == Method::Head {
                            clear_body(&mut res);
                        }
                        res
                    }
                    Err(err_res) => err_res,
                }
            }
            None => Response::not_found(),
        }
    }

    pub fn listen_addr(&self) -> String {
        self.config.listen_addr()
    }

    pub fn serve(self: &Arc<Self>) -> Result<(), std::io::Error> {
        let app = Arc::clone(self);
        let handler = Arc::new(move |req: Request| app.handle(req));
        let server = Server::new(self.listen_addr(), handler);
        println!("Toko listening on http://{}", self.listen_addr());
        server.serve()
    }
}

fn clear_body(res: &mut Response) {
    let len = res.body.len();
    res.body.clear();
    res.headers
        .retain(|(k, _)| !k.eq_ignore_ascii_case("Content-Length"));
    res.headers
        .push(("Content-Length".into(), len.to_string()));
}

fn build_context(req: &Request) -> HashMap<String, String> {
    let mut ctx = HashMap::new();
    ctx.insert("path".into(), req.path.clone());
    ctx.insert("method".into(), req.method.to_string());
    ctx.insert("query".into(), req.query.clone());
    ctx
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn demo_project() -> std::path::PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("toko_app_{}", nanos));
        fs::create_dir_all(root.join("template")).unwrap();
        fs::create_dir_all(root.join("public/css")).unwrap();
        fs::write(
            root.join("config.yml"),
            r#"
server:
  host: "127.0.0.1"
  port: 8000
static:
  dir: "public"
  url: "/public/"
template:
  dir: "template"
"#,
        )
        .unwrap();
        fs::write(
            root.join("urls.yml"),
            "routes:\n  - path: \"/\"\n    view: \"home\"\n",
        )
        .unwrap();
        fs::write(root.join("view.yml"), "home:\n  template: \"home.html\"\n").unwrap();
        fs::write(
            root.join("template/home.html"),
            "<!DOCTYPE html><html><body><h1>Welcome to Toko</h1><p>{{ path }}</p></body></html>",
        )
        .unwrap();
        fs::write(root.join("public/css/style.css"), "body{color:red}").unwrap();
        root
    }

    #[test]
    fn app_renders_home_and_static() {
        let root = demo_project();
        let app = App::load(&root).unwrap();

        let home = app.handle(Request {
            method: Method::Get,
            path: "/".into(),
            query: String::new(),
            version: "HTTP/1.1".into(),
            headers: HashMap::new(),
            body: Vec::new(),
        });
        assert_eq!(home.status, 200);
        let body = String::from_utf8_lossy(&home.body);
        assert!(body.contains("Welcome to Toko"));
        assert!(body.contains("<p>/</p>"));

        let css = app.handle(Request {
            method: Method::Get,
            path: "/public/css/style.css".into(),
            query: String::new(),
            version: "HTTP/1.1".into(),
            headers: HashMap::new(),
            body: Vec::new(),
        });
        assert_eq!(css.status, 200);
        assert_eq!(css.body, b"body{color:red}");

        let missing = app.handle(Request {
            method: Method::Get,
            path: "/nope".into(),
            query: String::new(),
            version: "HTTP/1.1".into(),
            headers: HashMap::new(),
            body: Vec::new(),
        });
        assert_eq!(missing.status, 404);

        let _ = fs::remove_dir_all(&root);
    }
}

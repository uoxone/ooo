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

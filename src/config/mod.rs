//! Configuration loading from `config.yml`, `urls.yml`, and `view.yml`.

use crate::yaml::{self, Value};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
}

#[derive(Debug, Clone)]
pub struct StaticConfig {
    pub dir: PathBuf,
    pub url: String,
}

#[derive(Debug, Clone)]
pub struct TemplateConfig {
    pub dir: PathBuf,
}

#[derive(Debug, Clone)]
pub struct RouteConfig {
    pub path: String,
    pub view: String,
}

#[derive(Debug, Clone)]
pub struct ViewConfig {
    pub template: String,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub root: PathBuf,
    pub server: ServerConfig,
    pub static_files: StaticConfig,
    pub template: TemplateConfig,
    pub routes: Vec<RouteConfig>,
    pub views: HashMap<String, ViewConfig>,
}

#[derive(Debug, Clone)]
pub struct Error {
    pub message: String,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "config error: {}", self.message)
    }
}

impl std::error::Error for Error {}

impl From<yaml::Error> for Error {
    fn from(e: yaml::Error) -> Self {
        Error {
            message: e.to_string(),
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error {
            message: e.to_string(),
        }
    }
}

impl Config {
    /// Load and cache configuration from a project root directory.
    pub fn load(root: impl AsRef<Path>) -> Result<Arc<Config>, Error> {
        let root = root.as_ref().to_path_buf();
        let config_yml = read_file(&root.join("config.yml"))?;
        let urls_yml = read_file(&root.join("urls.yml"))?;
        let view_yml = read_file(&root.join("view.yml"))?;

        let config_val = yaml::parse(&config_yml)?;
        let urls_val = yaml::parse(&urls_yml)?;
        let view_val = yaml::parse(&view_yml)?;

        let server = parse_server(&config_val)?;
        let static_files = parse_static(&config_val, &root)?;
        let template = parse_template(&config_val, &root)?;
        let routes = parse_routes(&urls_val)?;
        let views = parse_views(&view_val)?;

        Ok(Arc::new(Config {
            root,
            server,
            static_files,
            template,
            routes,
            views,
        }))
    }

    pub fn listen_addr(&self) -> String {
        format!("{}:{}", self.server.host, self.server.port)
    }
}

fn read_file(path: &Path) -> Result<String, Error> {
    fs::read_to_string(path).map_err(|e| Error {
        message: format!("failed to read {}: {}", path.display(), e),
    })
}

fn require_map<'a>(val: &'a Value, ctx: &str) -> Result<&'a std::collections::BTreeMap<String, Value>, Error> {
    val.as_map().ok_or_else(|| Error {
        message: format!("expected map for {}", ctx),
    })
}

fn parse_server(root: &Value) -> Result<ServerConfig, Error> {
    let server = root.get("server").ok_or_else(|| Error {
        message: "missing `server` in config.yml".into(),
    })?;
    let host = server
        .get_str("host")
        .unwrap_or("127.0.0.1")
        .to_string();
    let port = match server.get("port") {
        Some(Value::Int(n)) if *n > 0 && *n <= u16::MAX as i64 => *n as u16,
        Some(Value::String(s)) => s.parse::<u16>().map_err(|_| Error {
            message: format!("invalid server.port: {}", s),
        })?,
        Some(_) => {
            return Err(Error {
                message: "invalid server.port".into(),
            });
        }
        None => 8000,
    };
    Ok(ServerConfig { host, port })
}

fn parse_static(root: &Value, project_root: &Path) -> Result<StaticConfig, Error> {
    let section = root.get("static").ok_or_else(|| Error {
        message: "missing `static` in config.yml".into(),
    })?;
    let dir_name = section.get_str("dir").unwrap_or("public");
    let mut url = section.get_str("url").unwrap_or("/public/").to_string();
    if !url.starts_with('/') {
        url.insert(0, '/');
    }
    if !url.ends_with('/') {
        url.push('/');
    }
    Ok(StaticConfig {
        dir: project_root.join(dir_name),
        url,
    })
}

fn parse_template(root: &Value, project_root: &Path) -> Result<TemplateConfig, Error> {
    let section = root.get("template").ok_or_else(|| Error {
        message: "missing `template` in config.yml".into(),
    })?;
    let dir_name = section.get_str("dir").unwrap_or("template");
    Ok(TemplateConfig {
        dir: project_root.join(dir_name),
    })
}

fn parse_routes(root: &Value) -> Result<Vec<RouteConfig>, Error> {
    let routes_val = root.get("routes").ok_or_else(|| Error {
        message: "missing `routes` in urls.yml".into(),
    })?;
    let list = routes_val.as_list().ok_or_else(|| Error {
        message: "`routes` must be a list".into(),
    })?;

    let mut routes = Vec::with_capacity(list.len());
    for (i, item) in list.iter().enumerate() {
        let map = require_map(item, &format!("routes[{}]", i))?;
        let path = map
            .get("path")
            .and_then(|v| v.as_str())
            .ok_or_else(|| Error {
                message: format!("routes[{}] missing path", i),
            })?
            .to_string();
        let view = map
            .get("view")
            .and_then(|v| v.as_str())
            .ok_or_else(|| Error {
                message: format!("routes[{}] missing view", i),
            })?
            .to_string();
        if !path.starts_with('/') {
            return Err(Error {
                message: format!("routes[{}] path must start with /", i),
            });
        }
        routes.push(RouteConfig { path, view });
    }
    Ok(routes)
}

fn parse_views(root: &Value) -> Result<HashMap<String, ViewConfig>, Error> {
    let map = require_map(root, "view.yml")?;
    let mut views = HashMap::with_capacity(map.len());
    for (name, val) in map {
        let template = val
            .get_str("template")
            .ok_or_else(|| Error {
                message: format!("view `{}` missing template", name),
            })?
            .to_string();
        views.insert(name.clone(), ViewConfig { template });
    }
    Ok(views)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_project() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("toko_config_test_{}", nanos));
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("config.yml"),
            r#"
server:
  host: "127.0.0.1"
  port: 9000
static:
  dir: "public"
  url: "/public/"
template:
  dir: "template"
"#,
        )
        .unwrap();
        fs::write(
            dir.join("urls.yml"),
            r#"
routes:
  - path: "/"
    view: "home"
"#,
        )
        .unwrap();
        fs::write(
            dir.join("view.yml"),
            r#"
home:
  template: "home.html"
"#,
        )
        .unwrap();
        dir
    }

    #[test]
    fn load_valid_project_config() {
        let dir = temp_project();
        let cfg = Config::load(&dir).unwrap();
        assert_eq!(cfg.server.host, "127.0.0.1");
        assert_eq!(cfg.server.port, 9000);
        assert_eq!(cfg.static_files.url, "/public/");
        assert_eq!(cfg.routes.len(), 1);
        assert_eq!(cfg.routes[0].view, "home");
        assert_eq!(cfg.views["home"].template, "home.html");
        assert_eq!(cfg.listen_addr(), "127.0.0.1:9000");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reject_missing_config() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("toko_config_missing_{}", nanos));
        fs::create_dir_all(&dir).unwrap();
        let err = Config::load(&dir).unwrap_err();
        assert!(err.message.contains("config.yml"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reject_invalid_route_path() {
        let dir = temp_project();
        fs::write(
            dir.join("urls.yml"),
            r#"
routes:
  - path: "home"
    view: "home"
"#,
        )
        .unwrap();
        let err = Config::load(&dir).unwrap_err();
        assert!(err.message.contains("must start with /"));
        let _ = fs::remove_dir_all(&dir);
    }
}

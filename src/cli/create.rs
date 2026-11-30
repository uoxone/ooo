//! `toko create project <name>` — scaffold a new Toko project.

use super::{validate_project_name, Error};
use std::fs;
use std::path::{Path, PathBuf};

const CONFIG_YML: &str = r#"server:
  host: "127.0.0.1"
  port: 8000

static:
  dir: "public"
  url: "/public/"

template:
  dir: "template"
"#;

const URLS_YML: &str = r#"routes:
  - path: "/"
    view: "home"
"#;

const VIEW_YML: &str = r#"home:
  template: "home.html"
"#;

const HOME_HTML: &str = r#"<!DOCTYPE html>
<html>
<head>
    <title>Toko</title>
    <link rel="stylesheet" href="/public/css/style.css">
</head>
<body>
    <h1>Welcome to Toko</h1>
    <p>Edit template/home.html to get started.</p>
</body>
</html>
"#;

const STYLE_CSS: &str = r#"body {
  font-family: system-ui, sans-serif;
  margin: 2rem;
}
"#;

const APP_JS: &str = r#"console.log("Toko ready");
"#;

/// Create a new project directory with the standard Toko layout.
pub fn create_project(name: &str) -> Result<PathBuf, Error> {
    validate_project_name(name)?;
    let root = PathBuf::from(name);
    if root.exists() {
        return Err(Error {
            message: format!("path already exists: {}", root.display()),
        });
    }
    write_scaffold(&root)?;
    Ok(root)
}

/// Write scaffold files into an existing empty-or-new directory (used by tests).
pub fn write_scaffold(root: &Path) -> Result<(), Error> {
    mkdir(root)?;
    mkdir(&root.join("template"))?;
    mkdir(&root.join("public/css"))?;
    mkdir(&root.join("public/js"))?;
    mkdir(&root.join("public/images"))?;

    write(root.join("config.yml"), CONFIG_YML)?;
    write(root.join("urls.yml"), URLS_YML)?;
    write(root.join("view.yml"), VIEW_YML)?;
    write(root.join("template/home.html"), HOME_HTML)?;
    write(root.join("public/css/style.css"), STYLE_CSS)?;
    write(root.join("public/js/app.js"), APP_JS)?;
    Ok(())
}

fn mkdir(path: &Path) -> Result<(), Error> {
    fs::create_dir_all(path).map_err(|e| Error {
        message: format!("cannot create {}: {}", path.display(), e),
    })
}

fn write(path: PathBuf, contents: &str) -> Result<(), Error> {
    fs::write(&path, contents).map_err(|e| Error {
        message: format!("cannot write {}: {}", path.display(), e),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn create_full_scaffold() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let name = format!("toko_scaffold_{}", nanos);
        // Create under temp to avoid polluting workspace
        let base = std::env::temp_dir().join(&name);
        write_scaffold(&base).unwrap();

        assert!(base.join("config.yml").is_file());
        assert!(base.join("urls.yml").is_file());
        assert!(base.join("view.yml").is_file());
        assert!(base.join("template/home.html").is_file());
        assert!(base.join("public/css/style.css").is_file());
        assert!(base.join("public/js/app.js").is_file());
        assert!(base.join("public/images").is_dir());

        let cfg = crate::Config::load(&base).unwrap();
        assert_eq!(cfg.server.port, 8000);
        assert_eq!(cfg.routes[0].view, "home");

        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn refuse_existing_path() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let parent = std::env::temp_dir().join(format!("toko_parent_{}", nanos));
        fs::create_dir_all(&parent).unwrap();
        let name = "already_here";
        fs::create_dir(parent.join(name)).unwrap();

        let prev = std::env::current_dir().unwrap();
        std::env::set_current_dir(&parent).unwrap();
        let err = create_project(name).unwrap_err();
        let _ = std::env::set_current_dir(prev);
        assert!(err.message.contains("already exists"));
        let _ = fs::remove_dir_all(&parent);
    }
}

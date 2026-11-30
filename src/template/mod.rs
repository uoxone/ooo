//! Simple HTML template engine with variable substitution and includes.
//!
//! Syntax:
//! - `{{ name }}` — replace with context value (HTML-escaped)
//! - `{{{ name }}}` — replace unescaped (raw HTML)
//! - `{% include "file.html" %}` — include another template

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone)]
pub struct Error {
    pub message: String,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "template error: {}", self.message)
    }
}

impl std::error::Error for Error {}

#[derive(Debug, Clone)]
enum Part {
    Lit(String),
    Var { name: String, raw: bool },
    Include(String),
}

#[derive(Debug, Clone)]
pub struct Compiled {
    parts: Vec<Part>,
}

impl Compiled {
    pub fn render(&self, ctx: &HashMap<String, String>, engine: &Engine) -> Result<String, Error> {
        let mut out = String::new();
        for part in &self.parts {
            match part {
                Part::Lit(s) => out.push_str(s),
                Part::Var { name, raw } => {
                    let val = ctx.get(name).map(|s| s.as_str()).unwrap_or("");
                    if *raw {
                        out.push_str(val);
                    } else {
                        out.push_str(&html_escape(val));
                    }
                }
                Part::Include(name) => {
                    let nested = engine.render(name, ctx)?;
                    out.push_str(&nested);
                }
            }
        }
        Ok(out)
    }
}

/// Template engine with an on-disk root and in-memory compiled cache.
#[derive(Debug)]
pub struct Engine {
    root: PathBuf,
    cache: RwLock<HashMap<String, Arc<Compiled>>>,
}

impl Engine {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            cache: RwLock::new(HashMap::new()),
        }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn clear_cache(&self) {
        if let Ok(mut c) = self.cache.write() {
            c.clear();
        }
    }

    pub fn compile(source: &str) -> Result<Compiled, Error> {
        compile_source(source)
    }

    pub fn get(&self, name: &str) -> Result<Arc<Compiled>, Error> {
        if let Ok(cache) = self.cache.read() {
            if let Some(c) = cache.get(name) {
                return Ok(Arc::clone(c));
            }
        }
        let path = safe_template_path(&self.root, name)?;
        let source = fs::read_to_string(&path).map_err(|e| Error {
            message: format!("cannot read {}: {}", path.display(), e),
        })?;
        let compiled = Arc::new(compile_source(&source)?);
        if let Ok(mut cache) = self.cache.write() {
            cache.insert(name.to_string(), Arc::clone(&compiled));
        }
        Ok(compiled)
    }

    pub fn render(&self, name: &str, ctx: &HashMap<String, String>) -> Result<String, Error> {
        let compiled = self.get(name)?;
        compiled.render(ctx, self)
    }

    pub fn render_string(
        &self,
        source: &str,
        ctx: &HashMap<String, String>,
    ) -> Result<String, Error> {
        let compiled = compile_source(source)?;
        compiled.render(ctx, self)
    }
}

fn safe_template_path(root: &Path, name: &str) -> Result<PathBuf, Error> {
    if name.is_empty() || name.contains('\0') {
        return Err(Error {
            message: "invalid template name".into(),
        });
    }
    // Disallow absolute paths and parent traversal in the logical name
    let path = Path::new(name);
    if path.is_absolute() {
        return Err(Error {
            message: "absolute template paths are not allowed".into(),
        });
    }
    for comp in path.components() {
        match comp {
            std::path::Component::Normal(_) => {}
            std::path::Component::CurDir => {}
            _ => {
                return Err(Error {
                    message: format!("illegal template path: {}", name),
                });
            }
        }
    }

    let root = root.canonicalize().map_err(|e| Error {
        message: format!("template root {}: {}", root.display(), e),
    })?;
    let full = root.join(name);
    let canon = full.canonicalize().map_err(|e| Error {
        message: format!("template not found {}: {}", name, e),
    })?;
    if !canon.starts_with(&root) {
        return Err(Error {
            message: "path traversal denied".into(),
        });
    }
    Ok(canon)
}

fn compile_source(source: &str) -> Result<Compiled, Error> {
    let mut parts = Vec::new();
    let bytes = source.as_bytes();
    let mut i = 0;
    let mut lit = String::new();

    while i < bytes.len() {
        if bytes[i] == b'{' && i + 1 < bytes.len() {
            if bytes[i + 1] == b'{' {
                // Variable: {{ name }} or {{{ name }}}
                if !lit.is_empty() {
                    parts.push(Part::Lit(std::mem::take(&mut lit)));
                }
                let raw = i + 2 < bytes.len() && bytes[i + 2] == b'{';
                let start = if raw { i + 3 } else { i + 2 };
                let close = if raw { "}}}" } else { "}}" };
                if let Some(rel) = find_subslice(&bytes[start..], close.as_bytes()) {
                    let name = std::str::from_utf8(&bytes[start..start + rel])
                        .map_err(|_| Error {
                            message: "invalid UTF-8 in template variable".into(),
                        })?
                        .trim()
                        .to_string();
                    if name.is_empty() {
                        return Err(Error {
                            message: "empty template variable".into(),
                        });
                    }
                    parts.push(Part::Var { name, raw });
                    i = start + rel + close.len();
                    continue;
                }
                return Err(Error {
                    message: "unclosed template variable".into(),
                });
            }
            if bytes[i + 1] == b'%' {
                if !lit.is_empty() {
                    parts.push(Part::Lit(std::mem::take(&mut lit)));
                }
                let start = i + 2;
                if let Some(rel) = find_subslice(&bytes[start..], b"%}") {
                    let tag = std::str::from_utf8(&bytes[start..start + rel])
                        .map_err(|_| Error {
                            message: "invalid UTF-8 in template tag".into(),
                        })?
                        .trim();
                    parts.push(parse_tag(tag)?);
                    i = start + rel + 2;
                    continue;
                }
                return Err(Error {
                    message: "unclosed template tag".into(),
                });
            }
        }
        lit.push(bytes[i] as char);
        i += 1;
    }

    if !lit.is_empty() {
        parts.push(Part::Lit(lit));
    }
    Ok(Compiled { parts })
}

fn parse_tag(tag: &str) -> Result<Part, Error> {
    let mut parts = tag.split_whitespace();
    let cmd = parts.next().unwrap_or("");
    match cmd {
        "include" => {
            let arg = parts.next().ok_or_else(|| Error {
                message: "include requires a file name".into(),
            })?;
            if parts.next().is_some() {
                return Err(Error {
                    message: "include takes exactly one argument".into(),
                });
            }
            let name = strip_quotes(arg).ok_or_else(|| Error {
                message: "include path must be a quoted string".into(),
            })?;
            Ok(Part::Include(name.to_string()))
        }
        other => Err(Error {
            message: format!("unknown template tag: {}", other),
        }),
    }
}

fn strip_quotes(s: &str) -> Option<&str> {
    if s.len() >= 2
        && ((s.starts_with('"') && s.ends_with('"')) || (s.starts_with('\'') && s.ends_with('\'')))
    {
        Some(&s[1..s.len() - 1])
    } else {
        None
    }
}

fn find_subslice(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

pub fn html_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn render_variables_escaped() {
        let engine = Engine::new(".");
        let mut ctx = HashMap::new();
        ctx.insert("name".into(), "<b>Toko</b>".into());
        let out = engine
            .render_string("<h1>Hello {{ name }}</h1>", &ctx)
            .unwrap();
        assert_eq!(out, "<h1>Hello &lt;b&gt;Toko&lt;/b&gt;</h1>");
    }

    #[test]
    fn render_raw_variable() {
        let engine = Engine::new(".");
        let mut ctx = HashMap::new();
        ctx.insert("html".into(), "<b>ok</b>".into());
        let out = engine.render_string("{{{ html }}}", &ctx).unwrap();
        assert_eq!(out, "<b>ok</b>");
    }

    #[test]
    fn missing_variable_is_empty() {
        let engine = Engine::new(".");
        let out = engine
            .render_string("x={{ missing }}y", &HashMap::new())
            .unwrap();
        assert_eq!(out, "x=y");
    }

    #[test]
    fn include_and_cache() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("toko_tpl_{}", nanos));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("base.html"), "A {% include \"part.html\" %} B").unwrap();
        fs::write(dir.join("part.html"), "PART {{ name }}").unwrap();

        let engine = Engine::new(&dir);
        let mut ctx = HashMap::new();
        ctx.insert("name".into(), "X".into());
        let out = engine.render("base.html", &ctx).unwrap();
        assert_eq!(out, "A PART X B");

        // Second render hits cache
        let out2 = engine.render("base.html", &ctx).unwrap();
        assert_eq!(out2, "A PART X B");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reject_path_traversal() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("toko_tpl_trav_{}", nanos));
        fs::create_dir_all(&dir).unwrap();
        let engine = Engine::new(&dir);
        let err = engine.render("../secret.html", &HashMap::new()).unwrap_err();
        assert!(err.message.contains("illegal") || err.message.contains("traversal"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn unclosed_variable_errors() {
        let err = Engine::compile("hello {{ name").unwrap_err();
        assert!(err.message.contains("unclosed"));
    }
}

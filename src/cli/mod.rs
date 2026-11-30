//! Toko command-line interface.

mod build;
mod create;

pub use build::build_project;
pub use create::create_project;

use crate::App;
use std::env;
use std::path::{Path, PathBuf};
use std::process;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Create { name: String },
    Run { root: PathBuf },
    Build { root: PathBuf },
    Version,
    Help,
}

#[derive(Debug)]
pub struct Error {
    pub message: String,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for Error {}

impl From<String> for Error {
    fn from(message: String) -> Self {
        Error { message }
    }
}

impl From<&str> for Error {
    fn from(message: &str) -> Self {
        Error {
            message: message.to_string(),
        }
    }
}

/// Parse CLI arguments.
///
/// Production binaries produced by `toko build` are typically invoked as
/// `./my_project` with no arguments; that maps to `run` in the current directory.
pub fn parse_args<I, S>(program: &str, args: I) -> Result<Command, Error>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let args: Vec<String> = args.into_iter().map(|s| s.as_ref().to_string()).collect();
    let basename = program_basename(program);

    if args.is_empty() {
        // `./my_project` or bare `toko` → run current directory
        return Ok(Command::Run {
            root: PathBuf::from("."),
        });
    }

    match args[0].as_str() {
        "create" => parse_create(&args[1..]),
        "run" => Ok(Command::Run {
            root: PathBuf::from(args.get(1).map(|s| s.as_str()).unwrap_or(".")),
        }),
        "build" => Ok(Command::Build {
            root: PathBuf::from(args.get(1).map(|s| s.as_str()).unwrap_or(".")),
        }),
        "version" | "--version" | "-V" => Ok(Command::Version),
        "help" | "--help" | "-h" => Ok(Command::Help),
        other => {
            // Allow `toko ./path` as run shorthand when not a known command
            if other.starts_with('.') || other.starts_with('/') || Path::new(other).exists() {
                Ok(Command::Run {
                    root: PathBuf::from(other),
                })
            } else if basename != "toko" {
                Err(format!("unknown argument `{}` (try `{} --help`)", other, basename).into())
            } else {
                Err(format!("unknown command `{}`", other).into())
            }
        }
    }
}

fn parse_create(args: &[String]) -> Result<Command, Error> {
    if args.len() < 2 || args[0] != "project" {
        return Err(
            "usage: toko create project <name>\nexample: toko create project my_project".into(),
        );
    }
    let name = &args[1];
    validate_project_name(name)?;
    Ok(Command::Create {
        name: name.clone(),
    })
}

pub fn validate_project_name(name: &str) -> Result<(), Error> {
    if name.is_empty() {
        return Err("project name must not be empty".into());
    }
    if name == "." || name == ".." {
        return Err("invalid project name".into());
    }
    if name.contains('/') || name.contains('\\') || name.contains('\0') {
        return Err("project name must not contain path separators".into());
    }
    let first = name.chars().next().unwrap();
    if !(first.is_ascii_alphanumeric() || first == '_') {
        return Err("project name must start with a letter, digit, or underscore".into());
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(
            "project name may only contain letters, digits, `_`, and `-`".into(),
        );
    }
    Ok(())
}

fn program_basename(program: &str) -> String {
    Path::new(program)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(program)
        .to_string()
}

pub fn print_help() {
    println!(
        "Toko — high-performance full-stack web framework\n\n\
         Usage:\n\
           toko create project <name>  Create a new project\n\
           toko run [project_dir]      Start the development server\n\
           toko build [project_dir]    Build a standalone deployable package\n\
           toko version                Print version\n\
           toko help                   Show this help\n\n\
         Production package layout (after build):\n\
           build/<name>/\n\
             <name>          executable (run with ./<name>)\n\
             config.yml\n\
             urls.yml\n\
             view.yml\n\
             template/\n\
             public/\n"
    );
}

pub fn run() {
    let mut argv = env::args();
    let program = argv.next().unwrap_or_else(|| "toko".to_string());
    let rest: Vec<String> = argv.collect();

    let command = match parse_args(&program, &rest) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("toko: {}", e);
            print_help();
            process::exit(1);
        }
    };

    if let Err(e) = execute(command) {
        eprintln!("toko: {}", e);
        process::exit(1);
    }
}

fn execute(command: Command) -> Result<(), Box<dyn std::error::Error>> {
    match command {
        Command::Help => print_help(),
        Command::Version => println!("toko {}", env!("CARGO_PKG_VERSION")),
        Command::Create { name } => {
            let path = create_project(&name)?;
            println!("Created project at {}", path.display());
            println!("  cd {}", name);
            println!("  toko run");
        }
        Command::Run { root } => {
            let app = App::load(&root)?;
            app.serve()?;
        }
        Command::Build { root } => {
            let out = build_project(&root)?;
            println!("Built package at {}", out.display());
            let exe_name = out
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("app");
            println!("  cd {}", out.display());
            println!("  ./{}", exe_name);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_create_project() {
        let cmd = parse_args("toko", ["create", "project", "my_app"]).unwrap();
        assert_eq!(
            cmd,
            Command::Create {
                name: "my_app".into()
            }
        );
    }

    #[test]
    fn parse_run_default() {
        assert_eq!(
            parse_args("toko", ["run"]).unwrap(),
            Command::Run {
                root: PathBuf::from(".")
            }
        );
    }

    #[test]
    fn bare_invocation_runs_cwd() {
        assert_eq!(
            parse_args("./my_project", Vec::<&str>::new()).unwrap(),
            Command::Run {
                root: PathBuf::from(".")
            }
        );
    }

    #[test]
    fn parse_build() {
        assert_eq!(
            parse_args("toko", ["build", "examples/demo"]).unwrap(),
            Command::Build {
                root: PathBuf::from("examples/demo")
            }
        );
    }

    #[test]
    fn reject_bad_create() {
        assert!(parse_args("toko", ["create"]).is_err());
        assert!(parse_args("toko", ["create", "project"]).is_err());
        assert!(validate_project_name("../x").is_err());
        assert!(validate_project_name("has space").is_err());
    }
}

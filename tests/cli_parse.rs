//! CLI argument parsing tests.

use std::path::PathBuf;
use toko::cli::{parse_args, validate_project_name, Command};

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

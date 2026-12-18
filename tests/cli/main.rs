//! The binary, run as its callers run it.

use std::env;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

/// The name the binary's version line and diagnostics open with.
const PROGRAM: &str = "verdigram";

fn run(args: &[&str]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_verdigram"));
    command.args(args).env_clear();
    // A coverage run's instrumented binary writes its counts where this names.
    if let Some(profile) = env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    command.output().expect("the binary runs")
}

/// Returns the help block under Usage in the reference.
fn reference_help() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/cli.md");
    let text = fs::read_to_string(path).expect("the reference reads");
    let usage = text
        .find("\n## Usage\n")
        .expect("the reference has a Usage section");
    let fence = usage
        + text[usage..]
            .find("```text\n")
            .expect("Usage holds a text block");
    let start = fence + "```text\n".len();
    let end = start + text[start..].find("```").expect("the text block closes");
    text[start..end].to_owned()
}

#[test]
fn help_prints_what_the_reference_shows() {
    let out = run(&["--help"]);
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stdout), reference_help());
    assert!(out.stderr.is_empty());
}

#[test]
fn version_names_the_package_version() {
    let out = run(&["--version"]);
    assert!(out.status.success());
    let expected = format!("{PROGRAM} {}\n", env!("CARGO_PKG_VERSION"));
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected);
    assert!(out.stderr.is_empty());
}

#[test]
fn an_option_it_does_not_take_is_a_usage_error() {
    let out = run(&["--no-such-option"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--no-such-option"));
}

#[test]
fn a_usage_error_escapes_control_characters() {
    let out = run(&["--x\nverdigram: error: forged\u{1b}[2J"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    let line = out
        .stderr
        .strip_suffix(b"\n")
        .expect("the diagnostic ends its line");
    assert!(!line.iter().any(u8::is_ascii_control));
}

#[test]
fn a_run_without_arguments_succeeds() {
    let out = run(&[]);
    assert!(out.status.success());
    assert!(out.stdout.is_empty() && out.stderr.is_empty());
}

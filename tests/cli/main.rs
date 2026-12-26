//! The binary, run as its callers run it.

#[path = "../support/mod.rs"]
mod support;

use std::env;
use std::ffi::OsStr;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::thread;

use verdigram::PIN;

use crate::support::corpus;
use crate::support::errors::report;

const PROGRAM: &str = "verdigram";

fn command(args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_verdigram"));
    command
        .args(args)
        .env_clear()
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // A coverage run's instrumented binary writes its counts where this names.
    if let Some(profile) = env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    command
}

fn run(args: &[&str]) -> Output {
    command(args).output().expect("the binary runs")
}

fn run_with_input(command: &mut Command, input: &[u8]) -> Output {
    let mut child = command
        .stdin(Stdio::piped())
        .spawn()
        .expect("the binary starts");
    let mut stdin = child.stdin.take().expect("the binary's standard input");
    let input = input.to_vec();
    // The binary reads a field only to one byte past the server's cap, so it
    // may exit before the rest is written.
    let writer = thread::spawn(move || match stdin.write_all(&input) {
        Err(err) if err.kind() != ErrorKind::BrokenPipe => Err(err),
        _ => Ok(()),
    });
    let out = child.wait_with_output().expect("the binary runs");
    writer
        .join()
        .expect("the writer finishes")
        .expect("the input is written");
    out
}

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

#[cfg(unix)]
fn argument(bytes: &[u8]) -> Option<&OsStr> {
    use std::os::unix::ffi::OsStrExt;

    Some(OsStr::from_bytes(bytes))
}

// Windows holds an argument as UTF-16.
#[cfg(not(unix))]
fn argument(bytes: &[u8]) -> Option<&OsStr> {
    std::str::from_utf8(bytes).ok().map(OsStr::new)
}

fn first_difference(given: &[u8], expected: &[u8]) -> Option<usize> {
    let shorter = given.len().min(expected.len());
    given
        .iter()
        .zip(expected)
        .position(|(given, expected)| given != expected)
        .or((given.len() != expected.len()).then_some(shorter))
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
fn pin_writes_the_pins_of_the_server_as_one_json_line() {
    let out = run(&["--pin"]);
    assert!(out.status.success());
    let expected = format!(
        "{{\"bot_api_version\":\"{}\",\"bot_api_commit\":\"{}\",\
         \"tdlib_version\":\"{}\",\"tdlib_commit\":\"{}\"}}\n",
        PIN.bot_api_version, PIN.bot_api_commit, PIN.tdlib_version, PIN.tdlib_commit
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected);
    assert!(out.stderr.is_empty());
}

#[test]
fn a_check_writes_the_line_the_reference_recorded_for_each_case_of_the_corpus() {
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));
    let cases: Vec<_> = corpus::read(package)
        .unwrap_or_else(|err| panic!("{}", report(&err)))
        .into_iter()
        .filter(|case| argument(&case.parse_mode).is_some())
        .collect();
    assert!(!cases.is_empty(), "the corpus holds no case");
    let folder = tempfile::tempdir().expect("a temporary folder");
    let entities = folder.path().join("entities.json");

    let mut differing = Vec::new();
    for case in &cases {
        let mut check = command(&["--method", &case.method]);
        if let Some(parse_mode) = argument(&case.parse_mode).filter(|mode| !mode.is_empty()) {
            check.arg("--parse-mode").arg(parse_mode);
        }
        // A file passes the entities' bytes as they are on every system.
        if !case.entities.is_empty() {
            fs::write(&entities, &case.entities).expect("the entities' file");
            check.arg("--entities-file").arg(&entities);
        }
        let out = run_with_input(&mut check, &case.field);

        // The line escapes each quote inside a string, so the key appears
        // once, after the verdict the reference writes.
        let line = String::from_utf8_lossy(&out.stdout);
        let Some((verdict, marks)) = line.split_once(",\"marks\":") else {
            differing.push(format!("{}: the line holds no marks", case.name));
            continue;
        };
        let verdict = format!("{verdict}}}\n");
        // A failure names the place where the lines part rather than printing
        // two lines of up to 32 KiB.
        if let Some(at) = first_difference(verdict.as_bytes(), &case.verdict) {
            differing.push(format!("{}: the line differs from byte {at}", case.name));
        }
        if !(marks.starts_with('[') && marks.ends_with("]}\n")) {
            differing.push(format!("{}: the line's marks end it badly", case.name));
        }
        let code = if verdict.starts_with("{\"ok\":true,") {
            0
        } else {
            65
        };
        if out.status.code() != Some(code) || !out.stderr.is_empty() {
            differing.push(format!(
                "{}: exits {:?} with {} bytes of diagnostics",
                case.name,
                out.status.code(),
                out.stderr.len()
            ));
        }
    }
    assert!(
        differing.is_empty(),
        "{} of {} cases differ:\n{}",
        differing.len(),
        cases.len(),
        differing.join("\n")
    );
}

#[test]
fn a_text_past_4096_utf16_code_units_is_marked_in_its_line() {
    let text = format!("{}a", "\u{1f600}".repeat(2048));

    let out = run_with_input(&mut command(&["--method", "sendMessage"]), text.as_bytes());

    assert!(out.status.success());
    let line = String::from_utf8_lossy(&out.stdout);
    assert!(
        line.ends_with(
            ",\"marks\":[{\"kind\":\"field_length\",\"depends_on\":\"backend\",\
             \"entities\":null}]}\n"
        ),
        "{}",
        &line[line.len().saturating_sub(120)..]
    );
    assert!(out.stderr.is_empty());
}

#[test]
fn each_form_of_a_checks_arguments_reads_the_same_field() {
    let field = b"  Hello  ";
    let folder = tempfile::tempdir().expect("a temporary folder");
    fs::write(folder.path().join("field.txt"), field).expect("a field's file");
    fs::write(folder.path().join("-field"), field).expect("a field's file");

    for (case, args, input) in [
        (
            "the standard input",
            &["--method", "sendMessage"][..],
            &field[..],
        ),
        ("a dash", &["--method", "sendMessage", "-"], field),
        ("a path", &["--method", "sendMessage", "field.txt"], b""),
        (
            "a path before the method",
            &["field.txt", "--method", "sendMessage"],
            b"",
        ),
        (
            "a path after the options' end",
            &["--method", "sendMessage", "--", "-field"],
            b"",
        ),
        (
            "a method's name in another case, after an equals sign",
            &["--method=SENDMESSAGE"],
            field,
        ),
    ] {
        let out = run_with_input(command(args).current_dir(folder.path()), input);

        assert_eq!(out.status.code(), Some(0), "{case}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "{\"ok\":true,\"text\":\"Hello\",\"entities\":[],\"marks\":[]}\n",
            "{case}"
        );
        assert!(out.stderr.is_empty(), "{case}");
    }
}

#[test]
fn each_form_of_a_checks_entities_reads_the_same_entities() {
    let field = b"Hello, world";
    let entities = r#"[{"type":"bold","offset":0,"length":5}]"#;
    let folder = tempfile::tempdir().expect("a temporary folder");
    fs::write(folder.path().join("field.txt"), field).expect("a field's file");
    fs::write(folder.path().join("entities.json"), entities).expect("an entities' file");

    for (case, args, input) in [
        (
            "the argument",
            &["--method", "sendMessage", "--entities", entities][..],
            &field[..],
        ),
        (
            "a file",
            &[
                "--method",
                "sendMessage",
                "--entities-file",
                "entities.json",
            ],
            field,
        ),
        (
            "a file before the method",
            &[
                "--entities-file",
                "entities.json",
                "--method",
                "sendMessage",
            ],
            field,
        ),
        (
            "the standard input, the field from its path",
            &[
                "--method",
                "sendMessage",
                "--entities-file",
                "-",
                "field.txt",
            ],
            entities.as_bytes(),
        ),
    ] {
        let out = run_with_input(command(args).current_dir(folder.path()), input);

        assert_eq!(out.status.code(), Some(0), "{case}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            "{\"ok\":true,\"text\":\"Hello, world\",\
             \"entities\":[{\"offset\":0,\"length\":5,\"type\":\"bold\"}],\"marks\":[]}\n",
            "{case}"
        );
        assert!(out.stderr.is_empty(), "{case}");
    }
}

#[test]
fn each_short_form_does_what_its_long_form_does() {
    let entities = r#"[{"type":"bold","offset":0,"length":5}]"#;
    let folder = tempfile::tempdir().expect("a temporary folder");
    fs::write(folder.path().join("field.txt"), "<b>Hello</b>, world").expect("a field's file");
    fs::write(folder.path().join("entities.json"), entities).expect("an entities' file");

    for (case, long, short) in [
        ("help", &["--help"][..], &["-h"][..]),
        ("the version", &["--version"], &["-V"]),
        ("the pin", &["--pin"], &["-P"]),
        (
            "a check in a parse mode",
            &[
                "--method",
                "sendMessage",
                "--parse-mode",
                "HTML",
                "field.txt",
            ],
            &["-m", "sendMessage", "-p", "HTML", "field.txt"],
        ),
        (
            "a check with entities",
            &[
                "--method",
                "sendMessage",
                "--entities",
                entities,
                "field.txt",
            ],
            &["-m", "sendMessage", "-e", entities, "field.txt"],
        ),
        (
            "a check with an entities' file",
            &[
                "--method",
                "sendMessage",
                "--entities-file",
                "entities.json",
                "field.txt",
            ],
            &["-m", "sendMessage", "-F", "entities.json", "field.txt"],
        ),
    ] {
        let expected = command(long)
            .current_dir(folder.path())
            .output()
            .expect("the binary runs");
        let out = command(short)
            .current_dir(folder.path())
            .output()
            .expect("the binary runs");

        assert_eq!(expected.status.code(), Some(0), "{case}");
        assert_eq!(out.status.code(), Some(0), "{case}");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&expected.stdout),
            "{case}"
        );
        assert_eq!(
            String::from_utf8_lossy(&out.stderr),
            String::from_utf8_lossy(&expected.stderr),
            "{case}"
        );
    }
}

#[cfg(unix)]
#[test]
fn entities_that_are_not_utf8_reach_the_check_as_their_bytes() {
    use std::os::unix::ffi::OsStrExt;

    let entities = b"[{\"type\":\"text_link\",\"offset\":0,\"length\":5,\
                     \"url\":\"https://a.example/\xff\"}]";

    let out = run_with_input(
        command(&["--method", "sendMessage", "--entities"]).arg(OsStr::from_bytes(entities)),
        b"click",
    );

    assert_eq!(out.status.code(), Some(65));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "{\"ok\":false,\"error_code\":400,\
         \"description\":\"Bad Request: messageEntityTextUrl.url must be encoded in UTF-8\",\
         \"marks\":[]}\n"
    );
    assert!(out.stderr.is_empty());
}

#[test]
fn entities_of_1_mib_get_a_verdict() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let entities = folder.path().join("entities.json");
    fs::write(&entities, format!("[{}]", " ".repeat((1 << 20) - 2))).expect("an entities' file");

    let out = run_with_input(
        command(&["--method", "sendMessage", "--entities-file"]).arg(&entities),
        b"Hello",
    );

    assert_eq!(out.status.code(), Some(0));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "{\"ok\":true,\"text\":\"Hello\",\"entities\":[],\"marks\":[]}\n"
    );
    assert!(out.stderr.is_empty());
}

#[test]
fn entities_past_1_mib_exit_1_naming_the_cap() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let one_byte_past = folder.path().join("entities.json");
    fs::write(&one_byte_past, format!("[{}]", " ".repeat((1 << 20) - 1)))
        .expect("an entities' file");
    let mut cases = vec![("one byte past the cap", one_byte_past.as_path())];
    // An endless file shows that the read stops past the cap.
    if cfg!(unix) {
        cases.push(("an endless file", Path::new("/dev/zero")));
    }

    for (case, entities) in cases {
        let out = run_with_input(
            command(&["--method", "sendMessage", "--entities-file"]).arg(entities),
            b"Hello",
        );

        assert_eq!(out.status.code(), Some(1), "{case}");
        assert!(out.stdout.is_empty(), "{case}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.starts_with(&format!("{PROGRAM}: error: ")),
            "{case}: {err:?}"
        );
        assert!(err.contains("1048576"), "{case}: {err:?}");
        assert_eq!(err.lines().count(), 1, "{case}: {err:?}");
    }
}

#[test]
fn an_option_it_does_not_take_is_a_usage_error() {
    let out = run(&["--no-such-option"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--no-such-option"));
}

#[test]
fn an_argument_it_does_not_take_is_a_usage_error_wherever_it_stands() {
    for (case, args, named) in [
        (
            "an option after --version",
            &["--version", "--bogus"][..],
            "--bogus",
        ),
        (
            "an option before --version",
            &["--bogus", "--version"],
            "--bogus",
        ),
        (
            "--help beside a check",
            &["--help", "--method", "sendMessage"],
            "--help",
        ),
        ("--pin beside a path", &["--pin", "field.txt"], "--pin"),
        ("a method without its name", &["--method"], "--method"),
        (
            "a method twice",
            &["--method", "sendMessage", "--method", "sendMessage"],
            "--method",
        ),
        ("a method no check covers", &["--method", "getMe"], "getMe"),
        (
            "entities beside an entities file",
            &[
                "--method",
                "sendMessage",
                "--entities",
                "[]",
                "--entities-file",
                "entities.json",
            ],
            "--entities-file",
        ),
        (
            "entities that are a dash",
            &["--method", "sendMessage", "--entities", "-", "field.txt"],
            "--entities-file -",
        ),
        (
            "the field and the entities from the standard input",
            &["--method", "sendMessage", "--entities-file", "-"],
            "--entities-file -",
        ),
        (
            "the field and the entities from a dash",
            &["--method", "sendMessage", "--entities-file", "-", "-"],
            "--entities-file -",
        ),
        (
            "a second path",
            &["--method", "sendMessage", "a", "b"],
            "'b'",
        ),
        ("a short option", &["-x"], "-x"),
        (
            "an option's name cut short",
            &["--meth", "sendMessage"],
            "--meth",
        ),
    ] {
        let out = run(args);

        assert_eq!(out.status.code(), Some(2), "{case}");
        assert!(out.stdout.is_empty(), "{case}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains(named), "{case}: {err}");
    }
}

#[test]
fn a_usage_error_escapes_each_argument_it_quotes() {
    let hostile = "x\nverdigram: error: forged\u{1b}[2J\u{2028}\u{202e}";
    for (case, args) in [
        ("an option", vec![format!("--{hostile}")]),
        (
            "a second path",
            vec![
                "--method".to_owned(),
                "sendMessage".to_owned(),
                "a".to_owned(),
                hostile.to_owned(),
            ],
        ),
        (
            "a method's name",
            vec!["--method".to_owned(), hostile.to_owned()],
        ),
        (
            "a method's name after an equals sign",
            vec![format!("--method={hostile}")],
        ),
    ] {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();

        let out = run(&args);

        assert_eq!(out.status.code(), Some(2), "{case}");
        assert!(out.stdout.is_empty(), "{case}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !err.contains(['\u{1b}', '\u{2028}', '\u{202e}']),
            "{case}: {err:?}"
        );
        assert!(
            !err.lines()
                .any(|line| line.starts_with("verdigram: error: forged")),
            "{case}: {err:?}"
        );
    }
}

#[test]
fn a_usage_error_quotes_at_most_32_characters_of_an_argument() {
    let long = "x".repeat(60);
    for (case, args) in [
        ("an option", vec![format!("--{long}")]),
        ("a method's name", vec!["--method".to_owned(), long.clone()]),
        (
            "a second path",
            vec![
                "--method".to_owned(),
                "sendMessage".to_owned(),
                "a".to_owned(),
                long.clone(),
            ],
        ),
    ] {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();

        let out = run(&args);

        assert_eq!(out.status.code(), Some(2), "{case}");
        assert!(out.stdout.is_empty(), "{case}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(err.contains(&"x".repeat(30)), "{case}: {err:?}");
        assert!(!err.contains(&"x".repeat(33)), "{case}: {err:?}");
    }
}

#[cfg(unix)]
#[test]
fn a_methods_name_that_is_not_utf8_is_a_usage_error() {
    use std::os::unix::ffi::OsStrExt;

    let out = command(&["--method"])
        .arg(OsStr::from_bytes(b"send\xffMessage"))
        .output()
        .expect("the binary runs");

    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(!out.stderr.is_empty());
}

#[test]
fn a_run_without_arguments_is_a_usage_error_naming_the_method() {
    let out = run(&[]);
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("--method"));
}

#[test]
fn a_missing_input_file_exits_66_naming_it_escaped() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let path = folder.path().join("it's a \\ missing\u{1b}[2J file");
    let shown = path.to_string_lossy().replace('\u{1b}', "\\u{1b}");

    for (case, flag) in [
        ("the field's file", None),
        ("the entities' file", Some("--entities-file")),
    ] {
        let out = command(&["--method", "sendMessage"])
            .args(flag)
            .arg(&path)
            .output()
            .expect("the binary runs");

        assert_eq!(out.status.code(), Some(66), "{case}");
        assert!(out.stdout.is_empty(), "{case}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.starts_with(&format!("{PROGRAM}: error: ")),
            "{case}: {err:?}"
        );
        assert!(err.contains(&format!("'{shown}'")), "{case}: {err:?}");
        assert_eq!(err.lines().count(), 1, "{case}: {err:?}");
    }
}

#[cfg(unix)]
#[test]
fn an_input_that_cannot_be_read_exits_74() {
    // A folder opens on Unix, but reading it fails.
    let folder = tempfile::tempdir().expect("a temporary folder");
    let mut from_path = command(&["--method", "sendMessage"]);
    from_path.arg(folder.path());
    let mut from_stdin = command(&["--method", "sendMessage"]);
    from_stdin.stdin(fs::File::open(folder.path()).expect("the folder opens"));
    let mut entities_from_path = command(&["--method", "sendMessage", "--entities-file"]);
    entities_from_path.arg(folder.path());
    let path = format!("'{}'", folder.path().display());

    for (case, command, named) in [
        ("a path", &mut from_path, path.as_str()),
        ("the standard input", &mut from_stdin, ""),
        ("an entities file", &mut entities_from_path, path.as_str()),
    ] {
        let out = command.output().expect("the binary runs");

        assert_eq!(out.status.code(), Some(74), "{case}");
        assert!(out.stdout.is_empty(), "{case}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.starts_with(&format!("{PROGRAM}: error: ")),
            "{case}: {err:?}"
        );
        assert!(err.contains(named), "{case}: {err:?}");
        assert_eq!(err.lines().count(), 1, "{case}: {err:?}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_failed_write_exits_74_with_one_line() {
    for (case, args, input) in [
        (
            "a check's line",
            &["--method", "sendMessage"][..],
            &b"Hello"[..],
        ),
        ("the pin's line", &["--pin"], b""),
        ("the version", &["--version"], b""),
    ] {
        let full = fs::OpenOptions::new()
            .write(true)
            .open("/dev/full")
            .expect("the full device");

        let out = run_with_input(command(args).stdout(full), input);

        assert_eq!(out.status.code(), Some(74), "{case}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.starts_with(&format!("{PROGRAM}: error: ")),
            "{case}: {err:?}"
        );
        assert_eq!(err.lines().count(), 1, "{case}: {err:?}");
    }
}

#[cfg(unix)]
#[test]
fn an_endless_input_is_refused_as_too_long() {
    let zero = fs::File::open("/dev/zero").expect("the zero device");

    let out = command(&["--method", "sendMessage"])
        .stdin(zero)
        .output()
        .expect("the binary runs");

    assert_eq!(out.status.code(), Some(65));
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "{\"ok\":false,\"error_code\":400,\
         \"description\":\"Bad Request: text is too long\",\"marks\":[]}\n"
    );
    assert!(out.stderr.is_empty());
}

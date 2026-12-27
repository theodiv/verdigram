use std::env;
use std::error;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io;
use std::io::{BufRead as _, BufReader, Read as _, Write as _};
use std::num::NonZero;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, ExitStatus, Output, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use super::pins::{BOT_API_COMMIT, BOT_API_VERSION, TDLIB_COMMIT, TDLIB_VERSION};

pub(crate) const CHECKOUT: &str = "tests/data/telegram_bot_api";

const DRIVER: &str = "the reference";

// The longest the driver may take to answer one request, its start included.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);

// Memory a build job may take, td's largest files among them.
const MEMORY_PER_JOB: u64 = 3 << 29;

const EXCERPT_BYTES: usize = 2000;

// The tests that build run in parallel, so their builds take turns.
static BUILD: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy, Debug)]
pub(crate) struct Request<'a> {
    pub(crate) method: &'a str,
    pub(crate) field: &'a [u8],
    pub(crate) parse_mode: &'a [u8],
    pub(crate) entities: &'a [u8],
}

#[derive(Debug)]
pub(crate) struct Reference {
    driver: PathBuf,
}

impl Reference {
    pub(crate) fn build() -> Result<Self, Error> {
        let _build = BUILD.lock().unwrap_or_else(PoisonError::into_inner);
        let package = Path::new(env!("CARGO_MANIFEST_DIR"));
        let checkout = package.join(CHECKOUT);
        check_checkout(&checkout, BOT_API_COMMIT, "TelegramBotApi", BOT_API_VERSION)?;
        check_checkout(&checkout.join("td"), TDLIB_COMMIT, "TDLib", TDLIB_VERSION)?;

        // td writes its generated sources into its own tree, so the build
        // reads a copy of the checkout.
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("reference")
            .join(format!("{BOT_API_COMMIT}-{TDLIB_COMMIT}"));
        let sources = root.join("sources");
        copy_once(&checkout, &sources)?;

        // A fresh checkout gives every file a new time, which would make the
        // build recompile an unchanged driver.
        let recipe = root.join("recipe");
        let support = package.join("tests/support");
        copy_if_changed(
            &support.join("reference.cmake"),
            &recipe.join("CMakeLists.txt"),
        )?;
        copy_if_changed(
            &support.join("reference.cpp"),
            &recipe.join("reference.cpp"),
        )?;

        let build = root.join("build");
        let mut source_dir = OsString::from("-DTELEGRAM_BOT_API_DIR=");
        source_dir.push(&sources);
        run(
            Command::new("cmake")
                .arg("-S")
                .arg(&recipe)
                .arg("-B")
                .arg(&build)
                .arg("-DCMAKE_BUILD_TYPE=Release")
                .arg(source_dir),
            "cmake",
        )?;
        run(
            Command::new("cmake")
                .arg("--build")
                .arg(&build)
                .args(["--target", "reference", "--parallel"])
                .arg(jobs().to_string()),
            "cmake",
        )?;

        Ok(Self {
            driver: build.join("reference"),
        })
    }

    pub(crate) fn answer(
        &self,
        folder: &Path,
        requests: &[Request<'_>],
    ) -> Result<Vec<String>, Error> {
        let mut child = Command::new(&self.driver)
            .arg(folder)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|source| Error::Start {
                program: DRIVER,
                source,
            })?;
        let (Some(mut stdin), Some(stdout), Some(mut stderr)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            end(&mut child);
            return Err(Error::Pipe);
        };

        // The driver answers as it reads, so writing every request before
        // reading an answer would fill its pipes.
        let input: String = requests.iter().map(encode).collect();
        let writer = thread::spawn(move || stdin.write_all(input.as_bytes()));
        let errors = thread::spawn(move || {
            let mut bytes = Vec::new();
            stderr.read_to_end(&mut bytes).map(|_| bytes)
        });
        let (sender, lines) = mpsc::channel();
        let reader = thread::spawn(move || pass_lines(stdout, &sender));

        let mut answers = Vec::with_capacity(requests.len());
        for request in 1..=requests.len() {
            match lines.recv_timeout(ANSWER_TIMEOUT) {
                Ok(Some(answer)) => answers.push(answer),
                Ok(None) => {
                    end(&mut child);
                    return Err(Error::Encoding { request });
                }
                Err(RecvTimeoutError::Timeout) => {
                    end(&mut child);
                    return Err(Error::Hang { request });
                }
                Err(RecvTimeoutError::Disconnected) => {
                    let status = wait(&mut child)?;
                    let stderr = errors.join().ok().and_then(Result::ok);
                    return Err(Error::Ended {
                        request,
                        status,
                        stderr: excerpt(&stderr.unwrap_or_default()),
                    });
                }
            }
        }

        let written = writer.join().map_err(|_| Error::Pipe)?;
        let status = wait(&mut child)?;
        let more = lines.recv().is_ok();
        let stderr = errors.join().ok().and_then(Result::ok);
        if reader.join().is_err() {
            return Err(Error::Pipe);
        }
        if !status.success() {
            return Err(Error::Failed {
                program: DRIVER,
                status,
                stderr: excerpt(&stderr.unwrap_or_default()),
            });
        }
        written.map_err(|source| Error::Start {
            program: DRIVER,
            source,
        })?;
        if more {
            return Err(Error::Answers {
                requests: requests.len(),
            });
        }
        Ok(answers)
    }
}

#[derive(Debug)]
pub(crate) enum Error {
    Answers {
        requests: usize,
    },
    Checkout {
        path: PathBuf,
        found: String,
    },
    Encoding {
        request: usize,
    },
    Ended {
        request: usize,
        status: ExitStatus,
        stderr: String,
    },
    Failed {
        program: &'static str,
        status: ExitStatus,
        stderr: String,
    },
    Hang {
        request: usize,
    },
    Io {
        path: PathBuf,
        source: io::Error,
    },
    NoExit,
    Pipe,
    Start {
        program: &'static str,
        source: io::Error,
    },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Answers { requests } => {
                write!(
                    f,
                    "the reference gave more answers than its {requests} requests"
                )
            }
            Self::Checkout { path, found } => {
                write!(
                    f,
                    "'{}' holds {found}, not the pinned checkout",
                    path.display()
                )
            }
            Self::Encoding { request } => write!(
                f,
                "the reference's answer to request {request} holds bytes that are no UTF-8"
            ),
            Self::Ended {
                request,
                status,
                stderr,
            } => write!(
                f,
                "the reference ended with {status} before it answered request {request}, \
                 its standard error ending:\n{stderr}"
            ),
            Self::Failed {
                program,
                status,
                stderr,
            } => write!(
                f,
                "{program} failed with {status}, its standard error ending:\n{stderr}"
            ),
            Self::Hang { request } => write!(
                f,
                "the reference gave no answer to request {request} within {} seconds",
                ANSWER_TIMEOUT.as_secs()
            ),
            Self::Io { path, .. } => write!(f, "cannot use '{}'", path.display()),
            Self::NoExit => write!(
                f,
                "the reference did not end within {} seconds of its input's end",
                ANSWER_TIMEOUT.as_secs()
            ),
            Self::Pipe => f.write_str("cannot open or join the reference's pipes"),
            Self::Start { program, .. } => write!(f, "cannot run {program}"),
        }
    }
}

impl error::Error for Error {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::Io { source, .. } | Self::Start { source, .. } => Some(source),
            Self::Answers { .. }
            | Self::Checkout { .. }
            | Self::Encoding { .. }
            | Self::Ended { .. }
            | Self::Failed { .. }
            | Self::Hang { .. }
            | Self::NoExit
            | Self::Pipe => None,
        }
    }
}

pub(crate) fn check_checkout(
    path: &Path,
    commit: &str,
    project: &str,
    version: &str,
) -> Result<(), Error> {
    let found = |found: String| Error::Checkout {
        path: path.to_owned(),
        found,
    };
    if !path.join(".git").exists() {
        return Err(found("no checkout".to_owned()));
    }

    let head = head(path)?;
    if head != commit {
        return Err(found(format!("commit {head}")));
    }

    let lists_path = path.join("CMakeLists.txt");
    let lists = fs::read_to_string(&lists_path).map_err(io_at(&lists_path))?;
    if !lists.contains(&format!("project({project} VERSION {version} ")) {
        return Err(found(format!("a project other than {project} {version}")));
    }
    Ok(())
}

pub(crate) fn head(path: &Path) -> Result<String, Error> {
    let output = run(
        Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["rev-parse", "HEAD"]),
        "git",
    )?;
    Ok(String::from_utf8_lossy(&output.stdout)
        .trim_end()
        .to_owned())
}

pub(crate) fn read_at(path: &Path, commit: &str, file: &str) -> Result<Option<Vec<u8>>, Error> {
    // A commit that lacks the file lists nothing, and one the history lacks
    // fails.
    let listed = run(
        Command::new("git").arg("-C").arg(path).args([
            "ls-tree",
            "--name-only",
            commit,
            "--",
            file,
        ]),
        "git",
    )?;
    if listed.stdout.is_empty() {
        return Ok(None);
    }
    let output = run(
        Command::new("git")
            .arg("-C")
            .arg(path)
            .args(["cat-file", "blob"])
            .arg(format!("{commit}:{file}")),
        "git",
    )?;
    Ok(Some(output.stdout))
}

fn copy_once(checkout: &Path, sources: &Path) -> Result<(), Error> {
    // The mark is written last, so an interrupted copy starts again.
    let complete = sources.join(".complete");
    if complete.exists() {
        return Ok(());
    }

    if sources.exists() {
        fs::remove_dir_all(sources).map_err(io_at(sources))?;
    }
    copy_tree(checkout, sources)?;
    fs::write(&complete, b"").map_err(io_at(&complete))
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), Error> {
    fs::create_dir_all(to).map_err(io_at(to))?;
    for entry in fs::read_dir(from).map_err(io_at(from))? {
        let entry = entry.map_err(io_at(from))?;
        if entry.file_name() == ".git" {
            continue;
        }
        let source = entry.path();
        let target = to.join(entry.file_name());
        if entry.file_type().map_err(io_at(&source))?.is_dir() {
            copy_tree(&source, &target)?;
        } else {
            fs::copy(&source, &target).map_err(io_at(&source))?;
        }
    }
    Ok(())
}

fn copy_if_changed(from: &Path, to: &Path) -> Result<(), Error> {
    let bytes = fs::read(from).map_err(io_at(from))?;
    if fs::read(to).is_ok_and(|current| current == bytes) {
        return Ok(());
    }

    if let Some(parent) = to.parent() {
        fs::create_dir_all(parent).map_err(io_at(parent))?;
    }
    fs::write(to, bytes).map_err(io_at(to))
}

fn run(command: &mut Command, program: &'static str) -> Result<Output, Error> {
    // The caller's environment would change what a build does, so only
    // `PATH` passes, which finds the build's tools.
    command.env_clear();
    if let Some(path) = env::var_os("PATH") {
        command.env("PATH", path);
    }
    let output = command
        .output()
        .map_err(|source| Error::Start { program, source })?;
    if !output.status.success() {
        return Err(Error::Failed {
            program,
            status: output.status,
            stderr: excerpt(&output.stderr),
        });
    }
    Ok(output)
}

fn pass_lines(stdout: ChildStdout, sender: &Sender<Option<String>>) {
    let mut stdout = BufReader::new(stdout);
    loop {
        let mut line = Vec::new();
        match stdout.read_until(b'\n', &mut line) {
            Ok(0) | Err(_) => return,
            Ok(_) => {}
        }
        // A line the output ends inside is no answer.
        if line.pop() != Some(b'\n') {
            return;
        }
        if sender.send(String::from_utf8(line).ok()).is_err() {
            return;
        }
    }
}

fn wait(child: &mut Child) -> Result<ExitStatus, Error> {
    let start = Instant::now();
    loop {
        let status = child.try_wait().map_err(|source| Error::Start {
            program: DRIVER,
            source,
        })?;
        if let Some(status) = status {
            return Ok(status);
        }
        if start.elapsed() > ANSWER_TIMEOUT {
            end(child);
            return Err(Error::NoExit);
        }
        thread::sleep(Duration::from_millis(10));
    }
}

fn end(child: &mut Child) {
    // A driver that already ended leaves nothing to stop or wait for.
    let _ = child.kill();
    let _ = child.wait();
}

// The end of a program's standard error, where a build reports what failed,
// short and sanitized as an error's excerpt must be.
fn excerpt(stderr: &[u8]) -> String {
    let start = stderr.len().saturating_sub(EXCERPT_BYTES);
    let mut text = String::new();
    for c in String::from_utf8_lossy(&stderr[start..]).chars() {
        if c.is_control() && c != '\n' {
            text.extend(c.escape_default());
        } else {
            text.push(c);
        }
    }
    text
}

fn io_at(path: &Path) -> impl FnOnce(io::Error) -> Error + '_ {
    move |source| Error::Io {
        path: path.to_owned(),
        source,
    }
}

fn jobs() -> usize {
    let cores = thread::available_parallelism().map_or(1, NonZero::get);
    fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|meminfo| total_memory(&meminfo))
        .map_or(cores, |memory| jobs_for(cores, memory))
}

fn total_memory(meminfo: &str) -> Option<u64> {
    let line = meminfo.lines().find(|line| line.starts_with("MemTotal:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    kib.checked_mul(1024)
}

fn jobs_for(cores: usize, memory: u64) -> usize {
    let fit = usize::try_from(memory / MEMORY_PER_JOB).unwrap_or(usize::MAX);
    cores.min(fit).max(1)
}

fn encode(request: &Request<'_>) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut line = String::with_capacity(
        request.method.len()
            + 4
            + 2 * (request.field.len() + request.parse_mode.len() + request.entities.len()),
    );
    line.push_str(request.method);
    for bytes in [request.field, request.parse_mode, request.entities] {
        line.push('\t');
        for byte in bytes {
            line.push(char::from(HEX[usize::from(byte >> 4)]));
            line.push(char::from(HEX[usize::from(byte & 0xf)]));
        }
    }
    line.push('\n');
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::support::errors::report;

    // Each text with the verdict line derived by hand from the pinned code.
    fn texts() -> Vec<(&'static str, Vec<u8>, &'static str, String)> {
        let refused = |description: &str| {
            format!(r#"{{"ok":false,"error_code":400,"description":"Bad Request: {description}"}}"#)
        };
        let accepted = |text: &str| format!(r#"{{"ok":true,"text":"{text}","entities":[]}}"#);
        vec![
            (
                "a plain text",
                b"Hello, world".to_vec(),
                "",
                accepted("Hello, world"),
            ),
            // The server refuses an empty text before TDLib reads it
            // (telegram-bot-api/Client.cpp,
            //     Client::get_input_message_text(td::string text, ...)).
            (
                "an empty text",
                Vec::new(),
                "",
                refused("message text is empty"),
            ),
            // Trimmed, nothing is left (td/telegram/MessageEntity.cpp,
            // fix_formatted_text()).
            (
                "a text of spaces",
                b"   ".to_vec(),
                "",
                refused("text must be non-empty"),
            ),
            // The server's cap on a text's bytes (telegram-bot-api/Client.cpp,
            // Client::get_formatted_text()).
            (
                "a text one byte past the server's cap",
                vec![b'a'; 32_769],
                "",
                refused("text is too long"),
            ),
            // The server writes a character past ASCII as \u and four hex
            // digits (tdutils/td/utils/JsonBuilder.h, JsonOneChar).
            (
                "a text of 4096 code points",
                "\u{e9}".repeat(4096).into_bytes(),
                "",
                accepted(&"\\u00e9".repeat(4096)),
            ),
            // TDLib's length check counts code points
            // (td/telegram/MessageContent.cpp, create_input_message_content()).
            (
                "a text of 4097 code points",
                "\u{e9}".repeat(4097).into_bytes(),
                "",
                refused("message is too long"),
            ),
            // HTML's tags become entities (td/telegram/MessageEntity.cpp, parse_html()).
            (
                "a text in HTML",
                b"<b>Hello</b>, world".to_vec(),
                "HTML",
                concat!(
                    r#"{"ok":true,"text":"Hello, world","#,
                    r#""entities":[{"offset":0,"length":5,"type":"bold"}]}"#
                )
                .to_owned(),
            ),
        ]
    }

    #[test]
    #[ignore = "runs the pinned telegram-bot-api"]
    fn the_reference_answers_the_texts_derived_by_hand() {
        let reference = Reference::build().unwrap_or_else(|err| panic!("{}", report(&err)));
        let folder = tempfile::tempdir().expect("a temporary folder");
        let texts = texts();
        let requests: Vec<Request<'_>> = texts
            .iter()
            .map(|(_, field, parse_mode, _)| Request {
                method: "sendMessage",
                field,
                parse_mode: parse_mode.as_bytes(),
                entities: b"",
            })
            .collect();

        let answers = reference
            .answer(folder.path(), &requests)
            .unwrap_or_else(|err| panic!("{}", report(&err)));

        for ((name, _, _, expected), answer) in texts.iter().zip(&answers) {
            assert!(
                answer == expected,
                "{name}: the reference answered {answer}"
            );
        }
    }

    #[test]
    #[ignore = "runs the pinned telegram-bot-api"]
    fn the_reference_answers_a_slow_first_request_once_its_work_is_done() {
        // TDLib's work on these nested links outlasts the 1 ms binlog flush
        // that the login arms, the one timer that could end a poll after the
        // work, so a driver that polled would answer only after its 10 s
        // timeout.
        let field = [b"[".repeat(2048), b"a".repeat(4096), b"]".repeat(2048)].concat();
        let reference = Reference::build().unwrap_or_else(|err| panic!("{}", report(&err)));
        let folder = tempfile::tempdir().expect("a temporary folder");
        let request = Request {
            method: "sendMessage",
            field: &field,
            parse_mode: b"MarkdownV2",
            entities: b"",
        };

        let start = Instant::now();
        reference
            .answer(folder.path(), &[request])
            .unwrap_or_else(|err| panic!("{}", report(&err)));
        let took = start.elapsed();

        assert!(
            took < Duration::from_secs(5),
            "the reference answered after {took:?}"
        );
    }

    #[test]
    fn a_folder_without_a_checkout_fails_naming_the_folder() {
        let folder = tempfile::tempdir().expect("a temporary folder");

        let err = check_checkout(
            folder.path(),
            BOT_API_COMMIT,
            "TelegramBotApi",
            BOT_API_VERSION,
        )
        .expect_err("a folder without a checkout fails");

        assert!(matches!(err, Error::Checkout { ref path, .. } if path == folder.path()));
    }

    #[test]
    fn a_file_reads_as_its_commit_holds_it() {
        let folder = tempfile::tempdir().expect("a temporary folder");
        let path = folder.path();
        fs::write(path.join(".gitattributes"), "* text eol=crlf\n").expect("the attributes");
        fs::write(path.join("file"), "a\nb\n").expect("the file");
        for args in [
            &["init", "--quiet"][..],
            &["add", "."],
            &[
                "-c",
                "user.name=test",
                "-c",
                "user.email=test@example.com",
                "commit",
                "--quiet",
                "--no-gpg-sign",
                "--message",
                "file",
            ],
        ] {
            run(Command::new("git").arg("-C").arg(path).args(args), "git")
                .unwrap_or_else(|err| panic!("{}", report(&err)));
        }
        let commit = head(path).unwrap_or_else(|err| panic!("{}", report(&err)));

        let bytes = read_at(path, &commit, "file")
            .unwrap_or_else(|err| panic!("{}", report(&err)))
            .expect("the commit holds the file");

        assert_eq!(bytes, b"a\nb\n");
    }

    #[test]
    fn a_file_the_commit_lacks_reads_as_none() {
        let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join(CHECKOUT);
        if !checkout.join(".git").exists() {
            eprintln!(
                "the reads go unchecked: '{}' holds no checkout",
                checkout.display()
            );
            return;
        }
        let commit = head(&checkout).unwrap_or_else(|err| panic!("{}", report(&err)));

        let read = read_at(&checkout, &commit, "no/such/file");

        assert!(matches!(read, Ok(None)));
    }

    #[test]
    fn a_commit_the_history_lacks_fails_to_read() {
        let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join(CHECKOUT);
        if !checkout.join(".git").exists() {
            eprintln!(
                "the reads go unchecked: '{}' holds no checkout",
                checkout.display()
            );
            return;
        }

        let err = read_at(&checkout, &"0".repeat(40), "CMakeLists.txt")
            .expect_err("a commit the history lacks");

        assert!(matches!(err, Error::Failed { program: "git", .. }));
    }

    #[test]
    fn a_request_is_its_method_then_its_field_parse_mode_and_entities_in_hex_each_after_a_tab() {
        let request = Request {
            method: "sendMessage",
            field: b"\x00\xffa\n",
            parse_mode: b"HTML",
            entities: b"[]",
        };

        assert_eq!(encode(&request), "sendMessage\t00ff610a\t48544d4c\t5b5d\n");
    }

    #[test]
    fn the_build_takes_a_job_per_core_within_its_memory() {
        for (name, cores, memory, jobs) in [
            ("memory for every core", 4, 16 << 30, 4),
            ("memory for half the cores", 4, 4 << 30, 2),
            ("memory for less than one job", 8, 1 << 30, 1),
        ] {
            assert_eq!(jobs_for(cores, memory), jobs, "{name}");
        }
    }

    #[test]
    fn total_memory_reads_memtotal_in_kib() {
        for (name, meminfo, memory) in [
            (
                "a MemTotal line",
                "MemTotal:        4144204 kB\nMemFree: 1 kB\n",
                Some(4_243_664_896),
            ),
            ("no MemTotal line", "MemFree: 1 kB\n", None),
        ] {
            assert_eq!(total_memory(meminfo), memory, "{name}");
        }
    }
}

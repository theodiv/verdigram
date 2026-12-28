# Verdigram

Catch a refused or altered message before your bot sends it.

[![MSRV: 1.85+](https://img.shields.io/badge/dynamic/toml?url=https://raw.githubusercontent.com/theodiv/verdigram/main/Cargo.toml&query=$.package['rust-version']&style=flat-square&label=MSRV)](https://www.rust-lang.org/tools/install)
[![CI](https://img.shields.io/github/actions/workflow/status/theodiv/verdigram/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/theodiv/verdigram/actions/workflows/ci.yml)

---

## Overview

Verdigram tells a Telegram bot, before it sends, what the Bot API server does
with a formatted-text field: refuses it, with the error the bot would get, or
accepts it, with the text and the entities the bot reads back. It runs the
server's own code for the field, ported from a pinned telegram-bot-api and
TDLib, for the test suites of bots and of the libraries that build their
messages. Sending the message stays with the caller.

## Features

- **The pinned server's verdict** — a check runs the field, its parse mode, and
  its entities through the code of a pinned telegram-bot-api and TDLib, from the
  server's checks to the text and the entities the bot reads back.
- **The error the bot would get** — a refused field comes with the error code
  and the description the server answers with.
- **Marks** — a verdict marks each point that the pinned code leaves to another
  party, such as a text that Telegram's servers may still refuse as too long.
- **A JSON line for any language** — the `verdigram` command writes a field's
  verdict as one JSON line, and exits `65` when the server refuses the field.
- **Offline** — a check needs no token and opens no connection.

## Example

The server cleans and trims a text before it sends it, so the bot reads back:

```rust
use verdigram::{Method, Request, Verdict, check};

let request = Request::new(Method::SendMessage, b"  Hello,\r\nworld  ");
let Verdict::Accepted(accepted) = check(&request) else {
    panic!("the server refuses the text");
};
assert_eq!(accepted.text(), "Hello,\nworld");
```

## Requirements

Rust 1.85 or later. The library has no runtime dependencies, and the command,
which the default `cli` feature builds, parses its arguments with clap. The
prebuilt command needs neither Rust nor a runtime library.

## Installation

Add the library; `--no-default-features` leaves out the command and its clap
dependency:

```bash
cargo add verdigram --no-default-features
```

Install the `verdigram` command:

```bash
cargo install verdigram --locked
```

Or install it prebuilt with `cargo binstall verdigram`, or download it from the
latest release, whose archive for each system holds the command in a folder of
the archive's name:

| System          | Archive                                       |
| --------------- | --------------------------------------------- |
| Linux, x86-64   | `verdigram-x86_64-unknown-linux-musl.tar.gz`  |
| Linux, arm64    | `verdigram-aarch64-unknown-linux-musl.tar.gz` |
| macOS, arm64    | `verdigram-aarch64-apple-darwin.tar.gz`       |
| Windows, x86-64 | `verdigram-x86_64-pc-windows-msvc.zip`        |
| Windows, arm64  | `verdigram-aarch64-pc-windows-msvc.zip`       |

The Linux commands link musl statically and run on any Linux, Alpine included,
and the Windows commands link the C runtime statically and run without the
Visual C++ runtime. On Linux on x86-64:

```console
$ curl -fsSL https://github.com/theodiv/verdigram/releases/latest/download/verdigram-x86_64-unknown-linux-musl.tar.gz | tar -xzf -
$ mv verdigram-x86_64-unknown-linux-musl/verdigram ~/.local/bin/
```

### Uninstall

Installed with `cargo install` or `cargo binstall`:

```console
$ cargo uninstall verdigram
```

Downloaded on Linux or macOS:

```console
$ rm ~/.local/bin/verdigram
```

On Windows, delete `verdigram.exe` from the folder it was saved in.

## Quick Start

Check a text as `sendMessage` takes it:

```console
$ printf 'Hello, world' | verdigram --method sendMessage
{"ok":true,"text":"Hello, world","entities":[],"marks":[]}
```

## Documentation

- [Command Line](https://github.com/theodiv/verdigram/blob/main/docs/cli.md) —
  the command line: its usage, what it reads and writes, and its exit codes.
- [Behavior](https://github.com/theodiv/verdigram/blob/main/docs/behavior.md) —
  what a check does with a field, and what its verdict means.
- [Compatibility](https://github.com/theodiv/verdigram/blob/main/docs/compatibility.md)
  — what a release may change, and what stays stable.

## Contributing

The development setup, the gates, and the pull request process are in the
[contributing guide](https://github.com/theodiv/verdigram/blob/main/CONTRIBUTING.md).

## Code of Conduct

Every participant follows the
[code of conduct](https://github.com/theodiv/verdigram/blob/main/CODE_OF_CONDUCT.md).

## Changelog

Every change is recorded in the
[changelog](https://github.com/theodiv/verdigram/blob/main/CHANGELOG.md).

## Security

The
[security policy](https://github.com/theodiv/verdigram/blob/main/SECURITY.md)
says how to report a vulnerability, and how its fix is disclosed.

---

Distributed under the
[MIT License](https://github.com/theodiv/verdigram/blob/main/LICENSE) and the
[Boost Software License 1.0](https://github.com/theodiv/verdigram/blob/main/LICENSE-BOOST).

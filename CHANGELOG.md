# Changelog

All notable changes to Verdigram are recorded in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
the project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

- Name the third-party license texts in each prebuilt archive
  `LICENSE-THIRD-PARTY`, not `THIRD-PARTY-LICENSES.txt`.

## [0.4.0] - 2026-12-28

### Added

- Add `Method::SendAnimation`, `Method::SendAudio`, `Method::SendDocument`,
  `Method::SendLivePhoto`, `Method::SendPhoto`, `Method::SendVideo`,
  `Method::SendVoice`, `Method::SendPaidMedia`, `Method::SendWidget`, and
  `Method::SendSharedWidget`, which check each media send's `caption` with its
  `parse_mode` and `caption_entities`.
- Add the media sends' names to `--method`, which checks each send's `caption`.
- Add `Method::EditMessageText`, `Method::EditEphemeralMessageText`,
  `Method::CopyMessage`, `Method::EditMessageCaption`, and
  `Method::EditEphemeralMessageCaption`, which check each edit's `text` or
  `caption` and the copy's `caption`.
- Add the edits' and the copy's names to `--method`.
- Add the prebuilt `verdigram` command to each release, for Linux and Windows on
  x86-64 and arm64, and macOS on arm64.
- Add `cargo binstall verdigram`, which installs the prebuilt command.

### Changed

- Build the command with link-time optimization and without symbols, in
  `cargo install` as in the prebuilt archives.
- Leave the unit tests' `tests.rs` files out of the published crate.

## [0.3.0] - 2026-12-27

### Added

- Add `Request::parse_mode`, which checks `sendMessage`'s `text` in its
  `parse_mode`: `HTML`, `MarkdownV2`, or `Markdown`.
- Mark with `Ipv6Host` a verdict whose parse mode drops a link to an IPv6 host
  another C library parses.
- Add `--parse-mode`, which checks `sendMessage`'s `text` in its `parse_mode`.
- Add a one-letter short form for each flag: `-m`, `-p`, `-e`, `-F`, `-P`, `-h`,
  and `-V`.

## [0.2.0] - 2026-12-25

### Added

- Add `Request::entities`, which checks `sendMessage`'s `entities` beside its
  `text`.
- Add `Accepted::entities`, the entities the bot reads back, each an `Entity` of
  an `EntityKind`.
- Add `--entities` and `--entities-file`, which check `sendMessage`'s `entities`
  and write the entities read back.
- Add the `EntitySurvival` mark for a text mention or a custom emoji that
  Telegram's servers may drop.
- Add the `Ipv6Host` mark for a refused link whose IPv6 host another C library
  may parse.
- Add the `EntityOrder` mark for entities that tie in the server's sort, which
  its build may order otherwise.
- Add `Mark::scope` and `MarkScope`, the part of a verdict that a mark concerns.

### Changed

- **Breaking:** Write a whole-field mark's `entities` as `null`, not `[]`; read
  `null` as the whole field.

## [0.1.0] - 2026-12-22

### Added

- Add `check`, which gives the pinned Bot API server's verdict on
  `sendMessage`'s `text`: its refusal, or the text read back.
- Add the `FieldLength` mark for a text that Telegram's servers may refuse as
  too long.
- Add `PIN`, the releases and commits of telegram-bot-api and TDLib whose code
  decides each verdict.
- Add the `verdigram` command, which writes `sendMessage`'s verdict as one JSON
  line and exits `65` on a refusal.
- Add `--pin`, which writes the releases and commits of the pinned server as one
  JSON line.
- Add `MarkKind::as_str` and `DependsOn::as_str`, the names a verdict line gives
  a mark's kind and the party it depends on.

[Unreleased]: https://github.com/theodiv/verdigram/compare/v0.4.0...HEAD
[0.4.0]: https://github.com/theodiv/verdigram/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/theodiv/verdigram/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/theodiv/verdigram/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/theodiv/verdigram/releases/tag/v0.1.0

# Changelog

All notable changes to Verdigram are recorded in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
the project follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Add `check`, which gives the pinned Bot API server's verdict on
  `sendMessage`'s `text`: its refusal, or the text read back.
- Add the `FieldLength` mark for a text that Telegram's servers may refuse as
  too long.
- Add `PIN`, the releases and commits of telegram-bot-api and TDLib whose code
  decides each verdict.

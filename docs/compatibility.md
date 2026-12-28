# Compatibility

What callers can rely on across releases.

## Versioning

Releases follow Semantic Versioning. Before 1.0.0, a minor release may break a
covered surface, and its changelog entry says so with **Breaking:**; a patch
release never breaks one. From 1.0.0, only a major release breaks a surface,
after a minor release has deprecated what it removes: the old form keeps working
and warns, naming its replacement and the release that removes it. A security
fix may break a surface in a patch release, and its changelog entry names the
old and the new behavior.

## What Is Covered

- The public API: each item the crate root exports, with its signature and the
  behavior its docs describe.
- The Cargo features, and what each enables.
- The command line's flags, output, exit codes, and diagnostic prefixes.
- The release binaries: their names, their download addresses, and their
  platforms.
- The behavior the reference describes.

## What Is Not Covered

- The wording of error messages.
- The wording of a diagnostic after its prefix.
- Release candidates (`X.Y.Z-rc.N`).
- An item the docs hide with `#[doc(hidden)]`.

## Rust API

A change to an item the crate root exports breaks callers where Cargo's SemVer
rules call it major: an item removed, renamed, or made less visible, a changed
signature, a field or a variant added to a type that is not `#[non_exhaustive]`,
a trait item added without a default, or a lost auto trait such as `Send`.

## Cargo Features

Removing or renaming a feature, dropping one from the defaults, or making one
stop enabling what it did breaks callers; a feature that enables more does not.

## Rust Versions

Verdigram supports Rust 1.85 and later. A minor release may raise the minimum
supported Rust version, and its changelog entry names the new one.

## Command Line

Removing or renaming a flag, changing what a flag does, changing what an exit
code means or giving a failure a new code, and changing a diagnostic prefix
break callers; moving a failure from `1` to `75` does not, since it only invites
a retry.

## Release Binaries

Renaming an archive, changing its download address, or dropping a platform's
archive breaks callers; adding a platform does not.

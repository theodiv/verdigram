set shell := ["bash", "-euo", "pipefail", "-c"]
set positional-arguments

cargo-deny := "0.22.3"
cargo-hack := "0.6.48"
cargo-llvm-cov := "0.9.4"
cargo-semver-checks := "0.52.0"
zizmor := "1.33.1"
shellcheck := "0.12.0"

# List the recipes
[private]
default:
    @{{ quote(just_executable()) }} --list --unsorted

# Run every gate
check: format lint docs tests coverage differential workflows scripts package semver dependencies msrv

# Install the pinned toolchain and the tools the gates run
setup:
    rustup toolchain install
    cargo install --locked cargo-deny@{{ cargo-deny }}
    cargo install --locked cargo-hack@{{ cargo-hack }}
    cargo install --locked cargo-llvm-cov@{{ cargo-llvm-cov }}
    cargo install --locked cargo-semver-checks@{{ cargo-semver-checks }}
    cargo install --locked zizmor@{{ zizmor }}
    shellcheck --version | grep -x 'version: {{ shellcheck }}'
    jq --version

# Build every package
[group('commands')]
build:
    cargo build --workspace --locked

# Fix what format and lint can
[group('commands')]
fix:
    cargo fmt --all
    cargo clippy --fix --workspace --all-targets --all-features --locked --allow-dirty --allow-staged

# Run one test target
[group('commands')]
test target:
    cargo test --locked --test "$1"

# Check Rust formatting
[group('gates')]
format:
    cargo fmt --all --check

# Lint Rust code
[group('gates')]
lint:
    cargo clippy --workspace --all-targets --all-features --locked -- -D warnings

# Build documentation without warnings
[group('gates')]
docs:
    RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features --no-deps --locked

# Run unit and integration tests
[group('gates')]
tests:
    cargo test --workspace --all-features --locked

# Measure test coverage
[group('gates')]
coverage:
    cargo llvm-cov --workspace --all-features --locked --fail-under-lines 90

# Run differential tests
[group('gates')]
differential:
    cargo test --workspace --all-features --locked --test differential -- --ignored

# Audit dependencies, licenses, and sources
[group('gates')]
dependencies:
    cargo deny --workspace --locked check

# Audit workflow security
[group('gates')]
workflows:
    zizmor --offline .github/

# Lint shell scripts
[group('gates')]
scripts:
    shellcheck scripts/*.sh

# Check build on minimum supported Rust version
[group('gates')]
msrv:
    cargo hack check --rust-version --workspace --all-targets --locked

# Package and build each crate
[group('gates')]
package:
    scripts/check-package.sh

# Check API changes against last release
[group('gates')]
semver:
    scripts/check-semver.sh

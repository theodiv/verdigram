mod tdlib;
mod tdutils;

use std::fs;
use std::path::Path;

const CHECKOUT: &str = "tests/data/telegram_bot_api";

/// Returns a file of the pinned TDLib, or `None` where the clone holds no
/// checkout to read it from.
pub(crate) fn pinned_source(path: &str) -> Option<String> {
    let checkout = Path::new(env!("CARGO_MANIFEST_DIR")).join(CHECKOUT);
    if !checkout.join(".git").exists() {
        eprintln!(
            "{path} goes unchecked: '{}' holds no checkout",
            checkout.display()
        );
        return None;
    }
    let file = checkout.join("td").join(path);
    Some(fs::read_to_string(&file).unwrap_or_else(|err| panic!("{}: {err}", file.display())))
}

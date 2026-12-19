//! The commits and versions of the programs the tests build, each checked
//! before the program runs.

/// telegram-bot-api's commit, the checkout in `tests/data/telegram_bot_api/`.
pub(crate) const BOT_API_COMMIT: &str = "5df614c91dab8662cfbb24a501ec89949fdcfebb";

/// The Bot API version `BOT_API_COMMIT` serves, as its CMake project
/// declares it.
pub(crate) const BOT_API_VERSION: &str = "10.5";

/// td's commit, the submodule telegram-bot-api's checkout holds at `td/`.
pub(crate) const TDLIB_COMMIT: &str = "f10611ee1f03f91ddae8185483a1ccfd3d664668";

/// The TDLib version `TDLIB_COMMIT` holds, as its CMake project declares it.
pub(crate) const TDLIB_VERSION: &str = "1.8.71";

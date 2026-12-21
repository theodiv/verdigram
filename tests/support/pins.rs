//! The commits and versions of the programs the tests build, each checked
//! before the program runs.

// The crate's own, so a pin that moves in the submodule alone fails the check.
pub(crate) const BOT_API_COMMIT: &str = verdigram::PIN.bot_api_commit;
pub(crate) const BOT_API_VERSION: &str = verdigram::PIN.bot_api_version;
pub(crate) const TDLIB_COMMIT: &str = verdigram::PIN.tdlib_commit;
pub(crate) const TDLIB_VERSION: &str = verdigram::PIN.tdlib_version;

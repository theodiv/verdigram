use super::*;

use crate::upstream::pinned_source;

#[test]
fn options_match_the_pinned_defaults() {
    let Some(source) = pinned_source("td/telegram/OptionManager.cpp") else {
        return;
    };
    for (name, value) in OPTIONS {
        let integer = value.strip_prefix('I').expect("an integer option");
        let default = format!("set_default_integer_option(\"{name}\", {integer});");
        assert!(source.contains(&default), "{default}");
    }
}

#[test]
fn an_option_without_a_default_reads_as_the_callers_default() {
    let option_manager = OptionManager;
    assert_eq!(option_manager.get_option_integer("session_count", 7), 7);
    assert!(!option_manager.get_option_boolean("always_parse_markdown", false));
    assert!(option_manager.get_option_boolean("always_parse_markdown", true));
}

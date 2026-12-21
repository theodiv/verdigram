//! The public API, as callers use it.

#[path = "../support/mod.rs"]
mod support;

mod corpus;

use verdigram::{DependsOn, Error, MarkKind, Method, Request, Verdict, check};

fn marks(verdict: &Verdict) -> Vec<(MarkKind, DependsOn)> {
    let marks = match verdict {
        Verdict::Accepted(accepted) => accepted.marks(),
        Verdict::Refused(refused) => refused.marks(),
    };
    marks
        .iter()
        .map(|mark| (mark.kind(), mark.depends_on()))
        .collect()
}

#[test]
fn a_method_parses_from_its_name_in_any_case_of_its_ascii_letters() {
    for name in ["sendMessage", "sendmessage", "SENDMESSAGE", "SendMessage"] {
        assert!(
            matches!(name.parse::<Method>(), Ok(Method::SendMessage)),
            "{name}"
        );
    }
}

#[test]
fn a_name_that_names_no_method_a_check_covers_is_unsupported() {
    // The long s folds to an s in Unicode, but the server folds ASCII alone.
    for name in [
        "",
        "getMe",
        "sendMessages",
        " sendMessage",
        "\u{17f}endMessage",
    ] {
        assert!(
            matches!(
                name.parse::<Method>(),
                Err(Error::UnsupportedMethod { name: ref given, .. }) if given == name
            ),
            "{name:?}"
        );
    }
}

#[test]
fn an_unsupported_names_error_keeps_its_first_32_characters() {
    let name = "\u{e9}".repeat(40);

    let err = name.parse::<Method>().expect_err("an unsupported name");

    assert!(matches!(
        err,
        Error::UnsupportedMethod { ref name, .. } if *name == "\u{e9}".repeat(32)
    ));
}

#[test]
fn an_unsupported_names_error_escapes_its_control_characters() {
    let err = "get\nMe\u{1b}[2J"
        .parse::<Method>()
        .expect_err("an unsupported name");

    let message = err.to_string();
    assert!(
        !message.contains(['\n', '\u{1b}']),
        "the message holds a control character: {message:?}"
    );
}

#[test]
fn a_text_past_4096_utf16_code_units_is_marked_as_one_telegrams_servers_may_refuse() {
    let smile = "\u{1f600}";
    let field_length = vec![(MarkKind::FieldLength, DependsOn::Backend)];
    for (case, text, expected) in [
        (
            "one code unit under the limit",
            format!("{}a", smile.repeat(2047)),
            vec![],
        ),
        ("at the limit", smile.repeat(2048), vec![]),
        (
            "one code unit over the limit",
            format!("{}a", smile.repeat(2048)),
            field_length.clone(),
        ),
        (
            "at TDLib's limit of 4096 code points",
            smile.repeat(4096),
            field_length.clone(),
        ),
        // TDLib refuses this text, and a refusal leaves nothing to the servers.
        ("past TDLib's limit", smile.repeat(4097), vec![]),
    ] {
        let verdict = check(&Request::new(Method::SendMessage, text.as_bytes()));
        assert_eq!(marks(&verdict), expected, "{case}");
    }
}

#[test]
fn a_marks_kind_and_party_take_the_names_the_verdict_line_writes() {
    for (case, name, expected) in [
        (
            "field_length",
            MarkKind::FieldLength.as_str(),
            "field_length",
        ),
        ("backend", DependsOn::Backend.as_str(), "backend"),
        ("build", DependsOn::Build.as_str(), "build"),
    ] {
        assert_eq!(name, expected, "{case}");
    }
}

//! The public API, as callers use it.

#[path = "../support/mod.rs"]
mod support;

mod corpus;

use verdigram::{DependsOn, Error, MarkKind, MarkScope, Method, Request, Verdict, check};

const MEDIA_SENDS: [&str; 10] = [
    "sendAnimation",
    "sendAudio",
    "sendDocument",
    "sendLivePhoto",
    "sendPhoto",
    "sendVideo",
    "sendVoice",
    "sendPaidMedia",
    "sendWidget",
    "sendSharedWidget",
];

const TEXT_EDITS: [&str; 2] = ["editMessageText", "editEphemeralMessageText"];

const CAPTION_EDITS_AND_COPY: [&str; 3] = [
    "copyMessage",
    "editMessageCaption",
    "editEphemeralMessageCaption",
];

fn marks(verdict: &Verdict) -> Vec<(MarkKind, DependsOn, MarkScope)> {
    let marks = match verdict {
        Verdict::Accepted(accepted) => accepted.marks(),
        Verdict::Refused(refused) => refused.marks(),
    };
    marks
        .iter()
        .map(|mark| (mark.kind(), mark.depends_on(), mark.scope().clone()))
        .collect()
}

#[test]
fn a_method_parses_from_its_name_in_any_case_of_its_ascii_letters() {
    for (name, method) in [
        ("sendMessage", Method::SendMessage),
        ("editMessageText", Method::EditMessageText),
        ("editEphemeralMessageText", Method::EditEphemeralMessageText),
        ("sendAnimation", Method::SendAnimation),
        ("sendAudio", Method::SendAudio),
        ("sendDocument", Method::SendDocument),
        ("sendLivePhoto", Method::SendLivePhoto),
        ("sendPhoto", Method::SendPhoto),
        ("sendVideo", Method::SendVideo),
        ("sendVoice", Method::SendVoice),
        ("sendPaidMedia", Method::SendPaidMedia),
        ("sendWidget", Method::SendWidget),
        ("sendSharedWidget", Method::SendSharedWidget),
        ("copyMessage", Method::CopyMessage),
        ("editMessageCaption", Method::EditMessageCaption),
        (
            "editEphemeralMessageCaption",
            Method::EditEphemeralMessageCaption,
        ),
    ] {
        for spelling in [
            name.to_owned(),
            name.to_ascii_lowercase(),
            name.to_ascii_uppercase(),
        ] {
            assert_eq!(spelling.parse::<Method>().ok(), Some(method), "{spelling}");
        }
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
    let field_length = vec![(MarkKind::FieldLength, DependsOn::Backend, MarkScope::Field)];
    // TDLib refuses a sent text past its limit, and a refusal leaves nothing
    // to the servers, while no length check reaches an edit's.
    let methods = [("sendMessage", vec![])]
        .into_iter()
        .chain(TEXT_EDITS.map(|name| (name, field_length.clone())));
    for (name, past_tdlibs_limit) in methods {
        let method: Method = name.parse().expect("a method whose field is its text");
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
            (
                "past TDLib's limit",
                smile.repeat(4097),
                past_tdlibs_limit.clone(),
            ),
            (
                "at the server's cap of 32,768 bytes",
                "a".repeat(32_768),
                past_tdlibs_limit.clone(),
            ),
        ] {
            let verdict = check(&Request::new(method, text.as_bytes()));
            assert_eq!(marks(&verdict), expected, "{name}: {case}");
        }
    }
}

#[test]
fn a_caption_past_1024_utf16_code_units_is_marked_as_one_telegrams_servers_may_refuse() {
    let smile = "\u{1f600}";
    let field_length = vec![(MarkKind::FieldLength, DependsOn::Backend, MarkScope::Field)];
    // TDLib refuses a media send's caption past its limit, and a refusal
    // leaves nothing to the servers, while no length check reaches an edit's
    // or a copy's.
    let methods = MEDIA_SENDS
        .map(|name| (name, vec![]))
        .into_iter()
        .chain(CAPTION_EDITS_AND_COPY.map(|name| (name, field_length.clone())));
    for (name, past_tdlibs_limit) in methods {
        let method: Method = name.parse().expect("a method whose field is its caption");
        for (case, caption, expected) in [
            (
                "one code unit under the limit",
                format!("{}a", smile.repeat(511)),
                vec![],
            ),
            ("at the limit", smile.repeat(512), vec![]),
            (
                "one code unit over the limit",
                format!("{}a", smile.repeat(512)),
                field_length.clone(),
            ),
            (
                "at TDLib's limit of 1024 code points",
                smile.repeat(1024),
                field_length.clone(),
            ),
            (
                "past TDLib's limit",
                smile.repeat(1025),
                past_tdlibs_limit.clone(),
            ),
            (
                "at the server's cap of 32,768 bytes",
                "a".repeat(32_768),
                past_tdlibs_limit.clone(),
            ),
        ] {
            let verdict = check(&Request::new(method, caption.as_bytes()));
            assert_eq!(marks(&verdict), expected, "{name}: {case}");
        }
    }
}

#[test]
fn a_text_mention_or_a_custom_emoji_sent_marks_the_field_as_telegrams_servers_decide_it() {
    let survival = vec![(
        MarkKind::EntitySurvival,
        DependsOn::Backend,
        MarkScope::Field,
    )];
    let mention = r#"{"type":"text_mention","offset":0,"length":3,"user":{"id":7}}"#;
    let emoji = r#"{"type":"custom_emoji","offset":4,"length":2,"custom_emoji_id":"1"}"#;
    for (case, entities, expected) in [
        ("a text mention", format!("[{mention}]"), survival.clone()),
        (
            "a link to a user, which TDLib takes as a text mention",
            r#"[{"type":"text_link","offset":0,"length":3,"url":"tg://user?id=7"}]"#.to_owned(),
            survival.clone(),
        ),
        (
            "a text mention of the bot",
            r#"[{"type":"text_mention","offset":0,"length":3,"user":{"id":987654321}}]"#.to_owned(),
            survival.clone(),
        ),
        ("a custom emoji", format!("[{emoji}]"), survival.clone()),
        (
            "a text mention and a custom emoji, under one mark",
            format!("[{mention},{emoji}]"),
            survival.clone(),
        ),
        (
            "a text mention inside a code block, which TDLib drops before it sends",
            format!(r#"[{{"type":"pre","offset":0,"length":6}},{mention}]"#),
            vec![],
        ),
        (
            "a bold text",
            r#"[{"type":"bold","offset":0,"length":3}]"#.to_owned(),
            vec![],
        ),
        // TDLib refuses a mention of an invalid user.
        (
            "a refused text mention",
            r#"[{"type":"text_mention","offset":0,"length":3,"user":{"id":0}}]"#.to_owned(),
            vec![],
        ),
        ("no entities", String::new(), vec![]),
    ] {
        let verdict = check(
            &Request::new(Method::SendMessage, "Ann \u{1f600}".as_bytes())
                .entities(entities.as_bytes()),
        );
        assert_eq!(marks(&verdict), expected, "{case}");
    }
}

#[test]
fn an_entity_past_the_encodings_cap_takes_the_mark_only_where_tdlib_still_sends_it() {
    // TDLib sends 100 entities at most, custom emoji aside, so a mention past
    // 100 `code` entities never reaches Telegram's servers.
    let codes: Vec<String> = (0..100)
        .map(|i| format!(r#"{{"type":"code","offset":{},"length":1}}"#, 2 * i))
        .collect();
    let survival = vec![(
        MarkKind::EntitySurvival,
        DependsOn::Backend,
        MarkScope::Field,
    )];
    for (case, last_text, last, expected) in [
        (
            "a text mention",
            "Ann",
            r#"{"type":"text_mention","offset":200,"length":3,"user":{"id":7}}"#,
            vec![],
        ),
        (
            "a custom emoji",
            "\u{1f600}",
            r#"{"type":"custom_emoji","offset":200,"length":2,"custom_emoji_id":"1"}"#,
            survival,
        ),
    ] {
        let text = format!("{}{last_text}", "a ".repeat(100));
        let entities = format!("[{},{last}]", codes.join(","));
        let verdict = check(
            &Request::new(Method::SendMessage, text.as_bytes()).entities(entities.as_bytes()),
        );
        assert_eq!(marks(&verdict), expected, "{case}");
    }
}

#[test]
fn a_link_to_an_ipv6_host_another_c_library_parses_marks_its_refusal_as_the_build_decides_it() {
    let ipv6_host = vec![(MarkKind::Ipv6Host, DependsOn::Build, MarkScope::Field)];
    // Marked where macOS's or Windows's `inet_pton` parsed the host, and
    // glibc's and musl's refused it.
    for (case, url, refused, expected) in [
        ("an empty zone", "http://[::1%]/", true, ipv6_host.clone()),
        ("a named zone", "http://[::1%lo0]/", true, ipv6_host.clone()),
        (
            "a hex group padded past four digits",
            "http://[00001::1]/",
            true,
            ipv6_host.clone(),
        ),
        (
            "the largest hex group, padded",
            "http://[::0ffff]/",
            true,
            ipv6_host.clone(),
        ),
        (
            "an IPv4 octet with a leading zero",
            "http://[::01.2.3.4]/",
            true,
            ipv6_host.clone(),
        ),
        (
            "the last IPv4 octet with a leading zero",
            "http://[::1.2.3.04]/",
            true,
            ipv6_host.clone(),
        ),
        (
            "a mapped IPv4 address with a leading zero",
            "http://[::ffff:01.2.3.4]/",
            true,
            ipv6_host.clone(),
        ),
        // Where the host parses, the link is refused as a tg link.
        ("a tg link", "tg://[00001::1]", true, ipv6_host),
        ("empty brackets", "http://[]/", true, vec![]),
        ("two double colons", "http://[1::2::3]/", true, vec![]),
        ("two zones", "http://[::1%%]/", true, vec![]),
        (
            "a hex group past 16 bits",
            "http://[10000::1]/",
            true,
            vec![],
        ),
        ("three IPv4 octets", "http://[::1.2.3]/", true, vec![]),
        ("the loopback address", "http://[::1]/", false, vec![]),
        ("capital hex digits", "http://[FFFF::1]/", false, vec![]),
    ] {
        let entities = format!(r#"[{{"type":"text_link","offset":0,"length":5,"url":"{url}"}}]"#);
        let verdict =
            check(&Request::new(Method::SendMessage, b"click").entities(entities.as_bytes()));
        assert_eq!(
            (matches!(verdict, Verdict::Refused(_)), marks(&verdict)),
            (refused, expected),
            "{case}"
        );
    }
}

#[test]
fn a_link_a_parse_mode_drops_for_its_ipv6_host_marks_the_verdict_as_the_build_decides_it() {
    let ipv6_host = vec![(MarkKind::Ipv6Host, DependsOn::Build, MarkScope::Field)];
    let past_the_length_limit = format!("[a](http://[::1%lo0]/){}", "x".repeat(4096));
    for (case, parse_mode, text, refused, expected) in [
        (
            "Markdown",
            "Markdown",
            "[a](http://[::1%lo0]/)",
            false,
            ipv6_host.clone(),
        ),
        (
            "MarkdownV2",
            "MarkdownV2",
            "[a](http://[::1%lo0]/)",
            false,
            ipv6_host.clone(),
        ),
        (
            "HTML",
            "HTML",
            r#"<a href="http://[::1%lo0]/">a</a>"#,
            false,
            ipv6_host.clone(),
        ),
        (
            "a refusal after the parse",
            "MarkdownV2",
            past_the_length_limit.as_str(),
            true,
            ipv6_host,
        ),
        (
            "a refusal by the parse",
            "HTML",
            r#"<a href="http://[::1%lo0]/">a</a><b>"#,
            true,
            vec![],
        ),
        (
            "a host every C library parses",
            "HTML",
            r#"<a href="http://[::1]/">a</a>"#,
            false,
            vec![],
        ),
    ] {
        let verdict = check(
            &Request::new(Method::SendMessage, text.as_bytes()).parse_mode(parse_mode.as_bytes()),
        );
        assert_eq!(
            (matches!(verdict, Verdict::Refused(_)), marks(&verdict)),
            (refused, expected),
            "{case}"
        );
    }
}

#[test]
fn links_a_parse_mode_ties_in_its_sort_mark_an_acceptance_as_the_build_decides_it() {
    let entity_order = vec![(MarkKind::EntityOrder, DependsOn::Build, MarkScope::Field)];
    // The bold entity closes last, so the parse sorts its entities, which it
    // skips where they are already in order.
    for (case, parse_mode, text, expected) in [
        (
            "MarkdownV2",
            "MarkdownV2",
            "*a[[b](http://x.y)](http://z.w)*",
            entity_order.clone(),
        ),
        (
            "HTML",
            "HTML",
            r#"<b>a<a href="http://x.y"><a href="http://z.w">b</a></a></b>"#,
            entity_order,
        ),
        (
            "two links over one text alone",
            "MarkdownV2",
            "[[b](http://x.y)](http://z.w)",
            vec![],
        ),
    ] {
        let verdict = check(
            &Request::new(Method::SendMessage, text.as_bytes()).parse_mode(parse_mode.as_bytes()),
        );
        assert_eq!(marks(&verdict), expected, "{case}");
    }
}

#[test]
fn entities_that_tie_in_the_sort_yet_differ_mark_an_acceptance_as_the_build_decides_it() {
    let entity_order = vec![(MarkKind::EntityOrder, DependsOn::Build, MarkScope::Field)];
    let bold = r#"{"type":"bold","offset":6,"length":4}"#;
    let link = |url: &str| format!(r#"{{"type":"text_link","offset":0,"length":5,"url":"{url}"}}"#);
    let (a, b) = (link("https://a.example/"), link("https://b.example/"));
    let mention = r#"{"type":"text_mention","offset":0,"length":5,"user":{"id":7}}"#;
    let quote = |kind: &str| format!(r#"{{"type":"{kind}","offset":0,"length":5}}"#);
    let quotes = [quote("blockquote"), quote("expandable_blockquote")].join(",");
    for (case, text, entities, expected) in [
        (
            "two links over one text",
            "click here",
            format!("[{bold},{a},{b}]"),
            entity_order.clone(),
        ),
        (
            "a link and a mention over one text",
            "click here",
            format!("[{bold},{a},{mention}]"),
            entity_order.clone(),
        ),
        (
            "two kinds of quote over one text",
            "click here",
            format!("[{bold},{quotes}]"),
            entity_order,
        ),
        (
            "two equal links over one text",
            "click here",
            format!("[{bold},{a},{a}]"),
            vec![],
        ),
        // Upstream sorts no entities that come sorted.
        (
            "two links over one text, listed sorted",
            "click here",
            format!("[{a},{b},{bold}]"),
            vec![],
        ),
        (
            "a refusal",
            "          ",
            format!("[{bold},{a},{b}]"),
            vec![],
        ),
    ] {
        let verdict = check(
            &Request::new(Method::SendMessage, text.as_bytes()).entities(entities.as_bytes()),
        );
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
        (
            "entity_survival",
            MarkKind::EntitySurvival.as_str(),
            "entity_survival",
        ),
        ("ipv6_host", MarkKind::Ipv6Host.as_str(), "ipv6_host"),
        (
            "entity_order",
            MarkKind::EntityOrder.as_str(),
            "entity_order",
        ),
        ("backend", DependsOn::Backend.as_str(), "backend"),
        ("build", DependsOn::Build.as_str(), "build"),
    ] {
        assert_eq!(name, expected, "{case}");
    }
}

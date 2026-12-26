use super::*;

type Answer = Result<td_api::FormattedText, td_api::Error>;

fn parse(text: &[u8], parse_mode: Option<TextParseMode>) -> Answer {
    do_request(
        td_api::ParseTextEntities {
            text: text.to_vec(),
            parse_mode,
        },
        &mut Recorder::default(),
    )
}

fn formatted_text(text: &[u8]) -> Answer {
    Ok(td_api::FormattedText {
        text: text.to_vec(),
        entities: Vec::new(),
    })
}

fn error(message: &[u8]) -> Answer {
    Err(td_api::Error {
        code: 400,
        message: message.to_vec(),
    })
}

#[test]
fn do_request_refuses_a_text_that_is_not_utf8_before_a_missing_parse_mode() {
    assert_eq!(
        parse(b"a\xff", None),
        error(b"Text must be encoded in UTF-8")
    );
    assert_eq!(parse(b"a", None), error(b"Parse mode must be non-empty"));
}

#[test]
fn do_request_refuses_a_text_past_65536_code_points() {
    let at_the_cap = "é".repeat(65_536);
    assert_eq!(
        parse(
            at_the_cap.as_bytes(),
            Some(TextParseMode::TextParseModeHtml)
        ),
        formatted_text(at_the_cap.as_bytes())
    );

    let past_the_cap = "é".repeat(65_537);
    assert_eq!(
        parse(
            past_the_cap.as_bytes(),
            Some(TextParseMode::TextParseModeHtml)
        ),
        error(b"Can't parse entities: Text is too long")
    );
}

#[test]
fn do_request_reads_markdown_version_0_as_1_and_refuses_an_unknown_version() {
    // A period is text to Markdown and reserved to MarkdownV2.
    let cases: &[(&str, i32, Answer)] = &[
        ("version 0", 0, formatted_text(b"a.b")),
        (
            "version 3",
            3,
            error(b"Can't parse entities: Wrong Markdown version specified"),
        ),
        (
            "a negative version",
            -1,
            error(b"Can't parse entities: Wrong Markdown version specified"),
        ),
    ];
    for (case, version, expected) in cases {
        let answer = parse(
            b"a.b",
            Some(TextParseMode::TextParseModeMarkdown { version: *version }),
        );
        assert_eq!(&answer, expected, "{case}");
    }
}

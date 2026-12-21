use super::*;

#[test]
fn fail_query_with_error_answers_with_the_code_and_the_description_the_server_writes() {
    type Case = (
        &'static str,
        i32,
        &'static [u8],
        &'static [u8],
        i32,
        &'static [u8],
    );
    let cases: &[Case] = &[
        (
            "a code under 400",
            0,
            b"Type is not specified",
            b"",
            400,
            b"Bad Request: type is not specified",
        ),
        (
            "404",
            404,
            b"Not Found",
            b"",
            400,
            b"Bad Request: not Found",
        ),
        (
            "403 for a name of Telegram's servers",
            403,
            b"CHAT_WRITE_FORBIDDEN",
            b"",
            400,
            b"Bad Request: CHAT_WRITE_FORBIDDEN",
        ),
        (
            "403 for a sentence",
            403,
            b"Bot was blocked",
            b"",
            403,
            b"Forbidden: bot was blocked",
        ),
        (
            "401",
            401,
            b"Not authorized",
            b"",
            401,
            b"Unauthorized: not authorized",
        ),
        (
            "500",
            500,
            b"Request aborted",
            b"",
            500,
            b"Internal Server Error: request aborted",
        ),
        (
            "a code without a prefix",
            406,
            b"FROZEN_METHOD_INVALID",
            b"",
            400,
            b"Bad Request: FROZEN_METHOD_INVALID",
        ),
        (
            "a 400 with a default message",
            400,
            b"Text is too long",
            b"Caption is too long",
            400,
            b"Bad Request: caption is too long",
        ),
        (
            "a description that has its prefix",
            400,
            b"Bad Request: wrong text",
            b"",
            400,
            b"Bad Request: wrong text",
        ),
        ("an empty message", 400, b"", b"", 400, b"Bad Request"),
        ("one byte", 400, b"X", b"", 400, b"Bad Request: x"),
        (
            "a second byte that is a capital letter",
            400,
            b"URL is wrong",
            b"",
            400,
            b"Bad Request: URL is wrong",
        ),
        (
            "a second byte that is an underscore",
            400,
            b"A_B",
            b"",
            400,
            b"Bad Request: A_B",
        ),
    ];
    for (case, error_code, error_message, default_message, code, description) in cases {
        let error = fail_query_with_error(*error_code, error_message, default_message);
        assert_eq!(
            (error.error_code, error.description.as_slice()),
            (*code, *description),
            "{case}"
        );
    }
}

#[test]
fn store_writes_no_text_for_a_message_without_one() {
    let message = td_api::Message { content: None };
    assert_eq!(JsonMessage { message: &message }.store(), b"");
}

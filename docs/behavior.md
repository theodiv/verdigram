# Behavior

A check runs a formatted-text field through the code of the pinned server, as
the server holds the field once its HTTP layer has decoded the request, and
gives the server's verdict: a refusal, with the error code and the description
the bot gets, or an acceptance, with the text the bot reads back from the sent
message. The check takes the field with no parse mode and no entities, and each
other parameter of the request at its default. Of those parameters,
`link_preview_options` with a `url` changes the verdict on `sendMessage`'s
`text`: TDLib then accepts a text that trimming leaves empty, and refuses a URL
that is not UTF-8. Everything else links here for what a result means.

## Processing

| #   | Step                                                                    | Result                                                                                                                                                                                                                                                                            |
| --- | ----------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | The server reads the field                                              | An empty field is refused with `400` and `Bad Request: message text is empty`, and one past 32,768 bytes with `400` and `Bad Request: text is too long`                                                                                                                           |
| 2   | TDLib checks that the text is UTF-8                                     | A text that is not is refused with `400` and `Bad Request: strings must be encoded in UTF-8`                                                                                                                                                                                      |
| 3   | TDLib cleans the text and trims it                                      | Each character below U+0020 but a line feed or a carriage return becomes a space, carriage returns, the characters U+2028 to U+202E, and the combining marks U+030A, U+0333, and U+033F go, and a text left empty is refused with `400` and `Bad Request: text must be non-empty` |
| 4   | TDLib checks the text's length                                          | A text past 4,096 code points is refused with `400` and `Bad Request: message is too long`                                                                                                                                                                                        |
| 5   | TDLib sends the text to Telegram's servers, which send it back          | A text past 4,096 UTF-16 code units takes a `FieldLength` mark                                                                                                                                                                                                                    |
| 6   | TDLib reads the sent message back, and the server writes it for the bot | The verdict accepts the field, with the text the bot reads back                                                                                                                                                                                                                   |

## Limits

| Limit                                                | Value  | Past it                                                                    |
| ---------------------------------------------------- | ------ | -------------------------------------------------------------------------- |
| A field's bytes                                      | 32,768 | Refused with `400` and `Bad Request: text is too long`                     |
| A text's code points, once cleaned and trimmed       | 4,096  | Refused with `400` and `Bad Request: message is too long`                  |
| A text's UTF-16 code units, once cleaned and trimmed | 4,096  | Accepted with a `FieldLength` mark, since Telegram's servers may refuse it |

## Guarantees

- A check gives a verdict for any bytes its field holds, and never panics.
- A check sends nothing and opens no connection.
- A request gets the same verdict on every platform.
- A verdict marks each point that the pinned code leaves to another party, and
  each mark names that party: `Backend`, Telegram's servers, or `Build`, the
  pinned server's compiler and C library.

The [security policy](../SECURITY.md) covers threats, and how to report them.

## Out of Scope

- Sending a message — the bot sends it through the Bot API once its verdict
  accepts it.
- Building a field from another format, or escaping text for a parse mode — the
  caller's formatter builds the field the check takes.
- The rules Telegram's servers apply after the pinned server — a verdict marks
  where they may decide otherwise.
- Entities the server finds in a text, such as URLs, mentions, and hashtags — a
  verdict leaves them out, and the bot reads them from the sent message.
- The server's HTTP layer — the caller passes the field as the server holds it
  once decoded.
- User accounts, rich messages, and Bot API versions other than the pinned one —
  the caller checks a bot's messages against the release that `PIN` names.

## Terms

**pinned server** — telegram-bot-api and the TDLib it runs, at the releases and
the commits that `PIN` names.

**mark** — a point of a verdict that the pinned code leaves to another party,
with the party that decides it.

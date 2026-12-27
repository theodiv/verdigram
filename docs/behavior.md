# Behavior

A check runs a formatted-text field through the code of the pinned server, as
the server holds the field once its HTTP layer has decoded the request, and
gives the server's verdict: a refusal, with the error code and the description
the bot gets, or an acceptance, with the text and the entities the bot reads
back from the sent or edited message, or those the message holds where the
method returns `True` or a message ID. The check takes the field, its
[parse mode](https://core.telegram.org/bots/api#formatting-options), and its
entities, and each other parameter of the request at its default. Of those
parameters, `link_preview_options` with a `url` changes the verdict on a text,
`sendMessage`'s or an edit's: TDLib then accepts a text that trimming leaves
empty, and refuses a URL that is not UTF-8. A check also takes an edit to change
the message, since Telegram's servers refuse an unchanged one, and a text's edit
to carry `text` rather than `rich_message`; and it takes `copyMessage` to carry
its `caption`, without which the copy keeps the original's, and to copy an
animation, an audio, a document, a photo, a video, or a voice note, since a
text's copy keeps its text. Everything else links here for what a result means.

## Processing

| #   | Step                                                               | Result                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| --- | ------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | The server reads the field                                         | An empty text is refused with `400` and `Bad Request: message text is empty`, while a caption may be empty, and a field past 32,768 bytes is refused with `400` and `Bad Request: text is too long`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| 2   | The server reads the parse mode                                    | `HTML`, `MarkdownV2`, and `Markdown` have TDLib parse the field's markup into its entities, and the request's entities are ignored. An empty parse mode, or `none`, leaves the field as it is, and any other is refused with `400` and `Bad Request: unsupported parse_mode`. Each name matches in any case of its ASCII letters. The server ignores an empty caption's parse mode, whatever it is, and reads its entities                                                                                                                                                                                                                                                                                                                                                                                                                              |
| 3   | TDLib parses the field's markup                                    | A field that is not UTF-8 is refused with `400` and `Bad Request: text must be encoded in UTF-8`, and markup that does not parse with `400` and `Bad Request: can't parse entities: ` and the reason, such as `Can't find end of Bold entity at byte offset 0`. A link whose URL is not valid is dropped, and so is a link to a bracketed IPv6 host that glibc and musl refuse but macOS's or Windows's C library parses, which takes an `Ipv6Host` mark, since the server's build decides whether the link stays. The mark stays where a later step refuses the field, but not where the markup does not parse. In HTML and MarkdownV2, a link without a URL takes its text as its URL, and in Markdown it reads its URL from where the parse has already written over the text, so `[telegram.org]` links to `http://elegram.orgg/`                   |
| 4   | The server reads the entities, without a parse mode                | Entities that are not a JSON array are ignored, and an entity of a type TDLib finds in a text itself, such as `url` or `mention`, is dropped. An entity that is not an object, lacks `offset`, `length`, or `type`, names another type, or holds a field of the wrong form is refused with `400` and `Bad Request: can't parse MessageEntity: ` and the reason, such as `Unsupported type specified`                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| 5   | TDLib reads each entity                                            | A link's URL or a code block's language that is not UTF-8, a link's URL that is not valid, a text mention of a user ID that is not valid, such as 0, a custom emoji ID of 0, and a date at or before the Unix epoch are each refused with `400` and the reason, such as `Bad Request: user not found`. The refusal of a link to a bracketed IPv6 host that glibc and musl refuse but macOS's or Windows's C library parses, such as `[::1%lo0]` or `[::01.2.3.4]`, takes an `Ipv6Host` mark, since the server's build decides it. A link to a user, such as `tg://user?id=7`, becomes a text mention                                                                                                                                                                                                                                                    |
| 6   | TDLib checks that the text is UTF-8                                | A text that is not is refused with `400` and `Bad Request: strings must be encoded in UTF-8`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| 7   | TDLib checks where each entity lies                                | An entity at a negative offset or of a negative length, or one that begins or ends past the text or inside a character, is refused with `400` and the reason, such as `Bad Request: entity begins after the end of the text at UTF-16 offset 5`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| 8   | TDLib cleans the text and trims it, and fixes the entities         | Each character below U+0020 but a line feed or a carriage return becomes a space, carriage returns, the characters U+2028 to U+202E, and the combining marks U+030A, U+0333, and U+033F go, and a text left empty, or holding only characters TDLib counts as empty, such as U+200B, is refused with `400` and `Bad Request: text must be non-empty`, while such a caption is accepted and reads back empty. Each entity moves with the characters that go, trimming stops at the first entity's start, an empty entity is dropped, and entities that overlap are merged or split. Of entities that tie in the sort yet differ, such as two links over one text, the verdict keeps the first the request lists, or with a parse mode the one its markup closes first, and takes an `EntityOrder` mark, since the server's build decides which one stays |
| 9   | TDLib checks the length of a new message's field                   | `sendMessage`'s text past 4,096 code points is refused with `400` and `Bad Request: message is too long`, and a media send's caption past 1,024 with `400` and `Bad Request: message caption is too long`, while no such check reaches an edit or a copy                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| 10  | TDLib sends the text to Telegram's servers, which send it back     | A text past 4,096 UTF-16 code units, or a caption past 1,024, takes a `FieldLength` mark, a text that TDLib sends with a text mention or a custom emoji takes an `EntitySurvival` mark, since Telegram's servers decide whether each survives, and TDLib sends 100 entities at most, custom emoji aside                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| 11  | TDLib reads the message back, and the server writes it for the bot | The verdict accepts the field, with the text and the entities the bot reads back, or those the message holds where the method returns `True` or a message ID. A text mention reads back only for a user TDLib knows, and a check knows none. A date's format reads back in TDLib's form, such as `wDT` for `WDT`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        |

## Limits

| Limit                                                          | Value  | Past it                                                                                      |
| -------------------------------------------------------------- | ------ | -------------------------------------------------------------------------------------------- |
| A field's bytes                                                | 32,768 | Refused with `400` and `Bad Request: text is too long`                                       |
| `sendMessage`'s text's code points, once cleaned and trimmed   | 4,096  | Refused with `400` and `Bad Request: message is too long`                                    |
| A text's UTF-16 code units, once cleaned and trimmed           | 4,096  | Accepted with a `FieldLength` mark, since Telegram's servers may refuse it                   |
| A media send's caption's code points, once cleaned and trimmed | 1,024  | Refused with `400` and `Bad Request: message caption is too long`                            |
| A caption's UTF-16 code units, once cleaned and trimmed        | 1,024  | Accepted with a `FieldLength` mark, since Telegram's servers may refuse it                   |
| Entities TDLib sends, custom emoji aside                       | 100    | Dropped, bold, italic, underline, strikethrough, and spoiler entities before the other kinds |

## Guarantees

- A check gives a verdict for any bytes its field, its parse mode, and its
  entities hold, and never panics.
- A check's time and memory grow about in step with its input, but links nested
  in HTML or MarkdownV2 that take their text as their URL cost their depth times
  the length of their text, about four times as much for each doubling of the
  field: at the 32,768-byte cap, such a field takes thousands of times as long
  as a plain one, and up to about 256 MiB.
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

**entity** — a part of the text that the bot marks, such as bold text or a
link, placed by its offset and its length in UTF-16 code units.

**mark** — a point of a verdict that the pinned code leaves to another party,
with the party that decides it.

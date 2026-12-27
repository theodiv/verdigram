# Command Line

The command line of Verdigram: its usage, what it reads and writes, and its exit
codes.

## Usage

```text
Telegram message formatting checker ported from the Bot API server.

Usage: verdigram --method <NAME> [--parse-mode <MODE>] [--entities <JSON> | --entities-file <PATH>] [PATH]
       verdigram --pin

Arguments:
  [PATH]  The file that holds the field; - or no PATH reads the standard input

Options:
  -m, --method <NAME>         The Bot API method whose field to check, such as sendMessage
  -p, --parse-mode <MODE>     The field's parse mode: HTML, MarkdownV2, or Markdown
  -e, --entities <JSON>       The JSON array of the field's entities, such as sendMessage's entities
  -F, --entities-file <PATH>  The file that holds the field's entities; - reads the standard input
  -P, --pin                   Print the releases and commits of the pinned server
  -h, --help                  Print help
  -V, --version               Print version
```

## Options

- `--method <NAME>` — the method whose field a check takes, as the Bot API's
  documentation names it, in any case of its ASCII letters, as the server
  matches a method's name: `sendMessage`, `editMessageText`, and
  `editEphemeralMessageText`, whose field is their `text`, and `sendAnimation`,
  `sendAudio`, `sendDocument`, `sendLivePhoto`, `sendPhoto`, `sendVideo`,
  `sendVoice`, `sendPaidMedia`, `sendWidget`, `sendSharedWidget`, `copyMessage`,
  `editMessageCaption`, and `editEphemeralMessageCaption`, whose field is their
  `caption`.
- `--parse-mode <MODE>` — the parameter beside the field that names its
  markup, the method's `parse_mode`, its bytes as given, in UTF-8 on Windows;
  none by default. The server matches each mode in any case of its ASCII
  letters, and with one ignores the entities. An empty mode, or `none`, leaves
  the field as it is, and the server refuses the field in any other mode, such
  as `MarkdownV3`. It ignores an empty caption's mode, whatever it is, and reads
  the caption's entities.
- `--entities <JSON>` — the parameter beside the field that holds its entities,
  `entities` beside a text and `caption_entities` beside a caption, its bytes as
  given, in UTF-8 on Windows; none by default. A value that is not a JSON array
  leaves the field without entities, as the server ignores it. The system limits
  an argument's length, on most systems below the entities' cap, so larger
  entities go through `--entities-file`.
- `--entities-file <PATH>` — the file that holds the same bytes; it also accepts
  `-`, for standard input.
- `--help`, `--version`, and `--pin` — each runs alone, so another argument
  beside it is a usage error.

## Input

A check reads the field's bytes from `PATH`, or from standard input without
`PATH` or with `-`, the parse mode's from `--parse-mode`, and the entities' from
`--entities`, or from `--entities-file`'s `PATH`, which also accepts `-`, each
as the server holds it once its HTTP layer has decoded the request, and takes
each other parameter of the request at its default. At most one of the field and
the entities reads standard input. The program reads 32,769 bytes of the field
at most, one past the server's cap, since the server refuses any longer field
whatever its bytes, and 1,048,577 bytes of the entities, one past the cap of the
server's HTTP layer on a request's parameters: no verdict covers larger
entities, so the program fails on them without a check, exiting `1`.

## Output

A check writes its verdict as one JSON line on standard output, each string
escaped as the server escapes the strings it writes, a character past ASCII as a
`\u` escape:

- An acceptance, `{"ok":true,"text":…,"entities":[…],"marks":[…]}`, holds the
  text and the entities the bot reads back, or those the message holds where
  the method returns `True` or a message ID, a caption's under the same keys,
  each entity as the Bot API writes it, a `text_mention`'s `user` holding its
  `id` alone, and none of the entities the server finds in a text.
- A refusal, `{"ok":false,"error_code":…,"description":…,"marks":[…]}`, holds in
  its first three keys the error object the Bot API returns.

Each mark, `{"kind":…,"depends_on":…,"entities":null}`, names what it concerns,
`field_length`, `entity_survival`, `entity_order`, or `ipv6_host`, and the party
that decides it, `backend` or `build`; its `entities` is `null`, since each mark
concerns the whole field.

`--pin` writes one JSON line of `bot_api_version`, `bot_api_commit`,
`tdlib_version`, and `tdlib_commit`, the releases and the commits of the pinned
server. `--help` writes the text under Usage, and `--version` one line,
`verdigram` and its version. A run that exits with a code other than `0` and
`65` writes nothing on standard output.

## Exit Codes

| Code | Meaning                                                                              |
| ---- | ------------------------------------------------------------------------------------ |
| `0`  | The server accepts the field, or `--help`, `--version`, or `--pin` writes its output |
| `1`  | Entities past 1,048,576 bytes, or an unexpected failure, reported in one line        |
| `2`  | The arguments are invalid                                                            |
| `65` | The server refuses the field                                                         |
| `66` | An input file is missing or cannot be opened                                         |
| `74` | The input cannot be read, or the output cannot be written                            |

## Diagnostics

| Prefix               | When                                                                              |
| -------------------- | --------------------------------------------------------------------------------- |
| `error: `            | Invalid arguments, which the usage lines may follow, before the program exits `2` |
| `verdigram: error: ` | Any other failure, in one line, before the program exits `1`, `66`, or `74`       |

## Examples

```console
$ printf '  Hello,\r\nworld  ' | verdigram --method sendMessage
{"ok":true,"text":"Hello,\nworld","entities":[],"marks":[]}
$ printf '' | verdigram --method sendMessage; echo "exit $?"
{"ok":false,"error_code":400,"description":"Bad Request: message text is empty","marks":[]}
exit 65
$ printf '' | verdigram --method sendPhoto
{"ok":true,"text":"","entities":[],"marks":[]}
$ printf '<b>Hello</b>, world' | verdigram --method sendMessage --parse-mode HTML
{"ok":true,"text":"Hello, world","entities":[{"offset":0,"length":5,"type":"bold"}],"marks":[]}
$ printf 'Hello, world!' | verdigram --method sendMessage --parse-mode MarkdownV2
{"ok":false,"error_code":400,"description":"Bad Request: can't parse entities: Character '!' is reserved and must be escaped with the preceding '\\'","marks":[]}
$ printf 'Hello, world' | verdigram --method sendMessage --entities '[{"type":"bold","offset":0,"length":5}]'
{"ok":true,"text":"Hello, world","entities":[{"offset":0,"length":5,"type":"bold"}],"marks":[]}
$ printf 'Read the docs' > field.txt
$ printf '[{"type":"text_link","offset":0,"length":13,"url":"https://example.com/docs"}]' | verdigram --method sendMessage --entities-file - field.txt
{"ok":true,"text":"Read the docs","entities":[{"offset":0,"length":13,"type":"text_link","url":"https://example.com/docs"}],"marks":[]}
```

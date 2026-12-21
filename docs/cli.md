# Command Line

The command line of Verdigram: its usage, what it reads and writes, and its exit
codes.

## Usage

```text
Telegram message formatting checker ported from the Bot API server.

Usage: verdigram --method <NAME> [PATH]
       verdigram --pin

Arguments:
  [PATH]  The file that holds the field; - or no PATH reads the standard input

Options:
      --method <NAME>  The Bot API method whose field to check, such as sendMessage
      --pin            Print the releases and commits of the pinned server
      --help           Print help
      --version        Print version
```

## Options

- `--method <NAME>` — the method whose field a check takes, as the Bot API's
  documentation names it, in any case of its ASCII letters, as the server
  matches a method's name: `sendMessage`, whose field is its `text`.
- `--help`, `--version`, and `--pin` — each runs alone, so another argument
  beside it is a usage error.

## Input

A check reads the field's bytes from `PATH`, or from standard input without
`PATH` or with `-`, as the server holds the field once its HTTP layer has
decoded the request, and takes each other parameter of the request at its
default. It reads 32,769 bytes at most, one past the server's cap, since the
server refuses any longer field whatever its bytes.

## Output

A check writes its verdict as one JSON line on standard output, each string
escaped as the server escapes the strings it writes, a character past ASCII as a
`\u` escape:

- An acceptance, `{"ok":true,"text":…,"entities":[],"marks":[…]}`, holds the
  text the bot reads back, and no entity, since a check takes neither a parse
  mode nor entities and leaves out the entities the server finds in a text.
- A refusal, `{"ok":false,"error_code":…,"description":…,"marks":[…]}`, holds in
  its first three keys the error object the Bot API returns.

Each mark, `{"kind":…,"depends_on":…,"entities":[…]}`, names what it concerns,
such as `field_length`, the party that decides it, `backend` or `build`, and the
indices of the entities it concerns, `[]` for the whole field.

`--pin` writes one JSON line of `bot_api_version`, `bot_api_commit`,
`tdlib_version`, and `tdlib_commit`, the releases and the commits of the pinned
server. `--help` writes the text under Usage, and `--version` one line,
`verdigram` and its version. A run that exits with a code other than `0` and
`65` writes nothing on standard output.

## Exit Codes

| Code | Meaning                                                                              |
| ---- | ------------------------------------------------------------------------------------ |
| `0`  | The server accepts the field, or `--help`, `--version`, or `--pin` writes its output |
| `1`  | An unexpected failure, reported in one line                                          |
| `2`  | The arguments are invalid                                                            |
| `65` | The server refuses the field                                                         |
| `66` | The input file is missing or cannot be opened                                        |
| `74` | The input cannot be read, or the output cannot be written                            |

## Diagnostics

| Prefix               | When                                                                                                               |
| -------------------- | ------------------------------------------------------------------------------------------------------------------ |
| `error: `            | Invalid arguments, followed by the usage lines unless `--method`'s value is at fault, before the program exits `2` |
| `verdigram: error: ` | Any other failure, in one line, before the program exits `1`, `66`, or `74`                                        |

## Examples

```console
$ printf '  Hello,\r\nworld  ' | verdigram --method sendMessage
{"ok":true,"text":"Hello,\nworld","entities":[],"marks":[]}
$ printf '' | verdigram --method sendMessage; echo "exit $?"
{"ok":false,"error_code":400,"description":"Bad Request: message text is empty","marks":[]}
exit 65
```

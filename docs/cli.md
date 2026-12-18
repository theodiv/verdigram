# Command Line

The command line of Verdigram: its usage, what it reads and writes, and its exit
codes.

## Usage

```text
Telegram message formatting checker ported from the Bot API server.

Usage: verdigram [OPTIONS]

Options:
      --help     Print help
      --version  Print version
```

## Input

The command reads its first argument alone, and ignores any after it; it reads
no file and no standard input.

## Output

`--help` writes the text under Usage to standard output, and `--version` one
line, `verdigram` and its version; a run without arguments writes nothing.

## Exit Codes

| Code | Meaning                                                                      |
| ---- | ---------------------------------------------------------------------------- |
| `0`  | The command did what its arguments asked                                     |
| `1`  | A failure no other code names, such as a write to standard output that fails |
| `2`  | A first argument other than `--help` and `--version`                         |

## Diagnostics

| Prefix               | When                                                                      |
| -------------------- | ------------------------------------------------------------------------- |
| `verdigram: error: ` | A first argument other than `--help` and `--version`, before it exits `2` |

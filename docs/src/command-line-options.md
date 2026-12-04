# Command Line Options

```text
cargo sort-derives [OPTIONS]
```

| Option | Description |
| --- | --- |
| `-p, --path <FILE>` | Process one `.rs` file instead of searching the current directory |
| `--order <VALUE>` | Set a comma-separated custom derive order |
| `--preserve` | Keep the original order of unlisted derives |
| `--no-preserve` | Disable `--preserve` |
| `--qualified-last` | Place path-qualified derives after unqualified ones |
| `--no-qualified-last` | Disable `--qualified-last` |
| `--check` | Print a diff and exit with status `1` if changes are needed, without updating files |
| `--stdin` | Read source from stdin and write sorted source to stdout |
| `--color <TYPE>` | Set diff colors: `auto` (default), `always`, or `never` |
| `--config <FILE>` | Select the project configuration file |
| `--no-user-config` | Skip the user-wide configuration file |
| `-h, --help` | Print help |
| `-V, --version` | Print the installed version |

`--stdin` cannot be combined with `--path`. With `--stdin --check`, the output is a diff rather than sorted source.

Positive and negative forms of the same option cannot be used together.

See [Usage](usage.md) for ordering and file selection, [Configuration](configuration.md) for settings, and [Examples](examples.md) for common workflows.

# Command Line Options

```text
cargo sort-derives [OPTIONS]
```

| Option | Description |
| --- | --- |
| `-p, --path <FILE>` | Process one `.rs` file instead of searching the current directory |
| `--order <VALUE>` | Set a comma-separated custom derive order |
| `--preserve` | Keep the original order of unlisted derives |
| `--no-preserve` | Sort unlisted derives alphabetically, overriding configuration |
| `--qualified-last` | Place path-qualified derives after unqualified ones |
| `--no-qualified-last` | Sort qualified and unqualified derives together, overriding configuration |
| `--check` | Print a diff and exit with status `1` if changes are needed, without updating files |
| `--stdin` | Read source from stdin and write sorted source to stdout |
| `--color <TYPE>` | Set diff colors: `auto` (default), `always`, or `never` |
| `--config <FILE>` | Select the project configuration file |
| `--no-user-config` | Skip the user-wide configuration file |
| `-h, --help` | Print help |
| `-V, --version` | Print the installed version |

`--stdin` cannot be combined with `--path`. With `--stdin --check`, the output is a diff rather than sorted source.

`--preserve` conflicts with `--no-preserve`, and `--qualified-last` conflicts with `--no-qualified-last`. Specifying both flags in either pair is an error, regardless of their order.

See [Usage](usage.md) for ordering and file selection, [Configuration](configuration.md) for settings, and [Examples](examples.md) for common workflows.

# Configuration

## Project Configuration

Place `.sort-derives.toml` or `sort-derives.toml` in the directory where you run the command. If both exist, `.sort-derives.toml` is used.

To select another file:

```sh
cargo sort-derives --config path/to/sort-derives.toml
```

A missing file selected with `--config` is an error.

## User Configuration

User-wide defaults are read from:

- `$XDG_CONFIG_HOME/cargo-sort-derives.toml` when `XDG_CONFIG_HOME` is nonempty.
- `~/.config/cargo-sort-derives.toml` otherwise.

Project settings take precedence. Omitted settings use the user defaults, including when `--config` is used. Arrays are replaced, not combined.

Use `--no-user-config` to skip user defaults:

```sh
cargo sort-derives --no-user-config
```

## Precedence

Explicit command line options take precedence over project settings, which take precedence over user defaults. Omitted settings use the built-in defaults.

`--preserve` and `--qualified-last` enable their settings. `--no-preserve` and `--no-qualified-last` disable them, even when enabled in the project or user configuration:

```sh
cargo sort-derives --no-preserve --no-qualified-last
```

If neither flag in a pair is specified, the configuration value is used. Specifying both the positive and negative flag for the same setting is an error.

## Format

Both files use the same TOML format. All settings are optional.

| Setting | Type | Default | Description |
| --- | --- | --- | --- |
| `order` | Array of strings or comma-separated string | Alphabetical order | Custom derive order; accepts one `...` |
| `preserve` | Boolean | `false` | Keep the original order of unlisted derives |
| `qualified_last` | Boolean | `false` | Place path-qualified derives after unqualified ones |
| `exclude` | Array of strings | `[]` | File patterns to skip during directory scans |

```toml
order = ["Debug", "Clone", "Copy"]
preserve = false
qualified_last = true
exclude = ["/src/generated/**"]
```

`order = "Debug, Clone, Copy"` is equivalent to the array form above. Use final path segments such as `Serialize` in `order`, including for `serde::Serialize`.

See [Usage](usage.md#custom-order) for ordering rules and [Examples](examples.md) for complete configurations with input and output.

## Exclude Files

`exclude` patterns use the [.gitignore format](https://git-scm.com/docs/gitignore#_pattern_format), relative to the directory where you run the command:

```toml
exclude = [
  "generated.rs",
  "/tests/*",
]
```

Files matched by `.gitignore` and `.ignore` are also skipped. File exclusions do not apply to `--path` or `--stdin`.

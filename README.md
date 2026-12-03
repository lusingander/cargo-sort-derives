# cargo-sort-derives

[![Crate Status](https://img.shields.io/crates/v/cargo-sort-derives.svg)](https://crates.io/crates/cargo-sort-derives)

Cargo subcommand to sort derive attributes

## About

A Cargo subcommand that helps you consistently order `derive` attributes in your Rust code.

This tool ensures that the `derive` attributes in your structs and enums are sorted in a consistent way.

## Installation

```
$ cargo install --locked cargo-sort-derives
```

## Usage

```
Usage: cargo sort-derives [OPTIONS]

Options:
  -p, --path <FILE>     The path to the file to sort
                        If not specified, all .rs files in the current directory will be sorted
      --order <VALUE>   Define the custom order of derive attributes, separated by commas (e.g. "Debug, Clone, Copy")
                        Any derives not listed will appear at the end in alphabetical order by default
      --preserve        Preserve the original order for unspecified derive attributes
      --qualified-last  Sort path-qualified derives after unqualified ones, applying --order within each group
      --check           Check if the derive attributes are sorted
      --stdin           Read Rust source from stdin and write formatted source to stdout
      --color <TYPE>    Use colored output [default: auto] [possible values: auto, always, never]
      --config <FILE>   The path to the config file
      --no-user-config  Skip loading the user-global config
  -h, --help            Print help
  -V, --version         Print version
```

### Basic

<img src="./img/basic.gif" width=600>

The following command sorts the `derive` attributes in the `.rs` files in the current directory:

```
$ cargo sort-derives
```

This will reorder the `derive` attributes as follows:

```rs
// Before:
#[derive(Debug, Clone, Copy, Default, Eq)]
struct Example;

// After: sorted alphabetically
#[derive(Clone, Copy, Debug, Default, Eq)]
struct Example;
```

By default, it is sorted alphabetically.

### Specifying the order

<img src="./img/order.gif" width=600>

```
$ cargo sort-derives --order "Eq, Clone, Default"
```

This will reorder the `derive` attributes as follows:

```rs
// Before:
#[derive(Debug, Clone, Copy, Default, Eq)]
struct Example;

// After: "Eq, Clone, Default" are sorted in that order, the rest are sorted alphabetically
#[derive(Eq, Clone, Default, Copy, Debug)]
struct Example;
```

Any derives not listed will appear at the end in alphabetical order.

The `--preserve` option allows you to maintain the original order of `derive` attributes that are not specified in the `--order` option.

```
$ cargo sort-derives --order "Eq, Clone, Default" --preserve
```

This will reorder the `derive` attributes as follows:

```rs
// Before:
#[derive(Debug, Clone, Copy, Default, Eq)]
struct Example;

// After: "Eq, Clone, Default" are sorted in that order, the rest keep the original order
#[derive(Eq, Clone, Default, Debug, Copy)]
struct Example;
```

You can also specify the order in the `order` section of the [config file](#config).

#### Ellipsis

If you specify an ellipsis (`...`), the `derive` attributes before it will be placed at the beginning, the elements after it will be placed at the end, and the remaining will be sorted alphabetically (if `--preserve` option is not specified).

```
$ cargo sort-derives --order "Eq, ..., Default, Clone"
```

This will reorder the `derive` attributes as follows:

```rs
// Before:
#[derive(Debug, Clone, Copy, Default, Eq)]
struct Example;

// After: "Eq" at the beginning, "Default, Clone" at the end, in that order, with the rest in between in alphabetical order.
#[derive(Eq, Copy, Debug, Default, Clone)]
struct Example;
```

Ellipsis (`...`) cannot be specified multiple times.

### Path-qualified derives

```
$ cargo sort-derives --qualified-last
```

This places unqualified derives first and path-qualified derives last:

```rs
// Before:
#[derive(Clone, Copy, Debug, derive_more::Deref, Eq, PartialEq)]
struct Example;

// After:
#[derive(Clone, Copy, Debug, Eq, PartialEq, derive_more::Deref)]
struct Example;
```

Within each group, derives are sorted by their final path segment, then by the full path.
`--order` (including `...`) and `--preserve` apply independently within each group.
`--order` matches the final path segment, such as `Serialize`, rather than the full path.

You can also enable this with `qualified_last` in the [config file](#config). It defaults to `false`.

### Check without updates

<img src="./img/check.gif" width=600>

```
$ cargo sort-derives --check
```

This checks if the `derive` attributes in your `.rs` files are sorted correctly.

If the attributes are out of order, the command will exit with a non-zero status code, indicating that the files need to be updated.

### Process only specific files

```
$ cargo sort-derives --path ./path/to/file.rs
```

You can sort only the files specified by the `--path` option.

You cannot specify a directory or multiple paths. Also, all [exclusions](#exclude-targets) are ignored.

### Read from stdin

```
$ cargo sort-derives --stdin < src/lib.rs
```

This reads Rust source code from stdin and writes the sorted result to stdout.
Files are not updated when this option is used.

You can also check stdin input without writing the sorted result:

```
$ cargo sort-derives --stdin --check < src/lib.rs
```

If the attributes are out of order, the command will print a diff and exit with a non-zero status code.

### Exclude targets

If the `.gitignore` or `.ignore` file exists, the files listed there will be excluded.

You can specify files to exclude in the `exclude` section of the [config file](#config).

### Ignore lines and ranges

You can exclude parts of your code from being sorted by including certain strings:

- `sort-derives-disable-next-line`: Ignore the next line of this string
- `sort-derives-disable-start` / `sort-derives-disable-end`: Ignore the lines between start and end

### Config

If `.sort-derives.toml` or `sort-derives.toml` exists in the current directory, it is loaded as the project config.

Use `--config <FILE>` to select the project config explicitly.
If the specified file does not exist, the command exits with an error.

The user-global config is loaded from `$XDG_CONFIG_HOME/cargo-sort-derives.toml` when `XDG_CONFIG_HOME` is set and non-empty, or from `~/.config/cargo-sort-derives.toml` otherwise.
It supplies defaults for settings omitted from the project config, including when `--config` is used.
Use `--no-user-config` to skip loading it.

#### Format

The project and user-global config files use the same TOML format.

```toml
# Define the custom order of derive attributes.
# The command line option `--order` will override this setting if specified.
# type: array of strings | string
order = [
  "Eq",
  "Clone",
  "Default",
]
# Alternatively, it can be set as a comma separated string, similar to the `--order`.
# order = "Eq, Clone, Default"

# Preserve the original order for unspecified derive attributes.
# The command line option `--preserve` will override this setting if specified.
# type: boolean
preserve = true

# Sort path-qualified derives after unqualified ones.
# The command line option `--qualified-last` will override this setting if specified.
# type: boolean
qualified_last = true

# Specify file path patterns to exclude from processing using the .gitignore format.
# https://git-scm.com/docs/gitignore/en#_pattern_format
# type: array of strings
exclude = [
  "generated.rs",
  "/tests/*",
]
```

## License

MIT

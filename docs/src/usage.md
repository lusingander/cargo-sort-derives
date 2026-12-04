# Usage

## Custom Order

Use `--order` with a comma-separated list. Unlisted derives follow in alphabetical order.

```sh
cargo sort-derives --order "Default, Clone"
```

![Custom derive order](https://raw.githubusercontent.com/lusingander/cargo-sort-derives/master/img/order.gif)

For an input of `#[derive(Debug, Clone, Copy, Default)]`:

| Options | Result |
| --- | --- |
| `--order "Default, Clone"` | `#[derive(Default, Clone, Copy, Debug)]` |
| `--order "Default, Clone" --preserve` | `#[derive(Default, Clone, Debug, Copy)]` |
| `--order "Default, ..., Clone"` | `#[derive(Default, Copy, Debug, Clone)]` |

`--preserve` keeps the original order of unlisted derives. Use `--no-preserve` to sort them alphabetically for a single run when `preserve = true` is set in the [configuration file](configuration.md).

With `...`, listed derives before it go first, those after it go last, and unlisted derives go between them. Use at most one `...`. Combine it with `--preserve` to keep the original order of the unlisted derives.

These settings can also be saved in a [configuration file](configuration.md).

## Path-qualified Derives

Derives are sorted by their final path segment, then by their full path. For example, `serde::Serialize` is ordered by `Serialize`. Custom order entries also use the final segment.

Use `--qualified-last` to place path-qualified derives after unqualified ones:

```sh
cargo sort-derives --qualified-last
```

```rust
// Before
#[derive(serde::Deserialize, Clone, Debug, serde::Serialize)]
struct UserId(u64);

// After
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
struct UserId(u64);
```

`--order`, `...`, and `--preserve` apply separately within each group.

Use `--no-qualified-last` to sort qualified and unqualified derives together for a single run when `qualified_last = true` is set in the [configuration file](configuration.md). Custom order and preserve settings still apply.

## Conditional Derives

Keep each derive list on one line. Derives inside `cfg_attr` are also supported:

```rust
// Before
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
struct UserId(u64);

// After
#[cfg_attr(feature = "serde", derive(serde::Deserialize, serde::Serialize))]
struct UserId(u64);
```

## Check Without Updates

```sh
cargo sort-derives --check
```

This prints a diff without updating files. The exit status is `0` when no changes are needed, or `1` when derives need sorting.

![Checking derive order](https://raw.githubusercontent.com/lusingander/cargo-sort-derives/master/img/check.gif)

## Select Files

By default, the command searches the current directory and its subdirectories for `.rs` files. Files matched by `.gitignore` or `.ignore` are skipped.

Use [`exclude`](configuration.md#exclude-files) in the configuration file to skip additional files.

Use `--path` to process one file:

```sh
cargo sort-derives --path src/lib.rs
```

`--path` accepts a single `.rs` file, not a directory or multiple paths. File exclusions are ignored for this option.

## Read From stdin

```sh
cargo sort-derives --stdin < src/lib.rs
```

This writes sorted source to stdout without updating the file. Use `--stdin --check` to print a diff and check the exit status instead:

```sh
cargo sort-derives --stdin --check < src/lib.rs
```

`--stdin` cannot be combined with `--path`.

## Ignore Lines and Ranges

Use comments to leave specific derives unchanged:

```rust
// sort-derives-disable-next-line
#[derive(Debug, Clone)]
struct KeepThisOrder;

// sort-derives-disable-start
#[derive(Debug, Clone)]
struct KeepThisRange;
// sort-derives-disable-end
```

`sort-derives-disable-next-line` skips the next line. The start and end comments skip the lines between them.

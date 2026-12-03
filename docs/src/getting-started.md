# Getting Started

## Installation

Install with Cargo and Rust 1.88 or later:

```sh
cargo install --locked cargo-sort-derives
```

## First Run

Run from your project directory to update its `.rs` files:

```sh
cargo sort-derives
```

By default, derives are sorted alphabetically:

```rust
// Before
#[derive(Debug, Clone, Copy)]
struct Example;

// After
#[derive(Clone, Copy, Debug)]
struct Example;
```

To check the order without updating files:

```sh
cargo sort-derives --check
```

If changes are needed, the command prints a diff and exits with status `1`.

See [Usage](usage.md) for custom ordering, file selection, and stdin, or [Examples](examples.md) for project configurations. Run `cargo sort-derives --help` or see [Command Line Options](command-line-options.md) for all options.

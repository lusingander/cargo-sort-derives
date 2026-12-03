# cargo-sort-derives

[![Crate Status](https://img.shields.io/crates/v/cargo-sort-derives.svg)](https://crates.io/crates/cargo-sort-derives)

Cargo subcommand to sort derive attributes

## About

A Cargo subcommand that helps you consistently order `derive` attributes in your Rust code.

<img src="./img/basic.gif" width=600>

## Documentation

See the [full documentation](https://lusingander.github.io/cargo-sort-derives/) for usage, configuration, and practical examples.

## Installation

```sh
cargo install --locked cargo-sort-derives
```

## Usage

Run from your project directory:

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

Use `cargo sort-derives --check` to check without updating files.

See [Usage](https://lusingander.github.io/cargo-sort-derives/usage.html) for custom ordering and file selection, or [Examples](https://lusingander.github.io/cargo-sort-derives/examples.html) for project configurations and CI checks.

## License

[MIT](LICENSE)

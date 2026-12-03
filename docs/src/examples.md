# Examples

These examples use `sort-derives.toml` in the project directory and assume no user configuration.

## Share a Team Convention

Put common derives in a fixed order. This uses the convention from cargo-sort-derives itself:

```toml
order = [
  "Debug", "Default", "Clone", "Copy",
  "PartialEq", "Eq", "PartialOrd", "Ord",
]
```

```sh
cargo sort-derives
```

```rust
// Before
#[derive(Eq, Copy, Debug, PartialEq, Clone)]
struct UserId(u64);

// After
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct UserId(u64);
```

## Group External Derives Last

Keep unqualified derives first, with Serde derives in the order `Serialize, Deserialize` at the end:

```toml
order = ["Debug", "Clone", "PartialEq", "Eq", "...", "Serialize", "Deserialize"]
qualified_last = true
```

```sh
cargo sort-derives
```

```rust
// Before
#[derive(serde::Deserialize, Eq, Clone, serde::Serialize, PartialEq, Debug)]
struct UserId(u64);

// After
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct UserId(u64);
```

The custom order applies separately to unqualified and path-qualified derives. Use names such as `Serialize` in `order`, not `serde::Serialize`.

## Keep Existing Order for Other Derives

When adopting the tool in an existing project, fix only a few derives and leave the rest in their original relative order:

```toml
order = ["Debug", "Clone"]
preserve = true
```

```sh
cargo sort-derives
```

```rust
// Before
#[derive(serde::Serialize, Clone, serde::Deserialize, Debug)]
struct UserId(u64);

// After
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct UserId(u64);
```

## Check in CI and Skip Generated Code

Share the order in the project configuration and exclude generated source:

```toml
order = ["Debug", "Clone"]
exclude = ["/src/generated/**"]
```

After installing cargo-sort-derives, use this command in CI. `--no-user-config` ensures that personal defaults do not affect the check:

```sh
cargo sort-derives --no-user-config --check --color never
```

For a `src/lib.rs` containing:

```rust
#[derive(Clone, Debug)]
struct UserId(u64);
```

The output is:

```diff
--- ./src/lib.rs:1
- #[derive(Clone, Debug)]
+ #[derive(Debug, Clone)]
```

The command exits with status `1` and leaves files unchanged. Files under `src/generated/` are skipped.

Apply the changes locally, then rerun the check:

```sh
cargo sort-derives --no-user-config
```

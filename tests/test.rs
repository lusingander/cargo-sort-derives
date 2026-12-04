use std::path::{Path, PathBuf};

use assert_cmd::cargo::cargo_bin_cmd;
use dircpy::copy_dir;
use rstest::rstest;
use tempfile::TempDir;

const BASE_COMMAND_NAME: &str = "sort-derives";
const INPUT_DIR: &str = "fixtures/input";
const EXPECTED_BASE_DIR: &str = "fixtures/expected";
const CONFIG_DIR: &str = "tests/config";

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[test]
fn test_default() -> Result<()> {
    let dir = setup_input()?;
    execute(&[], dir.path())?;
    compare(dir, "default")
}

#[test]
fn test_order() -> Result<()> {
    let dir = setup_input()?;
    execute(&["--order", "Default, Debug"], dir.path())?;
    compare(dir, "order")
}

#[test]
fn test_order_head_ellipsis() -> Result<()> {
    let dir = setup_input()?;
    execute(&["--order", "..., Serialize, Deserialize"], dir.path())?;
    compare(dir, "order_head_ellipsis")
}

#[test]
fn test_order_middle_ellipsis() -> Result<()> {
    let dir = setup_input()?;
    execute(&["--order", "Eq, ..., Serialize, Deserialize"], dir.path())?;
    compare(dir, "order_middle_ellipsis")
}

#[test]
fn test_order_preserve() -> Result<()> {
    let dir = setup_input()?;
    execute(&["--order", "Default, Debug", "--preserve"], dir.path())?;
    compare(dir, "order_preserve")
}

#[rstest]
#[case::names(
    r#"[" Debug ", "\tClone\n"]"#,
    "#[derive(Debug, Clone, Copy, Default)]\n"
)]
#[case::head_ellipsis(
    r#"[" ... ", " Debug ", "\tClone\n"]"#,
    "#[derive(Copy, Default, Debug, Clone)]\n"
)]
#[case::middle_ellipsis(
    r#"[" Debug ", "\t...\n", " Clone "]"#,
    "#[derive(Debug, Copy, Default, Clone)]\n"
)]
#[case::tail_ellipsis(
    r#"[" Debug ", " Clone ", " ... "]"#,
    "#[derive(Debug, Clone, Copy, Default)]\n"
)]
fn test_config_order_array_trims_whitespace(
    #[case] order: &str,
    #[case] expected: &str,
) -> Result<()> {
    let dir = tempfile::tempdir()?;
    std::fs::write(
        dir.path().join(".sort-derives.toml"),
        format!("order = {order}\n"),
    )?;

    let assert = cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .args(["--stdin", "--no-user-config"])
        .current_dir(dir.path())
        .write_stdin("#[derive(Clone, Default, Debug, Copy)]\n")
        .assert()
        .success();

    assert_eq!(
        String::from_utf8(assert.get_output().stdout.clone())?,
        expected,
    );
    Ok(())
}

#[rstest]
#[case::first_padded(r#"[" ... ", "..."]"#)]
#[case::second_padded(r#"["...", "\t...\n"]"#)]
#[case::both_padded(r#"[" ... ", "\t...\n"]"#)]
fn test_config_order_array_rejects_multiple_ellipses_with_whitespace(
    #[case] order: &str,
) -> Result<()> {
    let dir = tempfile::tempdir()?;
    std::fs::write(
        dir.path().join(".sort-derives.toml"),
        format!("order = {order}\n"),
    )?;

    let assert = cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .args(["--stdin", "--no-user-config"])
        .current_dir(dir.path())
        .write_stdin("#[derive(Debug, Clone)]\n")
        .assert()
        .failure()
        .code(1);

    let stderr = String::from_utf8(assert.get_output().stderr.clone())?;
    assert!(stderr.contains("Only one '...' is allowed in the custom order"));
    assert!(assert.get_output().stdout.is_empty());
    Ok(())
}

#[rstest]
#[case::default("", "", &[], "#[derive(Debug, Clone, Copy)]\n")]
#[case::global_config(
    "preserve = true",
    "",
    &[],
    "#[derive(Debug, Copy, Clone)]\n",
)]
#[case::project_overrides_global(
    "preserve = true",
    "preserve = false",
    &[],
    "#[derive(Debug, Clone, Copy)]\n",
)]
#[case::explicit_config_overrides_global(
    "preserve = false",
    "preserve = true",
    &["--config", ".sort-derives.toml"],
    "#[derive(Debug, Copy, Clone)]\n",
)]
#[case::cli_overrides_project(
    "preserve = true",
    "preserve = false",
    &["--preserve"],
    "#[derive(Debug, Copy, Clone)]\n",
)]
#[case::no_preserve_overrides_global(
    "preserve = true",
    "",
    &["--no-preserve"],
    "#[derive(Debug, Clone, Copy)]\n",
)]
#[case::no_preserve_overrides_explicit_config(
    "preserve = true",
    "preserve = true",
    &["--config", ".sort-derives.toml", "--no-preserve"],
    "#[derive(Debug, Clone, Copy)]\n",
)]
#[case::no_preserve_without_config(
    "",
    "",
    &["--no-preserve"],
    "#[derive(Debug, Clone, Copy)]\n",
)]
#[case::no_user_config_skips_global(
    "preserve = true",
    "",
    &["--no-user-config"],
    "#[derive(Debug, Clone, Copy)]\n",
)]
fn test_preserve_config_precedence(
    #[case] global_config: &str,
    #[case] project_config: &str,
    #[case] args: &[&str],
    #[case] expected: &str,
) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let config_home = tempfile::tempdir()?;
    std::fs::write(
        config_home.path().join("cargo-sort-derives.toml"),
        global_config,
    )?;
    std::fs::write(dir.path().join(".sort-derives.toml"), project_config)?;

    let assert = cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .args(["--stdin", "--order", "Debug"])
        .args(args)
        .current_dir(dir.path())
        .env("XDG_CONFIG_HOME", config_home.path())
        .write_stdin("#[derive(Copy, Clone, Debug)]\n")
        .assert()
        .success();

    assert_eq!(
        String::from_utf8(assert.get_output().stdout.clone())?,
        expected,
    );
    Ok(())
}

#[rstest]
#[case::preserve_then_no_preserve(&["--preserve", "--no-preserve"])]
#[case::no_preserve_then_preserve(&["--no-preserve", "--preserve"])]
#[case::qualified_last_then_no_qualified_last(&["--qualified-last", "--no-qualified-last"])]
#[case::no_qualified_last_then_qualified_last(&["--no-qualified-last", "--qualified-last"])]
fn test_conflicting_sort_flags(#[case] args: &[&str]) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source_path = dir.path().join("lib.rs");
    let source = "#[derive(Debug, Clone)]\nstruct Example;\n";
    std::fs::write(&source_path, source)?;

    let assert = cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .args(args)
        .arg("--no-user-config")
        .current_dir(dir.path())
        .assert()
        .failure()
        .code(2);

    let stderr = String::from_utf8(assert.get_output().stderr.clone())?;
    assert!(stderr.contains("cannot be used with"));
    for arg in args {
        assert!(stderr.contains(arg));
    }
    assert_eq!(std::fs::read_to_string(source_path)?, source);
    Ok(())
}

#[test]
fn test_qualified_last_file_and_check() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source_path = dir.path().join("lib.rs");
    let input = r#"#[derive(derive_more::Deref, Eq, Clone)]
struct Example;

#[cfg_attr(all(feature = "serde", not(test)), derive(serde::Serialize, Ord, serde::Deserialize, Debug))]
struct Conditional;

// sort-derives-disable-next-line
#[derive(derive_more::Deref, Eq, Clone)]
struct Unchanged;
"#;
    let expected = r#"#[derive(Clone, Eq, derive_more::Deref)]
struct Example;

#[cfg_attr(all(feature = "serde", not(test)), derive(Debug, Ord, serde::Deserialize, serde::Serialize))]
struct Conditional;

// sort-derives-disable-next-line
#[derive(derive_more::Deref, Eq, Clone)]
struct Unchanged;
"#;
    std::fs::write(&source_path, input)?;

    let assert = cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .args([
            "--qualified-last",
            "--check",
            "--color",
            "never",
            "--no-user-config",
        ])
        .current_dir(dir.path())
        .assert()
        .failure()
        .code(1);

    let stdout = String::from_utf8(assert.get_output().stdout.clone())?;
    assert!(stdout.contains("- #[derive(derive_more::Deref, Eq, Clone)]"));
    assert!(stdout.contains("+ #[derive(Clone, Eq, derive_more::Deref)]"));
    assert_eq!(std::fs::read_to_string(&source_path)?, input);

    execute(&["--qualified-last"], dir.path())?;
    assert_eq!(std::fs::read_to_string(&source_path)?, expected);

    execute(
        &["--qualified-last", "--check", "--path", "lib.rs"],
        dir.path(),
    )?;
    assert_eq!(std::fs::read_to_string(source_path)?, expected);
    Ok(())
}

#[test]
fn test_qualified_last_stdin_with_order_and_preserve() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let input = "#[derive(serde::Deserialize, Eq, serde::Serialize, Debug, Clone)]\n";
    let expected = "#[derive(Eq, Debug, Clone, serde::Serialize, serde::Deserialize)]\n";

    let assert = cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .args([
            "--stdin",
            "--qualified-last",
            "--order",
            "Serialize",
            "--preserve",
            "--no-user-config",
        ])
        .current_dir(dir.path())
        .write_stdin(input)
        .assert()
        .success();

    assert_eq!(
        String::from_utf8(assert.get_output().stdout.clone())?,
        expected
    );
    Ok(())
}

#[rstest]
#[case::default("", "", &[], "#[derive(Clone, derive_more::Deref, Eq)]\n")]
#[case::global_config(
    "qualified_last = true",
    "",
    &[],
    "#[derive(Clone, Eq, derive_more::Deref)]\n",
)]
#[case::project_overrides_global(
    "qualified_last = true",
    "qualified_last = false",
    &[],
    "#[derive(Clone, derive_more::Deref, Eq)]\n",
)]
#[case::explicit_config_overrides_global(
    "qualified_last = false",
    "qualified_last = true",
    &["--config", ".sort-derives.toml"],
    "#[derive(Clone, Eq, derive_more::Deref)]\n",
)]
#[case::cli_overrides_project(
    "qualified_last = true",
    "qualified_last = false",
    &["--qualified-last"],
    "#[derive(Clone, Eq, derive_more::Deref)]\n",
)]
#[case::no_qualified_last_overrides_global(
    "qualified_last = true",
    "",
    &["--no-qualified-last"],
    "#[derive(Clone, derive_more::Deref, Eq)]\n",
)]
#[case::no_qualified_last_overrides_explicit_config(
    "qualified_last = true",
    "qualified_last = true",
    &["--config", ".sort-derives.toml", "--no-qualified-last"],
    "#[derive(Clone, derive_more::Deref, Eq)]\n",
)]
#[case::no_qualified_last_without_config(
    "",
    "",
    &["--no-qualified-last"],
    "#[derive(Clone, derive_more::Deref, Eq)]\n",
)]
#[case::no_user_config_skips_global(
    "qualified_last = true",
    "",
    &["--no-user-config"],
    "#[derive(Clone, derive_more::Deref, Eq)]\n",
)]
fn test_qualified_last_config_precedence(
    #[case] global_config: &str,
    #[case] project_config: &str,
    #[case] args: &[&str],
    #[case] expected: &str,
) -> Result<()> {
    let input = "#[derive(derive_more::Deref, Eq, Clone)]\n";
    let dir = tempfile::tempdir()?;
    let config_home = tempfile::tempdir()?;
    std::fs::write(
        config_home.path().join("cargo-sort-derives.toml"),
        global_config,
    )?;
    std::fs::write(dir.path().join(".sort-derives.toml"), project_config)?;

    let assert = cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .arg("--stdin")
        .args(args)
        .current_dir(dir.path())
        .env("XDG_CONFIG_HOME", config_home.path())
        .write_stdin(input)
        .assert()
        .success();

    assert_eq!(
        String::from_utf8(assert.get_output().stdout.clone())?,
        expected,
        "global: {global_config:?}, project: {project_config:?}, args: {args:?}",
    );
    Ok(())
}

#[rstest]
#[case::disable_preserve(
    &["--no-preserve"],
    "#[derive(Debug, Clone, Eq, derive_more::Deref, serde::Serialize)]",
)]
#[case::disable_qualified_last(
    &["--no-qualified-last"],
    "#[derive(Debug, serde::Serialize, Eq, derive_more::Deref, Clone)]",
)]
#[case::disable_both(
    &["--no-preserve", "--no-qualified-last"],
    "#[derive(Debug, Clone, derive_more::Deref, Eq, serde::Serialize)]",
)]
fn test_boolean_cli_overrides_file_and_check(
    #[case] args: &[&str],
    #[case] expected: &str,
) -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source_path = dir.path().join("lib.rs");
    let source =
        "#[derive(serde::Serialize, Eq, derive_more::Deref, Debug, Clone)]\nstruct Example;\n";
    std::fs::write(&source_path, source)?;
    std::fs::write(
        dir.path().join(".sort-derives.toml"),
        "order = 'Debug'\npreserve = true\nqualified_last = true\n",
    )?;

    let assert = cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .args(args)
        .args([
            "--path",
            "lib.rs",
            "--check",
            "--color",
            "never",
            "--no-user-config",
        ])
        .current_dir(dir.path())
        .assert()
        .failure()
        .code(1);

    let stdout = String::from_utf8(assert.get_output().stdout.clone())?;
    assert!(stdout.contains(&format!("+ {expected}")));
    assert_eq!(std::fs::read_to_string(&source_path)?, source);

    execute(args, dir.path())?;
    assert_eq!(
        std::fs::read_to_string(&source_path)?,
        format!("{expected}\nstruct Example;\n"),
    );

    let mut check_args = args.to_vec();
    check_args.push("--check");
    execute(&check_args, dir.path())?;
    Ok(())
}

#[test]
fn test_exclude() -> Result<()> {
    let dir = setup_input()?;
    let config_path = config_file_path("exclude.toml")?;
    execute(&["--config", &config_path], dir.path())?;
    compare(dir, "exclude")
}

#[test]
fn test_missing_explicit_config() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let source_path = dir.path().join("lib.rs");
    let source = "#[derive(Debug, Clone)]\nstruct Example;\n";
    std::fs::write(&source_path, source)?;
    std::fs::write(dir.path().join(".sort-derives.toml"), "preserve = true\n")?;

    let assert = cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .args(["--config", "missing.toml"])
        .current_dir(dir.path())
        .assert()
        .failure()
        .code(1);

    let stderr = String::from_utf8(assert.get_output().stderr.clone())?;
    assert!(stderr.contains("Config file does not exist: missing.toml"));
    assert_eq!(std::fs::read_to_string(source_path)?, source);
    Ok(())
}

#[test]
fn test_stdin() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let input = std::fs::read_to_string(Path::new(INPUT_DIR).join("a.rs"))?;
    let expected = std::fs::read_to_string(Path::new(EXPECTED_BASE_DIR).join("default/a.rs"))?;

    let config_home = tempfile::tempdir()?;
    let assert = cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .arg("--stdin")
        .current_dir(dir.path())
        .env("XDG_CONFIG_HOME", config_home.path())
        .write_stdin(input)
        .assert()
        .success();

    assert_eq!(
        String::from_utf8(assert.get_output().stdout.clone())?,
        expected
    );
    Ok(())
}

#[test]
fn test_stdin_check() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let input = std::fs::read_to_string(Path::new(INPUT_DIR).join("a.rs"))?;

    let config_home = tempfile::tempdir()?;
    cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .arg("--stdin")
        .arg("--check")
        .current_dir(dir.path())
        .env("XDG_CONFIG_HOME", config_home.path())
        .write_stdin(input)
        .assert()
        .failure()
        .code(1);

    Ok(())
}

#[test]
fn test_global_config_order() -> Result<()> {
    let config_home = tempfile::tempdir()?;
    std::fs::write(
        config_home.path().join("cargo-sort-derives.toml"),
        r#"order = "Debug, Clone""#,
    )?;

    let dir = setup_input()?;

    cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .current_dir(dir.path())
        .env("XDG_CONFIG_HOME", config_home.path())
        .assert()
        .success();

    let expected_dir = setup_input()?;
    execute(&["--order", "Debug, Clone"], expected_dir.path())?;

    compare_two_dirs(dir.path(), expected_dir.path())
}

#[test]
fn test_project_config_overrides_global() -> Result<()> {
    let config_home = tempfile::tempdir()?;
    std::fs::write(
        config_home.path().join("cargo-sort-derives.toml"),
        r#"order = "GlobalA, GlobalB""#,
    )?;

    let dir = setup_input()?;
    std::fs::write(
        dir.path().join(".sort-derives.toml"),
        r#"order = ["ProjectX", "ProjectY"]"#,
    )?;

    cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .current_dir(dir.path())
        .env("XDG_CONFIG_HOME", config_home.path())
        .assert()
        .success();

    let expected_dir = setup_input()?;
    execute(&["--order", "ProjectX, ProjectY"], expected_dir.path())?;

    compare_two_dirs(dir.path(), expected_dir.path())
}

#[test]
fn test_no_user_config_skips_global() -> Result<()> {
    let config_home = tempfile::tempdir()?;
    std::fs::write(
        config_home.path().join("cargo-sort-derives.toml"),
        r#"order = "GlobalA, GlobalB""#,
    )?;

    let dir = setup_input()?;

    cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .arg("--no-user-config")
        .current_dir(dir.path())
        .env("XDG_CONFIG_HOME", config_home.path())
        .assert()
        .success();

    let expected_dir = setup_input()?;
    execute(&[], expected_dir.path())?;

    compare_two_dirs(dir.path(), expected_dir.path())
}

#[test]
fn test_cli_overrides_global() -> Result<()> {
    let config_home = tempfile::tempdir()?;
    std::fs::write(
        config_home.path().join("cargo-sort-derives.toml"),
        r#"order = "GlobalA, GlobalB""#,
    )?;

    let dir = setup_input()?;

    cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .arg("--order")
        .arg("CliX, CliY")
        .current_dir(dir.path())
        .env("XDG_CONFIG_HOME", config_home.path())
        .assert()
        .success();

    let expected_dir = setup_input()?;
    execute(&["--order", "CliX, CliY"], expected_dir.path())?;

    compare_two_dirs(dir.path(), expected_dir.path())
}

#[test]
fn test_malformed_global_config_is_graceful() -> Result<()> {
    let config_home = tempfile::tempdir()?;
    std::fs::write(
        config_home.path().join("cargo-sort-derives.toml"),
        "this is not valid toml",
    )?;

    let dir = setup_input()?;

    cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .current_dir(dir.path())
        .env("XDG_CONFIG_HOME", config_home.path())
        .assert()
        .success();

    Ok(())
}

fn setup_input() -> Result<TempDir> {
    let temp_dir = tempfile::tempdir()?;
    let temp_dir_path = temp_dir.path();
    let input_dir = Path::new(INPUT_DIR);
    copy_dir(input_dir, temp_dir_path)?;
    Ok(temp_dir)
}

#[test]
fn test_config_file_malformed_toml() -> Result<()> {
    let temp_dir = tempfile::tempdir()?;
    let config_path = temp_dir.path().join("malformed.toml");
    std::fs::write(&config_path, "not valid toml {{{")?;

    let dir = setup_input()?;

    cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .arg("--config")
        .arg(config_path.to_string_lossy().as_ref())
        .current_dir(dir.path())
        .assert()
        .failure();

    Ok(())
}

#[test]
fn test_config_file_nonexistent() -> Result<()> {
    let dir = setup_input()?;

    cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .arg("--config")
        .arg("/nonexistent/path/to/config.toml")
        .current_dir(dir.path())
        .assert()
        .failure();

    Ok(())
}

#[test]
fn test_path_nonexistent() -> Result<()> {
    let dir = setup_input()?;

    cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .arg("--path")
        .arg("nosuch.rs")
        .current_dir(dir.path())
        .assert()
        .failure();

    Ok(())
}

fn config_file_path(file_name: &str) -> Result<String> {
    let current_dir = std::env::current_dir()?;
    let config_path = current_dir.join(CONFIG_DIR).join(file_name);
    Ok(config_path.to_string_lossy().into())
}

fn collect_file_path_pairs(p1: &Path, p2: &Path) -> Result<Vec<(PathBuf, PathBuf)>> {
    fn rec(p1: &Path, p2: &Path, pairs: &mut Vec<(PathBuf, PathBuf)>) -> Result<()> {
        for entry in p1.read_dir()? {
            let p1_path = entry?.path();
            let p2_path = p2.join(p1_path.file_name().unwrap());
            if !p2_path.exists() {
                return Err(format!("{} does not exist", p2_path.display()).into());
            }
            if p1_path.is_dir() {
                rec(&p1_path, &p2_path, pairs)?;
            } else {
                pairs.push((p1_path, p2_path));
            }
        }
        Ok(())
    }
    let mut pairs = vec![];
    rec(p1, p2, &mut pairs)?;
    Ok(pairs)
}

fn execute(args: &[&str], current_dir: &Path) -> Result<()> {
    let config_home = tempfile::tempdir()?;
    cargo_bin_cmd!()
        .arg(BASE_COMMAND_NAME)
        .args(args)
        .current_dir(current_dir)
        .env("XDG_CONFIG_HOME", config_home.path())
        .assert()
        .success();
    Ok(())
}

fn compare_two_dirs(dir1: &Path, dir2: &Path) -> Result<()> {
    let mut not_matched_files = vec![];

    fn rec(dir1: &Path, dir2: &Path, not_matched: &mut Vec<String>) -> Result<()> {
        if !dir2.is_dir() {
            return Err(format!("{} is not a directory", dir2.display()).into());
        }
        for entry in dir1.read_dir()? {
            let path1 = entry?.path();
            let rel_name = path1.file_name().unwrap();
            let path2 = dir2.join(rel_name);
            if path1.is_dir() {
                rec(&path1, &path2, not_matched)?;
            } else if path1.extension().is_some_and(|ext| ext == "rs") {
                if !path2.exists() {
                    return Err(format!("{} does not exist", path2.display()).into());
                }
                let content1 = std::fs::read_to_string(&path1)?;
                let content2 = std::fs::read_to_string(&path2)?;
                if content1 != content2 {
                    not_matched.push(rel_name.to_string_lossy().into());
                }
            }
        }
        Ok(())
    }

    rec(dir1, dir2, &mut not_matched_files)?;

    if not_matched_files.is_empty() {
        Ok(())
    } else {
        Err(format!("Not matched files: {not_matched_files:?}").into())
    }
}

fn compare(temp_dir: TempDir, expected_dir_name: &str) -> Result<()> {
    let expected_dir = Path::new(EXPECTED_BASE_DIR).join(expected_dir_name);
    let pairs = collect_file_path_pairs(temp_dir.path(), &expected_dir)?;

    let mut not_matched_files = vec![];
    for (src_path, dst_path) in pairs {
        let src_content = std::fs::read_to_string(&src_path)?;
        let dst_content = std::fs::read_to_string(&dst_path)?;
        if src_content != dst_content {
            let file_name: String = src_path.file_name().unwrap().to_string_lossy().into();
            not_matched_files.push(file_name);
        }
    }

    if not_matched_files.is_empty() {
        Ok(())
    } else {
        Err(format!("Not matched files: {not_matched_files:?}").into())
    }
}

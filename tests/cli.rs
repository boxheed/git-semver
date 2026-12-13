use std::process::{Command, Output};

fn run_cli(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_git-semver"))
        .args(args)
        .output()
        .expect("failed to execute git-semver binary")
}

fn assert_success(args: &[&str]) -> String {
    let out = run_cli(args);
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        out.status.success(),
        "expected success for {args:?}, got {:?}, stderr={stderr}",
        out.status.code()
    );
    assert!(
        stderr.is_empty(),
        "expected empty stderr for {args:?}, got {stderr}"
    );
    stdout
}

fn assert_failure(args: &[&str]) {
    let out = run_cli(args);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "expected failure for {args:?}, got success with stdout={stdout}"
    );
    assert!(
        stdout.is_empty(),
        "expected empty stdout on error for {args:?}, got {stdout}"
    );
    assert!(
        !stderr.trim().is_empty(),
        "expected non-empty stderr on error for {args:?}"
    );
}

#[test]
fn help_and_version_flags() {
    for flag in ["--help", "-h"] {
        let stdout = assert_success(&[flag]);
        assert!(stdout.contains("parse"), "help missing parse: {stdout}");
        assert!(stdout.contains("bump"), "help missing bump: {stdout}");
    }

    for flag in ["--version", "-V"] {
        let stdout = assert_success(&[flag]);
        assert_eq!(stdout, "git-semver 0.1.0\n");
    }
}

#[test]
fn parse_valid_inputs() {
    let cases = [
        ("0.0.0", "0.0.0\n"),
        ("1.2.3", "1.2.3\n"),
        ("v1.2.3", "1.2.3\n"),
        ("v1.2.3-alpha.1+build.001", "1.2.3-alpha.1+build.001\n"),
        ("1.0.0-01a", "1.0.0-01a\n"),
        ("1.0.0-0-1", "1.0.0-0-1\n"),
        ("1.0.0-0", "1.0.0-0\n"),
        ("1.0.0+001", "1.0.0+001\n"),
        ("1.0.0+build-1", "1.0.0+build-1\n"),
    ];

    for (input, expected) in cases {
        let stdout = assert_success(&["parse", input]);
        assert_eq!(stdout, expected, "input={input}");
    }
}

#[test]
fn parse_invalid_inputs() {
    let invalid = [
        "01.2.3",
        "1.02.3",
        "1.2.03",
        "1.0.0-01",
        "1.2",
        "1.2.3.4",
        "V1.2.3",
        "vv1.2.3",
        " 1.2.3",
        "1.2.3 ",
        "1.0.0-",
        "1.0.0+",
        "1.0.0-a..b",
        "1.0.0+a..b",
        "1.0.0-alpha_1",
        "1.0.0+build$1",
        "+1.2.3",
        "-1.2.3",
        "18446744073709551616.0.0",
        "1.0.0-18446744073709551616",
    ];

    for input in invalid {
        assert_failure(&["parse", input]);
    }
}

#[test]
fn bump_valid_cases() {
    let cases = [
        ("patch", "1.2.3", "1.2.4\n"),
        ("minor", "1.2.3", "1.3.0\n"),
        ("major", "1.2.3", "2.0.0\n"),
        ("patch", "v0.1.0+build.5", "0.1.1\n"),
        ("patch", "1.2.3-alpha.1+b1", "1.2.3\n"),
        ("patch", "1.2.0-rc.1", "1.2.0\n"),
        ("minor", "1.2.0-alpha.1", "1.2.0\n"),
        ("minor", "1.2.3-alpha.1", "1.3.0\n"),
        ("major", "2.0.0-rc.1", "2.0.0\n"),
        ("major", "1.2.3-alpha.1", "2.0.0\n"),
        ("major", "1.0.1-alpha.1", "2.0.0\n"),
    ];

    for (kind, version, expected) in cases {
        let stdout = assert_success(&["bump", kind, version]);
        assert_eq!(stdout, expected, "kind={kind}, version={version}");
    }
}

#[test]
fn bump_invalid_and_overflow_cases() {
    let cases: &[&[&str]] = &[
        &["bump", "premajor", "1.2.3"],
        &["bump", "PATCH", "1.2.3"],
        &["bump", "patch", "01.2.3"],
        &["bump", "major", "18446744073709551615.0.0"],
        &["bump", "minor", "1.18446744073709551615.0"],
        &["bump", "patch", "1.2.18446744073709551615"],
    ];

    for args in cases {
        assert_failure(args);
    }
}

#[test]
fn cli_argument_validation_errors() {
    let bad_invocations: &[&[&str]] = &[
        &[],
        &["unknown"],
        &["parse"],
        &["bump"],
        &["bump", "patch"],
        &["parse", "1.2.3", "4.5.6"],
        &["bump", "patch", "1.2.3", "extra"],
        &["--help", "extra"],
        &["--version", "extra"],
        &["--unknown"],
        &["parse", "--json", "1.2.3"],
        &["bump", "patch", "1.2.3", "--pre", "rc"],
    ];

    for args in bad_invocations {
        assert_failure(args);
    }
}

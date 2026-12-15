use std::fs;
use std::path::PathBuf;

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel)
}

fn read_checked(rel: &str) -> String {
    let path = repo_path(rel);
    let text = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", path.display()));
    assert!(!text.trim().is_empty(), "{rel} must not be empty");
    let lines = text.lines().count();
    assert!(lines < 500, "{rel} has {lines} lines (must be < 500)");
    text
}

fn assert_contains_all(haystack: &str, needles: &[&str], ctx: &str) {
    for needle in needles {
        assert!(
            haystack.contains(needle),
            "{ctx}: expected to find '{needle}'"
        );
    }
}

#[test]
fn docs_and_license_files_exist_within_line_limit_and_no_install_script() {
    let _readme = read_checked("README.md");
    let _license = read_checked("LICENSE");
    let _self_test = read_checked("tests/docs_and_readme.rs");
    assert!(
        repo_path("docs/RELEASE.md").is_file(),
        "docs/RELEASE.md must exist"
    );
    assert!(
        !repo_path("install.sh").exists(),
        "install.sh must not exist at the repository root"
    );
}

#[test]
fn license_is_verbatim_apache_2_0_with_appendix() {
    let license = read_checked("LICENSE");
    assert_contains_all(
        &license,
        &[
            "Apache License",
            "Version 2.0, January 2004",
            "http://www.apache.org/licenses/",
            "TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION",
            "1. Definitions.",
            "2. Grant of Copyright License.",
            "3. Grant of Patent License.",
            "4. Redistribution.",
            "5. Submission of Contributions.",
            "6. Trademarks.",
            "7. Disclaimer of Warranty.",
            "8. Limitation of Liability.",
            "9. Accepting Warranty or Additional Liability.",
            "END OF TERMS AND CONDITIONS",
            "APPENDIX: How to apply the Apache License to your work.",
            "Licensed under the Apache License, Version 2.0 (the \"License\");",
            "http://www.apache.org/licenses/LICENSE-2.0",
            "WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND",
        ],
        "LICENSE",
    );
}

#[test]
fn readme_documents_direct_install_checksum_verification_and_source_build() {
    let readme = read_checked("README.md");
    assert_contains_all(
        &readme,
        &[
            "<owner>/git-semver",
            "https://github.com/<owner>/git-semver/releases/download/",
            ".tar.gz",
            "SHA256SUMS",
            "grep",
            "sha256sum -c -",
            "shasum -a 256 -c -",
            "tar -xzf",
            "/usr/local/bin",
            "~/.local/bin",
            ".zip",
            "Get-FileHash",
            "git-semver.exe",
            "docs/RELEASE.md",
            "cargo build --release --locked",
            "cargo install --path .",
            "[dependencies]",
            "Cargo.toml",
        ],
        "README.md",
    );

    let lower = readme.to_ascii_lowercase();
    assert!(
        !lower.contains("install.sh"),
        "README.md must not reference 'install.sh'"
    );
    for line in lower.lines() {
        for segment in line.split('|').skip(1) {
            let mut words = segment.split_whitespace();
            let mut cmd = words.next().unwrap_or("");
            if matches!(cmd, "sudo" | "env") {
                cmd = words.next().unwrap_or("");
            }
            assert!(
                !matches!(cmd, "sh" | "bash" | "/bin/sh" | "/bin/bash"),
                "README.md must not pipe commands into a shell: {line}"
            );
        }
    }
}

#[test]
fn readme_documents_cli_subcommands_releases_and_apache_license() {
    let readme = read_checked("README.md");
    assert_contains_all(
        &readme,
        &[
            "git-semver parse",
            "git-semver bump",
            "git-semver current",
            "git-semver next",
            "git-semver tag",
            "git-semver changelog",
            "--json",
            "-h",
            "--help",
            "-V",
            "--version",
            "--dry-run",
            "--pre",
            "--build",
            "develop",
            "main",
            ".github/workflows/release.yml",
            "tools/release.sh",
            "--allow-local-tag",
            "docs/RELEASE.md",
            "Apache License, Version 2.0",
            "LICENSE",
        ],
        "README.md",
    );
}

#[test]
fn cargo_toml_has_empty_dependencies() {
    let cargo_toml = read_checked("Cargo.toml");
    let mut current_section = "";
    let mut saw_dependencies = false;

    for raw_line in cargo_toml.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            current_section = &line[1..line.len() - 1];
            if current_section == "dependencies" {
                saw_dependencies = true;
            }
            continue;
        }
        if matches!(
            current_section,
            "dependencies" | "dev-dependencies" | "build-dependencies"
        ) {
            panic!("Cargo.toml must keep [{current_section}] empty, found: {line}");
        }
    }

    assert!(saw_dependencies, "Cargo.toml must define [dependencies]");
}

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);
const CARGO_TOML: &str =
    "[package]\nname = \"git-semver\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\n";

struct TempDir(PathBuf);

impl TempDir {
    fn new(label: &str) -> Self {
        let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let name = format!("git-semver-rel-{label}-{}-{id}", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::create_dir_all(&path).expect("failed to create temp dir");
        Self(path)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

struct StubEnv {
    dir: TempDir,
    cargo: PathBuf,
    log: PathBuf,
    rustup: String,
}

impl StubEnv {
    fn new(label: &str, fail_cmd: &str, rustup_targets: Option<&[&str]>) -> Self {
        let dir = TempDir::new(label);
        let log = dir.path().join("cargo.log");
        let cargo = dir.path().join("stub-cargo");
        let script = format!(
            "#!/usr/bin/env bash\nset -euo pipefail\nprintf '%s\\n' \"$*\" >> \"{log}\"\ncmd=\"${{1:-}}\"\nif [[ -n \"{fail}\" && \"$cmd\" == \"{fail}\" ]]; then echo \"stub fail $cmd\" >&2; exit 1; fi\nif [[ \"$cmd\" == \"build\" ]]; then\n  target=\"\"; shift\n  while (( $# > 0 )); do\n    case \"$1\" in --target) target=\"${{2:-}}\"; shift 2 ;; --target=*) target=\"${{1#--target=}}\"; shift ;; *) shift ;; esac\n  done\n  if [[ -n \"$target\" ]]; then\n    out=\"$CARGO_TARGET_DIR/$target/release\"; mkdir -p \"$out\"\n    if [[ \"$target\" == *-windows-* ]]; then echo \"MZ\" > \"$out/git-semver.exe\"\n    else printf '#!/usr/bin/env sh\\necho stub\\n' > \"$out/git-semver\"; chmod 0755 \"$out/git-semver\"; fi\n  fi\nfi\n",
            log = log.display(),
            fail = fail_cmd,
        );
        write_exec(&cargo, &script);
        let rustup = match rustup_targets {
            Some(targets) => {
                let p = dir.path().join("stub-rustup");
                let list = targets.join("\n");
                write_exec(
                    &p,
                    &format!("#!/usr/bin/env bash\nset -euo pipefail\n[[ \"${{1:-}} ${{2:-}}\" == \"target list\" ]] && printf '%s\\n' '{list}' || exit 1\n"),
                );
                p.to_string_lossy().into_owned()
            }
            None => String::new(),
        };
        Self {
            dir,
            cargo,
            log,
            rustup,
        }
    }

    fn run(&self, repo: &Path, extra: &[&str], extra_envs: &[(&str, &str)]) -> Output {
        let mut args = vec!["--repo", repo.to_str().unwrap()];
        args.extend_from_slice(extra);
        let mut envs = vec![
            ("CARGO_BIN", self.cargo.to_str().unwrap()),
            ("RUSTUP_BIN", self.rustup.as_str()),
            ("CARGO_TARGET_DIR", self.dir.path().to_str().unwrap()),
        ];
        envs.extend_from_slice(extra_envs);
        run_release(&args, &envs)
    }

    fn run_local(&self, repo: &Path, extra: &[&str]) -> Output {
        let mut args = vec!["--allow-local-tag"];
        args.extend_from_slice(extra);
        self.run(repo, &args, &[])
    }
}

fn git_out(dir: &Path, args: &[&str]) -> String {
    let mut cmd = Command::new("git");
    for k in ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE"] {
        cmd.env_remove(k);
    }
    let out = cmd
        .args(["-C", dir.to_str().unwrap()])
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn init_git_repo(label: &str) -> TempDir {
    let repo = TempDir::new(label);
    let cmds: &[&[&str]] = &[
        &["init", "--initial-branch=main"],
        &["config", "user.name", "Release Tester"],
        &["config", "user.email", "rel@example.com"],
        &["config", "commit.gpgsign", "false"],
        &["config", "tag.gpgsign", "false"],
    ];
    for cmd in cmds {
        git_out(repo.path(), cmd);
    }
    fs::write(repo.path().join(".gitignore"), "dist/\n").unwrap();
    fs::write(repo.path().join("Cargo.toml"), CARGO_TOML).unwrap();
    repo
}

fn init_cargo_repo(label: &str, initial_msg: &str) -> TempDir {
    let repo = init_git_repo(label);
    git_out(repo.path(), &["add", ".gitignore", "Cargo.toml"]);
    git_out(repo.path(), &["commit", "-m", initial_msg]);
    repo
}

fn empty_commit(dir: &Path, msg: &str) {
    git_out(dir, &["commit", "--allow-empty", "-m", msg]);
}

fn list_tags(dir: &Path) -> Vec<String> {
    git_out(dir, &["tag", "--list"])
        .lines()
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .collect()
}

fn host_triple() -> String {
    let out = Command::new("rustc").arg("-vV").output().unwrap();
    assert!(out.status.success());
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|l| l.strip_prefix("host: "))
        .unwrap()
        .trim()
        .to_owned()
}

fn write_exec(path: &Path, body: &str) {
    fs::write(path, body).unwrap();
    let mut perms = fs::metadata(path).unwrap().permissions();
    perms.set_mode(0o755);
    fs::set_permissions(path, perms).unwrap();
}

fn run_release(args: &[&str], envs: &[(&str, &str)]) -> Output {
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tools/release.sh");
    let mut cmd = Command::new(script);
    cmd.args(args)
        .env_remove("CI")
        .env("GIT_SEMVER_BIN", env!("CARGO_BIN_EXE_git-semver"));
    for (k, v) in envs {
        cmd.env(k, v);
    }
    cmd.output().expect("failed to run tools/release.sh")
}

fn assert_ok(out: &Output, ctx: &str) -> String {
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "ok ({ctx}): {stdout} {stderr}");
    stdout
}

fn assert_err(out: &Output, ctx: &str) {
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success(),
        "err ({ctx}): {}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert!(
        stderr.contains("error:"),
        "expected 'error:' ({ctx}): {stderr}"
    );
}

fn verify_sha256sums(dir: &Path) {
    let sums = fs::read_to_string(dir.join("SHA256SUMS")).expect("missing SHA256SUMS");
    let names: Vec<&str> = sums
        .lines()
        .map(|l| l.split("  ").nth(1).unwrap())
        .collect();
    let mut sorted = names.clone();
    sorted.sort();
    assert_eq!(names, sorted, "SHA256SUMS not sorted in byte order: {sums}");
    let out = Command::new("sha256sum")
        .args(["-c", "SHA256SUMS"])
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "sha256sum -c failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn tar_entries(tar_gz: &Path) -> Vec<String> {
    let out = Command::new("tar")
        .args(["-tzf", tar_gz.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(out.status.success());
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_owned)
        .collect()
}

fn le16(d: &[u8], o: usize) -> usize {
    u16::from_le_bytes([d[o], d[o + 1]]) as usize
}

fn zip_entry_names(zip_path: &Path) -> Vec<String> {
    let d = fs::read(zip_path).unwrap();
    let e = (0..=d.len().saturating_sub(22))
        .rev()
        .find(|&i| d[i..i + 4] == [0x50, 0x4b, 0x05, 0x06])
        .unwrap();
    let mut p = u32::from_le_bytes([d[e + 16], d[e + 17], d[e + 18], d[e + 19]]) as usize;
    (0..le16(&d, e + 10))
        .map(|_| {
            assert_eq!(&d[p..p + 4], &[0x50, 0x4b, 0x01, 0x02]);
            let (nl, el, cl) = (le16(&d, p + 28), le16(&d, p + 30), le16(&d, p + 32));
            let name = String::from_utf8_lossy(&d[p + 46..p + 46 + nl]).into_owned();
            p += 46 + nl + el + cl;
            name
        })
        .collect()
}

fn assert_no_side_effects(repo: &Path, stub: Option<&StubEnv>) {
    assert!(list_tags(repo).is_empty(), "expected no tags");
    assert!(!repo.join("dist").exists(), "expected no dist dir");
    if let Some(s) = stub {
        assert!(!s.log.exists(), "expected zero cargo invocations");
    }
}

#[test]
fn help_and_argument_validation() {
    let opts = "--repo --out-dir --pre --build --prefix --lightweight --allow-dirty --allow-local-tag --dry-run --targets";
    for flag in ["--help", "-h"] {
        let out = run_release(&[flag], &[]);
        let stdout = assert_ok(&out, flag);
        assert!(out.stderr.is_empty());
        for opt in opts.split_whitespace() {
            assert!(stdout.contains(opt), "missing {opt}");
        }
    }
    let bad = "--unknown|--dry-run --dry-run|--allow-local-tag --allow-local-tag|positional|\
        --repo|--repo=|--out-dir=|--pre=|--pre --dry-run|--build=|--targets=|\
        --targets a,,b|--targets ,a|--targets a,";
    for case in bad.split('|') {
        let args: Vec<&str> = case.split_whitespace().collect();
        assert_err(&run_release(&args, &[]), case);
    }
}

#[test]
fn local_guardrail_blocks_unflagged_release_and_allows_ci_or_flag() {
    let repo = init_cargo_repo("guardrail", "feat: guarded release");
    let stub = StubEnv::new("guardrail-stub", "", None);

    for envs in [&[][..], &[("CI", "false")][..]] {
        let out = stub.run(repo.path(), &[], envs);
        assert_err(&out, "local guardrail");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("--dry-run") && stderr.contains("--allow-local-tag"));
        assert_no_side_effects(repo.path(), Some(&stub));
    }

    assert_ok(&stub.run(repo.path(), &["--dry-run"], &[]), "local dry-run");
    assert_ok(&stub.run_local(repo.path(), &["--dry-run"]), "dry+flag");
    assert_no_side_effects(repo.path(), Some(&stub));

    assert_ok(&stub.run(repo.path(), &[], &[("CI", "true")]), "CI=true");
    assert_eq!(list_tags(repo.path()), vec!["v0.1.0"]);
    assert!(repo.path().join("dist/v0.1.0/SHA256SUMS").is_file());

    empty_commit(repo.path(), "feat: explicit local release");
    assert_ok(&stub.run_local(repo.path(), &[]), "allow-local-tag");
    assert_eq!(list_tags(repo.path()), vec!["v0.1.0", "v0.2.0"]);
    assert!(repo.path().join("dist/v0.2.0/SHA256SUMS").is_file());
}

#[test]
fn dry_run_plans_release_without_side_effects() {
    let repo = init_cargo_repo("dry-run", "feat(core): initial engine");
    let stub = StubEnv::new("dry-stub", "", None);
    let host = host_triple();
    let stdout = assert_ok(&stub.run(repo.path(), &["--dry-run"], &[]), "dry-run");
    assert!(stdout.contains("Tag: v0.1.0") && stdout.contains("Version: 0.1.0"));
    assert!(stdout.contains(&format!("PLAN {host}")));
    assert!(stdout.contains("SKIP aarch64-apple-darwin (not installed)"));
    assert!(stdout.contains("# Release v0.1.0") && stdout.contains("initial engine"));
    assert_no_side_effects(repo.path(), Some(&stub));
}

#[test]
fn no_bump_and_existing_tag_fail_without_side_effects() {
    let stub = StubEnv::new("nobump-stub", "", None);

    let chore_repo = init_cargo_repo("chore-only", "chore: bootstrap");
    assert_err(&stub.run_local(chore_repo.path(), &[]), "chore-only");
    assert_no_side_effects(chore_repo.path(), None);

    let tagged_repo = init_cargo_repo("tagged", "feat: launch");
    git_out(tagged_repo.path(), &["tag", "v0.1.0"]);
    assert_err(&stub.run_local(tagged_repo.path(), &[]), "tagged");
    assert_eq!(list_tags(tagged_repo.path()), vec!["v0.1.0"]);
    assert!(!tagged_repo.path().join("dist").exists());

    // Pre-existing v0.1.0 on an unreachable orphan branch collides with next computed tag v0.1.0.
    let collide_repo = init_cargo_repo("collide", "feat: one");
    git_out(collide_repo.path(), &["checkout", "--orphan", "other"]);
    empty_commit(collide_repo.path(), "chore: side");
    git_out(collide_repo.path(), &["tag", "v0.1.0"]);
    git_out(collide_repo.path(), &["checkout", "main"]);
    assert_err(&stub.run_local(collide_repo.path(), &[]), "tag collision");
    assert!(!collide_repo.path().join("dist").exists() && !stub.log.exists());
}

#[test]
fn dirty_tree_requires_allow_dirty() {
    let repo = init_cargo_repo("dirty", "feat: base");
    fs::write(repo.path().join("untracked.txt"), "dirty\n").unwrap();
    let stub = StubEnv::new("dirty-stub", "", None);

    assert_err(&stub.run_local(repo.path(), &[]), "dirty");
    assert_no_side_effects(repo.path(), None);

    assert_ok(&stub.run_local(repo.path(), &["--allow-dirty"]), "dirty ok");
    assert_eq!(list_tags(repo.path()), vec!["v0.1.0"]);
    assert!(repo.path().join("dist/v0.1.0/SHA256SUMS").is_file());
}

#[test]
fn verification_and_build_failures_leave_zero_tags_or_artifacts() {
    for fail_step in ["clippy", "test", "build"] {
        let repo = init_cargo_repo(&format!("fail-{fail_step}"), "feat: ship");
        let stub = StubEnv::new(&format!("fail-stub-{fail_step}"), fail_step, None);
        let out = stub.run_local(repo.path(), &[]);
        assert!(!out.status.success(), "{fail_step} must fail");
        assert!(stub.log.exists(), "{fail_step} must reach cargo");
        assert!(list_tags(repo.path()).is_empty() && !repo.path().join("dist/v0.1.0").exists());
    }
}

#[test]
fn full_release_with_sysroot_fallback_and_tag_options() {
    let host = host_triple();
    let repo = init_cargo_repo("full-sysroot", "feat(api): add endpoint");
    empty_commit(repo.path(), "fix(cli): edge case");
    let stub = StubEnv::new("full-stub", "", None);

    let stdout = assert_ok(
        &stub.run(
            repo.path(),
            &[],
            &[("CI", "true"), ("GIT_DIR", "/nonexistent-ambient-git-dir")],
        ),
        "sysroot release",
    );
    assert!(
        stdout.contains(&format!("BUILT {host}"))
            && stdout.contains("SKIP aarch64-apple-darwin (not installed)")
    );
    assert_eq!(list_tags(repo.path()), vec!["v0.1.0"]);
    assert_eq!(git_out(repo.path(), &["cat-file", "-t", "v0.1.0"]), "tag");

    let stage = repo.path().join("dist/v0.1.0");
    let notes = fs::read_to_string(stage.join("RELEASE_NOTES.md")).unwrap();
    assert!(
        notes.starts_with("# Release v0.1.0\n\n")
            && notes.contains("add endpoint")
            && notes.contains("edge case")
    );
    let entries = tar_entries(&stage.join(format!("git-semver-v0.1.0-{host}.tar.gz")));
    assert!(entries.contains(&format!("git-semver-v0.1.0-{host}/git-semver")));
    assert!(entries.contains(&format!("git-semver-v0.1.0-{host}/RELEASE_NOTES.md")));
    verify_sha256sums(&stage);

    empty_commit(repo.path(), "feat: pre-release feature");
    let opts = ["--pre=rc", "--build=b42", "--prefix=", "--lightweight"];
    assert_ok(&stub.run_local(repo.path(), &opts), "pre/build/lightweight");
    let tag = "0.2.0-rc.1+b42";
    assert_eq!(git_out(repo.path(), &["cat-file", "-t", tag]), "commit");
    verify_sha256sums(&repo.path().join("dist").join(tag));
}

#[test]
fn explicit_targets_windows_zip_and_unsafe_paths() {
    let host = host_triple();
    let repo = init_cargo_repo("win-zip", "feat: windows support");
    let stub = StubEnv::new("win-stub", "", Some(&[&host, "x86_64-pc-windows-gnu"]));

    for (args, ctx) in [
        (&["--targets", "aarch64-apple-darwin"][..], "uninstalled"),
        (&["--prefix", "releases/"][..], "unsafe prefix"),
    ] {
        assert_err(&stub.run_local(repo.path(), args), ctx);
    }
    assert!(!stub.log.exists(), "cargo must not run on preflight error");

    let win = ["--targets", "x86_64-pc-windows-gnu"];
    assert_ok(&stub.run_local(repo.path(), &win), "windows zip");
    let stage = repo.path().join("dist/v0.1.0");
    let zip_path = stage.join("git-semver-v0.1.0-x86_64-pc-windows-gnu.zip");
    assert!(zip_path.is_file());
    let names = zip_entry_names(&zip_path);
    assert!(names.contains(&"git-semver-v0.1.0-x86_64-pc-windows-gnu/git-semver.exe".into()));
    assert!(names.contains(&"git-semver-v0.1.0-x86_64-pc-windows-gnu/RELEASE_NOTES.md".into()));
    verify_sha256sums(&stage);

    empty_commit(repo.path(), "feat: next release");
    fs::create_dir_all(repo.path().join("dist/v0.2.0")).unwrap();
    assert_err(&stub.run_local(repo.path(), &win), "existing out dir");
    assert_eq!(list_tags(repo.path()), vec!["v0.1.0"]);
}

#[test]
fn end_to_end_real_host_cargo_build() {
    let host = host_triple();
    let repo = init_git_repo("e2e-real");
    let target_dir = TempDir::new("e2e-target");
    fs::create_dir_all(repo.path().join("src")).unwrap();
    let lock = "# This file is automatically @generated by Cargo.\n# It is not intended for manual editing.\nversion = 4\n\n[[package]]\nname = \"git-semver\"\nversion = \"0.1.0\"\n";
    let main_rs = "fn main() {\n    println!(\"git-semver-e2e-ok\");\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn smoke() {\n        assert_eq!(2 + 2, 4);\n    }\n}\n";
    fs::write(repo.path().join("Cargo.lock"), lock).unwrap();
    fs::write(repo.path().join("src/main.rs"), main_rs).unwrap();
    git_out(repo.path(), &["add", "."]);
    git_out(repo.path(), &["commit", "-m", "feat: real host release"]);

    let repo_str = repo.path().to_str().unwrap();
    let td_str = target_dir.path().to_str().unwrap();
    let envs = [("RUSTUP_BIN", ""), ("CARGO_TARGET_DIR", td_str)];
    let ok_args = ["--repo", repo_str, "--allow-local-tag"];
    assert_ok(&run_release(&ok_args, &envs), "real host e2e");
    assert_eq!(list_tags(repo.path()), vec!["v0.1.0"]);
    assert_eq!(
        fs::read_to_string(repo.path().join("Cargo.toml")).unwrap(),
        CARGO_TOML
    );

    let stage = repo.path().join("dist/v0.1.0");
    verify_sha256sums(&stage);
    let extract_dir = TempDir::new("e2e-extract");
    let archive = stage.join(format!("git-semver-v0.1.0-{host}.tar.gz"));
    let tar_args = [
        "-xzf",
        archive.to_str().unwrap(),
        "-C",
        extract_dir.path().to_str().unwrap(),
    ];
    assert!(Command::new("tar")
        .args(tar_args)
        .output()
        .unwrap()
        .status
        .success());

    let pkg = extract_dir.path().join(format!("git-semver-v0.1.0-{host}"));
    let notes = fs::read_to_string(pkg.join("RELEASE_NOTES.md")).unwrap();
    assert!(notes.contains("real host release"));
    let bin_out = Command::new(pkg.join("git-semver")).output().unwrap();
    assert!(bin_out.status.success());
    assert_eq!(
        String::from_utf8_lossy(&bin_out.stdout),
        "git-semver-e2e-ok\n"
    );
}

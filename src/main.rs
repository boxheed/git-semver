mod commits;
mod git;
mod semver;

use std::path::Path;
use std::process::ExitCode;

use semver::{parse_build, parse_prerelease, BumpKind, BumpOptions, Version};

const USAGE: &str = "\
Usage: git-semver <COMMAND>

Commands:
  current [--repo <path>]            Print highest reachable SemVer 2.0.0 tag (or 0.0.0)
  next [--repo <path>] [--pre <id>] [--build <meta>]
                                     Compute next SemVer 2.0.0 version from commits
  tag [--repo <path>] [--pre <id>] [--build <meta>] [--prefix <str>] [--lightweight] [--allow-dirty] [--dry-run]
                                     Create local Git tag for the next SemVer 2.0.0 version
  parse <version>                    Validate and print canonical SemVer 2.0.0 version
  bump <major|minor|patch> <version> [--pre <id>] [--build <meta>]
                                     Compute next bumped SemVer 2.0.0 version

Options:
  -h, --help                         Print help information
  -V, --version                      Print version information";

struct NextArgs<'a> {
    repo: &'a Path,
    options: BumpOptions,
}

struct TagArgs<'a> {
    repo: &'a Path,
    options: BumpOptions,
    prefix: &'a str,
    lightweight: bool,
    allow_dirty: bool,
    dry_run: bool,
}

struct BumpArgs<'a> {
    kind: &'a str,
    version: &'a str,
    options: BumpOptions,
}

struct FlagSpec {
    flag: &'static str,
    eq_prefix: &'static str,
    reject_leading_dash_space: bool,
    allow_empty: bool,
}

const REPO_FLAG: FlagSpec = FlagSpec {
    flag: "--repo",
    eq_prefix: "--repo=",
    reject_leading_dash_space: false,
    allow_empty: false,
};
const PRE_FLAG: FlagSpec = FlagSpec {
    flag: "--pre",
    eq_prefix: "--pre=",
    reject_leading_dash_space: true,
    allow_empty: false,
};
const BUILD_FLAG: FlagSpec = FlagSpec {
    flag: "--build",
    eq_prefix: "--build=",
    reject_leading_dash_space: true,
    allow_empty: false,
};
const PREFIX_FLAG: FlagSpec = FlagSpec {
    flag: "--prefix",
    eq_prefix: "--prefix=",
    reject_leading_dash_space: true,
    allow_empty: true,
};

fn collect_args() -> Result<Vec<String>, String> {
    std::env::args_os()
        .skip(1)
        .map(|arg| {
            arg.into_string()
                .map_err(|_| String::from("argument is not valid UTF-8"))
        })
        .collect()
}

fn find_unexpected_flag(args: &[String]) -> Option<&str> {
    args.iter()
        .find(|arg| arg.starts_with("--"))
        .map(String::as_str)
}

fn parse_flag_value<'a>(
    spec: &FlagSpec,
    arg: &'a str,
    cmd: &str,
    already_set: bool,
    iter: &mut std::slice::Iter<'a, String>,
) -> Result<Option<&'a str>, String> {
    let flag = spec.flag;
    if arg == flag {
        if already_set {
            return Err(format!("duplicate '{flag}' flag for '{cmd}'"));
        }
        let Some(value) = iter.next() else {
            return Err(format!("missing value for '{flag}'"));
        };
        if spec.reject_leading_dash_space && value.starts_with('-') {
            return Err(format!("missing value for '{flag}'"));
        }
        if !spec.allow_empty && value.is_empty() {
            return Err(format!("value for '{flag}' must not be empty"));
        }
        Ok(Some(value.as_str()))
    } else if let Some(value) = arg.strip_prefix(spec.eq_prefix) {
        if already_set {
            return Err(format!("duplicate '{flag}' flag for '{cmd}'"));
        }
        if !spec.allow_empty && value.is_empty() {
            return Err(format!("value for '{flag}' must not be empty"));
        }
        Ok(Some(value))
    } else {
        Ok(None)
    }
}

fn parse_bool_flag(
    arg: &str,
    flag: &str,
    cmd: &str,
    already_set: &mut bool,
) -> Result<bool, String> {
    if arg != flag {
        return Ok(false);
    }
    if *already_set {
        return Err(format!("duplicate '{flag}' flag for '{cmd}'"));
    }
    *already_set = true;
    Ok(true)
}

fn try_parse_bump_option<'a>(
    arg: &'a str,
    cmd: &str,
    options: &mut BumpOptions,
    iter: &mut std::slice::Iter<'a, String>,
) -> Result<bool, String> {
    if let Some(raw_pre) = parse_flag_value(&PRE_FLAG, arg, cmd, options.pre.is_some(), iter)? {
        let parsed = parse_prerelease(raw_pre)
            .map_err(|e| format!("invalid '--pre' value '{raw_pre}': {e}"))?;
        options.pre = Some(parsed);
        return Ok(true);
    }

    if let Some(raw_build) = parse_flag_value(&BUILD_FLAG, arg, cmd, options.build.is_some(), iter)?
    {
        let parsed = parse_build(raw_build)
            .map_err(|e| format!("invalid '--build' value '{raw_build}': {e}"))?;
        options.build = Some(parsed);
        return Ok(true);
    }

    Ok(false)
}

fn parse_repo_arg<'a>(cmd: &str, args: &'a [String]) -> Result<&'a Path, String> {
    let mut repo: Option<&str> = None;
    let mut iter = args.iter();

    while let Some(arg) = iter.next() {
        if let Some(value) = parse_flag_value(&REPO_FLAG, arg, cmd, repo.is_some(), &mut iter)? {
            repo = Some(value);
        } else if arg.starts_with('-') {
            return Err(format!("unexpected flag '{arg}'"));
        } else {
            return Err(format!("unexpected argument '{arg}' for '{cmd}'"));
        }
    }

    Ok(Path::new(repo.unwrap_or(".")))
}

fn parse_next_args(args: &[String]) -> Result<NextArgs<'_>, String> {
    let mut repo: Option<&str> = None;
    let mut options = BumpOptions::default();
    let mut iter = args.iter();

    while let Some(arg) = iter.next() {
        if let Some(value) = parse_flag_value(&REPO_FLAG, arg, "next", repo.is_some(), &mut iter)? {
            repo = Some(value);
        } else if try_parse_bump_option(arg, "next", &mut options, &mut iter)? {
            continue;
        } else if arg.starts_with('-') {
            return Err(format!("unexpected flag '{arg}'"));
        } else {
            return Err(format!("unexpected argument '{arg}' for 'next'"));
        }
    }

    Ok(NextArgs {
        repo: Path::new(repo.unwrap_or(".")),
        options,
    })
}

fn parse_tag_args(args: &[String]) -> Result<TagArgs<'_>, String> {
    let mut repo: Option<&str> = None;
    let mut options = BumpOptions::default();
    let mut prefix: Option<&str> = None;
    let mut lightweight = false;
    let mut allow_dirty = false;
    let mut dry_run = false;
    let mut iter = args.iter();

    while let Some(arg) = iter.next() {
        if let Some(value) = parse_flag_value(&REPO_FLAG, arg, "tag", repo.is_some(), &mut iter)? {
            repo = Some(value);
        } else if try_parse_bump_option(arg, "tag", &mut options, &mut iter)? {
            continue;
        } else if let Some(value) =
            parse_flag_value(&PREFIX_FLAG, arg, "tag", prefix.is_some(), &mut iter)?
        {
            prefix = Some(value);
        } else if parse_bool_flag(arg, "--lightweight", "tag", &mut lightweight)?
            || parse_bool_flag(arg, "--allow-dirty", "tag", &mut allow_dirty)?
            || parse_bool_flag(arg, "--dry-run", "tag", &mut dry_run)?
        {
            continue;
        } else if arg.starts_with('-') {
            return Err(format!("unexpected flag '{arg}'"));
        } else {
            return Err(format!("unexpected argument '{arg}' for 'tag'"));
        }
    }

    Ok(TagArgs {
        repo: Path::new(repo.unwrap_or(".")),
        options,
        prefix: prefix.unwrap_or("v"),
        lightweight,
        allow_dirty,
        dry_run,
    })
}

fn parse_bump_args(args: &[String]) -> Result<BumpArgs<'_>, String> {
    let mut options = BumpOptions::default();
    let mut positionals: Vec<&str> = Vec::new();
    let mut iter = args.iter();

    while let Some(arg) = iter.next() {
        if try_parse_bump_option(arg, "bump", &mut options, &mut iter)? {
            continue;
        } else if arg.starts_with('-') {
            return Err(format!("unexpected flag '{arg}'"));
        } else {
            positionals.push(arg.as_str());
        }
    }

    match positionals.as_slice() {
        [] => Err(String::from(
            "missing required arguments <major|minor|patch> <version> for 'bump'",
        )),
        [_] => Err(String::from(
            "missing required argument <version> for 'bump'",
        )),
        [kind, version] => Ok(BumpArgs {
            kind,
            version,
            options,
        }),
        _ => Err(String::from(
            "too many arguments for 'bump': expected <major|minor|patch> <version>",
        )),
    }
}

fn run(args: &[String]) -> Result<String, String> {
    match args {
        [] => Err(String::from(
            "missing command; run 'git-semver --help' for usage",
        )),
        [flag] if matches!(flag.as_str(), "--help" | "-h") => Ok(USAGE.to_owned()),
        [flag] if matches!(flag.as_str(), "--version" | "-V") => {
            Ok(format!("git-semver {}", env!("CARGO_PKG_VERSION")))
        }
        [cmd, rest @ ..] if cmd == "current" => {
            let repo = parse_repo_arg("current", rest)?;
            let version = git::current_version(repo).map_err(|e| e.to_string())?;
            Ok(version.to_string())
        }
        [cmd, rest @ ..] if cmd == "next" => {
            let parsed = parse_next_args(rest)?;
            let ctx = git::release_context(parsed.repo).map_err(|e| e.to_string())?;
            let next = match commits::highest_bump(&ctx.commits) {
                Some(kind) => ctx
                    .current_version
                    .bump_with_options(kind, &parsed.options)
                    .map_err(|e| e.to_string())?,
                None => ctx.current_version,
            };
            Ok(next.to_string())
        }
        [cmd, rest @ ..] if cmd == "tag" => {
            let parsed = parse_tag_args(rest)?;
            let options = git::TagOptions {
                bump: parsed.options,
                prefix: parsed.prefix,
                lightweight: parsed.lightweight,
                allow_dirty: parsed.allow_dirty,
                dry_run: parsed.dry_run,
            };
            git::create_tag(parsed.repo, &options).map_err(|e| e.to_string())
        }
        [cmd, version] if cmd == "parse" => {
            if version.starts_with("--") {
                return Err(format!("unexpected flag '{version}'"));
            }
            let parsed = Version::parse(version).map_err(|e| e.to_string())?;
            Ok(parsed.to_string())
        }
        [cmd] if cmd == "parse" => Err(String::from(
            "missing required argument <version> for 'parse'",
        )),
        [cmd, rest @ ..] if cmd == "parse" => {
            if let Some(flag) = find_unexpected_flag(rest) {
                return Err(format!("unexpected flag '{flag}'"));
            }
            Err(String::from(
                "too many arguments for 'parse': expected <version>",
            ))
        }
        [cmd, rest @ ..] if cmd == "bump" => {
            let parsed = parse_bump_args(rest)?;
            let kind: BumpKind = parsed.kind.parse().map_err(|e| format!("{e}"))?;
            let version = Version::parse(parsed.version).map_err(|e| e.to_string())?;
            let bumped = version
                .bump_with_options(kind, &parsed.options)
                .map_err(|e| e.to_string())?;
            Ok(bumped.to_string())
        }
        [flag, ..] if flag.starts_with('-') => {
            if matches!(flag.as_str(), "--help" | "-h" | "--version" | "-V") {
                Err(format!("unexpected extra argument after '{flag}'"))
            } else {
                Err(format!(
                    "unexpected flag '{flag}'; run 'git-semver --help' for usage"
                ))
            }
        }
        [cmd, ..] => Err(format!(
            "unknown subcommand '{cmd}'; run 'git-semver --help' for usage"
        )),
    }
}

fn main() -> ExitCode {
    let result = collect_args().and_then(|args| run(&args));
    match result {
        Ok(output) => {
            println!("{output}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

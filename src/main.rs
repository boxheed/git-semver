mod changelog;
mod commits;
mod git;
mod json;
mod semver;

use std::path::Path;
use std::process::ExitCode;

use changelog::Changelog;
use semver::{parse_build, parse_prerelease, BumpKind, BumpOptions, Version};

const USAGE: &str = "\
Usage: git-semver <COMMAND>

Commands:
  current [--repo <path>] [--json]   Print highest reachable SemVer 2.0.0 tag (or 0.0.0)
  next [--repo <path>] [--pre <id>] [--build <meta>] [--json]
                                     Compute next SemVer 2.0.0 version from commits
  tag [--repo <path>] [--pre <id>] [--build <meta>] [--prefix <str>] [--lightweight] [--allow-dirty] [--dry-run] [--json]
                                     Create local Git tag for the next SemVer 2.0.0 version
  changelog [--repo <path>] [--from <ref>] [--to <ref>] [--json]
                                     Generate Conventional Commits changelog
  parse <version> [--json]           Validate and print canonical SemVer 2.0.0 version
  bump <major|minor|patch> <version> [--pre <id>] [--build <meta>] [--json]
                                     Compute next bumped SemVer 2.0.0 version

Options:
  -h, --help                         Print help information
  -V, --version                      Print version information";

enum CliOutput {
    Line(String),
    Raw(String),
}

struct NextArgs<'a> {
    repo: &'a Path,
    options: BumpOptions,
    json: bool,
}

struct TagArgs<'a> {
    repo: &'a Path,
    options: BumpOptions,
    prefix: &'a str,
    lightweight: bool,
    allow_dirty: bool,
    dry_run: bool,
    json: bool,
}

struct ChangelogArgs<'a> {
    repo: &'a Path,
    from: Option<&'a str>,
    to: Option<&'a str>,
    json: bool,
}

struct BumpArgs<'a> {
    kind: &'a str,
    version: &'a str,
    options: BumpOptions,
    json: bool,
}

struct FlagSpec {
    flag: &'static str,
    eq_prefix: &'static str,
    reject_leading_dash_space: bool,
    allow_empty: bool,
}

const fn spec(
    flag: &'static str,
    eq_prefix: &'static str,
    reject_leading_dash_space: bool,
    allow_empty: bool,
) -> FlagSpec {
    FlagSpec {
        flag,
        eq_prefix,
        reject_leading_dash_space,
        allow_empty,
    }
}

const REPO_FLAG: FlagSpec = spec("--repo", "--repo=", false, false);
const PRE_FLAG: FlagSpec = spec("--pre", "--pre=", true, false);
const BUILD_FLAG: FlagSpec = spec("--build", "--build=", true, false);
const PREFIX_FLAG: FlagSpec = spec("--prefix", "--prefix=", true, true);
const FROM_FLAG: FlagSpec = spec("--from", "--from=", true, false);
const TO_FLAG: FlagSpec = spec("--to", "--to=", true, false);

fn collect_args() -> Result<Vec<String>, String> {
    std::env::args_os()
        .skip(1)
        .map(|arg| {
            arg.into_string()
                .map_err(|_| String::from("argument is not valid UTF-8"))
        })
        .collect()
}

fn unexpected_token(arg: &str, cmd: &str) -> String {
    if arg.starts_with('-') {
        format!("unexpected flag '{arg}'")
    } else {
        format!("unexpected argument '{arg}' for '{cmd}'")
    }
}

fn parse_flag_value<'a>(
    spec: &FlagSpec,
    arg: &'a str,
    cmd: &str,
    already_set: bool,
    iter: &mut std::slice::Iter<'a, String>,
) -> Result<Option<&'a str>, String> {
    let flag = spec.flag;
    let value = if arg == flag {
        let Some(v) = iter.next() else {
            return Err(format!("missing value for '{flag}'"));
        };
        if spec.reject_leading_dash_space && v.starts_with('-') {
            return Err(format!("missing value for '{flag}'"));
        }
        v.as_str()
    } else if let Some(v) = arg.strip_prefix(spec.eq_prefix) {
        v
    } else {
        return Ok(None);
    };
    if already_set {
        return Err(format!("duplicate '{flag}' flag for '{cmd}'"));
    }
    if !spec.allow_empty && value.is_empty() {
        return Err(format!("value for '{flag}' must not be empty"));
    }
    Ok(Some(value))
}

fn parse_opt_flag<'a>(
    spec: &FlagSpec,
    arg: &'a str,
    cmd: &str,
    slot: &mut Option<&'a str>,
    iter: &mut std::slice::Iter<'a, String>,
) -> Result<bool, String> {
    let Some(value) = parse_flag_value(spec, arg, cmd, slot.is_some(), iter)? else {
        return Ok(false);
    };
    *slot = Some(value);
    Ok(true)
}

fn parse_ref_flag<'a>(
    spec: &FlagSpec,
    arg: &'a str,
    slot: &mut Option<&'a str>,
    iter: &mut std::slice::Iter<'a, String>,
) -> Result<bool, String> {
    let Some(value) = parse_flag_value(spec, arg, "changelog", slot.is_some(), iter)? else {
        return Ok(false);
    };
    if value.starts_with('-') || value.contains('\0') {
        return Err(format!("invalid ref '{value}' for '{}'", spec.flag));
    }
    *slot = Some(value);
    Ok(true)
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

fn parse_current_args(args: &[String]) -> Result<(&Path, bool), String> {
    let mut repo: Option<&str> = None;
    let mut json = false;
    let mut iter = args.iter();

    while let Some(arg) = iter.next() {
        if parse_opt_flag(&REPO_FLAG, arg, "current", &mut repo, &mut iter)?
            || parse_bool_flag(arg, "--json", "current", &mut json)?
        {
            continue;
        }
        return Err(unexpected_token(arg, "current"));
    }

    Ok((Path::new(repo.unwrap_or(".")), json))
}

fn parse_next_args(args: &[String]) -> Result<NextArgs<'_>, String> {
    let mut repo: Option<&str> = None;
    let mut options = BumpOptions::default();
    let mut json = false;
    let mut iter = args.iter();

    while let Some(arg) = iter.next() {
        if parse_opt_flag(&REPO_FLAG, arg, "next", &mut repo, &mut iter)?
            || try_parse_bump_option(arg, "next", &mut options, &mut iter)?
            || parse_bool_flag(arg, "--json", "next", &mut json)?
        {
            continue;
        }
        return Err(unexpected_token(arg, "next"));
    }

    Ok(NextArgs {
        repo: Path::new(repo.unwrap_or(".")),
        options,
        json,
    })
}

fn parse_tag_args(args: &[String]) -> Result<TagArgs<'_>, String> {
    let mut repo: Option<&str> = None;
    let mut options = BumpOptions::default();
    let mut prefix: Option<&str> = None;
    let mut lightweight = false;
    let mut allow_dirty = false;
    let mut dry_run = false;
    let mut json = false;
    let mut iter = args.iter();

    while let Some(arg) = iter.next() {
        if parse_opt_flag(&REPO_FLAG, arg, "tag", &mut repo, &mut iter)?
            || try_parse_bump_option(arg, "tag", &mut options, &mut iter)?
            || parse_opt_flag(&PREFIX_FLAG, arg, "tag", &mut prefix, &mut iter)?
            || parse_bool_flag(arg, "--lightweight", "tag", &mut lightweight)?
            || parse_bool_flag(arg, "--allow-dirty", "tag", &mut allow_dirty)?
            || parse_bool_flag(arg, "--dry-run", "tag", &mut dry_run)?
            || parse_bool_flag(arg, "--json", "tag", &mut json)?
        {
            continue;
        }
        return Err(unexpected_token(arg, "tag"));
    }

    Ok(TagArgs {
        repo: Path::new(repo.unwrap_or(".")),
        options,
        prefix: prefix.unwrap_or("v"),
        lightweight,
        allow_dirty,
        dry_run,
        json,
    })
}

fn parse_changelog_args(args: &[String]) -> Result<ChangelogArgs<'_>, String> {
    let mut repo: Option<&str> = None;
    let mut from: Option<&str> = None;
    let mut to: Option<&str> = None;
    let mut json = false;
    let mut iter = args.iter();

    while let Some(arg) = iter.next() {
        if parse_opt_flag(&REPO_FLAG, arg, "changelog", &mut repo, &mut iter)?
            || parse_ref_flag(&FROM_FLAG, arg, &mut from, &mut iter)?
            || parse_ref_flag(&TO_FLAG, arg, &mut to, &mut iter)?
            || parse_bool_flag(arg, "--json", "changelog", &mut json)?
        {
            continue;
        }
        return Err(unexpected_token(arg, "changelog"));
    }

    Ok(ChangelogArgs {
        repo: Path::new(repo.unwrap_or(".")),
        from,
        to,
        json,
    })
}

fn parse_parse_args(args: &[String]) -> Result<(&str, bool), String> {
    let mut json = false;
    let mut positionals: Vec<&str> = Vec::new();

    for arg in args {
        if parse_bool_flag(arg, "--json", "parse", &mut json)? {
            continue;
        } else if arg.starts_with('-') {
            return Err(format!("unexpected flag '{arg}'"));
        } else {
            positionals.push(arg.as_str());
        }
    }

    match positionals.as_slice() {
        [] => Err(String::from(
            "missing required argument <version> for 'parse'",
        )),
        [version] => Ok((version, json)),
        _ => Err(String::from(
            "too many arguments for 'parse': expected <version>",
        )),
    }
}

fn parse_bump_args(args: &[String]) -> Result<BumpArgs<'_>, String> {
    let mut options = BumpOptions::default();
    let mut json = false;
    let mut positionals: Vec<&str> = Vec::new();
    let mut iter = args.iter();

    while let Some(arg) = iter.next() {
        if try_parse_bump_option(arg, "bump", &mut options, &mut iter)?
            || parse_bool_flag(arg, "--json", "bump", &mut json)?
        {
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
            json,
        }),
        _ => Err(String::from(
            "too many arguments for 'bump': expected <major|minor|patch> <version>",
        )),
    }
}

fn run(args: &[String]) -> Result<CliOutput, String> {
    match args {
        [] => Err(String::from(
            "missing command; run 'git-semver --help' for usage",
        )),
        [flag] if matches!(flag.as_str(), "--help" | "-h") => Ok(CliOutput::Line(USAGE.to_owned())),
        [flag] if matches!(flag.as_str(), "--version" | "-V") => Ok(CliOutput::Line(format!(
            "git-semver {}",
            env!("CARGO_PKG_VERSION")
        ))),
        [cmd, rest @ ..] if cmd == "current" => {
            let (repo, use_json) = parse_current_args(rest)?;
            let version = git::current_version(repo).map_err(|e| e.to_string())?;
            let out = if use_json {
                json::render_current(&version)
            } else {
                version.to_string()
            };
            Ok(CliOutput::Line(out))
        }
        [cmd, rest @ ..] if cmd == "next" => {
            let parsed = parse_next_args(rest)?;
            let ctx = git::release_context(parsed.repo).map_err(|e| e.to_string())?;
            let bump = commits::highest_bump(&ctx.commits);
            let next = match bump {
                Some(kind) => ctx
                    .current_version
                    .bump_with_options(kind, &parsed.options)
                    .map_err(|e| e.to_string())?,
                None => ctx.current_version.clone(),
            };
            let out = if parsed.json {
                json::render_next(&ctx.current_version, &next, bump)
            } else {
                next.to_string()
            };
            Ok(CliOutput::Line(out))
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
            let res = git::create_tag(parsed.repo, &options).map_err(|e| e.to_string())?;
            let out = if parsed.json {
                json::render_tag(&res)
            } else {
                res.tag
            };
            Ok(CliOutput::Line(out))
        }
        [cmd, rest @ ..] if cmd == "changelog" => {
            let parsed = parse_changelog_args(rest)?;
            let ctx = git::changelog_context(parsed.repo, parsed.from, parsed.to)
                .map_err(|e| e.to_string())?;
            let cl = Changelog::from_context(ctx);
            if parsed.json {
                Ok(CliOutput::Line(json::render_changelog(&cl)))
            } else {
                Ok(CliOutput::Raw(cl.render_markdown()))
            }
        }
        [cmd, rest @ ..] if cmd == "parse" => {
            let (raw, use_json) = parse_parse_args(rest)?;
            let version = Version::parse(raw).map_err(|e| e.to_string())?;
            let out = if use_json {
                json::render_parse(&version)
            } else {
                version.to_string()
            };
            Ok(CliOutput::Line(out))
        }
        [cmd, rest @ ..] if cmd == "bump" => {
            let parsed = parse_bump_args(rest)?;
            let kind: BumpKind = parsed.kind.parse().map_err(|e| format!("{e}"))?;
            let version = Version::parse(parsed.version).map_err(|e| e.to_string())?;
            let bumped = version
                .bump_with_options(kind, &parsed.options)
                .map_err(|e| e.to_string())?;
            let out = if parsed.json {
                json::render_bump(&bumped, kind)
            } else {
                bumped.to_string()
            };
            Ok(CliOutput::Line(out))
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
        Ok(CliOutput::Line(output)) => {
            println!("{output}");
            ExitCode::SUCCESS
        }
        Ok(CliOutput::Raw(output)) => {
            print!("{output}");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

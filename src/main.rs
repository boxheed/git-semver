mod semver;

use std::process::ExitCode;

use semver::{BumpKind, Version};

const USAGE: &str = "\
Usage: git-semver <COMMAND>

Commands:
  parse <version>                    Validate and print canonical SemVer 2.0.0 version
  bump <major|minor|patch> <version> Compute next bumped SemVer 2.0.0 version

Options:
  -h, --help                         Print help information
  -V, --version                      Print version information";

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

fn run(args: &[String]) -> Result<String, String> {
    match args {
        [] => Err(String::from(
            "missing command; run 'git-semver --help' for usage",
        )),
        [flag] if matches!(flag.as_str(), "--help" | "-h") => Ok(USAGE.to_owned()),
        [flag] if matches!(flag.as_str(), "--version" | "-V") => {
            Ok(format!("git-semver {}", env!("CARGO_PKG_VERSION")))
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
        [cmd, kind_str, version_str] if cmd == "bump" => {
            if kind_str.starts_with("--") {
                return Err(format!("unexpected flag '{kind_str}'"));
            }
            if version_str.starts_with("--") {
                return Err(format!("unexpected flag '{version_str}'"));
            }
            let kind: BumpKind = kind_str.parse().map_err(|e| format!("{e}"))?;
            let version = Version::parse(version_str).map_err(|e| e.to_string())?;
            let bumped = version.bump(kind).map_err(|e| e.to_string())?;
            Ok(bumped.to_string())
        }
        [cmd] if cmd == "bump" => Err(String::from(
            "missing required arguments <major|minor|patch> <version> for 'bump'",
        )),
        [cmd, arg] if cmd == "bump" => {
            if arg.starts_with('-') {
                return Err(format!("unexpected flag '{arg}'"));
            }
            Err(String::from(
                "missing required argument <version> for 'bump'",
            ))
        }
        [cmd, rest @ ..] if cmd == "bump" => {
            if let Some(flag) = find_unexpected_flag(rest) {
                return Err(format!("unexpected flag '{flag}'"));
            }
            Err(String::from(
                "too many arguments for 'bump': expected <major|minor|patch> <version>",
            ))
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

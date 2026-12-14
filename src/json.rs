use std::fmt::Write;

use crate::changelog::{Changelog, ChangelogEntry};
use crate::git::TagResult;
use crate::semver::{BumpKind, Version};

fn write_json_string(out: &mut String, s: &str) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{0008}' => out.push_str("\\b"),
            '\u{000C}' => out.push_str("\\f"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn write_opt_str(out: &mut String, value: Option<&str>) {
    match value {
        Some(s) => write_json_string(out, s),
        None => out.push_str("null"),
    }
}

fn write_bool(out: &mut String, value: bool) {
    out.push_str(if value { "true" } else { "false" });
}

fn format_prerelease(version: &Version) -> Option<String> {
    if version.pre.is_empty() {
        None
    } else {
        Some(
            version
                .pre
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("."),
        )
    }
}

fn format_build(version: &Version) -> Option<String> {
    if version.build.is_empty() {
        None
    } else {
        Some(version.build.join("."))
    }
}

fn bump_kind_str(kind: BumpKind) -> &'static str {
    match kind {
        BumpKind::Major => "major",
        BumpKind::Minor => "minor",
        BumpKind::Patch => "patch",
    }
}

/// Renders `git-semver parse --json` output as compact single-line JSON.
pub fn render_parse(version: &Version) -> String {
    let canonical = version.to_string();
    let pre = format_prerelease(version);
    let build = format_build(version);

    let mut out = String::new();
    out.push_str("{\"version\":");
    write_json_string(&mut out, &canonical);
    let _ = write!(
        out,
        ",\"major\":{},\"minor\":{},\"patch\":{},\"prerelease\":",
        version.major, version.minor, version.patch
    );
    write_opt_str(&mut out, pre.as_deref());
    out.push_str(",\"build\":");
    write_opt_str(&mut out, build.as_deref());
    out.push('}');
    out
}

/// Renders `git-semver bump --json` output as compact single-line JSON.
pub fn render_bump(version: &Version, kind: BumpKind) -> String {
    let canonical = version.to_string();
    let pre = format_prerelease(version);
    let build = format_build(version);

    let mut out = String::new();
    out.push_str("{\"version\":");
    write_json_string(&mut out, &canonical);
    out.push_str(",\"bump\":");
    write_json_string(&mut out, bump_kind_str(kind));
    out.push_str(",\"prerelease\":");
    write_opt_str(&mut out, pre.as_deref());
    out.push_str(",\"build\":");
    write_opt_str(&mut out, build.as_deref());
    out.push('}');
    out
}

/// Renders `git-semver current --json` output as compact single-line JSON.
pub fn render_current(version: &Version) -> String {
    let canonical = version.to_string();
    let mut out = String::new();
    out.push_str("{\"version\":");
    write_json_string(&mut out, &canonical);
    out.push('}');
    out
}

/// Renders `git-semver next --json` output as compact single-line JSON.
pub fn render_next(current: &Version, next: &Version, bump: Option<BumpKind>) -> String {
    let current_str = current.to_string();
    let next_str = next.to_string();

    let mut out = String::new();
    out.push_str("{\"current\":");
    write_json_string(&mut out, &current_str);
    out.push_str(",\"next\":");
    write_json_string(&mut out, &next_str);
    out.push_str(",\"bump\":");
    write_opt_str(&mut out, bump.map(bump_kind_str));
    out.push('}');
    out
}

/// Renders `git-semver tag --json` output as compact single-line JSON.
pub fn render_tag(result: &TagResult) -> String {
    let version_str = result.version.to_string();
    let kind = if result.lightweight {
        "lightweight"
    } else {
        "annotated"
    };

    let mut out = String::new();
    out.push_str("{\"tag\":");
    write_json_string(&mut out, &result.tag);
    out.push_str(",\"version\":");
    write_json_string(&mut out, &version_str);
    out.push_str(",\"dry_run\":");
    write_bool(&mut out, result.dry_run);
    out.push_str(",\"kind\":");
    write_json_string(&mut out, kind);
    out.push('}');
    out
}

fn write_changelog_entries(out: &mut String, entries: &[ChangelogEntry]) {
    out.push('[');
    for (idx, entry) in entries.iter().enumerate() {
        if idx > 0 {
            out.push(',');
        }
        out.push_str("{\"hash\":");
        write_json_string(out, &entry.hash);
        out.push_str(",\"scope\":");
        write_opt_str(out, entry.scope.as_deref());
        out.push_str(",\"description\":");
        write_json_string(out, &entry.description);
        out.push('}');
    }
    out.push(']');
}

/// Renders `git-semver changelog --json` output as compact single-line JSON.
pub fn render_changelog(changelog: &Changelog) -> String {
    let mut out = String::new();
    out.push_str("{\"from\":");
    write_opt_str(&mut out, changelog.from.as_deref());
    out.push_str(",\"to\":");
    write_json_string(&mut out, &changelog.to);
    out.push_str(",\"breaking\":");
    write_changelog_entries(&mut out, &changelog.breaking);
    out.push_str(",\"features\":");
    write_changelog_entries(&mut out, &changelog.features);
    out.push_str(",\"fixes\":");
    write_changelog_entries(&mut out, &changelog.fixes);
    out.push('}');
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::semver::BumpOptions;

    #[test]
    fn json_string_escaping_handles_rfc8259_controls_and_unicode() {
        let mut out = String::new();
        let input = "\"\\\u{0008}\u{000C}\n\r\t\u{0000}\u{0001}\u{001F}é🚀";
        write_json_string(&mut out, input);
        assert_eq!(out, r#""\"\\\b\f\n\r\t\u0000\u0001\u001fé🚀""#);

        for byte in 0u8..=0x1f {
            let mut single = String::new();
            let ch = char::from(byte);
            let s = ch.to_string();
            write_json_string(&mut single, &s);
            let expected = match byte {
                0x08 => String::from(r#""\b""#),
                0x09 => String::from(r#""\t""#),
                0x0a => String::from(r#""\n""#),
                0x0c => String::from(r#""\f""#),
                0x0d => String::from(r#""\r""#),
                other => format!(r#""\u{other:04x}""#),
            };
            assert_eq!(single, expected);
        }
    }

    #[test]
    fn renders_parse_bump_current_next_tag_and_changelog_schemas() {
        let parsed = Version::parse("v1.2.3-alpha.1+build.42").unwrap();
        assert_eq!(
            render_parse(&parsed),
            r#"{"version":"1.2.3-alpha.1+build.42","major":1,"minor":2,"patch":3,"prerelease":"alpha.1","build":"build.42"}"#
        );

        let max_ver = Version::parse("18446744073709551615.0.0").unwrap();
        assert_eq!(
            render_parse(&max_ver),
            r#"{"version":"18446744073709551615.0.0","major":18446744073709551615,"minor":0,"patch":0,"prerelease":null,"build":null}"#
        );

        let bumped = Version::parse("1.2.3")
            .unwrap()
            .bump_with_options(
                BumpKind::Minor,
                &BumpOptions {
                    pre: Some(crate::semver::parse_prerelease("rc").unwrap()),
                    build: Some(crate::semver::parse_build("build.7").unwrap()),
                },
            )
            .unwrap();
        assert_eq!(
            render_bump(&bumped, BumpKind::Minor),
            r#"{"version":"1.3.0-rc.1+build.7","bump":"minor","prerelease":"rc.1","build":"build.7"}"#
        );

        let plain_bump = Version::parse("1.0.0")
            .unwrap()
            .bump(BumpKind::Major)
            .unwrap();
        assert_eq!(
            render_bump(&plain_bump, BumpKind::Major),
            r#"{"version":"2.0.0","bump":"major","prerelease":null,"build":null}"#
        );

        let current = Version::parse("1.2.3").unwrap();
        assert_eq!(render_current(&current), r#"{"version":"1.2.3"}"#);

        let next_ver = Version::parse("1.3.0").unwrap();
        assert_eq!(
            render_next(&current, &next_ver, Some(BumpKind::Minor)),
            r#"{"current":"1.2.3","next":"1.3.0","bump":"minor"}"#
        );
        assert_eq!(
            render_next(&current, &current, None),
            r#"{"current":"1.2.3","next":"1.2.3","bump":null}"#
        );

        let tag_res = TagResult {
            tag: String::from(r#"rel"a\b-1.3.0"#),
            version: next_ver,
            dry_run: true,
            lightweight: true,
        };
        assert_eq!(
            render_tag(&tag_res),
            r#"{"tag":"rel\"a\\b-1.3.0","version":"1.3.0","dry_run":true,"kind":"lightweight"}"#
        );

        let cl = Changelog {
            from: None,
            to: String::from("HEAD"),
            breaking: vec![ChangelogEntry {
                hash: String::from("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"),
                scope: Some(String::from("api")),
                description: String::from("drop \"old\" endpoint"),
            }],
            features: Vec::new(),
            fixes: vec![ChangelogEntry {
                hash: String::from("bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"),
                scope: None,
                description: String::from("handle\ttab"),
            }],
        };
        assert_eq!(
            render_changelog(&cl),
            r#"{"from":null,"to":"HEAD","breaking":[{"hash":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","scope":"api","description":"drop \"old\" endpoint"}],"features":[],"fixes":[{"hash":"bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb","scope":null,"description":"handle\ttab"}]}"#
        );
    }
}

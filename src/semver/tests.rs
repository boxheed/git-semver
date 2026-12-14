use super::*;
use std::collections::hash_map::DefaultHasher;

fn hash_of(v: &Version) -> u64 {
    let mut hasher = DefaultHasher::new();
    v.hash(&mut hasher);
    hasher.finish()
}

#[test]
fn parse_valid_versions_and_display_canonical() {
    #[rustfmt::skip]
    let cases = [
        ("0.0.0", "0.0.0"), ("1.2.3", "1.2.3"), ("v1.2.3", "1.2.3"),
        ("v1.2.3-alpha.1+build.001", "1.2.3-alpha.1+build.001"),
        ("1.0.0-0", "1.0.0-0"), ("1.0.0-01a", "1.0.0-01a"), ("1.0.0-0-1", "1.0.0-0-1"),
        ("1.0.0+001", "1.0.0+001"), ("1.0.0+build-1", "1.0.0+build-1"), ("1.0.0--", "1.0.0--"),
        (
            "18446744073709551615.18446744073709551615.18446744073709551615-18446744073709551615",
            "18446744073709551615.18446744073709551615.18446744073709551615-18446744073709551615",
        ),
    ];

    for (input, expected) in cases {
        let v = Version::parse(input).unwrap_or_else(|e| panic!("failed on {input}: {e}"));
        assert_eq!(v.to_string(), expected, "input={input}");
    }

    let build_hyphen = Version::parse("1.0.0+build-1").unwrap();
    assert!(build_hyphen.pre.is_empty());
    assert_eq!(build_hyphen.build, vec!["build-1"]);
}

#[test]
fn parse_rejects_invalid_versions() {
    #[rustfmt::skip]
    let invalid = [
        "", " 1.2.3", "1.2.3 ", "1.2.3\n", "V1.2.3", "vv1.2.3",
        "01.2.3", "1.02.3", "1.2.03", "1.0.0-01", "1.0.0-00",
        "1.2", "1.2.3.4", "1.0.0-", "1.0.0+", "1.0.0-+build", "1.0.0-alpha+",
        "1.0.0-a..b", "1.0.0-.a", "1.0.0-a.", "1.0.0+a..b", "1.0.0+.a", "1.0.0+a.",
        "1.0.0-alpha_1", "1.0.0+build$1", "1.0.0+a+b", "+1.2.3", "-1.2.3", "1.+2.3",
        "18446744073709551616.0.0", "1.0.0-18446744073709551616",
    ];

    for input in invalid {
        assert!(
            Version::parse(input).is_err(),
            "expected '{input}' to fail parsing"
        );
    }
}

#[test]
fn precedence_ordering_and_build_metadata_equality() {
    #[rustfmt::skip]
    let chain = [
        "1.0.0-1", "1.0.0-2", "1.0.0-10", "1.0.0-alpha", "1.0.0-alpha.1",
        "1.0.0-alpha.beta", "1.0.0-beta", "1.0.0-beta.2", "1.0.0-beta.11",
        "1.0.0-rc.1", "1.0.0", "1.0.1", "1.1.0", "2.0.0",
    ];
    let parsed: Vec<Version> = chain.iter().map(|s| s.parse().unwrap()).collect();
    for pair in parsed.windows(2) {
        assert!(pair[0] < pair[1], "expected {} < {}", pair[0], pair[1]);
    }

    let a: Version = "1.0.0-alpha+001".parse().unwrap();
    let b: Version = "1.0.0-alpha+exp.sha.5114f85".parse().unwrap();
    assert_eq!(a, b);
    assert_eq!(a.cmp(&b), Ordering::Equal);
    assert_eq!(hash_of(&a), hash_of(&b));
    assert!(!a.eq_exact(&b));
    assert!(a.eq_exact(&"v1.0.0-alpha+001".parse().unwrap()));
}

#[test]
fn bump_standard_prerelease_and_overflow() {
    use BumpKind::*;
    #[rustfmt::skip]
    let cases = [
        ("1.2.3", Patch, "1.2.4"), ("1.2.3", Minor, "1.3.0"), ("1.2.3", Major, "2.0.0"),
        ("v0.1.0+build.5", Patch, "0.1.1"),
        ("0.0.0-alpha", Patch, "0.0.0"), ("0.0.0-alpha", Minor, "0.0.0"), ("0.0.0-alpha", Major, "0.0.0"),
        ("1.2.3-alpha.1+b1", Patch, "1.2.3"), ("1.2.0-rc.1", Patch, "1.2.0"),
        ("1.2.0-alpha.1", Minor, "1.2.0"), ("1.2.3-alpha.1", Minor, "1.3.0"),
        ("2.0.0-rc.1", Major, "2.0.0"), ("1.2.3-alpha.1", Major, "2.0.0"), ("1.0.1-alpha.1", Major, "2.0.0"),
        ("18446744073709551615.0.0-alpha", Major, "18446744073709551615.0.0"),
    ];

    for (input, kind, expected) in cases {
        let bumped = input.parse::<Version>().unwrap().bump(kind).unwrap();
        assert_eq!(bumped.to_string(), expected, "input={input}, kind={kind:?}");
    }

    #[rustfmt::skip]
    let overflows = [
        ("18446744073709551615.0.0", Major), ("18446744073709551615.1.0-alpha", Major),
        ("1.18446744073709551615.0", Minor), ("1.18446744073709551615.1-alpha", Minor),
        ("1.2.18446744073709551615", Patch),
    ];
    for (input, kind) in overflows {
        let res = input.parse::<Version>().unwrap().bump(kind);
        assert!(matches!(res, Err(SemVerError::BumpOverflow(_))));
    }

    for bad in ["premajor", "PATCH"] {
        assert!(matches!(
            bad.parse::<BumpKind>(),
            Err(SemVerError::InvalidBumpKind(_))
        ));
    }
}

#[test]
fn bump_with_options_prerelease_and_build_cases() {
    use BumpKind::*;
    #[rustfmt::skip]
    let cases = [
        // Normal release + --pre
        ("1.2.3", Patch, Some("rc"), None, "1.2.4-rc.1"),
        ("1.2.3", Minor, Some("beta"), None, "1.3.0-beta.1"),
        ("v1.2.3+old", Major, Some("alpha.beta"), None, "2.0.0-alpha.beta.1"),
        ("1.2.3", Patch, Some("0"), None, "1.2.4-0.1"),
        ("1.2.3", Patch, Some("-"), Some("-1"), "1.2.4--.1+-1"),
        // Same-channel pre-release increment
        ("1.2.4-rc.1", Patch, Some("rc"), None, "1.2.4-rc.2"),
        ("1.2.4-rc.0", Patch, Some("rc"), None, "1.2.4-rc.1"),
        ("1.2.0-rc.1", Minor, Some("rc"), None, "1.2.0-rc.2"),
        ("2.0.0-rc.1", Major, Some("rc"), None, "2.0.0-rc.2"),
        ("1.2.4-alpha.beta.1", Patch, Some("alpha.beta"), None, "1.2.4-alpha.beta.2"),
        ("0.0.0-alpha.1", Patch, Some("alpha"), None, "0.0.0-alpha.2"),
        ("0.0.0-alpha.1", Minor, Some("alpha"), None, "0.0.0-alpha.2"),
        ("0.0.0-alpha.1", Major, Some("alpha"), None, "0.0.0-alpha.2"),
        // Bare-channel advance
        ("1.2.4-rc", Patch, Some("rc"), None, "1.2.4-rc.1"),
        ("1.2.4-alpha.beta", Patch, Some("alpha.beta"), None, "1.2.4-alpha.beta.1"),
        // Channel switch & non-matching suffix reset
        ("1.2.4-alpha.2", Patch, Some("rc"), None, "1.2.4-rc.1"),
        ("1.2.4-rc.1.2", Patch, Some("rc"), None, "1.2.4-rc.1"),
        ("1.2.4-rc.beta", Patch, Some("rc"), None, "1.2.4-rc.1"),
        // Higher-bump reset
        ("1.2.3-rc.1", Minor, Some("rc"), None, "1.3.0-rc.1"),
        ("1.2.0-rc.1", Major, Some("rc"), None, "2.0.0-rc.1"),
        ("1.0.1-rc.1", Major, Some("rc"), None, "2.0.0-rc.1"),
        // Build metadata alone and combined with --pre
        ("1.2.3+old", Patch, None, Some("001"), "1.2.4+001"),
        ("1.2.3-rc.1+old", Patch, None, Some("sha.001"), "1.2.3+sha.001"),
        ("1.2.4-rc.1+old", Patch, Some("rc"), Some("sha.01"), "1.2.4-rc.2+sha.01"),
        ("1.2.3", Minor, Some("rc"), Some("20261214.001"), "1.3.0-rc.1+20261214.001"),
        ("1.2.4-rc.1+old", Patch, Some("rc"), None, "1.2.4-rc.2"),
    ];

    for (input, kind, pre, build, expected) in cases {
        let opts = BumpOptions {
            pre: pre.map(|s| parse_prerelease(s).unwrap()),
            build: build.map(|s| parse_build(s).unwrap()),
        };
        let bumped = input
            .parse::<Version>()
            .unwrap()
            .bump_with_options(kind, &opts)
            .unwrap();
        assert_eq!(
            bumped.to_string(),
            expected,
            "input={input}, kind={kind:?}, pre={pre:?}, build={build:?}"
        );
    }
}

#[test]
fn bump_with_options_overflow_and_identifier_validation() {
    use BumpKind::*;

    let rc_opts = BumpOptions {
        pre: Some(parse_prerelease("rc").unwrap()),
        build: None,
    };

    let pre_ov = "1.2.4-rc.18446744073709551615"
        .parse::<Version>()
        .unwrap()
        .bump_with_options(Patch, &rc_opts);
    assert_eq!(pre_ov, Err(SemVerError::BumpOverflow("pre-release")));

    let core_ov = [
        ("18446744073709551615.0.0", Major),
        ("18446744073709551615.1.0-rc.1", Major),
        ("1.18446744073709551615.0", Minor),
        ("1.2.18446744073709551615", Patch),
    ];
    for (input, kind) in core_ov {
        let res = input
            .parse::<Version>()
            .unwrap()
            .bump_with_options(kind, &rc_opts);
        assert!(matches!(res, Err(SemVerError::BumpOverflow(_))));
    }

    let same_core_max = "18446744073709551615.0.0-rc.1"
        .parse::<Version>()
        .unwrap()
        .bump_with_options(Major, &rc_opts)
        .unwrap();
    assert_eq!(same_core_max.to_string(), "18446744073709551615.0.0-rc.2");

    #[rustfmt::skip]
    let invalid_pre = [
        "", "01", "rc.01", ".rc", "rc.", "a..b", " rc", "rc ", "r c",
        "rc_1", "rc+1", "rc/1", "rc$1", "α", "18446744073709551616",
    ];
    for bad in invalid_pre {
        assert!(parse_prerelease(bad).is_err(), "pre='{bad}' should fail");
    }

    #[rustfmt::skip]
    let invalid_build = [
        "", ".1", "1.", "a..b", " 001", "001 ", "build_1", "a+b", "build$1", "α",
    ];
    for bad in invalid_build {
        assert!(parse_build(bad).is_err(), "build='{bad}' should fail");
    }

    assert_eq!(parse_build("001").unwrap(), vec!["001"]);
    assert_eq!(
        parse_build("20261214.001").unwrap(),
        vec!["20261214", "001"]
    );
}

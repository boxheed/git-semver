use std::cmp::Ordering;
use std::error::Error;
use std::fmt;
use std::hash::{Hash, Hasher};
use std::str::FromStr;

/// A single dot-separated pre-release identifier per SemVer 2.0.0.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum PrereleaseId {
    Numeric(u64),
    AlphaNumeric(String),
}

impl fmt::Display for PrereleaseId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Numeric(n) => write!(f, "{n}"),
            Self::AlphaNumeric(s) => f.write_str(s),
        }
    }
}

impl Ord for PrereleaseId {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Self::Numeric(a), Self::Numeric(b)) => a.cmp(b),
            (Self::AlphaNumeric(a), Self::AlphaNumeric(b)) => a.cmp(b),
            (Self::Numeric(_), Self::AlphaNumeric(_)) => Ordering::Less,
            (Self::AlphaNumeric(_), Self::Numeric(_)) => Ordering::Greater,
        }
    }
}

impl PartialOrd for PrereleaseId {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Component to bump on a semantic version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BumpKind {
    Major,
    Minor,
    Patch,
}

impl FromStr for BumpKind {
    type Err = SemVerError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "major" => Ok(Self::Major),
            "minor" => Ok(Self::Minor),
            "patch" => Ok(Self::Patch),
            _ => Err(SemVerError::InvalidBumpKind(s.to_owned())),
        }
    }
}

/// Errors returned when parsing or bumping a semantic version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SemVerError {
    EmptyInput,
    Whitespace,
    InvalidPrefix,
    InvalidCore(String),
    LeadingZero(String),
    InvalidCharacter(String),
    EmptySection(&'static str),
    EmptyIdentifier(&'static str),
    NumericOverflow(String),
    InvalidBumpKind(String),
    BumpOverflow(&'static str),
}

impl fmt::Display for SemVerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => f.write_str("version string is empty"),
            Self::Whitespace => f.write_str("version string must not have surrounding whitespace"),
            Self::InvalidPrefix => {
                f.write_str("version may have at most one leading lowercase 'v' prefix")
            }
            Self::InvalidCore(s) => {
                write!(f, "invalid core version '{s}'; expected MAJOR.MINOR.PATCH")
            }
            Self::LeadingZero(s) => {
                write!(f, "numeric identifier '{s}' must not have leading zeros")
            }
            Self::InvalidCharacter(s) => {
                write!(f, "identifier '{s}' contains invalid characters")
            }
            Self::EmptySection(kind) => write!(f, "{kind} section must not be empty"),
            Self::EmptyIdentifier(kind) => {
                write!(f, "{kind} section must not contain empty identifiers")
            }
            Self::NumericOverflow(s) => {
                write!(f, "numeric identifier '{s}' overflows u64::MAX")
            }
            Self::InvalidBumpKind(s) => {
                write!(
                    f,
                    "invalid bump type '{s}'; expected major, minor, or patch"
                )
            }
            Self::BumpOverflow(part) => write!(f, "{part} version component overflows u64::MAX"),
        }
    }
}

impl Error for SemVerError {}

/// A Semantic Versioning 2.0.0 version.
#[derive(Debug, Clone)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre: Vec<PrereleaseId>,
    pub build: Vec<String>,
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.major == other.major
            && self.minor == other.minor
            && self.patch == other.patch
            && self.pre == other.pre
    }
}

impl Eq for Version {}

impl Hash for Version {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.major.hash(state);
        self.minor.hash(state);
        self.patch.hash(state);
        self.pre.hash(state);
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then_with(|| self.minor.cmp(&other.minor))
            .then_with(|| self.patch.cmp(&other.patch))
            .then_with(|| match (self.pre.is_empty(), other.pre.is_empty()) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                (false, true) => Ordering::Less,
                (false, false) => self.pre.cmp(&other.pre),
            })
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if !self.pre.is_empty() {
            f.write_str("-")?;
            for (i, id) in self.pre.iter().enumerate() {
                if i > 0 {
                    f.write_str(".")?;
                }
                write!(f, "{id}")?;
            }
        }
        if !self.build.is_empty() {
            f.write_str("+")?;
            for (i, id) in self.build.iter().enumerate() {
                if i > 0 {
                    f.write_str(".")?;
                }
                f.write_str(id)?;
            }
        }
        Ok(())
    }
}

impl FromStr for Version {
    type Err = SemVerError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl Version {
    /// Parses a SemVer 2.0.0 string, accepting at most one leading lowercase `v`.
    pub fn parse(input: &str) -> Result<Self, SemVerError> {
        if input.is_empty() {
            return Err(SemVerError::EmptyInput);
        }
        if input.trim() != input {
            return Err(SemVerError::Whitespace);
        }
        if input.starts_with('V') {
            return Err(SemVerError::InvalidPrefix);
        }
        let rest = input.strip_prefix('v').unwrap_or(input);
        if rest.starts_with('v') {
            return Err(SemVerError::InvalidPrefix);
        }

        // Split build metadata before pre-release so hyphens inside build metadata
        // (e.g. `1.0.0+build-1`) are not treated as pre-release delimiters.
        let (before_build, build) = match rest.split_once('+') {
            Some((head, build_str)) => (head, parse_build(build_str)?),
            None => (rest, Vec::new()),
        };

        let (core_str, pre) = match before_build.split_once('-') {
            Some((core, pre_str)) => (core, parse_prerelease(pre_str)?),
            None => (before_build, Vec::new()),
        };

        let (major, minor, patch) = parse_core(core_str)?;
        Ok(Self {
            major,
            minor,
            patch,
            pre,
            build,
        })
    }

    /// Returns true when the version has one or more pre-release identifiers.
    pub fn is_prerelease(&self) -> bool {
        !self.pre.is_empty()
    }

    /// Compares two versions including build metadata.
    #[allow(dead_code)] // Core API required by WO-001/ADR-001 for exact comparison including build metadata.
    pub fn eq_exact(&self, other: &Self) -> bool {
        self == other && self.build == other.build
    }

    /// Bumps the version according to SemVer graduate-or-increment semantics.
    pub fn bump(&self, kind: BumpKind) -> Result<Self, SemVerError> {
        let pre = self.is_prerelease();
        let (major, minor, patch) = match kind {
            BumpKind::Patch => {
                if pre {
                    (self.major, self.minor, self.patch)
                } else {
                    (
                        self.major,
                        self.minor,
                        self.patch
                            .checked_add(1)
                            .ok_or(SemVerError::BumpOverflow("patch"))?,
                    )
                }
            }
            BumpKind::Minor => {
                if pre && self.patch == 0 {
                    (self.major, self.minor, 0)
                } else {
                    (
                        self.major,
                        self.minor
                            .checked_add(1)
                            .ok_or(SemVerError::BumpOverflow("minor"))?,
                        0,
                    )
                }
            }
            BumpKind::Major => {
                if pre && self.minor == 0 && self.patch == 0 {
                    (self.major, 0, 0)
                } else {
                    (
                        self.major
                            .checked_add(1)
                            .ok_or(SemVerError::BumpOverflow("major"))?,
                        0,
                        0,
                    )
                }
            }
        };

        Ok(Self {
            major,
            minor,
            patch,
            pre: Vec::new(),
            build: Vec::new(),
        })
    }
}

fn is_valid_ident_char(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'-'
}

fn parse_u64_strict(token: &str, context: &str) -> Result<u64, SemVerError> {
    if !token.bytes().all(|b| b.is_ascii_digit()) {
        return Err(SemVerError::InvalidCharacter(context.to_owned()));
    }
    if token.len() > 1 && token.starts_with('0') {
        return Err(SemVerError::LeadingZero(token.to_owned()));
    }
    token
        .parse::<u64>()
        .map_err(|_| SemVerError::NumericOverflow(token.to_owned()))
}

fn parse_core(core_str: &str) -> Result<(u64, u64, u64), SemVerError> {
    let mut parts = core_str.split('.');
    let (Some(maj), Some(min), Some(pat), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(SemVerError::InvalidCore(core_str.to_owned()));
    };

    if maj.is_empty() || min.is_empty() || pat.is_empty() {
        return Err(SemVerError::InvalidCore(core_str.to_owned()));
    }

    Ok((
        parse_u64_strict(maj, core_str)?,
        parse_u64_strict(min, core_str)?,
        parse_u64_strict(pat, core_str)?,
    ))
}

fn split_ident_tokens<'a>(
    raw: &'a str,
    section: &'static str,
) -> Result<Vec<&'a str>, SemVerError> {
    if raw.is_empty() {
        return Err(SemVerError::EmptySection(section));
    }
    let mut tokens = Vec::new();
    for token in raw.split('.') {
        if token.is_empty() {
            return Err(SemVerError::EmptyIdentifier(section));
        }
        if !token.bytes().all(is_valid_ident_char) {
            return Err(SemVerError::InvalidCharacter(token.to_owned()));
        }
        tokens.push(token);
    }
    Ok(tokens)
}

fn parse_prerelease(pre_str: &str) -> Result<Vec<PrereleaseId>, SemVerError> {
    split_ident_tokens(pre_str, "pre-release")?
        .into_iter()
        .map(|token| {
            if token.bytes().all(|b| b.is_ascii_digit()) {
                Ok(PrereleaseId::Numeric(parse_u64_strict(token, token)?))
            } else {
                Ok(PrereleaseId::AlphaNumeric(token.to_owned()))
            }
        })
        .collect()
}

fn parse_build(build_str: &str) -> Result<Vec<String>, SemVerError> {
    Ok(split_ident_tokens(build_str, "build metadata")?
        .into_iter()
        .map(str::to_owned)
        .collect())
}

#[cfg(test)]
mod tests {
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
}

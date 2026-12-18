//! Strict SemVer 2.0 parsing and ordering.
//!
//! Build metadata (`+...`) is accepted but ignored for equality and ordering,
//! matching the SemVer specification.

use std::cmp::Ordering;
use std::fmt;
use std::str::FromStr;

use crate::error::CoreError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Vec<Identifier>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Identifier {
    Numeric(u64),
    Alpha(String),
}

impl Version {
    pub fn parse(input: &str) -> Result<Self, CoreError> {
        let invalid = || CoreError::InvalidVersion(input.to_owned());

        if input.is_empty() || input.starts_with('v') || input.starts_with('V') {
            return Err(invalid());
        }

        // Split off build metadata; validate it but do not store it.
        let without_build = match input.split_once('+') {
            Some((left, build)) => {
                validate_dot_identifiers(build, false).map_err(|_| invalid())?;
                left
            }
            None => input,
        };

        let (core, pre_part) = match without_build.split_once('-') {
            Some((core, pre)) => (core, Some(pre)),
            None => (without_build, None),
        };

        let parts: Vec<&str> = core.split('.').collect();
        if parts.len() != 3 {
            return Err(invalid());
        }
        let major = parse_numeric(parts[0]).ok_or_else(invalid)?;
        let minor = parse_numeric(parts[1]).ok_or_else(invalid)?;
        let patch = parse_numeric(parts[2]).ok_or_else(invalid)?;

        let pre = match pre_part {
            None => Vec::new(),
            Some(pre) => parse_pre_release(pre).ok_or_else(invalid)?,
        };

        Ok(Self {
            major,
            minor,
            patch,
            pre,
        })
    }

    pub fn is_prerelease(&self) -> bool {
        !self.pre.is_empty()
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)?;
        if !self.pre.is_empty() {
            f.write_str("-")?;
            for (index, ident) in self.pre.iter().enumerate() {
                if index > 0 {
                    f.write_str(".")?;
                }
                match ident {
                    Identifier::Numeric(value) => write!(f, "{value}")?,
                    Identifier::Alpha(value) => f.write_str(value)?,
                }
            }
        }
        Ok(())
    }
}

impl FromStr for Version {
    type Err = CoreError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> Ordering {
        self.major
            .cmp(&other.major)
            .then(self.minor.cmp(&other.minor))
            .then(self.patch.cmp(&other.patch))
            .then_with(|| compare_pre(&self.pre, &other.pre))
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn compare_pre(left: &[Identifier], right: &[Identifier]) -> Ordering {
    match (left.is_empty(), right.is_empty()) {
        (true, true) => return Ordering::Equal,
        // A version without pre-release has higher precedence.
        (true, false) => return Ordering::Greater,
        (false, true) => return Ordering::Less,
        (false, false) => {}
    }

    for (l, r) in left.iter().zip(right.iter()) {
        let ordering = match (l, r) {
            (Identifier::Numeric(a), Identifier::Numeric(b)) => a.cmp(b),
            (Identifier::Numeric(_), Identifier::Alpha(_)) => Ordering::Less,
            (Identifier::Alpha(_), Identifier::Numeric(_)) => Ordering::Greater,
            (Identifier::Alpha(a), Identifier::Alpha(b)) => a.cmp(b),
        };
        if ordering != Ordering::Equal {
            return ordering;
        }
    }

    left.len().cmp(&right.len())
}

fn parse_numeric(part: &str) -> Option<u64> {
    if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if part.len() > 1 && part.starts_with('0') {
        return None;
    }
    part.parse().ok()
}

fn parse_pre_release(pre: &str) -> Option<Vec<Identifier>> {
    if pre.is_empty() || validate_dot_identifiers(pre, true).is_err() {
        return None;
    }

    let mut identifiers = Vec::new();
    for part in pre.split('.') {
        if part.bytes().all(|b| b.is_ascii_digit()) {
            if part.len() > 1 && part.starts_with('0') {
                return None;
            }
            identifiers.push(Identifier::Numeric(part.parse().ok()?));
        } else {
            identifiers.push(Identifier::Alpha(part.to_owned()));
        }
    }
    Some(identifiers)
}

fn validate_dot_identifiers(value: &str, _is_pre: bool) -> Result<(), ()> {
    if value.is_empty() {
        return Err(());
    }
    for part in value.split('.') {
        if part.is_empty() || !part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
            return Err(());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(input: &str) -> Version {
        Version::parse(input).unwrap()
    }

    #[test]
    fn parses_and_formats_valid_versions() {
        assert_eq!(v("1.2.3").to_string(), "1.2.3");
        assert_eq!(v("0.1.0").to_string(), "0.1.0");
        assert_eq!(v("1.3.0-alpha.1").to_string(), "1.3.0-alpha.1");
        assert_eq!(v("1.3.0-rc.1+build.5").to_string(), "1.3.0-rc.1");
    }

    #[test]
    fn rejects_invalid_versions() {
        for bad in [
            "",
            "v1.2.3",
            "1.2",
            "1.2.3.4",
            "01.2.3",
            "1.02.3",
            "1.2.3-",
            "1.2.3-01",
            "1.2.3-",
            "1.2.3+",
            "1.2.3-alpha..1",
            "1.2.x",
        ] {
            assert!(Version::parse(bad).is_err(), "should reject {bad}");
        }
    }

    #[test]
    fn orders_by_semver_precedence() {
        let ordered = [
            "0.9.9",
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-alpha.beta",
            "1.0.0-beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0-rc.1",
            "1.0.0",
            "1.0.1",
            "1.1.0",
            "2.0.0",
        ];
        for pair in ordered.windows(2) {
            assert!(
                v(pair[0]) < v(pair[1]),
                "expected {} < {}",
                pair[0],
                pair[1]
            );
        }
    }

    #[test]
    fn ignores_build_metadata_for_equality_and_ordering() {
        assert_eq!(v("1.2.3+abc"), v("1.2.3+xyz"));
        assert_eq!(v("1.2.3+abc").cmp(&v("1.2.3")), Ordering::Equal);
    }
}

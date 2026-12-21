//! Conversion of Woodstock versions into Windows Installer versions.

use eyre::{bail, Result};
use semver::Version;

/// Highest number accepted after `alpha.` or `beta.`.
const MAX_PRERELEASE: u64 = 399;
/// Highest patch whose stable release still fits in the third MSI field.
const MAX_PATCH: u64 = 64;

/// Converts a version into the `major.minor.build` form Windows Installer
/// compares, where `build` is `patch × 1000` plus `N` for alpha N, `400 + N`
/// for beta N and `999` for a stable release (see ADR 0001).
///
/// # Errors
/// Returns an error if the version cannot be encoded without breaking the
/// ordering: unknown pre-release, or a field out of range.
pub fn msi_version(version: &Version) -> Result<String> {
    if version.major > 255 || version.minor > 255 {
        bail!("{version}: major and minor cannot exceed 255 in an MSI version");
    }
    if version.patch > MAX_PATCH {
        bail!("{version}: patch cannot exceed {MAX_PATCH} in an MSI version");
    }

    let rank = if version.pre.is_empty() {
        999
    } else {
        let (stage, number) = version.pre.as_str().split_once('.').unwrap_or_default();
        let base = match stage {
            "alpha" => 0,
            "beta" => 400,
            _ => {
                bail!("{version}: only alpha.N and beta.N pre-releases have an MSI version");
            }
        };
        match number.parse::<u64>() {
            Ok(number) if number <= MAX_PRERELEASE => base + number,
            _ => {
                bail!("{version}: pre-release number must be at most {MAX_PRERELEASE}");
            }
        }
    };

    Ok(format!(
        "{}.{}.{}",
        version.major,
        version.minor,
        version.patch * 1000 + rank
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msi(version: &str) -> Result<String> {
        msi_version(&Version::parse(version).unwrap())
    }

    #[test]
    fn encodes_the_examples_of_the_specification_in_increasing_order() {
        let cases = [
            ("2.1.0-alpha.20", "2.1.20"),
            ("2.1.0-beta.1", "2.1.401"),
            ("2.1.0", "2.1.999"),
            ("2.1.1-alpha.1", "2.1.1001"),
            ("2.1.1", "2.1.1999"),
        ];
        for (version, expected) in cases {
            assert_eq!(msi(version).unwrap(), expected, "{version}");
        }
    }

    #[test]
    fn accepts_the_highest_encodable_values() {
        assert_eq!(msi("2.1.64").unwrap(), "2.1.64999");
        assert_eq!(msi("2.1.0-beta.399").unwrap(), "2.1.799");
    }

    #[test]
    fn rejects_versions_beyond_the_limits() {
        for version in [
            "2.1.0-alpha.400",
            "2.1.0-beta.400",
            "2.1.65",
            "256.0.0",
            "2.256.0",
            "2.1.0-rc.1",
            "2.1.0-alpha",
        ] {
            assert!(msi(version).is_err(), "{version} should be rejected");
        }
    }
}

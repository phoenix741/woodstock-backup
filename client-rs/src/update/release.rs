//! Choice of the release to install among those published on the Gitea
//! instance, and verification of what was downloaded.

use super::version::msi_version;
use eyre::{bail, eyre, Result};
use semver::Version;
use serde::Deserialize;

/// Name of the Windows installer attached to every release.
pub const MSI_ASSET_NAME: &str = "woodstock-agent-x86_64-pc-windows-msvc.msi";
/// Name of the checksum list attached to every release.
pub const CHECKSUMS_ASSET_NAME: &str = "SHA256SUM.txt";

/// One file attached to a release.
#[derive(Debug, Clone, Deserialize)]
pub struct Asset {
    name: String,
    browser_download_url: String,
}

/// One release, as returned by the Gitea API.
#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

/// A release that can be installed on this Host.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidate {
    /// Version of the release.
    pub(super) version: Version,
    /// Download URL of the installer.
    pub(super) msi_url: String,
    /// Download URL of the checksum list.
    pub(super) checksums_url: String,
}

impl Release {
    fn asset_url(&self, name: &str) -> Option<String> {
        self.assets
            .iter()
            .find(|asset| asset.name == name)
            .map(|asset| asset.browser_download_url.clone())
    }

    fn candidate(&self) -> Option<Candidate> {
        let version = Version::parse(self.tag_name.trim_start_matches('v')).ok()?;
        // A release without an MSI version could not have been built as an MSI.
        msi_version(&version).ok()?;
        Some(Candidate {
            version,
            msi_url: self.asset_url(MSI_ASSET_NAME)?,
            checksums_url: self.asset_url(CHECKSUMS_ASSET_NAME)?,
        })
    }
}

/// Picks the release to install, following the channel of `current`.
///
/// A stable version only follows stable releases. A pre-release follows
/// pre-releases until a newer stable release exists, then moves to it.
/// `abandoned` versions are never picked again.
#[must_use]
pub fn select_release(
    current: &Version,
    releases: &[Release],
    abandoned: &[Version],
) -> Option<Candidate> {
    let newer: Vec<(bool, Candidate)> = releases
        .iter()
        .filter(|release| !release.draft)
        .filter_map(|release| release.candidate().map(|c| (release.prerelease, c)))
        .filter(|(_, c)| c.version > *current && !abandoned.contains(&c.version))
        .collect();

    let latest_stable = newer
        .iter()
        .filter(|(flagged, c)| !flagged && c.version.pre.is_empty())
        .map(|(_, c)| c)
        .max_by(|a, b| a.version.cmp(&b.version));

    if latest_stable.is_some() || current.pre.is_empty() {
        return latest_stable.cloned();
    }

    newer
        .into_iter()
        .map(|(_, c)| c)
        .max_by(|a, b| a.version.cmp(&b.version))
}

/// Checks `content` against the SHA-256 published for `file_name` in a
/// `shasum --binary` listing.
///
/// # Errors
/// Returns an error if the listing has no entry for the file or if the content
/// does not match it.
pub fn verify_sha256(checksums: &str, file_name: &str, content: &[u8]) -> Result<()> {
    let expected = checksums
        .lines()
        .filter_map(|line| line.split_once(char::is_whitespace))
        .find(|(_, name)| {
            let name = name.trim_start_matches([' ', '*']);
            name.strip_prefix("./").unwrap_or(name) == file_name
        })
        .map(|(hash, _)| hash)
        .ok_or_else(|| eyre!("No SHA-256 published for {file_name}"))?;

    let actual = hex::encode(ring::digest::digest(&ring::digest::SHA256, content));
    if !actual.eq_ignore_ascii_case(expected) {
        bail!("SHA-256 mismatch for {file_name}: expected {expected}, got {actual}");
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A published release carrying the installer and its checksums.
    pub(crate) fn release(tag: &str) -> Release {
        let asset = |name: &str| Asset {
            name: name.to_string(),
            browser_download_url: format!("https://example.test/{tag}/{name}"),
        };
        Release {
            tag_name: tag.to_string(),
            draft: false,
            prerelease: tag.contains('-'),
            assets: vec![asset(MSI_ASSET_NAME), asset(CHECKSUMS_ASSET_NAME)],
        }
    }

    fn selected(current: &str, tags: &[&str]) -> Option<String> {
        let releases: Vec<Release> = tags.iter().map(|tag| release(tag)).collect();
        select_release(&Version::parse(current).unwrap(), &releases, &[])
            .map(|c| c.version.to_string())
    }

    #[test]
    fn a_stable_version_ignores_pre_releases() {
        let tags = ["v2.2.0-alpha.1", "v2.1.1", "v2.1.0"];
        assert_eq!(selected("2.1.0", &tags), Some("2.1.1".into()));
        assert_eq!(selected("2.1.1", &tags), None);
    }

    #[test]
    fn an_alpha_follows_betas_then_the_stable_release() {
        assert_eq!(
            selected("2.1.0-alpha.20", &["v2.1.0-beta.1", "v2.1.0-alpha.21"]),
            Some("2.1.0-beta.1".into())
        );
        assert_eq!(
            selected(
                "2.1.0-beta.1",
                &["v2.2.0-alpha.1", "v2.1.0", "v2.1.0-beta.2"]
            ),
            Some("2.1.0".into())
        );
        assert_eq!(selected("2.1.0", &["v2.2.0-alpha.1", "v2.1.0"]), None);
    }

    #[test]
    fn drafts_and_releases_without_installer_are_skipped() {
        let mut draft = release("v2.1.2");
        draft.draft = true;
        let mut bare = release("v2.1.1");
        bare.assets.clear();
        let current = Version::parse("2.1.0").unwrap();

        assert_eq!(select_release(&current, &[draft, bare], &[]), None);
    }

    #[test]
    fn an_abandoned_version_is_not_picked_again() {
        let releases = [release("v2.1.1")];
        let current = Version::parse("2.1.0").unwrap();
        let abandoned = [Version::parse("2.1.1").unwrap()];

        assert_eq!(select_release(&current, &releases, &abandoned), None);
    }

    /// SHA-256 of "abc" (FIPS 180-2 example).
    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    #[test]
    fn accepts_a_file_matching_the_published_checksum() {
        let checksums = format!("{ABC} *./{MSI_ASSET_NAME}\n");
        assert!(verify_sha256(&checksums, MSI_ASSET_NAME, b"abc").is_ok());
    }

    #[test]
    fn rejects_an_altered_or_unlisted_file() {
        let checksums = format!("{ABC} *./{MSI_ASSET_NAME}\n");
        assert!(verify_sha256(&checksums, MSI_ASSET_NAME, b"abd").is_err());
        assert!(verify_sha256(&checksums, "other.msi", b"abc").is_err());
    }
}

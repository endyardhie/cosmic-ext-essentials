// SPDX-License-Identifier: GPL-3.0-or-later

use crate::{APP_ID, Result};
use reqwest::{Client, Url};
use semver::Version;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
};

const API: &str = "https://api.github.com/repos/endyardhie/cosmic-ext-essentials/releases/latest";
const MAX_PACKAGE: u64 = 128 * 1024 * 1024;
const MAX_METADATA: u64 = 1024 * 1024;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Release {
    pub tag_name: String,
    pub body: Option<String>,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Asset {
    name: String,
    browser_download_url: String,
    size: u64,
}

impl Release {
    pub fn version(&self) -> Result<Version> {
        let version = Version::parse(self.tag_name.strip_prefix('v').unwrap_or(&self.tag_name))?;
        if self.draft || self.prerelease || !version.pre.is_empty() {
            return Err("The release is outside the stable channel".into());
        }
        Ok(version)
    }

    pub fn is_newer(&self) -> bool {
        self.version()
            .ok()
            .zip(Version::parse(env!("CARGO_PKG_VERSION")).ok())
            .is_some_and(|(available, installed)| available > installed)
    }

    fn asset(&self, name: &str) -> Result<&Asset> {
        let asset = self
            .assets
            .iter()
            .find(|asset| asset.name == name)
            .ok_or("Required release asset is missing")?;
        let url = Url::parse(&asset.browser_download_url)?;
        let expected = format!(
            "/endyardhie/cosmic-ext-essentials/releases/download/{}/{name}",
            self.tag_name
        );
        if url.host_str() != Some("github.com")
            || url.scheme() != "https"
            || url.path() != expected
            || url.port().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
            || !url.username().is_empty()
            || url.password().is_some()
        {
            return Err("Unexpected release asset URL".into());
        }
        Ok(asset)
    }
}

fn client() -> Result<Client> {
    Ok(Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::custom(|attempt| {
            let destination = attempt.url().host_str();
            if attempt.previous().len() <= 4
                && matches!(
                    destination,
                    Some(
                        "github.com"
                            | "release-assets.githubusercontent.com"
                            | "objects.githubusercontent.com"
                    )
                )
            {
                attempt.follow()
            } else {
                attempt.error("Unexpected release redirect")
            }
        }))
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(120))
        .user_agent(concat!("COSMIC-Essentials/", env!("CARGO_PKG_VERSION")))
        .build()?)
}

pub async fn check() -> Result<Option<Release>> {
    let mut response = client()?
        .get(API)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    response = response.error_for_status()?;
    let data = bounded(response, MAX_METADATA).await?;
    let release: Release = serde_json::from_slice(&data)?;
    release.version()?;
    Ok(Some(release))
}

pub async fn download(release: &Release, destination: &Path) -> Result<PathBuf> {
    if !release.is_newer() {
        return Err("No newer stable release is available".into());
    }
    let arch = match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        _ => return Err("No Debian build is available for this architecture".into()),
    };
    let filename = format!("cosmic-ext-essentials_{}_{arch}.deb", release.version()?);
    let package = release.asset(&filename)?;
    let manifest = release.asset("SHA256SUMS")?;
    if package.size == 0 || package.size > MAX_PACKAGE {
        return Err("Package exceeds the download limit".into());
    }
    let client = client()?;
    let sums = bounded(
        client
            .get(&manifest.browser_download_url)
            .send()
            .await?
            .error_for_status()?,
        16384,
    )
    .await?;
    let expected = checksum(&sums, &filename)?;
    let mut response = client
        .get(&package.browser_download_url)
        .send()
        .await?
        .error_for_status()?;
    let mut downloaded = 0;
    let mut digest = Sha256::new();
    let mut temp = tempfile::NamedTempFile::new_in(destination)?;
    while let Some(bytes) = response.chunk().await? {
        downloaded += bytes.len() as u64;
        if downloaded > package.size {
            return Err("Package length is larger than the release asset".into());
        }
        digest.update(&bytes);
        temp.write_all(&bytes)?;
    }
    if downloaded != package.size || format!("{:x}", digest.finalize()) != expected {
        return Err("Package checksum or length did not match".into());
    }
    temp.as_file().sync_all()?;
    let path = destination.join(filename);
    temp.persist_noclobber(&path)?;
    Ok(path)
}

pub fn save_cache(release: Option<&Release>) -> Result<()> {
    let path = cache_path()?;
    let dir = path.parent().ok_or("No update state directory")?;
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(file.as_file_mut(), &release)?;
    file.persist(path)?;
    Ok(())
}

pub fn cached() -> Option<Release> {
    let path = cache_path().ok()?;
    if fs::metadata(&path).ok()?.len() > MAX_METADATA {
        return None;
    }
    serde_json::from_slice(&fs::read(path).ok()?).ok()
}

fn cache_path() -> Result<PathBuf> {
    Ok(cosmic_config::get_state_dir()
        .ok_or("No user state directory")?
        .join(APP_ID)
        .join("release.json"))
}

async fn bounded(mut response: reqwest::Response, max: u64) -> Result<Vec<u8>> {
    let mut result = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if result.len() as u64 + chunk.len() as u64 > max {
            return Err("Release metadata exceeds the size limit".into());
        }
        result.extend_from_slice(&chunk);
    }
    Ok(result)
}

fn checksum(sums: &[u8], asset: &str) -> Result<String> {
    let data = std::str::from_utf8(sums)?;
    let mut hashes = data.lines().filter_map(|line| {
        let (hash, name) = line.split_once(char::is_whitespace)?;
        (name.trim_start().trim_start_matches('*') == asset).then_some(hash)
    });
    let hash = hashes.next().ok_or("Missing package checksum")?;
    if hashes.next().is_some()
        || hash.len() != 64
        || !hash.bytes().all(|byte| byte.is_ascii_hexdigit())
    {
        return Err("Invalid package checksum".into());
    }
    Ok(hash.to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_checks_exact_name_and_rejects_duplicate_lines() {
        let hash = "a".repeat(64);
        let line = format!("{hash}  example.deb\n");
        assert_eq!(checksum(line.as_bytes(), "example.deb").unwrap(), hash);
        assert!(checksum(line.as_bytes(), "other.deb").is_err());
        assert!(checksum(line.repeat(2).as_bytes(), "example.deb").is_err());
    }
}

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const DEFAULT_SOURCE_URL: &str =
    "https://muhammad-favel.github.io/FlowDownload-Releases/source.json";
pub const DEFAULT_GITHUB_LATEST_RELEASE_URL: &str =
    "https://api.github.com/repos/Muhammad-Favel/FlowDownload-Releases/releases/latest";

#[derive(Debug, Deserialize)]
pub struct AltSource {
    #[allow(dead_code)]
    pub name: String,
    pub apps: Vec<AltApp>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AltApp {
    pub name: String,
    pub bundle_identifier: String,
    pub versions: Vec<AltVersion>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AltVersion {
    pub version: String,
    pub date: String,
    #[serde(rename = "downloadURL")]
    pub download_url: String,
    pub size: u64,
    #[allow(dead_code)]
    pub min_os_version: Option<String>,
    pub sha256: Option<String>,
}

#[derive(Debug, Deserialize)]
struct GitHubRelease {
    tag_name: String,
    published_at: Option<String>,
    assets: Vec<GitHubAsset>,
}

#[derive(Debug, Deserialize)]
struct GitHubAsset {
    name: String,
    size: u64,
    browser_download_url: String,
}

fn parse_sha256_text(text: &str) -> Option<String> {
    text.split_whitespace()
        .find(|tok| tok.len() == 64 && tok.chars().all(|c| c.is_ascii_hexdigit()))
        .map(|s| s.to_ascii_lowercase())
}

fn parse_semver_key(version: &str) -> Vec<u64> {
    version
        .trim_start_matches('v')
        .split(['.', '-', '+'])
        .filter_map(|part| part.parse::<u64>().ok())
        .collect()
}

fn release_to_alt_version(release: GitHubRelease, sha256: Option<String>) -> Result<AltVersion> {
    let ipa_asset = release
        .assets
        .into_iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with(".ipa"))
        .context("GitHub release contains no .ipa asset")?;

    let version = release.tag_name.trim_start_matches('v').to_string();
    let date = release
        .published_at
        .as_deref()
        .and_then(|s| s.get(..10))
        .unwrap_or("")
        .to_string();

    Ok(AltVersion {
        version,
        date,
        download_url: ipa_asset.browser_download_url,
        size: ipa_asset.size,
        min_os_version: None,
        sha256,
    })
}

async fn fetch_from_github_latest(
    client: &reqwest::Client,
    api_url: &str,
) -> Result<(AltApp, AltVersion)> {
    let release: GitHubRelease = client
        .get(api_url)
        .header(reqwest::header::ACCEPT, "application/vnd.github+json")
        .send()
        .await
        .with_context(|| format!("Failed to fetch {api_url}"))?
        .error_for_status()?
        .json()
        .await
        .context("Failed to parse GitHub latest release JSON")?;

    let ipa_name = release
        .assets
        .iter()
        .find(|a| a.name.to_ascii_lowercase().ends_with(".ipa"))
        .map(|a| a.name.clone())
        .context("GitHub release contains no .ipa asset")?;

    let sha_asset_url = release
        .assets
        .iter()
        .find(|a| a.name == format!("{ipa_name}.sha256"))
        .or_else(|| {
            release
                .assets
                .iter()
                .find(|a| a.name.to_ascii_lowercase().ends_with(".sha256"))
        })
        .map(|a| a.browser_download_url.clone());

    let sha256 = match sha_asset_url {
        Some(url) => match client.get(&url).send().await {
            Ok(resp) if resp.status().is_success() => {
                resp.text().await.ok().and_then(|t| parse_sha256_text(&t))
            }
            _ => None,
        },
        None => None,
    };

    let latest = release_to_alt_version(release, sha256)?;
    let app = AltApp {
        name: "FlowDownload".to_string(),
        bundle_identifier: "com.flowdownload.app".to_string(),
        versions: Vec::new(),
    };
    Ok((app, latest))
}

async fn fetch_from_alt_source(
    client: &reqwest::Client,
    source_url: &str,
) -> Result<(AltApp, AltVersion)> {
    let source: AltSource = client
        .get(source_url)
        .send()
        .await
        .with_context(|| format!("Failed to fetch {source_url}"))?
        .error_for_status()?
        .json()
        .await
        .context("Failed to parse source.json")?;

    let mut app = source
        .apps
        .into_iter()
        .next()
        .context("source.json contains no apps")?;

    if app.versions.is_empty() {
        bail!("No versions listed for {}", app.name);
    }

    let best_idx = app
        .versions
        .iter()
        .enumerate()
        .max_by(|(_, a), (_, b)| parse_semver_key(&a.version).cmp(&parse_semver_key(&b.version)))
        .map(|(i, _)| i)
        .unwrap_or(0);
    let latest = app.versions.remove(best_idx);
    Ok((app, latest))
}

pub async fn fetch_latest_release(source_url: &str) -> Result<(AltApp, AltVersion)> {
    let client = reqwest::Client::builder()
        .user_agent("FlowDownload-Installer/0.1")
        .build()?;

    if source_url == DEFAULT_SOURCE_URL {
        if let Ok(res) = fetch_from_github_latest(&client, DEFAULT_GITHUB_LATEST_RELEASE_URL).await {
            return Ok(res);
        }
    }

    fetch_from_alt_source(&client, source_url).await
}

pub async fn download_ipa(version: &AltVersion, cache_dir: &Path) -> Result<PathBuf> {
    download_ipa_with_progress(version, cache_dir, |_, _| {}).await
}

pub async fn download_ipa_with_progress<F>(
    version: &AltVersion,
    cache_dir: &Path,
    mut on_progress: F,
) -> Result<PathBuf>
where
    F: FnMut(u64, u64),
{
    fs::create_dir_all(cache_dir)?;
    let filename = format!("FlowDownload-v{}.ipa", version.version);
    let dest = cache_dir.join(filename);

    if dest.exists() {
        if let Some(expected) = &version.sha256 {
            if verify_sha256(&dest, expected).is_ok() {
                println!("Using cached IPA: {}", dest.display());
                on_progress(version.size, version.size);
                return Ok(dest);
            }
        } else if fs::metadata(&dest)?.len() == version.size {
            println!("Using cached IPA: {}", dest.display());
            on_progress(version.size, version.size);
            return Ok(dest);
        }
    }

    println!("Downloading {} ({:.1} MB)...", version.download_url, version.size as f64 / 1_000_000.0);
    let client = reqwest::Client::builder()
        .user_agent("FlowDownload-Installer/0.1")
        .build()?;

    let mut resp = client
        .get(&version.download_url)
        .send()
        .await?
        .error_for_status()?;

    let total = resp.content_length().unwrap_or(version.size).max(1);
    let tmp = dest.with_extension("ipa.part");
    let mut file = File::create(&tmp)?;
    let mut hasher = Sha256::new();
    let mut downloaded: u64 = 0;

    while let Some(chunk) = resp.chunk().await? {
        file.write_all(&chunk)?;
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;
        on_progress(downloaded, total);
    }
    file.flush()?;
    drop(file);

    let actual_sha = hex::encode(hasher.finalize());
    if let Some(expected) = &version.sha256 {
        if !actual_sha.eq_ignore_ascii_case(expected) {
            let _ = fs::remove_file(&tmp);
            bail!("SHA-256 mismatch! expected {expected}, got {actual_sha}");
        }
        println!("SHA-256 verified: {actual_sha}");
    }

    fs::rename(&tmp, &dest)?;
    Ok(dest)
}

pub fn verify_sha256(path: &Path, expected_hex: &str) -> Result<()> {
    let mut file = File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let actual = hex::encode(hasher.finalize());
    if !actual.eq_ignore_ascii_case(expected_hex) {
        bail!("SHA-256 mismatch: expected {expected_hex}, got {actual}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_sha256sum_output() {
        let raw = "97B35AABA90606C965830CB20FC7C0942B9D84ED868C63A9921D20E7F4E90942  FlowDownload-v2.0.0.ipa\n";
        assert_eq!(
            parse_sha256_text(raw).as_deref(),
            Some("97b35aaba90606c965830cb20fc7c0942b9d84ed868c63a9921d20e7f4e90942")
        );
    }

    #[test]
    fn compares_semver_versions() {
        assert!(parse_semver_key("v2.0.0") > parse_semver_key("1.0.0"));
        assert!(parse_semver_key("v3.1.0") > parse_semver_key("2.9.9"));
        assert!(parse_semver_key("1.10.0") > parse_semver_key("1.2.0"));
    }

    #[test]
    fn converts_github_release_to_alt_version() {
        let release = GitHubRelease {
            tag_name: "v3.0.0".to_string(),
            published_at: Some("2026-12-01T12:10:47Z".to_string()),
            assets: vec![
                GitHubAsset {
                    name: "FlowDownload-v3.0.0.ipa.sha256".to_string(),
                    size: 90,
                    browser_download_url: "https://example.com/sha".to_string(),
                },
                GitHubAsset {
                    name: "FlowDownload-v3.0.0.ipa".to_string(),
                    size: 12_727_282,
                    browser_download_url: "https://example.com/FlowDownload-v3.0.0.ipa".to_string(),
                },
            ],
        };

        let v = release_to_alt_version(release, Some("abc".to_string())).unwrap();
        assert_eq!(v.version, "3.0.0");
        assert_eq!(v.date, "2026-12-01");
        assert_eq!(v.size, 12_727_282);
        assert_eq!(v.download_url, "https://example.com/FlowDownload-v3.0.0.ipa");
        assert_eq!(v.sha256.as_deref(), Some("abc"));
    }
}

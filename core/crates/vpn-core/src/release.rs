// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.
//! Finds and downloads a newer TunRay for Android from its GitHub releases. The checksum file of the newest release
//! names the APK, so one small request tells whether there is one and what it has to hash to.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use reqwest::{Client, StatusCode, header};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const SUMS: &str = "SHA256SUMS.txt";
const CONNECT: Duration = Duration::from_secs(20);
/// How long a download may go without a byte before another route takes over.
const STALL: Duration = Duration::from_secs(45);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub sha256: String,
    /// The APK's size, when the server told it.
    pub size: Option<u64>,
    /// It was downloaded before and only has to be checked again.
    #[serde(default)]
    pub here: bool,
}

/// The download came whole but isn't the file the release names.
#[derive(Debug, thiserror::Error)]
#[error("the download doesn't match the release's checksum")]
pub struct Damaged;

fn apk(version: &str) -> String {
    format!("TunRay_{version}_android-universal.apk")
}

/// `1.2.3` as numbers. Anything else, such as a test version, isn't offered.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.');
    let found = [parts.next()?, parts.next()?, parts.next()?];
    if parts.next().is_some() || found.iter().any(|p| p.is_empty() || p.len() > 4 || !p.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    Some([found[0].parse().ok()?, found[1].parse().ok()?, found[2].parse().ok()?])
}

/// A finished version also replaces its own test versions.
fn newer(version: &str, current: &str) -> bool {
    let (base, test) = current.split_once('-').map_or((current, false), |(base, _)| (base, true));
    match (numbers(version), numbers(base)) {
        (Some(new), Some(old)) => new > old || test && new == old,
        _ => false,
    }
}

/// The APK a checksum file names, if it is newer than `current`.
fn listed(sums: &str, current: &str) -> Option<(String, String)> {
    sums.lines().find_map(|line| {
        let (hash, name) = line.trim().split_once(char::is_whitespace)?;
        let version = name.trim_start().trim_start_matches('*').strip_prefix("TunRay_")?.strip_suffix("_android-universal.apk")?;
        let whole = hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit());
        (whole && newer(version, current)).then(|| (version.to_string(), hash.to_ascii_lowercase()))
    })
}

fn client(proxy: Option<&str>) -> Result<Client> {
    let mut b = Client::builder().connect_timeout(CONNECT).read_timeout(STALL).user_agent("TunRay").dns_resolver(Arc::new(crate::doh::WithBackup));
    if let Some(p) = proxy {
        b = b.proxy(reqwest::Proxy::all(p)?);
    }
    Ok(b.build()?)
}

/// The newest published release, if it has an APK newer than `current`. `releases` is the page that lists them all.
pub async fn check(releases: &str, current: &str, proxy: Option<&str>) -> Result<Option<Release>> {
    let client = client(proxy)?;
    let sums = client.get(format!("{releases}/latest/download/{SUMS}")).timeout(CONNECT).send().await?;
    if sums.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let Some((version, sha256)) = listed(&sums.error_for_status()?.text().await?, current) else { return Ok(None) };
    let head = client.head(format!("{releases}/download/v{version}/{}", apk(&version))).timeout(CONNECT).send().await?;
    if head.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let size = head.error_for_status()?.headers().get(header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()?.parse().ok());
    Ok(Some(Release { version, sha256, size, here: false }))
}

async fn hash(path: &Path) -> Result<String> {
    let mut file = tokio::fs::File::open(path).await?;
    let mut sum = Sha256::new();
    let mut part = vec![0; 256 * 1024];
    loop {
        let n = file.read(&mut part).await?;
        if n == 0 {
            return Ok(hex::encode(sum.finalize()));
        }
        sum.update(&part[..n]);
    }
}

/// Downloads a release's APK into `dir`, going on from where an earlier try stopped, and returns it once its checksum
/// is right. `on` hears how much is there and how much there will be.
pub async fn download(releases: &str, version: &str, sha256: &str, dir: &Path, proxy: Option<&str>, mut on: impl FnMut(u64, Option<u64>)) -> Result<PathBuf> {
    if numbers(version).is_none() {
        bail!("not a release version");
    }
    let done = dir.join(apk(version));
    if done.exists() {
        if hash(&done).await? == sha256 {
            return Ok(done);
        }
        tokio::fs::remove_file(&done).await?;
    }
    // Named by its checksum too, so a file that was replaced in the release never continues the old one.
    let part = dir.join(format!("{}.part", sha256.get(..16).context("not a checksum")?));
    if !part.exists() {
        clear(dir).await;
        tokio::fs::create_dir_all(dir).await?;
    }
    let mut file = tokio::fs::OpenOptions::new().create(true).append(true).open(&part).await?;
    let mut have = file.metadata().await?.len();
    let mut get = client(proxy)?.get(format!("{releases}/download/v{version}/{}", apk(version)));
    if have > 0 {
        get = get.header(header::RANGE, format!("bytes={have}-"));
    }
    let mut reply = get.send().await?;
    // The whole file was there already when the last try ended.
    let whole = have > 0 && reply.status() == StatusCode::RANGE_NOT_SATISFIABLE;
    if !whole {
        reply = reply.error_for_status()?;
        if have > 0 && reply.status() != StatusCode::PARTIAL_CONTENT {
            file.set_len(0).await?;
            have = 0;
        }
        let total = reply.content_length().map(|n| n + have);
        on(have, total);
        while let Some(chunk) = reply.chunk().await? {
            file.write_all(&chunk).await?;
            have += chunk.len() as u64;
            on(have, total);
        }
        file.sync_all().await?;
        if total.is_some_and(|t| t != have) {
            bail!("the download ended early");
        }
    }
    drop(file);
    if hash(&part).await? != sha256 {
        tokio::fs::remove_file(&part).await?;
        return Err(Damaged.into());
    }
    tokio::fs::rename(&part, &done).await?;
    Ok(done)
}

pub fn is_here(dir: &Path, version: &str) -> bool {
    dir.join(apk(version)).exists()
}

/// Removes what earlier versions left behind.
pub async fn clear(dir: &Path) {
    let _ = tokio::fs::remove_dir_all(dir).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use tokio::net::TcpListener;

    const FILE: &[u8] = b"an apk that is long enough to be cut in two";

    fn sum() -> String {
        hex::encode(Sha256::digest(FILE))
    }

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tunray-release-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    /// A release page. `cut` ends the first download after that many bytes.
    async fn page(sums: String, cut: Option<usize>, body: &'static [u8]) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = format!("http://{}/releases", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let seen = asked.clone();
        tokio::spawn(async move {
            let mut cut = cut;
            loop {
                let (mut s, _) = listener.accept().await.unwrap();
                let mut head = Vec::new();
                while !head.ends_with(b"\r\n\r\n") {
                    let mut b = [0; 1];
                    if s.read(&mut b).await.unwrap_or(0) == 0 {
                        break;
                    }
                    head.push(b[0]);
                }
                let head = String::from_utf8_lossy(&head).to_ascii_lowercase();
                let first = head.lines().next().unwrap_or_default().to_string();
                let from: usize = head.lines().find_map(|l| l.strip_prefix("range: bytes=")?.strip_suffix('-')?.parse().ok()).unwrap_or(0);
                seen.lock().unwrap().push(format!("{} {from}", first.split(' ').next().unwrap()));
                let (code, whole) = if first.contains("sha256sums") {
                    if sums.is_empty() { ("404 Not Found", &b""[..]) } else { ("200 OK", sums.as_bytes()) }
                } else if from >= body.len() {
                    ("416 Range Not Satisfiable", &b""[..])
                } else {
                    (if from > 0 { "206 Partial Content" } else { "200 OK" }, &body[from..])
                };
                let _ = s.write_all(format!("HTTP/1.1 {code}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", whole.len()).as_bytes()).await;
                if !first.starts_with("head") {
                    let end = if first.contains(".apk") { cut.take() } else { None }.unwrap_or(whole.len());
                    let _ = s.write_all(&whole[..end]).await;
                }
                let _ = s.shutdown().await;
            }
        });
        (at, asked)
    }

    #[test]
    fn only_a_newer_finished_version_counts() {
        for (version, current, want) in [
            ("0.3.1", "0.3.0", true),
            ("0.10.0", "0.9.9", true),
            ("0.3.0", "0.3.0", false),
            ("0.2.9", "0.3.0", false),
            ("0.3.0", "0.3.0-dev.2", true),
            ("0.2.9", "0.3.0-dev.2", false),
            ("0.4.0-rc.1", "0.3.0", false),
            ("../../x", "0.3.0", false),
            ("1.2", "0.3.0", false),
        ] {
            assert_eq!(newer(version, current), want, "{version} over {current}");
        }
    }

    #[test]
    fn finds_the_apk_among_the_other_files() {
        let h = sum();
        let sums = format!("{h}  TunRay_0.4.0_x64-setup.exe\n{}  TunRay_0.4.0_android-universal.apk\n", h.to_uppercase());
        assert_eq!(listed(&sums, "0.3.0"), Some(("0.4.0".into(), h.clone())));
        assert_eq!(listed(&sums, "0.4.0"), None);
        // A release for Windows alone, and a line that isn't a checksum.
        assert_eq!(listed(&format!("{h}  TunRay_0.4.0_x64-setup.exe\n"), "0.3.0"), None);
        assert_eq!(listed("abc  TunRay_0.4.0_android-universal.apk\n", "0.3.0"), None);
        // The APKs for one processor type stand before and after it, each with a checksum of its own.
        let all: String = ["arm64", "armv7", "universal", "x86", "x86_64"].iter().zip('1'..).map(|(cpu, n)| format!("{}  TunRay_0.4.0_android-{cpu}.apk\n", n.to_string().repeat(64))).collect();
        assert_eq!(listed(&all, "0.3.0"), Some(("0.4.0".into(), "3".repeat(64))));
        assert_eq!(listed(&all.replace("universal", "other"), "0.3.0"), None);
    }

    #[tokio::test]
    async fn a_release_without_checksums_is_not_an_error() {
        let (at, _) = page(String::new(), None, FILE).await;
        assert_eq!(check(&at, "0.3.0", None).await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_cut_download_goes_on_where_it_stopped() {
        let (at, asked) = page(format!("{}  TunRay_0.4.0_android-universal.apk\n", sum()), Some(10), FILE).await;
        let dir = folder("cut");
        let r = check(&at, "0.3.0", None).await.unwrap().unwrap();
        assert_eq!(r.size, Some(FILE.len() as u64));
        assert!(download(&at, &r.version, &r.sha256, &dir, None, |_, _| {}).await.is_err());
        let mut told = Vec::new();
        let file = download(&at, &r.version, &r.sha256, &dir, None, |have, all| told.push((have, all))).await.unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), FILE);
        assert_eq!(told.first(), Some(&(10, Some(FILE.len() as u64))));
        assert_eq!(told.last(), Some(&(FILE.len() as u64, Some(FILE.len() as u64))));
        // Once it's there, nothing is asked again.
        download(&at, &r.version, &r.sha256, &dir, None, |_, _| {}).await.unwrap();
        assert_eq!(*asked.lock().unwrap(), ["get 0", "head 0", "get 0", "get 10"]);
    }

    #[tokio::test]
    async fn another_file_is_thrown_away() {
        let (at, _) = page(String::new(), None, b"something else").await;
        let dir = folder("other");
        let e = download(&at, "0.4.0", &sum(), &dir, None, |_, _| {}).await.unwrap_err();
        assert!(e.is::<Damaged>());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
    }
}

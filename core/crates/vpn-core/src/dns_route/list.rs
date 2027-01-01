// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

//! The signed list of what an update is made of.

use anyhow::{Context, Result, bail};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const MAX_LIST: usize = 256 * 1024;
const MAX_PACKAGE: u64 = 32 * 1024 * 1024;
const MAX_FILE: u64 = 200 * 1024 * 1024;
/// Blocks that share one hash. A forged block costs this many questions, and a hash for each block would make the list
/// itself large.
pub const GROUP: usize = 16;

/// An installed file the difference was made from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Base {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

/// One way to the new installer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Package {
    /// The label its blocks are under.
    pub set: String,
    pub size: u64,
    pub block: u32,
    /// The first 16 bytes of the SHA-256 of each group of blocks, in hex.
    pub groups: Vec<String>,
    /// The files it needs, in the order the difference was made from.
    pub base: Vec<Base>,
}

impl Package {
    pub fn blocks(&self) -> u64 {
        self.size.div_ceil(u64::from(self.block))
    }

    /// Where a group starts, and how long it is.
    pub fn span(&self, group: usize) -> (u64, usize) {
        let full = u64::from(self.block) * GROUP as u64;
        let from = full * group as u64;
        (from, (self.size.saturating_sub(from)).min(full) as usize)
    }

    pub fn holds(&self, group: usize, data: &[u8]) -> bool {
        self.groups.get(group).is_some_and(|h| *h == short_hash(data))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct List {
    pub version: String,
    /// The system and processor, so a list for another one can't be passed off as this one's.
    pub target: String,
    pub size: u64,
    pub sha256: String,
    /// The installer's own signature, as the updater wants it.
    pub signature: String,
    pub packages: Vec<Package>,
}

pub fn short_hash(data: &[u8]) -> String {
    hex::encode(&Sha256::digest(data)[..16])
}

/// `1.2.3` as numbers. Test versions aren't sent this way.
fn numbers(version: &str) -> Option<[u32; 3]> {
    let parts: Vec<&str> = version.split('.').collect();
    let [a, b, c] = parts[..] else { return None };
    let n = |s: &str| s.bytes().all(|b| b.is_ascii_digit()).then(|| s.parse().ok()).flatten();
    Some([n(a)?, n(b)?, n(c)?])
}

pub fn newer(version: &str, current: &str) -> bool {
    let (base, test) = current.split_once('-').map_or((current, false), |(base, _)| (base, true));
    match (numbers(version), numbers(base)) {
        (Some(new), Some(old)) => new > old || test && new == old,
        _ => false,
    }
}

/// Both the key and the signature are base64 around minisign's own text, as Tauri keeps them.
fn unwrap_text(s: &str) -> Result<String> {
    String::from_utf8(STANDARD.decode(s.trim())?).context("not text")
}

/// Checks `data` and returns the trusted comment, which is signed too.
pub fn verify(key: &str, signature: &str, data: &[u8]) -> Result<String> {
    let key = PublicKey::decode(&unwrap_text(key)?).context("the update key")?;
    let signature = Signature::decode(&unwrap_text(signature)?).context("the signature")?;
    key.verify(data, &signature, false).context("the signature doesn't match")?;
    Ok(signature.trusted_comment().to_string())
}

/// The version an installer's signature was made for.
pub fn signed_version(comment: &str) -> Option<&str> {
    comment.split(['\t', ' ']).find_map(|p| p.strip_prefix("version:"))
}

/// Opens a list as it comes over DNS: the signature, a line break, then the list.
pub fn open(key: &str, blob: &[u8], target: &str, current: &str) -> Result<List> {
    if blob.len() > MAX_LIST {
        bail!("the list is too long");
    }
    let at = blob.iter().position(|b| *b == b'\n').context("the list has no signature")?;
    verify(key, std::str::from_utf8(&blob[..at])?, &blob[at + 1..])?;
    let list: List = serde_json::from_slice(&blob[at + 1..]).context("the list can't be read")?;
    if list.target != target {
        bail!("the list is for {}", list.target);
    }
    if !newer(&list.version, current) {
        bail!("{} isn't newer than {current}", list.version);
    }
    check(&list)?;
    Ok(list)
}

fn check(list: &List) -> Result<()> {
    if list.size == 0 || list.size > MAX_FILE {
        bail!("the installer's size can't be right");
    }
    for p in &list.packages {
        let label = !p.set.is_empty() && p.set.len() <= 16 && p.set.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
        if !label || p.size == 0 || p.size > MAX_PACKAGE || !(200..=1000).contains(&p.block) || p.groups.len() as u64 != p.blocks().div_ceil(GROUP as u64) {
            bail!("the list describes a package that can't be right");
        }
        if p.base.iter().any(|b| b.path.contains(['\\', ':']) || b.path.split('/').any(|s| s.is_empty() || s == "." || s == "..")) {
            bail!("the list names a file outside TunRay's folder");
        }
        if p.base.iter().try_fold(0u64, |sum, b| sum.checked_add(b.size)).is_none_or(|sum| sum > MAX_FILE) {
            bail!("the list needs too much of what is installed");
        }
    }
    Ok(())
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub fn package(data: &[u8], block: u32) -> Package {
        let groups = data.chunks(block as usize * GROUP).map(short_hash).collect();
        Package { set: "a1".into(), size: data.len() as u64, block, groups, base: vec![] }
    }

    fn list() -> List {
        List { version: "0.3.2".into(), target: "windows-x86_64".into(), size: 10, sha256: String::new(), signature: String::new(), packages: vec![package(&[1; 20_000], 800)] }
    }

    #[test]
    fn a_sound_list_passes_and_a_broken_one_does_not() {
        assert!(check(&list()).is_ok());
        let bad = |change: fn(&mut List)| {
            let mut l = list();
            change(&mut l);
            assert!(check(&l).is_err());
        };
        bad(|l| l.size = MAX_FILE + 1);
        bad(|l| l.packages[0].size = u64::MAX);
        bad(|l| l.packages[0].block = 0);
        bad(|l| l.packages[0].set = "a.b".into());
        bad(|l| drop(l.packages[0].groups.pop()));
        for path in ["../x", "/x", "a//b", "C:/x", "a\\b", ""] {
            let mut l = list();
            l.packages[0].base.push(Base { path: path.into(), size: 1, sha256: String::new() });
            assert!(check(&l).is_err(), "{path}");
        }
        let mut l = list();
        l.packages[0].base = vec![Base { path: "a".into(), size: u64::MAX, sha256: String::new() }; 2];
        assert!(check(&l).is_err());
    }

    #[test]
    fn groups_cover_the_package_exactly() {
        let data = vec![1; 20_001];
        let p = package(&data, 800);
        assert_eq!(p.blocks(), 26);
        assert_eq!((p.span(0), p.span(1)), ((0, 12_800), (12_800, 7_201)));
        assert!(p.holds(1, &data[12_800..]) && !p.holds(1, &data[..7_200]) && !p.holds(2, &[]));
    }

    #[test]
    fn only_finished_newer_versions_are_taken() {
        assert!(newer("0.3.2", "0.3.1") && newer("0.3.2", "0.3.2-dev.1") && newer("0.10.0", "0.9.9"));
        assert!(!newer("0.3.1", "0.3.1") && !newer("0.3.0", "0.3.1") && !newer("0.3.2-dev.1", "0.3.1") && !newer("", "0.3.1") && !newer("1.2.3.4", "0.3.1"));
        assert_eq!(signed_version("timestamp:1\tfile:TunRay.exe\tversion:0.3.1"), Some("0.3.1"));
        assert_eq!(signed_version("timestamp:1"), None);
    }

    #[test]
    fn unsigned_lists_are_refused() {
        assert!(open("", b"{}", "windows-x86_64", "0.3.1").is_err());
        assert!(open("AAAA", b"AAAA\n{}", "windows-x86_64", "0.3.1").is_err());
        assert!(open("AAAA", &vec![b'\n'; MAX_LIST + 1], "windows-x86_64", "0.3.1").is_err());
    }
}

// SPDX-License-Identifier: LicenseRef-PolyForm-Shield-1.0.0
// Copyright 2026 Mahan Imanian. See LICENSE.

//! Puts the new installer together from what is installed and the difference that was fetched.

use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use sha2::{Digest, Sha256};

use super::list::{List, Package, signed_version, verify};

/// Enough to reach back over the installed files from the end of the installer.
const WINDOW_LOG: u32 = 28;

/// The installed files a difference builds on, one after the other. `None` when one of them isn't what it was made from.
fn base(p: &Package, installed: &Path) -> Option<Vec<u8>> {
    let mut all = Vec::with_capacity(usize::try_from(p.base.iter().map(|b| b.size).sum::<u64>()).ok()?);
    for b in &p.base {
        let from = all.len();
        let file = std::fs::File::open(installed.join(&b.path)).ok()?;
        if file.metadata().ok()?.len() != b.size {
            return None;
        }
        file.take(b.size).read_to_end(&mut all).ok()?;
        if hex::encode(Sha256::digest(&all[from..])) != b.sha256 {
            return None;
        }
    }
    Some(all)
}

/// The smallest package that works with the files installed here.
pub fn pick<'a>(list: &'a List, installed: &Path) -> Option<&'a Package> {
    let mut packages: Vec<&Package> = list.packages.iter().collect();
    packages.sort_by_key(|p| p.size);
    packages.into_iter().find(|p| base(p, installed).is_some())
}

/// Writes the installer next to the fetched `package` file and returns it, checked against the signed list and its own
/// signature.
pub fn rebuild(key: &str, list: &List, p: &Package, installed: &Path, package: &Path) -> Result<PathBuf> {
    let base = base(p, installed).context("a file of TunRay's changed since the update was picked")?;
    let out = package.with_extension("new");
    let made = write(&base, package, &out, list.size).and_then(|()| {
        drop(base);
        let data = std::fs::read(&out)?;
        if data.len() as u64 != list.size || hex::encode(Sha256::digest(&data)) != list.sha256 {
            bail!("the rebuilt installer isn't the one the list names");
        }
        let comment = verify(key, &list.signature, &data)?;
        if signed_version(&comment) != Some(list.version.as_str()) {
            bail!("the installer was signed for another version");
        }
        Ok(())
    });
    if let Err(e) = made {
        let _ = std::fs::remove_file(&out);
        return Err(e);
    }
    Ok(out)
}

/// Stops one byte past `limit`, so a package made to unpack to something huge can't fill the disk.
fn write(base: &[u8], package: &Path, out: &Path, limit: u64) -> Result<()> {
    let mut from = zstd::stream::read::Decoder::with_ref_prefix(BufReader::new(std::fs::File::open(package)?), base)?;
    from.window_log_max(WINDOW_LOG)?;
    let mut to = std::fs::File::create(out)?;
    std::io::copy(&mut from.take(limit + 1), &mut to).context("the difference can't be unpacked")?;
    to.flush()?;
    to.sync_all()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::list::Base;
    use super::super::list::tests::package;
    use super::*;

    fn noise(seed: u32, len: usize) -> Vec<u8> {
        let mut x = seed;
        (0..len)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 17;
                x ^= x << 5;
                x as u8
            })
            .collect()
    }

    fn difference(old: &[u8], new: &[u8]) -> Vec<u8> {
        let mut e = zstd::stream::write::Encoder::with_ref_prefix(Vec::new(), 3, old).unwrap();
        e.window_log(24).unwrap();
        e.long_distance_matching(true).unwrap();
        e.write_all(new).unwrap();
        e.finish().unwrap()
    }

    fn base_of(path: &str, data: &[u8]) -> Base {
        Base { path: path.into(), size: data.len() as u64, sha256: hex::encode(Sha256::digest(data)) }
    }

    #[test]
    fn a_small_difference_gives_the_whole_file_back() {
        let d = std::env::temp_dir().join(format!("tunray-rebuild-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("cores")).unwrap();
        let (a, b) = (noise(1, 600_000), noise(2, 900_000));
        std::fs::write(d.join("a.exe"), &a).unwrap();
        std::fs::write(d.join("cores/b.exe"), &b).unwrap();
        let new = [&noise(3, 5_000)[..], &b, &noise(4, 3_000), &a].concat();
        let diff = difference(&[&a[..], &b].concat(), &new);
        assert!(diff.len() < 20_000, "{}", diff.len());
        let file = d.join("a1.part");
        std::fs::write(&file, &diff).unwrap();
        let mut small = package(&diff, 800);
        small.base = vec![base_of("a.exe", &a), base_of("cores/b.exe", &b)];
        let whole = Package { size: diff.len() as u64 + 1, base: vec![], set: "a2".into(), ..small.clone() };
        let list =
            List { version: "0.3.2".into(), target: "t".into(), size: new.len() as u64, sha256: hex::encode(Sha256::digest(&new)), signature: "AAAA".into(), packages: vec![whole, small.clone()] };

        assert_eq!(pick(&list, &d).unwrap().set, "a1");
        let old = base(&small, &d).unwrap();
        let out = d.join("out");
        write(&old, &file, &out, list.size).unwrap();
        assert!(std::fs::read(&out).unwrap() == new);
        write(&old, &file, &out, 1000).unwrap();
        assert_eq!(std::fs::metadata(&out).unwrap().len(), 1001, "no more than was announced");

        // Right content, but nothing signed it.
        assert!(rebuild("AAAA", &list, &small, &d, &file).is_err());
        assert!(!d.join("a1.new").exists());

        let mut other = a.clone();
        other[5] ^= 1;
        std::fs::write(d.join("a.exe"), other).unwrap();
        assert_eq!(pick(&list, &d).unwrap().set, "a2", "a changed file rules the small one out");
        assert!(rebuild("AAAA", &list, &small, &d, &file).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}

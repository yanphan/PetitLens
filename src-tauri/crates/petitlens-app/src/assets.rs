//! Image pack: the catalog icons are not bundled with the app. The pack is pinned in
//! `resources/assets-pack.json` (version, size, SHA-256, URL), downloaded once after install,
//! checked against the pin, and extracted to `<data dir>/images-v<N>/`.

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use sha2::{Digest, Sha256};

/// Header the app sends with the download, so a host (a Cloudflare Worker, say) can refuse
/// requests that do not come from the app. It keeps browsers and hotlinks out, not a determined user.
pub const CLIENT_HEADER: &str = "X-Petit-Client";

#[derive(Debug, Clone, Deserialize)]
pub struct AssetPack {
    pub pack_version: u32,
    pub file: String,
    pub size: u64,
    pub sha256: String,
    pub count: u32,
    /// Empty while no host is set up.
    #[serde(default)]
    pub url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stage {
    Download,
    Verify,
    Extract,
}

#[derive(Debug, Clone, Copy)]
pub struct Progress {
    pub stage: Stage,
    pub done: u64,
    pub total: u64,
}

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Http(String),
    Hash { expected: String, got: String },
    Zip(String),
    NoSource,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "không ghi được vào ổ đĩa ({e})"),
            Error::Http(e) => write!(f, "không tải được, hãy kiểm tra mạng rồi thử lại ({e})"),
            Error::Hash { .. } => write!(f, "file tải về bị lỗi, hãy thử lại"),
            Error::Zip(e) => write!(f, "file tải về bị lỗi, hãy thử lại ({e})"),
            Error::NoSource => write!(f, "bản này không tải được hình cá"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Where the pack comes from: the pinned URL, or a local zip (dev builds, offline installs).
pub enum Source<'a> {
    Url { url: &'a str, client: &'a str },
    File(&'a Path),
}

impl AssetPack {
    pub fn load(path: &Path) -> io::Result<Self> {
        serde_json::from_slice(&fs::read(path)?).map_err(io::Error::other)
    }

    pub fn dir(&self, data_dir: &Path) -> PathBuf {
        data_dir.join(format!("images-v{}", self.pack_version))
    }

    /// True once this exact pack (same SHA-256) has been extracted completely.
    pub fn is_installed(&self, data_dir: &Path) -> bool {
        fs::read_to_string(self.dir(data_dir).join(".complete"))
            .is_ok_and(|s| s.trim().eq_ignore_ascii_case(&self.sha256))
    }
}

/// Downloads (or copies), verifies and extracts the pack; returns its folder.
/// Nothing replaces the installed folder until the new one is complete.
pub fn install(
    pack: &AssetPack,
    data_dir: &Path,
    source: Source<'_>,
    mut progress: impl FnMut(Progress),
) -> Result<PathBuf> {
    fs::create_dir_all(data_dir)?;
    let part = data_dir.join(format!("{}.part", pack.file));
    let got = match source {
        Source::Url { url, client } => {
            if url.is_empty() {
                return Err(Error::NoSource);
            }
            fetch(url, client, &part, pack.size, &mut progress)?
        }
        Source::File(path) => {
            progress(Progress {
                stage: Stage::Verify,
                done: 0,
                total: pack.size,
            });
            fs::copy(path, &part)?;
            hash_file(&part)?
        }
    };
    if !got.eq_ignore_ascii_case(&pack.sha256) {
        let _ = fs::remove_file(&part);
        return Err(Error::Hash {
            expected: pack.sha256.clone(),
            got,
        });
    }

    let dir = pack.dir(data_dir);
    let tmp = data_dir.join(format!("images-v{}.tmp", pack.pack_version));
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp)?;
    extract(&part, &tmp, &mut progress)?;
    fs::write(tmp.join(".complete"), &pack.sha256)?;
    let _ = fs::remove_dir_all(&dir);
    fs::rename(&tmp, &dir)?;
    let _ = fs::remove_file(&part);
    remove_old_packs(data_dir, pack.pack_version);
    Ok(dir)
}

fn fetch(
    url: &str,
    client: &str,
    part: &Path,
    size: u64,
    progress: &mut impl FnMut(Progress),
) -> Result<String> {
    let response = ureq::get(url)
        .header(CLIENT_HEADER, client)
        .call()
        .map_err(|e| Error::Http(e.to_string()))?;
    let mut reader = response.into_body().into_reader();
    let mut out = File::create(part)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| Error::Http(e.to_string()))?;
        if n == 0 {
            break;
        }
        done += n as u64;
        if done > size {
            return Err(Error::Http("file lớn hơn dự kiến".into()));
        }
        hasher.update(&buf[..n]);
        out.write_all(&buf[..n])?;
        progress(Progress {
            stage: Stage::Download,
            done,
            total: size,
        });
    }
    out.flush()?;
    Ok(format!("{:x}", hasher.finalize()))
}

fn hash_file(path: &Path) -> Result<String> {
    let mut f = File::open(path)?;
    let mut hasher = Sha256::new();
    io::copy(&mut f, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

fn extract(zip_path: &Path, into: &Path, progress: &mut impl FnMut(Progress)) -> Result<()> {
    let mut archive =
        zip::ZipArchive::new(File::open(zip_path)?).map_err(|e| Error::Zip(e.to_string()))?;
    let total = archive.len() as u64;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| Error::Zip(e.to_string()))?;
        // enclosed_name rejects absolute paths and `..`, so nothing lands outside `into`.
        let Some(rel) = entry.enclosed_name() else {
            return Err(Error::Zip(format!("đường dẫn không hợp lệ ở mục {i}")));
        };
        let dest = into.join(rel);
        if entry.is_dir() {
            fs::create_dir_all(&dest)?;
        } else {
            if let Some(parent) = dest.parent() {
                fs::create_dir_all(parent)?;
            }
            io::copy(&mut entry, &mut File::create(&dest)?)?;
        }
        progress(Progress {
            stage: Stage::Extract,
            done: i as u64 + 1,
            total,
        });
    }
    Ok(())
}

fn remove_old_packs(data_dir: &Path, keep: u32) {
    let Ok(entries) = fs::read_dir(data_dir) else {
        return;
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let old = name
            .strip_prefix("images-v")
            .and_then(|v| v.parse::<u32>().ok())
            .is_some_and(|v| v != keep);
        if old && e.path().is_dir() {
            let _ = fs::remove_dir_all(e.path());
        }
    }
}

/// Maps a request path such as `/images/fish/41006.webp` to a file in the pack folder.
/// Only plain `images/<folder>/<name>.webp` paths are served.
pub fn resolve(pack_dir: &Path, request_path: &str) -> Option<PathBuf> {
    let rel = request_path.trim_start_matches('/');
    let parts: Vec<&str> = rel.split('/').collect();
    let plain = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    };
    let ok = parts.len() == 3
        && parts[0] == "images"
        && plain(parts[1])
        && parts[2].strip_suffix(".webp").is_some_and(plain);
    ok.then(|| pack_dir.join(parts[0]).join(parts[1]).join(parts[2]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zip_bytes(entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = io::Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut out);
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            for (name, data) in entries {
                w.start_file(*name, opts).unwrap();
                w.write_all(data).unwrap();
            }
            w.finish().unwrap();
        }
        out.into_inner()
    }

    fn sha(data: &[u8]) -> String {
        format!("{:x}", Sha256::digest(data))
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("petit-assets-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn installs_a_matching_pack_and_drops_older_ones() {
        let root = temp("ok");
        let zip = zip_bytes(&[("images/fish/41001.webp", b"fish")]);
        let src = root.join("images-v2.zip");
        fs::write(&src, &zip).unwrap();
        let data = root.join("data");
        fs::create_dir_all(data.join("images-v1/images")).unwrap();
        let pack = AssetPack {
            pack_version: 2,
            file: "images-v2.zip".into(),
            size: zip.len() as u64,
            sha256: sha(&zip),
            count: 1,
            url: String::new(),
        };
        let dir = install(&pack, &data, Source::File(&src), |_| {}).unwrap();
        assert_eq!(
            fs::read(dir.join("images/fish/41001.webp")).unwrap(),
            b"fish"
        );
        assert!(pack.is_installed(&data));
        assert!(!data.join("images-v1").exists());
        assert!(!data.join("images-v2.zip.part").exists());
    }

    #[test]
    fn refuses_a_pack_with_the_wrong_hash() {
        let root = temp("bad");
        let zip = zip_bytes(&[("images/fish/41001.webp", b"fish")]);
        let src = root.join("images-v1.zip");
        fs::write(&src, &zip).unwrap();
        let data = root.join("data");
        let pack = AssetPack {
            pack_version: 1,
            file: "images-v1.zip".into(),
            size: zip.len() as u64,
            sha256: "00".repeat(32),
            count: 1,
            url: String::new(),
        };
        assert!(matches!(
            install(&pack, &data, Source::File(&src), |_| {}),
            Err(Error::Hash { .. })
        ));
        assert!(!pack.is_installed(&data));
        assert!(!pack.dir(&data).exists());
    }

    #[test]
    fn needs_a_url_or_a_file() {
        let root = temp("nourl");
        let pack = AssetPack {
            pack_version: 1,
            file: "images-v1.zip".into(),
            size: 1,
            sha256: "00".repeat(32),
            count: 1,
            url: String::new(),
        };
        let r = install(
            &pack,
            &root,
            Source::Url {
                url: "",
                client: "test",
            },
            |_| {},
        );
        assert!(matches!(r, Err(Error::NoSource)));
    }

    #[test]
    fn resolves_only_plain_webp_paths() {
        let dir = Path::new("C:/packs/images-v1");
        assert_eq!(
            resolve(dir, "/images/fish/41006.webp"),
            Some(dir.join("images").join("fish").join("41006.webp"))
        );
        for bad in [
            "/images/../secret.webp",
            "/images/fish/../../x.webp",
            "/images/fish/a.png",
            "/other/fish/a.webp",
            "/images/fish/sub/a.webp",
            "/images//a.webp",
            "/images/fish/a b.webp",
        ] {
            assert_eq!(resolve(dir, bad), None, "{bad}");
        }
    }
}

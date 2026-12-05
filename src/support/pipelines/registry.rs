use std::io::{ErrorKind, Read};
use std::path::{Path, PathBuf};

use laravel::model::create;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::fs::{self, File, OpenOptions};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::models::{NodeArchitecture, PipelineArtifact, PipelineRun};

const MAX_REPORT_SIZE: u64 = 32 * 1024 * 1024;
const MAX_PACKAGE_SIZE: u64 = 512 * 1024 * 1024;
const REPORTS: [(&str, &str); 5] = [
    ("sbom", "sbom.cdx.json"),
    ("vulnerabilities", "vulnerabilities.json"),
    ("tests", "tests.xml"),
    ("doctests", "doctests.log"),
    ("coverage", "coverage.json"),
];
pub const APP_PACKAGES: [(&str, &str); 2] = [
    ("package-linux-arm64", "app-linux-arm64.tar.gz"),
    ("package-linux-amd64", "app-linux-amd64.tar.gz"),
];
const LIBRARY_PACKAGE: [(&str, &str); 1] = [("package", "artifact")];

pub fn required_outputs(kind: &str) -> impl Iterator<Item = (&'static str, &'static str)> {
    let packages: &[_] = if kind == "laravel_rust_app" {
        &APP_PACKAGES
    } else {
        &LIBRARY_PACKAGE
    };
    packages.iter().copied().chain(REPORTS)
}

pub fn package_architecture(role: &str) -> Option<NodeArchitecture> {
    match role {
        "package-linux-arm64" => Some(NodeArchitecture::Aarch64),
        "package-linux-amd64" => Some(NodeArchitecture::X86_64),
        _ => None,
    }
}

pub fn is_package(role: &str) -> bool {
    role == "package" || package_architecture(role).is_some()
}

pub async fn bundle_architecture(path: PathBuf) -> laravel::Result<Option<NodeArchitecture>> {
    Ok(tokio::task::spawn_blocking(move || read_architecture(path)).await?)
}

fn read_architecture(path: PathBuf) -> Option<NodeArchitecture> {
    let file = std::fs::File::open(path).ok()?;
    let decompressed = flate2::read::GzDecoder::new(file).take(64 * 1024 * 1024);
    let mut archive = tar::Archive::new(decompressed);
    for item in archive.entries().ok()?.take(100_000) {
        let mut item = item.ok()?;
        let path = item.path().ok()?;
        if path != Path::new("bin/app") && path != Path::new("./bin/app") {
            continue;
        }
        if !item.header().entry_type().is_file() {
            return None;
        }
        let mut header = [0u8; 20];
        item.read_exact(&mut header).ok()?;
        if header[..6] != *b"\x7fELF\x02\x01" {
            return None;
        }
        return match u16::from_le_bytes([header[18], header[19]]) {
            62 => Some(NodeArchitecture::X86_64),
            183 => Some(NodeArchitecture::Aarch64),
            _ => None,
        };
    }
    None
}

pub const SIGNED_OUTPUTS: [(&str, &str); 3] = [
    ("manifest", "provenance.json"),
    ("signature", "provenance.sig"),
    ("signer", "signer.pem"),
];

#[derive(Serialize)]
pub struct Blob {
    pub role: String,
    pub filename: String,
    pub digest: String,
    pub byte_count: i64,
}

pub fn valid_digest(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

pub fn blob_path(root: &Path, digest: &str) -> laravel::Result<PathBuf> {
    if !valid_digest(digest) {
        return Err(laravel::Error::msg("Invalid artifact digest"));
    }
    Ok(root.join("blobs").join(&digest[..2]).join(digest))
}

pub async fn store(root: &Path, source: &Path, role: &str, filename: &str) -> laravel::Result<Blob> {
    let max_size = if is_package(role) {
        MAX_PACKAGE_SIZE
    } else {
        MAX_REPORT_SIZE
    };
    let meta = fs::symlink_metadata(source).await?;
    if !meta.is_file() || meta.len() > max_size {
        return Err(laravel::Error::msg(format!("Invalid or oversized {role} output")));
    }
    let staging = root.join("staging");
    fs::create_dir_all(&staging).await?;
    let temp = staging.join(laravel::str::uuid7().to_string());
    let result = async {
        let mut dest = OpenOptions::new().create_new(true).write(true).open(&temp).await?;
        let (digest, byte_count) = hash(File::open(source).await?, max_size, Some(&mut dest)).await?;
        dest.sync_all().await?;
        drop(dest);
        let address = blob_path(root, &digest)?;
        fs::create_dir_all(address.parent().expect("blob directory")).await?;
        match fs::hard_link(&temp, &address).await {
            Ok(()) => (),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => verify(root, &digest, byte_count).await?,
            Err(error) => return Err(error.into()),
        }
        Ok(Blob {
            role: role.to_owned(),
            filename: filename.to_owned(),
            digest,
            byte_count,
        })
    }
    .await;
    let _ = fs::remove_file(&temp).await;
    result
}

pub async fn verify(root: &Path, digest: &str, byte_count: i64) -> laravel::Result<()> {
    let address = blob_path(root, digest)?;
    let max_size = u64::try_from(byte_count).map_err(|_| laravel::Error::msg("Invalid artifact size"))?;
    let meta = fs::symlink_metadata(&address).await?;
    if !meta.is_file()
        || meta.len() != max_size
        || max_size > MAX_PACKAGE_SIZE
        || hash(File::open(address).await?, max_size, None).await? != (digest.to_owned(), byte_count)
    {
        return Err(laravel::Error::msg("Registry blob failed digest verification"));
    }
    Ok(())
}

async fn hash(mut file: File, max: u64, mut dest: Option<&mut File>) -> laravel::Result<(String, i64)> {
    let mut sha = Sha256::new();
    let mut buf = vec![0; 64 * 1024];
    let mut size = 0;
    loop {
        let count = file.read(&mut buf).await?;
        if count == 0 {
            break;
        }
        size += count as u64;
        if size > max {
            return Err(laravel::Error::msg("Registry blob exceeds its size limit"));
        }
        sha.update(&buf[..count]);
        if let Some(file) = dest.as_deref_mut() {
            file.write_all(&buf[..count]).await?;
        }
    }
    Ok((hex::encode(sha.finalize()), size as i64))
}

pub async fn register(run: &PipelineRun, blobs: Vec<Blob>) -> laravel::Result<()> {
    for blob in blobs {
        create!(PipelineArtifact {
            run_id: run.id,
            role: blob.role,
            filename: blob.filename,
            digest: blob.digest,
            byte_count: blob.byte_count,
        })
        .await?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn stores_existing_bytes_once_and_detects_changes() {
        let root = std::env::temp_dir().join(laravel::str::uuid7().to_string());
        fs::create_dir(&root).await.unwrap();
        let file = root.join("artifact");
        fs::write(&file, b"test artifact").await.unwrap();
        let first = store(&root, &file, "package", "app.tar.gz").await.unwrap();
        let second = store(&root, &file, "package", "from-other-run.tar.gz").await.unwrap();
        assert_eq!(first.digest, second.digest);
        verify(&root, &first.digest, first.byte_count).await.unwrap();
        assert!(blob_path(&root, "../outside").is_err());
        fs::write(blob_path(&root, &first.digest).unwrap(), b"bad artifact!")
            .await
            .unwrap();
        assert!(verify(&root, &first.digest, first.byte_count).await.is_err());
        fs::remove_dir_all(root).await.unwrap();
    }
}

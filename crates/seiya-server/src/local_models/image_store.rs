//! Permanent private store for image model assets. No downloads, no loads.
use super::storage;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    path::{Path, PathBuf},
};

const ASSETS: [&str; 3] = [
    "diffusion-q4.gguf",
    "text-encoder-q4.gguf",
    "vae-bf16.safetensors",
];

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
pub(crate) struct Asset {
    pub local_name: String,
    pub bytes: u64,
    pub sha256: String,
}

/// The permanent image assets directory, created with private permissions.
pub(crate) fn root() -> Result<PathBuf, String> {
    let base = storage::default_root()?;
    storage::ensure_directory(&base)?;
    let assets = base.join("image-assets");
    storage::ensure_directory(&assets)?;
    Ok(assets)
}

fn selected() -> Result<Vec<Asset>, String> {
    let manifest: serde_json::Value = serde_json::from_str(include_str!(
        "../../../../contracts/benchmarks/image-candidates/v0.1.0/qwen-image21-turbo-q4.json"
    ))
    .map_err(|_| "image_catalog_invalid")?;
    let mut result = Vec::new();
    for (value, expected) in manifest["assets"]
        .as_array()
        .ok_or("image_catalog_invalid")?
        .iter()
        .zip(ASSETS)
    {
        let local_name = value["local_name"]
            .as_str()
            .ok_or("image_catalog_invalid")?;
        if local_name != expected {
            return Err("image_catalog_invalid".into());
        }
        result.push(Asset {
            local_name: local_name.into(),
            bytes: value["bytes"].as_u64().ok_or("image_catalog_invalid")?,
            sha256: value["sha256"]
                .as_str()
                .ok_or("image_catalog_invalid")?
                .into(),
        });
    }
    if result.len() != ASSETS.len() {
        return Err("image_catalog_invalid".into());
    }
    Ok(result)
}

/// Hash a local asset without moving or modifying it. Bound the read.
fn hash_file(path: &Path, limit: u64) -> Result<(u64, String), String> {
    let meta = fs::symlink_metadata(path).map_err(|_| "image_asset_missing")?;
    if !meta.is_file() || meta.file_type().is_symlink() || meta.len() > limit {
        return Err("image_asset_invalid".into());
    }
    let mut file = fs::File::open(path).map_err(|_| "image_asset_unreadable")?;
    let mut buffer = vec![0u8; 4 * 1024 * 1024];
    let mut total = 0u64;
    let mut digest = Sha256::new();
    loop {
        let count = std::io::Read::read(&mut file, &mut buffer).map_err(|_| "image_asset_read")?;
        if count == 0 {
            break;
        }
        total = total
            .checked_add(count as u64)
            .ok_or("image_asset_overflow")?;
        if total > limit {
            return Err("image_asset_too_large".into());
        }
        digest.update(&buffer[..count]);
    }
    Ok((total, format!("{:x}", digest.finalize())))
}

/// Fast, bounded readiness check for UI status: names, regular files, sizes.
/// Does not hash large files and does not mutate anything.
pub(crate) fn presence(dir: &Path) -> Result<bool, String> {
    if !dir.is_absolute() || dir.is_symlink() || !dir.is_dir() {
        return Err("image_assets_directory_invalid".into());
    }
    let mut ready = true;
    for a in selected()? {
        match fs::symlink_metadata(dir.join(&a.local_name)) {
            Ok(m) if m.is_file() && !m.file_type().is_symlink() && m.len() == a.bytes => {}
            Ok(_) => ready = false,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => ready = false,
            Err(_) => return Err("image_asset_metadata".into()),
        }
    }
    Ok(ready)
}

/// Verify a directory in place; import copies only after a full match.
pub(crate) fn verify_in_place(dir: &Path) -> Result<bool, String> {
    if !dir.is_absolute() || dir.is_symlink() || !dir.is_dir() {
        return Err("image_assets_directory_invalid".into());
    }
    for asset in selected()? {
        let path = dir.join(&asset.local_name);
        if !path.is_file() {
            return Ok(false);
        }
        let (bytes, hash) = hash_file(&path, asset.bytes)?;
        if bytes != asset.bytes || hash != asset.sha256 {
            return Err("image_asset_mismatch".into());
        }
    }
    Ok(true)
}

/// Import validated files into the permanent store without overwriting.
pub(crate) fn import_from(source: &Path) -> Result<(), String> {
    if !verify_in_place(source)? {
        return Err("image_assets_incomplete".into());
    }
    let target = root()?;
    if target == source.canonicalize().map_err(|_| "image_assets_source")? {
        return Ok(());
    }
    for asset in selected()? {
        let from = source.join(&asset.local_name);
        let to = target.join(&asset.local_name);
        if to.symlink_metadata().is_ok() {
            let (bytes, hash) = hash_file(&to, asset.bytes)?;
            if bytes == asset.bytes && hash == asset.sha256 {
                continue;
            }
            return Err("image_asset_destination_exists".into());
        }
        let part = target.join(format!("{}.part", asset.local_name));
        fs::copy(&from, &part).map_err(|_| "image_asset_copy")?;
        let (bytes, hash) = hash_file(&part, asset.bytes)?;
        if bytes != asset.bytes || hash != asset.sha256 {
            let _ = fs::remove_file(&part);
            return Err("image_asset_copy_mismatch".into());
        }
        fs::rename(&part, &to).map_err(|_| "image_asset_publish")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn rejects_incomplete_or_mismatched_assets_without_writing() {
        let base = std::env::temp_dir().join(format!("seiya-image-store-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&base).unwrap();
        assert!(!verify_in_place(&base).unwrap());
        let a = selected().unwrap().remove(0);
        let mut file = fs::File::create(base.join(&a.local_name)).unwrap();
        file.write_all(b"bad").unwrap();
        drop(file);
        assert!(verify_in_place(&base).is_err());
        fs::remove_dir_all(base).unwrap();
    }
}

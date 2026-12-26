//! Explicit offline selection of a fresh image history. Never rewrites the old store.
use crate::job_store::Store;
use seiya_observe::image::coordination::{private_directory, profile_lock, Coordination};
use std::{
    fs,
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

const PREVIOUS: &str = "images";
const FRESH: &str = "images-next";
const REQUEST: &str = "image-history-switch.request";
const APPROVAL: &[u8] = b"start-fresh-image-history-v1\n";

pub(crate) fn request(data: &Path) -> Result<(), String> {
    private_directory(data)?;
    if active(data)? != data.join(PREVIOUS) {
        return Err("image_history_already_switched".into());
    }
    let previous = data.join(PREVIOUS);
    private_directory(&previous)?;
    let (manifest, _) = Store::read_snapshot(&previous)?.ok_or("image_history_missing")?;
    check_eligible(&manifest)?;
    let path = data.join(REQUEST);
    if crate::local_models::storage::read(&path)?.as_deref() == Some(APPROVAL) {
        return Ok(());
    }
    let temp = data.join(format!(".image-history-{}.tmp", uuid::Uuid::new_v4()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .map_err(|_| "image_history_request_create")?;
    file.write_all(APPROVAL)
        .and_then(|_| file.sync_all())
        .map_err(|_| "image_history_request_write")?;
    fs::hard_link(&temp, &path).map_err(|_| "image_history_request_publish")?;
    fs::remove_file(temp).map_err(|_| "image_history_request_temp")?;
    crate::local_models::storage::sync_directory(data)
}

pub(crate) fn apply_request(data: &Path, coord: &Coordination) -> Result<(), String> {
    let path = data.join(REQUEST);
    let Some(bytes) = crate::local_models::storage::read(&path)? else {
        return Ok(());
    };
    if bytes != APPROVAL {
        return Err("image_history_request_invalid".into());
    }
    let _profile = profile_lock(data)?;
    let _models = coord.acquire()?;
    if active(data)? == data.join(PREVIOUS) {
        select_under_exclusion(data)?;
    }
    fs::remove_file(path).map_err(|_| "image_history_request_remove")?;
    crate::local_models::storage::sync_directory(data)
}

pub(crate) fn archived_summaries(data: &Path) -> Result<Option<serde_json::Value>, String> {
    if active(data)? != data.join(FRESH) {
        return Ok(None);
    }
    let old = data.join(PREVIOUS);
    if !fs::symlink_metadata(old.join("owner.lock")).is_ok_and(|m| m.is_file() && m.len() == 0) {
        return Err("image_history_invalid_lock".into());
    }
    let store = Store::open(&old)?;
    let (manifest, _) = store.load()?.ok_or("image_history_missing")?;
    Ok(Some(manifest))
}

pub(crate) fn active(data: &Path) -> Result<PathBuf, String> {
    let fresh = data.join(FRESH);
    match fs::symlink_metadata(&fresh) {
        Ok(_) => {
            private_directory(&fresh)?;
            Ok(fresh)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(data.join(PREVIOUS)),
        Err(_) => Err("image_history_selection_unreadable".into()),
    }
}

pub(crate) fn start_fresh(data: &Path, coord: &Coordination) -> Result<(), String> {
    let _profile = profile_lock(data)?;
    let _models = coord.acquire()?;
    select_under_exclusion(data)
}

fn select_under_exclusion(data: &Path) -> Result<(), String> {
    if active(data)? != data.join(PREVIOUS) {
        return Err("image_history_already_switched".into());
    }
    let previous = data.join(PREVIOUS);
    // Opening the old store must not create even its lock file.
    let lock =
        fs::symlink_metadata(previous.join("owner.lock")).map_err(|_| "image_history_missing")?;
    if !lock.is_file() || lock.len() != 0 {
        return Err("image_history_invalid_lock".into());
    }
    let store = Store::open(&previous)?;
    let (manifest, _) = store.load()?.ok_or("image_history_missing")?;
    check_eligible(&manifest)?;
    // mkdir is the only selection write: after interruption either the old
    // path is selected or the newly created private directory is selected.
    fs::DirBuilder::new()
        .mode(0o700)
        .create(data.join(FRESH))
        .map_err(|_| "image_history_create")?;
    crate::local_models::storage::sync_directory(data)
}

fn check_eligible(manifest: &serde_json::Value) -> Result<(), String> {
    let jobs = manifest["jobs"]
        .as_array()
        .ok_or("image_history_invalid_jobs")?;
    if manifest["version"] != 1
        || manifest["quarantined"] != true
        || jobs.len() > 8
        || !jobs.iter().any(|j| j["phase"] == "quarantined")
        || jobs.iter().any(|j| {
            !matches!(
                j["phase"].as_str(),
                Some("blocked" | "cancelled" | "failed" | "completed" | "quarantined")
            )
        })
    {
        return Err("image_history_not_eligible".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn selection_is_one_time_and_preserves_every_byte_of_old_snapshot() {
        let data = crate::job_store::tests::directory();
        let old = data.join(PREVIOUS);
        fs::DirBuilder::new().mode(0o700).create(&old).unwrap();
        assert_eq!(active(&data).unwrap(), old);
        let old_store = Store::open(&old).unwrap();
        old_store
            .save(
                json!({"version":1,"quarantined":true,"jobs":[{"phase":"running"}]}),
                vec![],
            )
            .unwrap();
        assert_eq!(request(&data).unwrap_err(), "image_history_not_eligible");
        assert!(select_under_exclusion(&data).is_err(), "busy store");
        drop(old_store);
        assert_eq!(
            select_under_exclusion(&data).unwrap_err(),
            "image_history_not_eligible"
        );
        let old_store = Store::open(&old).unwrap();
        old_store
            .save(
                json!({"version":1,"quarantined":true,"jobs":[{"phase":"quarantined"}]}),
                vec![],
            )
            .unwrap();
        drop(old_store);
        let expected = fs::read(old.join("snapshot.bin")).unwrap();
        request(&data).unwrap();
        request(&data).unwrap();
        assert_eq!(
            active(&data).unwrap(),
            old,
            "approval does not switch a running host"
        );
        select_under_exclusion(&data).unwrap();
        let fresh = active(&data).unwrap();
        assert_eq!(fresh, data.join(FRESH));
        assert!(Store::open(&fresh).unwrap().load().unwrap().is_none());
        assert_eq!(
            select_under_exclusion(&data).unwrap_err(),
            "image_history_already_switched"
        );
        assert_eq!(fs::read(old.join("snapshot.bin")).unwrap(), expected);
        assert!(archived_summaries(&data).unwrap().is_some());
        fs::remove_dir_all(data).unwrap();
    }

    #[test]
    fn symlink_selector_is_not_adopted() {
        let data = crate::job_store::tests::directory();
        std::os::unix::fs::symlink(&data, data.join(FRESH)).unwrap();
        assert!(active(&data).is_err());
        fs::remove_dir_all(data).unwrap();
    }
}

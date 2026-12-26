use super::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

const MARKER: &str = "image-cleanup-uncertain.json";
const CHECKPOINT: &str = IMAGE_RECOVERY_CHECKPOINT;

#[derive(Debug, PartialEq, Eq)]
pub enum ImageRecovery {
    NoIncident,
    RestartMac,
    Archived,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Checkpoint {
    archive: [u8; 16],
    boot: [u8; 16],
    intent: [u8; 32],
    marker: [u8; 32],
    evidence: [u8; 32],
    legacy: bool,
}

fn boot_session() -> Result<Uuid, String> {
    let mut bytes = [0u8; 64];
    let mut len = bytes.len();
    // SAFETY: bounded writable buffer/length; no new value is passed.
    let rc = unsafe {
        libc::sysctlbyname(
            c"kern.bootsessionuuid".as_ptr(),
            bytes.as_mut_ptr().cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    if rc != 0 || len != 37 || bytes[36] != 0 {
        return Err("image_review_boot_unavailable".into());
    }
    let text = std::str::from_utf8(&bytes[..36]).map_err(|_| "image_review_boot_invalid")?;
    Uuid::parse_str(text)
        .ok()
        .filter(|id| !id.is_nil())
        .ok_or_else(|| "image_review_boot_invalid".into())
}

fn digest(bytes: &[u8]) -> [u8; 32] {
    Sha256::digest(bytes).into()
}
fn image_intent(bytes: &[u8]) -> Result<Option<Uuid>, String> {
    let mut value: Value =
        serde_json::from_slice(bytes).map_err(|_| "image_review_intent_invalid")?;
    let job = value
        .as_object_mut()
        .ok_or("image_review_intent_invalid")?
        .remove("job_id");
    if value != serde_json::json!({"version":1,"operation":"image","cleanup_confirmed":false}) {
        return Err("image_review_intent_invalid".into());
    }
    job.map(|v| {
        v.as_str()
            .and_then(|id| {
                Uuid::parse_str(id)
                    .ok()
                    .filter(|uuid| uuid.to_string() == id)
            })
            .ok_or_else(|| "image_review_job_invalid".into())
    })
    .transpose()
}

fn record_path(directory: &Path, archive: &Path, name: &str) -> Result<PathBuf, String> {
    let live = directory.join(name);
    let archived = archive.join(name);
    match (marker_present(&live)?, marker_present(&archived)?) {
        (true, false) => Ok(live),
        (false, true) => Ok(archived),
        _ => Err("image_review_records_missing_or_conflicting".into()),
    }
}

fn ensure_archive(path: &Path) -> Result<(), String> {
    if !marker_present(path)? {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new()
            .mode(0o700)
            .create(path)
            .map_err(|_| "image_review_archive_create")?;
        sync_directory(path.parent().ok_or("image_review_directory")?)?;
    }
    private_directory(path)
}

fn sync_directory(path: &Path) -> Result<(), String> {
    File::open(path)
        .and_then(|f| f.sync_all())
        .map_err(|_| "image_review_sync".into())
}

fn archive_record(directory: &Path, archive: &Path, name: &str) -> Result<(), String> {
    let source = record_path(directory, archive, name)?;
    if source.parent() == Some(directory) {
        fs::rename(source, archive.join(name)).map_err(|_| "image_review_archive_move")?;
    }
    sync_directory(archive)?;
    sync_directory(directory)
}

impl Coordination {
    /// Only a reviewed archive with an exact native job identity may reconcile
    /// history. An older archive without that identity is not a match.
    pub fn has_image_review(&self, data: &Path, job: Uuid) -> Result<bool, String> {
        let stable = self.stable.as_ref().ok_or("image_review_not_available")?;
        let _lease = self.acquire()?;
        let boot = boot_session()?;
        let root = data.join(format!("seiya-web-image-{job}"));
        for (index, entry) in fs::read_dir(stable)
            .map_err(|_| "image_review_directory")?
            .enumerate()
        {
            if index >= 4096 {
                return Err("coordination_directory_limit".into());
            }
            let entry = entry.map_err(|_| "image_review_directory")?;
            let name = entry.file_name();
            let Some(id) = name
                .to_str()
                .and_then(|n| n.strip_prefix("image-recovery-"))
                .and_then(|n| Uuid::parse_str(n).ok())
            else {
                continue;
            };
            let archive = entry.path();
            private_directory(&archive)?;
            let intent = private_marker(&archive.join(NATIVE_INFLIGHT))?;
            if image_intent(&intent)? != Some(job) {
                continue;
            }
            let checkpoint: Checkpoint =
                serde_json::from_slice(&private_marker(&archive.join(CHECKPOINT))?)
                    .map_err(|_| "image_review_checkpoint_invalid")?;
            let marker = private_marker(&archive.join(MARKER))?;
            let quarantine: Value =
                serde_json::from_slice(&marker).map_err(|_| "image_review_marker_invalid")?;
            private_directory(data)?;
            private_directory(&root)?;
            let evidence = private_record(&root.join("evidence.json"), 512 * 1024)?;
            let report: Value =
                serde_json::from_slice(&evidence).map_err(|_| "image_review_evidence_invalid")?;
            let expected = job.to_string();
            return Ok(checkpoint.archive == *id.as_bytes()
                && checkpoint.boot != *boot.as_bytes()
                && checkpoint.intent == digest(&intent)
                && checkpoint.marker == digest(&marker)
                && checkpoint.evidence == digest(&evidence)
                && quarantine["evidence_directory"].as_str().map(Path::new)
                    == Some(root.as_path())
                && report["job_id"] == expected
                && report["cleanup"]["confirmed"] == false
                && report["cleanup"]["error"] == quarantine["error"]
                && quarantine["error"] == "\"RootExited\"");
        }
        Ok(false)
    }

    /// Historical RootExited did not record an owned wait result. A new
    /// kernel boot after a durable checkpoint proves no old processes remain,
    /// including descendants not observed before the original exit.
    pub fn review_image_shutdown(&self, data: &Path) -> Result<ImageRecovery, String> {
        self.review_image_shutdown_at(data, boot_session()?)
    }

    fn review_image_shutdown_at(&self, data: &Path, boot: Uuid) -> Result<ImageRecovery, String> {
        let stable = self.stable.as_ref().ok_or("image_review_not_available")?;
        if self.reviewed.is_some() {
            return Err("image_review_not_available".into());
        }
        let lease = self.acquire_locked()?;
        let checkpoint_path = stable.join(CHECKPOINT);
        let checkpoint: Option<Checkpoint> = if marker_present(&checkpoint_path)? {
            Some(
                serde_json::from_slice(&private_marker(&checkpoint_path)?)
                    .map_err(|_| "image_review_checkpoint_invalid")?,
            )
        } else {
            None
        };
        let is_incident = marker_present(&stable.join(MARKER))?;
        if checkpoint.is_none() && !is_incident {
            return Ok(ImageRecovery::NoIncident);
        }
        private_directory(data)?;

        let archive_id = checkpoint
            .as_ref()
            .map_or_else(Uuid::new_v4, |c| Uuid::from_bytes(c.archive));
        let archive_name = format!("image-recovery-{archive_id}");
        let stable_archive = stable.join(&archive_name);
        let prepared = checkpoint.as_ref();
        let (intent, marker) = read_pair(stable, &stable_archive, prepared.is_some())?;
        let job = image_intent(&intent)?;
        let quarantine: Value =
            serde_json::from_slice(&marker).map_err(|_| "image_review_marker_invalid")?;
        let _pid = quarantine["pid"]
            .as_u64()
            .filter(|n| (2..=i32::MAX as u64).contains(n))
            .ok_or("image_review_pid_invalid")?;
        let dir = Path::new(
            quarantine["evidence_directory"]
                .as_str()
                .ok_or("image_review_evidence_invalid")?,
        );
        if dir.parent() != Some(data)
            || dir
                .file_name()
                .and_then(|s| s.to_str())
                .and_then(|s| s.strip_prefix("seiya-web-image-"))
                .is_none_or(|s| Uuid::parse_str(s).is_err())
        {
            return Err("image_review_evidence_invalid".into());
        }
        private_directory(dir)?;
        let evidence = private_record(&dir.join("evidence.json"), 512 * 1024)?;
        let report: Value =
            serde_json::from_slice(&evidence).map_err(|_| "image_review_evidence_invalid")?;
        if quarantine["error"] != "\"RootExited\""
            || report["mode"] != "controlled-web-image-job"
            || report["model_inference_requested"] != true
            || report["cleanup"]["confirmed"] != false
            || report["cleanup"]["error"] != quarantine["error"]
            || job.is_some_and(|job| {
                dir != data.join(format!("seiya-web-image-{job}"))
                    || report["job_id"] != job.to_string()
            })
        {
            return Err("image_review_evidence_invalid".into());
        }

        let legacy_archive = self.legacy.join(&archive_name);
        let legacy_locked = lease.domains.contains(&self.legacy);
        let legacy = match prepared {
            Some(c) => c.legacy,
            None if legacy_locked => {
                marker_present(&self.legacy.join(NATIVE_INFLIGHT))?
                    || marker_present(&self.legacy.join(MARKER))?
            }
            None => false,
        };
        if legacy {
            if !legacy_locked
                || read_pair(&self.legacy, &legacy_archive, prepared.is_some())?
                    != (intent.clone(), marker.clone())
            {
                return Err("image_review_legacy_mismatch".into());
            }
        } else if legacy_locked
            && (marker_present(&self.legacy.join(NATIVE_INFLIGHT))?
                || marker_present(&self.legacy.join(MARKER))?)
        {
            return Err("image_review_legacy_mismatch".into());
        }

        let ids = (digest(&intent), digest(&marker), digest(&evidence));
        if let Some(c) = checkpoint {
            if (c.intent, c.marker, c.evidence) != ids {
                return Err("image_review_records_changed".into());
            }
            if c.boot == *boot.as_bytes() {
                return Ok(ImageRecovery::RestartMac);
            }
        } else {
            let c = Checkpoint {
                archive: *archive_id.as_bytes(),
                boot: *boot.as_bytes(),
                intent: ids.0,
                marker: ids.1,
                evidence: ids.2,
                legacy,
            };
            let tmp = stable.join(format!(".image-review-{archive_id}.tmp"));
            let mut f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
                .open(&tmp)
                .map_err(|_| "image_review_checkpoint_create")?;
            serde_json::to_writer(&mut f, &c).map_err(|_| "image_review_checkpoint_write")?;
            f.sync_all().map_err(|_| "image_review_checkpoint_write")?;
            fs::rename(tmp, checkpoint_path).map_err(|_| "image_review_checkpoint_move")?;
            sync_directory(stable)?;
            return Ok(ImageRecovery::RestartMac);
        }
        // Move each quarantine before its intent. If interrupted before the
        // last move, the remaining intent keeps admission blocked; retry
        // validates both live and already archived records against the checkpoint.
        if legacy {
            ensure_archive(&legacy_archive)?;
            archive_record(&self.legacy, &legacy_archive, MARKER)?;
            archive_record(&self.legacy, &legacy_archive, NATIVE_INFLIGHT)?;
        }
        ensure_archive(&stable_archive)?;
        archive_record(stable, &stable_archive, MARKER)?;
        archive_record(stable, &stable_archive, NATIVE_INFLIGHT)?;
        fs::rename(checkpoint_path, stable_archive.join(CHECKPOINT))
            .map_err(|_| "image_review_checkpoint_archive")?;
        sync_directory(&stable_archive)?;
        sync_directory(stable)?;
        Ok(ImageRecovery::Archived)
    }
}

fn read_pair(dir: &Path, archive: &Path, may_resume: bool) -> Result<(Vec<u8>, Vec<u8>), String> {
    if marker_present(archive)? {
        if !may_resume {
            return Err("image_review_archive_conflict".into());
        }
        private_directory(archive)?;
    }
    Ok((
        private_marker(&record_path(dir, archive, NATIVE_INFLIGHT)?)?,
        private_marker(&record_path(dir, archive, MARKER)?)?,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::DirBuilderExt;

    fn after_fixture_forks<T>(mut check: impl FnMut() -> Result<T, String>) -> Result<T, String> {
        // Other tests fork synthetic children. Until exec, a child can still
        // hold a CLOEXEC descriptor inherited from this test process.
        for _ in 0..50 {
            match check() {
                Err(e) if e == "shared_lease_busy" => {
                    std::thread::sleep(std::time::Duration::from_millis(10));
                }
                result => return result,
            }
        }
        check()
    }

    fn write(path: &Path, value: &Value) {
        let file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)
            .unwrap();
        serde_json::to_writer(file, value).unwrap();
    }

    #[test]
    fn image_recovery_requires_new_boot_and_resumes_partial_archive_without_losing_records() {
        let root = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("seiya-image-review-test-{}", Uuid::new_v4()));
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        let stable = root.join("stable");
        let data = root.join("data");
        let job = Uuid::new_v4();
        let evidence_dir = data.join(format!("seiya-web-image-{job}"));
        for dir in [&stable, &data, &evidence_dir] {
            fs::DirBuilder::new().mode(0o700).create(dir).unwrap();
        }
        let coord = Coordination::isolated_for_test(stable.clone());
        let boot = Uuid::new_v4();
        let new_boot = boot_session().unwrap();
        assert_eq!(
            after_fixture_forks(|| coord.review_image_shutdown_at(&data, boot)).unwrap(),
            ImageRecovery::NoIncident
        );
        write(
            &stable.join(NATIVE_INFLIGHT),
            &serde_json::json!({"version":1,"operation":"image","cleanup_confirmed":false,"job_id":job.to_string()}),
        );
        write(
            &stable.join(MARKER),
            &serde_json::json!({"pid":42,"error":"\"RootExited\"","evidence_directory":evidence_dir}),
        );
        let report = serde_json::json!({"mode":"controlled-web-image-job","model_inference_requested":true,"job_id":job.to_string(),
            "cleanup":{"confirmed":false,"error":"\"RootExited\""}});
        let evidence_file = evidence_dir.join("evidence.json");
        write(&evidence_file, &report);
        let lease = coord.acquire_locked().unwrap();
        assert!(coord.review_image_shutdown_at(&data, boot).is_err());
        drop(lease);
        for _ in 0..2 {
            assert_eq!(
                after_fixture_forks(|| coord.review_image_shutdown_at(&data, boot)).unwrap(),
                ImageRecovery::RestartMac
            );
            assert!(coord.acquire().is_err());
        }
        let checkpoint: Checkpoint =
            serde_json::from_slice(&private_marker(&stable.join(CHECKPOINT)).unwrap()).unwrap();
        let archive = stable.join(format!(
            "image-recovery-{}",
            Uuid::from_bytes(checkpoint.archive)
        ));
        let evidence = fs::read(&evidence_file).unwrap();
        fs::write(&evidence_file, b"{}").unwrap();
        assert!(coord.review_image_shutdown_at(&data, new_boot).is_err());
        assert!(stable.join(MARKER).exists());
        fs::write(&evidence_file, &evidence).unwrap();
        ensure_archive(&archive).unwrap();
        archive_record(&stable, &archive, MARKER).unwrap();
        archive_record(&stable, &archive, NATIVE_INFLIGHT).unwrap();
        assert!(
            coord.acquire().is_err(),
            "checkpoint keeps admission closed"
        );
        assert_eq!(
            after_fixture_forks(|| coord.review_image_shutdown_at(&data, new_boot)).unwrap(),
            ImageRecovery::Archived
        );
        for name in [NATIVE_INFLIGHT, MARKER, CHECKPOINT] {
            assert!(archive.join(name).is_file());
            assert!(!stable.join(name).exists());
        }
        assert_eq!(fs::read(evidence_file).unwrap(), evidence);
        assert!(after_fixture_forks(|| coord.acquire()).is_ok());
        assert!(after_fixture_forks(|| coord.has_image_review(&data, job)).unwrap());
        let unrelated = Uuid::new_v4();
        assert!(!after_fixture_forks(|| coord.has_image_review(&data, unrelated)).unwrap());
        fs::remove_dir_all(root).unwrap();
    }
}

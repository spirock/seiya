//! Read-only inspection of the binary distributed inside the installed Ollama app.
//! A detected binary is not proof that any existing Ollama model is compatible.
use std::{
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

const RESOURCES: &str = "/Applications/Ollama.app/Contents/Resources";
const VERSION_LIMIT: usize = 256;

pub(super) fn installed_binary(resources: &Path) -> Option<PathBuf> {
    let app = resources.parent()?.parent()?;
    if app.file_name()? != "Ollama.app"
        || resources.file_name()? != "Resources"
        || resources.parent()?.file_name()? != "Contents"
    {
        return None;
    }
    let binary = resources.join("llama-server");
    let metadata = binary.symlink_metadata().ok()?;
    if !metadata.file_type().is_file() || metadata.permissions().mode() & 0o111 == 0 {
        return None;
    }
    // Do not follow a link that replaces the installed bundle or its binary.
    if app.symlink_metadata().ok()?.file_type().is_symlink()
        || resources.symlink_metadata().ok()?.file_type().is_symlink()
        || resources
            .parent()?
            .symlink_metadata()
            .ok()?
            .file_type()
            .is_symlink()
    {
        return None;
    }
    Some(binary)
}

pub(super) async fn inspect() -> &'static str {
    let Some(binary) = installed_binary(Path::new(RESOURCES)) else {
        return "ollama_llama_server_missing";
    };
    let mut command = tokio::process::Command::new(binary);
    command
        .arg("--version")
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    let Ok(Ok(output)) = tokio::time::timeout(Duration::from_secs(3), command.output()).await
    else {
        return "ollama_llama_server_version_unavailable";
    };
    if !output.status.success() || output.stdout.len() > VERSION_LIMIT {
        return "ollama_llama_server_version_unavailable";
    }
    let Ok(version) = std::str::from_utf8(&output.stdout) else {
        return "ollama_llama_server_version_unavailable";
    };
    if !version
        .lines()
        .next()
        .is_some_and(|line| line.starts_with("version: "))
    {
        return "ollama_llama_server_version_unavailable";
    }
    // The installed binary was identified, not validated for model loading.
    "ollama_llama_server_found_unverified"
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::PermissionsExt};

    #[test]
    fn only_regular_executable_inside_expected_bundle_shape() {
        let root = std::env::temp_dir()
            .canonicalize()
            .unwrap()
            .join(format!("seiya-llama-discovery-{}", uuid::Uuid::new_v4()));
        let resources = root.join("Ollama.app/Contents/Resources");
        fs::create_dir_all(&resources).unwrap();
        assert!(installed_binary(&resources).is_none());
        let binary = resources.join("llama-server");
        fs::write(&binary, b"synthetic").unwrap();
        assert!(installed_binary(&resources).is_none());
        fs::set_permissions(&binary, fs::Permissions::from_mode(0o700)).unwrap();
        assert_eq!(installed_binary(&resources), Some(binary.clone()));
        fs::remove_file(&binary).unwrap();
        std::os::unix::fs::symlink("/bin/echo", &binary).unwrap();
        assert!(installed_binary(&resources).is_none());
        fs::remove_dir_all(&root).unwrap();
    }
}

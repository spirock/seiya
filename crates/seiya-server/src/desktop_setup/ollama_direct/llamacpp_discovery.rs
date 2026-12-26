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

pub(super) async fn verified() -> Result<PathBuf, &'static str> {
    let Some(binary) = installed_binary(Path::new(RESOURCES)) else {
        return Err("ollama_llama_server_missing");
    };
    let check=tokio::process::Command::new("/usr/bin/codesign")
        .args(["--verify","--strict","-R=anchor apple generic and identifier \"ai.ollama.ollama\" and certificate leaf[subject.OU] = \"3MU9H2V9Y9\""])
        .arg(&binary).kill_on_drop(true).stderr(Stdio::null()).status();
    if !matches!(tokio::time::timeout(Duration::from_secs(5),check).await,Ok(Ok(status)) if status.success())
    {
        return Err("llama_signature_invalid");
    }
    let mut command = tokio::process::Command::new(&binary);
    command
        .env_clear()
        .arg("--version")
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let Ok(Ok(output)) = tokio::time::timeout(Duration::from_secs(3), command.output()).await
    else {
        return Err("ollama_llama_server_version_unavailable");
    };
    if !output.status.success() || output.stdout.len() + output.stderr.len() > VERSION_LIMIT {
        return Err("ollama_llama_server_version_unavailable");
    }
    if ![output.stdout, output.stderr].iter().any(|out| {
        String::from_utf8_lossy(out).lines().any(|line| {
            matches!(
                line,
                "version: 1.1.0-dev (build 1, commit 59b716523)"
                    | "version: 1.2.0-dev (build 1, commit 22089e2be)"
            )
        })
    }) {
        return Err("llama_version_unsupported");
    }
    Ok(binary)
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
#[cfg(test)]
#[tokio::test]
#[ignore = "requires installed signed Ollama bundle; no model loaded"]
async fn installed_version_probe() {
    verified().await.unwrap();
}

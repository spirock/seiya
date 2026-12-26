//! IPC with the bundled Seiya Tools worker; no shared OpenCode service.
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::Command,
};

pub(crate) fn bundled_binary() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let binary = exe.parent()?.join("../Resources/tools/seiya-tools");
    binary.is_file().then_some(binary)
}

pub(super) async fn turn(
    directory: &Path,
    model: &str,
    prompt: &str,
    context: &str,
    allow_write: bool,
    target: Option<&str>,
    (endpoint, socket): (String, Option<PathBuf>),
) -> Result<Value, &'static str> {
    let binary = bundled_binary().ok_or("opencode_not_installed")?;
    let input = json!({"endpoint":endpoint,"socket":socket,"directory":directory,"model":model,"prompt":prompt,"context":context,"allow_write":allow_write,"write_target":target});
    let mut child = Command::new(binary)
        .current_dir("/")
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .map_err(|_| "opencode_unavailable")?;
    let mut stdin = child.stdin.take().ok_or("opencode_unavailable")?;
    let stdout = child.stdout.take().ok_or("opencode_unavailable")?;
    let outcome = tokio::time::timeout(Duration::from_secs(180), async {
        stdin.write_all(input.to_string().as_bytes()).await.ok()?;
        drop(stdin);
        let mut bytes = Vec::new();
        // Eight 32 KiB originals, including JSON escaping, plus the tool report.
        const LIMIT: usize = 768 * 1024;
        stdout
            .take((LIMIT + 1) as u64)
            .read_to_end(&mut bytes)
            .await
            .ok()?;
        if bytes.len() > LIMIT || !child.wait().await.ok()?.success() {
            return None;
        }
        let result: Value = serde_json::from_slice(&bytes).ok()?;
        (result["ok"] == true).then_some(result)
    })
    .await;
    outcome.ok().flatten().ok_or("opencode_turn_uncertain")
}

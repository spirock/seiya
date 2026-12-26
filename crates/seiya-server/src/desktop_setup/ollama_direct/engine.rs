//! Desktop chat: explicit loopback service or one owned GGUF process per turn.
use super::*;
use seiya_observe::image::{coordination::Coordination, native::memory};
use std::{
    io::Read,
    os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    path::PathBuf,
    process::Stdio,
};
use uuid::Uuid;

#[derive(Clone, Default)]
pub(crate) struct Engines(
    Arc<tokio::sync::Mutex<std::collections::HashMap<String, Source>>>,
    #[cfg(test)] pub(super) Option<PathBuf>,
);
#[derive(Clone)]
pub(super) enum Source {
    Service(String),
    Local(Model),
}
#[derive(Clone, PartialEq, Debug, serde::Serialize, Deserialize)]
pub(super) struct Model {
    path: PathBuf,
    alias: String,
    shards: Vec<Shard>,
    low_memory_cpu: bool,
}
#[derive(Clone, PartialEq, Debug, serde::Serialize, Deserialize)]
struct Shard {
    device: u64,
    inode: u64,
    size: u64,
    modified: (i64, i64),
}
impl Shard {
    fn inspect(path: PathBuf) -> Result<Self, &'static str> {
        let bad = "llama_invalid_gguf";
        if !path.is_absolute()
            || path.extension().and_then(|v| v.to_str()) != Some("gguf")
            || path.canonicalize().ok().as_ref() != Some(&path)
        {
            return Err(bad);
        }
        let mut f = std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(&path)
            .map_err(|_| bad)?;
        let m = f.metadata().map_err(|_| bad)?;
        let mut header = [0; 24];
        if !m.is_file()
            || f.read_exact(&mut header).is_err()
            || &header[..4] != b"GGUF"
            || !matches!(u32::from_le_bytes(header[4..8].try_into().unwrap()), 2 | 3)
            || header[8..16] == [0; 8]
            || header[16..] == [0; 8]
        {
            return Err(bad);
        }
        Ok(Self {
            device: m.dev(),
            inode: m.ino(),
            size: m.len(),
            modified: (m.mtime(), m.mtime_nsec()),
        })
    }
}
impl Model {
    fn inspect(path: PathBuf) -> Result<Self, &'static str> {
        let mut shards = vec![Shard::inspect(path.clone())?];
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .ok_or("llama_invalid_gguf")?;
        if let Some((prefix, total)) = stem
            .rsplit_once("-of-")
            .filter(|(_, count)| count.len() == 5 && count.bytes().all(|c| c.is_ascii_digit()))
        {
            let prefix = prefix.strip_suffix("-00001").ok_or("llama_first_shard")?;
            let count = total.parse::<usize>().map_err(|_| "llama_invalid_gguf")?;
            if !(1..=128).contains(&count) {
                return Err("llama_invalid_gguf");
            }
            for n in 2..=count {
                let part = path.with_file_name(format!("{prefix}-{n:05}-of-{total}.gguf"));
                shards.push(Shard::inspect(part)?);
            }
        }
        let alias = path
            .file_stem()
            .unwrap()
            .to_string_lossy()
            .chars()
            .take(100)
            .map(|c| {
                if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        Ok(Self {
            path,
            shards,
            alias,
            low_memory_cpu: false,
        })
    }
    fn fits(&self, physical: u64) -> bool {
        // Conservative ceiling: keep at least 4 GiB for macOS, KV and scratch.
        self.shards
            .iter()
            .try_fold(4u64 << 30, |size, s| size.checked_add(s.size))
            .is_some_and(|size| size <= physical)
    }
    async fn checked(path: PathBuf) -> Result<Self, &'static str> {
        let mut model = tokio::task::spawn_blocking(move || Self::inspect(path))
            .await
            .map_err(|_| "llama_invalid_gguf")??;
        let physical = physical_memory().await?;
        if !model.fits(physical) {
            return Err("llama_memory");
        }
        model.low_memory_cpu = physical <= (16u64 << 30) && model.alias == "Qwen3-8B-Q4_K_M";
        Ok(model)
    }
}
pub(super) async fn physical_memory() -> Result<u64, &'static str> {
    let out = tokio::process::Command::new("/usr/sbin/sysctl")
        .args(["-n", "hw.memsize"])
        .env_clear()
        .kill_on_drop(true)
        .output()
        .await
        .map_err(|_| "llama_memory")?;
    let physical = String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .unwrap_or_default();
    if !out.status.success() || physical == 0 {
        return Err("llama_memory");
    }
    Ok(physical)
}
fn service(raw: &str) -> Option<String> {
    let url = reqwest::Url::parse(raw.trim()).ok()?;
    if url.scheme() != "http"
        || !matches!(url.host_str(), Some("127.0.0.1" | "localhost"))
        || !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !matches!(url.path(), "/" | "/v1" | "/v1/")
        || matches!(url.port()?,0..=1023|8015..=8017)
    {
        return None;
    }
    Some(format!("http://127.0.0.1:{}/v1", url.port()?))
}
pub(super) const OLLAMA_V1: &str = "http://127.0.0.1:11434/v1";

// Probe only conventional loopback endpoints. Never launch an app or send a prompt.
pub(super) async fn discover() -> Vec<Value> {
    let Ok(http) = client() else {
        return Vec::new();
    };
    let candidates = [
        ("Ollama", OLLAMA_V1, Some("Ollama.app")),
        (
            "LM Studio",
            "http://127.0.0.1:1234/v1",
            Some("LM Studio.app"),
        ),
        ("llama.cpp", "http://127.0.0.1:8080/v1", None),
    ];
    let entries = futures_util::future::join_all(candidates.into_iter().map(|(name, url, app)| {
        let http = &http;
        async move {
            let installed = app.is_some_and(|bundle| {
                PathBuf::from("/Applications").join(bundle).is_dir()
                    || std::env::var_os("HOME").is_some_and(|home| {
                        PathBuf::from(home)
                            .join("Applications")
                            .join(bundle)
                            .is_dir()
                    })
            });
            let result = tokio::time::timeout(Duration::from_millis(1200), tags(http, url)).await;
            let models = match result {
                Ok(Ok(models)) => Some(models),
                _ if installed => None,
                _ => return None,
            };
            Some(json!({"name":name,"url":url,"count":models.as_ref().map(Vec::len),"models":models}))
        }
    }))
    .await;
    entries.into_iter().flatten().collect()
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Select {
    url: Option<String>,
    local_file: Option<String>,
    saved_file: Option<String>,
    #[serde(default)]
    use_detected: bool,
}
pub(super) async fn select(
    State(s): State<Arc<Setup>>,
    Extension(engines): Extension<Engines>,
    Extension(history): Extension<history::History>,
    headers: HeaderMap,
    Json(input): Json<Select>,
) -> Response {
    if !same_origin(&s, &headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Ok(_permit) = s.operation.clone().try_acquire_owned() else {
        return failure("operation_busy");
    };
    let mut saved_file = input.saved_file.clone();
    if input.saved_file.is_some()
        && (input.url.is_some() || input.local_file.is_some() || input.use_detected)
    {
        return failure("llama_invalid_gguf");
    }
    let (source, models) = if let Some(url) = input.url.as_deref() {
        if input.use_detected || input.local_file.is_some() {
            return failure("invalid_local_url");
        }
        let Some(endpoint) = service(url) else {
            return failure("invalid_local_url");
        };
        let Ok(client) = client() else {
            return failure("llamacpp_unavailable");
        };
        let Ok(models) = tags(&client, &endpoint).await else {
            return failure("llamacpp_unavailable");
        };
        (Source::Service(endpoint), models)
    } else {
        if let Err(e) = llamacpp_discovery::verified().await {
            return failure(e);
        }
        let picked =
            input.saved_file.is_none() && input.local_file.is_none() && !input.use_detected;
        let mut expected = None;
        let path = if let Some(id) = input.saved_file {
            let Ok(id) = Uuid::parse_str(&id) else {
                return failure("llama_model_changed");
            };
            let Ok(Some(value)) = history
                .run(&s, move |db, port| db.selected_gguf(port, id))
                .await
            else {
                return failure("llama_model_changed");
            };
            let Ok(saved) = serde_json::from_str::<Model>(&value) else {
                return failure("llama_model_changed");
            };
            let path = saved.path.clone();
            expected = Some(saved);
            path
        } else if let Some(file) = input.local_file {
            let Some((_, path)) = engines
                .files()
                .await
                .into_iter()
                .find(|(name, _)| *name == file && !input.use_detected)
            else {
                return failure("llama_model_changed");
            };
            path
        } else if input.use_detected {
            let Some(path) = engines.detected() else {
                return failure("llama_model_changed");
            };
            path
        } else {
            match engines.pick().await {
                Ok(path) => path,
                Err(code) => return failure(code),
            }
        };
        let model = match Model::checked(path).await {
            Ok(model) => model,
            Err(code) => return failure(code),
        };
        if expected.is_some_and(|saved| saved != model) {
            return failure("llama_model_changed");
        }
        if picked {
            let Ok(value) = serde_json::to_string(&model) else {
                return failure("llama_invalid_gguf");
            };
            let Ok(id) = history
                .run(&s, move |db, port| db.remember_gguf(port, &value))
                .await
            else {
                return failure("history_unavailable");
            };
            saved_file = Some(id);
        }
        let models = vec![model.alias.clone()];
        (Source::Local(model), models)
    };
    if models.is_empty() {
        return failure("llama_no_models");
    }
    let mut list = engines.0.lock().await;
    if let Some((id, _)) = list.iter().find(|(_, existing)| match (existing, &source) {
        (Source::Service(a), Source::Service(b)) => a == b,
        (Source::Local(a), Source::Local(b)) => a == b,
        _ => false,
    }) {
        return Json(
            json!({"engine":id,"models":models,"url":input.url.as_deref().and_then(service),"saved_file":saved_file}),
        )
        .into_response();
    }
    if list.len() >= 64 {
        return failure("engine_limit");
    }
    let id = Uuid::new_v4().to_string();
    list.insert(id.clone(), source);
    Json(json!({"engine":id,"models":models,"url":input.url.as_deref().and_then(service),"saved_file":saved_file}))
        .into_response()
}
impl Engines {
    // Restrict discovery to ~/models. Rebuild the allowlist on selection;
    // no browser-provided path is ever passed to the filesystem.
    pub(super) async fn files(&self) -> Vec<(String, PathBuf)> {
        #[cfg(test)]
        let root = self.1.as_ref().and_then(|p| p.parent()).map(PathBuf::from);
        #[cfg(not(test))]
        let root = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("models"));
        let Some(root) = root else { return Vec::new() };
        tokio::task::spawn_blocking(move || {
            let mut found = Vec::new();
            let mut pending = vec![(root.clone(), 0)];
            let mut budget = 1024;
            while let Some((dir, depth)) = pending.pop() {
                if dir.canonicalize().ok().as_ref() != Some(&dir) {
                    continue;
                }
                let Ok(entries) = std::fs::read_dir(dir) else {
                    continue;
                };
                for entry in entries.take(budget).flatten() {
                    budget -= 1;
                    let Ok(kind) = entry.file_type() else {
                        continue;
                    };
                    let path = entry.path();
                    if kind.is_dir() && depth < 3 {
                        pending.push((path, depth + 1));
                    } else if kind.is_file()
                        && path.extension().is_some_and(|v| v == "gguf")
                        && Model::inspect(path.clone()).is_ok()
                    {
                        if let Some(name) = path.strip_prefix(&root).ok().and_then(|p| p.to_str()) {
                            found.push((name.to_owned(), path));
                        }
                    }
                }
                if budget == 0 {
                    break;
                }
            }
            found.sort();
            found
        })
        .await
        .unwrap_or_default()
    }
    pub(super) fn is_worker(&self, source: &Source) -> bool {
        matches!(source,Source::Local(model) if self.detected().as_ref()==Some(&model.path) && model.alias=="Qwen3-8B-Q4_K_M")
    }
    pub(super) fn detected(&self) -> Option<PathBuf> {
        #[cfg(test)]
        let path = self.1.clone()?;
        #[cfg(not(test))]
        let path =
            PathBuf::from(std::env::var_os("HOME")?).join("models/qwen3-8b/Qwen3-8B-Q4_K_M.gguf");
        if path.file_name()?.to_str()? != "Qwen3-8B-Q4_K_M.gguf"
            || !path.symlink_metadata().ok()?.is_file()
            || path.canonicalize().ok()? != path
        {
            return None;
        }
        Some(path)
    }

    async fn pick(&self) -> Result<PathBuf, &'static str> {
        #[cfg(test)]
        if let Some(path) = &self.1 {
            return Ok(path.clone());
        }
        // macOS may disable unregistered extensions in a filtered choose-file panel.
        // Model::checked validates the extension and the actual GGUF header instead.
        let script = r#"activate
try
    return (POSIX path of (choose file with prompt "Seiya: elige un archivo de chat .gguf")) & "!"
on error number -128
    return "cancelled"
end try"#;
        let path = tokio::time::timeout(Duration::from_secs(120), crate::launcher::script(script))
            .await
            .map_err(|_| "picker_timeout")?
            .map_err(|_| "picker_unavailable")?;
        if path == "cancelled" {
            return Err("picker_cancelled");
        }
        Ok(path.strip_suffix('!').ok_or("llama_invalid_gguf")?.into())
    }
    pub(crate) async fn coding<F: std::future::Future<Output = Result<Value, &'static str>>>(
        &self,
        id: &str,
        name: &str,
        shutdown: tokio::sync::watch::Receiver<bool>,
        work: impl FnOnce(String, Option<PathBuf>) -> F,
    ) -> Result<Value, &'static str> {
        match self.resolve(id).await.ok_or("engine_required")? {
            Source::Service(url) => {
                if !tags(&client()?, &url).await?.iter().any(|m| m == name) {
                    return Err("llama_model_changed");
                }
                work(url, None).await
            }
            Source::Local(model) => local(
                model,
                name,
                shutdown,
                std::future::pending(),
                |_, socket| async move {
                    work("http://localhost/v1".into(), Some(socket))
                        .await
                        .map_err(error)
                },
            )
            .await
            .map_err(|end| end.code),
        }
    }
    pub(super) async fn resolve(&self, id: &str) -> Option<Source> {
        self.0.lock().await.get(id).cloned()
    }
}
fn error(code: &'static str) -> End {
    End {
        code,
        uncertain: false,
    }
}

pub(super) async fn local<T, F: std::future::Future<Output = Result<T, End>>>(
    model: Model,
    name: &str,
    mut shutdown: tokio::sync::watch::Receiver<bool>,
    stop: impl std::future::Future<Output = ()>,
    work: impl FnOnce(reqwest::Client, PathBuf) -> F,
) -> Result<T, End> {
    tokio::pin!(stop);
    let binary = tokio::select! {
        _=&mut stop=>return Err(STOPPED),
        result=async {
            let binary=llamacpp_discovery::verified().await.map_err(error)?;
            if Model::checked(model.path.clone()).await.map_err(error)? != model || name != model.alias {
                return Err(error("llama_model_changed"));
            }
            Ok(binary)
        }=>result?,
    };
    let admission = error("llama_admission");
    let home = std::env::var_os("HOME")
        .and_then(|p| PathBuf::from(p).canonicalize().ok())
        .ok_or(admission)?;
    let dir = home.join("Library/Application Support/Seiya/coordination");
    crate::local_models::storage::ensure_directory(&dir).map_err(|_| error("llama_admission"))?;
    let lease = Coordination::portable(&home, &dir)
        .and_then(|c| c.acquire())
        .map_err(|_| error("llama_admission"))?;
    if *shutdown.borrow() {
        return Err(error("llama_admission"));
    }
    if memory()["pressure"] != 1 {
        return Err(error("llama_memory"));
    }
    let root = PathBuf::from("/private/tmp").join(format!("seiya-{}", Uuid::new_v4()));
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(&root)
        .map_err(|_| error("llama_socket"))?;
    let socket = root.join("chat.sock");
    let result=async {
        let http=reqwest::Client::builder().no_proxy().unix_socket(socket.clone()).redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(180)).build().map_err(|_|error("llama_socket"))?;
        // Use the existing native LLM guard for the server shipped by Ollama.
        let marker=lease.begin_native("ollama").map_err(|_|error("llama_admission"))?;
        let mut command=tokio::process::Command::new(binary);
        // Keep this quantization file-backed on 16 GiB Macs under memory pressure.
        if model.low_memory_cpu {
            command.args(["--device","none","--gpu-layers","0","--no-repack",
                "--batch-size","128","--ubatch-size","64","--cache-ram","0","--reasoning","off"]);
        }
        let child=command.env_clear().current_dir(&root)
            .arg("-m").arg(&model.path).arg("--alias").arg(&model.alias).arg("--host").arg(&socket)
            .args(["--no-webui","--no-warmup","--ctx-size","4096","--parallel","1"])
            .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0).kill_on_drop(true).spawn();
        let Ok(mut child)=child else{
            marker.confirm().map_err(|_|INTERRUPTED)?;
            return Err(error("llama_spawn"))
        };
        let pid=child.id().ok_or(INTERRUPTED)?;
        let endpoint="http://localhost/v1";
        let run=async {
            let ready=async {
                loop{
                    if child.try_wait().map_err(|_|INTERRUPTED)?.is_some(){return Err(error("llama_load_failed"))}
                    if socket.exists() && tags(&http,endpoint).await.is_ok_and(|models|models.contains(&model.alias)){return Ok(())}
                    tokio::time::sleep(Duration::from_millis(150)).await;
                }
            };
            tokio::time::timeout(Duration::from_secs(90),ready).await.map_err(|_|error("llama_load_timeout"))??;
            work(http,socket.clone()).await
        };
        let result=tokio::select!{
            biased;
            _=&mut stop=>Err(STOPPED),
            _=shutdown.changed()=>Err(INTERRUPTED),
            _=async{loop{tokio::time::sleep(Duration::from_secs(1)).await;if memory()["pressure"]!=1{break}}}=>Err(error("llama_memory")),
            result=run=>result,
        };
        if child.try_wait().map_err(|_|INTERRUPTED)?.is_none() {
            tokio::time::timeout(Duration::from_secs(5),child.kill()).await.map_err(|_|INTERRUPTED)?.map_err(|_|INTERRUPTED)?;
        }
        if !seiya_observe::probes::exited_group_is_empty(pid).unwrap_or(false){return Err(INTERRUPTED)}
        marker.confirm().map_err(|_|INTERRUPTED)?;
        result
    }.await;
    let _ = std::fs::remove_file(socket);
    let _ = std::fs::remove_dir(root);
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    #[ignore = "requires local Ollama serving /v1/models; inventory only"]
    async fn detect_running_ollama_v1() {
        let services = discover().await;
        let ollama = services
            .iter()
            .find(|s| s["url"] == OLLAMA_V1)
            .expect("Ollama not detected");
        assert!(ollama["count"].as_u64().is_some_and(|n| n > 0));
        println!("{ollama}");
    }
    #[test]
    fn all_shards_are_required_and_count_towards_admission() {
        let root = crate::job_store::tests::directory();
        let first = root.join("tiny-00001-of-00002.gguf");
        let second = root.join("tiny-00002-of-00002.gguf");
        let mut header = [0; 24];
        header[..4].copy_from_slice(b"GGUF");
        header[4] = 3;
        header[8] = 1;
        header[16] = 1;
        std::fs::write(&first, header).unwrap();
        assert!(Model::inspect(first.clone()).is_err());
        std::fs::write(&second, header).unwrap();
        assert_eq!(
            Model::inspect(second.clone()).unwrap_err(),
            "llama_first_shard"
        );
        let model = Model::inspect(first.clone()).unwrap();
        assert!(!model.fits((4u64 << 30) + 24));
        assert!(model.fits((4u64 << 30) + 48));
        std::fs::rename(&second, root.join("old")).unwrap();
        std::fs::write(&second, header).unwrap();
        assert_ne!(model, Model::inspect(first).unwrap());
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn only_explicit_local_services() {
        assert_eq!(
            service("http://localhost:11434").as_deref(),
            Some(OLLAMA_V1)
        );
        assert_eq!(service(OLLAMA_V1).as_deref(), Some(OLLAMA_V1));
        assert_eq!(
            service("http://127.0.0.1:8080/v1/").as_deref(),
            Some("http://127.0.0.1:8080/v1")
        );
        for url in [
            "http://localhost:8015/v1",
            "http://localhost:11434/api/chat",
            "http://127.0.0.1:8017/v1",
            "http://example.org:8080/v1",
            "http://user@127.0.0.1:8080/v1",
            "http://127.0.0.1:8080/v1?key=x",
        ] {
            assert!(service(url).is_none());
        }
    }
    #[test]
    fn rejects_fake_gguf_and_symlink() {
        let root = crate::job_store::tests::directory();
        let path = root.join("model.gguf");
        std::fs::write(&path, [0; 32]).unwrap();
        assert!(Model::inspect(path.clone()).is_err());
        let link = root.join("link.gguf");
        std::os::unix::fs::symlink(path, &link).unwrap();
        assert!(Model::inspect(link).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }
}

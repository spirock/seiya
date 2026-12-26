//! Web-first desktop shell. No inference implementation is constructed at launch.
use axum::{
    extract::{DefaultBodyLimit, Request, State},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{future::Future, pin::Pin, sync::Arc, time::Duration};
use tokio::sync::{watch, Mutex, OwnedSemaphorePermit, Semaphore};
use tower::ServiceExt;

pub(crate) type Work<'a, T> = Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Roles {
    pub brain: String,
    pub workers: Vec<String>,
    pub image: String,
}
impl Default for Roles {
    fn default() -> Self {
        Self {
            brain: crate::prepared_web::FOREGROUND.into(),
            workers: vec![],
            image: String::new(),
        }
    }
}
#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Draft {
    pub llm_binary: String,
    pub model_store: String,
    pub image_binary: String,
    pub image_assets: String,
    pub roles: Roles,
}
impl Draft {
    fn bounded(&self) -> bool {
        [
            &self.llm_binary,
            &self.model_store,
            &self.image_binary,
            &self.image_assets,
        ]
        .into_iter()
        .all(|s| s.len() <= 4096 && !s.contains('\0'))
            && self.roles.workers.len() <= 16
            && std::iter::once(&self.roles.brain)
                .chain(&self.roles.workers)
                .chain(std::iter::once(&self.roles.image))
                .all(|s| s.len() <= 200 && !s.contains(['\0', '\n', '\r']))
            && self.roles.workers.iter().all(|s| !s.trim().is_empty())
            && self
                .roles
                .workers
                .iter()
                .enumerate()
                .all(|(i, s)| !self.roles.workers[..i].contains(s))
    }
    /// Capability intersection, not a claim that an arbitrary model ID works.
    pub(crate) fn executable_roles(&self) -> bool {
        self.roles.brain == crate::prepared_web::FOREGROUND
            && (self.roles.workers.is_empty()
                || self.roles.workers == [crate::prepared_web::AUXILIARY])
            && (self.roles.image.is_empty() || self.roles.image == "qwen-image-2.1-turbo-q4")
    }
}
pub(crate) struct Snapshot {
    pub draft: Draft,
    pub baseline: Vec<u8>,
    pub warning: Option<String>,
}
pub(crate) struct Approval {
    pub profile: Vec<u8>,
    pub draft: Draft,
    pub baseline: Vec<u8>,
}
pub(crate) type ResidencyProbe =
    tokio::sync::mpsc::Sender<tokio::sync::oneshot::Sender<Option<bool>>>;
pub(crate) struct Engine {
    pub vision_provider: Option<VisualProvider>,
    pub residency: Option<ResidencyProbe>,
    pub router: Router,
    pub bootstrap: String,
    pub home: String,
    pub done: tokio::task::JoinHandle<Result<(), String>>,
}
pub(crate) trait Adapter: Send + Sync {
    fn image_history_switch_supported(&self) -> bool {
        false
    }
    fn request_image_history_switch(&self) -> Result<(), String> {
        Err("image_history_not_supported".into())
    }
    fn apply_image_history_switch(&self) {}
    fn available(&self) -> bool;
    fn allows_update_check(&self) -> bool {
        true
    }
    fn inventory_supported(&self) -> bool {
        false
    }
    fn inventory(&self, _id: String) -> Work<'_, &'static str> {
        Box::pin(async { Err("inventory_not_supported".into()) })
    }
    fn allows_unassigned_configuration(&self) -> bool {
        false
    }
    fn supports(&self, draft: &Draft) -> bool {
        draft.executable_roles()
    }
    fn filesystem_checked(&self) -> bool {
        true
    }
    fn effects(&self) -> String {
        "Guardar solo modifica el perfil privado de Seiya. Iniciar prepara el host; no genera ni descarga modelos. Los motores siguen sujetos a pins, memoria y exclusión.".into()
    }
    fn snapshot(&self) -> Result<Snapshot, String>;
    fn saved_host(&self) -> Result<Option<(Vec<u8>, bool)>, String> {
        Ok(None)
    }
    fn review_image_shutdown(&self) -> Result<&'static str, String> {
        Err("image_review_not_supported".into())
    }
    fn review(&self, draft: Draft, baseline: Vec<u8>) -> Result<Approval, String>;
    fn save(&self, approval: &Approval) -> Result<(), String>;
    fn pick(&self, field: String) -> Work<'_, String>;
    fn start(
        &self,
        profile: Vec<u8>,
        solo: bool,
        stop: watch::Receiver<bool>,
        setup_home: String,
    ) -> Work<'_, Engine>;
}
struct Reviewed {
    token: String,
    approval: Approval,
}
#[derive(Clone)]
pub(crate) struct VisualProvider {
    pub role: String,
    // The optional connector reads these on Linux today; other platforms keep
    // the provider selection observable without running the connector.
    #[cfg_attr(not(target_os = "linux"), expect(dead_code))]
    pub model: String,
    #[cfg_attr(not(target_os = "linux"), expect(dead_code))]
    pub port: u16,
}
struct Control {
    vision_provider: Option<VisualProvider>,
    residency: Option<ResidencyProbe>,
    phase: &'static str,
    error: Option<String>,
    reviewed: Option<Reviewed>,
    stop: Option<watch::Sender<bool>>,
    chat: Option<String>,
    bootstrap: Option<String>,
    restored: bool,
}
struct Setup {
    home: std::sync::OnceLock<String>,
    adapter: Arc<dyn Adapter>,
    control: Mutex<Control>,
    updates: Mutex<crate::update_check::UpdateChecker>,
    operation: Arc<Semaphore>,
    bodies: Semaphore,
    mounted: Arc<std::sync::RwLock<Router>>,
    shutdown: watch::Sender<bool>,
    #[cfg(target_os = "macos")]
    direct_uncertain: Arc<std::sync::atomic::AtomicBool>,
    #[cfg(target_os = "macos")]
    direct_images: Mutex<Option<Arc<crate::image_jobs::ImageJobs>>>,
}
impl Setup {
    fn new(adapter: Arc<dyn Adapter>, shutdown: watch::Sender<bool>) -> Arc<Self> {
        Arc::new(Self {
            home: std::sync::OnceLock::new(),
            adapter,
            control: Mutex::new(Control {
                vision_provider: None,
                residency: None,
                phase: "unconfigured",
                error: None,
                reviewed: None,
                stop: None,
                chat: None,
                bootstrap: None,
                restored: false,
            }),
            updates: Mutex::new(crate::update_check::UpdateChecker::default()),
            operation: Arc::new(Semaphore::new(1)),
            bodies: Semaphore::new(4),
            mounted: Arc::new(std::sync::RwLock::new(Router::new())),
            shutdown,
            #[cfg(target_os = "macos")]
            direct_uncertain: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            #[cfg(target_os = "macos")]
            direct_images: Mutex::new(None),
        })
    }
}
fn failure(code: impl Into<String>) -> Response {
    (StatusCode::CONFLICT, Json(json!({"error":code.into()}))).into_response()
}
async fn page() -> Html<String> {
    // Keep the chat's original styles/layout, but none of its inference JS runs
    // before configuration. No draft/history is read or cleared by this page.
    let source = include_str!("../../../swarm-app/seiya/ui.html");
    let shell = source.split("<script>").next().unwrap();
    Html(format!(
        "{shell}{}<script>const seiyaDirectOllamaEnabled={};\n{}\n{}\n{}\n{}\n{}\nseiyaMountUpdate(location.href);</script></html>",
        include_str!("desktop_setup.html"),
        cfg!(target_os = "macos"),
        standalone_navigation_script(),
        include_str!("desktop_setup_feedback.js"),
        include_str!("desktop_setup_navigation.js"),
        include_str!("desktop_setup_images.js"),
        include_str!("update_ui.js")
    ))
}
pub(crate) fn navigation_script() -> String {
    include_str!("desktop_setup.js")
        .replace(r"trial\/", r"app\/")
        .replace(
            "if (v.saved) { const current = await api('detect'); baseline = current.baseline; }",
            "if (v.saved) { const current = await api('detect'); baseline = current.baseline; if (!start && typeof seiyaSetupSaved === 'function') seiyaSetupSaved(); }",
        )
}

// Opening settings inside a running chat must never trigger the launch shortcut.
fn standalone_navigation_script() -> String {
    navigation_script()
        .replace(
            "let baseline = [], approval = null, busy = false, polling = false, runtimeAvailable = true;",
            "let baseline = [], approval = null, busy = false, polling = false, runtimeAvailable = true;\n   let seiyaAutoEnterAttempted = false;",
        )
        .replace(
            "el('setupEnter').hidden = v.phase !== 'running';",
            "el('setupEnter').hidden = v.phase !== 'running';\n       if (v.phase !== 'running') seiyaAutoEnterAttempted = false;\n       if (v.phase === 'running' && !busy && !seiyaAutoEnterAttempted) {\n         seiyaAutoEnterAttempted = true;\n         el('setupEnter').click();\n       }",
        )
}
async fn status(State(s): State<Arc<Setup>>) -> Json<Value> {
    let c = s.control.lock().await;
    Json(
        json!({"platform":crate::platform::current().os.name(),"architecture":crate::platform::current().architecture,"runtime_available":s.adapter.available(),
        "phase":c.phase,"error":c.error,"chat":c.chat,"restored_host":c.restored,"residency_supported":c.phase=="running" && c.residency.is_some(),
        "image_history_switch_supported":s.adapter.image_history_switch_supported(),
        "vision_provider":c.vision_provider.as_ref().filter(|_| c.phase=="running").map(|p| &p.role),
        "inventory_supported":s.adapter.inventory_supported(),"model_manager_supported":crate::local_models::manager::supported(),"automatic_inference_requested":false,"inference_tested":false}),
    )
}
/// Human-readable recovery state. Never exposes raw paths or marker bytes.
async fn recovery_status() -> Json<Value> {
    let blocked = crate::local_models::desktop::recovery_blocked();
    Json(json!({
        "blocked": blocked,
        "reason": if blocked {
            "El cierre del generador o del modelo anterior está pendiente de revisión. No vuelvas a configurar ni a enviar la solicitud."
        } else { "" }
    }))
}
/// Review an explicitly requested historical closure, without starting a host.
async fn recovery_recheck(State(s): State<Arc<Setup>>) -> Json<Value> {
    let response = |state| Json(json!({"state":state}));
    let Ok(_permit) = s.operation.clone().try_acquire_owned() else {
        return response("busy");
    };
    let mut c = s.control.lock().await;
    if *s.shutdown.borrow() || c.phase != "blocked" || c.stop.is_some() {
        return response("close_app");
    }
    let blocked = crate::local_models::desktop::recovery_blocked();
    if !blocked {
        return response("no_incident");
    }
    match s.adapter.review_image_shutdown() {
        Ok("archived") => {
            c.error = Some("image_recovery_complete".into());
            response("archived")
        }
        Ok("restart_mac") => response("restart_mac"),
        _ => response("still_blocked"),
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ImageHistoryApproval {
    confirmed: bool,
}
async fn request_image_history_switch(
    State(s): State<Arc<Setup>>,
    Json(input): Json<ImageHistoryApproval>,
) -> Response {
    if !input.confirmed
        || *s.shutdown.borrow()
        || !s.adapter.image_history_switch_supported()
        || !s
            .home
            .get()
            .is_some_and(|url| url.starts_with("http://127.0.0.1:8015/app/"))
    {
        return failure("image_history_explicit_confirmation_required");
    }
    let Ok(_permit) = s.operation.clone().try_acquire_owned() else {
        return failure("operation_busy");
    };
    if *s.shutdown.borrow() || s.control.lock().await.phase != "running" {
        return failure("image_history_requires_running_desktop");
    }
    match s.adapter.request_image_history_switch() {
        Ok(()) => (StatusCode::ACCEPTED, Json(json!({"scheduled":true}))).into_response(),
        Err(e) => failure(e),
    }
}
async fn residency(State(s): State<Arc<Setup>>) -> Json<Value> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    {
        let c = s.control.lock().await;
        if c.phase != "running"
            || c.residency
                .as_ref()
                .is_none_or(|probe| probe.try_send(tx).is_err())
        {
            return Json(json!({"loaded":null}));
        }
    }
    let loaded = tokio::time::timeout(Duration::from_secs(3), rx)
        .await
        .ok()
        .and_then(Result::ok)
        .flatten();
    Json(json!({"loaded":loaded}))
}
async fn detect(State(s): State<Arc<Setup>>) -> Response {
    match s.adapter.snapshot() {
        Ok(v) => {
            Json(json!({"draft":v.draft,"baseline":v.baseline,"warning":v.warning})).into_response()
        }
        Err(e) => failure(e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateRequest {
    consent: bool,
}

async fn check_update(State(s): State<Arc<Setup>>, Json(request): Json<UpdateRequest>) -> Response {
    if !request.consent || !s.adapter.allows_update_check() {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({"error":"update_consent_required"})),
        )
            .into_response();
    }
    let Ok(mut checker) = s.updates.try_lock() else {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({"error":"update_check_busy"})),
        )
            .into_response();
    };
    checker.set_enabled(true);
    match checker.check_stable(env!("CARGO_PKG_VERSION")).await {
        Ok(Some(update)) => Json(
            json!({"available":true,"version":update.version,"release_url":update.release_url}),
        )
        .into_response(),
        Ok(None) => Json(json!({"available":false})).into_response(),
        Err(error) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({"error":error})),
        )
            .into_response(),
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Inventory {
    id: String,
}
async fn inventory(State(s): State<Arc<Setup>>, Json(v): Json<Inventory>) -> Response {
    if v.id.is_empty() || v.id.len() > 200 || v.id.chars().any(char::is_control) {
        return failure("invalid_catalog_id");
    }
    let Ok(_permit) = s.operation.try_acquire() else {
        return failure("operation_busy");
    };
    match tokio::time::timeout(Duration::from_secs(5), s.adapter.inventory(v.id)).await {
        Ok(Ok(state)) => Json(json!({"state":state,"inference_tested":false})).into_response(),
        Ok(Err(e)) => failure(e),
        Err(_) => Json(json!({"state":"timeout","inference_tested":false})).into_response(),
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModelName {
    name: String,
}
async fn managed_models() -> Response {
    match crate::local_models::manager::list().await {
        Ok(value) => Json(value).into_response(),
        Err(error) => failure(error),
    }
}
async fn pull_model(Json(v): Json<ModelName>) -> Response {
    match crate::local_models::manager::pull(&v.name).await {
        Ok(value) => Json(value).into_response(),
        Err(error) => failure(error),
    }
}
async fn delete_model(State(s): State<Arc<Setup>>, Json(v): Json<ModelName>) -> Response {
    let Ok(_permit) = s.operation.try_acquire() else {
        return failure("operation_busy");
    };
    if s.control.lock().await.stop.is_some() {
        return failure("stop_runtime_before_editing");
    }
    match crate::local_models::manager::delete(&v.name).await {
        Ok(()) => Json(json!({"deleted":true})).into_response(),
        Err(error) => failure(error),
    }
}
async fn model_progress() -> Response {
    match crate::local_models::manager::progress() {
        Ok(value) => Json(value).into_response(),
        Err(error) => failure(error),
    }
}
async fn cancel_model_download() -> Response {
    match crate::local_models::manager::cancel() {
        Ok(()) => Json(json!({"cancelled":true})).into_response(),
        Err(error) => failure(error),
    }
}
/// Metadata for the image-model downloader. No network, no filesystem effect.
async fn image_assets_info() -> Json<Value> {
    match seiya_observe::image::assets::info() {
        Ok(value) => Json(value),
        Err(code) => Json(json!({"error":code})),
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ImageAssetsDownload {
    approval: String,
}
/// Explicit, operator-approved download into an existing private directory.
/// Never automatic; serialized with other operations and cancellable on quit.
async fn image_assets_download(
    State(s): State<Arc<Setup>>,
    Json(v): Json<ImageAssetsDownload>,
) -> Response {
    const APPROVAL: &str = "image21-turbo-q4-three-assets-noncommercial-evaluation";
    if v.approval != APPROVAL {
        return failure("image_download_approval_required");
    }
    let Ok(_permit) = s.operation.try_acquire() else {
        return failure("operation_busy");
    };
    let root = match crate::local_models::image_store::root() {
        Ok(root) => root,
        Err(e) => return failure(e),
    };
    let mut shutdown = s.shutdown.subscribe();
    if *shutdown.borrow() {
        return failure("session_closed");
    }
    let result = tokio::select! {
        value = seiya_observe::image::download::download_into(&root) => value,
        _ = shutdown.changed() => Err("cancelled".into()),
    };
    match result {
        Ok(()) => Json(json!({"downloaded":true})).into_response(),
        Err(e) => failure(e),
    }
}
/// Translate a blocked start into a human diagnosis with a single action.
/// Read-only: no retries, no deletion, no inference is triggered here.
async fn diagnosis(State(s): State<Arc<Setup>>) -> Json<Value> {
    let c = s.control.lock().await;
    let raw = c.error.as_deref().unwrap_or_default();
    Json(
        json!({"phase":c.phase,"error":raw,"reason":startup_reason(raw),
            "retryable":can_retry_startup(&c) && s.adapter.available(),
            "blocked":c.phase == "blocked"}),
    )
}
/// Retry only a cleanly failed start, using the same saved-profile validation.
/// An uncertain stop stays blocked; no profile writes or inference.
async fn retry_saved_host(State(s): State<Arc<Setup>>) -> Response {
    let Ok(permit) = s.operation.clone().try_acquire_owned() else {
        return failure("operation_busy");
    };
    let mut c = s.control.lock().await;
    #[cfg(target_os = "macos")]
    if s.direct_uncertain
        .load(std::sync::atomic::Ordering::Acquire)
    {
        return failure("ollama_direct_result_uncertain");
    }
    let manual_desktop_start = cfg!(target_os = "macos")
        && s.home
            .get()
            .is_some_and(|home| crate::settings_menu::desktop_port(home) == Ok(8015))
        && c.stop.is_none()
        && matches!(c.phase, "unconfigured" | "saved");
    if *s.shutdown.borrow()
        || !(can_retry_startup(&c) || manual_desktop_start)
        || !s.adapter.available()
    {
        return failure("startup_retry_unavailable");
    }
    let (profile, solo) = match s.adapter.saved_host() {
        Ok(Some(saved)) => saved,
        Ok(None) => return failure("startup_retry_unavailable"),
        Err(e) => {
            c.error = Some(e);
            return failure("startup_profile_unavailable");
        }
    };
    #[cfg(target_os = "macos")]
    if !s.release_direct_images().await {
        return failure("image_jobs_busy");
    }
    let (stop, rx) = watch::channel(false);
    c.stop = Some(stop);
    c.phase = "starting";
    c.error = None;
    c.restored = true;
    drop(c);
    start_host(s, permit, profile, solo, rx);
    (StatusCode::ACCEPTED, Json(json!({"phase":"starting"}))).into_response()
}
fn can_retry_startup(c: &Control) -> bool {
    c.phase == "blocked"
        && c.stop.is_none()
        && matches!(
            c.error.as_deref(),
            Some(
                "shared_lease_busy"
                    | "image_recovery_complete"
                    | "gemma_web_disk_reserve"
                    | "gemma_web_swap_unknown"
                    | "gemma_web_preflight_not_normal_stable"
                    | "gemma_web_shared_inventory"
                    | "shared_model_resident_no_adoption"
            )
        )
}
fn startup_reason(code: &str) -> &'static str {
    match code {
        "selected_manifest_target" | "selected_blob_missing" =>
            "No se encontraron todos los archivos del modelo de chat guardado.",
        "selected_manifest_target_changed" | "selected_manifest_digest_changed" | "selected_blob_type_or_size" =>
            "El modelo de chat instalado no coincide con el perfil guardado.",
        "shared_lease_busy" => "Otro proceso está usando el motor local de Seiya.",
        "image_recovery_complete" => "Cierre revisado y registros conservados. Ya puedes abrir el chat.",
        "shared_model_resident_no_adoption" =>
            "Ollama ya tiene un modelo activo. Espera a que termine antes de reintentar.",
        "gemma_web_shared_inventory" =>
            "No se pudo consultar el servicio local de Ollama. Comprueba que esté disponible.",
        "gemma_web_swap_unknown" => "No se pudo comprobar el estado de la memoria del equipo.",
        "gemma_web_disk_reserve" => "Falta espacio libre para iniciar el chat (se necesitan 4 GiB).",
        "gemma_web_preflight_not_normal_stable" =>
            "La memoria del equipo no está lo bastante estable para iniciar el chat.",
        "" => "",
        "native_model_pending_operator_review_required"
        | "test_model_pending_operator_review_required"
        | "external_http_pending_operator_review_required"
        | "model_cleanup_quarantined_operator_review_required" =>
            "No pudimos confirmar que el motor anterior terminó de cerrarse.",
        _ if code.contains("cleanup_unconfirmed") || code == "host_task_failed" =>
            "No pudimos confirmar que el motor anterior terminó de cerrarse.",
        _ if code.starts_with("image_preflight:") =>
            "No se pudo completar la comprobación de imágenes. No se conoce cuál de sus verificaciones falló.",
        _ => "Seiya no pudo preparar el chat. Consulta el diagnóstico antes de reintentar.",
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ImageAssetsImport {
    directory: String,
}
/// Import already-owned models into the permanent private store. No network,
/// no move of the source, no overwrite of verified destinations.
async fn image_assets_import(Json(v): Json<ImageAssetsImport>) -> Response {
    if v.directory.is_empty() || v.directory.len() > 4096 || v.directory.contains('\0') {
        return failure("image_directory_invalid");
    }
    match crate::local_models::image_store::import_from(std::path::Path::new(&v.directory)) {
        Ok(()) => Json(json!({"imported":true})).into_response(),
        Err(e) => failure(e),
    }
}
/// State of the permanent image store, for the setup UI. No filesystem mutation.
async fn image_assets_state() -> Json<Value> {
    // Bounded metadata check only: never hash ~10 GB on a UI status poll.
    // Full size/hash verification happens on import/download and before use.
    match crate::local_models::image_store::root() {
        Ok(root) => match crate::local_models::image_store::presence(&root) {
            Ok(ready) => Json(json!({"ready":ready,"path":root.to_string_lossy()})),
            Err(e) => Json(json!({"ready":false,"error":e})),
        },
        Err(e) => Json(json!({"ready":false,"error":e})),
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Pick {
    field: String,
}
async fn pick(State(s): State<Arc<Setup>>, Json(v): Json<Pick>) -> Response {
    let Ok(_permit) = s.operation.try_acquire() else {
        return failure("operation_busy");
    };
    if !matches!(
        v.field.as_str(),
        "llm_binary" | "model_store" | "image_binary" | "image_assets"
    ) {
        return failure("unknown_picker");
    }
    let mut shutdown = s.shutdown.subscribe();
    if *shutdown.borrow() {
        return failure("session_closed");
    }
    let result = tokio::select! {
        value=s.adapter.pick(v.field)=>value,
        _=shutdown.changed()=>Err("cancelled".into()),
    };
    match result {
        Ok(path) => Json(json!({"path":path})).into_response(),
        Err(e) => failure(e),
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Review {
    draft: Draft,
    baseline: Vec<u8>,
}
async fn review(State(s): State<Arc<Setup>>, Json(v): Json<Review>) -> Response {
    let Ok(_permit) = s.operation.try_acquire() else {
        return failure("operation_busy");
    };
    let mut c = s.control.lock().await;
    if *s.shutdown.borrow() {
        return failure("session_closed");
    }
    if c.stop.is_some() {
        return failure("stop_runtime_before_editing");
    }
    c.reviewed = None;
    if !v.draft.bounded()
        || v.baseline.len() > 65536
        || (v.draft.roles.brain.trim().is_empty() && !s.adapter.allows_unassigned_configuration())
    {
        return failure("configuration_limits");
    }
    match s.adapter.review(v.draft, v.baseline) {
        Ok(approval) => {
            let token = uuid::Uuid::new_v4().to_string();
            let executable = s.adapter.available() && s.adapter.supports(&approval.draft);
            let summary = json!({"approval":token,"draft":approval.draft,"executable":executable,
                "filesystem_checked":s.adapter.filesystem_checked(),"inference_tested":false,
                "effects":s.adapter.effects()});
            c.reviewed = Some(Reviewed { token, approval });
            Json(summary).into_response()
        }
        Err(e) => failure(e),
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Confirm {
    approval: String,
    start: bool,
}
async fn confirm(State(s): State<Arc<Setup>>, Json(v): Json<Confirm>) -> Response {
    let Ok(permit) = s.operation.clone().try_acquire_owned() else {
        return failure("operation_busy");
    };
    let mut c = s.control.lock().await;
    if *s.shutdown.borrow() {
        return failure("session_closed");
    }
    if c.stop.is_some() {
        return failure("runtime_busy");
    }
    #[cfg(target_os = "macos")]
    if v.start
        && s.direct_uncertain
            .load(std::sync::atomic::Ordering::Acquire)
    {
        return failure("ollama_direct_result_uncertain");
    }
    let Some(reviewed) = c.reviewed.take() else {
        return failure("review_required");
    };
    if reviewed.token != v.approval {
        return failure("approval_invalid_or_consumed");
    }
    if reviewed.approval.baseline.len() > 65536 {
        return failure("configuration_limits");
    }
    if v.start && (!s.adapter.available() || !s.adapter.supports(&reviewed.approval.draft)) {
        return failure("selected_roles_not_supported_by_runtime");
    }
    #[cfg(target_os = "macos")]
    if !s.release_direct_images().await {
        return failure("image_jobs_busy");
    }
    if let Err(e) = s.adapter.save(&reviewed.approval) {
        return failure(e);
    }
    c.error = None;
    c.restored = false;
    c.phase = "saved";
    if !v.start {
        return Json(json!({"saved":true,"started":false})).into_response();
    }
    let profile = reviewed.approval.profile;
    let solo = reviewed.approval.draft.roles.workers.is_empty()
        && reviewed.approval.draft.roles.image.is_empty();
    let (stop, rx) = watch::channel(false);
    c.stop = Some(stop);
    c.phase = "starting";
    c.chat = None;
    c.bootstrap = None;
    drop(c);
    start_host(s, permit, profile, solo, rx);
    (
        StatusCode::ACCEPTED,
        Json(json!({"saved":true,"started":false,"phase":"starting"})),
    )
        .into_response()
}
fn start_host(
    s: Arc<Setup>,
    permit: OwnedSemaphorePermit,
    profile: Vec<u8>,
    solo: bool,
    rx: watch::Receiver<bool>,
) {
    tokio::spawn(async move {
        // The permit serializes startup, but Stop can always signal cancellation.
        match s
            .adapter
            .start(profile, solo, rx, s.home.get().unwrap().clone())
            .await
        {
            Ok(engine) => {
                *s.mounted.write().unwrap() = engine.router;
                let mut c = s.control.lock().await;
                if c.stop.as_ref().is_some_and(|v| *v.borrow()) {
                    c.phase = "stopping";
                } else {
                    c.phase = "running";
                    c.residency = engine.residency;
                    c.vision_provider = engine.vision_provider;
                    c.chat = Some(engine.home);
                    c.bootstrap = Some(engine.bootstrap);
                }
                drop(c);
                drop(permit);
                let result = engine
                    .done
                    .await
                    .unwrap_or_else(|_| Err("host_task_failed".into()));
                *s.mounted.write().unwrap() = Router::new();
                let mut c = s.control.lock().await;
                c.chat = None;
                c.residency = None;
                c.vision_provider = None;
                c.bootstrap = None;
                c.phase = if result.is_ok() { "saved" } else { "blocked" };
                c.error = result.err();
                // Uncertain cleanup deliberately prevents another startup.
                if c.error.is_none() {
                    c.stop = None;
                }
            }
            Err(e) => {
                let mut c = s.control.lock().await;
                c.phase = "blocked";
                let uncertain = e.contains("cleanup_unconfirmed") || e == "host_task_failed";
                c.error = Some(e);
                // Adapter returns only after awaiting shutdown on startup error.
                if !uncertain {
                    c.stop = None;
                }
            }
        }
    });
}
async fn enter(State(s): State<Arc<Setup>>, r: Request) -> Response {
    let mut c = s.control.lock().await;
    if c.phase != "running" {
        return failure("runtime_not_ready");
    }
    // The shell and mounted chat must retain the browser's exact origin. Only
    // the debug test instance may translate its canonical loopback link.
    let reusable = cfg!(debug_assertions)
        && s.home
            .get()
            .is_some_and(|v| v.starts_with("http://127.0.0.1:8016/app/"));
    let localhost = reusable
        && crate::single_header(r.headers(), axum::http::header::HOST) == Some("localhost:8016");
    let url = c.bootstrap.as_ref().or(c.chat.as_ref()).cloned();
    let url = if localhost {
        match url.map(|v| {
            let mut parsed = reqwest::Url::parse(&v).map_err(|_| "invalid_chat_destination")?;
            if parsed.scheme() != "http"
                || parsed.host_str() != Some("127.0.0.1")
                || parsed.port() != Some(8016)
                || !parsed.username().is_empty()
                || parsed.password().is_some()
            {
                return Err("invalid_chat_destination");
            }
            parsed
                .set_host(Some("localhost"))
                .map_err(|_| "invalid_chat_destination")?;
            Ok(parsed.into())
        }) {
            Some(Ok(v)) => Some(v),
            Some(Err(code)) => return failure(code),
            None => None,
        }
    } else {
        url
    };
    // The dev chat's own bootstrap is reusable. Keep it available to a second
    // browser; normal desktop sessions still consume their first link once.
    if !reusable && c.bootstrap.is_some() && url.is_some() {
        c.bootstrap.take();
    }
    Json(json!({"url":url})).into_response()
}
async fn stop(State(s): State<Arc<Setup>>) -> Json<Value> {
    let mut c = s.control.lock().await;
    c.reviewed = None;
    if let Some(tx) = &c.stop {
        tx.send_replace(true);
        if c.phase != "blocked" {
            c.phase = "stopping";
        }
    }
    Json(json!({"phase":c.phase}))
}
async fn quit(State(s): State<Arc<Setup>>) -> StatusCode {
    let _ = stop(State(s.clone())).await;
    s.shutdown.send_replace(true);
    StatusCode::ACCEPTED
}
fn application(s: Arc<Setup>) -> (Router, String, String) {
    application_at(s, "127.0.0.1:8015".parse().unwrap())
}
fn application_at(s: Arc<Setup>, address: std::net::SocketAddr) -> (Router, String, String) {
    application_at_with_key(s, address, None)
}
fn application_at_with_key(
    s: Arc<Setup>,
    address: std::net::SocketAddr,
    key: Option<String>,
) -> (Router, String, String) {
    let unified = cfg!(target_os = "macos")
        && address == std::net::SocketAddr::from(([127, 0, 0, 1], 8015))
        && key.is_none();
    let page_route = if address.port() == 8016 && key.is_none() {
        get(preview::page)
    } else {
        get(page)
    };
    let inner = Router::new()
        .route("/api/status", get(status))
        .route("/api/residency", post(residency))
        .route("/api/detect", get(detect))
        .route("/api/update-check", post(check_update))
        .route("/api/recovery/status", get(recovery_status))
        .route("/api/recovery/recheck", post(recovery_recheck))
        .route(
            "/api/image-history/start-fresh",
            post(request_image_history_switch),
        )
        .route("/api/diagnosis", get(diagnosis))
        .route("/api/startup/retry", post(retry_saved_host))
        .route("/api/inventory", post(inventory))
        .route("/api/models", get(managed_models))
        .route("/api/models/pull", post(pull_model))
        .route("/api/models/progress", get(model_progress))
        .route("/api/models/cancel", post(cancel_model_download))
        .route("/api/models/delete", post(delete_model))
        .route("/api/image-assets/info", get(image_assets_info))
        .route("/api/image-assets/state", get(image_assets_state))
        .route("/api/image-assets/import", post(image_assets_import))
        .route("/api/image-assets/download", post(image_assets_download))
        .route("/api/pick", post(pick))
        .route("/api/review", post(review))
        .route("/api/confirm", post(confirm))
        .route("/api/enter", post(enter))
        .route("/api/stop", post(stop))
        .route("/api/quit", post(quit));
    let inner = if unified {
        inner.route("/settings", page_route)
    } else {
        inner.route("/", page_route)
    };
    #[cfg(target_os = "macos")]
    let inner = if unified {
        inner.merge(ollama_direct::router())
    } else {
        inner
    };
    #[cfg(target_os = "linux")]
    let inner = if address.port() == 8015 {
        inner
            .route("/api/assist/sum", post(calculator::open))
            .route("/api/assist/goal", post(calculator::goal))
    } else {
        inner
    };
    let inner = inner
        .layer(DefaultBodyLimit::max(128 * 1024))
        .layer(axum::middleware::from_fn_with_state(s.clone(), admission))
        .with_state(s.clone());
    #[cfg(target_os = "macos")]
    let inner = if address == std::net::SocketAddr::from(([127, 0, 0, 1], 8015)) && key.is_none() {
        inner.merge(
            crate::tools::text_web::router(
                format!("http://{address}"),
                s.shutdown.subscribe(),
                s.operation.clone(),
            )
            .merge(crate::tools::search_web::router(format!(
                "http://{address}"
            )))
            .layer(axum::middleware::from_fn_with_state(s.clone(), admission)),
        )
    } else {
        inner
    };
    #[cfg(target_os = "macos")]
    let inner = inner.layer(axum::Extension(ollama_direct::engine::Engines::default()));
    let persistent_test = key.is_some();
    let (app, bootstrap, home) = if persistent_test {
        crate::pair_trial::access::desktop_shell_with_key(address, inner, key)
    } else {
        crate::pair_trial::access::desktop_shell(address, inner)
    };
    s.home.set(home.clone()).unwrap();
    let prefix = reqwest::Url::parse(&home).unwrap().path().to_owned();
    let bootstrap_path = reqwest::Url::parse(&bootstrap).unwrap().path().to_owned();
    let dispatch = Router::new().fallback(move |r: Request| {
        let selected = if r.uri().path().starts_with(&prefix)
            || r.uri().path() == bootstrap_path
            || persistent_test && r.uri().path() == "/app/"
        {
            app.clone()
        } else {
            s.mounted.read().unwrap().clone()
        };
        async move {
            selected
                .oneshot(r)
                .await
                .unwrap_or_else(|never| match never {})
        }
    });
    (dispatch, bootstrap, home)
}
async fn admission(
    State(s): State<Arc<Setup>>,
    r: Request,
    next: axum::middleware::Next,
) -> Response {
    if *s.shutdown.borrow() {
        return StatusCode::GONE.into_response();
    }
    let Ok(permit) = s.bodies.try_acquire() else {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    };
    let limit = if r.method() == axum::http::Method::PUT
        && matches!(r.uri().path(), "/api/history/main" | "/api/history/solo")
    {
        8 * 1024 * 1024
    } else {
        128 * 1024
    };
    let (parts, body) = r.into_parts();
    let body = match tokio::time::timeout(Duration::from_secs(5), axum::body::to_bytes(body, limit))
        .await
    {
        Ok(Ok(bytes)) => bytes,
        Ok(Err(_)) => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
        Err(_) => return StatusCode::REQUEST_TIMEOUT.into_response(),
    };
    drop(permit);
    if *s.shutdown.borrow() {
        return StatusCode::GONE.into_response();
    }
    next.run(Request::from_parts(parts, axum::body::Body::from(body)))
        .await
}
pub(crate) async fn run(
    adapter: Arc<dyn Adapter>,
    open: impl FnOnce(String) -> Work<'static, String>,
) -> Result<(), String> {
    run_at(adapter, open, 8015).await
}
async fn run_at(
    adapter: Arc<dyn Adapter>,
    open: impl FnOnce(String) -> Work<'static, String>,
    port: u16,
) -> Result<(), String> {
    if !matches!(port, 8015 | 8016) {
        return Err("desktop_port_not_allowed".into());
    }
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let listener = match tokio::net::TcpListener::bind(address).await {
        Ok(listener) => listener,
        #[cfg(any(target_os = "linux", target_os = "macos"))]
        Err(e) if port == 8015 && e.kind() == std::io::ErrorKind::AddrInUse => {
            let home = reopen::current().await?;
            return open(home).await.map(|_| ());
        }
        Err(_) => return Err("desktop_port_busy_no_adoption".into()),
    };
    let (shutdown, mut rx) = watch::channel(false);
    let signal_shutdown = shutdown.clone();
    let signal = tokio::spawn(async move {
        termination().await;
        signal_shutdown.send_replace(true);
    });
    let state = Setup::new(adapter, shutdown.clone());
    let (app, bootstrap, _home) = if port == 8015 {
        application(state.clone())
    } else {
        application_at_with_key(
            state.clone(),
            address,
            Some(crate::pair_trial::access::test_key()?),
        )
    };
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let _reopen = if port == 8015 {
        Some(reopen::serve(_home)?)
    } else {
        None
    };
    // A previously approved manager can prepare the host again, not a model.
    // Missing/invalid state stays visible in setup; never retry or rewrite it.
    if port == 8015 {
        state.adapter.apply_image_history_switch();
    }
    if !cfg!(target_os = "macos") || port != 8015 {
        restore_saved_host(&state).await;
    }
    let mut server = tokio::spawn(async move { axum::serve(listener, app).await });
    let opened =
        tokio::select! { value=open(bootstrap)=>value, _=rx.changed()=>Err("cancelled".into()) };
    let mut server_ended = false;
    if opened.is_ok() && !*rx.borrow() {
        server_ended = wait_for_desktop_shutdown(&mut rx, &mut server).await;
        if server_ended {
            shutdown.send_replace(true);
        }
    }
    shutdown.send_replace(true);
    signal.abort();
    let _ = signal.await;
    let _ = stop(State(state.clone())).await;
    #[cfg(target_os = "macos")]
    let images_drained = {
        let images = state.direct_images.lock().await.take();
        match images {
            Some(images) => images.shutdown().await,
            None => true,
        }
    };
    // Stop remains live until all runtime work confirms cleanup; no force-kill.
    loop {
        let c = state.control.lock().await;
        if c.stop.is_none() || c.phase == "blocked" {
            break;
        }
        drop(c);
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    server.abort();
    if !server_ended {
        let _ = server.await;
    }
    let c = state.control.lock().await;
    if c.phase == "blocked" && c.stop.is_some() {
        return Err("host_cleanup_unconfirmed".into());
    }
    #[cfg(target_os = "macos")]
    if !images_drained {
        return Err("image_cleanup_unconfirmed".into());
    }
    if server_ended {
        return Err("desktop_web_ended_unexpectedly".into());
    }
    match opened {
        Ok(_) => Ok(()),
        Err(e) if e == "cancelled" => Ok(()),
        Err(e) => Err(e),
    }
}

/// Espera el cierre explícito o el fin del servidor, sin plazo de sesión.
async fn wait_for_desktop_shutdown(
    shutdown: &mut watch::Receiver<bool>,
    server: &mut tokio::task::JoinHandle<Result<(), std::io::Error>>,
) -> bool {
    tokio::select! {
        _ = shutdown.changed() => false,
        _ = server => true,
    }
}
async fn restore_saved_host(state: &Arc<Setup>) {
    match state.adapter.saved_host() {
        Ok(Some((profile, solo))) if state.adapter.available() => {
            let permit = state.operation.clone().try_acquire_owned().unwrap();
            let (stop, rx) = watch::channel(false);
            {
                let mut c = state.control.lock().await;
                c.stop = Some(stop);
                c.phase = "starting";
                c.restored = true;
            }
            start_host(state.clone(), permit, profile, solo, rx);
        }
        Ok(Some(_)) | Ok(None) => {}
        Err(e) => {
            let mut c = state.control.lock().await;
            c.phase = "blocked";
            c.error = Some(e);
        }
    }
}
async fn termination() {
    #[cfg(unix)]
    {
        if let Ok(mut term) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            tokio::select! { _=term.recv()=>{}, _=tokio::signal::ctrl_c()=>{} }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

#[cfg(any(test, all(debug_assertions, target_os = "macos")))]
struct Unsupported;
#[cfg(any(test, all(debug_assertions, target_os = "macos")))]
impl Adapter for Unsupported {
    fn available(&self) -> bool {
        false
    }
    fn snapshot(&self) -> Result<Snapshot, String> {
        Ok(Snapshot { draft: Draft::default(), baseline: vec![], warning: Some("Esta plataforma todavía no tiene adaptador de inferencia local. El chat está desactivado; no se usa un proveedor remoto.".into()) })
    }
    fn review(&self, _: Draft, _: Vec<u8>) -> Result<Approval, String> {
        Err("platform_adapter_not_implemented".into())
    }
    fn save(&self, _: &Approval) -> Result<(), String> {
        Err("platform_adapter_not_implemented".into())
    }
    fn pick(&self, _: String) -> Work<'_, String> {
        Box::pin(async { Err("platform_picker_not_implemented".into()) })
    }
    fn start(&self, _: Vec<u8>, _: bool, _: watch::Receiver<bool>, _: String) -> Work<'_, Engine> {
        Box::pin(async { Err("platform_adapter_not_implemented".into()) })
    }
}
pub async fn launch() -> Result<(), String> {
    launch_catalog(None).await
}
#[cfg(target_os = "linux")]
mod calculator;
#[cfg(target_os = "macos")]
mod direct_images;
#[cfg(target_os = "macos")]
pub(crate) mod ollama_direct;
mod preview;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod reopen;
/// Local UI-only test server on 8016. Never constructs a native runtime adapter.
pub async fn launch_preview() -> Result<(), String> {
    preview::launch().await
}

/// Isolated desktop UI for testing chat and workspace tools without installing a package.
#[cfg(all(debug_assertions, target_os = "macos"))]
pub async fn launch_dev_workspace() -> Result<(), String> {
    let address = std::net::SocketAddr::from(([127, 0, 0, 1], 8017));
    let listener = tokio::net::TcpListener::bind(address)
        .await
        .map_err(|_| "development_port_8017_unavailable")?;
    let (shutdown, rx) = watch::channel(false);
    let state = Setup::new(Arc::new(Unsupported), shutdown.clone());
    let inner = ollama_direct::workspace_router()
        .with_state(state.clone())
        .merge(
            crate::tools::text_web::router(
                format!("http://{address}"),
                rx,
                state.operation.clone(),
            )
            .merge(crate::tools::search_web::router(format!(
                "http://{address}"
            ))),
        )
        .layer(axum::Extension(ollama_direct::engine::Engines::default()))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            admission,
        ));
    let (app, bootstrap, home) = crate::pair_trial::access::desktop_shell(address, inner);
    state
        .home
        .set(home)
        .map_err(|_| "desktop_home_already_set")?;
    let server = axum::serve(listener, app).with_graceful_shutdown(async move {
        termination().await;
        shutdown.send_replace(true);
    });
    tokio::try_join!(
        async { server.await.map_err(|_| "development_server_failed") },
        async {
            let status = tokio::time::timeout(
                Duration::from_secs(10),
                tokio::process::Command::new("/usr/bin/open")
                    .arg(bootstrap)
                    .kill_on_drop(true)
                    .status(),
            )
            .await
            .map_err(|_| "browser_open_timeout")?
            .map_err(|_| "browser_open_failed")?;
            status.success().then_some(()).ok_or("browser_open_failed")
        }
    )?;
    Ok(())
}
/// Full desktop flow on the dedicated test port. No automatic start/inference.
pub async fn launch_test_chat() -> Result<(), String> {
    if !cfg!(debug_assertions) {
        return Err("development_test_chat_only".into());
    }
    #[cfg(target_os = "macos")]
    let adapter: Arc<dyn Adapter> = Arc::new(crate::launcher::WebAdapter::new()?);
    #[cfg(not(target_os = "macos"))]
    return Err("native_test_chat_macos_only".into());
    #[cfg(target_os = "macos")]
    run_at(
        adapter,
        |_url| {
            Box::pin(async move {
                let status = tokio::time::timeout(
                    Duration::from_secs(10),
                    tokio::process::Command::new("/usr/bin/open")
                        .arg("http://localhost:8016/app/")
                        .kill_on_drop(true)
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .status(),
                )
                .await
                .map_err(|_| "browser_open_timeout")?
                .map_err(|_| "browser_open_failed")?;
                if !status.success() {
                    return Err("browser_open_failed".into());
                }
                println!("Seiya chat de pruebas · http://localhost:8016/app/");
                Ok(String::new())
            })
        },
        8016,
    )
    .await
}
pub async fn launch_catalog(explicit: Option<std::path::PathBuf>) -> Result<(), String> {
    let root = crate::local_models::storage::default_root()?;
    let mut path = explicit
        .clone()
        .unwrap_or_else(|| root.join("local-models.json"));
    if !path.is_absolute() {
        return Err("absolute_catalog_path_required".into());
    }
    if explicit.is_some()
        && std::fs::symlink_metadata(&path)
            .is_ok_and(|m| m.is_file() && !m.file_type().is_symlink())
    {
        path = path
            .canonicalize()
            .map_err(|_| "catalog_canonical_path_required")?;
    }
    let portable = explicit.is_some() || std::fs::symlink_metadata(&path).is_ok();
    #[cfg(target_os = "macos")]
    let adapter: Arc<dyn Adapter> = if portable {
        Arc::new(crate::local_models::desktop::Desktop::new(root, path))
    } else {
        Arc::new(crate::launcher::WebAdapter::new()?)
    };
    #[cfg(not(target_os = "macos"))]
    let adapter: Arc<dyn Adapter> = {
        let _ = portable;
        Arc::new(crate::local_models::desktop::Desktop::new(root, path))
    };
    run(adapter, |url| {
        Box::pin(async move {
            #[cfg(target_os = "macos")]
            let mut command = tokio::process::Command::new("/usr/bin/open");
            #[cfg(target_os = "windows")]
            let mut command = {
                let root = std::env::var_os("SystemRoot").ok_or("windows_system_root_required")?;
                let mut c = tokio::process::Command::new(
                    std::path::Path::new(&root).join("System32/rundll32.exe"),
                );
                c.arg("url.dll,FileProtocolHandler");
                c
            };
            #[cfg(not(any(target_os = "macos", target_os = "windows")))]
            let mut command = tokio::process::Command::new("xdg-open");
            let status = tokio::time::timeout(
                Duration::from_secs(10),
                command
                    .arg(&url)
                    .kill_on_drop(true)
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .status(),
            )
            .await
            .map_err(|_| "browser_open_timeout")?
            .map_err(|_| "browser_open_failed")?;
            if status.success() {
                Ok(String::new())
            } else {
                Err("browser_open_failed".into())
            }
        })
    })
    .await
}

#[cfg(test)]
mod tests;

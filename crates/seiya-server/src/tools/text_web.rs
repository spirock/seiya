//! Desktop-cookie-only text editor, separate from model dispatch.
use super::text_flow::TextFlow;
use axum::{
    extract::{DefaultBodyLimit, State},
    http::{header, HeaderMap, StatusCode},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::HashMap, path::PathBuf, sync::Arc, time::Instant};
use tokio::sync::Mutex;
use uuid::Uuid;

#[derive(Default)]
struct Workspace {
    session: Uuid,
    project: Option<TextFlow>,
    chats: HashMap<Uuid, TextFlow>,
    #[cfg(target_os = "macos")]
    store: Option<crate::sqlite_store::Store>,
    #[cfg(target_os = "macos")]
    store_required: bool,
    #[cfg(target_os = "macos")]
    port: u16,
    #[cfg(target_os = "macos")]
    terminal_project: Option<TextFlow>,
}

#[derive(Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
enum Frame {
    Select {},
    Reset {},
    WorkspaceSelect {
        #[serde(deserialize_with = "identifier")]
        chat: Uuid,
    },
    #[cfg(target_os = "macos")]
    WorkspaceCheck {
        remember: Option<bool>,
        #[serde(deserialize_with = "identifier")]
        chat: Uuid,
        #[serde(deserialize_with = "identifier")]
        project: Uuid,
    },
    WorkspaceRead {
        #[serde(deserialize_with = "identifier")]
        project: Uuid,
        path: String,
        confirmed: bool,
    },
    #[cfg(target_os = "macos")]
    WorkspaceCoding {
        engine: String,
        #[serde(deserialize_with = "identifier")]
        chat: Uuid,
        #[serde(deserialize_with = "identifier")]
        project: Uuid,
        model: String,
        prompt: String,
        context: String,
        #[serde(default)]
        write: Option<CodingWrite>,
    },
    #[cfg(target_os = "macos")]
    TerminalProject {
        workspace: Option<WorkspaceId>,
    },
    Preview {
        #[serde(deserialize_with = "identifier")]
        project: Uuid,
        path: String,
        text: String,
    },
    #[cfg(target_os = "macos")]
    PreviewShell {
        #[serde(deserialize_with = "identifier")]
        project: Uuid,
        path: String,
        text: String,
    },
    Compare {
        #[serde(deserialize_with = "identifier")]
        project: Uuid,
        path: String,
        text: String,
    },
    #[cfg(target_os = "macos")]
    Edit {
        #[serde(deserialize_with = "identifier")]
        project: Uuid,
        path: String,
        text: String,
    },
    #[cfg(target_os = "macos")]
    Undo {
        #[serde(deserialize_with = "identifier")]
        project: Uuid,
    },
    Confirm {
        #[serde(deserialize_with = "identifier")]
        project: Uuid,
        #[serde(deserialize_with = "identifier")]
        id: Uuid,
        confirmed: bool,
    },
    Cancel {
        #[serde(deserialize_with = "identifier")]
        project: Uuid,
        #[serde(deserialize_with = "identifier")]
        id: Uuid,
    },
}

#[cfg(target_os = "macos")]
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CodingWrite {
    target: Option<String>,
}

#[cfg(target_os = "macos")]
#[derive(Deserialize)]
#[serde(transparent)]
struct WorkspaceId(#[serde(deserialize_with = "identifier")] Uuid);

fn identifier<'de, D: serde::Deserializer<'de>>(data: D) -> Result<Uuid, D::Error> {
    let value = String::deserialize(data)?;
    Uuid::parse_str(&value)
        .ok()
        .filter(|id| id.to_string() == value && !id.is_nil())
        .ok_or_else(|| serde::de::Error::custom("invalid text identifier"))
}

#[derive(Clone)]
pub(super) struct Access {
    workspace: Arc<Mutex<Workspace>>,
    origin: String,
    #[cfg(target_os = "macos")]
    pub(super) terminal: Arc<tokio::sync::Semaphore>,
    #[cfg(target_os = "macos")]
    pub(super) shutdown: tokio::sync::watch::Receiver<bool>,
    #[cfg(target_os = "macos")]
    inference: Arc<tokio::sync::Semaphore>,
    #[cfg(test)]
    fixture: Option<PathBuf>,
}

#[cfg(target_os = "macos")]
pub(crate) fn router(
    origin: String,
    shutdown: tokio::sync::watch::Receiver<bool>,
    inference: Arc<tokio::sync::Semaphore>,
) -> Router {
    let port = match origin.as_str() {
        "http://127.0.0.1:8015" => 8015,
        "http://127.0.0.1:8017" => 8017,
        _ => 0,
    };
    let store = if port != 0 {
        crate::local_models::storage::default_root()
            .and_then(|root| crate::sqlite_store::Store::open_at(&root, port))
            .ok()
    } else {
        None
    };
    let (store, chats) = match store {
        Some(store) => match store.all_workspaces(port) {
            Ok(chats) => (Some(store), chats),
            Err(_) => (None, Vec::new()),
        },
        None => (None, Vec::new()),
    };
    let chats = chats
        .into_iter()
        .filter_map(|(id, saved)| Some((id, TextFlow::restore_sqlite(saved)?)))
        .collect();
    build(Access {
        workspace: Arc::new(Mutex::new(Workspace {
            session: Uuid::new_v4(),
            chats,
            store,
            store_required: true,
            port,
            ..Workspace::default()
        })),
        origin,
        terminal: Arc::new(tokio::sync::Semaphore::new(1)),
        shutdown,
        inference,
        #[cfg(test)]
        fixture: None,
    })
}

#[cfg(test)]
pub(super) fn fixture_router(origin: String, path: PathBuf) -> Router {
    fixture(
        origin,
        path,
        #[cfg(target_os = "macos")]
        tokio::sync::watch::channel(false).1,
    )
}

#[cfg(all(test, target_os = "macos"))]
pub(crate) fn terminal_fixture(
    origin: String,
    path: PathBuf,
    shutdown: tokio::sync::watch::Receiver<bool>,
) -> Router {
    fixture(origin, path, shutdown)
}

#[cfg(test)]
fn fixture(
    origin: String,
    path: PathBuf,
    #[cfg(target_os = "macos")] shutdown: tokio::sync::watch::Receiver<bool>,
) -> Router {
    build(Access {
        workspace: Arc::new(Mutex::new(Workspace {
            session: Uuid::new_v4(),
            #[cfg(target_os = "macos")]
            store: Some(crate::sqlite_store::Store::memory()),
            ..Workspace::default()
        })),
        origin,
        #[cfg(target_os = "macos")]
        terminal: Arc::new(tokio::sync::Semaphore::new(1)),
        #[cfg(target_os = "macos")]
        shutdown,
        #[cfg(target_os = "macos")]
        inference: Arc::new(tokio::sync::Semaphore::new(1)),
        fixture: Some(path),
    })
}

fn build(state: Access) -> Router {
    let router = Router::new()
        .route("/tools/text", get(page))
        .route("/tools/text.js", get(script))
        .route("/api/tools/text", post(action));
    #[cfg(target_os = "macos")]
    let router = router.merge(super::terminal_web::routes());
    router
        .layer(DefaultBodyLimit::max(128 * 1024))
        .with_state(state)
}

#[cfg(target_os = "macos")]
impl Access {
    pub(super) fn terminal_login(&self) -> bool {
        #[cfg(test)]
        if self.fixture.is_some() {
            return false;
        }
        true
    }

    pub(super) fn same_origin(&self, headers: &HeaderMap) -> bool {
        crate::single_header(headers, header::ORIGIN) == Some(self.origin.as_str())
    }

    pub(super) async fn terminal_directory(&self, project: Uuid) -> Result<PathBuf, &'static str> {
        let mut workspace = self.workspace.lock().await;
        let directory = workspace
            .terminal_project
            .as_ref()
            .filter(|p| p.matches(project))
            .ok_or("terminal_project_required")?
            .terminal_directory()?;
        workspace.terminal_project.take();
        Ok(directory)
    }
}
async fn page() -> impl IntoResponse {
    (
        [(header::CONTENT_SECURITY_POLICY, "default-src 'none'; script-src 'self'; connect-src 'self'; base-uri 'none'; frame-ancestors 'none'")],
        Html(include_str!("text_web.html")),
    )
}

async fn script() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "text/javascript; charset=utf-8"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        concat!(
            include_str!("text_request_ui.js"),
            "\n",
            include_str!("text_web.js")
        ),
    )
}

fn fail(status: StatusCode, code: &'static str) -> Response {
    (status, Json(json!({"error":code}))).into_response()
}

async fn action(
    State(access): State<Access>,
    #[cfg(target_os = "macos")] engines: Option<
        axum::Extension<crate::desktop_setup::ollama_direct::engine::Engines>,
    >,
    headers: HeaderMap,
    Json(frame): Json<Frame>,
) -> Response {
    if crate::single_header(&headers, header::ORIGIN) != Some(access.origin.as_str()) {
        return fail(StatusCode::FORBIDDEN, "text_origin_required");
    }
    #[cfg(target_os = "macos")]
    if let Frame::WorkspaceCoding {
        engine,
        chat,
        project,
        model,
        prompt,
        context,
        write,
    } = frame
    {
        let Some(axum::Extension(engines)) = engines else {
            return fail(StatusCode::CONFLICT, "engine_required");
        };
        return coding_turn(
            access,
            chat,
            project,
            (engines, engine, model),
            prompt,
            context,
            write,
        )
        .await;
    }
    let Ok(mut workspace) = access.workspace.clone().try_lock_owned() else {
        return fail(StatusCode::CONFLICT, "text_busy");
    };
    let pick_folder = match frame {
        Frame::Select {} => {
            workspace.project = None;
            true
        }
        Frame::WorkspaceSelect { chat } => {
            if workspace.chats.len() >= 64 && !workspace.chats.contains_key(&chat) {
                return fail(StatusCode::CONFLICT, "text_workspace_limit");
            }
            true
        }
        #[cfg(target_os = "macos")]
        Frame::TerminalProject { workspace: ref id } => {
            workspace.terminal_project = None;
            id.is_none()
        }
        _ => false,
    };
    let chosen = if pick_folder {
        match pick(&access).await {
            Ok(path) => Some(path),
            Err(code) => return fail(StatusCode::CONFLICT, code),
        }
    } else {
        None
    };
    // Filesystem syncs run off the async worker. The lock stays with the
    // operation even if the request disappears; the client never resends.
    tokio::task::spawn_blocking(move || dispatch(&mut workspace, frame, chosen))
        .await
        .unwrap_or_else(|_| fail(StatusCode::INTERNAL_SERVER_ERROR, "text_result_unknown"))
}

fn dispatch(workspace: &mut Workspace, frame: Frame, chosen: Option<PathBuf>) -> Response {
    let result: Result<Value, &'static str> = (|| {
        let project_id = match frame {
            #[cfg(target_os = "macos")]
            Frame::TerminalProject { workspace: id } => {
                let path = if let Some(WorkspaceId(id)) = id {
                    workspace
                        .chats
                        .values()
                        .find(|p| p.matches(id))
                        .ok_or("text_project_changed")?
                        .terminal_directory()?
                } else {
                    chosen.ok_or("text_project_required")?
                };
                let project = TextFlow::for_project(&path).map_err(|_| "text_project_invalid")?;
                let selection = project.selection();
                workspace.terminal_project = Some(project);
                return Ok(json!({"project":selection}));
            }
            Frame::WorkspaceSelect { chat } => {
                let path = chosen.ok_or("text_project_required")?;
                let project = TextFlow::for_project(&path).map_err(|_| "text_project_invalid")?;
                #[cfg(target_os = "macos")]
                if workspace.store_required {
                    let store = workspace.store.as_ref().ok_or("text_workspace_storage")?;
                    let selection = project.saved_workspace()?;
                    store
                        .save_workspace(
                            workspace.port,
                            chat,
                            &selection.id,
                            &selection.path,
                            (selection.device, selection.inode),
                        )
                        .map_err(|_| "text_workspace_storage")?;
                }
                let selection = project.selection();
                workspace.chats.insert(chat, project);
                return Ok(json!({"project":selection}));
            }
            #[cfg(target_os = "macos")]
            Frame::WorkspaceCheck {
                chat,
                project,
                remember,
            } => {
                let selected = workspace
                    .chats
                    .get(&chat)
                    .filter(|candidate| candidate.matches(project))
                    .ok_or("text_project_changed")?;
                selected.terminal_directory()?;
                let store = workspace.store.as_ref().ok_or("text_workspace_storage")?;
                let id = project.to_string();
                if let Some(allow) = remember {
                    store
                        .save_permission(workspace.port, &id, if allow { "allow" } else { "deny" })
                        .map_err(|_| "text_workspace_storage")?;
                }
                let allowed = store
                    .load_permission(workspace.port, &id)
                    .map_err(|_| "text_workspace_storage")?
                    .as_deref()
                    == Some("allow");
                return Ok(json!({"ready":true,"allowed":allowed}));
            }
            #[cfg(target_os = "macos")]
            Frame::WorkspaceCoding { .. } => return Err("opencode_invalid_request"),
            Frame::Select {} => {
                let path = chosen.ok_or("text_project_required")?;
                let project = TextFlow::for_project(&path).map_err(|_| "text_project_invalid")?;
                let selection = project.selection();
                workspace.project = Some(project);
                return Ok(json!({"project":selection,"editing":cfg!(target_os = "macos")}));
            }
            Frame::Reset {} => {
                workspace.project = None;
                return Ok(json!({}));
            }
            Frame::WorkspaceRead {
                project,
                path,
                confirmed,
            } => {
                if !confirmed {
                    return Err("text_confirmation_required");
                }
                let project = workspace
                    .chats
                    .values()
                    .find(|candidate| candidate.matches(project))
                    .ok_or("text_project_changed")?;
                return Ok(json!({"text":project.read_workspace_file(&path)?}));
            }
            Frame::Confirm {
                confirmed: false, ..
            } => return Err("text_confirmation_required"),
            Frame::Preview { project, .. }
            | Frame::Compare { project, .. }
            | Frame::Confirm { project, .. }
            | Frame::Cancel { project, .. } => project,
            #[cfg(target_os = "macos")]
            Frame::Edit { project, .. }
            | Frame::Undo { project }
            | Frame::PreviewShell { project, .. } => project,
        };
        let project = workspace
            .project
            .as_mut()
            .into_iter()
            .chain(workspace.chats.values_mut())
            .find(|p| p.matches(project_id))
            .ok_or("text_project_changed")?;
        let session = workspace.session;
        let now = Instant::now();
        match frame {
            Frame::Compare { path, text, .. } => project.compare(&path, &text),
            #[cfg(target_os = "macos")]
            Frame::Edit { path, text, .. } => project.stage_edit(session, &path, &text, now),
            #[cfg(target_os = "macos")]
            Frame::Undo { .. } => project.stage_undo(session, now),
            Frame::Preview { path, text, .. } => {
                let (id, proposal) = project.stage(session, &path, &text, now)?;
                Ok(json!({"id":id.to_string(),"preview":proposal.arguments}))
            }
            #[cfg(target_os = "macos")]
            Frame::PreviewShell { path, text, .. } => {
                let (id, proposal) = project.stage_shell(session, &path, &text, now)?;
                Ok(json!({"id":id.to_string(),"preview":proposal.arguments,"shell":true}))
            }
            Frame::Confirm { id, .. } => {
                let backup = project.confirm(session, id, now)?;
                Ok(json!({"saved":true,"backup":backup}))
            }
            Frame::Cancel { id, .. } => {
                project.cancel(session, id);
                Ok(json!({}))
            }
            _ => unreachable!(),
        }
    })();
    match result {
        Ok(body) => Json(body).into_response(),
        Err("text_confirmation_required") => {
            fail(StatusCode::FORBIDDEN, "text_confirmation_required")
        }
        Err(code) => fail(StatusCode::CONFLICT, code),
    }
}

#[cfg(target_os = "macos")]
async fn coding_turn(
    access: Access,
    chat: Uuid,
    project: Uuid,
    (engines, engine, model): (
        crate::desktop_setup::ollama_direct::engine::Engines,
        String,
        String,
    ),
    prompt: String,
    context: String,
    write: Option<CodingWrite>,
) -> Response {
    if !crate::local_models::manager::valid_model_id(&model)
        || prompt.trim().is_empty()
        || prompt.len() > 24 * 1024
        || context.len() > 12 * 1024
        || prompt.contains('\0')
        || context.contains('\0')
    {
        return fail(StatusCode::BAD_REQUEST, "opencode_invalid_request");
    }
    if *access.shutdown.borrow() {
        return fail(StatusCode::GONE, "opencode_unavailable");
    }
    if let Some(target) = write.as_ref().and_then(|write| write.target.as_deref()) {
        if super::text_proposal::TextProposal::relative_path(target).is_err() {
            return fail(StatusCode::BAD_REQUEST, "opencode_invalid_request");
        }
    }
    let Ok(inference) = access.inference.try_acquire_owned() else {
        return fail(StatusCode::CONFLICT, "operation_busy");
    };
    let directory = {
        let Ok(workspace) = access.workspace.try_lock() else {
            return fail(StatusCode::CONFLICT, "text_busy");
        };
        let Some(project) = workspace
            .chats
            .get(&chat)
            .filter(|candidate| candidate.matches(project))
        else {
            return fail(StatusCode::CONFLICT, "text_project_changed");
        };
        let Ok(directory) = project.terminal_directory() else {
            return fail(StatusCode::CONFLICT, "text_project_changed");
        };
        directory
    };
    let result = tokio::spawn(async move {
        let _inference = inference;
        let target = write.as_ref().and_then(|write| write.target.as_deref());
        engines
            .coding(&engine, &model, access.shutdown, |url, socket| {
                super::opencode_web::turn(
                    &directory,
                    &model,
                    &prompt,
                    &context,
                    write.is_some(),
                    target,
                    (url, socket),
                )
            })
            .await
    })
    .await;
    match result {
        Ok(Ok(mut reply)) => {
            let before = reply
                .as_object_mut()
                .and_then(|r| r.remove("before"))
                .unwrap_or_default();
            // Return a bounded preview only for confirmed writes in the same workspace.
            if let Some(paths) = reply["files"].as_array() {
                if let Ok(workspace) = access.workspace.try_lock() {
                    if let Some(selected) =
                        workspace.chats.get(&chat).filter(|p| p.matches(project))
                    {
                        let previews: Vec<_> = paths
                            .iter()
                            .take(8)
                            .filter_map(|path| {
                                let path = path.as_str()?;
                                let text = selected.read_workspace_file(path).ok()?;
                                let changes = before[path]
                                    .as_str()
                                    .and_then(|old| TextFlow::changes(path, old, &text).ok())
                                    .map(|mut diff| diff["changes"].take());
                                Some(json!({"path":path,"text":text,"changes":changes}))
                            })
                            .collect();
                        reply["previews"] = json!(previews);
                    }
                }
            }
            Json(reply).into_response()
        }
        Ok(Err(code)) => fail(StatusCode::CONFLICT, code),
        Err(_) => fail(StatusCode::INTERNAL_SERVER_ERROR, "opencode_turn_uncertain"),
    }
}

async fn pick(access: &Access) -> Result<PathBuf, &'static str> {
    #[cfg(test)]
    if let Some(path) = &access.fixture {
        return Ok(path.clone());
    }
    let _ = access;
    #[cfg(target_os = "macos")]
    {
        let path = tokio::time::timeout(
            std::time::Duration::from_secs(120),
            crate::launcher::script("return (POSIX path of (choose folder with prompt \"Seiya: elige el proyecto donde podrás crear archivos de texto.\")) & \"!\""),
        )
        .await
        .map_err(|_| "text_picker_timeout")?
        .map_err(|_| "text_picker_cancelled")?;
        // The script helper strips line endings. Frame the picker result so
        // a real newline in a folder name cannot be mistaken for that suffix.
        let path = PathBuf::from(path.strip_suffix('!').ok_or("text_project_invalid")?);
        if path.is_absolute() {
            return Ok(path);
        }
    }
    Err("text_project_invalid")
}

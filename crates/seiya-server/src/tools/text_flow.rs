//! Server-owned text previews and one-shot confirmation.
use super::{
    approval::{Approvals, Operation},
    text_project::{create_text, read_text},
    text_proposal::TextProposal,
};
use serde_json::json;
use std::{
    collections::BTreeMap,
    fs::{File, OpenOptions},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use uuid::Uuid;

#[cfg(target_os = "macos")]
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SavedWorkspace {
    pub(crate) id: String,
    pub(crate) path: PathBuf,
    pub(crate) device: u64,
    pub(crate) inode: u64,
}

const PREVIEW_TTL: Duration = Duration::from_secs(120);
const MAX_PREVIEWS: usize = 8;

struct Preview {
    operation: Operation,
    deadline: Instant,
    #[cfg(target_os = "macos")]
    expected: Option<super::text_project::Revision>,
}

#[cfg(target_os = "macos")]
struct Undo {
    path: String,
    before: super::text_project::Revision,
    after: super::text_project::Revision,
}

pub(super) struct TextFlow {
    project: File,
    path: PathBuf,
    project_id: Uuid,
    previews: BTreeMap<Uuid, Preview>,
    approvals: Approvals,
    #[cfg(target_os = "macos")]
    undo: Option<Undo>,
}

impl TextFlow {
    pub(super) fn for_project(path: &Path) -> std::io::Result<Self> {
        let path = path.canonicalize()?;
        if path.parent().is_none()
            || path
                .to_str()
                .is_none_or(|p| p.chars().any(char::is_control))
        {
            return Err(std::io::ErrorKind::InvalidInput.into());
        }
        let project = open_project(&path)?;
        Ok(Self {
            project,
            path,
            project_id: Uuid::new_v4(),
            previews: BTreeMap::new(),
            approvals: Approvals::default(),
            #[cfg(target_os = "macos")]
            undo: None,
        })
    }

    pub(super) fn selection(&self) -> serde_json::Value {
        json!({"id":self.project_id.to_string(),"path":self.path})
    }

    pub(super) fn matches(&self, project: Uuid) -> bool {
        self.project_id == project
    }

    #[cfg(target_os = "macos")]
    pub(super) fn saved_workspace(&self) -> Result<SavedWorkspace, &'static str> {
        self.verify_project()?;
        let metadata = self
            .project
            .metadata()
            .map_err(|_| "text_project_changed")?;
        Ok(SavedWorkspace {
            id: self.project_id.to_string(),
            path: self.path.clone(),
            device: metadata.dev(),
            inode: metadata.ino(),
        })
    }

    #[cfg(target_os = "macos")]
    pub(super) fn restore_workspace(saved: SavedWorkspace) -> Option<Self> {
        let id = Uuid::parse_str(&saved.id)
            .ok()
            .filter(|id| !id.is_nil() && id.to_string() == saved.id)?;
        let mut flow = Self::for_project(&saved.path).ok()?;
        let actual = flow.saved_workspace().ok()?;
        if actual.path != saved.path || actual.device != saved.device || actual.inode != saved.inode
        {
            return None;
        }
        flow.project_id = id;
        Some(flow)
    }

    #[cfg(target_os = "macos")]
    pub(super) fn restore_sqlite(saved: crate::sqlite_store::Saved) -> Option<Self> {
        Self::restore_workspace(SavedWorkspace {
            id: saved.id,
            path: saved.path,
            device: saved.device,
            inode: saved.inode,
        })
    }

    #[cfg(target_os = "macos")]
    pub(super) fn terminal_directory(&self) -> Result<PathBuf, &'static str> {
        self.verify_project()?;
        Ok(self.path.clone())
    }

    pub(super) fn compare(
        &self,
        path: &str,
        text: &str,
    ) -> Result<serde_json::Value, &'static str> {
        TextProposal::parse(path, text)?;
        let before = self.read_workspace_text(path)?;
        Self::changes(path, &before, text)
    }

    fn read_workspace_text(&self, path: &str) -> Result<String, &'static str> {
        let proposal = TextProposal::parse(path, "")?;
        if proposal.path.components().count() != 1 {
            return Err("unsupported_text_scope");
        }
        self.verify_project()?;
        read_text(&self.project, &proposal).map_err(|_| "text_comparison_unavailable")
    }

    pub(super) fn read_workspace_file(&self, path: &str) -> Result<String, &'static str> {
        let path = TextProposal::relative_path(path)?;
        self.verify_project()?;
        super::text_project::read_workspace_file(&self.project, path)
            .map_err(|_| "text_comparison_unavailable")
    }

    pub(super) fn changes(
        path: &str,
        before: &str,
        text: &str,
    ) -> Result<serde_json::Value, &'static str> {
        use super::rune_diff::{diff, Op};
        let (old, new): (Vec<_>, Vec<_>) = (
            before.split_inclusive('\n').collect(),
            text.split_inclusive('\n').collect(),
        );
        if old.len() + new.len() > 4096 {
            return Err("text_comparison_too_many_lines");
        }
        let changes: Vec<_> = diff(&old, &new)
            .into_iter()
            .map(|op| match op {
                Op::Equal {
                    old: index, len, ..
                } => json!({"kind":"context","text":old[index..index+len].concat()}),
                Op::Delete { old: index, len } => {
                    json!({"kind":"removed","text":old[index..index+len].concat()})
                }
                Op::Insert { new: index, len } => {
                    json!({"kind":"added","text":new[index..index+len].concat()})
                }
            })
            .collect();
        Ok(json!({"path":path,"changes":changes}))
    }

    #[cfg(target_os = "macos")]
    pub(super) fn stage_edit(
        &mut self,
        session: Uuid,
        path: &str,
        text: &str,
        now: Instant,
    ) -> Result<serde_json::Value, &'static str> {
        let proposal = TextProposal::parse(path, text)?;
        if proposal.path.components().count() != 1 {
            return Err("unsupported_text_scope");
        }
        self.verify_project()?;
        let before = super::text_project::revision(&self.project, &proposal)
            .map_err(|_| "text_comparison_unavailable")?;
        TextProposal::parse(path, &before.text)?;
        self.stage_replacement(session, path, text, before, false, now)
    }

    #[cfg(target_os = "macos")]
    pub(super) fn stage_undo(
        &mut self,
        session: Uuid,
        now: Instant,
    ) -> Result<serde_json::Value, &'static str> {
        let undo = self.undo.as_ref().ok_or("text_undo_unavailable")?;
        let (path, text, after) = (
            undo.path.clone(),
            undo.before.text.clone(),
            undo.after.clone(),
        );
        let proposal = TextProposal::parse(&path, &text)?;
        self.verify_project()?;
        if super::text_project::revision(&self.project, &proposal)
            .as_ref()
            .ok()
            != Some(&after)
        {
            return Err("text_edit_conflict");
        }
        self.stage_replacement(session, &path, &text, after, true, now)
    }

    #[cfg(target_os = "macos")]
    fn stage_replacement(
        &mut self,
        session: Uuid,
        path: &str,
        text: &str,
        before: super::text_project::Revision,
        undoing: bool,
        now: Instant,
    ) -> Result<serde_json::Value, &'static str> {
        if before.text == text {
            return Err("text_no_changes");
        }
        let changes = Self::changes(path, &before.text, text)?;
        let (id, operation) = self.stage(session, path, text, now)?;
        let preview = self
            .previews
            .get_mut(&id)
            .ok_or("text_preview_unavailable")?;
        preview.operation.tool = if undoing { "text_undo" } else { "text_edit" };
        preview.expected = Some(before);
        Ok(
            json!({"id":id.to_string(),"preview":operation.arguments,"comparison":changes,"editing":true,"undoing":undoing}),
        )
    }

    pub(super) fn stage(
        &mut self,
        session: Uuid,
        path: &str,
        text: &str,
        now: Instant,
    ) -> Result<(Uuid, Operation), &'static str> {
        let proposal = TextProposal::parse(path, text)?;
        // First increment: a file immediately below the opened project.
        // No nested directory may move while this operation traverses it.
        if proposal.path.components().count() != 1 {
            return Err("unsupported_text_scope");
        }
        self.stage_create(session, path, text, "text_create", now)
    }

    fn stage_create(
        &mut self,
        session: Uuid,
        path: &str,
        text: &str,
        tool: &'static str,
        now: Instant,
    ) -> Result<(Uuid, Operation), &'static str> {
        if session.is_nil() {
            return Err("unsupported_text_scope");
        }
        self.previews.retain(|_, preview| now < preview.deadline);
        if self.previews.len() >= MAX_PREVIEWS {
            return Err("too_many_text_previews");
        }
        let id = Uuid::new_v4();
        let operation = Operation {
            session,
            project: self.project_id,
            tool,
            arguments: json!({"path":path,"text":text}),
        };
        let deadline = now
            .checked_add(PREVIEW_TTL)
            .ok_or("text_preview_deadline")?;
        if self.previews.contains_key(&id) {
            return Err("text_preview_conflict");
        }
        self.previews.insert(
            id,
            Preview {
                operation: operation.clone(),
                deadline,
                #[cfg(target_os = "macos")]
                expected: None,
            },
        );
        Ok((id, operation))
    }

    #[cfg(target_os = "macos")]
    pub(super) fn stage_shell(
        &mut self,
        session: Uuid,
        path: &str,
        text: &str,
        now: Instant,
    ) -> Result<(Uuid, Operation), &'static str> {
        TextProposal::parse_shell(path, text)?;
        self.stage_create(session, path, text, "text_create_shell", now)
    }

    // The authenticated handler must supply the session and explicit
    // confirmation. It supplies no replacement path, text or project.
    pub(super) fn confirm(
        &mut self,
        session: Uuid,
        id: Uuid,
        now: Instant,
    ) -> Result<Option<String>, &'static str> {
        self.previews.retain(|_, preview| now < preview.deadline);
        if self
            .previews
            .get(&id)
            .is_none_or(|p| p.operation.session != session)
        {
            return Err("text_preview_unavailable");
        }
        let preview = self
            .previews
            .remove(&id)
            .ok_or("text_preview_unavailable")?;
        let proposed = preview.operation;
        self.verify_project()?;
        let approval = self
            .approvals
            .approve(proposed.clone(), now)
            .map_err(|_| "text_approval_rejected")?;
        self.approvals
            .consume(approval, &proposed, now)
            .map_err(|_| "text_approval_rejected")?;
        let path = proposed.arguments["path"]
            .as_str()
            .ok_or("text_preview_invalid")?;
        let content = proposed.arguments["text"]
            .as_str()
            .ok_or("text_preview_invalid")?;
        let text = if proposed.tool == "text_create_shell" {
            TextProposal::parse_shell(path, content)?
        } else {
            TextProposal::parse(path, content)?
        };
        #[cfg(target_os = "macos")]
        if let Some(before) = preview.expected {
            let (after, backup) = super::text_project::replace_text(&self.project, &text, &before)?;
            self.undo = (proposed.tool != "text_undo").then(|| Undo {
                path: text.path.to_string_lossy().into_owned(),
                before,
                after,
            });
            return Ok(Some(backup));
        }
        #[cfg(target_os = "macos")]
        let create = if proposed.tool == "text_create_shell" {
            super::text_project::create_text_via_shell
        } else {
            create_text
        };
        #[cfg(not(target_os = "macos"))]
        let create = create_text;
        create(&self.project, &text).map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => "text_destination_changed",
            _ => "text_save_not_confirmed_do_not_retry",
        })?;
        Ok(None)
    }

    pub(super) fn cancel(&mut self, session: Uuid, id: Uuid) {
        if self
            .previews
            .get(&id)
            .is_some_and(|p| p.operation.session == session)
        {
            self.previews.remove(&id);
        }
    }

    fn verify_project(&self) -> Result<(), &'static str> {
        // Compare the displayed directory with the held descriptor used for I/O.
        let original = self
            .project
            .metadata()
            .map_err(|_| "text_project_changed")?;
        let current = open_project(&self.path)
            .and_then(|f| f.metadata())
            .map_err(|_| "text_project_changed")?;
        if (original.dev(), original.ino()) != (current.dev(), current.ino()) {
            return Err("text_project_changed");
        }
        Ok(())
    }
}

fn open_project(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(path)
}

#[test]
fn workspace_read_accepts_nested_source_but_follows_no_links() {
    let root = crate::job_store::tests::directory();
    let outside = crate::job_store::tests::directory();
    std::fs::create_dir(root.join("src")).unwrap();
    std::fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
    std::fs::write(outside.join("hidden.rs"), "outside").unwrap();
    std::os::unix::fs::symlink(&outside, root.join("linked")).unwrap();
    std::os::unix::fs::symlink(outside.join("hidden.rs"), root.join("src/linked.rs")).unwrap();
    let flow = TextFlow::for_project(&root).unwrap();
    assert_eq!(
        flow.read_workspace_file("src/main.rs").unwrap(),
        "fn main() {}\n"
    );
    for path in ["../hidden.rs", "src/linked.rs", "linked/hidden.rs"] {
        assert!(flow.read_workspace_file(path).is_err(), "{path}");
    }
    std::fs::remove_dir_all(root).unwrap();
    std::fs::remove_dir_all(outside).unwrap();
}

#[test]
fn staged_preview_is_inert_and_confirmation_cannot_overwrite_or_replay() {
    let root = crate::job_store::tests::directory();
    let mut flow = TextFlow::for_project(&root).unwrap();
    let now = Instant::now();
    let owner = Uuid::new_v4();
    let stranger = Uuid::new_v4();
    let (id, preview) = flow.stage(owner, "notes.md", "Preview.\n", now).unwrap();
    assert_eq!(preview.arguments["text"], "Preview.\n");
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 0);
    flow.cancel(stranger, id);
    assert_eq!(
        flow.confirm(stranger, id, now),
        Err("text_preview_unavailable")
    );
    flow.confirm(owner, id, now).unwrap();
    assert_eq!(
        flow.confirm(owner, id, now),
        Err("text_preview_unavailable")
    );
    assert_eq!(
        std::fs::read_to_string(root.join("notes.md")).unwrap(),
        "Preview.\n"
    );

    let (id, _) = flow
        .stage(owner, "conflict.txt", "Should not overwrite", now)
        .unwrap();
    std::fs::write(root.join("conflict.txt"), "Other writer").unwrap();
    assert_eq!(
        flow.confirm(owner, id, now),
        Err("text_destination_changed")
    );
    assert_eq!(
        std::fs::read_to_string(root.join("conflict.txt")).unwrap(),
        "Other writer"
    );
    let (id, _) = flow.stage(owner, "cancel.md", "", now).unwrap();
    flow.cancel(owner, id);
    assert_eq!(
        flow.confirm(owner, id, now),
        Err("text_preview_unavailable")
    );
    let (id, _) = flow.stage(owner, "expire.md", "", now).unwrap();
    assert_eq!(
        flow.confirm(owner, id, now + PREVIEW_TTL),
        Err("text_preview_unavailable")
    );
    assert!(flow.stage(owner, "nested/notes.md", "", now).is_err());
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 2);
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
async fn authenticated_preview_route_rejects_rewrites_foreign_origin_and_replay() {
    use axum::{
        body::Body,
        http::{header, Request, StatusCode},
    };
    use http_body_util::BodyExt;
    use serde_json::Value;
    use tower::ServiceExt;

    let root = crate::job_store::tests::directory();
    let local = "http://127.0.0.1:8015";
    let router = super::text_web::fixture_router(local.into(), root.clone());
    let (app, link, home) =
        crate::pair_trial::access::desktop_shell("127.0.0.1:8015".parse().unwrap(), router);
    let req = Request::get(reqwest::Url::parse(&link).unwrap().path())
        .header(header::HOST, "127.0.0.1:8015")
        .body(Body::empty())
        .unwrap();
    let bootstrap = app.clone().oneshot(req).await.unwrap();
    assert_eq!(bootstrap.status(), StatusCode::SEE_OTHER);
    let cookie = bootstrap.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap();
    let endpoint = format!(
        "{}api/tools/text",
        reqwest::Url::parse(&home).unwrap().path()
    );
    let send = |cookie: &str, origin: &str, frame: Value| {
        let req = Request::post(&endpoint)
            .header(header::HOST, "127.0.0.1:8015")
            .header(header::ORIGIN, origin)
            .header(header::COOKIE, cookie)
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(frame.to_string()))
            .unwrap();
        app.clone().oneshot(req)
    };
    let select = json!({"operation":"select"});
    let no_cookie = send("", local, select.clone()).await.unwrap();
    assert_eq!(no_cookie.status(), StatusCode::UNAUTHORIZED);
    let no_origin = Request::post(&endpoint)
        .header(header::HOST, "127.0.0.1:8015")
        .header(header::COOKIE, cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(select.to_string()))
        .unwrap();
    assert_eq!(
        app.clone().oneshot(no_origin).await.unwrap().status(),
        StatusCode::FORBIDDEN,
    );
    let forged_selection = send(cookie, local, json!({"operation":"select","path":"/"}))
        .await
        .unwrap();
    assert_eq!(forged_selection.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let selection = send(cookie, local, select.clone()).await.unwrap();
    assert_eq!(selection.status(), StatusCode::OK);
    let selection: Value =
        serde_json::from_slice(&selection.into_body().collect().await.unwrap().to_bytes()).unwrap();
    let project = &selection["project"]["id"];
    let preview = json!({"operation":"preview","project":project,"path":"notas.md","text":"Texto aprobado.\n"});
    let staged = send(cookie, local, preview).await.unwrap();
    assert_eq!(staged.status(), StatusCode::OK);
    let data: Value =
        serde_json::from_slice(&staged.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(data["preview"]["text"], "Texto aprobado.\n");
    let id = &data["id"];
    let confirm = json!({"operation":"confirm","project":project,"id":id,"confirmed":true});
    let foreign = send(cookie, "https://example.invalid", confirm.clone())
        .await
        .unwrap();
    assert!(matches!(
        foreign.status(),
        StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED
    ));
    let rewrite = send(
        cookie,
        local,
        json!({"operation":"confirm","project":project,"id":id,"confirmed":true,"text":"Changed"}),
    )
    .await
    .unwrap();
    assert_eq!(rewrite.status(), StatusCode::UNPROCESSABLE_ENTITY);
    let denied = send(
        cookie,
        local,
        json!({"operation":"confirm","project":project,"id":id,"confirmed":false}),
    )
    .await
    .unwrap();
    assert_eq!(denied.status(), StatusCode::FORBIDDEN);
    assert!(!root.join("notas.md").exists());
    assert_eq!(
        send(cookie, local, confirm.clone()).await.unwrap().status(),
        StatusCode::OK
    );
    assert_eq!(
        send(cookie, local, confirm).await.unwrap().status(),
        StatusCode::CONFLICT
    );
    assert_eq!(
        std::fs::read_to_string(root.join("notas.md")).unwrap(),
        "Texto aprobado.\n"
    );
    std::os::unix::fs::symlink(root.join("notas.md"), root.join("alias.md")).unwrap();
    let unsafe_comparison = send(
        cookie,
        local,
        json!({
            "operation":"compare","project":project,"path":"alias.md","text":"otro texto"
        }),
    )
    .await
    .unwrap();
    assert_eq!(unsafe_comparison.status(), StatusCode::CONFLICT);
    assert_eq!(
        std::fs::read_to_string(root.join("notas.md")).unwrap(),
        "Texto aprobado.\n"
    );
    let staged = send(
        cookie,
        local,
        json!({"operation":"preview","project":project,"path":"late.md","text":"should not save"}),
    )
    .await
    .unwrap();
    let staged: Value =
        serde_json::from_slice(&staged.into_body().collect().await.unwrap().to_bytes()).unwrap();
    assert_eq!(
        send(cookie, local, select).await.unwrap().status(),
        StatusCode::OK
    );
    let stale = json!({"operation":"confirm","project":project,"id":staged["id"],"confirmed":true});
    assert_eq!(
        send(cookie, local, stale).await.unwrap().status(),
        StatusCode::CONFLICT
    );
    assert!(!root.join("late.md").exists());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn confirms_neither_the_old_nor_the_replacement_project_after_a_rename() {
    let root = crate::job_store::tests::directory();
    let selected = root.join("selected");
    let moved = root.join("moved");
    std::fs::create_dir(&selected).unwrap();
    let mut flow = TextFlow::for_project(&selected).unwrap();
    let session = Uuid::new_v4();
    let now = Instant::now();
    let (id, _) = flow.stage(session, "note.md", "draft", now).unwrap();
    std::fs::rename(&selected, &moved).unwrap();
    std::fs::create_dir(&selected).unwrap();
    assert_eq!(flow.confirm(session, id, now), Err("text_project_changed"));
    assert!(!selected.join("note.md").exists());
    assert!(!moved.join("note.md").exists());
    std::fs::remove_dir_all(root).unwrap();
}

#[tokio::test]
#[ignore = "requires Node and Playwright; native folder picker is substituted"]
async fn playwright_text_creation() {
    use std::{process::Stdio, time::Duration};
    use tokio::{io::AsyncWriteExt, net::TcpListener, process::Command};

    let root = crate::job_store::tests::directory();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let router = super::text_web::fixture_router(format!("http://{address}"), root.clone());
    let router = router.route(
        "/",
        axum::routing::get(|| async { axum::response::Html("<title>Seiya</title>") }),
    );
    let (app, bootstrap, home) = crate::pair_trial::access::desktop_shell(address, router);
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut node = Command::new("node")
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../tests/ui_text_tools.cjs"
        ))
        .stdin(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let input = json!({"bootstrap":bootstrap,"pageUrl":format!("{home}tools/text")});
    node.stdin
        .take()
        .unwrap()
        .write_all(input.to_string().as_bytes())
        .await
        .unwrap();
    let status = tokio::time::timeout(Duration::from_secs(60), node.wait()).await;
    server.abort();
    let text = std::fs::read_to_string(root.join("notas.md"));
    let entries = std::fs::read_dir(&root).unwrap().count();
    std::fs::remove_dir_all(&root).unwrap();
    assert!(status.unwrap().unwrap().success());
    assert_eq!(entries, if cfg!(target_os = "macos") { 3 } else { 1 });
    assert_eq!(
        text.unwrap(),
        "<em>Se muestra literalmente</em>\nLínea dos: $(printf NO)."
    );
}

#[cfg(target_os = "macos")]
#[test]
fn applying_and_undoing_edits_preserves_a_new_external_revision() {
    let root = crate::job_store::tests::directory();
    let path = root.join("notes.md");
    std::fs::write(&path, "original").unwrap();
    let mut flow = TextFlow::for_project(&root).unwrap();
    let now = Instant::now();
    let session = Uuid::new_v4();
    let id =
        |response: serde_json::Value| Uuid::parse_str(response["id"].as_str().unwrap()).unwrap();

    let pending = id(flow
        .stage_edit(session, "notes.md", "first proposal", now)
        .unwrap());
    std::fs::write(&path, "external change").unwrap();
    assert_eq!(
        flow.confirm(session, pending, now),
        Err("text_edit_conflict")
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "external change");
    assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);

    let next = id(flow
        .stage_edit(session, "notes.md", "approved", now)
        .unwrap());
    let backup = flow.confirm(session, next, now).unwrap().unwrap();
    assert_eq!(
        std::fs::read_to_string(root.join(backup)).unwrap(),
        "external change"
    );
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "approved");
    let undo = id(flow.stage_undo(session, now).unwrap());
    std::fs::write(&path, "new external change").unwrap();
    assert_eq!(flow.confirm(session, undo, now), Err("text_edit_conflict"));
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "new external change"
    );
    assert_eq!(flow.stage_undo(session, now), Err("text_edit_conflict"));
    std::fs::remove_dir_all(root).unwrap();
}

use super::*;
use crate::sqlite_store::Store;
use axum::extract::{DefaultBodyLimit, Path};
use std::sync::Mutex;

#[derive(Clone)]
pub(super) struct History(Arc<Mutex<Option<Store>>>);

pub(super) fn routes(router: Router<Arc<Setup>>) -> Router<Arc<Setup>> {
    #[cfg(test)]
    let store = Some(Store::memory());
    #[cfg(not(test))]
    let store = None;
    router
        .route(
            "/api/history/{surface}",
            get(read)
                .put(write)
                .layer(DefaultBodyLimit::max(8 * 1024 * 1024)),
        )
        .route("/api/receipt/{chat}/{request}", get(receipt))
        .layer(Extension(History(Arc::new(Mutex::new(store)))))
}

impl History {
    pub(super) async fn run<T: Send + 'static>(
        &self,
        s: &Setup,
        f: impl FnOnce(&Store, u16) -> rusqlite::Result<T> + Send + 'static,
    ) -> Result<T, ()> {
        let port = s
            .home
            .get()
            .and_then(|h| reqwest::Url::parse(h).ok())
            .and_then(|u| u.port())
            .ok_or(())?;
        let db = self.0.clone();
        tokio::task::spawn_blocking(move || {
            let mut slot = db.lock().map_err(|_| ())?;
            if slot.is_none() {
                let root = crate::local_models::storage::default_root().map_err(|_| ())?;
                *slot = Some(Store::open_at(&root, port).map_err(|_| ())?);
            }
            f(slot.as_ref().unwrap(), port).map_err(|_| ())
        })
        .await
        .map_err(|_| ())?
    }

    pub(super) async fn record(
        &self,
        s: &Setup,
        ids: Receipt,
        state: Option<&'static str>,
    ) -> Result<Option<String>, ()> {
        self.run(s, move |db, port| {
            db.receipt(port, &ids.chat, &ids.request, state)
        })
        .await
    }
}

#[derive(Deserialize, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(super) struct Receipt {
    pub(super) chat: String,
    request: String,
}
impl Receipt {
    pub(super) fn valid(&self) -> bool {
        [&self.chat, &self.request]
            .iter()
            .all(|v| uuid::Uuid::parse_str(v).is_ok_and(|id| !id.is_nil() && id.to_string() == **v))
    }
}
async fn receipt(
    State(s): State<Arc<Setup>>,
    Extension(db): Extension<History>,
    Path(ids): Path<Receipt>,
) -> Response {
    if !ids.valid() {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match db.record(&s, ids, None).await {
        Ok(state) => (
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({"state":state})),
        )
            .into_response(),
        Err(_) => failure("history_unavailable"),
    }
}
async fn read(
    State(s): State<Arc<Setup>>,
    Extension(db): Extension<History>,
    Path(surface): Path<String>,
) -> Response {
    if !matches!(surface.as_str(), "solo" | "main") {
        return StatusCode::NOT_FOUND.into_response();
    }
    match db.run(&s, move |db, p| db.history(p, &surface)).await {
        Ok((revision, snapshot)) => (
            [(header::CACHE_CONTROL, "no-store")],
            Json(json!({"revision":revision,"snapshot":snapshot})),
        )
            .into_response(),
        Err(_) => failure("history_unavailable"),
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Update {
    revision: i64,
    snapshot: String,
}
async fn write(
    State(s): State<Arc<Setup>>,
    Extension(db): Extension<History>,
    Path(surface): Path<String>,
    headers: HeaderMap,
    Json(input): Json<Update>,
) -> Response {
    if !same_origin(&s, &headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    let revision = input.revision;
    if !matches!(surface.as_str(), "solo" | "main")
        || !(0..i64::MAX).contains(&revision)
        || !serde_json::from_str::<Value>(&input.snapshot)
            .is_ok_and(|v| v["version"] == 1 && v["chats"].is_array())
    {
        return StatusCode::BAD_REQUEST.into_response();
    }
    match db
        .run(&s, move |db, p| {
            db.save_history(p, &surface, revision, &input.snapshot)
        })
        .await
    {
        Ok(true) => Json(json!({"revision":revision+1})).into_response(),
        Ok(false) => failure("history_conflict"),
        Err(_) => failure("history_unavailable"),
    }
}

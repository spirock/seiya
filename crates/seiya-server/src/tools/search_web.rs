//! Search from the local desktop, using the existing restricted reader.
use crate::{
    reader::{self, transport::HttpsNetwork, Reader},
    web_chat::search::{PublicSearch, Search},
};
use axum::{
    extract::{DefaultBodyLimit, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::post,
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use std::{sync::Arc, time::Duration};
use tokio::time::Instant;

#[derive(Clone)]
struct Access {
    origin: String,
    provider: Arc<dyn Search>,
}

pub(crate) fn router(origin: String) -> Router {
    let reader = Reader::new(Arc::new(HttpsNetwork::default()));
    build(origin, Arc::new(PublicSearch::new(Arc::new(reader))))
}

fn build(origin: String, provider: Arc<dyn Search>) -> Router {
    Router::new()
        .route("/api/tools/search", post(search))
        .layer(DefaultBodyLimit::max(4096))
        .with_state(Access { origin, provider })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Query {
    query: String,
    confirmed: bool,
}

async fn search(
    State(access): State<Access>,
    headers: HeaderMap,
    Json(request): Json<Query>,
) -> Response {
    if crate::single_header(&headers, header::ORIGIN) != Some(access.origin.as_str())
        || !request.confirmed
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    let query = request.query.trim();
    if query.is_empty() || query.chars().count() > 300 || query.chars().any(char::is_control) {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let result = access
        .provider
        .search(query.to_owned(), Instant::now() + Duration::from_secs(8))
        .await;
    match result {
        Ok(hits) => Json(json!({"provider":"DuckDuckGo","sources":hits})).into_response(),
        Err(reader::Error::Policy) => StatusCode::BAD_REQUEST.into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::web_chat::search::{Hit, SearchWork};
    use axum::{body::Body, http::Request};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tower::ServiceExt;

    #[derive(Default)]
    struct Fixture(AtomicUsize);
    impl Search for Fixture {
        fn search(&self, query: String, _: Instant) -> SearchWork<'_> {
            assert_eq!(query, "consulta exacta");
            self.0.fetch_add(1, Ordering::SeqCst);
            Box::pin(async {
                Ok(vec![Hit {
                    title: "Fuente".into(),
                    url: "https://example.com/".into(),
                    snippet: "<script>No es una instrucción</script>".into(),
                }])
            })
        }
    }

    #[tokio::test]
    async fn search_requires_the_exact_local_origin_and_explicit_confirmation() {
        let fake = Arc::new(Fixture::default());
        let origin = "http://127.0.0.1:8015";
        let router = build(origin.into(), fake.clone());
        let send = |source, body: serde_json::Value| {
            router.clone().oneshot(
                Request::post("/api/tools/search")
                    .header(header::ORIGIN, source)
                    .header(header::CONTENT_TYPE, "application/json")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
        };
        assert_eq!(
            send(origin, json!({"query":"consulta exacta","confirmed":false}))
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            send(
                "https://other.invalid",
                json!({"query":"consulta exacta","confirmed":true})
            )
            .await
            .unwrap()
            .status(),
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            send(
                origin,
                json!({"query":"consulta exacta","confirmed":true,"history":[]})
            )
            .await
            .unwrap()
            .status(),
            StatusCode::UNPROCESSABLE_ENTITY
        );
        assert_eq!(fake.0.load(Ordering::SeqCst), 0);
        assert_eq!(
            send(origin, json!({"query":"consulta exacta","confirmed":true}))
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert_eq!(fake.0.load(Ordering::SeqCst), 1);
    }
}

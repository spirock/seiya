use super::*;
use crate::desktop_setup::Unsupported;
use axum::http::Request;
use http_body_util::BodyExt;
use tokio::{
    net::TcpListener,
    sync::{watch, Notify},
};
use tower::ServiceExt;

const MODEL: &str = "gemma4:26b";

#[test]
fn worker_yields_only_for_resource_constraints() {
    let large = Some(32u64 << 30);
    let small = Some(16u64 << 30);
    assert_eq!(priority(large, Some(1), true, false), Priority::Parallel);
    assert_eq!(priority(large, Some(1), false, false), Priority::Parallel);
    assert_eq!(priority(large, Some(1), false, true), Priority::Wait);
    assert_eq!(priority(large, None, false, false), Priority::Wait);
    assert_eq!(priority(small, Some(1), true, false), Priority::Yield);
    assert_eq!(priority(small, Some(1), false, false), Priority::Wait);
    for level in [2, 4] {
        assert_eq!(priority(large, Some(level), false, false), Priority::Yield);
    }
}

#[test]
fn fragmented_tool_is_only_decoded_at_finish() {
    let mut d = Decoder {
        file_tool: true,
        ..Default::default()
    };
    let line = |delta: Value, finish: Value| {
        format!(
            "data: {}",
            json!({"model":MODEL,"object":"chat.completion.chunk","choices":[{"delta":delta,"finish_reason":finish}]})
        )
    };
    for (name, args) in [
        ("create_", r#"{"filename":"a.txt","#),
        ("text_file", r#""content":"hola"}"#),
    ] {
        let part = line(
            json!({"tool_calls":[{"index":0,"function":{"name":name,"arguments":args}}]}),
            Value::Null,
        );
        llama_frame(part.as_bytes(), MODEL, &mut d).unwrap();
        assert!(d.proposal.is_none());
    }
    llama_frame(
        line(json!({}), json!("tool_calls")).as_bytes(),
        MODEL,
        &mut d,
    )
    .unwrap();
    assert_eq!(d.proposal.unwrap()["content"], "hola");
    for reason in ["length", "tool_calls", "content_filter"] {
        assert!(llama_frame(
            line(json!({}), json!(reason)).as_bytes(),
            MODEL,
            &mut Decoder::default()
        )
        .is_err());
    }
}

#[tokio::test]
async fn experimental_llama_start_is_not_exposed_without_owned_lifecycle() {
    let (shutdown, _) = watch::channel(false);
    let state = Setup::new(Arc::new(Unsupported), shutdown);
    let response = workspace_router()
        .with_state(state)
        .oneshot(
            Request::post("/api/ollama/llamacpp/start")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"model":"example.gguf"}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[test]
fn list_filters_remote_aliases_and_ambiguous_duplicates() {
    let data = json!({"models":[
        {"name":MODEL,"model":MODEL,"size":12345},
        {"name":"gemma4:12b","size":1200},
        {"name":"gemma4:cloud","size":80},
        {"name":"remote:latest","size":80,"remote_model":"private"},
        {"name":"other:latest","size":80,"remote_host":"https://example.invalid"},
        {"name":"dupe:latest","size":1},
        {"name":"dupe:latest","size":1,"remote_host":"https://example.invalid"},
        {"name":"invalid:latest","model":"different:latest","size":2},
        {"name":"absent:latest","size":0}
    ]});
    assert_eq!(
        local_tags(data.to_string().as_bytes()),
        Ok(vec!["gemma4:12b".into(), MODEL.into()])
    );
    assert!(local_tags(b"{\"foo\":1}").is_err());
}

fn frame(text: &str, done: bool) -> Bytes {
    model_frame(MODEL, text, done)
}

fn model_frame(model: &str, text: &str, done: bool) -> Bytes {
    let mut value = json!({"model":model,"done":done,"message":{"role":"assistant","content":text,"thinking":"Never shown"}});
    if done {
        value["done_reason"] = json!("stop");
    }
    Bytes::from(format!("{value}\n"))
}

#[test]
fn decoder_drops_reasoning_and_requires_exact_model_and_terminal_frame() {
    let mut decoder = Decoder::default();
    assert_eq!(
        decoder
            .frame(&frame("First", false), MODEL)
            .unwrap()
            .as_deref(),
        Some("First")
    );
    assert!(!decoder.done);
    assert!(decoder.frame(&frame("", true), "wrong:latest").is_err());
    assert!(decoder.frame(&frame("", true), MODEL).unwrap().is_none());
    assert!(decoder.done);
    assert!(decoder
        .frame(&frame("Not another turn", false), MODEL)
        .is_err());
}

#[test]
fn llama_sse_accepts_role_only_and_requires_done_marker() {
    let mut decoder = Decoder::default();
    let role = json!({"object":"chat.completion.chunk","model":MODEL,
        "choices":[{"delta":{"role":"assistant","content":null},"finish_reason":null}]});
    assert!(
        llama_frame(format!("data: {role}\r\n").as_bytes(), MODEL, &mut decoder)
            .unwrap()
            .is_none()
    );
    assert!(llama_frame(b"\r\n", MODEL, &mut decoder).unwrap().is_none());
    let text = json!({"object":"chat.completion.chunk","model":MODEL,
        "choices":[{"delta":{"content":"Hola"},"finish_reason":null}]});
    assert_eq!(
        llama_frame(format!("data: {text}\n").as_bytes(), MODEL, &mut decoder)
            .unwrap()
            .as_deref(),
        Some("Hola")
    );
    let finish = json!({"object":"chat.completion.chunk","model":MODEL,
        "choices":[{"delta":{},"finish_reason":"stop"}]});
    llama_frame(format!("data: {finish}\n").as_bytes(), MODEL, &mut decoder).unwrap();
    assert!(decoder.done);
    assert!(!decoder.sse_terminated);
    llama_frame(b"data: [DONE]\n", MODEL, &mut decoder).unwrap();
    assert!(decoder.sse_terminated);
    assert!(llama_frame(b"data: [DONE]\n", MODEL, &mut decoder).is_err());
}

#[tokio::test]
async fn llama_openai_routes_use_one_v1_prefix_with_synthetic_stream() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = format!("http://{}/v1", listener.local_addr().unwrap());
    let app = Router::new()
        .route(
            "/v1/models",
            get(|| async { Json(json!({"data":[{"id":MODEL}]})) }),
        )
        .route(
            "/v1/chat/completions",
            post(|Json(input): Json<Value>| async move {
                assert_eq!(input["model"], MODEL);
                assert_eq!(input["stream"], true);
                assert!(input.get("think").is_none());
                assert!(input.get("reasoning_effort").is_none());
                let processing = json!({"object":"chat.completion.chunk","model":MODEL,
                    "choices":[{"delta":{"reasoning":"synthetic"},"finish_reason":null}]});
                let part = json!({"object":"chat.completion.chunk","model":MODEL,
                    "choices":[{"delta":{"content":"Hola"},"finish_reason":null}]});
                let end = json!({"object":"chat.completion.chunk","model":MODEL,
                    "choices":[{"delta":{},"finish_reason":"stop"}]});
                (
                    [(header::CONTENT_TYPE, "text/event-stream")],
                    format!("data: {processing}\n\ndata: {processing}\n\ndata: {part}\n\ndata: {end}\n\ndata: [DONE]\n\n"),
                )
            }),
        );
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let client = client().unwrap();
    assert_eq!(tags(&client, &endpoint).await.unwrap(), vec![MODEL]);
    let (sender, mut receiver) = mpsc::channel(8);
    let mut output = Output(Some(sender));
    generate(
        &client,
        &endpoint,
        Turn {
            worker_chat: None,
            engine: None,
            receipt: None,
            model: MODEL.into(),
            messages: vec![Message {
                role: "user".into(),
                content: "Hola".into(),
            }],
            file_tool: false,
            assistant_tools: false,
            workflow: None,
        },
        &mut output,
    )
    .await
    .unwrap();
    drop(output);
    let events: Vec<Value> = std::iter::from_fn(|| receiver.try_recv().ok())
        .map(|bytes| serde_json::from_slice(&bytes).unwrap())
        .collect();
    assert_eq!(
        events,
        vec![
            json!({"stage":"connected"}),
            json!({"stage":"processing"}),
            json!({"text":"Hola"})
        ]
    );
    server.abort();
}

struct Fixture {
    endpoint: &'static str,
    release: Arc<Notify>,
    calls: Arc<std::sync::atomic::AtomicUsize>,
    server: tokio::task::JoinHandle<()>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.server.abort();
    }
}

async fn fixture() -> Fixture {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let endpoint = Box::leak(format!("http://{}", listener.local_addr().unwrap()).into_boxed_str());
    let release = Arc::new(Notify::new());
    let calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let gate = release.clone();
    let turn_gate = release.clone();
    let count = calls.clone();
    let app = Router::new()
        .route("/api/show", post(|Json(input): Json<Value>| async move {
            assert!(matches!(input["model"].as_str(), Some(MODEL | "gemma4:12b")));
            Json(json!({"capabilities":["completion","tools"]}))
        }))
        .route(
            "/api/tags",
            get(|| async { Json(json!({"models":[{"name":MODEL,"size":12345},{"name":"gemma4:12b","size":12345}]})) }),
        )
        .route(
            "/release",
            post(move || async move {
                gate.notify_one();
                StatusCode::NO_CONTENT
            }),
        )
        .route(
            "/api/chat",
            post(move |Json(input): Json<Value>| {
                let gate = turn_gate.clone();
                let count = count.clone();
                async move {
                    let model = input["model"].as_str().unwrap().to_owned();
                    assert!(matches!(model.as_str(), MODEL | "gemma4:12b"));
                    assert_eq!(input["stream"], true);
                    assert_eq!(input["think"], false);
                    count.fetch_add(1, Ordering::Relaxed);
                    let system = input["messages"][0]["content"].as_str().unwrap();
                    if system.starts_with("Plan the user's") || system.starts_with("Work only") || system.starts_with("Review the result") {
                        assert!(input.get("tools").is_none());
                        let context: Value = serde_json::from_str(input["messages"][1]["content"].as_str().unwrap()).unwrap();
                        let content = if system.starts_with("Plan the user's") {
                            assert_eq!(input["format"], "json");
                            json!({"tasks":["Preparar esquema","Revisar notas"]}).to_string()
                        } else if system.starts_with("Work only") {
                            if context["tarea"] == "Preparar esquema" { "Esquema preparado." }
                            else if context["archivo_autorizado"]["contenido"] == "fn main() {}\n" { "Código revisado." }
                            else { "Necesito leer src/main.rs." }.to_owned()
                        } else if context["resultado"] == "Necesito leer src/main.rs." {
                            assert_eq!(input["format"], "json");
                            json!({"decision":"read","filename":"src/main.rs","question":"Necesito revisar el código."}).to_string()
                        } else {
                            assert_eq!(input["format"], "json");
                            json!({"decision":"complete"}).to_string()
                        };
                        let frame = json!({"model":model,"done":true,"done_reason":"stop","message":{"role":"assistant","content":content}});
                        return ([(header::CONTENT_TYPE, "application/x-ndjson")], format!("{frame}\n")).into_response();
                    }
                    if input.get("tools").is_some() {
                        assert_eq!(input["tools"][0]["function"]["name"], "create_text_file");
                        assert_eq!(input["messages"][0]["role"], "system");
                    } else {
                        assert_eq!(input.as_object().unwrap().len(), 4);
                    }
                    let last = input["messages"].as_array().unwrap().last().unwrap();
                    if last["content"] == "puedes crear el init.sql para la bd en una carpeta dentro del workspace" {
                        assert!(input.get("tools").is_some());
                        let proposal = json!({"model":model,"done":false,"message":{
                            "role":"assistant","content":"","tool_calls":[{"function":{"name":"create_text_file","arguments":{"filename":"database/init.sql","content":"CREATE TABLE orders (id INTEGER PRIMARY KEY);\n"}}}]
                        }});
                        let done = json!({"model":model,"done":true,"done_reason":"stop","message":{"role":"assistant","content":""}});
                        return ([(header::CONTENT_TYPE, "application/x-ndjson")], format!("{proposal}\n{done}\n")).into_response();
                    }
                    if let Some(filename) = last["content"].as_str()
                        .and_then(|text| text.strip_prefix("Crea `"))
                        .and_then(|text| text.strip_suffix("` con el texto «hola mundo»."))
                    {
                        assert!(input.get("tools").is_some());
                        let frame = json!({"model":model,"done":false,"message":{
                            "role":"assistant","content":"","tool_calls":[{"function":{"name":"create_text_file","arguments":{"filename":filename,"content":"hola mundo"}}}]
                        }});
                        let done = json!({"model":model,"done":true,"done_reason":"stop","message":{"role":"assistant","content":""}});
                        return ([(header::CONTENT_TYPE, "application/x-ndjson")], format!("{frame}\n{done}\n")).into_response();
                    }
                    let incomplete = last["content"] == "interrupt";
                    let stream = futures_util::stream::unfold(0, move |n| {
                        let gate = gate.clone();
                        let model = model.clone();
                        async move {
                            match n {
                                0 => Some((Ok::<_, Infallible>(model_frame(&model,"Hola ", false)), 1)),
                                1 if !incomplete => {
                                    gate.notified().await;
                                    Some((Ok(model_frame(&model,"mundo", true)), 2))
                                }
                                _ => None,
                            }
                        }
                    });
                    (
                        [(header::CONTENT_TYPE, "application/x-ndjson")],
                        Body::from_stream(stream),
                    )
                        .into_response()
                }
            }),
        );
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    Fixture {
        endpoint,
        release,
        calls,
        server,
    }
}

fn mounted(
    address: std::net::SocketAddr,
    backend: &Fixture,
    terminal: Option<std::path::PathBuf>,
) -> (Router, Arc<Setup>, String, String) {
    let (shutdown, _) = watch::channel(false);
    let state = Setup::new(Arc::new(Unsupported), shutdown);
    let inner = router_at(backend.endpoint).with_state(state.clone());
    let inner = if let Some(directory) = terminal {
        inner.merge(
            crate::tools::text_web::terminal_fixture(
                format!("http://{address}"),
                directory,
                state.shutdown.subscribe(),
            )
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                crate::desktop_setup::admission,
            )),
        )
    } else {
        inner
    };
    let (app, bootstrap, home) = crate::pair_trial::access::desktop_shell(address, inner);
    state.home.set(home.clone()).unwrap();
    (app, state, bootstrap, home)
}

#[tokio::test]
async fn authenticated_turn_excludes_native_runtime_and_drains_after_disconnect() {
    let upstream = fixture().await;
    let address = "127.0.0.1:8015".parse().unwrap();
    let (app, state, bootstrap, home) = mounted(address, &upstream, None);
    let parse_path = |url: &str| reqwest::Url::parse(url).unwrap().path().to_owned();
    let cookie = app
        .clone()
        .oneshot(
            Request::get(parse_path(&bootstrap))
                .header(header::HOST, "127.0.0.1:8015")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let cookie = cookie.headers()[header::SET_COOKIE]
        .to_str()
        .unwrap()
        .split(';')
        .next()
        .unwrap();
    let endpoint = format!("{}api/ollama/chat", parse_path(&home));
    let send = |cookie: &str, origin: &str, model: &str, content: &str| {
        app.clone().oneshot(
            Request::post(&endpoint)
                .header(header::HOST, "127.0.0.1:8015")
                .header(header::COOKIE, cookie)
                .header(header::ORIGIN, origin)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({"model":model,"messages":[{"role":"user","content":content}]})
                        .to_string(),
                ))
                .unwrap(),
        )
    };
    let origin = "http://127.0.0.1:8015";
    assert_eq!(
        send("", origin, MODEL, "hola").await.unwrap().status(),
        StatusCode::UNAUTHORIZED
    );
    assert_ne!(
        send(cookie, "https://external.invalid", MODEL, "hola")
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    let (stop, _) = watch::channel(false);
    state.control.lock().await.stop = Some(stop);
    assert_eq!(
        send(cookie, origin, MODEL, "hola").await.unwrap().status(),
        StatusCode::CONFLICT
    );
    state.control.lock().await.stop = None;
    assert_eq!(
        send(cookie, origin, "missing:latest", "hola")
            .await
            .unwrap()
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(upstream.calls.load(Ordering::Relaxed), 0);

    let response = send(cookie, origin, MODEL, "hola").await.unwrap();
    let mut body = response.into_body();
    for expected in [
        b"{\"stage\":\"waiting\"}\n".as_slice(),
        b"{\"stage\":\"connected\"}\n",
        b"{\"text\":\"Hola \"}\n",
    ] {
        let frame = tokio::time::timeout(Duration::from_secs(2), body.frame())
            .await
            .unwrap()
            .unwrap()
            .unwrap()
            .into_data()
            .unwrap();
        assert_eq!(
            frame.as_ref(),
            expected,
            "stream order: {}",
            std::str::from_utf8(&frame).unwrap_or("?")
        );
    }
    drop(body);
    assert!(state.operation.try_acquire().is_err());
    upstream.release.notify_one();
    let permit = tokio::time::timeout(Duration::from_secs(2), state.operation.acquire())
        .await
        .unwrap()
        .unwrap();
    assert!(!state.direct_uncertain.load(Ordering::Acquire));
    drop(permit);

    let response = send(cookie, origin, MODEL, "interrupt").await.unwrap();
    let body = response.into_body().collect().await.unwrap().to_bytes();
    assert!(std::str::from_utf8(&body)
        .unwrap()
        .contains("ollama_direct_result_uncertain"));
    assert!(state.direct_uncertain.load(Ordering::Acquire));
    assert_eq!(
        send(cookie, origin, MODEL, "no replay")
            .await
            .unwrap()
            .status(),
        StatusCode::CONFLICT
    );
    assert_eq!(upstream.calls.load(Ordering::Relaxed), 2);
}

#[tokio::test]
#[ignore = "requires Node and Playwright; uses a synthetic loopback Ollama"]
async fn playwright_ollama_direct() {
    browser_case("ui_ollama_direct.cjs", "ollama/chat", 2).await;
}

#[tokio::test]
#[ignore = "requires Node and Playwright; uses a synthetic loopback Ollama"]
async fn playwright_main_chat_switches_models_in_place() {
    browser_case("ui_ollama_main.cjs", "", 14).await;
}

#[tokio::test]
#[ignore = "requires Node and Playwright; runs only a shell in a synthetic project"]
async fn playwright_manual_terminal() {
    browser_case("ui_terminal.cjs", "", 0).await;
}

#[tokio::test]
#[ignore = "requires Node and Playwright; serves a synthetic OpenAI endpoint"]
async fn playwright_engine_selection() {
    browser_case("ui_engine.cjs", "", 0).await;
}

#[tokio::test]
#[ignore = "explicit local GGUF, packaged development worker and Playwright; two real turns"]
async fn real_gguf_desktop_chat_and_write() {
    assert!(crate::tools::opencode_web::bundled_binary().is_some());
    browser_case("ui_real_gguf.cjs", "", 0).await;
}

async fn browser_case(script: &str, path: &str, turns: usize) {
    use std::process::Stdio;
    use tokio::{io::AsyncWriteExt, process::Command};
    let upstream = fixture().await;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let real = script == "ui_real_gguf.cjs";
    let directory = (real || matches!(script, "ui_terminal.cjs" | "ui_ollama_main.cjs"))
        .then(crate::job_store::tests::directory);
    let address = listener.local_addr().unwrap();
    let (app, state, bootstrap, home) = if real || script == "ui_engine.cjs" {
        let state = Setup::new(Arc::new(Unsupported), watch::channel(false).0);
        let mut engines = engine::Engines::default();
        let mut inner = workspace_router().with_state(state.clone());
        if real {
            engines.1 = Some(
                std::env::var_os("SEIYA_TEST_GGUF")
                    .expect("explicit test model")
                    .into(),
            );
            inner = inner.merge(crate::tools::text_web::terminal_fixture(
                format!("http://{address}"),
                directory.clone().unwrap(),
                state.shutdown.subscribe(),
            ));
        }
        let inner = inner
            .layer(Extension(engines))
            .layer(axum::middleware::from_fn_with_state(
                state.clone(),
                crate::desktop_setup::admission,
            ));
        let (app, bootstrap, home) = crate::pair_trial::access::desktop_shell(address, inner);
        state.home.set(home.clone()).unwrap();
        (app, state, bootstrap, home)
    } else {
        mounted(address, &upstream, directory.clone())
    };
    if path.is_empty() {
        *state.direct_images.lock().await = Some(synthetic_images(upstream.release.clone()));
    }
    let server = tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    let mut node = Command::new("node")
        .arg(format!(
            "{}/../../tests/{script}",
            env!("CARGO_MANIFEST_DIR")
        ))
        .stdin(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let input = json!({"bootstrap":bootstrap,"pageUrl":format!("{home}{path}"),"release":format!("{}/release",upstream.endpoint),"directory":directory});
    node.stdin
        .take()
        .unwrap()
        .write_all(input.to_string().as_bytes())
        .await
        .unwrap();
    let status = tokio::time::timeout(
        Duration::from_secs(if real { 640 } else { 45 }),
        node.wait(),
    )
    .await;
    server.abort();
    if let Some(directory) = directory {
        std::fs::remove_dir_all(directory).unwrap();
    }
    assert!(status.unwrap().unwrap().success());
    assert_eq!(upstream.calls.load(Ordering::Relaxed), turns);
}

fn synthetic_images(release: Arc<Notify>) -> Arc<crate::image_jobs::ImageJobs> {
    use crate::image_jobs::{Admission, Executor, ImageJobs, Work};
    use seiya_contracts::image_job::{ImageRequest, ImageStage};
    struct FixtureImages(Arc<Notify>);
    impl Admission for FixtureImages {
        fn allows_image(&self) -> bool {
            true
        }
    }
    impl Executor for FixtureImages {
        fn available(&self) -> bool {
            true
        }
        fn generate(
            &self,
            request: ImageRequest,
            mut cancel: watch::Receiver<bool>,
            stage: watch::Sender<ImageStage>,
        ) -> Work {
            assert_eq!(
                request.prompt,
                "Quiero una imagen de un faro rojo con niebla."
            );
            stage.send_replace(ImageStage::Running);
            let release = self.0.clone();
            Box::pin(async move {
                tokio::select! {
                    _ = cancel.changed() => Err(crate::image_jobs::Failure::Cancelled),
                    _ = release.notified() => Ok(crate::image_jobs::tests::synthetic_png()),
                }
            })
        }
    }
    let adapter = Arc::new(FixtureImages(release));
    ImageJobs::new(adapter.clone(), adapter)
}

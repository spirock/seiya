//! Manual macOS terminal: xterm.js sends keys to a native PTY over an authenticated socket.
use super::text_web::Access;
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path as RoutePath, State,
    },
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde::Deserialize;
use std::{
    fs::File,
    io::{self, Read, Write},
    os::fd::FromRawFd,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio::{io::unix::AsyncFd, sync::watch};
use uuid::Uuid;

const MAX_INPUT: usize = 32768;
const DEFAULT_SIZE: PtySize = PtySize {
    rows: 24,
    cols: 80,
    pixel_width: 0,
    pixel_height: 0,
};

pub(super) fn routes() -> Router<Access> {
    Router::new()
        .route("/api/tools/terminal/{project}", get(connect))
        .route(
            "/tools/terminal-assets/xterm.js",
            get(|| async {
                asset(
                    "text/javascript; charset=utf-8",
                    include_str!("vendor/xterm/xterm.js"),
                )
            }),
        )
        .route(
            "/tools/terminal-assets/fit.js",
            get(|| async {
                asset(
                    "text/javascript; charset=utf-8",
                    include_str!("vendor/xterm/addon-fit.js"),
                )
            }),
        )
        .route(
            "/tools/terminal-assets/xterm.css",
            get(|| async {
                asset(
                    "text/css; charset=utf-8",
                    include_str!("vendor/xterm/xterm.css"),
                )
            }),
        )
}

fn asset(kind: &'static str, text: &'static str) -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, kind),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        text,
    )
}

async fn connect(
    State(access): State<Access>,
    headers: HeaderMap,
    RoutePath(reference): RoutePath<String>,
    upgrade: WebSocketUpgrade,
) -> Response {
    if !access.same_origin(&headers) {
        return StatusCode::FORBIDDEN.into_response();
    }
    if *access.shutdown.borrow() {
        return StatusCode::GONE.into_response();
    }
    let Ok(project) = Uuid::parse_str(&reference) else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    if project.to_string() != reference {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let Ok(permit) = access.terminal.clone().try_acquire_owned() else {
        return StatusCode::CONFLICT.into_response();
    };
    let Ok(directory) = access.terminal_directory(project).await else {
        return StatusCode::CONFLICT.into_response();
    };
    upgrade
        .max_frame_size(MAX_INPUT)
        .max_message_size(MAX_INPUT)
        .on_upgrade(move |mut ws| async move {
            let _permit = permit;
            if *access.shutdown.borrow() {
                return;
            }
            let login = access.terminal_login();
            let result =
                tokio::task::spawn_blocking(move || Session::open(&directory, login)).await;
            if let Ok(Ok(mut session)) = result {
                session.bridge(&mut ws, access.shutdown).await;
            } else {
                let _ = ws.send(Message::Text(r#"{"type":"failed"}"#.into())).await;
            }
        })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Resize {
    rows: u16,
    cols: u16,
}

struct Session {
    master: Option<Box<dyn MasterPty + Send>>,
    io: Option<AsyncFd<File>>,
    child: Box<dyn Child + Send + Sync>,
}

impl Session {
    fn open(
        directory: &Path,
        login: bool,
    ) -> Result<Self, Box<dyn std::error::Error + Send + Sync>> {
        if !directory.is_dir() {
            return Err(io::Error::from(io::ErrorKind::NotFound).into());
        }
        let pair = native_pty_system().openpty(DEFAULT_SIZE)?;
        let io = nonblocking_master(pair.master.as_ref())?;
        let shell = std::env::var_os("SHELL")
            .map(PathBuf::from)
            .filter(|path| path.is_absolute() && path.starts_with("/bin") && path.is_file())
            .unwrap_or_else(|| PathBuf::from("/bin/zsh"));
        let mut command = if login {
            CommandBuilder::new(shell)
        } else {
            CommandBuilder::new("/bin/zsh")
        };
        command.arg(if login { "-l" } else { "-f" });
        if !login {
            command.env("ZDOTDIR", directory);
        }
        command.cwd(directory);
        command.env("TERM", "xterm-256color");
        let child = pair.slave.spawn_command(command)?;
        drop(pair.slave);
        Ok(Self {
            master: Some(pair.master),
            io: Some(io),
            child,
        })
    }

    async fn bridge(&mut self, socket: &mut WebSocket, mut shutdown: watch::Receiver<bool>) {
        let io = self.io.as_ref().unwrap();
        let master = self.master.as_mut().unwrap();
        let mut buffer = [0; 8192];
        let natural_end = loop {
            tokio::select! {
                _ = shutdown.changed() => break false,
                frame = socket.recv() => match frame {
                    Some(Ok(Message::Binary(data))) => {
                        if !matches!(tokio::time::timeout(Duration::from_secs(2),write_input(io,&data)).await, Ok(Ok(()))) { break false; }
                    }
                    Some(Ok(Message::Text(data))) => {
                        let Ok(size) = serde_json::from_str::<Resize>(&data) else { break false; };
                        if !(2..=400).contains(&size.rows)||!(2..=500).contains(&size.cols) { break false; }
                        if master.resize(PtySize{rows:size.rows,cols:size.cols,..DEFAULT_SIZE}).is_err(){ break false; }
                    }
                    Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                    _ => break false,
                },
                result = read_output(io,&mut buffer) => match result {
                    Ok(0) => break true,
                    Ok(n) => {
                        let frame = Message::Binary(buffer[..n].to_vec().into());
                        if !matches!(tokio::time::timeout(Duration::from_secs(2),socket.send(frame)).await, Ok(Ok(()))) { break false; }
                    }
                    Err(error) => break error.raw_os_error() == Some(libc::EIO),
                }
            }
        };
        // Closing the master sends a terminal hangup. The child is only the
        // shell spawned for this socket, never an existing user process.
        self.io.take();
        self.master.take();
        let child = &mut self.child;
        let exit = tokio::time::timeout(Duration::from_secs(2), async {
            loop {
                if let Some(status) = child.try_wait()? {
                    return Ok::<u32, io::Error>(status.exit_code());
                }
                tokio::time::sleep(Duration::from_millis(25)).await;
            }
        })
        .await;
        if let Ok(Ok(code)) = exit {
            if natural_end {
                let _ = tokio::time::timeout(
                    Duration::from_secs(1),
                    socket.send(Message::Text(
                        serde_json::json!({"type":"exit","code":code})
                            .to_string()
                            .into(),
                    )),
                )
                .await;
            }
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.io.take();
        self.master.take();
        if matches!(self.child.try_wait(), Ok(None)) {
            // portable-pty owns this child; only use its process identifier
            // while it has not been reaped.
            if let Some(pid) = self
                .child
                .process_id()
                .and_then(|pid| i32::try_from(pid).ok())
            {
                // SAFETY: this is the still-owned child, never a request parameter.
                unsafe { libc::kill(pid, libc::SIGKILL) };
            } else {
                let _ = self.child.kill();
            }
            let _ = self.child.wait();
        }
    }
}

fn nonblocking_master(master: &dyn MasterPty) -> io::Result<AsyncFd<File>> {
    let raw = master.as_raw_fd().ok_or(io::ErrorKind::Unsupported)?;
    // SAFETY: the master owns raw for the duration of this call.
    let duplicate = unsafe { libc::fcntl(raw, libc::F_DUPFD_CLOEXEC, 0) };
    if duplicate < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the result was a new owned descriptor.
    let file = unsafe { File::from_raw_fd(duplicate) };
    // SAFETY: duplicate is live and fcntl does not transfer ownership.
    let flags = unsafe { libc::fcntl(duplicate, libc::F_GETFL) };
    if flags < 0 || unsafe { libc::fcntl(duplicate, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: File owns the stable, nonblocking descriptor and no writer
    // replaces it while Tokio has the reactor registration.
    Ok(unsafe { AsyncFd::register(file) }?)
}

async fn read_output(io: &AsyncFd<File>, buffer: &mut [u8]) -> io::Result<usize> {
    loop {
        let mut ready = io.readable().await?;
        if let Ok(result) = ready.try_io(|fd| fd.get_ref().read(buffer)) {
            return result;
        }
    }
}

async fn write_input(io: &AsyncFd<File>, mut data: &[u8]) -> io::Result<()> {
    while !data.is_empty() {
        let mut ready = io.writable().await?;
        if let Ok(result) = ready.try_io(|fd| fd.get_ref().write(data)) {
            let written = result?;
            if written == 0 {
                return Err(io::ErrorKind::WriteZero.into());
            }
            data = &data[written..];
        }
    }
    Ok(())
}

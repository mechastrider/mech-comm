//! Local HTTP + WebSocket server for the OBS operator browser dock.

use std::future::IntoFuture;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::{self, JoinHandle};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::State;
use axum::http::{header, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use futures_util::{SinkExt, StreamExt};
use mech_comm_application::dto::ObsOverlayConfig;
use mech_comm_presentation_core::app_ui_command::AppUiCommand;
use mech_comm_presentation_core::app_view_state::EventFilter;
use mech_comm_presentation_core::controller::UiController;
use mech_comm_presentation_core::obs_dock_snapshot::ObsOverlayConfigDto;
use rust_embed::RustEmbed;
use serde::Deserialize;
use serde_json::json;
use tokio::sync::mpsc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObsServerState {
    Stopped,
    Running,
    Failed,
}

#[derive(Debug, Clone)]
pub struct ObsServerStatus {
    pub state: ObsServerState,
    pub listen_port: u16,
    pub url: String,
    pub overlay_url: String,
    pub error: Option<String>,
}

pub struct ObsServerShared {
    controller: Arc<UiController>,
    config: RwLock<ObsOverlayConfig>,
    clients: Mutex<Vec<mpsc::UnboundedSender<String>>>,
    state: RwLock<ObsServerRuntime>,
    listening: AtomicBool,
}

struct ObsServerRuntime {
    status: ObsServerState,
    error: Option<String>,
}

#[derive(RustEmbed)]
#[folder = "../../web/obs-dock/"]
struct ObsDockAssets;

pub struct ObsServerHandle {
    shutdown: Option<tokio::sync::oneshot::Sender<()>>,
    thread: Option<JoinHandle<()>>,
    shared: Arc<ObsServerShared>,
}

impl ObsServerHandle {
    pub fn shared(&self) -> Arc<ObsServerShared> {
        self.shared.clone()
    }

    pub fn shutdown(mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
        if let Ok(mut runtime) = self.shared.state.write() {
            runtime.status = ObsServerState::Stopped;
            runtime.error = None;
        }
    }
}

impl Drop for ObsServerHandle {
    fn drop(&mut self) {
        if let Some(tx) = self.shutdown.take() {
            let _ = tx.send(());
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

pub fn spawn(controller: Arc<UiController>, config: ObsOverlayConfig) -> ObsServerHandle {
    let shared = Arc::new(ObsServerShared {
        controller,
        config: RwLock::new(config.clone()),
        clients: Mutex::new(Vec::new()),
        state: RwLock::new(ObsServerRuntime {
            status: ObsServerState::Stopped,
            error: None,
        }),
        listening: AtomicBool::new(false),
    });

    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel();
    let shared_thread = shared.clone();

    let thread = thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .worker_threads(2)
            .thread_name("obs-dock-server")
            .build()
            .expect("obs dock tokio runtime");

        runtime.block_on(async move {
            if let Err(error) = run_server(shared_thread.clone(), config, shutdown_rx).await {
                tracing::warn!(%error, "OBS dock server stopped with error");
                if let Ok(mut state) = shared_thread.state.write() {
                    state.status = ObsServerState::Failed;
                    state.error = Some(error);
                }
            } else if let Ok(mut state) = shared_thread.state.write() {
                state.status = ObsServerState::Stopped;
                state.error = None;
            }
        });
    });

    ObsServerHandle {
        shutdown: Some(shutdown_tx),
        thread: Some(thread),
        shared,
    }
}

pub fn status(shared: &ObsServerShared, config: &ObsOverlayConfig) -> ObsServerStatus {
    let runtime = shared.state.read().expect("obs server state lock");
    let port = config.listen_port;
    let state = if shared.listening.load(Ordering::SeqCst) {
        ObsServerState::Running
    } else {
        runtime.status
    };
    ObsServerStatus {
        state,
        listen_port: port,
        url: format!("http://127.0.0.1:{port}/dock"),
        overlay_url: format!("http://127.0.0.1:{port}/overlay"),
        error: runtime.error.clone(),
    }
}

pub fn update_config(shared: &ObsServerShared, config: ObsOverlayConfig) {
    if let Ok(mut current) = shared.config.write() {
        *current = config.clone();
    }
    broadcast_hello(shared);
}

fn broadcast_hello(shared: &ObsServerShared) {
    let config = shared
        .config
        .read()
        .expect("obs overlay config lock")
        .clone();
    let dto = ObsOverlayConfigDto::from(&config);
    let message = serde_json::to_string(&json!({
        "type": "hello",
        "config": dto,
    }))
    .unwrap_or_default();
    broadcast(shared, &message);
}

fn broadcast_snapshot(shared: &ObsServerShared) {
    let snapshot = shared.controller.obs_dock_snapshot();
    let message = serde_json::to_string(&json!({
        "type": "snapshot",
        "payload": snapshot,
    }))
    .unwrap_or_default();
    broadcast(shared, &message);
}

fn broadcast(shared: &ObsServerShared, message: &str) {
    let mut clients = shared.clients.lock().expect("obs ws clients lock");
    clients.retain(|tx| tx.send(message.to_string()).is_ok());
}

async fn run_server(
    shared: Arc<ObsServerShared>,
    config: ObsOverlayConfig,
    shutdown: tokio::sync::oneshot::Receiver<()>,
) -> Result<(), String> {
    let addr: SocketAddr = format!("127.0.0.1:{}", config.listen_port)
        .parse()
        .map_err(|e| format!("invalid listen address: {e}"))?;

    let app = build_router(shared.clone());

    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .map_err(|e| format!("bind 127.0.0.1:{} failed: {e}", config.listen_port))?;

    shared.listening.store(true, Ordering::SeqCst);

    {
        let mut runtime = shared
            .state
            .write()
            .map_err(|e| format!("state lock poisoned: {e}"))?;
        runtime.status = ObsServerState::Running;
        runtime.error = None;
    }
    tracing::info!(%addr, "OBS operator dock server listening");

    let push_shared = shared.clone();
    let push_task = tokio::spawn(async move {
        push_loop(push_shared).await;
    });

    // A graceful shutdown would wait for in-flight connections to finish, but
    // the dock/overlay clients hold long-lived WebSockets that never close on
    // their own — `with_graceful_shutdown` would then block `shutdown()`/`Drop`
    // (and app exit) indefinitely. Instead we race the serve loop against the
    // shutdown signal and stop accepting immediately; dropping this runtime when
    // the thread exits cancels any remaining per-socket tasks.
    let result = tokio::select! {
        res = axum::serve(listener, app).into_future() => {
            res.map_err(|e| format!("obs dock server error: {e}"))
        }
        _ = shutdown => Ok(()),
    };

    // Drop the client senders so any socket task still polling its channel sees
    // it close, then stop the push loop.
    if let Ok(mut clients) = shared.clients.lock() {
        clients.clear();
    }
    push_task.abort();
    shared.listening.store(false, Ordering::SeqCst);
    result
}

fn build_router(shared: Arc<ObsServerShared>) -> Router {
    Router::new()
        .route("/ws", get(ws_handler))
        .route("/api/overlay/config", get(config_handler))
        .route("/api/overlay/snapshot", get(snapshot_handler))
        .route("/api/overlay/control", post(control_http_handler))
        .route("/dock", get(serve_dock_index))
        .route("/dock/", get(serve_dock_index))
        .route("/dock/dock.css", get(serve_dock_css))
        .route("/dock/dock.js", get(serve_dock_js))
        .route("/dock/scope-draw.js", get(serve_scope_draw_js))
        .route("/overlay", get(serve_overlay_index))
        .route("/overlay/", get(serve_overlay_index))
        .route("/overlay/overlay.css", get(serve_overlay_css))
        .route("/overlay/overlay.js", get(serve_overlay_js))
        .route("/overlay/scope-draw.js", get(serve_scope_draw_js))
        .with_state(shared)
}

async fn snapshot_handler(State(shared): State<Arc<ObsServerShared>>) -> impl IntoResponse {
    axum::Json(shared.controller.obs_dock_snapshot())
}

#[derive(Debug, Deserialize)]
struct HttpControlMessage {
    action: String,
    payload: Option<serde_json::Value>,
}

async fn control_http_handler(
    State(shared): State<Arc<ObsServerShared>>,
    axum::Json(body): axum::Json<HttpControlMessage>,
) -> StatusCode {
    let wrapped = json!({
        "type": "control",
        "action": body.action,
        "payload": body.payload,
    });
    handle_control_message(&shared, &wrapped.to_string());
    StatusCode::NO_CONTENT
}

async fn push_loop(shared: Arc<ObsServerShared>) {
    let mut last_relay = None;
    let mut last_revision = u64::MAX;
    loop {
        let snapshot = shared.controller.obs_dock_snapshot();
        let running =
            snapshot.status == mech_comm_presentation_core::app_view_state::PipelineStatus::Running;
        let interval = if running { 33 } else { 250 };

        if snapshot.revision != last_revision || snapshot.relay != last_relay {
            last_relay = snapshot.relay;
            broadcast_snapshot(&shared);
            last_revision = snapshot.revision;
        }

        tokio::time::sleep(tokio::time::Duration::from_millis(interval)).await;
    }
}

async fn config_handler(State(shared): State<Arc<ObsServerShared>>) -> impl IntoResponse {
    let config = shared.config.read().expect("obs overlay config lock");
    let dto = ObsOverlayConfigDto::from(&*config);
    axum::Json(dto)
}

async fn ws_handler(ws: WebSocketUpgrade, State(shared): State<Arc<ObsServerShared>>) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, shared))
}

async fn handle_socket(socket: WebSocket, shared: Arc<ObsServerShared>) {
    let (mut ws_tx, mut ws_rx) = socket.split();
    let (client_tx, mut client_rx) = mpsc::unbounded_channel::<String>();

    {
        let mut clients = shared.clients.lock().expect("obs ws clients lock");
        clients.push(client_tx);
    }

    let hello = {
        let config = shared.config.read().expect("obs overlay config lock");
        serde_json::to_string(&json!({
            "type": "hello",
            "config": ObsOverlayConfigDto::from(&*config),
        }))
        .unwrap_or_default()
    };

    let snapshot = shared.controller.obs_dock_snapshot();
    let initial = serde_json::to_string(&json!({
        "type": "snapshot",
        "payload": snapshot,
    }))
    .unwrap_or_default();

    if ws_tx.send(Message::Text(hello)).await.is_err() {
        return;
    }
    if ws_tx.send(Message::Text(initial)).await.is_err() {
        return;
    }

    loop {
        tokio::select! {
            Some(outbound) = client_rx.recv() => {
                if ws_tx.send(Message::Text(outbound)).await.is_err() {
                    break;
                }
            }
            inbound = ws_rx.next() => {
                match inbound {
                    Some(Ok(Message::Text(text))) => {
                        handle_control_message(&shared, &text);
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(error)) => {
                        tracing::debug!(%error, "obs dock websocket read error");
                        break;
                    }
                    _ => {}
                }
            }
        }
    }
}

#[derive(Debug, Deserialize)]
struct ControlMessage {
    #[serde(rename = "type")]
    msg_type: String,
    action: Option<String>,
    payload: Option<serde_json::Value>,
}

fn handle_control_message(shared: &ObsServerShared, text: &str) {
    let Ok(message) = serde_json::from_str::<ControlMessage>(text) else {
        return;
    };
    if message.msg_type != "control" {
        return;
    }
    let Some(action) = message.action else {
        return;
    };

    match action.as_str() {
        "start_listening" => shared.controller.handle(AppUiCommand::StartListening),
        "stop_listening" => shared.controller.handle(AppUiCommand::StopListening),
        "mute_dialogue" => {
            if let Some(d) = shared.controller.dialogue() {
                d.mute(true);
            }
        }
        "toggle_voice_input" => shared.controller.handle(AppUiCommand::ToggleVoiceInput),
        "persist_event_log_filter" => {
            if let Some(payload) = message.payload {
                if let Ok(filter) = serde_json::from_value::<EventFilter>(payload) {
                    shared
                        .controller
                        .handle(AppUiCommand::PersistEventLogFilter {
                            filter,
                            now_secs: now_secs(),
                        });
                }
            }
        }
        "report_stt_issue" => {
            if let Some(payload) = message.payload {
                if let Some(event_id) = payload.get("event_id").and_then(|v| v.as_u64()) {
                    shared
                        .controller
                        .handle(AppUiCommand::ReportSttIssue { event_id });
                }
            }
        }
        _ => {}
    }
}

fn now_secs() -> f64 {
    std::time::SystemTime::UNIX_EPOCH
        .elapsed()
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

async fn serve_dock_index(_uri: Uri) -> impl IntoResponse {
    serve_embedded("index.html")
}

async fn serve_dock_css() -> impl IntoResponse {
    serve_embedded("dock.css")
}

async fn serve_dock_js() -> impl IntoResponse {
    serve_embedded("dock.js")
}

async fn serve_scope_draw_js() -> impl IntoResponse {
    serve_embedded("scope-draw.js")
}

async fn serve_overlay_index(_uri: Uri) -> impl IntoResponse {
    serve_embedded("overlay.html")
}

async fn serve_overlay_css() -> impl IntoResponse {
    serve_embedded("overlay.css")
}

async fn serve_overlay_js() -> impl IntoResponse {
    serve_embedded("overlay.js")
}

fn serve_embedded(path: &str) -> Response {
    let path = path.trim_start_matches('/');
    let asset = ObsDockAssets::get(path).or_else(|| ObsDockAssets::get("index.html"));
    let Some(content) = asset else {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    };
    let mime = mime_guess::from_path(path)
        .first_or_octet_stream()
        .to_string();
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, mime)],
        content.data.into_owned(),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obs_dock_assets_are_embedded() {
        assert!(
            ObsDockAssets::get("index.html").is_some(),
            "index.html missing from embed"
        );
        assert!(
            ObsDockAssets::get("dock.css").is_some(),
            "dock.css missing from embed"
        );
        assert!(
            ObsDockAssets::get("dock.js").is_some(),
            "dock.js missing from embed"
        );
        assert!(
            ObsDockAssets::get("scope-draw.js").is_some(),
            "scope-draw.js missing from embed"
        );
        assert!(
            ObsDockAssets::get("overlay.html").is_some(),
            "overlay.html missing from embed"
        );
        assert!(
            ObsDockAssets::get("overlay.css").is_some(),
            "overlay.css missing from embed"
        );
        assert!(
            ObsDockAssets::get("overlay.js").is_some(),
            "overlay.js missing from embed"
        );
    }
}

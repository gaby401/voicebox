use axum::{extract::{State, DefaultBodyLimit}, http::{StatusCode, header}, response::IntoResponse, routing::{get, post}, Json, Router};
use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::Arc, time::Duration};
use tokio::{io::AsyncWriteExt, process::Command, sync::Semaphore};
use std::process::Stdio;

struct Engine { exe: PathBuf, model: PathBuf, gate: Semaphore }
impl Engine {
    fn configured(&self) -> bool {
        self.exe.is_file() && self.model.is_file() &&
        self.model.with_extension("onnx.json").is_file()
    }
}
#[derive(Serialize)]
struct Capabilities {
    status: &'static str,
    logical_threads: usize,
    avx2: bool,
    engine_configured: bool,
}
fn capabilities(configured: bool) -> Capabilities {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    let avx2 = std::is_x86_feature_detected!("avx2");
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    let avx2 = false;
    Capabilities { status: "ok", logical_threads: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1), avx2, engine_configured: configured }
}
#[derive(Deserialize)]
struct Speech {
    input: String,
    model: String,
    voice: String,
    #[serde(default = "wav")]
    response_format: String,
    #[serde(default = "one")]
    speed: f32,
}
fn wav() -> String { "wav".into() }
fn one() -> f32 { 1.0 }
type ApiError = (StatusCode, &'static str);
fn validate(r: &Speech) -> Result<(), ApiError> {
    if r.input.trim().is_empty() || r.input.len() > 12000 ||
        r.model != "piper" || r.voice != "default" ||
        r.response_format != "wav" || r.speed != 1.0 {
        return Err((StatusCode::BAD_REQUEST, "Use model=piper, voice=default, response_format=wav, speed=1; input must be 1–12000 UTF-8 bytes"));
    }
    Ok(())
}
async fn speech(State(e): State<Arc<Engine>>, Json(r): Json<Speech>) -> Result<impl IntoResponse, ApiError> {
    validate(&r)?;
    if !e.configured() { return Err((StatusCode::SERVICE_UNAVAILABLE, "Piper executable or model not configured")); }
    let _permit = e.gate.try_acquire().map_err(|_| (StatusCode::TOO_MANY_REQUESTS, "Engine busy; retry later"))?;
    let dir = tempfile::tempdir().map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Temporary directory failed"))?;
    let output = dir.path().join("speech.wav");
    let work = async {
        let mut child = Command::new(&e.exe).arg("--model").arg(&e.model)
            .arg("--output_file").arg(&output).stdin(Stdio::piped())
            .stdout(Stdio::null()).stderr(Stdio::null()).kill_on_drop(true)
            .spawn().map_err(|_| (StatusCode::BAD_GATEWAY, "Piper failed to start"))?;
        let mut stdin = child.stdin.take().ok_or((StatusCode::BAD_GATEWAY, "Piper stdin unavailable"))?;
        stdin.write_all(r.input.replace(['\r','\n'], " ").as_bytes()).await.map_err(|_| (StatusCode::BAD_GATEWAY, "Piper input failed"))?;
        stdin.write_all(b"\n").await.map_err(|_| (StatusCode::BAD_GATEWAY, "Piper input failed"))?;
        drop(stdin);
        let status = child.wait().await.map_err(|_| (StatusCode::BAD_GATEWAY, "Piper wait failed"))?;
        if !status.success() { return Err((StatusCode::BAD_GATEWAY, "Piper synthesis failed")); }
        let meta = tokio::fs::metadata(&output).await.map_err(|_| (StatusCode::BAD_GATEWAY, "No audio output"))?;
        if meta.len() > 64 * 1024 * 1024 { return Err((StatusCode::BAD_GATEWAY, "Audio exceeds size limit")); }
        let bytes = tokio::fs::read(&output).await.map_err(|_| (StatusCode::BAD_GATEWAY, "No audio output"))?;
        if bytes.len() <= 44 || !bytes.starts_with(b"RIFF") || &bytes[8..12] != b"WAVE" {
            return Err((StatusCode::BAD_GATEWAY, "Invalid WAV output"));
        }
        Ok(bytes)
    };
    let bytes = tokio::time::timeout(Duration::from_secs(180), work).await.map_err(|_| (StatusCode::GATEWAY_TIMEOUT, "Speech generation timed out"))??;
    Ok(([(header::CONTENT_TYPE, "audio/wav")], bytes))
}
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let engine = Arc::new(Engine {
        exe: std::env::var_os("VOICEBOX_PIPER_EXE").map(PathBuf::from).unwrap_or_default(),
        model: std::env::var_os("VOICEBOX_PIPER_MODEL").map(PathBuf::from).unwrap_or_default(),
        gate: Semaphore::new(1),
    });
    let app = Router::new()
        .route("/health", get(|State(e): State<Arc<Engine>>| async move { Json(capabilities(e.configured())) }))
        .route("/v1/audio/speech", post(speech))
        .layer(DefaultBodyLimit::max(32 * 1024))
        .with_state(engine);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:17481").await?;
    println!("Voicebox Rust core listening on {}", listener.local_addr()?);
    axum::serve(listener, app).await?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn request() -> Speech { Speech { input: "Hello".into(), model: "piper".into(), voice: "default".into(), response_format: wav(), speed: one() } }
    #[test] fn valid_request() { assert!(validate(&request()).is_ok()); }
    #[test] fn invalid_requests() {
        let mut r = request(); r.input = " ".into(); assert!(validate(&r).is_err());
        r.input = "a".repeat(12001); assert!(validate(&r).is_err());
        r.input = "Hello".into(); r.response_format = "mp3".into(); assert!(validate(&r).is_err());
    }
    #[test] fn hardware_report() { assert!(capabilities(false).logical_threads >= 1); }
}

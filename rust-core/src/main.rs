use axum::{routing::get, Json, Router};
use serde::Serialize;

#[derive(Serialize)]
struct Capabilities {
    status: &'static str,
    logical_threads: usize,
    avx2: bool,
    inference_ready: bool,
}

fn capabilities() -> Capabilities {
    #[cfg(any(target_arch = "x86", target_arch = "x86_64"))]
    let avx2 = std::is_x86_feature_detected!("avx2");
    #[cfg(not(any(target_arch = "x86", target_arch = "x86_64")))]
    let avx2 = false;
    Capabilities {
        status: "ok",
        logical_threads: std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1),
        avx2,
        inference_ready: false,
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = Router::new().route("/health", get(|| async { Json(capabilities()) }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:17481").await?;
    println!("Voicebox Rust core listening on {}", listener.local_addr()?);
    axum::serve(listener, app).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reports_threads_without_claiming_inference() {
        let c = capabilities();
        assert!(c.logical_threads >= 1);
        assert!(!c.inference_ready);
    }
}

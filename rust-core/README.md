# Voicebox Rust Core — P50 migration

Phase 1 scaffold, not a working speech engine. Existing Voicebox remains unchanged.

Target: Windows 11, Intel i7-6820HQ (AVX2), 16 GB RAM, Quadro M2000M 4 GB. CPU-first; do not require CUDA. Preserve existing Hebrew-capable Chatterbox backend until a native replacement passes quality and licensing checks.

Run from this directory with a stable Rust toolchain:
```powershell
cargo test
cargo run --release
```
In a second PowerShell terminal:
```powershell
Invoke-RestMethod http://127.0.0.1:17481/health
```

Next milestones:
1. Benchmark existing CPU engines on actual P50: cold start, warm latency, real-time factor, peak working set and audio quality.
2. Integrate verified lightweight native inference (evaluate Kokoro ONNX); validate tokenizer, phonemizer, model licensing and sample rate.
3. Add a bounded serial queue, cancellation, persistent model cache and WAV generation.
4. Implement compatible speech API and preserve Python fallback for unsupported engines.
5. Compare Hebrew, English and Spanish narration; check pronunciation and continuity.
6. Package Windows build, test startup and sustained workload without GPU; only enable GPU after compatibility and stability tests.
7. Integrate with Hermes via authenticated private network access or SSH tunnel. Keep default binding loopback-only.

No inference or hardware benchmarks have been performed by this scaffold.

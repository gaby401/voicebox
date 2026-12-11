# Windows P50 smoke test

Install a trusted standalone Piper CLI compatible with rhasspy/piper arguments, and download a licensed ONNX voice and matching .onnx.json. Keep both model files together. No engine or weights are bundled; review engine and voice licenses before redistribution.

From PowerShell in rust-core (after installing stable Rust and MSVC build tools):
```powershell
$env:VOICEBOX_PIPER_EXE = 'C:\piper\piper.exe'
$env:VOICEBOX_PIPER_MODEL = 'C:\piper\voices\en_US-lessac-medium.onnx'
cargo test
cargo build --release
.\target\release\voicebox-core.exe
```
Second PowerShell window:
```powershell
Invoke-RestMethod http://127.0.0.1:17481/health
$body = @{model='piper';voice='default';input='This is a local speech test.';response_format='wav'} | ConvertTo-Json
Measure-Command { Invoke-WebRequest -Uri http://127.0.0.1:17481/v1/audio/speech -Method Post -ContentType 'application/json' -Body $body -OutFile test.wav }
Invoke-Item test.wav
```

Expected: playable WAV, one concurrent synthesis (other requests receive 429), invalid input receives 400, missing configuration receives 503. Health reports configuration, not successful inference. The adapter launches a new process for each request; model caching, streaming, cloning, Hebrew, discovery endpoint, and UI integration are not implemented. Do not expose the unauthenticated loopback service to the LAN. Benchmark repeated synthesis before replacing the original backend.

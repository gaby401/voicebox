# Native inference migration gates

Do not replace the subprocess adapter until actual P50 baseline runs and listening tests succeed. Run benchmark.ps1 after the P50-TEST.md setup. It measures HTTP-to-complete-WAV latency, median, nearest-rank p95, real-time factor and PCM metadata. Use at least 20 repetitions for a useful p95. First request is not a controlled cold start; record server startup and OS cache state separately. Peak process-tree RAM and CPU usage require separate Windows measurements.

## Phonemization
Inspect the selected model's ONNX input names/types and companion JSON. Match upstream Piper text normalization, eSpeak voice selection, phoneme IDs, BOS/EOS/padding, sentence handling and inference scales. Evaluate libespeak-ng FFI with explicit initialization and serialized access; do not assume raw UTF-8 is valid model input. Compare phoneme ID fixtures against the reference pipeline before comparing audio. Check redistribution licenses for runtime, phonemizer and voice independently.

## Backend boundary
Introduce a SpeechEngine interface with typed failures and shared request validation. Preserve Piper subprocess as selectable backend. ONNX backend should own a cached session plus immutable model metadata, keyed by model identity. Use a bounded blocking worker or mutex-protected session (depending on selected runtime API); keep blocking inference off Tokio executor threads. No lock across unrelated network awaits. One generation at a time initially; do not promise cancellation of in-process inference until tested.

## Acceptance
Use identical model, input, synthesis settings and machine for comparison. Validate sample rate, PCM integrity, listening quality and phoneme parity. Record latency, RTF, peak process-tree RAM, startup, repeated requests, failure recovery. Test missing runtime DLL, incompatible model, timeout and fallback. Explicitly report selected backend and fallback reason. Keep localhost binding; no silent network exposure.

No ONNX implementation or measured P50 results yet. Hebrew-capable original Voicebox remains independent.
